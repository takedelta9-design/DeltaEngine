// The streets of a `City` as those see them who are on their way: lanes with a middle line to drive on, turns from one lane into the next, places to
// stand at the kerb, pavements, corners and crossings for feet, the lights, and the way from door to door.
//   All of it follows from the city alone, so the same city gives the same net. Places are those of the city that is given.
//   A lane ends at the line where one waits, and a turn goes from there to where the next street begins. So whoever is on a lane is in nobody's way.
//   `Laid` and `light` are the same as in the game's src/streets.rs, which draws the streets (a test there compares them).
use crate::city::{Build, City, Class, Lot, Street, NONE, P};
use crate::grid::hash;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::ops::Range;

pub const BAY: f32 = 5.9; // how long a place at the kerb is
const PARKED: f32 = 2.15; // and how wide the strip of them
const EVERY: f32 = 2.0; // metres between two points of a lane or a pavement
const FINE: f32 = 0.5; // and of a turn
pub const NEAR: f32 = 2.75; // two ways nearer to one another than this cannot be used at the same time
const SWING: f32 = 0.8; // and in a bend so much more at the most, as what is long needs more room there

// ---- small sums with places
fn add(a: P, b: P) -> P { (a.0 + b.0, a.1 + b.1) }
fn sub(a: P, b: P) -> P { (a.0 - b.0, a.1 - b.1) }
fn by(a: P, k: f32) -> P { (a.0 * k, a.1 * k) }
fn dot(a: P, b: P) -> f32 { a.0 * b.0 + a.1 * b.1 }
fn over(a: P, b: P) -> f32 { a.0 * b.1 - a.1 * b.0 }
fn far(a: P, b: P) -> f32 { (a.0 - b.0).hypot(a.1 - b.1) }
fn unit(a: P) -> P { let l = a.0.hypot(a.1); if l > 1e-6 { by(a, 1.0 / l) } else { (1.0, 0.0) } }
fn right(d: P) -> P { (-d.1, d.0) }
fn mix(a: P, b: P, t: f32) -> P { (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }
// by how much one turns from one way into another: to the right above 0
pub fn bend(a: P, b: P) -> f32 { over(a, b).atan2(dot(a, b)) }

// ---- a street between its crossings, as src/streets.rs lays it
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Laid {
    pub from: f32,
    pub to: f32,
    pub long: f32,
    pub zebra: [f32; 2],
    pub lights: [bool; 2],
}
const ZEBRA_OFF: f32 = 0.7;
impl Laid {
    // where people cross at that end, from .. to. Without stripes: right at the corner
    pub fn walk(&self, end: usize) -> (f32, f32) {
        let (off, w) = if self.zebra[end] > 0.0 { (ZEBRA_OFF, self.zebra[end]) } else { (0.0, 0.8) };
        if end == 0 { (self.from + off, self.from + off + w) } else { (self.to - off - w, self.to - off) }
    }
    pub fn stop(&self, end: usize) -> f32 {
        let by = if self.zebra[end] > 0.0 { ZEBRA_OFF + self.zebra[end] + 1.2 } else { 1.0 };
        if end == 0 { self.from + by } else { self.to - by }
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
            let p = add(a, by(d, v - at));
            let other = if (v - at - l).abs() < 0.01 && k + 1 < n { sub(s.line[k + 1], b) } else if (v - at).abs() < 0.01 && k > 1 { sub(a, s.line[k - 2]) } else { d };
            let mid = unit(add(d, unit(other)));
            return (p, mid, 1.0 / dot(mid, d).max(0.5));
        }
        at += l;
    }
    (s.line[0], (1.0, 0.0), 1.0)
}
pub fn place(s: &Street, u: f32, v: f32) -> P {
    let (p, d, k) = along(s, v);
    add(p, by(right(d), u * k))
}
// how far along a street a place is, and how far to its right
pub fn beside(s: &Street, p: P) -> (f32, f32) {
    let (mut best, mut at) = ((f32::MAX, 0.0, 0.0), 0.0);
    for w in s.line.windows(2) {
        let l = far(w[0], w[1]).max(1e-4);
        let d = by(sub(w[1], w[0]), 1.0 / l);
        let t = dot(sub(p, w[0]), d).clamp(0.0, l);
        let gap = far(p, add(w[0], by(d, t)));
        if gap < best.0 {
            best = (gap, at + t, dot(right(d), sub(p, w[0])));
        }
        at += l;
    }
    (best.1, best.2)
}
#[derive(Clone, Copy)]
struct Arm { street: usize, end: usize, d: P, half: f32, pave: f32, r: f32, long: f32 }
fn round(a: &Arm, b: &Arm, turn: f32) -> f32 {
    a.r.min(b.r).min(0.45 * a.pave.min(b.pave).max(1.0) / (1.0 - (turn * 0.5).sin().abs()).max(0.01))
}
fn angle(d: P) -> f32 { d.1.atan2(d.0) }
fn ends(arms: &[Arm]) -> Vec<f32> {
    let n = arms.len();
    let mut o = vec![0.5f32; n];
    if n < 2 {
        return vec![0.0; n];
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&arms[i], &arms[j]);
        let turn = (angle(b.d) - angle(a.d)).rem_euclid(std::f32::consts::TAU);
        let (s, c) = turn.sin_cos();
        if s.abs() < 0.35 && c < 0.0 {
            let t = (a.half + a.pave - b.half - b.pave).abs() * 1.2 + 0.5;
            o[i] = o[i].max(t);
            o[j] = o[j].max(t);
            continue;
        }
        let s = if s.abs() < 0.17 { 0.17f32.copysign(s) } else { s };
        let q = round(a, b, turn) / (turn * 0.5).tan().abs().max(0.2);
        let to = |x: f32, y: f32| (y + x * c) / s;
        o[i] = o[i].max(to(a.half, b.half) + q).max(to(a.half + a.pave, b.half + b.pave));
        o[j] = o[j].max(to(b.half, a.half) + q).max(to(b.half + b.pave, a.half + a.pave));
    }
    for (t, a) in o.iter_mut().zip(arms) {
        *t = t.clamp(0.3, (a.long * 0.42).max(0.3));
    }
    o
}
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
fn lay(c: &City, all: &[Vec<Arm>], paths: &[Vec<Arm>]) -> (Vec<Laid>, Vec<[u8; 2]>) {
    let mut laid: Vec<Laid> = c.streets.iter().map(|s| { let l = long(s); Laid { from: 0.0, to: l, long: l, ..Default::default() } }).collect();
    let mut phase = vec![[0u8; 2]; c.streets.len()];
    for (n, l) in all.iter().enumerate() {
        for (a, t) in l.iter().zip(ends(l)) {
            let s = &c.streets[a.street];
            let o = &mut laid[a.street];
            if a.end == 0 { o.from = t } else { o.to = o.long - t }
            let lights = c.nodes[n].lights;
            if l.len() > 2 && s.class != Class::Motorway && s.pave > 0.5 && a.long > 30.0 && (lights || s.class != Class::Avenue) {
                o.zebra[a.end] = if s.class == Class::Avenue { 4.0 } else { 3.0 };
            }
            o.lights[a.end] = lights && l.len() > 2;
            phase[a.street][a.end] = (dot(l[0].d, a.d).abs() < std::f32::consts::FRAC_1_SQRT_2) as u8;
        }
    }
    for (n, l) in paths.iter().enumerate() {
        for (a, t) in l.iter().zip(ends(l)) {
            let out = all[n].iter().map(|r| { let turn = bend(r.d, a.d); if turn.cos() > 0.8 { 0.0 } else { (r.half + r.pave) / turn.sin().abs().max(0.4) } }).fold(0.0, f32::max);
            let t = if all[n].is_empty() { t } else { out };
            let o = &mut laid[a.street];
            if a.end == 0 { o.from = t.min(o.long * 0.45) } else { o.to = o.long - t.min(o.long * 0.45) }
        }
    }
    (laid, phase)
}

