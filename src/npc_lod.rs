// People in three sizes of mesh, between the few who are drawn in full (studio.rs) and the pictures far away (npc_imp.rs).
// Each person's points lie on the card once, in the pose they were modelled in; every frame only the bones go there and the card bends the
// body (vs_body in npc_imp.wgsl). The same points make the pictures of the impostors, so that both look alike where they change over.
use crate::pipes::Keeps;
use crate::creator::Scene;
use crate::human::Data;
use crate::Gpu;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec3};
use std::collections::{BinaryHeap, HashMap};

pub const LEVELS: usize = 3;
pub const TRIS: [usize; LEVELS] = [usize::MAX, 9000, 3200]; // triangles of a body, about
const MOST: usize = 128; // people in a frame

// how a point of clothing says which cloth it is (of cloth::CLOTHS): where skin has how much hair lies over it, clothes go below
// zero (made_of in npc_imp.wgsl reads it)
fn made_of_cloth(cloth: usize) -> f32 {
    -((cloth.min(5) + 1) as f32) / 8.0
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Point {
    pos: [f32; 3],
    nrm: [i8; 4],  // w: how much the roots of the hair hide the skin
    uv: [f32; 2],
    col: [u16; 4], // cloth or hair, times 1 - w; w: 1 skin, 0 cloth
    bi: [u8; 4],   // the fourth 255: hair
    bw: [u8; 4],
    side: f32, // hair: half the width of the lock, to its left or right
}
// one person in this frame
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct Who {
    pub at: [f32; 4],    // where they stand; w: their first bone
    pub slope: [f32; 4], // how the ground rises to x and z; z: 0 a mesh .. 1 a picture; w: tone of the skin
    pub hair: [f32; 4],  // the roots
}
struct Body {
    points: wgpu::Buffer,
    own: wgpu::Buffer, // this person's own triangles: hair, eyes, skirts
    n_own: u32,
    skin: wgpu::BindGroup,
    // what they hold, apart from the rest: it changes often, and the body is dear to make
    held: Option<crate::held::Item>,
    hand: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
}
struct Show {
    id: u32,
    who: u32,
    level: usize,
    seen: bool,
    casts: bool,
}
pub struct Lod {
    corner: Vec<(u32, [f32; 2])>,
    idx: wgpu::Buffer,
    part: [std::ops::Range<u32>; LEVELS],
    bones: wgpu::Buffer,
    whos: wgpu::Buffer,
    pub bg: crate::view::Bound,
    draw: wgpu::RenderPipeline,
    cast: wgpu::RenderPipeline,
    bake: wgpu::RenderPipeline,
    per: usize, // bones of a person
    bodies: HashMap<u32, Body>,
    show: Vec<Show>,
    b: Vec<[f32; 4]>,
    w: Vec<Who>,
}

// Fewer triangles on the same points: one end of an edge after the other is drawn to the other end, where it changes the surface least
// (quadric error). Edges with one side only (seams of the picture, holes) stay.
fn thin(p: &[Vec3], tri: &[u32], want: usize) -> Vec<u32> {
    let mut t: Vec<[u32; 3]> = tri.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    let mut of: Vec<Vec<u32>> = vec![vec![]; p.len()];
    let mut edge: HashMap<(u32, u32), u32> = HashMap::new();
    let mut q = vec![[0.0f64; 10]; p.len()];
    for (i, c) in t.iter().enumerate() {
        let [a, b, d] = c.map(|k| p[k as usize].as_dvec3());
        let m = (b - a).cross(d - a);
        let area = m.length();
        let n = if area > 0.0 { m / area } else { glam::DVec3::Y };
        let w = -n.dot(a);
        let k = [n.x * n.x, n.x * n.y, n.x * n.z, n.x * w, n.y * n.y, n.y * n.z, n.y * w, n.z * n.z, n.z * w, w * w].map(|x| x * area);
        for j in 0..3 {
            of[c[j] as usize].push(i as u32);
            (0..10).for_each(|x| q[c[j] as usize][x] += k[x]);
            let (u, v) = (c[j], c[(j + 1) % 3]);
            *edge.entry((u.min(v), u.max(v))).or_default() += 1;
        }
    }
    let mut fixed = vec![false; p.len()];
    for ((a, b), n) in &edge {
        if *n != 2 {
            (fixed[*a as usize], fixed[*b as usize]) = (true, true);
        }
    }
    let cost = |q: &[[f64; 10]], a: u32, b: u32| {
        let (x, y) = (p[b as usize].as_dvec3(), &q[a as usize]);
        let z = &q[b as usize];
        let k: [f64; 10] = std::array::from_fn(|i| y[i] + z[i]);
        let e = k[0] * x.x * x.x + 2.0 * k[1] * x.x * x.y + 2.0 * k[2] * x.x * x.z + 2.0 * k[3] * x.x + k[4] * x.y * x.y + 2.0 * k[5] * x.y * x.z + 2.0 * k[6] * x.y + k[7] * x.z * x.z + 2.0 * k[8] * x.z + k[9];
        // (equal ones: short edges first)
        (e.max(0.0) + 1e-9 * p[a as usize].distance_squared(p[b as usize]) as f64) as f32
    };
    let mut age = vec![0u32; p.len()];
    let mut heap: BinaryHeap<std::cmp::Reverse<(u32, u32, u32, u32, u32)>> = BinaryHeap::new();
    for (a, b) in edge.keys() {
        for (a, b) in [(*a, *b), (*b, *a)] {
            if !fixed[a as usize] {
                heap.push(std::cmp::Reverse((cost(&q, a, b).to_bits(), a, b, 0, 0)));
            }
        }
    }
    let mut left = t.len();
    let mut gone = vec![false; t.len()];
    let mut ra = Vec::<u32>::new();
    let mut rb = Vec::<u32>::new();
    let mut rc = Vec::<u32>::new();
    let round_into = |of: &[Vec<u32>], t: &[[u32; 3]], gone: &[bool], v: u32, out: &mut Vec<u32>| {
        out.clear();
        for &i in &of[v as usize] {
            if !gone[i as usize] {
                for &x in &t[i as usize] {
                    if x != v {
                        out.push(x);
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
    };
    while left > want {
        let Some(std::cmp::Reverse((_, a, b, x, y))) = heap.pop() else { break };
        if age[a as usize] != x || age[b as usize] != y {
            continue;
        }
        round_into(&of, &t, &gone, a, &mut ra);
        if ra.binary_search(&b).is_err() {
            continue;
        }
        round_into(&of, &t, &gone, b, &mut rb);
        let (mut ia, mut ib, mut shared) = (0usize, 0usize, 0usize);
        while ia < ra.len() && ib < rb.len() {
            match ra[ia].cmp(&rb[ib]) {
                std::cmp::Ordering::Less => ia += 1,
                std::cmp::Ordering::Greater => ib += 1,
                std::cmp::Ordering::Equal => {
                    shared += 1;
                    if shared > 2 {
                        break;
                    }
                    ia += 1;
                    ib += 1;
                }
            }
        }
        if shared != 2 {
            continue;
        }
        // no triangle may turn over
        let ok = of[a as usize].iter().filter(|i| !gone[**i as usize] && !t[**i as usize].contains(&b)).all(|i| {
            let n = |c: [u32; 3]| { let [a, b, c] = c.map(|k| p[k as usize]); (b - a).cross(c - a) };
            let (m, k) = (n(t[*i as usize]), n(t[*i as usize].map(|v| if v == a { b } else { v })));
            let (ml2, kl2) = (m.length_squared(), k.length_squared());
            let d = m.dot(k);
            kl2 > 1e-24 && ml2 > 0.0 && d > 0.0 && d > 0.35 * (ml2 * kl2).sqrt()
        });
        if !ok {
            continue;
        }
        for i in std::mem::take(&mut of[a as usize]) {
            if gone[i as usize] {
                continue;
            }
            if t[i as usize].contains(&b) {
                gone[i as usize] = true;
                left -= 1;
            } else {
                t[i as usize] = t[i as usize].map(|v| if v == a { b } else { v });
                of[b as usize].push(i);
            }
        }
        let k = q[a as usize];
        (0..10).for_each(|i| q[b as usize][i] += k[i]);
        age[a as usize] = u32::MAX;
        age[b as usize] += 1;
        round_into(&of, &t, &gone, b, &mut rc);
        for &c in &rc {
            for (a, b) in [(b, c), (c, b)] {
                if !fixed[a as usize] {
                    heap.push(std::cmp::Reverse((cost(&q, a, b).to_bits(), a, b, age[a as usize], age[b as usize])));
                }
            }
        }
    }
    t.iter().zip(&gone).filter(|(_, g)| !**g).flat_map(|(t, _)| *t).collect()
}

impl Lod {
    #[allow(clippy::too_many_arguments)]
    pub fn new(gpu: &Gpu, d: &Data, sm: &wgpu::ShaderModule, g0: &wgpu::BindGroupLayout, bake_g0: &wgpu::BindGroupLayout, skin: &wgpu::BindGroupLayout, corner: &[(u32, [f32; 2])], tris: &[u32], targets: &[Option<wgpu::ColorTargetState>], bake_targets: &[Option<wgpu::ColorTargetState>], reverse_z: bool) -> Lod {
        use wgpu::util::DeviceExt;
        let dv = &gpu.device;
        // (the same for everybody, and for every studio)
        static THIN: std::sync::OnceLock<Vec<Vec<u32>>> = std::sync::OnceLock::new();
        let sizes = THIN.get_or_init(|| {
            let p: Vec<Vec3> = corner.iter().map(|c| d.pos[c.0 as usize]).collect();
            let mut l = vec![tris.to_vec()];
            for n in &TRIS[1..] {
                let t = thin(&p, l.last().unwrap(), *n);
                l.push(t);
            }
            l
        });
        let (mut idx, mut part) = (vec![], std::array::from_fn(|_| 0..0));
        for (i, l) in sizes.iter().enumerate() {
            part[i] = idx.len() as u32..(idx.len() + l.len()) as u32;
            idx.extend_from_slice(l);
        }
        let idx = dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("people: triangles"), contents: bytemuck::cast_slice(&idx), usage: wgpu::BufferUsages::INDEX });
        let per = d.bones.len();
        let buf = |label, size: usize| dv.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let (bones, whos) = (buf("people: bones", MOST * per * 48), buf("people", MOST * std::mem::size_of::<Who>()));
        use wgpu::ShaderStages as S;
        let ent = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let store = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let gl = dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("people"), entries: &[ent(0, S::VERTEX, store), ent(1, S::VERTEX_FRAGMENT, store)] });
        let bg = crate::landmap::bind(&dv, &wgpu::BindGroupDescriptor {
            label: Some("people"),
            layout: &gl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: bones.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: whos.as_entire_binding() }],
        });

        let vbl = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Point>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm16x4, 4 => Uint8x4, 5 => Unorm8x4, 6 => Float32],
        };
        let layout = |label, l: &[Option<&wgpu::BindGroupLayout>]| dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some(label), bind_group_layouts: l, immediate_size: 0 });
        let pipe = |label, l: &wgpu::PipelineLayout, vs: &str, fs: Option<(&str, &[Option<wgpu::ColorTargetState>])>, compare, count| {
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(l),
                vertex: wgpu::VertexState { module: sm, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(vbl.clone())] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count, ..Default::default() },
                fragment: fs.map(|(f, t)| wgpu::FragmentState { module: sm, entry_point: Some(f), compilation_options: Default::default(), targets: t }),
                multiview_mask: None,
                cache: None,
            })
        };
        let near = if reverse_z { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual };
        let draw = pipe("people", &layout("people", &[Some(g0), Some(skin), Some(&gl)]), "vs_body", Some(("fs_body", targets)), near, 4);
        let cast = pipe("people: shadow", &layout("people: shadow", &[Some(g0), Some(skin), Some(&gl)]), "vs_body_sun", None, wgpu::CompareFunction::LessEqual, 1);
        let bake = pipe("people: pictures", &layout("people: pictures", &[Some(bake_g0), Some(skin), Some(&gl)]), "vs_body_bake", Some(("fs_body_bake", bake_targets)), wgpu::CompareFunction::LessEqual, 1);
        Lod { corner: corner.to_vec(), idx, part, bones, whos, bg, draw, cast, bake, per, bodies: HashMap::new(), show: vec![], b: vec![], w: vec![] }
    }
    pub fn levels(&self) -> [usize; LEVELS] {
        self.part.clone().map(|r| r.len() / 3)
    }
    pub fn shown(&self) -> usize {
        self.show.len()
    }
    pub fn forget(&mut self) {
        self.bodies.clear();
        self.start();
    }
    pub fn forget_one(&mut self, id: u32) {
        self.bodies.remove(&id);
    }
    pub fn start(&mut self) {
        self.show.clear();
        self.b.clear();
        self.w.clear();
    }
    // one more person of this frame; their bones have been written to `bones` before. Returns their number
    pub fn person(&mut self, gpu: &Gpu, id: u32, sc: &mut Scene, mut who: Who, bones: &[[f32; 4]]) -> Option<u32> {
        if self.w.len() >= MOST {
            return None;
        }
        if !self.bodies.contains_key(&id) {
            let b = self.body(gpu, sc);
            self.bodies.insert(id, b);
        }
        if let Some(b) = self.bodies.get_mut(&id).filter(|b| b.held != sc.cloth.held) {
            (b.held, b.hand) = (sc.cloth.held, sc.cloth.held.map(|i| hand(gpu, sc, i)));
        }
        let n = self.w.len() as u32;
        who.at[3] = (n as usize * self.per * 3) as f32;
        self.b.extend_from_slice(bones);
        self.w.push(who);
        Some(n)
    }
    pub fn mesh(&mut self, id: u32, who: u32, level: usize, seen: bool, casts: bool) {
        self.show.push(Show { id, who, level: level.min(LEVELS - 1), seen, casts });
    }
    pub fn send(&self, gpu: &Gpu) {
        if !self.w.is_empty() {
            gpu.queue.write_buffer(&self.bones, 0, bytemuck::cast_slice(&self.b));
            gpu.queue.write_buffer(&self.whos, 0, bytemuck::cast_slice(&self.w));
        }
    }
    fn body(&self, gpu: &Gpu, sc: &mut Scene) -> Body {
        use wgpu::util::DeviceExt;
        sc.ensure_imp_hair();
        let (d, r) = (&sc.d, &sc.rest);
        let n8 = |n: Vec3, w: f32| [n.x, n.y, n.z, w].map(|x| (x.clamp(-1.0, 1.0) * 127.0).round() as i8);
        let u16_ = |c: [f32; 4]| c.map(|x| (x.clamp(0.0, 1.0) * 65535.0).round() as u16);
        // (smooth over the body as it is, whatever made it)
        let mut nrm = vec![Vec3::ZERO; d.nb];
        for f in &d.face {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let [a, b, c] = t.map(|i| r.p[i as usize]);
                let n = (b - a).cross(c - a);
                t.iter().for_each(|i| nrm[*i as usize] += n);
            }
        }
        // (but shoes as they were shaped: the toes folded away inside them would upset it)
        sc.shod.iter().for_each(|i| nrm[*i] = r.n[*i]);
        let mut v: Vec<Point> = self.corner.iter().map(|(i, uv)| {
            let i = *i as usize;
            let n = nrm[i].normalize_or(Vec3::Y);
            let (bi, bw) = d.hung(i);
            let (rgb, off, cloth) = sc.imp_cloth.get(i).copied().unwrap_or(([0.0; 3], 0.0, 0));
            let skin = off <= 0.0;
            Point {
                pos: (r.p[i] + n * off).to_array(),
                nrm: n8(n, if skin { sc.scalp_weights().get(i).copied().unwrap_or(0.0) } else { made_of_cloth(cloth) }),
                uv: *uv,
                col: if skin { [0, 0, 0, 65535] } else { u16_([rgb[0], rgb[1], rgb[2], 0.0]) },
                bi,
                bw: bw.map(|x| (x * 255.0).round() as u8),
                side: 0.0,
            }
        }).collect();
        let head = d.bone("head");
        let (hb, joint) = ([head as u8, 0, 0, 255], r.j[head]);
        let mut idx: Vec<u32> = vec![];
        let rgb = sc.hair_rgb();
        let hat = sc.cloth.hat.as_deref();
        let tuck = |p: Vec3| hat.map_or(p, |h| h.tuck(p));
        for lock in sc.imp_hair.iter().filter(|l| l.len() > 1) {
            let (first, n) = (v.len() as u32, lock.len());
            for (k, p) in lock.iter().enumerate() {
                let along = (lock[(k + 1).min(n - 1)] - lock[k.saturating_sub(1)]).normalize_or(Vec3::NEG_Y);
                let u = k as f32 / (n - 1) as f32;
                let (half, shade) = (0.0115 * (1.0 - 0.52 * u), 0.82 + 0.24 * u);
                for s in [-1.0, 1.0] {
                    v.push(Point { pos: (joint + tuck(*p)).to_array(), nrm: n8(along, 0.0), uv: [0.0; 2], col: u16_([rgb[0] * shade, rgb[1] * shade, rgb[2] * shade, 0.0]), bi: hb, bw: [255, 0, 0, 0], side: half * s });
                }
                if k > 0 {
                    let a = first + (k as u32 - 1) * 2;
                    idx.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
                }
            }
        }
        // the hat, a rigid piece on the head bone: drawn with the hair, so it is in the shadows and the pictures too
        if let Some(h) = hat {
            let first = v.len() as u32;
            v.extend(h.points.iter().map(|&(p, n, c)| Point { pos: (joint + p).to_array(), nrm: n8(n, made_of_cloth(h.cloth)), uv: [0.0; 2], col: u16_([c[0], c[1], c[2], 0.0]), bi: [head as u8, 0, 0, 0], bw: [255, 0, 0, 0], side: 0.0 }));
            idx.extend(h.idx.iter().map(|i| i + first));
        }
        // apron, belt and neck scarf over the clothed body, each point bent with the two points under it
        if sc.cloth.extras.any() {
            use crate::creator::cloth_dress::{sew_extras, under_apron, Stature, Under};
            let under: Vec<Under> = (0..d.nb)
                .filter(|i| under_apron(&d.bones[d.bone_of(*i)].name))
                .map(|i| {
                    let off = sc.imp_cloth.get(i).map_or(0.0, |c| c.1.max(0.0));
                    Under { p: r.p[i] + nrm[i].normalize_or(Vec3::Y) * off, v: i as u32, skin: off <= 0.0 }
                })
                .collect();
            let m = sew_extras(&sc.cloth.extras, &Stature::of(d, r), &under);
            let first = v.len() as u32;
            v.extend(m.points.iter().map(|q| {
                // the four strongest bones of both
                let mut l: Vec<(u8, f32)> = vec![];
                for (on, part) in [(q.on[0], 1.0 - q.mix), (q.on[1], q.mix)] {
                    let (bi, bw) = d.hung(under[on as usize].v as usize);
                    for (b, w) in bi.into_iter().zip(bw) {
                        match l.iter_mut().find(|x| x.0 == b) {
                            Some(x) => x.1 += w * part,
                            None => l.push((b, w * part)),
                        }
                    }
                }
                l.sort_by(|a, b| b.1.total_cmp(&a.1));
                l.resize(4, (0, 0.0));
                let sum: f32 = l.iter().map(|x| x.1).sum::<f32>().max(1e-6);
                let c = q.colour;
                let mut bw: [u8; 4] = std::array::from_fn(|i| (l[i].1 / sum * 255.0) as u8);
                bw[0] += (255 - bw.iter().map(|w| *w as u32).sum::<u32>()) as u8;
                Point { pos: q.p.to_array(), nrm: n8(q.n, made_of_cloth(q.cloth)), uv: [0.0; 2], col: u16_([c[0], c[1], c[2], 0.0]), bi: std::array::from_fn(|i| l[i].0), bw, side: 0.0 }
            }));
            idx.extend(m.idx.iter().map(|i| i + first));
        }
        // the eyes, which the body only has holes for
        for e in ["eye.L", "eye.R"] {
            let b = d.bone(e);
            let (rad, first) = (0.0118 * r.height / 1.70, v.len() as u32);
            const RINGS: u32 = 6;
            const ROUND: u32 = 10;
            for i in 0..=RINGS {
                let (s, c) = (i as f32 / RINGS as f32 * std::f32::consts::FRAC_PI_2 * 1.25).sin_cos();
                for k in 0..ROUND {
                    let (y, x) = (k as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
                    let n = Vec3::new(x * s, y * s, c);
                    let col = if i < 2 { [0.012, 0.010, 0.009] } else if i < 3 { [0.10, 0.060, 0.035] } else { [0.50, 0.47, 0.44] };
                    v.push(Point { pos: (r.j[b] + n * rad).to_array(), nrm: n8(n, 0.0), uv: [0.0; 2], col: u16_([col[0], col[1], col[2], 0.0]), bi: [b as u8, 0, 0, 0], bw: [255, 0, 0, 0], side: 0.0 });
                    if i > 0 {
                        let (a, b) = (first + (i - 1) * ROUND, first + i * ROUND);
                        let m = (k + 1) % ROUND;
                        idx.extend_from_slice(&[a + k, b + k, b + m, a + k, b + m, a + m]);
                    }
                }
            }
        }
        // skirts and the lower parts of long tops: cloth tubes round both legs, the same at every level of mesh
        let (skirt, tri) = sc.cloth.impostor_skirts(d, r);
        let first = v.len() as u32;
        v.extend(skirt.iter().map(|s| Point { pos: s.pos.to_array(), nrm: n8(s.nrm, made_of_cloth(s.cloth)), uv: [0.0; 2], col: u16_([s.col.x, s.col.y, s.col.z, 0.0]), bi: s.bi, bw: s.bw, side: 0.0 }));
        idx.extend(tri.iter().map(|i| first + i));
        let mk = |label, contents: &[u8], usage| gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        Body {
            points: mk("person: points", bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX),
            n_own: idx.len() as u32,
            own: mk("person: own triangles", bytemuck::cast_slice(&idx), wgpu::BufferUsages::INDEX),
            skin: sc.pics[sc.skin].1.bg.clone(),
            held: None,
            hand: None,
        }
    }
    fn put(&self, p: &mut wgpu::RenderPass<'_>, id: u32, who: u32, level: usize, idx_on: &mut bool) {
        let Some(b) = self.bodies.get(&id) else { return };
        p.set_bind_group(1, &b.skin, &[]);
        p.set_vertex_buffer(0, b.points.slice(..));
        if !*idx_on {
            p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
            *idx_on = true;
        }
        p.draw_indexed(self.part[level].clone(), 0, who..who + 1);
        if b.n_own > 0 {
            p.set_index_buffer(b.own.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..b.n_own, 0, who..who + 1);
            *idx_on = false;
        }
        if b.hand.is_some() {
            put_hand(p, b, who);
            *idx_on = false;
        }
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass<'_>, g0: &wgpu::BindGroup) {
        let mut ready = false;
        for s in &self.show {
            if !s.seen {
                continue;
            }
            let Some(b) = self.bodies.get(&s.id) else { continue };
            if !ready {
                p.set_pipeline(&self.draw);
                p.set_bind_group(0, g0, &[]);
                p.set_bind_group(2, &self.bg, &[]);
                p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
                ready = true;
            }
            p.set_bind_group(1, &b.skin, &[]);
            p.set_vertex_buffer(0, b.points.slice(..));
            p.draw_indexed(self.part[s.level].clone(), 0, s.who..s.who + 1);
        }
        if !ready {
            return;
        }
        for s in &self.show {
            if !s.seen {
                continue;
            }
            let Some(b) = self.bodies.get(&s.id) else { continue };
            p.set_bind_group(1, &b.skin, &[]);
            if b.n_own > 0 {
                p.set_vertex_buffer(0, b.points.slice(..));
                p.set_index_buffer(b.own.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..b.n_own, 0, s.who..s.who + 1);
            }
            put_hand(p, b, s.who);
        }
    }
    pub fn cast(&self, p: &mut wgpu::RenderPass<'_>, g0: &wgpu::BindGroup) {
        let mut ready = false;
        for s in &self.show {
            if !s.casts {
                continue;
            }
            let Some(b) = self.bodies.get(&s.id) else { continue };
            if !ready {
                p.set_pipeline(&self.cast);
                p.set_bind_group(0, g0, &[]);
                p.set_bind_group(2, &self.bg, &[]);
                p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
                ready = true;
            }
            p.set_bind_group(1, &b.skin, &[]);
            p.set_vertex_buffer(0, b.points.slice(..));
            p.draw_indexed(self.part[(s.level + 1).min(LEVELS - 1)].clone(), 0, s.who..s.who + 1);
        }
        if !ready {
            return;
        }
        for s in &self.show {
            if !s.casts {
                continue;
            }
            let Some(b) = self.bodies.get(&s.id) else { continue };
            p.set_bind_group(1, &b.skin, &[]);
            if b.n_own > 0 {
                p.set_vertex_buffer(0, b.points.slice(..));
                p.set_index_buffer(b.own.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..b.n_own, 0, s.who..s.who + 1);
            }
            put_hand(p, b, s.who);
        }
    }
    // into disjoint tiles of the impostors' pictures: bodies first (single pipeline + body index buffer bind), then hair/eyes/skirts
    pub fn pictures(&self, p: &mut wgpu::RenderPass<'_>, g0: &wgpu::BindGroup, jobs: &[crate::npc_imp::BakeJob], stride: u32, grid: u32, tile_px: u32) {
        if jobs.is_empty() {
            return;
        }
        let mask = grid - 1;
        p.set_pipeline(&self.bake);
        p.set_bind_group(2, &self.bg, &[]);
        p.set_index_buffer(self.idx.slice(..), wgpu::IndexFormat::Uint32);
        for (i, job) in jobs.iter().enumerate() {
            let Some(b) = self.bodies.get(&job.id) else { continue };
            let tx = (job.tile & mask) * tile_px;
            let ty = (job.tile >> 4) * tile_px;
            p.set_viewport(tx as f32, ty as f32, tile_px as f32, tile_px as f32, 0.0, 1.0);
            p.set_scissor_rect(tx, ty, tile_px, tile_px);
            p.set_bind_group(0, g0, &[i as u32 * stride]);
            p.set_bind_group(1, &b.skin, &[]);
            p.set_vertex_buffer(0, b.points.slice(..));
            p.draw_indexed(self.part[1].clone(), 0, job.who..job.who + 1);
        }
        for (i, job) in jobs.iter().enumerate() {
            let Some(b) = self.bodies.get(&job.id) else { continue };
            if b.n_own == 0 && b.hand.is_none() {
                continue;
            }
            let tx = (job.tile & mask) * tile_px;
            let ty = (job.tile >> 4) * tile_px;
            p.set_viewport(tx as f32, ty as f32, tile_px as f32, tile_px as f32, 0.0, 1.0);
            p.set_scissor_rect(tx, ty, tile_px, tile_px);
            p.set_bind_group(0, g0, &[i as u32 * stride]);
            p.set_bind_group(1, &b.skin, &[]);
            if b.n_own > 0 {
                p.set_vertex_buffer(0, b.points.slice(..));
                p.set_index_buffer(b.own.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed(0..b.n_own, 0, job.who..job.who + 1);
            }
            put_hand(p, b, job.who);
        }
    }
    // into one tile of the impostors' pictures
    #[allow(dead_code)]
    pub fn picture(&self, p: &mut wgpu::RenderPass<'_>, g0: &wgpu::BindGroup, off: u32, id: u32, who: u32) {
        p.set_pipeline(&self.bake);
        p.set_bind_group(0, g0, &[off]);
        p.set_bind_group(2, &self.bg, &[]);
        self.put(p, id, who, 1, &mut false);
    }
}

