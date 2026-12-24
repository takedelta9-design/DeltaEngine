// Clothes: cut from the body's own surface (or, for a skirt, wound round it), then left to hang by a cloth simulation after "Neural
// Deformable Optimizer" (nedo.rs). Every step of time is one search for the shape of least energy (weight, stretch, bending, touching the
// body with friction), and the search is done by the optimizer: the learned network, or the same step written by hand.
//   garment  what the tailor decides: kind, lengths, looseness, colour, cloth (`Garment`, saved with the person as "cloth." lines)
//   pattern  which bits of body surface it covers, cut clean along its hems (`cut`, `wind`); a point of cloth knows the skin it came from
//   shape    the pattern on this body at rest: the skin moved outwards and smoothed. This is what the cloth wants to be (`Piece::shape`)
//   drape    the simulation (`Sim`), touching the body as it stands and moves now
// Not done: cloth touching cloth of the same piece (a sleeve can pass through the side of its shirt).
#[path = "nedo.rs"]
pub mod nedo;
use crate::pipes::Keeps;
use super::Scene;
use crate::human::{Data, Person, Pose, Rest};
use glam::{Mat3, Vec3};
use std::collections::HashMap;

// ---------------------------------------------------------------- the simulation
#[derive(Clone, Copy)]
pub struct Stuff {
    pub density: f32, // kg per m2
    pub ke: f32,      // against stretch and shear, N/m
    pub ka: f32,      // against change of area
    pub bend: f32,
    pub friction: f32,
}
// what a point of cloth may not pass this step: the nearest place on a body, which way is out, how far that place moves this step
#[derive(Clone, Copy, Default)]
pub struct Plane {
    p: Vec3,
    n: Vec3,
    by: Vec3,
    r: f32, // how far off the cloth should stay; 0: nothing near
}
pub static SPENT: [std::sync::atomic::AtomicU64; 3] = [const { std::sync::atomic::AtomicU64::new(0) }; 3]; // microseconds: network, finding what is in the way, all
const TOUCH_K: f32 = 1000.0;
const SLIP: f32 = 0.01; // m/s below which friction holds
const GAMMA: f32 = 0.85;
const FAR: f32 = 0.0085; // the farthest a point goes in one step of the optimizer: half of 85% of the reach of 2 cm