// ---- the lights: a minute goes round
pub const ROUND: f64 = 60.0;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Light { Red, Amber, Green }
fn turned(node: u32, phase: u8, t: f64) -> f32 {
    (t + (hash(node) & 63) as f64 + ROUND * 0.5 * phase as f64).rem_euclid(ROUND) as f32
}
pub fn light(node: u32, phase: u8, t: f64) -> Light {
    let t = turned(node, phase, t);
    if t < 25.0 { Light::Green } else if t < 28.0 { Light::Amber } else { Light::Red }
}
// how long until that street has green: 0 while it has
pub fn green_in(node: u32, phase: u8, t: f64) -> f32 {
    let t = turned(node, phase, t);
    if t < 25.0 { 0.0 } else { ROUND as f32 - t }
}
// and for how long it still has it
pub fn green_for(node: u32, phase: u8, t: f64) -> f32 {
    (25.0 - turned(node, phase, t)).max(0.0)
}

// ---- the net
#[derive(Clone, Debug)]
pub struct Lane {
    pub road: u32,   // street * 2, and 1 more for those against its line
    pub nth: u8,     // 0: beside the kerb
    pub u: f32,      // its middle, metres to the right of the middle of the street
    pub wide: f32,
    pub v: (f32, f32), // on the line of the street, where it begins and where it ends: against the line the second is less
    pub long: f32,
    pub most: f32,   // m/s
    pub inner: u32,  // the next one towards the middle, the same way; or NONE
    pub outer: u32,  // and towards the kerb
    pub other: u32,  // the one that comes towards it, if they lie side by side
    pub from: u32,   // the crossing it leaves
    pub to: u32,     // and the one it leads to
    pub cross: [u32; 2], // the ways over it for feet, at its beginning and at its end: `feet`
    pub turns: Range<u32>,
    pts: Range<u32>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Right, Straight, Left, Back }
#[derive(Clone, Debug)]
pub struct Turn {
    pub from: u32,
    pub to: u32,
    pub node: u32,
    pub way: Way,
    pub long: f32,
    pub most: f32,
    pub wait: f32, // so far one may go on green while others still come towards one; 0: nowhere
    pub crosses: Range<u32>,
    pts: Range<u32>,
}
// two turns that cannot be used at the same time: from where to where on each of them they are too near
#[derive(Clone, Copy, Debug)]
pub struct Cross { pub turn: u32, pub mine: (f32, f32), pub its: (f32, f32), pub gives: bool } // gives: the other one goes first
#[derive(Clone, Copy, Debug)]
pub struct Bay { pub lane: u32, pub s: f32, pub at: P, pub way: P }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Pavement, Corner, Crossing, Path }
#[derive(Clone, Debug)]
pub struct Foot {
    pub ends: [u32; 2], // places where several of them meet
    pub kind: Kind,
    pub of: u32,     // the street, for a corner the crossing
    pub side: i8,    // pavement: 1 to the right of the line of the street. Crossing: at which end of it, 0 or 1
    pub marked: bool, // a crossing with stripes: whoever drives lets people over
    pub half: f32,   // how far one may keep from its middle
    pub long: f32,
    pts: Range<u32>,
}
// who has the say at a crossing
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rule { Nobody, Policeman, Lights }
// a place on a lane or on a way for feet
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct On { pub it: u32, pub s: f32 }

