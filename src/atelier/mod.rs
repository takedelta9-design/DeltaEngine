//! Cloth for the clothes we design ourselves. Every point of it is worked out: nothing follows the bones by itself.
//!
//!   cloth    triangles, each with its own flat coordinates (the sewing pattern, metres): any triangulation of any outline. A seam is two
//!            edges sharing their points, while each side keeps its own place on the flat pattern (this file)
//!   solver   XPBD in small steps (Macklin et al. 2019) on the graphics card (gpu.rs, cloth.wgsl): warp, weft and shear from the flat
//!            pattern, soft bending (Bergou et al. 2006, flat at rest), air, gravity, all in the world's frame, so what a body does to
//!            it is what moves it. Nothing is read back: the card writes the points straight into what is drawn
//!   touch    the skin itself (every triangle of the body, moving between two pictures), the cloth itself (points against triangles,
//!            each staying on the side it was on), the floor and what somebody sits on
//!   design   the flat pieces somebody draws and how they are filled with triangles (pattern.rs), and the board they are drawn on (board.rs)
//!   dress    what is drawn: the cloth with its thickness and its prints, and the stitches, buttons and zips on it (dress.rs, inhand.wgsl)
//! Test pieces, and how all of it sits in the creator: pieces.rs
pub mod board;
pub mod dress;
pub mod worn;
pub mod gpu;
pub mod pattern;
pub mod pieces;
pub mod tailor;
#[cfg(test)]
mod tests;

use glam::{Vec2, Vec3};

const CELL: f32 = 0.04;

#[derive(Clone, Copy)]
pub struct Fabric {
    pub name: &'static str,
    pub density: f32,  // kg a square metre
    pub stretch: f32,  // N/m along warp and weft
    pub shear: f32,    // N/m askew: what makes cloth drape
    pub bend: f32,     // N m
    pub friction: f32,
    pub air: f32,      // how much the air takes hold of it
    pub calm: f32,     // how fast its own movement dies, 1/s
    pub colour: [f32; 3],
    pub made: u32,     // what it shines like (inhand.wgsl)
    pub thick: f32,    // metres
    pub weave: u32,    // what its threads look like from close by (inhand.wgsl): 0 smooth, 1 plain, 2 twill, 3 knitted, 4 grain, 5 pile
}
pub const FABRICS: [Fabric; 10] = [
    Fabric { name: "silk", density: 0.08, stretch: 3000.0, shear: 25.0, bend: 4.0e-7, friction: 0.22, air: 1.3, calm: 0.25, colour: [0.32, 0.015, 0.035], made: 2, thick: 0.0004, weave: 0 },
    Fabric { name: "cotton", density: 0.16, stretch: 6000.0, shear: 140.0, bend: 8.0e-6, friction: 0.5, air: 1.0, calm: 0.5, colour: [0.50, 0.42, 0.28], made: 0, thick: 0.0007, weave: 1 },
    Fabric { name: "denim", density: 0.42, stretch: 20000.0, shear: 900.0, bend: 1.6e-4, friction: 0.65, air: 0.7, calm: 1.2, colour: [0.028, 0.062, 0.155], made: 3, thick: 0.0013, weave: 2 },
    Fabric { name: "linen", density: 0.19, stretch: 9000.0, shear: 170.0, bend: 2.2e-5, friction: 0.5, air: 1.0, calm: 0.6, colour: [0.60, 0.53, 0.40], made: 1, thick: 0.0008, weave: 1 },
    Fabric { name: "jersey", density: 0.18, stretch: 700.0, shear: 90.0, bend: 3.0e-6, friction: 0.5, air: 0.9, calm: 0.6, colour: [0.30, 0.31, 0.33], made: 0, thick: 0.0008, weave: 3 },
    Fabric { name: "knit", density: 0.36, stretch: 450.0, shear: 80.0, bend: 3.0e-5, friction: 0.6, air: 0.8, calm: 1.2, colour: [0.42, 0.20, 0.08], made: 4, thick: 0.0030, weave: 3 },
    Fabric { name: "wool", density: 0.32, stretch: 7000.0, shear: 220.0, bend: 6.0e-5, friction: 0.6, air: 0.8, calm: 1.0, colour: [0.060, 0.062, 0.070], made: 4, thick: 0.0019, weave: 2 },
    Fabric { name: "velvet", density: 0.30, stretch: 5000.0, shear: 120.0, bend: 1.5e-5, friction: 0.6, air: 0.8, calm: 0.9, colour: [0.035, 0.012, 0.085], made: 4, thick: 0.0016, weave: 5 },
    Fabric { name: "leather", density: 0.70, stretch: 26000.0, shear: 3500.0, bend: 4.0e-4, friction: 0.7, air: 0.6, calm: 1.8, colour: [0.045, 0.022, 0.012], made: 5, thick: 0.0016, weave: 4 },
    Fabric { name: "canvas", density: 0.48, stretch: 24000.0, shear: 1600.0, bend: 3.0e-4, friction: 0.65, air: 0.7, calm: 1.5, colour: [0.22, 0.20, 0.11], made: 1, thick: 0.0014, weave: 1 },
];
pub fn fabric(name: &str) -> Option<usize> {
    FABRICS.iter().position(|f| f.name.eq_ignore_ascii_case(name))
}

