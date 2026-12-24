// The collar of a shirt, a blouse, a jacket or a coat. It is cut along the edge of the opening for the neck: a band that stands up round the neck,
// a fold, and a leaf that falls over it, lies on the cloth below and ends in two points in front. Every point goes along with the
// place of the trunk it lies on, between four of its points, so it stays put when the shoulders move.
use super::{ClothVertex, Garment, Neckline, TUBE};
use glam::{Mat3, Vec3};
use std::f32::consts::TAU;

// metres
#[derive(Clone, Copy)]
pub struct Cut {
    start: f32, // how far up the edge of the opening it begins
    stand: f32, // the band
    back: f32,  // how wide the leaf is at the nape, and at its points
    point: f32,
    out: f32,   // how far the points spread
    round: f32, // 0 pointed to 1 round
}
impl Garment {
    pub(super) fn collar(&self) -> Option<Cut> {
        Some(match self.name() {
            "shirt" => Cut { start: 0.018, stand: 0.030, back: 0.044, point: 0.072, out: 0.026, round: 0.0 },
            "jacket" => Cut { start: 0.030, stand: 0.026, back: 0.060, point: 0.085, out: 0.040, round: 0.15 },
            "long coat" => Cut { start: 0.030, stand: 0.028, back: 0.072, point: 0.100, out: 0.052, round: 0.0 },
            "blouse" => Cut { start: 0.040, stand: 0.012, back: 0.046, point: 0.056, out: 0.012, round: 1.0 },
            _ => return None,
        })
    }
}

const COLS: usize = 45;
const STAND: usize = 5; // rows up to and over the fold
const LEAF: usize = 6;
const ROWS: usize = STAND + LEAF;
const GAP: f32 = 0.0045; // between the leaf and the cloth it lies on

// a place on the trunk: its row and the point in the row, and how far on to the next of each
#[derive(Clone, Copy)]
struct Hold {
    row: u32,
    a: u32,
    down: f32,
    round: f32,
}
#[derive(Clone, Default)]
pub struct Collar {
    rest: Vec<Vec3>,
    rest_n: Vec<Vec3>,
    on: Vec<Hold>,
    off: Vec<Vec3>,       // where it is from there, in that place's frame
    pub(super) falls: crate::creator::rind::Net, // what of it hair falls on
    chart: Vec<[f32; 3]>, // metres to the edge of the leaf; along and across the cloth
}

// which way the upper part of the tube faces, point by point
const UPPER: usize = 28; // rows
fn trunk(x: &[Vec3]) -> Vec<Vec3> {
    let rows = (x.len() / TUBE).min(UPPER);
    (0..rows * TUBE).map(|i| {
        let (r, a) = (i / TUBE, i % TUBE);
        let round = x[r * TUBE + (a + 1) % TUBE] - x[r * TUBE + (a + TUBE - 1) % TUBE];
        let up = x[r.saturating_sub(1) * TUBE + a] - x[(r + 1).min(rows - 1) * TUBE + a];
        round.cross(up).normalize_or(Vec3::Y)
    }).collect()
}
// where a place of the tube is, and how the cloth lies there: the way round, up, out. `x`, `n`: the tube alone
fn frame(x: &[Vec3], n: &[Vec3], h: &Hold) -> (Vec3, Mat3) {
    let (row, a) = (h.row as usize * TUBE, h.a as usize);
    let (b, last) = ((a + 1) % TUBE, (a + TUBE - 1) % TUBE);
    let mix = |v: &[Vec3]| v[row + a].lerp(v[row + b], h.round).lerp(v[row + TUBE + a].lerp(v[row + TUBE + b], h.round), h.down);
    let round = (x[row + b] - x[row + last]).lerp(x[row + (b + 1) % TUBE] - x[row + a], h.round);
    let n = mix(n).normalize_or(Vec3::Y);
    let t = round.reject_from(n).normalize_or(n.any_orthonormal_vector());
    (mix(x), Mat3::from_cols(t, n.cross(t), n))
}
// which way the sheet faces, point by point: the leaf outwards, the band towards the neck
fn faces(p: &[Vec3], out: &mut Vec<Vec3>) {
    out.clear();
    out.extend((0..ROWS * COLS).map(|i| {
        let (r, c) = (i / COLS, i % COLS);
        let at = |r: usize, c: usize| p[r * COLS + c];
        let across = at(r, (c + 1).min(COLS - 1)) - at(r, c.saturating_sub(1));
        let down = at((r + 1).min(ROWS - 1), c) - at(r.saturating_sub(1), c);
        down.cross(across).normalize_or(Vec3::Y)
    }));
}