#[derive(Default)]
pub struct Net {
    pub year: u16,
    pub laid: Vec<Laid>,
    pub lanes: Vec<Lane>,
    pub roads: Vec<Range<u32>>, // which lanes; empty: nobody drives there that way
    pub turns: Vec<Turn>,
    pub crosses: Vec<Cross>,
    pub bays: Vec<Bay>,         // by lane
    pub rules: Vec<Rule>,       // of every crossing
    pub feet: Vec<Foot>,
    pub leads_out: Vec<u32>,    // crossings where a road leaves the city
    phase: Vec<[u8; 2]>,
    halves: Vec<f32>,           // of every street, from its middle to the kerb
    over: Vec<[u32; 2]>,        // and the ways across it at its ends: `feet`
    line: Vec<P>,               // the points of lanes, turns and ways for feet, as far apart from one another within each
    hops: Vec<Vec<(u32, f32)>>, // from road to road, and what the turn costs in seconds
    paths: Vec<Vec<u32>>,       // the ways for feet that meet there
    spots: Vec<P>,
    gates: Vec<Option<On>>,     // of every building: where vehicles come to it
    doors: Vec<Option<On>>,     // and where feet do
    pub cut: Vec<bool>,         // roads that cannot be reached or not be left
}
fn points(l: &[P], gap: f32) -> (Vec<P>, f32) {
    let all: f32 = l.windows(2).map(|w| far(w[0], w[1])).sum();
    let n = (all / gap).ceil().max(1.0) as usize;
    let mut o = Vec::with_capacity(n + 1);
    let (mut k, mut at) = (0, 0.0);
    for i in 0..n {
        let s = all * i as f32 / n as f32;
        while k + 2 < l.len() && at + far(l[k], l[k + 1]) < s {
            at += far(l[k], l[k + 1]);
            k += 1;
        }
        let d = far(l[k], l[k + 1]).max(1e-6);
        o.push(mix(l[k], l[k + 1], ((s - at) / d).clamp(0.0, 1.0)));
    }
    o.push(*l.last().unwrap());
    (o, all)
}
// where a line of a street goes that lies `u` to its right, from v to v
fn offset(s: &Street, u: f32, a: f32, b: f32) -> Vec<P> {
    let (lo, hi) = (a.min(b), a.max(b));
    let mut v = vec![lo];
    let mut at = 0.0;
    for w in s.line.windows(2) {
        at += far(w[0], w[1]);
        if at > lo + 0.05 && at < hi - 0.05 {
            v.push(at);
        }
    }
    v.push(hi);
    let mut o: Vec<P> = v.into_iter().map(|v| place(s, u, v)).collect();
    if a > b {
        o.reverse();
    }
    o
}
// From a, going da, to b, going db: straight on to where a corner has to begin, round it, straight on
fn curve(a: P, da: P, b: P, db: P) -> (Vec<P>, f32) {
    let turn = bend(da, db);
    let c = over(da, db);
    if c.abs() > 0.05 && turn.abs() < 2.6 {
        let g = sub(b, a);
        let (s, t) = (over(g, db) / c, over(g, da) / c); // to the corner, and beyond it back
        if s > 0.0 && t < 0.0 {
            let half = (turn.abs() * 0.5).tan().max(1e-3);
            let q = s.min(-t).min(half * 26.0);
            let r = q / half;
            let x = add(a, by(da, s));
            let p0 = sub(x, by(da, q));
            let mid = add(p0, by(right(da), r * turn.signum()));
            let n = (turn.abs() * r / 0.6).ceil().max(3.0) as usize;
            let mut o = vec![a];
            for k in 0..=n {
                let (sn, cs) = (turn * k as f32 / n as f32).sin_cos();
                let e = sub(p0, mid);
                o.push(add(mid, (e.0 * cs - e.1 * sn, e.0 * sn + e.1 * cs)));
            }
            o.push(b);
            o.dedup_by(|x, y| far(*x, *y) < 0.02);
            return (o, r);
        }
    }
    // hardly a corner, or nearly back: a smooth way over
    let k = far(a, b) * if turn.abs() < 1.0 { 0.36 } else { 0.62 };
    let (c0, c1) = (add(a, by(da, k)), sub(b, by(db, k)));
    let o: Vec<P> = (0..=24).map(|i| {
        let w = i as f32 / 24.0;
        let u = 1.0 - w;
        add(add(by(a, u * u * u), by(c0, 3.0 * u * u * w)), add(by(c1, 3.0 * u * w * w), by(b, w * w * w)))
    }).collect();
    let r = o.windows(3).map(|w| { let (p, q) = (sub(w[1], w[0]), sub(w[2], w[1])); 0.5 * (p.0.hypot(p.1) + q.0.hypot(q.1)) / bend(p, q).abs().max(1e-3) }).fold(200.0, f32::min);
    (o, r)
}
// Round at the end of a street that leads no farther: out to one side first, then round with all the room there is. r: of the way round
fn back(a: P, d: P, wide: f32, r: f32) -> Vec<P> {
    let n = right(d); // the way back lies to the left
    let mid = sub(a, by(n, wide * 0.5));
    let out = (r - wide * 0.5).max(0.0);
    // from the lane over to the circle and off it again, each in a double bend
    let run = (4.0 * r * out - out * out).max(0.0).sqrt().max(0.1);
    let on = |x: f32, y: f32| add(mid, add(by(d, x), by(n, y)));
    let mut o = vec![];
    for k in 0..12 {
        let w = k as f32 / 12.0;
        o.push(on(w * run, wide * 0.5 + out * w * w * (3.0 - 2.0 * w)));
    }
    for k in 0..=24 {
        let (s, c) = (std::f32::consts::PI * k as f32 / 24.0).sin_cos();
        o.push(on(run + s * r, c * r));
    }
    for k in (0..12).rev() {
        let w = k as f32 / 12.0;
        o.push(on(w * run, -(wide * 0.5 + out * w * w * (3.0 - 2.0 * w))));
    }
    o
}
pub fn most(class: Class, year: u16) -> f32 {
    let v = match class { Class::Motorway => 28.0, Class::Avenue => 14.0, Class::Street => 11.0, Class::Lane | Class::Footway => 5.5 };
    // (before that nobody was used to anything faster than a horse)
    if year < 1920 { f32::min(v, 7.0) } else if year < 1935 { f32::min(v, 11.0) } else { v }
}
// what stands along its kerbs: painted places from the thirties on, before that whoever stops there
fn strip(s: &Street) -> f32 {
    let n = (s.lanes[0] + s.lanes[1]).max(1) as f32;
    let room = matches!(s.class, Class::Avenue | Class::Street) && s.pave > 0.5 && (s.half * 2.0 - PARKED * 2.0) / n >= 3.0;
    if s.parks || room { PARKED } else { 0.0 }
}

pub fn of(c: &City) -> Net {
    let (all, paths) = (arms(c, false), arms(c, true));
    let (laid, phase) = lay(c, &all, &paths);
    let mut n = Net { year: c.year, laid, phase, ..Default::default() };
    n.rules = all.iter().enumerate().map(|(k, l)| {
        let large = l.iter().filter(|a| c.streets[a.street].class == Class::Avenue && a.pave > 0.5).count();
        if l.len() > 2 && c.nodes[k].lights { Rule::Lights } else if l.len() > 2 && large > 1 && (1905..1940).contains(&c.year) { Rule::Policeman } else { Rule::Nobody }
    }).collect();
    n.feet(c, &all, &paths);
    n.lanes(c);
    n.turns(c, &all);
    n.meet();
    n.bays();
    n.reach(c);
    n.places(c);
    n
}
// how much a turn bends at each of its points, as a vector to the inside: in the middle of the last metres, where the length of a lorry is
fn bends(p: &[P], step: f32) -> Vec<P> {
    let d: Vec<P> = (0..p.len()).map(|k| { let (a, b) = (p[k.saturating_sub(1)], p[(k + 1).min(p.len() - 1)]); let l = far(a, b).max(1e-3); ((b.0 - a.0) / l, (b.1 - a.1) / l) }).collect();
    let n = ((4.0 / step) as usize).max(1);
    (0..p.len()).map(|k| { let j = k.saturating_sub(n); let l = n as f32 * step; ((d[k].0 - d[j].0) / l, (d[k].1 - d[j].1) / l) }).collect()
}
// the front of a long one swings to the outside, its middle to the inside
fn swing(bend: P, to: P) -> f32 {
    let l = to.0.hypot(to.1).max(0.1);
    let x = (bend.0 * to.0 + bend.1 * to.1) / l;
    (if x > 0.0 { 2.3 * x } else { -3.5 * x }).min(SWING)
}

impl Net {
    fn put(&mut self, l: &[P], gap: f32) -> (Range<u32>, f32) {
        let (p, long) = points(l, gap);
        let a = self.line.len() as u32;
        self.line.extend(p);
        (a..self.line.len() as u32, long)
    }
    fn on(&self, r: &Range<u32>, long: f32, s: f32) -> (P, P) {
        let l = &self.line[r.start as usize..r.end as usize];
        let n = (l.len() - 1) as f32;
        let x = (s / long.max(1e-3) * n).clamp(0.0, n);
        let k = (x as usize).min(l.len() - 2);
        let d = unit(sub(l[k + 1], l[k]));
        // (before the beginning and beyond the end: straight on)
        let over = if s < 0.0 { s } else if s > long { s - long } else { 0.0 };
        (add(mix(l[k], l[k + 1], x - k as f32), by(d, over)), d)
    }
    // where one is on a lane, a turn, a way for feet, and which way it goes there
    pub fn lane_at(&self, l: u32, s: f32) -> (P, P) { let l = &self.lanes[l as usize]; self.on(&l.pts, l.long, s) }
    pub fn turn_at(&self, t: u32, s: f32) -> (P, P) { let t = &self.turns[t as usize]; self.on(&t.pts, t.long, s) }
    pub fn foot_at(&self, f: u32, s: f32) -> (P, P) { let f = &self.feet[f as usize]; self.on(&f.pts, f.long, s) }
    pub fn lane_line(&self, l: u32) -> &[P] { let r = &self.lanes[l as usize].pts; &self.line[r.start as usize..r.end as usize] }
    pub fn turn_line(&self, t: u32) -> &[P] { let r = &self.turns[t as usize].pts; &self.line[r.start as usize..r.end as usize] }
    pub fn foot_line(&self, f: u32) -> &[P] { let r = &self.feet[f as usize].pts; &self.line[r.start as usize..r.end as usize] }
    pub fn road(&self, l: u32) -> u32 { self.lanes[l as usize].road }
    pub fn turns_of(&self, l: u32) -> Range<u32> { self.lanes[l as usize].turns.clone() }
    pub fn crosses_of(&self, t: u32) -> &[Cross] { let r = &self.turns[t as usize].crosses; &self.crosses[r.start as usize..r.end as usize] }
    pub fn bays_of(&self, l: u32) -> Range<usize> {
        let a = self.bays.partition_point(|b| b.lane < l);
        a..a + self.bays[a..].partition_point(|b| b.lane == l)
    }
    // the light for whoever comes along that lane
    pub fn shows(&self, l: u32, t: f64) -> Light {
        let l = &self.lanes[l as usize];
        if self.rules[l.to as usize] == Rule::Nobody { return Light::Green }
        light(l.to, self.phase_of(l.road), t)
    }
    pub fn phase_of(&self, road: u32) -> u8 { self.phase[road as usize / 2][1 - (road & 1) as usize] }
    // the light of the street that a crossing for feet leads over; None: there is none
    pub fn walk(&self, f: u32, c: &City, t: f64) -> Option<(Light, f32)> {
        let w = &self.feet[f as usize];
        let (s, end) = (&c.streets[w.of as usize], w.side as usize);
        let node = if end == 0 { s.from } else { s.to };
        if w.kind != Kind::Crossing || self.rules[node as usize] == Rule::Nobody { return None }
        // people have green while the cars of that street have red, and set out only as long as there is time to get over
        let p = 1 - self.phase[w.of as usize][end];
        Some((light(node, p, t), green_for(node, p, t)))
    }

