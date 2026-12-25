// The sea: a spectrum of waves moved on every frame and turned into displacement, slopes and foam by an inverse Fourier transform on
// the card (ocean.wgsl). The terrain mesh is moved by the displacement where it is water, and the water's shader reads the slopes and
// the foam (searead.wgsl, the water part of shade_ground).
use crate::pipes::Keeps;
use super::*;

const N: u32 = 256;
const PATCHES: u32 = 4;
const MIPS: u32 = 8;
pub struct Ocean {
    pub disp: wgpu::TextureView,
    pub deriv: wgpu::TextureView,
    pub samp: wgpu::Sampler,
    init: (wgpu::ComputePipeline, view::Bound),
    evolve: (wgpu::ComputePipeline, view::Bound),
    fft: (wgpu::ComputePipeline, Vec<view::Bound>),
    assemble: (wgpu::ComputePipeline, view::Bound),
    mip: (wgpu::ComputePipeline, Vec<view::Bound>),
    dt_buf: wgpu::Buffer,
    key: std::cell::Cell<f32>,
    near: [std::cell::Cell<(f32, f32, bool)>; 2], // where it was last asked for each eye whether water is near, and the answer
    last: std::cell::Cell<f32>,
}
impl Ocean {
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer) -> Ocean {
        let d = &gpu.device;
        let arr = Some(wgpu::TextureViewDimension::D2Array);
        let tex = |label: &str, format, mips: u32| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: N, height: N, depth_or_array_layers: PATCHES },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let all = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: arr, ..Default::default() });
        let one = |t: &wgpu::Texture, m: u32| t.create_view(&wgpu::TextureViewDescriptor { dimension: arr, base_mip_level: m, mip_level_count: Some(1), ..Default::default() });
        let f32x4 = wgpu::TextureFormat::Rgba32Float;
        let h0 = all(&tex("sea: waves at the start", f32x4, 1));
        // the transform goes back and forth between two pairs
        let work: Vec<wgpu::TextureView> = (0..4).map(|_| all(&tex("sea: transform", f32x4, 1))).collect();
        let foam = all(&tex("sea: foam", wgpu::TextureFormat::R32Float, 1));
        let (disp_t, deriv_t) = (tex("sea: displacement", wgpu::TextureFormat::Rgba16Float, MIPS), tex("sea: slopes and foam", wgpu::TextureFormat::Rgba16Float, MIPS));
        let m = shader(gpu, "sea", include_str!("ocean.wgsl"));
        let pipe = |f: &str| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &m, entry_point: Some(f), compilation_options: Default::default(), cache: None });
        fn t<'a>(binding: u32, v: &'a wgpu::TextureView) -> wgpu::BindGroupEntry<'a> {
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
        }
        fn b<'a>(binding: u32, v: &'a wgpu::Buffer) -> wgpu::BindGroupEntry<'a> {
            wgpu::BindGroupEntry { binding, resource: v.as_entire_binding() }
        }
        let group = |p: &wgpu::ComputePipeline, entries: &[wgpu::BindGroupEntry]| landmap::bind(&d, &wgpu::BindGroupDescriptor { label: Some("sea"), layout: &p.get_bind_group_layout(0), entries });
        let p_init = pipe("oinit");
        let bg_init = group(&p_init, &[b(0, g_buf), t(150, &h0)]);
        let p_evolve = pipe("oevolve");
        let bg_evolve = group(&p_evolve, &[b(0, g_buf), t(151, &h0), t(152, &work[0]), t(153, &work[1])]);
        // 2 LDS FFT passes: rows (work[0..2] -> work[2..4]), then columns (work[2..4] -> work[0..2])
        let p_fft = pipe("offt");
        let mut bg_fft = Vec::new();
        for k in 0..2u32 {
            let ub = d.create_buffer(&wgpu::BufferDescriptor { label: Some("sea: pass"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            gpu.queue.write_buffer(&ub, 0, bytemuck::cast_slice(&[0u32, k, 0, 0]));
            let (s, o) = if k == 0 { (0, 2) } else { (2, 0) };
            bg_fft.push(group(&p_fft, &[b(154, &ub), t(155, &work[s]), t(156, &work[s + 1]), t(152, &work[o]), t(153, &work[o + 1])]));
        }
        let dt_buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("sea: time step"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let p_asm = pipe("oassemble");
        let bg_asm = group(&p_asm, &[b(154, &dt_buf), t(155, &work[0]), t(156, &work[1]), t(157, &foam), t(158, &one(&disp_t, 0)), t(159, &one(&deriv_t, 0))]);
        let p_mip = pipe("omip");
        let bg_mip = (1..MIPS).map(|k| group(&p_mip, &[t(155, &one(&disp_t, k - 1)), t(156, &one(&deriv_t, k - 1)), t(158, &one(&disp_t, k)), t(159, &one(&deriv_t, k))])).collect();
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sea"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Ocean { disp: all(&disp_t), deriv: all(&deriv_t), samp, init: (p_init, bg_init), evolve: (p_evolve, bg_evolve), fft: (p_fft, bg_fft), assemble: (p_asm, bg_asm), mip: (p_mip, bg_mip), dt_buf, key: std::cell::Cell::new(f32::NAN), near: [0; 2].map(|_| std::cell::Cell::new((f32::NAN, 0.0, true))), last: std::cell::Cell::new(f32::NAN) }
    }
    // the bindings of searead.wgsl (165 displacement, 166 slopes and foam, 167 sampler)
    pub fn entries(&self, which: &[u32]) -> Vec<wgpu::BindGroupEntry<'_>> {
        which
            .iter()
            .map(|&b| wgpu::BindGroupEntry {
                binding: b,
                resource: match b {
                    165 => wgpu::BindingResource::TextureView(&self.disp),
                    166 => wgpu::BindingResource::TextureView(&self.deriv),
                    _ => wgpu::BindingResource::Sampler(&self.samp),
                },
            })
            .collect()
    }
    // Is there water close enough to see it move? Asked again every 120 m. Deep in a forest the waves need not be worked out:
    // what water lies beyond 4 km keeps the waves it had.
    fn water_near(&self, pos: glam::Vec3, key: f32) -> bool {
        static RING: std::sync::OnceLock<[[(f32, f32); 16]; 2]> = std::sync::OnceLock::new();
        let ring_cs = RING.get_or_init(|| {
            std::array::from_fn(|p| {
                std::array::from_fn(|k| {
                    let a = (k as f32 + 0.5 * p as f32) * (std::f32::consts::TAU / 16.0);
                    let (s, c) = a.sin_cos();
                    (c, s)
                })
            })
        });
        // from high up the sea is in sight far around (asked before the place is looked up: one may get up there without moving sideways)
        if pos.y > 600.0 { return true; }
        let (x, z, yes) = self.near[view::place()].get();
        if self.key.get() == key && (pos.x - x).abs() < 120.0 && (pos.z - z).abs() < 120.0 { return yes; }
        let mut yes = false;
        let mut r = 40.0f32;
        'all: for ring in 0..10 {
            for &(c, s) in &ring_cs[ring & 1] {
                let (h, w) = crate::world::land_abs((pos.x + r * c) as f64, (pos.z + r * s) as f64);
                if h < w + 0.3 { yes = true; break 'all; }
            }
            r *= 1.67;
        }
        self.near[view::place()].set((pos.x, pos.z, yes));
        yes
    }
    pub fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, time: f32, key: f32, pos: glam::Vec3) {
        if self.key.get() == key && (!self.water_near(pos, key) || time == self.last.get()) { return; }
        let dt = (time - self.last.replace(time)).clamp(0.0, 0.1);
        q.write_buffer(&self.dt_buf, 0, bytemuck::cast_slice(&[0u32, 0, if dt.is_nan() { 0.0f32 } else { dt }.to_bits(), 0]));
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("sea"), timestamp_writes: None });
        let n = N / 8;
        if self.key.replace(key) != key {
            c.set_pipeline(&self.init.0);
            c.set_bind_group(0, &self.init.1, &[]);
            c.dispatch_workgroups(n, n, PATCHES);
        }
        c.set_pipeline(&self.evolve.0);
        c.set_bind_group(0, &self.evolve.1, &[]);
        c.dispatch_workgroups(n, n, PATCHES);
        c.set_pipeline(&self.fft.0);
        for bg in &self.fft.1 {
            c.set_bind_group(0, bg, &[]);
            c.dispatch_workgroups(1, N, PATCHES);
        }
        c.set_pipeline(&self.assemble.0);
        c.set_bind_group(0, &self.assemble.1, &[]);
        c.dispatch_workgroups(n, n, PATCHES);
        c.set_pipeline(&self.mip.0);
        for (k, bg) in self.mip.1.iter().enumerate() {
            c.set_bind_group(0, bg, &[]);
            let side = ((N >> (k + 1)) / 8).max(1);
            c.dispatch_workgroups(side, side, PATCHES);
        }
    }
}
