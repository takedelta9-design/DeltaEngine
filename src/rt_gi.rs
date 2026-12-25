// PHOTON WEAVE — Hardware Vulkan RT Multi-Bounce Global Illumination (rt_gi.wgsl).
// Uses the same toroidal 96x16x96 volume interface as legacy `gi.rs` so terrain, trees, grass, debris,
// Player, Hero NPCs, and all 100 Crowd Impostors automatically receive live multi-bounce RT GI & 3D cloud sky tint.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

#[derive(Clone)]
pub struct RtGi {
    pub up: wgpu::TextureView,
    pub down: wgpu::TextureView,
    pub samp: wgpu::Sampler,
    hist_up: [wgpu::TextureView; 2],
    hist_dn: [wgpu::TextureView; 2],
    ub: wgpu::Buffer,
    p_trace: wgpu::ComputePipeline,
    p_relax: wgpu::ComputePipeline,
    bg_trace: [view::Bound; 2],
    bg_relax: [view::Bound; 2],
    org: std::cell::Cell<Option<([i32; 2], f32)>>,
    tick: std::cell::Cell<i32>,
    flip: std::cell::Cell<usize>,
}

impl RtGi {
    pub fn new(
        gpu: &Gpu,
        g_buf: &wgpu::Buffer,
        hmap: &wgpu::Buffer,
        tlas: &wgpu::Tlas,
        char_tlas: &wgpu::Tlas,
        land: &wgpu::TextureView,
    ) -> Self {
        let d = &gpu.device;
        let mk3d = |label: &str| {
            let n = GI_N as u32;
            d.own_texture(Kind::Land, &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: n, height: 16, depth_or_array_layers: n },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let up = mk3d("rt_gi up out");
        let down = mk3d("rt_gi down out");
        let hist_up = [mk3d("rt_gi hist up 0"), mk3d("rt_gi hist up 1")];
        let hist_dn = [mk3d("rt_gi hist dn 0"), mk3d("rt_gi hist dn 1")];
        let rep = wgpu::AddressMode::Repeat;
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rt_gi sampler"),
            address_mode_u: rep,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: rep,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ub = d.own_buffer(&wgpu::BufferDescriptor {
            label: Some("rt_gi ub"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sm = shader(gpu, "photon weave rt_gi", include_str!("rt_gi.wgsl"));
        let p_trace = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
            label: Some("rt_gi_trace"),
            layout: None,
            module: &sm,
            entry_point: Some("rt_gi_trace"),
            compilation_options: Default::default(),
            cache: None,
        });
        let p_relax = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
            label: Some("rt_gi_relax"),
            layout: None,
            module: &sm,
            entry_point: Some("rt_gi_relax"),
            compilation_options: Default::default(),
            cache: None,
        });

        fn tv<'a>(binding: u32, v: &'a wgpu::TextureView) -> wgpu::BindGroupEntry<'a> {
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
        }
        fn b<'a>(binding: u32, buf: &'a wgpu::Buffer) -> wgpu::BindGroupEntry<'a> {
            wgpu::BindGroupEntry { binding, resource: buf.as_entire_binding() }
        }

        let bg_trace = std::array::from_fn(|i| {
            let prev = 1 - i;
            landmap::bind(d, &wgpu::BindGroupDescriptor {
                label: Some("rt_gi_trace bg"),
                layout: &p_trace.get_bind_group_layout(0),
                entries: &[
                    b(0, g_buf),
                    b(11, hmap),
                    tv(94, land),
                    wgpu::BindGroupEntry { binding: 120, resource: tlas.as_binding() },
                    wgpu::BindGroupEntry { binding: 121, resource: char_tlas.as_binding() },
                    b(197, &ub),
                    tv(198, &hist_up[prev]),
                    tv(199, &hist_dn[prev]),
                    tv(200, &hist_up[i]),
                    tv(201, &hist_dn[i]),
                    wgpu::BindGroupEntry { binding: 206, resource: wgpu::BindingResource::Sampler(&samp) },
                ],
            })
        });
        let bg_relax = std::array::from_fn(|i| {
            landmap::bind(&d, &wgpu::BindGroupDescriptor {
                label: Some("rt_gi_relax bg"),
                layout: &p_relax.get_bind_group_layout(0),
                entries: &[
                    tv(202, &hist_up[i]),
                    tv(203, &hist_dn[i]),
                    tv(204, &up),
                    tv(205, &down),
                ],
            })
        });

        Self {
            up,
            down,
            samp,
            hist_up,
            hist_dn,
            ub,
            p_trace,
            p_relax,
            bg_trace,
            bg_relax,
            org: std::cell::Cell::new(None),
            tick: std::cell::Cell::new(0),
            flip: std::cell::Cell::new(0),
        }
    }

    pub fn reset(&self) {
        self.org.set(None);
    }
    pub fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, key: f32) {
        let o = [(pos.x / GI_C).floor() as i32 - GI_N / 2, (pos.z / GI_C).floor() as i32 - GI_N / 2];
        let old = self.org.replace(Some((o, key)));
        let full = !matches!(old, Some((p, k)) if k == key && (p[0] - o[0]).abs() < GI_N && (p[1] - o[1]).abs() < GI_N);
        let p = old.map(|x| x.0).unwrap_or(o);
        let tick = self.tick.get().wrapping_add(1);
        self.tick.set(tick);
        let rays_per_cell = if full { 4i32 } else { 6i32 };
        let o_mod = o[0].rem_euclid(GI_N) | (o[1].rem_euclid(GI_N) << 16);
        q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&[o[0], o[1], tick, full as i32, p[0], p[1], rays_per_cell, o_mod]));

        let idx = self.flip.get();
        self.flip.set(1 - idx);
        let gx = GI_N as u32 / 4;
        let gy = 16u32 / 4;
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("photon weave rt_gi"), timestamp_writes: None });
        c.set_pipeline(&self.p_trace);
        c.set_bind_group(0, &self.bg_trace[idx], &[]);
        c.dispatch_workgroups(gx, gy, gx);
        c.set_pipeline(&self.p_relax);
        c.set_bind_group(0, &self.bg_relax[idx], &[]);
        c.dispatch_workgroups(gx, gy, gx);
    }
}
impl Twin for RtGi {
    fn twin(&self, s: &Swap) -> RtGi {
        let (hist_up, hist_dn) = (self.hist_up.twin(s), self.hist_dn.twin(s));
        RtGi { up: self.up.twin(s), down: self.down.twin(s), hist_up, hist_dn, ub: self.ub.twin(s), org: Default::default(), tick: Default::default(), flip: Default::default(), ..self.clone() }
    }
}
