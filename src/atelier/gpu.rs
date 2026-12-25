//! The solver on the card (cloth.wgsl): one `Sim` for every piece that is worn.
use super::*;
use wgpu::util::DeviceExt;

const RATE: f32 = 900.0; // small steps a second
const CARRIED: f32 = 360.0; // the same once the body carries it: only what hangs loose is left to work out
const MOST: f32 = 1.0 / 45.0; // the most time one picture moves it: a slow picture slows the cloth down, it never piles up work
const BUCKETS: u64 = 16384 * 96;
const BGRID: usize = 1 << 20; // room for the body's triangles and the cells they are in

pub struct Sim {
    pub verts: wgpu::Buffer, // drawn: place, way out, colour, shine (10 numbers a point)
    pub old: wgpu::Buffer,   // the places a picture ago
    pub paint: wgpu::Buffer, // what does not change of it (dress.rs)
    pub index: wgpu::Buffer,
    pub indices: u32,
    pub points: usize,
    n: [usize; 3], // points, triangles, body points
    state: wgpu::Buffer,
    params: wgpu::Buffer,
    body: wgpu::Buffer,
    bgrid: wgpu::Buffer,
    carried: wgpu::Buffer,
    work: wgpu::Buffer,
    hash: wgpu::Buffer,
    dress: wgpu::ComputePipeline,
    place: (wgpu::ComputePipeline, wgpu::BindGroup, u32),
    once: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>, // find_body, insert_tris, find_self
    start: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>, // tick, predict
    hold: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>, // every colour of threads and of bends
    end: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>,  // leash, layers, settle
    finish: [(wgpu::ComputePipeline, wgpu::BindGroup, u32); 2],
    pins: Vec<Vec3>, // where they were held a picture ago
    pub putting: bool, // it is being put on
    threads: (wgpu::Buffer, Vec<(u64, usize)>), // and where in it each colour begins: which triangles
    pub loose: bool, // nothing carries it (yet)
    pub ease: f32, // the most speed of any point, m/s, while it is put on; 0: it is on
}

const DRESS: &[u32] = &[0, 1, 7, 9, 10, 12]; // what the kernel that dresses it is bound to
use wgpu::BufferUsages as U;
fn storage(dv: &wgpu::Device, label: &str, size: u64, extra: U) -> wgpu::Buffer {
    dv.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: U::STORAGE | U::COPY_DST | U::COPY_SRC | extra, mapped_at_creation: false })
}
fn filled(dv: &wgpu::Device, label: &str, data: &[u32], usage: U) -> wgpu::Buffer {
    dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytemuck::cast_slice(data), usage })
}
// the points as drawn, a picture ago, which make a triangle, what does not change of them, and what they hang on
fn drawn(dv: &wgpu::Device, mesh: &dress::Mesh) -> [wgpu::Buffer; 5] {
    let n = mesh.spots.len() as u64;
    [storage(dv, "cloth drawn", n * 40, U::VERTEX), storage(dv, "cloth drawn before", n * 12, U::VERTEX), filled(dv, "cloth indices", &mesh.ix, U::INDEX), filled(dv, "cloth paint", bytemuck::cast_slice(&mesh.paint), U::VERTEX), filled(dv, "cloth spots", bytemuck::cast_slice(&mesh.spots), U::STORAGE)]
}
// for every point its neighbours (48) and its triangles (16), then all the triangles
fn topology(c: &Cloth) -> Vec<u32> {
    let mut topo = vec![u32::MAX; c.pos.len() * 64];
    for (i, l) in c.close.iter().enumerate() {
        // (itself first, then its neighbours: there is room for more than a regular cloth has)
        for (k, &j) in l.iter().take(48).enumerate() {
            topo[i * 64 + k] = j;
        }
    }
    for (t, v) in c.tris.iter().enumerate() {
        for &i in v {
            if let Some(s) = topo[i as usize * 64 + 48..i as usize * 64 + 64].iter_mut().find(|s| **s == u32::MAX) {
                *s = t as u32;
            }
        }
    }
    topo.extend(c.tris.iter().flatten());
    topo
}
fn seen(mesh: &dress::Mesh, under: &[bool]) -> Vec<u32> {
    let gone = |i: &u32| mesh.spots[*i as usize].v.iter().all(|v| under.get(*v as usize).copied().unwrap_or(false));
    let l: Vec<u32> = mesh.ix.chunks_exact(3).filter(|t| !t.iter().all(gone)).flatten().copied().collect();
    // (a buffer of nothing is not allowed)
    if l.is_empty() { vec![0; 3] } else { l }
}

