// The countryside round towns and farms: fields with their crops, stone walls, hedges, rail fences and orchards. Nothing of it
// is stored in a world: it is laid out at loading from where towns, farms, houses and ways are, so old worlds have it too, and
// the same world has the same fields on every PC. The ground, the grass and the trees learn of a field through `towns::pack`
// (`field_at` in common.wgsl); what stands on its edges is drawn here (country.wgsl), only near the camera
use super::*;
use crate::towns::{off, Look3};
use glam::{DVec2, Vec2};
use std::collections::HashMap;
use worldsim::grid::hash;
use worldsim::people::trades;

const LONG: f64 = 262144.0; // the world closes on itself
// crops and kinds of edge: the same numbers are in common.wgsl, site.wgsl and grassgen.wgsl
pub const PASTURE: u8 = 0;
pub const WHEAT: u8 = 1;
pub const PLOUGHED: u8 = 2;
pub const GREENS: u8 = 3;
pub const HAY: u8 = 4;
pub const ORCHARD: u8 = 5;
pub const GLADE: u8 = 6; // round a landmark: no wood grows there, and the ground is left as it was
pub const WALL: u8 = 0;
pub const HEDGE: u8 = 1;
pub const FENCE: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub at: DVec2,   // its middle, from the middle of the world
    pub along: Vec2, // the way of its first side
    pub half: Vec2,
    pub crop: u8,
    pub edge: u8,
    sides: u8, // which of its four sides carry the edge
    seed: u32,
}
impl Field {
    pub fn code(&self) -> u32 {
        self.crop as u32 + 8 * self.edge as u32
    }
    // ground that is kept clear and has no edge
    pub fn bare(at: DVec2, along: Vec2, half: Vec2) -> Field {
        Field { at, along, half, crop: GLADE, edge: WALL, sides: 0, seed: 0 }
    }
    fn back(&self) -> Vec2 {
        Vec2::new(-self.along.y, self.along.x)
    }
    fn place(&self, q: Vec2) -> DVec2 {
        self.at + (self.along * q.x + self.back() * q.y).as_dvec2()
    }
    fn mine(&self, p: DVec2) -> Vec2 {
        let d = off(self.at, p);
        Vec2::new(d.dot(self.along), d.dot(self.back()))
    }
    // the two ends of one of its sides, in its own measure
    fn side(&self, s: usize) -> (Vec2, Vec2) {
        let h = self.half;
        let c = [Vec2::new(-h.x, -h.y), Vec2::new(h.x, -h.y), Vec2::new(h.x, h.y), Vec2::new(-h.x, h.y)];
        (c[s], c[(s + 1) % 4])
    }
}

// What the fields are laid out round and have to keep off
#[derive(Default)]
pub struct Around {
    pub towns: Vec<(DVec2, f32)>,         // middle, how wide
    pub farms: Vec<(DVec2, f32)>,         // where, which way it looks
    pub houses: Vec<(DVec2, Vec2, Vec2)>, // middle, way, half
    pub ways: Vec<(DVec2, DVec2, f32)>,   // from, to, how wide
}
// ground height and water level
pub type Land<'a> = &'a dyn Fn(f64, f64) -> (f32, f32);
// how much rain falls there, 0..255
pub type Rain<'a> = &'a dyn Fn(f64, f64) -> u32;

fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}
fn mix(a: u32, b: u32) -> u32 {
    hash(a.wrapping_mul(0x9e37_79b9) ^ b)
}
fn spot_hash(p: DVec2, size: f64) -> u32 {
    mix(hash((p.x / size).floor() as i64 as u32), (p.y / size).floor() as i64 as u32)
}

