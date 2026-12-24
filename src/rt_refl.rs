// PHOTON WEAVE — Adaptive Half-to-4x Resolution Hardware Vulkan RT Reflections (rt_refl.wgsl).
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

#[derive(Clone)]
pub struct RtRefl {
    pub samp: wgpu::Sampler,
    views: [wgpu::TextureView; 2],
    pipe: wgpu::ComputePipeline,
    bg: [view::Bound; 2],
    last: std::cell::Cell<usize>,
    w: u32,
    h: u32,
}

impl RtRefl {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gpu: &Gpu,
        w: u32,
        h: u32,
        g_buf: &wgpu::Buffer,
        hmap: &wgpu::Buffer,
        pre_view: &wgpu::TextureView,
        gi_up: &wgpu::TextureView,
        gi_down: &wgpu::TextureView,
        gi_s: &wgpu::Sampler,
        land: &wgpu::TextureView,
        tlas: &wgpu::Tlas,
        char_tlas: &wgpu::Tlas,
        ocean: &ocean::Ocean,
        clouds: &rt_clouds::RtClouds,
    ) -> Self {
        let d = &gpu.device;
        let mk = |label: &str| {
            d.own_texture(Kind::Past(view::SCENE), &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let views = [mk("rt_refl 0"), mk("rt_refl 1")];
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rt_refl smp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let sm = shader(gpu, "photon weave rt_refl", &format!("{}\n{}", include_str!("searead.wgsl"), include_str!("rt_refl.wgsl")));
        let pipe = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
            label: Some("rt_refl_main"),
            layout: None,
            module: &sm,
            entry_point: Some("rt_refl_main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let oe = ocean.entries(&[165, 166, 167]);
        let ce = clouds.shadow_entries();
        let bgl = pipe.get_bind_group_layout(0);
        let bg = std::array::from_fn(|i| {
            let prev = 1 - i;
            landmap::bind(d, &wgpu::BindGroupDescriptor {
                label: Some("rt_refl bg"),
                layout: &bgl,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 46, resource: wgpu::BindingResource::TextureView(pre_view) },
                    wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi_up) },
                    wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi_down) },
                    wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi_s) },
                    wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(land) },
                    wgpu::BindGroupEntry { binding: 120, resource: tlas.as_binding() },
                    wgpu::BindGroupEntry { binding: 121, resource: char_tlas.as_binding() },
                    oe[1].clone(),
                    oe[2].clone(),
                    ce[0].clone(),
                    ce[1].clone(),
                    wgpu::BindGroupEntry { binding: 197, resource: wgpu::BindingResource::TextureView(&views[prev]) },
                    wgpu::BindGroupEntry { binding: 198, resource: wgpu::BindingResource::TextureView(&views[i]) },
                    wgpu::BindGroupEntry { binding: 199, resource: wgpu::BindingResource::Sampler(&samp) },
                ],
            })
        });

        Self { samp, views, pipe, bg, last: std::cell::Cell::new(0), w, h }
    }

    pub fn dispatch(&self, e: &mut wgpu::CommandEncoder, half_res: bool) {
        let idx = 1 - self.last.get();
        self.last.set(idx);
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt_refl"), timestamp_writes: None });
        c.set_pipeline(&self.pipe);
        c.set_bind_group(0, &self.bg[idx], &[]);
        let (gx, gy) = if half_res { (self.w.div_ceil(16), self.h.div_ceil(16)) } else { (self.w.div_ceil(8), self.h.div_ceil(8)) };
        c.dispatch_workgroups(gx, gy, 1);
    }

    #[inline]
    pub fn cur_idx(&self) -> usize {
        self.last.get()
    }

    pub fn entries_for(&self, idx: usize) -> [wgpu::BindGroupEntry<'_>; 2] {
        [
            wgpu::BindGroupEntry { binding: 195, resource: wgpu::BindingResource::TextureView(&self.views[idx & 1]) },
            wgpu::BindGroupEntry { binding: 196, resource: wgpu::BindingResource::Sampler(&self.samp) },
        ]
    }

    #[allow(dead_code)]
    pub fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 2] {
        self.entries_for(self.cur_idx())
    }
}
impl Twin for RtRefl {
    fn twin(&self, s: &Swap) -> RtRefl {
        let views = self.views.twin(s);
        let size = views[0].texture().size();
        RtRefl { views, last: Default::default(), w: size.width, h: size.height, ..self.clone() }
    }
}