    fn lanes(&mut self, c: &City) {
        self.roads = vec![0..0; c.streets.len() * 2];
        for (k, s) in c.streets.iter().enumerate().filter(|s| s.1.class != Class::Footway) {
            let l = self.laid[k];
            let (strip, all) = (strip(s), (s.lanes[0] + s.lanes[1]).max(1) as f32);
            let wide = (s.half * 2.0 - strip * 2.0) / all;
            for against in 0..2u32 {
                let (n, first) = (s.lanes[against as usize], self.lanes.len() as u32);
                for nth in 0..n {
                    let u = (s.half - strip - wide * (nth as f32 + 0.5)) * if against == 0 { 1.0 } else { -1.0 };
                    let (a, b) = if against == 0 { (l.from, l.stop(1).max(l.from + 0.8).min(l.to)) } else { (l.to, l.stop(0).min(l.to - 0.8).max(l.from)) };
                    let (pts, long) = self.put(&offset(s, u, a, b), EVERY);
                    let me = first + nth as u32;
                    let at = self.over[k];
                    let cross = if against == 0 { at } else { [at[1], at[0]] };
                    let (from, to) = if against == 0 { (s.from, s.to) } else { (s.to, s.from) };
                    self.lanes.push(Lane {
                        road: k as u32 * 2 + against, nth, u, wide, v: (a, b), long, most: most(s.class, c.year),
                        inner: if nth + 1 < n { me + 1 } else { NONE }, outer: if nth > 0 { me - 1 } else { NONE }, other: NONE, from, to, cross, turns: 0..0, pts,
                    });
                }
                self.roads[k * 2 + against as usize] = first..self.lanes.len() as u32;
            }
            let (a, b) = (self.roads[k * 2].clone(), self.roads[k * 2 + 1].clone());
            if !a.is_empty() && !b.is_empty() {
                self.lanes[a.end as usize - 1].other = b.end - 1;
                self.lanes[b.end as usize - 1].other = a.end - 1;
            }
        }
    }
    fn turns(&mut self, c: &City, all: &[Vec<Arm>]) {
        self.hops = vec![vec![]; self.roads.len()];
        let rank = |r: u32| 4 - c.streets[r as usize / 2].class as u8;
        for l in 0..self.lanes.len() {
            let me = self.lanes[l].clone();
            let first = self.turns.len() as u32;
            let node = me.to;
            let (a, da) = self.lane_at(l as u32, me.long);
            // the roads that leave there, and by how much one turns into each
            let out: Vec<(u32, f32)> = all[node as usize].iter().map(|m| m.street as u32 * 2 + m.end as u32).filter(|r| !self.roads[*r as usize].is_empty() && *r != me.road ^ 1)
                .map(|r| { let (_, d) = self.lane_at(self.roads[r as usize].start, 0.0); (r, bend(da, d)) }).collect();
            const SIDE: f32 = 0.7;
            // (on a short piece there is no room to get from one lane into the other: both lead everywhere)
            let two = self.roads[me.road as usize].len() > 1 && me.long > 45.0;
            let mine: Vec<(u32, f32)> = out.iter().copied().filter(|o| !two || if me.nth == 0 { o.1 > -SIDE } else { o.1 < SIDE }).collect();
            let mine = if mine.is_empty() { out.clone() } else { mine };
            for (r, turn) in mine {
                let to = self.roads[r as usize].clone();
                let way = if turn > SIDE { Way::Right } else if turn < -SIDE { Way::Left } else { Way::Straight };
                let into = match way { Way::Right => to.start, Way::Left => to.end - 1, _ => (to.start + me.nth as u32).min(to.end - 1) };
                let (b, db) = self.lane_at(into, 0.0);
                let (line, r) = curve(a, da, b, db);
                let (pts, long) = self.put(&line, FINE);
                let most = (3.0 * r).sqrt().clamp(2.0, me.most.max(self.lanes[into as usize].most));
                self.turns.push(Turn { from: l as u32, to: into, node, way, long, most, wait: 0.0, crosses: 0..0, pts });
            }
            // where it leads no farther one turns round, but not on a road that goes on out of the city
            let home = self.roads[(me.road ^ 1) as usize].clone();
            let s = &c.streets[me.road as usize / 2];
            if out.is_empty() && !home.is_empty() && !(all[node as usize].len() == 1 && (s.class == Class::Motorway || s.pave < 0.5)) {
                let into = home.end - 1;
                let (b, _) = self.lane_at(into, 0.0);
                let wide = far(a, b);
                let mut line = back(a, da, dot(sub(a, b), right(da)).abs().max(0.5), (s.half - 1.0).max(wide * 0.5));
                line.push(b);
                let (pts, long) = self.put(&line, FINE);
                self.turns.push(Turn { from: l as u32, to: into, node, way: Way::Back, long, most: 2.4, wait: 0.0, crosses: 0..0, pts });
            }
            self.lanes[l].turns = first..self.turns.len() as u32;
            for t in first..self.turns.len() as u32 {
                let t = &self.turns[t as usize];
                let to = self.lanes[t.to as usize].road;
                let waits = if self.rules[node as usize] != Rule::Nobody { 9.0 } else if rank(to) > rank(me.road) { 4.0 } else { 1.0 };
                let cost = t.long / t.most.min(me.most) + waits + if t.way == Way::Left { 3.0 } else { 0.0 };
                let h = &mut self.hops[me.road as usize];
                if h.iter().all(|h| h.0 != to) { h.push((to, cost)) }
            }
        }
        self.leads_out = all.iter().enumerate().filter(|(_, l)| l.len() == 1 && { let s = &c.streets[l[0].street]; s.class == Class::Motorway || s.pave < 0.5 }).map(|l| l.0 as u32).collect();
        // who lets whom go first
        let mut at: Vec<Vec<u32>> = vec![vec![]; c.nodes.len()];
        self.turns.iter().enumerate().for_each(|(k, t)| at[t.node as usize].push(k as u32));
        for (node, l) in at.iter().enumerate() {
            for a in l {
                let first = self.crosses.len() as u32;
                for b in l.iter().filter(|b| *b != a) {
                    // (worked out once for both of them)
                    let known = if b < a { self.crosses_of(*b).iter().find(|x| x.turn == *a).map(|x| (x.its, x.mine)) } else { self.near(*a, *b) };
                    let Some((mine, its)) = known else { continue };
                    let (ta, tb) = (&self.turns[*a as usize], &self.turns[*b as usize]);
                    let (ra, rb) = (self.lanes[ta.from as usize].road, self.lanes[tb.from as usize].road);
                    let gives = if ra == rb { false } else if self.rules[node] != Rule::Nobody {
                        // on green at the same time: whoever turns lets the others by, to the left last
                        let o = |w: Way| match w { Way::Straight => 0, Way::Right => 1, Way::Left => 2, Way::Back => 3 };
                        self.phase_of(ra) == self.phase_of(rb) && o(ta.way) > o(tb.way)
                    } else if rank(ra) != rank(rb) { rank(ra) < rank(rb) } else {
                        // from the right; and to the left only when nobody comes towards one
                        let (da, db) = (self.turn_at(*a, 0.0).1, self.turn_at(*b, 0.0).1);
                        let from = bend(da, db);
                        if from.abs() > 2.36 { ta.way == Way::Left && tb.way != Way::Left } else { from < 0.0 }
                    };
                    self.crosses.push(Cross { turn: *b, mine, its, gives });
                }
                self.turns[*a as usize].crosses = first..self.crosses.len() as u32;
            }
        }
    }
    // from where to where two turns lie too near to one another
    fn near(&self, a: u32, b: u32) -> Option<((f32, f32), (f32, f32))> {
        let (p, q) = (self.turn_line(a), self.turn_line(b));
        let (la, lb) = (self.turns[a as usize].long, self.turns[b as usize].long);
        // (two that leave the same line, or go on into the same lane, are one behind the other there)
        let (mut m, mut i) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        let (sa, sb) = (la / (p.len() - 1) as f32, lb / (q.len() - 1) as f32);
        let (ca, cb) = (bends(p, sa), bends(q, sb));
        const MOST: f32 = NEAR + 2.0 * SWING;
        let mut x = 0;
        while x < p.len() {
            let mut y = 0;
            while y < q.len() {
                let d = far(p[x], q[y]);
                if d < MOST {
                    let o = (q[y].0 - p[x].0, q[y].1 - p[x].1);
                    if d < NEAR + swing(ca[x], o) + swing(cb[y], (-o.0, -o.1)) {
                        m = (m.0.min(x as f32 * sa), m.1.max(x as f32 * sa));
                        i = (i.0.min(y as f32 * sb), i.1.max(y as f32 * sb));
                    }
                    y += 1;
                } else {
                    // no point nearer can come sooner
                    y += (((d - MOST) / sb) as usize).max(1);
                }
            }
            x += 1;
        }
        (m.0 <= m.1).then_some((m, i))
    }
    // How far one may go into a crossing to wait there for those who come towards one: as far as nobody from another side needs the place first
    fn meet(&mut self) {
        for t in 0..self.turns.len() {
            let me = &self.turns[t];
            if self.rules[me.node as usize] == Rule::Nobody || me.way == Way::Straight { continue }
            let to = self.crosses_of(t as u32).iter().filter(|c| c.gives).map(|c| c.mine.0).fold(f32::MAX, f32::min);
            self.turns[t].wait = if to < f32::MAX && to > 2.0 { to - 0.6 } else { 0.0 };
        }
    }
    fn bays(&mut self) {
        for k in 0..self.lanes.len() {
            let l = &self.lanes[k];
            let laid = self.laid[l.road as usize / 2];
            let side = if l.road & 1 == 0 { 1.0 } else { -1.0 };
            if l.nth > 0 || (l.u.abs() + l.wide * 0.5 + PARKED * 0.9) > self.half(l.road) { continue }
            // the same places as painted there (src/stands.rs)
            let n = ((laid.to - laid.from) / BAY) as usize;
            let mut o: Vec<Bay> = (1..n).map(|i| laid.from + i as f32 * BAY).filter(|v| *v >= laid.stop(0) + 4.0 + 2.9 && *v <= laid.stop(1) - 4.0 - 2.9).map(|v| {
                let s = if side > 0.0 { v - l.v.0 } else { l.v.0 - v };
                // (measured along the lane, which is longer or shorter than the middle of the street where that bends)
                let s = s * l.long / (l.v.1 - l.v.0).abs().max(0.1);
                let (p, d) = self.lane_at(k as u32, s);
                Bay { lane: k as u32, s, at: add(p, by(right(d), l.wide * 0.5 + PARKED * 0.5)), way: d }
            }).collect();
            o.sort_by(|a, b| a.s.total_cmp(&b.s));
            self.bays.extend(o);
        }
    }
    fn half(&self, road: u32) -> f32 {
        self.halves[road as usize / 2]
    }