// A finished garment on the card, once for everybody who wears it
pub struct Shared {
    topo: wgpu::Buffer,
    spots: wgpu::Buffer,
    paint: wgpu::Buffer,
    index: wgpu::Buffer,
    indices: u32,
    n: [usize; 2], // points, points drawn
    pipes: [wgpu::ComputePipeline; 3],
}
impl Shared {
    pub fn new(dv: &wgpu::Device, c: &Cloth, mesh: &dress::Mesh, under: &[bool]) -> Shared {
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cloth"), source: wgpu::ShaderSource::Wgsl(include_str!("cloth.wgsl").into()) });
        let pipes = ["hang", "finish", "dress"].map(|entry| dv.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: None, module: &m, entry_point: Some(entry), compilation_options: Default::default(), cache: None }));
        let ix = seen(mesh, under);
        Shared {
            topo: filled(dv, "cloth topology", &topology(c), U::STORAGE),
            spots: filled(dv, "cloth spots", bytemuck::cast_slice(&mesh.spots), U::STORAGE),
            paint: filled(dv, "cloth paint", bytemuck::cast_slice(&mesh.paint), U::VERTEX),
            index: filled(dv, "cloth indices", &ix, U::INDEX),
            indices: ix.len() as u32,
            n: [c.pos.len(), mesh.spots.len()],
            pipes,
        }
    }
}
// and on one of them: only their bones go there
pub struct Light {
    verts: wgpu::Buffer,
    old: wgpu::Buffer,
    paint: wgpu::Buffer,
    index: wgpu::Buffer,
    indices: u32,
    bones: wgpu::Buffer,
    run: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>,
}
impl Light {
    // at: every point on the body as it is modelled; on: which bones carry it, and how much each
    pub fn new(dv: &wgpu::Device, q: &wgpu::Queue, c: &Shared, at: &[Vec3], on: &[[(u8, f32); 4]], bones: usize) -> Light {
        let n = c.n[0] as u64;
        let mut hung: Vec<u32> = Vec::with_capacity(at.len() * 12);
        for (p, on) in at.iter().zip(on) {
            hung.extend([p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), 0]);
            hung.extend(on.map(|x| x.0 as u32));
            hung.extend(on.map(|x| x.1.to_bits()));
        }
        let params = dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cloth params"), size: 176, usage: U::UNIFORM | U::COPY_DST, mapped_at_creation: false });
        q.write_buffer(&params, 48, bytemuck::cast_slice(&[c.n[0] as u32, 0, 0, 1]));
        let state = storage(dv, "cloth points", n * 64, U::empty());
        let work = storage(dv, "cloth work", (16 + n * 19) * 4, U::empty());
        let (verts, old) = (storage(dv, "cloth drawn", c.n[1] as u64 * 40, U::VERTEX), storage(dv, "cloth drawn before", c.n[1] as u64 * 12, U::VERTEX));
        let hung = filled(dv, "cloth hung", &hung, U::STORAGE);
        let bones = storage(dv, "cloth bones", bones as u64 * 48, U::empty());
        let of = |b: u32| match b { 0 => &params, 1 => &state, 4 => &c.topo, 7 => &work, 9 => &verts, 10 => &old, 12 => &c.spots, 13 => &hung, _ => &bones };
        let run = [(0, &[0, 1, 13, 14][..], c.n[0]), (1, &[0, 1, 4, 7], c.n[0]), (2, DRESS, c.n[1])].into_iter().map(|(k, names, n)| {
            let entries: Vec<wgpu::BindGroupEntry> = names.iter().map(|b| wgpu::BindGroupEntry { binding: *b, resource: of(*b).as_entire_binding() }).collect();
            let g = dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cloth"), layout: &c.pipes[k].get_bind_group_layout(0), entries: &entries });
            (c.pipes[k].clone(), g, (n as u32).div_ceil(64))
        }).collect();
        Light { verts, old, paint: c.paint.clone(), index: c.index.clone(), indices: c.indices, bones, run }
    }
    // bones: from the body as it is modelled to where they are now, three rows each
    pub fn step(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, bones: &[[f32; 4]]) {
        q.write_buffer(&self.bones, 0, bytemuck::cast_slice(bones));
        let mut pass = e.begin_compute_pass(&Default::default());
        for k in &self.run {
            pass.set_pipeline(&k.0);
            pass.set_bind_group(0, &k.1, &[]);
            pass.dispatch_workgroups(k.2, 1, 1);
        }
    }
    pub fn drawn(&self) -> (&wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, u32) {
        (&self.verts, &self.index, &self.old, &self.paint, self.indices)
    }
}
// Nobody in one colour shares a point with another of it. (Where so many meet in one point that the colours run out, the rest are left out:
// the cloth is a little softer there)
fn colours(items: &[Vec<u32>], points: usize) -> Vec<Vec<usize>> {
    let mut used = vec![0u128; points];
    let mut out: Vec<Vec<usize>> = vec![];
    for (i, v) in items.iter().enumerate() {
        let taken = v.iter().fold(0, |a, &p| a | used[p as usize]);
        let c = (!taken).trailing_zeros() as usize;
        if c >= 128 {
            continue;
        }
        v.iter().for_each(|&p| used[p as usize] |= 1 << c);
        if c >= out.len() {
            out.resize(c + 1, vec![]);
        }
        out[c].push(i);
    }
    out
}

