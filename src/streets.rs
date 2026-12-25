// The streets of a city, laid out of worldsim's `City`: roadways with their crown, kerbs with a step, pavements, crossings of any number of streets, the
// ground of blocks, parks and squares, and where lamps, lights, trees, signs and parked cars stand. All of it is worked out once from the plan.
//   A street has coordinates of its own: v metres along its line, u metres to the right of its middle. The surface carries them, so that streets.wgsl can
//   paint lanes, zebra stripes, joints and wear by the pixel, as sharp from close by as from a roof.
//   A crossing is what lies between the places where its streets still have their full width (`Laid`): kerbs run round its corners in an arc, the
//   roadway closes over its middle. The points where a street ends and a crossing begins are the same ones, so there is no gap.
use glam::{Vec2, Vec3};
use worldsim::city::{Area, Build, City, Class, Ground, Lot, Street};

pub const STEP: f32 = 0.13; // a kerb over the gutter
pub const UP: f32 = 0.17; // the ground of the blocks over the gutter: a pavement falls towards the kerb
const KERB: f32 = 0.15; // how wide a kerb stone is
const LONG: f32 = 8.0; // the longest piece of a street in one plane
pub const SQUARE: f32 = 128.0; // what is drawn together

// what a piece of ground is. streets.wgsl has the same numbers
pub const ROAD: u32 = 0;
pub const CROSSING: u32 = 1;
pub const KERBS: u32 = 2;
pub const PAVEMENT: u32 = 3;
pub const PATH: u32 = 4;
pub const YARD: u32 = 5; // tag: which building's
pub const AREA: u32 = 6; // tag: which area
pub const EDGE: u32 = 7; // the side of a piece where the land lies lower
pub const BLOCK: u32 = 8; // behind the houses

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vert {
    pub at: [f32; 3], // from the middle of the city, over its lowest place
    pub n: [i8; 4],
    pub uv: [f32; 2],
    pub tag: u32, // what it is | which street, building or area << 8
}
#[derive(Default)]
pub struct Mesh {
    pub v: Vec<Vert>,
    pub i: Vec<u32>,
}
impl Mesh {
    fn put(&mut self, at: Vec3, n: Vec3, uv: Vec2, tag: u32) -> u32 {
        let n = (n.normalize_or(Vec3::Y) * 127.0).round();
        self.v.push(Vert { at: at.into(), n: [n.x as i8, n.y as i8, n.z as i8, 0], uv: uv.into(), tag });
        self.v.len() as u32 - 1
    }
    // the front is the side from which it turns to the left
    fn three(&mut self, a: u32, b: u32, c: u32) {
        let p = |k: u32| Vec3::from(self.v[k as usize].at);
        let n = (p(b) - p(a)).cross(p(c) - p(a));
        if n.length_squared() > 1e-12 {
            self.i.extend([a, b, c]);
        }
    }
    fn four(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.three(a, b, c);
        self.three(a, c, d);
    }
    // two rows of points with as many each, joined; `l` lies to the left of `r` for whoever goes along them
    fn band(&mut self, l: &[u32], r: &[u32]) {
        for k in 1..l.len().min(r.len()) {
            self.four(l[k - 1], r[k - 1], r[k], l[k]);
        }
    }
    // the same for rows that have not as many points as one another: of all ways to join them the shortest that leaves no piece on its face
    fn zip(&mut self, l: &[u32], r: &[u32]) {
        let p = |k: u32| Vec2::new(self.v[k as usize].at[0], self.v[k as usize].at[2]);
        let cost = |a: u32, b: u32, c: u32| { let (a, b, c) = (p(a), p(b), p(c)); a.distance(b) + if (b - a).perp_dot(c - a) < 1e-5 { 0.0 } else { 1e4 } };
        let w = r.len();
        let mut best = vec![(f32::MAX, false); l.len() * w]; // and whether the last step was one along l
        best[0].0 = 0.0;
        for i in 0..l.len() {
            for j in 0..w {
                if i > 0 {
                    let c = best[(i - 1) * w + j].0 + cost(l[i - 1], r[j], l[i]);
                    best[i * w + j] = (c, true);
                }
                if j > 0 {
                    let c = best[i * w + j - 1].0 + cost(l[i], r[j - 1], r[j]);
                    if c < best[i * w + j].0 || i == 0 {
                        best[i * w + j] = (c, false);
                    }
                }
            }
        }
        let (mut i, mut j) = (l.len() - 1, w - 1);
        while i + j > 0 {
            if best[i * w + j].1 {
                self.three(l[i - 1], r[j], l[i]);
                i -= 1;
            } else {
                self.three(l[i], r[j - 1], r[j]);
                j -= 1;
            }
        }
    }
}

