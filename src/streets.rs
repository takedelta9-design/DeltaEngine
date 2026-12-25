// The streets of a city, laid out of worldsim's `City`: roadways with their crown, kerbs with a step, pavements, crossings of any number of streets, the
// ground of blocks, parks and squares. What stands on it is in stands.rs. All of it is worked out once from the plan.
//   A street has coordinates of its own: v metres along its line, u metres to the right of its middle. The surface carries them, so that streets.wgsl can
//   paint lanes, zebra stripes, joints and wear by the pixel, as sharp from close by as from a roof.
//   A crossing is what lies between the places where its streets still have their full width (`Laid`): kerbs run round its corners in an arc, the
//   roadway closes over its middle. The points where a street ends and a crossing begins are the same ones, so there is no gap. Crossings with too little
//   street between them are one. Where two streets part so slowly that no corner has room, both run on side by side, and kerbs and pavements end at whatever
//   roadway they come to (`clear`).
//   Where nothing of the city goes on, a bank leads down to the land, or a wall to the water: so one walks in and out everywhere.
use glam::{Vec2, Vec3};
use worldsim::city::{Area, City, Class, Ground, Lot, Street};
use worldsim::laid;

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
pub const EDGE: u32 = 7; // the side of a piece where the land lies lower: nobody stands on it
pub const BLOCK: u32 = 8; // what lies inside the blocks, round the grounds of the buildings
pub const BANK: u32 = 9; // from the edge of the city down to the land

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
}

