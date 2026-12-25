// The close range maps (near_sun, near_grass and near_sky in common.wgsl): three sun maps, finer than the cascades, and a map of the sky
// that things on the ground hide. Layer 0 and 1 hold debris, plants, trunks and branches; layer 2 holds grass, which only shades the ground.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

const NRES: u32 = 2048; // sun maps
const HRES: u32 = 1024; // maps of hidden sky
pub const R: [f32; 3] = [18.0, 64.0, 14.0]; // half width of the sun maps in metres
const TREES: u32 = 256; // trees per variant in a map (as in neartree.wgsl)
#[derive(Clone)]
pub struct Near {
    pub sun: wgpu::TextureView,
    pub sky: wgpu::TextureView,
    pub ub: wgpu::Buffer,
    pub hgt: wgpu::TextureView,
    sun_l: Vec<wgpu::TextureView>,
    sky_l: Vec<wgpu::TextureView>,
    hgt_l: Vec<wgpu::TextureView>,
    sun_t: wgpu::Texture,
    still: wgpu::Texture, // of layer 0 and 1 what does not move by itself: people, birds and (in layer 0) plants are drawn anew over a copy of it
    key: std::cell::Cell<[[f32; 7]; 2]>, // what it was drawn for
    age: std::cell::Cell<[u32; 2]>,      // and how many pictures ago
    moves: std::cell::Cell<f32>, // Props::moves when the wide map was drawn
    sky_key: std::cell::Cell<[[f32; 8]; 2]>, // what the maps of hidden sky were drawn for
    empty_cleared: std::cell::Cell<[bool; 2]>,
}
pub struct Scene<'a> {
    pub cam: &'a Cam,
    pub sun: Vec3,
    pub gen: f32,
    pub debris: f32,
    pub flora: Option<&'a flora::Flora>,
    pub fresh: bool, // draw all of it even if nothing has changed
    pub always: bool, // somebody walks or flies in the wide map: it needs a clean start
    pub built: &'a dyn Fn(&mut wgpu::CommandEncoder, &wgpu::TextureView, usize, Mat4), // draws houses into a layer
    pub trees: bool,
    pub props: Option<&'a props::Props>,
    pub land: &'a tess::Tess,
    pub grass: Option<&'a wgpu::Buffer>, // its indirect draws: clumps with half the blades, blades
}
impl Twin for Near {
    fn twin(&self, s: &Swap) -> Near {
        Near {
            sun: self.sun.twin(s),
            sky: self.sky.twin(s),
            ub: self.ub.twin(s),
            hgt: self.hgt.twin(s),
            sun_l: self.sun_l.twin(s),
            sky_l: self.sky_l.twin(s),
            hgt_l: self.hgt_l.twin(s),
            sun_t: self.sun_t.twin(s),
            still: self.still.twin(s),
            key: Default::default(),
            age: Default::default(),
            moves: Default::default(),
            sky_key: Default::default(),
            empty_cleared: Default::default(),
        }
    }
}
impl Near {
    pub fn new(gpu: &Gpu) -> Near {
        let d = &gpu.device;
        let mk = |label, n: u32, layers: u32, format, more| {
            let t = d.own_texture(Kind::Land, &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | more,
                view_formats: &[],
            });
            let all = t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
            let one: Vec<_> = (0..layers)
                .map(|l| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() }))
                .collect();
            (all, one, t.tex)
        };
        let (copy, none) = (wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST, wgpu::TextureUsages::empty());
        let (sun, sun_l, sun_t) = mk("near sun", NRES, 3, wgpu::TextureFormat::Depth32Float, copy);
        let (_, _, still) = mk("near sun, what stands still", NRES, 2, wgpu::TextureFormat::Depth32Float, copy);
        let (hgt, hgt_l, _) = mk("near heights", HRES, 2, wgpu::TextureFormat::R16Float, none);
        let (sky, sky_l, _) = mk("near sky", HRES, 2, wgpu::TextureFormat::R8Unorm, none);
        let ub = d.own_buffer(&wgpu::BufferDescriptor { label: Some("near maps"), size: 256, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Near { sun, sky, ub, sun_l, sky_l, hgt, hgt_l, sun_t, still, moves: Default::default(), sky_key: Default::default(), key: Default::default(), age: Default::default(), empty_cleared: std::cell::Cell::new([false; 2]) }
    }
    pub fn off(&self, q: &wgpu::Queue) {
        if self.key.replace(Default::default())[1] != [0.0; 7] {
            q.write_buffer(&self.ub, 240, bytemuck::cast_slice(&[0.0f32; 4]));
        }
    }
    // places the maps ahead of the camera; returns which of the first two have to be drawn from the beginning, their sun matrices and middles
    fn aim(&self, q: &wgpu::Queue, s: &Scene) -> ([bool; 2], [Mat4; 2], [[f32; 2]; 2]) {
        let (cam, sun) = (s.cam, s.sun);
        let flat = Vec3::new(cam.fwd.x, 0.0, cam.fwd.z).normalize_or_zero();
        let (rl, mut u) = (Vec3::Y.cross(sun).normalize(), [0.0f32; 64]);
        let ul = sun.cross(rl);
        let mut mats = [Mat4::IDENTITY; 2];
        for (l, r) in R.into_iter().enumerate() {
            let step = [0.5, 6.0, 0.5][l]; // the wide map stays where it is until the camera has moved on a little
            let inv_step = 1.0 / step;
            let at = |v: f32| (v * inv_step).round() * step;
            let (cx, cz) = (at(cam.pos.x + flat.x * r * 0.45), at(cam.pos.z + flat.z * r * 0.45));
            let high = tour::ground_abs(cx as f64, cz as f64).max(0.0);
            // the matrix takes places from the middle of the map; its grid of texels still lies fixed in the world
            let mid = glam::DVec3::new(cx as f64, 0.0, cz as f64);
            let cen = mid + glam::DVec3::new(0.0, high as f64, 0.0);
            let zr = r * 1.6 + 10.0; // as near_range in common.wgsl
            let inv_2zr = 0.5 / zr;
            let inv_r = 1.0 / r;
            let texel = 2.0 * r as f64 / NRES as f64;
            let snap = |a: Vec3| { let a = a.as_dvec3(); ((a.dot(cen) / texel).round() * texel - a.dot(mid)) as f32 };
            let (sx, sy) = (snap(rl), snap(ul));
            let rows = [(rl * inv_r).extend(-sx * inv_r), (ul * inv_r).extend(-sy * inv_r), (-sun * inv_2zr).extend((high * sun.y + zr) * inv_2zr), Vec4::W];
            let m = Mat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose();
            if l < 2 {
                // for people and birds, whose places count from world::org
                let o = world::org();
                mats[l] = m * Mat4::from_translation(Vec3::new((o.x - cx as f64) as f32, 0.0, (o.y - cz as f64) as f32));
            }
            u[l * 16..(l + 1) * 16].copy_from_slice(&m.to_cols_array());
            u[48 + l * 4..48 + (l + 1) * 4].copy_from_slice(&[cx, cz, r * 0.7, r]);
        }
        let key = [0, 1].map(|l| [u[48 + l * 4], u[49 + l * 4], sun.x, sun.y, sun.z, s.gen + 1.0, s.debris]);
        u[60..64].copy_from_slice(&[1.0, s.grass.is_some() as u32 as f32, 0.0, 0.0]);
        q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&u));
        let old = self.key.replace(key);
        (std::array::from_fn(|l| s.fresh || old[l] != key[l]), mats, [[u[48], u[49]], [u[52], u[53]]])
    }
    pub fn sun_layer(&self, k: usize) -> &wgpu::TextureView {
        &self.sun_l[k]
    }
    fn sky_keys(&self, k: usize, new: [f32; 8]) -> [f32; 8] {
        let mut all = self.sky_key.get();
        let old = std::mem::replace(&mut all[k], new);
        self.sky_key.set(all);
        old
    }
    // a sun map as it is before what moves is drawn into it: put away, or taken out again
    fn copy(&self, e: &mut wgpu::CommandEncoder, k: usize, back: bool) {
        let at = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: k as u32 }, aspect: wgpu::TextureAspect::All };
        let (map, still) = (at(&self.sun_t), at(&self.still));
        let (from, to) = if back { (still, map) } else { (map, still) };
        e.copy_texture_to_texture(from, to, wgpu::Extent3d { width: NRES, height: NRES, depth_or_array_layers: 1 });
    }
    // returns whether people have to be drawn into the wide map as well, and the sun's matrices of both
    pub fn draw(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, cast: &Casters, s: &Scene) -> (bool, [Mat4; 2]) {
        let ([mut close, mut wide], mats, mid) = self.aim(q, s);
        let moves = s.props.map_or(0.0, |p| p.moves());
        // things that somebody moved show in it no later than people do
        wide |= s.always && self.moves.get() != moves;
        // (a house that was still being loaded must not be missing for long)
        let mut age = self.age.get().map(|a| a + 1);
        close |= age[0] > 240;
        wide |= age[1] > 240;
        for (a, new) in age.iter_mut().zip([close, wide]) {
            if new { *a = 0 }
        }
        self.age.set(age);
        if wide {
            self.moves.set(moves);
        }
        let color = |view, c| Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store } });
        let sun_up = s.sun.y > -0.01;
        if sun_up {
            if let Some(args) = s.grass {
                q.write_buffer(&cast.grass_args, 0, bytemuck::cast_slice(&[108u32, 0, 0, 0, 36, 0, 0, 0]));
                for o in [4, 20] {
                    e.copy_buffer_to_buffer(args, o, &cast.grass_args, o, 4);
                }
            }
        }
        for k in 0..3 {
            if k == 1 && !wide {
                if s.always && sun_up {
                    self.copy(e, 1, true);
                }
                continue;
            }
            // The sky that things hide does not know the sun and stays as it is until the map moves on, the things change, or the eye comes much
            // closer (small things are left out from afar)
            let sky = if k < 2 {
                let c = s.cam.pos;
                let near = |v: f32| (v * 0.5).round();
                let key = if s.props.is_none() { [0.0; 8] } else { [mid[k][0], mid[k][1], s.gen + 1.0, s.debris, moves, near(c.x), near(c.y), near(c.z)] };
                self.sky_keys(k, key) != key || s.fresh
            } else {
                false
            };
            if k == 2 && !sun_up {
                continue;
            }
            if k < 2 {
                if let Some(p) = s.props.filter(|_| sun_up || sky) {
                    p.near_pick(q, e, k);
                }
                if let Some(f) = s.flora.filter(|_| sun_up) {
                    f.pick(q, e, k);
                }
                if s.trees && sun_up {
                    cast.pick(q, e, k);
                }
            }
            if sun_up {
                let onto = |e: &mut wgpu::CommandEncoder, clear: bool, show: &dyn Fn(&mut wgpu::RenderPass)| {
                    show(&mut e.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("near sun"),
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.sun_l[k],
                            depth_ops: Some(wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(1.0) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    }))
                };
                if k == 2 {
                    onto(e, true, &|p| if s.grass.is_some() { cast.grass(p) });
                    continue;
                }
                let plants = |p: &mut wgpu::RenderPass| {
                    if let Some(pr) = s.props {
                        pr.near_draw(p, k, false);
                    }
                    if let Some(f) = s.flora {
                        f.draw(p, k);
                    }
                    if s.trees {
                        cast.trees(p, k);
                    }
                };
                // the land and the houses stand still, and so do the plants in the wide map (mesh.wgsl, vs_ntree)
                if [close, wide][k] {
                    onto(e, true, &|p| {
                        s.land.shade(p, k);
                        if k == 1 {
                            plants(p);
                        }
                    });
                    (s.built)(e, &self.sun_l[k], k, mats[k]);
                    self.copy(e, k, false);
                } else {
                    self.copy(e, k, true);
                }
                if k == 0 {
                    onto(e, false, &plants);
                }
            } else if k == 2 {
                continue;
            }
            if s.props.is_some() && !sky {
                continue;
            }
            if s.props.is_none() {
                let mut cl = self.empty_cleared.get();
                if cl[k] {
                    continue;
                }
                cl[k] = true;
                self.empty_cleared.set(cl);
            } else {
                let mut cl = self.empty_cleared.get();
                if cl[k] {
                    cl[k] = false;
                    self.empty_cleared.set(cl);
                }
            }
            for (view, clear, sky) in [(&self.hgt_l[k], wgpu::Color::TRANSPARENT, false), (&self.sky_l[k], wgpu::Color::WHITE, true)] {
                let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("near sky"),
                    color_attachments: &[color(view, clear)],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                match s.props {
                    Some(pr) if sky => pr.near_sky(&mut p, k),
                    Some(pr) => pr.near_draw(&mut p, k, true),
                    None => {}
                }
            }
        }
        (wide || s.always, mats)
    }
}