impl Sim {
    // f: what it is made of, unless its triangles say so themselves; mesh: what is drawn of it
    pub fn new(dv: &wgpu::Device, q: &wgpu::Queue, c: &Cloth, f: &Fabric, mesh: &dress::Mesh, body_points: usize) -> Sim {
        let (n, nt) = (c.pos.len(), c.tris.len());
        let mass = c.mass(f);
        let mut state = vec![0u32; n * 16];
        for i in 0..n {
            let s = &mut state[i * 16..i * 16 + 16];
            for k in 0..3 {
                s[k] = c.pos[i][k].to_bits();
                s[8 + k] = s[k];
            }
            s[3] = (1.0 / mass[i].max(1e-9)).to_bits();
            s[11] = u32::MAX;
            s[13] = c.grip[i] as u32;
            s[14] = c.pos[i].y.to_bits();
            s[15] = c.order[i];
        }
        for (k, &(i, _)) in c.pins.iter().enumerate() {
            state[i as usize * 16 + 3] = 0;
            state[i as usize * 16 + 12] = k as u32;
        }
        for &(i, pin, far) in &c.leash {
            state[i as usize * 16 + 7] = far.to_bits();
            state[i as usize * 16 + 11] = pin;
        }
        let topo = topology(c);

        let storage = |label, size: u64, extra: U| storage(dv, label, size, extra);
        let filled = |label, data: &[u32], usage: U| filled(dv, label, data, usage);
        let state = filled("cloth points", &state, U::STORAGE | U::COPY_SRC | U::COPY_DST);
        let topo = filled("cloth topology", &topo, U::STORAGE);
        let params = dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cloth params"), size: 176, usage: U::UNIFORM | U::COPY_DST, mapped_at_creation: false });
        let body = storage("cloth body", (body_points * 3 + c.pins.len().max(1) * 2) as u64 * 16, U::empty());
        let carried = storage("cloth carried", n as u64 * 32, U::empty());
        if !c.out.is_empty() {
            q.write_buffer(&carried, 0, bytemuck::cast_slice(&c.out.iter().map(|o| [[0.0; 4], o.extend(0.0).to_array()]).collect::<Vec<_>>()));
        }
        let bgrid = storage("cloth body grid", BGRID as u64 * 4, U::empty());
        let work = storage("cloth work", (16 + n * 19) as u64 * 4, U::empty());
        let hash = storage("cloth hash", BUCKETS * 4, U::empty());
        let [verts, old, index, paint, spots] = drawn(dv, mesh);
        let indices = mesh.ix.len() as u32;

        // the threads and bends, colour after colour, each beginning where a binding may
        let pack = |groups: &[Vec<usize>], size: usize, write: &dyn Fn(usize, &mut [u32])| {
            let mut data: Vec<u32> = vec![];
            let mut at = vec![];
            for g in groups {
                data.resize(data.len().next_multiple_of(64), 0);
                at.push((data.len() as u64 * 4, (g.len() * size) as u64 * 4, g.len() as u32));
                for &i in g {
                    let k = data.len();
                    data.resize(k + size, 0);
                    write(i, &mut data[k..]);
                }
            }
            (data, at)
        };
        let tri_groups = colours(&c.tris.iter().map(|t| t.to_vec()).collect::<Vec<_>>(), n);
        let (tris, tri_at) = pack(&tri_groups, 12, &|i, d| {
            let f = c.of(i, f);
            (d[8], d[9], d[10]) = (f.stretch.to_bits(), f.shear.to_bits(), (f.air / f.density).to_bits());
            d[..3].copy_from_slice(&c.tris[i]);
            d[3] = (c.area[i] * c.soft[i]).to_bits();
            (0..4).for_each(|k| d[4 + k] = c.rest[i][k].to_bits());
        });
        let hinge_groups = colours(&c.hinges.iter().map(|h| h.v.to_vec()).collect::<Vec<_>>(), n);
        let (hinges, hinge_at) = pack(&hinge_groups, 12, &|i, d| {
            d[..4].copy_from_slice(&c.hinges[i].v);
            (0..4).for_each(|k| d[4 + k] = c.hinges[i].k[k].to_bits());
            d[8] = c.hinges[i].area.to_bits();
            let [a, b] = c.hinges[i].tris.map(|t| c.of(t as usize, f).bend);
            d[9] = ((a + b) * 0.5).to_bits();
            d[10] = c.hinges[i].fold.to_bits();
        });
        let tris = filled("cloth threads", &tris, U::STORAGE | U::COPY_DST);
        let hinges = filled("cloth bends", &hinges, U::STORAGE);

        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cloth"), source: wgpu::ShaderSource::Wgsl(include_str!("cloth.wgsl").into()) });
        let pipe = |entry: &str| dv.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: None, module: &m, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        let all = [&params, &state, &tris, &hinges, &topo, &body, &bgrid, &work, &hash, &verts, &old, &carried, &spots];
        // each kernel is bound only what it names; `part`: one colour of the threads or bends
        let bind = |p: &wgpu::ComputePipeline, names: &[u32], part: Option<(u32, u64, u64)>| {
            let entries: Vec<wgpu::BindGroupEntry> = names
                .iter()
                .map(|&b| {
                    let resource = match part {
                        Some((k, offset, size)) if k == b => wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: all[b as usize], offset, size: wgpu::BufferSize::new(size) }),
                        _ => all[b as usize].as_entire_binding(),
                    };
                    wgpu::BindGroupEntry { binding: b, resource }
                })
                .collect();
            dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cloth"), layout: &p.get_bind_group_layout(0), entries: &entries })
        };
        let one = |entry: &str, names: &[u32], count: usize| {
            let p = pipe(entry);
            let g = bind(&p, names, None);
            (p, g, (count as u32).div_ceil(64))
        };
        let once = vec![one("find_body", &[0, 1, 5, 6, 7, 11], n), one("insert_tris", &[0, 1, 4, 8], nt), one("find_self", &[0, 1, 4, 7, 8, 11], n)];
        let start = vec![one("tick", &[7], 1), one("predict", &[0, 1, 5, 7, 11], n)];
        let mut hold = vec![];
        for (entry, binding, at) in [("weave", 2u32, &tri_at), ("bend", 3, &hinge_at)] {
            let p = pipe(entry);
            for &(offset, size, count) in at {
                let g = bind(&p, &[0, 1, binding], Some((binding, offset, size)));
                hold.push((p.clone(), g, count.div_ceil(64)));
            }
        }
        let end = vec![one("leash", &[0, 1], n), one("layers", &[0, 1, 4, 7], n), one("settle", &[0, 1, 5, 6, 7, 11], n)];
        let finish = [one("finish", &[0, 1, 4, 7], n), one("dress", DRESS, mesh.spots.len())];
        let dress = finish[1].0.clone();
        let place = one("place", &[0, 1, 11], n);
        q.write_buffer(&params, 48, bytemuck::cast_slice(&[n as u32]));
        Sim { dress, place, verts, old, paint, index, indices, points: n, n: [n, nt, body_points], state, params, body, bgrid, carried, work, hash, once, start, hold, end, finish, pins: c.pins.iter().map(|p| p.1).collect(), putting: false, threads: (tris.clone(), tri_at.iter().zip(&tri_groups).flat_map(|(at, g)| g.iter().enumerate().map(|(k, i)| (at.0 + k as u64 * 48, *i))).collect()), loose: true, ease: 0.0 }
    }

    // the same cloth looks another way: other colours, prints, stitches
    pub fn redress(&mut self, dv: &wgpu::Device, q: &wgpu::Queue, mesh: &dress::Mesh) {
        let [verts, old, index, paint, spots] = drawn(dv, mesh);
        // (until the next step it is where it was, if it is made of the same points)
        if verts.size() == self.verts.size() {
            let mut e = dv.create_command_encoder(&Default::default());
            e.copy_buffer_to_buffer(&self.verts, 0, &verts, 0, verts.size());
            e.copy_buffer_to_buffer(&self.old, 0, &old, 0, old.size());
            q.submit([e.finish()]);
        }
        let of = |b: u32| match b { 0 => &self.params, 1 => &self.state, 7 => &self.work, 9 => &verts, 10 => &old, _ => &spots };
        let entries: Vec<wgpu::BindGroupEntry> = DRESS.iter().map(|b| wgpu::BindGroupEntry { binding: *b, resource: of(*b).as_entire_binding() }).collect();
        let g = dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cloth"), layout: &self.dress.get_bind_group_layout(0), entries: &entries });
        self.finish[1] = (self.dress.clone(), g, (mesh.spots.len() as u32).div_ceil(64));
        self.indices = mesh.ix.len() as u32;
        (self.verts, self.old, self.index, self.paint) = (verts, old, index, paint);
    }
    // what lies deep under something else is not drawn: it cannot come through
    pub fn hide(&mut self, dv: &wgpu::Device, mesh: &dress::Mesh, under: &[bool]) {
        let l = seen(mesh, under);
        self.index = filled(dv, "cloth indices", &l, U::INDEX);
        self.indices = l.len() as u32;
    }
    // where the body carries every point: a picture ago and how far off it may be, now and how firmly it goes along
    pub fn carry(&self, q: &wgpu::Queue, all: &[[[f32; 4]; 2]]) {
        q.write_buffer(&self.carried, 0, bytemuck::cast_slice(all));
    }

    // where the body carries it, at once and at rest: somebody was put somewhere else
    pub fn jump(&self, dv: &wgpu::Device, q: &wgpu::Queue, at: &[Vec3]) {
        self.carry(q, &at.iter().map(|p| [p.extend(0.0).into(), p.extend(1.0).into()]).collect::<Vec<_>>());
        let mut e = dv.create_command_encoder(&Default::default());
        {
            let mut pass = e.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.place.0);
            pass.set_bind_group(0, &self.place.1, &[]);
            pass.dispatch_workgroups(self.place.2, 1, 1);
        }
        q.submit([e.finish()]);
    }
    // another size and softness for the triangles (as `Cloth::rest`)
    pub fn refit(&self, q: &wgpu::Queue, c: &Cloth) {
        for &(at, i) in &self.threads.1 {
            let r = c.rest[i];
            q.write_buffer(&self.threads.0, at + 12, bytemuck::cast_slice(&[c.area[i] * c.soft[i], r[0], r[1], r[2], r[3]]));
        }
    }
    // the points somewhere else, at rest
    pub fn put(&self, q: &wgpu::Queue, at: &[(usize, Vec3)]) {
        for (i, p) in at {
            let o = *i as u64 * 64;
            q.write_buffer(&self.state, o, bytemuck::cast_slice(&[p.x, p.y, p.z]));
            q.write_buffer(&self.state, o + 16, bytemuck::cast_slice(&[0.0f32; 3]));
            q.write_buffer(&self.state, o + 32, bytemuck::cast_slice(&[p.x, p.y, p.z]));
        }
    }

    // one picture on. pins: where they are held now, in the order the cloth was pinned
    pub fn step(&mut self, dv: &wgpu::Device, q: &wgpu::Queue, dt: f32, f: &Fabric, body: &Body, around: &Around, pins: &[Vec3]) {
        let dt = dt.min(MOST);
        if dt <= 0.0 {
            return;
        }
        let steps = (dt * if self.loose { RATE } else { CARRIED }).round().max(4.0);
        // the body: its points, then its triangles sorted into cells
        let out = normals(body.now, body.tris);
        let four = |p: &Vec3| [p.x, p.y, p.z, 0.0];
        let all: Vec<[f32; 4]> = body.was.iter().chain(body.now).chain(&out).chain(&self.pins).chain(pins).map(four).collect();
        if !all.is_empty() {
            q.write_buffer(&self.body, 0, bytemuck::cast_slice(&all));
        }
        self.pins = pins.to_vec();
        // how far the whole person went: the cells go along, or every triangle of somebody running would be in all it passed
        let along = body.now.iter().zip(body.was).map(|(a, b)| *a - *b).sum::<Vec3>() / body.now.len().max(1) as f32;
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for p in body.now.iter().map(|p| *p - along).chain(body.was.iter().copied()) {
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        if body.now.is_empty() {
            (lo, hi) = (Vec3::ZERO, Vec3::ZERO);
        }
        let (lo, hi) = (lo - 0.1, hi + 0.1);
        // A triangle that moved far is in many cells. When the body moves a lot between two pictures (a fall, a slow picture) there is no
        // room for all of them in cells of that size: they are sorted into bigger ones, which only costs the card a little more
        let mut cell = CELL;
        let (grid, cells) = loop {
            let grid = Grid::new(lo, hi, cell, body.tris.iter().map(|t| {
                let p = t.map(|v| { let to = body.now[v as usize] - along; (if self.loose { body.was[v as usize] } else { to }, to) });
                (p.iter().fold(Vec3::MAX, |a, q| a.min(q.0).min(q.1)), p.iter().fold(Vec3::MIN, |a, q| a.max(q.0).max(q.1)))
            }));
            if body.tris.len() * 3 + grid.start.len() + grid.items.len() <= BGRID {
                let mut cells: Vec<u32> = body.tris.iter().flatten().copied().collect();
                cells.extend(&grid.start);
                cells.extend(&grid.items);
                break (grid, cells);
            }
            cell *= 1.5;
        };
        q.write_buffer(&self.bgrid, 0, bytemuck::cast_slice(&cells));
        let v = |a: Vec3, w: f32| [a.x, a.y, a.z, w];
        let u = |a: [u32; 4]| a.map(f32::from_bits);
        let block = around.block.unwrap_or(Block { at: Vec3::ZERO, way: Vec3::Z, span: (0.0, 0.0), half: 0.0 });
        let params: [[f32; 4]; 11] = [
            [dt / steps, dt, f.stretch, f.shear],
            [f.bend, f.friction, f.air, if self.ease > 0.0 { 12.0 } else { f.calm }],
            [f.density, around.floor, f.friction * 0.15, self.ease],
            u([self.n[0] as u32, self.n[1] as u32, self.n[2] as u32, steps as u32]),
            v(block.at, if around.block.is_some() { 1.0 } else { 0.0 }),
            v(block.way, block.half),
            [block.span.0, block.span.1, if self.putting { 1.0 } else { 0.0 }, 0.0],
            v(lo, cell),
            u([grid.dim[0] as u32, grid.dim[1] as u32, grid.dim[2] as u32, body.tris.len() as u32]),
            [f.colour[0], f.colour[1], f.colour[2], f.made as f32],
            v(along, if self.loose { 0.0 } else { 1.0 }),
        ];
        q.write_buffer(&self.params, 0, bytemuck::cast_slice(&params));
        let mut e = dv.create_command_encoder(&Default::default());
        e.clear_buffer(&self.work, 0, Some(4)); // which small step
        // the cloth looks for itself again halfway: what moves fast is elsewhere by then, and a layer not seen goes through
        let steps = steps as u32;
        for (half, (from, to)) in [(0, steps / 2), (steps / 2, steps)].into_iter().enumerate() {
            e.clear_buffer(&self.hash, 0, None);
            let mut pass = e.begin_compute_pass(&Default::default());
            let mut run = |k: &(wgpu::ComputePipeline, wgpu::BindGroup, u32)| {
                pass.set_pipeline(&k.0);
                pass.set_bind_group(0, &k.1, &[]);
                pass.dispatch_workgroups(k.2, 1, 1);
            };
            self.once.iter().skip(half).for_each(&mut run); // (the body's triangles were found for the whole picture)
            for _ in from..to {
                self.start.iter().chain(&self.hold).chain(&self.end).for_each(&mut run);
            }
            if half == 1 {
                self.finish.iter().for_each(&mut run);
            }
        }
        q.submit([e.finish()]);
    }

    // where the points are, and how fast they go (waits for the card: once when something has been put on, and for measuring)
    pub fn read(&self, dv: &wgpu::Device, q: &wgpu::Queue) -> (Vec<Vec3>, Vec<Vec3>) {
        let size = self.points as u64 * 64;
        let to = dv.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = dv.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(&self.state, 0, &to, 0, size);
        q.submit([e.finish()]);
        to.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        dv.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let data = to.slice(..).get_mapped_range().unwrap();
        let f: &[f32] = bytemuck::cast_slice(&data);
        f.chunks(16).map(|c| (Vec3::from_slice(&c[0..3]), Vec3::from_slice(&c[4..7]))).unzip()
    }
}
