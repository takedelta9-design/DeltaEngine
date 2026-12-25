// Where in a place everybody lives and works: streets along the paths that lead out of it, side streets from them, and plots on both sides. The
// inner plots are taken first, so a place grows outwards over the years. What needs land of its own lies outside: farms, mines, boats. Every
// building has the size it has in the world, and none stands in water, on a street or a path, on a steep slope or in another one.
use super::keep::keep;
use super::roads::{add, mid, to, Road, P};
use super::trades::*;
use super::*;
#[cfg(test)]
#[path = "town_room_tests.rs"]
mod room_tests;

pub const STREET: f32 = 2.6; // half as wide
pub const PATH: f32 = 1.7;
const STEP: f32 = 26.0;
const FRONT: f32 = 3.0; // between the street and the house, at least
const GAP: f32 = 2.5; // between two houses

// half as long (along the street) and half as deep
pub fn home_size(h: u32) -> (f32, f32) {
    let r = (h.wrapping_mul(0x9e37_79b9) >> 8 & 0xffff) as f32 / 65535.0;
    (4.6 + 1.8 * r, 3.5 + (r * 7.0).fract())
}
pub fn firm_size(most: u32) -> (f32, f32) {
    let n = (most as f32).sqrt();
    ((4.5 + n * 1.5).min(17.0), (3.8 + n * 0.9).min(11.0))
}
// A building on the ground. `way`: along its long side; the street lies at its right hand
#[derive(Clone, Copy, Default)]
pub struct Plot {
    pub at: P,
    pub way: f32,
    pub half: (f32, f32),
}
impl Plot {
    fn along(&self) -> P {
        (self.way.cos(), self.way.sin())
    }
    pub fn point(&self, u: f32, v: f32) -> P {
        let (c, s) = self.along();
        let (u, v) = (u * self.half.0, v * self.half.1);
        add(self.at, (c * u - s * v, s * u + c * v))
    }
    // do the two come closer than `gap`
    fn meets(&self, o: &Plot, gap: f32) -> bool {
        let d = to(self.at, o.at);
        let (a, b) = (self.along(), o.along());
        let dot = |p: P, q: P| p.0 * q.0 + p.1 * q.1;
        let turn = |p: P| (-p.1, p.0);
        let wide = |h: &Plot, x: P, n: P| h.half.0 * dot(x, n).abs() + h.half.1 * dot(turn(x), n).abs();
        [a, turn(a), b, turn(b)].into_iter().all(|n| dot(d, n).abs() < wide(self, a, n) + wide(o, b, n) + gap)
    }
    // metres from its walls to a straight line from p to q
    pub fn off(&self, p: P, q: P) -> f32 {
        let (c, s) = self.along();
        let mine = |p: P| { let d = to(self.at, p); (d.0 * c + d.1 * s, -d.0 * s + d.1 * c) };
        let (a, b) = (mine(p), mine(q));
        let (hx, hy) = self.half;
        // does it run through
        let (d, mut t0, mut t1) = ((b.0 - a.0, b.1 - a.1), 0.0f32, 1.0f32);
        for (a, d, h) in [(a.0, d.0, hx), (a.1, d.1, hy)] {
            if d.abs() < 1e-5 {
                if a.abs() > h {
                    t0 = 2.0;
                }
            } else {
                let (u, v) = ((-h - a) / d, (h - a) / d);
                (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
            }
        }
        if t0 <= t1 {
            return 0.0;
        }
        let end = |p: P| (p.0.abs() - hx).max(0.0).hypot((p.1.abs() - hy).max(0.0));
        let l2 = (d.0 * d.0 + d.1 * d.1).max(1e-6);
        let corner = |x: f32, y: f32| { let t = (((x - a.0) * d.0 + (y - a.1) * d.1) / l2).clamp(0.0, 1.0); (a.0 + d.0 * t - x).hypot(a.1 + d.1 * t - y) };
        end(a).min(end(b)).min(corner(hx, hy)).min(corner(-hx, hy)).min(corner(hx, -hy)).min(corner(-hx, -hy))
    }
}
// What stands and runs where, in squares of 32 m. Streets that come closer than 27 m to a square are on its list, and houses whose middle is
// closer than 45 m: from the middle of the largest building that is as far as anything can matter
#[derive(Default)]
pub struct Taken {
    cells: HashMap<(i32, i32), Vec<u32>>,
    plots: Vec<Plot>,
    ways: Vec<(P, P, f32)>, // from, to, half as wide
}
const WAY: u32 = 1 << 31;
impl Taken {
    fn square(p: P) -> (i32, i32) {
        let c = |v: f32| (v.rem_euclid(LONG) / 32.0) as i32 & 8191;
        (c(p.0), c(p.1))
    }
    fn file(&mut self, a: P, d: P, reach: f32, id: u32) {
        let (x, y) = (a.0.rem_euclid(LONG), a.1.rem_euclid(LONG));
        let c = |v: f32| (v / 32.0).floor() as i32;
        for j in c(y + d.1.min(0.0) - reach)..=c(y + d.1.max(0.0) + reach) {
            for i in c(x + d.0.min(0.0) - reach)..=c(x + d.0.max(0.0) + reach) {
                self.cells.entry((i & 8191, j & 8191)).or_default().push(id);
            }
        }
    }
    pub fn build(&mut self, p: Plot) {
        self.file(p.at, (0.0, 0.0), 45.0, self.plots.len() as u32);
        self.plots.push(p);
    }
    pub fn pave(&mut self, a: P, b: P, half: f32) {
        self.file(a, to(a, b), 27.0, self.ways.len() as u32 | WAY);
        self.ways.push((a, b, half));
    }
    fn near(&self, p: P) -> impl Iterator<Item = u32> + '_ {
        self.cells.get(&Self::square(p)).into_iter().flatten().copied()
    }
    // is there room for this one
    pub fn room(&self, p: &Plot) -> bool {
        !self.near(p.at).any(|k| if k & WAY != 0 { let w = &self.ways[(k ^ WAY) as usize]; p.off(w.0, w.1) < w.2 + FRONT - 0.5 } else { p.meets(&self.plots[k as usize], GAP) })
    }
    // can a street of this width run here without going through a house
    fn open(&self, a: P, b: P) -> bool {
        !self.near(mid(a, b, 0.5)).any(|k| k & WAY == 0 && self.plots[k as usize].off(a, b) < STREET + FRONT)
    }
    // does a path run between the houses there and through none
    fn clear(&self, a: P, b: P) -> bool {
        let d = to(a, b);
        let n = (d.0.hypot(d.1) / 16.0).ceil().max(1.0) as usize;
        (0..n).all(|i| !self.near(mid(a, b, (i as f32 + 0.5) / n as f32)).any(|k| k & WAY == 0 && self.plots[k as usize].off(a, b) < PATH + 1.0))
    }
    // how far off the next street or path is
    fn street(&self, p: P) -> f32 {
        let q = Plot { at: p, way: 0.0, half: (0.0, 0.0) };
        self.near(p).filter(|k| k & WAY != 0).map(|k| { let w = &self.ways[(k ^ WAY) as usize]; q.off(w.0, w.1) }).fold(f32::MAX, f32::min)
    }
}
impl Land {
    // a building can stand there: dry all around, and the slope is not more than its foundation makes up for
    pub fn bears(&self, p: &Plot) -> bool {
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for (u, v) in [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let s = self.spot_at(p.point(u, v));
            if !s.free(2.5) {
                return false;
            }
            (lo, hi) = (lo.min(s.h), hi.max(s.h));
        }
        // a brook can run between those: the same places `faults` looks at
        hi - lo < 0.26 * 2.0 * p.half.0.hypot(p.half.1) && (-2..3).all(|j| (-2..3).all(|i| i % 2 == 0 && j % 2 == 0 || !self.spot_at(p.point(i as f32 * 0.5, j as f32 * 0.5)).damp()))
    }
    fn walkable(&self, a: P, b: P) -> bool {
        [0.33, 0.67, 1.0].iter().all(|t| { let q = mid(a, b, *t); self.steep_at(q) < 0.32 && self.spot_at(q).free(4.0) }) && self.dry(a, b)
    }
}
#[derive(Clone)]
pub struct Plan {
    pub plots: Vec<Plot>,
    pub streets: Vec<(P, P, i32)>, // from, to; since which day
    pub wide: f32, // as far as it has come
    far: f32,      // and as far as there is ground kept for it
    at: Vec<u32>,  // for every plot the step of a street it is at
    steps: Vec<(u32, i32)>, // every step: the one before it, and since when it is there
    of: Vec<u32>,  // for every piece of a street its step
}
// nobody has built there yet, so there is no street either
pub(super) const LATER: i32 = ALIVE - 1;
impl Plan {
    // a plot is taken: the street to it is there from then on, if it was not before
    fn opens(&mut self, plot: usize, day: i32) {
        let mut k = self.at.get(plot).copied().unwrap_or(NONE);
        while k != NONE && self.steps[k as usize].1 > day {
            self.steps[k as usize].1 = day;
            k = self.steps[k as usize].0;
        }
    }
    fn dated(&mut self) {
        for (s, k) in self.streets.iter_mut().zip(&self.of) {
            s.2 = self.steps[*k as usize].1;
        }
    }
    // how far it reaches, with everything up to that plot
    fn reach(&self, mid: P, plots: usize) -> f32 {
        self.plots.iter().take(plots).map(|p| { let d = to(mid, p.at); d.0.hypot(d.1) + 20.0 }).fold(60.0, f32::max).min(self.far)
    }
}
// one step of a street for every 26 m of a path, and the corners between the steps
struct Out {
    pts: Vec<P>,
    via: Vec<Vec<P>>,
}
struct Street {
    pts: Vec<P>,
    via: Vec<Vec<P>>, // of a path: where it bends between one step and the next
    given: bool,   // one of the ways out of the place: it may cross a bridge
    of: (usize, usize), // which street it leaves, at which step
}
impl Street {
    // the pieces from one step to the next
    fn step(&self, i: usize, mut f: impl FnMut(P, P)) {
        let mut p = self.pts[i - 1];
        for q in self.via.get(i - 1).into_iter().flatten().chain([&self.pts[i]]) {
            let d = to(p, *q);
            if d.0.hypot(d.1) > 0.05 {
                f(p, *q);
                p = *q;
            }
        }
    }
}
#[cfg(test)]
mod cramped {
    use super::*;
    // a place with more houses than there is ground for, here none at all: the layout still ends
    #[test]
    fn a_town_without_room_ends() {
        let n = 4096;
        // heights that jump from one end of the scale to the other: no plot is level enough
        let levels = (0..n * n).map(|i| [if (i % n + i / n) % 2 == 0 { 40_000 } else { 100 }, 0]).collect();
        let none = || Field::new(1, 0.0);
        let land = Land { high: Field::new(n, 40.0), wet: none(), crop: none(), site: none(), coast: vec![], river: vec![], warm: none(), rain: none(), tint: vec![], way: none(), steep: none(), dug: vec![], seed: 1, levels, nodes: vec![0; n * n] };
        let need = [((5.0, 4.0), 0); 5];
        let p = plan(&land, (9000.0, 9000.0), 7, &need, &[], &Taken::default());
        assert_eq!(p.plots.len(), need.len());
    }
    // a town of some size keeps an open square beside its middle, on a street
    #[test]
    fn a_town_has_a_square() {
        let n = 4096;
        let none = || Field::new(1, 0.0);
        let land = Land { high: Field::new(n, 40.0), wet: none(), crop: none(), site: none(), coast: vec![], river: vec![], warm: none(), rain: none(), tint: vec![], way: none(), steep: none(), dug: vec![], seed: 1, levels: vec![[20_000, 0]; n * n], nodes: vec![0; n * n] };
        for seed in 0..8 {
            let at = (9000.0, 9000.0);
            let need = [((5.0, 4.0), 0); 80];
            let p = plan(&land, at, seed, &need, &[], &Taken::default());
            // some square of 20 m on a street, within 60 m, that no building comes into
            let free = p.streets.iter().any(|s| {
                let d = to(s.0, s.1);
                let way = d.1.atan2(d.0);
                [0.0, 0.5].iter().any(|t| [1.0f32, -1.0].iter().any(|side| {
                    let off = (STREET + FRONT + SQUARE_HALF) * side;
                    let q = Plot { at: add(mid(s.0, s.1, *t), (-way.sin() * off, way.cos() * off)), way, half: (SQUARE_HALF, SQUARE_HALF) };
                    let m = to(at, q.at);
                    m.0.hypot(m.1) <= 60.0 && !p.plots.iter().any(|h| q.meets(h, 0.0))
                }))
            });
            assert!(free, "no square with seed {seed}");
        }
    }
}
// Streets and plots for everybody who ever had one here. need: for every plot, inner ones first, how large it has to be and since when it was
// taken; ways: where the paths go, from the middle; taken: what lies here already
pub fn plan(land: &Land, at: P, h: u32, need: &[((f32, f32), i32)], ways: &[Vec<P>], taken: &Taken) -> Plan {
    let mut out: Vec<Out> = vec![];
    for w in ways {
        let Some(far) = w.iter().find(|p| p.0.hypot(p.1) > 70.0).or(w.last()) else { continue };
        let a = far.1.atan2(far.0);
        if w.len() > 1 && out.iter().all(|o| turn(a - o.pts[1].1.atan2(o.pts[1].0)).abs() > 0.60) {
            let (mut l, mut left, mut p) = (Out { pts: vec![(0.0, 0.0)], via: vec![vec![]] }, STEP, (0.0, 0.0));
            for q in &w[1..] {
                loop {
                    let d = (q.0 - p.0).hypot(q.1 - p.1);
                    if d < left {
                        left -= d;
                        p = *q;
                        l.via.last_mut().unwrap().push(p);
                        break;
                    }
                    p = (p.0 + (q.0 - p.0) * left / d, p.1 + (q.1 - p.1) * left / d);
                    l.pts.push(p);
                    l.via.push(vec![]);
                    left = STEP;
                }
            }
            if l.pts.len() > 1 {
                out.push(l);
            }
        }
    }
    let mut wide = 70.0 + 4.0 * (need.len() as f32).sqrt();
    loop {
        if let Some(p) = lay(land, at, h, need, &out, taken, wide, wide > 3600.0, wide > WIDEST) {
            return p;
        }
        wide *= 1.16;
    }
}
// a town that has grown this wide and still has a house without room takes what it gets: it would never end else
const WIDEST: f32 = 5000.0;
fn turn(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
// From so many buildings on a place keeps an open square beside its middle, along a street, for a market or a well (the game finds
// it by itself: it is the ground nobody built on). None where there is no room for one near enough
const SQUARE_FROM: usize = 40;
const SQUARE_HALF: f32 = 10.0;
fn square(land: &Land, mid_: P, streets: &[Street], own: &Taken, taken: &Taken) -> Option<Plot> {
    let off = STREET + FRONT + SQUARE_HALF;
    let mut found: Vec<(f32, Plot)> = vec![];
    for s in streets {
        for w in s.pts.windows(2) {
            let d = to(w[0], w[1]);
            let way = d.1.atan2(d.0);
            for t in [0.0, 0.5] {
                let at = mid(w[0], w[1], t);
                for side in [off, -off] {
                    let p = Plot { at: add(at, (-way.sin() * side, way.cos() * side)), way, half: (SQUARE_HALF, SQUARE_HALF) };
                    let m = to(mid_, p.at);
                    let far = m.0.hypot(m.1);
                    if far <= 60.0 {
                        found.push((far, p));
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|f| f.1).find(|p| own.room(p) && taken.room(p) && land.bears(p))
}
#[allow(clippy::too_many_arguments)]
fn lay(land: &Land, mid_: P, h: u32, need: &[((f32, f32), i32)], ways: &[Out], taken: &Taken, wide: f32, last: bool, cramped: bool) -> Option<Plan> {
    let here = |p: P| add(mid_, p);
    let mut own = Taken::default();
    let mut streets: Vec<Street> = vec![];
    for w in ways {
        let pts: Vec<P> = w.pts.iter().take_while(|p| p.0.hypot(p.1) <= wide).map(|p| here(*p)).collect();
        if pts.len() > 1 {
            let via = w.via.iter().take(pts.len() - 1).map(|v| v.iter().map(|p| here(*p)).collect()).collect();
            let s = Street { pts, via, given: true, of: (usize::MAX, 0) };
            (1..s.pts.len()).for_each(|i| s.step(i, |a, b| own.pave(a, b, STREET)));
            streets.push(s);
        }
    }
    // without paths enough to lead anywhere they make streets of their own
    let first = if let Some(s) = streets.first() { let d = to(s.pts[0], s.pts[1]); d.1.atan2(d.0) } else { unit(h) * std::f32::consts::TAU };
    let mut todo: std::collections::VecDeque<(P, f32, u32, (usize, usize))> = Default::default();
    for k in 0..2usize.saturating_sub(streets.len()) {
        todo.push_back((mid_, first + std::f32::consts::PI + (k + streets.len()).saturating_sub(1) as f32 * std::f32::consts::PI + unit(hash(h)) * 0.5 - 0.25, 0, (usize::MAX, 0)));
    }
    let side = |todo: &mut std::collections::VecDeque<_>, id: usize, i: usize, p: P, a: f32, level: u32, k: u32| {
        if level < 3 && (i + 1) % 4 == (id + 1) % 4 && i > 1 {
            for s in [-1.0f32, 1.0] {
                if unit(hash(k ^ s.to_bits())) < if level == 0 { 0.95 } else { 0.72 } {
                    todo.push_back((p, a + s * (std::f32::consts::FRAC_PI_2 + (unit(hash(k ^ 9)) - 0.5) * 0.25), level + 1, (id, i)));
                }
            }
        }
    };
    for (id, s) in streets.iter().enumerate() {
        for i in 2..s.pts.len() {
            let d = to(s.pts[i - 1], s.pts[i]);
            if land.spot_at(s.pts[i]).free(5.0) {
                side(&mut todo, id, i, s.pts[i], d.1.atan2(d.0), 0, hash(h ^ (id as u32) << 12 ^ i as u32));
            }
        }
    }
    while let Some((from, way, level, of)) = todo.pop_front() {
        let id = streets.len();
        let (mut p, mut a) = (from, way);
        let mut l = vec![p];
        let longest = if level == 0 { 400 } else { 14 + (hash(h ^ id as u32 * 31) % 9) as usize };
        while l.len() < longest {
            let k = hash(h ^ (id as u32) << 12 ^ l.len() as u32);
            a += (unit(k) - 0.5) * 0.10;
            let q = add(p, (a.cos() * STEP, a.sin() * STEP));
            let m = to(mid_, q);
            // not close along another street or path; near its own beginning it has to be
            let least = if l.len() < 2 { 14.0 } else { 22.0 };
            if m.0.hypot(m.1) > wide || own.street(q).min(taken.street(q)) < least || !taken.open(p, q) || !land.walkable(p, q) {
                break;
            }
            p = q;
            l.push(p);
            side(&mut todo, id, l.len() - 1, p, a, level, k);
        }
        if l.len() < 2 {
            continue;
        }
        l.windows(2).for_each(|w| own.pave(w[0], w[1], STREET));
        streets.push(Street { pts: l, via: vec![], given: false, of });
    }
    // places for a house, every 13 m on both sides, the inner ones first
    struct Site { street: usize, step: usize, at: P, way: f32, yard: f32, rank: f32, gone: bool }
    let mut sites: Vec<Site> = vec![];
    for (id, s) in streets.iter().enumerate() {
        for i in 1..s.pts.len() {
            let (a, b) = (s.pts[i - 1], s.pts[i]);
            if s.given && [0.0, 0.5, 1.0].iter().any(|t| !land.spot_at(mid(a, b, *t)).free(1.0)) {
                continue;
            }
            let d = to(a, b);
            let w = d.1.atan2(d.0);
            for k in 0..4u32 {
                let g = hash(h ^ (id as u32) << 14 ^ (i as u32) << 2 ^ k);
                let q = mid(a, b, 0.25 + 0.5 * (k / 2) as f32);
                let m = to(mid_, q);
                sites.push(Site { street: id, step: i, at: q, way: w + if k % 2 == 0 { 0.0 } else { std::f32::consts::PI } + (unit(hash(g)) - 0.5) * 0.10, yard: unit(g) * 3.0, rank: m.0.hypot(m.1) + unit(hash(g ^ 5)) * 40.0, gone: false });
            }
        }
    }
    sites.sort_by(|a, b| a.rank.total_cmp(&b.rank));
    if sites.len() < need.len() && !last {
        return None;
    }
    if need.len() >= SQUARE_FROM {
        if let Some(p) = square(land, mid_, &streets, &own, taken) {
            own.build(p); // kept free: it is not one of the plots
        }
    }
    let mut plots = Vec::with_capacity(need.len());
    // all steps of all streets in one row
    let from: Vec<usize> = streets.iter().scan(0, |n, s| { *n += s.pts.len(); Some(*n - s.pts.len()) }).collect();
    let steps: Vec<(u32, i32)> = streets.iter().enumerate().flat_map(|(k, s)| { let from = &from; (0..s.pts.len()).map(move |i| (if i > 1 { (from[k] + i - 1) as u32 } else if s.of.0 < k { (from[s.of.0] + s.of.1) as u32 } else { NONE }, ALIVE)) }).collect();
    let mut plan = Plan { plots: vec![], streets: vec![], wide, far: wide, at: vec![], steps, of: vec![] };
    let mut first = 0;
    for (half, since) in need {
        while first < sites.len() && sites[first].gone {
            first += 1;
        }
        let mut got = None;
        for k in first..sites.len() {
            if sites[k].gone {
                continue;
            }
            let s = &sites[k];
            let off = STREET + FRONT + s.yard + half.1;
            let p = Plot { at: add(s.at, (-s.way.sin() * off, s.way.cos() * off)), way: s.way, half: *half };
            if own.room(&p) && taken.room(&p) && land.bears(&p) {
                got = Some((k, p));
                break;
            }
            // where not even a small house fits nobody has to look again
            sites[k].gone = half.0 < 6.6;
        }
        match got {
            Some((k, p)) => {
                let s = &mut sites[k];
                s.gone = true;
                plan.at.push((from[s.street] + s.step) as u32);
                plan.opens(plan.at.len() - 1, *since);
                own.build(p);
                plots.push(p);
            }
            None if !last => return None,
            // wherever there is room
            None => {
                let spot = |k: u32| { let (r, a) = ((k as f32).sqrt() * 14.0 + 30.0, k as f32 * 2.399_963); Plot { at: here((a.cos() * r, a.sin() * r)), way: a + 1.6, half: *half } };
                // (where there is none at all it stands badly, as one of the places outside does then)
                let p = (0..60_000u32).map(spot).find(|p| own.room(p) && taken.room(p) && land.bears(p)).or_else(|| cramped.then(|| spot(plots.len() as u32)))?;
                own.build(p);
                plots.push(p);
                plan.at.push(NONE);
            }
        }
    }
    // a piece of a street is there from the day on which the first plot at it or behind it was taken. Over water it is the bridge of the path
    for (k, s) in streets.iter().enumerate() {
        for i in (1..s.pts.len()).filter(|i| plan.steps[from[k] + i].1 != ALIVE) {
            s.step(i, |a, b| if land.dry(a, b) {
                plan.streets.push((a, b, 0));
                plan.of.push((from[k] + i) as u32);
            });
        }
    }
    plan.plots = plots;
    plan.dated();
    Some(plan)
}
// Places outside for farms, mines, landings: as good as there are for what they do, and free
pub fn outside(land: &Land, at: P, kind: usize, id: u32, half: (f32, f32), wide: f32, taken: &Taken) -> Plot {
    let site = TRADES[kind].site;
    let mut found: Vec<(f32, Plot)> = vec![];
    for k in 0..90u32 {
        let h = hash(id.wrapping_mul(977) ^ k);
        let a = unit(h) * std::f32::consts::TAU;
        let r = wide * 0.9 + 50.0 + unit(hash(h)).powf(1.3) * match site { Site::Edge => 260.0, Site::Fields => 2300.0, Site::Ore | Site::Coal => 4200.0, _ => 3000.0 };
        let q = add(at, (a.cos() * r, a.sin() * r));
        let c = cell(q, N);
        let (x, y) = ((q.0 / 64.0 - 0.5).round() as i32, (q.1 / 64.0 - 0.5).round() as i32);
        if land.wet.at(x, y) >= 1.0 || land.high.at(x, y) < 0.8 {
            continue;
        }
        let steep = land.steep_at(q);
        let s = match site {
            Site::Fields => land.crop.v[c] * 2.0 - steep * 4.0,
            Site::Shore => (-3..4).flat_map(|j| (-3..4).map(move |i| (i, j))).filter(|o| land.wet.at(x + o.0, y + o.1) > 0.04).map(|o| 2.0 - (o.0 as f32).hypot(o.1 as f32) * 0.3).fold(0.0, f32::max) - steep,
            Site::Woods => land.tint[c][3] * 1.5 - steep,
            Site::Hills => step(0.04, 0.3, steep) * 1.4,
            Site::Ore => (land.dug[c] & 12 != 0) as u32 as f32 * 2.0 + steep,
            Site::Coal => (land.dug[c] & 1 != 0) as u32 as f32 * 2.0,
            _ => -steep * 3.0,
        } - r / 5200.0 + unit(hash(h ^ 3)) * 0.3;
        found.push((s, Plot { at: q, way: unit(hash(h ^ 11)) * std::f32::consts::TAU, half }));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let fits = |p: &Plot| taken.room(p) && land.bears(p);
    // or a little to one side of a good one
    for (_, p) in &found {
        for j in 0..7 {
            let a = j as f32 * 2.399_963;
            let r = (j as f32).sqrt() * 17.0;
            let q = Plot { at: add(p.at, (a.cos() * r, a.sin() * r)), way: p.way + j as f32 * 0.5, half };
            if fits(&q) {
                return q;
            }
        }
    }
    (0..60_000u32).map(|k| { let (r, a) = (wide + (k as f32).sqrt() * 15.0, k as f32 * 2.399_963); Plot { at: add(at, (a.cos() * r, a.sin() * r)), way: a, half } }).find(fits).unwrap_or(Plot { at, way: 0.0, half })
}
// What is wrong with where things stand: buildings in water, on a street or a path, in one another
pub fn faults(land: &Land, all: &[Plot], streets: &[(P, P, i32)], roads: &[Road]) -> Vec<String> {
    let mut t = Taken::default();
    streets.iter().for_each(|s| t.pave(s.0, s.1, STREET));
    roads.iter().for_each(|r| t.pave(r.a, r.b, PATH));
    let wet = all.par_iter().filter(|p| (-2..3).any(|j| (-2..3).any(|i| land.spot_at(p.point(i as f32 * 0.5, j as f32 * 0.5)).wet()))).count();
    let on = all.par_iter().filter(|p| t.near(p.at).any(|k| { let w = &t.ways[(k ^ WAY) as usize]; p.off(w.0, w.1) < w.2 + 1.0 })).count();
    let mut b = Taken::default();
    let mut into = 0;
    for p in all {
        into += b.near(p.at).any(|k| p.meets(&b.plots[k as usize], 0.5)) as usize;
        b.build(*p);
    }
    // every 20 cm, not at the places the layout itself asked at
    let wade = |a: P, b: P| { let d = to(a, b); let n = (d.0.hypot(d.1) * 5.0).ceil().max(1.0) as usize; (0..n).any(|i| land.spot_at(mid(a, b, (i as f32 + 0.5) / n as f32)).wet()) };
    let in_water = streets.par_iter().filter(|s| wade(s.0, s.1)).count();
    let paths = roads.par_iter().filter(|r| r.kind & (roads::BRIDGE | roads::FERRY) == 0 && wade(r.a, r.b)).count();
    [("buildings in water", wet), ("buildings on a street or a path", on), ("buildings in one another", into), ("streets in water", in_water), ("paths in water without a bridge", paths)].iter().filter(|x| x.1 > 0).map(|x| format!("{}: {}", x.0, x.1)).collect()
}
// Everything that was ever built, and where: the paths first, then one place after the other, the large ones before the small ones next to them, and
// at last what stands outside
#[derive(Clone)]
pub struct Laid {
    pub roads: Vec<Road>,
    pub plans: Vec<Plan>,
    pub at: Vec<P>, // the middle of each place
    pub homes: Vec<Plot>,
    pub firms: Vec<Plot>,
    on: Vec<u32>, // the plot each home stands on
    pub built: Vec<u32>, // for how many people each business was built. More may work there one day, but its house does not grow
    links: u32, // how many of the ways between the places are among the roads
}
keep!(Plot { at, way, half });
keep!(Plan { plots, streets, wide, far, at, steps, of });
keep!(Road { a, b, from, load, kind });
keep!(Laid { roads, plans, at, homes, firms, on, built, links });
// what stands outside the city keeps so far from its middle: it is to grow
const RIM: f32 = crate::city::lay::WIDE * 1.12;
impl crate::city::City {
    // the ground it takes
    fn covers(&self, t: &mut Taken) {
        for s in &self.streets {
            s.line.windows(2).for_each(|w| t.pave(w[0], w[1], s.half + s.pave));
        }
        self.lots.iter().for_each(|l| t.build(Plot { at: l.at, way: l.way, half: l.yard }));
        // (the tracks run on into the country)
        for a in self.areas.iter().filter(|a| a.ground == crate::city::Ground::Rail) {
            let n = a.edge.len();
            (0..n).for_each(|i| t.pave(a.edge[i], a.edge[(i + 1) % n], 6.0));
        }
    }
}
impl Sim<'_> {
    // the streets of the city as the rest of the world knows them, each piece from the year on in which it was laid
    fn town_plan(&self) -> Plan {
        let t = &self.town;
        let at = |i: u32| add(t.at, t.net.at[i as usize]);
        let streets: Vec<(P, P, i32)> = t.net.all().into_iter().filter(|e| e.1.since > 0 && !matches!(e.1.way, crate::city::net::Way::Motorway | crate::city::net::Way::Rail | crate::city::net::Way::River | crate::city::net::Way::Shore | crate::city::net::Way::Field)).map(|((a, b), e)| (at(a), at(b), (e.since - 1) * YEAR)).filter(|s| self.land.dry(s.0, s.1)).collect();
        let wide = t.standing().map(|h| h.1.at.0.hypot(h.1.at.1)).fold(100.0, f32::max) + 50.0;
        Plan { plots: vec![], streets, wide, far: RIM, at: vec![], steps: vec![], of: vec![] }
    }
}
// how many plots a place keeps free for the years to come
fn spare(plots: u32) -> usize {
    3 + plots as usize / 12
}
// and how large it can become some day: as many as its fields feed in our time, and those who go to work in the city from there. What is kept for that
// has no street yet. Now and then there is room for a workshop
fn some_day(p: &Place) -> usize {
    if p.to == ALIVE { ((22.0 + p.food * 62.0) * 0.72) as usize + 40 } else { 0 }
}
fn free_plot(k: usize) -> ((f32, f32), i32) {
    (if k % 7 == 3 { (9.0, 6.5) } else { (6.2, 4.4) }, LATER)
}
impl Laid {
    // `then`: the same land some years later. What is built until then has its place kept free already, and some more besides
    pub(super) fn of(s: &mut Sim, then: &Sim) -> Laid {
        let land = s.land;
        // the middle of a place is a dry spot, to the metre
        let city = s.city() as u32;
        let dry: Vec<P> = s.places.par_iter().enumerate().map(|(k, p)| { if s.in_town(k as u32) { return p.at } let q = land.dry_near(p.at, 14.0, 215.0).or_else(|| land.dry_near(p.at, 5.0, 215.0)).unwrap_or(p.at); (q.0.round(), q.1.round()) }).collect();
        s.places.iter_mut().zip(&dry).for_each(|(p, q)| p.at = *q);
        let (roads, ways) = roads::lay(land, &s.places, &s.links, 0, &[], &|place, to| s.door(place, to));
        let mut taken = Taken::default();
        roads.iter().for_each(|r| taken.pave(r.a, r.b, PATH));
        // the city has a plan of its own (city/): the villages and whatever stands outside keep off it
        s.plan_of(s.now() + YEAR).covers(&mut taken);
        // every plot is as large as the largest that ever stood on it
        // (those for later lie at streets that are there: land to build on)
        let last = s.now() + YEAR;
        let mut need: Vec<Vec<((f32, f32), i32)>> = s.places.iter().zip(&then.places).enumerate().map(|(k, (p, q))| { if s.in_town(k as u32) { return vec![] } let n = p.plots.max(q.plots); let n = n as usize + if p.to == ALIVE { spare(n) } else { 0 }; let mut l = vec![((4.6, 3.5), last); n]; l.extend((n..some_day(p)).map(free_plot)); l }).collect();
        let mut took = |place: u32, plot: u32, half: (f32, f32), day: i32| if plot != NONE && (place as usize) < need.len() && !s.in_town(place) {
            let n = &mut need[place as usize][plot as usize];
            *n = ((n.0.0.max(half.0), n.0.1.max(half.1)), n.1.min(day));
        };
        for s in [&*s, then] {
            s.homes.iter().enumerate().for_each(|(i, h)| took(h.place, h.plot, home_size(i as u32), h.from.min(last)));
            s.firms.iter().for_each(|f| took(f.place, f.plot, firm_size(f.peak), f.from.min(last)));
        }
        let mut order: Vec<usize> = (0..s.places.len()).collect();
        order.sort_by_key(|p| (std::cmp::Reverse(need[*p].len()), *p));
        let mut turn = vec![0usize; s.places.len()];
        for (k, p) in order.iter().enumerate() {
            turn[*p] = order[..k].iter().filter(|q| far(s.places[**q].at, s.places[*p].at) < 2600.0).map(|q| turn[*q] + 1).max().unwrap_or(0);
        }
        let mut plans: Vec<Option<Plan>> = s.places.iter().map(|_| None).collect();
        plans[city as usize] = Some(s.town_plan());
        for t in 0..=turn.iter().copied().max().unwrap_or(0) {
            let now: Vec<usize> = (0..plans.len()).filter(|p| turn[*p] == t && plans[*p].is_none()).collect();
            let done: Vec<Plan> = now.par_iter().map(|p| plan(land, s.places[*p].at, hash(land.seed ^ (*p as u32).wrapping_mul(0x51ed)), &need[*p], &ways[*p], &taken)).collect();
            for (p, d) in now.into_iter().zip(done) {
                d.streets.iter().for_each(|s| taken.pave(s.0, s.1, STREET));
                d.plots.iter().for_each(|q| taken.build(*q));
                plans[p] = Some(d);
            }
        }
        let mut plans: Vec<Plan> = plans.into_iter().flatten().collect();
        for (k, p) in plans.iter_mut().enumerate().filter(|p| p.0 != city as usize) {
            p.wide = p.reach(dry[k], need[k].iter().take_while(|n| n.1 != LATER).count());
        }
        let on = |place: u32, plot: u32, half: (f32, f32)| Plot { half, ..plans[place as usize].plots[plot as usize] };
        let homes = s.homes.iter().enumerate().map(|(i, h)| if h.plot == NONE { Plot { at: s.places[h.place as usize].at, ..Default::default() } } else if s.in_town(h.place) { s.spot_of(h.plot) } else { on(h.place, h.plot, home_size(i as u32)) }).collect();
        let mut firms = vec![];
        for (i, f) in s.firms.iter().enumerate() {
            let half = firm_size(f.peak);
            firms.push(if s.in_town(f.place) && f.plot != NONE { s.spot_of(f.plot) } else if f.plot != NONE { on(f.place, f.plot, half) } else {
                let p = outside(land, s.places[f.place as usize].at, f.kind as usize, i as u32, half, if s.in_town(f.place) { RIM } else { plans[f.place as usize].far }, &taken);
                taken.build(p);
                p
            });
        }
        Laid { roads, plans, at: dry, homes, firms, on: s.homes.iter().map(|h| h.plot).collect(), built: s.firms.iter().map(|f| f.peak).collect(), links: s.links.len() as u32 }
    }
    // Where everything stands some time later. What was there stays where it is; what is new takes the plot the simulation gave it, no larger than
    // that is, and where there are none left it goes to the edge of the place
    pub(super) fn later(&self, s: &Sim) -> Laid {
        let mut l = self.clone();
        let mut taken: Option<Taken> = None;
        l.settled(s, &mut taken);
        for (i, h) in s.homes.iter().enumerate() {
            if i < self.on.len() && self.on[i] == h.plot || h.plot == NONE && i < self.on.len() {
                continue;
            }
            let p = if h.plot == NONE { Plot { at: l.at[h.place as usize], ..Default::default() } } else if s.in_town(h.place) { s.spot_of(h.plot) } else { l.stand(s, &mut taken, h.place, h.plot, home_size(i as u32), None, h.from) };
            if i < l.homes.len() { (l.homes[i], l.on[i]) = (p, h.plot) } else { l.homes.push(p); l.on.push(h.plot) }
        }
        l.rooms_of(s);
        for f in &s.firms[self.firms.len()..] {
            l.built.push(f.peak);
            let p = if s.in_town(f.place) && f.plot != NONE { s.spot_of(f.plot) } else { l.stand(s, &mut taken, f.place, f.plot, firm_size(f.peak), (f.plot == NONE).then_some((f.kind as usize, f.key)), f.from) };
            l.firms.push(p);
        }
        l.plans.iter_mut().for_each(|p| p.dated());
        if s.in_town(s.city() as u32) {
            l.plans[s.city()] = s.town_plan();
        }
        l
    }
    // a business of the city can have moved
    pub(super) fn rooms_of(&mut self, s: &Sim) {
        for (f, p) in s.firms.iter().zip(&mut self.firms).filter(|f| f.0.place != NONE && s.in_town(f.0.place) && f.0.plot != NONE) {
            *p = s.spot_of(f.plot);
        }
    }
    // all that must not be built on
    fn taken(&self, s: &Sim) -> Taken {
        let mut t = Taken::default();
        s.plan_of(s.now() + YEAR).covers(&mut t);
        self.roads.iter().for_each(|r| t.pave(r.a, r.b, PATH));
        for p in &self.plans {
            p.streets.iter().for_each(|s| t.pave(s.0, s.1, STREET));
            p.plots.iter().for_each(|q| t.build(*q));
        }
        self.firms.iter().zip(&s.firms).filter(|f| f.1.plot == NONE).for_each(|f| t.build(*f.0));
        // and what went to the edge of its place before
        let edge = |place: u32, plot: u32| plot != NONE && !s.in_town(place) && self.plans.get(place as usize).is_some_and(|p| plot as usize >= p.plots.len());
        self.homes.iter().zip(&s.homes).filter(|h| edge(h.1.place, h.1.plot)).for_each(|h| t.build(*h.0));
        self.firms.iter().zip(&s.firms).filter(|f| edge(f.1.place, f.1.plot)).for_each(|f| t.build(*f.0));
        t
    }
    // a place for something new. `kind`: of a business outside, and its key
    #[allow(clippy::too_many_arguments)]
    fn stand(&mut self, s: &Sim, taken: &mut Option<Taken>, place: u32, plot: u32, half: (f32, f32), kind: Option<(usize, u32)>, day: i32) -> Plot {
        let place = place as usize;
        if let Some(p) = self.plans[place].plots.get(plot as usize).copied().filter(|_| kind.is_none()) {
            let (at, plan) = (self.at[place], &mut self.plans[place]);
            plan.opens(plot as usize, day);
            let d = to(at, p.at);
            plan.wide = plan.wide.max(d.0.hypot(d.1) + 20.0).min(plan.far);
            return Plot { half: (half.0.min(p.half.0), half.1.min(p.half.1)), ..p };
        }
        let t = taken.get_or_insert_with(|| self.taken(s));
        let (at, wide) = (self.at[place], if s.in_town(place as u32) { RIM } else { self.plans[place].far });
        let p = match kind {
            Some((kind, id)) => outside(s.land, at, kind, id, half, wide, t),
            None => (0..60_000u32).map(|k| { let (r, a) = (wide + (k as f32).sqrt() * 14.0, k as f32 * 2.399_963); Plot { at: add(at, (a.cos() * r, a.sin() * r)), way: a + 1.6, half } }).find(|p| t.room(p) && s.land.bears(p)).unwrap_or(Plot { at, way: 0.0, half }),
        };
        t.build(p);
        p
    }
    // A new path to where people live already ends at the first houses, and joins the nearest street that can be reached from there
    fn come_in(&self, land: &Land, t: &Taken, roads: Vec<Road>) -> Vec<Road> {
        let mut o = vec![];
        for r in roads {
            if r.kind & (roads::BRIDGE | roads::FERRY) != 0 || t.clear(r.a, r.b) {
                o.push(r);
                continue;
            }
            let k = (0..self.plans.len()).min_by(|a, b| far(self.at[*a], r.a).total_cmp(&far(self.at[*b], r.a))).unwrap();
            let (out, home) = if far(self.at[k], r.a) > far(self.at[k], r.b) { (r.a, r.b) } else { (r.b, r.a) };
            let n = (far(out, home) / 4.0).ceil().max(1.0) as usize;
            let end = (1..n).map(|i| mid(out, home, i as f32 / n as f32)).take_while(|p| t.clear(out, *p)).last().unwrap_or(out);
            let mut l: Vec<P> = self.plans[k].streets.iter().flat_map(|s| { let n = (far(s.0, s.1) / 4.0).ceil().max(1.0) as usize; (0..=n).map(move |i| mid(s.0, s.1, i as f32 / n as f32)) }).filter(|p| far(*p, end) < 250.0).collect();
            l.sort_by(|a, b| far(*a, end).total_cmp(&far(*b, end)));
            let on = l.into_iter().find(|p| t.clear(end, *p) && land.dry(end, *p));
            o.extend([Some((out, end)), on.map(|p| (end, p))].into_iter().flatten().filter(|w| far(w.0, w.1) > 0.5).map(|(a, b)| Road { a, b, ..r }));
        }
        o
    }
    // the villages that have been founded since, and the ways to them
    fn settled(&mut self, s: &Sim, taken: &mut Option<Taken>) {
        if s.places.len() == self.plans.len() {
            return;
        }
        let (land, last, old) = (s.land, s.now() + YEAR, self.plans.len());
        for p in &s.places[old..] {
            let q = land.dry_near(p.at, 14.0, 215.0).or_else(|| land.dry_near(p.at, 5.0, 215.0)).unwrap_or(p.at);
            self.at.push((q.0.round(), q.1.round()));
        }
        let mut places = s.places.clone();
        places.iter_mut().zip(&self.at).for_each(|(p, q)| p.at = *q);
        let door = |place: u32, to: P| if s.in_town(place) { s.door(place, to) } else { self.at[place as usize] };
        let (roads, ways) = roads::lay(land, &places, &s.links, self.links as usize, &self.roads, &door);
        let t = taken.get_or_insert_with(|| self.taken(s));
        let roads = self.come_in(land, t, roads);
        roads.iter().for_each(|r| t.pave(r.a, r.b, PATH));
        self.roads.extend(roads);
        self.links = s.links.len() as u32;
        for (k, p) in places.iter().enumerate().skip(old) {
            let n = p.plots as usize + spare(p.plots);
            let mut need: Vec<((f32, f32), i32)> = vec![((6.2, 4.4), last); n];
            let homes = s.homes.iter().enumerate().filter(|h| h.1.place == k as u32).map(|(i, h)| (h.plot, home_size(i as u32), h.from));
            for (plot, half, day) in homes.chain(s.firms.iter().filter(|f| f.place == k as u32).map(|f| (f.plot, firm_size(f.peak), f.from))).filter(|x| x.0 != NONE) {
                let x = &mut need[plot as usize];
                *x = ((x.0.0.max(half.0), x.0.1.max(half.1)), x.1.min(day));
            }
            need.extend((n..some_day(p)).map(free_plot));
            let mut d = plan(land, p.at, hash(land.seed ^ (k as u32).wrapping_mul(0x51ed)), &need, &ways[k], t);
            d.wide = d.reach(p.at, n);
            d.streets.iter().for_each(|s| t.pave(s.0, s.1, STREET));
            d.plots.iter().for_each(|q| t.build(*q));
            self.plans.push(d);
        }
    }
    // what stands today, for the checks
    // (the city sees to its own: `plan_wrong`)
    pub(super) fn today(&self, s: &Sim) -> Vec<Plot> {
        let h = s.homes.iter().zip(&self.homes).filter(|h| h.0.to == ALIVE && h.0.plot != NONE && !s.in_town(h.0.place)).map(|h| *h.1);
        h.chain(s.firms.iter().zip(&self.firms).filter(|f| f.0.to == ALIVE && !(f.0.plot != NONE && s.in_town(f.0.place))).map(|f| *f.1)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // level land with one straight brook, two metres wide, from west to east through the middle of the row `Z` of the map
    const Z: usize = 40;
    fn with_brook() -> Land {
        let n = 4096;
        let height = ((40.0 - crate::ground::LW_LOW) / crate::ground::LW_STEP) as u16;
        let mut nodes = vec![0u32; n * n];
        for z in Z - 4..=Z + 4 {
            nodes[z * n..(z + 1) * n].fill(1 << 31);
        }
        nodes[Z * n..(Z + 1) * n].fill(1 << 31 | 15 << 24 | 26 << 16 | 1 << 12 | 32 << 6 | 32);
        let none = || Field::new(1, 0.0);
        Land { high: Field::new(n, 40.0), wet: none(), crop: none(), site: none(), coast: vec![], river: vec![], warm: none(), rain: none(), tint: vec![], way: none(), steep: none(), dug: vec![], seed: 1, levels: vec![[height, 0]; n * n], nodes }
    }
    // every 10 cm
    fn wades(land: &Land, a: P, b: P) -> bool {
        let d = to(a, b);
        let n = (d.0.hypot(d.1) * 10.0).ceil().max(1.0) as usize;
        (0..=n).any(|i| land.spot_at(mid(a, b, i as f32 / n as f32)).wet())
    }
    #[test]
    fn no_street_in_a_brook() {
        let land = with_brook();
        let brook = Z as f32 * 64.0 + 32.0;
        let need = [((5.0, 4.0), 0); 60];
        let (mut crossed, mut streets) = (0, 0);
        for k in 0..60u32 {
            // the path out of the town leads over the brook, each time a little further along and further off
            let at = (900.0 + k as f32 * 37.0, brook - 60.0 - k as f32 * 0.9);
            let way = vec![(0.0, 0.0), (8.0, 400.0)];
            let p = plan(&land, at, hash(k), &need, &[way.clone()], &Taken::default());
            crossed += wades(&land, at, add(at, way[1])) as u32;
            streets += p.streets.len();
            for s in &p.streets {
                assert!(!wades(&land, s.0, s.1), "town {k}: the street from {:?} to {:?} runs through the brook", s.0, s.1);
            }
            assert_eq!(p.plots.len(), need.len());
        }
        assert!(crossed == 60 && streets > 600, "the test has to lead over water: {crossed} brooks, {streets} pieces of street");
    }
    // and what counts the faults sees such a street
    #[test]
    fn a_street_in_a_brook_is_a_fault() {
        let land = with_brook();
        let brook = Z as f32 * 64.0 + 32.0;
        let through = (0..26).filter(|k| { let y = brook - *k as f32; !faults(&land, &[], &[((900.0, y), (900.0, y + 26.0), 0)], &[]).is_empty() }).count();
        assert!(through > 20, "{through} of 26 seen");
        assert!(faults(&land, &[], &[((900.0, brook - 80.0), (900.0, brook - 54.0), 0)], &[]).is_empty());
    }
}
