// How the streets of a `City` lie: how far each crossing reaches into its streets, where people cross, where one waits, how wide the lanes are, where vehicles
// stand at the kerb, and what the lights show. The game draws it (src/streets.rs there), the traffic drives and walks on it (lanes.rs), and both ask here: so
// whoever waits, waits at the line that is painted.
//   All of it follows from the city alone. Places are those of the city that is given.
use crate::city::{Build, City, Class, Lot, Street, P};
use crate::grid::hash;

// before the first year people cross where they like, before the second nobody tells them when
pub const STRIPES: u16 = 1950;
pub const LIGHTS: u16 = 1928;
pub const PARKED: f32 = 2.15; // how wide the strip beside a kerb is where vehicles stand
pub const BAY: f32 = 5.9; // how long the place of one is
pub const ZEBRA_OFF: f32 = 0.7; // from the end of a crossing of streets to the first stripe

// ---- small sums with places
pub fn add(a: P, b: P) -> P { (a.0 + b.0, a.1 + b.1) }
pub fn sub(a: P, b: P) -> P { (a.0 - b.0, a.1 - b.1) }
pub fn by(a: P, k: f32) -> P { (a.0 * k, a.1 * k) }
pub fn dot(a: P, b: P) -> f32 { a.0 * b.0 + a.1 * b.1 }
pub fn over(a: P, b: P) -> f32 { a.0 * b.1 - a.1 * b.0 }
pub fn far(a: P, b: P) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }
pub fn unit(a: P) -> P { let l = a.0.hypot(a.1); if l > 1e-6 { by(a, 1.0 / l) } else { (1.0, 0.0) } }
pub fn angle(d: P) -> f32 { d.1.atan2(d.0) }
// to the right of somebody who goes that way
pub fn right(d: P) -> P { (-d.1, d.0) }
// by how much one turns from one way into another: to the right above 0
pub fn bend(a: P, b: P) -> f32 { over(a, b).atan2(dot(a, b)) }

// ---- a street between its crossings
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Laid {
    pub from: f32, // how far along its line the first crossing ends
    pub to: f32,   // and where the second one begins; nothing between them: it is all part of a crossing
    pub long: f32, // of the whole line
    pub zebra: [f32; 2], // how wide the crossing for walkers is at each end; 0: there is none
    pub lights: [bool; 2],
    pub shut: [bool; 2], // nothing goes on there: vehicles turn round
}
impl Laid {
    // the stripes at that end, from .. to
    pub fn stripes(&self, end: usize) -> Option<(f32, f32)> {
        (self.zebra[end] > 0.0).then(|| self.walk(end))
    }
    // where people cross at that end. Without stripes: right at the corner
    pub fn walk(&self, end: usize) -> (f32, f32) {
        let (off, w) = if self.zebra[end] > 0.0 { (ZEBRA_OFF, self.zebra[end]) } else { (0.0, 0.8) };
        if end == 0 { (self.from + off, self.from + off + w) } else { (self.to - off - w, self.to - off) }
    }
    // the line where one waits, its middle
    pub fn stop(&self, end: usize) -> f32 {
        let by = if self.zebra[end] > 0.0 { ZEBRA_OFF + self.zebra[end] + 1.2 } else { 1.0 };
        if end == 0 { self.from + by } else { self.to - by }
    }
    // the middle of each place at the kerb, the same on both sides: none where they would hide those who cross, or be in the way of whoever turns round
    pub fn bays(&self) -> impl Iterator<Item = f32> {
        let off = |e: usize| if self.shut[e] { 9.0 } else { 4.0 } + BAY * 0.5;
        let (from, a, b) = (self.from, self.stop(0) + off(0), self.stop(1) - off(1));
        (1..((self.to - from) / BAY).max(1.0) as usize).map(move |k| from + k as f32 * BAY).filter(move |v| *v >= a && *v <= b)
    }
}
pub fn long(s: &Street) -> f32 {
    s.line.windows(2).map(|w| far(w[0], w[1])).sum()
}
// where one is v metres along, which way it goes there, and by how much a corner of the line pulls its edges apart
pub fn along(s: &Street, v: f32) -> (P, P, f32) {
    let mut at = 0.0;
    let n = s.line.len();
    for k in 1..n {
        let (a, b) = (s.line[k - 1], s.line[k]);
        let l = far(a, b).max(1e-4);
        if v <= at + l || k == n - 1 {
            let d = by(sub(b, a), 1.0 / l);
            // on a corner of the line: between the two ways
            let other = if (v - at - l).abs() < 0.01 && k + 1 < n { sub(s.line[k + 1], b) } else if (v - at).abs() < 0.01 && k > 1 { sub(a, s.line[k - 2]) } else { d };
            let mid = unit(add(d, unit(other)));
            return (add(a, by(d, v - at)), mid, 1.0 / dot(mid, d).max(0.5));
        }
        at += l;
    }
    (s.line[0], (1.0, 0.0), 1.0)
}
// u metres to the right of its middle
pub fn place(s: &Street, u: f32, v: f32) -> P {
    let (p, d, k) = along(s, v);
    add(p, by(right(d), u * k))
}