// ---- what lies where, so that nothing is laid over something else
const CELL: f64 = 64.0;
#[derive(Default)]
struct Grid(HashMap<(i32, i32), Vec<u32>>);
impl Grid {
    fn cells(at: DVec2, reach: f64) -> impl Iterator<Item = (i32, i32)> {
        let c = |v: f64| (v / CELL).floor() as i32;
        (c(at.y - reach)..=c(at.y + reach)).flat_map(move |j| (c(at.x - reach)..=c(at.x + reach)).map(move |i| (i, j)))
    }
    fn file(&mut self, at: DVec2, reach: f32, k: u32) {
        Grid::cells(at, reach as f64).for_each(|c| self.0.entry(c).or_default().push(k));
    }
    fn near(&self, at: DVec2, reach: f32) -> Vec<u32> {
        let mut v: Vec<u32> = Grid::cells(at, reach as f64).filter_map(|c| self.0.get(&c)).flatten().copied().collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}
// do two turned rectangles overlap?
pub fn meet(a: (DVec2, Vec2, Vec2), b: (DVec2, Vec2, Vec2)) -> bool {
    let d = off(a.0, b.0);
    let axes = |along: Vec2| [along, Vec2::new(-along.y, along.x)];
    let (ax, bx) = (axes(a.1), axes(b.1));
    ax.iter().chain(&bx).all(|n| {
        let reach = |x: [Vec2; 2], h: Vec2| h.x * x[0].dot(*n).abs() + h.y * x[1].dot(*n).abs();
        d.dot(*n).abs() < reach(ax, a.2) + reach(bx, b.2)
    })
}
// does a piece of way come into the field, grown by `by`?
fn crossed(f: &Field, a: DVec2, b: DVec2, by: f32) -> bool {
    let (p, q) = (f.mine(a), f.mine(b));
    let h = f.half + Vec2::splat(by);
    let d = q - p;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..2 {
        if d[k].abs() < 1e-6 {
            if p[k].abs() > h[k] {
                return false;
            }
        } else {
            let (u, v) = ((-h[k] - p[k]) / d[k], (h[k] - p[k]) / d[k]);
            (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
        }
    }
    t0 <= t1
}
// dry, and nowhere too steep to plough
fn farmable(f: &Field, land: Land) -> bool {
    let mut h = [[0.0f32; 3]; 3];
    for j in 0..3 {
        for i in 0..3 {
            let p = f.place(f.half * Vec2::new(i as f32 - 1.0, j as f32 - 1.0));
            let (ground, water) = land(p.x, p.y);
            if water > ground - 0.3 {
                return false;
            }
            h[j][i] = ground;
        }
    }
    let flat = |a: f32, b: f32, over: f32| (a - b).abs() < 0.18 * over;
    (0..3).all(|j| (0..2).all(|i| flat(h[j][i], h[j][i + 1], f.half.x) && flat(h[i][j], h[i + 1][j], f.half.y)))
}

// The fields lie in bands of uneven depth, each cut into fields of uneven length that share their edge, a little out of true with
// one another; between one band and the next there is a lane
const BAND: (f32, f32) = (30.0, 58.0); // how deep, from and to
const LONGS: (f32, f32) = (26.0, 84.0); // how long
const SHARED: f32 = 1.2; // between two fields with one edge between them
const LANE: f32 = 3.6;

pub fn lay(a: &Around, land: Land, rain: Rain) -> Vec<Field> {
    let mut taken = Grid::default(); // houses (< ways_at), ways
    let ways_at = a.houses.len() as u32;
    for (k, h) in a.houses.iter().enumerate() {
        taken.file(h.0, h.2.length() + 8.0, k as u32);
    }
    for (k, w) in a.ways.iter().enumerate() {
        let d = off(w.0, w.1);
        let n = (d.length() / 48.0).ceil().max(1.0) as i32;
        for i in 0..n {
            taken.file(w.0 + (d * ((i as f32 + 0.5) / n as f32)).as_dvec2(), 28.0, ways_at + k as u32);
        }
    }
    let mut own = Grid::default();
    let mut fields: Vec<Field> = vec![];
    let free = |f: &Field, fields: &[Field], own: &Grid| {
        let r = f.half.length() + 8.0;
        let hit = taken.near(f.at, r).into_iter().any(|k| {
            if k < ways_at {
                let h = a.houses[k as usize];
                meet((f.at, f.along, f.half), (h.0, h.1, h.2 + Vec2::splat(7.0)))
            } else {
                let w = a.ways[(k - ways_at) as usize];
                crossed(f, w.0, w.1, w.2 * 0.5 + 1.6)
            }
        });
        !hit && !own.near(f.at, r).into_iter().any(|k| {
            let o = &fields[k as usize];
            meet((f.at, f.along, f.half + Vec2::splat(SHARED * 0.5)), (o.at, o.along, o.half + Vec2::splat(SHARED * 0.5 - 0.05)))
        })
    };
    // farms have the first claim on the land, then the towns round about
    let farms = a.farms.iter().map(|f| (f.0, f.1, 0.0f32, 190.0f32));
    let towns = a.towns.iter().map(|t| (t.0, unit(spot_hash(t.0, 16.0)) * std::f32::consts::PI, t.1 * 0.3, t.1 + (t.1 * 1.3).clamp(160.0, 450.0)));
    for (mid, way, inner, outer) in farms.chain(towns).collect::<Vec<_>>() {
        let seed = spot_hash(mid, 8.0);
        let along = Vec2::from_angle(way);
        let back = Vec2::new(-along.y, along.x);
        let mut bands = vec![];
        let mut v = -outer;
        while v < outer {
            let deep = BAND.0 + unit(mix(seed, bands.len() as u32 ^ 0x1234)) * (BAND.1 - BAND.0);
            bands.push((v, deep));
            v += deep + LANE;
        }
        for (j, &(v, deep)) in bands.iter().enumerate() {
            // each band leans a little its own way
            let lean = (unit(mix(seed, j as u32 ^ 0x4321)) - 0.5) * 0.16;
            let turned = Vec2::from_angle(way + lean);
            let mut u = -outer - unit(mix(seed, j as u32)) * LONGS.1;
            let mut i = 0u32;
            while u < outer {
                let g = mix(mix(seed, i ^ 0x5151), j as u32);
                let long = LONGS.0 + unit(mix(g, 1)).powi(2) * (LONGS.1 - LONGS.0);
                let c = mid + (along * (u + long * 0.5) + back * (v + deep * 0.5 + (u + long * 0.5) * lean)).as_dvec2();
                u += long + SHARED;
                i += 1;
                let dist = off(mid, c).length();
                // thinning out towards the rim, into open country
                let rim = ((dist / outer - 0.6) / 0.4).clamp(0.0, 1.0);
                if dist > outer || dist < inner || unit(g) < rim * 0.85 {
                    continue;
                }
                // not all as deep as the band
                let half = Vec2::new(long, deep * (1.0 - 0.28 * unit(mix(g, 2)).powi(2))) * 0.5;
                // where the whole one has no room, a smaller one may
                for (k, (part, at)) in [(Vec2::ONE, Vec2::ZERO), (Vec2::new(0.47, 1.0), Vec2::new(-0.53, 0.0)), (Vec2::new(0.47, 1.0), Vec2::new(0.53, 0.0)), (Vec2::new(1.0, 0.46), Vec2::new(0.0, -0.54)), (Vec2::new(1.0, 0.46), Vec2::new(0.0, 0.54))].into_iter().enumerate() {
                    let h = half * part;
                    if h.min_element() < 7.0 {
                        continue;
                    }
                    let p = c + (turned * (at.x * half.x) + Vec2::new(-turned.y, turned.x) * (at.y * half.y)).as_dvec2();
                    let mut f = Field { at: p, along: turned, half: h, crop: 0, edge: 0, sides: 0, seed: mix(g, k as u32) };
                    if !free(&f, &fields, &own) || !farmable(&f, land) {
                        continue;
                    }
                    (f.crop, f.edge) = kinds(&f, land, rain, dist < outer * 0.55);
                    own.file(f.at, f.half.length() + LANE, fields.len() as u32);
                    fields.push(f);
                    if k == 0 {
                        break;
                    }
                }
            }
        }
    }
    // Which sides carry the edge: not where a field laid before lies just across the strip, it has one there already
    for k in 0..fields.len() {
        let f = fields[k];
        let mut sides = 0;
        for s in 0..4 {
            let (p, q) = f.side(s);
            let m = (p + q) * 0.5;
            let beyond = f.place(m + m.normalize_or_zero() * (SHARED + 0.8));
            let next = own.near(beyond, 1.0).into_iter().any(|o| {
                let o = &fields[o as usize];
                let v = o.mine(beyond).abs();
                (o.at != f.at) && v.x < o.half.x && v.y < o.half.y && ((o.at.x, o.at.y) < (f.at.x, f.at.y))
            });
            if !next {
                sides |= 1 << s;
            }
        }
        fields[k].sides = sides;
    }
    fields
}
// what grows there and what goes round it: the same for a stretch of country, with some dice for the single field
fn kinds(f: &Field, land: Land, rain: Rain, near: bool) -> (u8, u8) {
    let wet = rain(f.at.x, f.at.y);
    let region = spot_hash(f.at, 2500.0);
    // stony and high ground gives walls, wet ground hedges, the rest rails; every region has its habit
    let high = land(f.at.x, f.at.y).0 > 420.0;
    let usual = if high { WALL } else if wet > 140 { HEDGE } else { [WALL, HEDGE, FENCE][(region % 3) as usize] };
    let h = mix(f.seed, 7);
    let edge = if unit(h) < 0.78 { usual } else { [WALL, HEDGE, FENCE][(h % 3) as usize] };
    // shares of pasture, wheat, ploughed, greens, hay, orchard
    let mut share = [24.0f32, 28.0, 14.0, 14.0, 16.0, if near { 7.0 } else { 0.0 }];
    share[(mix(region, 3) % 5) as usize] *= 2.2;
    if high {
        share[WHEAT as usize] = 2.0;
        share[PASTURE as usize] += 30.0;
    }
    let mut t = unit(mix(f.seed, 11)) * share.iter().sum::<f32>();
    let crop = share.iter().position(|s| { t -= s; t <= 0.0 }).unwrap_or(0);
    (crop as u8, edge)
}

// ---- what stands on the ground: one instance each
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Piece {
    pub a: [f32; 3], // one end on the ground, from the middle of the world (of a tree: its foot)
    pub kind: u32,   // WALL, HEDGE, FENCE, a gate post, a landmark's; and a number of its own * 8
    pub b: [f32; 3], // the other end (of a tree: how wide and how high its crown is)
    pub pad: u32,
}
const POST: u32 = 4;
const STEP: f32 = 2.6;
const GATE: f32 = 3.4;

// a side that carries the edge: where it begins, which way it goes, how long it is, and where along it its gate is
fn edge(f: &Field, s: usize) -> Option<(Vec2, Vec2, f32, Option<f32>)> {
    if f.sides >> s & 1 == 0 {
        return None;
    }
    let (p, q) = f.side(s);
    let long = p.distance(q);
    let gate_on = (0..4).map(|k| (mix(f.seed, 21) as usize + k) % 4).find(|s| f.sides >> s & 1 != 0);
    let gate = (gate_on == Some(s) && long > GATE + 6.0).then(|| 3.0 + unit(mix(f.seed, 23)) * (long - GATE - 6.0));
    Some((p, (q - p) / long, long, gate))
}
// what of it stands: from and to, along it
fn runs(long: f32, gate: Option<f32>) -> impl Iterator<Item = (f32, f32)> {
    let (first, second) = match gate {
        Some(g) => ((0.0, g), Some((g + GATE, long))),
        None => ((0.0, long), None),
    };
    std::iter::once(first).chain(second)
}
// where the trees of an orchard stand, in the field's own measure, each with its number. They are trees of the forest (grove.rs),
// more than its 6 m cell apart
fn trees(f: &Field) -> impl Iterator<Item = (Vec2, u32)> + '_ {
    let n = if f.crop == ORCHARD { ((f.half - Vec2::splat(3.0)) / 7.2).floor().max(Vec2::ZERO) } else { Vec2::splat(-1.0) };
    let (nx, ny) = (n.x as i32, n.y as i32);
    (-ny..=ny).flat_map(move |j| (-nx..=nx).map(move |i| (i, j))).filter_map(|(i, j)| {
        let seed = mix(mix(f.seed, i as u32), j as u32 ^ 0x77);
        let shift = Vec2::new(unit(mix(seed, 1)) - 0.5, unit(mix(seed, 2)) - 0.5) * 0.8;
        (unit(seed) >= 0.08).then(|| (Vec2::new(i as f32, j as f32) * 7.2 + shift, seed)) // (one has died)
    })
}

// the orchards' trees, told to the forest
fn orchards(fields: &[Field]) -> Vec<grove::Planted> {
    let planted = |f: &Field| trees(f).map(|(q, seed)| grove::Planted { at: f.place(q), high: 2.8 + unit(mix(seed, 4)) * 1.6, seed }).collect::<Vec<_>>();
    fields.iter().flat_map(planted).collect()
}
pub fn pieces(f: &Field, land: Land) -> Vec<Piece> {
    let mut o = vec![];
    let ground = |p: DVec2| [p.x as f32, land(p.x, p.y).0, p.y as f32];
    for s in 0..4 {
        let Some((p, dir, long, gate)) = edge(f, s) else { continue };
        for (from, to) in runs(long, gate) {
            let n = ((to - from) / STEP).ceil().max(1.0) as u32;
            for i in 0..n {
                let at = |k: u32| ground(f.place(p + dir * (from + (to - from) * k as f32 / n as f32)));
                let seed = mix(f.seed, (s as u32) << 16 | o.len() as u32);
                o.push(Piece { a: at(i), kind: f.edge as u32 | (seed & 0xffff) << 3, b: at(i + 1), pad: 0 });
            }
        }
        if let Some(g) = gate {
            for x in [g, g + GATE] {
                let a = ground(f.place(p + dir * x));
                o.push(Piece { a, kind: POST | (mix(f.seed, x as u32) & 0xffff) << 3, b: [a[0] + dir.x * 0.01, a[1], a[2] + dir.y * 0.01], pad: 0 });
            }
        }
    }
    o
}

// ---- for those who walk about
static FILED: std::sync::OnceLock<HashMap<(i32, i32), Vec<u32>>> = std::sync::OnceLock::new();
const ROUND: i32 = (LONG / SQUARE) as i32;
const SQUARE: f64 = 128.0;
fn square(p: DVec2) -> (i32, i32) {
    let c = |v: f64| (v.rem_euclid(LONG) / SQUARE).floor() as i32;
    (c(p.x), c(p.y))
}
// the stone of the bridges (landmarks.rs), and which of it begins in which square
static SPANS: std::sync::OnceLock<(Vec<Piece>, HashMap<(i32, i32), Vec<u32>>)> = std::sync::OnceLock::new();
fn spans_round(p: DVec2, n: i32) -> impl Iterator<Item = &'static Piece> {
    let c = square(p);
    SPANS.get().into_iter().flat_map(move |(l, cells)| {
        (-n..=n).flat_map(move |j| (-n..=n).filter_map(move |i| cells.get(&((c.0 + i).rem_euclid(ROUND), (c.1 + j).rem_euclid(ROUND))))).flatten().map(move |k| &l[*k as usize])
    })
}
// which fields have their middle in which square
fn filed() -> &'static HashMap<(i32, i32), Vec<u32>> {
    FILED.get_or_init(|| {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        fields().iter().enumerate().for_each(|(k, f)| cells.entry(square(f.at)).or_default().push(k as u32));
        cells
    })
}
// how thick each kind of edge is to either side, and how high
const BODY: [(f32, f32); 3] = [(0.27, 1.0), (0.5, 1.3), (0.07, 1.1)];
// how far somebody who is round, `r` wide, has to move to be out of this field's edge. y: their feet; what is not higher
// than `step` over them does not count
fn push(f: &Field, p: DVec2, y: f32, r: f32, tall: f32, step: f32, land: Land) -> Vec2 {
    let mut q = f.mine(p);
    let start = q;
    let stands = |at: Vec2, high: f32| { let g = f.place(at); let g = land(g.x, g.y).0; g + high > y + step && g - 0.3 < y + tall };
    let (thick, high) = BODY[f.edge as usize];
    for s in 0..4 {
        let Some((from, dir, long, gate)) = edge(f, s) else { continue };
        for (a, b) in runs(long, gate) {
            let near = from + dir * (q - from).dot(dir).clamp(a, b);
            let d = q - near;
            let l = d.length();
            if l < r + thick && stands(near, high) {
                // (right in the middle of it: out to the field's side)
                let out = if l > 1e-4 { d / l } else { -near.normalize_or_zero() };
                q = near + out * (r + thick);
            }
        }
    }
    let by = q - start;
    f.along * by.x + f.back() * by.y
}
pub fn out(p: DVec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
    let all = fields();
    let mut by = Vec2::ZERO;
    for m in marks() {
        if off(p, m.at).length() < 8.0 + r {
            by += crate::landmarks::push(m, p + by.as_dvec2(), y, r, tall, step, &world::land_abs);
        }
    }
    for b in spans_round(p, 1) {
        by += crate::landmarks::push_span(b, p + by.as_dvec2(), y, r, tall, step);
    }
    if all.is_empty() {
        return by;
    }
    let c = square(p);
    for j in -1..=1 {
        for i in -1..=1 {
            for k in filed().get(&((c.0 + i).rem_euclid(ROUND), (c.1 + j).rem_euclid(ROUND))).into_iter().flatten() {
                let f = &all[*k as usize];
                if off(p, f.at).length() < f.half.length() + r + 1.0 {
                    by += push(f, p + by.as_dvec2(), y, r, tall, step, &world::land_abs);
                }
            }
        }
    }
    by
}