pub struct Sim {
    pub x: Vec<Vec3>,
    pub v: Vec<Vec3>,
    v_prev: Vec<Vec3>,
    mass: Vec<f32>,
    pub tri: Vec<[u32; 3]>,
    dm: Vec<[f32; 4]>,
    area: Vec<f32>,
    hinge: Vec<[u32; 4]>, // the two points off the edge, then the edge
    hw: Vec<f32>,
    graph: nedo::Graph,
    hist: nedo::History,
    work: nedo::Work,
    pub hold: Vec<(u32, f32)>, // points held to a place that moves with the body, and how firmly
    pub goal: Vec<Vec3>,
    pub planes: [Vec<Plane>; 2],
    pub stuff: Stuff,
    pub left: f32, // how steep the energy still was when the last step ended, against how steep it began
}
impl Sim {
    pub fn new(x: Vec<Vec3>, tri: Vec<[u32; 3]>, stuff: Stuff) -> Sim {
        let n = x.len();
        let mut edge: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
        let mut hinge = Vec::new();
        for t in &tri {
            for k in 0..3 {
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                let key = (a.min(b), a.max(b));
                match edge.get(&key) {
                    Some(o) => hinge.push([o[0], c, o[1], if o[1] == a { b } else { a }]),
                    None => {
                        edge.insert(key, [c, a]);
                    }
                }
            }
        }
        let graph = nedo::Graph::new(n, edge.keys().copied());
        let mut s = Sim { v: vec![Vec3::ZERO; n], v_prev: vec![Vec3::ZERO; n], mass: vec![0.0; n], dm: vec![], area: vec![], hw: vec![], hinge, graph, hist: nedo::History::new(n), work: Default::default(), hold: vec![], goal: vec![], planes: [vec![Plane::default(); n], vec![Plane::default(); n]], stuff, tri, x, left: 0.0 };
        let at = s.x.clone();
        s.rest(&at);
        s
    }
    // the shape the cloth wants to have
    pub fn rest(&mut self, p: &[Vec3]) {
        self.dm.clear();
        self.area.clear();
        self.mass.iter_mut().for_each(|m| *m = 0.0);
        for t in &self.tri {
            let [a, b, c] = t.map(|i| p[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let l = e1.length().max(1e-6);
            let x = e1 / l;
            let nrm = e1.cross(e2);
            let area = (nrm.length() * 0.5).max(1e-10);
            let y = nrm.cross(x).normalize_or(Vec3::Y);
            let (c0, d) = (e2.dot(x), e2.dot(y).max(1e-6));
            self.dm.push([1.0 / l, -c0 / (l * d), 0.0, 1.0 / d]);
            self.area.push(area);
            for i in t {
                self.mass[*i as usize] += area * self.stuff.density / 3.0;
            }
        }
        self.hw = self.hinge.iter().map(|h| self.stuff.bend * p[h[2] as usize].distance(p[h[3] as usize])).collect();
    }
    // Which way the energy of this step rises at every point, when the cloth is at c. x0: where the step began; to: where the cloth
    // would be if nothing held it. stiff: how hard each point is held, for the optimizer written by hand.
    pub fn slope(&self, c: &[Vec3], x0: &[Vec3], to: &[Vec3], h: f32, g: &mut [Vec3], mut stiff: Option<&mut [f32]>) {
        let m = &self.stuff;
        let (mu, bulk) = (m.ke, m.ka + m.ke);
        let inv_h2 = 1.0 / (h * h);
        for i in 0..c.len() {
            g[i] = (c[i] - to[i]) * (self.mass[i] * inv_h2) + Vec3::Y * (self.mass[i] * 9.81);
        }
        if let Some(s) = stiff.as_deref_mut() {
            for i in 0..c.len() {
                s[i] = self.mass[i] * inv_h2;
            }
        }
        for (k, t) in self.tri.iter().enumerate() {
            let [i, j, l] = t.map(|q| q as usize);
            let (a, b) = (c[j] - c[i], c[l] - c[i]);
            let d = self.dm[k];
            let (f0, f1) = (a * d[0] + b * d[2], a * d[1] + b * d[3]);
            let cr = f0.cross(f1);
            let det = cr.length_squared();
            let dp = if det < 1e-20 { (bulk * (1e-10 - 1.0) - mu) / 2e-10 } else { let jj = det.sqrt(); (bulk * (jj - 1.0) - mu) * (0.5 / jj) };
            let ar = self.area[k];
            let p0 = (f0 * mu + f1.cross(cr) * (2.0 * dp)) * ar;
            let p1 = (f1 * mu + cr.cross(f0) * (2.0 * dp)) * ar;
            let (gj, gl) = (p0 * d[0] + p1 * d[1], p0 * d[2] + p1 * d[3]);
            g[j] += gj;
            g[l] += gl;
            g[i] -= gj + gl;
            if let Some(s) = stiff.as_deref_mut() {
                let k = ar * (mu + bulk);
                let s02 = d[0] + d[2];
                let s13 = d[1] + d[3];
                s[j] += k * (d[0] * d[0] + d[1] * d[1]);
                s[l] += k * (d[2] * d[2] + d[3] * d[3]);
                s[i] += k * (s02 * s02 + s13 * s13);
            }
        }
        for (k, hg) in self.hinge.iter().enumerate() {
            let [x0h, x1, x2, x3] = hg.map(|q| c[q as usize]);
            let (n1, n2, e) = ((x2 - x0h).cross(x3 - x0h), (x3 - x1).cross(x2 - x1), x3 - x2);
            let (l1, l2, le) = (n1.length_squared(), n2.length_squared(), e.length());
            if l1 < 1e-12 || l2 < 1e-12 || le < 1e-6 {
                continue;
            }
            let inv_le = 1.0 / le;
            let e_unit = e * inv_le;
            let th = e_unit.dot(n1.cross(n2)).atan2(n1.dot(n2));
            let (a1, a2) = (n1 * (1.0 / l1), n2 * (1.0 / l2));
            let u = [
                a1 * le,
                a2 * le,
                a1 * (x0h - x3).dot(e_unit) + a2 * (x1 - x3).dot(e_unit),
                -a1 * (x0h - x2).dot(e_unit) - a2 * (x1 - x2).dot(e_unit),
            ];
            let w = self.hw[k];
            let w_th = w * th;
            for q in 0..4 {
                g[hg[q] as usize] -= u[q] * w_th;
            }
            if let Some(s) = stiff.as_deref_mut() {
                for q in 0..4 {
                    s[hg[q] as usize] += w * u[q].length_squared();
                }
            }
        }
        for (k, (i, firm)) in self.hold.iter().enumerate() {
            g[*i as usize] += (c[*i as usize] - self.goal[k]) * *firm;
            if let Some(s) = stiff.as_deref_mut() {
                s[*i as usize] += *firm;
            }
        }
        let eps = SLIP * h;
        let inv_eps = 1.0 / eps;
        for planes in &self.planes {
            for (i, pl) in planes.iter().enumerate().filter(|p| p.1.r > 0.0) {
                let pen = pl.r - (c[i] - pl.p).dot(pl.n);
                if pen <= 0.0 {
                    continue;
                }
                let inv_r = 1.0 / pl.r;
                let load = TOUCH_K * pen * pen * inv_r;
                g[i] -= pl.n * load;
                let u = c[i] - x0[i] - pl.by;
                let ut = u - pl.n * u.dot(pl.n);
                let sl = ut.length();
                let f1 = if sl < eps { let q = sl * inv_eps; 2.0 * q - q * q } else { 1.0 };
                if sl > 1e-12 {
                    g[i] += ut * (m.friction * load * f1 / sl);
                }
                if let Some(s) = stiff.as_deref_mut() {
                    s[i] += 2.0 * TOUCH_K * pen * inv_r + m.friction * load * 2.0 / eps.max(sl);
                }
            }
        }
    }
    // the energy itself, only to check the slope against
    pub fn energy(&self, c: &[Vec3], x0: &[Vec3], to: &[Vec3], h: f32) -> f64 {
        let m = &self.stuff;
        let (mu, bulk) = (m.ke as f64, (m.ka + m.ke) as f64);
        let mut e = 0.0f64;
        for i in 0..c.len() {
            e += (c[i] - to[i]).length_squared() as f64 * self.mass[i] as f64 / (2.0 * (h * h) as f64) + (self.mass[i] * 9.81 * c[i].y) as f64;
        }
        for (k, t) in self.tri.iter().enumerate() {
            let [i, j, l] = t.map(|q| q as usize);
            let (a, b) = (c[j] - c[i], c[l] - c[i]);
            let d = self.dm[k];
            let (f0, f1) = (a * d[0] + b * d[2], a * d[1] + b * d[3]);
            let jj = (f0.cross(f1).length_squared() as f64).max(1e-20).sqrt();
            e += self.area[k] as f64 * (0.5 * mu * ((f0.length_squared() + f1.length_squared()) as f64 - 2.0 * jj) + 0.5 * bulk * (jj - 1.0) * (jj - 1.0));
        }
        for (k, hg) in self.hinge.iter().enumerate() {
            let [a, b, x2, x3] = hg.map(|q| c[q as usize]);
            let (n1, n2, ed) = ((x2 - a).cross(x3 - a), (x3 - b).cross(x2 - b), x3 - x2);
            if n1.length_squared() < 1e-12 || n2.length_squared() < 1e-12 || ed.length() < 1e-6 {
                continue;
            }
            let th = ed.normalize().dot(n1.cross(n2)).atan2(n1.dot(n2));
            e += 0.5 * (self.hw[k] * th * th) as f64;
        }
        for (k, (i, firm)) in self.hold.iter().enumerate() {
            e += 0.5 * (*firm * (c[*i as usize] - self.goal[k]).length_squared()) as f64;
        }
        let eps = SLIP * h;
        for planes in &self.planes {
            for (i, pl) in planes.iter().enumerate().filter(|p| p.1.r > 0.0) {
                let pen = pl.r - (c[i] - pl.p).dot(pl.n);
                if pen > 0.0 {
                    e += (TOUCH_K * pen * pen * pen / (3.0 * pl.r)) as f64;
                    let _ = (eps, x0); // friction has no energy of its own here: it is left out of the check
                }
            }
        }
        e
    }
    // a move from `from` by `d`, cut short before it goes through anything
    fn stop(&self, from: Vec3, d: Vec3, i: usize) -> Vec3 {
        let mut t = 1.0f32;
        for planes in &self.planes {
            let pl = &planes[i];
            if pl.r <= 0.0 {
                continue;
            }
            let s0 = (from - pl.p).dot(pl.n) - pl.r * 0.2;
            let s1 = s0 + d.dot(pl.n);
            if s0 < 0.0 {
                if s1 < s0 {
                    t = 0.0;
                }
            } else if s1 < 0.0 {
                t = t.min(GAMMA * s0 / (s0 - s1));
            }
        }
        d * t
    }
    // One step of time. neural: the learned optimizer; None: the one written by hand. Returns how many times the slope was worked out
    pub fn step(&mut self, h: f32, turns: usize, net: Option<&nedo::Net>) -> usize {
        let n = self.x.len();
        // anything the body has moved into is put back outside first
        for planes in &self.planes {
            for (i, pl) in planes.iter().enumerate().filter(|p| p.1.r > 0.0) {
                let d = (self.x[i] - pl.p).dot(pl.n);
                let r02 = pl.r * 0.2;
                if d < r02 {
                    self.x[i] += pl.n * (r02 - d);
                }
            }
        }
        let x0 = self.x.clone();
        let to: Vec<Vec3> = (0..n).map(|i| x0[i] + self.v[i] * h).collect();
        // the first guess: where it would fly to, with as much of the fall as it fell the step before
        let mut c: Vec<Vec3> = (0..n).map(|i| {
            let fall = ((self.v_prev[i].y - self.v[i].y) * h).clamp(0.0, 9.81 * h * h);
            x0[i] + self.stop(x0[i], (to[i] - Vec3::Y * fall - x0[i]).clamp_length_max(FAR * 3.0), i)
        }).collect();
        let mut g = vec![Vec3::ZERO; n];
        let mut stiff = vec![0.0f32; if net.is_some() { 0 } else { n }];
        let (mut first, mut count) = (0.0f32, 0);
        for turn in 0..turns {
            self.slope(&c, &x0, &to, h, &mut g, if net.is_some() { None } else { Some(&mut stiff) });
            count += 1;
            let steep = g.iter().map(|v| v.length_squared()).sum::<f32>().sqrt();
            if turn == 0 {
                first = steep.max(1e-20);
            }
            let dx = match net {
                Some(net) => {
                    let t = std::time::Instant::now();
                    let dx = net.step(&self.graph, &g, &mut self.hist, &mut self.work);
                    SPENT[0].fetch_add(t.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed);
                    dx
                }
                None => {
                    count += 1;
                    let mut hist = std::mem::replace(&mut self.hist, nedo::History::new(0));
                    let dx = nedo::hand(&c, &g, &stiff, &mut hist, &mut |p, out| self.slope(p, &x0, &to, h, out, None));
                    self.hist = hist;
                    dx
                }
            };
            let moved: Vec<Vec3> = (0..n).map(|i| self.stop(c[i], dx[i].clamp_length_max(FAR), i)).collect();
            for i in 0..n {
                c[i] += moved[i];
            }
            self.hist.done(&g, moved.into_iter(), FAR);
        }
        self.slope(&c, &x0, &to, h, &mut g, None);
        self.left = g.iter().map(|v| v.length_squared()).sum::<f32>().sqrt() / first.max(1e-20);
        self.v_prev.copy_from_slice(&self.v);
        let inv_h = 1.0 / h;
        for i in 0..n {
            self.v[i] = ((c[i] - x0[i]) * inv_h).clamp_length_max(12.0);
            self.x[i] = c[i];
        }
        // nothing is left under the skin, whatever the search made of it
        for planes in &self.planes {
            for (i, pl) in planes.iter().enumerate().filter(|p| p.1.r > 0.0) {
                let d = (self.x[i] - pl.p).dot(pl.n);
                let r05 = pl.r * 0.5;
                if d < r05 {
                    self.x[i] += pl.n * (r05 - d);
                    let into = self.v[i].dot(pl.n).min(0.0);
                    self.v[i] -= pl.n * into;
                }
            }
        }
        count
    }
    pub fn still(&mut self) {
        self.v.iter_mut().chain(self.v_prev.iter_mut()).for_each(|v| *v = Vec3::ZERO);
        self.hist = nedo::History::new(self.x.len());
    }
}

// ---------------------------------------------------------------- what cloth may not pass: the body, or the garment under it
fn closest(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> [f32; 3] {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return [1.0, 0.0, 0.0];
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return [0.0, 1.0, 0.0];
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return [1.0 - v, v, 0.0];
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return [0.0, 0.0, 1.0];
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return [1.0 - w, 0.0, w];
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return [0.0, 1.0 - w, w];
    }
    let k = 1.0 / (va + vb + vc);
    [1.0 - (vb + vc) * k, vb * k, vc * k]
}
// the triangles of a surface, and which of them meet at each point
pub struct Shell {
    tri: Vec<[u32; 3]>,
    start: Vec<u32>,
    of: Vec<u32>,
    points: Vec<u32>, // the points that have triangles
}
impl Shell {
    pub fn new(n: usize, tri: Vec<[u32; 3]>) -> Shell {
        let mut start = vec![0u32; n + 1];
        for t in &tri {
            for i in t {
                start[*i as usize + 1] += 1;
            }
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut at = start.clone();
        let mut of = vec![0u32; start[n] as usize];
        for (k, t) in tri.iter().enumerate() {
            for i in t {
                of[at[*i as usize] as usize] = k as u32;
                at[*i as usize] += 1;
            }
        }
        let points = (0..n as u32).filter(|i| start[*i as usize + 1] > start[*i as usize]).collect();
        Shell { tri, start, of, points }
    }
    pub fn normals(&self, p: &[Vec3]) -> Vec<Vec3> {
        let mut n = Vec::new();
        self.normals_into(p, &mut n);
        n
    }
    pub fn normals_into(&self, p: &[Vec3], out: &mut Vec<Vec3>) {
        out.clear();
        out.resize(p.len(), Vec3::ZERO);
        for t in &self.tri {
            let [a, b, c] = t.map(|i| p[i as usize]);
            let f = (b - a).cross(c - a);
            for i in t {
                out[*i as usize] += f;
            }
        }
        for v in out.iter_mut() {
            *v = v.normalize_or(Vec3::Y);
        }
    }
    // For every point of cloth: the nearest place on this surface (now at p, before at prev), if one is within reach.
    // r: how far off the cloth is to stay
    pub fn planes(&self, p: &[Vec3], nrm: &[Vec3], prev: &[Vec3], cloth: &[Vec3], reach: f32, r: f32, out: &mut [Plane]) {
        let mut scr = PlanesScratch::default();
        self.planes_with(p, nrm, prev, cloth, reach, r, out, &mut scr);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn planes_with(&self, p: &[Vec3], nrm: &[Vec3], prev: &[Vec3], cloth: &[Vec3], reach: f32, r: f32, out: &mut [Plane], scr: &mut PlanesScratch) {
        let inv_cell = 1.0 / reach;
        let reach2 = reach * reach;
        let (lo, hi) = self.points.iter().fold((Vec3::MAX, Vec3::MIN), |a, i| (a.0.min(p[*i as usize]), a.1.max(p[*i as usize])));
        let dim = ((hi - lo) * inv_cell).floor().as_ivec3() + 1;
        let at = |q: Vec3| ((q - lo) * inv_cell).floor().as_ivec3();
        let key = |c: glam::IVec3| ((c.z * dim.y + c.y) * dim.x + c.x) as usize;
        let cell_count = (dim.x * dim.y * dim.z) as usize + 1;
        scr.start.clear();
        scr.start.resize(cell_count, 0);
        scr.cells.clear();
        scr.cells.reserve(self.points.len());
        for &i in &self.points {
            let k = key(at(p[i as usize]));
            scr.cells.push(k as u32);
            scr.start[k + 1] += 1;
        }
        for i in 0..scr.start.len() - 1 {
            scr.start[i + 1] += scr.start[i];
        }
        scr.fill.clear();
        scr.fill.extend_from_slice(&scr.start);
        scr.item.clear();
        scr.item.resize(self.points.len(), 0);
        for (&i, &k) in self.points.iter().zip(&scr.cells) {
            let ku = k as usize;
            scr.item[scr.fill[ku] as usize] = i;
            scr.fill[ku] += 1;
        }
        let start = &scr.start;
        let item = &scr.item;
        for (x, o) in cloth.iter().zip(out.iter_mut()) {
            o.r = 0.0;
            let c = at(*x);
            let mut best = (u32::MAX, reach2);
            for dz in -1..=1 {
                for dy in -1..=1 {
                    let (cy, cz) = (c.y + dy, c.z + dz);
                    if cy < 0 || cz < 0 || cy >= dim.y || cz >= dim.z {
                        continue;
                    }
                    let (x0, x1) = ((c.x - 1).max(0), (c.x + 1).min(dim.x - 1));
                    if x0 > x1 {
                        continue;
                    }
                    let (a, b) = (start[key(glam::IVec3::new(x0, cy, cz))], start[key(glam::IVec3::new(x1, cy, cz)) + 1]);
                    for &i in &item[a as usize..b as usize] {
                        let d = p[i as usize].distance_squared(*x);
                        if d < best.1 {
                            best = (i, d);
                        }
                    }
                }
            }
            if best.0 == u32::MAX {
                continue;
            }
            // the nearest point is a corner of the nearest triangle, nearly always
            let mut near = (f32::MAX, 0usize, [0.0f32; 3]);
            for &t in &self.of[self.start[best.0 as usize] as usize..self.start[best.0 as usize + 1] as usize] {
                let [a, b, c] = self.tri[t as usize].map(|i| p[i as usize]);
                let w = closest(*x, a, b, c);
                let d = (a * w[0] + b * w[1] + c * w[2]).distance_squared(*x);
                if d < near.0 {
                    near = (d, t as usize, w);
                }
            }
            let t = self.tri[near.1].map(|i| i as usize);
            let w = near.2;
            let mix = |v: &[Vec3]| v[t[0]] * w[0] + v[t[1]] * w[1] + v[t[2]] * w[2];
            let (q, n) = (mix(p), mix(nrm).normalize_or(Vec3::Y));
            let off = *x - q;
            let d = off.length();
            let inside = off.dot(n) < 0.0;
            // which way is out: straight away from the nearest place, or, from inside or very near, the way the surface faces
            let dir = if inside || d < 1e-4 { n } else { (off * (1.0 / d)).lerp(n, 0.5).normalize_or(n) };
            *o = Plane { p: q, n: dir, by: q - mix(prev), r };
        }
    }
}

#[derive(Default)]
pub struct PlanesScratch {
    start: Vec<u32>,
    fill: Vec<u32>,
    item: Vec<u32>,
    cells: Vec<u32>,
}

// ---------------------------------------------------------------- garments
const TUBE: usize = 56; // points round the trunk of a top
#[path = "drape.rs"]
mod drape;
#[path = "hang.rs"]
pub(crate) mod hang;
#[path = "tailoring.rs"]
mod tailoring;
#[path = "collar.rs"]
mod collar;
#[path = "cuts.rs"]
pub mod cuts;
pub use tailoring::*;
pub const SLOTS: [&str; 3] = ["top", "bottom", "outer"];
// name, slot, kind (0 top, 1 legs, 2 skirt), how it comes
pub const WEARS: [(&str, usize, usize, [f32; 8]); 23] = [
    //            length sleeves/width/flare tightness neck/rise colour shade strength cloth
    ("crop top", 0, 0, [0.20, 0.10, 0.80, 0.45, 0.95, 0.80, 0.55, 0.00]),
    ("vest", 0, 0, [0.70, 0.00, 0.62, 0.55, 0.60, 0.88, 0.05, 0.00]),
    ("t-shirt", 0, 0, [0.80, 0.27, 0.62, 0.30, 0.58, 0.82, 0.10, 0.00]),
    ("long sleeve", 0, 0, [0.80, 1.00, 0.68, 0.25, 0.60, 0.25, 0.20, 0.00]),
    ("shirt", 0, 0, [0.92, 1.00, 0.55, 0.22, 0.07, 0.50, 0.55, 0.20]),
    ("blouse", 0, 0, [0.75, 0.62, 0.32, 0.70, 0.12, 0.90, 0.10, 0.40]),
    ("sweater", 0, 0, [0.88, 1.00, 0.28, 0.12, 0.08, 0.55, 0.45, 0.80]),
    ("tunic", 0, 0, [0.12, 0.45, 0.30, 0.40, 0.30, 0.50, 0.50, 0.20]),
    ("jacket", 0, 0, [0.85, 1.00, 0.15, 0.55, 0.08, 0.18, 0.60, 1.00]),
    ("dress", 0, 0, [0.45, 0.12, 0.45, 0.60, 0.97, 0.40, 0.70, 0.40]),
    ("long coat", 0, 0, [0.70, 1.00, 0.10, 0.35, 0.60, 0.16, 0.30, 0.80]),
    ("briefs", 1, 1, [0.00, 0.00, 0.85, 0.20, 0.60, 0.85, 0.05, 0.00]),
    ("shorts", 1, 1, [0.14, 0.55, 0.50, 0.45, 0.10, 0.55, 0.30, 0.20]),
    ("bermudas", 1, 1, [0.36, 0.45, 0.45, 0.45, 0.30, 0.45, 0.40, 0.20]),
    ("leggings", 1, 1, [0.96, 0.00, 0.90, 0.55, 0.70, 0.10, 0.20, 0.00]),
    ("trousers", 1, 1, [1.00, 0.30, 0.55, 0.50, 0.62, 0.22, 0.45, 0.60]),
    ("wide trousers", 1, 1, [1.00, 0.60, 0.40, 0.60, 0.28, 0.30, 0.45, 0.20]),
    ("capris", 1, 1, [0.70, 0.20, 0.65, 0.50, 0.55, 0.75, 0.15, 0.20]),
    ("mini skirt", 1, 2, [0.10, 0.35, 0.75, 0.40, 0.02, 0.12, 0.30, 0.60]),
    ("pencil skirt", 1, 2, [0.38, 0.00, 0.90, 0.60, 0.60, 0.14, 0.20, 0.80]),
    ("skirt", 1, 2, [0.30, 0.45, 0.70, 0.50, 0.97, 0.35, 0.60, 0.20]),
    ("long skirt", 1, 2, [0.85, 0.55, 0.70, 0.50, 0.45, 0.40, 0.35, 0.40]),
    // not chosen by itself: what hangs from the waist of a tunic, dress or coat (`Garment::below`)
    ("skirt of a dress", 2, 2, [0.5; 8]),
];
// tops that go on below the waist as one tube round both legs, and how much that tube widens
const LONG: [(&str, f32); 3] = [("tunic", 0.25), ("dress", 0.50), ("long coat", 0.12)];
// The cloths a garment can be made of, as the simulation feels them: weight, how hard it is to stretch and to bend, how it grips.
// Set against each other after what such cloth weighs and how it hangs; not measured.
pub const CLOTHS: [(&str, Stuff, [f32; 3]); 6] = [
    //                                                                                       pull back, calm, how far it may swing
    ("cloth: cotton", Stuff { density: 0.16, ke: 80.0, ka: 160.0, bend: 1.5e-4, friction: 0.6 }, [90.0, 7.0, 1.0]),
    ("cloth: linen", Stuff { density: 0.20, ke: 192.0, ka: 384.0, bend: 8.0e-4, friction: 0.5 }, [120.0, 8.0, 0.9]),
    ("cloth: silk", Stuff { density: 0.08, ke: 128.0, ka: 256.0, bend: 2.0e-5, friction: 0.2 }, [45.0, 3.5, 1.5]),
    ("cloth: denim", Stuff { density: 0.42, ke: 240.0, ka: 480.0, bend: 4.0e-3, friction: 0.7 }, [220.0, 12.0, 0.45]),
    ("cloth: wool", Stuff { density: 0.32, ke: 104.0, ka: 208.0, bend: 1.2e-3, friction: 0.75 }, [110.0, 10.0, 0.75]),
    ("cloth: leather", Stuff { density: 0.60, ke: 240.0, ka: 480.0, bend: 1.2e-2, friction: 0.8 }, [300.0, 14.0, 0.3]),
];
pub const KNOBS: [[&str; 8]; 3] = [
    ["length", "sleeves", "tightness", "neckline", "colour", "shade", "colour strength", "cloth"],
    ["length", "leg width", "tightness", "rise", "colour", "shade", "colour strength", "cloth"],
    ["length", "flare", "tightness", "rise", "colour", "shade", "colour strength", "cloth"],
];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Garment {
    pub layer: usize,
    pub design: [f32; 16],
    pub profile: [f32; 8],
    pub motion: [f32; 3],
    pub wear: usize, // which of WEARS it began as
    pub cut: u8,     // from 1: which of the real garments is seen in its place (cuts.rs)
    pub k: [f32; 8],
}
impl Garment {
    fn kind(&self) -> usize {
        WEARS[self.wear].2
    }
    fn slot(&self) -> usize {
        self.layer
    }
    fn stuff(&self) -> Stuff {
        CLOTHS[self.cloth()].1
    }
    // which of CLOTHS: the last slider, in steps
    pub fn cloth(&self) -> usize {
        ((self.k[7] * (CLOTHS.len() - 1) as f32).round() as usize).min(CLOTHS.len() - 1)
    }
    // how loose it is cut, 0 to 1, and how much smaller than the body it is sewn when it is tighter than snug (it then stretches on)
    // the part below the waist of a top that has one: same cloth and colour, its length is the top's length slider
    fn below(&self) -> Option<Garment> {
        let flare = LONG.iter().find(|l| l.0 == WEARS[self.wear].0)?.1;
        let mut k = self.k;
        (k[1], k[3]) = (flare, 0.8);
        Some(Garment { wear: WEARS.len() - 1, k, ..*self })
    }
    // a top that ends at the shoulders
    pub fn sleeveless(&self) -> bool {
        self.kind() == 0 && self.k[1] < 0.08
    }
    fn loose(&self) -> f32 {
        1.0 - self.k[2]
    }
    fn shrink(&self) -> f32 {
        if self.kind() == 2 { 1.0 } else { 1.0 - 0.12 * ((self.k[2] - 0.7) / 0.3).clamp(0.0, 1.0) }
    }
    pub fn colour(&self) -> Vec3 {
        dye(&self.k[4..7])
    }
    // Ease and width also affect bindings and motion limits.
    fn same_cut(&self, o: &Garment, fine: bool, was: bool) -> bool {
        self.layer == o.layer && self.wear == o.wear && self.cut == o.cut && fine == was
            && self.k[..4] == o.k[..4] && self.cloth() == o.cloth() && self.design[..5] == o.design[..5] && self.profile==o.profile
    }
}
// a point of cloth and the skin it belongs to
#[derive(Clone, Copy)]
struct Bind {
    w: [(u32, f32); 8],
    ease: f32,  // metres off the skin
    hold: f32,  // a waistband: held to its place on the body
    rigid: bool, // moves with the hips as a whole (a skirt below its band)
    off: Vec3,  // where it is at rest, seen from its skin
}
impl Bind {
    fn at(&self, p: &[Vec3]) -> Vec3 {
        let mut sum = Vec3::ZERO;
        for &(i, w) in &self.w {
            if w == 0.0 {
                continue;
            }
            sum += p[i as usize] * w;
        }
        sum
    }
    fn mix(l: &[(&Bind, f32)]) -> Bind {
        let mut w: Vec<(u32, f32)> = Vec::with_capacity(l.len() * 8);
        let (mut ease, mut hold) = (0.0f32, 0.0f32);
        for (b, k) in l {
            ease += b.ease * k;
            hold += b.hold * k;
            for (i, x) in b.w.iter().filter(|q| q.1 > 0.0) {
                match w.iter_mut().find(|q| q.0 == *i) {
                    Some(q) => q.1 += x * k,
                    None => w.push((*i, x * k)),
                }
            }
        }
        w.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
        w.truncate(8);
        let inv_sum = 1.0 / w.iter().map(|q| q.1).sum::<f32>();
        let mut o = [(w[0].0, 0.0); 8];
        for (k, q) in w.iter().enumerate() {
            o[k] = (q.0, q.1 * inv_sum);
        }
        Bind { w: o, ease, hold, rigid: l[0].0.rigid, off: Vec3::ZERO }
    }
}
// how far a place of the cloth is from the edge of the nearer armhole, metres: less than nothing in the hole
fn armhole(holes: &[(Vec3, Vec3, f32); 2], q: Vec3) -> f32 {
    holes.iter().map(|(a, e, r)| {
        let t = ((q - *a).dot(*e - *a) / a.distance_squared(*e)).max(0.0);
        q.distance(*a + (*e - *a) * t) - r
    }).fold(f32::MAX, f32::min)
}
// How high the edge of the opening for the neck lies, seen from the front and from the back
#[derive(Clone, Copy)]
struct Neckline {
    half: f32,  // how far beside the middle it lies on the shoulders
    side: f32,  // how high there, at the nape and in front
    back: f32,
    front: f32,
    sharp: f32, // in front: 0 round to 1 pointed
}
impl Neckline {
    fn at(&self, x: f32, ahead: bool) -> f32 {
        let u = (x.abs() / self.half).min(1.0);
        if !ahead {
            return self.back + (self.side - self.back) * u * u * u;
        }
        let round = 0.35 * (1.0 - (1.0 - u * u).sqrt()) + 0.65 * u * u;
        self.front + (self.side - self.front) * (round * (1.0 - self.sharp) + u * self.sharp)
    }
}
// what is known of the body before any cloth is cut
pub struct Tailor {
    base: Rest,          // the body nobody has changed yet: patterns are cut on it, so a cut does not change with the sliders
    class: Vec<u8>,      // 0 none of the below, 1 trunk, 2 3 arms, 4 5 legs, 6 neck, 7 hands, 8 feet
    along: Vec<f32>,     // arms: 0 shoulder, 1 elbow, 2 wrist; legs: 0 hip, 1 knee, 2 ankle
    next: Vec<u32>,      // a neighbour of each point, to tell which way the skin has turned
    ring: Vec<Vec<u32>>,
    crotch: f32,
    nape: f32,           // how far above the joint of the neck a collar lies
    body: Shell,
    root: usize,
    shoulders: [usize; 2],
}
impl Tailor {
    fn new(d: &Data, c: &Person) -> Tailor {
        let base = d.rest(&Person { base: d.recipe(), own: Default::default(), smile: 0.0, detail: super::DETAIL_DEFAULT, ..c.clone() });
        let j = |n: &str| base.j[d.bone(n)];
        let mut class = vec![0u8; d.nb];
        let mut along = vec![0.0f32; d.nb];
        for v in 0..d.nb {
            let n = d.bones[d.bone_of(v)].name.as_str();
            let side = n.ends_with(".R") as u8;
            let run = |a: Vec3, b: Vec3, c: Vec3| {
                let (u1, u2) = ((base.p[v] - a).dot(b - a) / (b - a).length_squared(), (base.p[v] - b).dot(c - b) / (c - b).length_squared());
                if u2 > 0.0 { 1.0 + u2 } else { u1.min(1.0) }
            };
            let e = [".L", ".R"][side as usize];
            if n.starts_with("upperarm") || n.starts_with("lowerarm") {
                class[v] = 2 + side;
                along[v] = run(j(&format!("upperarm01{}", e)), j(&format!("lowerarm01{}", e)), j(&format!("wrist{}", e)));
            } else if n.starts_with("upperleg") || n.starts_with("lowerleg") {
                class[v] = 4 + side;
                along[v] = run(j(&format!("upperleg01{}", e)), j(&format!("lowerleg01{}", e)), j(&format!("foot{}", e)));
            } else if ["spine", "breast", "clavicle", "shoulder", "root", "pelvis"].iter().any(|s| n.starts_with(s)) {
                class[v] = 1;
            } else if n.starts_with("neck") {
                class[v] = 6;
            } else if n.starts_with("foot") || n.starts_with("toe") {
                class[v] = 8;
            } else if n.starts_with("wrist") || n.starts_with("metacarpal") {
                class[v] = 7;
            }
        }
        let mut ring = vec![Vec::new(); d.nb];
        for f in d.face.iter().map(crate::human::around) {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                if !ring[a as usize].contains(&b) {
                    ring[a as usize].push(b);
                    ring[b as usize].push(a);
                }
            }
        }
        let next = (0..d.nb).map(|v| ring[v].first().copied().unwrap_or(v as u32)).collect();
        let crotch = (0..d.nb).filter(|v| matches!(class[*v], 1 | 4 | 5) && base.p[*v].x.abs() < 0.012 && base.p[*v].y < j("root").y + 0.05).map(|v| base.p[v].y).fold(f32::MAX, f32::min);
        let tri: Vec<[u32; 3]> = d.face.iter().filter(|f| f.iter().all(|v| class[*v as usize] > 0)).flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]).filter(|t| t[1] != t[2]).collect();
        // The collar goes where the neck comes out of the shoulders: as high as the trunk is still a little wider than a neck. Where the joint
        // of the neck lies says little about that, it differs from skeleton to skeleton
        let (joint, size) = (j("neck01").y, base.height / 1.65);
        let wide = |y: f32| (0..d.nb).filter(|v| matches!(class[*v], 1 | 6) && (base.p[*v].y - y).abs() < 0.008 * size).map(|v| base.p[v].x.abs()).fold(0.0, f32::max);
        let nape = (0..24).map(|i| i as f32 * 0.004 * size).filter(|up| wide(joint + up) > 0.070 * size).fold(0.0, f32::max);
        Tailor { class, along, next, ring, crotch, nape, body: Shell::new(d.nb, tri), root: d.bone("root"), shoulders: [d.bone("upperarm01.L"),d.bone("upperarm01.R")], base }
    }
    // how the skin lies at a point: across, along, out
    // the same for a point of cloth that belongs to several points of skin: which way is out is their mean, so one sharp
    // bump of the skin (a nipple) neither lifts nor turns the cloth over it
    fn frame_of(&self, p: &[Vec3], n: &[Vec3], b: &Bind) -> Mat3 {
        let v = b.w[0].0 as usize;
        let out = b.w.iter().map(|(i, w)| n[*i as usize] * *w).sum::<Vec3>().normalize_or(n[v]);
        let t = (p[self.next[v] as usize] - p[v]).reject_from(out).normalize_or(out.any_orthonormal_vector());
        Mat3::from_cols(t, out.cross(t), out)
    }
    fn frame(&self, p: &[Vec3], n: &[Vec3], v: usize) -> Mat3 {
        let t = (p[self.next[v] as usize] - p[v]).reject_from(n[v]).normalize_or(n[v].any_orthonormal_vector());
        Mat3::from_cols(t, n[v].cross(t), n[v])
    }
    // The pattern of a top or of trousers: the faces of the body it covers, its hems moved to where the cut runs.
    // Returns the points, and the faces between them.
    fn cut(&self, d: &Data, g: &Garment, fine: bool) -> (Vec<Bind>, Vec<[u32; 4]>, Vec<bool>, usize) {
        let b = &self.base;
        let j = |n: &str| b.j[d.bone(n)];
        let k = &g.k;
        // inside: more than nothing, in metres from the cut
        let inside: Vec<f32> = match g.kind() {
            0 => {
                let hem = (j("spine03").y + 0.03) + (self.crotch + 0.02 - j("spine03").y - 0.03) * if g.below().is_some() { 0.45 } else { k[0] };
                let sleeve = 0.04 + 1.88 * k[1];
                let neck = self.nape(d, b);
                let r = 0.066 + 0.030 * k[3];
                (0..d.nb).map(|v| {
                    let p = b.p[v];
                    let c = self.class[v];
                    let q = p - neck;
                    // the neckline: round, and lower in front the more open it is
                    let deep = if q.y < 0.0 && q.z > 0.0 { 1.0 + 1.6 * k[3] } else { 1.0 };
                    let collar = (Vec3::new(q.x, q.y / deep, q.z).length() - r) * if q.y < 0.0 { 1.0 / deep.sqrt() } else { 1.0 };
                    let mut f = (p.y - hem).min(collar);
                    f = match c {
                        2 | 3 => f.min((sleeve - self.along[v]) * 0.28),
                        1 | 4 | 5 => f,
                        6 => f.min(collar),
                        _ => -1.0,
                    };
                    f
                }).collect()
            }
            _ => {
                let waist = j("spine05").y + 0.02 + (j("spine03").y + 0.04 - j("spine05").y - 0.02) * k[3];
                let len = 0.22 + 1.71 * k[0];
                (0..d.nb).map(|v| {
                    let f = waist - b.p[v].y;
                    match self.class[v] {
                        1 => f,
                        4 | 5 => f.min((len - self.along[v]) * 0.40),
                        _ => -1.0,
                    }
                }).collect()
            }
        };
        let faces: Vec<[u32; 4]> = d.face.iter().filter(|f| f.iter().all(|v| inside[*v as usize] > 0.0)).copied().collect();
        // only the largest piece: scraps are thrown away
        // of a top only the sleeves are cut from the body; its trunk is wound (below)
        let faces: Vec<[u32; 4]> = if g.kind() == 0 {
            // ... and the caps of the shoulders with them, which join the sleeves to the trunk
            let sh = j("upperarm01.L");
            let ok = |v: u32| { let (c, q) = (self.class[v as usize], b.p[v as usize]); matches!(c, 2 | 3) || (c == 1 && q.x.abs() > sh.x.abs() - 0.10 && q.y > sh.y - 0.12) };
            // (one without sleeves is its trunk and nothing else)
            faces.into_iter().filter(|f| !g.sleeveless() && f.iter().all(|v| ok(*v))).collect()
        } else {
            largest(faces)
        };
        let mut index: HashMap<u32, u32> = HashMap::new();
        let mut binds: Vec<Bind> = Vec::new();
        let waist_y = if g.kind() == 1 { j("spine05").y + 0.02 + (j("spine03").y + 0.04 - j("spine05").y - 0.02) * k[3] } else { f32::MAX };
        let mut quads: Vec<[u32; 4]> = faces.iter().map(|f| f.map(|v| {
            *index.entry(v).or_insert_with(|| {
                // a point on the rim goes out along an edge to where the cut is
                let out = self.ring[v as usize].iter().copied().filter(|o| inside[*o as usize] <= 0.0).min_by(|a, c| inside[*a as usize].total_cmp(&inside[*c as usize]));
                let mut w = [(v, 0.0f32); 8];
                w[0].1 = 1.0;
                if let Some(o) = out {
                    let s = (inside[v as usize] / (inside[v as usize] - inside[o as usize])).clamp(0.0, 0.85);
                    (w[0], w[1]) = ((v, 1.0 - s), (o, s));
                }
                let c = self.class[v as usize];
                // on the trunk a point of a top belongs to the skin around it as much as to the one point
                if g.kind() == 0 && c == 1 && out.is_none() {
                    let l = &self.ring[v as usize];
                    let m = l.len().min(7);
                    w[0].1 = 0.3;
                    for (k, o) in l.iter().take(m).enumerate() {
                        w[k + 1] = (*o, 0.7 / m as f32);
                    }
                }
                let t = self.along[v as usize];
                let loose = 0.004 + 0.040 * g.loose();
                let ease = match (g.kind(), c) {
                    (0, 2 | 3) => loose * (0.75 + 0.25 * (t - 1.0).max(0.0)),
                    (0, 1) => loose * 0.2, // the cap of the shoulder lies under the trunk of the top

                    (1, 4 | 5) => loose * (1.0 + 1.6 * k[1] * ((t - 0.35) / 1.2).clamp(0.0, 1.0)),
                    (1, _) => loose * (1.0 - 0.6 * ((b.p[v as usize].y - waist_y + 0.07) / 0.07).clamp(0.0, 1.0)),
                    _ => loose,
                };
                // held to the body: a waistband, and lightly the collar of a top, which is what a shirt hangs from
                let collar = (b.p[v as usize] - self.nape(d, b)).length() - 0.066 - 0.030 * k[3];
                let hold = if b.p[v as usize].y > waist_y - 0.03 { 1.0 } else if g.kind() == 0 && collar < 0.03 { 0.5 } else { 0.0 };
                // closer at the collar: it lies on the neck, under the hair
                let ease = if g.kind() == 0 { ease * (0.35 + collar / 0.10).clamp(0.35, 1.0) } else { ease };
                binds.push(Bind { w, ease, hold, rigid: false, off: Vec3::ZERO });
                binds.len() as u32 - 1
            })
        })).collect();
        if fine {
            // every face into four
            let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
            let mut out = Vec::with_capacity(quads.len() * 4);
            for q in &quads {
                let q = crate::human::around(q);
                let e: Vec<u32> = (0..q.len()).map(|i| {
                    let (a, c) = (q[i], q[(i + 1) % q.len()]);
                    *mid.entry((a.min(c), a.max(c))).or_insert_with(|| {
                        binds.push(Bind::mix(&[(&binds[a as usize], 0.5), (&binds[c as usize], 0.5)]));
                        binds.len() as u32 - 1
                    })
                }).collect();
                binds.push(Bind::mix(&q.iter().map(|v| (&binds[*v as usize], 1.0 / q.len() as f32)).collect::<Vec<_>>()));
                let m = binds.len() as u32 - 1;
                for i in 0..q.len() {
                    out.push([q[i], e[i], m, e[(i + q.len() - 1) % q.len()]]);
                }
            }
            quads = out;
        }
        // skin well inside the cut is not seen again: it is not drawn. A ring of skin under the rim stays
        let mut hide: Vec<bool> = (0..d.nb).map(|v| inside[v] > 0.012 && self.ring[v].iter().all(|o| inside[*o as usize] > 0.004)).collect();
        if g.sleeveless() {
            let holes = self.armholes(b);
            (0..d.nb).filter(|v| armhole(&holes, b.p[*v]) < 0.035).for_each(|v| hide[v] = false);
        }
        if g.kind() == 0 {
            // skin that the neckline leaves open is seen (the same opening as in `Piece::shape`)
            let (line, base_hem) = (self.neckline(d, b, g), self.top_span(d, b, g).1);
            let nz = j("neck01").z;
            let (sleeve, shoulder) = (0.04 + 1.88 * g.k[1], j("upperarm01.L").x.abs());
            for v in 0..d.nb {
                let q = b.p[v];
                // under the seam where a sleeve is set in nothing is ever seen of the skin
                if sleeve > 0.15 && (matches!(self.class[v], 2 | 3) && self.along[v] < 0.45 * sleeve || self.class[v] == 1 && q.x.abs() > (line.half + 0.035).min(0.75 * shoulder) && q.y > j("upperarm01.L").y - 0.08) {
                    hide[v] = true;
                }
                // (whole faces are left out, and one on the chest is 25 mm high)
                // (well inside the edge, also sideways: one looks in under it)
                if q.y > line.at((q.x.abs() - 0.035).max(0.0), q.z > nz) - 0.040 || q.y < base_hem + g.design[0]*0.055 + 0.012 {
                    hide[v] = false;
                }
            }
        }
        // The trunk of a top is made as a shirt is: a tube of rings from the collar to the hem, sized by the body's measures at each
        // height (`Piece::shape`), not a copy of its skin. Each point hangs on the bones of the nearest skin of the trunk.
        let tube = binds.len();
        if g.kind() == 0 {
            let (top, hem) = self.top_span(d, b, g);
            let rows = (((top - hem) / 0.012).ceil() as usize).max(3);
            let trunk: Vec<u32> = (0..d.nb as u32).filter(|v| matches!(self.class[*v as usize], 1 | 6)).collect();
            for r in 0..=rows {
                for a in 0..TUBE {
                    let th = a as f32 / TUBE as f32 * std::f32::consts::TAU;
                    let p = Vec3::new(0.15 * th.sin(), top - (top - hem) * r as f32 / rows as f32, 0.11 * th.cos() + 0.01);
                    let near = trunk.iter().copied().min_by(|x, y| b.p[*x as usize].distance_squared(p).total_cmp(&b.p[*y as usize].distance_squared(p))).unwrap();
                    let mut w = [(near, 0.0f32); 8];
                    w[0].1 = 0.3;
                    let l = &self.ring[near as usize];
                    let m = l.len().min(7).max(1);
                    for (k, o) in l.iter().take(m).enumerate() {
                        w[k + 1] = (*o, 0.7 / m as f32);
                    }
                    binds.push(Bind { w, ease: 0.004 + 0.040 * g.loose(), hold: 0.0, rigid: false, off: Vec3::ZERO });
                }
            }
            for r in 0..rows {
                for a in 0..TUBE {
                    let (i, k) = ((tube + r * TUBE + a) as u32, (tube + r * TUBE + (a + 1) % TUBE) as u32);
                    quads.push([i + TUBE as u32, k + TUBE as u32, k, i]);
                }
            }
        }
        (binds, quads, hide, tube)
    }
    // Where the arms come out of a top without sleeves: shoulder, elbow, and how wide the hole is round that line on this body
    fn armholes(&self, r: &Rest) -> [(Vec3, Vec3, f32); 2] {
        std::array::from_fn(|s| {
            let a = r.j[self.shoulders[s]];
            // (which way the arm goes, from its own skin)
            let arm = || (0..self.class.len()).filter(move |v| self.class[*v] == 2 + s as u8);
            let (sum, n) = arm().filter(|v| (0.8..1.1).contains(&self.along[*v])).fold((Vec3::ZERO, 0.0f32), |m, v| (m.0 + r.p[v], m.1 + 1.0));
            let e = if n > 0.0 { sum / n } else { a + Vec3::new(a.x.signum() * 0.15, -0.2, 0.0) };
            let way = (e - a).normalize_or(Vec3::NEG_Y);
            let (sum, n) = arm().filter(|v| (0.15..0.4).contains(&self.along[*v])).fold((0.0f32, 0.0f32), |m, v| (m.0 + (r.p[v] - a).reject_from(way).length(), m.1 + 1.0));
            (a, e, if n > 0.0 { sum / n } else { 0.05 } + 0.024)
        })
    }
    // a skirt is wound round the hips: rings of points from the waist down. The rings are shaped later (`Piece::shape`)
    fn wind(&self, d: &Data, g: &Garment, fine: bool) -> (Vec<Bind>, Vec<[u32; 4]>, usize) {
        let b = &self.base;
        // worked out with half as many, and drawn with all of them (hang.rs): a row above the band, then two for each of those
        let around = 2 * if fine { 96 } else { TUBE };
        let (top, end) = self.skirt_span(d, b, g);
        let rows = (((top - end) / if fine { 0.013 } else { 0.021 }).ceil() as usize).max(5) | 1;
        let trunk: Vec<u32> = (0..d.nb as u32).filter(|v| self.class[*v as usize] == 1).collect();
        let mut binds = Vec::new();
        let mut band = Vec::with_capacity(2 * around);
        for r in 0..=rows {
            for a in 0..around {
                let th = a as f32 / around as f32 * std::f32::consts::TAU;
                // which skin a point of the band belongs to is settled on the body nobody has changed
                if r < 2 {
                    let p = Vec3::new(0.13 * th.sin(), top - r as f32 * 0.02, 0.10 * th.cos() + 0.01);
                    band.push(trunk.iter().copied().min_by(|x, y| b.p[*x as usize].distance_squared(p).total_cmp(&b.p[*y as usize].distance_squared(p))).unwrap());
                }
                let near = band[r.min(1) * around + a];
                let mut w = [(near, 0.0f32); 8];
                w[0].1 = 1.0;
                binds.push(Bind { w, ease: 0.004 + 0.02 * g.loose(), hold: if r < 2 { 1.0 } else { 0.0 }, rigid: r >= 2, off: Vec3::ZERO });
            }
        }
        let mut quads = Vec::new();
        for r in 0..rows {
            for a in 0..around {
                let (i, k) = ((r * around + a) as u32, (r * around + (a + 1) % around) as u32);
                quads.push([i + around as u32, k + around as u32, k, i]);
            }
        }
        (binds, quads, around)
    }
    // the middle of the neck where a collar lies round it
    fn nape(&self, d: &Data, r: &Rest) -> Vec3 { r.j[d.bone("neck01")] + Vec3::Y * (self.nape * r.height / self.base.height) }
    // The opening of a top on this body: it lies on the shoulders beside this neck, wherever they are, and hangs from there
    fn neckline(&self, d: &Data, r: &Rest, g: &Garment) -> Neckline {
        let (joint, size, k) = (r.j[d.bone("neck01")], r.height / 1.65, g.k[3]);
        // half of how wide the neck and the shoulders beside it are, from above the root of the neck downwards
        const N: usize = 48;
        let (from, step) = (joint.y + 0.10 * size, 0.005 * size);
        let mut wide = [0.0f32; N];
        for t in self.body.tri.iter().filter(|t| t.iter().all(|v| matches!(self.class[*v as usize], 1 | 6))) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                // (where the edge of a triangle goes through each height)
                let (mut a, mut b) = (r.p[t[a] as usize], r.p[t[b] as usize]);
                if a.y < b.y {
                    std::mem::swap(&mut a, &mut b);
                }
                let first = ((from - a.y) / step).ceil().max(0.0) as usize;
                for (i, w) in wide.iter_mut().enumerate().skip(first).take_while(|(i, _)| from - *i as f32 * step >= b.y) {
                    let q = a.lerp(b, ((a.y - from + i as f32 * step) / (a.y - b.y).max(1e-6)).clamp(0.0, 1.0));
                    if (q.z - joint.z).abs() < 0.07 * size {
                        *w = w.max(q.x.abs());
                    }
                }
            }
        }
        for i in 1..N {
            wide[i] = if wide[i] > 0.0 { wide[i] } else { wide[i - 1] };
        }
        // the neck itself: from its root upwards, as long as it still gets narrower
        let mut slim = 20;
        while slim > 4 && wide[slim - 1] > 0.03 * size && wide[slim - 1] < wide[slim] - 0.0004 {
            slim -= 1;
        }
        let neck = wide[slim];
        // (what has a collar is closed nearer to the neck, or the collar would stand away from it)
        let half = neck + (0.008 + if g.collar().is_some() { 0.030 } else { 0.055 } * k) * size;
        let i = (slim + 1..N).find(|i| wide[*i] >= half).unwrap_or(24);
        let f = ((half - wide[i - 1]) / (wide[i] - wide[i - 1]).max(1e-4)).clamp(0.0, 1.0);
        let side = from - (i as f32 - 1.0 + f) * step;
        Neckline { half, side, back: side - (0.002 + 0.035 * k) * size, front: side - (0.044 + 0.140 * k) * size, sharp: g.design[2] }
    }
    // a top's trunk: how high its collar is and how low its hem, on this body
    fn top_span(&self, d: &Data, r: &Rest, g: &Garment) -> (f32, f32) {
        let j = |n: &str| r.j[d.bone(n)];
        let crotch = j("root").y + self.crotch - self.base.j[self.root].y;
        let top = self.neckline(d, r, g).side + 0.03;
        if let Some(lower)=g.below() {
            return (top, self.skirt_span(d,r,&lower).0);
        }
        let len=g.k[0];
        (top, (j("spine03").y + 0.03) + (crotch + 0.02 - j("spine03").y - 0.03) * len)
    }
    fn skirt_span(&self, d: &Data, r: &Rest, g: &Garment) -> (f32, f32) {
        let j = |n: &str| r.j[d.bone(n)];
        let top = j("spine05").y + 0.03 + (j("spine03").y + 0.05 - j("spine05").y - 0.03) * g.k[3];
        let crotch = j("root").y + self.crotch - self.base.j[self.root].y;
        let end = (crotch - 0.10) + (j("foot.L").y + 0.10 - crotch + 0.10) * g.k[0];
        (top, end)
    }
}
// the faces that hang together in the largest lot
fn largest(faces: Vec<[u32; 4]>) -> Vec<[u32; 4]> {
    let mut lot: HashMap<u32, u32> = HashMap::new();
    fn find(lot: &mut HashMap<u32, u32>, v: u32) -> u32 {
        let p = *lot.entry(v).or_insert(v);
        if p == v {
            return v;
        }
        let r = find(lot, p);
        lot.insert(v, r);
        r
    }
    for f in &faces {
        let a = find(&mut lot, f[0]);
        for v in &f[1..] {
            let b = find(&mut lot, *v);
            lot.insert(b, a);
        }
    }
    let mut size: HashMap<u32, usize> = HashMap::new();
    for f in &faces {
        *size.entry(find(&mut lot, f[0])).or_default() += 1;
    }
    let Some(best) = size.iter().max_by_key(|q| *q.1).map(|q| *q.0) else { return faces };
    faces.into_iter().filter(|f| find(&mut lot, f[0]) == best).collect()
}
// the outline of a slice of body seen from above: how far it reaches from c in each of n directions
fn outline_into(
    pts: &[(f32, f32)],
    c: (f32, f32),
    dirs: &[(f32, f32)],
    out: &mut Vec<f32>,
    p: &mut Vec<(f32, f32)>,
    hull: &mut Vec<(f32, f32)>,
) {
    p.clear();
    p.extend_from_slice(pts);
    p.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let pn = p.len();
    hull.clear();
    for pass in 0..2 {
        let from = hull.len();
        for idx in 0..pn {
            let q = p[if pass == 0 { idx } else { pn - 1 - idx }];
            while hull.len() >= from + 2 && {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0) <= 0.0
            } {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    let hn = hull.len();
    out.clear();
    out.reserve(dirs.len());
    for &(dx, dz) in dirs {
        let mut far = 0.0f32;
        for k in 0..hn {
            let (a, b) = (hull[k], hull[if k + 1 == hn { 0 } else { k + 1 }]);
            let (ex, ez) = (b.0 - a.0, b.1 - a.1);
            let det = dx * ez - dz * ex;
            if det.abs() > 1e-9 {
                let (ax, az) = (a.0 - c.0, a.1 - c.1);
                let t = (ax * ez - az * ex) / det;
                let u = (ax * dz - az * dx) / det;
                if t > 0.0 && (-1e-4..=1.0001).contains(&u) {
                    far = far.max(t);
                }
            }
        }
        out.push(far);
    }
}
fn outline(pts: &[(f32, f32)], c: (f32, f32), n: usize) -> Vec<f32> {
    let dirs: Vec<(f32, f32)> = (0..n).map(|i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos()).collect();
    let (mut out, mut p, mut hull) = (Vec::with_capacity(n), Vec::with_capacity(pts.len()), Vec::new());
    outline_into(pts, c, &dirs, &mut out, &mut p, &mut hull);
    out
}

// a garment as it is made and worn
pub struct Piece {
    pub g: Garment,
    fine: bool,
    bind: Vec<Bind>,
    quads: Vec<[u32; 4]>,
    around: usize, // skirts: points in a ring
    edge: Vec<bool>,
    chart: Vec<[f32; 4]>,
    grain: Vec<[f32; 3]>, // across and along the cloth as it was cut (tailoring.rs, lay)
    near: Vec<Vec<u32>>,
    pub shell: Shell,
    pub rest: Vec<Vec3>,
    pub rest_n: Vec<Vec3>,
    pub sim: Sim,
    before: Vec<Vec3>,
    sway: Vec<Vec3>, // how far it has swung from its place, for the garment it carries (cuts.rs)
    chains: drape::Chains,
    hang: Option<hang::Sheet>, // skirts: what is worked out; `sim.x` is the same twice as fine
    hide: Vec<bool>,  // the skin it covers, point by point of the body
    free: Vec<f32>,   // how far each point may leave its place on the body, metres (times how the cloth flows)
    // Pairs of spine joints and vertical blend weight for each bodice point.
    skel: Vec<(usize, usize, f32)>,
    tube: usize, // a top: where the points of its trunk begin
    skin: Vec<[(u32, f32); 4]>, // its points: the skin under each,
    rests: Vec<f32>,            // and how much it rests on that, or hangs from where it does, 1 to 0
    high: usize,                // the rows that lie on the shoulders,
    bare: Vec<f32>,             // and how much of each point of these no sleeve covers
    falls: crate::creator::rind::Net, // what of it hair can fall on: all but the arms
    line: Option<(Neckline, f32)>, // a top: its opening for the neck, and z of the trunk's axis there
    collar: Option<collar::Collar>,
    placed: bool,
}
impl Piece {
    fn new(t: &Tailor, d: &Data, r: &Rest, g: Garment, fine: bool) -> Option<Piece> {
        let mut tube = usize::MAX;
        let (bind, quads, around, hide) = if g.kind() == 2 {
            let (b, q, a) = t.wind(d, &g, fine);
            let (top, end) = t.skirt_span(d, &t.base, &g);
            (b, q, a, (0..d.nb).map(|v| matches!(t.class[v], 1 | 4 | 5) && t.base.p[v].y < top - 0.03 && t.base.p[v].y > end + 0.10).collect())
        } else {
            let (b, q, h, at) = t.cut(d, &g, fine);
            tube = at;
            (b, q, 0, h)
        };
        if quads.len() < 8 {
            return None;
        }
        let n = bind.len();
        let mut count: HashMap<(u32, u32), u32> = HashMap::new();
        let mut near = vec![Vec::new(); n];
        for q in quads.iter().map(crate::human::around) {
            for k in 0..q.len() {
                let (a, b) = (q[k], q[(k + 1) % q.len()]);
                *count.entry((a.min(b), a.max(b))).or_default() += 1;
                if !near[a as usize].contains(&b) {
                    near[a as usize].push(b);
                    near[b as usize].push(a);
                }
            }
        }
        let mut edge = vec![false; n];
        for (e, c) in &count {
            if *c == 1 {
                edge[e.0 as usize] = true;
                edge[e.1 as usize] = true;
            }
        }
        let mut p = Piece { g, fine, chart: vec![], grain: vec![], bind, quads, around, edge, near, shell: Shell::new(0, vec![]), rest: vec![], rest_n: vec![], sim: Sim::new(vec![], vec![], g.stuff()), before: vec![], sway: vec![], chains: Default::default(), hang: None, hide, free: vec![], skel: vec![], tube, skin: vec![], rests: vec![], high: 0, bare: vec![], falls: Default::default(), line: None, collar: None, placed: false };
        p.shape(t, d, r);
        // each face is cut into two triangles the short way
        let tri: Vec<[u32; 3]> = p.quads.iter().enumerate().flat_map(|(i, q)| {
            let c = q.map(|v| p.rest[v as usize]);
            let short = c[0].distance(c[2]) < c[1].distance(c[3]) * 0.98 || (c[0].distance(c[2]) < c[1].distance(c[3]) * 1.02 && i % 2 == 0);
            if short { [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] } else { [[q[0], q[1], q[3]], [q[1], q[2], q[3]]] }
        }).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).collect();
        p.shell = Shell::new(n, tri.clone());
        p.sim = Sim::new(p.rest.clone(), tri, g.stuff());
        p.sim.hold = p.bind.iter().enumerate().filter(|b| b.1.hold > 0.3).map(|(i, b)| (i as u32, 25.0 * b.hold)).collect();
        p.sim.goal = vec![Vec3::ZERO; p.sim.hold.len()];
        p.rest_n = p.shell.normals(&p.rest);
        p.sew();
        Some(p)
    }
    // The garment on this body as it was modelled, before it hangs: the skin moved outwards, then smoothed, so that cloth bridges
    // hollows and does not follow every dent. A skirt is a cone from the widest of the hips. Returns how far the shape has changed.
    fn shape(&mut self, t: &Tailor, d: &Data, r: &Rest) -> f32 {
        let n = self.bind.len();
        let skin: Vec<Vec3> = self.bind.iter().map(|b| b.at(&r.p)).collect();
        let out: Vec<Vec3> = self.bind.iter().map(|b| b.w.iter().map(|(i, w)| r.n[*i as usize] * *w).sum::<Vec3>().normalize_or(Vec3::Y)).collect();
        let loose = self.g.loose();
        let mut p: Vec<Vec3>;
        if self.g.kind() == 2 {
            let m = self.around;
            let (top, end) = t.skirt_span(d, r, &self.g);
            let rows = n / m - 1;
            let step = (top - end) / rows as f32;
            let slice = |y: f32| -> Vec<(f32, f32)> { (0..d.nb).filter(|v| matches!(t.class[*v], 1 | 4 | 5) && (r.p[*v].y - y).abs() < 0.014).map(|v| (r.p[v].x, r.p[v].z)).collect() };
            let first = slice(top);
            let c = first.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0 / first.len().max(1) as f32, a.1 + q.1 / first.len().max(1) as f32));
            let c = (0.0, c.1);
            let crotch = r.j[t.root].y + t.crotch - t.base.j[t.root].y;
            let mut ring = vec![0.0f32; m];
            p = Vec::with_capacity(n);
            for row in 0..=rows {
                let y = top - row as f32 * step;
                let flare = step * (0.04 + 0.75 * self.g.k[1]);
                if y > crotch + 0.015 {
                    let s = slice(y);
                    let o = if s.len() >= 3 { outline(&s, c, m) } else { ring.clone() };
                    let ease = 0.004 + 0.030 * loose * (row as f32 / 3.0).min(1.0);
                    for a in 0..m {
                        // never narrower than above, once below the band: a skirt does not tuck in under the seat
                        ring[a] = if row < 2 { o[a] + ease } else { (o[a] + ease).max(ring[a] + flare * 0.5) };
                    }
                } else {
                    ring.iter_mut().for_each(|x| *x += flare);
                }
                for _ in 0..2 {
                    ring = (0..m).map(|a| 0.5 * ring[a] + 0.25 * (ring[(a + 1) % m] + ring[(a + m - 1) % m])).collect();
                }
                for a in 0..m {
                    let th = a as f32 / m as f32 * std::f32::consts::TAU;
                    p.push(Vec3::new(c.0 + ring[a] * th.sin(), y, c.1 + ring[a] * th.cos()));
                }
            }
        } else {
            // A top is fitted over a chest that has been evened out: no nipple, no small bump or dent of the trunk is in the pattern,
            // so none shows through a shirt. (The skin there is not drawn, so it does not matter that cloth comes nearer to it.)
            let mut even = skin.clone();
            if self.g.kind() == 0 {
                for _ in 0..8 {
                    even = (0..n).map(|i| {
                        let l = &self.near[i];
                        if l.is_empty() || self.edge[i] || t.class[self.bind[i].w[0].0 as usize] != 1 { even[i] } else { even[i].lerp(l.iter().map(|k| even[*k as usize]).sum::<Vec3>() / l.len() as f32, 0.6) }
                    }).collect();
                }
            }
            p = (0..n).map(|i| even[i] + out[i] * self.bind[i].ease).collect();
            if self.g.kind() == 0 {
                // A top is not a second skin. Below the shoulders it is a tube: at every height the outline a band drawn around the
                // trunk would take (so it bridges from breast to breast and over the hollow of the back), and going down it never
                // tucks in faster than cloth hangs: it falls from the chest and from the shoulder blades.
                let top = r.j[d.bone("neck01")].y - 0.11 * r.height / 1.65;
                let low = p.iter().map(|q| q.y).fold(f32::MAX, f32::min);
                let (m, step) = (48usize, 0.012f32);
                let rows = ((top - low) / step).ceil().max(1.0) as usize + 1;
                let slice = |y: f32| -> Vec<(f32, f32)> { (0..d.nb).filter(|v| matches!(t.class[*v], 1 | 4 | 5) && (r.p[*v].y - y).abs() < 0.014).map(|v| (r.p[v].x, r.p[v].z)).collect() };
                let first = slice(top);
                let c = (0.0, first.iter().map(|q| q.1).sum::<f32>() / first.len().max(1) as f32);
                let ease = 0.004 + 0.040 * loose;
                // how fast the tube may narrow going down: the line cloth takes from the fullest of the chest to the belly. The
                // bigger the chest, the more it bridges, by itself
                let tuck = step * (0.40 - 0.2 * loose);
                let mut rings: Vec<Vec<f32>> = Vec::with_capacity(rows);
                for row in 0..rows {
                    let sl = slice(top - row as f32 * step);
                    let mut ring: Vec<f32> = if sl.len() >= 3 { outline(&sl, c, m).iter().map(|x| x + ease).collect() } else { rings.last().cloned().unwrap_or(vec![0.0; m]) };
                    if let Some(up) = rings.last() {
                        for a in 0..m {
                            ring[a] = ring[a].max(up[a] - tuck);
                        }
                    }
                    for _ in 0..2 {
                        ring = (0..m).map(|a| 0.5 * ring[a] + 0.25 * (ring[(a + 1) % m] + ring[(a + m - 1) % m])).collect();
                    }
                    rings.push(ring);
                }
                // no small bump of the body shows through: the tube is evened out up and down as well, and stays outside
                let hull = rings.clone();
                for _ in 0..8 {
                    rings = (0..rows).map(|r| (0..m).map(|a| {
                        let (up, dn) = (&rings[r.saturating_sub(1)], &rings[(r + 1).min(rows - 1)]);
                        let v = 0.4 * rings[r][a] + 0.15 * (rings[r][(a + 1) % m] + rings[r][(a + m - 1) % m] + up[a] + dn[a]);
                        v.max(hull[r][a] - 0.012 - 0.6 * ease)
                    }).collect()).collect();
                }
                for i in 0..n {
                    if !matches!(t.class[self.bind[i].w[0].0 as usize], 1 | 4 | 5) {
                        continue;
                    }
                    let q = p[i];
                    let (dx, dz) = (q.x - c.0, q.z - c.1);
                    let now = (dx * dx + dz * dz).sqrt().max(1e-5);
                    let fa = (dx.atan2(dz) / std::f32::consts::TAU).rem_euclid(1.0) * m as f32;
                    let fr = ((top - q.y) / step).clamp(0.0, rows as f32 - 1.001);
                    let (a0, r0) = (fa as usize % m, fr as usize);
                    let at = |rr: usize, aa: usize| rings[rr.min(rows - 1)][aa % m];
                    let (ua, ur) = (fa.fract(), fr.fract());
                    let want = (at(r0, a0) * (1.0 - ua) + at(r0, a0 + 1) * ua) * (1.0 - ur) + (at(r0 + 1, a0) * (1.0 - ua) + at(r0 + 1, a0 + 1) * ua) * ur;
                    let w = ((top + 0.05 - q.y) / 0.08).clamp(0.0, 1.0);
                    let w = w * w * (3.0 - 2.0 * w); // however tight: cloth never tucks back in under the chest
                    let to = now + (want - now) * w;
                    p[i] = Vec3::new(c.0 + dx / now * to, q.y, c.1 + dz / now * to);
                }
            }
            let turns = if self.g.kind() == 0 { 4 + (loose * 22.0) as usize } else { (10 + (loose * 24.0) as usize) * if self.fine { 3 } else { 1 } };
            for _ in 0..turns {
                let q: Vec<Vec3> = (0..n).map(|i| {
                    let (mut s, mut c) = (Vec3::ZERO, 0.0);
                    for &k in self.near[i].iter().filter(|k| !self.edge[i] || self.edge[**k as usize]) {
                        s += p[k as usize];
                        c += 1.0;
                    }
                    if c > 0.0 { p[i].lerp(s / c, 0.5) } else { p[i] }
                }).collect();
                // never nearer to the skin than its ease
                p = (0..n).map(|i| {
                    let dist = (q[i] - even[i]).dot(out[i]);
                    q[i] + out[i] * (self.bind[i].ease - dist).max(0.0)
                }).collect();
            }
        }
        let mut round = None; // how far the trunk's tube is from its axis, and where that is
        if self.g.kind() == 0 && self.tube < n {
            // The trunk of a top. At every height the outline a band round the body would take, plus the ease the tightness gives;
            // from the armpits down it never narrows faster than cloth hangs, so it falls from the fullest of the chest and of the
            // shoulder blades and does not go in under them.
            let m = TUBE;
            let rows = (n - self.tube) / m - 1;
            let (top, hem) = t.top_span(d, r, &self.g);
            let line = t.neckline(d, r, &self.g);
            let step = (top - hem) / rows as f32;
            let inv_step = 1.0 / step;
            let trunk_pts: Vec<(f32, f32, f32)> = (0..d.nb)
                .filter(|&v| matches!(t.class[v], 1 | 4 | 5 | 6))
                .map(|v| (r.p[v].y, r.p[v].x, r.p[v].z))
                .collect();
            let mut sl: Vec<(f32, f32)> = Vec::with_capacity(trunk_pts.len() / 4 + 8);
            let (mut mid_z, mut mid_n) = (0.0f32, 0usize);
            for &(py, _, pz) in &trunk_pts {
                if (py - (top - 0.15)).abs() < 0.014 {
                    mid_z += pz;
                    mid_n += 1;
                }
            }
            let c = (0.0, mid_z / mid_n.max(1) as f32);
            let pit = r.j[d.bone("upperarm01.L")].y - 0.05;
            let ease = 0.004 + 0.040 * loose;
            // a tight top comes back in under the chest sooner than a loose one
            let one_m_loose = 1.0 - loose;
            let tuck = step * (0.38 + 1.06 * one_m_loose * one_m_loose);
            let mut rings: Vec<[f32; TUBE]> = Vec::with_capacity(rows + 1);
            let mut tmp_r = [0.0f32; TUBE];
            for row in 0..=rows {
                let y = top - row as f32 * step;
                sl.clear();
                // (the shoulders spread quickly under the collar: there only what is right at this height)
                let high = 0.008 + 0.006 * ((top - y) * (1.0 / 0.05)).min(1.0);
                for &(py, px, pz) in &trunk_pts {
                    if (py - y).abs() < high {
                        sl.push((px, pz));
                    }
                }
                let near = 0.009 + (ease - 0.009) * ((line.side - y) * (1.0 / 0.08)).clamp(0.0, 1.0);
                let mut ring = [0.1f32; TUBE];
                if sl.len() >= 3 {
                    for (dst, x) in ring.iter_mut().zip(outline(&sl, c, m)) {
                        *dst = x + near;
                    }
                } else if let Some(&prev) = rings.last() {
                    ring = prev;
                }
                if let Some(up) = rings.last().filter(|_| y < pit) {
                    for a in 0..m {
                        ring[a] = ring[a].max(up[a] - tuck);
                    }
                }
                for _ in 0..3 {
                    for a in 0..m {
                        let ap = if a + 1 == m { 0 } else { a + 1 };
                        let am = if a == 0 { m - 1 } else { a - 1 };
                        tmp_r[a] = 0.5 * ring[a] + 0.25 * (ring[ap] + ring[am]);
                    }
                    ring = tmp_r;
                }
                rings.push(ring);
            }
            let hull = rings.clone();
            let mut tmp_rings = rings.clone();
            for _ in 0..3 {
                for rr in 0..=rows {
                    let r0 = rr.saturating_sub(1);
                    let r1 = (rr + 1).min(rows);
                    for a in 0..m {
                        tmp_rings[rr][a] = (0.5 * rings[rr][a] + 0.25 * (rings[r0][a] + rings[r1][a])).max(hull[rr][a] - 0.004);
                    }
                }
                std::mem::swap(&mut rings, &mut tmp_rings);
            }
            // Above the armpits, where the sleeves come out of it, the tube is evened out more: the outline of the shoulders differs
            // from one height to the next, and every such step would show as a lump at the seam.
            let upper = (((top - pit) * inv_step).ceil() as usize + 4).min(rows + 1);
            if upper <= rows {
                tmp_rings[upper] = rings[upper];
            }
            for _ in 0..8 {
                for rr in 0..upper {
                    let r0 = rr.saturating_sub(1);
                    let r1 = (rr + 1).min(rows);
                    for a in 0..m {
                        let ap = if a + 1 == m { 0 } else { a + 1 };
                        let am = if a == 0 { m - 1 } else { a - 1 };
                        tmp_rings[rr][a] = 0.4 * rings[rr][a] + 0.15 * (rings[rr][ap] + rings[rr][am] + rings[r0][a] + rings[r1][a]);
                    }
                }
                std::mem::swap(&mut rings, &mut tmp_rings);
            }
            for rr in 0..upper {
                let fade = ((upper - rr) as f32 * (1.0 / 6.0)).min(1.0);
                // the collar itself is not evened out towards the shoulders, or it stands off the neck
                let slack = 0.002 + 0.45 * (line.side - top + rr as f32 * step).max(0.0);
                for a in 0..m {
                    rings[rr][a] = rings[rr][a].min(hull[rr][a] + slack).max(hull[rr][a] - 0.008) + 0.004 * fade;
                }
            }
            // Round its opening it lies on the neck and the shoulders themselves: a band stretched round them would bridge the hollows there
            let upper = (((top - line.front) + 0.08) * inv_step).ceil().min(rows as f32) as usize + 1;
            let mut skin_r = vec![[0.0f32; TUBE]; upper];
            for tri in t.body.tri.iter().filter(|q| q.iter().all(|v| matches!(t.class[*v as usize], 1 | 6))) {
                let q = tri.map(|v| r.p[v as usize]);
                let (low, high) = (q[0].y.min(q[1].y).min(q[2].y), q[0].y.max(q[1].y).max(q[2].y));
                for rr in ((top - high) * inv_step).ceil().max(0.0) as usize..upper {
                    let y = top - rr as f32 * step;
                    if y < low {
                        break;
                    }
                    // the stretch in which the triangle crosses this height, seen from the axis
                    let mut ends = [(0.0f32, 0.0f32); 3];
                    let mut e = 0;
                    for (a, b) in [(q[0], q[1]), (q[1], q[2]), (q[2], q[0])] {
                        if (a.y >= y) != (b.y >= y) && e < 3 {
                            let f = (a.y - y) / (a.y - b.y);
                            ends[e] = (a.x + (b.x - a.x) * f - c.0, a.z + (b.z - a.z) * f - c.1);
                            e += 1;
                        }
                    }
                    if e < 2 {
                        continue;
                    }
                    let angle = |p: (f32, f32)| p.0.atan2(p.1).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * m as f32;
                    let (mut a0, mut a1) = (angle(ends[0]), angle(ends[1]));
                    if a0 > a1 {
                        std::mem::swap(&mut a0, &mut a1);
                    }
                    if a1 - a0 > m as f32 * 0.5 {
                        (a0, a1) = (a1, a0 + m as f32);
                    }
                    for k in a0.ceil() as usize..=a1.floor() as usize {
                        let (sn, cs) = (k as f32 / m as f32 * std::f32::consts::TAU).sin_cos();
                        let (dx, dz) = (ends[1].0 - ends[0].0, ends[1].1 - ends[0].1);
                        let turn = sn * dz - cs * dx;
                        if turn.abs() > 1e-7 {
                            let far = (ends[0].0 * dz - ends[0].1 * dx) / turn;
                            skin_r[rr][k % m] = skin_r[rr][k % m].max(far);
                        }
                    }
                }
            }
            for rr in 0..upper {
                let mut pull = [(0.0f32, 0.0f32); TUBE]; // how far in, and the least it must be from the axis
                for a in 0..m {
                    let (sn, cs) = (a as f32 / m as f32 * std::f32::consts::TAU).sin_cos();
                    let deep = line.at(rings[rr][a] * sn, cs > 0.0) - (top - rr as f32 * step);
                    let w = (1.0 - deep * (1.0 / 0.06)).clamp(0.0, 1.0);
                    let w = w * w * (3.0 - 2.0 * w);
                    let far = skin_r[rr][a].max(skin_r[rr][(a + 1) % m].min(skin_r[rr][(a + m - 1) % m]));
                    // (only where the trunk is all round the place: at its edges, where the arms begin, nothing can be measured)
                    let (up, below) = (skin_r[rr.saturating_sub(1)][a], skin_r[(rr + 1).min(upper - 1)][a]);
                    if far > 0.0 && (w > 0.0 || [up, skin_r[rr][a], skin_r[rr][(a + 1) % m], skin_r[rr][(a + m - 1) % m]].iter().all(|r| *r > 0.0)) {
                        // (where the shoulder slopes gently, a little off it is a lot sideways)
                        let slope = match (up > 0.0, below > 0.0) {
                            (true, true) => (below - up) * 0.5,
                            (true, false) => far - up,
                            (false, true) => below - far,
                            _ => 0.0,
                        } * inv_step;
                        let off = (1.0 + slope * slope).sqrt().min(6.0);
                        let to = (far + 0.0085 * off).max(rings[rr][a] - 0.035);
                        pull[a] = ((to - rings[rr][a]).min(0.0) * w, (far + 0.0065 * off).min(rings[rr][a] + 0.012 + 0.03 * w));
                    }
                }
                for _ in 0..3 {
                    let was = pull;
                    for a in 0..m {
                        pull[a].0 = 0.5 * was[a].0 + 0.25 * (was[(a + 1) % m].0 + was[(a + m - 1) % m].0);
                    }
                }
                for a in 0..m {
                    rings[rr][a] = (rings[rr][a] + pull[a].0).max(pull[a].1);
                }
            }
            // The caps of the shoulders are the lining of the tube: they lie just under it, everywhere, and end under the edge of the
            // neckline. So the sleeve leaves the trunk at the armhole, as one sewn on does, and nothing of it shows in the neckline.

            for i in 0..self.tube {
                if t.class[self.bind[i].w[0].0 as usize] != 1 {
                    continue;
                }
                let q = p[i];
                let (dx, dz) = (q.x - c.0, q.z - c.1);
                let now = (dx * dx + dz * dz).sqrt().max(1e-5);
                let inv_now = 1.0 / now;
                let y = q.y.min(line.at(q.x, dz > 0.0) - 0.006);
                let fa = (dx.atan2(dz) * (1.0 / std::f32::consts::TAU)).rem_euclid(1.0) * m as f32;
                let fr = ((top - y) * inv_step).clamp(0.0, rows as f32 - 0.001);
                let a0 = fa as usize % m;
                let a1 = if a0 + 1 == m { 0 } else { a0 + 1 };
                let r0 = fr as usize;
                let r1 = (r0 + 1).min(rows);
                let (ua, ur) = (fa.fract(), fr.fract());
                let under = (rings[r0][a0] * (1.0 - ua) + rings[r0][a1] * ua) * (1.0 - ur) + (rings[r1][a0] * (1.0 - ua) + rings[r1][a1] * ua) * ur - 0.003;
                p[i] = Vec3::new(c.0 + dx * inv_now * under, y, c.1 + dz * inv_now * under);
            }
            // and the first of the sleeve is evened into it, so that it leaves the trunk in a curve and not at a crease
            let mut old = p.clone();
            for pass in 0..4 {
                if pass > 0 {
                    old.copy_from_slice(&p);
                }
                for i in 0..self.tube {
                    let v = self.bind[i].w[0].0 as usize;
                    let w = 0.6 * (1.0 - t.along[v] * (1.0 / 0.4));
                    if matches!(t.class[v], 2 | 3) && w > 0.0 && !self.near[i].is_empty() {
                        let mean = self.near[i].iter().map(|k| old[*k as usize]).sum::<Vec3>() / self.near[i].len() as f32;
                        p[i] = old[i].lerp(mean, w);
                    }
                }
            }
            let inv_m_tau = std::f32::consts::TAU / m as f32;
            let radius = |a: usize, y: f32| {
                let f = ((top - y) * inv_step).clamp(0.0, rows as f32 - 0.001);
                let i = f as usize;
                rings[i][a] * (1.0 - (f - i as f32)) + rings[i + 1][a] * (f - i as f32)
            };
            // where the opening for the neck meets the tube, all round: from above, the first place that is under its edge
            let edge: [f32; TUBE] = std::array::from_fn(|a| {
                let (sn, cs) = (a as f32 * inv_m_tau).sin_cos();
                let over = |y: f32| y - line.at(radius(a, y) * sn, cs > 0.0);
                let (mut y, mut was) = (top, over(top));
                while was > 0.0 && y > line.front - 0.02 {
                    let next = over(y - 0.003);
                    if next <= 0.0 {
                        y -= 0.003 * was / (was - next).max(1e-6);
                        break;
                    }
                    (y, was) = (y - 0.003, next);
                }
                y
            });
            self.line = Some((line, c.1));
            // evened out where it climbs the side of the neck; the point in front stays one
            let mut edge = edge;
            for _ in 0..8 {
                let was = edge;
                for a in 0..TUBE {
                    let w = (1.6 * (a as f32 * inv_m_tau).sin().abs() - 0.35).clamp(0.0, 1.0);
                    edge[a] += (0.5 * (was[(a + TUBE - 1) % TUBE] + was[(a + 1) % TUBE]) - was[a]) * 0.6 * w;
                }
            }
            // and so is how far out it lies: the hollows and tendons of a neck are not seen in it
            let far: [f32; TUBE] = std::array::from_fn(|a| radius(a, edge[a]));
            let mut even = far;
            for _ in 0..10 {
                let was = even;
                for a in 0..TUBE {
                    even[a] = (0.5 * was[a] + 0.25 * (was[(a + TUBE - 1) % TUBE] + was[(a + 1) % TUBE])).max(far[a] - 0.004);
                }
            }
            let ring_trig: [(f32, f32, f32, f32); TUBE] = std::array::from_fn(|a| {
                let (sn, cs) = (a as f32 * inv_m_tau).sin_cos();
                (sn, cs, edge[a], even[a] - far[a])
            });
            let inv_rows = 1.0 / rows as f32;
            for row in 0..=rows {
                let rt = row as f32 * inv_rows;
                let base_i = self.tube + row * m;
                for (a, &(sn, cs, edge, even)) in ring_trig.iter().enumerate() {
                    let y = edge - rt * (edge - hem);
                    let rad = radius(a, y) + even * (1.0 - (edge - y) * (1.0 / 0.05)).max(0.0);
                    p[base_i + a] = Vec3::new(c.0 + rad * sn, y, c.1 + rad * cs);
                }
            }
            round = Some((hull, top, inv_step, c));
        }
        self.finish_cut(&mut p, &out, t);
        // The last smoothing pass can sink a sleeve into the deltoid.
        // Keep the outer cap close to the arm as it rotates in the socket.
        if self.g.kind() == 0 {
            let joint = r.j[t.shoulders[0]];
            let shoulder = joint.x.abs().max(0.08);
            for i in 0..self.tube {
                let v = self.bind[i].w[0].0 as usize;
                let arm = matches!(t.class[v], 2 | 3);
                let mix = if arm { 1.0 } else { ((skin[i].x.abs()/shoulder-0.66)*3.7).clamp(0.0,1.0)
                    * ((skin[i].y-joint.y+0.095)/0.069).clamp(0.0,1.0) };
                if !arm {
                    let inset = Vec3::new(p[i].x,0.0,p[i].z).normalize_or_zero() * 0.012;
                    p[i] = (p[i]-inset).lerp(skin[i] + out[i]*(0.008 + 0.014*loose), mix);
                }
                let gap = (p[i]-skin[i]).dot(out[i]);
                p[i] += out[i] * (0.008 + 0.006*loose - gap).max(0.0) * mix;
            }
        }
        // Round the transition over the shoulder blade, keeping the sleeve
        // opening and its binding intact. Work from a snapshot on each pass.
        if self.g.kind()==0 {
            for _ in 0..3 {
                let old = p[..self.tube].to_vec();
                for i in 0..self.tube {
                    if self.near[i].is_empty() {continue;}
                    let v = self.bind[i].w[0].0 as usize;
                    if self.edge[i] {
                        if matches!(t.class[v],2|3) {
                            // Even the rim along its own curve, without
                            // rounding the finished hem back into the arm.
                            let mut sum = Vec3::ZERO;
                            let mut count = 0;
                            for &k in &self.near[i] {
                                if self.edge[k as usize] { sum += old[k as usize]; count+=1; }
                            }
                            if count==2 {
                                let q = old[i].lerp(sum*0.5,0.46);
                                p[i] = q + out[i]*(0.007-(q-skin[i]).dot(out[i])).max(0.0);
                            }
                        }
                        continue;
                    }
                    if t.along[v] > 0.38 {continue;}
                    let avg = self.near[i].iter().map(|&k|old[k as usize]).sum::<Vec3>()/self.near[i].len() as f32;
                    let min_gap = (old[i]-skin[i]).dot(out[i]).min(0.005);
                    let q = old[i].lerp(avg,0.52);
                    p[i] = q + out[i]*(min_gap-(q-skin[i]).dot(out[i])).max(0.0);
                }
            }
        }
        if self.g.kind() == 0 && self.tube < n {
            self.feel_skin(t, r, &p, r.j[t.shoulders[0]].y);
            let wide = r.j[t.shoulders[0]].x.abs() + 0.02;
            let quads = self.quads.iter().filter(|q| q.iter().all(|v| *v as usize >= self.tube || p[*v as usize].x.abs() < wide));
            self.falls = crate::creator::rind::Net::new(&p, quads.flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]));
        }
        if let (Some((hull, top, inv_step, c)), Some(cut)) = (round, self.g.collar()) {
            let (tube, rows) = (&p[self.tube..], hull.len() - 1);
            let around = |a: f32| {
                let f = (a / std::f32::consts::TAU).rem_euclid(1.0) * TUBE as f32;
                (f as usize % TUBE, (f as usize + 1) % TUBE, f.fract())
            };
            // how far the cloth is from the axis at a height, and the neck
            let column = |a: usize, y: f32| {
                let far = |row: usize| { let q = tube[row * TUBE + a]; ((q.x - c.0).powi(2) + (q.z - c.1).powi(2)).sqrt() };
                let above = |row: usize| tube[row * TUBE + a].y;
                if y >= above(0) {
                    return far(0);
                }
                let row = (1..rows).find(|r| above(*r) <= y).unwrap_or(rows);
                let f = ((above(row - 1) - y) / (above(row - 1) - above(row)).max(1e-5)).clamp(0.0, 1.0);
                far(row - 1) * (1.0 - f) + far(row) * f
            };
            let edge = |a: f32| { let (i, k, f) = around(a); tube[i].y * (1.0 - f) + tube[k].y * f };
            let out = |a: f32, y: f32| { let (i, k, f) = around(a); column(i, y) * (1.0 - f) + column(k, y) * f };
            let skin = |a: f32, y: f32| {
                let ((i, k, f), g) = (around(a), ((top - y) * inv_step).clamp(0.0, rows as f32 - 0.001));
                let at = |row: usize| hull[row][i] * (1.0 - f) + hull[row][k] * f;
                at(g as usize) * (1.0 - g.fract()) + at(g as usize + 1) * g.fract() - 0.009
            };
            let mut made = collar::Collar::cut(cut, c, &edge, &out, &skin);
            made.pin(c, tube);
            self.collar = Some(made);
        }
        let moved = if self.rest.len() == n { p.iter().zip(&self.rest).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max) } else { f32::MAX };
        let rn = t.body.normals(&r.p);
        for (i, b) in self.bind.iter_mut().enumerate() {
            b.off = if b.rigid { p[i] - r.j[t.root] } else { t.frame_of(&r.p, &rn, b).transpose() * (p[i] - skin[i]) };
        }
        // Interpolate along the spine to avoid a hard step in the fabric at
        // every vertebra during a twist. The sleeves follow the actual arms.
        self.skel.clear();
        if self.g.kind() == 0 {
            let joints = ["root","spine05","spine04","spine03","spine02","spine01"].map(|name| d.bone(name));
            for q in &p[self.tube..] {
                let k = joints.partition_point(|&j| r.j[j].y < q.y).clamp(1, joints.len()-1);
                let (a,b) = (joints[k-1],joints[k]);
                let f = ((q.y-r.j[a].y)/(r.j[b].y-r.j[a].y).max(0.001)).clamp(0.0,1.0);
                self.skel.push((a,b,f));
            }
        }
        self.free = (0..n).map(|i| {
            let b = &self.bind[i];
            let down = self.chart[i][1];
            if b.hold > 0.3 { 0.0 }
            else if self.g.kind() == 0 && i >= self.tube {
                0.004 + 0.014*loose + (0.012 + 0.065*loose)*down.powi(3)
            } else if self.g.kind() == 0 {
                let cuff = (-self.chart[i][2]-2.0).clamp(0.0,1.0);
                0.002 + (0.003 + 0.032*loose)*cuff*cuff
            } else { 0.38*b.ease + 0.046*loose*down*down }
        }).collect();
        if self.around > 0 {
            let pattern = self.coarse(&p);
            match &mut self.hang {
                Some(h) => h.cut(&pattern),
                None => self.hang = Some(hang::Sheet::new(&pattern, self.around / 2, true)),
            }
        } else {
            self.chains.fit(&p, &self.quads);
        }
        self.rest = p;
        self.lay(t, r, [("upperarm01.L", "wrist.L"), ("upperarm01.R", "wrist.R")].map(|(a, b)| (d.bone(a), d.bone(b))));
        if !self.sim.x.is_empty() {
            self.sew();
            self.rest_n = self.shell.normals(&self.rest);
        }
        moved
    }
    // every other point of a skirt, every other row, from the lower edge of the band on
    fn coarse(&self, p: &[Vec3]) -> Vec<Vec3> {
        p.chunks_exact(self.around).skip(1).step_by(2).flat_map(|row| row.iter().step_by(2).copied()).collect()
    }
    fn feel(&self) -> hang::Feel {
        let [_, bend, calm] = self.g.motion;
        let (stiff, skew) = [(5.0, 15.0), (8.0, 18.0), (2.2, 9.0), (13.0, 30.0), (8.0, 16.0), (20.0, 45.0)][self.g.cloth()];
        // (air: what it weighs against how a flat thing is slowed in air, 1.2 kg/m3 * 1.2 / 2, a little of it going through)
        hang::Feel { bend: stiff * (0.4 + 1.2 * bend), skew, calm: 0.4 + 2.4 * calm, air: 0.58 / self.g.stuff().density, grip: 0.4 * self.g.stuff().friction }
    }
    // what the cloth itself takes for its shape: as it was modelled, or smaller when it is cut tight
    fn sew(&mut self) {
        let k = self.g.shrink();
        let small: Vec<Vec3> = self.rest.iter().map(|p| *p * k).collect();
        self.sim.stuff = self.g.stuff();
        self.sim.rest(&small);
    }
    // where a point of the garment belongs on the body as it stands now (hoisted invariants across all vertices)
    // `flesh`: how far the tissue has moved each point of the body, if it moves
    fn place_into(&self, t: &Tailor, r: &Rest, pose: &Pose, body: &[Vec3], bn: &[Vec3], flesh: &[Vec3], out: &mut Vec<Vec3>) {
        let n = self.bind.len();
        out.clear();
        out.reserve(n);
        let hip = pose.r[t.root];
        let hip_t = pose.t[t.root];
        let [j0, j1] = t.shoulders;
        let [rj0, rj1] = [r.j[j0], r.j[j1]];
        let [inv_rx0, inv_rx1] = [1.0 / rj0.x.abs().max(0.08), 1.0 / rj1.x.abs().max(0.08)];
        let [pt0, pt1] = [pose.t[j0], pose.t[j1]];
        for i in 0..n {
            let b = &self.bind[i];
            if b.rigid {
                out.push(hip_t + hip * b.off); // (of a skirt only the band is wanted)
            } else if i >= self.tube {
                let (a, bb, f) = self.skel[i - self.tube];
                let ri = self.rest[i];
                let qa = pose.t[a] + pose.r[a] * (ri - r.j[a]);
                let qb = pose.t[bb] + pose.r[bb] * (ri - r.j[bb]);
                let q = qa.lerp(qb, f);
                let side_r = ri.x * rj0.x < 0.0;
                let (rj, inv_rx, pt) = if side_r { (rj1, inv_rx1, pt1) } else { (rj0, inv_rx0, pt0) };
                let height = ((ri.y - rj.y + 0.165) * (1.0 / 0.175)).clamp(0.0, 1.0);
                let side = (ri.x.abs() * inv_rx).min(1.0);
                let shoulder = pose.t[bb] + pose.r[bb] * (rj - r.j[bb]);
                let follow = side * side * height * (0.72 - 0.20 * self.chart[i][2]);
                out.push(q + (pt - shoulder).clamp_length_max(0.065) * follow);
            } else {
                out.push(b.at(body) + t.frame_of(body, bn, b) * b.off);
            }
        }
        if !self.skin.is_empty() {
            self.lie_on(body, bn, flesh, &mut out[self.tube..]);
        }
    }
    // The trunk of a top hangs from the spine. What it rests on moves of its own, though: the shoulders with the arms, and the flesh.
    fn lie_on(&self, body: &[Vec3], bn: &[Vec3], flesh: &[Vec3], out: &mut [Vec3]) {
        let under = |i: usize, of: &[Vec3]| self.skin[i].iter().map(|(v, w)| of[*v as usize] * *w).sum::<Vec3>();
        if !flesh.is_empty() {
            // from above downwards: what hangs free goes with what it hangs from
            let mut carry = [Vec3::ZERO; TUBE];
            for (i, p) in out.iter_mut().enumerate() {
                let (c, k) = (&mut carry[i % TUBE], self.rests[i]);
                *c = under(i, flesh) * k + *c * ((1.0 - k) * 0.985);
                *p += *c;
            }
        }
        let n = self.high * TUBE;
        let mut push = vec![(0.0f32, Vec3::ZERO); n];
        for (i, q) in push.iter_mut().enumerate() {
            let m = under(i, bn).normalize_or(Vec3::Y);
            *q = ((0.006 - (out[i] - under(i, body)).dot(m)).clamp(0.0, 0.04) * self.bare[i], m);
        }
        for _ in 0..2 {
            let was: Vec<f32> = push.iter().map(|q| q.0).collect();
            for (i, q) in push.iter_mut().enumerate() {
                let (row, a) = (i / TUBE * TUBE, i % TUBE);
                let near = was[row + (a + 1) % TUBE] + was[row + (a + TUBE - 1) % TUBE] + was[if i >= TUBE { i - TUBE } else { i }] + was[if i + TUBE < n { i + TUBE } else { i }];
                q.0 = q.0.max(near * 0.2 * self.bare[i]);
            }
        }
        for (p, (far, m)) in out.iter_mut().zip(push) {
            *p += m * far;
        }
    }
    // which skin lies under each point of the trunk
    fn feel_skin(&mut self, t: &Tailor, r: &Rest, p: &[Vec3], shoulder: f32) {
        const HIGH: f32 = 0.02;
        let ok = |v: usize| match t.class[v] { 1 | 6 => true, 2 | 3 => t.along[v] < 0.3, 4 | 5 => t.along[v] < 0.5, _ => false };
        let all: Vec<u32> = (0..t.class.len() as u32).filter(|v| ok(*v as usize)).collect();
        let low = all.iter().map(|v| r.p[*v as usize].y).fold(f32::MAX, f32::min);
        let bin = |y: f32| ((y - low) / HIGH).max(0.0) as usize;
        let mut bins: Vec<Vec<u32>> = vec![];
        for v in all {
            let k = bin(r.p[v as usize].y);
            if bins.len() <= k {
                bins.resize(k + 1, vec![]);
            }
            bins[k].push(v);
        }
        let tube = &p[self.tube..];
        let mut far = vec![0.0f32; tube.len()];
        self.skin = tube.iter().zip(&mut far).map(|(q, far)| {
            let k = bin(q.y).min(bins.len() - 1);
            let mut best = [(0u32, f32::MAX); 4];
            for v in bins[k.saturating_sub(3)..(k + 4).min(bins.len())].iter().flatten() {
                let d = r.p[*v as usize].distance_squared(*q);
                if d < best[3].1 {
                    best[3] = (*v, d);
                    best.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
                }
            }
            *far = best[0].1.min(1.0).sqrt();
            let sum: f32 = best.iter().map(|b| 1.0 / (b.1 + 1e-4)).sum();
            best.map(|b| (b.0, 1.0 / (b.1 + 1e-4) / sum))
        }).collect();
        self.high = tube.chunks_exact(TUBE).position(|row| row[0].y < shoulder - 0.07).unwrap_or(0).min(30);
        let sleeves = !self.g.sleeveless();
        self.bare = self.skin[..self.high * TUBE].iter().map(|s| {
            let arm: f32 = s.iter().filter(|q| matches!(t.class[q.0 as usize], 2 | 3)).map(|q| q.1).sum();
            let out = s.iter().map(|q| r.p[q.0 as usize].x.abs() * q.1).sum::<f32>() / r.j[t.shoulders[0]].x.abs().max(0.08);
            if sleeves { (1.0 - 1.2 * arm).max(0.0) * ((1.0 - out) * 6.0).clamp(0.0, 1.0) } else { 1.0 }
        }).collect();
        // it rests where it is nearest to the skin of all the way down from the shoulders
        self.rests = vec![1.0; tube.len()];
        for a in 0..TUBE {
            let mut least = f32::MAX;
            for i in (self.high * TUBE + a..tube.len()).step_by(TUBE) {
                least = least.min(far[i]);
                self.rests[i] = (-(far[i] - least) / 0.014).exp();
            }
        }
    }
}

