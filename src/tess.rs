// The ground's triangles (tess.wgsl). The land around the camera is cut into square patches of 16 x 16 cells that lie on fixed places of
// the world, in 13 sizes: cells of 1.6 cm at one's feet, twice as large with every doubling of the distance, 65 m at the horizon. The
// processor says which patch of which size lies where, the card drops what is out of view (tcull) and draws the rest with one call.
// Towards its far side every size turns into the next one (vs_terrain), so there is neither a crack nor a jump where two sizes meet.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Own, Swap, Twin};

pub const BASE: f32 = 0.016; // metres, the smallest cell: TESS in tess.wgsl
pub const SIZES: usize = 13;
const CELLS: i32 = 16; // per side of a patch
const REACH: f32 = 152.0; // a size is used out to this many of its cells: TESS_REACH in tess.wgsl
const CAP: usize = 8192;
#[derive(Clone)]
pub struct Tess {
    patches: wgpu::Buffer,
    ub: wgpu::Buffer,
    vis: wgpu::Buffer,
    args: wgpu::Buffer,
    idx: wgpu::Buffer,
    cull: wgpu::ComputePipeline,
    bg_cull: view::Bound,
    pub draw: wgpu::RenderPipeline,
    bg_draw: view::Bound,
    cast: wgpu::RenderPipeline,
    bg_cast: view::Bound,
    was: std::cell::Cell<[f32; 4]>,
    n: std::cell::Cell<u32>,
    scratch: std::cell::RefCell<(Vec<[i32; 4]>, Vec<(usize, i32, i32)>, Vec<[i32; 4]>)>,
}
impl Tess {
    #[allow(clippy::too_many_arguments)]
    pub fn new(gpu: &Gpu, g: &wgpu::Buffer, site: &site::Site, shore: &shore::Shore, ocean: &ocean::Ocean, relief: &Relief, near: &near::Near, depth: Option<wgpu::DepthStencilState>, ms: wgpu::MultisampleState) -> Tess {
        let d = &gpu.device;
        let m = shader(gpu, "ground mesh", &format!("{}\n{}", GROUND, include_str!("tess.wgsl")));
        let buf = |label, size: usize, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage, mapped_at_creation: false });
        use wgpu::BufferUsages as U;
        let own = |size: usize, usage| d.own_buffer(&wgpu::BufferDescriptor { label: Some("ground patches"), size: size as u64, usage, mapped_at_creation: false });
        let patches = own(CAP * 16, U::STORAGE | U::COPY_DST);
        let ub = own(16, U::UNIFORM | U::COPY_DST);
        let vis = buf("ground patches in view", CAP * 4, U::STORAGE);
        let args = buf("ground mesh", 20, U::STORAGE | U::INDIRECT | U::COPY_DST);
        let mut ix: Vec<u32> = Vec::with_capacity((CELLS * CELLS * 6) as usize);
        for y in 0..CELLS as u32 {
            for x in 0..CELLS as u32 {
                let a = y * (CELLS as u32 + 1) + x;
                let (b, c, e) = (a + 1, a + CELLS as u32 + 1, a + CELLS as u32 + 2);
                ix.extend_from_slice(&[a, b, c, b, e, c]);
            }
        }
        let idx = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ground patch"), contents: bytemuck::cast_slice(&ix), usage: U::INDEX });
        let cull = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("tcull"), layout: None, module: &m, entry_point: Some("tcull"), compilation_options: Default::default(), cache: None });
        let pipe = |label: &str, vs: &str, cull_mode, depth_stencil, multisample| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { cull_mode, ..Default::default() },
                depth_stencil,
                multisample,
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        let draw = pipe("terrain depth", "vs_terrain", None, depth, ms);
        // as a thing that throws shadows only the sides turned away from the sun are drawn: they are dark anyway, and a lit slope then
        // never lies in its own shadow
        let less = wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() };
        let cast = pipe("ground shadow", "vs_nland", Some(wgpu::Face::Back), Some(less), Default::default());
        fn b(binding: u32, x: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: x.as_entire_binding() }
        }
        let rel = wgpu::BindGroupEntry { binding: 74, resource: wgpu::BindingResource::TextureView(&relief.view) };
        let group = |layout: wgpu::BindGroupLayout, e: Vec<wgpu::BindGroupEntry>| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("ground mesh"), layout: &layout, entries: &e });
        let land = [130, 132, 135, 136, 137];
        let bg_cull = group(cull.get_bind_group_layout(0), [&[b(0, g), b(170, &patches), b(172, &ub), b(173, &vis), b(174, &args)][..], &site.entries(&[130, 135, 136])].concat());
        let bg_draw = group(draw.get_bind_group_layout(0), [&[b(0, g), rel, b(75, &relief.ub), b(170, &patches), b(171, &vis), b(172, &ub)][..], &site.entries(&land), &ocean.entries(&[165, 167]), &shore.entries(&[168, 169])].concat());
        let bg_cast = group(cast.get_bind_group_layout(0), [&[b(0, g), b(90, &near.ub)][..], &site.entries(&[135, 136, 137])].concat());
        Tess { patches, ub, vis, args, idx, cull, bg_cull, draw, bg_draw, cast, bg_cast, was: std::cell::Cell::new([f32::NAN; 4]), n: std::cell::Cell::new(0), scratch: std::cell::RefCell::new((Vec::with_capacity(5000), Vec::with_capacity(2048), Vec::with_capacity(5000))) }
    }
    // how far the nearest ground or water is: high up the small sizes are left out
    fn nearest(p: Vec3) -> f32 {
        static RING: std::sync::OnceLock<[(f32, f32); 16]> = std::sync::OnceLock::new();
        let ring = RING.get_or_init(|| {
            std::array::from_fn(|k| {
                let (s, c) = (k as f32 * (std::f32::consts::TAU / 16.0)).sin_cos();
                (c, s)
            })
        });
        let up = |x: f32, z: f32| {
            let (h, w) = world::land_abs(x as f64, z as f64);
            (p.y - h.max(w)).max(0.0)
        };
        let h = up(p.x, p.z);
        let mut d2 = h * h;
        if h > 3.0 {
            for (k, &(ca, sa)) in ring.iter().enumerate() {
                let r = h * if k & 1 == 0 { 0.4 } else { 0.85 };
                let u = up(p.x + r * ca, p.z + r * sa);
                d2 = d2.min(r * r + u * u);
            }
        }
        d2.sqrt()
    }
    // which patches there are, and which of them are in view. fine: the small sizes are wanted
    pub fn pick(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, fine: bool) {
        let now = [pos.x, pos.y, pos.z, fine as u32 as f32];
        if self.was.replace(now) != now {
            static TABLES: std::sync::OnceLock<([f32; SIZES], [f32; SIZES])> = std::sync::OnceLock::new();
            let (reach_cell, patch_s) = TABLES.get_or_init(|| {
                let rc = std::array::from_fn(|l| REACH * BASE * (1u32 << l) as f32);
                let ps = std::array::from_fn(|l| BASE * (1u32 << l) as f32 * CELLS as f32);
                (rc, ps)
            });
            let near = Self::nearest(pos) * 0.9;
            let first = (0..SIZES).find(|&l| near < reach_cell[l] && (fine || l >= 5)).unwrap_or(SIZES - 1);
            let away = |l: usize, x: i32, z: i32| {
                let s = patch_s[l];
                let one = |p: f32, t: i32| (t as f32 * s - p).max(p - (t + 1) as f32 * s).max(0.0);
                one(pos.x, x).max(one(pos.z, z))
            };
            let mut scratch = self.scratch.borrow_mut();
            let (list, todo, sorted) = &mut *scratch;
            list.clear();
            todo.clear();
            let top = SIZES - 1;
            let inv_s = 1.0 / patch_s[top];
            let (cx, cz) = ((pos.x * inv_s).floor() as i32, (pos.z * inv_s).floor() as i32);
            let top_reach = reach_cell[top];
            for z in cz - 10..=cz + 10 {
                for x in cx - 10..=cx + 10 {
                    if away(top, x, z) < top_reach {
                        todo.push((top, x, z));
                    }
                }
            }
            while let Some((l, x, z)) = todo.pop() {
                if l > first && away(l, x, z) < reach_cell[l - 1] {
                    let (x2, z2) = (x * 2, z * 2);
                    todo.push((l - 1, x2, z2));
                    todo.push((l - 1, x2 + 1, z2));
                    todo.push((l - 1, x2, z2 + 1));
                    todo.push((l - 1, x2 + 1, z2 + 1));
                } else if list.len() < CAP {
                    list.push([x, z, l as i32, 0]);
                }
            }
            // near before far, so that what is hidden fails the depth test early (O(n) bucket sort by size 0..SIZES)
            let mut counts = [0usize; SIZES];
            for p in list.iter() {
                counts[p[2] as usize] += 1;
            }
            let mut offsets = [0usize; SIZES];
            let mut sum = 0;
            for l in 0..SIZES {
                offsets[l] = sum;
                sum += counts[l];
            }
            sorted.resize(list.len(), [0; 4]);
            for &p in list.iter() {
                let l = p[2] as usize;
                sorted[offsets[l]] = p;
                offsets[l] += 1;
            }
            std::mem::swap(list, sorted);
            self.n.set(list.len() as u32);
            q.write_buffer(&self.patches, 0, bytemuck::cast_slice(list));
            q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&[list.len() as f32, near, first as f32, 0.0]));
        }
        q.write_buffer(&self.args, 0, bytemuck::cast_slice(&[(CELLS * CELLS * 6) as u32, 0, 0, 0, 0]));
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ground patches"), timestamp_writes: None });
        c.set_pipeline(&self.cull);
        c.set_bind_group(0, &self.bg_cull, &[]);
        c.dispatch_workgroups(self.n.get().div_ceil(64), 1, 1);
    }
    pub fn depth(&self, p: &mut wgpu::RenderPass) {
        p.set_pipeline(&self.draw);
        p.set_bind_group(0, &self.bg_draw, &[]);
        p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed_indirect(&self.args, 0);
    }
    // the land as it stands in the sun's way, into close range map k (near.rs)
    pub fn shade(&self, p: &mut wgpu::RenderPass, k: usize) {
        let n = [16u32, 24][k]; // patches per side: side in tess.wgsl vs_nland
        p.set_pipeline(&self.cast);
        p.set_bind_group(0, &self.bg_cast, &[]);
        p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..(CELLS * CELLS * 6) as u32, 0, k as u32 * 4096..k as u32 * 4096 + n * n);
    }
}
impl Twin for Tess {
    fn twin(&self, s: &Swap) -> Tess {
        Tess { patches: self.patches.twin(s), ub: self.ub.twin(s), was: std::cell::Cell::new([f32::NAN; 4]), ..self.clone() }
    }
}
