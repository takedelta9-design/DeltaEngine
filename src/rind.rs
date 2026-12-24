// What long hair falls on: neck, shoulders, chest and back with whatever is worn there, as one map: how far out it goes for 48 directions
// round an upright line through the chest, on 32 heights. Made anew every picture from the body and the clothes as they are, so hair lies on
// a collar, on a coat, on a chest that moves. comb.wgsl reads it (`trunk`)
use super::*;
use crate::human::Pose;
use glam::Quat;

pub const ROUND: usize = 48;
pub const ROWS: usize = 32;
pub const LOW: f32 = -0.42; // metres from the root of the neck
pub const HIGH: f32 = 0.10;
const TALL: f32 = (HIGH - LOW) / (ROWS - 1) as f32;

pub struct Rind {
    skin: Net,           // neck, chest, back and shoulders of the body
    bare: Net,           // the same without what every top covers
    bone: usize,
    root: Vec3, // of the neck, on the body as modelled
    pub out: Vec<f32>, // 0: nothing there
    pub at: (Vec3, Quat), // where the line stands now
    flat: Vec<Vec3>,
    was: Vec<f32>,
}
// some triangles out of a list of points: which points they need, and the triangles between those
#[derive(Clone, Default)]
pub struct Net {
    pts: Vec<u32>,
    tri: Vec<[u32; 3]>,
}
impl Net {
    // (only as fine as the map: of all points within 14 mm one stands for the others)
    pub fn new(p: &[Vec3], tri: impl Iterator<Item = [u32; 3]>) -> Net {
        let mut one: std::collections::HashMap<[i32; 3], u32> = Default::default();
        let mut one = |v: u32| *one.entry((p[v as usize] / 0.014).floor().as_ivec3().to_array()).or_insert(v);
        let mut tri: Vec<[u32; 3]> = tri.map(|t| t.map(&mut one)).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
        let mut pts: Vec<u32> = tri.iter().flatten().copied().collect();
        pts.sort_unstable();
        pts.dedup();
        tri.iter_mut().flatten().for_each(|v| *v = pts.binary_search(v).unwrap() as u32);
        Net { pts, tri }
    }
}
// the next whole number up (`ceil` is a call on older processors)
fn up(v: f32) -> i32 {
    let i = v as i32;
    i + (v > i as f32) as i32
}
// the angle from ahead (z) towards x, in 48ths of the way round; to a thousandth of a radian
fn round_to(x: f32, z: f32) -> f32 {
    let (a, b) = (x.abs(), z.abs());
    let t = a.min(b) / a.max(b).max(1e-9);
    let s = t * t;
    let q = ((-0.046_496_47 * s + 0.159_314_22) * s - 0.327_622_76) * s * t + t;
    let q = if a > b { std::f32::consts::FRAC_PI_2 - q } else { q };
    let q = if z < 0.0 { std::f32::consts::PI - q } else { q };
    q.copysign(x) * (ROUND as f32 / std::f32::consts::TAU)
}
impl Rind {
    pub fn new(d: &Data, r: &Rest) -> Rind {
        let bone = d.bone("spine01");
        let root = r.j[d.bone("neck01")];
        let wide = r.j[d.bone("upperarm01.L")].x.abs() + 0.02;
        let ok = |v: u32| (v as usize) < d.nb && {
            let q = r.p[v as usize] - root;
            q.x.abs() < wide && (LOW - 0.04..HIGH + 0.04).contains(&q.y)
        };
        let some = |low: f32| Net::new(&r.p, d.face.iter().filter(|f| f.iter().all(|v| ok(*v) && r.p[*v as usize].y - root.y > low)).flat_map(|f| [[f[0], f[1], f[2]], [f[0], f[2], f[3]]]));
        Rind { skin: some(-1.0), bare: some(-0.20), bone, root, out: vec![0.0; ROUND * ROWS], at: (Vec3::ZERO, Quat::IDENTITY), flat: vec![], was: vec![] }
    }
    pub fn make(&mut self, rest: &Rest, pose: &Pose, body: &[Vec3], cloth: &cloth::Wardrobe) {
        let q = pose.r[self.bone];
        self.at = (pose.t[self.bone] + q * (self.root - rest.j[self.bone]), q);
        self.out.fill(0.0);
        let mut dressed = false;
        cloth.on_top(|x, net| { self.lay(x, net); dressed = true });
        let skin = std::mem::take(if dressed { &mut self.bare } else { &mut self.skin });
        self.lay(body, &skin);
        *(if dressed { &mut self.bare } else { &mut self.skin }) = skin;
        self.even();
    }
    // the outermost of these triangles in every direction
    fn lay(&mut self, x: &[Vec3], net: &Net) {
        let (at, back) = (self.at.0, glam::Mat3::from_quat(self.at.1.inverse()));
        let mut flat = std::mem::take(&mut self.flat);
        flat.clear();
        flat.extend(net.pts.iter().map(|k| {
            let v = back * (x[*k as usize] - at);
            Vec3::new(round_to(v.x, v.z), (v.y - LOW) / TALL, (v.x * v.x + v.z * v.z).sqrt())
        }));
        const N: f32 = ROUND as f32;
        for t in &net.tri {
            let [a, mut b, mut c] = t.map(|k| flat[k as usize]);
            // (all three on the same side of the seam behind)
            let near = |v: f32| if v - a.x > N * 0.5 { v - N } else if a.x - v > N * 0.5 { v + N } else { v };
            (b.x, c.x) = (near(b.x), near(c.x));
            let (lo, hi) = (a.min(b).min(c), a.max(b).max(c));
            if hi.y < 0.0 || lo.y > (ROWS - 1) as f32 || hi.x - lo.x > N * 0.4 {
                continue;
            }
            // (most are smaller than a cell and hold none of the places that are asked for)
            let (r0, r1, k0, k1) = (up(lo.y).max(0), -up(-hi.y), up(lo.x), -up(-hi.x));
            if r0 > r1 || k0 > k1 {
                continue;
            }
            let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
            if area.abs() < 1e-7 {
                continue;
            }
            let one = 1.0 / area;
            for r in r0..=r1.min(ROWS as i32 - 1) {
                for k in k0..=k1 {
                    let (px, py) = (k as f32 - a.x, r as f32 - a.y);
                    let u = (px * (c.y - a.y) - (c.x - a.x) * py) * one;
                    let w = ((b.x - a.x) * py - px * (b.y - a.y)) * one;
                    if u >= -1e-3 && w >= -1e-3 && u + w <= 1.002 {
                        let o = &mut self.out[r as usize * ROUND + k.rem_euclid(ROUND as i32) as usize];
                        *o = o.max(a.z + (b.z - a.z) * u + (c.z - a.z) * w);
                    }
                }
            }
        }
        self.flat = flat;
    }
    // a single gap takes what is beside it; then hollows narrower than a lock of hair are bridged
    fn even(&mut self) {
        let mut was = std::mem::take(&mut self.was);
        for go in 0..2 {
            was.clone_from(&self.out);
            for r in 0..ROWS {
                for k in 0..ROUND {
                    let i = r * ROUND + k;
                    let (a, b) = (was[if k + 1 == ROUND { i - k } else { i + 1 }], was[if k == 0 { i + ROUND - 1 } else { i - 1 }]);
                    if was[i] <= 0.0 {
                        self.out[i] = if a > 0.0 && b > 0.0 { (a + b) * 0.5 } else { a.max(b) };
                    } else if go == 1 && a > 0.0 && b > 0.0 {
                        self.out[i] = was[i].max((a + b) * 0.5);
                    }
                }
            }
        }
        self.was = was;
    }
    // how far outside it a point is, and the way out (the same as in comb.wgsl)
    pub fn off(&self, p: Vec3) -> Option<(f32, Vec3)> {
        let v = self.at.1.inverse() * (p - self.at.0);
        let y = (v.y - LOW) / TALL;
        if y < 0.0 || y >= (ROWS - 1) as f32 {
            return None;
        }
        let r = v.x.hypot(v.z).max(1e-4);
        let a = (v.x.atan2(v.z) * ROUND as f32 / std::f32::consts::TAU).rem_euclid(ROUND as f32);
        let (i, j) = (y as usize, a as usize % ROUND);
        let (fy, fa) = (y.fract(), a.fract());
        let g = |r: usize, k: usize| self.out[r * ROUND + k % ROUND];
        let q = [g(i, j), g(i, j + 1), g(i + 1, j), g(i + 1, j + 1)];
        if q.iter().any(|x| *x <= 0.0) {
            return None;
        }
        let (low, up) = (q[0] + (q[1] - q[0]) * fa, q[2] + (q[3] - q[2]) * fa);
        let steep = (up - low) / TALL;
        let round = ((q[1] - q[0]) * (1.0 - fy) + (q[3] - q[2]) * fy) * ROUND as f32 / std::f32::consts::TAU / r.max(0.03);
        let k = 1.0 / (1.0 + steep * steep + round * round).sqrt();
        let (sin, cos) = (v.x / r, v.z / r);
        let n = Vec3::new(sin - cos * round, -steep, cos + sin * round) * k;
        Some(((r - low - (up - low) * fy) * k, self.at.1 * n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;

    // hair falls on what one sees: every point of the shirt and the neck lies on the map or just under it, and the way out leads out
    #[test]
    fn the_map_lies_on_the_body_and_the_clothes() {
        needs!(Assets);
        let mut t = Try::new();
        t.begin("rind");
        for (sex, weight, top) in [(0.0, 0.3, "t-shirt"), (0.0, 1.2, "shirt"), (1.0, 0.5, "jacket"), (1.0, 1.2, "vest")] {
            t.sc.c.base.m[0] = sex;
            t.sc.c.base.m[3] = weight;
            t.sc.reshape();
            t.sc.cloth.read("top", top);
            t.sc.cloth.read("bottom", "trousers");
            (0..40).for_each(|_| t.go(glam::Vec2::Y, None, 1, 1.0 / 60.0));
            let s = &t.sc;
            let mut rind = Rind::new(&s.d, &s.rest);
            let clock = std::time::Instant::now();
            (0..50).for_each(|_| rind.make(&s.rest, &s.pose, &s.body, &s.cloth));
            println!("{top}: {:.2} ms", clock.elapsed().as_secs_f32() * 20.0);
            let (neck, shoulder) = (s.pose.t[s.d.bone("neck01")], s.rest.j[s.d.bone("upperarm01.L")].x.abs());
            let (mut n, mut under, mut above) = (0, 0, 0);
            for (p, outer) in s.cloth.layers() {
                let q = rind.at.1.inverse() * (p - rind.at.0);
                if q.x.abs() > shoulder * 0.9 || !(-0.36..0.02).contains(&q.y) {
                    continue;
                }
                let Some((off, out)) = rind.off(p) else { panic!("{top}: nothing at {q}") };
                n += 1;
                above += (off > 0.006) as usize;
                under += (off < -0.012 && outer) as usize;
                assert!(out.is_finite() && (out.length() - 1.0).abs() < 1e-3);
            }
            assert!(n > 500 && above * 50 < n && under * 6 < n, "{top}, weight {weight}: of {n} points {above} stand out of the map, {under} lie deep in it");
            // in front of the chest, behind the back and over the shoulder it is free, inside it is not
            for (way, free) in [(Vec3::Z * 0.4, true), (Vec3::Z * -0.4, true), (Vec3::new(0.0, -0.15, 0.0), false), (Vec3::new(shoulder * 0.7, 0.09, 0.0), true)] {
                let o = rind.off(neck + rind.at.1 * way);
                assert!(o.is_none_or(|o| (o.0 > 0.0) == free), "{top}: {way} is {o:?}");
            }
        }
    }
}