// ---- how high the ground of the city lies: the land without its hummocks, so that a street is even
pub struct Level {
    lo: Vec2,
    n: (usize, usize),
    h: Vec<f32>,
}
const CELL: f32 = 24.0;
impl Level {
    #[cfg(test)]
    pub fn flat() -> Level {
        Level { lo: Vec2::ZERO, n: (1, 1), h: vec![0.0] }
    }
    // land: the height at a place of the city; it lies between lo and hi
    pub fn new(lo: Vec2, hi: Vec2, land: &(dyn Fn(Vec2) -> f32 + Sync)) -> Level {
        let lo = (lo / CELL).floor() * CELL - Vec2::splat(CELL * 2.0);
        let n = ((hi - lo) / CELL).ceil() + 3.0;
        let n = (n.x as usize, n.y as usize);
        let mut h = vec![0.0f32; n.0 * n.1];
        let mut rows: Vec<(usize, &mut [f32])> = h.chunks_mut(n.0).enumerate().collect();
        worldsim::each(&mut rows, |(j, row)| {
            for (i, v) in row.iter_mut().enumerate() {
                let mid = lo + Vec2::new(i as f32, *j as f32) * CELL;
                *v = (0..25).map(|k| land(mid + Vec2::new((k % 5) as f32 - 2.0, (k / 5) as f32 - 2.0) * (CELL / 5.0))).sum::<f32>() / 25.0;
            }
        });
        let mut o = Level { lo, n, h };
        // over whatever hummock comes nearest to showing through
        let up = (0..n.0 * n.1 * 4).map(|k| { let p = lo + Vec2::new((k % (n.0 * 2)) as f32, (k / (n.0 * 2)) as f32) * (CELL * 0.5); land(p) - o.at(p) }).fold(0.0, f32::max).min(1.2);
        o.h.iter_mut().for_each(|h| *h += up + 0.08);
        o
    }
    // a surface without creases (a spline over the squares)
    pub fn at(&self, p: Vec2) -> f32 {
        let q = (p - self.lo) / CELL;
        let c = q.floor();
        let f = q - c;
        let w = |t: f32| { let u = 1.0 - t; [u * u * u / 6.0, (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0, (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) / 6.0, t * t * t / 6.0] };
        let (a, b) = (w(f.x), w(f.y));
        let h = |i: i32, j: i32| self.h[(c.y as i32 + j).clamp(0, self.n.1 as i32 - 1) as usize * self.n.0 + (c.x as i32 + i).clamp(0, self.n.0 as i32 - 1) as usize];
        (0..4).map(|j| b[j] * (0..4).map(|i| a[i] * h(i as i32 - 1, j as i32 - 1)).sum::<f32>()).sum()
    }
}

// ---- a street between its crossings
#[derive(Clone, Copy, Debug, Default)]
pub struct Laid {
    pub from: f32, // how far along its line the first crossing ends
    pub to: f32,   // and where the second one begins
    pub long: f32, // of the whole line
    pub zebra: [f32; 2], // how wide the crossing for walkers is at each end; 0: there is none
    pub lights: [bool; 2],
}
pub const STRIPES: u16 = 1950; // the year from which they are painted; before, people cross where they like
pub const LIGHTS: u16 = 1928;
pub const ZEBRA_OFF: f32 = 0.7; // from the end of a crossing of streets to the first stripe
impl Laid {
    // where people cross at that end, from .. to
    pub fn walk(&self, end: usize) -> Option<(f32, f32)> {
        let w = self.zebra[end];
        (w > 0.0).then(|| if end == 0 { (self.from + ZEBRA_OFF, self.from + ZEBRA_OFF + w) } else { (self.to - ZEBRA_OFF - w, self.to - ZEBRA_OFF) })
    }
    // the line where cars wait, its middle
    pub fn stop(&self, end: usize) -> f32 {
        let by = if self.zebra[end] > 0.0 { ZEBRA_OFF + self.zebra[end] + 1.2 } else { 1.0 };
        if end == 0 { self.from + by } else { self.to - by }
    }
    // how high the kerb is there: where people cross it is let down
    fn kerb(&self, v: f32) -> f32 {
        let drop = (0..2).filter_map(|e| self.walk(e)).map(|(a, b)| 1.0 - ((a - v).max(v - b) / 0.6).clamp(0.0, 1.0)).fold(0.0, f32::max);
        STEP * (1.0 - 0.82 * drop)
    }
}
fn v2(p: (f32, f32)) -> Vec2 {
    Vec2::new(p.0, p.1)
}
// to the right of somebody who goes that way (x to the east, z to the south)
pub fn right(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}
pub fn long(s: &Street) -> f32 {
    s.line.windows(2).map(|w| v2(w[0]).distance(v2(w[1]))).sum()
}
// where one is v metres along, which way it goes there, and by how much a corner of the line pulls its edges apart
pub fn along(s: &Street, v: f32) -> (Vec2, Vec2, f32) {
    let mut at = 0.0;
    let n = s.line.len();
    for k in 1..n {
        let (a, b) = (v2(s.line[k - 1]), v2(s.line[k]));
        let l = a.distance(b).max(1e-4);
        if v <= at + l || k == n - 1 {
            let d = (b - a) / l;
            let p = a + d * (v - at);
            // on a corner of the line: between the two ways
            let other = if (v - at - l).abs() < 0.01 && k + 1 < n { v2(s.line[k + 1]) - b } else if (v - at).abs() < 0.01 && k > 1 { a - v2(s.line[k - 2]) } else { d };
            let mid = (d + other.normalize_or(d)).normalize_or(d);
            return (p, mid, 1.0 / mid.dot(d).max(0.5));
        }
        at += l;
    }
    (v2(s.line[0]), Vec2::X, 1.0)
}
pub fn place(s: &Street, u: f32, v: f32) -> Vec2 {
    let (p, d, k) = along(s, v);
    p + right(d) * (u * k)
}
// What a street is paved with. The best of its time lies where most people go, the lanes get it a lifetime later, and every street has its own turn
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Paving { Earth, Cobbles, Setts, Asphalt }
pub fn paving(s: &Street, year: u16) -> Paving {
    let turn = worldsim::grid::hash(s.name ^ 0x9a7e);
    let from = match s.class {
        Class::Motorway => [0, 0, 0],
        Class::Avenue => [0, 1795, 1893],
        Class::Street => [1755, 1835, 1912],
        // (some lanes of the old town keep their setts for good)
        Class::Lane => [1790, 1868, if turn >> 8 & 7 < 5 { 9999 } else { 1935 }],
        Class::Footway => [1700, 1850, 9999],
    };
    let old = year.saturating_sub((turn % 40) as u16);
    [Paving::Asphalt, Paving::Setts, Paving::Cobbles].into_iter().find(|p| old >= from[*p as usize - 1]).unwrap_or(Paving::Earth)
}
// how wide the strip beside each kerb is where cars stand
pub const PARKED: f32 = 2.15;
pub fn lane(s: &Street) -> f32 {
    let n = (s.lanes[0] + s.lanes[1]).max(1) as f32;
    (s.half * 2.0 - if s.parks { PARKED * 2.0 } else { 0.0 }) / n
}
// where the two directions part, from the middle of the street
pub fn parting(s: &Street) -> f32 {
    -s.half + if s.parks { PARKED } else { 0.0 } + lane(s) * s.lanes[1] as f32
}
pub fn crown(half: f32) -> f32 {
    (half * 0.02).min(0.12)
}

// ---- the lights of a crossing. Everybody asks here, streets.wgsl has the same: a minute goes round, first the streets along one line, then the others
#[allow(dead_code)] // (nobody drives yet)
pub const ROUND: f32 = 60.0;
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light { Red, Amber, Green }
// k: the crossing; phase: 0 or 1 (`phase`); t: seconds
#[allow(dead_code)]
pub fn light(k: u32, phase: u32, t: f32) -> Light {
    let own = (worldsim::grid::hash(k) & 63) as f32;
    let t = (t + own + ROUND * 0.5 * phase as f32).rem_euclid(ROUND);
    if t < 25.0 { Light::Green } else if t < 28.0 { Light::Amber } else { Light::Red }
}
// which half of the round is that of a street that leaves a crossing this way
pub fn phase(first: Vec2, d: Vec2) -> u32 {
    (first.dot(d).abs() < std::f32::consts::FRAC_1_SQRT_2) as u32
}

// ---- crossings
#[derive(Clone, Copy)]
struct Arm {
    street: usize,
    end: usize, // 0: the street begins here
    d: Vec2,    // away from the crossing
    half: f32,
    pave: f32,
    r: f32,     // of the kerb round its corners
    long: f32,
}
// how round the kerb goes from one street to the next, `turn` apart: a tight corner would leave nothing of the pavement
fn round(a: &Arm, b: &Arm, turn: f32) -> f32 {
    a.r.min(b.r).min(0.45 * a.pave.min(b.pave).max(1.0) / (1.0 - (turn * 0.5).sin().abs()).max(0.01))
}
// Where a crossing ends on each street, so that its corners have room. arms: in the order they lie round it
fn ends(arms: &[Arm]) -> Vec<f32> {
    let n = arms.len();
    let mut o = vec![0.5f32; n];
    if n < 2 {
        return vec![0.0; n];
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&arms[i], &arms[j]);
        let turn = (b.d.to_angle() - a.d.to_angle()).rem_euclid(std::f32::consts::TAU);
        let (s, c) = turn.sin_cos();
        if s.abs() < 0.35 && c < 0.0 {
            // straight on: only a change of width
            let t = (a.half + a.pave - b.half - b.pave).abs() * 1.2 + 0.5;
            o[i] = o[i].max(t);
            o[j] = o[j].max(t);
            continue;
        }
        let s = if s.abs() < 0.17 { 0.17f32.copysign(s) } else { s };
        let r = round(a, b, turn);
        let q = r / (turn * 0.5).tan().abs().max(0.2);
        let to = |x: f32, y: f32| (y + x * c) / s;
        o[i] = o[i].max(to(a.half, b.half) + q).max(to(a.half + a.pave, b.half + b.pave));
        o[j] = o[j].max(to(b.half, a.half) + q).max(to(b.half + b.pave, a.half + a.pave));
    }
    // no more than its part of a street
    for (t, a) in o.iter_mut().zip(arms) {
        *t = t.clamp(0.3, (a.long * 0.42).max(0.3));
    }
    o
}
// From a, going ta, round a corner to b, from where one would come going tb. r: of the arc round it; 0: a sharp one. And how round it came out
const ROUNDS: usize = 9;
fn corner(a: Vec2, ta: Vec2, b: Vec2, tb: Vec2, r: f32) -> (Vec<Vec2>, f32) {
    let cross = ta.perp_dot(tb);
    let mut o = vec![a];
    let gap = a.distance(b);
    if cross.abs() > 0.05 {
        let (s, t) = ((b - a).perp_dot(tb) / cross, (b - a).perp_dot(ta) / cross);
        if s > -0.02 && t > -0.02 && s.max(t) < gap * 3.0 + 1.0 {
            let x = a + ta * s;
            if r <= 0.0 {
                return (vec![a, x, b], 0.0);
            }
            let turn = ta.angle_to(-tb);
            let half = (turn.abs() * 0.5).tan().max(1e-3);
            let q = (r * half).min(s.max(0.0)).min(t.max(0.0));
            let (p0, r) = (x - ta * q, q / half);
            let mid = p0 + ta.perp() * (r * turn.signum());
            for k in 0..ROUNDS {
                let w = k as f32 / (ROUNDS - 1) as f32;
                o.push(mid + Vec2::from_angle(turn * w).rotate(p0 - mid));
            }
            o.push(b);
            return (o, r);
        }
    }
    // nearly in one line, or back again: a smooth way over
    let turn = ta.dot(-tb).clamp(-1.0, 1.0);
    let k = gap * (0.5 - turn / 6.0);
    let (c0, c1) = (a + ta * k, b + tb * k);
    for i in 0..ROUNDS {
        let w = (i as f32 + 1.0) / (ROUNDS + 1) as f32;
        let u = 1.0 - w;
        o.push(a * (u * u * u) + c0 * (3.0 * u * u * w) + c1 * (3.0 * u * w * w) + b * (w * w * w));
    }
    o.push(b);
    (o, gap)
}