impl Collar {
    // `edge`: how high the opening is cut, by angle round the axis `mid`; `out`: how far from the axis the cloth is, by angle and height;
    // `skin`: the same of the neck
    pub(super) fn cut(cut: Cut, mid: (f32, f32), edge: &dyn Fn(f32) -> f32, out: &dyn Fn(f32, f32) -> f32, skin: &dyn Fn(f32, f32) -> f32) -> Collar {
        let place = |a: f32, r: f32, y: f32| Vec3::new(mid.0 + a.sin() * r, y, mid.1 + a.cos() * r);
        // along the edge of the opening, from the middle of the front all the way round
        const FINE: usize = 360;
        let mut way = vec![(0.0f32, 0.0f32)];
        let mut last = place(0.0, out(0.0, edge(0.0)), edge(0.0));
        for i in 1..=FINE {
            let a = i as f32 / FINE as f32 * TAU;
            let p = place(a, out(a, edge(a)), edge(a));
            way.push((way[i - 1].0 + p.distance(last), a));
            last = p;
        }
        let whole = way[FINE].0;
        let mut c = Collar { rest: vec![Vec3::ZERO; ROWS * COLS], chart: vec![[0.1, 0.0, 0.0]; ROWS * COLS], ..Default::default() };
        for col in 0..COLS {
            let at = cut.start + (whole - 2.0 * cut.start) * col as f32 / (COLS - 1) as f32;
            let i = way.partition_point(|w| w.0 < at).clamp(1, FINE);
            let ((l0, a0), (l1, a1)) = (way[i - 1], way[i]);
            let a = a0 + (a1 - a0) * ((at - l0) / (l1 - l0).max(1e-6)).clamp(0.0, 1.0);
            // how near one of the two ends in front is
            let end = (at - cut.start).min(whole - cut.start - at).max(0.0);
            let f = (1.0 - end / 0.085).max(0.0);
            let f = f * f * (3.0 - 2.0 * f);
            let away = if a < TAU * 0.5 { 1.0 } else { -1.0 };
            let (low, high) = (edge(a), cut.stand * (1.0 - 0.45 * f));
            let foot = out(a, low);
            let neck = |up: f32| (foot - 1.1 * up).max(skin(a, low + up) + 0.004);
            let ridge = (neck(high) + 0.0035, low + high + 0.0025);
            for (row, (r, y)) in [(foot - 0.001, low - 0.006), (neck(high * 0.5), low + high * 0.5), (neck(high), low + high), ridge, (ridge.0 + 0.0035, ridge.1 - 0.003)].into_iter().enumerate() {
                c.rest[row * COLS + col] = place(a, r, y);
                c.chart[row * COLS + col] = [0.1, at, -y];
            }
            // the leaf, in short steps: free where it can hang, on the cloth where that is in its way
            let rounded = (1.0 - end / 0.045).max(0.0);
            let wide = (cut.back + (cut.point - cut.back) * f) * (1.0 - cut.round * (1.0 - (1.0 - rounded * rounded).max(0.0).sqrt()));
            let (mut r, mut y) = (ridge.0 + 0.0035, ridge.1 - 0.003);
            const SHORT: usize = 8;
            let e = wide / (LEAF * SHORT) as f32;
            for row in 0..LEAF {
                for k in 0..SHORT {
                    let t = (row * SHORT + k + 1) as f32 / (LEAF * SHORT) as f32;
                    let a = a + away * cut.out * f * t / r;
                    let (free, under) = (r + 0.22 * e, out(a, y - e) + GAP);
                    if under <= free {
                        (r, y) = (free, y - e);
                    } else {
                        let steep = (under - r) / e;
                        y -= e / (1.0 + steep * steep).sqrt();
                        r = out(a, y) + GAP;
                    }
                    if k + 1 == SHORT {
                        let i = (STAND + row) * COLS + col;
                        c.rest[i] = place(a, r, y);
                        c.chart[i] = [(wide * (1.0 - t)).min(end), at, wide * t];
                    }
                }
            }
        }
        faces(&c.rest, &mut c.rest_n);
        c.falls = crate::creator::rind::Net::new(&c.rest, Collar::tri());
        c
    }
    // `x`: the trunk as it is cut
    pub(super) fn pin(&mut self, mid: (f32, f32), x: &[Vec3]) {
        let (rows, n) = ((x.len() / TUBE).min(UPPER), trunk(x));
        self.on = self.rest.iter().map(|p| {
            let f = ((p.x - mid.0).atan2(p.z - mid.1) / TAU).rem_euclid(1.0) * TUBE as f32;
            let (a, round) = (f as usize % TUBE, f.fract());
            let high = |r: usize| x[r * TUBE + a].y * (1.0 - round) + x[r * TUBE + (a + 1) % TUBE].y * round;
            let row = (0..rows - 2).find(|r| high(r + 1) <= p.y).unwrap_or(rows - 2);
            let down = ((high(row) - p.y) / (high(row) - high(row + 1)).max(1e-5)).clamp(0.0, 1.0);
            Hold { row: row as u32, a: a as u32, down, round }
        }).collect();
        self.off = self.rest.iter().zip(&self.on).map(|(p, h)| { let (at, m) = frame(x, &n, h); m.transpose() * (*p - at) }).collect();
    }
    // The collar where the cloth is now. `over`: the opening of what is worn over it, and z of its axis: under that it lies flat
    // its two sides as triangles, for a list of points that holds only it
    fn tri() -> impl Iterator<Item = [u32; 3]> {
        let c = COLS as u32;
        (0..(ROWS as u32 - 1) * c).filter(move |i| i % c != c - 1).flat_map(move |i| [[i, i + 1, i + c], [i + 1, i + c + 1, i + c]])
    }
    // where it is now, on the trunk of its top
    pub(super) fn now(&self, x: &[Vec3], over: Option<(Neckline, f32)>) -> Vec<Vec3> {
        let n = trunk(x);
        self.on.iter().zip(&self.off).zip(&self.rest).map(|((h, off), rest)| {
            let (at, m) = frame(x, &n, h);
            let mut off = *off;
            if let Some((line, z)) = over {
                let deep = ((line.at(rest.x, rest.z > z) + 0.004 - rest.y) / 0.012).clamp(0.0, 1.0);
                off.z += (off.z.min(0.0005) - off.z) * deep;
            }
            at + m * off
        }).collect()
    }
    pub(super) fn show(&self, g: &Garment, x: &[Vec3], over: Option<(Neckline, f32)>, v: &mut Vec<ClothVertex>, ix: &mut Vec<u32>) {
        let now = self.now(x, over);
        let mut out = Vec::new();
        faces(&now, &mut out);
        let (from, c, t, d) = (v.len() as u32, g.colour(), g.accent(), &g.design);
        let (print, repeat) = ((d[6] * 5.0).round(), 0.014 + d[7] * 0.12);
        for i in 0..now.len() {
            let (p, q, b, m, [edge, along, down]) = (now[i], out[i], self.rest[i], self.rest_n[i], self.chart[i]);
            v.push([
                p.x, p.y, p.z, q.x, q.y, q.z, b.x, b.y, b.z, m.x, m.y, m.z, c.x, c.y, c.z, edge, 0.0, 0.5, 0.0, t.x, t.y, t.z, g.cloth() as f32,
                print, repeat, d[8], 0.0, d[13], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, along, down, 1.0,
            ]);
        }
        for r in 0..ROWS as u32 - 1 {
            for c in 0..COLS as u32 - 1 {
                let i = from + r * COLS as u32 + c;
                let k = i + COLS as u32;
                ix.extend([k, k + 1, i + 1, k, i + 1, i]);
            }
        }
    }
}
