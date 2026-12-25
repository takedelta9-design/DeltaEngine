// What stands in a city by the hundred, as models made here out of numbers: lamps, traffic lights, signs, benches, bins, trees, and what stands on
// roofs. Each has a near and a far shape. Drawn by kit.wgsl, all of one kind at once. The user's own models may take their place, kind by kind.
//   metres, y up, standing on y = 0, the front to +z
use glam::{Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    pub at: [f32; 3],
    pub n: [i8; 4],
    pub col: [u8; 4], // colour as a square root; what it is of
    pub uv: [u16; 2],
}
// what a surface is of. kit.wgsl has the same numbers
pub const PAINT: u8 = 0;
pub const GLASS: u8 = 2;
pub const STEEL: u8 = 3;
pub const DULL: u8 = 4; // rubber, plastic, cast iron
pub const LAMP: u8 = 5; // shines in the colour of the thing when the street lamps do
pub const LEAF: u8 = 8;
pub const BARK: u8 = 9;
pub const SIGNAL: u8 = 10; // red, amber, green, walk, stop: which in col.r
pub const TEXT: u8 = 11; // a name of the city written on it
pub const PANEL: u8 = 12; // lit from behind at night
#[derive(Clone, Copy)]
pub struct M(pub [f32; 3], pub u8);
const IRON: M = M([0.035, 0.040, 0.042], DULL);
const GREY: M = M([0.20, 0.205, 0.21], STEEL);
const BLACK: M = M([0.012, 0.012, 0.013], DULL);

