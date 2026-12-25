// The streets of a `City` as those see them who are on their way: lanes with a middle line to drive on, turns from one lane into the next, places to
// stand at the kerb, pavements, corners and crossings for feet, the lights, and the way from door to door.
//   All of it follows from the city alone, so the same city gives the same net. Places are those of the city that is given.
//   A lane ends at the line where one waits, and a turn goes from there to where the next street begins (over the stripes there, if there are any).
//   Whoever is on a lane is in nobody's way, but for short streets between wide ones: `faults` names those.
//   How the streets lie between their crossings, and what the lights show, is said in laid.rs, for whoever draws them too.
use crate::city::{Build, City, Class, Lot, Street, NONE, P};
use crate::laid::{add, by, dot, far, lane, lay, over, right, sub, turned, unit, yard_places, Arm, Lay};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::ops::Range;
pub use crate::laid::{along, bend, light, long, place, strip, Laid, Light, BAY, LIGHTS, PARKED, ROUND};

// the clock, for everybody: seconds of one hour of the game, and how fast people walk, in metres a second. Seen or not, a way takes what it takes
pub const HOUR: f32 = 150.0;
pub const FOOT: f32 = 1.3;
const EVERY: f32 = 2.0; // metres between two points of a lane or a pavement
const FINE: f32 = 0.5; // and of a turn
pub const NEAR: f32 = 2.75; // two ways nearer to one another than this cannot be used at the same time
const SWING: f32 = 0.8; // and in a bend so much more at the most, as what is long needs more room there

fn mix(a: P, b: P, t: f32) -> P { (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) }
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
// ---- the lights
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
// way: out to the street
#[derive(Clone, Copy, Debug)]
pub struct Yard { pub lot: u32, pub at: P, pub way: P }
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

#[derive(Clone, Copy)]
struct Hop { to: u32, long: f32, most: f32, waits: f32 }
impl Hop { fn takes(&self, most: f32) -> f32 { self.long / self.most.min(most) + self.waits } }

// which of many lines is the nearest: their points in squares of 64 m
struct Near(HashMap<(i32, i32), Vec<(P, u32)>>);
impl Near {
    const WIDE: f32 = 64.0;
    fn square(p: P) -> (i32, i32) { ((p.0 / Near::WIDE).floor() as i32, (p.1 / Near::WIDE).floor() as i32) }
    fn of<'a>(l: impl Iterator<Item = (u32, &'a [P])>) -> Near {
        let mut o: HashMap<(i32, i32), Vec<(P, u32)>> = HashMap::new();
        for (k, l) in l { l.iter().step_by(3).for_each(|p| o.entry(Near::square(*p)).or_default().push((*p, k))) }
        Near(o)
    }
    fn least(&self, p: P) -> Option<u32> {
        let (m, mut best) = (Near::square(p), (f32::MAX, NONE));
        for r in 0..40i32 {
            if best.0 < (r - 1) as f32 * Near::WIDE { break }
            for (x, y) in (-r..=r).flat_map(|x| (-r..=r).map(move |y| (x, y))).filter(|(x, y)| x.abs() == r || y.abs() == r) {
                for (q, l) in self.0.get(&(m.0 + x, m.1 + y)).into_iter().flatten() { let d = far(*q, p); if (d, *l) < best { best = (d, *l) } }
            }
        }
        (best.1 != NONE).then_some(best.1)
    }
}