// ---- the world's own
static MADE: std::sync::OnceLock<Vec<(Vec2, f32)>> = std::sync::OnceLock::new();
// farms told by hand (look.rs), where there is no book
pub fn set_made(farms: &[(Vec2, f32)]) {
    let _ = MADE.set(farms.to_vec());
}
static FIELDS: std::sync::OnceLock<Vec<Field>> = std::sync::OnceLock::new();
static MARKS: std::sync::OnceLock<Vec<crate::landmarks::Mark>> = std::sync::OnceLock::new();
// the things to walk to, laid with the fields
pub fn marks() -> &'static [crate::landmarks::Mark] {
    fields();
    MARKS.get().map_or(&[], |m| m)
}
static HAND: std::sync::OnceLock<Vec<crate::landmarks::Mark>> = std::sync::OnceLock::new();
// marks told by hand (look.rs)
pub fn set_marks(marks: &[crate::landmarks::Mark]) {
    let _ = HAND.set(marks.to_vec());
}
static DEAD: std::sync::OnceLock<Vec<(Vec2, f32)>> = std::sync::OnceLock::new();
// houses of a dead place told by hand (look.rs)
pub fn set_dead(houses: &[(Vec2, f32)]) {
    let _ = DEAD.set(houses.to_vec());
}
// laid out the first time somebody asks, after `towns::load`
pub fn fields() -> &'static [Field] {
    FIELDS.get_or_init(|| {
        let Some(t) = towns::get() else { return vec![] };
        let t0 = Instant::now();
        let farms = match towns::people() {
            Some(b) => (0..b.firms as u32)
                .filter(|f| b.shop(*f).to > b.today && matches!(b.trade(*f), trades::FARM | trades::HERDS))
                .map(|f| { let s = b.shop(f); (DVec2::new(s.at.0 as f64, s.at.1 as f64), s.way) })
                .collect(),
            None => MADE.get().into_iter().flatten().map(|f| (f.0.as_dvec2(), f.1)).collect(),
        };
        // (the ground of the city, row by row)
        let city: Vec<(DVec2, Vec2, Vec2)> = crate::downtown::get().map_or(vec![], |c| c.paved().into_iter().map(|(a, b, half)| { let d = off(a, b); (a + (d * 0.5).as_dvec2(), Vec2::X, Vec2::new(d.x * 0.5 + half, half)) }).collect());
        let a = Around {
            towns: t.places.clone(),
            farms,
            houses: t.solids.iter().filter(|s| !s.deck).chain(&t.due).map(|s| (s.at, s.along, s.half)).chain(t.graves.iter().flatten().map(|g| (g.at, g.along, g.half))).chain(city).collect(),
            ways: t.ways().collect(),
        };
        let maps = landmap::maps();
        let rain = |x: f64, z: f64| {
            let c = |v: f64| (v.rem_euclid(LONG) / LONG * landmap::M as f64) as usize % landmap::M as usize;
            maps.m[2 * (landmap::M * landmap::M) as usize + c(z) * landmap::M as usize + c(x)][0] >> 16 & 255
        };
        let mut l = lay(&a, &world::land_abs, &rain);
        let dead: Vec<(DVec2, f32)> = match towns::people() {
            Some(b) => (0..b.homes as u32)
                .map(|h| b.house(h))
                .filter(|s| b.places.get(s.place as usize).is_some_and(|p| p.to <= b.today)) // (what is not built yet is nowhere)
                .map(|s| (DVec2::new(s.at.0 as f64, s.at.1 as f64), s.way))
                .collect(),
            None => DEAD.get().into_iter().flatten().map(|d| (d.0.as_dvec2(), d.1)).collect(),
        };
        // (a ruin may lie on a field that was made there since: the field goes)
        let m = HAND.get().cloned().unwrap_or_else(|| crate::landmarks::lay(&a, &dead, &l, &world::land_abs));
        l.retain(|f| !m.iter().any(|m| m.kind == crate::landmarks::RUIN && off(m.at, f.at).length() < f.half.length() + 4.0 && meet((m.at, m.along, Vec2::new(4.2, 3.2)), (f.at, f.along, f.half))));
        println!("country: {} fields round {} places and {} farms, {} things to walk to, after {:.1} s", l.len(), a.towns.len(), a.farms.len(), m.len(), t0.elapsed().as_secs_f32());
        l.extend(m.iter().map(crate::landmarks::glade));
        l.extend(t.graves.iter().flatten().map(|g| Field::bare(g.at, g.along, g.half + 1.0)));
        let _ = MARKS.set(m);
        grove::plant(grove::From::Fields, orchards(&l));
        let decks: Vec<_> = t.solids.iter().filter(|s| s.deck).map(|s| crate::landmarks::Deck { at: s.at, along: s.along, half: s.half.x - 0.25, wide: s.half.y, high: s.eave, rise: s.rise * 0.5 / s.half.x }).collect();
        let spans = crate::landmarks::spans(&decks, &a.ways, &world::land_abs);
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        spans.iter().enumerate().for_each(|(k, p)| cells.entry(square(DVec2::new(p.a[0] as f64, p.a[2] as f64))).or_default().push(k as u32));
        let _ = SPANS.set((spans, cells));
        l
    })
}

