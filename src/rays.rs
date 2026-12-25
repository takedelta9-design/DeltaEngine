// The world as rays see it. The trees around the camera stand in one structure the graphics card can shoot rays into (rays.wgsl), built
// from the same meshes that are drawn: all the wood, and every leaf card as a square shrunk to the share of it that is leaf, so the
// right amount of light gets past without a texture having to be read along the ray. The sun's shadow is then one ray a pixel towards a
// random point of the sun's disc: sharp at the foot of a tree, soft far from it, and the same whatever detail the tree is drawn at.
// On wherever the card can trace rays (main.rs, init_gpu); `RAYS=0` or the Rays setting turns it off. The frame time it costs in this version has
// not been measured.
use super::*;
use crate::view::{Own, Swap, Twin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub static ON: AtomicBool = AtomicBool::new(false);
// the card can trace rays at all, whatever is set: known once it is opened
pub static CAN: AtomicBool = AtomicBool::new(true);
const N: i32 = 64; // the block of cells whose trees are in the structure: 384 m square
const MAX_CHAR_RT: usize = 8; // Player + up to 6 Hero NPCs + spare dynamic character proxies in TLAS
const CHAR_TAG: u32 = 0x80_0000; // bit 23 of 24-bit Vulkan instanceCustomIndex marks a character hit
pub const LEAF: [f32; 3] = [0.80, 0.55, 0.20]; // a card's side as rays see it: in full leaf, thin, only twigs

// ---------------------------------------------------------------- solid things that are not the walls and roof of a house
// The rays know only what stands in their structure: without this a fence, a porch or a field wall throws no sun shadow with rays on. Whoever
// draws such things tells them here, as boxes and gable prisms; the shadow maps (rays off) have the drawn things themselves and need none of it.
pub const CASTERS: usize = 4096; // the nearest ones are kept
const CAST_REACH: f32 = 160.0; // metres from the middle of the structure; the trees around the camera are built anew every 24 m
/// Who is telling: a new list from one of them replaces its last one.
#[derive(Clone, Copy, Debug)]
pub enum From {
    Shapes, // what sticks out of buildings (build.rs)
    Yards,  // yards.rs
    Fields, // the country between towns
    Other,
}
/// A box, or with `gable` a roof prism whose ridge runs along `along`, standing on `foot`.
#[derive(Clone, Copy)]
pub struct Caster {
    pub at: glam::DVec2, // the middle, x and z of the world
    pub foot: f32,       // the height of its underside, as towns::Solid::foot
    pub high: f32,
    pub along: glam::Vec2, // unit: the way its first half runs
    pub half: glam::Vec2,  // half as long along that way, half as thick across it
    pub gable: bool,
    pub colour: [f32; 3], // linear, for the light it throws back
}
// two eyes are told of the yards and fields round each of them one by one
static CAST: std::sync::Mutex<[[Vec<Caster>; 4]; 2]> = std::sync::Mutex::new([[vec![], vec![], vec![], vec![]], [vec![], vec![], vec![], vec![]]]);
static CAST_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Call when the set changes (a world is loaded, the drawn squares are gathered anew), not every frame: each call has the structure built again.
/// An empty list takes them away.
#[allow(dead_code)] // (the lanes that call it are not in yet)
pub fn cast(from: From, list: Vec<Caster>) {
    let place = if matches!(from, From::Yards | From::Fields) { view::place() } else { 0 };
    CAST.lock().unwrap()[place][from as usize] = list;
    CAST_GEN.fetch_add(1, Ordering::Release);
}
// the instances for them, as towns::rayed gives the houses: shape, how it is turned, stretched and placed, colour
fn casters<'a>(lists: impl IntoIterator<Item = &'a Vec<Caster>>, mid: glam::DVec2) -> Vec<(usize, [f32; 12], u32)> {
    let mut near: Vec<(f32, glam::Vec2, &Caster)> = lists.into_iter().flatten().map(|c| (towns::off(mid, c.at), c)).map(|(d, c)| (d.length() - c.half.length(), d, c)).filter(|n| n.0 < CAST_REACH).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(CASTERS);
    near.iter()
        .map(|&(_, d, c)| {
            let (x, z) = ((mid.x + d.x as f64) as f32, (mid.y + d.y as f64) as f32);
            let (a, b) = (c.along, glam::Vec2::new(-c.along.y, c.along.x));
            let turned = [a.x * c.half.x, 0.0, b.x * c.half.y, x, 0.0, c.high, 0.0, c.foot, a.y * c.half.x, 0.0, b.y * c.half.y, z];
            let colour = c.colour.iter().enumerate().fold(0, |t, (i, v)| t | (((v.max(0.0).sqrt().min(1.0) * 127.0) as u32) << (7 * i)));
            (c.gable as usize, turned, towns::TAG | colour | if c.gable { 0x20_0000 } else { 0 })
        })
        .collect()
}