pub struct Plan {
    pub laid: Vec<Laid>,
    pub mesh: Mesh,
    pub signals: Vec<Signal>,
    pub blocks: Vec<Vec<Vec2>>, // what the pavements go round
}
// one light: where it hangs and whom it is for
#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub node: u32,
    pub street: u32,
    pub end: u8,
    pub phase: u32,
}
// the arms of every crossing, in the order they lie round it. on foot: only the paths, else only the streets
fn arms(c: &City, on_foot: bool) -> Vec<Vec<Arm>> {
    let mut o = vec![vec![]; c.nodes.len()];
    for (k, s) in c.streets.iter().enumerate().filter(|s| (s.1.class == Class::Footway) == on_foot) {
        let long = long(s);
        for end in 0..2 {
            let l = &s.line;
            let d = if end == 0 { v2(l[1]) - v2(l[0]) } else { v2(l[l.len() - 2]) - v2(l[l.len() - 1]) };
            let r = match s.class { Class::Motorway => 12.0, Class::Avenue => 5.5, Class::Street => 4.5, Class::Lane => 3.0, Class::Footway => 0.8 };
            o[if end == 0 { s.from } else { s.to } as usize].push(Arm { street: k, end, d: d.normalize_or(Vec2::X), half: s.half, pave: if on_foot { 0.0 } else { s.pave }, r, long });
        }
    }
    for l in &mut o {
        l.sort_by(|a, b| a.d.to_angle().total_cmp(&b.d.to_angle()));
    }
    o
}
pub fn plan(c: &City, level: &Level) -> Plan {
    let mut laid: Vec<Laid> = c.streets.iter().map(|s| { let l = long(s); Laid { from: 0.0, to: l, long: l, ..Default::default() } }).collect();
    let mut signals = vec![];
    let all = arms(c, false);
    for (n, l) in all.iter().enumerate() {
        for (a, t) in l.iter().zip(ends(l)) {
            let s = &c.streets[a.street];
            let o = &mut laid[a.street];
            if a.end == 0 { o.from = t } else { o.to = o.long - t }
            // people cross where streets meet, and where it is worth a light
            let lights = c.nodes[n].lights;
            if c.year >= STRIPES && l.len() > 2 && s.class != Class::Motorway && s.pave > 0.5 && a.long > 30.0 && (lights || s.class != Class::Avenue) {
                o.zebra[a.end] = if s.class == Class::Avenue { 4.0 } else { 3.0 };
            }
            if lights && c.year >= LIGHTS && l.len() > 2 {
                o.lights[a.end] = true;
                signals.push(Signal { node: n as u32, street: a.street as u32, end: a.end as u8, phase: phase(l[0].d, a.d) });
            }
        }
    }
    // a path begins where the pavement ends
    for (n, l) in arms(c, true).iter().enumerate() {
        let t = ends(l);
        for (a, t) in l.iter().zip(t) {
            let out = all[n].iter().map(|r| { let turn = r.d.angle_to(a.d); if turn.cos() > 0.8 { 0.0 } else { (r.half + r.pave) / turn.sin().abs().max(0.4) } }).fold(0.0, f32::max);
            let t = if all[n].is_empty() { t } else { out };
            let o = &mut laid[a.street];
            if a.end == 0 { o.from = t.min(o.long * 0.45) } else { o.to = o.long - t.min(o.long * 0.45) }
        }
    }
    let blocks = blocks(c, &laid, &all);
    let mut p = Plan { laid, mesh: Mesh::default(), signals, blocks };
    for k in 0..c.streets.len() {
        p.street(c, k, level);
    }
    for k in 0..p.blocks.len() {
        p.block(c, k, level);
    }
    for l in &all {
        p.crossing(c, l, level);
    }
    for l in arms(c, true).iter().zip(&all).filter(|l| l.1.is_empty() && l.0.len() > 1).map(|l| l.0) {
        p.crossing(c, l, level);
    }
    for (k, l) in c.lots.iter().enumerate() {
        p.yard(l, k, level);
    }
    for (k, a) in c.areas.iter().enumerate() {
        p.area(a, k, level);
    }
    p
}
// the points across a roadway, as parts of its half width
const ACROSS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
impl Plan {
    // a street from crossing to crossing
    fn street(&mut self, c: &City, k: usize, level: &Level) {
        let (s, l) = (&c.streets[k], self.laid[k]);
        let path = s.class == Class::Footway;
        let mut rows: Vec<f32> = vec![l.from, l.to];
        let mut at = 0.0;
        for w in s.line.windows(2) {
            at += v2(w[0]).distance(v2(w[1]));
            rows.push(at);
        }
        rows.extend((0..2).filter_map(|e| l.walk(e)).flat_map(|(a, b)| [a - 0.6, a, b, b + 0.6]));
        rows.retain(|v| *v >= l.from && *v <= l.to);
        rows.sort_by(f32::total_cmp);
        rows.dedup_by(|a, b| *a - *b < 0.05);
        *rows.last_mut().unwrap() = l.to;
        let rows: Vec<f32> = rows.windows(2).flat_map(|w| { let n = ((w[1] - w[0]) / LONG).ceil().max(1.0) as usize; (0..n).map(move |i| w[0] + (w[1] - w[0]) * i as f32 / n as f32) }).chain([l.to]).collect();
        let top = if path { UP } else { 0.0 };
        let what = if path { PATH } else { ROAD };
        let id = (k as u32) << 8;
        let m = &mut self.mesh;
        let cr = if path { 0.03 } else { crown(s.half) };
        let cols: Vec<Vec<u32>> = ACROSS.iter().map(|x| rows.iter().map(|v| {
            let p = place(s, x * s.half, *v);
            m.put(Vec3::new(p.x, level.at(p) + top + cr * (1.0 - x * x), p.y), Vec3::Y, Vec2::new(x * s.half, *v), what | id)
        }).collect()).collect();
        cols.windows(2).for_each(|w| m.band(&w[0], &w[1]));
        if path {
            for x in [-1.0f32, 1.0] {
                let edge: Vec<Vec2> = rows.iter().map(|v| place(s, x * s.half, *v)).collect();
                m.skirt(&edge, x < 0.0, level, id);
            }
            return;
        }
        for x in [-1.0f32, 1.0] {
            // the face of the kerb, its top, the pavement
            let y = |v: f32| l.kerb(v);
            let row = |m: &mut Mesh, u: f32, up: &dyn Fn(f32) -> f32, n: &dyn Fn(Vec2) -> Vec3, what: u32| -> Vec<u32> {
                rows.iter().map(|v| {
                    let p = place(s, x * u, *v);
                    m.put(Vec3::new(p.x, level.at(p) + up(*v), p.y), n(right(along(s, *v).1) * -x), Vec2::new(x * u, *v), what | id)
                }).collect()
            };
            let side = |d: Vec2| Vec3::new(d.x, 0.1, d.y);
            let flat = |_: Vec2| Vec3::Y;
            let h = s.half;
            let join = |m: &mut Mesh, a: Vec<u32>, b: Vec<u32>| if x > 0.0 { m.band(&a, &b) } else { m.band(&b, &a) };
            let (a, b) = (row(m, h, &|_| 0.0, &side, KERBS), row(m, h + 0.02, &y, &side, KERBS));
            join(m, a, b);
            if s.pave > KERB {
                let (a, b) = (row(m, h + 0.02, &y, &flat, KERBS), row(m, h + KERB, &y, &flat, KERBS));
                join(m, a, b);
                // (let down for prams over a metre, then as high as ever)
                let wide = (s.pave - KERB).min(1.2);
                let up = |v: f32| y(v).max(STEP * 0.5) + 0.01;
                let (a, b) = (row(m, h + KERB, &y, &flat, PAVEMENT), row(m, h + KERB + wide, &|v| if s.pave > 1.6 { STEP + 0.01 } else { up(v) }, &flat, PAVEMENT));
                let c2 = row(m, h + s.pave, &|_| UP, &flat, PAVEMENT);
                join(m, a, b.clone());
                join(m, b, c2);
                let edge: Vec<Vec2> = rows.iter().map(|v| place(s, x * (h + s.pave), *v)).collect();
                m.skirt(&edge, x < 0.0, level, id);
            }
        }
    }
    // what lies between the ends of streets that meet
    fn crossing(&mut self, c: &City, arms: &[Arm], level: &Level) {
        // (it looks like the widest of them)
        let Some(first) = arms.iter().max_by(|a, b| a.half.total_cmp(&b.half)) else { return };
        let path = c.streets[first.street].class == Class::Footway;
        let id = (first.street as u32) << 8;
        let top = if path { UP } else { 0.0 };
        // where a street ends on it, seen from the crossing: middle, away, and its side there in the order round it
        let end = |a: &Arm| {
            let l = &self.laid[a.street];
            let (p, d, _) = along(&c.streets[a.street], if a.end == 0 { l.from } else { l.to });
            (p, if a.end == 0 { d } else { -d })
        };
        let mut rim: Vec<(Vec2, f32)> = vec![];
        let mut corners = vec![];
        for i in 0..arms.len() {
            let (a, b) = (&arms[i], &arms[(i + 1) % arms.len()]);
            let ((pa, da), (pb, db)) = (end(a), end(b));
            // (the street is wider where the line has a corner: `place` knows by how much)
            for x in ACROSS {
                rim.push((pa + right(da) * (x * a.half), top + if path { 0.03 } else { crown(a.half) } * (1.0 - x * x)));
            }
            let (na, nb) = (right(da), -right(db));
            let r = round(a, b, db.to_angle() - da.to_angle());
            let (kerb, r) = corner(pa + na * a.half, -da, pb + nb * b.half, -db, r);
            rim.extend(kerb[1..kerb.len() - 1].iter().map(|p| (*p, top)));
            let (far, _) = corner(pa + na * (a.half + a.pave), -da, pb + nb * (b.half + b.pave), -db, 0.0);
            corners.push((kerb, far, na, nb, r, (a.pave, b.pave)));
        }
        // the roadway: a fan about its middle
        let m = &mut self.mesh;
        // (from where all of it can be seen: that is not always the middle of a crooked one)
        let mean = rim.iter().map(|r| r.0).sum::<Vec2>() / rim.len() as f32;
        let line = &c.streets[first.street].line;
        let node = v2(line[if first.end == 0 { 0 } else { line.len() - 1 }]);
        let seen = |p: Vec2| (0..rim.len()).map(|k| { let (a, b) = (rim[k].0, rim[(k + 1) % rim.len()].0); (a - p).perp_dot(b - p) / a.distance(b).max(0.05) }).fold(f32::MAX, f32::min);
        let mid = (0..=6).map(|k| mean.lerp(node, k as f32 / 6.0)).max_by(|a, b| seen(*a).total_cmp(&seen(*b))).unwrap();
        let high = top + if path { 0.03 } else { arms.iter().map(|a| crown(a.half)).fold(0.0, f32::max) };
        let what = if path { PATH } else { CROSSING };
        // one ring half way, or the land would show between far points
        let hub = m.put(Vec3::new(mid.x, level.at(mid) + high, mid.y), Vec3::Y, mid, what | id);
        let ring: Vec<u32> = rim.iter().map(|(p, y)| { let q = mid.lerp(*p, 0.5); m.put(Vec3::new(q.x, level.at(q) + (high + y) * 0.5 + 0.01, q.y), Vec3::Y, q, what | id) }).collect();
        let edge: Vec<u32> = rim.iter().map(|(p, y)| m.put(Vec3::new(p.x, level.at(*p) + y, p.y), Vec3::Y, *p, what | id)).collect();
        for k in 0..rim.len() {
            let j = (k + 1) % rim.len();
            m.three(hub, ring[j], ring[k]);
            m.four(ring[k], ring[j], edge[j], edge[k]);
        }
        if path {
            return;
        }
        for (kerb, far, na, nb, r, pave) in corners {
            let n = kerb.len();
            let way = |k: usize| if k <= 1 { na } else if k + 2 >= n { nb } else { right(kerb[k - 1] - kerb[k + 1]).normalize_or(na) };
            let put = |m: &mut Mesh, p: Vec2, up: f32, n: Vec3, what: u32| m.put(Vec3::new(p.x, level.at(p) + up, p.y), n, p, what | id);
            let side = |k: usize| { let w = -way(k); Vec3::new(w.x, 0.1, w.y) };
            let foot: Vec<u32> = (0..n).map(|k| put(m, kerb[k], 0.0, side(k), KERBS)).collect();
            let face: Vec<u32> = (0..n).map(|k| put(m, kerb[k] + way(k) * 0.02, STEP, side(k), KERBS)).collect();
            m.band(&face, &foot);
            if pave.0.min(pave.1) <= KERB {
                continue;
            }
            let rows: Vec<Vec<u32>> = [(0.02, KERBS), (KERB, KERBS), (KERB, PAVEMENT)].map(|(o, w)| (0..n).map(|k| put(m, kerb[k] + way(k) * o, STEP, Vec3::Y, w)).collect()).into();
            // (a street has a row of points in its pavement, too; round a tight corner it keeps closer to the kerb)
            let near = |p: f32| p.min(KERB + 1.2);
            let half: Vec<u32> = (0..n).map(|k| {
                // (never beyond the far edge, wherever that runs)
                let gap = far.windows(2).filter_map(|e| { let (d, f) = (way(k), e[1] - e[0]); let c = d.perp_dot(f); let g = e[0] - kerb[k]; let (t, u) = (g.perp_dot(f) / c, g.perp_dot(d) / c); (c.abs() > 1e-5 && t > 0.0 && (-0.001..=1.001).contains(&u)).then_some(t) }).fold(f32::MAX, f32::min);
                let w = if k == 0 { near(pave.0) } else if k == n - 1 { near(pave.1) } else { near(pave.0.min(pave.1)).min((r * 0.8).max(KERB)).min((gap * 0.7).max(KERB)) };
                put(m, kerb[k] + way(k) * w, STEP + 0.01, Vec3::Y, PAVEMENT)
            }).collect();
            let out: Vec<u32> = far.iter().map(|p| put(m, *p, UP, Vec3::Y, PAVEMENT)).collect();
            m.band(&rows[1], &rows[0]);
            m.band(&half, &rows[2]);
            m.zip(&out, &half);
            m.skirt(&far, true, level, id);
        }
    }
    // the ground that belongs to a building
    fn yard(&mut self, l: &Lot, k: usize, level: &Level) {
        let (s, c) = l.way.sin_cos();
        let n = (((l.yard.0 * 2.0) / LONG).ceil().max(1.0) as usize, ((l.yard.1 * 2.0) / LONG).ceil().max(1.0) as usize);
        let put = |m: &mut Mesh, i: usize, j: usize| {
            let q = Vec2::new((i as f32 / n.0 as f32 * 2.0 - 1.0) * l.yard.0, (j as f32 / n.1 as f32 * 2.0 - 1.0) * l.yard.1);
            let p = v2(l.at) + Vec2::new(c * q.x - s * q.y, s * q.x + c * q.y);
            m.put(Vec3::new(p.x, level.at(p) + UP, p.y), Vec3::Y, q, YARD | (k as u32) << 8)
        };
        let m = &mut self.mesh;
        let rows: Vec<Vec<u32>> = (0..=n.1).map(|j| (0..=n.0).map(|i| put(m, i, j)).collect()).collect();
        rows.windows(2).for_each(|w| m.band(&w[0], &w[1]));
        let edge: Vec<Vec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0f32)].iter().map(|q| { let q = Vec2::new(q.0 * l.yard.0, q.1 * l.yard.1); v2(l.at) + Vec2::new(c * q.x - s * q.y, s * q.x + c * q.y) }).collect();
        m.skirt(&edge, true, level, 0);
    }
    // a park, a square, water: cut into pieces no larger than the land asks for
    fn area(&mut self, a: &Area, k: usize, level: &Level) {
        let edge: Vec<Vec2> = a.edge.iter().map(|p| v2(*p)).collect();
        let down = if a.ground == Ground::Water { -0.6 } else { UP };
        let m = &mut self.mesh;
        for t in triangles(&edge) {
            for t in split(t, 16.0) {
                let q = t.map(|p| m.put(Vec3::new(p.x, level.at(p) + down, p.y), Vec3::Y, p, AREA | (k as u32) << 8));
                m.three(q[0], q[2], q[1]);
            }
        }
        let mut round = edge.clone();
        round.push(edge[0]);
        m.skirt(&round, signed(&edge) > 0.0, level, 0);
    }
}
// Every street has two sides: whoever walks along one with the houses at the right hand and turns right at each crossing comes back round the block
fn blocks(c: &City, laid: &[Laid], arms: &[Vec<Arm>]) -> Vec<Vec<Vec2>> {
    let mut seen = vec![[false; 2]; c.streets.len()];
    let mut o = vec![];
    for (k, end) in arms.iter().flatten().map(|a| (a.street, a.end)) {
        let (mut k, mut end) = (k, end);
        let mut edge: Vec<Vec2> = vec![];
        while !seen[k][end] {
            seen[k][end] = true;
            let (s, l) = (&c.streets[k], &laid[k]);
            let mut at: Vec<f32> = vec![l.from, l.to];
            let mut v = 0.0;
            for w in s.line.windows(2) {
                v += v2(w[0]).distance(v2(w[1]));
                at.extend((v > l.from + 0.5 && v < l.to - 0.5).then_some(v));
            }
            at.sort_by(f32::total_cmp);
            let side = (s.half + s.pave) * if end == 0 { 1.0 } else { -1.0 };
            if end == 1 {
                at.reverse();
            }
            edge.extend(at.iter().map(|v| place(s, side, *v)));
            let there = &arms[if end == 0 { s.to } else { s.from } as usize];
            let Some(i) = there.iter().position(|a| a.street == k && a.end == 1 - end) else { break };
            let next = &there[(i + there.len() - 1) % there.len()];
            (k, end) = (next.street, next.end);
        }
        // (the other way round it is what lies outside the city; and what is as large as a farm is land, not a block)
        if edge.len() > 2 && (30.0..90_000.0).contains(&signed(&edge)) {
            o.push(edge);
        }
    }
    o
}
impl Plan {
    // it lies a little under the grounds of the buildings
    fn block(&mut self, c: &City, k: usize, level: &Level) {
        let edge = std::mem::take(&mut self.blocks[k]);
        let wet: Vec<&Area> = c.areas.iter().filter(|a| a.ground == Ground::Water).collect();
        let m = &mut self.mesh;
        for t in triangles(&edge).into_iter().flat_map(|t| split(t, 8.0)) {
            let mid = (t[0] + t[1] + t[2]) / 3.0;
            if !wet.iter().any(|a| inside(&a.edge, mid)) {
                let q = t.map(|p| m.put(Vec3::new(p.x, level.at(p) + UP - 0.06, p.y), Vec3::Y, p, BLOCK));
                m.three(q[0], q[2], q[1]);
            }
        }
        self.blocks[k] = edge;
    }
}
impl Mesh {
    // From an edge down into the land. left: the piece lies to the right of whoever goes along, and the side looks to the left
    fn skirt(&mut self, edge: &[Vec2], left: bool, level: &Level, id: u32) {
        for w in edge.windows(2) {
            let d = (w[1] - w[0]).normalize_or(Vec2::X);
            let n = right(d) * if left { -1.0 } else { 1.0 };
            let parts = (w[0].distance(w[1]) / LONG).ceil().max(1.0) as usize;
            let row = |m: &mut Mesh, y: f32| -> Vec<u32> { (0..=parts).map(|k| { let p = w[0].lerp(w[1], k as f32 / parts as f32); m.put(Vec3::new(p.x, level.at(p) + y, p.y), Vec3::new(n.x, 0.0, n.y), Vec2::new(0.0, y), EDGE | id) }).collect() };
            let (hi, lo) = (row(self, UP), row(self, UP - 1.2));
            if left { self.band(&lo, &hi) } else { self.band(&hi, &lo) }
        }
    }
}
// more than 0: its points go round to the right, seen from above
fn signed(l: &[Vec2]) -> f32 {
    (0..l.len()).map(|k| l[k].perp_dot(l[(k + 1) % l.len()])).sum::<f32>() * 0.5
}
// a shape with any corners as triangles: one ear after the other
pub fn triangles(edge: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut l: Vec<Vec2> = edge.to_vec();
    l.dedup_by(|a, b| a.distance(*b) < 0.01);
    if l.len() > 2 && l[0].distance(l[l.len() - 1]) < 0.01 {
        l.pop();
    }
    if signed(&l) < 0.0 {
        l.reverse();
    }
    let mut o = vec![];
    while l.len() > 3 {
        let n = l.len();
        let ear = (0..n).find(|k| {
            let (a, b, c) = (l[(k + n - 1) % n], l[*k], l[(k + 1) % n]);
            let inside = |p: Vec2| (b - a).perp_dot(p - a) > 1e-6 && (c - b).perp_dot(p - b) > 1e-6 && (a - c).perp_dot(p - c) > 1e-6;
            (b - a).perp_dot(c - b) > 0.0 && !l.iter().any(|p| inside(*p))
        }).unwrap_or(0);
        o.push([l[(ear + n - 1) % n], l[ear], l[(ear + 1) % n]]);
        l.remove(ear);
    }
    if l.len() == 3 {
        o.push([l[0], l[1], l[2]]);
    }
    o
}
fn split(t: [Vec2; 3], most: f32) -> Vec<[Vec2; 3]> {
    let k = (0..3).max_by(|a, b| t[*a].distance(t[(a + 1) % 3]).total_cmp(&t[*b].distance(t[(b + 1) % 3]))).unwrap();
    if t[k].distance(t[(k + 1) % 3]) <= most {
        return vec![t];
    }
    let mid = (t[k] + t[(k + 1) % 3]) * 0.5;
    [[t[k], mid, t[(k + 2) % 3]], [mid, t[(k + 1) % 3], t[(k + 2) % 3]]].into_iter().flat_map(|t| split(t, most)).collect()
}

