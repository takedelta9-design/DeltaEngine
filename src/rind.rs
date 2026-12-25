// What long hair falls on: neck, shoulders, chest and back with whatever is worn there, as one map: how far out it goes for 48 directions
// round an upright line through the chest, on 32 heights. Made anew every picture from the body as it is, so hair lies on
// shoulders and on a chest that moves. comb.wgsl reads it (`trunk`)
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
        Rind { skin: some(-1.0), bone, root, out: vec![0.0; ROUND * ROWS], at: (Vec3::ZERO, Quat::IDENTITY), flat: vec![], was: vec![] }
    }
    pub fn make(&mut self, rest: &Rest, pose: &Pose, body: &[Vec3]) {
        let q = pose.r[self.bone];
        self.at = (pose.t[self.bone] + q * (self.root - rest.j[self.bone]), q);
        self.out.fill(0.0);
        let skin = std::mem::take(&mut self.skin);
        self.lay(body, &skin);
        self.skin = skin;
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
