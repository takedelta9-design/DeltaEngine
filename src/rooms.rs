// Draws the houses near by with their rooms, doors and furniture (rooms.wgsl), and everything else that things.rs has a model of: what lies about, what
// is held. Farther away a house is the painted box of towns.rs; both use the same paint, so that the change is hard to see.
use super::*;
use crate::houses;
use crate::lamps;
use crate::things;
use glam::{DVec2, Quat, Vec2};
use std::cell::{Cell, RefCell};

pub const MOST: usize = 128; // houses with rooms at a time, in the city homes and businesses
const FAR: f32 = 62.0;
const FURNISHED: f32 = 34.0; // so near the furniture can be seen through the windows
const PARTS: usize = 96_000;
const LEAVES: usize = 6_000;
const THINGS: usize = 6_000;
const INSIDES: usize = 24_000; // what rooms.wgsl lights them by, in fours

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct House {
    at: [f32; 4],
    size: [f32; 4],
    paint: [f32; 4],
    cover: [f32; 4],
    more: [f32; 4],
    open: [u32; 4],
}
pub const HOUSE: usize = std::mem::size_of::<House>();
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Box3 {
    lo: [f32; 3],
    tag: u32,
    hi: [f32; 3],
    house: u32,
    turn: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Inst {
    at: [f32; 4],
    rot: [f32; 4],
    tag: [u16; 4],
}
// something with a model that stands or lies somewhere: its foot. house: the one it is in, and counted from; free: counted from the camera all the same
#[derive(Clone, Copy)]
pub struct Shown {
    pub what: usize,
    pub at: Vec3,
    pub rot: Quat,
    pub house: Option<u32>,
    pub storey: u8,
    pub over: f32, // how high over the ground
    pub free: bool,
}
struct Drawn { what: usize, lod: usize, n: std::ops::Range<u32>, shade: bool }
pub struct Rooms {
    part: wgpu::RenderPipeline,
    bg_part: crate::view::Bound,
    parts: wgpu::Buffer,
    leaves: wgpu::Buffer,
    thing: Option<(wgpu::RenderPipeline, crate::view::Bound, wgpu::RenderPipeline, Vec<crate::view::Bound>)>,
    suns: [wgpu::Buffer; 2],
    mesh: wgpu::Buffer,
    index: wgpu::Buffer,
    inst: wgpu::Buffer,
    // which houses have rooms now, and where their parts lie in the list
    now: RefCell<Vec<(u32, std::ops::Range<u32>)>>,
    high: Cell<[[f32; 2]; 2]>, // how high the eyes are, or the heads of those seen from above: as it counts, and as it was last
    states: RefCell<Vec<u8>>, // of `now`: what of the hour is in the parts buffer
    seen: RefCell<Vec<std::ops::Range<u32>>>,
    n_leaves: Cell<u32>,
    insides: wgpu::Buffer,
    drawn: RefCell<Vec<Drawn>>,
    pub others: [RefCell<Vec<Shown>>; 2], // what the game wants to have shown to each eye (view.rs) besides the furniture: from the camera of its next picture
}
const FULL: u32 = 512;
fn picture(gpu: &Gpu, file: &str, format: wgpu::TextureFormat, n: u32) -> Option<wgpu::TextureView> {
    let data = things::file(file)?;
    let t = tex::blocks(gpu, "things", &data, format, FULL, n, FULL.trailing_zeros() - 1);
    if t.is_none() {
        eprintln!("library/things/{file} does not fit things.txt: run python tools/things.py");
    }
    t
}
// what rooms.wgsl lights the houses near by with (its `insides`), in the order of `houses`
fn inside_light(now: &[(u32, std::ops::Range<u32>)]) -> Vec<[f32; 4]> {
    let Some(t) = towns::get() else { return vec![] };
    let hour = lamps::hour();
    let sun = crate::folk::sun(hour).0;
    let models = things::all();
    let mut out = vec![[0.0f32; 4]; MOST];
    for (i, (k, _)) in now.iter().enumerate() {
        let (Some(inner), Some(m)) = (t.solids[*k as usize].inner, inside::plan_of(*k)) else { continue };
        let first = out.len();
        let rooms = &m.plan.rooms;
        // what stands in each, as a box on its floor. Rugs and what hangs on a wall are no boxes
        let stands: Vec<Vec<[[f32; 4]; 2]>> = (0..rooms.len()).map(|r| m.plan.puts.iter().filter(|p| p.room as usize == r).filter_map(|p| {
            let size = models.get(p.what as usize)?.size;
            let floor = p.storey as f32 * inner.high;
            if size.y < 0.1 || p.at.y - floor > 0.2 {
                return None;
            }
            let half = houses::half_of(size, p.turn);
            Some([[p.at.x, p.at.z, half.x, half.y], [p.at.y, size.y, 0.0, 0.0]])
        }).collect()).collect();
        let mut boxes = first + rooms.len() * 3;
        if boxes + stands.iter().map(|s| s.len() * 2).sum::<usize>() > INSIDES {
            break;
        }
        out[i] = [first as f32, rooms.len() as f32, 0.0, 0.0];
        for (r, room) in rooms.iter().enumerate() {
            let burns = lamps::room(*k, inner.seed, inner.trade, room.what, hour, sun);
            // on the table, or on the chest of drawers, or else hung in the middle
            let floor = room.storey as f32 * inner.high;
            let on = m.plan.puts.iter().filter(|p| p.room as usize == r).find_map(|p| {
                let size = models.get(p.what as usize)?.size;
                (size.y > 0.6 && size.y < 1.1 && size.x > 0.7).then_some(Vec3::new(p.at.x, p.at.y + size.y + 0.25, p.at.z))
            });
            let mid = (room.lo + room.hi) * 0.5;
            let lamp = on.unwrap_or(Vec3::new(mid.x, floor + 1.75, mid.y));
            out.push([room.lo.x, room.lo.y, room.hi.x, room.hi.y]);
            out.push([room.storey as f32, burns, boxes as f32, stands[r].len() as f32]);
            out.push([lamp.x, lamp.y, lamp.z, 0.0]);
            boxes += stands[r].len() * 2;
        }
        out.extend(stands.iter().flatten().flatten());
    }
    out
}
pub fn source() -> String {
    format!("{}\n{}\n{}\n{}", include_str!("build.wgsl"), include_str!("homes.wgsl"), include_str!("finish.wgsl"), include_str!("rooms.wgsl"))
}
impl Rooms {
    pub fn new(gpu: &Gpu, l: &towns::Look3, homes: &towns::Homes) -> Rooms {
        let d = &gpu.device;
        let m = shader(gpu, "rooms", &source());
        let part_at = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Uint32, 4 => Float32x4];
        let mesh_at = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 16, shader_location: 2 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 20, shader_location: 3 },
        ];
        let inst_at = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Uint16x4];
        let one = |stride: usize, a| Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: a });
        let pipe = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], cull| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: l.depth.clone(),
                multisample: l.ms,
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(l.fmt.into())] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let part = pipe("vs_part", "fs_part", &[one(std::mem::size_of::<Box3>(), &part_at)], None);
        let bind = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("rooms"), layout: &p.get_bind_group_layout(0), entries: e });
        let base = || vec![wgpu::BindGroupEntry { binding: 0, resource: l.g.as_entire_binding() }, wgpu::BindGroupEntry { binding: 249, resource: homes.houses.as_entire_binding() }];
        let insides = d.create_buffer(&wgpu::BufferDescriptor { label: Some("lit rooms"), size: (INSIDES * 16) as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let lit = || [wgpu::BindGroupEntry { binding: 254, resource: homes.openings.as_entire_binding() }, wgpu::BindGroupEntry { binding: 241, resource: insides.as_entire_binding() }];
        let bg_part = bind(&part, &[&base()[..], &lit(), &homes.walls.entries()[..], l.scene].concat());
        let buf = |label, size: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let suns = [0, 1].map(|_| d.create_buffer(&wgpu::BufferDescriptor { label: Some("things sun"), size: 64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        // ---- the models
        let raw = things::file("mesh.bin").filter(|r| r.len() > 8 && !things::all().is_empty()).unwrap_or(vec![0; 8]);
        let u = |o: usize| u32::from_le_bytes(raw[o..o + 4].try_into().unwrap()) as usize;
        let (nv, ni) = (u(0), u(4));
        let whole = nv > 0 && raw.len() == 8 + nv * 28 + ni * 4;
        let init = |label, data: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: if data.is_empty() { &[0; 28] } else { data }, usage });
        let (pts, idx) = if whole { (&raw[8..8 + nv * 28], &raw[8 + nv * 28..]) } else { (&[][..], &[][..]) };
        let (mesh, index) = (init("things", pts, wgpu::BufferUsages::VERTEX), init("things index", idx, wgpu::BufferUsages::INDEX));
        let n = things::all().len() as u32;
        let thing = whole.then(|| Some([picture(gpu, "alb.bc7", wgpu::TextureFormat::Bc7RgbaUnormSrgb, n)?, picture(gpu, "nrm.bc5", wgpu::TextureFormat::Bc5RgUnorm, n)?, picture(gpu, "sur.bc5", wgpu::TextureFormat::Bc5RgUnorm, n)?])).flatten().map(|v| {
            let layouts = || [Some(wgpu::VertexBufferLayout { array_stride: 28, step_mode: wgpu::VertexStepMode::Vertex, attributes: &mesh_at }), one(std::mem::size_of::<Inst>(), &inst_at)];
            let p = pipe("vs_thing", "fs_thing", &layouts(), None);
            let samp = d.create_sampler(&wgpu::SamplerDescriptor { label: Some("things"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 4, ..Default::default() });
            let mut e = base();
            e.extend(lit());
            e.extend(v.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry { binding: 244 + i as u32, resource: wgpu::BindingResource::TextureView(v) }));
            e.push(wgpu::BindGroupEntry { binding: 247, resource: wgpu::BindingResource::Sampler(&samp) });
            let bg = bind(&p, &[&e[..], l.scene].concat());
            let dark = d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some("things near shadow"),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_thing_near"), compilation_options: Default::default(), buffers: &layouts() },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            });
            let bgs = suns.iter().map(|s| bind(&dark, &[wgpu::BindGroupEntry { binding: 251, resource: s.as_entire_binding() }])).collect();
            (p, bg, dark, bgs)
        });
        Rooms {
            part,
            bg_part,
            insides,
            parts: buf("rooms", PARTS * std::mem::size_of::<Box3>()),
            leaves: buf("doors", LEAVES * std::mem::size_of::<Box3>()),
            thing,
            suns,
            mesh,
            index,
            inst: buf("things placed", THINGS * std::mem::size_of::<Inst>()),
            now: Default::default(),
            high: Default::default(),
            states: Default::default(),
            seen: Default::default(),
            n_leaves: Cell::new(0),
            drawn: Default::default(),
            others: Default::default(),
        }
    }
    // Before every picture. cam: cam_pos of it; vp: to the screen from places counted from there; tan: half the height of what it sees, a metre away;
    // focus: who is walked about with, from the middle of the world; cut: as in `Globals`
    pub fn prepare(&self, q: &wgpu::Queue, homes: &towns::Homes, cam: Vec3, vp: Mat4, tan: f32, focus: DVec2, cut: [[f32; 4]; 2]) {
        let Some(t) = towns::get() else { return };
        // ---- who gets rooms: the nearest houses, and not many new ones at once
        let mut want: Vec<u32> = vec![];
        let mut new = 0;
        // (two eyes share the list: it stays the same from the picture of one to that of the other, so what they stand at is what it was before the first)
        let all = crate::view::eyes(focus);
        let place = crate::view::place();
        let mut high = self.high.get();
        high[1][place] = if cut[0][3] > 0.0 { cam.y + cut[1][0] + 1.5 } else { cam.y };
        if place == 0 {
            high[0] = high[1];
        }
        self.high.set(high);
        // (in the city by storeys: those round them, one more with each picture)
        let mut round: Vec<(u32, u8)> = vec![];
        for (f, y) in all.clone().zip(high[0]) {
            inside::around(f, y).into_iter().for_each(|s| if !round.contains(&s) { round.push(s) });
        }
        let mut left = if place == 0 { 2 } else { 0 };
        let open: Vec<(u32, u8)> = round.into_iter().filter(|(lot, j)| { let there = inside::open(*lot, *j, left); left = left.saturating_sub(!there as usize); there }).collect();
        let shown = |k: u32| t.flat(k).is_none_or(|f| open.iter().any(|(lot, j)| *lot == f.lot && (f.from..f.to).contains(j)));
        let each = MOST / all.clone().count();
        for (gap, k) in all.clone().flat_map(|f| inside::near(f, FAR).into_iter().filter(|n| shown(n.1)).take(each)) {
            if want.contains(&k) {
                continue;
            }
            if inside::plan_of(k).is_none() {
                new += 1;
                if new > 2 && gap > 20.0 {
                    continue;
                }
                inside::make(k);
            }
            want.push(k);
        }
        let mut now = self.now.borrow_mut();
        // (one that is only just out of reach may stay as long as there is room, so that nothing flickers at the edge)
        for (k, _) in now.iter() {
            if want.len() < MOST && !want.contains(k) && shown(*k) && all.clone().any(|f| inside::gap(&t.solids[*k as usize], f) < FAR + 6.0) {
                want.push(*k);
            }
        }
        want.sort();
        // what of the hour is so in each of them (beds, tables)
        let hour = lamps::hour();
        let states: Vec<u8> = want.iter().map(|k| inside::plan_of(*k).map_or(0, |m| houses::now(*k, m.plan.who, hour))).collect();
        let mut were = self.states.borrow_mut();
        if want.len() != now.len() || want.iter().zip(now.iter()).any(|(a, b)| *a != b.0) || *were != states {
            let mut all: Vec<Box3> = vec![];
            let mut l: Vec<(u32, std::ops::Range<u32>)> = vec![];
            for k in &want {
                let Some(m) = inside::plan_of(*k) else { continue };
                let state = houses::now(*k, m.plan.who, hour);
                let timed = m.plan.timed.iter().filter(|t| state & 1 << t.0 != 0).map(|t| &t.1);
                if all.len() + m.plan.parts.len() + timed.clone().count() > PARTS {
                    break;
                }
                let first = all.len() as u32;
                let house = l.len() as u32;
                all.extend(m.plan.parts.iter().chain(timed).map(|p| Box3 { lo: p.lo.into(), tag: p.stuff as u32 | (p.storey as u32) << 8 | (p.room as u32) << 16 | (p.tone as u32) << 24, hi: p.hi.into(), house, turn: [0.0, 0.0, 1.0, 0.0] }));
                l.push((*k, first..all.len() as u32));
            }
            q.write_buffer(&self.parts, 0, bytemuck::cast_slice(&all));
            for (k, _) in now.iter() {
                homes.mark(q, *k, 0);
            }
            for (i, (k, _)) in l.iter().enumerate() {
                homes.mark(q, *k, i as u32 + 1);
            }
            *now = l;
            *were = states;
        }
        homes.open(q, &now.iter().map(|n| n.0).collect::<Vec<_>>(), &open, cut);
        // ---- where they are, and which of them can be seen
        let r = vp.transpose();
        let sides = [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis].map(|p| p / p.truncate().length());
        let sees = |c: Vec3, wide: f32| sides.iter().all(|s| s.dot(c.extend(1.0)) > -wide);
        let eye = DVec2::new(cam.x as f64, cam.z as f64);
        let mut seen = self.seen.borrow_mut();
        let (mut hs, mut leaves, mut shown) = (vec![House::default(); now.len()], vec![], std::mem::take(&mut *self.others[crate::view::place()].borrow_mut()));
        seen.clear();
        for (i, (k, l)) in now.iter().enumerate() {
            let s = &t.solids[*k as usize];
            let (Some(n), Some(m)) = (s.inner, inside::plan_of(*k)) else { continue };
            let o = towns::off(eye, s.at);
            let (floor, (paint, cover)) = (s.floor(), t.look(*k));
            let at = Vec3::new(o.x, floor - cam.y, o.y);
            hs[i] = House {
                at: [at.x, at.y, at.z, s.along.y.atan2(s.along.x)],
                size: [s.half.x, s.half.y, s.eave - floor, n.high],
                paint,
                cover,
                more: [inside::opened(*k, 0).0 as f32 + 1.0, n.storeys as f32, f32::from_bits(n.key), f32::from_bits(n.facts.packed())],
                open: { let o = t.open(*k); [o[0], o[1], crate::build::smoky(n.trade) as u32, t.flat(*k).and_then(|f| Some(crate::facades::mix32(crate::downtown::get()?.walls.houses[f.lot as usize].id[0], 91) % 7 + 1 | (f.from as u32) << 8)).unwrap_or(0)] },
            };
            let gap = inside::gap(s, focus);
            if !sees(at + Vec3::Y * (s.eave - floor) * 0.5, s.half.length() + 7.0) {
                continue;
            }
            seen.push(l.clone());
            // ---- its doors
            for (g, d) in m.plan.gates.iter().enumerate() {
                if leaves.len() + 5 > LEAVES {
                    break;
                }
                let leaf = inside::leaf((*k, g as u16));
                let (sn, cs) = leaf.angle.sin_cos();
                let way = d.along * cs + d.away * sn;
                let y = d.storey as f32 * n.high;
                let tag = |stuff: u8| stuff as u32 | (d.storey as u32) << 8 | (d.outer as u32) << 24 | (d.style as u32) << 25;
                let turn = [d.hinge.x, d.hinge.y, way.x, way.y];
                let (w, h, thick) = creator::stage::LEAF;
                let mut put = |lo: Vec3, hi: Vec3, stuff: u8| leaves.push(Box3 { lo: (lo + Vec3::Y * y).into(), tag: tag(stuff), hi: (hi + Vec3::Y * y).into(), house: i as u32, turn });
                put(Vec3::new(0.0, 0.006, -thick), Vec3::new(w, h, thick), houses::LEAF);
                if gap < 14.0 {
                    let ((x, hy), (long, off)) = (creator::stage::SPINDLE, creator::stage::LEVER);
                    let dip = leaf.lever * long * 0.5;
                    for s in [-1.0f32, 1.0] {
                        let z = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
                        let (a, b) = (z(thick, off + 0.008), z(off - 0.008, off + 0.008));
                        put(Vec3::new(x - 0.011, hy - 0.011, a.0), Vec3::new(x + 0.011, hy + 0.011, a.1), HANDLE);
                        put(Vec3::new(x - long, hy - 0.010 - dip, b.0), Vec3::new(x, hy + 0.010 - dip, b.1), HANDLE);
                    }
                }
            }
            // ---- the car of its lift: boards underfoot, panels to the shoulders, glass and iron over them, a lamp
            if let (Some((lo, hi)), Some(c)) = (m.plan.lift, inside::car(*k)) {
                let (lo, hi) = (lo + 0.02, hi - 0.02);
                let tag = |stuff: u8| stuff as u32 | ((c.y / n.high + 0.5) as u32) << 8;
                let mut put = |a: Vec3, b: Vec3, stuff: u8| if leaves.len() < LEAVES { leaves.push(Box3 { lo: (a + Vec3::Y * c.y).into(), tag: tag(stuff), hi: (b + Vec3::Y * c.y).into(), house: i as u32, turn: [0.0, 0.0, 1.0, 0.0] }) };
                put(Vec3::new(lo.x, -0.06, lo.y), Vec3::new(hi.x, 0.0, hi.y), houses::BOARDS);
                put(Vec3::new(lo.x, 2.25, lo.y), Vec3::new(hi.x, 2.30, hi.y), houses::TRIM);
                // (open where its door is: towards the passage)
                let door = m.plan.gates.iter().map(|g| g.mid()).min_by(|a, b| { let off = |p: &Vec2| (*p - p.clamp(lo, hi)).length(); off(a).total_cmp(&off(b)) }).unwrap_or(lo);
                for (a, b, there) in [(lo, Vec2::new(hi.x, lo.y + 0.03), door.y < lo.y), (Vec2::new(lo.x, hi.y - 0.03), hi, door.y > hi.y), (lo, Vec2::new(lo.x + 0.03, hi.y), door.x < lo.x), (Vec2::new(hi.x - 0.03, lo.y), hi, door.x > hi.x)] {
                    if !there {
                        put(Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 1.15, b.y), houses::STAIR);
                        put(Vec3::new(a.x, 1.15, a.y), Vec3::new(b.x, 2.25, b.y), houses::TRIM);
                    }
                }
            }
            // ---- its furniture
            if gap < FURNISHED {
                shown.extend(m.plan.puts.iter().map(|p| Shown { what: p.what as usize, at: p.at, rot: Quat::from_rotation_y(std::f32::consts::PI - p.turn as f32 * std::f32::consts::FRAC_PI_2), house: Some(*k), storey: p.storey, over: 0.0, free: false }));
            }
        }
        homes.place(q, bytemuck::cast_slice(&hs));
        q.write_buffer(&self.insides, 0, bytemuck::cast_slice(&inside_light(&now)));
        q.write_buffer(&self.leaves, 0, bytemuck::cast_slice(&leaves));
        self.n_leaves.set(leaves.len() as u32);
        // ---- everything with a model: which can be seen, how finely, and those of one kind together
        let models = things::all();
        let mut l: Vec<(usize, usize, Inst)> = shown.iter().filter(|s| s.what < models.len()).filter_map(|s| {
            let m = &models[s.what];
            let slot = match s.house.map(|k| now.iter().position(|n| n.0 == k)) { Some(None) if !s.free => return None, Some(i) => i, None => None };
            let at = slot.filter(|_| !s.free).map_or(s.at, |i| {
                let h = &hs[i];
                let (sn, cs) = h.at[3].sin_cos();
                Vec3::new(h.at[0] + cs * s.at.x - sn * s.at.z, h.at[1] + s.at.y, h.at[2] + sn * s.at.x + cs * s.at.z)
            });
            let wide = m.size.length();
            let far = (at + Vec3::Y * m.size.y * 0.5).length();
            // smaller than two lines of the picture it is not looked for
            if !sees(at + Vec3::Y * m.size.y * 0.5, wide * 0.6) || wide / (far * tan).max(0.01) < 0.004 {
                return None;
            }
            let lod = (far * tan > 2.2 + 3.4 * wide) as usize;
            Some((s.what, lod, Inst { at: [s.at.x, s.at.y, s.at.z, s.over], rot: s.rot.into(), tag: [s.what as u16, slot.map_or(65535, |i| i as u16), s.storey as u16, s.free as u16] }))
        }).collect();
        l.truncate(THINGS);
        // (what has no house comes first in each kind: only that needs a shadow of its own)
        l.sort_by_key(|t| (t.0, t.1, t.2.tag[1] != 65535));
        let mut drawn = self.drawn.borrow_mut();
        drawn.clear();
        for (i, t) in l.iter().enumerate() {
            let shade = t.2.tag[1] == 65535;
            match drawn.last_mut() {
                Some(d) if (d.what, d.lod, d.shade) == (t.0, t.1, shade) => d.n.end += 1,
                _ => drawn.push(Drawn { what: t.0, lod: t.1, n: i as u32..i as u32 + 1, shade }),
            }
        }
        let inst: Vec<Inst> = l.into_iter().map(|t| t.2).collect();
        q.write_buffer(&self.inst, 0, bytemuck::cast_slice(&inst));
    }
    fn show(&self, p: &mut wgpu::RenderPass, only: bool) {
        p.set_vertex_buffer(0, self.mesh.slice(..));
        p.set_vertex_buffer(1, self.inst.slice(..));
        p.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
        for d in self.drawn.borrow().iter().filter(|d| d.shade || !only) {
            let m = things::all()[d.what].lods[d.lod];
            p.draw_indexed(m.first..m.first + m.n, m.point, d.n.clone());
        }
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        let seen = self.seen.borrow();
        if !seen.is_empty() {
            p.set_pipeline(&self.part);
            p.set_bind_group(0, &self.bg_part, &[]);
            p.set_vertex_buffer(0, self.parts.slice(..));
            seen.iter().for_each(|r| p.draw(0..36, r.clone()));
            p.set_vertex_buffer(0, self.leaves.slice(..));
            p.draw(0..36, 0..self.n_leaves.get());
        }
        if let (Some(t), false) = (&self.thing, self.drawn.borrow().is_empty()) {
            p.set_pipeline(&t.0);
            p.set_bind_group(0, &t.1, &[]);
            self.show(p, false);
        }
    }
    // things outside into a map of the sun at close range. m: from places counted from the camera
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        let Some(t) = self.thing.as_ref().filter(|_| self.drawn.borrow().iter().any(|d| d.shade)) else { return };
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("things near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&t.2);
        p.set_bind_group(0, &t.3[k], &[]);
        self.show(&mut p, true);
    }
}
const HANDLE: u8 = 8; // as in rooms.wgsl