fn put_hand(p: &mut wgpu::RenderPass<'_>, b: &Body, who: u32) {
    let Some((points, idx, n)) = &b.hand else { return };
    p.set_vertex_buffer(0, points.slice(..));
    p.set_index_buffer(idx.slice(..), wgpu::IndexFormat::Uint32);
    p.draw_indexed(0..*n, 0, who..who + 1);
}
// what somebody holds, as points of the body that go with the right wrist alone
fn hand(gpu: &Gpu, sc: &Scene, item: crate::held::Item) -> (wgpu::Buffer, wgpu::Buffer, u32) {
    use wgpu::util::DeviceExt;
    let w = sc.d.bone("wrist.R");
    let m = crate::held::mesh(item);
    let v: Vec<Point> = crate::held::on_wrist(&sc.d, &sc.rest, item)
        .map(|(p, n, c)| Point {
            pos: (sc.rest.j[w] + p).to_array(),
            nrm: [n.x, n.y, n.z, made_of_cloth(m.cloth)].map(|x| (x.clamp(-1.0, 1.0) * 127.0).round() as i8),
            uv: [0.0; 2],
            col: [c[0], c[1], c[2], 0.0].map(|x| (x * 65535.0).round() as u16),
            bi: [w as u8, 0, 0, 0],
            bw: [255, 0, 0, 0],
            side: 0.0,
        })
        .collect();
    let mk = |label, contents: &[u8], usage| gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
    (mk("person: held", bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX), mk("person: held triangles", bytemuck::cast_slice(&m.idx), wgpu::BufferUsages::INDEX), m.idx.len() as u32)
}

