// Rebuilding the picture over time (taa.wgsl): two pictures of the display's size that take turns as what was gathered and what is
// written, and the shift of a part of a pixel each frame is drawn with. `TAA=0` switches it off: the frame is then enlarged as before.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

pub struct Taa {
    pub on: bool,
    pipe: wgpu::RenderPipeline,
    pub no_move: std::cell::Cell<bool>, // leave the movement of people out, to compare
    pub trail: wgpu::TextureView, // how far people moved since the frame before (trail.rs), at the drawn size; a: 1 = there is one
    bg: [[view::Bound; 2]; 2],
    pub views: [wgpu::TextureView; 2],
    pub fsr: Option<fsr::Fsr>, // does the work in its place while it is on
    pub n: std::cell::Cell<u32>,
    pub prev: std::cell::Cell<Option<(Mat4, glam::DVec3)>>, // the matrix of the frame before, for places counted from where it was taken, and that place
    pub trail_dirty: std::cell::Cell<bool>,
}
fn halton(mut i: u32, b: u32) -> f32 {
    let (mut f, mut r) = (1.0f32, 0.0f32);
    while i > 0 {
        f /= b as f32;
        r += f * (i % b) as f32;
        i /= b;
    }
    r
}
impl Taa {
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer, hdr: &wgpu::TextureView, uw: &wgpu::TextureView, depth: &wgpu::TextureView, w: u32, h: u32) -> Taa {
        let d = &gpu.device;
        let fmt = wgpu::TextureFormat::Rgba16Float;
        let views: [wgpu::TextureView; 2] = std::array::from_fn(|_| {
            d.own_texture(Kind::Past(view::DISPLAY), &wgpu::TextureDescriptor { label: Some("gathered"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: fmt, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] })
                .create_view(&Default::default())
        });
        let trail = d
            .own_texture(Kind::Past(view::SCENE), &wgpu::TextureDescriptor { label: Some("trail"), size: hdr.texture().size(), mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: fmt, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] })
            .create_view(&Default::default());
        let module = shader(gpu, "taa", include_str!("taa.wgsl"));
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("taa"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_taa"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_taa"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let inputs = [hdr, uw];
        let bg = std::array::from_fn(|src| {
            std::array::from_fn(|i| {
                landmap::bind(d, &wgpu::BindGroupDescriptor {
                    label: Some("taa"),
                    layout: &pipe.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 110, resource: wgpu::BindingResource::TextureView(inputs[src]) },
                        wgpu::BindGroupEntry { binding: 111, resource: wgpu::BindingResource::TextureView(&views[i]) },
                        wgpu::BindGroupEntry { binding: 112, resource: wgpu::BindingResource::TextureView(depth) },
                        wgpu::BindGroupEntry { binding: 113, resource: wgpu::BindingResource::Sampler(&smp) },
                        wgpu::BindGroupEntry { binding: 114, resource: wgpu::BindingResource::TextureView(&trail) },
                    ],
                })
            })
        });
        Taa { on: std::env::var("TAA").map(|s| s != "0").unwrap_or(true), pipe, no_move: Default::default(), trail, bg, views, fsr: None, n: Default::default(), prev: Default::default(), trail_dirty: std::cell::Cell::new(true) }
    }
    // the picture a frame with this number writes
    pub fn out(&self, n: u32) -> &wgpu::TextureView {
        match &self.fsr {
            Some(f) if f.on.get() => &f.out,
            _ => &self.views[(n & 1) as usize],
        }
    }
    // the same as a place in the list [views, FSR's]
    pub fn which(&self, n: u32) -> usize {
        if self.fsr_on() { 2 } else { (n & 1) as usize }
    }
    pub fn fsr_on(&self) -> bool {
        self.on && self.fsr.as_ref().is_some_and(|f| f.on.get())
    }
    // this frame's shift in clip space, at most half a drawn pixel each way
    pub fn jitter(&self, rw: u32, rh: u32) -> [f32; 2] {
        if !self.on {
            return [0.0; 2];
        }
        // as many different shifts as it takes to hit every pixel of the whole picture often enough
        let full = self.views[0].texture().height() as f32 / rh as f32;
        let i = self.n.get() % ((8.0 * full * full).ceil() as u32).max(16) + 1;
        let (jx, jy) = ((halton(i, 2) - 0.5) * 2.0, (halton(i, 3) - 0.5) * 2.0);
        [jx / rw as f32, jy / rh as f32]
    }
    // nobody is in the picture
    pub fn no_trail(&self, e: &mut wgpu::CommandEncoder) {
        if !self.trail_dirty.replace(false) {
            return;
        }
        e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("no trail"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.trail, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    pub fn draw(&self, e: &mut wgpu::CommandEncoder, use_uw: bool) {
        let n = self.n.get();
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("taa"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: self.out(n), depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, &self.bg[use_uw as usize][((n + 1) & 1) as usize], &[]);
        p.draw(0..3, 0..1);
    }
}
impl Twin for Taa {
    fn twin(&self, s: &Swap) -> Taa {
        Taa {
            on: self.on,
            pipe: self.pipe.clone(),
            no_move: self.no_move.clone(),
            trail: self.trail.twin(s),
            bg: self.bg.clone(),
            views: self.views.twin(s),
            fsr: None, // (view.rs makes one: it is no thing of wgpu's)
            n: Default::default(),
            prev: Default::default(),
            trail_dirty: std::cell::Cell::new(true),
        }
    }
}