// what the cloth lies on: the triangles of a body, where their points were a picture ago and where they are now
pub struct Body<'a> {
    pub was: &'a [Vec3],
    pub now: &'a [Vec3],
    pub tris: &'a [[u32; 3]],
}
#[derive(Clone, Copy)]
pub struct Block {
    pub at: Vec3,         // the middle of its upper side
    pub way: Vec3,        // level
    pub span: (f32, f32), // how far it goes that way
    pub half: f32,        // and to both sides
}
#[derive(Clone, Copy, Default)]
pub struct Around {
    pub floor: f32,
    pub block: Option<Block>,
}

#[derive(Clone)]
pub struct Hinge {
    pub v: [u32; 4],
    pub k: [f32; 4],
    pub area: f32,
    pub tris: [u32; 2],
    pub fold: f32, // a crease ironed in: how far it is folded, radians, outwards above 0. 0: flat
}

// a piece as cut and held: what the card starts from
#[derive(Clone)]
pub struct Cloth {
    pub pos: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
    pub uv: Vec<[Vec2; 3]>, // the corners of each on the flat pattern, metres
    pub pins: Vec<(u32, Vec3)>, // point, where it is held
    pub leash: Vec<(u32, u32, f32)>,  // point, pinned point, how far from it the pattern lets it get
    pub rest: Vec<[f32; 4]>, // of each triangle: the inverse of its edges on the pattern
    pub area: Vec<f32>,
    pub hinges: Vec<Hinge>,
    pub soft: Vec<f32>,   // of each triangle: how much softer than the fabric (1: as it is)
    pub keep: Vec<bool>,  // of each point: near a crease that is meant
    pub grip: Vec<bool>,  // of each point: it does not slide on the skin
    pub stuff: Vec<u8>,   // of each triangle: which fabric. Empty: whatever the solver is told
    pub order: Vec<u32>,  // of each point: what lies over what. 64 for every layer of clothing, 8 for what is on top within it, and how high it is in a pleat
    pub out: Vec<Vec3>,   // of each point: away from the body, when it is put on. Empty: nobody said
    pub close: Vec<Vec<u32>>, // the points two edges or fewer away: they are not "the cloth touching itself"
}

