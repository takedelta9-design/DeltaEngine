// Tools to make vehicles out of numbers (carform.rs). A body is told as a function that is below 0 inside it (`f`), built up from the curves a coachbuilder
// draws; `skin` puts a net over its surface, `cut` parts that along the outline of a window, a door or a wheel arch, `thin` takes out what the eye does
// not miss. What is round or straight is made directly (`turned`, `bx`, `pipe`).
//   metres, y up, standing on y = 0, the front to +z, so that the driver's left is +x
use glam::{Quat, Vec2, Vec3};
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    pub at: [f32; 3],
    pub n: [i16; 4],   // and which part of the vehicle it moves with
    pub col: [u8; 4],  // colour as a square root; what it is of
    pub uv: [u16; 2],
    pub more: [u8; 4], // how much of the sky it sees
}
// what a surface is of. cars.wgsl has the same numbers
pub const PAINT: u8 = 0; // in its own colour
pub const BODY: u8 = 1;  // in the colour of the vehicle, under lacquer
pub const SECOND: u8 = 2; // the same, darker or black: wings and bonnet of old ones
pub const CHROME: u8 = 3;
pub const STEEL: u8 = 4;
pub const RUBBER: u8 = 5;
pub const PLASTIC: u8 = 6;
pub const HIDE: u8 = 7; // leather and cloth of the seats
pub const WOOD: u8 = 8;
pub const CANVAS: u8 = 9;
pub const DARK: u8 = 10; // where hardly any light gets to
pub const HEAD: u8 = 11;
pub const TAIL: u8 = 12;
pub const TURN: u8 = 13; // uv.x: right 1, left 0
pub const BACK: u8 = 14;
pub const PLATE: u8 = 15;
pub const MESH: u8 = 16; // the grille: bars or a net, by uv
pub const GLASS: u8 = 17; // these are drawn after everything else
pub const LENS: u8 = 18;  // clear, over a lamp
pub const BLUE: u8 = 19;
pub const SIGN: u8 = 20;  // taxi
pub const BRASS: u8 = 21;
pub const IRON: u8 = 22;
pub const DIAL: u8 = 23;
pub fn clear(m: u8) -> bool {
    matches!(m, GLASS | LENS)
}
// parts that move by themselves
pub const STILL: u8 = 0;
pub const WHEELS: u8 = 1; // front right, front left, back right, back left
pub const DOORS: u8 = 5;  // in the same order
pub const HELM: u8 = 9;   // the steering wheel
pub const FORE: u8 = 10;  // what turns with the front wheels but does not roll
pub const TEAM: u8 = 11;  // horses, shafts and reins: they turn before the vehicle does
pub const LIMB: u8 = 12;  // legs of horses, right and left in front, then behind; each the upper half, then the lower one

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct M(pub [f32; 3], pub u8);
#[derive(Clone, Copy)]
pub struct Tri {
    pub p: [Vec3; 3],
    pub n: [Vec3; 3],
    pub m: M,
    pub part: u8,
    pub uv: [Vec2; 3],
}
#[derive(Default, Clone)]
pub struct Soup(pub Vec<Tri>);
pub fn turned_about(q: Quat, by: Vec3) -> impl Fn(Vec3) -> Vec3 {
    move |p| q * p + by
}
impl Soup {
    pub fn tri(&mut self, p: [Vec3; 3], m: M) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.length_squared() > 1e-16 {
            self.0.push(Tri { p, n: [n.normalize(); 3], m, part: STILL, uv: [Vec2::ZERO; 3] });
        }
    }
    // a, b, c, d to the left round the way it looks
    pub fn quad(&mut self, p: [Vec3; 4], m: M) {
        let uv = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO];
        for k in [[0, 1, 2], [0, 2, 3]] {
            let q = k.map(|i| p[i]);
            let n = (q[1] - q[0]).cross(q[2] - q[0]);
            if n.length_squared() > 1e-16 {
                self.0.push(Tri { p: q, n: [n.normalize(); 3], m, part: STILL, uv: k.map(|i| uv[i]) });
            }
        }
    }
    // the same with the way it looks at each corner
    pub fn sheet(&mut self, p: [Vec3; 4], n: [Vec3; 4], m: M) {
        let uv = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO];
        for k in [[0, 1, 2], [0, 2, 3]] {
            let q = k.map(|i| p[i]);
            if (q[1] - q[0]).cross(q[2] - q[0]).length_squared() > 1e-16 {
                self.0.push(Tri { p: q, n: k.map(|i| n[i]), m, part: STILL, uv: k.map(|i| uv[i]) });
            }
        }
    }
    pub fn bx(&mut self, lo: [f32; 3], hi: [f32; 3], m: M) {
        self.slab(lo.into(), hi.into(), 0.0, m);
    }
    // a box whose edges are taken off by `e`
    pub fn slab(&mut self, lo: Vec3, hi: Vec3, e: f32, m: M) {
        let (mid, half) = ((lo + hi) * 0.5, (hi - lo).abs() * 0.5);
        let e = e.min(half.min_element() * 0.98);
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            for s in [1.0f32, -1.0] {
                let at = |u: f32, v: f32, ou: f32, ov: f32, w: f32| { let mut p = Vec3::ZERO; p[a] = s * (half[a] - w); p[b] = u * (half[b] - ou); p[c] = v * (half[c] - ov); mid + p };
                let turn = |q: [Vec3; 4]| if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] };
                self.quad(turn([at(-1.0, -1.0, e, e, 0.0), at(1.0, -1.0, e, e, 0.0), at(1.0, 1.0, e, e, 0.0), at(-1.0, 1.0, e, e, 0.0)]), m);
                if e > 0.0 {
                    // the edge to the next face, and (once for each) the corners
                    for t in [1.0f32, -1.0] {
                        let q = [at(-1.0, t, e, e, 0.0), at(1.0, t, e, e, 0.0), at(1.0, t, e, 0.0, e), at(-1.0, t, e, 0.0, e)];
                        self.quad(turn(if t > 0.0 { [q[0], q[1], q[2], q[3]] } else { [q[3], q[2], q[1], q[0]] }), m);
                    }
                }
            }
        }
        if e > 0.0 {
            for k in 0..8 {
                let s = Vec3::new(if k & 1 > 0 { 1.0 } else { -1.0 }, if k & 2 > 0 { 1.0 } else { -1.0 }, if k & 4 > 0 { 1.0 } else { -1.0 });
                let q = [0, 1, 2].map(|a| { let mut p = half - e; p[a] = half[a]; mid + p * s });
                self.tri(if s.x * s.y * s.z > 0.0 { q } else { [q[0], q[2], q[1]] }, m);
            }
        }
    }
    // round, from a to b; each step: how far along, how thick. An edge between two steps is soft where they hardly bend
    pub fn turned(&mut self, a: Vec3, b: Vec3, steps: &[(f32, f32)], n: usize, m: M) {
        let long = (b - a).length();
        let up = (b - a) / long;
        let x = up.any_orthonormal_vector();
        let z = up.cross(x);
        let dir = |i: usize| { let t = i as f32 / n as f32 * std::f32::consts::TAU; x * t.cos() + z * t.sin() };
        let at = |k: usize, i: usize| a + up * (steps[k].0 * long) + dir(i) * steps[k].1;
        // the slope of each piece, seen from the side
        let slope: Vec<Vec2> = steps.windows(2).map(|w| { let d = Vec2::new((w[1].0 - w[0].0) * long, w[1].1 - w[0].1); Vec2::new(-d.y, d.x).normalize_or(Vec2::X) }).collect();
        let soft = |k: usize, j: usize| slope.get(j).filter(|o| o.dot(slope[k]) > 0.72).map_or(slope[k], |o| (*o + slope[k]).normalize());
        for k in 0..slope.len() {
            let (s0, s1) = (if k > 0 { soft(k, k - 1) } else { slope[k] }, soft(k, k + 1));
            for i in 0..n {
                let n = |s: Vec2, i: usize| (up * s.x + dir(i) * s.y).normalize_or(up);
                self.sheet([at(k, i), at(k, i + 1), at(k + 1, i + 1), at(k + 1, i)], [n(s0, i), n(s0, i + 1), n(s1, i + 1), n(s1, i)], m);
            }
        }
    }
    pub fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, n: usize, m: M) {
        self.turned(a, b, &[(0.0, 0.0), (0.0, ra), (1.0, rb), (1.0, 0.0)], n, m);
    }
    // a round rod along a line, bent smoothly at its corners
    pub fn pipe(&mut self, l: &[Vec3], r: f32, n: usize, m: M) {
        self.drawn(l, &ring(r, r, n), false, m);
    }
    // an outline (right, up) drawn along a line; closed: the end meets the beginning
    pub fn drawn(&mut self, l: &[Vec3], out: &[Vec2], closed: bool, m: M) {
        let k = l.len();
        let way = |i: usize| { let (a, b) = if closed { (l[(i + k - 1) % k], l[(i + 1) % k]) } else { (l[i.saturating_sub(1)], l[(i + 1).min(k - 1)]) }; (b - a).normalize_or(Vec3::Z) };
        let mut up = Vec3::Y;
        let mut rows: Vec<(Vec3, Vec3, Vec3)> = vec![];
        for i in 0..k {
            let d = way(i);
            if i == 0 && d.y.abs() > 0.9 {
                up = Vec3::Z;
            }
            let x = d.cross(up).normalize_or(Vec3::X);
            up = x.cross(d).normalize_or(up);
            rows.push((l[i], x, up));
        }
        let n = out.len();
        let side: Vec<Vec2> = (0..n).map(|i| { let d = out[(i + 1) % n] - out[(i + n - 1) % n]; Vec2::new(d.y, -d.x).normalize_or(Vec2::X) }).collect();
        for i in 1..=if closed { k } else { k - 1 } {
            let (a, b) = (&rows[i - 1], &rows[i % k]);
            for j in 0..n {
                let e = (j + 1) % n;
                let p = |r: &(Vec3, Vec3, Vec3), j: usize| r.0 + r.1 * out[j].x + r.2 * out[j].y;
                let q = |r: &(Vec3, Vec3, Vec3), j: usize| r.1 * side[j].x + r.2 * side[j].y;
                self.sheet([p(a, e), p(a, j), p(b, j), p(b, e)], [q(a, e), q(a, j), q(b, j), q(b, e)], m);
            }
        }
        if !closed {
            for (r, back) in [(&rows[0], true), (&rows[k - 1], false)] {
                for j in 1..n - 1 {
                    let p = |j: usize| r.0 + r.1 * out[j].x + r.2 * out[j].y;
                    self.tri(if back { [p(0), p(j), p(j + 1)] } else { [p(0), p(j + 1), p(j)] }, m);
                }
            }
        }
    }
    pub fn add(&mut self, o: &Soup, q: Quat, by: Vec3) {
        self.0.extend(o.0.iter().map(|t| Tri { p: t.p.map(|p| q * p + by), n: t.n.map(|n| q * n), ..*t }));
    }
    // the other side of the vehicle as well
    pub fn both(&mut self, o: &Soup) {
        self.0.extend(o.0.iter());
        self.mirror(o);
    }
    pub fn mirror(&mut self, o: &Soup) {
        let f = |p: Vec3| Vec3::new(-p.x, p.y, p.z);
        self.0.extend(o.0.iter().map(|t| {
            // right (odd) and left change places among the wheels and the doors
            let part = if (WHEELS..DOORS + 4).contains(&t.part) { ((t.part - 1) ^ 1) + 1 } else { t.part };
            let uv = if t.m.1 == TURN { [t.uv[0], t.uv[2], t.uv[1]].map(|u| Vec2::new(1.0 - u.x, u.y)) } else { [t.uv[0], t.uv[2], t.uv[1]] };
            Tri { p: [f(t.p[0]), f(t.p[2]), f(t.p[1])], n: [f(t.n[0]), f(t.n[2]), f(t.n[1])], m: t.m, part, uv }
        }));
    }
    pub fn part(mut self, part: u8) -> Soup {
        self.0.iter_mut().for_each(|t| t.part = part);
        self
    }
}
pub fn ring(a: f32, b: f32, n: usize) -> Vec<Vec2> {
    (0..n).map(|i| { let t = i as f32 / n as f32 * std::f32::consts::TAU; Vec2::new(t.cos() * a, t.sin() * b) }).collect()
}