pub struct Rays {
    pub on: bool,
    blas: Vec<wgpu::Blas>, // three of each tree (LEAF)
    cal: [[f32; 4]; 16],   // when each kind's leaves come and fall (Globals::vaut)
    year: std::cell::Cell<[f32; 4]>,
    anew: std::cell::Cell<u32>, // how often the trees have changed where they stand
    char_blas: Option<wgpu::Blas>,
    homes: Vec<wgpu::Blas>, // a box and a roof (towns.rs)
}
// what rays can hit round an eye
pub struct Around {
    pub tlas: std::cell::RefCell<Option<wgpu::Tlas>>,
    pub char_tlas: std::cell::RefCell<Option<wgpu::Tlas>>,
    stg: wgpu::Buffer,
    busy: std::cell::Cell<bool>,
    ready: Arc<AtomicBool>,
    asked: std::cell::Cell<[i32; 2]>,
    day: std::cell::Cell<f32>, // the day the structure was built for
    anew: std::cell::Cell<u32>,
    pub built: std::cell::Cell<[f32; 4]>, // centre x z of what stands in the structure, half its width, 1 once there is something
    last_chars: std::cell::RefCell<[[f32; 4]; MAX_CHAR_RT]>,
    last_chars_n: std::cell::Cell<usize>,
    tlas_dirty: std::cell::Cell<bool>,
    cast_seen: std::cell::Cell<u32>, // CAST_GEN of what stands in the structure
}
impl Around {
    fn new(tlas: Option<wgpu::Tlas>, char_tlas: Option<wgpu::Tlas>, stg: wgpu::Buffer) -> Around {
        Around {
            tlas: tlas.into(),
            char_tlas: char_tlas.into(),
            stg,
            busy: Default::default(),
            ready: Default::default(),
            asked: std::cell::Cell::new([i32::MAX / 2; 2]),
            day: std::cell::Cell::new(-1.0e4),
            anew: Default::default(),
            built: Default::default(),
            last_chars: std::cell::RefCell::new([[0.0; 4]; MAX_CHAR_RT]),
            last_chars_n: std::cell::Cell::new(0),
            tlas_dirty: std::cell::Cell::new(false),
            cast_seen: std::cell::Cell::new(0),
        }
    }
}
impl Twin for Around {
    fn twin(&self, s: &Swap) -> Around {
        Around::new(self.tlas.borrow().twin(s), self.char_tlas.borrow().twin(s), self.stg.twin(s))
    }
}