macro_rules! kinds {
    ($($k:ident),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Kind { $($k),+ }
        impl Kind { pub const ALL: &'static [Kind] = &[$(Kind::$k),+]; }
    };
}
kinds!(
    LampTall, LampLow, SignalPost, SignalArm, WalkPost, NamePost, Bench, Bin, Hydrant, Cabinet, Bollard, Bikes, Shelter, Grate, Meter,
    Tree0, Tree1, Tree2, Tree3,
);
pub const TREES: [Kind; 4] = [Kind::Tree0, Kind::Tree1, Kind::Tree2, Kind::Tree3];

pub const LODS: usize = 3;
pub struct Model {
    pub lods: [(u32, u32); LODS], // first index, how many: near, far, very far
    pub swap: [f32; 2],        // metres from which the next shape does
    pub reach: f32,            // and from which it is not drawn at all
    pub wide: f32,             // the ball round it
}
pub struct Kit {
    pub v: Vec<Point>,
    pub i: Vec<u32>,
    pub models: Vec<Model>,
}

// ---- how they are made: triangles with a material, their edges soft where the faces hardly turn
#[derive(Default)]
struct Soup(Vec<([Vec3; 3], M, [Vec2; 3], Option<[Vec3; 3]>)>);
impl Soup {
    fn tri(&mut self, p: [Vec3; 3], m: M) {
        if (p[1] - p[0]).cross(p[2] - p[0]).length_squared() > 1e-14 {
            self.0.push((p, m, [Vec2::ZERO; 3], None));
        }
    }
    // a, b, c, d to the left round the way it looks
    fn quad(&mut self, p: [Vec3; 4], m: M) {
        self.tri([p[0], p[1], p[2]], m);
        self.tri([p[0], p[2], p[3]], m);
    }
    fn sheet(&mut self, p: [Vec3; 4], m: M, n: Option<[Vec3; 4]>) {
        let uv = [Vec2::new(0.0, 1.0), Vec2::ONE, Vec2::new(1.0, 0.0), Vec2::ZERO];
        for k in [[0, 1, 2], [0, 2, 3]] {
            self.0.push((k.map(|i| p[i]), m, k.map(|i| uv[i]), n.map(|n| k.map(|i| n[i]))));
        }
    }
    fn bx(&mut self, lo: [f32; 3], hi: [f32; 3], m: M) {
        let p = |x: usize, y: usize, z: usize| Vec3::new([lo[0], hi[0]][x], [lo[1], hi[1]][y], [lo[2], hi[2]][z]);
        self.quad([p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)], m);
        self.quad([p(1, 0, 0), p(0, 0, 0), p(0, 1, 0), p(1, 1, 0)], m);
        self.quad([p(1, 0, 1), p(1, 0, 0), p(1, 1, 0), p(1, 1, 1)], m);
        self.quad([p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)], m);
        self.quad([p(0, 1, 1), p(1, 1, 1), p(1, 1, 0), p(0, 1, 0)], m);
        self.quad([p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)], m);
    }
    // round, from a to b; each step: how far along, how thick
    fn turned(&mut self, a: Vec3, b: Vec3, steps: &[(f32, f32)], n: usize, m: M) {
        let up = (b - a).normalize();
        let x = up.any_orthonormal_vector();
        let z = up.cross(x);
        let at = |k: usize, i: usize| { let t = i as f32 / n as f32 * std::f32::consts::TAU; a + (b - a) * steps[k].0 + (x * t.cos() + z * t.sin()) * steps[k].1 };
        for k in 1..steps.len() {
            for i in 0..n {
                self.quad([at(k - 1, i), at(k - 1, i + 1), at(k, i + 1), at(k, i)].map(|p| p), m);
            }
        }
    }
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, n: usize, m: M) {
        self.turned(a, b, &[(0.0, 0.0), (0.0, ra), (1.0, rb), (1.0, 0.0)], n, m);
    }
    // turned about y by t, then moved
    fn add(&mut self, o: &Soup, t: f32, by: Vec3) {
        let r = glam::Quat::from_rotation_y(t);
        self.0.extend(o.0.iter().map(|(p, m, uv, n)| (p.map(|p| r * p + by), *m, *uv, n.map(|n| n.map(|n| r * n)))));
    }
    // points with the way the surface looks there: what is on the same place and turned by less than 40 degrees is one round surface
    fn into(self, v: &mut Vec<Point>, i: &mut Vec<u32>) -> (u32, u32) {
        let key = |p: Vec3| { let q = (p * 2000.0).round(); (q.x as i32, q.y as i32, q.z as i32) };
        let face: Vec<Vec3> = self.0.iter().map(|t| (t.0[1] - t.0[0]).cross(t.0[2] - t.0[0])).collect();
        let mut at: std::collections::HashMap<(i32, i32, i32), Vec<usize>> = Default::default();
        self.0.iter().enumerate().for_each(|(k, t)| t.0.iter().for_each(|p| at.entry(key(*p)).or_default().push(k)));
        let mut have: std::collections::HashMap<((i32, i32, i32), [i8; 3], [u8; 4], [u16; 2]), u32> = Default::default();
        let first = i.len() as u32;
        for (k, (p, m, uv, own)) in self.0.iter().enumerate() {
            let own_way = face[k].normalize();
            for c in 0..3 {
                let n = own.map_or_else(|| at[&key(p[c])].iter().map(|f| face[*f]).filter(|f| f.normalize().dot(own_way) > 0.76).sum::<Vec3>().normalize_or(own_way), |n| n[c]);
                let n = (n * 127.0).round();
                let n = [n.x as i8, n.y as i8, n.z as i8];
                let s = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
                let col = if m.1 == SIGNAL { [m.0[0] as u8, 0, 0, m.1] } else { [s(m.0[0]), s(m.0[1]), s(m.0[2]), m.1] };
                let uv = [(uv[c].x * 65535.0) as u16, (uv[c].y * 65535.0) as u16];
                let id = *have.entry((key(p[c]), n, col, uv)).or_insert_with(|| {
                    v.push(Point { at: p[c].into(), n: [n[0], n[1], n[2], 0], col, uv });
                    v.len() as u32 - 1
                });
                i.push(id);
            }
        }
        (first, i.len() as u32 - first)
    }
}
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = worldsim::grid::hash(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / 16777216.0
    }
    fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