#[derive(Default)]
struct AdvanceScratch {
    bn: Vec<Vec3>,
    flesh: Vec<Vec3>,
    home: Vec<Vec3>,
    out: Vec<Vec3>,
    under_nrm: Vec<Vec<Vec3>>,
    under_ready: Vec<bool>,
    planes: PlanesScratch,
}

// The drawing keeps the triangles until this number differs from the one it saw last. A place for a person in full
// detail passes from one person to another, so no two wardrobes may ever come to the same number.
fn next_change() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

// ---------------------------------------------------------------- what the person wears
// no seams, no print, no folds (finish.w < 0: plain)
fn plain_vertex(p: Vec3, q: Vec3, r: Vec3, n: Vec3, c: [f32; 3], cloth: usize) -> ClothVertex {
    [p.x, p.y, p.z, q.x, q.y, q.z, r.x, r.y, r.z, n.x, n.y, n.z, c[0], c[1], c[2], 1.0, 0.0, 0.0, 0.0, c[0], c[1], c[2], cloth as f32, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, r.x, r.y, 0.0]
}
#[derive(Default)]
struct Sewn {
    mesh: super::cloth_dress::SewnMesh,
    under: Vec<super::cloth_dress::Under>,
    at: Vec<(u32, u32)>, // the first of `under`: which point of which piece
    key: (u32, u32),     // the clothes and the body it was sewn for
    now: Vec<ClothVertex>,
    flap: Option<hang::Sheet>, // what of it hangs free
    trunk: Option<(usize, Shell)>, // which piece is the top right under it, and that without its sleeves
}
pub struct Wardrobe {
    pub worn: Outfit,
    pub inspect: bool,
    pub pieces: Vec<Piece>,
    tailor: Option<std::sync::Arc<Tailor>>,
    net: Option<nedo::Net>,
    pub neural: bool,
    pub fine: bool,
    pub hold: bool, // follow the pose without secondary motion
    made: u32,
    prev: Vec<Vec3>,
    pub ms: f32,       // one step of time for everything worn, milliseconds
    pub steps: f32,    // steps of time in a picture
    pub left: f32,
    pub turns: usize,
    pub drape: bool,   // put everything on afresh
    pub changed: u32,  // what the drawing has to take in anew: a number nobody else has had (next_change)
    hide: Vec<bool>,                 // the skin that is not drawn
    hide_new: std::cell::Cell<bool>, // it has changed since the skin was last painted
    skin: Vec<[f32; 4]>,             // the paint over the skin as the creator last gave it
    scr: AdvanceScratch,
    hips: glam::Quat, // how they were turned in the last picture
    floor: f32,       // how high the lowest of them is
    few: bool,        // only what hangs is worked out (step_fast)
    seat: Option<hang::Seat>, // what they sit or lie on
    pub hung: f32,    // what hangs, milliseconds a picture
    afresh: bool,     // everything has been put on afresh in this picture
    limbs: Option<hang::Limbs>, // this body, for what hangs on it
    pub hat: Option<std::sync::Arc<super::cloth_dress::HatMesh>>, // townspeople only (cloth_dress.rs)
    pub rack: cuts::Rack,                                         // garments cut from real patterns (cuts.rs)
    hat_now: Vec<ClothVertex>,                                    // where it is on their head
    pub held: Option<crate::held::Item>,                          // in the right hand (held.rs)
    held_now: Vec<ClothVertex>,                                   // where it is
    pub extras: super::cloth_dress::Extras,                       // apron, belt, neck scarf
    sewn: Sewn,
}
impl Default for Wardrobe {
    fn default() -> Wardrobe {
        Wardrobe { rack: Default::default(), worn: [None; 3], inspect: false, pieces: vec![], tailor: None, net: None, neural: false, fine: false, hold: false, made: 0, prev: vec![], ms: 0.0, steps: 0.0, left: 0.0, turns: 0, drape: false, changed: 0, hide: vec![], hide_new: Default::default(), skin: vec![], scr: AdvanceScratch::default(), hips: glam::Quat::IDENTITY, floor: 0.0, few: false, seat: None, hung: 0.0, afresh: false, limbs: None, hat: None, hat_now: vec![], held: None, held_now: vec![], extras: Default::default(), sewn: Default::default() }
    }
}
impl Wardrobe {
    pub fn points(&self) -> usize {
        self.pieces.iter().map(|p| p.sim.x.len()).sum()
    }
    pub fn has_net(&self) -> bool {
        self.net.is_some()
    }
    pub fn tailor_shared(&mut self, d: &Data, c: &Person) -> std::sync::Arc<Tailor> {
        self.tailor.get_or_insert_with(|| std::sync::Arc::new(Tailor::new(d, c))).clone()
    }
    pub fn set_hat(&mut self, hat: Option<std::sync::Arc<super::cloth_dress::HatMesh>>) {
        self.hat = hat;
        self.hat_now.clear();
        self.changed = next_change();
    }
    pub fn hold_item(&mut self, item: Option<crate::held::Item>) {
        if self.held != item {
            (self.held, self.changed) = (item, next_change());
            self.held_now.clear();
        }
    }
    pub fn set_extras(&mut self, e: super::cloth_dress::Extras) {
        self.extras = e;
        self.sewn = Default::default();
        self.changed = next_change();
    }
    // Apron, belt and scarf: each point goes with the two points of cloth (or skin) under it, but for the part of an apron below the waist,
    // which hangs (hang.rs). They are sewn over the clothes as these were cut, again when the clothes or the body change
    fn place_extras(&mut self, s: &Scene, dt: f32) {
        use super::cloth_dress::{sew_extras, under_apron, Stature, Under};
        self.sewn.now.clear();
        if !self.extras.any() || self.pieces.is_empty() {
            return;
        }
        if self.sewn.key != (self.changed, s.made) {
            let (d, n) = (&s.d, self.pieces.iter().map(|p| p.rest.len()).sum::<usize>());
            let mut under = Vec::with_capacity(n + d.nb);
            let mut at = Vec::with_capacity(n);
            let carried = |v: u32| under_apron(&d.bones[d.bone_of(v as usize)].name);
            for (k, p) in self.pieces.iter().enumerate() {
                for (i, q) in p.rest.iter().enumerate() {
                    let v = p.bind[i].w[0].0;
                    if carried(v) {
                        under.push(Under { p: *q, v, skin: false });
                        at.push((k as u32, i as u32));
                    }
                }
            }
            under.extend((0..d.nb as u32).filter(|v| carried(*v)).map(|v| Under { p: s.rest.p[v as usize], v, skin: true }));
            self.sewn.mesh = sew_extras(&self.extras, &Stature::of(d, &s.rest), &under);
            (self.sewn.under, self.sewn.at) = (under, at);
            self.changed = next_change();
            self.sewn.key = (self.changed, s.made);
            self.sewn.flap = None;
            self.sewn.trunk = self.pieces.iter().enumerate().filter(|(_, p)| p.g.kind() == 0).max_by_key(|(_, p)| p.g.layer).map(|(i, p)| {
                let quads = p.quads.iter().filter(|q| q.iter().all(|v| *v as usize >= p.tube));
                (i, Shell::new(p.rest.len(), quads.flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).filter(|t| t[1] != t[2]).collect()))
            });
        }
        let Sewn { mesh, under, at, now, flap, trunk, .. } = &mut self.sewn;
        let (d, pieces) = (&s.d, &self.pieces);
        let live = |i: u32| match at.get(i as usize) {
            Some(&(k, j)) => pieces[k as usize].sim.x[j as usize],
            None => s.body[under[i as usize].v as usize],
        };
        now.extend(mesh.points.iter().map(|q| {
            let [a, b] = q.on;
            let rest = under[a as usize].p.lerp(under[b as usize].p, q.mix);
            let turn = s.pose.r[d.bone_of(under[if q.mix < 0.5 { a } else { b } as usize].v as usize)];
            plain_vertex(live(a).lerp(live(b), q.mix) + turn * (q.p - rest), turn * q.n, q.p, q.n, q.colour, q.cloth)
        }));
        let (Some((first, wide, rows)), Some(limbs)) = (mesh.flap, &self.limbs) else { return };
        let spots = |f: &dyn Fn(usize) -> Vec3| -> Vec<Vec3> { (1..rows).step_by(2).flat_map(|r| (0..wide).step_by(2).map(move |c| first + r * wide + c)).map(f).collect() };
        // an apron is of stout linen: 0.24 kg/m2
        let feel = hang::Feel { bend: 9.0, skew: 20.0, calm: 1.8, air: 2.0, grip: 0.25 };
        let gap = GAPS[2] + 0.004;
        let held: Vec<Vec3> = now[first + wide..first + 2 * wide].iter().step_by(2).map(|v| Vec3::new(v[0], v[1], v[2])).collect();
        let afresh = flap.is_none() || dt <= 0.0 || self.afresh;
        let h = flap.get_or_insert_with(|| {
            let cut = spots(&|i| mesh.points[i].p);
            let mut h = hang::Sheet::new(&cut, wide.div_ceil(2), false);
            h.settle(&cut, limbs, &as_modelled(&s.rest), feel, gap);
            h
        });
        let air = hang::Air { gap, wind: s.breeze() * 0.48 - s.going.clamp_length_max(6.0), floor: self.floor, seat: self.seat };
        if afresh || self.hold {
            h.place(&held, limbs, &s.pose, &air);
        } else {
            h.step(&held, limbs, &s.pose, &air, feel, dt.clamp(0.0001, 0.05));
        }
        let mut x: Vec<Vec3> = vec![Vec3::ZERO; wide * rows];
        h.show(&mut x);
        // over what is worn under it, layer by layer
        let mut planes = vec![Plane::default(); x.len()];
        let lower = pieces.iter().filter(|u| u.g.kind() != 0).map(|u| (u, &u.shell));
        for (u, shell) in lower.chain(trunk.as_ref().map(|(i, shell)| (&pieces[*i], shell))) {
            shell.normals_into(&u.sim.x, &mut self.scr.out);
            shell.planes_with(&u.sim.x, &self.scr.out, &u.before, &x, 0.05, 0.006, &mut planes, &mut self.scr.planes);
            for (p, pl) in x.iter_mut().zip(&planes).filter(|q| q.1.r > 0.0) {
                *p += pl.n * (pl.r - (*p - pl.p).dot(pl.n)).max(0.0);
            }
        }
        if !afresh {
            h.moved(&x);
        }
        for (p, v) in x[..wide].iter_mut().zip(&now[first..]) {
            *p = Vec3::new(v[0], v[1], v[2]);
        }
        h.faces(&x, &mut self.scr.home);
        for ((v, p), n) in now[first..].iter_mut().zip(&x).zip(&self.scr.home) {
            v[..6].copy_from_slice(&[p.x, p.y, p.z, n.x, n.y, n.z]);
        }
    }
    // The hat is a rigid piece: it goes where the head bone goes
    fn place_hat(&mut self, s: &Scene) {
        self.hat_now.clear();
        let Some(h) = &self.hat else { return };
        let b = s.d.bone("head");
        let (Some(at), Some(turn)) = (s.pose.t.get(b), s.pose.r.get(b)) else { return };
        self.hat_now.extend(h.points.iter().map(|&(local, n, c)| {
            let (p, q) = (*at + *turn * local, *turn * n);
            let r = s.rest.j[b] + local;
            plain_vertex(p, q, r, n, c, h.cloth)
        }));
    }
    // and what they hold where the right wrist goes
    fn place_held(&mut self, s: &Scene) {
        self.held_now.clear();
        let Some(item) = self.held else { return };
        let b = s.d.bone("wrist.R");
        let (Some(at), Some(turn)) = (s.pose.t.get(b), s.pose.r.get(b)) else { return };
        let cloth = crate::held::mesh(item).cloth;
        self.held_now.extend(crate::held::on_wrist(&s.d, &s.rest, item).map(|(local, n, c)| plain_vertex(*at + *turn * local, *turn * n, s.rest.j[b] + local, n, c, cloth)));
    }
    pub fn set_tailor(&mut self, t: std::sync::Arc<Tailor>) {
        self.tailor = Some(t);
    }
    // Fast (~0.08 ms) per-body-vertex clothing lookup for impostor baking using Tailor's shared body classification.
    // Returns (linear_rgb, outward_offset_m) per vertex; offset == 0.0 means bare skin.
    pub fn impostor_clothes(&self, d: &Data) -> Vec<([f32; 3], f32, usize)> {
        let mut out = vec![([0.0f32; 3], 0.0f32, 0); d.nb];
        let Some(t) = &self.tailor else { return out };
        let b = &t.base;
        let j = |n: &str| b.j[d.bone(n)];
        let spine3_y = j("spine03").y;
        let spine5_y = j("spine05").y;
        let neck_p = t.nape(d, b);

        let mut tubes = vec![];
        for slot_i in [1usize, 0, 2] {
            let Some(g) = self.worn[slot_i] else { continue };
            // the waist and hem of what hangs round both legs, if anything does (impostor_skirts makes the tube itself)
            let skirt = if g.kind() == 2 { Some(g) } else { g.below() }.map(|s| t.skirt_span(d, b, &s));
            tubes.extend(skirt);
            let col = g.colour();
            let rgb = [col.x, col.y, col.z];
            let k = &g.k;
            let off = match slot_i {
                1 => 0.006 + 0.010 * g.loose(),
                0 => 0.009 + 0.012 * g.loose(),
                _ => 0.015 + 0.016 * g.loose(),
            };
            match g.kind() {
                0 => {
                    let hem = (spine3_y + 0.03) + (t.crotch + 0.02 - spine3_y - 0.03) * if skirt.is_some() { 0.45 } else { k[0] };
                    let sleeve = 0.04 + 1.88 * k[1];
                    let neck_r = 0.066 + 0.030 * k[3];
                    for v in 0..d.nb {
                        let p = b.p[v];
                        let c = t.class[v];
                        if c == 0 || c == 7 || c == 8 {
                            continue;
                        }
                        let q = p - neck_p;
                        let deep = if q.y < 0.0 && q.z > 0.0 { 1.0 + 1.6 * k[3] } else { 1.0 };
                        let collar = (Vec3::new(q.x, q.y / deep, q.z).length() - neck_r) * if q.y < 0.0 { 1.0 / deep.sqrt() } else { 1.0 };
                        let in_top = collar > 0.0
                            && p.y > hem
                            && match c {
                                2 | 3 => t.along[v] <= sleeve,
                                1 | 4 | 5 | 6 => true,
                                _ => false,
                            };
                        let in_skirt = skirt.is_some_and(|s| under_skirt(c, p.y, s));
                        if in_top || in_skirt {
                            out[v] = (rgb, off, g.cloth());
                        }
                    }
                }
                2 => {
                    for v in 0..d.nb {
                        if skirt.is_some_and(|s| under_skirt(t.class[v], b.p[v].y, s)) {
                            out[v] = (rgb, off, g.cloth());
                        }
                    }
                }
                _ => {
                    let waist = spine5_y + 0.02 + (spine3_y + 0.04 - spine5_y - 0.02) * k[3];
                    let len = 0.22 + 1.71 * k[0];
                    for v in 0..d.nb {
                        let p = b.p[v];
                        let c = t.class[v];
                        if p.y <= waist && (c == 1 || ((c == 4 || c == 5) && t.along[v] <= len)) {
                            out[v] = (rgb, off, g.cloth());
                        }
                    }
                }
            }
        }
        // under a tube the cloth on the skin lies close, so that it stays inside the tube
        for (v, o) in out.iter_mut().enumerate() {
            if tubes.iter().any(|&(top, end)| under_skirt(t.class[v], b.p[v].y, (top - 0.02, end))) {
                o.1 = o.1.min(0.004);
            }
        }
        out
    }
    // The tubes of the skirts, and of dresses, tunics and long coats below the waist, for the meshes of npc_lod.rs: points in the
    // modelled pose of this body, and triangles between them.
    pub fn impostor_skirts(&self, d: &Data, r: &Rest) -> (Vec<SkirtPoint>, Vec<u32>) {
        let (mut v, mut idx, mut inner) = (vec![], vec![], vec![]);
        let Some(t) = &self.tailor else { return (v, idx) };
        let mut body = vec![];
        for slot_i in [1usize, 0, 2] {
            let Some(g) = self.worn[slot_i] else { continue };
            let Some(s) = (if g.kind() == 2 { Some(g) } else { g.below() }) else { continue };
            if body.is_empty() {
                body = (0..d.nb).filter(|v| matches!(t.class[*v], 1 | 4 | 5)).map(|v| r.p[v]).collect();
            }
            // (further out than the paint of the same garment in impostor_clothes)
            let ease = [0.015, 0.012, 0.021][slot_i] + [0.012, 0.010, 0.016][slot_i] * g.loose();
            let leg = |n: &str| (d.bone(n) as u8, r.j[d.bone(n)].x);
            let cut = SkirtCut { span: t.skirt_span(d, r, &s), crotch: r.j[t.root].y + t.crotch - t.base.j[t.root].y, flare: s.k[1], ease, col: g.colour(), cloth: g.cloth(), hips: t.root as u8, legs: [leg("upperleg01.L"), leg("upperleg01.R")] };
            skirt_tube(&body, &cut, &mut inner, &mut v, &mut idx);
        }
        (v, idx)
    }
}

