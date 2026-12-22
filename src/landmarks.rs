// Things worth walking to, out in the country: a chapel, the ruins of a house, a great old tree. Along every road and street that
// leads out of a town there is one about every 250 m, on the highest ground near it, and where a place has died its houses stand
// as ruins. Laid out at loading like the fields (country.rs) and drawn by the same pipeline (country.wgsl)
use crate::country::{Around, Field, Land, Piece};
use crate::towns::off;
use glam::{DVec2, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use worldsim::grid::hash;

// kinds of piece, after those of country.rs
pub const RUIN: u32 = 5;
pub const CHAPEL: u32 = 6;
pub const GREAT: u32 = 7;
pub const CAIRN: u32 = 8; // heaped stones on a hilltop, in a wide clearing. (A kind of mark only: it is drawn as SPAN blocks)

// ---- bridges: towns.rs lays their planks and railings. Here they get stone: pillars at both ends with a short wall running back on to
// the bank from each, and piers with pointed ends wherever the planks stand high over what is under them
// A block of stone: from a to (b.x, b.z), its foot at a.y, half as thick as b.y, as high as bits 20 on say (in dm)
pub const SPAN: u32 = 3;
#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub at: DVec2,
    pub along: Vec2,
    pub half: f32, // half as long, to where it ends
    pub wide: f32, // half as wide
    pub high: f32, // its top in the middle
    pub rise: f32, // how much its far end is higher, per metre
}
impl Deck {
    fn top(&self, u: f32) -> f32 {
        self.high + self.rise * u
    }
    fn covers(&self, p: DVec2) -> bool {
        let d = off(self.at, p);
        d.dot(self.along).abs() <= self.half + 0.4 && d.perp_dot(self.along).abs() <= self.wide + 0.1
    }
}
const NEIGHBOURHOOD: f64 = 160.0; // (no piece of a bridge is longer)
pub fn spans(decks: &[Deck], ways: &[(DVec2, DVec2, f32)], land: Land) -> Vec<Piece> {
    let cell = |p: DVec2| ((p.x.rem_euclid(LONG) / NEIGHBOURHOOD) as i32, (p.y.rem_euclid(LONG) / NEIGHBOURHOOD) as i32);
    let round = (LONG / NEIGHBOURHOOD).ceil() as i32;
    let mut by: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    decks.iter().enumerate().for_each(|(k, d)| by.entry(cell(d.at)).or_default().push(k));
    let mut paths: BTreeMap<(i32, i32), Vec<(DVec2, DVec2, f32)>> = BTreeMap::new();
    for w in ways {
        // (a long way is filed all along)
        let n = (off(w.0, w.1).length() as f64 / NEIGHBOURHOOD).ceil().max(1.0) as i32;
        for i in 0..=n {
            let c = cell(w.0 + (off(w.0, w.1) * (i as f32 / n as f32)).as_dvec2());
            let l = paths.entry(c).or_default();
            if l.last() != Some(w) {
                l.push(*w);
            }
        }
    }
    let round_of = |c: (i32, i32)| (-1..=1).flat_map(move |j| (-1..=1).map(move |i| ((c.0 + i).rem_euclid(round), (c.1 + j).rem_euclid(round))));
    let mut o = vec![];
    for (k, d) in decks.iter().enumerate() {
        let side = Vec2::new(-d.along.y, d.along.x);
        let place = |u: f32, v: f32| d.at + (d.along * u + side * v).as_dvec2();
        let c = cell(d.at);
        // is another piece of a bridge there, or a way somebody walks?
        let decked = |p: DVec2| round_of(c).filter_map(|c| by.get(&c)).flatten().any(|j| *j != k && decks[*j].covers(p));
        // (the way that runs on straight from the bridge does not count: what flanks a bridge flanks that too)
        let walked = |p: DVec2| {
            round_of(c).filter_map(|c| paths.get(&c)).flatten().any(|w| {
                let (ab, ap) = (off(w.0, w.1), off(w.0, p));
                if ab.normalize_or_zero().dot(d.along).abs() > 0.94 {
                    return false;
                }
                let near = ab * (ap.dot(ab) / ab.length_squared().max(1.0e-6)).clamp(0.0, 1.0);
                (ap - near).length() < w.2 * 0.5 + 0.2
            })
        };
        let mut seed = mix(d.at.x.to_bits() as u32 ^ (d.at.x.to_bits() >> 32) as u32, d.at.y.to_bits() as u32 ^ (d.at.y.to_bits() >> 32) as u32);
        let free = |a: DVec2, b: DVec2| [a, a.lerp(b, 0.5), b].iter().all(|p| !decked(*p) && !walked(*p));
        let mut block = |a: DVec2, b: DVec2, foot: f32, top: f32, thick: f32| {
            seed = mix(seed, 7);
            let dm = (((top - foot) * 10.0).round() as u32).clamp(1, 4095);
            o.push(Piece { a: [a.x as f32, foot, a.y as f32], kind: SPAN | (seed & 0xffff) << 3 | dm << 20, b: [b.x as f32, thick, b.y as f32], pad: 0 });
        };
        for s in [-1.0f32, 1.0] {
            if decked(place(s * d.half, 0.0)) {
                continue;
            }
            let high = d.top(s * d.half);
            for v in [-1.0f32, 1.0] {
                // a pillar beside the way in, and a wall from it that leads out and away
                let p = place(s * d.half, v * (d.wide + 0.3));
                let out = d.along * s;
                let foot = land(p.x, p.y).0.min(high) - 0.3;
                let (a, b) = (p - (out * 0.28).as_dvec2(), p + (out * 0.28).as_dvec2());
                if free(a, b) {
                    block(a, b, foot, high + 1.25, 0.28);
                }
                let from = p + (out * 0.3).as_dvec2();
                let to = from + ((out * 0.9 + side * v * 0.44) * 2.6).as_dvec2();
                let foot = land(from.x, from.y).0.min(land(to.x, to.y).0).min(high) - 0.3;
                if free(from, to) {
                    block(from, to, foot, high + 0.5, 0.2);
                }
            }
        }
        // piers: every seven metres or less, and where the next piece of this bridge joins on at the far end
        let n = (d.half * 2.0 / 7.0).ceil().max(1.0) as i32;
        let last = if decked(place(d.half + 0.2, 0.0)) { n } else { n - 1 };
        for i in 1..=last {
            let u = d.half * (2.0 * i as f32 / n as f32 - 1.0);
            let under = d.top(u) - 0.28;
            let v = d.wide - 0.15;
            let ground = [-v, 0.0, v].map(|v| { let p = place(u, v); land(p.x, p.y).0 });
            let foot = ground[0].min(ground[1]).min(ground[2]) - 0.4;
            if under - ground[1] < 0.9 {
                continue;
            }
            block(place(u, -v), place(u, v), foot, under, 0.35);
            // pointed ends, to part the water
            for e in [-v, v] {
                let c = place(u, e);
                let diagonal = ((d.along + side) * 0.18).as_dvec2();
                block(c - diagonal, c + diagonal, foot, under - 0.15, 0.25);
            }
        }
    }
    o
}
// the same as `push` for a block of stone
pub fn push_span(b: &Piece, p: DVec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
    let top = b.a[1] + (b.kind >> 20) as f32 * 0.1;
    if top <= y + step || b.a[1] >= y + tall {
        return Vec2::ZERO;
    }
    let a = DVec2::new(b.a[0] as f64, b.a[2] as f64);
    let e = off(a, DVec2::new(b.b[0] as f64, b.b[2] as f64));
    let q = off(a, p);
    let d = q - e * (q.dot(e) / e.length_squared().max(1.0e-6)).clamp(0.0, 1.0);
    let (l, far) = (d.length(), r + b.b[1]);
    if l < far && l > 1.0e-4 { d * (far / l - 1.0) } else { Vec2::ZERO }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: DVec2,
    pub along: Vec2,
    pub kind: u32, // RUIN, CHAPEL or GREAT
    pub seed: u32,
}
const APART: f64 = 170.0; // two minutes on foot
// out of reach of any road: what stands on its own, one place to a square this wide, this far round a town
const WILD: f64 = 340.0;
const OUT: f64 = 1200.0;
// half of the ground each takes
fn ground_of(kind: u32) -> Vec2 {
    match kind {
        RUIN => Vec2::new(4.2, 3.2),
        CHAPEL => Vec2::new(7.0, 3.4),
        CAIRN => Vec2::new(2.0, 2.0),
        _ => Vec2::new(6.0, 6.0),
    }
}
fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}
fn mix(a: u32, b: u32) -> u32 {
    hash(a.wrapping_mul(0x9e37_79b9) ^ b)
}
const LONG: f64 = 262144.0;