// ---- trees of a street: a trunk, limbs, and a crown of leafy sheets that look outwards like the ball they make up
fn tree(seed: u32, high: f32, wide: f32, clear: f32, lod: usize) -> Soup {
    let fine = lod == 0;
    let mut o = Soup::default();
    let mut d = Dice(seed);
    let bark = M([0.115, 0.095, 0.075], BARK);
    let n = if fine { 9 } else { 5 };
    let lean = Vec3::new(d.of(-0.12, 0.12), 0.0, d.of(-0.12, 0.12));
    let fork = Vec3::new(lean.x, clear + 0.3, lean.z);
    o.turned(Vec3::ZERO, fork, &[(0.0, 0.20), (0.06, 0.145), (0.4, 0.12), (1.0, 0.105)], n, bark);
    // the crown: some balls about the ends of the limbs
    let mid = Vec3::new(lean.x, (clear + high) * 0.5 + 0.2, lean.z);
    let tall = (high - clear) * 0.5;
    let mut balls = vec![(mid + Vec3::Y * tall * 0.30, wide * 0.36, tall * 0.62)];
    for k in 0..6 {
        let t = (k as f32 + d.of(-0.3, 0.3)) / 6.0 * std::f32::consts::TAU;
        let r = wide * 0.5 * d.of(0.42, 0.62);
        let y = mid.y + tall * d.of(-0.52, 0.22);
        let to = Vec3::new(mid.x + t.cos() * r, y, mid.z + t.sin() * r);
        balls.push((to, wide * d.of(0.20, 0.29), tall * d.of(0.36, 0.52)));
        if fine || k % 2 == lod - 1 && lod == 1 {
            let bend = fork.lerp(to, 0.45) + Vec3::Y * 0.25;
            o.turned(fork, bend, &[(0.0, 0.075), (1.0, 0.05)], if fine { 6 } else { 4 }, bark);
            o.turned(bend, to, &[(0.0, 0.05), (1.0, 0.018)], if fine { 5 } else { 3 }, bark);
        }
    }
    o.turned(fork, balls[0].0, &[(0.0, 0.10), (1.0, 0.03)], n, bark);
    let heart = mid + Vec3::Y * tall * 0.05;
    let (count, size) = [(340, 0.62), (110, 1.05), (30, 1.75)][lod];
    for k in 0..count {
        let (at, rw, rh) = balls[k % balls.len()];
        let y = d.of(-0.75, 1.0);
        let t = d.next() * std::f32::consts::TAU;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let way = Vec3::new(r * t.cos(), y, r * t.sin());
        let p = at + way * Vec3::new(rw, rh, rw) * d.of(0.62, 1.0);
        let look = (way + Vec3::new(d.of(-0.7, 0.7), d.of(-0.2, 0.9), d.of(-0.7, 0.7))).normalize();
        let x = look.cross(Vec3::new(d.of(-1.0, 1.0), d.of(-1.0, 1.0), d.of(-1.0, 1.0))).normalize_or(Vec3::X);
        let y = look.cross(x);
        let s = size * d.of(0.75, 1.25) * wide / 6.0;
        let q = [p - x * s - y * s, p + x * s - y * s, p + x * s + y * s, p - x * s + y * s];
        let shade = 0.88 + 0.22 * d.next();
        let warm = d.of(0.0, 0.12);
        // (lit as one crown, not as so many sheets of paper)
        let n = q.map(|c| ((c - heart) / Vec3::new(wide * 0.5, tall, wide * 0.5) + way * 0.35).normalize_or(Vec3::Y));
        o.sheet(q, M([0.082 * shade + 0.05 * warm, 0.128 * shade, 0.036 * shade], LEAF), Some(n));
    }
    o
}