// ---- lanes
// how wide the strip beside each kerb is where vehicles stand: where the city says so, and wherever the lanes would be wider than anybody needs
pub fn strip(s: &Street) -> f32 {
    let room = matches!(s.class, Class::Avenue | Class::Street) && s.pave > 0.5 && (s.half - PARKED) * 2.0 / (s.lanes[0] + s.lanes[1]).max(1) as f32 >= 3.0;
    if s.parks || room { PARKED } else { 0.0 }
}
pub fn lane(s: &Street) -> f32 {
    (s.half - strip(s)) * 2.0 / (s.lanes[0] + s.lanes[1]).max(1) as f32
}
// where the two directions part, from the middle of the street
pub fn parting(s: &Street) -> f32 {
    strip(s) - s.half + lane(s) * s.lanes[1] as f32
}

// ---- the ground of a building
// what covers it: streets.wgsl has the same numbers
pub const G_LAWN: u32 = 0;
pub const G_FLAGS: u32 = 1;
pub const G_TAR: u32 = 2;
pub const G_CONCRETE: u32 = 3;
pub const G_GARDEN: u32 = 4;
pub const G_SETTS: u32 = 5;
pub const G_EARTH: u32 = 6;
pub fn cover(l: &Lot, year: u16) -> u32 {
    use Build::*;
    match l.build {
        Villa => G_GARDEN,
        // (poor people keep hens and hang their washing on trodden earth)
        Terrace | Works | Storage | Market | School if year < 1840 => G_EARTH,
        Tower | Office | Hotel | Mall | Civic | Station | Leisure | Works | Storage | CarPark | Market | School | Mixed | Shop if year < 1915 => G_SETTS,
        Terrace => if l.year < 1900 { if year < 1900 && l.key & 3 == 0 { G_EARTH } else { G_SETTS } } else { G_GARDEN },
        // (a lawn needs room: where the house stands at the street there is none)
        Flats if l.yard.1 - l.half.1 < 3.0 => if year < 1915 { G_SETTS } else { G_FLAGS },
        Flats | Hospital | Worship => G_LAWN,
        Tower | Office | Hotel | Mall | Civic | Station | Leisure => G_FLAGS,
        Works | Storage | CarPark | Market | School => G_TAR,
        Mixed | Shop => G_CONCRETE,
    }
}
pub const YARD_BAY: f32 = 2.6; // how wide a place on a yard is
// the places painted on it, in front of the building: the middle of each, and which way it looks out to the street
pub fn yard_places(l: &Lot, year: u16) -> impl Iterator<Item = (P, P)> {
    let some = cover(l, year) == G_TAR && l.yard.1 - l.half.1 > 5.5;
    let n = if some { ((l.yard.0 - 1.4) / YARD_BAY) as i32 } else { -1 };
    let ((s, c), at, y) = (l.way.sin_cos(), l.at, l.yard.1 - 2.75);
    (-n..=n).map(move |i| { let x = i as f32 * YARD_BAY; ((at.0 + c * x - s * y, at.1 + s * x + c * y), (-s, c)) })
}