// ---- how high the ground of the city lies: the land without its hummocks, so that a street is even
pub struct Level {
    lo: Vec2,
    n: (usize, usize),
    h: Vec<f32>,
    land: Box<dyn Fn(Vec2) -> (f32, f32) + Send + Sync>,
}
const CELL: f32 = 24.0;
const DECK: f32 = 0.9; // how high a street lies over the water at least, and so its quays
impl Level {
    #[cfg(test)]
    pub fn flat() -> Level {
        Level { lo: Vec2::ZERO, n: (1, 1), h: vec![0.0], land: Box::new(|_| (0.0, 0.0)) }
    }
    // land: the height at a place of the city, and how high water stands there (0: none); the city lies between lo and hi
    #[cfg(test)]
    pub fn new(lo: Vec2, hi: Vec2, land: impl Fn(Vec2) -> (f32, f32) + Send + Sync + 'static) -> Level {
        Level::among(&[(lo, hi)], land)
    }
    // for all that belongs to a city: a railway goes a long way out into the land
    pub fn of(c: &City, land: impl Fn(Vec2) -> (f32, f32) + Send + Sync + 'static) -> Level {
        let boxed = |p: &mut dyn Iterator<Item = Vec2>, r: f32| { let b = p.fold((Vec2::MAX, Vec2::MIN), |a, p| (a.0.min(p), a.1.max(p))); (b.0 - r, b.1 + r) };
        let mut l: Vec<(Vec2, Vec2)> = c.streets.iter().flat_map(|s| s.line.windows(2).map(|w| boxed(&mut w.iter().map(|p| v2(*p)), 40.0)).collect::<Vec<_>>()).collect();
        l.extend(c.lots.iter().map(|l| boxed(&mut std::iter::once(v2(l.at)), l.yard.0.hypot(l.yard.1) + 10.0)));
        for a in c.areas.iter().filter(|a| a.edge.len() > 2) {
            l.extend(triangles(&a.edge.iter().map(|p| v2(*p)).collect::<Vec<_>>()).into_iter().flat_map(|t| cells(t, Vec2::X, 128.0)).map(|t| boxed(&mut t.into_iter(), 20.0)));
        }
        Level::among(&l, land)
    }
    fn among(l: &[(Vec2, Vec2)], land: impl Fn(Vec2) -> (f32, f32) + Send + Sync + 'static) -> Level {
        let (lo, hi) = l.iter().fold((Vec2::MAX, Vec2::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        let (lo, hi) = if l.is_empty() { (Vec2::ZERO, Vec2::ZERO) } else { (lo, hi) };
        let lo = (lo / CELL).floor() * CELL - Vec2::splat(CELL * 2.0);
        let n = ((hi - lo) / CELL).ceil() + 3.0;
        let n = (n.x as usize, n.y as usize);
        // the bare land, every few metres
        const FINE: usize = 6;
        let m = (n.0 * FINE, n.1 * FINE);
        let place = |i: usize, j: usize| lo + (Vec2::new(i as f32, j as f32) + 0.5 - FINE as f32 * 0.5) * (CELL / FINE as f32);
        // (where nothing of the city is, one look at each square will do)
        let mut busy = vec![false; n.0 * n.1];
        for (a, b) in l {
            let (a, b) = (((*a - lo) / CELL).floor() - 1.0, ((*b - lo) / CELL).ceil() + 1.0);
            (a.y.max(0.0) as usize..=(b.y as usize).min(n.1 - 1)).for_each(|j| (a.x.max(0.0) as usize..=(b.x as usize).min(n.0 - 1)).for_each(|i| busy[j * n.0 + i] = true));
        }
        let mut bare = vec![0.0f32; m.0 * m.1];
        let mut rows: Vec<(usize, &mut [f32])> = bare.chunks_mut(m.0).enumerate().collect();
        // (a street goes over the water, not through it)
        let over = |i: usize, j: usize| { let (h, water) = land(place(i, j)); if water > h && water != 0.0 { water + DECK } else { h } };
        worldsim::each(&mut rows, |(j, row)| row.chunks_mut(FINE).enumerate().for_each(|(k, l)| {
            if busy[*j / FINE * n.0 + k] { l.iter_mut().enumerate().for_each(|(i, v)| *v = over(k * FINE + i, *j)) } else { l.fill(over(k * FINE + FINE / 2, *j / FINE * FINE + FINE / 2)) }
        }));
        let mean = |i: usize, j: usize| (0..FINE * FINE).map(|k| bare[(j * FINE + k / FINE) * m.0 + i * FINE + k % FINE]).sum::<f32>() / (FINE * FINE) as f32;
        let h = (0..n.0 * n.1).map(|k| mean(k % n.0, k / n.0)).collect();
        let mut o = Level { lo, n, h, land: Box::new(land) };
        // Where a hummock would come through it is lifted, there and as little as will do: whoever comes from the land has to get up to it
        for k in 0..8 {
            let mut up = vec![0.0f32; o.h.len()];
            for j in 0..m.1 {
                for i in (0..m.0).filter(|i| busy[j / FINE * n.0 + i / FINE]) {
                    let p = place(i, j);
                    let gap = bare[j * m.0 + i] + 0.10 - o.at(p);
                    if gap > 0.0 {
                        let w = o.about(p);
                        let gap = gap * if k < 7 { 0.5 } else { 1.0 } / w.iter().map(|w| w.1 * w.1).sum::<f32>();
                        w.iter().for_each(|(c, w)| up[*c] = up[*c].max(gap * w));
                    }
                }
            }
            o.h.iter_mut().zip(up).for_each(|(h, u)| *h += u);
        }
        o
    }
    // the bare land there
    pub fn land(&self, p: Vec2) -> f32 {
        (self.land)(p).0
    }
    // does water stand on it
    pub fn wet(&self, p: Vec2) -> bool {
        let (h, water) = (self.land)(p);
        water > h && water != 0.0 || h < -0.3
    }
    // which of its points count there, and how much
    fn about(&self, p: Vec2) -> [(usize, f32); 16] {
        let q = (p - self.lo) / CELL;
        let c = q.floor();
        let f = q - c;
        let w = |t: f32| { let u = 1.0 - t; [u * u * u / 6.0, (3.0 * t * t * t - 6.0 * t * t + 4.0) / 6.0, (-3.0 * t * t * t + 3.0 * t * t + 3.0 * t + 1.0) / 6.0, t * t * t / 6.0] };
        let (a, b) = (w(f.x), w(f.y));
        std::array::from_fn(|k| {
            let (i, j) = (k % 4, k / 4);
            ((c.y as i32 + j as i32 - 1).clamp(0, self.n.1 as i32 - 1) as usize * self.n.0 + (c.x as i32 + i as i32 - 1).clamp(0, self.n.0 as i32 - 1) as usize, a[i] * b[j])
        })
    }
    // a surface without creases (a spline over the squares)
    pub fn at(&self, p: Vec2) -> f32 {
        self.about(p).iter().map(|(k, w)| self.h[*k] * w).sum()
    }
}

// ---- how streets, lanes and crossings lie is worked out once for everybody, in worldsim/src/laid.rs: who drives and walks asks the same
pub use worldsim::laid::{lane, parting, strip, Arm, Laid};
// how high the kerb is there: where people cross it is let down
fn kerb(l: &Laid, v: f32) -> f32 {
    let drop = (0..2).filter_map(|e| l.stripes(e)).map(|(a, b)| 1.0 - ((a - v).max(v - b) / 0.6).clamp(0.0, 1.0)).fold(0.0, f32::max);
    STEP * (1.0 - 0.82 * drop)
}
fn v2(p: (f32, f32)) -> Vec2 {
    Vec2::new(p.0, p.1)
}
// to the right of somebody who goes that way (x to the east, z to the south)
pub fn right(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}
// where one is v metres along, which way it goes there, and by how much a corner of the line pulls its edges apart
pub fn along(s: &Street, v: f32) -> (Vec2, Vec2, f32) {
    let (p, d, k) = laid::along(s, v);
    (v2(p), v2(d), k)
}
pub fn place(s: &Street, u: f32, v: f32) -> Vec2 {
    v2(laid::place(s, u, v))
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
pub fn crown(half: f32) -> f32 {
    (half * 0.02).min(0.12)
}
// From a, going ta, round a corner to b, from where one would come going tb. r: of the arc round it; 0: a sharp one. And how round it came out
const ROUNDS: usize = 9;
fn corner(a: Vec2, ta: Vec2, b: Vec2, tb: Vec2, r: f32) -> (Vec<Vec2>, f32) {
    let cross = ta.perp_dot(tb);
    let mut o = vec![a];
    let gap = a.distance(b);
    // (no two points in one place)
    let thin = |mut o: Vec<Vec2>| { o.dedup_by(|x, y| x.distance(*y) < 0.01); if o.len() > 1 && o[o.len() - 1].distance(b) < 0.01 { o.pop(); } o.push(b); o };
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
            return (thin(o), r);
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
    (thin(o), gap)
}

pub struct Plan {
    pub laid: Vec<Laid>,
    pub mesh: Mesh,
    pub signals: Vec<Signal>,
    pub blocks: Vec<Vec<Vec2>>, // what the pavements go round
    pub cover: Cover,
    pub walls: Vec<Wall>,
    rims: Vec<(Vec<Vec2>, bool)>, // the edges of its pieces; true: the piece lies to the right of whoever goes along
    sides: std::collections::HashMap<(usize, usize, bool), [f32; 2]>, // see `Bend`; of which street, at which end, whether on the right for whoever leaves there
}
// where the city ends at the water: from where to where, and from what height up to its ground
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub a: Vec2,
    pub b: Vec2,
    pub low: f32,
    pub top: f32,
}
// one light: where it hangs and whom it is for
#[derive(Clone, Copy, Debug)]
pub struct Signal {
    pub node: u32,
    pub street: u32,
    pub end: u8,
    pub phase: u32,
}
pub fn plan(c: &City, level: &Level) -> Plan {
    let laid::Lay { laid, phase, clock, all, paths, meets, via } = laid::lay(c);
    let ends = |k: usize| (0..2).map(move |e| (k, e));
    let signals = (0..laid.len()).flat_map(ends).filter(|(k, e)| laid[*k].lights[*e]).map(|(k, e)| {
        let s = &c.streets[k];
        Signal { node: clock[if e == 0 { s.from } else { s.to } as usize], street: k as u32, end: e as u8, phase: phase[k][e] as u32 }
    }).collect();
    let mut p = Plan { laid, mesh: Mesh::default(), signals, blocks: vec![], cover: Cover::new(c), walls: vec![], rims: vec![], sides: Default::default() };
    let bends: Vec<Vec<Bend>> = meets.iter().zip(&via).map(|(l, via)| p.bends(c, l, via)).collect();
    for k in 0..c.streets.len() {
        p.street(c, k, level);
    }
    // round which corner one gets from one street to the next
    let mut corners = Corners::new();
    for (l, b) in meets.iter().zip(bends) {
        p.crossing(c, l, b, level, &mut corners);
    }
    for l in paths.iter().zip(&all).filter(|l| l.1.is_empty() && l.0.len() > 1).map(|l| l.0) {
        let b = p.bends(c, l, &[]);
        p.crossing(c, l, b, level, &mut Corners::new());
    }
    p.clear();
    let mut cover = Cover::new(c);
    cover.add(&p.mesh, |k| k != EDGE);
    p.blocks = blocks(c, &p.laid, &corners, &p.sides);
    for (k, l) in c.lots.iter().enumerate() {
        p.yard(l, k, level);
    }
    for (k, a) in c.areas.iter().enumerate() {
        p.area(a, k, level, &cover);
    }
    for k in 0..p.blocks.len() {
        p.block(c, k, level, &cover);
    }
    p.banks(level);
    p
}
// How the right side of one street of a crossing goes over into the left side of the next one
#[derive(Default)]
struct Bend {
    kerb: Vec<Vec2>,  // from the end of the one to that of the other. Empty where their roadways run into one another: no kerb goes round there
    far: Vec<Vec2>,   // the outer edge of the pavement there; one point: it comes to an end between the kerbs
    r: f32,           // of the arc of the kerb
    way: Vec<Vec2>,   // without a kerb: what the edge of the crossing touches between the two
    cut: [f32; 2],    // and how much of the end of each roadway belongs to it: the first one's from its left to here, the second one's from here, -1..1
    early: [f32; 2],  // so many metres before the end of its street each kerb begins
    open: [f32; 2],   // and so far behind it the block between them
    block: Vec<Vec2>, // the corner of that block
}
// Where the right side of one street, x from its middle, and the left side of another one, y from its middle, cross: how far along each, and the place
fn part(c: &City, a: &Arm, x: f32, b: &Arm, y: f32) -> Option<(f32, f32, Vec2)> {
    const EACH: f32 = 2.0;
    let side = |a: &Arm, u: f32| -> Vec<Vec2> {
        let n = (a.long.min(200.0) / EACH).ceil().max(1.0) as usize;
        (0..=n).map(|k| { let t = (k as f32 * EACH).min(a.long); if a.end == 0 { place(&c.streets[a.street], u, t) } else { place(&c.streets[a.street], -u, a.long - t) } }).collect()
    };
    let (l, m) = (side(a, x), side(b, -y));
    for (i, p) in l.windows(2).enumerate() {
        for (j, q) in m.windows(2).enumerate() {
            let (d, e, g) = (p[1] - p[0], q[1] - q[0], q[0] - p[0]);
            let cross = d.perp_dot(e);
            let (s, t) = (g.perp_dot(e) / cross, g.perp_dot(d) / cross);
            if cross.abs() > 1e-5 && (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                return Some(((i as f32 + s) * EACH, (j as f32 + t) * EACH, p[0] + d * s));
            }
        }
    }
    None
}
// a point of a piece that is cut: its place, its normal, uv
type Cut = [f32; 8];
fn flat_of(p: &Cut) -> Vec2 {
    Vec2::new(p[0], p[2])
}
// what of a piece lies outside a triangle that goes round to the right; None: they do not lie on one another
fn outside(p: &[Cut], t: &[Vec2; 3]) -> Option<Vec<Vec<Cut>>> {
    let mut rest = p.to_vec();
    let mut o = vec![];
    for k in 0..3 {
        let (a, n) = (t[k], right((t[(k + 1) % 3] - t[k]).normalize_or_zero()));
        let on: Vec<f32> = rest.iter().map(|p| (flat_of(p) - a).dot(n)).collect();
        if on.iter().all(|x| *x < 0.004) {
            return None;
        }
        if on.iter().all(|x| *x > -0.004) {
            continue;
        }
        let (mut inner, mut outer) = (vec![], vec![]);
        for i in 0..rest.len() {
            let j = (i + 1) % rest.len();
            if on[i] >= 0.0 { inner.push(rest[i]) }
            if on[i] <= 0.0 { outer.push(rest[i]) }
            if on[i] * on[j] < 0.0 {
                let w = on[i] / (on[i] - on[j]);
                let c: Cut = std::array::from_fn(|k| rest[i][k] + (rest[j][k] - rest[i][k]) * w);
                inner.push(c);
                outer.push(c);
            }
        }
        o.push(outer);
        rest = inner;
    }
    // (less than a hand's breadth of a long seam is none)
    let area = signed(&rest.iter().map(flat_of).collect::<Vec<_>>()).abs();
    let long = rest.iter().map(|p| flat_of(p).distance(flat_of(&rest[0]))).fold(0.0, f32::max);
    (area > long * 0.004).then_some(o)
}
type Corners = std::collections::HashMap<(usize, usize), ((usize, usize), Vec<Vec2>)>;
// the points across a roadway, as parts of its half width
const ACROSS: [f32; 5] = [-1.0, -0.5, 0.0, 0.5, 1.0];
impl Plan {
    // a street from crossing to crossing
    fn street(&mut self, c: &City, k: usize, level: &Level) {
        let (s, l) = (&c.streets[k], self.laid[k]);
        if l.to - l.from < 0.1 {
            return;
        }
        let path = s.class == Class::Footway;
        let mut rows: Vec<f32> = vec![l.from, l.to];
        let mut at = 0.0;
        for w in s.line.windows(2) {
            at += v2(w[0]).distance(v2(w[1]));
            rows.push(at);
        }
        rows.extend((0..2).filter_map(|e| l.stripes(e)).flat_map(|(a, b)| [a - 0.6, a, b, b + 0.6]));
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
                self.rims.push((rows.iter().map(|v| place(s, x * s.half, *v)).collect(), x < 0.0));
            }
            return;
        }
        for x in [-1.0f32, 1.0] {
            // (the pavement of one side may begin farther out than the roadway)
            let early = |e: usize| self.sides.get(&(k, e, (x > 0.0) == (e == 0))).map_or(0.0, |s| s[0]);
            let more = |from: f32, to: f32| { let n = ((to - from) / 2.0).ceil() as usize; (0..if to - from > 0.05 { n } else { 0 }).map(move |i| from + (to - from) * i as f32 / n as f32) };
            let rows: Vec<f32> = more(l.from - early(0), l.from).chain(rows.iter().copied()).chain(more(-l.to - early(1), -l.to).map(|v| -v).collect::<Vec<_>>().into_iter().rev()).collect();
            // the face of the kerb, its top, the pavement
            let y = |v: f32| kerb(&l, v);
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
            }
            self.rims.push((rows.iter().map(|v| place(s, x * (h + s.pave), *v)).collect(), x < 0.0));
        }
    }
    // where a street ends at a crossing, and the way it goes from there
    fn end(&self, c: &City, a: &Arm) -> (Vec2, Vec2) {
        let l = &self.laid[a.street];
        let (p, d, _) = along(&c.streets[a.street], if a.end == 0 { l.from } else { l.to });
        (p, if a.end == 0 { d } else { -d })
    }
    fn bends(&mut self, c: &City, arms: &[Arm], via: &[Option<[Arm; 2]>]) -> Vec<Bend> {
        let turns = laid::turns(&arms.iter().map(|a| { let (p, d) = self.end(c, a); (p.into(), d.into()) }).collect::<Vec<_>>());
        (0..arms.len()).map(|i| {
            let (a, b) = (&arms[i], &arms[(i + 1) % arms.len()]);
            let mut o = match via.get(i) { Some(Some(m)) => self.round(c, a, m, b), _ => self.bend(c, a, b, turns[i]) };
            // (no piece longer than the land allows)
            for l in [&mut o.kerb, &mut o.far] {
                *l = l.windows(2).flat_map(|w| { let n = (w[0].distance(w[1]) / LONG).ceil().max(1.0) as usize; let (a, b) = (w[0], w[1]); (0..n).map(move |i| a.lerp(b, i as f32 / n as f32)) }).chain(l.last().copied()).collect();
            }
            for (a, k) in [(a, 0), (b, 1)] {
                self.sides.insert((a.street, a.end, k == 0), [o.early[k], o.open[k]]);
            }
            o
        }).collect()
    }
    // the same round a short street between them that is a part of the crossing
    fn round(&self, c: &City, a: &Arm, m: &[Arm; 2], b: &Arm) -> Bend {
        let ((pa, da), (pb, db)) = (self.end(c, a), self.end(c, b));
        let [p, q] = m.each_ref().map(|m| v2(m.at(c, 0.0).0));
        let e = (q - p).normalize_or(da);
        // both sides of a corner at the end of the first and one at the end of the second, so far from the middle of each street. None: they lie the wrong way round
        let way = |x: f32, h: f32, y: f32, r: [f32; 2]| {
            let (ka, kb, s) = (pa + right(da) * x, pb - right(db) * y, p - right(e) * h);
            let on = |k: Vec2, d: Vec2| (k - s).perp_dot(d) / e.perp_dot(d);
            let (u, v) = (on(ka, da), on(kb, db));
            let mid = s + e * (u + v) * 0.5;
            (v - u > 0.05).then(|| { let mut l = corner(ka, -da, mid, -e, r[0]).0; l.pop(); l.extend(corner(mid, e, kb, -db, r[1]).0.into_iter().skip(1)); l })
        };
        let turn = |x: Vec2, y: Vec2| (y.to_angle() - x.to_angle()).rem_euclid(std::f32::consts::TAU);
        let wide = |s: &Arm| s.half + if a.pave.max(b.pave).max(m[0].pave) > KERB { s.pave.max(KERB) } else { s.pave };
        let r = [laid::round(a, &m[0], turn(da, e)), laid::round(&m[1], b, turn(-e, db))];
        let Some(kerb) = way(a.half, m[0].half, b.half, r) else { return self.bend(c, a, b, turn(da, db)) };
        let far = way(wide(a), wide(&m[0]), wide(b), [0.0; 2]).unwrap_or_else(|| corner(pa + right(da) * wide(a), -da, pb - right(db) * wide(b), -db, 0.0).0);
        Bend { cut: [1.0, -1.0], kerb, block: far.clone(), far, ..Default::default() }
    }
    fn bend(&self, c: &City, a: &Arm, b: &Arm, turn: f32) -> Bend {
        let path = c.streets[a.street].class == Class::Footway;
        let ((pa, da), (pb, db)) = (self.end(c, a), self.end(c, b));
        let (na, nb) = (right(da), -right(db));
        // (a pavement that meets a street without one ends in a point)
        let wide = |x: f32, y: f32| if y > KERB { x.max(KERB) } else { x };
        let (wa, wb) = (a.half + wide(a.pave, b.pave), b.half + wide(b.pave, a.pave));
        let (ka, kb, fa, fb) = (pa + na * a.half, pb + nb * b.half, pa + na * wa, pb + nb * wb);
        // how far before both ends two edges meet; less than 0: they do so only beyond one of them
        let room = |x: Vec2, y: Vec2| {
            let cross = da.perp_dot(db);
            if cross.abs() < 0.05 { (y - x).dot(na) } else { ((x - y).perp_dot(db) / cross).min((x - y).perp_dot(da) / cross) }
        };
        let r = laid::round(a, b, turn);
        let mut o = Bend { cut: [1.0, -1.0], ..Default::default() };
        let far = |o: &mut Bend| { o.far = corner(fa, -da, fb, -db, 0.0).0; o.block = o.far.clone(); };
        if path || turn > 2.4 {
            (o.kerb, o.r) = corner(ka, -da, kb, -db, r);
            far(&mut o);
            return o;
        }
        let t = |a: &Arm| { let l = &self.laid[a.street]; if a.end == 0 { l.from } else { l.long - l.to } };
        if room(fa, fb) > -0.02 {
            far(&mut o);
        } else if let Some((s, u, p)) = part(c, a, wa, b, wb) {
            o.open = [(s - t(a)).max(0.0), (u - t(b)).max(0.0)];
            o.block = vec![p];
            // (only one of them ends before that: the pavement of the crossing goes along the other one's as far as there)
            if o.open.iter().any(|x| *x < 0.05) {
                o.far = vec![fa, p, fb];
            }
        } else {
            o.block = vec![fa, fb];
        }
        if room(ka, kb) > -0.02 {
            (o.kerb, o.r) = corner(ka, -da, kb, -db, r);
            if o.far.is_empty() {
                // the pavements of both run into one another beyond: what is between the kerbs until then comes to a point
                let cross = na.perp_dot(nb);
                let (x, y) = ((kb - ka).perp_dot(nb) / cross, (kb - ka).perp_dot(na) / cross);
                o.far = vec![if cross.abs() > 0.05 && x > 0.0 && y > 0.0 && x < 8.0 { ka + na * x } else { (ka + kb) * 0.5 }];
            }
            return o;
        }
        // The roadways run into one another. If one street ends before both part and the other one later, the crossing reaches to where they do, and the kerb of
        // the other one begins there; else each has its part of the way as far as where their ends cross
        if let Some((s, u, p)) = part(c, a, a.half, b, b.half).map(|m| (t(a) - m.0, t(b) - m.1, m.2)).filter(|m| (m.0 < 0.0) != (m.1 < 0.0)) {
            o.early = [s.max(0.0), u.max(0.0)];
            o.way = vec![p];
            return o;
        }
        let cross = na.perp_dot(nb);
        let (x, y) = ((pb - pa).perp_dot(nb) / cross / a.half, (pb - pa).perp_dot(na) / cross / b.half);
        if cross.abs() > 0.05 && x.abs() < 1.0 && y.abs() < 1.0 {
            o.cut = [x, -y];
        } else if cross.abs() <= 0.05 && (kb - ka).dot(da).abs() < 1.0 {
            let m = (ka + kb) * 0.5;
            o.cut = [((m - pa).dot(na) / a.half).clamp(-1.0, 1.0), -((m - pb).dot(nb) / b.half).clamp(-1.0, 1.0)];
        }
        o
    }
    // what lies between the ends of streets that meet
    fn crossing(&mut self, c: &City, arms: &[Arm], bends: Vec<Bend>, level: &Level, round_it: &mut Corners) {
        // (it looks like the widest of them)
        let Some(first) = arms.iter().max_by(|a, b| a.half.total_cmp(&b.half)) else { return };
        let path = c.streets[first.street].class == Class::Footway;
        let id = (first.street as u32) << 8;
        let top = if path { UP } else { 0.0 };
        let mut rim: Vec<(Vec2, f32)> = vec![];
        let n = arms.len();
        for i in 0..n {
            let (a, o) = (&arms[i], &bends[i]);
            let (pa, da) = self.end(c, a);
            // (the street is wider where the line has a corner: `place` knows by how much)
            let (from, to) = (bends[(i + n - 1) % n].cut[1], o.cut[0]);
            for x in ACROSS.into_iter().filter(|x| (*x > from + 0.01 || from <= -1.0) && (*x < to - 0.01 || to >= 1.0)).chain((to < 1.0 && to > from).then_some(to)) {
                rim.push((pa + right(da) * (x * a.half), top + if path { 0.03 } else { crown(a.half) } * (1.0 - x * x)));
            }
            rim.extend(o.way.iter().chain(o.kerb.iter().take(o.kerb.len().max(1) - 1).skip(1)).map(|p| (*p, top)));
            let b = &arms[(i + 1) % n];
            round_it.insert((b.street, b.end), ((a.street, a.end), o.block.iter().rev().copied().collect()));
        }
        if rim.len() < 3 {
            return;
        }
        // the roadway: a fan about its middle
        let m = &mut self.mesh;
        // (from where all of it can be seen: that is not always the middle of a crooked one)
        let mean = rim.iter().map(|r| r.0).sum::<Vec2>() / rim.len() as f32;
        let node = |a: &Arm| { let l = &c.streets[a.street].line; v2(l[if a.end == 0 { 0 } else { l.len() - 1 }]) };
        let seen = |p: Vec2| (0..rim.len()).map(|k| (rim[k].0, rim[(k + 1) % rim.len()].0)).filter(|e| e.0.distance(e.1) > 0.01).map(|(a, b)| (a - p).perp_dot(b - p) / a.distance(b)).fold(f32::MAX, f32::min);
        let mid = arms.iter().map(node).flat_map(|n| (0..=6).map(move |k| mean.lerp(n, k as f32 / 6.0))).max_by(|a, b| seen(*a).total_cmp(&seen(*b))).unwrap();
        let high = top + if path { 0.03 } else { arms.iter().map(|a| crown(a.half)).fold(0.0, f32::max) };
        let what = if path { PATH } else { CROSSING };
        let flat: Vec<Vec2> = rim.iter().map(|r| r.0).collect();
        if seen(mid) < 0.0 {
            // several crossings in one, round a corner: from no place can one see all of it. (The middle of a street's end is higher than its sides: those points
            // count, though they lie in one line)
            let bent: Vec<Vec2> = (0..rim.len()).map(|k| { let (a, b) = (rim[(k + rim.len() - 1) % rim.len()].0, rim[(k + 1) % rim.len()].0); rim[k].0 - rim[0].0 + right((b - a).normalize_or_zero()) * (rim[k].1 - top) * 0.2 }).collect();
            let mut pts = flat.clone();
            let mut l = ears(&bent);
            halve(&mut pts, &mut l, LONG);
            let ids: Vec<u32> = pts.iter().enumerate().map(|(k, p)| {
                // (its height comes from the nearest points of the rim)
                let (mut sum, mut all) = (0.0, 0.0);
                for (r, y) in &rim { let w = 1.0 / (r.distance_squared(*p) + 1e-4).powi(2); sum += w * y; all += w; }
                m.put(Vec3::new(p.x, level.at(*p) + if k < rim.len() { rim[k].1 } else { sum / all }, p.y), Vec3::Y, *p, what | id)
            }).collect();
            for t in l {
                m.three(ids[t[0]], ids[t[2]], ids[t[1]]);
            }
        } else {
        // one ring half way, or the land would show between far points
        let hub = m.put(Vec3::new(mid.x, level.at(mid) + high, mid.y), Vec3::Y, mid, what | id);
        let ring: Vec<u32> = rim.iter().map(|(p, y)| { let q = mid.lerp(*p, 0.5); m.put(Vec3::new(q.x, level.at(q) + (high + y) * 0.5 + 0.01, q.y), Vec3::Y, q, what | id) }).collect();
        let edge: Vec<u32> = rim.iter().map(|(p, y)| m.put(Vec3::new(p.x, level.at(*p) + y, p.y), Vec3::Y, *p, what | id)).collect();
        for k in 0..rim.len() {
            let j = (k + 1) % rim.len();
            m.three(hub, ring[j], ring[k]);
            m.four(ring[k], ring[j], edge[j], edge[k]);
        }
        }
        if path {
            self.rims.extend(bends.into_iter().map(|b| (b.kerb, true)));
            return;
        }
        for (i, o) in bends.into_iter().enumerate().filter(|b| !b.1.kerb.is_empty()) {
            let (a, b) = (&arms[i], &arms[(i + 1) % arms.len()]);
            let (na, nb) = (right(self.end(c, a).1), -right(self.end(c, b).1));
            let (kerb, far, pave) = (o.kerb, o.far, (a.pave.max(KERB), b.pave.max(KERB)));
            let m = &mut self.mesh;
            let n = kerb.len();
            let on = |k: usize| (kerb[k] - kerb[k + 1]).normalize_or_zero();
            let way = |k: usize| if k == 0 { na } else if k + 1 == n { nb } else { right(on(k - 1) + on(k)).normalize_or(na) };
            let put = |m: &mut Mesh, p: Vec2, up: f32, n: Vec3, what: u32| m.put(Vec3::new(p.x, level.at(p) + up, p.y), n, p, what | id);
            let side = |k: usize| { let w = -way(k); Vec3::new(w.x, 0.1, w.y) };
            let foot: Vec<u32> = (0..n).map(|k| put(m, kerb[k], 0.0, side(k), KERBS)).collect();
            let face: Vec<u32> = (0..n).map(|k| put(m, kerb[k] + way(k) * 0.02, STEP, side(k), KERBS)).collect();
            m.band(&face, &foot);
            if a.pave.max(b.pave) <= KERB {
                self.rims.push((far, true));
                continue;
            }
            let rows: Vec<Vec<u32>> = [0.02, KERB].map(|o| (0..n).map(|k| put(m, kerb[k] + way(k) * o, STEP, Vec3::Y, KERBS)).collect()).into();
            m.band(&rows[1], &rows[0]);
            // the pavement from there to its far edge. The pavement of a street has a row of points in its middle: they count too, though they lie in one line
            let mid = |k: usize, p: f32| (kerb[k] + way(k) * p.min(KERB + 1.2), STEP + 0.01, way(k).perp());
            let ends = if far.len() > 1 { vec![mid(n - 1, pave.1), mid(0, pave.0)] } else { vec![] };
            let mut pts: Vec<(Vec2, f32, Vec2)> = (0..n).map(|k| (kerb[k] + way(k) * KERB, STEP, Vec2::ZERO)).collect();
            pts.extend(ends.first());
            pts.extend(far.iter().rev().map(|p| (*p, UP, Vec2::ZERO)));
            pts.extend(ends.last());
            let l: Vec<Vec2> = pts.iter().map(|p| p.0).collect();
            let turned = signed(&l) < 0.0;
            if turned {
                pts.reverse();
            }
            let hub = pts.iter().map(|p| p.0).sum::<Vec2>() / pts.len() as f32;
            let bent: Vec<Vec2> = pts.iter().map(|p| p.0 - hub + if p.2.dot(p.0 - hub) < 0.0 { p.2 } else { -p.2 } * 0.004).collect();
            let ids: Vec<u32> = pts.iter().map(|p| put(m, p.0, p.1, Vec3::Y, PAVEMENT)).collect();
            for t in ears(&bent) {
                m.three(ids[t[0]], ids[t[2]], ids[t[1]]);
            }
            self.rims.push((far, true));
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
        self.rims.push((edge, true));
    }
    // a park, a square, a railway: cut into pieces no larger than the land asks for
    fn area(&mut self, a: &Area, k: usize, level: &Level, streets: &Cover) {
        let edge: Vec<Vec2> = a.edge.iter().map(|p| v2(*p)).collect();
        if edge.len() < 3 {
            return;
        }
        let (_, way, _) = frame(a);
        let rail = a.ground == Ground::Rail;
        let m = &mut self.mesh;
        let all: Vec<[Vec2; 3]> = triangles(&edge).into_iter().flat_map(|t| cells(t, way, if rail { 6.0 } else { 16.0 })).collect();
        // (a river has its own water: world.rs. What the city lays is for ponds, where the land knows of none)
        if a.ground == Ground::Water && all.iter().any(|t| level.wet((t[0] + t[1] + t[2]) / 3.0) || t.iter().any(|p| level.wet(*p))) {
            return;
        }
        for t in all {
            let q = t.map(|p| {
                // rails lie in the street where one goes across them, and are down by the piece before it
                let up = if a.ground == Ground::Water { -0.6 } else if rail && [0.8, 2.6, 4.4, 6.2].iter().any(|r| streets.near(p, *r)) { -0.04 } else { UP };
                m.put(Vec3::new(p.x, level.at(p) + up, p.y), Vec3::Y, p, AREA | (k as u32) << 8)
            });
            m.three(q[0], q[2], q[1]);
        }
        let mut round = edge.clone();
        round.push(edge[0]);
        if a.ground != Ground::Water {
            self.rims.push((round, signed(&edge) > 0.0));
        }
    }
    // it lies a little under the grounds of the buildings
    fn block(&mut self, c: &City, k: usize, level: &Level, streets: &Cover) {
        let edge = std::mem::take(&mut self.blocks[k]);
        let wet: Vec<&Area> = c.areas.iter().filter(|a| a.ground == Ground::Water).collect();
        let m = &mut self.mesh;
        let mut rim: std::collections::HashMap<[[i32; 2]; 2], [Vec2; 2]> = Default::default();
        // how much of it is built over: in the middle of a town nobody has grass between his house and the street
        let (lo, hi) = edge.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |a, p| (a.0.min(*p), a.1.max(*p)));
        let round: Vec<(f32, f32)> = edge.iter().map(|p| (p.x, p.y)).collect();
        let built: f32 = c.lots.iter().filter(|l| { let p = v2(l.at); p.cmpge(lo).all() && p.cmple(hi).all() && inside(&round, p) }).map(|l| 4.0 * l.half.0 * l.half.1).sum();
        let built = built / signed(&edge).abs().max(1.0);
        // (and how far it is to the pavement)
        let off = |p: Vec2| (0..edge.len()).map(|i| { let (a, b) = (edge[i], edge[(i + 1) % edge.len()]); p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0)) }).fold(12.0, f32::min);
        for t in triangles(&edge).into_iter().flat_map(|t| cells(t, Vec2::X, 8.0)) {
            let mid = (t[0] + t[1] + t[2]) / 3.0;
            // (nor over a street that has no crossing with those round it)
            if wet.iter().any(|a| inside(&a.edge, mid)) || t.iter().any(|p| level.wet(*p)) || streets.has(mid) {
                continue;
            }
            let q = t.map(|p| m.put(Vec3::new(p.x, level.at(p) + UP - 0.06, p.y), Vec3::Y, Vec2::new(built, off(p)), BLOCK));
            m.three(q[0], q[2], q[1]);
            for i in 0..3 {
                let e = [t[i], t[(i + 1) % 3]];
                let e2 = e.map(|p| { let p = (p * 50.0).round(); [p.x as i32, p.y as i32] });
                if rim.remove(&[e2[1], e2[0]]).is_none() {
                    rim.insert(e2, e);
                }
            }
        }
        // (where it breaks off at the water)
        let mut open: Vec<_> = rim.into_iter().collect();
        open.sort_by_key(|e| e.0);
        self.rims.extend(open.into_iter().map(|e| (e.1.to_vec(), true)));
        self.blocks[k] = edge;
    }
    // Where streets come so close that one lies on the other, or go over one another without a crossing: the roadway has the way, then the kerbs, then the
    // pavement that is there already. What lies on them is cut off at their edge, and gets a face there
    fn clear(&mut self) {
        let m = &mut self.mesh;
        let kind = |m: &Mesh, k: u32| m.v[k as usize].tag & 255;
        let flat = |m: &Mesh, t: &[u32]| [0, 1, 2].map(|k| { let a = m.v[t[k] as usize].at; Vec2::new(a[0], a[2]) });
        // what may lie under something else, by squares, each with its number
        let mut under: std::collections::HashMap<(i32, i32), Vec<u32>> = Default::default();
        let squares = |q: &[Vec2; 3]| { let (a, b) = ((q[0].min(q[1]).min(q[2]) / FEET).floor(), (q[0].max(q[1]).max(q[2]) / FEET).floor()); (a.x as i32..=b.x as i32).flat_map(move |i| (a.y as i32..=b.y as i32).map(move |j| (i, j))) };
        for (n, t) in m.i.chunks(3).enumerate().filter(|t| kind(m, t.1[0]) <= PAVEMENT) {
            squares(&flat(m, t)).for_each(|c| under.entry(c).or_default().push(n as u32));
        }
        let mut gone = vec![];
        let mut new: Vec<(u32, Vec<Vec<Cut>>, Vec<[Vec2; 3]>)> = vec![];
        for (n, t) in m.i.chunks(3).enumerate().filter(|t| matches!(kind(m, t.1[0]), KERBS | PAVEMENT)) {
            let q = flat(m, t);
            let (lo, hi) = (q[0].min(q[1]).min(q[2]), q[0].max(q[1]).max(q[2]));
            let what = kind(m, t[0]);
            let mut near: Vec<u32> = squares(&q).filter_map(|c| under.get(&c)).flatten().copied().filter(|k| *k != n as u32).filter(|k| { let w = kind(m, m.i[*k as usize * 3]); w < KERBS || what == PAVEMENT && (w == KERBS || (*k as usize) < n) }).collect();
            near.sort();
            near.dedup();
            let mut parts: Vec<Vec<Cut>> = vec![t.iter().map(|k| { let v = &m.v[*k as usize]; [v.at[0], v.at[1], v.at[2], v.n[0] as f32, v.n[1] as f32, v.n[2] as f32, v.uv[0], v.uv[1]] }).collect()];
            let mut by = vec![];
            for k in near {
                let mut r = flat(m, &m.i[k as usize * 3..][..3]);
                if r.iter().all(|p| p.x < lo.x) || r.iter().all(|p| p.x > hi.x) || r.iter().all(|p| p.y < lo.y) || r.iter().all(|p| p.y > hi.y) {
                    continue;
                }
                if signed(&r) < 0.0 {
                    r.swap(1, 2);
                }
                let was = parts.len();
                let mut hit = false;
                parts = parts.into_iter().flat_map(|p| match outside(&p, &r) { Some(l) => { hit = true; l }, None => vec![p] }).filter(|p| p.len() > 2 && signed(&p.iter().map(flat_of).collect::<Vec<_>>()).abs() > 1e-4).collect();
                if hit && kind(m, m.i[k as usize * 3]) < KERBS {
                    by.push(r);
                }
                if hit || parts.len() != was {
                    gone.push(n);
                }
                if parts.is_empty() {
                    break;
                }
            }
            if gone.last() == Some(&n) {
                new.push((t[0], parts, by));
            }
        }
        if gone.is_empty() {
            return;
        }
        gone.dedup();
        let road = Feet::of(m, |t| t & 255 < KERBS);
        for (from, parts, by) in new {
            let tag = m.v[from as usize].tag;
            for p in parts {
                let k: Vec<u32> = p.iter().map(|v| { m.v.push(Vert { at: [v[0], v[1], v[2]], n: [v[3] as i8, v[4] as i8, v[5] as i8, 0], uv: [v[6], v[7]], tag }); m.v.len() as u32 - 1 }).collect();
                (2..k.len()).for_each(|i| m.i.extend([k[0], k[i - 1], k[i]]));
                // the face where it was cut off at a roadway
                for i in 0..p.len() {
                    let (a, b) = (flat_of(&p[i]), flat_of(&p[(i + 1) % p.len()]));
                    let cut = |q: Vec2, r: &[Vec2; 3], k: usize| (q - r[k]).dot(right((r[(k + 1) % 3] - r[k]).normalize_or_zero())).abs() < 0.003;
                    if a.distance(b) < 0.02 || !by.iter().any(|r| (0..3).any(|k| cut(a, r, k) && cut(b, r, k))) {
                        continue;
                    }
                    let mid = p.iter().map(flat_of).sum::<Vec2>() / p.len() as f32;
                    let side = right((b - a).normalize_or_zero());
                    let out = if (mid - a).dot(side) > 0.0 { -side } else { side };
                    if road.top(m, (a + b) * 0.5 + out * 0.03, f32::MAX).is_none() {
                        continue;
                    }
                    let l = [(a, p[i][1]), (b, p[(i + 1) % p.len()][1])].map(|(q, y)| [0.0, 0.2].map(|d| m.put(Vec3::new(q.x, y - d, q.y), Vec3::new(out.x, 0.1, out.y), q, KERBS | tag & !255)));
                    m.four(l[0][0], l[0][1], l[1][1], l[1][0]);
                }
            }
        }
        let mut k = 0;
        let mut n = 0;
        m.i.retain(|_| { let out = k < gone.len() && gone[k] == n / 3; n += 1; if out && n % 3 == 0 { k += 1; } !out });
    }
    // where nothing goes on beyond an edge: down to the land, so gently that one can walk there; to the water a wall
    fn banks(&mut self, level: &Level) {
        let (all, m) = (&mut self.cover, &mut self.mesh);
        all.add(m, |k| k != EDGE);
        let net = Feet::of(m, |t| t & 255 <= PAVEMENT);
        // (what goes over into the inside of a block is made of the same as that: see `block`)
        let blocks = Feet::of(m, |t| t & 255 == BLOCK);
        let inner = |m: &Mesh, p: Vec2| blocks.find(m, p, f32::MAX).map_or(Vec2::ZERO, |(_, t, at)| { let [a, b, c] = t.map(|k| Vec2::from(m.v[k as usize].uv)); a + (b - a) * at.x + (c - a) * at.y });
        let walls = &mut self.walls;
        let top = |p: Vec2| level.at(p) + UP;
        // the foot of the bank that begins at p and goes that way
        let foot = |p: Vec2, n: Vec2| {
            let mut d = 1.0;
            for _ in 0..4 {
                d = ((top(p) - level.land(p + n * d)) * 2.1).clamp(0.45, 12.0);
            }
            let (q, mid) = (p + n * d, p + n * d * 0.5);
            let low = level.land(q) - 0.05;
            (Vec3::new(mid.x, ((top(p) + low) * 0.5).max(level.land(mid) + 0.03), mid.y), Vec3::new(q.x, low, q.y))
        };
        let fan = |m: &mut Mesh, p: Vec2, a: Vec2, b: Vec2, left: bool| {
            // (round an outer corner)
            let turn = a.angle_to(b);
            if (if left { turn } else { -turn }) < 0.02 {
                return;
            }
            let parts = (turn.abs() / 0.6).ceil() as usize;
            let hub = m.put(Vec3::new(p.x, top(p), p.y), Vec3::new(a.x + b.x, 2.0, a.y + b.y), Vec2::ZERO, BANK);
            let rows: Vec<[u32; 2]> = (0..=parts).map(|k| { let n = Vec2::from_angle(turn * k as f32 / parts as f32).rotate(a); let (x, y) = foot(p, n); [x, y].map(|q| m.put(q, Vec3::new(n.x, 2.0, n.y), Vec2::ZERO, BANK)) }).collect();
            for w in rows.windows(2) {
                let (a, b) = if left { (w[1], w[0]) } else { (w[0], w[1]) };
                m.three(hub, a[0], b[0]);
                m.four(a[0], a[1], b[1], b[0]);
            }
        };
        // where a bank ends: the place, the way it falls and the way it would go on
        let mut ends: Vec<(Vec2, Vec2, Vec2, bool)> = vec![];
        for (edge, left) in std::mem::take(&mut self.rims) {
            let ring = edge.len() > 3 && edge[0].distance(edge[edge.len() - 1]) < 0.01;
            let mut last: Option<Vec2> = None;
            let mut first: Option<Vec2> = None;
            let mut open = None;
            for w in edge.windows(2).filter(|w| w[0].distance(w[1]) > 0.02) {
                let n = right((w[1] - w[0]).normalize_or(Vec2::X)) * if left { -1.0 } else { 1.0 };
                // (in small steps where it changes what lies beside it)
                let long = w[0].distance(w[1]);
                let same = (0..=(long / 1.5) as usize).map(|k| { let p = w[0].lerp(w[1], (k as f32 * 1.5 / long).min(1.0)); (all.has(p + n * 0.6), net.top(m, p + n * 0.3, f32::MAX).is_some(), level.wet(p + n * 1.5)) }).fold((None, true), |a, b| (Some(b), a.1 && a.0.is_none_or(|a| a == b))).1;
                let parts = (long / if same { 6.0 } else { 1.0 }).ceil().max(1.0) as usize;
                for k in 0..parts {
                    let (p, q) = (w[0].lerp(w[1], k as f32 / parts as f32), w[0].lerp(w[1], (k + 1) as f32 / parts as f32));
                    let out = (p + q) * 0.5 + n * 0.6;
                    let before = open.take();
                    // (with water under both sides of it: a bridge, and how far along)
                    let over = if level.wet(p - n * 0.5) && level.wet(q - n * 0.5) { 1.0 + (p.dot(right(n)) + 4096.0).rem_euclid(1024.0) } else { 0.0 };
                    let quad = |m: &mut Mesh, a: [Vec3; 2], b: [Vec3; 2], n: Vec3, what: u32| {
                        let [a0, a1, b0, b1] = [a[0], a[1], b[0], b[1]].map(|v| m.put(v, n, if what == EDGE { Vec2::new(over, v.y - top(Vec2::new(v.x, v.z)) + UP) } else { Vec2::ZERO }, what));
                        if left { m.four(b0, a0, a1, b1) } else { m.four(a0, b0, b1, a1) }
                    };
                    let hi = [p, q].map(|p| Vec3::new(p.x, top(p), p.y));
                    // (nor where another street goes on, or has cut it off)
                    if [0.05, 0.35].iter().all(|d| net.top(m, (p + q) * 0.5 + n * *d, f32::MAX).is_some()) {
                        last = None;
                        ends.extend(before);
                        continue;
                    }
                    if all.has(out) {
                        // what goes on there may begin a little farther out, and lower: a strip of grass goes under it
                        let low = [p, q].map(|p| { let o = p + n * 0.7; Vec3::new(o.x, top(o) - 0.14, o.y) });
                        let uv = [p, q].map(|p| inner(m, p + n * 0.7));
                        let k = [(hi[0], uv[0]), (hi[1], uv[1]), (low[0], uv[0]), (low[1], uv[1])].map(|(v, uv)| m.put(v, Vec3::Y, uv, BANK));
                        if left { m.four(k[2], k[0], k[1], k[3]) } else { m.four(k[0], k[2], k[3], k[1]) }
                        last = None;
                        ends.extend(before);
                        continue;
                    }
                    if level.wet(p + n * 1.5) || level.wet(q + n * 1.5) {
                        let low = [p, q].map(|p| Vec3::new(p.x, level.land(p).min(level.land(p + n * 0.5)) - 0.4, p.y));
                        walls.push(Wall { a: p, b: q, low: low[0].y.min(low[1].y), top: hi[0].y.min(hi[1].y) });
                        quad(m, hi, low, Vec3::new(n.x, 0.0, n.y), EDGE);
                        last = None;
                        ends.extend(before);
                        continue;
                    }
                    let along = (q - p).normalize_or_zero();
                    if before.is_none() {
                        ends.push((p, -along, n, left));
                    }
                    open = Some((q, n, along, left));
                    let (a, b) = (foot(p, n), foot(q, n));
                    let slope = |a: Vec3, b: Vec3| { let d = b - a; Vec3::new(n.x * -d.y, Vec2::new(d.x, d.z).dot(n).max(0.01), n.y * -d.y) };
                    quad(m, hi, [a.0, b.0], slope(hi[0], a.0), BANK);
                    quad(m, [a.0, b.0], [a.1, b.1], slope(a.0, a.1), BANK);
                    if k == 0 {
                        match last { Some(l) => fan(m, p, l, n, left), None if first.is_none() && p == edge[0] => first = Some(n), _ => {} }
                    }
                    last = (k + 1 == parts).then_some(n);
                }
            }
            if let (true, Some(a), Some(b)) = (ring, last, first) {
                fan(m, edge[0], a, b, left);
            }
            ends.extend(open);
        }
        // and where nothing goes on beside its end, it goes down to that side as well
        let net = Feet::of(m, |t| t & 255 != EDGE);
        for (p, a, b, left) in ends {
            let q = p + (a + b).normalize_or_zero() * 0.8;
            if !level.wet(q) && top(p) - level.land(q) > 0.4 && net.top(m, q, f32::MAX).is_none_or(|y| y < top(p) - 0.9) {
                fan(m, p, a, b, left);
            }
        }
    }
}
// what carries feet: not the walls, nor the water of a pond
pub fn carries(c: &City, tag: u32) -> bool {
    match tag & 255 { EDGE => false, AREA => c.areas[(tag >> 8) as usize].ground != Ground::Water, _ => true }
}
// what lies where, by squares
pub const FEET: f32 = 8.0;
pub struct Feet(std::collections::HashMap<(i32, i32), Vec<[u32; 3]>>);
impl Feet {
    // which: by their tags
    pub fn of(m: &Mesh, which: impl Fn(u32) -> bool) -> Feet {
        let mut o = Feet(Default::default());
        for t in m.i.chunks(3).filter(|t| which(m.v[t[0] as usize].tag)) {
            let q = [0, 1, 2].map(|k| { let a = m.v[t[k] as usize].at; Vec2::new(a[0], a[2]) });
            let (a, b) = ((q[0].min(q[1]).min(q[2]) / FEET).floor(), (q[0].max(q[1]).max(q[2]) / FEET).floor());
            (a.x as i32..=b.x as i32).for_each(|i| (a.y as i32..=b.y as i32).for_each(|j| o.0.entry((i, j)).or_default().push([t[0], t[1], t[2]])));
        }
        o
    }
    // the highest piece there that is not above `most`: how high, and its tag
    pub fn under(&self, m: &Mesh, p: Vec2, most: f32) -> Option<(f32, u32)> {
        self.find(m, p, most).map(|(y, t, _)| (y, m.v[t[0] as usize].tag))
    }
    // the same: how high, which triangle, and where in it
    fn find(&self, m: &Mesh, p: Vec2, most: f32) -> Option<(f32, [u32; 3], Vec2)> {
        let c = (p / FEET).floor();
        self.0.get(&(c.x as i32, c.y as i32))?.iter().filter_map(|t| {
            let [a, b, c] = t.map(|k| Vec3::from(m.v[k as usize].at));
            let flat = |v: Vec3| Vec2::new(v.x, v.z);
            let (u, v, w) = (flat(b - a), flat(c - a), p - flat(a));
            let d = u.perp_dot(v);
            if d.abs() < 1e-7 {
                return None;
            }
            let (s, t2) = (w.perp_dot(v) / d, u.perp_dot(w) / d);
            (s >= -1e-4 && t2 >= -1e-4 && s + t2 <= 1.0002).then(|| (a.y + (b.y - a.y) * s + (c.y - a.y) * t2, *t, Vec2::new(s, t2)))
        }).filter(|h| h.0 <= most).max_by(|a, b| a.0.total_cmp(&b.0))
    }
    pub fn top(&self, m: &Mesh, p: Vec2, most: f32) -> Option<f32> {
        self.under(m, p, most).map(|t| t.0)
    }
}
// which places have ground of the city, to half a metre
pub struct Cover {
    pub lo: Vec2,
    n: (usize, usize),
    bits: Vec<u64>,
}
impl Cover {
    fn new(c: &City) -> Cover {
        let all = c.streets.iter().flat_map(|s| &s.line).chain(c.areas.iter().flat_map(|a| &a.edge)).copied().chain(c.lots.iter().map(|l| l.at)).map(v2);
        let (lo, hi) = all.fold((Vec2::ZERO, Vec2::ZERO), |(a, b), p| (a.min(p), b.max(p)));
        let n = ((hi - lo + 200.0) * 2.0).ceil();
        let n = ((n.x as usize).div_ceil(64), n.y as usize);
        Cover { lo: lo - 100.0, n, bits: vec![0; n.0 * n.1] }
    }
    // all pieces of those kinds
    fn add(&mut self, m: &Mesh, which: impl Fn(u32) -> bool) {
        for t in m.i.chunks(3).filter(|t| which(m.v[t[0] as usize].tag & 255)) {
            let q = [0, 1, 2].map(|k| { let a = m.v[t[k] as usize].at; (Vec2::new(a[0], a[2]) - self.lo) * 2.0 });
            let (y0, y1) = (q[0].y.min(q[1].y).min(q[2].y), q[0].y.max(q[1].y).max(q[2].y));
            for j in ((y0 - 0.5).ceil() as i32).max(0)..=((y1 - 0.5).floor() as i32).min(self.n.1 as i32 - 1) {
                let y = j as f32 + 0.5;
                let (mut a, mut b) = (f32::MAX, f32::MIN);
                for k in 0..3 {
                    let (p, r) = (q[k], q[(k + 1) % 3]);
                    if (p.y <= y) != (r.y <= y) {
                        let x = p.x + (r.x - p.x) * (y - p.y) / (r.y - p.y);
                        (a, b) = (a.min(x), b.max(x));
                    }
                }
                for i in ((a - 0.5).ceil() as i32).max(0)..=((b - 0.5).floor() as i32).min(self.n.0 as i32 * 64 - 1) {
                    self.bits[j as usize * self.n.0 + i as usize / 64] |= 1 << (i % 64);
                }
            }
        }
    }
    // how large the box is that it knows
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.n.0 as f32 * 32.0, self.n.1 as f32 * 0.5)
    }
    pub fn has(&self, p: Vec2) -> bool {
        let q = ((p - self.lo) * 2.0).floor();
        q.x >= 0.0 && q.y >= 0.0 && (q.x as usize) < self.n.0 * 64 && (q.y as usize) < self.n.1 && self.bits[q.y as usize * self.n.0 + q.x as usize / 64] >> (q.x as usize % 64) & 1 == 1
    }
    fn near(&self, p: Vec2, r: f32) -> bool {
        self.has(p) || (0..8).any(|k| self.has(p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r))
    }
}
// Round every block of the city runs the outer edge of the pavements: to the next street on the left each time, until one is back
fn blocks(c: &City, laid: &[Laid], corners: &Corners, sides: &std::collections::HashMap<(usize, usize, bool), [f32; 2]>) -> Vec<Vec<Vec2>> {
    let mut seen = vec![[false; 2]; c.streets.len()];
    let mut o = vec![];
    let mut from: Vec<(usize, usize)> = corners.keys().copied().collect();
    from.sort();
    for (mut k, mut end) in from {
        let mut edge: Vec<Vec2> = vec![];
        while !seen[k][end] {
            seen[k][end] = true;
            let (s, l) = (&c.streets[k], &laid[k]);
            let open = |e: usize| sides.get(&(k, e, e == end)).map_or(0.0, |s| s[1]);
            let (from, to) = (l.from + open(0), l.to - open(1));
            let mut at: Vec<f32> = if from < to { vec![from, to] } else { vec![] };
            let mut v = 0.0;
            for w in s.line.windows(2) {
                v += v2(w[0]).distance(v2(w[1]));
                at.extend((v > from + 0.5 && v < to - 0.5).then_some(v));
            }
            at.sort_by(f32::total_cmp);
            let side = (s.half + s.pave) * if end == 0 { 1.0 } else { -1.0 };
            if end == 1 {
                at.reverse();
            }
            edge.extend(at.iter().map(|v| place(s, side, *v)));
            // round the corner to the next
            let Some((next, far)) = corners.get(&(k, 1 - end)) else { break };
            edge.extend(far);
            (k, end) = *next;
        }
        // (the other way round it is what lies outside the city; and what is as large as a farm is land, not a block)
        if edge.len() > 2 && (30.0..90_000.0).contains(&signed(&edge)) {
            o.push(edge);
        }
    }
    o
}
// more than 0: its points go round to the right, seen from above
fn signed(l: &[Vec2]) -> f32 {
    // (from one of them: far from the middle of the city nothing would be left of a small one)
    (1..l.len().max(2) - 1).map(|k| (l[k] - l[0]).perp_dot(l[k + 1] - l[0])).sum::<f32>() * 0.5
}
// a shape with any corners as triangles: one ear after the other, those first that are cut off with the shortest cut
pub fn triangles(edge: &[Vec2]) -> Vec<[Vec2; 3]> {
    let mut l: Vec<Vec2> = edge.to_vec();
    l.dedup_by(|a, b| a.distance(*b) < 0.01);
    if l.len() > 2 && l[0].distance(l[l.len() - 1]) < 0.01 {
        l.pop();
    }
    if signed(&l) < 0.0 {
        l.reverse();
    }
    ears(&l).into_iter().map(|t| t.map(|k| l[k])).collect()
}
// the same by the numbers of its points, which go round to the right
fn ears(edge: &[Vec2]) -> Vec<[usize; 3]> {
    let mut l: Vec<usize> = (0..edge.len()).collect();
    let mut o = vec![];
    while l.len() > 3 {
        let n = l.len();
        let of = |k: usize| [l[(k + n - 1) % n], l[k], l[(k + 1) % n]];
        let mut order: Vec<(f32, usize)> = (0..n).map(|k| { let [a, _, c] = of(k); (edge[a].distance_squared(edge[c]), k) }).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (first none that is flat, nor one with a point on its cut: what goes on beside that point would have a slit there)
        let ear = [-0.001, 0.0].into_iter().find_map(|near| order.iter().map(|o| o.1).find(|k| {
            let i = of(*k);
            let [a, b, c] = i.map(|k| edge[k]);
            let cut = (a - c).normalize_or_zero();
            let inside = |p: Vec2| (b - a).perp_dot(p - a) > 1e-6 && (c - b).perp_dot(p - b) > 1e-6 && cut.perp_dot(p - c) > near && p.distance_squared(a).min(p.distance_squared(c)) > 1e-6;
            cut.perp_dot(b - c) > -near && !l.iter().any(|p| !i.contains(p) && inside(edge[*p]))
        })).unwrap_or(0);
        o.push(of(ear));
        l.remove(ear);
    }
    o.extend((l.len() == 3).then(|| [l[0], l[1], l[2]]));
    o
}
// Halves what is longer than `size`, the longest first, and leaves the rim as it is: what lies beside it has the same points
fn halve(p: &mut Vec<Vec2>, l: &mut Vec<[usize; 3]>, size: f32) {
    for _ in 0..600 {
        let mut edges: std::collections::HashMap<(usize, usize), u32> = Default::default();
        l.iter().for_each(|t| (0..3).for_each(|k| { let (a, b) = (t[k], t[(k + 1) % 3]); *edges.entry((a.min(b), a.max(b))).or_default() += 1 }));
        let far = |e: &(usize, usize)| p[e.0].distance(p[e.1]);
        let Some(e) = edges.into_iter().filter(|e| e.1 == 2).map(|e| e.0).filter(|e| far(e) > size).max_by(|a, b| far(a).total_cmp(&far(b)).then(a.cmp(b))) else { return };
        let m = p.len();
        p.push((p[e.0] + p[e.1]) * 0.5);
        for i in 0..l.len() {
            let t = l[i];
            if let Some(k) = (0..3).find(|k| { let (a, b) = (t[*k], t[(k + 1) % 3]); (a.min(b), a.max(b)) == e }) {
                l[i] = [t[k], m, t[(k + 2) % 3]];
                l.push([m, t[(k + 1) % 3], t[(k + 2) % 3]]);
            }
        }
    }
}
// a triangle cut along the lines of a grid that lies that way: a strip of kilometres becomes a row of squares, not of needles
fn cells(t: [Vec2; 3], way: Vec2, size: f32) -> Vec<[Vec2; 3]> {
    let mut parts = vec![t.to_vec()];
    for n in [way, right(way)] {
        parts = parts.into_iter().flat_map(|p| {
            let on = |p: Vec2| p.dot(n) / size;
            let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(on(*q)), a.1.max(on(*q))));
            let mut o = vec![];
            let mut rest = p;
            for k in (lo + 1e-3).floor() as i32 + 1..(hi - 1e-3).ceil() as i32 {
                // what lies on both sides of one of its lines
                let (mut a, mut b) = (vec![], vec![]);
                for i in 0..rest.len() {
                    let (p, q) = (rest[i], rest[(i + 1) % rest.len()]);
                    let (x, y) = (on(p) - k as f32, on(q) - k as f32);
                    if x <= 0.0 { a.push(p) }
                    if x >= 0.0 { b.push(p) }
                    if x * y < 0.0 {
                        // (from the same end each time, so that both neighbours of an edge get the same point)
                        let c = if (p.x, p.y) < (q.x, q.y) { p.lerp(q, x / (x - y)) } else { q.lerp(p, y / (y - x)) };
                        a.push(c);
                        b.push(c);
                    }
                }
                o.push(a);
                rest = b;
            }
            o.push(rest);
            o
        }).collect();
    }
    parts.into_iter().filter(|p| p.len() > 2).flat_map(|p| (2..p.len()).map(move |k| [p[0], p[k - 1], p[k]]).collect::<Vec<_>>()).filter(|t| (t[1] - t[0]).perp_dot(t[2] - t[0]).abs() > 1e-4).collect()
}