/// Low-poly humanoid silhouette proxy (legs + torso + shoulders + head) for real-time RT shadows, reflections & GI.
fn human_proxy_soup() -> (Vec<f32>, Vec<u32>) {
    let mut pos: Vec<f32> = Vec::with_capacity(6 * 8 * 3);
    let mut idx: Vec<u32> = Vec::with_capacity(6 * 36);
    let mut push_box = |cx: f32, cy: f32, cz: f32, hx: f32, hy: f32, hz: f32| {
        let base = (pos.len() / 3) as u32;
        let corners = [
            [cx - hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz - hz],
            [cx + hx, cy + hy, cz - hz], [cx - hx, cy + hy, cz - hz],
            [cx - hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz + hz],
            [cx + hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz + hz],
        ];
        for c in corners {
            pos.extend_from_slice(&c);
        }
        let faces: [[u32; 6]; 6] = [
            [0, 2, 1, 0, 3, 2], [4, 5, 6, 4, 6, 7],
            [0, 1, 5, 0, 5, 4], [2, 3, 7, 2, 7, 6],
            [0, 4, 7, 0, 7, 3], [1, 2, 6, 1, 6, 5],
        ];
        for f in faces {
            for k in f {
                idx.push(base + k);
            }
        }
    };
    // Standing 1.74 m human silhouette centred at feet (y = 0)
    push_box(-0.10, 0.43, 0.0, 0.085, 0.43, 0.09);  // left leg
    push_box( 0.10, 0.43, 0.0, 0.085, 0.43, 0.09);  // right leg
    push_box( 0.00, 1.13, 0.0, 0.19,  0.29, 0.12);  // pelvis + torso
    push_box(-0.24, 1.07, 0.0, 0.065, 0.30, 0.07);  // left arm
    push_box( 0.24, 1.07, 0.0, 0.065, 0.30, 0.07);  // right arm
    push_box( 0.00, 1.59, 0.0, 0.105, 0.13, 0.115); // head
    (pos, idx)
}

