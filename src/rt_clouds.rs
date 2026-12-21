// 3D Volumetric Cloud Noise Volumes (64^3 Perlin-Worley cumulus shape + 32^3 Worley erosion detail).
// Generated once on the GPU at startup (~2 ms) and sampled by both the 3D volumetric cloud raymarcher
// and the deep volumetric cloud shadow map (landlight.wgsl) + Vulkan RT reflections/GI.
use crate::pipes::Keeps;
use super::*;

pub struct RtClouds {
    pub shape: wgpu::TextureView,
    pub detail: wgpu::TextureView,
    pub samp: wgpu::Sampler,
}

impl RtClouds {
    pub fn new(gpu: &Gpu) -> Self {
        let d = &gpu.device;
        let mk3d = |label: &str, n: u32| {
            d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let shape = mk3d("volumetric cloud shape 3d", 64);
        let detail = mk3d("volumetric cloud detail 3d", 32);
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("volumetric cloud 3d smp"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let sm = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rt_clouds"),
            source: wgpu::ShaderSource::Wgsl(include_str!("rt_clouds.wgsl").into()),
        });
        let p_shape = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
            label: Some("gen_cloud_shape"),
            layout: None,
            module: &sm,
            entry_point: Some("gen_shape"),
            compilation_options: Default::default(),
            cache: None,
        });
        let p_detail = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
            label: Some("gen_cloud_detail"),
            layout: None,
            module: &sm,
            entry_point: Some("gen_detail"),
            compilation_options: Default::default(),
            cache: None,
        });

        let bg_shape = landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("gen_cloud_shape bg"),
            layout: &p_shape.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shape) }],
        });
        let bg_detail = landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("gen_cloud_detail bg"),
            layout: &p_detail.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&detail) }],
        });

        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("gen volumetric cloud noise"), timestamp_writes: None });
            c.set_pipeline(&p_shape);
            c.set_bind_group(0, &bg_shape, &[]);
            c.dispatch_workgroups(64 / 4, 64 / 4, 64 / 4);
            c.set_pipeline(&p_detail);
            c.set_bind_group(0, &bg_detail, &[]);
            c.dispatch_workgroups(32 / 4, 32 / 4, 32 / 4);
        }
        gpu.queue.submit(Some(e.finish()));

        Self { shape, detail, samp }
    }

    /// Bindings for shaders that sample 3D cloud shadows or fast reflections (`192` shape + `194` sampler).
    pub fn shadow_entries(&self) -> [wgpu::BindGroupEntry<'_>; 2] {
        [
            wgpu::BindGroupEntry { binding: 192, resource: wgpu::BindingResource::TextureView(&self.shape) },
            wgpu::BindGroupEntry { binding: 194, resource: wgpu::BindingResource::Sampler(&self.samp) },
        ]
    }

    /// Bindings for full 3D volumetric cloud raymarching (`192` shape + `193` detail + `194` sampler).
    pub fn full_entries(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry { binding: 192, resource: wgpu::BindingResource::TextureView(&self.shape) },
            wgpu::BindGroupEntry { binding: 193, resource: wgpu::BindingResource::TextureView(&self.detail) },
            wgpu::BindGroupEntry { binding: 194, resource: wgpu::BindingResource::Sampler(&self.samp) },
        ]
    }
}

