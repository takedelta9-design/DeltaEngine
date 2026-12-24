// Double-buffered, time-sliced, live-relightable NPC crowd impostor system.
// Renders 100+ animated, randomized NPCs in ONE instanced draw call inside Studio's 4x MSAA MRT pass
// and casts shadows in ONE instanced shadow draw call. Each NPC owns two 128x128 tiles in a 2048x2048 atlas
// (16x16 = 256 tiles = 128 NPCs) baked frame-by-frame at low Hz and temporally cross-faded with depth parallax.
use crate::pipes::Keeps;
use crate::daylight;
use crate::human::Data;
use crate::npc_lod::Lod;
use crate::Gpu;
use bytemuck::{Pod, Zeroable};
use glam::Mat4;
use wgpu::util::DeviceExt;

pub const ATLAS_GRID: u32 = 16;
pub const TILE_PX: u32 = 128;
pub const ATLAS_PX: u32 = ATLAS_GRID * TILE_PX; // 2048x2048
pub const MAX_SLOTS: usize = 128; // 2 tiles per NPC (prev + curr)
pub const MAX_BAKES: usize = 24;
const BAKE_STRIDE: u64 = 256; // dynamic uniform buffer alignment

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct BakeU {
    pub center_r: [f32; 4],
    pub right_tone: [f32; 4],
    pub up_pad: [f32; 4],
    pub dir_pad: [f32; 4],
    pub hair_tint: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct ImpG {
    pub vp: [[f32; 4]; 4],
    pub sun_vp: [[f32; 4]; 4],
    pub eye: [f32; 4],       // xyz = cam pos, w = bounce
    pub cam_right: [f32; 4], // w = rt_gi gain
    pub cam_up: [f32; 4],
    pub sun_dir: [f32; 4],   // xyz = sun dir, w = time
    pub sun_rad: [f32; 4],   // rgb = sun radiance (/ pi), w = gi_on
    pub amb_sky: [f32; 4],   // rgb = sky ambient, w = floor_ref
    pub amb_gnd: [f32; 4],   // rgb = ground ambient, w = rt_on
    pub org: [f32; 4],       // xy = world::org
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct ImpInst {
    pub center_r: [f32; 4],    // xyz = live 60fps center, w = radius
    pub dir0_tile: [f32; 4],   // xyz = prev bake dir, w = f32(tile0)
    pub right0_w1: [f32; 4],   // xyz = prev bake right, w = smooth blend weight for snap1
    pub up0_v0: [f32; 4],      // xyz = prev bake up, w = 1.0 if prev valid else 0.0
    pub dir1_tile: [f32; 4],   // xyz = curr bake dir, w = f32(tile1)
    pub right1_fade: [f32; 4], // xyz = curr bake right, w = 0: still a mesh .. 1: only this picture
    pub up1_gy: [f32; 4],      // xyz = curr bake up, w = ground y under NPC
}

pub struct BakeJob {
    pub tile: u32,
    pub u: BakeU,
    pub id: u32,  // whose mesh (npc_lod.rs)
    pub who: u32, // and where its bones are in this frame
}

pub struct NpcImpostors {
    pub lod: Lod, // everybody nearer than the pictures: meshes, which the pictures are made from as well

    // Double-buffered 2048x2048 atlas (256 tiles of 128x128)
    atlas_a_view: wgpu::TextureView,
    atlas_b_view: wgpu::TextureView,
    bake_depth_view: wgpu::TextureView,

    // Baker resources
    bake_clear_pipe: wgpu::RenderPipeline,
    bake_ub: wgpu::Buffer,
    bake_g0: crate::view::Bound,

    // Runtime instanced draw & shadow resources
    draw_pipe: wgpu::RenderPipeline,
    sun_pipe: wgpu::RenderPipeline,
    imp_g0_layout: wgpu::BindGroupLayout,
    imp_smp: wgpu::Sampler,
    inst_buf: wgpu::Buffer,
    imp_ub: wgpu::Buffer,
    imp_bg: Option<crate::view::Bound>,
    imp_bg_has_world: bool,
    sun_ub: [wgpu::Buffer; 2],
    sun_bg: [crate::view::Bound; 2],
    last_g: ImpG,
    count: u32,
    shade: (wgpu::TextureView, wgpu::Buffer, wgpu::Sampler), // the close range sun maps; an empty one without a world
    shaded: bool,
}

impl NpcImpostors {
    pub fn new(
        gpu: &Gpu,
        d: &Data,
        tex_layout: &wgpu::BindGroupLayout,
        blank_day: &daylight::Blank,
        hdr_fmt: wgpu::TextureFormat,
        reverse_z: bool,
    ) -> Self {
        let dv = &gpu.device;

        // Precompute static cage corner & triangle lists ONCE (13k verts, 26k tris — super fast to bake!)
        let mut seen: std::collections::HashMap<(u32, u32), u32> = Default::default();
        let mut cage_corners: Vec<(u32, [f32; 2])> = Vec::with_capacity(d.nb + 2048);
        let mut cage_tris: Vec<u32> = Vec::with_capacity(d.face.len() * 6);
        for (f, t) in d.face.iter().zip(&d.face_uv) {
            let mut q = [0u32; 4];
            for k in 0..4 {
                q[k] = *seen.entry((f[k], t[k])).or_insert_with(|| {
                    cage_corners.push((f[k], d.uv[t[k] as usize]));
                    cage_corners.len() as u32 - 1
                });
            }
            cage_tris.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
        }

        let mk_tex = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            dv.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: ATLAS_PX, height: ATLAS_PX, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
            .create_view(&Default::default())
        };
        let rt_sample = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let atlas_a_view = mk_tex("npc imp atlas a", wgpu::TextureFormat::Rgba8UnormSrgb, rt_sample);
        let atlas_b_view = mk_tex("npc imp atlas b", wgpu::TextureFormat::Rgba8Unorm, rt_sample);
        let bake_depth_view = mk_tex("npc imp bake depth", wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::RENDER_ATTACHMENT);

        let bake_smp = dv.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("npc imp bake smp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let imp_smp = dv.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("npc imp runtime smp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });

        let sm = dv.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("npc_imp"),
            source: wgpu::ShaderSource::Wgsl(include_str!("npc_imp.wgsl").into()),
        });

        use wgpu::ShaderStages as S;
        let ent = |b: u32, v: S, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding: b, visibility: v, ty, count: None };
        let tex2d = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let tex3d = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D3, multisampled: false };
        let filt_smp = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

        // Baker bind group layout 0 (dynamic uniform offset so up to 24 tiles bake in 1 pass!)
        let bake_g0_layout = dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("npc imp bake g0"),
            entries: &[
                ent(
                    0,
                    S::VERTEX_FRAGMENT,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<BakeU>() as u64),
                    },
                ),
                ent(1, S::FRAGMENT, filt_smp),
            ],
        });
        let bake_clear_pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("npc imp clear pl"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let bake_targets = [
            Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8UnormSrgb, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL }),
        ];
        let bake_clear_pipe = dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("npc imp bake clear"),
            layout: Some(&bake_clear_pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_bake_clear"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs_bake_clear"), compilation_options: Default::default(), targets: &bake_targets }),
            multiview_mask: None,
            cache: None,
        });

        let bake_ub = dv.create_buffer(&wgpu::BufferDescriptor {
            label: Some("npc imp bake ub"),
            size: BAKE_STRIDE * MAX_BAKES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bake_g0 = crate::landmap::bind(&dv, &wgpu::BindGroupDescriptor {
            label: Some("npc imp bake g0 bg"),
            layout: &bake_g0_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &bake_ub,
                        offset: 0,
                        size: std::num::NonZeroU64::new(std::mem::size_of::<BakeU>() as u64),
                    }),
                },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&bake_smp) },
            ],
        });

        // Runtime instanced draw & shadow cast bind group layout
        let imp_g0_layout = dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("npc imp runtime g0"),
            entries: &[
                ent(0, S::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                ent(1, S::VERTEX_FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }),
                ent(2, S::FRAGMENT, tex2d),
                ent(3, S::FRAGMENT, tex2d),
                ent(4, S::FRAGMENT, filt_smp),
                ent(5, S::FRAGMENT, tex3d),
                ent(6, S::FRAGMENT, tex3d),
                ent(7, S::FRAGMENT, filt_smp),
                ent(8, S::FRAGMENT, tex2d),
                // the close range sun maps (near.rs): everybody stands in the shadow of trees and of others. (In this group and not in one of
                // its own: with empty groups before it the graphics card hung as soon as a mesh was drawn before a picture)
                ent(9, S::FRAGMENT, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
                ent(10, S::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }),
                ent(11, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
            ],
        });
        let imp_pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("npc imp runtime pl"),
            bind_group_layouts: &[Some(&imp_g0_layout)],
            immediate_size: 0,
        });

        let draw_t = Some(wgpu::ColorTargetState { format: hdr_fmt, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let draw_targets = [draw_t.clone(), draw_t.clone(), draw_t];
        let draw_pipe = dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("npc imp draw"),
            layout: Some(&imp_pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_imp"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(if reverse_z { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: 4, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs_imp"), compilation_options: Default::default(), targets: &draw_targets }),
            multiview_mask: None,
            cache: None,
        });

        let lod = Lod::new(gpu, d, &sm, &imp_g0_layout, &bake_g0_layout, tex_layout, &cage_corners, &cage_tris, &draw_targets, &bake_targets, reverse_z);

        let sun_pipe = dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("npc imp sun"),
            layout: Some(&imp_pl),
            vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_imp_sun"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &sm, entry_point: Some("fs_imp_sun"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });

        let inst_buf = dv.create_buffer(&wgpu::BufferDescriptor {
            label: Some("npc imp insts"),
            size: (MAX_SLOTS * std::mem::size_of::<ImpInst>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let imp_ub = dv.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("npc imp ub"),
            contents: bytemuck::bytes_of(&ImpG::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sun_ub = [0, 1].map(|i| {
            dv.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(if i == 0 { "npc imp sun ub 0" } else { "npc imp sun ub 1" }),
                contents: bytemuck::bytes_of(&ImpG::default()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        });
        let bv = blank_day.views();
        // (the shadow passes draw into the very maps the people are lit from: they get an empty one)
        let none = dv.create_texture(&wgpu::TextureDescriptor { label: Some("no shade"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 3 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Depth32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
        let shade = (
            none.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() }),
            dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("no shade"), contents: &[0u8; 256], usage: wgpu::BufferUsages::UNIFORM }),
            dv.create_sampler(&wgpu::SamplerDescriptor { label: Some("people: shade"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() }),
        );
        let make_bg = |label: &str, ub: &wgpu::Buffer, v: &daylight::Views<'_>| {
            crate::landmap::bind(&dv, &wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &imp_g0_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: inst_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&atlas_a_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&atlas_b_view) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&imp_smp) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(v.up) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(v.down) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(v.samp) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(v.land) },
                    wgpu::BindGroupEntry { binding: 9, resource: shade.1.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&shade.0) },
                    wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::Sampler(&shade.2) },
                ],
            })
        };
        let sun_bg = [make_bg("npc imp sun bg 0", &sun_ub[0], &bv), make_bg("npc imp sun bg 1", &sun_ub[1], &bv)];

        Self {
            lod,
            atlas_a_view,
            atlas_b_view,
            bake_depth_view,
            bake_clear_pipe,
            bake_ub,
            bake_g0,
            draw_pipe,
            sun_pipe,
            imp_g0_layout,
            imp_smp,
            inst_buf,
            imp_ub,
            imp_bg: None,
            imp_bg_has_world: false,
            sun_ub,
            sun_bg,
            last_g: ImpG::default(),
            count: 0,
            shade,
            shaded: false,
        }
    }

    pub fn active_count(&self) -> u32 {
        self.count
    }

    // the shadows of trees, stones and people (near.rs)
    pub fn shade_from(&mut self, sun: &wgpu::TextureView, ub: &wgpu::Buffer) {
        if !self.shaded {
            (self.shade.0, self.shade.1) = (sun.clone(), ub.clone());
            (self.shaded, self.imp_bg) = (true, None);
        }
    }

    // is anybody to be drawn, as a mesh or as a picture?
    pub fn any(&self) -> bool {
        self.count > 0 || self.lod.shown() > 0
    }

    // Bake up to MAX_BAKES tiles in ONE render pass using dynamic uniform offsets + per-tile viewport/scissor.
    pub fn bake_batch(&mut self, gpu: &Gpu, e: &mut wgpu::CommandEncoder, jobs: &[BakeJob]) {
        if jobs.is_empty() {
            return;
        }
        let n_jobs = jobs.len().min(MAX_BAKES);
        let q = &gpu.queue;

        let mut ub_bytes = [0u8; MAX_BAKES * BAKE_STRIDE as usize];
        for (i, job) in jobs.iter().take(n_jobs).enumerate() {
            let off = i * BAKE_STRIDE as usize;
            let bytes = bytemuck::bytes_of(&job.u);
            ub_bytes[off..off + bytes.len()].copy_from_slice(bytes);
        }
        q.write_buffer(&self.bake_ub, 0, &ub_bytes[..n_jobs * BAKE_STRIDE as usize]);

        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("npc impostor bake"),
            color_attachments: &[
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.atlas_a_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                }),
                Some(wgpu::RenderPassColorAttachment {
                    view: &self.atlas_b_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                }),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.bake_depth_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        debug_assert!(ATLAS_GRID == 16);
        // 1) Clear all disjoint 128x128 tiles with a single pipeline bind
        p.set_pipeline(&self.bake_clear_pipe);
        for job in jobs.iter().take(n_jobs) {
            let tx = (job.tile & (ATLAS_GRID - 1)) * TILE_PX;
            let ty = (job.tile >> 4) * TILE_PX;
            p.set_viewport(tx as f32, ty as f32, TILE_PX as f32, TILE_PX as f32, 0.0, 1.0);
            p.set_scissor_rect(tx, ty, TILE_PX, TILE_PX);
            p.draw(0..3, 0..1);
        }
        // 2) Draw all bodies then hair/eyes with single pipeline and body index buffer binds
        self.lod.pictures(&mut p, &self.bake_g0, &jobs[..n_jobs], BAKE_STRIDE as u32, ATLAS_GRID, TILE_PX);
    }

    pub fn update_frame(
        &mut self,
        gpu: &Gpu,
        g: ImpG,
        insts: &[ImpInst],
        world_views: Option<&daylight::Views<'_>>,
        blank_day: &daylight::Blank,
    ) {
        let n = insts.len().min(MAX_SLOTS);
        self.count = n as u32;
        self.last_g = g;
        if !self.any() {
            return;
        }
        gpu.queue.write_buffer(&self.imp_ub, 0, bytemuck::bytes_of(&g));
        if n > 0 {
            gpu.queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&insts[..n]));
        }

        let want_world = world_views.is_some();
        if self.imp_bg.is_none() || self.imp_bg_has_world != want_world {
            let bv = blank_day.views();
            let v = world_views.unwrap_or(&bv);
            self.imp_bg = Some(crate::landmap::bind(&gpu.device, &wgpu::BindGroupDescriptor {
                label: Some("npc imp runtime bg"),
                layout: &self.imp_g0_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.imp_ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: self.inst_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&self.atlas_a_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.atlas_b_view) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.imp_smp) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(v.up) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(v.down) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(v.samp) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(v.land) },
                    wgpu::BindGroupEntry { binding: 9, resource: self.shade.1.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&self.shade.0) },
                    wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::Sampler(&self.shade.2) },
                ],
            }));
            self.imp_bg_has_world = want_world;
        }
    }

    pub fn clear_active(&mut self) {
        self.count = 0;
        self.lod.forget();
    }

    // Draw ALL active crowd impostors in ONE instanced call inside Studio's 4x MSAA MRT pass!
    pub fn draw_in_pass<'a>(&'a self, p: &mut wgpu::RenderPass<'a>) {
        let Some(bg) = &self.imp_bg else { return };
        self.lod.draw(p, bg);
        if self.count == 0 {
            return;
        }
        p.set_pipeline(&self.draw_pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..6, 0..self.count);
    }

    // Cast alpha-tested shadows for ALL active crowd impostors in ONE instanced draw call!
    pub fn cast_shadow(
        &self,
        gpu: &Gpu,
        e: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        layer: usize,
        light_vp: Mat4,
    ) {
        if !self.any() {
            return;
        }
        let layer = layer.min(1);
        let mut sg = self.last_g;
        sg.sun_vp = light_vp.to_cols_array_2d();
        gpu.queue.write_buffer(&self.sun_ub[layer], 0, bytemuck::bytes_of(&sg));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("npc imp cast near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.lod.cast(&mut p, &self.sun_bg[layer]);
        if self.count > 0 {
            p.set_pipeline(&self.sun_pipe);
            p.set_bind_group(0, &self.sun_bg[layer], &[]);
            p.draw(0..6, 0..self.count);
        }
    }
}

#[cfg(test)]
mod hand_over_tests {
    // Somebody drawn in full (cloth.wgsl) and as a mesh or picture (npc_imp.wgsl) wears the same cloth: what each cloth does to
    // light has to be written the same in both
    #[test]
    fn cloth_is_lit_the_same_near_and_far() {
        let (full, far) = (include_str!("cloth.wgsl"), include_str!("npc_imp.wgsl"));
        let line = |s: &str, name: &str| s.lines().find(|l| l.starts_with(&format!("const {name}:"))).map(str::trim_end).unwrap().to_string();
        for name in ["CLOTH_TURN", "CLOTH_FUZZ", "CLOTH_ROUGH", "CLOTH_SPEC"] {
            assert_eq!(line(full, name), line(far, name));
        }
    }
}