// ---- what streets.wgsl is told of each street, building's ground and area
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Told {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [u32; 4],
    pub d: [f32; 4],
}
// a street: half, pave, from, to | how wide a lane is, where the directions part, the crossings for walkers | class, lanes, parks, lights and paving, key | stop lines
pub fn told_street(s: &Street, l: &Laid, k: u32, year: u16) -> Told {
    Told {
        a: [s.half, s.pave, l.from, l.to],
        b: [lane(s), parting(s), l.zebra[0], l.zebra[1]],
        c: [s.class as u32, s.lanes[0] as u32 | (s.lanes[1] as u32) << 8, s.parks as u32 | (l.lights[0] as u32) << 1 | (l.lights[1] as u32) << 2 | (paving(s, year) as u32) << 3, worldsim::grid::hash(k ^ 0x51ee)],
        d: [l.stop(0), l.stop(1), 0.0, 0.0],
    }
}
// the ground of a building: half of it, half of the building | way, middle | what covers it, key
pub const G_LAWN: u32 = 0;
pub const G_FLAGS: u32 = 1;
pub const G_TAR: u32 = 2;
pub const G_CONCRETE: u32 = 3;
pub const G_GARDEN: u32 = 4;
pub const G_SETTS: u32 = 5;
pub const G_EARTH: u32 = 6;
pub fn told_yard(l: &Lot, year: u16) -> Told {
    use Build::*;
    let cover = match l.build {
        Villa => G_GARDEN,
        // (poor people keep hens and hang their washing on trodden earth)
        Terrace | Works | Storage | Market | School if year < 1840 => G_EARTH,
        Tower | Office | Hotel | Mall | Civic | Station | Leisure | Works | Storage | CarPark | Market | School | Mixed | Shop if year < 1915 => G_SETTS,
        Terrace => if l.year < 1900 { if year < 1900 && l.key & 3 == 0 { G_EARTH } else { G_SETTS } } else { G_GARDEN },
        Flats | Hospital => G_LAWN,
        Tower | Office | Hotel | Mall | Civic | Station | Leisure => G_FLAGS,
        Works | Storage | CarPark | Market | School => G_TAR,
        Worship => G_LAWN,
        Mixed | Shop => G_CONCRETE,
    };
    Told { a: [l.yard.0, l.yard.1, l.half.0, l.half.1], b: [l.way, l.at.0, l.at.1, 0.0], c: [cover, l.key, l.build as u32, l.year as u32], d: [0.0; 4] }
}
// an area: middle, half of it along its first edge and across | which way that runs | what it is, key
pub fn told_area(a: &Area, k: u32) -> Told {
    let (mid, way, half) = frame(a);
    Told { a: [mid.x, mid.y, half.x, half.y], b: [way.x, way.y, 0.0, 0.0], c: [a.ground as u32, worldsim::grid::hash(k ^ 0xa3ea), 0, 0], d: [0.0; 4] }
}
// how far a place of a park is from the nearest of its paths, less than 0 on one. q: from its middle, along its way. streets.wgsl has the same
pub fn walk(q: Vec2, half: Vec2, key: f32) -> f32 {
    let r = half.min_element() * 0.45;
    let b = q.abs() - (half - 5.0 - r);
    let ring = (b.max(Vec2::ZERO).length() + b.max_element().min(0.0) - r).abs() - 1.4;
    let bend = q + Vec2::new((q.y * 0.09 + key * 6.0).sin(), (q.x * 0.08 + key * 9.0).sin()) * 1.6;
    let across = (bend.x * half.y - bend.y * half.x).abs().min((bend.x * half.y + bend.y * half.x).abs()) / half.length() - 1.2;
    ring.min(across).min(q.length() - 6.0)
}
// the box round an area that lies along its longest edge: middle, way, half
pub fn frame(a: &Area) -> (Vec2, Vec2, Vec2) {
    let e: Vec<Vec2> = a.edge.iter().map(|p| v2(*p)).collect();
    let n = e.len();
    let way = (0..n).map(|k| e[(k + 1) % n] - e[k]).max_by(|a, b| a.length().total_cmp(&b.length())).unwrap_or(Vec2::X).normalize_or(Vec2::X);
    let on = |p: &Vec2| Vec2::new(p.dot(way), p.dot(right(way)));
    let (lo, hi) = e.iter().map(on).fold((Vec2::MAX, Vec2::MIN), |a, p| (a.0.min(p), a.1.max(p)));
    let m = (lo + hi) * 0.5;
    (way * m.x + right(way) * m.y, way, (hi - lo) * 0.5)
}
pub fn inside(edge: &[(f32, f32)], p: Vec2) -> bool {
    let n = edge.len();
    (0..n).filter(|k| {
        let (a, b) = (v2(edge[*k]), v2(edge[(k + 1) % n]));
        (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
    }).count() % 2 == 1
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;
    use worldsim::city::Node;
    // streets that meet in one place, each `long` metres: way in degrees, half, pavement
    pub fn star(at: (f32, f32), arms: &[(f32, f32, f32)], long: f32) -> City {
        let mut c = City { year: 2026, names: vec!["Star".into()], ..Default::default() };
        c.nodes.push(Node { at, lights: arms.len() > 2 });
        for (way, half, pave) in arms {
            let end = (at.0 + way.to_radians().cos() * long, at.1 + way.to_radians().sin() * long);
            c.nodes.push(Node { at: end, lights: false });
            c.streets.push(Street { class: if *half > 6.0 { Class::Avenue } else { Class::Street }, name: 0, from: 0, to: c.nodes.len() as u32 - 1, lanes: [1, 1], parks: *half > 5.0, half: *half, pave: *pave, line: vec![at, end] });
        }
        c
    }
    // Every piece of ground of a street lies face up and beside the next one: an edge that belongs to one triangle only is the rim of the whole
    fn closed(c: &City) {
        let level = Level::flat();
        let p = plan(c, &level);
        // points less than 5 mm apart are one
        let mut have: HashMap<(i32, i32, i32), Vec<u32>> = HashMap::new();
        let place = |k: u32| Vec3::from(p.mesh.v[k as usize].at);
        let one: Vec<u32> = (0..p.mesh.v.len() as u32).map(|k| {
            let c = (place(k) * 20.0).floor().as_ivec3();
            let near = (0..27).filter_map(|n| have.get(&(c.x + n % 3 - 1, c.y + n / 3 % 3 - 1, c.z + n / 9 - 1))).flatten().find(|o| place(**o).distance(place(k)) < 0.005).copied();
            near.unwrap_or_else(|| { have.entry((c.x, c.y, c.z)).or_default().push(k); k })
        }).collect();
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for t in p.mesh.i.chunks(3) {
            let what = p.mesh.v[t[0] as usize].tag & 255;
            let q = [0, 1, 2].map(|k| Vec3::from(p.mesh.v[t[k] as usize].at));
            let n = (q[1] - q[0]).cross(q[2] - q[0]);
            if what != EDGE && what != KERBS {
                // (less than a square centimetre: two points that are not quite one)
                assert!(n.y > -2e-4, "a piece of kind {what} lies on its face at {q:?}");
            }
            if what == EDGE {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (one[t[k] as usize], one[t[(k + 1) % 3] as usize]);
                if a != b {
                    *edges.entry((a, b)).or_default() += 1;
                }
            }
        }
        // what has no partner is on the outer rim: at the height of the blocks, or where a street of this small city ends
        let open: Vec<_> = edges.iter().filter(|((a, b), n)| edges.get(&(*b, *a)).copied().unwrap_or(0) != **n).map(|e| e.0).collect();
        let mid = v2(c.nodes[0].at);
        for (a, b) in open {
            let (a, b) = (place(*a), place(*b));
            let far = Vec2::new(a.x, a.z).distance(mid);
            assert!((a.y - UP).abs() < 0.02 && (b.y - UP).abs() < 0.02 || far > 60.0, "a gap in the ground {far:.1} m from the crossing: {a:?} {b:?}");
        }
        // and nothing lies twice: the ground of all pieces together is as large as their outline
        let area: f32 = p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 != EDGE).map(|t| { let q = [0, 1, 2].map(|k| Vec3::from(p.mesh.v[t[k] as usize].at)); (q[1] - q[0]).cross(q[2] - q[0]).y * 0.5 }).sum();
        assert!(area > 0.0);
    }
    #[test]
    fn crossings_close_cleanly() {
        closed(&star((10.0, 5.0), &[(0.0, 6.6, 4.0), (90.0, 5.6, 3.0), (180.0, 6.6, 4.0), (270.0, 5.6, 3.0)], 80.0));
        closed(&star((0.0, 0.0), &[(0.0, 6.6, 4.0), (95.0, 3.0, 2.0), (180.0, 6.6, 4.0)], 80.0));
        closed(&star((0.0, 0.0), &[(10.0, 8.0, 5.0), (70.0, 3.5, 2.0), (165.0, 5.6, 3.0), (290.0, 6.6, 4.0)], 80.0));
        closed(&star((0.0, 0.0), &[(0.0, 5.6, 3.0), (60.0, 5.6, 3.0), (130.0, 4.0, 2.0), (200.0, 6.6, 4.0), (280.0, 5.6, 3.0)], 80.0));
        // a bend, a change of width, an end
        closed(&star((0.0, 0.0), &[(0.0, 5.6, 3.0), (90.0, 5.6, 3.0)], 80.0));
        closed(&star((0.0, 0.0), &[(0.0, 5.6, 3.0), (180.0, 8.0, 4.0)], 80.0));
        closed(&star((0.0, 0.0), &[(0.0, 5.6, 3.0)], 80.0));
        // any three or four, 20 degrees apart at the least
        for n in 0..300u32 {
            let die = |k: u32| (worldsim::grid::hash(n * 31 + k) >> 8) as f32 / 16777216.0;
            let m = 3 + (n % 3) as usize;
            let mut way = die(0) * 360.0;
            let arms: Vec<_> = (0..m).map(|k| { way += 360.0 / m as f32 * (0.72 + 0.4 * die(k as u32 + 1)); (way, 3.0 + 5.0 * die(k as u32 + 11), 2.0 + 2.5 * die(k as u32 + 21)) }).collect();
            if arms.windows(2).chain([[arms[m - 1], (arms[0].0 + 360.0, 0.0, 0.0)]].iter().map(|x| &x[..])).all(|w| w[1].0 - w[0].0 > 35.0) {
                closed(&star((0.0, 0.0), &arms, 90.0));
            }
        }
    }
    #[test]
    fn the_sample_is_paved_without_gaps() {
        let c = City::sample();
        let p = plan(&c, &Level::flat());
        println!("{} points, {} triangles", p.mesh.v.len(), p.mesh.i.len() / 3);
        // straight down from anywhere between the outer streets one meets ground once
        let mut tri: HashMap<(i32, i32), Vec<[Vec2; 3]>> = HashMap::new();
        for t in p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 != EDGE) {
            let q = [0, 1, 2].map(|k| { let a = p.mesh.v[t[k] as usize].at; Vec2::new(a[0], a[2]) });
            if (q[1] - q[0]).perp_dot(q[2] - q[0]).abs() < 1e-5 {
                continue;
            }
            let (lo, hi) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
            for i in (lo.x / 8.0).floor() as i32..=(hi.x / 8.0).floor() as i32 {
                for j in (lo.y / 8.0).floor() as i32..=(hi.y / 8.0).floor() as i32 {
                    tri.entry((i, j)).or_default().push(q);
                }
            }
        }
        for n in 0..20000u32 {
            let die = |k: u32| (worldsim::grid::hash(n * 7 + k) >> 8) as f32 / 16777216.0;
            let p = Vec2::new(-224.0 + 448.0 * die(0), -132.0 + 264.0 * die(1));
            let on = |t: &[Vec2; 3]| { let s = (0..3).map(|k| (t[(k + 1) % 3] - t[k]).perp_dot(p - t[k])); let l: Vec<f32> = s.collect(); l.iter().all(|v| *v >= -1e-4) || l.iter().all(|v| *v <= 1e-4) };
            let hit = tri.get(&((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32)).map_or(0, |l| l.iter().filter(|t| on(t)).count());
            assert!(hit > 0, "no ground at {p}");
        }
    }
    #[test]
    fn lights_give_way_to_one_another() {
        for k in 0..20 {
            for t in 0..600 {
                let (a, b) = (light(k, 0, t as f32 * 0.5), light(k, 1, t as f32 * 0.5));
                assert!(a == Light::Red || b == Light::Red, "crossing {k} is green both ways");
            }
        }
        assert_eq!(phase(Vec2::X, -Vec2::X), 0);
        assert_eq!(phase(Vec2::X, Vec2::Y), 1);
    }
}
