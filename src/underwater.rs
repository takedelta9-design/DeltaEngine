// Underwater optical pass & split half-above / half-below meniscus waterline shader (underwater.wgsl).
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

#[derive(Clone)]
pub struct Underwater {
    pub out_tex: wgpu::Texture,
    pub out_view: wgpu::TextureView,
    pipe: wgpu::RenderPipeline,
    bg: view::Bound,
    cam_u: wgpu::Buffer,
}

impl Underwater {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        gpu: &Gpu,
        w: u32,
        h: u32,
        fmt: wgpu::TextureFormat,
        g_buf: &wgpu::Buffer,
        hmap: &wgpu::Buffer,
        dep_view: &wgpu::TextureView,
        hdr_in: &wgpu::TextureView,
        samp: &wgpu::Sampler,
        gi_s: &wgpu::Sampler,
        land: &wgpu::TextureView,
        ocean: &ocean::Ocean,
        clouds: &rt_clouds::RtClouds,
    ) -> Self {
        let d = &gpu.device;
        let out_tex = d.own_texture(Kind::Drawn(view::SCENE), &wgpu::TextureDescriptor {
            label: Some("hdr post underwater"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let out_view = out_tex.create_view(&Default::default());
        let cam_u = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("underwater cam"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sm = shader(gpu, "underwater", &format!("{}\n{}", include_str!("searead.wgsl"), include_str!("underwater.wgsl")));
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("underwater"),
            layout: None,
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_uw"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sm,
                entry_point: Some("fs_uw"),
                compilation_options: Default::default(),
                targets: &[Some(fmt.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        let oe = ocean.entries(&[165, 166, 167]);
        let ce = clouds.shadow_entries();
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("underwater bg"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(dep_view) },
                wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi_s) },
                wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(land) },
                oe[0].clone(),
                oe[1].clone(),
                oe[2].clone(),
                ce[0].clone(),
                ce[1].clone(),
                wgpu::BindGroupEntry { binding: 197, resource: wgpu::BindingResource::TextureView(hdr_in) },
                wgpu::BindGroupEntry { binding: 198, resource: wgpu::BindingResource::Sampler(samp) },
                wgpu::BindGroupEntry { binding: 199, resource: cam_u.as_entire_binding() },
            ],
        });

        Self { out_tex: out_tex.tex, out_view, pipe, bg, cam_u }
    }

    pub fn draw(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, cam_pos: Vec3, waves: f32) -> bool {
        let (bed, wl) = crate::world::land_abs(cam_pos.x as f64, cam_pos.z as f64);
        if bed >= wl + 1.25 || cam_pos.y > wl + 1.2 + waves.max(0.0) * 0.9 {
            return false;
        }
        let is_sea = if wl.abs() < 0.001 { 1.0f32 } else { 0.0 };
        q.write_buffer(&self.cam_u, 0, bytemuck::cast_slice(&[bed, wl, is_sea, 0.0f32]));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("underwater + meniscus"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.out_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, &self.bg, &[]);
        p.draw(0..3, 0..1);
        true
    }
}
impl Twin for Underwater {
    fn twin(&self, s: &Swap) -> Underwater {
        Underwater { out_tex: self.out_tex.twin(s), out_view: self.out_view.twin(s), ..self.clone() }
    }
}