// is the ground there free for it, and fit to stand on?
fn fits(at: DVec2, along: Vec2, half: Vec2, a: &Around, fields: &[Field], land: Land) -> bool {
    let reach = half.length();
    let back = Vec2::new(-along.y, along.x);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for (u, v) in [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
        let p = at + (along * (u * half.x) + back * (v * half.y)).as_dvec2();
        let (g, w) = land(p.x, p.y);
        if w > g - 0.3 {
            return false;
        }
        (lo, hi) = (lo.min(g), hi.max(g));
    }
    hi - lo < 0.22 * reach
        && fields.iter().all(|f| off(at, f.at).length() > f.half.length() + reach || !crate::country::meet((at, along, half + Vec2::splat(1.0)), (f.at, f.along, f.half)))
        && a.houses.iter().all(|h| off(at, h.0).length() > h.2.length() + reach + 6.0)
        && a.ways.iter().all(|w| {
            let (d, p) = (off(w.0, w.1), off(w.0, at));
            let t = (p.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (p - d * t).length() > w.2 * 0.5 + reach + 2.0
        })
}

// away from the roads: a cairn where the land stands up, a great tree here and there where it does not
fn wild(a: &Around, fields: &[Field], land: Land, marks: &mut Vec<Mark>) {
    let round = (LONG / WILD).floor() as i32;
    let cell = |p: DVec2| ((p.x.rem_euclid(LONG) / WILD) as i32 % round, (p.y.rem_euclid(LONG) / WILD) as i32 % round);
    let n = (OUT / WILD).ceil() as i32;
    let mut cells = BTreeSet::new();
    for t in &a.towns {
        for (i, j) in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))) {
            if (i as f64 * WILD).hypot(j as f64 * WILD) <= OUT {
                let c = cell(t.0);
                cells.insert(((c.0 + i).rem_euclid(round), (c.1 + j).rem_euclid(round)));
            }
        }
    }
    let mut near: BTreeMap<(i32, i32), Vec<DVec2>> = BTreeMap::new();
    marks.iter().for_each(|m| near.entry(cell(m.at)).or_default().push(m.at));
    for c in cells {
        // (places are counted from the middle of the world)
        let half = |v: f64| if v > LONG * 0.5 { v - LONG } else { v };
        let from = DVec2::new(c.0 as f64, c.1 as f64) * WILD;
        let (mut at, mut high) = (DVec2::ZERO, f32::MIN);
        for (i, j) in (0..6).flat_map(|i| (0..6).map(move |j| (i, j))) {
            let p = from + DVec2::new(i as f64 + 0.5, j as f64 + 0.5) * (WILD / 6.0);
            let p = DVec2::new(half(p.x), half(p.y));
            let (g, w) = land(p.x, p.y);
            if w < g - 0.3 && g > high {
                (at, high) = (p, g);
            }
        }
        if high == f32::MIN || a.towns.iter().any(|t| off(t.0, at).length() < t.1 * 1.1 + 60.0) {
            continue;
        }
        let taken = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))).filter_map(|(i, j)| near.get(&((c.0 + i).rem_euclid(round), (c.1 + j).rem_euclid(round)))).flatten().any(|m| off(*m, at).length() < 180.0);
        if taken {
            continue;
        }
        let around = (0..8).map(|k| { let p = at + (Vec2::from_angle(k as f32 * 0.785398) * 150.0).as_dvec2(); land(p.x, p.y).0 }).sum::<f32>() / 8.0;
        let g = mix(mix(c.0 as u32, c.1 as u32), 11);
        let kind = if high - around > 4.0 { CAIRN } else if unit(g) < 0.5 { GREAT } else { continue };
        let along = Vec2::from_angle(unit(mix(g, 4)) * 6.283);
        if fits(at, along, ground_of(kind), a, fields, land) {
            near.entry(c).or_default().push(at);
            marks.push(Mark { at, along, kind, seed: mix(g, 5) });
        }
    }
}