// ---- curves. The line a flat lath takes between pins: it goes past them softly, never beyond them (a cubic B-spline of the corners)
#[derive(Clone)]
pub struct Line {
    lo: f32,
    step: f32,
    y: Vec<f32>,
}
impl Line {
    // corners (x, y) with x going up; a corner written twice pulls the line closer to it, three times: a sharp bend
    pub fn new(l: &[(f32, f32)]) -> Line {
        let n = l.len();
        let c = |i: i32| { let k = i.clamp(0, n as i32 - 1) as usize; Vec2::new(l[k].0, l[k].1) };
        let mut pts: Vec<Vec2> = vec![];
        for i in -1..n as i32 {
            for s in 0..24 {
                let t = s as f32 / 24.0;
                let u = 1.0 - t;
                let w = [u * u * u, 3.0 * t * t * t - 6.0 * t * t + 4.0, -3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0, t * t * t].map(|w| w / 6.0);
                pts.push(c(i - 1) * w[0] + c(i) * w[1] + c(i + 1) * w[2] + c(i + 2) * w[3]);
            }
        }
        pts.push(c(n as i32 - 1));
        const N: usize = 400;
        let (lo, hi) = (l[0].0, l[n - 1].0);
        let step = (hi - lo) / (N - 1) as f32;
        let mut k = 1;
        let y = (0..N).map(|i| {
            let x = lo + step * i as f32;
            while k + 1 < pts.len() && pts[k].x < x {
                k += 1;
            }
            let (a, b) = (pts[k - 1], pts[k]);
            a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x).max(1e-6)).clamp(0.0, 1.0)
        }).collect();
        Line { lo, step, y }
    }
    pub fn at(&self, x: f32) -> f32 {
        let t = ((x - self.lo) / self.step).clamp(0.0, (self.y.len() - 1) as f32);
        let k = (t as usize).min(self.y.len() - 2);
        let f = t - k as f32;
        let g = |i: i32| self.y[(k as i32 + i).clamp(0, self.y.len() as i32 - 1) as usize];
        let (a, b, c, d) = (g(-1), g(0), g(1), g(2));
        b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)))
    }
}
// ---- bodies that run into one another. Both are below 0 inside
pub fn smax(a: f32, b: f32, r: f32) -> f32 {
    let h = (r - (a - b).abs()).max(0.0) / r;
    a.max(b) + h * h * h * r / 6.0
}
pub fn smin(a: f32, b: f32, r: f32) -> f32 {
    -smax(-a, -b, r)
}
// two faces that meet in a quarter of a circle
pub fn rmax(a: f32, b: f32, r: f32) -> f32 {
    let u = Vec2::new((a + r).max(0.0), (b + r).max(0.0));
    a.max(b).min(-r) + u.length()
}
pub fn rmin(a: f32, b: f32, r: f32) -> f32 {
    -rmax(-a, -b, r)
}
pub fn rbox(p: Vec3, half: Vec3, r: f32) -> f32 {
    let q = p.abs() - half + r;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - r
}
// how far outside a flat outline with round corners a place is
pub fn poly(p: Vec2, l: &[Vec2], r: f32) -> f32 {
    let n = l.len();
    let (mut d, mut s) = (f32::MAX, 1.0f32);
    for i in 0..n {
        let (a, b) = (l[i], l[(i + 1) % n]);
        let (e, w) = (b - a, p - a);
        d = d.min((w - e * (w.dot(e) / e.length_squared()).clamp(0.0, 1.0)).length_squared());
        let c = [p.y >= a.y, p.y < b.y, e.x * w.y > e.y * w.x];
        if c == [true; 3] || c == [false; 3] {
            s = -s;
        }
    }
    s * d.sqrt() - r
}
// the outline drawn in by r, so that `poly(.., r)` of it has round corners and the old size
pub fn inset(l: &[Vec2], r: f32) -> Vec<Vec2> {
    let n = l.len();
    let area: f32 = (0..n).map(|i| l[i].perp_dot(l[(i + 1) % n])).sum();
    let s = area.signum();
    (0..n).map(|i| {
        let (a, b, c) = (l[(i + n - 1) % n], l[i], l[(i + 1) % n]);
        let (d, e) = ((b - a).normalize_or(Vec2::X), (c - b).normalize_or(Vec2::X));
        let (m, k) = (d.perp() * s, e.perp() * s);
        let h = (m + k) / (1.0 + m.dot(k)).max(0.25);
        b + h * r
    }).collect()
}