// What else throws shadows into the maps: the stems of the trees around, wherever the camera looks, and the grass drawn this frame
pub struct Casters {
    pipe_pick: wgpu::ComputePipeline,
    bg_pick: Vec<view::Bound>,
    args: Vec<wgpu::Buffer>,
    bark: Vec<(wgpu::Buffer, wgpu::Buffer, u32)>, // the light meshes: vertices, indices, how many of those are bark
    pick_init: Vec<[u32; 5]>,
    pipe_tree: wgpu::RenderPipeline,
    bg_tree: Vec<view::Bound>,
    pipe_grass: wgpu::RenderPipeline,
    bg_grass: Vec<view::Bound>,
    grass_args: wgpu::Buffer,
}
impl Casters {
    pub fn new(gpu: &Gpu, g: &wgpu::Buffer, inst: &wgpu::Buffer, near: &Near, mesh_mod: &wgpu::ShaderModule, bark: Vec<(wgpu::Buffer, wgpu::Buffer, u32)>, grass_mod: &wgpu::ShaderModule, cells: &wgpu::Buffer, lists: &[wgpu::Buffer]) -> Casters {
        let d = &gpu.device;
        let group = |layout: wgpu::BindGroupLayout, bufs: &[(u32, &wgpu::Buffer)]| {
            let entries: Vec<wgpu::BindGroupEntry> = bufs.iter().map(|(binding, x)| wgpu::BindGroupEntry { binding: *binding, resource: x.as_entire_binding() }).collect();
            landmap::bind(&d, &wgpu::BindGroupDescriptor { label: Some("near casters"), layout: &layout, entries: &entries })
        };
        let m = shader(gpu, "near trees", include_str!("neartree.wgsl"));
        let pipe_pick = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("near trees"), layout: None, module: &m, entry_point: Some("ntree"), compilation_options: Default::default(), cache: None });
        let nv = bark.len() as u32;
        let sto = |size: u64, extra| d.create_buffer(&wgpu::BufferDescriptor { label: Some("near trees"), size, usage: wgpu::BufferUsages::STORAGE | extra, mapped_at_creation: false });
        let uni = |v: [u32; 4]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("near trees"), contents: bytemuck::cast_slice(&v), usage: wgpu::BufferUsages::UNIFORM });
        let args: Vec<_> = (0..2).map(|_| sto(nv as u64 * 20, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST)).collect();
        let found: Vec<_> = (0..2).map(|_| sto((nv * TREES) as u64 * 4, wgpu::BufferUsages::empty())).collect();
        let bg_pick = (0..2).map(|k| group(pipe_pick.get_bind_group_layout(0), &[(0, g), (1, inst), (10, &uni([k as u32, 0, 0, 0])), (83, &found[k]), (84, &args[k]), (90, &near.ub)])).collect();
        let vattrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Unorm8x4];
        let layout = [Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vattrs })];
        let pipe = |module, vs: &str, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        let pipe_tree = pipe(mesh_mod, "vs_ntree", &layout);
        let pipe_grass = pipe(grass_mod, "vs_ngrass", &[]);
        let mut bg_tree = Vec::new();
        for k in 0..2u32 {
            for v in 0..nv {
                bg_tree.push(group(pipe_tree.get_bind_group_layout(0), &[(0, g), (1, inst), (2, &found[k as usize]), (10, &uni([v, k, TREES, 0])), (90, &near.ub)]));
            }
        }
        let bg_grass = lists.iter().map(|l| group(pipe_grass.get_bind_group_layout(0), &[(0, g), (36, cells), (38, l), (90, &near.ub)])).collect();
        let grass_args = d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass shadow args"), size: 32, usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let pick_init = bark.iter().map(|b| [b.2, 0, 0, 0, 0]).collect();
        Casters { pipe_pick, bg_pick, args, bark, pick_init, pipe_tree, bg_tree, pipe_grass, bg_grass, grass_args }
    }
    fn pick(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, k: usize) {
        q.write_buffer(&self.args[k], 0, bytemuck::cast_slice(&self.pick_init));
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("near trees"), timestamp_writes: None });
        p.set_pipeline(&self.pipe_pick);
        p.set_bind_group(0, &self.bg_pick[k], &[]);
        p.dispatch_workgroups(6, 6, 1);
    }
    fn trees(&self, p: &mut wgpu::RenderPass, k: usize) {
        p.set_pipeline(&self.pipe_tree);
        for (v, (vb, ib, _)) in self.bark.iter().enumerate() {
            p.set_bind_group(0, &self.bg_tree[k * self.bark.len() + v], &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed_indirect(&self.args[k], v as u64 * 20);
        }
    }
    fn grass(&self, p: &mut wgpu::RenderPass) {
        p.set_pipeline(&self.pipe_grass);
        for i in 0..2 {
            p.set_bind_group(0, &self.bg_grass[i], &[]);
            p.draw_indirect(&self.grass_args, i as u64 * 16);
        }
    }
}
