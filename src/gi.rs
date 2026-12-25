// Bounce light: a volume around the camera that holds the light the ground and the crowns throw back (gi.wgsl).
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

// ---------------------------------------------------------------- bounce light (gi.wgsl)
pub const GI_N: i32 = 96;
pub const GI_C: f32 = 4.0;
#[derive(Clone)]
pub struct Gi {
    pub up: [wgpu::TextureView; 2],
    pub down: [wgpu::TextureView; 2],
    pub samp: wgpu::Sampler,
    pub ub: wgpu::Buffer,
    pub pipes: [wgpu::ComputePipeline; 3], // fill, sun, step
    pub bg: [view::Bound; 4],          // fill, sun, step 0 -> 1, step 1 -> 0
    pub org: std::cell::Cell<Option<([i32; 2], f32)>>,
    pub tick: std::cell::Cell<i32>,
}
impl Gi {
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer, inst: &wgpu::Buffer, hmap: &wgpu::Buffer, shadow: &wgpu::TextureView, shadow_s: &wgpu::Sampler, clouds: &rt_clouds::RtClouds) -> Gi {
        let d = &gpu.device;
        let tex = |h: u32, fmt: wgpu::TextureFormat, d3: bool| {
            let n = GI_N as u32;
            d.own_texture(Kind::Land, &wgpu::TextureDescriptor {
                label: Some("light volume"),
                size: if d3 { wgpu::Extent3d { width: n, height: h, depth_or_array_layers: n } } else { wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 } },
                mip_level_count: 1,
                sample_count: 1,
                dimension: if d3 { wgpu::TextureDimension::D3 } else { wgpu::TextureDimension::D2 },
                format: fmt,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let hdr = wgpu::TextureFormat::Rgba16Float;
        let up: [wgpu::TextureView; 2] = std::array::from_fn(|_| tex(16, hdr, true));
        let down: [wgpu::TextureView; 2] = std::array::from_fn(|_| tex(16, hdr, true));
        let den = tex(16, wgpu::TextureFormat::Rgba8Unorm, true);
        let sun = tex(17, wgpu::TextureFormat::R32Float, true);
        let gnd = tex(0, hdr, false);
        let rep = wgpu::AddressMode::Repeat;
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: rep, address_mode_w: rep, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let ub = d.own_buffer(&wgpu::BufferDescriptor { label: Some("light volume"), size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let m = shader(gpu, "bounce light", &format!("{}\n{}", GROUND, include_str!("gi.wgsl")));
        let pipes = ["gden", "gsun", "gstep"].map(|f| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &m, entry_point: Some(f), compilation_options: Default::default(), cache: None }));
        fn t(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
        }
        fn b(binding: u32, v: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: v.as_entire_binding() }
        }
        let mk = |p: usize, entries: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("light volume"), layout: &pipes[p].get_bind_group_layout(0), entries });
        let ce = clouds.shadow_entries();
        let step = |i: usize| mk(2, &[b(0, g_buf), t(65, &gnd), t(66, &den), t(67, &sun), t(70, &up[i]), t(71, &down[i]), t(62, &up[1 - i]), t(63, &down[1 - i])]);
        let bg = [
            mk(0, &[b(0, g_buf), b(1, inst), b(69, &ub), t(60, &den), t(61, &gnd), t(62, &up[0]), t(63, &down[0])]),
            mk(1, &[b(0, g_buf), b(11, hmap), b(69, &ub), t(8, shadow), wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(shadow_s) }, t(64, &sun), t(65, &gnd), t(66, &den), ce[0].clone(), ce[1].clone()]),
            step(0),
            step(1),
        ];
        Gi { up, down, samp, ub, pipes, bg, org: std::cell::Cell::new(None), tick: std::cell::Cell::new(0) }
    }
    pub fn reset(&self) {
        self.org.set(None);
    }
    // key: changes whenever the trees or the ground may have changed (a world or parameter edit), which refills the whole volume
    pub fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, key: f32) {
        let o = [(pos.x / GI_C).floor() as i32 - GI_N / 2, (pos.z / GI_C).floor() as i32 - GI_N / 2];
        let old = self.org.replace(Some((o, key)));
        let full = !matches!(old, Some((p, k)) if k == key && (p[0] - o[0]).abs() < GI_N && (p[1] - o[1]).abs() < GI_N);
        let p = old.map(|x| x.0).unwrap_or(o);
        self.tick.set(self.tick.get() + 1);
        q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&[o[0], o[1], self.tick.get(), 0, p[0], p[1], full as i32, 0]));
        let n = GI_N as u32 / 8;
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("bounce light"), timestamp_writes: None });
        if full || p != o {
            c.set_pipeline(&self.pipes[0]);
            c.set_bind_group(0, &self.bg[0], &[]);
            c.dispatch_workgroups(n, n, 1);
        }
        c.set_pipeline(&self.pipes[1]);
        c.set_bind_group(0, &self.bg[1], &[]);
        let sn = if full { n } else { n / 2 };
        c.dispatch_workgroups(sn, 17, sn);
        c.set_pipeline(&self.pipes[2]);
        for i in 0..if full { 64 } else { 2 } {
            c.set_bind_group(0, &self.bg[2 + i % 2], &[]);
            c.dispatch_workgroups(n, 4, n);
        }
    }
}
impl Twin for Gi {
    fn twin(&self, s: &Swap) -> Gi {
        Gi { up: self.up.twin(s), down: self.down.twin(s), ub: self.ub.twin(s), org: Default::default(), tick: Default::default(), ..self.clone() }
    }
}