    // ---- on foot
    fn feet(&mut self, c: &City, all: &[Vec<Arm>], paths: &[Vec<Arm>]) {
        self.halves = c.streets.iter().map(|s| s.half).collect();
        self.over = vec![[NONE; 2]; c.streets.len()];
        // four places to a street, one at each end of each pavement: end * 2 + (1 for the right side)
        let spot = |s: usize, e: usize, x: usize| (s * 4 + e * 2 + x) as u32;
        let off = |s: &Street| if s.pave > 0.5 { s.half + s.pave * 0.5 } else { s.half + 0.8 };
        let laid = self.laid.clone();
        let v = |s: usize, e: usize| { let w = laid[s].walk(e); (w.0 + w.1) * 0.5 };
        self.spots = (0..c.streets.len() * 4).map(|k| {
            let (s, e, x) = (k / 4, k / 2 % 2, k % 2);
            let t = &c.streets[s];
            if t.class == Class::Footway { place(t, 0.0, if e == 0 { laid[s].from } else { laid[s].to }) } else { place(t, off(t) * if x == 1 { 1.0 } else { -1.0 }, v(s, e)) }
        }).collect();
        for (k, s) in c.streets.iter().enumerate() {
            let l = laid[k];
            match s.class {
                Class::Motorway => {}
                Class::Footway => self.foot([spot(k, 0, 0), spot(k, 1, 0)], Kind::Path, k as u32, 0, false, (s.half - 0.5).max(0.3), &offset(s, 0.0, l.from, l.to)),
                _ => {
                    for x in 0..2 {
                        let u = off(s) * if x == 1 { 1.0 } else { -1.0 };
                        let half = if s.pave > 0.5 { (s.pave * 0.5 - 0.35).max(0.1) } else { 0.5 };
                        let (a, b) = (v(k, 0), v(k, 1).max(v(k, 0) + 0.2));
                        self.foot([spot(k, 0, x), spot(k, 1, x)], Kind::Pavement, k as u32, x as i8 * 2 - 1, false, half, &offset(s, u, a, b));
                    }
                    for e in 0..2 {
                        let (a, b) = (self.spots[spot(k, e, 0) as usize], self.spots[spot(k, e, 1) as usize]);
                        let w = l.zebra[e];
                        // (the stripes came with the cars)
                        let marked = w > 0.0 && c.year >= 1935;
                        self.over[k][e] = self.feet.len() as u32;
                        self.foot([spot(k, e, 0), spot(k, e, 1)], Kind::Crossing, k as u32, e as i8, marked, if w > 0.0 { w * 0.5 - 0.3 } else { 0.4 }, &[a, b]);
                    }
                }
            }
        }
        for (n, l) in all.iter().enumerate() {
            let l: Vec<&Arm> = l.iter().filter(|a| c.streets[a.street].class != Class::Motorway).collect();
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                if l.len() < 2 { break }
                // the corner between two streets: right of the one, left of the next
                let (p, q) = (spot(a.street, a.end, 1 - a.end), spot(b.street, b.end, b.end));
                let (pp, qq) = (self.spots[p as usize], self.spots[q as usize]);
                let c0 = over(a.d, b.d);
                let g = sub(qq, pp);
                let (s, t) = (over(g, b.d) / c0, over(g, a.d) / c0);
                let line = if c0.abs() > 0.2 && s < 0.5 && t > -0.5 && s > -40.0 && t < 40.0 { vec![pp, add(pp, by(a.d, s)), qq] } else { vec![pp, qq] };
                self.foot([p, q], Kind::Corner, n as u32, 0, false, 0.6, &line);
                // a path that comes out there
                for f in &paths[n] {
                    let turn = |d: P| (angle(d) - angle(a.d)).rem_euclid(std::f32::consts::TAU);
                    let full = turn(b.d);
                    if turn(f.d) < if full < 1e-3 { 7.0 } else { full } {
                        let from = spot(f.street, f.end, 0);
                        for to in [p, q] {
                            let l = [self.spots[from as usize], self.spots[to as usize]];
                            self.foot([from, to], Kind::Corner, n as u32, 0, false, 0.5, &l);
                        }
                    }
                }
            }
            if l.len() < 2 {
                // paths among themselves, and the end of a street
                let mut ends: Vec<u32> = paths[n].iter().map(|f| spot(f.street, f.end, 0)).collect();
                ends.extend(l.iter().flat_map(|a| [spot(a.street, a.end, 0), spot(a.street, a.end, 1)]));
                for (i, a) in ends.iter().enumerate() {
                    for b in ends[i + 1..].iter().filter(|b| *b / 4 != a / 4) {
                        let l = [self.spots[*a as usize], self.spots[*b as usize]];
                        self.foot([*a, *b], Kind::Corner, n as u32, 0, false, 0.5, &l);
                    }
                }
            }
        }
        self.paths = vec![vec![]; self.spots.len()];
        for (k, f) in self.feet.iter().enumerate() {
            for e in f.ends { self.paths[e as usize].push(k as u32) }
        }
    }
    fn foot(&mut self, ends: [u32; 2], kind: Kind, of: u32, side: i8, marked: bool, half: f32, line: &[P]) {
        let (pts, long) = self.put(line, EVERY);
        self.feet.push(Foot { ends, kind, of, side, marked, half, long, pts });
    }
    pub fn meets(&self, spot: u32) -> &[u32] { &self.paths[spot as usize] }
    pub fn spot(&self, k: u32) -> P { self.spots[k as usize] }

    // ---- what cannot be reached, and the places of buildings
    fn reach(&mut self, c: &City) {
        // from the largest part that hangs together: whatever leads there and whatever can be reached from there
        let n = self.roads.len();
        let mut into = vec![vec![]; n];
        self.hops.iter().enumerate().for_each(|(a, l)| l.iter().for_each(|h| into[h.0 as usize].push(a as u32)));
        let flood = |at: usize, back: bool| {
            let mut seen = vec![false; n];
            let mut open = vec![at];
            seen[at] = true;
            while let Some(k) = open.pop() {
                let l: Vec<u32> = if back { into[k].clone() } else { self.hops[k].iter().map(|h| h.0).collect() };
                for h in l { if !std::mem::replace(&mut seen[h as usize], true) { open.push(h as usize) } }
            }
            seen
        };
        let mut best = vec![false; n];
        let mut most = 0;
        for k in (0..n).filter(|k| !self.roads[*k].is_empty()).step_by(1 + n / 40) {
            if best[k] { continue }
            let (a, b) = (flood(k, false), flood(k, true));
            let both: Vec<bool> = a.iter().zip(&b).map(|(a, b)| *a && *b).collect();
            let m = both.iter().filter(|b| **b).count();
            if m > most { (best, most) = (both, m) }
        }
        // a road that leads out of the city or comes in from there need not go round
        let out: Vec<bool> = (0..n).map(|r| { let s = &c.streets[r / 2]; [s.from, s.to].iter().any(|n| self.leads_out.contains(n)) }).collect();
        self.cut = (0..n).map(|k| !self.roads[k].is_empty() && !best[k] && !out[k]).collect();
    }
    fn places(&mut self, c: &City) {
        let of = |f: &Foot| (f.of, f.side);
        let mut pave = std::collections::HashMap::new();
        self.feet.iter().enumerate().filter(|f| f.1.kind == Kind::Pavement).for_each(|(k, f)| { pave.insert(of(f), k as u32); });
        let one = |n: &Net, l: &Lot| {
            let s = &c.streets[l.street as usize];
            let (v, u) = beside(s, l.front());
            let foot = pave.get(&(l.street, if u >= 0.0 { 1 } else { -1 })).map(|f| { let w = &n.feet[*f as usize]; On { it: *f, s: n.beside(&w.pts, w.long, l.front()) } });
            // the lane beside its own kerb; in a one-way street the only one
            let r = l.street * 2 + (u < 0.0) as u32;
            let ok = |r: u32| !n.roads[r as usize].is_empty() && !n.cut[r as usize];
            let gate = [r, r ^ 1].into_iter().find(|r| ok(*r)).map(|r| { let k = n.roads[r as usize].start; let q = &n.lanes[k as usize]; On { it: k, s: ((v - q.v.0) / (q.v.1 - q.v.0) * q.long).clamp(0.0, q.long) } });
            (gate, foot)
        };
        let l: Vec<_> = c.lots.iter().map(|l| one(self, l)).collect();
        // on a street nobody can drive to: the nearest lane that will do
        let lanes: Vec<u32> = (0..self.lanes.len() as u32).filter(|l| { let q = &self.lanes[*l as usize]; q.nth == 0 && q.long > 12.0 && !self.cut[q.road as usize] && c.streets[q.road as usize / 2].class != Class::Motorway }).collect();
        self.gates = l.iter().enumerate().map(|(k, g)| g.0.or_else(|| {
            let p = c.lots[k].front();
            let near = |l: &u32| self.lane_line(*l).iter().step_by(4).map(|q| far(*q, p)).fold(f32::MAX, f32::min);
            lanes.iter().min_by(|a, b| near(a).total_cmp(&near(b))).map(|l| On { it: *l, s: { let q = &self.lanes[*l as usize]; self.beside(&q.pts, q.long, p) } })
        })).collect();
        self.doors = l.into_iter().map(|g| g.1).collect();
    }
    fn beside(&self, r: &Range<u32>, long: f32, p: P) -> f32 {
        let l = &self.line[r.start as usize..r.end as usize];
        let gap = long / (l.len() - 1) as f32;
        let mut best = (f32::MAX, 0.0);
        for (k, w) in l.windows(2).enumerate() {
            let e = sub(w[1], w[0]);
            let t = (dot(sub(p, w[0]), e) / dot(e, e).max(1e-9)).clamp(0.0, 1.0);
            let d = far(p, mix(w[0], w[1], t));
            if d < best.0 { best = (d, (k as f32 + t) * gap) }
        }
        best.1
    }
    // the place of a lane or a way for feet that is nearest to one of the city
    pub fn lane_by(&self, l: u32, p: P) -> f32 { let q = &self.lanes[l as usize]; self.beside(&q.pts, q.long, p) }
    pub fn turn_by(&self, t: u32, p: P) -> f32 { let q = &self.turns[t as usize]; self.beside(&q.pts, q.long, p) }
    pub fn foot_by(&self, f: u32, p: P) -> f32 { let q = &self.feet[f as usize]; self.beside(&q.pts, q.long, p) }
    // where vehicles come to a building, and where feet do
    pub fn gate(&self, lot: u32) -> Option<On> { self.gates.get(lot as usize).copied().flatten() }
    pub fn door(&self, lot: u32) -> Option<On> { self.doors.get(lot as usize).copied().flatten() }

    // ---- ways
    // From one place on a road to another: the roads one after the other, the first and the last among them, and how many seconds it takes for somebody
    // who does not go faster than `most`. busy: how much longer a road takes than it should
    pub fn way(&self, from: On, to: On, most: f32, busy: &dyn Fn(u32) -> f32) -> Option<(Vec<u32>, f32)> {
        let (a, b) = (self.road(from.it), self.road(to.it));
        let long = |r: u32| self.lanes[self.roads[r as usize].start as usize].long;
        let pace = |r: u32| self.lanes[self.roads[r as usize].start as usize].most.min(most);
        if a == b && to.s >= from.s {
            return Some((vec![a], (to.s - from.s) / pace(a)));
        }
        let goal = self.lane_at(to.it, to.s).0;
        let top = self.lanes.iter().fold(0.0f32, |m, l| m.max(l.most)).min(most);
        // (measured from where a road ends, which is where one is once it has been driven)
        let least = |r: u32| { let l = &self.lanes[self.roads[r as usize].start as usize]; far(self.line[l.pts.end as usize - 1], goal) / top };
        let n = self.roads.len();
        let mut best = vec![f32::MAX; n];
        let mut came = vec![NONE; n];
        let mut open = BinaryHeap::new();
        let key = |v: f32| Reverse(v.max(0.0).to_bits());
        // the cost of a road is what it takes to be at its end
        let first = (long(a) - from.s).max(0.0) / pace(a);
        if a != b { best[a as usize] = first }
        open.push((key(first + least(a)), a, first.to_bits()));
        let mut done = f32::MAX;
        while let Some((Reverse(k), r, g)) = open.pop() {
            let g = f32::from_bits(g);
            if f32::from_bits(k) >= done { break }
            if g > best[r as usize] { continue }
            for (h, turn) in &self.hops[r as usize] {
                let at = g + turn + busy(*h);
                if *h == b {
                    let end = at + to.s / pace(b);
                    if end < done { done = end; came[b as usize] = r }
                    if a != b { continue }
                }
                if self.cut[*h as usize] && !self.cut[a as usize] { continue }
                let t = at + long(*h) / pace(*h);
                if t < best[*h as usize] && *h != b {
                    best[*h as usize] = t;
                    came[*h as usize] = r;
                    open.push((key(t + least(*h)), *h, t.to_bits()));
                }
            }
        }
        if done == f32::MAX { return None }
        let mut l = vec![b];
        let mut k = came[b as usize];
        while k != NONE && l.len() < n {
            l.push(k);
            if k == a { break }
            k = came[k as usize];
        }
        l.reverse();
        Some((l, done))
    }
    // The same on foot: which ways one after the other, each with whether it is gone from its first end to its second
    pub fn walk_way(&self, from: On, to: On) -> Option<(Vec<(u32, bool)>, f32)> {
        if from.it == to.it {
            return Some((vec![(from.it, to.s >= from.s)], (to.s - from.s).abs()));
        }
        let (a, b) = (&self.feet[from.it as usize], &self.feet[to.it as usize]);
        let goal = self.foot_at(to.it, to.s).0;
        let n = self.spots.len();
        let mut best = vec![f32::MAX; n];
        let mut came = vec![(NONE, NONE); n];
        let mut open = BinaryHeap::new();
        let key = |v: f32| Reverse(v.max(0.0).to_bits());
        for (e, g) in [(a.ends[0], from.s), (a.ends[1], a.long - from.s)] {
            if g < best[e as usize] {
                best[e as usize] = g;
                came[e as usize] = (from.it, NONE);
                open.push((key(g + far(self.spots[e as usize], goal)), e, g.to_bits()));
            }
        }
        let (mut done, mut last) = (f32::MAX, NONE);
        while let Some((Reverse(k), r, g)) = open.pop() {
            let g = f32::from_bits(g);
            if f32::from_bits(k) >= done { break }
            if g > best[r as usize] { continue }
            for (e, l) in [(b.ends[0], to.s), (b.ends[1], b.long - to.s)] {
                if e == r && g + l < done { done = g + l; last = r }
            }
            for f in &self.paths[r as usize] {
                let w = &self.feet[*f as usize];
                // nobody crosses for nothing: it counts as if it were longer
                let t = g + w.long + if w.kind == Kind::Crossing { if w.marked { 8.0 } else { 14.0 } } else { 0.0 };
                let to = if w.ends[0] == r { w.ends[1] } else { w.ends[0] };
                if t < best[to as usize] {
                    best[to as usize] = t;
                    came[to as usize] = (*f, r);
                    open.push((key(t + far(self.spots[to as usize], goal)), to, t.to_bits()));
                }
            }
        }
        if done == f32::MAX { return None }
        let mut l = vec![(to.it, b.ends[0] == last)];
        let mut k = last;
        while k != NONE && l.len() < n {
            let (f, r) = came[k as usize];
            l.push((f, self.feet[f as usize].ends[1] == k));
            k = r;
        }
        l.reverse();
        Some((l, done))
    }
    // what does not work, in words for whoever makes the city
    pub fn faults(&self, c: &City) -> Vec<String> {
        let mut o = vec![];
        for (r, _) in self.cut.iter().enumerate().filter(|c| *c.1) {
            let s = &c.streets[r / 2];
            o.push(format!("nobody can drive to street {} ({:?}, {:.0} m) {} its line and away again", r / 2, s.class, long(s), if r & 1 == 0 { "along" } else { "against" }));
        }
        o.extend(self.lanes.iter().enumerate().filter(|l| l.1.wide < 2.4).map(|(k, l)| format!("lane {k} of street {} is {:.2} m wide", l.road / 2, l.wide)));
        o.extend(self.doors.iter().enumerate().filter(|d| d.1.is_none()).map(|(k, _)| format!("nobody can walk to building {k}")));
        o
    }
    // How many vehicles can be on the way at once before it stops flowing, about
    pub fn bears(&self) -> usize {
        (self.lanes.iter().map(|l| l.long).sum::<f32>() / 235.0) as usize
    }
}
// Which buildings vehicles drive into, through a gate: whoever works there keeps them in the yard
pub fn has_yard(b: Build) -> bool {
    matches!(b, Build::Works | Build::Storage | Build::CarPark | Build::Station | Build::Hospital | Build::Market | Build::Mall)
}