// ---- a net over a surface
pub type F<'a> = &'a (dyn Fn(Vec3) -> f32 + Sync);
#[derive(Default, Clone)]
pub struct Net {
    pub v: Vec<Vec3>,
    pub n: Vec<Vec3>,
    pub t: Vec<[u32; 3]>,
}
pub fn slope(f: F, p: Vec3, h: f32) -> Vec3 {
    Vec3::new(f(p + Vec3::X * h) - f(p - Vec3::X * h), f(p + Vec3::Y * h) - f(p - Vec3::Y * h), f(p + Vec3::Z * h) - f(p - Vec3::Z * h)) / (2.0 * h)
}
pub fn onto(f: F, mut p: Vec3, most: f32) -> Vec3 {
    for _ in 0..4 {
        let g = slope(f, p, 0.002);
        p -= (g * (f(p) / g.length_squared().max(0.05))).clamp_length_max(most);
    }
    p
}
pub fn skin(f: F, lo: Vec3, hi: Vec3, step: f32) -> Net {
    let n = ((hi - lo) / step).ceil();
    // (as many squares left as right of the middle)
    let (nx, ny, nz) = (n.x as usize / 2 * 2 + 1, n.y as usize + 1, n.z as usize + 1);
    let lo = Vec3::new(-(nx as f32) * 0.5 * step, lo.y, lo.z);
    let at = |i: usize, j: usize, k: usize| lo + Vec3::new(i as f32, j as f32, k as f32) * step;
    let id = |i: usize, j: usize, k: usize| (k * (ny + 1) + j) * (nx + 1) + i;
    let mut d = vec![0.0f32; (nx + 1) * (ny + 1) * (nz + 1)];
    for k in 0..=nz {
        for j in 0..=ny {
            for i in 0..=nx {
                d[id(i, j, k)] = f(at(i, j, k));
            }
        }
    }
    let mut o = Net::default();
    let mut of: HashMap<usize, u32> = HashMap::new();
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let c = [0, 1, 2, 3, 4, 5, 6, 7].map(|b| (i + (b & 1), j + (b >> 1 & 1), k + (b >> 2 & 1)));
                let v = c.map(|(i, j, k)| d[id(i, j, k)]);
                let inside = v.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                    if (v[a] < 0.0) != (v[b] < 0.0) {
                        let (p, q) = (at(c[a].0, c[a].1, c[a].2), at(c[b].0, c[b].1, c[b].2));
                        sum += p + (q - p) * (v[a] / (v[a] - v[b]));
                        n += 1.0;
                    }
                }
                of.insert(id(i, j, k), o.v.len() as u32);
                o.v.push(onto(f, sum / n, step * 0.6));
            }
        }
    }
    // each edge of the grid that goes through the surface is one patch
    for k in 1..nz {
        for j in 1..ny {
            for i in 1..nx {
                let a = d[id(i, j, k)] < 0.0;
                let sq = |o: &mut Net, c: [usize; 4], flip: bool| {
                    let [a, b, c, d] = c.map(|c| of[&c]);
                    let near = o.v[a as usize].distance_squared(o.v[c as usize]) <= o.v[b as usize].distance_squared(o.v[d as usize]);
                    for t in if near { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] } {
                        o.t.push(if flip { [t[0], t[2], t[1]] } else { t });
                    }
                };
                if (d[id(i + 1, j, k)] < 0.0) != a {
                    sq(&mut o, [id(i, j - 1, k - 1), id(i, j, k - 1), id(i, j, k), id(i, j - 1, k)], !a);
                }
                if (d[id(i, j + 1, k)] < 0.0) != a {
                    sq(&mut o, [id(i - 1, j, k - 1), id(i - 1, j, k), id(i, j, k), id(i, j, k - 1)], !a);
                }
                if (d[id(i, j, k + 1)] < 0.0) != a {
                    sq(&mut o, [id(i - 1, j - 1, k), id(i, j - 1, k), id(i, j, k), id(i - 1, j, k)], !a);
                }
            }
        }
    }
    o.n = o.v.iter().map(|p| slope(f, *p, 0.004).normalize_or(Vec3::Y)).collect();
    o
}
impl Net {
    // Parted along the line where g is 0. fine: near it no triangle is longer than that
    pub fn cut(&mut self, g: &dyn Fn(Vec3) -> f32, fine: f32) {
        for _ in 0..4 {
            let l: Vec<f32> = self.v.iter().map(|p| g(*p)).collect();
            let long = |a: u32, b: u32| {
                let e = self.v[a as usize].distance(self.v[b as usize]);
                let (x, y) = (l[a as usize], l[b as usize]);
                e > fine && (x.min(y) < e * 0.35 && x.max(y) > -e * 0.35)
            };
            let which: std::collections::HashSet<(u32, u32)> = self.t.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).filter(|e| long(e.0, e.1)).map(|e| (e.0.min(e.1), e.0.max(e.1))).collect();
            if which.is_empty() {
                break;
            }
            self.split(|a, b| which.contains(&(a.min(b), a.max(b))).then_some(0.5));
        }
        let mut l: Vec<f32> = self.v.iter().map(|p| g(*p)).collect();
        // (a corner that is nearly on the line is on it, or there would be splinters)
        let mut shortest = vec![f32::MAX; self.v.len()];
        for t in &self.t {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let e = self.v[a as usize].distance(self.v[b as usize]);
                for k in [a, b] {
                    shortest[k as usize] = shortest[k as usize].min(e);
                }
            }
        }
        l.iter_mut().zip(&shortest).for_each(|(l, s)| if l.abs() < (s * 0.06).min(0.0012) { *l = 0.0 });
        let v = self.v.clone();
        self.split(|a, b| {
            let (x, y) = (l[a as usize], l[b as usize]);
            if x * y >= 0.0 {
                return None;
            }
            let (p, q) = (v[a as usize], v[b as usize]);
            let (mut s, mut t, mut gs, mut gt) = (0.0f32, 1.0f32, x, y);
            for _ in 0..5 {
                let m = (s + (t - s) * (gs / (gs - gt))).clamp(s + (t - s) * 0.05, t - (t - s) * 0.05);
                let gm = g(p.lerp(q, m));
                if gm * gs > 0.0 { (s, gs) = (m, gm) } else { (t, gt) = (m, gm) }
            }
            Some(s + (t - s) * (gs / (gs - gt)).clamp(0.0, 1.0))
        });
    }
    // new corners on some of the edges (how far along), and the triangles that follow from them
    fn split(&mut self, on: impl Fn(u32, u32) -> Option<f32>) {
        let mut mid: HashMap<(u32, u32), Option<u32>> = HashMap::new();
        let old = std::mem::take(&mut self.t);
        for t in old {
            let m = [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].map(|(a, b)| {
                let k = (a.min(b), a.max(b));
                *mid.entry(k).or_insert_with(|| on(k.0, k.1).map(|w| {
                    let (a, b) = (k.0 as usize, k.1 as usize);
                    self.v.push(self.v[a].lerp(self.v[b], w));
                    self.n.push(self.n[a].lerp(self.n[b], w).normalize_or(self.n[a]));
                    self.v.len() as u32 - 1
                }))
            });
            // turned so that the edges with a new corner come first
            match m.iter().flatten().count() {
                0 => self.t.push(t),
                3 => { let [a, b, c] = m.map(|m| m.unwrap()); self.t.extend([[t[0], a, c], [a, t[1], b], [c, b, t[2]], [a, b, c]]); }
                1 => { let k = m.iter().position(|m| m.is_some()).unwrap(); let (a, b, c, x) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3], m[k].unwrap()); self.t.extend([[a, x, c], [x, b, c]]); }
                _ => {
                    let k = m.iter().position(|m| m.is_none()).unwrap();
                    // the edge without one: a to b; the others meet in c
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    let (x, y) = (m[(k + 1) % 3].unwrap(), m[(k + 2) % 3].unwrap());
                    self.t.push([y, x, c]);
                    let d = |p: u32, q: u32| self.v[p as usize].distance_squared(self.v[q as usize]);
                    if d(a, x) < d(b, y) { self.t.extend([[a, b, x], [a, x, y]]) } else { self.t.extend([[a, b, y], [b, x, y]]) }
                }
            }
        }
    }
    pub fn mid(&self, t: &[u32; 3]) -> Vec3 {
        (self.v[t[0] as usize] + self.v[t[1] as usize] + self.v[t[2] as usize]) / 3.0
    }
}

