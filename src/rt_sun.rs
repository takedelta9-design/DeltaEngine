// The sun's rays for the ground, followed in a pass of their own before it is shaded (rt_sun.wgsl).
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

#[derive(Clone)]
pub struct RtSun {
    pub view: wgpu::TextureView,
    pipe: wgpu::ComputePipeline,
    bg: view::Bound,
    w: u32,
    h: u32,
}
impl RtSun {
    // w, h: the size the scene is drawn at. maps: what land_light asks for
    pub fn new(gpu: &Gpu, w: u32, h: u32, maps: &[wgpu::BindGroupEntry], pre: &wgpu::TextureView) -> RtSun {
        let d = &gpu.device;
        let (w, h) = (w.div_ceil(2), h.div_ceil(2));
        let view = d
            .own_texture(Kind::Drawn(view::HALF), &wgpu::TextureDescriptor {
                label: Some("sun on the ground"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg32Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let m = shader(gpu, "sun on the ground", include_str!("rt_sun.wgsl"));
        let pipe = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("rt_sun"), layout: None, module: &m, entry_point: Some("rt_sun_main"), compilation_options: Default::default(), cache: None });
        let own = [
            wgpu::BindGroupEntry { binding: 46, resource: wgpu::BindingResource::TextureView(pre) },
            wgpu::BindGroupEntry { binding: 146, resource: wgpu::BindingResource::TextureView(&view) },
        ];
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("rt_sun"), layout: &pipe.get_bind_group_layout(0), entries: &[&own[..], maps].concat() });
        RtSun { view, pipe, bg, w, h }
    }
    pub fn dispatch(&self, e: &mut wgpu::CommandEncoder) {
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("rt_sun"), timestamp_writes: None });
        c.set_pipeline(&self.pipe);
        c.set_bind_group(0, &self.bg, &[]);
        c.dispatch_workgroups(self.w.div_ceil(8), self.h.div_ceil(8), 1);
    }
}
impl Twin for RtSun {
    fn twin(&self, s: &Swap) -> RtSun {
        let view = self.view.twin(s);
        let size = view.texture().size();
        RtSun { view, w: size.width, h: size.height, ..self.clone() }
    }
}