// dead: where the houses of places that have died stood, and which way they looked
pub fn lay(a: &Around, dead: &[(DVec2, f32)], fields: &[Field], land: Land) -> Vec<Mark> {
    // near fields and houses only what lies close can be in the way
    let cell = |p: DVec2, size: f64| ((p.x.rem_euclid(LONG) / size) as i32, (p.y.rem_euclid(LONG) / size) as i32);
    let mut by_cell: BTreeMap<(i32, i32), (f32, Mark)> = BTreeMap::new();
    for w in &a.ways {
        let d = off(w.0, w.1);
        let long = d.length();
        let n = (long / 24.0).ceil().max(1.0) as u32;
        for i in 0..n {
            let on = w.0 + (d * ((i as f32 + 0.5) / n as f32)).as_dvec2();
            let c = cell(on, APART);
            let g = mix(hash(c.0 as u32), c.1 as u32);
            // one place to each square of the country, and not in every one
            if unit(g) > 0.75 || a.towns.iter().any(|t| off(t.0, on).length() < t.1 * 1.1 + 40.0) {
                continue;
            }
            let h = mix(mix(g, i), (on.x as i64 as u32) ^ (on.y as i64 as u32).rotate_left(16));
            let side = if h & 1 == 0 { 1.0 } else { -1.0 };
            let dir = d / long.max(1e-3);
            let at = on + (Vec2::new(-dir.y, dir.x) * side * (16.0 + 34.0 * unit(mix(h, 1)))).as_dvec2();
            // the higher it stands, the farther it is seen
            let score = land(at.x, at.y).0 + unit(mix(h, 2)) * 1.5;
            if by_cell.get(&c).is_some_and(|b| b.0 >= score) {
                continue;
            }
            let kind = [CHAPEL, GREAT, GREAT, RUIN][(mix(g, 3) % 4) as usize];
            // the chapel and the ruin turn a side to the way
            let along = if kind == GREAT { Vec2::from_angle(unit(mix(g, 4)) * 6.283) } else { dir };
            if fits(at, along, ground_of(kind), a, fields, land) {
                by_cell.insert(c, (score, Mark { at, along, kind, seed: mix(g, 5) }));
            }
        }
    }
    let mut marks: Vec<Mark> = by_cell.into_values().map(|m| m.1).collect();
    wild(a, fields, land, &mut marks);
    let mut seen = std::collections::HashSet::new();
    for (at, way) in dead {
        if !seen.insert(cell(*at, 9.0)) {
            continue;
        }
        let along = Vec2::from_angle(*way);
        // where it stood: the house itself keeps nothing else off
        let (g, w) = land(at.x, at.y);
        if w < g - 0.3 && a.houses.iter().all(|h| off(*at, h.0).length() > h.2.length() + 6.0) {
            marks.push(Mark { at: *at, along, kind: RUIN, seed: mix(at.x as i64 as u32, at.y as i64 as u32) });
        }
    }
    marks
}
// the ground a mark keeps clear of trees and tall growth, as a field that has no edge
pub fn glade(m: &Mark) -> Field {
    // (round a cairn the wood stands well back, so that one can see out)
    let half = if m.kind == CAIRN { Vec2::splat(18.0) } else { ground_of(m.kind) + Vec2::splat(3.0) };
    Field::bare(m.at, m.along, half)
}