fn lamp(high: f32, arm: f32, fine: bool) -> Soup {
    let mut o = Soup::default();
    let n = if fine { 10 } else { 5 };
    let top = Vec3::new(0.0, high, 0.0);
    if fine {
        o.turned(Vec3::ZERO, Vec3::Y * 1.0, &[(0.0, 0.0), (0.0, 0.15), (0.03, 0.15), (0.04, 0.105), (0.85, 0.095), (1.0, 0.070)], n, IRON);
    }
    o.turned(Vec3::ZERO, top, &[(if fine { 0.05 } else { 0.0 }, 0.075), (0.6, 0.060), (1.0, 0.045)], n, IRON);
    // the arm rises a little over the road
    let mut a = top - Vec3::Y * 0.05;
    let parts = if fine { 5 } else { 2 };
    for k in 1..=parts {
        let t = k as f32 / parts as f32;
        let b = top + Vec3::new(0.0, 0.42 * (t * std::f32::consts::FRAC_PI_2).sin(), arm * t);
        o.tube(a, b, 0.035, 0.032, if fine { 7 } else { 4 }, IRON);
        a = b;
    }
    let e = a;
    o.bx([-0.14, e.y - 0.06, e.z - 0.06], [0.14, e.y + 0.035, e.z + 0.58], IRON);
    o.bx([-0.105, e.y - 0.075, e.z + 0.06], [0.105, e.y - 0.058, e.z + 0.53], M([1.0, 1.0, 1.0], LAMP));
    o
}
// the head of a traffic light: three lamps under hoods, looking to +z
fn head(o: &mut Soup, at: Vec3, fine: bool, walk: bool) {
    let n = if walk { 2 } else { 3 };
    let (w, h) = if walk { (0.13, 0.27) } else { (0.16, 0.31) };
    let high = h * n as f32;
    o.bx([at.x - w, at.y, at.z - 0.10], [at.x + w, at.y + high, at.z + 0.08], BLACK);
    for k in 0..n {
        let y = at.y + h * (n - 1 - k) as f32 + h * 0.5;
        let c = Vec3::new(at.x, y, at.z + 0.081);
        let lamp = M([if walk { 4.0 - k as f32 } else { k as f32 }, 0.0, 0.0], SIGNAL);
        o.turned(c, c + Vec3::Z * 0.012, &[(0.0, w * 0.72), (1.0, w * 0.60), (1.0, 0.0)], if fine { 14 } else { 6 }, lamp);
        if fine {
            // the hood
            for i in 0..8 {
                let t = |i: usize| -0.35 + (i as f32 / 8.0) * (std::f32::consts::PI + 0.7);
                let p = |i: usize, z: f32| c + Vec3::new(t(i).cos(), t(i).sin(), 0.0) * w * 0.80 + Vec3::Z * z;
                o.quad([p(i, 0.0), p(i, 0.16), p(i + 1, 0.16), p(i + 1, 0.0)], BLACK);
                o.quad([p(i + 1, 0.0), p(i + 1, 0.16), p(i, 0.16), p(i, 0.0)], BLACK);
            }
        }
    }
}
fn model(k: Kind, lod: usize) -> Soup {
    let fine = lod == 0;
    let mut o = Soup::default();
    let n = if fine { 10 } else { 5 };
    let wood = M([0.21, 0.115, 0.055], PAINT);
    match k {
        Kind::LampTall => return lamp(8.6, 1.9, fine),
        Kind::LampLow => return lamp(6.2, 1.1, fine),
        Kind::SignalPost | Kind::SignalArm => {
            let high = if k == Kind::SignalArm { 5.9 } else { 3.4 };
            o.turned(Vec3::ZERO, Vec3::Y * high, &[(0.0, 0.0), (0.0, 0.085), (0.9 / high, 0.085), (1.0 / high, 0.06), (1.0, 0.05), (1.0, 0.0)], n, GREY);
            head(&mut o, Vec3::new(0.0, 2.35, 0.16), fine, false);
            let mut w = Soup::default();
            head(&mut w, Vec3::new(0.0, 2.2, 0.16), fine, true);
            // (whoever wants to walk over looks at it from the other side of the road)
            o.add(&w, -std::f32::consts::FRAC_PI_2, Vec3::ZERO);
            if k == Kind::SignalArm {
                // over the lanes, which lie to the left of whoever waits at the post
                o.tube(Vec3::new(0.0, 5.6, 0.0), Vec3::new(-4.6, 5.95, 0.0), 0.055, 0.04, n, GREY);
                head(&mut o, Vec3::new(-4.2, 5.2, 0.14), fine, false);
            }
            if fine {
                o.bx([-0.05, 1.0, 0.05], [0.05, 1.2, 0.12], M([0.75, 0.55, 0.05], PAINT));
            }
        }
        Kind::WalkPost => {
            o.tube(Vec3::ZERO, Vec3::Y * 2.9, 0.055, 0.05, n, GREY);
            head(&mut o, Vec3::new(0.0, 2.2, 0.15), fine, true);
        }
        Kind::NamePost => {
            o.tube(Vec3::ZERO, Vec3::Y * 2.75, 0.03, 0.03, if fine { 8 } else { 4 }, GREY);
            // the name, on both sides, and a frame round it
            let (y0, y1, w) = (2.42, 2.68, 0.62);
            for (s, z) in [(1.0f32, 0.022), (-1.0, -0.022)] {
                let q = [Vec3::new(-w * s, y0, z), Vec3::new(w * s, y0, z), Vec3::new(w * s, y1, z), Vec3::new(-w * s, y1, z)];
                o.sheet(q, M([0.02, 0.06, 0.24], TEXT), Some([Vec3::Z * s; 4]));
            }
            o.bx([-w - 0.012, y0 - 0.012, -0.019], [w + 0.012, y1 + 0.012, 0.019], M([0.62, 0.63, 0.63], PAINT));
        }
        Kind::Bench if !fine => {
            o.bx([-0.90, 0.42, -0.205], [0.90, 0.465, 0.215], wood);
            o.bx([-0.90, 0.535, -0.29], [0.90, 0.865, -0.25], wood);
            for x in [-0.72f32, 0.72] {
                o.bx([x - 0.025, 0.0, -0.20], [x + 0.025, 0.65, 0.19], IRON);
            }
        }
        Kind::Bench => {
            for z in [-0.16f32, -0.05, 0.06, 0.17] {
                o.bx([-0.90, 0.43, z - 0.045], [0.90, 0.465, z + 0.045], wood);
            }
            for y in [0.58f32, 0.70, 0.82] {
                o.bx([-0.90, y - 0.045, -0.275 - (y - 0.58) * 0.25], [0.90, y + 0.045, -0.245 - (y - 0.58) * 0.25], wood);
            }
            for x in [-0.72f32, 0.72] {
                o.bx([x - 0.025, 0.0, -0.20], [x + 0.025, 0.43, -0.15], IRON);
                o.bx([x - 0.025, 0.0, 0.14], [x + 0.025, 0.43, 0.19], IRON);
                o.bx([x - 0.025, 0.40, -0.22], [x + 0.025, 0.43, 0.20], IRON);
                o.bx([x - 0.02, 0.43, -0.30], [x + 0.02, 0.88, -0.255], IRON);
                o.bx([x - 0.025, 0.62, -0.26], [x + 0.025, 0.65, 0.18], IRON);
            }
        }
        Kind::Bin => {
            o.turned(Vec3::ZERO, Vec3::Y * 1.0, &[(0.0, 0.0), (0.0, 0.20), (0.05, 0.22), (0.72, 0.22), (0.74, 0.205), (0.84, 0.205), (0.86, 0.24), (0.93, 0.22), (1.0, 0.10), (1.0, 0.0)], if fine { 16 } else { 7 }, M([0.03, 0.065, 0.045], PAINT));
            o.bx([-0.13, 0.745, 0.10], [0.13, 0.835, 0.212], BLACK);
        }
        Kind::Hydrant => {
            let red = M([0.36, 0.025, 0.018], PAINT);
            o.turned(Vec3::ZERO, Vec3::Y * 0.82, &[(0.0, 0.0), (0.0, 0.15), (0.05, 0.15), (0.06, 0.105), (0.68, 0.10), (0.70, 0.13), (0.76, 0.13), (0.90, 0.075), (0.92, 0.03), (1.0, 0.03), (1.0, 0.0)], if fine { 14 } else { 6 }, red);
            for s in [-1.0f32, 1.0] {
                o.turned(Vec3::new(0.0, 0.48, 0.0), Vec3::new(0.19 * s, 0.48, 0.0), &[(0.4, 0.05), (0.8, 0.05), (0.8, 0.065), (1.0, 0.065), (1.0, 0.0)], if fine { 8 } else { 5 }, red);
            }
            o.turned(Vec3::new(0.0, 0.40, 0.0), Vec3::new(0.0, 0.40, 0.21), &[(0.4, 0.07), (0.75, 0.07), (0.75, 0.085), (1.0, 0.085), (1.0, 0.0)], if fine { 10 } else { 5 }, red);
        }
        Kind::Cabinet => {
            let g = M([0.21, 0.235, 0.215], PAINT);
            o.bx([-0.55, 0.0, -0.17], [0.55, 0.10, 0.17], M([0.25, 0.25, 0.24], DULL));
            o.bx([-0.58, 0.10, -0.19], [0.58, 1.22, 0.19], g);
            o.bx([-0.61, 1.22, -0.22], [0.61, 1.27, 0.22], g);
            if fine {
                o.bx([-0.004, 0.14, 0.19], [0.004, 1.18, 0.1915], BLACK);
                o.bx([0.05, 0.62, 0.19], [0.08, 0.74, 0.215], BLACK);
            }
        }
        Kind::Bollard => o.turned(Vec3::ZERO, Vec3::Y * 0.95, &[(0.0, 0.0), (0.0, 0.08), (0.10, 0.08), (0.12, 0.055), (0.80, 0.050), (0.81, 0.065), (0.86, 0.065), (0.88, 0.05), (0.95, 0.055), (1.0, 0.03), (1.0, 0.0)], n, IRON),
        Kind::Bikes => {
            for (k, x) in [-0.7f32, 0.0, 0.7].iter().enumerate() {
                // a hoop to lean against
                let p = |y: f32, z: f32| Vec3::new(*x, y, z);
                for (a, b) in [(p(0.0, -0.36), p(0.72, -0.36)), (p(0.72, -0.36), p(0.82, -0.26)), (p(0.82, -0.26), p(0.82, 0.26)), (p(0.82, 0.26), p(0.72, 0.36)), (p(0.72, 0.36), p(0.0, 0.36))] {
                    o.tube(a, b, 0.025, 0.025, if fine { 7 } else { 4 }, GREY);
                }
                if k == 1 {
                    continue;
                }
                let x = x + 0.12;
                let q = |y: f32, z: f32| Vec3::new(x, y, z);
                let paint = [M([0.03, 0.10, 0.22], PAINT), BLACK, M([0.32, 0.03, 0.03], PAINT)][k];
                for z in [-0.52f32, 0.52] {
                    let m = if fine { 18 } else { 8 };
                    for i in 0..m {
                        let t = |i: usize| i as f32 / m as f32 * std::f32::consts::TAU;
                        let w = |i: usize| q(0.345 + 0.335 * t(i).cos(), z + 0.335 * t(i).sin());
                        o.tube(w(i), w(i + 1), 0.017, 0.017, 4, BLACK);
                        if fine && i % 3 == 0 {
                            o.tube(q(0.345, z), w(i), 0.003, 0.003, 3, GREY);
                        }
                    }
                }
                let (hub, crank, seat, head, front) = (q(0.345, -0.52), q(0.29, -0.06), q(0.80, -0.20), q(0.82, 0.36), q(0.345, 0.52));
                for (a, b) in [(hub, crank), (hub, seat), (crank, seat), (seat, head), (crank, head), (head, front), (seat, seat + Vec3::Y * 0.13), (head, head + Vec3::Y * 0.15)] {
                    o.tube(a, b, 0.015, 0.015, if fine { 6 } else { 3 }, paint);
                }
                o.tube(head + Vec3::new(-0.27, 0.15, 0.03), head + Vec3::new(0.27, 0.15, 0.03), 0.013, 0.013, 5, BLACK);
                o.bx([x - 0.07, 0.925, -0.32], [x + 0.07, 0.965, -0.08], BLACK);
            }
        }
        Kind::Shelter => {
            // open to the road, glass behind and at one end, a poster at the other
            for (x, z) in [(-1.95f32, -0.72f32), (1.95, -0.72), (-1.95, 0.55), (1.95, 0.55)] {
                o.bx([x - 0.04, 0.0, z - 0.04], [x + 0.04, 2.42, z + 0.04], IRON);
            }
            o.bx([-2.15, 2.42, -0.90], [2.15, 2.52, 0.85], IRON);
            o.bx([-1.90, 0.35, -0.735], [1.90, 2.20, -0.72], M([0.10, 0.12, 0.12], GLASS));
            o.bx([-1.955, 0.35, -0.68], [-1.94, 2.20, 0.50], M([0.10, 0.12, 0.12], GLASS));
            o.bx([1.90, 0.30, -0.60], [2.02, 2.12, 0.60], M([0.85, 0.85, 0.80], PANEL));
            o.bx([-1.4, 0.45, -0.60], [1.0, 0.50, -0.25], wood);
            for x in [-1.2f32, 0.8] {
                o.bx([x, 0.0, -0.45], [x + 0.05, 0.45, -0.38], IRON);
            }
        }
        Kind::Grate => {
            let e = M([0.045, 0.040, 0.034], DULL);
            for s in [-1.0f32, 1.0] {
                o.bx([-0.62, 0.0, 0.57 * s - 0.05], [0.62, 0.012, 0.57 * s + 0.05], e);
                o.bx([0.57 * s - 0.05, 0.0, -0.62], [0.57 * s + 0.05, 0.012, 0.62], e);
            }
            o.bx([-0.55, -0.02, -0.55], [0.55, 0.004, 0.55], M([0.055, 0.042, 0.030], DULL));
            if fine {
                for k in 0..9 {
                    let x = -0.48 + k as f32 * 0.12;
                    o.bx([x - 0.018, 0.0, -0.55], [x + 0.018, 0.010, 0.55], e);
                }
            }
        }
        Kind::Meter => {
            o.tube(Vec3::ZERO, Vec3::Y * 1.15, 0.04, 0.04, n, GREY);
            o.bx([-0.16, 1.10, -0.11], [0.16, 1.62, 0.11], M([0.10, 0.13, 0.17], PAINT));
            o.bx([-0.10, 1.40, 0.108], [0.10, 1.52, 0.114], M([0.10, 0.14, 0.10], GLASS));
            o.bx([-0.16, 1.62, -0.11], [0.16, 1.90, 0.04], M([0.02, 0.08, 0.32], PAINT));
        }
        Kind::Tree0 => return tree(11, 8.2, 5.4, 2.5, lod),
        Kind::Tree1 => return tree(29, 9.6, 6.2, 2.8, lod),
        Kind::Tree2 => return tree(47, 7.0, 4.2, 2.3, lod),
        Kind::Tree3 => return tree(83, 11.0, 7.4, 2.7, lod),
    }
    o
}
// half as wide and as long as what stands there takes up on the ground
pub fn footprint(k: Kind) -> Vec2 {
    match k {
        Kind::Bench => Vec2::new(0.9, 0.3),
        Kind::Shelter => Vec2::new(2.1, 0.85),
        Kind::Cabinet => Vec2::new(0.58, 0.2),
        Kind::Bikes => Vec2::new(0.95, 0.85),
        Kind::Tree0 | Kind::Tree1 | Kind::Tree2 | Kind::Tree3 => Vec2::splat(0.15),
        Kind::Grate => Vec2::ZERO,
        Kind::Bin => Vec2::splat(0.22),
        _ => Vec2::splat(0.1),
    }
}
// the crown of a tree: how far it reaches from the trunk, from what height to what height
pub fn crown(k: Kind) -> Option<(f32, f32, f32)> {
    match k { Kind::Tree0 => Some((2.4, 2.6, 7.9)), Kind::Tree1 => Some((2.8, 2.9, 9.3)), Kind::Tree2 => Some((1.9, 2.4, 6.7)), Kind::Tree3 => Some((3.3, 2.8, 10.7)), _ => None }
}
// how high it is where one bumps into it
pub fn tall(k: Kind) -> f32 {
    match k { Kind::Bench => 0.47, Kind::Bollard | Kind::Hydrant => 0.9, Kind::Bin => 1.0, Kind::Grate => 0.0, Kind::Cabinet => 1.27, Kind::Bikes => 1.0, _ => 3.0 }
}
pub fn make() -> Kit {
    let mut kit = Kit { v: vec![], i: vec![], models: vec![] };
    for k in Kind::ALL {
        let mut lods = [(0, 0); LODS];
        lods[0] = model(*k, 0).into(&mut kit.v, &mut kit.i);
        lods[1] = model(*k, 1).into(&mut kit.v, &mut kit.i);
        lods[2] = if TREES.contains(k) { model(*k, 2).into(&mut kit.v, &mut kit.i) } else { lods[1] };
        let (a, n) = lods[1];
        let wide = kit.i[a as usize..(a + n) as usize].iter().map(|i| Vec3::from(kit.v[*i as usize].at).length()).fold(0.0, f32::max);
        let (swap, reach) = match k {
            Kind::LampTall | Kind::LampLow => (45.0, 520.0),
            Kind::SignalPost | Kind::SignalArm | Kind::WalkPost => (40.0, 320.0),
            _ if TREES.contains(k) => (45.0, 2200.0),
            Kind::Shelter => (45.0, 300.0),
            Kind::NamePost => (30.0, 130.0),
            Kind::Grate => (12.0, 60.0),
            _ => (25.0, 160.0),
        };
        kit.models.push(Model { lods, swap: [swap, swap * 3.4], reach, wide });
    }
    kit
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn models_stand_on_the_ground_and_are_whole() {
        let k = make();
        println!("{} points, {} triangles", k.v.len(), k.i.len() / 3);
        for (kind, m) in Kind::ALL.iter().zip(&k.models) {
            let p = |l: usize| k.i[m.lods[l].0 as usize..(m.lods[l].0 + m.lods[l].1) as usize].iter().map(|i| Vec3::from(k.v[*i as usize].at));
            let low = p(0).map(|p| p.y).fold(f32::MAX, f32::min);
            assert!(low.abs() < 0.03, "{kind:?} stands {low} over the ground");
            assert!(m.lods[1].1 < m.lods[0].1 || m.lods[0].1 < 750, "{kind:?}: the far shape is not simpler");
            println!("{kind:?}: {:?} triangles, {:.1} m", m.lods.map(|l| l.1 / 3), m.wide);
            // the two are as large as one another: nothing jumps when they change places
            let size = |l: usize| p(l).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p)));
            let (a, b) = (size(0), size(1));
            let most = if TREES.contains(kind) { 1.6 } else { 0.2 };
            assert!((a.0 - b.0).abs().max_element() < most && (a.1 - b.1).abs().max_element() < most, "{kind:?}: {a:?} against {b:?}");
        }
    }
}