// is this point of the body (its class, its height as modelled) under a skirt from `top` to `end`? The trunk always is; a leg only
// down to the hem
fn under_skirt(class: u8, y: f32, (top, end): (f32, f32)) -> bool {
    y <= top && (class == 1 || (matches!(class, 4 | 5) && y >= end))
}
pub struct SkirtPoint {
    pub pos: Vec3,
    pub nrm: Vec3,
    pub col: Vec3,
    pub cloth: usize, // of CLOTHS
    pub bi: [u8; 4],
    pub bw: [u8; 4],
}
struct SkirtCut {
    span: (f32, f32), // waist and hem
    crotch: f32,
    flare: f32,
    ease: f32,
    col: Vec3,
    cloth: usize,
    hips: u8,
    legs: [(u8, f32); 2], // bone, and to which side of the middle it is
}
const SKIRT_ROUND: usize = 16;
// One tube: rings round the outline of hips and legs, never narrowing downwards, widening as the garment flares, and outside the
// tubes already made (`inner`: waist, step, rings).
fn skirt_tube(body: &[Vec3], cut: &SkirtCut, inner: &mut Vec<(f32, f32, Vec<[f32; SKIRT_ROUND]>)>, v: &mut Vec<SkirtPoint>, idx: &mut Vec<u32>) {
    const M: usize = SKIRT_ROUND;
    let (top, end) = cut.span;
    let rows = (((top - end) / 0.08).ceil() as usize).clamp(3, 10);
    let step = (top - end) / rows as f32;
    // (the body within a whole step of a ring, so that it stays inside between the rings too)
    let slice = |y: f32| -> Vec<(f32, f32)> { body.iter().filter(|p| (p.y - y).abs() < step + 0.01).map(|p| (p.x, p.z)).collect() };
    let first = slice(top);
    let c = (0.0, first.iter().map(|q| q.1).sum::<f32>() / first.len().max(1) as f32);
    // the corners of the rings stand half a step off the middle of front and back, so that each belongs to one leg alone
    let (hs, hc) = (std::f32::consts::PI / M as f32).sin_cos();
    let turned = |q: (f32, f32)| { let (x, z) = (q.0 - c.0, q.1 - c.1); (c.0 + x * hc - z * hs, c.1 + x * hs + z * hc) };
    let mut rings: Vec<[f32; M]> = Vec::with_capacity(rows + 1);
    for row in 0..=rows {
        let y = top - row as f32 * step;
        let s: Vec<(f32, f32)> = slice(y).into_iter().map(turned).collect();
        let o = if s.len() >= 3 { outline(&s, c, M) } else { vec![0.0; M] };
        let flare = step * (0.02 + 0.3 * cut.flare) * if y > cut.crotch { 0.5 } else { 1.0 };
        let mut ring = [0.0f32; M];
        for a in 0..M {
            // (a flat side of the tube lies nearer to the middle than its corners)
            ring[a] = o[a] / (std::f32::consts::PI / M as f32).cos() + cut.ease;
            if let Some(up) = rings.last() {
                ring[a] = ring[a].max(up[a] + if row < 2 { 0.0 } else { flare });
            }
            for (t, h, under) in inner.iter() {
                let f = (t - y) / h;
                if f >= 0.0 && f <= (under.len() - 1) as f32 {
                    let i = (f as usize).min(under.len() - 2);
                    ring[a] = ring[a].max(under[i][a] + (under[i + 1][a] - under[i][a]) * (f - i as f32) + 0.006);
                }
            }
        }
        rings.push(ring);
    }
    let first_point = v.len() as u32;
    let at = |row: usize, a: usize| {
        let (s, co) = ((a as f32 + 0.5) / M as f32 * std::f32::consts::TAU).sin_cos();
        let r = rings[row][a % M];
        Vec3::new(c.0 + r * s, top - row as f32 * step, c.1 + r * co)
    };
    for row in 0..=rows {
        for a in 0..M {
            let pos = at(row, a);
            let down = at((row + 1).min(rows), a) - at(row.saturating_sub(1), a);
            let round = at(row, a + 1) - at(row, a + M - 1);
            let nrm = down.cross(round).normalize_or(Vec3::Y);
            // the waist goes with the hips, lower down more and more with the leg of its side: the front and back open with the stride
            let legs = ((top - pos.y) / (top - cut.crotch).max(0.05)).clamp(0.0, 1.0) * 0.86;
            let left = if pos.x * cut.legs[0].1 > 0.0 { 1.0 } else { 0.0 };
            let (l, rt) = ((255.0 * legs * left).round() as u8, (255.0 * legs * (1.0 - left)).floor() as u8);
            v.push(SkirtPoint { pos, nrm, col: cut.col, cloth: cut.cloth, bi: [cut.hips, cut.legs[0].0, cut.legs[1].0, 0], bw: [255 - l - rt, l, rt, 0] });
            if row < rows {
                let (i, j) = (first_point + (row * M) as u32, first_point + (row * M + M) as u32);
                let (a, b) = (a as u32, ((a + 1) % M) as u32);
                idx.extend_from_slice(&[i + a, j + a, j + b, i + a, j + b, i + b]);
            }
        }
    }
    inner.push((top, step, rings));
}