impl Cloth {
    // p: the points, tris with their corners on the flat pattern. Points that are sewn together appear once
    pub fn new(pos: Vec<Vec3>, tris: Vec<[u32; 3]>, uv: Vec<[Vec2; 3]>) -> Cloth {
        let n = pos.len();
        let mut rest = Vec::with_capacity(tris.len());
        let mut area = Vec::with_capacity(tris.len());
        for u in &uv {
            let (e1, e2) = (u[1] - u[0], u[2] - u[0]);
            let det = e1.x * e2.y - e2.x * e1.y;
            let a = det.abs() * 0.5;
            assert!(a > 1e-9, "a triangle of the pattern has no size");
            rest.push([e2.y / det, -e2.x / det, -e1.y / det, e1.x / det]);
            area.push(a);
        }
        // every edge two triangles share: how cloth bends there, measured on the pattern
        let mut sides: std::collections::BTreeMap<(u32, u32), Vec<(usize, usize)>> = Default::default();
        for (i, t) in tris.iter().enumerate() {
            for c in 0..3 {
                let (a, b) = (t[c], t[(c + 1) % 3]);
                sides.entry((a.min(b), a.max(b))).or_default().push((i, (c + 2) % 3));
            }
        }
        let mut hinges = vec![];
        for (&(a, b), s) in &sides {
            let [(t0, c0), (t1, c1)] = s[..] else { continue };
            let at = |t: usize, v: u32| uv[t][tris[t].iter().position(|x| *x == v).unwrap()];
            let (x0, x1, x2) = (at(t0, a), at(t0, b), uv[t0][c0]);
            // the other triangle unfolded beside it, by the lengths of its own pattern (it may lie anywhere: across a seam)
            let (y0, y1, y3) = (at(t1, a), at(t1, b), uv[t1][c1]);
            let along = (y1 - y0).normalize();
            let (u, v) = ((y3 - y0).dot(along), (y3 - y0).perp_dot(along).abs());
            let e = (x1 - x0).normalize();
            let mut out = e.perp();
            if out.dot(x2 - x0) > 0.0 {
                out = -out;
            }
            let x3 = x0 + e * u + out * v;
            let cot = |p: Vec2, q: Vec2| p.dot(q) / p.perp_dot(q).abs().max(1e-9);
            let (c01, c02) = (cot(x1 - x0, x2 - x0), cot(x1 - x0, x3 - x0));
            let (c03, c04) = (cot(x0 - x1, x2 - x1), cot(x0 - x1, x3 - x1));
            hinges.push(Hinge { v: [a, b, tris[t0][c0], tris[t1][c1]], k: [c03 + c04, c01 + c02, -c01 - c03, -c02 - c04], area: area[t0] + area[t1], tris: [t0 as u32, t1 as u32], fold: 0.0 });
        }
        let mut ring: Vec<Vec<u32>> = vec![vec![]; n];
        for &(a, b) in sides.keys() {
            ring[a as usize].push(b);
            ring[b as usize].push(a);
        }
        let close = (0..n)
            .map(|i| {
                let mut l: Vec<u32> = ring[i].iter().flat_map(|&j| ring[j as usize].iter().copied().chain([j])).chain([i as u32]).collect();
                l.sort_unstable();
                l.dedup();
                l
            })
            .collect();
        let (soft, grip, keep) = (vec![1.0; area.len()], vec![false; n], vec![false; n]);
        Cloth { pos, tris, uv, stuff: vec![], order: vec![0; n], out: vec![], soft, keep, grip, pins: vec![], leash: vec![], rest, area, hinges, close }
    }
    // A crease along these points: folded over by so many degrees, outwards above 0
    pub fn press(&mut self, line: &[u32], by: f32) {
        let edges: std::collections::HashSet<(u32, u32)> = line.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))).collect();
        for h in self.hinges.iter_mut().filter(|h| edges.contains(&(h.v[0].min(h.v[1]), h.v[0].max(h.v[1])))) {
            // (does its first triangle go round the way the edge goes?)
            let t = self.tris[h.tris[0] as usize];
            let with = (0..3).any(|k| t[k] == h.v[0] && t[(k + 1) % 3] == h.v[1]);
            h.fold = by.to_radians() * if with { 1.0 } else { -1.0 };
        }
    }
    // which fabric a triangle is, and all of them together as one
    pub fn of(&self, t: usize, f: &Fabric) -> Fabric {
        self.stuff.get(t).map_or(*f, |s| FABRICS[*s as usize])
    }
    pub fn mean(&self, f: &Fabric) -> Fabric {
        if self.stuff.is_empty() {
            return *f;
        }
        let all: f32 = self.area.iter().sum();
        let of = |what: &dyn Fn(&Fabric) -> f32| self.stuff.iter().zip(&self.area).map(|(s, a)| what(&FABRICS[*s as usize]) * a).sum::<f32>() / all;
        Fabric { density: of(&|f| f.density), friction: of(&|f| f.friction), air: of(&|f| f.air), calm: of(&|f| f.calm), ..*f }
    }
    pub fn pin(&mut self, i: u32, at: Vec3) {
        self.pos[i as usize] = at;
        self.pins.push((i, at));
    }
    // Elastic in a triangle: along `way` it wants to be only this share of its length, it gives like elastic does, and it holds on to the skin
    pub fn snug(&mut self, t: usize, way: Vec2, share: f32) {
        let u = self.uv[t].map(|p| p + way * (p.dot(way) * (share - 1.0)));
        let (e1, e2) = (u[1] - u[0], u[2] - u[0]);
        let det = e1.perp_dot(e2);
        self.rest[t] = [e2.y / det, -e2.x / det, -e1.y / det, e1.x / det];
        self.soft[t] = 0.08;
        self.tris[t].iter().for_each(|i| self.grip[*i as usize] = true);
    }
    // It is on: where it is too small for who wears it, it is that much bigger from now on. Else it would creep to where they are thinner
    pub fn fit(&mut self, at: &[Vec3]) {
        for (t, r) in self.tris.iter().zip(&mut self.rest) {
            let [a, b, c] = t.map(|i| at[i as usize]);
            // (a band is just as big as it lies there: nothing in it pushes or pulls any more)
            if t.iter().all(|i| self.grip[*i as usize]) {
                let [x, y] = [0, 1].map(|k| (b - a) * r[k] + (c - a) * r[k + 2]);
                let (xx, xy, yy) = (x.dot(x), x.dot(y), y.dot(y));
                let d = (xx * yy - xy * xy).max(0.0).sqrt();
                if d > 0.05 {
                    // the square root of the stretch, turned round
                    let k = 1.0 / ((xx + yy + 2.0 * d).sqrt() * d);
                    let m = [(yy + d) * k, -xy * k, (xx + d) * k];
                    *r = [r[0] * m[0] + r[1] * m[1], r[0] * m[1] + r[1] * m[2], r[2] * m[0] + r[3] * m[1], r[2] * m[1] + r[3] * m[2]];
                }
                continue;
            }
            for k in 0..2 {
                let long = ((b - a) * r[k] + (c - a) * r[k + 2]).length();
                if long > 1.01 {
                    r[k] *= 1.01 / long;
                    r[k + 2] *= 1.01 / long;
                }
            }
        }
    }
    // A band that is pulled tight lies smooth, and its edges run in one line: what the threads fight out among themselves is evened out
    pub fn even(&self, at: &mut [Vec3]) {
        let mut edges = std::collections::HashMap::<(u32, u32), u32>::new();
        for t in &self.tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        // a point of the rim goes by the rim only, and where the band ends (gathers are sewn on there) nothing moves
        let (mut rim, mut ends) = (vec![0u8; at.len()], vec![false; at.len()]);
        for ((a, b), n) in &edges {
            [a, b].map(|i| rim[*i as usize] += (*n == 1) as u8);
        }
        for ((a, b), n) in &edges {
            for (i, j) in [(*a as usize, *b as usize), (*b as usize, *a as usize)] {
                ends[i] |= !self.grip[i] || !self.grip[j] && (rim[i] == 0 || *n == 1);
            }
        }
        for step in 0..24 {
            let mut sum = vec![(Vec3::ZERO, 0.0f32); at.len()];
            for ((a, b), n) in &edges {
                for (i, j) in [(*a as usize, *b as usize), (*b as usize, *a as usize)] {
                    if rim[i] == 0 || *n == 1 {
                        sum[i] = (sum[i].0 + at[j], sum[i].1 + 1.0);
                    }
                }
            }
            // in and out by turns: it gets smooth, not smaller (but first whatever is folded back on itself is pulled out)
            let by = if step < 8 || step % 2 == 0 { 0.5 } else { -0.52 };
            for i in (0..at.len()).filter(|i| !ends[*i] && sum[*i].1 > 1.0 && (rim[*i] == 0 || rim[*i] == 2)) {
                at[i] = at[i] + (sum[i].0 / sum[i].1 - at[i]) * by;
            }
        }
    }
    // Bits that are folded right over are laid flat between what is round them. keep: creases that are meant. The points that moved
    pub fn iron(&self, at: &mut [Vec3], keep: &[bool]) -> Vec<usize> {
        let mut moved = std::collections::BTreeSet::new();
        for _ in 0..24 {
            let face = |a: u32, b: u32, c: u32, at: &[Vec3]| (at[b as usize] - at[a as usize]).cross(at[c as usize] - at[a as usize]);
            let mut bad = vec![false; at.len()];
            for h in &self.hinges {
                let [a, b, c, d] = h.v;
                let (m, n) = (face(a, b, c, at), face(b, a, d, at));
                if m.dot(n) < -0.1 * m.length() * n.length() {
                    h.v.iter().for_each(|i| bad[*i as usize] |= !keep[*i as usize]);
                }
            }
            if !bad.contains(&true) {
                break;
            }
            let mut sum = vec![(Vec3::ZERO, 0.0f32); at.len()];
            for t in &self.tris {
                for k in 0..3 {
                    for o in [t[(k + 1) % 3], t[(k + 2) % 3]] {
                        let s = &mut sum[t[k] as usize];
                        *s = (s.0 + at[o as usize], s.1 + 1.0);
                    }
                }
            }
            for i in (0..at.len()).filter(|i| bad[*i] && sum[*i].1 > 0.0) {
                at[i] = at[i].lerp(sum[i].0 / sum[i].1, 0.7);
                moved.insert(i);
            }
        }
        moved.into_iter().collect()
    }
    // kilograms at every point
    pub fn mass(&self, f: &Fabric) -> Vec<f32> {
        let mut mass = vec![0.0f32; self.pos.len()];
        for (k, (t, a)) in self.tris.iter().zip(&self.area).enumerate() {
            for &i in t {
                mass[i as usize] += a * self.of(k, f).density / 3.0;
            }
        }
        mass
    }
}