// ---- fewer triangles. Every one has a kind (its material and part): lines between two kinds stay where they are
#[derive(Clone)]
pub struct Shell {
    pub net: Net,
    pub kind: Vec<u16>,
}
impl Shell {
    pub fn new(net: Net, what: impl Fn(Vec3, Vec3) -> Option<u16>) -> Shell {
        let mut o = Shell { net: Net { v: net.v.clone(), n: net.n.clone(), t: vec![] }, kind: vec![] };
        for t in &net.t {
            let n = (net.v[t[1] as usize] - net.v[t[0] as usize]).cross(net.v[t[2] as usize] - net.v[t[0] as usize]).normalize_or(Vec3::Y);
            if let Some(k) = what(net.mid(t), n) {
                o.net.t.push(*t);
                o.kind.push(k);
            }
        }
        o
    }
    // down to so many triangles, or until the surface would move by more than `far`
    pub fn thin(&mut self, most: usize, far: f32) {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let nv = self.net.v.len();
        let v: Vec<glam::DVec3> = self.net.v.iter().map(|p| p.as_dvec3()).collect();
        let n = &self.net.n;
        let mut of: Vec<Vec<u32>> = vec![vec![]; nv];
        self.net.t.iter().enumerate().for_each(|(k, t)| t.iter().for_each(|c| of[*c as usize].push(k as u32)));
        let mut live: Vec<bool> = vec![true; self.net.t.len()];
        // planes a corner should stay on: ten numbers of a square form
        let mut q = vec![[0.0f64; 10]; nv];
        let plane = |n: glam::DVec3, p: glam::DVec3, w: f64| { let d = -n.dot(p); [n.x * n.x, n.x * n.y, n.x * n.z, n.x * d, n.y * n.y, n.y * n.z, n.y * d, n.z * n.z, n.z * d, d * d].map(|v| v * w) };
        let add = |q: &mut [f64; 10], p: [f64; 10]| q.iter_mut().zip(p).for_each(|(a, b)| *a += b);
        let off = |q: &[f64; 10], p: glam::DVec3| q[0] * p.x * p.x + 2.0 * q[1] * p.x * p.y + 2.0 * q[2] * p.x * p.z + 2.0 * q[3] * p.x + q[4] * p.y * p.y + 2.0 * q[5] * p.y * p.z + 2.0 * q[6] * p.y + q[7] * p.z * p.z + 2.0 * q[8] * p.z + q[9];
        let mut edge: HashMap<(u32, u32), (u32, u32)> = HashMap::new(); // the triangles on both sides
        for (k, t) in self.net.t.iter().enumerate() {
            let [a, b, c] = t.map(|c| v[c as usize]);
            let w = (b - a).cross(c - a);
            let m = w.normalize_or_zero();
            t.iter().for_each(|c| add(&mut q[*c as usize], plane(m, a, w.length() * 0.5)));
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                edge.entry((a.min(b), a.max(b))).and_modify(|e| e.1 = k as u32).or_insert((k as u32, u32::MAX));
            }
        }
        // the lines that stay
        let mut on: Vec<Vec<u32>> = vec![vec![]; nv];
        for ((a, b), (s, t)) in &edge {
            if *t == u32::MAX || self.kind[*s as usize] != self.kind[*t as usize] {
                on[*a as usize].push(*b);
                on[*b as usize].push(*a);
                let e = v[*b as usize] - v[*a as usize];
                for k in [*s, *t].into_iter().filter(|k| *k != u32::MAX) {
                    let t = self.net.t[k as usize].map(|c| v[c as usize]);
                    let m = (t[1] - t[0]).cross(t[2] - t[0]).cross(e).normalize_or_zero();
                    for c in [*a, *b] {
                        add(&mut q[c as usize], plane(m, v[*a as usize], e.length_squared() * 12.0));
                    }
                }
            }
        }
        let mut stamp = vec![0u32; nv];
        #[derive(PartialEq)]
        struct Cost(f64);
        impl Eq for Cost {}
        impl PartialOrd for Cost { fn partial_cmp(&self, o: &Cost) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
        impl Ord for Cost { fn cmp(&self, o: &Cost) -> std::cmp::Ordering { self.0.total_cmp(&o.0) } }
        let mut heap: BinaryHeap<Reverse<(Cost, u32, u32, u32, u32)>> = BinaryHeap::new();
        // a may go to b
        let may = |on: &Vec<Vec<u32>>, a: u32, b: u32| { let l = &on[a as usize]; l.is_empty() || l.len() == 2 && l.contains(&b) };
        let cost = |q: &Vec<[f64; 10]>, a: u32, b: u32| {
            let e = v[a as usize].distance_squared(v[b as usize]);
            let turn = (1.0 - n[a as usize].dot(n[b as usize])).max(0.0) as f64;
            off(&q[a as usize], v[b as usize]).max(0.0) + e * e * 0.0004 + turn * e * 0.004
        };
        let limit = (far * far) as f64;
        for (a, b) in edge.keys() {
            for (a, b) in [(*a, *b), (*b, *a)] {
                if may(&on, a, b) {
                    heap.push(Reverse((Cost(cost(&q, a, b)), a, b, 0, 0)));
                }
            }
        }
        let mut left = self.net.t.len();
        let t = &mut self.net.t;
        while left > most {
            let Some(Reverse((_, a, b, sa, sb))) = heap.pop() else { break };
            if stamp[a as usize] != sa || stamp[b as usize] != sb || !may(&on, a, b) {
                continue;
            }
            // how far it moves the surface: the error over the ground it covers
            let area: f64 = of[a as usize].iter().filter(|k| live[**k as usize]).map(|k| { let p = t[*k as usize].map(|c| v[c as usize]); (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5 }).sum();
            if off(&q[a as usize], v[b as usize]).max(0.0) > limit * area.max(1e-7) {
                continue;
            }
            // the ring round a: nothing may turn over, and only the two at the edge may vanish
            let mut round: Vec<u32> = vec![];
            let mut ok = true;
            let mut shared = 0;
            for k in of[a as usize].iter().filter(|k| live[**k as usize]) {
                let r = t[*k as usize];
                round.extend(r.iter().filter(|c| **c != a));
                if r.contains(&b) {
                    shared += 1;
                    continue;
                }
                let p = r.map(|c| v[c as usize]);
                let o = r.map(|c| v[if c == a { b } else { c } as usize]);
                let (m, w) = ((p[1] - p[0]).cross(p[2] - p[0]), (o[1] - o[0]).cross(o[2] - o[0]));
                if m.dot(w) <= 0.25 * m.length() * w.length() || w.length_squared() < 1e-13 {
                    ok = false;
                    break;
                }
                // (it still looks the way its corners say)
                if w.as_vec3().dot(r.iter().map(|c| n[if *c == a { b } else { *c } as usize]).sum::<Vec3>()) <= 0.0 && m.as_vec3().dot(r.iter().map(|c| n[*c as usize]).sum::<Vec3>()) > 0.0 {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            round.sort_unstable();
            round.dedup();
            let theirs: std::collections::HashSet<u32> = of[b as usize].iter().filter(|k| live[**k as usize]).flat_map(|k| t[*k as usize]).filter(|c| *c != b).collect();
            if round.iter().filter(|c| theirs.contains(c)).count() != shared {
                continue;
            }
            for k in std::mem::take(&mut of[a as usize]) {
                if !live[k as usize] {
                    continue;
                }
                if t[k as usize].contains(&b) {
                    live[k as usize] = false;
                    left -= 1;
                } else {
                    t[k as usize].iter_mut().for_each(|c| if *c == a { *c = b });
                    of[b as usize].push(k);
                }
            }
            let mine = q[a as usize];
            add(&mut q[b as usize], mine);
            // the line closes over the gap
            for c in std::mem::take(&mut on[a as usize]) {
                on[c as usize].retain(|x| *x != a);
                if c != b {
                    if !on[c as usize].contains(&b) { on[c as usize].push(b) }
                    if !on[b as usize].contains(&c) { on[b as usize].push(c) }
                }
            }
            stamp[a as usize] = u32::MAX;
            let near: Vec<u32> = { let mut l: Vec<u32> = of[b as usize].iter().filter(|k| live[**k as usize]).flat_map(|k| t[*k as usize]).filter(|c| *c != b).collect(); l.sort_unstable(); l.dedup(); l };
            stamp[b as usize] += 1;
            for c in near {
                for (x, y) in [(b, c), (c, b)] {
                    if may(&on, x, y) {
                        heap.push(Reverse((Cost(cost(&q, x, y)), x, y, stamp[x as usize], stamp[y as usize])));
                    }
                }
            }
        }
        let mut k = 0;
        self.kind.retain(|_| { k += 1; live[k - 1] });
        k = 0;
        self.net.t.retain(|_| { k += 1; live[k - 1] });
    }
    // the edges of one kind (or of several) that nothing else of them lies beyond, each with the way out of it
    pub fn rim(&self, of: impl Fn(u16) -> bool) -> Vec<[u32; 2]> {
        let mut have: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
        for (t, k) in self.net.t.iter().zip(&self.kind) {
            if !of(*k) {
                continue;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let key = (a.min(b), a.max(b));
                if have.remove(&key).is_none() {
                    have.insert(key, [a, b]);
                }
            }
        }
        let mut l: Vec<[u32; 2]> = have.into_values().collect();
        l.sort_unstable();
        l
    }
    pub fn put(&self, o: &mut Soup, what: impl Fn(u16) -> Option<(M, u8)>) {
        let (v, n) = (&self.net.v, &self.net.n);
        for (t, k) in self.net.t.iter().zip(&self.kind) {
            if let Some((m, part)) = what(*k) {
                o.0.push(Tri { p: t.map(|c| v[c as usize]), n: t.map(|c| n[c as usize]), m, part, uv: [Vec2::ZERO; 3] });
            }
        }
    }
}

// ---- to the card. dark: how much of the sky a place sees, 1 all of it
pub fn pack(s: &Soup, dark: &dyn Fn(Vec3, Vec3, &Tri) -> f32, v: &mut Vec<Point>, i: &mut Vec<u32>) -> (u32, u32) {
    let first = i.len() as u32;
    let mut have: HashMap<Point2, u32> = HashMap::new();
    for t in &s.0 {
        for c in 0..3 {
            let n = (t.n[c].normalize_or(Vec3::Y) * 32767.0).round();
            let r = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
            let p = Point {
                at: t.p[c].into(),
                n: [n.x as i16, n.y as i16, n.z as i16, t.part as i16],
                col: [r(t.m.0[0]), r(t.m.0[1]), r(t.m.0[2]), t.m.1],
                uv: [(t.uv[c].x.clamp(0.0, 1.0) * 65535.0) as u16, (t.uv[c].y.clamp(0.0, 1.0) * 65535.0) as u16],
                more: [(dark(t.p[c], t.n[c], t).clamp(0.0, 1.0) * 255.0) as u8, 0, 0, 0],
            };
            let q = (t.p[c] * 10000.0).round();
            let key = Point2([q.x as i32, q.y as i32, q.z as i32], [p.n[0] >> 4, p.n[1] >> 4, p.n[2] >> 4, p.n[3]], p.col, p.uv);
            i.push(*have.entry(key).or_insert_with(|| { v.push(p); v.len() as u32 - 1 }));
        }
    }
    (first, i.len() as u32 - first)
}
#[derive(PartialEq, Eq, Hash)]
struct Point2([i32; 3], [i16; 4], [u8; 4], [u16; 2]);