// the triangles of one tree for rays: positions alone
pub fn soup(vb: &[u8], ib: &[u8], side: f32) -> (Vec<f32>, Vec<u32>) {
    const S: usize = 48;
    #[inline]
    fn read_pos(vb: &[u8], i: usize) -> Vec3 {
        let o = i * S;
        Vec3::new(
            f32::from_le_bytes([vb[o], vb[o + 1], vb[o + 2], vb[o + 3]]),
            f32::from_le_bytes([vb[o + 4], vb[o + 5], vb[o + 6], vb[o + 7]]),
            f32::from_le_bytes([vb[o + 8], vb[o + 9], vb[o + 10], vb[o + 11]]),
        )
    }
    let leaf = |i: usize| vb[i * S + 47] != 0;
    let nv = vb.len() / S;
    let mut pos = Vec::with_capacity(nv.saturating_mul(2));
    let mut idx = Vec::with_capacity(ib.len() / 4);
    let mut map = vec![u32::MAX; nv];
    for t in ib.chunks_exact(12) {
        let t0 = u32::from_le_bytes([t[0], t[1], t[2], t[3]]) as usize;
        let t1 = u32::from_le_bytes([t[4], t[5], t[6], t[7]]) as usize;
        let t2 = u32::from_le_bytes([t[8], t[9], t[10], t[11]]) as usize;
        if leaf(t0) || leaf(t1) || leaf(t2) {
            continue;
        }
        for i in [t0, t1, t2] {
            if map[i] == u32::MAX {
                map[i] = (pos.len() / 3) as u32;
                let p = read_pos(vb, i);
                pos.extend_from_slice(&[p.x, p.y, p.z]);
            }
            idx.push(map[i]);
        }
    }
    let first = (0..nv).find(|&i| leaf(i)).unwrap_or(nv);
    for c in (first..nv).step_by(9) {
        if c + 9 > nv {
            break;
        }
        let base = (pos.len() / 3) as u32;
        let mid = read_pos(vb, c + 4);
        for k in [0, 2, 6, 8] {
            pos.extend_from_slice(&(mid + (read_pos(vb, c + k) - mid) * side).to_array());
        }
        idx.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    (pos, idx)
}
impl Rays {
    pub fn new(gpu: &Gpu, trees: &[(Vec<f32>, Vec<u32>)], cal: [[f32; 4]; 16], year: [f32; 4]) -> (Rays, Around) {
        let d = &gpu.device;
        let on = ON.load(Ordering::Relaxed);
        let mut e = d.create_command_encoder(&Default::default());
        let mut blas = Vec::new();
        let mut char_blas = None;
        let mut homes = Vec::new();
        let mut tlas = None;
        let mut char_tlas = None;
        if on {
            let world = d.own_rays((N * N) as u32 + 2 * towns::RAYED as u32 + CASTERS as u32, wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE);
            let char_world = d.own_rays(MAX_CHAR_RT as u32, wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD);
            let mut keep = Vec::with_capacity(trees.len());
            blas.reserve(trees.len());
            for (pos, idx) in trees {
                let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: (pos.len() / 3) as u32, index_format: Some(wgpu::IndexFormat::Uint32), index_count: Some(idx.len() as u32), flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE };
                let b = d.create_blas(
                    &wgpu::CreateBlasDescriptor { label: Some("tree for rays"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
                    wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
                );
                let vb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ray vb"), contents: bytemuck::cast_slice(pos), usage: wgpu::BufferUsages::BLAS_INPUT });
                let ib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ray ib"), contents: bytemuck::cast_slice(idx), usage: wgpu::BufferUsages::BLAS_INPUT });
                keep.push((size, vb, ib));
                blas.push(b);
            }
            // Dynamic character proxy BLAS
            let (cpos, cidx) = human_proxy_soup();
            let csize = wgpu::BlasTriangleGeometrySizeDescriptor {
                vertex_format: wgpu::VertexFormat::Float32x3,
                vertex_count: (cpos.len() / 3) as u32,
                index_format: Some(wgpu::IndexFormat::Uint32),
                index_count: Some(cidx.len() as u32),
                flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
            };
            let cb = d.create_blas(
                &wgpu::CreateBlasDescriptor { label: Some("char proxy for rays"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
                wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![csize.clone()] },
            );
            let cvb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("char ray vb"), contents: bytemuck::cast_slice(&cpos), usage: wgpu::BufferUsages::BLAS_INPUT });
            let cib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("char ray ib"), contents: bytemuck::cast_slice(&cidx), usage: wgpu::BufferUsages::BLAS_INPUT });
            let mut home_keep = Vec::new();
            for (pos, idx) in towns::shapes() {
                let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: (pos.len() / 3) as u32, index_format: Some(wgpu::IndexFormat::Uint32), index_count: Some(idx.len() as u32), flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE };
                homes.push(d.create_blas(
                    &wgpu::CreateBlasDescriptor { label: Some("house for rays"), flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
                    wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
                ));
                let vb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("house ray vb"), contents: bytemuck::cast_slice(&pos), usage: wgpu::BufferUsages::BLAS_INPUT });
                let ib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("house ray ib"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::BLAS_INPUT });
                home_keep.push((size, vb, ib));
            }
            let mut entries: Vec<wgpu::BlasBuildEntry> = Vec::with_capacity(blas.len() + 3);
            for (b, (size, vb, ib)) in blas.iter().zip(&keep).chain(homes.iter().zip(&home_keep)) {
                entries.push(wgpu::BlasBuildEntry {
                    blas: b,
                    geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size, vertex_buffer: vb, first_vertex: 0, vertex_stride: 12, index_buffer: Some(ib), first_index: Some(0), transform_buffer: None, transform_buffer_offset: None }]),
                });
            }
            entries.push(wgpu::BlasBuildEntry {
                blas: &cb,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                    size: &csize,
                    vertex_buffer: &cvb,
                    first_vertex: 0,
                    vertex_stride: 12,
                    index_buffer: Some(&cib),
                    first_index: Some(0),
                    transform_buffer: None,
                    transform_buffer_offset: None,
                }]),
            });
            e.build_acceleration_structures(entries.iter(), [&world, &char_world]);
            gpu.queue.submit(Some(e.finish()));
            char_blas = Some(cb);
            tlas = Some(world);
            char_tlas = Some(char_world);
        }
        let stg = d.own_buffer(&wgpu::BufferDescriptor { label: Some("trees for rays"), size: (N * N) as u64 * 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let around = Around::new(tlas, char_tlas, stg);
        around.day.set(year[0]);
        (Rays { on, blas, cal, year: std::cell::Cell::new(year), anew: Default::default(), char_blas, homes }, around)
    }
    // the trees have changed where they stand: built anew at the next chance
    pub fn stale(&self) {
        self.anew.set(self.anew.get() + 1);
    }
    // Keeps the structure around the camera: when it has walked 24 m the trees of the block around it are read back from the card, and
    // when they have arrived (a frame or two later) the structure is rebuilt. `now`: wait for it, for a still or after a jump.
    pub fn update(&self, a: &Around, gpu: &Gpu, inst: &wgpu::Buffer, pos: Vec3, year: [f32; 4], now: bool) {
        if !self.on {
            return;
        }
        self.year.set(year);
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        if a.busy.get() {
            if !a.ready.load(Ordering::Acquire) {
                if !now {
                    return;
                }
                wait(gpu);
            }
            self.finish(a, gpu, !now);
        }
        let c = [(pos.x / CELL).floor() as i32 - N / 2, (pos.z / CELL).floor() as i32 - N / 2];
        let b = a.asked.get();
        let far = (c[0] - b[0]).abs().max((c[1] - b[1]).abs());
        // in spring and autumn the crowns change from week to week
        if far < 4 && a.anew.get() == self.anew.get() && (a.day.get() - year[0]).abs() < 3.0 && a.cast_seen.get() == CAST_GEN.load(Ordering::Acquire) {
            return;
        }
        a.cast_seen.set(CAST_GEN.load(Ordering::Acquire));
        a.day.set(year[0]);
        a.anew.set(self.anew.get());
        let mut e = gpu.device.create_command_encoder(&Default::default());
        let g = GRID as i32;
        for j in 0..N {
            let row = (c[1] + j).rem_euclid(g) as u64 * GRID as u64;
            let x0 = c[0].rem_euclid(g);
            let n0 = N.min(g - x0);
            e.copy_buffer_to_buffer(inst, (row + x0 as u64) * 16, &a.stg, (j * N) as u64 * 16, n0 as u64 * 16);
            if n0 < N {
                e.copy_buffer_to_buffer(inst, row * 16, &a.stg, (j * N + n0) as u64 * 16, (N - n0) as u64 * 16);
            }
        }
        gpu.queue.submit(Some(e.finish()));
        a.asked.set(c);
        a.busy.set(true);
        a.ready.store(false, Ordering::Release);
        let flag = a.ready.clone();
        a.stg.slice(..).map_async(wgpu::MapMode::Read, move |_| flag.store(true, Ordering::Release));
        if now || far > 16 {
            wait(gpu);
            self.finish(a, gpu, false);
        }
    }

    /// Updates dynamic Player & Hero NPC silhouette proxies in the TLAS for real-time RT reflections, GI & shadows.
    /// `chars`: slice of `[x, y_feet, z, yaw_rad]` (up to `MAX_CHAR_RT`).
    pub fn update_characters(&self, a: &Around, gpu: &Gpu, chars: &[[f32; 4]]) {
        if !self.on {
            return;
        }
        let mut e = gpu.device.create_command_encoder(&Default::default());
        if self.update_characters_into(a, &mut e, chars) {
            gpu.queue.submit(Some(e.finish()));
        }
    }

    // how many of its leaves a tree has today: leaf_year in common.wgsl
    fn leaves(&self, v: usize, tint: f32, y: f32) -> f32 {
        let (c, g) = (self.cal[v][3], self.year.get());
        if c < 1.0 {
            return 1.0;
        }
        let late = (y - g[2]) * 0.026 - g[1] + (tint - 0.5) * 14.0;
        let (out, fall) = (c % 1000.0 + late, (c / 1000.0).floor() - late);
        let s = |a: f32, b: f32| { let t = ((g[0] - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        s(out - 3.0, out + 16.0) * (1.0 - s(fall - 8.0, fall + 20.0))
    }
    /// Records a dynamic character proxy TLAS rebuild (and/or deferred static tree TLAS rebuild) into `e`.
    /// Returns `true` if a rebuild command was recorded.
    pub fn update_characters_into(&self, a: &Around, e: &mut wgpu::CommandEncoder, chars: &[[f32; 4]]) -> bool {
        if !self.on {
            return false;
        }
        let Some(cblas) = self.char_blas.as_ref() else { return false };
        let take = chars.len().min(MAX_CHAR_RT);
        let dirty_trees = a.tlas_dirty.take();
        // Skip TLAS rebuild if trees are clean and characters haven't moved meaningfully
        let chars_changed = {
            let prev = a.last_chars.borrow();
            let prev_n = a.last_chars_n.get();
            !(prev_n == take
                && prev[..prev_n].iter().zip(&chars[..take]).all(|(a, b)| {
                    let dyaw = (a[3] - b[3]).rem_euclid(std::f32::consts::TAU);
                    (a[0] - b[0]).abs() < 0.04
                        && (a[1] - b[1]).abs() < 0.04
                        && (a[2] - b[2]).abs() < 0.04
                        && (dyaw < 0.04 || dyaw > std::f32::consts::TAU - 0.04)
                }))
        };
        if !dirty_trees && !chars_changed {
            return false;
        }
        let mut built = false;
        if chars_changed {
            let mut cguard = a.char_tlas.borrow_mut();
            if let Some(ctlas) = cguard.as_mut() {
                a.last_chars.borrow_mut()[..take].copy_from_slice(&chars[..take]);
                a.last_chars_n.set(take);
                for i in 0..MAX_CHAR_RT {
                    ctlas[i] = if i < take {
                        let c = chars[i];
                        let (s, cs) = c[3].sin_cos();
                        Some(wgpu::TlasInstance::new(
                            cblas,
                            [cs, 0.0, s, c[0], 0.0, 1.0, 0.0, c[1], -s, 0.0, cs, c[2]],
                            CHAR_TAG | (i as u32),
                            0x02, // mask bit 1: characters (sun/refl/gi rays can include or exclude self-shadow via mask)
                        ))
                    } else {
                        None
                    };
                }
                if dirty_trees {
                    let tguard = a.tlas.borrow();
                    if let Some(tlas) = tguard.as_ref() {
                        e.build_acceleration_structures(std::iter::empty(), [tlas, &*ctlas]);
                    } else {
                        a.tlas_dirty.set(true);
                        e.build_acceleration_structures(std::iter::empty(), [&*ctlas]);
                    }
                } else {
                    e.build_acceleration_structures(std::iter::empty(), [&*ctlas]);
                }
                built = true;
            } else if dirty_trees {
                a.tlas_dirty.set(true);
            }
        } else if dirty_trees {
            let tguard = a.tlas.borrow();
            if let Some(tlas) = tguard.as_ref() {
                e.build_acceleration_structures(std::iter::empty(), [tlas]);
                built = true;
            } else {
                a.tlas_dirty.set(true);
            }
        }
        built
    }

    fn finish(&self, a: &Around, gpu: &Gpu, defer: bool) {
        let mut guard = a.tlas.borrow_mut();
        let Some(tlas) = guard.as_mut() else { return };
        {
            let data = a.stg.slice(..).get_mapped_range().unwrap();
            let trees: &[[u32; 4]] = bytemuck::cast_slice(&data);
            const SCALE_STEP: f32 = 1.15 / 127.0;
            const YAW_STEP: f32 = std::f32::consts::TAU / 4096.0;
            for (k, t) in trees.iter().enumerate() {
                let (x, y, z, w) = (f32::from_bits(t[0]), f32::from_bits(t[1]), f32::from_bits(t[2]), t[3]);
                let v = (w & 15) as usize;
                let tint9 = (w >> 23) & 511;
                tlas[k] = if y < -1.0e6 || v * 3 + 2 >= self.blas.len() {
                    None
                } else {
                    let sc = 0.40 + ((w >> 4) & 127) as f32 * SCALE_STEP; // i_scale
                    let (s, c) = (((w >> 11) & 4095) as f32 * YAW_STEP).sin_cos();
                    // Pack variant (4 bits) + tint (9 bits) into 24-bit instance_custom_data for RT GI & Reflections!
                    let custom = (v as u32) | (tint9 << 4);
                    let full = self.leaves(v, tint9 as f32 / 511.0, y);
                    let l = if full > 0.72 { 0 } else if full > 0.25 { 1 } else { 2 };
                    Some(wgpu::TlasInstance::new(&self.blas[v * 3 + l], [c * sc, 0.0, s * sc, x, 0.0, sc, 0.0, y, -s * sc, 0.0, c * sc, z], custom, 0x01))
                };
            }
        }
        a.stg.unmap();
        // the houses and bridges of the same square
        let c = a.asked.get();
        let mid = glam::DVec2::new(c[0] as f64 + N as f64 * 0.5, c[1] as f64 + N as f64 * 0.5) * CELL as f64;
        let l = towns::rayed(mid, N as f32 * CELL * 0.6, self.year.get()[0]);
        for k in 0..2 * towns::RAYED {
            tlas[(N * N) as usize + k] = l.get(k).map(|h| wgpu::TlasInstance::new(&self.homes[h.0], h.1, h.2, 0x01));
        }
        // ... and what else was said to stand there
        let l = CAST.lock().unwrap();
        let mine = |k: usize| &l[if k == From::Yards as usize || k == From::Fields as usize { view::place() } else { 0 }][k];
        let l = casters((0..4).map(mine), mid);
        for k in 0..CASTERS {
            tlas[(N * N) as usize + 2 * towns::RAYED + k] = l.get(k).map(|h| wgpu::TlasInstance::new(&self.homes[h.0], h.1, h.2, 0x01));
        }
        if defer {
            drop(guard);
            a.tlas_dirty.set(true);
        } else {
            let mut e = gpu.device.create_command_encoder(&Default::default());
            e.build_acceleration_structures(std::iter::empty(), [&*tlas]);
            drop(guard);
            gpu.queue.submit(Some(e.finish()));
            a.tlas_dirty.set(false);
        }
        a.busy.set(false);
        let c = a.asked.get();
        let half = N as f32 * CELL * 0.5;
        a.built.set([c[0] as f32 * CELL + half, c[1] as f32 * CELL + half, half, 1.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec2, Vec2};
    fn one(x: f64, gable: bool) -> Caster {
        Caster { at: DVec2::new(x, 20.0), foot: 5.0, high: 2.0, along: Vec2::Y, half: Vec2::new(3.0, 0.25), gable, colour: [0.25; 3] }
    }
    // a wall that runs along z stands where it was said to, the nearest come first, what is far off is left out
    #[test]
    fn casters_stand_where_said() {
        let lists = [vec![one(40.0, false), one(1000.0, false)], vec![one(10.0, true)]];
        let o = casters(&lists, DVec2::new(0.0, 20.0));
        assert_eq!(o.len(), 2);
        assert_eq!((o[0].0, o[1].0), (1, 0));
        assert_eq!(o[1].1, [0.0, 0.0, -0.25, 40.0, 0.0, 2.0, 0.0, 5.0, 3.0, 0.0, 0.0, 20.0]);
        assert_eq!(o[1].2, towns::TAG | 63 | 63 << 7 | 63 << 14);
        assert_eq!(o[0].2, o[1].2 | 0x20_0000);
        let many = [(0..CASTERS + 100).map(|i| one(i as f64 * 0.01, false)).collect()];
        assert_eq!(casters(&many, DVec2::ZERO).len(), CASTERS);
    }
    // rays on the software card really meet what was said to stand there, and pass beside it
    #[test]
    fn casters_are_hit() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let ask = wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() };
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&ask)) else { return println!("SKIPPED: no software card") };
        if !adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            return println!("SKIPPED: the software card traces no rays");
        }
        let al = adapter.limits();
        let mut limits = wgpu::Limits::default().using_minimum_supported_acceleration_structure_values();
        limits.max_acceleration_structures_per_shader_stage = al.max_acceleration_structures_per_shader_stage;
        let desc = wgpu::DeviceDescriptor { required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY, required_limits: limits, experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() }, ..Default::default() };
        let (d, q) = pollster::block_on(adapter.request_device(&desc)).expect("device");
        let mut e = d.create_command_encoder(&Default::default());
        let mut blas = vec![];
        let mut keep = vec![];
        for (pos, idx) in towns::shapes() {
            let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: (pos.len() / 3) as u32, index_format: Some(wgpu::IndexFormat::Uint32), index_count: Some(idx.len() as u32), flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE };
            blas.push(d.create_blas(&wgpu::CreateBlasDescriptor { label: None, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] }));
            let vb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&pos), usage: wgpu::BufferUsages::BLAS_INPUT });
            let ib = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::BLAS_INPUT });
            keep.push((size, vb, ib));
        }
        let mut tlas = d.create_tlas(&wgpu::CreateTlasDescriptor { label: None, max_instances: 4, flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
        // a wall along z at x = 40, and a roof along z at x = 10, both from 5 m to 7 m up
        let lists = [vec![one(40.0, false)], vec![one(10.0, true)]];
        for (k, h) in casters(&lists, DVec2::new(0.0, 20.0)).iter().enumerate() {
            tlas[k] = Some(wgpu::TlasInstance::new(&blas[h.0], h.1, h.2, 0xff));
        }
        let entries: Vec<_> = blas.iter().zip(&keep).map(|(b, (size, vb, ib))| wgpu::BlasBuildEntry { blas: b, geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size, vertex_buffer: vb, first_vertex: 0, vertex_stride: 12, index_buffer: Some(ib), first_index: Some(0), transform_buffer: None, transform_buffer_offset: None }]) }).collect();
        e.build_acceleration_structures(entries.iter(), [&tlas]);
        // rays along +x: from where, and whether something is met
        let rays: [([f32; 4], bool); 6] = [
            ([30.0, 6.0, 20.0, 0.0], true),   // the wall
            ([30.0, 6.0, 22.9, 0.0], true),   // near its end
            ([30.0, 6.0, 23.2, 0.0], false),  // past its end
            ([30.0, 7.2, 20.0, 0.0], false),  // over it
            ([8.0, 5.5, 20.0, 0.0], true),    // the low part of the roof
            ([8.0, 7.2, 20.0, 0.0], false),   // over its ridge
        ];
        let from: Vec<[f32; 4]> = rays.iter().map(|r| r.0).collect();
        let src = "enable wgpu_ray_query;