// the walls of a ruin: from, to (in its own measure), how high. A doorway in front, and here and there fallen to the foot
pub fn stumps(m: &Mark) -> impl Iterator<Item = (Vec2, Vec2, f32)> + '_ {
    let h = Vec2::new(3.6, 2.6);
    let corners = [Vec2::new(-h.x, -h.y), Vec2::new(h.x, -h.y), Vec2::new(h.x, h.y), Vec2::new(-h.x, h.y)];
    (0..4usize).flat_map(move |s| {
        let (p, q) = (corners[s], corners[(s + 1) % 4]);
        let n = (p.distance(q) / 1.2).round() as u32;
        (0..n).filter_map(move |i| {
            if s == 0 && i == n / 2 {
                return None; // the door
            }
            let k = mix(m.seed, (s as u32) << 8 | i);
            // corners stand longest
            let corner = if i == 0 || i == n - 1 { 0.9 } else { 0.0 };
            let high = unit(k).powi(2) * 2.2 + corner - 0.15;
            (high > 0.1).then(|| (p.lerp(q, i as f32 / n as f32), p.lerp(q, (i + 1) as f32 / n as f32), high))
        })
    })
}
fn place(m: &Mark, q: Vec2) -> DVec2 {
    m.at + (m.along * q.x + Vec2::new(-m.along.y, m.along.x) * q.y).as_dvec2()
}
// What is drawn of it. Of a ruin's wall the height goes with its number, in tens of centimetres from bit 20 on
pub fn pieces(m: &Mark, land: Land) -> Vec<Piece> {
    let ground = |p: DVec2| [p.x as f32, land(p.x, p.y).0, p.y as f32];
    let own = |k: u32| (k & 0xffff) << 3;
    match m.kind {
        // three stones, each smaller than the one it lies on
        CAIRN => {
            let mut foot = land(m.at.x, m.at.y).0 - 0.3;
            [(1.7f32, 0.8f32, 9u32), (1.2, 0.55, 6), (0.7, 0.34, 8)]
                .iter()
                .enumerate()
                .map(|(i, (long, thick, dm))| {
                    let way = Vec2::from_angle(unit(mix(m.seed, 20 + i as u32)) * 6.283) * (long * 0.5);
                    let (p, q) = (m.at - way.as_dvec2(), m.at + way.as_dvec2());
                    let piece = Piece { a: [p.x as f32, foot, p.y as f32], kind: SPAN | own(mix(m.seed, i as u32)) | dm << 20, b: [q.x as f32, *thick, q.y as f32], pad: 0 };
                    foot += *dm as f32 * 0.1 + 0.14;
                    piece
                })
                .collect()
        }
        RUIN => stumps(m)
            .enumerate()
            .map(|(i, (p, q, high))| Piece { a: ground(place(m, p)), kind: RUIN | own(mix(m.seed, i as u32)) | ((high * 10.0) as u32) << 20, b: ground(place(m, q)), pad: 0 })
            .collect(),
        CHAPEL => {
            // on the highest ground under it, its foot reaching down on the other side
            let mut a = ground(m.at);
            for u in [-6.0, 0.0, 4.5] {
                for v in [-3.0, 3.0] {
                    let p = place(m, Vec2::new(u, v));
                    a[1] = a[1].max(land(p.x, p.y).0);
                }
            }
            vec![Piece { a, kind: CHAPEL | own(m.seed), b: [m.along.x, 0.0, m.along.y], pad: 0 }]
        }
        _ => vec![Piece { a: ground(m.at), kind: GREAT | own(m.seed), b: [5.0 + 2.0 * unit(mix(m.seed, 1)), 9.0 + 4.0 * unit(mix(m.seed, 2)), 0.0], pad: 0 }],
    }
}
// how far somebody who is round, `r` wide, has to move to be out of it
pub fn push(m: &Mark, p: DVec2, y: f32, r: f32, tall: f32, step: f32, land: Land) -> Vec2 {
    let d = off(m.at, p);
    let back = Vec2::new(-m.along.y, m.along.x);
    let mut q = Vec2::new(d.dot(m.along), d.dot(back));
    let start = q;
    let g = land(p.x, p.y).0;
    let stands = |high: f32| g + high > y + step && g - 0.5 < y + tall;
    match m.kind {
        CAIRN => return pieces(m, land).iter().fold(Vec2::ZERO, |by, b| by + push_span(b, p + by.as_dvec2(), y, r, tall, step)),
        RUIN => {
            for (a, b, high) in stumps(m) {
                let e = b - a;
                let near = a + e * ((q - a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
                let l = q.distance(near);
                if l < r + 0.25 && l > 1e-4 && stands(high) {
                    q = near + (q - near) * ((r + 0.25) / l);
                }
            }
        }
        CHAPEL => {
            // the nave and the tower as one block
            let (mid, half) = (Vec2::new(-0.9, 0.0), Vec2::new(5.4, 2.7) + Vec2::splat(r));
            let c = q - mid;
            let (x, z) = (half.x - c.x.abs(), half.y - c.y.abs());
            if x > 0.0 && z > 0.0 && stands(3.0) {
                q += if x < z { Vec2::new(x * c.x.signum(), 0.0) } else { Vec2::new(0.0, z * c.y.signum()) };
            }
        }
        _ => {
            let l = q.length();
            if l < r + 0.45 && l > 1e-4 && stands(3.0) {
                q *= (r + 0.45) / l;
            }
        }
    }
    let by = q - start;
    m.along * by.x + back * by.y
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(_: f64, _: f64) -> (f32, f32) {
        (40.0, -1.0e9)
    }
    // a bridge of two pieces over a gully: stone at its two ends, none across the way, piers under it, and nobody walks into the gully
    // past a pillar
    #[test]
    fn a_bridge_gets_pillars_at_its_ends_and_piers_under_it() {
        let land = |x: f64, _: f64| (if (x - 1000.0).abs() < 11.0 { 36.0 } else { 40.0 }, -1.0e9);
        let deck = |x: f64| Deck { at: DVec2::new(x, 500.0), along: Vec2::X, half: 6.0, wide: 1.9, high: 40.1, rise: 0.0 };
        let l = spans(&[deck(994.0), deck(1006.0)], &[], &land);
        assert!(l.iter().all(|p| p.kind & 7 == SPAN));
        let top = |p: &Piece| p.a[1] + (p.kind >> 20) as f32 * 0.1;
        let pillars = l.iter().filter(|p| top(p) > 41.0).count();
        assert_eq!(pillars, 4);
        // the piers reach from the bed to under the planks, the one in the middle among them
        assert!(l.iter().any(|p| top(p) < 40.0 && p.a[1] < 36.0 && (p.a[0] - 1000.0).abs() < 0.1));
        let at = |p: DVec2| l.iter().fold(Vec2::ZERO, |by, b| by + push_span(b, p + by.as_dvec2(), 40.1, 0.3, 1.7, 0.48));
        for x in 0..=300 {
            assert_eq!(at(DVec2::new(985.0 + x as f64 * 0.1, 500.0)), Vec2::ZERO, "something stands in the way over the bridge");
        }
        assert!(at(DVec2::new(988.0, 502.2)).length() > 0.1, "through a pillar");
        // a street running on from it leaves the stones where they are; a path that turns off at its end takes the ones it runs into
        let run = (DVec2::new(970.0, 500.0), DVec2::new(988.0, 500.0), 5.2);
        assert_eq!(spans(&[deck(994.0), deck(1006.0)], &[run], &land).len(), l.len());
        let off_it = (DVec2::new(988.0, 500.0), DVec2::new(988.0, 520.0), 1.6);
        assert!(spans(&[deck(994.0), deck(1006.0)], &[run, off_it], &land).len() < l.len());
        // on flat ground there is nothing to stand a pier on
        assert!(spans(&[deck(994.0)], &[], &|_, _| (40.0, -1.0e9)).iter().all(|p| top(p) > 40.0));
    }
    // away from the roads a hill gets a cairn on it, and flat land none
    #[test]
    fn a_hill_off_the_road_gets_a_cairn() {
        let town = DVec2::new(1000.0, 1000.0);
        let hill = DVec2::new(1700.0, 1400.0);
        let land = |x: f64, z: f64| (40.0 + 30.0 * (1.0 - ((DVec2::new(x, z) - hill).length() as f32 / 160.0).powi(2)).max(0.0), -1.0e9);
        let a = Around { towns: vec![(town, 120.0)], ..Default::default() };
        let l = lay(&a, &[], &[], &land);
        let cairn = l.iter().find(|m| m.kind == CAIRN).expect("no cairn");
        assert!(cairn.at.distance(hill) < 60.0, "{}", cairn.at);
        assert!(pieces(cairn, &land).len() == 3 && push(cairn, cairn.at + DVec2::new(0.9, 0.0), land(cairn.at.x, cairn.at.y).0, 0.3, 1.7, 0.48, &land).length() > 0.0);
        assert!(lay(&a, &[], &[], &flat).iter().all(|m| m.kind != CAIRN));
    }
    #[test]
    fn along_a_road_there_is_always_something_ahead() {
        let m = DVec2::new(1000.0, 1000.0);
        let a = Around { towns: vec![(m, 120.0)], ways: vec![(m, m + DVec2::new(5000.0, 0.0), 3.0)], ..Default::default() };
        let l = lay(&a, &[], &[], &flat);
        // (beside the road; further out others stand on their own)
        let beside = l.iter().filter(|x| (x.at.y - m.y).abs() < 60.0).count();
        assert!(beside >= 18 && beside <= 32, "{beside}");
        assert_eq!(l, lay(&a, &[], &[], &flat));
        for k in &l {
            assert!((k.at.y - 1000.0).abs() > 14.0 && off(m, k.at).length() > 150.0, "{k:?}");
        }
        for kind in [RUIN, CHAPEL, GREAT] {
            assert!(l.iter().any(|k| k.kind == kind), "no {kind}");
        }
    }
    #[test]
    fn a_dead_place_stands_in_ruins_and_walls_stop_a_walker() {
        let dead = [(DVec2::new(200.0, 200.0), 0.0), (DVec2::new(201.0, 201.0), 0.0), (DVec2::new(240.0, 200.0), 1.0)];
        let l = lay(&Around::default(), &dead, &[], &flat);
        assert_eq!(l.len(), 2);
        let (a, _, _) = stumps(&l[0]).find(|s| s.2 > 1.0).expect("a wall that stands");
        assert!(push(&l[0], place(&l[0], a + Vec2::splat(0.05)), 40.0, 0.3, 1.7, 0.48, &flat).length() > 0.2);
        let c = Mark { at: DVec2::ZERO, along: Vec2::X, kind: CHAPEL, seed: 1 };
        assert!(push(&c, DVec2::new(1.0, 1.0), 40.0, 0.3, 1.7, 0.48, &flat).length() > 1.0);
        assert_eq!(push(&c, DVec2::new(1.0, 5.0), 40.0, 0.3, 1.7, 0.48, &flat), Vec2::ZERO);
    }
}
