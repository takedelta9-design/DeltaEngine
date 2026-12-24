// How people moved on the screen since the frame before (trail.wgsl), so that the rebuild over time keeps them sharp while they run.
use crate::pipes::Keeps;
use glam::{Mat4, Quat, Vec3};

const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct T {
    draw: [[f32; 4]; 4],
    now: [[f32; 4]; 4],
    was: [[f32; 4]; 4],
    turn: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
}
// the camera, as Globals in main.rs has it: w of right and up are the tangents of half the view
pub struct Look {
    pub draw: [[f32; 4]; 4],
    pub now: [[f32; 4]; 4],
    pub was: [[f32; 4]; 4],
    pub eye: [f32; 4],
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub fwd: [f32; 4],
}
pub struct TrailExtra {
    pos: wgpu::Buffer,
    old: wgpu::Buffer,
    size: u64,
    body_bg: crate::view::Bound,
    seen: std::cell::Cell<Option<(f32, Vec3)>>,
    jump: std::cell::Cell<bool>,
}
impl TrailExtra {
    pub fn before(&self, e: &mut wgpu::CommandEncoder, time: f32, hips: Vec3) {
        let far = self.seen.replace(Some((time, hips))).is_none_or(|(t, h)| (time - t).abs() > 0.25 || h.distance_squared(hips) > 2.25);
        self.jump.set(far);
        if !far {
            e.copy_buffer_to_buffer(&self.pos, 0, &self.old, 0, self.size);
        }
    }
    pub fn after(&self, e: &mut wgpu::CommandEncoder) {
        if self.jump.get() {
            e.copy_buffer_to_buffer(&self.pos, 0, &self.old, 0, self.size);
        }
    }
}
pub struct Trail {
    ub: wgpu::Buffer,
    bg: crate::view::Bound,
    pos: wgpu::Buffer,
    old: wgpu::Buffer,
    size: u64,
    body: wgpu::RenderPipeline,
    cloth: wgpu::RenderPipeline,
    cuts: wgpu::RenderPipeline, // garments from real patterns (cuts.rs)
    fill: wgpu::RenderPipeline,
    body_layout: wgpu::BindGroupLayout,
    body_bg: crate::view::Bound,
    fill_bg: crate::view::Bound,
    on: crate::view::Each<[wgpu::TextureView; 2]>, // with four samples, and with one
    head: std::cell::Cell<Option<(u32, [(Vec3, Quat); 2])>>, // at which moment (view.rs), before it and then
    seen: std::cell::Cell<Option<(f32, Vec3)>>, // when and where the person was drawn last
    jump: std::cell::Cell<bool>,                // just appeared or was put somewhere else: there is no place before this one
}
impl Trail {
    // pos: the refined points of the body as they are now; corner: which of them each vertex is; alb: distance in its fourth number
    pub fn new(dv: &wgpu::Device, pos: &wgpu::Buffer, corner: &wgpu::Buffer, alb: &wgpu::TextureView, cloth: &wgpu::VertexBufferLayout, w: u32, h: u32) -> Trail {
        use wgpu::ShaderStages as S;
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("trail"), source: wgpu::ShaderSource::Wgsl(include_str!("trail.wgsl").into()) });
        let buf = |l: &str, size: u64, usage: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some(l), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let ub = buf("trail", std::mem::size_of::<T>() as u64, wgpu::BufferUsages::UNIFORM);
        let old = buf("points before", pos.size(), wgpu::BufferUsages::STORAGE);
        let e = |b: u32, v: S, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding: b, visibility: v, ty, count: None };
        let store = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let flat = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let layout = |l: &str, e: &[wgpu::BindGroupLayoutEntry]| dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(l), entries: e });
        let g0 = layout("trail", &[e(0, S::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })]);
        let g1 = layout("trail body", &[e(0, S::VERTEX, store), e(1, S::VERTEX, store), e(2, S::VERTEX, store)]);
        let g2 = layout("trail fill", &[e(3, S::FRAGMENT, flat), e(4, S::FRAGMENT, flat)]);
        let tex = |n: u32| {
            crate::view::Own::own_texture(dv, crate::view::Kind::Drawn(crate::view::SCENE), &wgpu::TextureDescriptor {
                label: Some("trail of meshes"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: n,
                dimension: wgpu::TextureDimension::D2,
                format: FMT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | if n == 1 { wgpu::TextureUsages::TEXTURE_BINDING } else { wgpu::TextureUsages::empty() },
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let (ms, mesh) = (tex(4), tex(1));
        let pipe = |vs: &str, fs: &str, more: Option<&wgpu::BindGroupLayout>, vb: &[Option<wgpu::VertexBufferLayout>]| {
            let groups: Vec<Option<&wgpu::BindGroupLayout>> = std::iter::once(Some(&g0)).chain(more.map(Some)).collect();
            let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(vs), bind_group_layouts: &groups, immediate_size: 0 });
            let full = vs == "vs_fill";
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: vb },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: (!full).then(|| wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::GreaterEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if full { 1 } else { 4 }, ..Default::default() },
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(FMT.into())] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let now = wgpu::VertexBufferLayout { array_stride: cloth.array_stride, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3] };
        let then = wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![1 => Float32x3] };
        let bind = |l: &wgpu::BindGroupLayout, v: Vec<(u32, wgpu::BindingResource)>| {
            crate::landmap::bind(&dv, &wgpu::BindGroupDescriptor { label: Some("trail"), layout: l, entries: &v.into_iter().map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect::<Vec<_>>() })
        };
        Trail {
            bg: bind(&g0, vec![(0, ub.as_entire_binding())]),
            body_bg: bind(&g1, vec![(0, pos.as_entire_binding()), (1, old.as_entire_binding()), (2, corner.as_entire_binding())]),
            fill_bg: bind(&g2, vec![(3, wgpu::BindingResource::TextureView(&mesh)), (4, wgpu::BindingResource::TextureView(alb))]),
            body: pipe("vs_body", "fs_move", Some(&g1), &[]),
            cuts: pipe("vs_cloth", "fs_move", None, &[Some(wgpu::VertexBufferLayout { array_stride: 24, ..now.clone() }), Some(then.clone())]),
            cloth: pipe("vs_cloth", "fs_move", None, &[Some(now), Some(then)]),
            fill: pipe("vs_fill", "fs_fill", Some(&g2), &[]),
            body_layout: g1,
            size: pos.size(),
            pos: pos.clone(),
            ub,
            old,
            on: crate::view::Each::new(dv, [ms, mesh]),
            head: Default::default(),
            seen: Default::default(),
            jump: std::cell::Cell::new(true),
        }
    }
    pub fn make_extra(&self, dv: &wgpu::Device, pos: &wgpu::Buffer, corner: &wgpu::Buffer) -> TrailExtra {
        let old = dv.create_buffer(&wgpu::BufferDescriptor {
            label: Some("npc points before"),
            size: pos.size(),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let body_bg = crate::landmap::bind(&dv, &wgpu::BindGroupDescriptor {
            label: Some("npc trail body"),
            layout: &self.body_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: pos.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: old.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: corner.as_entire_binding() },
            ],
        });
        TrailExtra {
            pos: pos.clone(),
            old,
            size: pos.size(),
            body_bg,
            seen: Default::default(),
            jump: std::cell::Cell::new(true),
        }
    }
    // before the body's points are worked out anew: what they are now is the place before
    pub fn before(&self, e: &mut wgpu::CommandEncoder, time: f32, hips: Vec3) {
        let far = self.seen.replace(Some((time, hips))).is_none_or(|(t, h)| (time - t).abs() > 0.25 || h.distance_squared(hips) > 2.25);
        self.jump.set(far);
        if !far {
            e.copy_buffer_to_buffer(&self.pos, 0, &self.old, 0, self.size);
        }
    }
    pub fn after(&self, e: &mut wgpu::CommandEncoder) {
        if self.jump.get() {
            e.copy_buffer_to_buffer(&self.pos, 0, &self.old, 0, self.size);
        }
    }
    // After the person has been drawn: `depth` has them in it. `mesh`: body index buffer, how many, and their clothes; None for the mannequin
    pub fn draw(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, look: &Look, head: (Vec3, Quat), depth: &wgpu::TextureView, to: &wgpu::TextureView, mesh: Option<(&wgpu::Buffer, u32, &crate::creator::cloth::Draw)>) {
        self.draw_many(q, e, look, head, depth, to, mesh, &[]);
    }
    pub fn draw_many(
        &self,
        q: &wgpu::Queue,
        e: &mut wgpu::CommandEncoder,
        look: &Look,
        head: (Vec3, Quat),
        depth: &wgpu::TextureView,
        to: &wgpu::TextureView,
        mesh: Option<(&wgpu::Buffer, u32, &crate::creator::cloth::Draw)>,
        extras: &[(&TrailExtra, &wgpu::Buffer, u32, &crate::creator::cloth::Draw)],
    ) {
        let before = match self.head.get() {
            Some((m, [was, _])) if crate::view::place() > 0 && m == crate::view::moment() => was,
            h => h.filter(|_| !self.jump.get()).map_or(head, |h| h.1[1]),
        };
        self.head.set(Some((crate::view::moment(), [before, head])));
        let place = |h: (Vec3, Quat)| Mat4::from_rotation_translation(h.1, h.0);
        let u = T {
            draw: look.draw,
            now: look.now,
            was: look.was,
            turn: (place(before) * place(head).inverse()).to_cols_array_2d(),
            eye: [look.eye[0], look.eye[1], look.eye[2], (mesh.is_some() || !extras.is_empty()) as u32 as f32],
            right: look.right,
            up: look.up,
            fwd: look.fwd,
        };
        q.write_buffer(&self.ub, 0, bytemuck::bytes_of(&u));
        let clear = |store| wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store };
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("trail of meshes"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.on[0], depth_slice: None, resolve_target: Some(&self.on[1]), ops: clear(wgpu::StoreOp::Discard) })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: None, stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, &self.bg, &[]);
            if let Some((ib, n, cloth)) = mesh {
                p.set_pipeline(&self.body);
                p.set_bind_group(1, &self.body_bg, &[]);
                p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..n, 0, 0..1);
                p.set_pipeline(&self.cloth);
                cloth.show_trail(&mut p);
                p.set_pipeline(&self.cuts);
                cloth.cuts.show_trail(&mut p);
            }
            for (ex, ib, n, cloth) in extras {
                p.set_pipeline(&self.body);
                p.set_bind_group(1, &ex.body_bg, &[]);
                p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..*n, 0, 0..1);
                p.set_pipeline(&self.cloth);
                cloth.show_trail(&mut p);
                p.set_pipeline(&self.cuts);
                cloth.cuts.show_trail(&mut p);
            }
        }
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("trail"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: clear(wgpu::StoreOp::Store) })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, &self.bg, &[]);
        p.set_pipeline(&self.fill);
        p.set_bind_group(1, &self.fill_bg, &[]);
        p.draw(0..3, 0..1);
    }
}