#[derive(Default)]
pub struct Net {
    pub year: u16,
    pub laid: Vec<Laid>,
    pub lanes: Vec<Lane>,
    pub roads: Vec<Range<u32>>, // which lanes; empty: nobody drives there that way
    pub turns: Vec<Turn>,
    pub crosses: Vec<Cross>,
    pub bays: Vec<Bay>,         // at the kerbs, by lane: the only list of them there is
    pub yards: Vec<Yard>,       // and on the grounds of buildings, by building
    pub rules: Vec<Rule>,       // of every crossing
    pub feet: Vec<Foot>,
    pub leads_out: Vec<u32>,    // crossings where a road leaves the city
    phase: Vec<[u8; 2]>,
    clock: Vec<u32>,            // which crossing a node of the city belongs to: several near to one another are one
    halves: Vec<f32>,           // of every street, from its middle to the kerb
    over: Vec<[u32; 2]>,        // and the ways across it at its ends: `feet`
    line: Vec<P>,               // the points of lanes, turns and ways for feet, as far apart from one another within each
    hops: Vec<Vec<Hop>>,        // from road to road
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
    let mut round = None;
    if c.abs() > 0.05 && turn.abs() < 2.98 {
        let g = sub(b, a);
        let (s, t) = (over(g, db) / c, over(g, da) / c); // to the corner, and beyond it back
        if s > 0.0 && t < 0.0 {
            let half = (turn.abs() * 0.5).tan().max(1e-3);
            let q = s.min(-t).min(half * 26.0);
            let r = q / half;
            if r > 0.5 {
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
                if r > 4.0 { return (o, r) }
                round = Some((o, r));
            }
        }
    }
    // hardly a corner, or nearly back: of a few smooth ways over the one that bends least
    let try_ = |k: f32, m: f32| {
        let k = far(a, b) * k;
        let (c0, c1) = (add(a, by(da, k)), sub(b, by(db, far(a, b) * m)));
        let o: Vec<P> = (0..=24).map(|i| {
            let w = i as f32 / 24.0;
            let u = 1.0 - w;
            add(add(by(a, u * u * u), by(c0, 3.0 * u * u * w)), add(by(c1, 3.0 * u * w * w), by(b, w * w * w)))
        }).collect();
        let r = o.windows(3).map(|w| { let (p, q) = (sub(w[1], w[0]), sub(w[2], w[1])); 0.5 * (p.0.hypot(p.1) + q.0.hypot(q.1)) / bend(p, q).abs().max(1e-3) }).fold(200.0, f32::min);
        (o, r)
    };
    let some = [0.36, 0.5, 0.64, 0.85, 1.1, 1.4, 0.24, 0.12];
    let (mut o, mut r) = round.unwrap_or_else(|| try_(0.36, 0.36));
    if r < 9.0 { for (k, m) in some.iter().flat_map(|k| some.iter().map(move |m| (*k, *m))) { let t = try_(k, m); if t.1 > r * 1.05 { (o, r) = t } } }
    (o, r)
}
// Round at the end of a street that leads no farther: out to one side first, then round about its last point, where the kerb goes round as well.
// How far before that point it begins, and how large the circle is
fn room(s: &Street, u: f32) -> (f32, f32) {
    let r = (s.half - 1.0).max(lane(s) * 0.5);
    let out = r - u;
    ((4.0 * r * out - out * out).max(0.0).sqrt().max(0.1), r)
}
// mid: the middle of the street where that is; u: how far beside it one comes, and goes back; to: how far before or beyond `mid` that ends
fn back(mid: P, d: P, u: (f32, f32), to: f32, run: f32, r: f32) -> Vec<P> {
    let n = right(d); // the way back lies to the left
    // from the lane over to the circle and off it again, each in a double bend
    let on = |x: f32, y: f32| add(mid, add(by(d, x), by(n, y)));
    let over = |w: f32, u: f32| u + (r - u) * w * w * (3.0 - 2.0 * w);
    let mut o: Vec<P> = (0..12).map(|k| k as f32 / 12.0).map(|w| on(w * run, over(w, u.0))).collect();
    for k in 0..=24 {
        let (s, c) = (std::f32::consts::PI * k as f32 / 24.0).sin_cos();
        o.push(on(run + s * r, c * r));
    }
    o.extend((0..12).rev().map(|k| k as f32 / 12.0).map(|w| on(to + w * (run - to), -over(w, u.1))));
    o
}
pub fn most(class: Class, year: u16) -> f32 {
    let v = match class { Class::Motorway => 28.0, Class::Avenue => 14.0, Class::Street => 11.0, Class::Lane | Class::Footway => 5.5 };
    // (before that nobody was used to anything faster than a horse)
    if year < 1920 { f32::min(v, 7.0) } else if year < 1935 { f32::min(v, 11.0) } else { v }
}
pub fn of(c: &City) -> Net {
    let lay = lay(c);
    let mut n = Net { year: c.year, ..Default::default() };
    // who meets at each crossing. Nodes that are one crossing have one number
    n.rules = vec![Rule::Nobody; c.nodes.len()];
    let mut all: Vec<Vec<Arm>> = vec![vec![]; c.nodes.len()];
    lay.meets.iter().for_each(|m| all[lay.clock[node(c, &m[0]) as usize] as usize].extend(m));
    for (l, rule) in all.iter().zip(&mut n.rules) {
        let large = l.iter().filter(|a| c.streets[a.street].class == Class::Avenue && a.pave > 0.5).count();
        if l.iter().any(|a| lay.laid[a.street].lights[a.end]) { *rule = Rule::Lights } else if l.len() > 2 && large > 1 && (1905..1940).contains(&c.year) { *rule = Rule::Policeman }
    }
    n.feet(c, &lay);
    (n.laid, n.phase, n.clock) = (lay.laid.clone(), lay.phase.clone(), lay.clock.clone());
    n.lanes(c, &all);
    n.turns(c, &all, &lay);
    n.meet();
    n.bays();
    n.reach(c);
    n.places(c);
    n.yards = c.lots.iter().enumerate().flat_map(|(k, l)| yard_places(l, c.year).map(move |(at, way)| Yard { lot: k as u32, at, way })).collect();
    n
}
fn node(c: &City, a: &Arm) -> u32 { let s = &c.streets[a.street]; if a.end == 0 { s.from } else { s.to } }
// a street that is altogether part of a crossing
fn inner(l: &Laid) -> bool { l.to - l.from < 0.01 }
// a road that goes on into the land there
fn leaves(c: &City, arms: &[Arm]) -> bool { arms.len() == 1 && { let s = &c.streets[arms[0].street]; s.class == Class::Motorway || s.pave < 0.5 } }
// how far a place is from a line, how far along the line that is, and where
fn nearest(l: &[P], p: P) -> (f32, f32, P) {
    let (mut best, mut at) = ((f32::MAX, 0.0, l[0]), 0.0);
    for w in l.windows(2) {
        let (e, long) = (sub(w[1], w[0]), far(w[0], w[1]));
        let t = (dot(sub(p, w[0]), e) / dot(e, e).max(1e-9)).clamp(0.0, 1.0);
        let q = mix(w[0], w[1], t);
        if far(p, q) < best.0 { best = (far(p, q), at + t * long, q) }
        at += long;
    }
    best
}
// a piece of a line, from .. to
fn cut(l: &[P], a: f32, b: f32) -> Vec<P> {
    let mut o = vec![];
    let mut at = 0.0;
    for w in l.windows(2) {
        let long = far(w[0], w[1]).max(1e-6);
        if o.is_empty() && a <= at + long { o.push(mix(w[0], w[1], (a - at) / long)) }
        if !o.is_empty() && b <= at + long { o.push(mix(w[0], w[1], (b - at) / long)); return o }
        if !o.is_empty() { o.push(w[1]) }
        at += long;
    }
    if o.is_empty() { o.push(l[l.len() - 1]) }
    o.push(l[l.len() - 1]);
    o
}
// From the pavement at the right of one street of a crossing to that at the left of the next: along both to where they meet, and along the streets between
// them that are part of the crossing. Each with the way it goes there, away from the crossing
fn corner(c: &City, lay: &Lay, a: &Arm, from: (P, P), to: (P, P), off: &dyn Fn(&Street) -> f32) -> Vec<P> {
    let meet = |p: P, d: P, q: P, e: P| {
        let c0 = over(d, e);
        let g = sub(q, p);
        let (s, t) = (over(g, e) / c0, over(g, d) / c0);
        (c0.abs() > 0.2 && s.abs() < 40.0 && t.abs() < 40.0).then_some((s, t, add(p, by(d, s))))
    };
    let mut o = vec![from.0];
    let mut way = from.1;
    let mut n = node(c, a) as usize;
    let mut i = lay.all[n].iter().position(|x| x.street == a.street && x.end == a.end).unwrap() + 1;
    for _ in 0..16 {
        let b = lay.all[n][i % lay.all[n].len()];
        if !inner(&lay.laid[b.street]) { break }
        let s = &c.streets[b.street];
        let mut l = offset(s, off(s) * if b.end == 0 { -1.0 } else { 1.0 }, 0.0, lay.laid[b.street].long);
        if b.end == 1 { l.reverse() }
        if let Some((_, _, x)) = meet(o[o.len() - 1], way, l[0], sub(l[1], l[0])) {
            if o.len() > 1 { o.pop(); }
            l[0] = x;
        }
        way = unit(sub(l[l.len() - 1], l[l.len() - 2]));
        o.extend(l);
        n = if b.end == 0 { s.to } else { s.from } as usize;
        i = lay.all[n].iter().position(|x| x.street == b.street && x.end != b.end).unwrap() + 1;
    }
    match meet(o[o.len() - 1], way, to.0, to.1) {
        Some((_, _, x)) if o.len() > 1 => *o.last_mut().unwrap() = x,
        Some((s, t, x)) if s < 0.5 && t < 0.5 => o.push(x),
        _ => {}
    }
    o.push(to.0);
    o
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
        let node = self.clock[if end == 0 { s.from } else { s.to } as usize];
        if w.kind != Kind::Crossing || self.rules[node as usize] == Rule::Nobody { return None }
        // people have green while the cars of that street have red, and set out only as long as there is time to get over
        let p = 1 - self.phase[w.of as usize][end];
        Some((light(node, p, t), green_for(node, p, t)))
    }

    fn lanes(&mut self, c: &City, all: &[Vec<Arm>]) {
        self.roads = vec![0..0; c.streets.len() * 2];
        for (k, s) in c.streets.iter().enumerate().filter(|s| s.1.class != Class::Footway) {
            let mut l = self.laid[k];
            // (nor does anybody drive into a stump of a street that is hardly longer than its crossing)
            let stump = l.to - l.from < 5.0 && [s.from, s.to].iter().any(|n| { let l = &all[self.clock[*n as usize] as usize]; l.len() == 1 && !leaves(c, l) });
            if inner(&l) || stump { continue }
            // where one has to turn round the lanes end as far before the end of the street as it takes
            if s.lanes[0] > 0 && s.lanes[1] > 0 {
                let run = room(s, lane(s) * 0.5).0.min((l.to - l.from) * 0.4);
                for (e, n) in [s.from, s.to].map(|n| self.clock[n as usize]).into_iter().enumerate() {
                    if all[n as usize].len() == 1 && !leaves(c, &all[n as usize]) { if e == 0 { l.from += run } else { l.to -= run } }
                }
            }
            let (strip, wide) = (strip(s), lane(s));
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
                    let (from, to) = (self.clock[from as usize], self.clock[to as usize]);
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
    fn turns(&mut self, c: &City, all: &[Vec<Arm>], lay: &Lay) {
        self.hops = vec![vec![]; self.roads.len()];
        // (within a crossing of several nodes: which of them lead to which, as there may be a one-way street between them)
        let mut within: HashMap<u32, Vec<u32>> = HashMap::new();
        for s in c.streets.iter().zip(&lay.laid).filter(|s| s.0.class != Class::Footway && inner(s.1)).map(|s| s.0) {
            if s.lanes[0] > 0 { within.entry(s.from).or_default().push(s.to) }
            if s.lanes[1] > 0 { within.entry(s.to).or_default().push(s.from) }
        }
        let leads = |a: u32, b: u32| {
            let mut l = vec![a];
            let mut k = 0;
            while k < l.len() && !l.contains(&b) {
                for n in within.get(&l[k]).into_iter().flatten() { if !l.contains(n) { l.push(*n) } }
                k += 1;
            }
            l.contains(&b)
        };
        let rank = |r: u32| 4 - c.streets[r as usize / 2].class as u8;
        for l in 0..self.lanes.len() {
            let me = self.lanes[l].clone();
            let first = self.turns.len() as u32;
            let node = me.to;
            let (a, da) = self.lane_at(l as u32, me.long);
            // the roads that leave there, and by how much one turns into each
            let s = &c.streets[me.road as usize / 2];
            let here = if me.road & 1 == 0 { s.to } else { s.from };
            let out: Vec<(u32, f32)> = all[node as usize].iter().filter(|m| m.street as u32 != me.road / 2 && leads(here, self::node(c, m))).map(|m| m.street as u32 * 2 + m.end as u32).filter(|r| !self.roads[*r as usize].is_empty())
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
            if out.is_empty() && !home.is_empty() && !leaves(c, &all[node as usize]) {
                let into = (home.start + me.nth as u32).min(home.end - 1);
                let (b, _) = self.lane_at(into, 0.0);
                // (both lanes end where the way round has to begin, see `lanes`)
                let end = c.nodes[here as usize].at;
                let beside = |p: P| dot(sub(p, end), right(da));
                let run = dot(sub(end, a), da).max(0.1);
                let mut line = back(sub(end, by(da, run)), da, (beside(a), -beside(b)), run + dot(sub(b, end), da), run, room(s, 0.0).1);
                line.insert(0, a);
                line.push(b);
                line.dedup_by(|x, y| far(*x, *y) < 0.02);
                let (pts, long) = self.put(&line, FINE);
                self.turns.push(Turn { from: l as u32, to: into, node, way: Way::Back, long, most: 2.4, wait: 0.0, crosses: 0..0, pts });
            }
            self.lanes[l].turns = first..self.turns.len() as u32;
            for t in first..self.turns.len() as u32 {
                let t = &self.turns[t as usize];
                let to = self.lanes[t.to as usize].road;
                let waits = if self.rules[node as usize] != Rule::Nobody { 9.0 } else if rank(to) > rank(me.road) { 4.0 } else { 1.0 };
                let hop = Hop { to, long: t.long, most: t.most.min(me.most), waits: waits + if t.way == Way::Left { 3.0 } else { 0.0 } };
                let h = &mut self.hops[me.road as usize];
                if h.iter().all(|h| h.to != to) { h.push(hop) }
            }
        }
        self.leads_out = all.iter().enumerate().filter(|(_, l)| leaves(c, l)).map(|l| l.0 as u32).collect();
        // who lets whom go first
        let mut at: Vec<Vec<u32>> = vec![vec![]; c.nodes.len()];
        self.turns.iter().enumerate().for_each(|(k, t)| at[t.node as usize].push(k as u32));
        let how: Vec<Vec<P>> = (0..self.turns.len() as u32).map(|t| { let p = self.turn_line(t); bends(p, self.turns[t as usize].long / (p.len() - 1) as f32) }).collect();
        for (node, l) in at.iter().enumerate() {
            for a in l {
                let first = self.crosses.len() as u32;
                for b in l.iter().filter(|b| *b != a) {
                    // (worked out once for both of them)
                    let known = if b < a { self.crosses_of(*b).iter().find(|x| x.turn == *a).map(|x| (x.its, x.mine)) } else { self.near(&how, *a, *b) };
                    let Some((mine, its)) = known else { continue };
                    let (ta, tb) = (&self.turns[*a as usize], &self.turns[*b as usize]);
                    let (ra, rb) = (self.lanes[ta.from as usize].road, self.lanes[tb.from as usize].road);
                    let side = || bend(self.turn_at(*a, 0.0).1, self.turn_at(*b, 0.0).1);
                    let gives = if ra == rb { false } else if self.rules[node] != Rule::Nobody {
                        // on green at the same time: whoever turns lets the others by, to the left last
                        let o = |w: Way| match w { Way::Straight => 0, Way::Right => 1, Way::Left => 2, Way::Back => 3 };
                        // (and two that go the same way, but not towards one another, as anywhere: the lights know two sorts of streets, a crooked crossing has more)
                        self.phase_of(ra) == self.phase_of(rb) && if o(ta.way) == o(tb.way) { let from = side(); from.abs() < 2.36 && from < 0.0 } else { o(ta.way) > o(tb.way) }
                    } else if rank(ra) != rank(rb) { rank(ra) < rank(rb) } else {
                        // from the right; and to the left only when nobody comes towards one
                        let from = side();
                        if from.abs() > 2.36 { ta.way == Way::Left && tb.way != Way::Left } else { from < 0.0 }
                    };
                    self.crosses.push(Cross { turn: *b, mine, its, gives });
                }
                self.turns[*a as usize].crosses = first..self.crosses.len() as u32;
            }
        }
    }
    // from where to where two turns lie too near to one another
    fn near(&self, how: &[Vec<P>], a: u32, b: u32) -> Option<((f32, f32), (f32, f32))> {
        let (p, q) = (self.turn_line(a), self.turn_line(b));
        let (la, lb) = (self.turns[a as usize].long, self.turns[b as usize].long);
        // (two that leave the same line, or go on into the same lane, are one behind the other there)
        let (mut m, mut i) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
        let (sa, sb) = (la / (p.len() - 1) as f32, lb / (q.len() - 1) as f32);
        let (ca, cb) = (&how[a as usize], &how[b as usize]);
        const MOST: f32 = NEAR + 2.0 * SWING;
        // roughly first, three points at a time, then every one of them where it may matter
        const SOME: usize = 4;
        for x0 in (0..p.len()).step_by(SOME) {
            let x1 = (x0 + SOME).min(p.len());
            let (o, reach) = (p[(x0 + x1 - 1) / 2], MOST + sa * SOME as f32 * 0.5);
            let mut y0 = 0;
            while y0 < q.len() {
                let d = far(o, q[y0]) - reach;
                if d > 0.0 { y0 += (d / sb) as usize + 1; continue }
                for x in x0..x1 {
                    let d = far(p[x], q[y0]);
                    if d >= MOST { continue }
                    let o = (q[y0].0 - p[x].0, q[y0].1 - p[x].1);
                    if d < NEAR || d < NEAR + swing(ca[x], o) + swing(cb[y0], (-o.0, -o.1)) {
                        m = (m.0.min(x as f32 * sa), m.1.max(x as f32 * sa));
                        i = (i.0.min(y0 as f32 * sb), i.1.max(y0 as f32 * sb));
                    }
                }
                y0 += 1;
            }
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
            // (whoever turns round at the end of the street needs the room)
            let free = |v: f32| v - BAY * 0.5 > l.v.0.min(l.v.1) - 1.0 && v + BAY * 0.5 < l.v.0.max(l.v.1) + 1.0;
            let mut o: Vec<Bay> = laid.bays().filter(|v| free(*v)).map(|v| {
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
    pub fn half(&self, road: u32) -> f32 {
        self.halves[road as usize / 2]
    }

    // ---- on foot
    fn feet(&mut self, c: &City, lay: &Lay) {
        self.halves = c.streets.iter().map(|s| s.half).collect();
        self.over = vec![[NONE; 2]; c.streets.len()];
        // four places to a street, one at each end of each pavement: end * 2 + (1 for the right side)
        let spot = |s: usize, e: usize, x: usize| (s * 4 + e * 2 + x) as u32;
        let off = |s: &Street| if s.pave > 0.5 { s.half + s.pave * 0.5 } else { s.half + 0.8 };
        let laid = &lay.laid;
        let v = |s: usize, e: usize| { let w = laid[s].walk(e); (w.0 + w.1) * 0.5 };
        self.spots = (0..c.streets.len() * 4).map(|k| {
            let (s, e, x) = (k / 4, k / 2 % 2, k % 2);
            let t = &c.streets[s];
            if t.class == Class::Footway { place(t, 0.0, if e == 0 { laid[s].from } else { laid[s].to }) } else { place(t, off(t) * if x == 1 { 1.0 } else { -1.0 }, v(s, e)) }
        }).collect();
        let fast = |a: &Arm| c.streets[a.street].class == Class::Motorway;
        for (k, s) in c.streets.iter().enumerate() {
            let l = laid[k];
            if s.class == Class::Motorway || inner(&l) { continue }
            if s.class == Class::Footway {
                self.foot([spot(k, 0, 0), spot(k, 1, 0)], Kind::Path, k as u32, 0, false, (s.half - 0.5).max(0.3), &offset(s, 0.0, l.from, l.to));
                continue;
            }
            for x in 0..2 {
                let u = off(s) * if x == 1 { 1.0 } else { -1.0 };
                let half = if s.pave > 0.5 { (s.pave * 0.5 - 0.35).max(0.1) } else { 0.5 };
                let (a, b) = (v(k, 0), v(k, 1).max(v(k, 0) + 0.2));
                self.foot([spot(k, 0, x), spot(k, 1, x)], Kind::Pavement, k as u32, x as i8 * 2 - 1, false, half, &offset(s, u, a, b));
            }
            for e in 0..2 {
                let w = l.zebra[e];
                self.over[k][e] = self.feet.len() as u32;
                let ends = [spot(k, e, 0), spot(k, e, 1)];
                self.foot(ends, Kind::Crossing, k as u32, e as i8, w > 0.0, if w > 0.0 { w * 0.5 - 0.3 } else { 0.4 }, &ends.map(|p| self.spots[p as usize]));
            }
        }
        // the paths that come out at each crossing
        let mut out: Vec<Vec<u32>> = vec![vec![]; c.nodes.len()];
        lay.paths.iter().zip(&lay.clock).for_each(|(l, n)| out[*n as usize].extend(l.iter().map(|f| spot(f.street, f.end, 0))));
        let mut met = vec![false; c.nodes.len()];
        for ring in &lay.meets {
            let l: Vec<&Arm> = ring.iter().filter(|a| !fast(a)).collect();
            if l.len() < 2 { continue }
            let n = lay.clock[node(c, l[0]) as usize];
            // the corners between two streets: right of the one, left of the next
            let mut round: Vec<([u32; 2], Vec<P>)> = vec![];
            for (i, a) in l.iter().enumerate() {
                let b = l[(i + 1) % l.len()];
                let ends = [spot(a.street, a.end, 1 - a.end), spot(b.street, b.end, b.end)];
                let (p, q) = (self.spots[ends[0] as usize], self.spots[ends[1] as usize]);
                // over the mouth of a motorway: that is no corner
                let k = ring.iter().position(|x| x.street == a.street && x.end == a.end).unwrap();
                let mouths: Vec<&Arm> = (1..ring.len()).map(|x| &ring[(k + x) % ring.len()]).take_while(|x| fast(x)).collect();
                if let Some(m) = mouths.first() {
                    mouths.iter().for_each(|m| self.over[m.street][m.end] = self.feet.len() as u32);
                    self.foot(ends, Kind::Crossing, m.street as u32, m.end as i8, false, 0.6, &[p, q]);
                    continue;
                }
                let way = |x: &Arm| { let t = v(x.street, x.end); x.at(c, if x.end == 0 { t } else { laid[x.street].long - t }).1 };
                round.push((ends, corner(c, lay, a, (p, way(a)), (q, way(b)), &off)));
            }
            // a path goes to the nearest of them
            let mut at: Vec<Vec<(f32, u32)>> = vec![vec![]; round.len()];
            if !std::mem::replace(&mut met[n as usize], true) && !round.is_empty() {
                for f in &out[n as usize] {
                    let p = self.spots[*f as usize];
                    let (k, (_, s, _)) = round.iter().enumerate().map(|r| (r.0, nearest(&r.1.1, p))).min_by(|a, b| a.1.0.total_cmp(&b.1.0)).unwrap();
                    at[k].push((s, *f));
                }
            }
            for ((ends, line), mut out) in round.into_iter().zip(at) {
                out.sort_by(|a, b| a.0.total_cmp(&b.0));
                let (mut from, mut done) = (ends[0], 0.0f32);
                let long: f32 = line.windows(2).map(|w| far(w[0], w[1])).sum();
                for (s, f) in out {
                    let s = s.clamp((done + 0.1).min(long), long);
                    let here = self.spots.len() as u32;
                    self.spots.push(cut(&line, s, s)[0]);
                    self.foot([from, here], Kind::Corner, n, 0, false, 0.6, &cut(&line, done, s));
                    self.foot([f, here], Kind::Corner, n, 0, false, 0.5, &[f, here].map(|p| self.spots[p as usize]));
                    (from, done) = (here, s);
                }
                self.foot([from, ends[1]], Kind::Corner, n, 0, false, 0.6, &cut(&line, done, long));
            }
        }
        // paths among themselves, and with the end of a street
        for n in (0..c.nodes.len()).filter(|n| !met[*n]) {
            let mut ends = std::mem::take(&mut out[n]);
            ends.extend(lay.all[n].iter().filter(|a| !fast(a) && !inner(&laid[a.street]) && lay.clock[n] == n as u32).flat_map(|a| [spot(a.street, a.end, 0), spot(a.street, a.end, 1)]));
            for (i, a) in ends.iter().enumerate() {
                for b in ends[i + 1..].iter().filter(|b| *b / 4 != a / 4) {
                    self.foot([*a, *b], Kind::Corner, n as u32, 0, false, 0.5, &[*a, *b].map(|p| self.spots[p as usize]));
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
        self.hops.iter().enumerate().for_each(|(a, l)| l.iter().for_each(|h| into[h.to as usize].push(a as u32)));
        let flood = |at: usize, back: bool| {
            let mut seen = vec![false; n];
            let mut open = vec![at];
            seen[at] = true;
            while let Some(k) = open.pop() {
                let l: Vec<u32> = if back { into[k].clone() } else { self.hops[k].iter().map(|h| h.to).collect() };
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
        // (a path has its houses on both sides)
        let of = |f: &Foot| (f.of, f.side);
        let mut pave = HashMap::new();
        self.feet.iter().enumerate().filter(|f| matches!(f.1.kind, Kind::Pavement | Kind::Path)).for_each(|(k, f)| { pave.insert(of(f), k as u32); });
        let one = |n: &Net, l: &Lot| {
            let s = &c.streets[l.street as usize];
            let (v, u) = beside(s, l.front());
            let foot = pave.get(&(l.street, if s.class == Class::Footway { 0 } else if u >= 0.0 { 1 } else { -1 })).map(|f| { let w = &n.feet[*f as usize]; On { it: *f, s: n.beside(&w.pts, w.long, l.front()) } });
            // the lane beside its own kerb; in a one-way street the only one
            let r = l.street * 2 + (u < 0.0) as u32;
            let ok = |r: u32| !n.roads[r as usize].is_empty() && !n.cut[r as usize];
            let gate = [r, r ^ 1].into_iter().find(|r| ok(*r)).map(|r| { let k = n.roads[r as usize].start; let q = &n.lanes[k as usize]; On { it: k, s: ((v - q.v.0) / (q.v.1 - q.v.0) * q.long).clamp(0.0, q.long) } });
            (gate, foot)
        };
        let l: Vec<_> = c.lots.iter().map(|l| one(self, l)).collect();
        // on a street nobody can drive to, or one that is part of a crossing: the nearest that will do
        let l_ = &self.lanes;
        let lanes = Near::of((0..l_.len() as u32).filter(|l| { let q = &l_[*l as usize]; q.nth == 0 && q.long > 12.0 && !self.cut[q.road as usize] && c.streets[q.road as usize / 2].class != Class::Motorway }).map(|l| (l, self.lane_line(l))));
        let feet = Near::of((0..self.feet.len() as u32).filter(|f| self.feet[*f as usize].kind != Kind::Crossing).map(|f| (f, self.foot_line(f))));
        self.gates = l.iter().enumerate().map(|(k, g)| g.0.or_else(|| { let p = c.lots[k].front(); lanes.least(p).map(|l| On { it: l, s: self.lane_by(l, p) }) })).collect();
        self.doors = l.iter().enumerate().map(|(k, g)| g.1.or_else(|| { let p = c.lots[k].front(); feet.least(p).map(|f| On { it: f, s: self.foot_by(f, p) }) })).collect();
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
            for (h, turn) in self.hops[r as usize].iter().map(|h| (&h.to, h.takes(most))) {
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
    // On foot: which ways one after the other, each with whether it is gone from its first end to its second, and how many metres that is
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
        let (first, end) = (l[0], l[l.len() - 1]);
        let part = |w: &Foot, s: f32, to_end: bool| if to_end { w.long - s } else { s };
        let long = part(a, from.s, first.1) + part(b, to.s, !end.1) + l[1..l.len() - 1].iter().map(|f| self.feet[f.0 as usize].long).sum::<f32>();
        Some((l, long))
    }
    // what does not work, in words for whoever makes the city
    pub fn faults(&self, c: &City) -> Vec<String> {
        let mut o = vec![];
        for (r, _) in self.cut.iter().enumerate().filter(|c| *c.1) {
            let s = &c.streets[r / 2];
            o.push(format!("nobody can drive to street {} ({:?}, {:.0} m) {} its line and away again", r / 2, s.class, long(s), if r & 1 == 0 { "along" } else { "against" }));
        }
        o.extend(self.lanes.iter().enumerate().filter(|l| l.1.wide < 2.4).map(|(k, l)| format!("lane {k} of street {} is {:.2} m wide", l.road / 2, l.wide)));
        let mut met: Vec<(u32, u32)> = self.passed().iter().map(|(l, t)| (self.road(*l) / 2, self.turns[*t as usize].node)).collect();
        met.sort_unstable();
        met.dedup();
        o.extend(met.iter().map(|(s, n)| format!("street {s} ({:.0} m) lies in the way of those who turn at crossing {n}: the two crossings should be one", long(&c.streets[*s as usize]))));
        for (k, l) in c.lots.iter().enumerate() {
            let gap = self.doors[k].map_or(0.0, |d| far(self.foot_at(d.it, d.s).0, l.front()));
            if gap > 100.0 { o.push(format!("the door of building {k} is {gap:.0} m from its street {}", l.street)) }
        }
        o.extend(self.doors.iter().enumerate().filter(|d| d.1.is_none()).map(|(k, _)| format!("nobody can walk to building {k}")));
        o
    }
    // lanes that a turn runs over which has nothing to do with them: between two crossings that lie too near to one another
    pub fn passed(&self) -> Vec<(u32, u32)> {
        const WIDE: f32 = 8.0;
        const MOST: f32 = 1.8; // half of each
        let square = |p: P| ((p.0 / WIDE).floor() as i32, (p.1 / WIDE).floor() as i32);
        let mut near: HashMap<(i32, i32), Vec<(P, u32)>> = HashMap::new();
        for l in 0..self.lanes.len() as u32 { self.lane_line(l).iter().for_each(|p| near.entry(square(*p)).or_default().push((*p, l))) }
        let mut o = vec![];
        for (k, t) in self.turns.iter().enumerate() {
            let own = [self.road(t.from) / 2, self.road(t.to) / 2];
            for p in self.turn_line(k as u32).iter().step_by(2) {
                let m = square(*p);
                for (x, y) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
                    for (q, l) in near.get(&(m.0 + x, m.1 + y)).into_iter().flatten() {
                        if far(*p, *q) < MOST && !own.contains(&(self.road(*l) / 2)) && !o.contains(&(*l, k as u32)) { o.push((*l, k as u32)) }
                    }
                }
            }
        }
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
    use crate::laid::angle;
    use crate::city::{District, Node, Zone};
    // What the sample does not have: five streets at one crossing, a dead end, a one-way lane, a motorway, a path with houses, a street 15 m long
    fn crooked(year: u16) -> City {
        let mut c = City { year, names: vec!["Crooked".into()], ..Default::default() };
        c.districts.push(District { zone: Zone::OldTown, name: 0, at: (0.0, 0.0) });
        for (x, y, lights) in [(0.0, 0.0, true), (-160.0, 10.0, false), (-500.0, 20.0, false), (-30.0, -150.0, false), (110.0, -70.0, false), (120.0, 0.0, false), (240.0, 0.0, true), (240.0, -300.0, false), (240.0, 300.0, false),
            (400.0, 6.0, false), (40.0, 120.0, false), (55.0, 121.0, true), (70.0, 250.0, false), (-120.0, 125.0, false), (190.0, 132.0, false)] {
            c.nodes.push(Node { at: (x, y), lights });
        }
        use Class::{Avenue, Footway, Lane, Motorway, Street as Plain};
        for (class, a, b, lanes, parks, half, pave) in [
            (Avenue, 1, 0, [2, 2], false, 6.6, 4.0), (Plain, 0, 3, [1, 1], true, 5.3, 2.6), (Lane, 0, 4, [1, 0], false, 2.6, 1.6), (Avenue, 0, 5, [2, 2], false, 6.6, 4.0), (Plain, 0, 10, [1, 1], true, 5.3, 2.6),
            (Avenue, 1, 2, [1, 1], false, 4.0, 0.0), (Plain, 4, 5, [1, 1], true, 5.3, 2.6), (Avenue, 5, 6, [2, 2], false, 6.6, 4.0), (Avenue, 6, 9, [2, 2], false, 6.6, 4.0),
            (Motorway, 7, 6, [2, 2], false, 11.0, 0.0), (Motorway, 6, 8, [2, 2], false, 11.0, 0.0), (Avenue, 13, 10, [2, 2], false, 6.6, 4.0), (Avenue, 10, 11, [2, 2], false, 6.6, 4.0), (Avenue, 11, 14, [2, 2], false, 6.6, 4.0),
            (Lane, 11, 12, [1, 1], false, 2.6, 1.6), (Footway, 13, 1, [0, 0], false, 1.5, 0.0),
        ] {
            let mut line = vec![c.nodes[a as usize].at, c.nodes[b as usize].at];
            if class == Footway { line.insert(1, (-155.0, 70.0)) }
            c.streets.push(Street { class, name: 0, from: a, to: b, lanes, parks, half, pave, line });
        }
        // houses along all of them, wherever one fits
        for k in 0..c.streets.len() {
            let s = c.streets[k].clone();
            if s.class == Motorway || s.class != Footway && s.pave < 0.5 { continue }
            let mut v = 12.0;
            while v < long(&s) - 6.0 {
                for x in [1.0f32, -1.0] {
                    let (_, d, _) = along(&s, v);
                    let at = place(&s, (s.half + s.pave + 6.5) * x, v);
                    c.lots.push(Lot { build: Build::Villa, district: 0, street: k as u32, number: 1, at, way: angle(by(d, -x)), half: (4.5, 6.0), yard: (5.0, 6.4), storeys: 2, high: 3.0, year: 1800, key: 7 });
                    let out = far(at, place(&c.streets[5], 0.0, beside(&c.streets[5], at).0));
                    if out < 14.0 || c.faults().iter().any(|f| f.contains("stand")) { c.lots.pop(); }
                }
                v += 10.5;
            }
        }
        c
    }
    // the sample, the crooked one in the old days and today, and every real plan in the folder CITIES names
    pub fn cities() -> Vec<(String, City)> {
        let mut o = vec![("the sample".to_string(), City::sample()), ("the crooked one of 1890".into(), crooked(1890)), ("the crooked one".into(), crooked(2026))];
        match std::env::var("CITIES") {
            Ok(dir) => for e in std::fs::read_dir(dir).unwrap().flatten() {
                if let Ok(c) = City::read(&e.path()) { o.push((e.file_name().to_string_lossy().into(), c)) }
            },
            // (what a test that passes prints is not shown, so past it)
            Err(_) => { use std::io::Write; let _ = writeln!(std::io::stderr(), "SKIPPED the real plans in the tests of the lanes: CITIES names no folder"); }
        }
        o.sort_by(|a, b| a.0.cmp(&b.0));
        o
    }
    #[test]
    fn lanes_and_turns_hang_together() {
        for (name, c) in cities() {
            let time = std::time::Instant::now();
            let n = of(&c);
            let time = time.elapsed().as_millis();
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
                assert!(t.long < 120.0, "{name}: turn {k} is {:.0} m long", t.long);
                for x in n.crosses_of(k as u32) {
                    let back = n.crosses_of(x.turn).iter().find(|y| y.turn == k as u32).expect("both know of it");
                    assert!(!(x.gives && back.gives), "{name}: turns {k} and {} wait for one another", x.turn);
                }
            }
            println!("{name}: made in {time} ms, {} lanes, {} turns, {} places at the kerb, {} roads nobody can drive to", n.lanes.len(), n.turns.len(), n.bays.len(), n.cut.iter().filter(|c| **c).count());
        }
    }
    // how deep a way goes through a building, metres
    fn inside(c: &City, l: &[P]) -> f32 {
        let mut most = 0.0f32;
        let (a, b) = l.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), p| ((a.0.min(p.0), a.1.min(p.1)), (b.0.max(p.0), b.1.max(p.1))));
        for h in &c.lots {
            let r = h.half.0.hypot(h.half.1);
            if h.at.0 + r < a.0 || h.at.0 - r > b.0 || h.at.1 + r < a.1 || h.at.1 - r > b.1 { continue }
            let (s, co) = h.way.sin_cos();
            for w in l.windows(2) {
                for k in 0..=10 {
                    let e = sub(mix(w[0], w[1], k as f32 / 10.0), h.at);
                    most = most.max((h.half.0 - (e.0 * co + e.1 * s).abs()).min(h.half.1 - (e.1 * co - e.0 * s).abs()));
                }
            }
        }
        most
    }
    #[test]
    fn nobody_walks_through_a_house_or_over_a_motorway() {
        for (name, c) in cities() {
            let n = of(&c);
            let mut through = vec![];
            for (k, f) in n.feet.iter().enumerate().filter(|f| f.1.kind != Kind::Crossing) {
                let l = n.foot_line(k as u32);
                let deep = inside(&c, l);
                if deep > 0.1 { through.push((f.kind, f.of, deep)) }
                if f.kind != Kind::Corner { continue }
                for s in c.streets.iter().filter(|s| s.class == Class::Motorway && (s.from == f.of || s.to == f.of)) {
                    let least = l.iter().map(|p| { let q = beside(s, *p); far(*p, place(s, 0.0, q.0)) }).fold(f32::MAX, f32::min);
                    assert!(least > s.half - 0.1, "{name}: at crossing {} feet come as near as {least:.1} m to the middle of a motorway", f.of);
                }
            }
            println!("{name}: ways through houses {through:?}");
            // (the real ones have one or two sharp corners with a house built into them: `faults` tells the maker of them)
            assert!(through.len() <= if name.starts_with("the") { 0 } else { 3 }, "{name}: ways for feet lead through houses: {through:?}");
        }
    }
    #[test]
    fn who_turns_round_stays_on_the_street() {
        for (name, c) in cities() {
            let n = of(&c);
            for (k, t) in n.turns.iter().enumerate().filter(|t| t.1.way == Way::Back) {
                let s = &c.streets[n.road(t.from) as usize / 2];
                // (round its end the kerb goes in a half circle)
                let most = n.turn_line(k as u32).iter().map(|p| { let q = beside(s, *p); far(*p, place(s, 0.0, q.0)) }).fold(0.0, f32::max);
                assert!(most < s.half - 0.6, "{name}: turning round at the end of street {} the middle of a vehicle comes {most:.1} m from the middle of the street, the kerb is at {:.1}", n.road(t.from) / 2, s.half);
            }
        }
    }
    #[test]
    fn short_pieces_lead_on() {
        for (name, c) in cities() {
            let n = of(&c);
            for a in 0..n.roads.len() {
                for b in n.hops[a].iter().map(|h| h.to).filter(|b| n.lanes[n.roads[*b as usize].start as usize].long < 45.0) {
                    let there: Vec<u32> = n.roads[a].clone().flat_map(|l| n.turns_of(l)).map(|t| n.turns[t as usize].to).filter(|l| n.road(*l) == b).collect();
                    for x in &n.hops[b as usize] {
                        assert!(there.iter().any(|l| n.turns_of(*l).any(|t| n.road(n.turns[t as usize].to) == x.to)), "{name}: from road {a} over {b} nobody gets into {}", x.to);
                    }
                }
            }
        }
    }
    // two that have green together and cross: one of them waits
    #[test]
    fn at_a_crooked_crossing_one_gives_way() {
        let mut some = 0;
        for (name, c) in cities() {
            let n = of(&c);
            for (k, t) in n.turns.iter().enumerate().filter(|t| n.rules[t.1.node as usize] == Rule::Lights && t.1.way == Way::Straight) {
                for x in n.crosses_of(k as u32) {
                    let o = &n.turns[x.turn as usize];
                    let (ra, rb) = (n.road(t.from), n.road(o.from));
                    if o.way != Way::Straight || ra == rb || n.phase_of(ra) != n.phase_of(rb) || bend(n.turn_at(k as u32, 0.0).1, n.turn_at(x.turn, 0.0).1).abs() > 2.36 { continue }
                    some += 1;
                    assert!(x.gives != n.crosses_of(x.turn).iter().find(|y| y.turn == k as u32).unwrap().gives, "{name}: turns {k} and {} cross at green, and nobody or both wait", x.turn);
                }
            }
        }
        assert!(some > 0, "the crooked one has such a crossing");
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
            for (k, most) in (0..if name.starts_with("the") { 400 } else { 60 }).map(|k| (k, [1.7, 3.6, 12.0, 28.0][k % 4])) {
                let (Some(a), Some(b)) = (n.gate(one()), n.gate(one())) else { continue };
                let (ra, rb) = (n.road(a.it), n.road(b.it));
                if ra == rb { continue }
                // the same by hand: always the nearest road that is left
                let long = |r: u32| { let l = &n.lanes[n.roads[r as usize].start as usize]; (l.long, l.most.min(most)) };
                let mut at = vec![f32::MAX; n.roads.len()];
                let mut done = vec![false; n.roads.len()];
                at[ra as usize] = (long(ra).0 - a.s) / long(ra).1;
                let mut plain = f32::MAX;
                while let Some(k) = (0..at.len()).filter(|k| !done[*k] && at[*k] < f32::MAX).min_by(|a, b| at[*a].total_cmp(&at[*b])) {
                    done[k] = true;
                    for (h, t) in n.hops[k].iter().map(|h| (&h.to, h.takes(most))) {
                        if *h == rb { plain = plain.min(at[k] + t + b.s / long(rb).1); continue }
                        if n.cut[*h as usize] && !n.cut[ra as usize] { continue }
                        at[*h as usize] = at[*h as usize].min(at[k] + t + long(*h).0 / long(*h).1);
                    }
                }
                match n.way(a, b, most, &|_| 0.0) {
                    Some((l, t)) => {
                        assert!((t - plain).abs() < 0.05 + plain * 1e-3, "{name}, {k}, at {most} m/s: {t} s, and by hand {plain}");
                        assert!(l[0] == ra && *l.last().unwrap() == rb && l.windows(2).all(|w| n.hops[w[0] as usize].iter().any(|h| h.to == w[1])), "{name}: a way with a hole");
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
            for (k, l) in c.lots.iter().enumerate() {
                let a = n.door(k as u32).unwrap_or_else(|| panic!("{name}: building {k} on street {} ({:?}) has no door to walk to", l.street, c.streets[l.street as usize].class));
                // (those of a second row stand behind others)
                let gap = far(n.foot_at(a.it, a.s).0, l.front());
                assert!(gap < 200.0, "{name}: the door of building {k} is {gap:.0} m from it");
            }
            let mut d = crate::grid::Rng(5);
            let mut one = || (d.next() * c.lots.len() as f32) as u32;
            let (mut none, mut all) = (0, 0);
            for _ in 0..300 {
                let (a, b) = (n.door(one()).unwrap(), n.door(one()).unwrap());
                all += 1;
                let Some((l, long)) = n.walk_way(a, b) else { none += 1; continue };
                let line = far(n.foot_at(a.it, a.s).0, n.foot_at(b.it, b.s).0);
                assert!(long > line - 0.1, "{name}: {long:.0} m on foot, and {line:.0} m as the crow flies");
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