// ---- what of it casts a shadow where the sun is followed by rays (rays.rs): boxes about 5 cm inside what is drawn
const CAST_REACH: f32 = 160.0;
fn casters<'a>(pieces: impl Iterator<Item = &'a Piece>) -> Vec<rays::Caster> {
    let mut o = vec![];
    let grey = [0.15, 0.14, 0.12];
    let leaf = [0.05, 0.09, 0.02];
    let wood = [0.12, 0.09, 0.06];
    for p in pieces {
        let at = DVec2::new(p.a[0] as f64, p.a[2] as f64);
        let y = p.a[1];
        let d = Vec2::new(p.b[0] - p.a[0], p.b[2] - p.a[2]);
        let long = d.length();
        let along = d.normalize_or(Vec2::X);
        let mid = at + (d * 0.5).as_dvec2();
        let low = y.min(p.b[1]);
        let mut add = |at: DVec2, foot: f32, high: f32, along: Vec2, half: (f32, f32), gable: bool, colour| o.push(rays::Caster { at, foot, high, along, half: Vec2::new(half.0, half.1), gable, colour });
        match p.kind & 7 {
            0 => add(mid, low, 0.92, along, (long * 0.5, 0.2), false, grey),
            1 => add(mid, low + 0.1, 1.05, along, (long * 0.5, 0.36), false, leaf),
            // two rails and the post at its beginning
            2 => {
                for h in [0.47, 0.85] {
                    add(mid, (p.a[1] + p.b[1]) * 0.5 + h, 0.08, along, (long * 0.5, 0.02), false, wood);
                }
                add(at, y, 1.0, along, (0.04, 0.04), false, wood);
            }
            POST => add(at, y, 1.28, along, (0.07, 0.07), false, wood),
            crate::landmarks::SPAN => add(mid, y, (p.kind >> 20) as f32 * 0.1 - 0.05, along, (long * 0.5, p.b[1] - 0.04), false, grey),
            crate::landmarks::RUIN => add(mid, low, (p.kind >> 20) as f32 * 0.1 - 0.1, along, (long * 0.5, 0.19), false, grey),
            // (b: which way its long side runs) the nave, its roof, the tower
            crate::landmarks::CHAPEL => {
                let way = Vec2::new(p.b[0], p.b[2]);
                let on = |x: f32| at + (way * x).as_dvec2();
                add(on(-2.15), y, 3.55, way, (4.1, 2.65), false, grey);
                add(on(-2.3), y + 3.55, 2.55, way, (4.25, 2.9), true, grey);
                add(on(3.1), y, 8.35, way, (1.45, 1.65), false, grey);
            }
            _ => {
                let (wide, high) = (p.b[0], p.b[1]);
                add(at, y, high - wide, Vec2::X, (0.35, 0.35), false, wood);
                add(at, y + high - wide * 1.2, wide, Vec2::X, (wide * 0.6, wide * 0.6), false, leaf);
            }
        }
    }
    o
}