@group(0) @binding(0) var tl: acceleration_structure;
@group(0) @binding(1) var<storage, read> orig: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> hit: array<u32>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    var rq: ray_query;
    rayQueryInitialize(&rq, tl, RayDesc(0x4u, 0xffu, 0.01, 4.0 + select(0.0, 8.0, orig[id.x].x > 20.0), orig[id.x].xyz, vec3<f32>(1.0, 0.0, 0.0)));
    while (rayQueryProceed(&rq)) {}
    hit[id.x] = u32(rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE);
}";
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.into()) });
        let p = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &m, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
        let fb = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&from), usage: wgpu::BufferUsages::STORAGE });
        let out = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 24, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let back = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 24, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: tlas.as_binding() }, wgpu::BindGroupEntry { binding: 1, resource: fb.as_entire_binding() }, wgpu::BindGroupEntry { binding: 2, resource: out.as_entire_binding() }] });
        {
            let mut c = e.begin_compute_pass(&Default::default());
            c.set_pipeline(&p);
            c.set_bind_group(0, &bg, &[]);
            c.dispatch_workgroups(6, 1, 1);
        }
        e.copy_buffer_to_buffer(&out, 0, &back, 0, 24);
        q.submit(Some(e.finish()));
        back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let got: Vec<bool> = bytemuck::cast_slice::<u8, u32>(&back.slice(..).get_mapped_range().unwrap()).iter().map(|&v| v != 0).collect();
        assert_eq!(got, rays.map(|r| r.1));
    }
}
