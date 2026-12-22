// Things worth walking to, out in the country: a chapel, the ruins of a house, a great old tree. Along every road and street that
// leads out of a town there is one about every 250 m, on the highest ground near it, and where a place has died its houses stand
// as ruins. Laid out at loading like the fields (country.rs) and drawn by the same pipeline (country.wgsl)
use crate::country::{Around, Field, Land, Piece};
use crate::towns::off;
use glam::{DVec2, Vec2};
use std::collections::BTreeMap;
use worldsim::grid::hash;

// kinds of piece, after those of country.rs
pub const RUIN: u32 = 5;
pub const CHAPEL: u32 = 6;
pub const GREAT: u32 = 7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: DVec2,
    pub along: Vec2,
    pub kind: u32, // RUIN, CHAPEL or GREAT
    pub seed: u32,
}
const APART: f64 = 250.0;
// half of the ground each takes
fn ground_of(kind: u32) -> Vec2 {
    match kind {
        RUIN => Vec2::new(4.2, 3.2),
        CHAPEL => Vec2::new(7.0, 3.4),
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
    Field::bare(m.at, m.along, ground_of(m.kind) + Vec2::splat(3.0))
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
    #[test]
    fn along_a_road_there_is_always_something_ahead() {
        let m = DVec2::new(1000.0, 1000.0);
        let a = Around { towns: vec![(m, 120.0)], ways: vec![(m, m + DVec2::new(5000.0, 0.0), 3.0)], ..Default::default() };
        let l = lay(&a, &[], &[], &flat);
        assert!(l.len() >= 12 && l.len() <= 24, "{}", l.len());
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