// ---- what the ground is made of, for wheels, hooves and steps
#[allow(dead_code)] // (Cobbles come with the years)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Under { Asphalt, Setts, Cobbles, Earth, Flags, Concrete, Gravel, Grass, Rails, Water }
pub fn made_of(c: &City, tag: u32) -> Under {
    let k = (tag >> 8) as usize;
    match tag & 255 {
        ROAD | CROSSING => match paving(&c.streets[k], c.year) { Paving::Earth => Under::Earth, Paving::Cobbles => Under::Cobbles, Paving::Setts => Under::Setts, Paving::Asphalt => Under::Asphalt },
        KERBS | PAVEMENT => match paving(&c.streets[k], c.year) { Paving::Earth => Under::Earth, Paving::Cobbles => Under::Cobbles, _ => Under::Flags },
        PATH => if c.year < 1930 { Under::Earth } else { Under::Gravel },
        YARD => match laid::cover(&c.lots[k], c.year) { G_FLAGS => Under::Flags, G_TAR => Under::Asphalt, G_CONCRETE => Under::Concrete, G_SETTS => Under::Setts, G_EARTH => Under::Earth, _ => Under::Grass },
        AREA => match c.areas[k].ground { Ground::Square => Under::Flags, Ground::Rail => Under::Rails, Ground::Empty => Under::Earth, Ground::Water => Under::Water, _ => Under::Grass },
        _ => Under::Grass,
    }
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
// a number of its own for every street
fn key(k: u32) -> u32 {
    worldsim::grid::hash(k ^ 0x51ee)
}
// a street: half, pave, from, to | how wide a lane is, where the directions part, the crossings for walkers | class, lanes, parks, lights and paving, key | stop lines
pub fn told_street(s: &Street, l: &Laid, k: u32, year: u16) -> Told {
    // (from the first place at the kerb to the last)
    let (a, b) = l.bays().filter(|_| strip(s) > 0.0).fold((1e9f32, -1e9f32), |o, v| (o.0.min(v - laid::BAY * 0.5), o.1.max(v + laid::BAY * 0.5)));
    Told {
        a: [s.half, s.pave, l.from, l.to],
        b: [lane(s), parting(s), l.zebra[0], l.zebra[1]],
        c: [s.class as u32, s.lanes[0] as u32 | (s.lanes[1] as u32) << 8, (b > a) as u32 | (l.lights[0] as u32) << 1 | (l.lights[1] as u32) << 2 | (paving(s, year) as u32) << 3, key(k)],
        d: [l.stop(0), l.stop(1), a, b],
    }
}
// the ground of a building: half of it, half of the building | way, middle | what covers it, key
#[allow(unused_imports)]
pub use laid::{G_CONCRETE, G_EARTH, G_FLAGS, G_GARDEN, G_LAWN, G_SETTS, G_TAR};
pub fn told_yard(l: &Lot, year: u16) -> Told {
    Told { a: [l.yard.0, l.yard.1, l.half.0, l.half.1], b: [l.way, l.at.0, l.at.1, 0.0], c: [laid::cover(l, year), l.key, l.build as u32, l.year as u32], d: [0.0; 4] }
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
    pub fn closed(c: &City) {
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
            if what == EDGE || what == BANK {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (one[t[k] as usize], one[t[(k + 1) % 3] as usize]);
                if a != b {
                    *edges.entry((a, b)).or_default() += 1;
                }
            }
        }
        // what has no partner is on the outer rim: at the height of the blocks, where a street of this small city ends, or at the foot of a bank
        let open: Vec<_> = edges.iter().filter(|((a, b), n)| edges.get(&(*b, *a)).copied().unwrap_or(0) != **n).map(|e| e.0).collect();
        let mid = v2(c.nodes[0].at);
        for (a, b) in open {
            let (a, b) = (place(*a), place(*b));
            let far = Vec2::new(a.x, a.z).distance(mid);
            assert!((a.y - UP).abs() < 0.02 && (b.y - UP).abs() < 0.02 || far > 60.0, "a gap in the ground {far:.1} m from the crossing: {a:?} {b:?}");
        }
        // and nothing lies twice: the ground of all pieces together is as large as what they cover
        let area: f32 = p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 < EDGE).map(|t| { let q = [0, 1, 2].map(|k| Vec3::from(p.mesh.v[t[k] as usize].at)); (q[1] - q[0]).cross(q[2] - q[0]).y * 0.5 }).sum();
        let mut all = Cover::new(c);
        all.add(&p.mesh, |k| k < EDGE);
        let covers = all.bits.iter().map(|b| b.count_ones()).sum::<u32>() as f32 * 0.25;
        assert!((area - covers).abs() < covers * 0.012 + 3.0, "{area:.0} m2 of ground cover {covers:.0} m2: {:?}", c.streets.iter().map(|s| (s.line.clone(), s.half, s.pave)).collect::<Vec<_>>());
    }
    // how many square metres of pavement and kerb lie over a roadway, and where the most of it is
    pub fn over(c: &City, p: &Plan) -> (f32, Vec2) {
        let (mut a, mut b) = (Cover::new(c), Cover::new(c));
        a.add(&p.mesh, |k| k == ROAD || k == CROSSING);
        b.add(&p.mesh, |k| k == PAVEMENT || k == KERBS);
        let mut at: HashMap<(i32, i32), (u32, Vec2)> = HashMap::new();
        let mut sum = 0;
        for (n, (x, y)) in a.bits.iter().zip(&b.bits).enumerate().filter(|b| b.1 .0 & b.1 .1 != 0) {
            let k = (x & y).count_ones();
            let q = a.lo + Vec2::new(((n % a.n.0) * 32 + 16) as f32, (n / a.n.0) as f32 * 0.5);
            let e = at.entry(((q.x / 32.0) as i32, (q.y / 32.0) as i32)).or_insert((0, q));
            e.0 += k;
            sum += k;
        }
        (sum as f32 * 0.25, at.values().max_by_key(|e| e.0).map_or(Vec2::ZERO, |e| e.1))
    }
    // places on the streets of a plan that have no ground: of so many that are looked at
    pub fn holes(c: &City, p: &Plan, many: u32) -> Vec<Vec2> {
        let net = Feet::of(&p.mesh, |t| t & 255 != EDGE);
        let way = Feet::of(&p.mesh, |t| t & 255 <= PATH);
        let blocks = p.mesh.v.iter().any(|v| v.tag & 255 == BLOCK);
        (0..many).filter_map(|n| {
            let die = |k: u32| (worldsim::grid::hash(n * 11 + k) >> 8) as f32 / 16777216.0;
            let s = &c.streets[(die(0) * c.streets.len() as f32) as usize % c.streets.len()];
            let long = laid::long(s);
            // (beside the few streets of a test there are no blocks: where a wide pavement goes over into a narrow one, nothing lies beside it)
            let u = (die(1) * 2.0 - 1.0) * if blocks { s.half + s.pave - 0.05 } else { s.half - 0.05 };
            let q = place(s, u, 1.0 + (long - 2.0).max(0.0) * die(2));
            if u.abs() < s.half { &way } else { &net }.top(&p.mesh, q, f32::MAX).is_none().then_some(q)
        }).collect()
    }
    // two crossings, `gap` apart, that both have streets to the sides
    pub fn pair(gap: f32, left: &[f32], right: &[f32], half: f32, pave: f32) -> City {
        let mut c = City { year: 2026, names: vec!["Pair".into()], ..Default::default() };
        c.nodes = vec![Node { at: (0.0, 0.0), lights: false }, Node { at: (gap, 0.0), lights: false }];
        let street = |c: &mut City, from: u32, to: u32| { let line = vec![c.nodes[from as usize].at, c.nodes[to as usize].at]; c.streets.push(Street { class: Class::Street, name: 0, from, to, lanes: [1, 1], parks: false, half, pave, line }) };
        street(&mut c, 0, 1);
        for (n, way) in left.iter().map(|w| (0, w)).chain(right.iter().map(|w| (1, w))) {
            let at = c.nodes[n as usize].at;
            c.nodes.push(Node { at: (at.0 + way.to_radians().cos() * 113.3, at.1 + way.to_radians().sin() * 113.3), lights: false });
            let to = c.nodes.len() as u32 - 1;
            street(&mut c, n, to);
        }
        c
    }
    #[test]
    fn close_crossings_are_one() {
        let mut most = 0.0f32;
        for gap in [9.0, 13.0, 18.0, 24.0, 31.0, 40.0] {
            for (half, pave) in [(3.0, 2.0), (5.6, 3.0), (6.6, 4.0)] {
                for (l, r) in [(vec![90.0, 180.0, 270.0], vec![270.0, 0.0, 90.0]), (vec![180.0, 90.0], vec![0.0, 270.0]), (vec![152.0, 180.0], vec![0.0, 28.0]), (vec![90.0, 208.0], vec![332.0, 60.0]), (vec![62.0, 180.0, 240.0], vec![0.0, 118.0]), (vec![118.0, 180.0], vec![62.0, 0.0])] {
                    let c = pair(gap, &l, &r, half, pave);
                    let p = plan(&c, &Level::flat());
                    let (a, at) = over(&c, &p);
                    most = most.max(a);
                    assert!(a < 1.0, "{gap} m apart, streets {l:?} and {r:?}, {half} m: {a:.1} m2 of pavement on the roadway near {at}");
                }
            }
        }
        println!("at most {most:.2} m2 of pavement on a roadway");
    }
    // However narrow the angle between two streets: no pavement on a roadway, no hole beside it
    #[test]
    fn streets_part_at_any_angle() {
        let mut most = 0.0f32;
        for way in [3.0f32, 6.0, 9.0, 12.0, 16.0, 20.0, 25.0, 30.0, 36.0, 45.0, 60.0] {
            for (a, b) in [((5.6, 3.0), (5.6, 3.0)), ((6.6, 4.0), (3.0, 2.0)), ((3.0, 2.0), (8.6, 3.8)), ((5.6, 3.0), (3.0, 0.0)), ((3.0, 0.0), (5.6, 3.0)), ((3.0, 0.0), (4.0, 0.0))] {
                for c in [star((0.0, 0.0), &[(0.0, a.0, a.1), (way, b.0, b.1), (190.0, 5.6, 3.0)], 160.0), star((3000.0, -2000.0), &[(way, b.0, b.1), (way * 2.0, a.0, a.1), (170.0, 6.6, 4.0), (0.0, a.0, a.1), (270.0, 3.0, 2.0)], 70.0)] {
                    let p = plan(&c, &Level::flat());
                    let ((m, at), l) = (over(&c, &p), holes(&c, &p, 4000));
                    most = most.max(m);
                    assert!(m < 1.0, "{way} degrees, {a:?} and {b:?}: {m:.1} m2 of pavement on the roadway near {at}");
                    // (a seam a hair wide may be hit once. Where a wide street hides under a narrow one for forty metres, its far side begins only there: no plan has
                    // two streets closer than 28 degrees)
                    assert!(l.len() < 3 || way < 20.0, "{way} degrees, {a:?} and {b:?}: {} of 4000 places have no ground, one is {}", l.len(), l[0]);
                }
            }
        }
        println!("at most {most:.2} m2 of pavement on a roadway");
    }
    // and one that goes over another without a crossing (a motorway that the streets do not know of)
    #[test]
    fn a_kerb_ends_at_a_roadway() {
        for way in [90.0f32, 70.0, 40.0] {
            let mut c = star((0.0, 0.0), &[(0.0, 12.0, 0.0), (180.0, 12.0, 0.0)], 150.0);
            let d = Vec2::from_angle(way.to_radians()) * 120.0;
            c.nodes.extend([d, -d].map(|p| Node { at: (p.x, p.y), lights: false }));
            c.streets.push(Street { class: Class::Street, name: 0, from: 3, to: 4, lanes: [1, 1], parks: false, half: 5.3, pave: 2.6, line: vec![(d.x, d.y), (-d.x, -d.y)] });
            let p = plan(&c, &Level::flat());
            assert!(over(&c, &p).0 < 1.0 && holes(&c, &p, 4000).len() < 3);
            // whoever drives along it stays down
            let net = Feet::of(&p.mesh, |t| t & 255 != EDGE);
            assert!((-300..300).all(|x| net.top(&p.mesh, Vec2::new(x as f32 * 0.4, 6.0), f32::MAX).is_some_and(|y| y < 0.25)));
            assert!(p.mesh.i.chunks(3).any(|t| { let q = [0, 1, 2].map(|k| Vec3::from(p.mesh.v[t[k] as usize].at)); let n = (q[1] - q[0]).cross(q[2] - q[0]); p.mesh.v[t[0] as usize].tag & 255 == KERBS && n.y.abs() < 1e-4 && n.length() > 0.01 }), "it was cut off without a face");
        }
    }
    // land with hummocks and holes
    pub fn rough(p: Vec2) -> f32 {
        20.0 + (p.x * 0.011).sin() * 3.0 + (p.y * 0.013 + 1.0).cos() * 2.5 + (p.x * 0.31).sin() * (p.y * 0.27).cos() * 0.55 + (p.x * 0.093 + p.y * 0.071).sin() * 0.5
    }
    // Whoever comes from the land gets onto the pavement, and whoever leaves it gets back: with steps no higher than a stair. How many ways, how many of them
    // failed, how many end at water; and how often somebody got under the city on one of those
    pub fn walks(c: &City, p: &Plan, level: &Level, many: usize) -> (usize, usize, usize, usize) {
        let net = Feet::of(&p.mesh, |t| carries(c, t));
        // (as downtown::Town::top has it)
        let ground = |q: Vec2, y: f32| net.top(&p.mesh, q, f32::MAX).filter(|h| *h <= y + 0.5 || *h < y + 1.6 && !level.wet(q)).unwrap_or(f32::MIN).max(level.land(q));
        let mut walls: HashMap<(i32, i32), Vec<Wall>> = HashMap::new();
        for w in &p.walls {
            let (a, b) = ((w.a.min(w.b) / 8.0).floor(), (w.a.max(w.b) / 8.0).floor());
            (a.x as i32 - 1..=b.x as i32 + 1).for_each(|i| (a.y as i32 - 1..=b.y as i32 + 1).for_each(|j| walls.entry((i, j)).or_default().push(*w)));
        }
        // (a wall stops whoever stands lower than it)
        let stops = |a: Vec2, b: Vec2, y: f32| walls.get(&((a.x / 8.0).floor() as i32, (a.y / 8.0).floor() as i32)).into_iter().flatten().any(|w| {
            let (d, e, g) = (b - a, w.b - w.a, w.a - a);
            let k = d.perp_dot(e);
            let (s, t) = (g.perp_dot(e) / k, g.perp_dot(d) / k);
            k.abs() > 1e-6 && (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) && w.top > y + 0.5
        });
        let (mut ways, mut bad, mut wet, mut under) = (0, 0, 0, 0);
        for n in 0..many as u32 {
            let die = |k: u32| (worldsim::grid::hash(n * 13 + k) >> 8) as f32 / 16777216.0;
            let k = ((die(0) * c.streets.len() as f32) as usize).min(c.streets.len() - 1);
            let (s, l) = (&c.streets[k], &p.laid[k]);
            if l.to - l.from < 1.0 || s.class == Class::Footway {
                continue;
            }
            let side = if die(1) < 0.5 { -1.0 } else { 1.0 };
            let v = l.from + (l.to - l.from) * die(2);
            let (a, b) = (place(s, side * (s.half + s.pave + 14.0), v), place(s, side * (s.half + s.pave - 0.5).max(s.half - 0.5), v));
            let mut water = (0..30).any(|k| level.wet(b.lerp(a, k as f32 / 29.0)));
            // out, from the pavement, and in again
            let steps = (a.distance(b) / 0.25) as usize;
            let mut y = ground(b, level.at(b) + STEP);
            let (from, mut ok, mut was, mut low) = (y, true, b, false);
            for q in (0..=steps).map(|k| b.lerp(a, k as f32 / steps as f32)).chain((0..=steps).map(|k| a.lerp(b, k as f32 / steps as f32))) {
                if stops(was, q, y) {
                    break;
                }
                // (over a quay wall: down to the water)
                water |= stops(was, q, f32::MIN);
                let g = ground(q, y);
                if ok && !water && (g - y).abs() >= 0.51 && bad < 12 {
                    println!("    street {k} {:?} {:.0} m, side {side}, at {v:.0} of {:.0}..{:.0}: from {y:.2} to {g:.2} at {q}, land {:.2}, ground of the city {:?}; {:.1} m from the kerb", s.class, l.long, l.from, l.to, level.land(q), net.under(&p.mesh, q, 1e9).map(|t| (t.0, t.1 & 255)), q.distance(b));
                }
                ok &= (g - y).abs() < 0.51;
                // (under a bridge one stands in the river)
                low |= !level.wet(q) && net.top(&p.mesh, q, f32::MAX).is_some_and(|t| t > g + 0.5);
                (y, was) = (g, q);
            }
            if water {
                wet += 1;
                if low && under < 6 {
                    println!("    under the city beside water: street {k}, side {side}, at {v:.0} of {:.0}..{:.0}, {b} to {a}, {:?}", l.from, l.to, s.class);
                }
                under += low as usize;
            } else {
                ways += 1;
                bad += (!ok || (y - from).abs() > 0.2) as usize;
            }
        }
        (ways, bad, wet, under)
    }
    #[test]
    fn one_walks_in_from_the_land() {
        let arms = [(0.0, 6.6, 4.0), (90.0, 5.6, 3.0), (180.0, 6.6, 4.0), (270.0, 5.6, 3.0)];
        // (one of its streets has no pavement; in the last one water stands wherever the land is low)
        let bare = [(0.0, 6.6, 4.0), (90.0, 5.6, 0.0), (180.0, 6.6, 4.0), (225.0, 5.6, 3.0), (270.0, 5.6, 0.0)];
        for (c, sea) in [(City::sample(), 0.0), (star((0.0, 0.0), &arms, 80.0), 0.0), (star((0.0, 0.0), &bare, 80.0), 0.0), (City::sample(), 18.6), (star((150.0, 90.0), &arms, 120.0), 20.2)] {
            let level = Level::new(Vec2::splat(-400.0), Vec2::splat(400.0), move |p| (rough(p), sea));
            let p = plan(&c, &level);
            let (ways, bad, wet, under) = walks(&c, &p, &level, 900);
            println!("{ways} ways out and in, {bad} of them failed; {wet} end at water, {under} of them under the city");
            assert!(ways + wet > 500 && bad == 0 && under == 0 && (wet > 50) == (sea > 0.0));
            // and the land comes through nowhere
            let mut through = 0;
            for t in p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 < EDGE) {
                let q = [0, 1, 2].map(|k| Vec3::from(p.mesh.v[t[k] as usize].at));
                let m = (q[0] + q[1] + q[2]) / 3.0;
                through += (rough(Vec2::new(m.x, m.z)) > m.y + 0.03) as usize;
            }
            assert!(through * 500 < p.mesh.i.len() / 3, "{through} pieces under the land");
        }
    }
    #[test]
    fn a_railway_is_a_row_of_squares() {
        let mut c = star((0.0, 0.0), &[(0.0, 6.6, 4.0), (90.0, 5.6, 3.0)], 80.0);
        c.areas.push(Area { ground: Ground::Rail, name: worldsim::city::NONE, edge: vec![(30.0, -2500.0), (42.0, -2500.0), (42.0, 2500.0), (30.0, 2500.0)] });
        let p = plan(&c, &Level::flat());
        let rail: Vec<_> = p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 == AREA).collect();
        println!("{} triangles for 5 km", rail.len());
        assert!(rail.len() < 8000);
        // and in a street the rails lie in it, not on it
        let y = rail.iter().flat_map(|t| t.iter()).map(|k| p.mesh.v[*k as usize].at).filter(|a| a[2].abs() < 6.0).map(|a| a[1]).fold(f32::MIN, f32::max);
        assert!(y < 0.0, "rails {y} m over the roadway");
    }
    // Out in the country it follows the land, however far it goes
    #[test]
    fn a_railway_follows_the_land() {
        let hills = |p: Vec2| (40.0 + (p.x * 0.004).sin() * 18.0 + (p.y * 0.003).cos() * 15.0 + rough(p) * 0.1, 0.0);
        let mut c = star((0.0, 0.0), &[(0.0, 6.6, 4.0), (90.0, 5.6, 3.0)], 80.0);
        c.areas.push(Area { ground: Ground::Rail, name: worldsim::city::NONE, edge: vec![(30.0, -1800.0), (42.0, -1800.0), (42.0, 1800.0), (30.0, 1800.0)] });
        let level = Level::of(&c, hills);
        let p = plan(&c, &level);
        let off: Vec<f32> = p.mesh.i.chunks(3).filter(|t| p.mesh.v[t[0] as usize].tag & 255 == AREA).map(|t| { let a = p.mesh.v[t[0] as usize].at; a[1] - hills(Vec2::new(a[0], a[2])).0 }).collect();
        let (lo, hi) = off.iter().fold((f32::MAX, f32::MIN), |a, y| (a.0.min(*y), a.1.max(*y)));
        println!("rails lie {lo:.2} to {hi:.2} m over the land");
        assert!(lo > -0.15 && hi < 2.0);
    }
    // plans that no maker should write, but that must not end the game
    #[test]
    fn odd_plans_are_borne() {
        let mut c = pair(0.5, &[90.0, 180.0], &[0.0, 270.0], 4.0, 2.0);
        c.areas.push(Area { ground: Ground::Park, name: worldsim::city::NONE, edge: vec![] });
        plan(&c, &Level::flat());
        plan(&City::default(), &Level::flat());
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
        // any three to five, 35 degrees apart at the least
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
        // straight down from anywhere between the outer streets one meets ground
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
}