// ---- the lights: a minute goes round, first the streets along one line, then the others (streets.wgsl has the same)
pub const ROUND: f64 = 60.0;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light { Red, Amber, Green }
// how far that half of the round is. node: whose clock it is (`Lay::clock`); t: seconds
pub fn turned(node: u32, phase: u8, t: f64) -> f32 {
    (t + (hash(node) & 63) as f64 + ROUND * 0.5 * phase as f64).rem_euclid(ROUND) as f32
}
pub fn light(node: u32, phase: u8, t: f64) -> Light {
    let t = turned(node, phase, t);
    if t < 25.0 { Light::Green } else if t < 28.0 { Light::Amber } else { Light::Red }
}
// which half of the round is that of a street that leaves a crossing this way
pub fn phase(first: P, d: P) -> u8 {
    (dot(first, d).abs() < std::f32::consts::FRAC_1_SQRT_2) as u8
}

// ---- crossings
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub street: usize,
    pub end: usize, // 0: the street begins here
    pub d: P,       // away from the crossing
    pub half: f32,
    pub pave: f32,
    pub r: f32,     // of the kerb round its corners
    pub long: f32,
}
impl Arm {
    // where the street is, t metres from its end, and the way it goes there, away from the crossing
    pub fn at(&self, c: &City, t: f32) -> (P, P) {
        let (p, d, _) = along(&c.streets[self.street], if self.end == 0 { t } else { self.long - t });
        (p, if self.end == 0 { d } else { by(d, -1.0) })
    }
}
// how round the kerb goes from one street to the next, `turn` apart: a tight corner would leave nothing of the pavement
pub fn round(a: &Arm, b: &Arm, turn: f32) -> f32 {
    a.r.min(b.r).min(0.45 * a.pave.min(b.pave).max(1.0) / (1.0 - (turn * 0.5).sin().abs()).max(0.01))
}
// By how much one turns to the right from each street of a crossing to the next, 0 to a whole round. l: where each ends, and which way it goes from there
pub fn turns(l: &[(P, P)]) -> Vec<f32> {
    let next = |k: usize| l[(k + 1) % l.len()];
    let mut o: Vec<f32> = (0..l.len()).map(|k| (angle(next(k).1) - angle(l[k].1)).rem_euclid(std::f32::consts::TAU)).collect();
    // (all of them go one way: the round is between that farthest to the right and that farthest to the left, behind them)
    if o.iter().sum::<f32>() < 3.0 {
        let back = |k: usize| dot(sub(next(k).0, l[k].0), right(l[k].1));
        if let Some(k) = (0..l.len()).min_by(|a, b| back(*a).total_cmp(&back(*b))) {
            o[k] += std::f32::consts::TAU;
        }
    }
    o
}
// how much of a street a crossing takes at the most (what still does not part by then runs on side by side: the street that is drawn first has the way)
const MOST: f32 = 40.0;
const SHORT: f32 = 26.0; // and how long one can be at the most that is only a part of a crossing
// How far along each of its streets a crossing reaches, so that its corners have room. arms: in the order they lie round it; they need not begin in one place
// via: see `Lay::via`
fn needs(c: &City, arms: &[Arm], via: &[Option<[Arm; 2]>]) -> Vec<f32> {
    let n = arms.len();
    if n < 2 {
        return vec![0.0; n];
    }
    // the same for one of its corners, `turn` wide. Of both streets: where each is at the length it was looked at last, and that length
    let pair = |(a, (pa, da), ta): (&Arm, (P, P), f32), (b, (pb, db), tb): (&Arm, (P, P), f32), turn: f32| {
        let (s, cos) = turn.sin_cos();
        if s.abs() < 0.35 && cos < 0.0 {
            // straight on: only a change of width, and a bend
            let (x, y) = (a.half + a.pave, b.half + b.pave);
            let t = (x - y).abs() * 1.2 + 0.5 + x.max(y) * (s.abs() * 0.5).asin().tan();
            return (t, t);
        }
        let s = s.abs().max(0.17) * if turn > std::f32::consts::PI { -1.0 } else { 1.0 };
        let q = round(a, b, turn) / (turn * 0.5).tan().abs().max(0.2);
        // how much farther out the sides of both meet
        let more = |x: f32, y: f32| { let g = sub(sub(pb, by(right(db), y)), add(pa, by(right(da), x))); (over(g, db) / s, over(g, da) / s) };
        let (kerb, wall) = (more(a.half, b.half), more(a.half + a.pave, b.half + b.pave));
        (ta + (kerb.0 + q).max(wall.0) + 0.05, tb + (kerb.1 + q).max(wall.1) + 0.05)
    };
    let mut o = vec![0.5f32; n];
    // (streets bend: from where they end then it is looked at again)
    for _ in 0..4 {
        let was = o.clone();
        let at: Vec<(P, P)> = arms.iter().zip(&was).map(|(a, t)| a.at(c, *t)).collect();
        let turn = turns(&at);
        for i in 0..n {
            let j = (i + 1) % n;
            let (x, y) = match &via[i] {
                Some(m) => {
                    let e = m.each_ref().map(|m| m.at(c, 0.0));
                    let turn = |a: P, b: P| (angle(b) - angle(a)).rem_euclid(std::f32::consts::TAU);
                    (pair((&arms[i], at[i], was[i]), (&m[0], e[0], 0.0), turn(at[i].1, e[0].1)).0, pair((&m[1], e[1], 0.0), (&arms[j], at[j], was[j]), turn(e[1].1, at[j].1)).1)
                }
                None => pair((&arms[i], at[i], was[i]), (&arms[j], at[j], was[j]), turn[i]),
            };
            o[i] = o[i].max(x);
            o[j] = o[j].max(y);
        }
        // (two streets that hardly part would share their way for ever)
        for (t, a) in o.iter_mut().zip(arms) {
            *t = t.min(a.long).min(MOST);
        }
    }
    o
}
// Two streets of a crossing with a short one between them that is a part of it: do their kerbs go round its corners? Else they meet before they come to it
fn between(a: &Arm, m: &[Arm; 2], b: &Arm) -> bool {
    let turn = |a: &Arm, b: &Arm| (angle(b.d) - angle(a.d)).rem_euclid(std::f32::consts::TAU);
    // how far along it the corner with each of them lies
    let far = |x: f32, turn: f32| (x + m[0].half * turn.cos()) / turn.sin();
    let (s, t) = (turn(a, &m[0]), turn(&m[1], b));
    (0.3..2.8).contains(&s) && (0.3..2.8).contains(&t) && far(a.half, s) + far(b.half, t) < m[0].long - 1.0
}
// The crossings: the streets of each in the order they lie round it. `ends` says how much of each street they take. Where a short street has no room for what
// the crossings at its ends need, they are one, and it is a part of it; a longer one keeps a piece of its own in any case
fn meet(c: &City, all: &[Vec<Arm>]) -> (Vec<Vec<Arm>>, Vec<Vec<Option<[Arm; 2]>>>, Vec<[f32; 2]>, Vec<bool>) {
    let mut inner = vec![false; c.streets.len()];
    loop {
        let mut ends = vec![[0.0f32; 2]; c.streets.len()];
        let mut seen = vec![[false; 2]; c.streets.len()];
        let (mut o, mut round) = (vec![], vec![]);
        for (n, l) in all.iter().enumerate() {
            for i in 0..l.len() {
                let (mut n, mut i) = (n, i);
                let mut arms: Vec<Arm> = vec![];
                let mut via: Vec<Vec<[Arm; 2]>> = vec![];
                // round it, and round whatever hangs on it
                while !inner[all[n][i].street] && !seen[all[n][i].street][all[n][i].end] {
                    let a = all[n][i];
                    seen[a.street][a.end] = true;
                    arms.push(a);
                    i = (i + 1) % all[n].len();
                    via.push(vec![]);
                    for _ in 0..64 {
                        let b = all[n][i];
                        if !inner[b.street] {
                            break;
                        }
                        let s = &c.streets[b.street];
                        n = if b.end == 0 { s.to } else { s.from } as usize;
                        i = all[n].iter().position(|x| x.street == b.street && x.end != b.end).unwrap();
                        via.last_mut().unwrap().push([b, all[n][i]]);
                        i = (i + 1) % all[n].len();
                    }
                }
                if !arms.is_empty() {
                    let via: Vec<_> = (0..arms.len()).map(|k| match via[k][..] { [m] => between(&arms[k], &m, &arms[(k + 1) % arms.len()]).then_some(m), _ => None }).collect();
                    for (a, t) in arms.iter().zip(needs(c, &arms, &via)) {
                        ends[a.street][a.end] = t;
                    }
                    o.push(arms);
                    round.push(via);
                }
            }
        }
        // (a street that ends in nothing always has room)
        let long = |k: usize| long(&c.streets[k]);
        let tight = (0..c.streets.len()).filter(|k| { let s = &c.streets[*k]; !inner[*k] && long(*k) <= SHORT && ends[*k][0] + ends[*k][1] > long(*k) - 0.6 && all[s.from as usize].len() > 1 && all[s.to as usize].len() > 1 && s.from != s.to }).max_by(|a, b| {
            let too = |k: usize| ends[k][0] + ends[k][1] - long(k);
            too(*a).total_cmp(&too(*b))
        });
        // (one after the other: the next may have room then)
        match tight {
            Some(k) => inner[k] = true,
            None => {
                for (k, e) in ends.iter_mut().enumerate() {
                    let l = long(k);
                    if inner[k] {
                        *e = [l * 0.5; 2];
                    } else {
                        let own = if l > SHORT { l * 0.8 } else { (l - 0.3).max(0.0) };
                        let by = (own / (e[0] + e[1]).max(1e-3)).min(1.0);
                        e.iter_mut().for_each(|e| *e *= by);
                    }
                }
                return (o, round, ends, inner);
            }
        }
    }
}
// the streets at every node, in the order they lie round it. on foot: only the paths, else only what one drives on
fn arms(c: &City, on_foot: bool) -> Vec<Vec<Arm>> {
    let mut o = vec![vec![]; c.nodes.len()];
    for (k, s) in c.streets.iter().enumerate().filter(|s| (s.1.class == Class::Footway) == on_foot) {
        let long = long(s);
        for end in 0..2 {
            let l = &s.line;
            let d = if end == 0 { sub(l[1], l[0]) } else { sub(l[l.len() - 2], l[l.len() - 1]) };
            let r = match s.class { Class::Motorway => 12.0, Class::Avenue => 5.5, Class::Street => 4.5, Class::Lane => 3.0, Class::Footway => 0.8 };
            o[if end == 0 { s.from } else { s.to } as usize].push(Arm { street: k, end, d: unit(d), half: s.half, pave: if on_foot { 0.0 } else { s.pave }, r, long });
        }
    }
    for l in &mut o {
        l.sort_by(|a, b| angle(a.d).total_cmp(&angle(b.d)));
    }
    o
}