#[cfg(test)]
mod tests {
    use super::*;
    // the sample, and every real plan in the folder CITIES names
    pub fn cities() -> Vec<(String, City)> {
        let mut o = vec![("the sample".to_string(), City::sample())];
        match std::env::var("CITIES") {
            Ok(dir) => for e in std::fs::read_dir(dir).unwrap().flatten() {
                if let Ok(c) = City::read(&e.path()) { o.push((e.file_name().to_string_lossy().into(), c)) }
            },
            Err(_) => println!("SKIPPED the real plans: CITIES names no folder"),
        }
        o.sort_by(|a, b| a.0.cmp(&b.0));
        o
    }
    #[test]
    fn lanes_and_turns_hang_together() {
        for (name, c) in cities() {
            let n = of(&c);
            for (k, l) in n.lanes.iter().enumerate() {
                let p = n.lane_line(k as u32);
                assert!(l.long > 0.5 && p.windows(2).all(|w| far(w[0], w[1]) < EVERY * 1.3), "{name}: lane {k} has a gap");
                // inside its street, and to the right of whoever comes towards it
                assert!(l.u.abs() + l.wide * 0.5 <= n.half(l.road) + 0.01, "{name}: lane {k} leaves its street");
                if l.other != NONE { assert_eq!(n.lanes[l.other as usize].other, k as u32) }
                // where the road goes on so does the lane
                let ends = n.leads_out.contains(&l.to);
                assert!(ends || !l.turns.is_empty() || n.cut[l.road as usize], "{name}: lane {k} of street {} ends nowhere", l.road / 2);
            }
            for (k, t) in n.turns.iter().enumerate() {
                let p = n.turn_line(k as u32);
                let (a, b) = (n.lane_at(t.from, n.lanes[t.from as usize].long).0, n.lane_at(t.to, 0.0).0);
                assert!(far(p[0], a) < 0.02 && far(p[p.len() - 1], b) < 0.02, "{name}: turn {k} does not begin or end on its lanes");
                assert!(p.windows(2).all(|w| far(w[0], w[1]) < FINE * 1.5), "{name}: turn {k} has a gap");
                assert!(t.long < 90.0, "{name}: turn {k} is {:.0} m long", t.long);
                for x in n.crosses_of(k as u32) {
                    let back = n.crosses_of(x.turn).iter().find(|y| y.turn == k as u32).expect("both know of it");
                    assert!(!(x.gives && back.gives), "{name}: turns {k} and {} wait for one another", x.turn);
                }
            }
            println!("{name}: {} lanes, {} turns, {} places at the kerb, {} roads nobody can drive to", n.lanes.len(), n.turns.len(), n.bays.len(), n.cut.iter().filter(|c| **c).count());
        }
    }
    #[test]
    fn whatever_meets_on_a_crossing_is_known() {
        for (name, c) in cities() {
            let n = of(&c);
            for k in (0..n.turns.len()).step_by(7) {
                let t = &n.turns[k];
                for o in (0..n.turns.len()).filter(|o| *o != k && n.turns[*o].node == t.node) {
                    let least = n.turn_line(k as u32).iter().flat_map(|a| n.turn_line(o as u32).iter().map(move |b| far(*a, *b))).fold(f32::MAX, f32::min);
                    let known = n.crosses_of(k as u32).iter().any(|x| x.turn == o as u32);
                    assert!(known || least > NEAR - 0.01, "{name}: turns {k} and {o} come as near as {least:.2} m, and nobody knows");
                }
            }
        }
    }
    #[test]
    fn the_quickest_way_is_found() {
        for (name, c) in cities() {
            let n = of(&c);
            let mut d = crate::grid::Rng(11);
            let mut one = || (d.next() * c.lots.len() as f32) as u32;
            for _ in 0..if name == "the sample" { 400 } else { 40 } {
                let (Some(a), Some(b)) = (n.gate(one()), n.gate(one())) else { continue };
                let (ra, rb) = (n.road(a.it), n.road(b.it));
                if ra == rb { continue }
                // the same by hand: always the nearest road that is left
                let long = |r: u32| { let l = &n.lanes[n.roads[r as usize].start as usize]; (l.long, l.most.min(12.0)) };
                let mut at = vec![f32::MAX; n.roads.len()];
                let mut done = vec![false; n.roads.len()];
                at[ra as usize] = (long(ra).0 - a.s) / long(ra).1;
                let mut plain = f32::MAX;
                while let Some(k) = (0..at.len()).filter(|k| !done[*k] && at[*k] < f32::MAX).min_by(|a, b| at[*a].total_cmp(&at[*b])) {
                    done[k] = true;
                    for (h, t) in &n.hops[k] {
                        if *h == rb { plain = plain.min(at[k] + t + b.s / long(rb).1); continue }
                        if n.cut[*h as usize] && !n.cut[ra as usize] { continue }
                        at[*h as usize] = at[*h as usize].min(at[k] + t + long(*h).0 / long(*h).1);
                    }
                }
                match n.way(a, b, 12.0, &|_| 0.0) {
                    Some((l, t)) => {
                        assert!((t - plain).abs() < 0.05 + plain * 1e-3, "{name}: {t} s, and by hand {plain}");
                        assert!(l[0] == ra && *l.last().unwrap() == rb && l.windows(2).all(|w| n.hops[w[0] as usize].iter().any(|h| h.0 == w[1])), "{name}: a way with a hole");
                    }
                    None => assert_eq!(plain, f32::MAX, "{name}: there is a way"),
                }
            }
        }
    }
    #[test]
    fn feet_get_everywhere() {
        for (name, c) in cities() {
            let n = of(&c);
            let mut d = crate::grid::Rng(5);
            let mut one = || (d.next() * c.lots.len() as f32) as u32;
            let (mut none, mut all) = (0, 0);
            for _ in 0..300 {
                let (Some(a), Some(b)) = (n.door(one()), n.door(one())) else { continue };
                all += 1;
                let Some((l, _)) = n.walk_way(a, b) else { none += 1; continue };
                assert!(l[0].0 == a.it && l.last().unwrap().0 == b.it);
                // each begins where the one before it ends
                for w in l.windows(2) {
                    let (p, q) = (&n.feet[w[0].0 as usize], &n.feet[w[1].0 as usize]);
                    assert_eq!(p.ends[w[0].1 as usize], q.ends[1 - w[1].1 as usize], "{name}");
                }
            }
            assert!(none * 12 <= all, "{name}: {none} of {all} ways on foot are not there");
        }
    }
    #[test]
    fn green_is_never_for_both() {
        for k in 0..40 {
            for t in 0..1200 {
                let t = t as f64 * 0.1;
                assert!(light(k, 0, t) == Light::Red || light(k, 1, t) == Light::Red);
                assert_eq!(green_in(k, 0, t) == 0.0, light(k, 0, t) == Light::Green);
                assert!(light(k, 0, t + green_in(k, 0, t) as f64 + 0.01) == Light::Green || green_for(k, 0, t) < 0.02);
            }
        }
    }
}