// the bones of somebody as rows of matrices, from the modelled pose to where they are, seen from where they stand
#[inline]
pub fn bones(sc: &Scene, pose: &crate::human::Pose, from: Vec3, out: &mut Vec<[f32; 4]>) {
    out.clear();
    let n = sc.d.bones.len().min(pose.r.len()).min(pose.t.len());
    out.reserve(n * 3);
    for (b, (r, t)) in pose.r.iter().zip(&pose.t).take(n).enumerate() {
        let m = Mat3::from_quat(*r);
        let t = *t - from - m * sc.rest.j[b];
        for i in 0..3 {
            let x = m.row(i);
            out.push([x.x, x.y, x.z, t[i]]);
        }
    }
}

// for the tests: the lowest point of each foot as vs_body draws it, and how far above the ground it is
#[cfg(test)]
pub fn feet(sc: &mut Scene, solid: bool, slope: glam::Vec2) -> Vec<(Vec3, f32)> {
    let mut b = vec![];
    sc.bend_bones(solid, &mut b);
    let mut low = vec![(Vec3::Y * 1e9, 1e9f32); 2];
    let side: Vec<Option<usize>> = sc.d.bones.iter().map(|b| if b.name.contains("foot") || b.name.contains("toe") { Some(b.name.ends_with(".R") as usize) } else { None }).collect();
    let n = &sc.rest.n;
    for v in 0..sc.d.nb {
        let (bi, bw) = sc.d.hung(v);
        let Some(k) = side[bi[0] as usize] else { continue };
        let p = sc.rest.p[v] + n[v] * sc.imp_cloth.get(v).map_or(0.0, |c| c.1);
        let mut o = Vec3::ZERO;
        for i in 0..4 {
            let r = &b[bi[i] as usize * 3..][..3];
            o += bw[i] * Vec3::from_array(std::array::from_fn(|j| r[j][0] * p.x + r[j][1] * p.y + r[j][2] * p.z + r[j][3]));
        }
        let t = ((o.y - 0.15) / 0.8).clamp(0.0, 1.0);
        o.y += slope.dot(glam::Vec2::new(o.x, o.z)) * (1.0 - t * t * (3.0 - 2.0 * t));
        o += Vec3::new(sc.place.x, sc.floor, sc.place.y);
        let h = o.y - crate::world::terrain_h(o.x, o.z);
        if h < low[k].1 {
            low[k] = (o, h);
        }
    }
    low
}