pub struct Lay {
    pub laid: Vec<Laid>,
    pub phase: Vec<[u8; 2]>,   // of each street at each of its ends
    pub clock: Vec<u32>,       // of every node: whose clock its lights go by. Nodes with the same one are one crossing
    pub all: Vec<Vec<Arm>>,    // the streets at every node
    pub paths: Vec<Vec<Arm>>,  // the same for paths
    pub meets: Vec<Vec<Arm>>,  // the streets that lead into each crossing, in the order they lie round it: those of one node, or of several that are one
    pub via: Vec<Vec<Option<[Arm; 2]>>>, // for each of those: the short street between it and the next one whose corners their kerbs go round, as it leaves the first and the second
}
pub fn lay(c: &City) -> Lay {
    let (all, paths) = (arms(c, false), arms(c, true));
    let (meets, via, ends, inner) = meet(c, &all);
    let mut laid: Vec<Laid> = c.streets.iter().zip(&ends).map(|(s, e)| { let l = long(s); Laid { from: e[0], to: l - e[1], long: l, ..Default::default() } }).collect();
    let mut clock: Vec<u32> = (0..c.nodes.len() as u32).collect();
    // (as often as anything changes: at most as many are one as there are)
    let one: Vec<&Street> = c.streets.iter().zip(&inner).filter(|s| *s.1).map(|s| s.0).collect();
    while one.iter().fold(false, |on, s| {
        let (a, b) = (clock[s.from as usize], clock[s.to as usize]);
        (clock[s.from as usize], clock[s.to as usize]) = (a.min(b), a.min(b));
        on | (a != b)
    }) {}
    let mut lit = vec![false; c.nodes.len()];
    c.nodes.iter().zip(&clock).filter(|n| n.0.lights && c.year >= LIGHTS).for_each(|n| lit[*n.1 as usize] = true);
    let mut phases = vec![[0u8; 2]; c.streets.len()];
    for l in &meets {
        for a in l {
            let (s, o) = (&c.streets[a.street], &mut laid[a.street]);
            let node = if a.end == 0 { s.from } else { s.to } as usize;
            phases[a.street][a.end] = phase(l[0].d, a.d);
            o.shut[a.end] = l.len() == 1;
            if l.len() < 3 || o.to - o.from < 0.1 {
                continue;
            }
            // people cross where streets meet, and where it is worth a light
            let lights = lit[clock[node] as usize];
            if c.year >= STRIPES && s.class != Class::Motorway && s.pave > 0.5 && a.long > 30.0 && (lights || s.class != Class::Avenue) {
                o.zebra[a.end] = if s.class == Class::Avenue { 4.0 } else { 3.0 };
            }
            o.lights[a.end] = lights;
        }
    }
    // two places to cross on a short street would lie in one another: the one with a light stays
    for o in &mut laid {
        if o.zebra[0] > 0.0 && o.zebra[1] > 0.0 && o.stop(0) + 2.0 > o.stop(1) {
            o.zebra[if o.lights[1] && !o.lights[0] { 0 } else { 1 }] = 0.0;
        }
        if o.stop(0) + 1.0 > o.stop(1) {
            o.zebra = [0.0; 2];
        }
    }
    // a path begins where the pavement ends
    for (n, l) in paths.iter().enumerate() {
        for (a, t) in l.iter().zip(needs(c, l, &vec![None; l.len()])) {
            let out = all[n].iter().map(|r| { let turn = bend(r.d, a.d); if turn.cos() > 0.8 { 0.0 } else { (r.half + r.pave) / turn.sin().abs().max(0.4) } }).fold(0.0, f32::max);
            let t = if all[n].is_empty() { t } else { out };
            let o = &mut laid[a.street];
            if a.end == 0 { o.from = t.min(o.long * 0.45) } else { o.to = o.long - t.min(o.long * 0.45) }
        }
    }
    Lay { laid, phase: phases, clock, all, paths, meets, via }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Node;
    fn cities() -> Vec<City> {
        // a short street between two crossings with lights, and what the years take from the sample
        let mut c = City { year: 2026, ..Default::default() };
        c.nodes = [(0.0, 0.0), (11.0, 0.0), (-90.0, 0.0), (100.0, 0.0), (0.0, 80.0), (11.0, -80.0)].map(|at| Node { at, lights: at.1 == 0.0 && (0.0..12.0).contains(&at.0) }).into();
        c.streets = [(0, 1), (2, 0), (1, 3), (0, 4), (1, 5)].map(|(a, b): (u32, u32)| Street { class: Class::Street, name: 0, from: a, to: b, lanes: [1, 1], parks: false, half: 4.0, pave: 3.0, line: vec![c.nodes[a as usize].at, c.nodes[b as usize].at] }).into();
        vec![c, City::sample(), City { year: 1940, ..City::sample() }, City { year: 1890, ..City::sample() }]
    }
    #[test]
    fn nobody_waits_on_a_crossing() {
        for c in cities() {
            let l = lay(&c);
            for (s, o) in c.streets.iter().zip(&l.laid) {
                assert!(o.from >= 0.0 && o.to <= o.long + 1e-3 && o.to - o.from >= -1e-3, "{o:?}");
                assert!(c.year >= STRIPES || o.zebra == [0.0; 2]);
                assert!(c.year >= LIGHTS || o.lights == [false; 2]);
                assert!(o.to - o.from < 3.1 || o.stop(0) <= o.stop(1), "{o:?}");
                for v in o.bays() {
                    assert!((0..2).all(|e| (v - o.stop(e)).abs() > 4.0 + BAY * 0.5 - 0.01));
                }
                let all = strip(s) * 2.0 + lane(s) * (s.lanes[0] + s.lanes[1]).max(1) as f32;
                assert!((all - s.half * 2.0).abs() < 0.01);
            }
        }
    }
    #[test]
    fn two_crossings_without_room_between_them_are_one() {
        let c = &cities()[0];
        let l = lay(c);
        assert!(l.laid[0].to - l.laid[0].from < 1e-3 && l.meets.len() == 5 && l.meets.iter().filter(|m| m.len() == 4).count() == 1);
        assert_eq!((l.clock[0], l.clock[1]), (0, 0));
        // both halves of it go by one clock: the way through has green while the others wait
        let p = |k: usize, e: usize| { assert!(l.laid[k].lights[e]); l.phase[k][e] };
        assert!(p(1, 1) == p(2, 0) && p(3, 0) == p(4, 0) && p(1, 1) != p(3, 0));
        for t in 0..120 {
            assert!(light(0, 0, t as f64) == Light::Red || light(0, 1, t as f64) == Light::Red);
        }
    }
}