// which way each point of a surface faces
pub fn normals(p: &[Vec3], tris: &[[u32; 3]]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; p.len()];
    for t in tris {
        let [a, b, c] = t.map(|v| v as usize);
        let c_ = (p[b] - p[a]).cross(p[c] - p[a]);
        n[a] += c_;
        n[b] += c_;
        n[c] += c_;
    }
    n.iter_mut().for_each(|n| *n = n.normalize_or(Vec3::Y));
    n
}

// the nearest place of a triangle, and its share of each corner (Ericson, Real-Time Collision Detection 5.1.5)
pub fn closest(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, Vec3) {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, Vec3::X);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, Vec3::Y);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, Vec3::new(1.0 - v, v, 0.0));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, Vec3::Z);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, Vec3::new(1.0 - w, 0.0, w));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, Vec3::new(0.0, 1.0 - w, w));
    }
    let k = 1.0 / (va + vb + vc).max(1e-20);
    let (v, w) = (vb * k, vc * k);
    (a + ab * v + ac * w, Vec3::new(1.0 - v - w, v, w))
}

// boxes sorted into cells, to ask what is round a place (the card asks: cloth.wgsl)
struct Grid {
    dim: [usize; 3],
    start: Vec<u32>,
    items: Vec<u32>,
}
impl Grid {
    fn new(lo: Vec3, hi: Vec3, cell: f32, boxes: impl Iterator<Item = (Vec3, Vec3)> + Clone) -> Grid {
        let dim = ((hi - lo) / cell).ceil().to_array().map(|d| (d as usize).clamp(1, 96));
        let cells = dim[0] * dim[1] * dim[2];
        let range = |a: Vec3, b: Vec3| {
            let at = |p: Vec3, k: usize| (((p[k] - lo[k]) / cell).floor().max(0.0) as usize).min(dim[k] - 1);
            let outside = (0..3).any(|k| b[k] < lo[k] || a[k] > lo[k] + dim[k] as f32 * cell);
            (!outside).then(|| ([at(a, 0), at(a, 1), at(a, 2)], [at(b, 0), at(b, 1), at(b, 2)]))
        };
        let mut start = vec![0u32; cells + 1];
        let mut each = vec![];
        for (i, (a, b)) in boxes.enumerate() {
            if let Some((a, b)) = range(a, b) {
                for z in a[2]..=b[2] {
                    for y in a[1]..=b[1] {
                        for x in a[0]..=b[0] {
                            let c = (z * dim[1] + y) * dim[0] + x;
                            start[c + 1] += 1;
                            each.push((c as u32, i as u32));
                        }
                    }
                }
            }
        }
        for c in 0..cells {
            start[c + 1] += start[c];
        }
        let mut next = start.clone();
        let mut items = vec![0; each.len()];
        for (c, i) in each {
            items[next[c as usize] as usize] = i;
            next[c as usize] += 1;
        }
        Grid { dim, start, items }
    }
}