// ---- drawn
const NEAR: f32 = 70.0; // from here on hedges and trees are made of fewer corners
const WALLS: f32 = 260.0;
const REACH: f32 = 420.0;
const FAR_MARKS: f32 = 2200.0; // what one walks to is seen from far off
const MOST: usize = 40_000;
// corners of a piece of each kind, near and far: see country.wgsl
fn corners(kind: u32, far: bool) -> u32 {
    match kind {
        0 => 72,
        1 => if far { 144 } else { 648 },
        2 => 144,
        crate::landmarks::SPAN => 72,
        crate::landmarks::RUIN => 36,
        crate::landmarks::CHAPEL => 180,
        crate::landmarks::GREAT => if far { 48 + 420 } else { 48 + 1500 },
        _ => 36,
    }
}
pub struct Country {
    buf: crate::view::Each<wgpu::Buffer>,
    draw: wgpu::RenderPipeline,
    bg: crate::view::Bound,
    casc: wgpu::RenderPipeline,
    bg_casc: Vec<crate::view::Bound>,
    sun: wgpu::RenderPipeline,
    suns: [wgpu::Buffer; 2],
    bg_sun: Vec<crate::view::Bound>,
    held: [std::cell::RefCell<Held>; 2], // for each eye (view.rs)
}
#[derive(Default)]
struct Held {
    eye: Option<DVec2>,
    made: HashMap<u32, Vec<Piece>>,
    groups: Vec<(u32, std::ops::Range<u32>)>, // corners, which instances
    close: Vec<(u32, std::ops::Range<u32>)>,  // of those, what casts a shadow
}
impl Country {
    pub fn new(gpu: &Gpu, l: &Look3) -> Option<Country> {
        let all = fields();
        if all.is_empty() && marks().is_empty() && SPANS.get().is_none_or(|s| s.0.is_empty()) {
            return None;
        }
        let d = &gpu.device;
        let buf = crate::view::Own::own_buffer(d, &wgpu::BufferDescriptor { label: Some("country"), size: (MOST * std::mem::size_of::<Piece>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let m = shader(gpu, "country", include_str!("country.wgsl"));
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Uint32];
        let buffers = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Piece>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })];
        let pipe = |vs: &str, fs: Option<&str>, depth: Option<wgpu::DepthStencilState>, ms: wgpu::MultisampleState| {
            let targets = [Some(l.fmt.into())];
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
                primitive: Default::default(),
                depth_stencil: depth,
                multisample: ms,
                fragment: fs.map(|fs| wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let dark = |vs: &str, bias: wgpu::DepthBiasState| pipe(vs, None, Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias }), Default::default());
        let draw = pipe("vs_country", Some("fs_country"), l.depth.clone(), l.ms);
        let (casc, sun) = (dark("vs_country_casc", wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), dark("vs_country_near", Default::default()));
        let ub = |label, data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("country"), layout: &p.get_bind_group_layout(0), entries: e });
        let g0 = || wgpu::BindGroupEntry { binding: 0, resource: l.g.as_entire_binding() };
        let bg = group(&draw, &[&[g0()][..], l.scene].concat());
        let which: Vec<wgpu::Buffer> = (0..3u32).map(|k| ub("country cascade", bytemuck::cast_slice(&[k, 0, 0, 0]))).collect();
        let bg_casc = which.iter().map(|w| group(&casc, &[g0(), wgpu::BindGroupEntry { binding: 252, resource: w.as_entire_binding() }])).collect();
        let suns = [0, 1].map(|_| ub("country sun", &[0u8; 64]));
        let bg_sun = suns.iter().map(|s| group(&sun, &[g0(), wgpu::BindGroupEntry { binding: 251, resource: s.as_entire_binding() }])).collect();
        Some(Country { buf: crate::view::Each::new(d, buf), draw, bg, casc, bg_casc, sun, suns, bg_sun, held: Default::default() })
    }
    // gathers what stands round the eye anew whenever it has moved far enough
    pub fn pick(&self, q: &wgpu::Queue, eye: glam::DVec3) {
        let eye = DVec2::new(eye.x, eye.z);
        let mut h = self.held[crate::view::place()].borrow_mut();
        if h.eye.is_some_and(|e| off(e, eye).length() < 24.0) {
            return;
        }
        h.eye = Some(eye);
        let all = fields();
        let (n, c) = ((REACH as f64 / SQUARE).ceil() as i32 + 1, square(eye));
        let mut near: Vec<(f32, u32)> = (-n..=n)
            .flat_map(|j| (-n..=n).map(move |i| ((c.0 + i).rem_euclid(ROUND), (c.1 + j).rem_euclid(ROUND))))
            .filter_map(|c| filed().get(&c))
            .flatten()
            .map(|k| (off(eye, all[*k as usize].at).length() - all[*k as usize].half.length(), *k))
            .filter(|f| f.0 < REACH)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        // by kind, near ones and far ones apart
        let mut by: [[Vec<Piece>; 2]; 8] = Default::default();
        let mut count = 0;
        let mut made = std::mem::take(&mut h.made);
        let mut keep = HashMap::new();
        for (_, k) in near {
            let list = made.remove(&k).unwrap_or_else(|| pieces(&all[k as usize], &world::land_abs));
            for p in &list {
                let kind = p.kind & 7;
                let d = off(eye, DVec2::new(p.a[0] as f64, p.a[2] as f64)).length();
                if (kind == WALL as u32 && d > WALLS) || count >= MOST {
                    continue;
                }
                by[kind as usize][(d > NEAR) as usize].push(*p);
                count += 1;
            }
            keep.insert(k, list);
        }
        h.made = keep;
        for m in marks().iter().filter(|m| off(eye, m.at).length() < FAR_MARKS) {
            let far = off(eye, m.at).length() > NEAR;
            for p in crate::landmarks::pieces(m, &world::land_abs) {
                if count < MOST {
                    by[(p.kind & 7) as usize][far as usize].push(p);
                    count += 1;
                }
            }
        }
        for p in spans_round(eye, (REACH as f64 / SQUARE).ceil() as i32) {
            let d = off(eye, DVec2::new(p.a[0] as f64, p.a[2] as f64)).length();
            if d < REACH && count < MOST {
                by[(p.kind & 7) as usize][(d > NEAR) as usize].push(*p);
                count += 1;
            }
        }
        let mut flat = Vec::with_capacity(count);
        h.groups.clear();
        h.close.clear();
        for (kind, two) in by.iter().enumerate() {
            for (far, list) in two.iter().enumerate() {
                if list.is_empty() {
                    continue;
                }
                let r = flat.len() as u32..(flat.len() + list.len()) as u32;
                flat.extend_from_slice(list);
                let g = (corners(kind as u32, far == 1), r);
                if far == 0 {
                    h.close.push(g.clone());
                }
                h.groups.push(g);
            }
        }
        // with rays on, the sun's shadows come from what the rays are told of
        rays::cast(rays::From::Fields, casters(flat.iter().filter(|p| off(eye, DVec2::new(p.a[0] as f64, p.a[2] as f64)).length() < CAST_REACH)));
        if !flat.is_empty() {
            q.write_buffer(&self.buf, 0, bytemuck::cast_slice(&flat));
        }
    }
    fn show(&self, p: &mut wgpu::RenderPass, l: &[(u32, std::ops::Range<u32>)]) {
        p.set_vertex_buffer(0, self.buf.slice(..));
        l.iter().for_each(|(n, r)| p.draw(0..*n, r.clone()));
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        let h = self.held[crate::view::place()].borrow();
        if !h.groups.is_empty() {
            p.set_pipeline(&self.draw);
            p.set_bind_group(0, &self.bg, &[]);
            self.show(p, &h.groups);
        }
    }
    // into a cascade of the shadow maps (without rays)
    pub fn shade(&self, p: &mut wgpu::RenderPass, c: usize) {
        let h = self.held[crate::view::place()].borrow();
        if !h.close.is_empty() {
            p.set_pipeline(&self.casc);
            p.set_bind_group(0, &self.bg_casc[c], &[]);
            self.show(p, &h.close);
        }
    }
    // into a map of the sun at close range, where the people get their shadows from
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        let h = self.held[crate::view::place()].borrow();
        if h.close.is_empty() {
            return;
        }
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("country near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.sun);
        p.set_bind_group(0, &self.bg_sun[k], &[]);
        self.show(&mut p, &h.close);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(_: f64, _: f64) -> (f32, f32) {
        (40.0, -1.0e9)
    }
    fn around() -> Around {
        let m = DVec2::new(1000.0, 1000.0);
        Around {
            towns: vec![(m, 120.0)],
            farms: vec![(m + DVec2::new(600.0, 0.0), 0.4)],
            houses: (0..40).map(|i| (m + DVec2::new((i % 8) as f64 * 14.0 - 50.0, (i / 8) as f64 * 14.0 - 30.0), Vec2::X, Vec2::new(5.0, 4.0))).collect(),
            ways: vec![(m - DVec2::new(700.0, 3.0), m + DVec2::new(900.0, 40.0), 5.2), (m - DVec2::new(0.0, 600.0), m + DVec2::new(30.0, 600.0), 5.2)],
        }
    }
    #[test]
    fn fields_keep_off_houses_ways_and_each_other() {
        let a = around();
        let l = lay(&a, &flat, &|_, _| 100);
        assert!(l.len() > 60, "{}", l.len());
        assert_eq!(l, lay(&a, &flat, &|_, _| 100), "the same world, the same fields");
        for (k, f) in l.iter().enumerate() {
            for h in &a.houses {
                assert!(!meet((f.at, f.along, f.half), (h.0, h.1, h.2 + Vec2::splat(6.9))), "a house in a field");
            }
            for w in &a.ways {
                assert!(!crossed(f, w.0, w.1, w.2 * 0.5 + 1.5), "a way through a field");
            }
            for o in &l[..k] {
                assert!(!meet((f.at, f.along, f.half), (o.at, o.along, o.half)), "two fields on one another");
            }
        }
        for c in 0..6 {
            assert!(l.iter().any(|f| f.crop == c), "no field of crop {c}");
        }
    }
    #[test]
    fn nothing_grows_in_water_or_on_a_cliff() {
        let a = around();
        assert!(lay(&a, &|_, _| (40.0, 41.0), &|_, _| 100).is_empty());
        assert!(lay(&a, &|x, _| (x as f32 * 0.5, -1.0e9), &|_, _| 100).is_empty());
    }
    // the card goes by the same numbers: what grows, what goes round a field, and the kinds of piece
    #[test]
    fn the_card_counts_as_the_processor_does() {
        let has = |source: &str, name: &str, is: u32| assert!(source.contains(&format!("const {name}: u32 = {is}u;")), "{name} is {is} here");
        let common = include_str!("common.wgsl");
        for (name, is) in [("CROP_PASTURE", PASTURE), ("CROP_WHEAT", WHEAT), ("CROP_PLOUGHED", PLOUGHED), ("CROP_GREENS", GREENS), ("CROP_HAY", HAY), ("CROP_ORCHARD", ORCHARD), ("CROP_GLADE", GLADE), ("EDGE_HEDGE", HEDGE)] {
            has(common, name, is as u32);
        }
        let country = include_str!("country.wgsl");
        use crate::landmarks::{CHAPEL, GREAT, RUIN, SPAN};
        for (name, is) in [("K_WALL", WALL as u32), ("K_HEDGE", HEDGE as u32), ("K_FENCE", FENCE as u32), ("K_SPAN", SPAN), ("K_POST", POST), ("K_RUIN", RUIN), ("K_CHAPEL", CHAPEL), ("K_GREAT", GREAT)] {
            has(country, name, is);
        }
        // and what a field is filed as comes apart again the way field_at takes it
        for (crop, edge) in [(PASTURE, WALL), (GLADE, HEDGE), (ORCHARD, FENCE)] {
            let code = Field { crop, edge, ..Field::bare(DVec2::ZERO, Vec2::X, Vec2::ONE) }.code();
            assert_eq!((code & 7, code >> 3), (crop as u32, edge as u32));
        }
    }
    #[test]
    fn walls_stop_a_walker_and_the_gate_lets_through() {
        let f = Field { at: DVec2::ZERO, along: Vec2::X, half: Vec2::new(25.0, 18.0), crop: ORCHARD, edge: WALL, sides: 15, seed: 3 };
        let at = |q: Vec2| push(&f, f.place(q), 40.0, 0.3, 1.7, 0.48, &flat);
        let gate = (0..4).find_map(|s| { let (from, dir, _, gate) = edge(&f, s)?; gate.map(|g| (s, from, dir, g)) }).unwrap();
        for s in 0..4 {
            let (from, dir, long, _) = edge(&f, s).unwrap();
            let m = from + dir * (long * 0.5);
            if s != gate.0 {
                let by = at(m * 0.995);
                assert!(by.length() > 0.3, "walked through side {s}: {by}");
            }
        }
        assert_eq!(at(gate.1 + gate.2 * (gate.3 + GATE * 0.5)), Vec2::ZERO, "the gate is shut");
        // from above a wall one does not stick on it
        assert_eq!(push(&f, f.place(Vec2::new(0.0, 18.0)), 41.0, 0.3, 1.7, 0.48, &flat), Vec2::ZERO);
    }
    #[test]
    fn a_field_has_an_edge_with_a_gate_in_it() {
        let f = Field { at: DVec2::ZERO, along: Vec2::X, half: Vec2::new(25.0, 18.0), crop: ORCHARD, edge: WALL, sides: 15, seed: 3 };
        let p = pieces(&f, &flat);
        assert_eq!(p.iter().filter(|p| p.kind & 7 == POST).count(), 2);
        let planted = orchards(&[f]);
        assert!(planted.len() > 12);
        assert!(planted.iter().enumerate().all(|(k, a)| planted[..k].iter().all(|b| a.at.distance(b.at) > 6.0)), "two trees to one cell of the forest");
        let long: f32 = p.iter().filter(|p| p.kind & 7 == WALL as u32).map(|p| Vec2::new(p.b[0] - p.a[0], p.b[2] - p.a[2]).length()).sum();
        assert!((long - (4.0 * (25.0 + 18.0) - GATE)).abs() < 0.1, "{long}");
    }
}