impl Wardrobe {
    // The paint over the skin, point by point of the body: where clothes cover the skin its fourth number is made -1, and the body's
    // shader draws nothing there (human.wgsl, fs_body). `over`: the creator has new paint; `repaint`: the clothes have changed.
    fn hidden(&self) -> Vec<[f32; 4]> {
        self.skin.iter().enumerate().map(|(v, c)| if self.hide.get(v).copied().unwrap_or(false) || self.rack.on.iter().any(|f| f.hide[v]) { [c[0], c[1], c[2], -1.0] } else { *c }).collect()
    }
    pub fn over(&mut self, c: Vec<[f32; 4]>) -> Vec<[f32; 4]> {
        self.skin = c;
        self.hide_new.set(false);
        self.hidden()
    }
    pub fn repaint(&self) -> Option<Vec<[f32; 4]>> {
        (self.hide_new.replace(false) && !self.skin.is_empty()).then(|| self.hidden())
    }
}
const HIDE_SKIN: bool = false;
// how far off the skin a skirt stays: with a top, by itself, as part of what goes over everything
const GAPS: [f32; 3] = [0.010, 0.008, 0.016];
fn as_modelled(r: &Rest) -> Pose {
    Pose { r: vec![glam::Quat::IDENTITY; r.j.len()], t: r.j.clone(), blink: 0.0 }
}
// Called once a picture, after the body has moved: makes what is worn, fits it to a changed body, and lets time pass for the cloth.
pub fn step(s: &mut Scene, dt: f32) {
    let mut w = std::mem::take(&mut s.cloth);
    // DRAPE_AT=150: put everything on afresh at that picture (for a film of the cloth settling)
    static DRAPE_AT: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if *DRAPE_AT.get_or_init(|| std::env::var("DRAPE_AT").ok().and_then(|s| s.parse::<usize>().ok())) == Some(COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        w.drape = true;
    }
    w.advance(s, dt);
    w.wear_cuts(s);
    w.place_hat(s);
    w.place_held(s);
    w.place_extras(s, dt);
    s.cloth = w;
}
// The same for one of many: what lies close is put where it belongs and does not swing, only what hangs is worked out.
// dt 0: everything is put on afresh (for the picture of somebody far away)
pub fn step_fast(s: &mut Scene, dt: f32) {
    let mut w = std::mem::take(&mut s.cloth);
    (w.drape, w.few) = (w.drape || dt <= 0.0, true);
    w.advance(s, dt);
    w.few = false;
    w.wear_cuts(s);
    w.place_hat(s);
    w.place_held(s);
    w.place_extras(s, dt);
    s.cloth = w;
}
impl Wardrobe {
    // Four short, overlapping contact capsules follow the outside of the
    // uppermost bodice. Sample its posed surface so size, layers and motion
    // change the place where long locks come to rest.
    pub fn hides(&self) -> &[bool] {
        &self.hide
    }
    pub fn dressed(&self) -> bool {
        !self.pieces.is_empty() || self.worn.iter().all(|g| g.is_none())
    }
    // points and normals of the tops as they hang now
    pub fn outside(&self) -> Vec<(Vec3, Vec3)> {
        self.pieces.iter().filter(|p| p.g.kind() == 0 && p.placed).flat_map(|p| p.sim.x.iter().copied().zip(p.shell.normals(&p.sim.x))).collect()
    }
    // the points of all tops, and whether nothing is worn over them (a sleeve ends under the trunk of its top)
    #[cfg(test)]
    pub fn layers(&self) -> Vec<(Vec3, bool)> {
        let most = self.pieces.iter().filter(|p| p.g.kind() == 0).map(|p| p.g.layer).max();
        self.pieces.iter().filter(|p| p.g.kind() == 0).flat_map(|p| p.sim.x.iter().enumerate().map(move |(i, x)| (*x, i >= p.tube && Some(p.g.layer) == most))).collect()
    }
    // everything of the tops that hair can fall on: points, and triangles between them
    pub fn on_top(&self, mut f: impl FnMut(&[Vec3], &crate::creator::rind::Net)) {
        for p in self.pieces.iter().filter(|p| p.g.kind() == 0 && p.placed) {
            f(&p.sim.x, &p.falls);
            if let Some(c) = &p.collar {
                f(&c.now(&p.sim.x[p.tube..], None), &c.falls);
            }
        }
    }
    fn advance(&mut self, s: &Scene, dt: f32) {
        self.under_open();
        if self.worn.iter().all(|g| g.is_none()) && self.pieces.is_empty() {
            return;
        }
        let d = &s.d;
        if self.tailor.is_none() {
            self.tailor = Some(std::sync::Arc::new(Tailor::new(d, &s.c)));
        }
        let t = self.tailor.as_ref().unwrap();
        // the bottom is put on first: the top lies over it (at most 5 garments: bottom + top/over with optional under-layer)
        let mut want_buf: [Option<Garment>; 5] = [None; 5];
        let mut want_n = 0usize;
        if let Some(g) = self.worn[1] {
            want_buf[want_n] = Some(g);
            want_n += 1;
        }
        for g in [self.worn[0], self.worn[2]].into_iter().flatten() {
            if let Some(b) = g.below() {
                want_buf[want_n] = Some(b);
                want_n += 1;
            }
            want_buf[want_n] = Some(g);
            want_n += 1;
        }
        let want = &want_buf[..want_n];
        let same = want.len() == self.pieces.len() && want.iter().zip(&self.pieces).all(|(g, p)| g.unwrap().same_cut(&p.g, self.fine, p.fine));
        if !same {
            let mut old: Vec<Piece> = std::mem::take(&mut self.pieces);
            self.pieces.reserve(want.len());
            for g in want {
                let g = g.unwrap();
                match old.iter().position(|p| g.same_cut(&p.g, self.fine, p.fine)) {
                    Some(i) => self.pieces.push(old.remove(i)),
                    None => {
                        let Some(piece)=Piece::new(t, d, &s.rest, g, self.fine) else {
                            // Never apply the next item's bindings to an invalid pattern.
                            self.pieces.clear();
                            self.hide.clear();
                            self.hide_new.set(true);
                            self.changed = next_change();
                            return;
                        };
                        self.pieces.push(piece);
                    }
                }
            }
            self.changed = next_change();
            let mut hide = vec![false; d.nb];
            // Keep the skin under clothes except on the trunk under a top. The top hangs from
            // the spine while the flesh moves, so chest and back would come through it. HIDE_SKIN hides all that is covered.
            for p in self.pieces.iter().filter(|p| p.g.cut == 0) {
                let trunk = p.g.kind() == 0;
                for v in 0..d.nb {
                    hide[v] |= p.hide[v] && (HIDE_SKIN || (trunk && t.class[v] == 1));
                }
            }
            if hide != self.hide {
                self.hide = hide;
                self.hide_new.set(true);
            }
        }
        let reshaped = self.made != s.made;
        self.made = s.made;
        for (p, g) in self.pieces.iter_mut().zip(want) {
            let g = g.unwrap();
            let was = p.g;
            p.g = g;
            if was.cloth() != g.cloth() || was.shrink() != g.shrink() {
                p.sew();
            }
            if reshaped && p.placed && p.shape(t, d, &s.rest) > 0.02 {
                p.placed = false; // a different body all at once: put on afresh
            }
        }
        let body = &s.body;
        if self.pieces.iter().any(|p| p.hang.is_some()) || self.extras.apron.is_some() {
            if reshaped || self.limbs.is_none() {
                let j = |n: &str| s.rest.j[d.bone(n)].y;
                self.limbs = Some(hang::Limbs::new(d, &s.rest, &t.class, &t.along, j("spine03") + 0.05, j("root") + t.crotch - t.base.j[t.root].y, 0.012));
            }
        } else {
            self.limbs = None;
        }
        t.body.normals_into(body, &mut self.scr.bn);
        self.scr.flesh.clear();
        if let Some(soft) = s.soft.as_ref().filter(|_| s.soft_on && !self.few) {
            soft.moved(d.nb, &mut self.scr.flesh);
        }
        // Snap to the animated anchors on teleports and after suspended frames.
        // (a runner covers more than 0.3 m in one long picture: what counts as a teleport grows with the time that passed)
        let far = 0.3f32.max(dt * 12.0);
        let hips = s.pose.r[t.root];
        let turned = std::mem::replace(&mut self.hips, hips).angle_between(hips) > 0.35f32.max(dt * 14.0);
        let jump = self.prev.len() != body.len() || dt > 0.12 || turned || body[0].distance_squared(self.prev[0]) > far * far;
        if jump {
            self.prev.clear();
            self.prev.extend_from_slice(body);
        }
        let again = std::mem::take(&mut self.drape) || jump;
        self.afresh = again;
        // a chair is as wide as a chair; a bed goes on from where they sat down to its edge
        self.seat = s.settle.map(|q| {
            let at = crate::world::to_local2(q.at);
            let half = if q.lie { (q.edge.0 - q.at).length() as f32 + 0.17 } else { 0.22 };
            hang::Seat { at: Vec3::new(at.x, s.floor + q.high, at.y), way: Vec3::new(q.way.sin(), 0.0, q.way.cos()), span: if q.lie { (-0.95, 0.95) } else { (-0.18, 0.25) }, half, tidy: if q.k < 1.0 { ((q.k - 0.4) * 2.0).clamp(0.0, 1.0) } else { 0.1 } }
        });
        let still = |gap: f32, floor: f32, seat: Option<hang::Seat>| hang::Air { gap, wind: Vec3::ZERO, floor, seat };
        let few = self.few;
        for p in self.pieces.iter_mut().filter(|p| !p.placed || again || few && p.hang.is_none()) {
            let mut x = std::mem::take(&mut p.sim.x);
            p.place_into(t, &s.rest, &s.pose, body, &self.scr.bn, &self.scr.flesh, &mut x);
            let (m, feel) = (p.around, p.feel());
            let pattern = if m > 0 { p.coarse(&p.rest) } else { vec![] };
            if let (Some(h), Some(limbs)) = (&mut p.hang, &self.limbs) {
                h.settle(&pattern, limbs, &as_modelled(&s.rest), feel, GAPS[p.g.slot()]);
                let held: Vec<Vec3> = x[m..2 * m].iter().step_by(2).copied().collect();
                h.place(&held, limbs, &s.pose, &still(GAPS[p.g.slot()], self.floor, self.seat));
                let band = x[..m].to_vec();
                h.show(&mut x);
                x[..m].copy_from_slice(&band);
            }
            p.sim.x = x;
            p.sim.still();
            p.before.clear();
            p.before.extend_from_slice(&p.sim.x);
            p.sway.clear();
            p.chains.reset(&p.sim.x);
            p.placed = true;
        }
        if dt <= 0.0 {
            self.join_waists();
            self.prev.clear();
            self.prev.extend_from_slice(body);
            return;
        }
        let clock = std::time::Instant::now();
        let wind = s.breeze() * 0.48 - s.going.clamp_length_max(6.0);
        self.floor = if self.limbs.is_some() { body.iter().map(|p| p.y).fold(f32::MAX, f32::min) } else { 0.0 };
        let mut air = hang::Air { gap: GAPS[0], wind, floor: self.floor, seat: self.seat };
        let dt = dt.clamp(0.0001, 0.05);
        let np = self.pieces.len();
        self.scr.under_nrm.resize_with(np, Vec::new);
        self.scr.under_ready.clear();
        self.scr.under_ready.resize(np, false);
        let mut hung = 0.0;
        for i in 0..np {
            let (under, rest) = self.pieces.split_at_mut(i);
            let p = &mut rest[0];
            if few && p.hang.is_none() {
                continue;
            }
            let n = p.bind.len();
            p.place_into(t, &s.rest, &s.pose, body, &self.scr.bn, &self.scr.flesh, &mut self.scr.home);
            let frozen = self.hold || p.g.design[5] <= 0.0001;
            let (m, feel) = (p.around, p.feel());
            let hangs = if let (Some(h), Some(limbs)) = (&mut p.hang, &self.limbs) {
                let held: Vec<Vec3> = self.scr.home[m..2 * m].iter().step_by(2).copied().collect();
                air.gap = GAPS[p.g.slot()];
                let clock = std::time::Instant::now();
                if frozen { h.place(&held, limbs, &s.pose, &air) } else { h.step(&held, limbs, &s.pose, &air, feel, dt) }
                h.show(&mut p.sim.x);
                p.sim.x[..m].copy_from_slice(&self.scr.home[..m]);
                hung += clock.elapsed().as_secs_f32() * 1000.0;
                true
            } else {
                false
            };
            if !frozen && !hangs {
                p.shell.normals_into(&self.scr.home, &mut self.scr.out);
                let facing: f32 = (0..n).filter(|i| !p.bind[*i].rigid).take(200).map(|i| self.scr.out[i].dot(self.scr.home[i] - p.bind[i].at(body))).sum();
                if facing < 0.0 {
                    for o in &mut self.scr.out {
                        *o = -*o;
                    }
                }
            }
            let normal_arg: &[Vec3] = if frozen { &[] } else { &self.scr.out };
            if !hangs {
                p.chains.swing(&mut p.sim.x, &mut p.sim.v, &self.scr.home, normal_arg, &p.free, &p.bind, &p.chart, &p.g, wind, dt, frozen);
                if p.g.cut > 0 {
                    p.sway.clear();
                    p.sway.extend(p.sim.x.iter().zip(&self.scr.home).map(|(x, h)| *x - *h));
                }
            }
            // a skirt is moved by the legs under it; a top lies over what is worn below it
            let [a, b] = &mut p.sim.planes;
            b.iter_mut().for_each(|pl| pl.r = 0.0);
            // On a skin-bound panel the matching point on the posed body
            // is known. Enforce clearance without snapping to a nearby limb.
            if !hangs {
                for (i, plane) in a.iter_mut().enumerate().take(p.tube) {
                    let bind = &p.bind[i];
                    let v = bind.w[0].0 as usize;
                    if p.g.kind() == 0 && t.class[v] == 1 {
                        continue;
                    }
                    plane.p = bind.at(body);
                    plane.n = bind.at(&self.scr.bn).normalize_or(self.scr.bn[v]);
                    plane.r = if p.g.kind() == 0 { 0.006 } else { 0.0035 };
                    let gap = (p.sim.x[i] - plane.p).dot(plane.n);
                    p.sim.x[i] += plane.n * (plane.r - gap).max(0.0);
                }
            }
            for (ui, u) in under.iter().enumerate() {
                if u.g.slot() == p.g.slot() || few && u.hang.is_none() {
                    continue;
                }
                if !self.scr.under_ready[ui] {
                    u.shell.normals_into(&u.sim.x, &mut self.scr.under_nrm[ui]);
                    self.scr.under_ready[ui] = true;
                }
                u.shell.planes_with(&u.sim.x, &self.scr.under_nrm[ui], &u.before, &p.sim.x, 0.04, 0.005, b, &mut self.scr.planes);
                for (x, pl) in p.sim.x.iter_mut().zip(b.iter()).filter(|q| q.1.r > 0.0) {
                    *x += pl.n * (pl.r - (*x - pl.p).dot(pl.n)).max(0.0);
                }
            }
            let damp_f = 1.0 - dt * 3.0 * p.sim.stuff.friction;
            for i in 0..n {
                // Drop inward velocity on contact. Projecting out of a collider
                // is a correction, never an extra impulse on the next frame.
                for plane in [a[i], b[i]] {
                    if plane.r > 0.0 && (p.sim.x[i] - plane.p).dot(plane.n) <= plane.r + 0.0002 {
                        let v = p.sim.v[i];
                        p.sim.v[i] = (v - plane.n * v.dot(plane.n).min(0.0)) * damp_f;
                    }
                }
            }
            if hangs {
                p.hang.as_mut().unwrap().moved(&p.sim.x);
            }
            p.before.copy_from_slice(&p.sim.x);
        }
        self.join_waists();
        let ms = clock.elapsed().as_secs_f32() * 1000.0;
        self.ms += (ms - self.ms) * if self.ms == 0.0 { 1.0 } else { 0.1 };
        self.hung += (hung - self.hung) * 0.1;
        self.steps = (dt * 90.0).ceil();
        self.prev.clear();
        self.prev.extend_from_slice(body);
    }
    // The last ring of the bodice and the first ring of the skirt share
    // an angular parameter. Constrain them after layer contacts, every frame.
    fn join_waists(&mut self) {
        for i in 1..self.pieces.len() {
            let (lower,upper)=self.pieces.split_at_mut(i);
            let (a,b)=(&mut lower[i-1],&mut upper[0]);
            if a.g.wear!=WEARS.len()-1 || a.g.layer!=b.g.layer || b.g.kind()!=0 || a.around!=2*TUBE { continue; }
            let end=b.sim.x.len()-TUBE;
            for k in 0..TUBE {
                let target=b.sim.x[end+k].lerp(a.sim.x[2*k],0.45);
                let db=target-b.sim.x[end+k];
                for j in 1..=4.min((end-b.tube)/TUBE) {
                    let t=1.0-j as f32*0.2;
                    b.sim.x[end+k-TUBE*j]+=db*t*t;
                }
                a.sim.x[2*k]=target;
                b.sim.x[end+k]=target;
            }
            // (the skirt has a point between every two of the bodice)
            for k in 0..TUBE {
                a.sim.x[2*k+1]=a.sim.x[2*k].lerp(a.sim.x[2*((k+1)%TUBE)],0.5);
            }
        }
    }
    // how many points of the legs are outside what hangs round them (by more than 3 mm)
    fn hung_through(&self, s: &Scene) -> usize {
        let Some(t) = &self.tailor else { return 0 };
        self.pieces.iter().filter(|p| p.hang.is_some()).map(|p| {
            let n = p.shell.normals(&p.sim.x);
            let (m, x) = (p.around, &p.sim.x);
            // (which way is out: from the middle of the hem's ring)
            let mid = x[..m].iter().sum::<Vec3>() / m as f32;
            let sign = (0..m).map(|i| n[i].dot(x[i] - mid)).sum::<f32>().signum();
            let n: Vec<Vec3> = n.iter().map(|n| *n * sign).collect();
            let skin: Vec<Vec3> = (0..s.d.nb).filter(|v| matches!(t.class[*v], 4 | 5)).map(|v| s.body[v]).collect();
            let mut pl = vec![Plane::default(); skin.len()];
            p.shell.planes(x, &n, x, &skin, 0.04, 0.001, &mut pl);
            pl.iter().zip(&skin).filter(|(q, v)| q.r > 0.0 && (**v - q.p).dot(q.n) > 0.003 && (**v - q.p).reject_from(q.n).length() < 0.012).count()
        }).sum()
    }
    // how many points of cloth are under the skin, and how many points of skin stand out through the cloth
    pub fn through(&self, s: &Scene) -> (usize, usize) {
        let Some(t) = &self.tailor else { return (0, 0) };
        let bn = t.body.normals(&s.body);
        let (mut under, mut out) = (0, 0);
        for p in &self.pieces {
            let mut pl = vec![Plane::default(); p.sim.x.len()];
            t.body.planes(&s.body, &bn, &s.body, &p.sim.x, 0.045, 0.005, &mut pl);
            under += pl.iter().zip(&p.sim.x).filter(|(q, x)| q.r > 0.0 && (**x - q.p).dot(q.n) < 0.0).count();
            let n = p.shell.normals(&p.sim.x);
            let skin: Vec<Vec3> = t.body.points.iter().map(|i| s.body[*i as usize]).collect();
            let mut pl = vec![Plane::default(); skin.len()];
            p.shell.planes(&p.sim.x, &n, &p.sim.x, &skin, 0.03, 0.001, &mut pl);
            // skin outside the cloth: farther out than the cloth's own face, and right at it
            out += pl.iter().zip(&skin).filter(|(q, x)| q.r > 0.0 && (**x - q.p).dot(q.n) > 0.0015 && (**x - q.p).length() < 0.02).count();
        }
        (under, out)
    }
}

// ---------------------------------------------------------------- drawing (cloth.wgsl, after human.wgsl)
#[derive(Default)]
struct DrawScratch {
    v: Vec<ClothVertex>,
    ix: Vec<u32>,
    now: Vec<[f32; 3]>,
    sum: Vec<([f32; 6], f32)>,
    squeeze: Vec<[f32; 6]>,
    normals: Vec<Vec3>,
}

pub struct Draw {
    pipe: wgpu::RenderPipeline,
    sun: wgpu::RenderPipeline,
    vb: std::cell::RefCell<Option<(wgpu::Buffer, wgpu::Buffer, u64, u64)>>,
    n: std::cell::Cell<u32>,
    seen: std::cell::Cell<u32>,
    pub cuts: cuts::Draw,
    old: std::cell::RefCell<(Vec<[f32; 3]>, Option<wgpu::Buffer>)>, // where the points were the last time, and the same on the GPU (trail.rs)
    scratch: std::cell::RefCell<DrawScratch>,
}
impl Draw {
    pub fn new(dv: &wgpu::Device, q: &wgpu::Queue, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool) -> Draw {
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cloth"), source: wgpu::ShaderSource::Wgsl(format!("{}\n{}\n{}", crate::daylight::human(reverse_z), include_str!("cloth.wgsl"), include_str!("cuts.wgsl")).into()) });
        let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("cloth"), bind_group_layouts: &[Some(g0)], immediate_size: 0 });
        let vb = vertex_layout();
        let pipe = |vs: &str, fs: Option<&str>, shadow: bool| {
            let t = Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL });
            let targets = [t.clone(), t.clone(), t];
            let cmp = if reverse_z && !shadow { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual };
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(vb.clone())] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { 4 }, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module: &m, entry_point: Some(f), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
                multiview_mask: None,
                cache: None,
            })
        };
        let cuts = cuts::Draw::new(dv, q, &m, g0, hdr, reverse_z);
        Draw { cuts, pipe: pipe("vs_cloth", Some("fs_cloth"), false), sun: pipe("vs_cloth_sun", None, true), vb: Default::default(), n: Default::default(), seen: std::cell::Cell::new(u32::MAX), old: Default::default(), scratch: Default::default() }
    }
    pub fn clone_shared(&self) -> Draw {
        Draw {
            pipe: self.pipe.clone(),
            sun: self.sun.clone(),
            cuts: self.cuts.clone_shared(),
            vb: Default::default(),
            n: Default::default(),
            seen: std::cell::Cell::new(u32::MAX),
            old: Default::default(),
            scratch: Default::default(),
        }
    }
    // the cloth as it is now, onto the GPU
    pub fn ready(&self, dv: &wgpu::Device, q: &wgpu::Queue, w: &Wardrobe) {
        let mut s = self.scratch.borrow_mut();
        let DrawScratch { v, ix, now, sum, squeeze, normals } = &mut *s;
        v.clear();
        ix.clear();
        self.cuts.ready(dv, q, w);
        for (k, p) in w.pieces.iter().enumerate().filter(|(_, p)| !w.rack.shows(p.g.cut)) {
            let from = v.len() as u32;
            p.points_with(v, w.inspect, sum, squeeze, normals);
            if let Some(c) = p.collar.as_ref().filter(|_| !w.inspect) {
                let over = w.pieces.iter().enumerate().filter(|(i, o)| *i != k && o.g.layer > p.g.layer).find_map(|(_, o)| o.line);
                c.show(&p.g, &p.sim.x[p.tube..], over, v, ix);
            }
            if p.g.sleeveless() {
                // (what lies in an armhole altogether is no cloth; cloth.wgsl cuts the rest along the edge)
                ix.extend(p.sim.tri.iter().filter(|t| t.iter().any(|i| p.grain[*i as usize][2] < -10.0)).flatten().map(|i| i + from));
            } else {
                ix.extend(p.sim.tri.iter().flatten().map(|i| i + from));
            }
        }
        if let Some(h) = w.hat.as_ref().filter(|_| !w.hat_now.is_empty()) {
            let from = v.len() as u32;
            v.extend_from_slice(&w.hat_now);
            ix.extend(h.idx.iter().map(|i| i + from));
        }
        if let Some(item) = w.held.filter(|_| !w.held_now.is_empty()) {
            let from = v.len() as u32;
            v.extend_from_slice(&w.held_now);
            ix.extend(crate::held::mesh(item).idx.iter().map(|i| i + from));
        }
        if !w.sewn.now.is_empty() {
            let from = v.len() as u32;
            v.extend_from_slice(&w.sewn.now);
            ix.extend(w.sewn.mesh.idx.iter().map(|i| i + from));
        }
        self.hand_with(dv, q, v, ix, w.changed, now);
    }
    pub fn hand(&self, dv: &wgpu::Device, q: &wgpu::Queue, v: &[ClothVertex], ix: &[u32], changed: u32) {
        let mut s = self.scratch.borrow_mut();
        self.hand_with(dv, q, v, ix, changed, &mut s.now);
    }
    fn hand_with(&self, dv: &wgpu::Device, q: &wgpu::Queue, v: &[ClothVertex], ix: &[u32], changed: u32, now: &mut Vec<[f32; 3]>) {
        self.n.set(ix.len() as u32);
        if ix.is_empty() {
            return;
        }
        let mut b = self.vb.borrow_mut();
        let (vs, is) = (v.len() as u64 * VERTEX_BYTES, ix.len() as u64 * 4);
        if b.as_ref().is_none_or(|b| b.2 < vs || b.3 < is) {
            let buf = |size: u64, u: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cloth"), size, usage: u | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            *b = Some((buf(vs * 2, wgpu::BufferUsages::VERTEX), buf(is * 2, wgpu::BufferUsages::INDEX), vs * 2, is * 2));
            self.seen.set(u32::MAX);
        }
        let b = b.as_ref().unwrap();
        q.write_buffer(&b.0, 0, bytemuck::cast_slice(v));
        // put on afresh or put somewhere else: no place before this one
        now.clear();
        now.reserve(v.len());
        for p in v {
            now.push([p[0], p[1], p[2]]);
        }
        let mut old = self.old.borrow_mut();
        let new = self.seen.replace(changed) != changed; // other clothes, or somebody else's in this place
        let same = !new && old.0.len() == now.len() && !now.is_empty() && Vec3::from(old.0[0]).distance_squared(now[0].into()) < 2.25;
        let size = now.len() as u64 * 12;
        if old.1.as_ref().is_none_or(|b| b.size() < size) {
            old.1 = Some(dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cloth before"), size: size * 2, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        q.write_buffer(old.1.as_ref().unwrap(), 0, bytemuck::cast_slice(if same { &old.0 } else { &now }));
        std::mem::swap(&mut old.0, now);
        if new {
            q.write_buffer(&b.1, 0, bytemuck::cast_slice(ix));
        }
    }
    pub fn show_trail(&self, p: &mut wgpu::RenderPass) {
        let (b, old) = (self.vb.borrow(), self.old.borrow());
        let (Some(b), Some(o), n @ 1..) = (b.as_ref(), old.1.as_ref(), self.n.get()) else { return };
        p.set_vertex_buffer(0, b.0.slice(..));
        p.set_vertex_buffer(1, o.slice(..));
        p.set_index_buffer(b.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
    pub fn show(&self, p: &mut wgpu::RenderPass, shadow: bool) {
        self.cuts.show(p, shadow);
        let b = self.vb.borrow();
        let (Some(b), n @ 1..) = (b.as_ref(), self.n.get()) else { return };
        p.set_pipeline(if shadow { &self.sun } else { &self.pipe });
        p.set_vertex_buffer(0, b.0.slice(..));
        p.set_index_buffer(b.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
}

// ---------------------------------------------------------------- numbers instead of pictures (`creator cloth`)
pub fn check(s: &mut Scene) {
    let mut worst = 0;
    for (top, bottom) in [("t-shirt", "skirt"), ("shirt", "trousers"), ("dress", "leggings"), ("shirt", "long skirt"), ("blouse", "pencil skirt"), ("long coat", "trousers")] {
        s.cloth.read("top", top);
        s.cloth.read("bottom", bottom);
        for (name, kind, seconds) in [("stands", 0, 2.0f32), ("walks", 1, 3.0), ("runs", 2, 3.0), ("sprints", 6, 2.0), ("twists", 4, 2.0)] {
            (s.kind, s.from, s.blend) = (kind, kind, 1.0);
            s.cloth.ms = 0.0;
            let n = (seconds * 60.0) as usize;
            let (mut through, mut most, mut stretch, mut jolt) = (0, 0, 0.0f32, 0.0f32);
            let (mut hard, mut all) = (0usize, 0usize);
            let mut last: [Vec<Vec3>; 2] = Default::default();
            for k in 0..n {
                s.step(1.0 / 60.0);
                // how much the way of a point of what hangs changes from one picture to the next
                let hung: Vec<Vec3> = s.cloth.pieces.iter().filter(|p| p.hang.is_some()).flat_map(|p| p.sim.x.iter().map(|x| *x - s.pose.t[0])).collect();
                if last[1].len() == hung.len() && k > 30 {
                    let turns = (0..hung.len()).map(|i| (hung[i] - last[0][i] * 2.0 + last[1][i]).length());
                    (hard, all) = (hard + turns.clone().filter(|t| *t > 0.02).count(), all + hung.len());
                    jolt = turns.fold(jolt, f32::max);
                }
                let [a, _] = std::mem::take(&mut last);
                last = [hung, a];
                if k > 30 && k % 7 == 0 {
                    let t = s.cloth.hung_through(s);
                    through += t;
                    most = most.max(t);
                }
                if std::env::var("SAY").is_ok() && k % 30 == 29 {
                    s.cloth.pieces.iter().filter_map(|p| p.hang.as_ref()).for_each(|h| println!("    {k}: {:.0} % {}", h.stretch() * 100.0, h.worst()));
                }
                stretch = s.cloth.pieces.iter().filter_map(|p| p.hang.as_ref()).map(|h| h.stretch()).fold(stretch, f32::max);
            }
            worst = worst.max(most);
            println!("{top} and {bottom}, {name}: {} points, {:.2} ms a picture ({:.2} for what hangs), through each other {:.1} points (worst {most}), stretched {:.0} %, worst jolt {:.0} mm, over 20 mm {:.2} %", s.cloth.points(), s.cloth.ms, s.cloth.hung,
                through as f32 / ((n - 31) / 7) as f32, stretch * 100.0, jolt * 1000.0, hard as f32 / all.max(1) as f32 * 100.0);
        }
    }
    println!("worst: {worst} points through each other");
    // the skirts of far-away figures: as wide as the same ones near by?
    (s.kind, s.from) = (0, 0);
    for bottom in ["skirt", "long skirt", "pencil skirt"] {
        s.cloth.read("top", "t-shirt");
        s.cloth.read("bottom", bottom);
        (0..60).for_each(|_| s.step(1.0 / 60.0));
        let wide = |p: &[Vec3]| [0, 2].map(|k| p.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - p.iter().map(|p| p[k]).fold(f32::MAX, f32::min));
        let near: Vec<Vec3> = s.cloth.pieces.iter().filter(|p| p.hang.is_some()).flat_map(|p| p.sim.x[p.sim.x.len() - p.around..].to_vec()).collect();
        let far: Vec<Vec3> = { let v = s.cloth.impostor_skirts(&s.d, &s.rest).0; v[v.len() - SKIRT_ROUND..].iter().map(|p| p.pos).collect() };
        println!("{bottom}: the hem is {:.2?} m wide and deep near by, {:.2?} m far away", wide(&near), wide(&far));
        // a slider of the body is dragged
        let clock = std::time::Instant::now();
        for k in 0..10 {
            s.c.base.m[1] += if k < 5 { 0.01 } else { -0.01 };
            s.reshape();
            s.step(1.0 / 60.0);
        }
        println!("{bottom}: {:.0} ms for a picture while the body changes", clock.elapsed().as_secs_f32() * 100.0);
    }
}

#[cfg(test)]
mod skirt_tests {
    use super::*;

    // made-up body: a round trunk of hips and two straight legs
    fn body() -> Vec<Vec3> {
        let mut p = vec![];
        for i in 0..=200 {
            let y = 0.08 + i as f32 * 0.006;
            for k in 0..40 {
                let (s, c) = (k as f32 / 40.0 * std::f32::consts::TAU).sin_cos();
                if y >= 0.80 {
                    p.push(Vec3::new(0.16 * s, y, 0.12 * c));
                } else {
                    p.push(Vec3::new(0.09 + 0.07 * s, y, 0.07 * c));
                    p.push(Vec3::new(-0.09 + 0.07 * s, y, 0.07 * c));
                }
            }
        }
        p
    }

    // in mid-stride, legs swung 25 degrees from the hips, neither leg comes out through the front or the back of the tube
    #[test]
    fn skirt_tube_holds_the_legs_in_a_stride() {
        let body = body();
        for (end, flare) in [(0.22, 0.45), (0.52, 0.4), (0.30, 0.0)] {
            let (mut v, mut idx, mut inner) = (vec![], vec![], vec![]);
            let cut = SkirtCut { span: (1.02, end), crotch: 0.80, flare, ease: 0.022, col: Vec3::ONE, cloth: 0, hips: 1, legs: [(2, 0.09), (3, -0.09)] };
            skirt_tube(&body, &cut, &mut inner, &mut v, &mut idx);
            for stride in [0.44f32, -0.44] {
                let swung = |p: Vec3, a: f32| Vec3::new(p.x, 0.90 + (p.y - 0.90) * a.cos() - p.z * a.sin(), (p.y - 0.90) * a.sin() + p.z * a.cos());
                let t: Vec<Vec3> = v.iter().map(|q| {
                    let w = |k: usize| q.bw[k] as f32 / 255.0;
                    q.pos * w(0) + swung(q.pos, -stride) * w(1) + swung(q.pos, stride) * w(2)
                }).collect();
                for p in body.iter().filter(|p| p.y < 0.80 && p.y > end + 0.14) {
                    let q = swung(*p, if p.x > 0.0 { -stride } else { stride });
                    // how far to the front and to the back the tube reaches at that place
                    let mut hit = [false; 2];
                    for f in idx.chunks(3) {
                        let [a, b, c] = [0, 1, 2].map(|k| t[f[k] as usize]);
                        let side = |a: Vec3, b: Vec3| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
                        let (u, w, x) = (side(b, c), side(c, a), side(a, b));
                        if (u >= 0.0 && w >= 0.0 && x >= 0.0) || (u <= 0.0 && w <= 0.0 && x <= 0.0) {
                            let z = (a.z * u + b.z * w + c.z * x) / (u + w + x);
                            if z.is_finite() {
                                hit[(z > q.z) as usize] = true;
                            }
                        }
                    }
                    assert!(hit[0] && hit[1], "end {end}, stride {stride}: the leg comes through at {q}");
                }
            }
        }
    }
    #[test]
    fn skirt_tube_from_waist_to_hem() {
        let body = body();
        let (mut v, mut idx, mut inner) = (vec![], vec![], vec![]);
        for (end, flare, ease) in [(0.70, 0.0, 0.015), (0.30, 0.5, 0.025)] {
            let cut = SkirtCut { span: (1.02, end), crotch: 0.80, flare, ease, col: Vec3::ONE, cloth: 0, hips: 1, legs: [(2, 0.09), (3, -0.09)] };
            let (p0, i0) = (v.len(), idx.len());
            skirt_tube(&body, &cut, &mut inner, &mut v, &mut idx);
            let (top, step, rings) = inner.last().unwrap();
            let (rows, m) = (rings.len() - 1, SKIRT_ROUND);
            assert_eq!(v.len() - p0, (rows + 1) * m);
            assert_eq!(idx.len() - i0, rows * m * 6);
            let ys: Vec<f32> = v[p0..].iter().map(|q| q.pos.y).collect();
            assert!((ys.iter().cloned().fold(0.0, f32::max) - 1.02).abs() < 1e-4);
            assert!((ys.iter().cloned().fold(9.0, f32::min) - end).abs() < 1e-4);
            for q in &v[p0..] {
                assert!(q.pos.is_finite() && q.nrm.is_finite());
                assert!(q.nrm.dot(Vec3::new(q.pos.x, 0.0, q.pos.z)) > 0.0, "normals point outwards");
                assert_eq!(q.bw.iter().map(|w| *w as u32).sum::<u32>(), 255);
            }
            // closed all round: only the waist and the hem are open edges
            let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
            for t in idx[i0..].chunks(3) {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    *edges.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
            assert_eq!(edges.values().filter(|n| **n == 1).count(), 2 * m);
            assert!(edges.values().all(|n| *n <= 2));
            // hips and legs are inside between waist and hem, and the hem is no narrower than the waist
            for p in body.iter().filter(|p| p.y <= 1.02 && p.y >= end) {
                let f = (top - p.y) / step;
                let i = (f as usize).min(rows - 1);
                let ring = |a: usize| {
                    let r = rings[i][a % m] + (rings[i + 1][a % m] - rings[i][a % m]) * (f - i as f32);
                    let (s, c) = ((a as f32 + 0.5) / m as f32 * std::f32::consts::TAU).sin_cos();
                    glam::Vec2::new(r * s, r * c)
                };
                let q = glam::Vec2::new(p.x, p.z); // (the middle of these rings is at 0, 0)
                assert!((0..m).all(|a| (ring(a + 1) - ring(a)).perp_dot(q - ring(a)) < 0.0), "outside at {p}");
            }
            assert!((0..m).all(|a| rings[rows][a] >= rings[0][a]));
        }
        // the second tube is outside the first where both are
        let f = (inner[1].0 - 0.80) / inner[1].1;
        assert!(inner[1].2[f as usize + 1][0] > inner[0].2[0][0]);
        // paint: the trunk down from the waist, legs only down to the hem
        assert!(under_skirt(1, 0.60, (1.02, 0.70)) && under_skirt(4, 0.75, (1.02, 0.70)));
        assert!(!under_skirt(4, 0.69, (1.02, 0.70)) && !under_skirt(5, 1.10, (1.02, 0.70)));
    }
}

#[cfg(test)]
mod hang_tests {
    use super::*;
    use crate::creator::settle::Settle;
    use crate::keys_test::Try;

    // On every build the opening of a top lies on the shoulders beside the neck and the cloth round it on the skin
    #[test]
    fn necklines_lie_on_the_shoulders() {
        needs!(Assets);
        let mut t = Try::new();
        t.begin("necklines");
        for (sex, weight) in [(0.0, 0.2), (0.0, 0.5), (0.0, 1.2), (1.0, 0.2), (1.0, 0.5), (1.0, 1.2)] {
            t.sc.c.base.m[0] = sex;
            t.sc.c.base.m[3] = weight;
            t.sc.reshape();
            for top in ["crop top", "vest", "t-shirt", "shirt", "blouse", "sweater", "jacket", "dress", "long coat"] {
                t.sc.cloth.read("top", top);
                t.sc.cloth.read("bottom", "trousers");
                (0..20).for_each(|_| t.go(glam::Vec2::ZERO, None, 1, 1.0 / 60.0));
                let s = &t.sc;
                let p = s.cloth.pieces.iter().find(|p| p.g.kind() == 0).unwrap();
                let (line, who) = (p.line.unwrap().0, format!("{top}, sex {sex}, weight {weight}"));
                let shoulder = s.rest.j[s.d.bone("upperarm01.L")].x.abs();
                assert!(line.half > 0.055 && line.half < 0.75 * shoulder, "{who}: opens {:.3} beside the middle, the shoulder is at {shoulder:.3}", line.half);
                assert!(line.front < line.back && line.back < line.side, "{who}: {:.3} {:.3} {:.3}", line.front, line.back, line.side);
                let off = p.sim.x[p.tube..].iter().zip(&p.skin).take(TUBE).map(|(x, l)| x.distance(l.iter().map(|(v, w)| s.body[*v as usize] * *w).sum()));
                let off = off.fold(0.0, f32::max);
                assert!(off < 0.035, "{who}: the edge stands {:.0} mm off the skin", off * 1000.0);
                assert_eq!(p.collar.is_some(), matches!(top, "shirt" | "blouse" | "jacket" | "long coat"), "{who}");
            }
        }
    }
    // The flesh under a top is seen to move in it
    #[test]
    fn a_top_goes_with_the_flesh() {
        needs!(Assets);
        let mut t = Try::new();
        t.begin("flesh in a shirt");
        t.sc.c.base.m[3] = 1.1;
        t.sc.reshape();
        t.sc.cloth.read("top", "t-shirt");
        t.sc.cloth.read("bottom", "trousers");
        let (mut cloth, mut flesh) = (0.0f32, 0.0f32);
        for k in 0..150 {
            t.go(glam::Vec2::Y, None, 2, 1.0 / 60.0);
            let s = &t.sc;
            let p = s.cloth.pieces.iter().find(|p| p.g.kind() == 0).unwrap();
            let tailor = s.cloth.tailor.as_ref().unwrap();
            let (bn, mut moved, mut with, mut without) = (tailor.body.normals(&s.body), vec![], vec![], vec![]);
            s.soft.as_ref().unwrap().moved(s.d.nb, &mut moved);
            p.place_into(tailor, &s.rest, &s.pose, &s.body, &bn, &moved, &mut with);
            p.place_into(tailor, &s.rest, &s.pose, &s.body, &bn, &[], &mut without);
            if k > 60 {
                cloth = with.iter().zip(&without).map(|(a, b)| a.distance(*b)).fold(cloth, f32::max);
                flesh = p.skin.iter().flatten().map(|(v, _)| moved[*v as usize].length()).fold(flesh, f32::max);
            }
        }
        assert!(flesh > 0.012, "the flesh moves {:.0} mm", flesh * 1000.0);
        assert!(cloth > 0.7 * flesh, "the flesh moves {:.0} mm, the shirt {:.0}", flesh * 1000.0, cloth * 1000.0);
    }

    // Whatever they do, what hangs round their legs hangs round their legs: both legs stay in it, it does not come apart, it is not
    // left behind. Standing, walking, running and stopping, sitting down, lying down
    #[test]
    fn what_hangs_keeps_its_place() {
        needs!(Assets);
        let mut t = Try::new();
        t.begin("what hangs");
        for (top, bottom) in [("t-shirt", "skirt"), ("shirt", "long skirt"), ("dress", "leggings"), ("long coat", "trousers")] {
            t.sc.cloth.read("top", top);
            t.sc.cloth.read("bottom", bottom);
            for what in ["stands", "walks", "runs", "stops", "sits", "lies"] {
                let far = crate::world::to_abs2(t.sc.place) - glam::DVec2::Y * 0.5;
                let (mut out, mut apart, mut seen) = (0, 0, 0);
                for k in 0..180 {
                    let s = &mut t.sc;
                    let dt = 1.0 / 60.0;
                    if matches!(what, "sits" | "lies") {
                        let lie = what == "lies";
                        let on = Settle { at: if lie { far - glam::DVec2::Y * 0.3 } else { far }, high: 0.46, way: if lie { 1.57 } else { 0.0 }, lie, edge: (far, 0.0), k: 0.0 };
                        s.settle = Some(Settle { k: (k as f32 * dt / on.takes()).min(1.0), ..on });
                        s.pose_for_impostor(dt);
                        // (lying takes three seconds: some more to come to rest)
                        if k == 179 && lie {
                            (0..60).for_each(|_| { s.settle = Some(Settle { k: 1.0, ..on }); s.pose_for_impostor(dt) });
                        }
                    } else {
                        s.settle = None;
                        let go = glam::Vec2::Y * (matches!(what, "walks" | "runs") as u32 as f32);
                        t.go(go, None, if what == "runs" { 2 } else { 1 }, dt);
                    }
                    let s = &t.sc;
                    s.cloth.pieces.iter().filter_map(|p| p.hang.as_ref()).for_each(|h| assert!(h.x.len() > 100));
                    let hips = s.pose.t[s.d.bone("root")];
                    for p in s.cloth.pieces.iter().filter(|p| p.hang.is_some()) {
                        assert!(p.sim.x.iter().all(|x| x.is_finite() && x.distance(hips) < 1.4), "{top} and {bottom}, {what}: left behind");
                    }
                    if k > 30 && k % 6 == 0 {
                        seen += 1;
                        out += s.cloth.hung_through(s);
                        apart += s.cloth.pieces.iter().any(|p| p.hang.as_ref().is_some_and(|h| h.stretch() > 0.8)) as usize;
                    }
                }
                let s = &t.sc;
                let (hips, foot) = (s.pose.t[s.d.bone("root")], (s.pose.t[s.d.bone("foot.L")] + s.pose.t[s.d.bone("foot.R")]) * 0.5);
                let p = s.cloth.pieces.iter().find(|p| p.hang.is_some()).unwrap();
                let hem = &p.sim.x[p.sim.x.len() - p.around..];
                // (in front: of somebody who sits, the back of it lies on the chair)
                let front = hem.len() / 8;
                let mid = hem[..front].iter().chain(&hem[hem.len() - front..]).sum::<Vec3>() / (2 * front) as f32;
                let along = (mid - hips).dot((foot - hips).normalize());
                let top_ = p.sim.x.iter().map(|x| x.y - hips.y).fold(f32::MIN, f32::max);
                println!("{top} and {bottom}, {what}: {:.1} points of the legs outside, apart in {apart} of {seen}, hem {along:.2} m down the legs, highest {top_:.2}", out as f32 / seen as f32);
                // (of some thousands; of somebody who lies, their underside sinks into the bed)
                assert!(out < seen * if what == "lies" { 80 } else { 40 }, "{top} and {bottom}, {what}: the legs come through");
                // (a knee that shoots forward pulls a thread long for a moment)
                assert!(apart * 2 < seen && (apart == 0 || !matches!(what, "stands" | "stops")), "it comes apart");
                // (what they lie on is pinched between them and the bed)
                let most = match what { "sits" => 0.6, "lies" => 1.2, _ => f32::MAX };
                assert!(s.cloth.pieces.iter().filter_map(|p| p.hang.as_ref()).all(|h| h.stretch() < most), "{top} and {bottom}, {what}: apart at rest");
                assert!(along > if what == "runs" { 0.12 } else { 0.25 }, "{top} and {bottom}, {what}: it rides up, hem {along}");
                assert!(what != "sits" || top_ < 0.32, "it stands up from the lap: {top_}");
            }
            t.sc.settle = None;
        }
    }
    // A slider of the body moves: the folds stay where they were, and somebody of another size gets the same as if made for them
    #[test]
    fn another_size_keeps_its_folds() {
        let ring = |wide: f32| -> Vec<Vec3> {
            (0..12).flat_map(|r| (0..24).map(move |a| {
                let (s, c) = (a as f32 / 24.0 * std::f32::consts::TAU).sin_cos();
                let w = wide + 0.012 * r as f32;
                Vec3::new(s * w, 1.0 - r as f32 * 0.05, c * w)
            })).collect()
        };
        let mut h = hang::Sheet::new(&ring(0.18), 24, true);
        h.cut(&ring(0.19));
        assert!(h.stretch() < 0.10, "cut anew it is hardly stretched: {}", h.stretch());
    }
}
