// How a vehicle is driven where a player can see it: ten times a second, by what its driver has before them. The lane, the one ahead, the light, who has to be
// let by, whether there is room behind the crossing, people on the road, something that lies there; and backing into a place at the kerb.
//   Two rules keep any two from touching. Nobody comes nearer to the one ahead than they can stop; and a crossing is only driven into by whoever has been
//   given their turn (`Hold`), which nobody gets as long as one that crosses it is taken. All the rest is manners.
use super::*;
use worldsim::lanes::{Way, BAY};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Piece { Lane(u32), Turn(u32) }
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Pose { pub at: Vec2, pub way: Vec2 }
// into a place beside the road, out of it, or round in the middle of the road: along lines of its own, forth and back
#[derive(Clone, Debug)]
pub(super) struct Slide {
    pub(super) legs: Vec<(Vec<Vec2>, bool)>, // where the hind wheels go, a quarter of a metre from point to point; true: backwards
    pub(super) leg: usize,
    pub(super) at: f32,
    pub(super) lane: u32,    // it is in the way of others there, from .. to
    pub(super) a: f32,
    pub(super) b: f32,
    pub(super) ask: Option<f32>,         // out of a yard: at the edge of the road it waits, so far along, until it is given the road
    pub(super) free: f32,                // into a yard: so far along, its tail is off the road
    pub(super) then: Option<(u32, f32)>, // the lane it goes on in, and where its front is on it; or it stays where it is
}
// round something slow or in the way
#[derive(Clone, Copy, Debug)]
pub(super) struct Pass { of: u32, thing: bool, far: f32, claim: u32, stuck: f32 } // far: where on the lane that ends. claim: the lane it uses for it, or NONE
pub struct Near {
    pub(super) trail: Vec<(Piece, f32)>, // what it is on, its front last, and where each piece begins in the metres it has run
    pub(super) run: f32,
    pub(super) v: f32,
    pub(super) side: f32, // to the right of the middle of its lane
    pub(super) aim: f32,
    pub(super) drift: f32,
    pub(super) off: (Vec2, f32), // what is left of a difference between where it was and where it should be: worked off while it moves
    pub(super) ghost: Option<(u32, f32)>, // the lane it is still partly in while it changes
    pub(super) next: u32,  // the turn it wants
    pub(super) go: bool,   // and has been given
    pub(super) to: f32,    // so far for now
    pub(super) still: f32, // seconds
    pub(super) keep: f32,  // whoever is behind it stays behind this place of the lane
    pub(super) slide: Option<Slide>,
    pub(super) pass: Option<Pass>,
    pub(super) was: Pose,
    pub(super) is: Pose,
    pub(super) horn: f32,
    pub(super) ahead: f32, // how far along its lane it needs room while it turns into its place
    pub(super) acc: f32,   // m/s2, as it was in the last step
    pub(super) steer: f32, // of its front wheels, radians, to the right above 0
    pub(super) back: f32,  // so far it goes back first, to get round something
    pub(super) struck: f32, // seconds until it can run into somebody again
}
const FINE: f32 = 0.25;
const REAR: f32 = 0.30; // from its middle to its hind wheels, as part of its length
const KERB: f32 = 2.9; // from the lane to the edge of the pavement, where one waits who comes out of a yard
const ROOM: f32 = 7.5; // it stops so far behind what lies in the street, to get round it
const KEPT: u32 = u32::MAX - 1; // a place at the kerb where nobody may stand
const SIDE: f32 = 2.65; // from the middle of the lane to the middle of a place at the kerb

fn round(long: f32) -> f32 { if long < 2.0 { 2.4 } else if long < 5.0 { 4.4 } else if long < 6.0 { 5.2 } else { 6.6 } }
// How one gets out from between two others at the kerb: so far back first, then forward in two bends of this radius; and backwards the same way in. Whatever
// has horses drives in forward, over the free place behind its own, in bends of `into`
#[derive(Clone, Copy, Debug)]
pub struct Park { pub r: f32, pub creep: f32, pub into: f32 }
fn along(r: f32) -> f32 { (4.0 * r * SIDE - SIDE * SIDE).max(0.0).sqrt() }
// how far along the lane it moves while it gets out to its middle, and (with horses) while it gets in
pub fn run(c: &Car) -> f32 { along(c.park.r) - c.park.creep }
pub fn run_in(c: &Car) -> f32 { if c.forward() { along(c.park.into) } else { run(c) } }
pub type Box2 = (Vec2, Vec2, Vec2); // middle, which way, half its length and width
pub fn deep(a: Box2, b: Box2) -> f32 { // how deep two of them are in one another
    let mut least = f32::MAX;
    for d in [a.1, a.1.perp(), b.1, b.1.perp()] {
        let r = |q: &Box2| (q.1.dot(d) * q.2.x).abs() + (q.1.perp().dot(d) * q.2.y).abs();
        least = least.min(r(&a) + r(&b) - (a.0 - b.0).dot(d).abs());
    }
    least.max(0.0)
}
// Tried out: of all the ways that touch neither the one ahead nor the one behind the one that swings out least over the middle of the road
pub fn parking(long: f32, wide: f32, two: bool, horses: bool) -> Park {
    let r0 = round(long);
    let half = Vec2::new(long * 0.5, wide * 0.5 + 0.06);
    let next = if two { BAY * 1.5 } else { BAY };
    let other = |x: f32| (Vec2::new(x, 0.0), Vec2::X, Vec2::new(2.52, 1.02));
    let hind = Vec2::new(-long * REAR, 0.0);
    let mut best = (f32::MAX, Park { r: r0, creep: if long < 2.0 { 0.0 } else { 0.3 }, into: r0 });
    let most = if horses { 0.4 } else { (next - 2.52 - long * 0.5 - 0.1).clamp(0.15, 3.0) };
    for k in 0..28 {
        let r = r0 + k as f32 * 0.5;
        for j in 0..=8 {
            let creep = most * j as f32 / 8.0;
            let l = double(hind - Vec2::X * creep, Vec2::X, -SIDE, r);
            let (mut over, mut ok) = (0.0f32, true);
            for w in l.windows(2).step_by(2) {
                let d = (w[1] - w[0]).normalize_or(Vec2::X);
                let mid = w[0] + d * (long * REAR);
                let me = (mid, d, half);
                ok &= deep(me, other(next)) == 0.0 && deep(me, other(-next)) == 0.0;
                over = over.max(-(mid + d * half.x - right(d) * half.y).y - SIDE);
                if !ok { break }
            }
            // (what stays on its own side is all the same: then the shorter way)
            let bad = over.max(1.5) * 10.0 + along(r) * 0.05 + creep * 0.1;
            if ok && bad < best.0 { best = (bad, Park { r, creep, into: if long < 2.0 { r0 } else { r0.max(9.5) } }) }
        }
    }
    best.1
}
// from straight on over to the right by h and straight on again
fn double(p: Vec2, d: Vec2, h: f32, r: f32) -> Vec<Vec2> {
    let most = (1.0 - h.abs() / (2.0 * r)).clamp(-1.0, 1.0).acos();
    let n = (2.0 * most * r / FINE).ceil().max(2.0) as usize;
    let s = right(d) * h.signum();
    (0..=n).map(|k| {
        let w = k as f32 / n as f32 * 2.0;
        let (x, y) = if w <= 1.0 { let t = most * w; (r * t.sin(), r * (1.0 - t.cos())) } else { let t = most * (2.0 - w); (r * (2.0 * most.sin() - t.sin()), h.abs() - r * (1.0 - t.cos())) };
        p + d * x + s * y
    }).collect()
}
// a line with a round corner, its points as far apart as those of a slide
fn bent(a: Vec2, x: Vec2, b: Vec2, r: f32) -> Vec<Vec2> {
    let (d0, d1) = ((x - a).normalize_or(Vec2::X), (b - x).normalize_or(Vec2::X));
    let turn = d0.angle_to(d1);
    let q = (r * (turn.abs() * 0.5).tan()).min(a.distance(x) * 0.98).min(b.distance(x) * 0.98);
    let r = q / (turn.abs() * 0.5).tan().max(1e-3);
    let p0 = x - d0 * q;
    let mid = p0 + right(d0) * (r * turn.signum());
    let mut l = vec![a];
    let n = (turn.abs() * r / FINE).ceil().max(1.0) as usize;
    l.extend((0..=n).map(|k| mid + Vec2::from_angle(turn * k as f32 / n as f32).rotate(p0 - mid)));
    l.push(b);
    even(&l)
}
fn even(l: &[Vec2]) -> Vec<Vec2> {
    let mut o = vec![l[0]];
    let mut left = FINE;
    for w in l.windows(2) {
        let (d, long) = ((w[1] - w[0]).normalize_or_zero(), w[0].distance(w[1]));
        let mut at = left;
        while at < long { o.push(w[0] + d * at); at += FINE }
        left = at - long;
    }
    if o.last().unwrap().distance(*l.last().unwrap()) > 0.05 || o.len() < 2 { o.push(*l.last().unwrap()) }
    o
}
fn on(l: &[Vec2], at: f32) -> (Vec2, Vec2) {
    let x = (at / FINE).clamp(0.0, (l.len() - 1) as f32);
    let k = (x as usize).min(l.len() - 2);
    (l[k].lerp(l[k + 1], x - k as f32), (l[k + 1] - l[k]).normalize_or(Vec2::X))
}
// how much faster to go with somebody ahead: the distance they keep grows with the speed
fn follow(c: &Car, v: f32, gap: f32, ahead: f32) -> f32 {
    let g = (gap - 0.4).max(0.05);
    let want = (GAP - 0.4) + (v * c.gap + v * (v - ahead) / (2.0 * (c.acc * c.brake).sqrt())).max(0.0);
    c.acc * (1.0 - (want / g).powi(2))
}
// to come to a stand there
fn halt(c: &Car, v: f32, way: f32, slow: f32) -> f32 {
    let w = (way - 0.05).max(0.0);
    if slow > 0.0 { return ((slow * slow + 2.0 * c.brake * 0.85 * w).sqrt() - v) / 0.35 }
    // (the last of it softly)
    let (a, soft) = (c.brake * 0.8, c.brake * 0.5);
    ((2.0 * a * w + soft * soft).sqrt() - soft - v) / 0.35
}

// the corners and sides of a vehicle on all its way along a slide
fn hull(s: &Slide, long: f32, wide: f32) -> Vec<Vec2> {
    let mut o = vec![];
    for (l, back) in &s.legs {
        let end = (l.len() - 1) as f32 * FINE;
        let n = (end / 0.7).ceil().max(1.0) as usize;
        for k in 0..=n {
            let (p, d) = on(l, end * k as f32 / n as f32);
            let d = if *back { -d } else { d };
            for x in [0.5 + REAR, 0.55, 0.3, 0.05, REAR - 0.5] { for y in [-0.5, 0.5] { o.push(p + d * (x * long) + right(d) * (y * wide)) } }
        }
    }
    o
}
impl Near {
    fn new(on: (Piece, f32), v: f32) -> Near {
        Near { trail: vec![on], run: 0.0, v, side: 0.0, aim: 0.0, drift: 0.0, off: (Vec2::ZERO, 0.0), ghost: None, next: NONE, go: false, to: f32::MAX, still: 0.0, keep: f32::MAX, slide: None, pass: None, was: Pose::default(), is: Pose { at: Vec2::ZERO, way: Vec2::X }, horn: 0.0, ahead: 0.0, acc: 0.0, steer: 0.0, back: 0.0, struck: 0.0 }
    }
    pub(super) fn piece(&self) -> (Piece, f32) { *self.trail.last().unwrap() }
    pub(super) fn s(&self) -> f32 { self.run - self.piece().1 }
    // where its front is, in the metres of a lane it is on
    pub(super) fn on_lane(&self, l: u32) -> Option<f32> {
        self.trail.iter().rev().find(|p| p.0 == Piece::Lane(l)).map(|p| self.run - p.1).or(self.ghost.filter(|g| g.0 == l).map(|g| self.run - g.1))
    }
}
impl Traffic {
    pub(super) fn near(&self, id: u32) -> &Near { self.cars[id as usize].near.as_ref().unwrap() }
    fn me(&mut self, id: u32) -> &mut Near { self.cars[id as usize].near.as_mut().unwrap() }
    pub(super) fn long_of(&self, p: Piece) -> f32 { match p { Piece::Lane(l) => self.net.lanes[l as usize].long, Piece::Turn(t) => self.net.turns[t as usize].long } }
    fn at_of(&self, p: Piece, s: f32) -> (Vec2, Vec2) { let (a, d) = match p { Piece::Lane(l) => self.net.lane_at(l, s), Piece::Turn(t) => self.net.turn_at(t, s) }; (v2(a), v2(d)) }

    // ---- where one is
    fn pose(&self, id: u32) -> Pose {
        let (p, off) = (self.place(id), self.near(id).off);
        if off == (Vec2::ZERO, 0.0) { return p }
        Pose { at: p.at + off.0, way: Vec2::from_angle(off.1).rotate(p.way) }
    }
    fn place(&self, id: u32) -> Pose {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        if let Some(s) = &n.slide {
            let (l, back) = &s.legs[s.leg];
            let (p, d) = on(l, s.at);
            let d = if *back { -d } else { d };
            return Pose { at: p + d * (c.long * REAR), way: d };
        }
        // both pairs of wheels are on the way it goes
        let on_it = |r: f32| {
            let k = n.trail.iter().rposition(|p| p.1 <= r).unwrap_or(0);
            self.at_of(n.trail[k].0, r - n.trail[k].1)
        };
        let at = |back: f32| {
            let r = n.run - back;
            let (p, d) = on_it(r);
            // (far from the middle of its lane a corner of that line would make it jump)
            let d = if n.side.abs() > 0.5 { [-1.8, -0.9, 0.9, 1.8].iter().fold(d, |d, x| d + on_it(r + x).1).normalize_or(d) } else { d };
            p + right(d) * n.side
        };
        let (f, r) = (at(c.long * 0.18), at(c.long * (0.5 + REAR)));
        let d = (f - r).normalize_or(n.is.way);
        let d = if n.drift != 0.0 { (d + right(d) * (n.drift / n.v.max(1.5)).clamp(-0.4, 0.4) * 0.6).normalize_or(d) } else { d };
        Pose { at: r + d * (c.long * REAR), way: d }
    }

    // ---- which lanes are near
    pub(super) fn warm(&mut self, eyes: &[Vec2]) {
        for l in 0..self.hot.len() as u32 {
            let (m, r) = self.lies[l as usize];
            let d = eyes.iter().map(|e| e.distance(m) - r).fold(f32::MAX, f32::min);
            let c = self.core[l as usize];
            if c != (d < if c { COLD } else { HOT }) { self.core[l as usize] = !c; self.count_node(l) }
        }
        // Whoever comes to a crossing that is near drives by eye before it already: so it takes as many as it can, and nobody has to be fitted in there
        for l in 0..self.hot.len() as u32 {
            let want = self.core[l as usize] || self.meets[self.net.lanes[l as usize].to as usize].iter().any(|k| self.core[*k as usize]);
            if want && !self.hot[l as usize] { self.heat(l) } else if !want && self.hot[l as usize] { self.cool(l) }
        }
    }
    fn count_node(&mut self, l: u32) {
        for n in [self.net.lanes[l as usize].from, self.net.lanes[l as usize].to] {
            self.near_nodes[n as usize] = self.meets[n as usize].iter().any(|k| self.core[*k as usize] || self.hot[*k as usize] && self.net.lanes[*k as usize].to == n);
        }
    }
    // over a crossing far away into a lane where they drive by eye: does it get in there?
    pub(super) fn from_far(&mut self, id: u32, l: u32, to: u32) -> bool {
        let rear = self.on[to as usize].iter().map(|o| self.rear_on(*o, to)).fold(f32::MAX, f32::min);
        if rear < 1.5 || !self.room(id, to, NONE) { return false }
        let c = &self.cars[id as usize];
        let v = self.speed(id, to).min(8.0).min((c.brake * (rear - 1.0)).sqrt());
        self.gone(l, id);
        let go = self.cars[id as usize].go.as_mut().unwrap();
        go.leg += 1;
        go.waited = 0.0;
        self.appear(id, to, 0.0, v);
        let rest = self.rest(id, to);
        let n = self.me(id);
        (n.aim, n.side) = (rest, rest);
        true
    }
    // Those in its queue get their places: who has waited stands behind the others, who is on the way is as far as they can have got
    fn heat(&mut self, l: u32) {
        self.hot[l as usize] = true;
        self.count_node(l);
        let there: Vec<_> = self.queued(l, self.clock).collect();
        let q = std::mem::take(&mut self.lanes[l as usize]);
        self.lanes[l as usize].next = q.next;
        for (id, s, v) in there { self.appear(id, l, s, v) }
        // whoever is in the way of the crossings behind is so for a moment only: nobody sees that from here
    }
    pub(super) fn appear(&mut self, id: u32, l: u32, s: f32, v: f32) {
        // the way behind it, for its hind wheels: straight back
        let n = Near::new((Piece::Lane(l), -s), v);
        self.cars[id as usize].near = Some(Box::new(n));
        self.cars[id as usize].at = At::Near;
        let p = self.pose(id);
        let n = self.me(id);
        (n.was, n.is) = (Pose { at: p.at - p.way * (v * TICK as f32), way: p.way }, p);
        self.live.push(id);
        self.put_on(l, id, s);
    }
    fn put_on(&mut self, l: u32, id: u32, s: f32) {
        let k = self.on[l as usize].iter().position(|o| self.near(*o).on_lane(l).is_some_and(|q| q < s)).unwrap_or(self.on[l as usize].len());
        self.on[l as usize].insert(k, id);
    }
    // back into the queue, as soon as nobody there is in the middle of something
    fn cool(&mut self, l: u32) {
        let mine: Vec<u32> = self.on[l as usize].clone();
        let busy = |n: &Near| n.slide.is_some() || n.pass.is_some() || n.ghost.is_some() || (n.side - n.aim).abs() > 0.05;
        if !self.claims[l as usize].is_empty() || mine.iter().any(|c| busy(self.near(*c))) || self.wants.iter().any(|c| self.beside_now(*c) == l) || self.live.iter().any(|c| self.near(*c).slide.as_ref().is_some_and(|s| s.lane == l)) { return }
        self.hot[l as usize] = false;
        self.count_node(l);
        self.on[l as usize].clear();
        for id in mine {
            let n = self.near(id);
            if n.piece().0 != Piece::Lane(l) { continue } // its front is in a turn already, and goes on by itself
            let s = n.s();
            self.vanish(id);
            let since = self.clock - (s / self.speed(id, l)) as f64;
            self.enter(l, id, since);
        }
    }
    fn beside_now(&self, id: u32) -> u32 { match self.cars[id as usize].at { At::Stands(s) => self.beside(id, s).it, _ => NONE } }
    // it is no longer one of the near ones. What it was given it keeps until it can have cleared the crossing
    pub(super) fn vanish(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let n = c.near.as_ref().unwrap();
        let until = self.clock + (c.long / n.v.max(2.0)) as f64;
        let (trail, ghost) = (n.trail.clone(), n.ghost);
        let on_lane = matches!(n.piece().0, Piece::Lane(_));
        for (p, _) in &trail {
            match p {
                Piece::Lane(l) => self.on[*l as usize].retain(|o| *o != id),
                Piece::Turn(t) => { let node = self.net.turns[*t as usize].node; self.holds[node as usize].iter_mut().filter(|h| h.car == id).for_each(|h| h.until = until) }
            }
        }
        if on_lane { for h in &mut self.holds { h.retain(|h| h.car != id || h.until < f64::MAX) } }
        if let Some((l, _)) = ghost { self.on[l as usize].retain(|o| *o != id) }
        self.drop_claims(id);
        self.live.retain(|o| *o != id);
        self.drives.retain(|_, o| *o != id);
        self.cars[id as usize].near = None;
    }
    // somebody comes out of a queue and wants to use a crossing that is near
    pub(super) fn join(&mut self, id: u32, turn: u32) -> bool {
        let t = self.net.turns[turn as usize].clone();
        let c = &self.cars[id as usize];
        let v = c.pace.min(t.most).min(5.0);
        if self.begs[t.node as usize].is_some_and(|b| b.0 != id && b.2 > self.clock && self.net.crosses_of(turn).iter().any(|x| x.turn == b.1)) { return false }
        // whoever came out of that lane before it has to be out of it altogether
        if self.holds[t.node as usize].iter().any(|h| h.until == f64::MAX && self.net.turns[h.turn as usize].from == t.from && self.rear(h) < GAP) { return false }
        let Some(to) = self.may(id, turn, 0.0, v, 0.0, NONE) else { return false };
        // (not one that would have to wait in the middle: it comes from where nobody sees it)
        if to < f32::MAX { return false }
        if self.begs[t.node as usize].is_some_and(|b| b.0 == id) { self.begs[t.node as usize] = None }
        self.holds[t.node as usize].push(Hold { car: id, turn, to, until: f64::MAX });
        let n = Near { next: turn, go: true, to, ..Near::new((Piece::Turn(turn), 0.0), v) };
        self.cars[id as usize].near = Some(Box::new(n));
        self.cars[id as usize].at = At::Near;
        let p = self.pose(id);
        let n = self.me(id);
        (n.was, n.is) = (p, p);
        self.live.push(id);
        true
    }

    // ---- crossings
    // Where the rear of whoever has a turn is on it
    pub(super) fn rear(&self, h: &Hold) -> f32 {
        if h.until < f64::MAX { return f32::MIN }
        let c = &self.cars[h.car as usize];
        let Some(n) = &c.near else { return f32::MAX };
        n.trail.iter().find(|p| p.0 == Piece::Turn(h.turn)).map_or(f32::MIN, |p| n.run - c.long - p.1)
    }
    // May it take that turn now, and how far? d: from its front to the line. in_: how far it is on it already
    fn may(&self, id: u32, turn: u32, d: f32, v: f32, in_: f32, skip: u32) -> Option<f32> {
        let t = &self.net.turns[turn as usize];
        let c = &self.cars[id as usize];
        let ruled = self.net.rules[t.node as usize] != Rule::Nobody;
        if in_ <= 0.0 && ruled {
            match self.net.shows(t.from, self.clock) {
                Light::Red => return None,
                // on as long as it cannot stop any more
                Light::Amber if v * v / (2.7 * c.brake) < d || v < 1.0 => return None,
                _ => {}
            }
        }
        if !self.room(id, t.to, skip) { return None }
        // something lies in it, and stays: not into the crossing to wait there
        if in_ <= 0.0 && self.walls.iter().any(|w| w.0 == Piece::Turn(turn) && w.1.go.abs() < 0.3 && w.1.side.0 < c.wide * 0.5 && w.1.side.1 > -c.wide * 0.5) { return None }
        // somebody has waited for a long time to get in: they are let in, by whoever can still stop
        if let Some((o, q, until)) = self.begs[t.node as usize] {
            if o != id && until > self.clock && in_ <= 0.0 && self.net.crosses_of(turn).iter().any(|x| x.turn == q) && v * v / (2.0 * c.brake) < d + 0.5 { return None }
        }
        // behind somebody who waits in the middle of the crossing nobody follows: they would wait for each other
        if in_ <= 0.0 && self.holds[t.node as usize].iter().any(|h| h.to < f32::MAX && h.car != id && self.net.turns[h.turn as usize].from == t.from) { return None }
        let begs = self.begs[t.node as usize].is_some_and(|b| b.0 == id && b.2 > self.clock);
        let mut to = f32::MAX;
        let mine = c.pace.min(t.most);
        for x in self.net.crosses_of(turn) {
            let o = &self.net.turns[x.turn as usize];
            // (who comes out of the same lane is before it or behind it, not across)
            if o.from == t.from || x.mine.1 <= in_ - c.long { continue }
            let mut bad = false;
            for h in self.holds[t.node as usize].iter().filter(|h| h.turn == x.turn && h.car != id) {
                bad |= h.to > x.its.0 - 0.1 && self.rear(h) < x.its.1;
            }
            if x.gives && !bad {
                let clear = (d + x.mine.1 + c.long - in_) / ((v + mine) * 0.5).max(1.0) + 0.8;
                bad = self.comes(x.turn, x.its.0, clear, ruled, begs);
            }
            if bad {
                // among those who come towards one: on, as far as one is in nobody's way, to wait there
                if x.gives && t.wait > 0.0 && x.mine.0 > t.wait && in_ <= t.wait { to = t.wait } else { return None }
            }
        }
        Some(to)
    }
    // Is somebody on their way to that turn who would be there within so many seconds? (Whoever can still stop lets in who has begged for it, and those whom
    // nobody sees do so at once)
    fn comes(&self, turn: u32, at: f32, clear: f32, ruled: bool, begs: bool) -> bool {
        let t = &self.net.turns[turn as usize];
        if ruled && self.net.shows(t.from, self.clock) == Light::Red { return false }
        let long = self.net.lanes[t.from as usize].long;
        for o in &self.on[t.from as usize] {
            let n = self.near(*o);
            if n.piece().0 != Piece::Lane(t.from) || n.slide.is_some() { continue }
            if n.next != turn && n.next != NONE { return false } // the first of them goes another way, so the next is a while off
            // (somebody who has stood for a while waits for something else)
            if n.v < 0.4 && n.still > 2.5 { return false }
            if begs && n.v * n.v / (2.0 * self.cars[*o as usize].brake) < long - n.s() { return false }
            let way = long - n.s() + at;
            return way / n.v.max(2.0) < clear;
        }
        // from a lane nobody sees: whoever is due there soon, and does not stand there for want of room
        let q = &self.lanes[t.from as usize];
        !begs && !ruled && !self.hot[t.from as usize] && q.asked && q.next < self.clock + clear as f64 && self.head(t.from).is_some_and(|h| {
            let c = &self.cars[h as usize];
            c.go.as_ref().unwrap().waited < 3.0 && matches!(c.at, At::Queue(_, since) if since + (long / self.speed(h, t.from)) as f64 <= self.clock + clear as f64)
        })
    }
    // is there room for it behind the crossing, however slowly it goes on there?
    pub(super) fn room(&self, id: u32, l: u32, skip: u32) -> bool {
        let c = &self.cars[id as usize];
        let long = self.net.lanes[l as usize].long;
        let coming: f32 = self.holds[self.net.lanes[l as usize].from as usize].iter().filter(|h| h.car != id && self.net.turns[h.turn as usize].to == l && !self.on[l as usize].contains(&h.car) && h.until == f64::MAX).map(|h| self.cars[h.car as usize].long + GAP).sum();
        if !self.hot[l as usize] {
            return coming == 0.0 && self.lanes[l as usize].cars.is_empty() || self.lanes[l as usize].used + coming + c.long + GAP <= long;
        }
        let there = &self.on[l as usize];
        // as far as somebody stands across it or is about to park
        let mut end = self.claims[l as usize].iter().filter(|c| c.0 != id).map(|c| c.1).fold(long, f32::min);
        for o in there {
            let n = self.near(*o);
            if let Some(s) = &n.slide { end = end.min(s.a); continue }
            let g = self.cars[*o as usize].go.as_ref().unwrap();
            if g.leg + 1 == g.way.len() && g.end.it == l && !matches!(g.goal, Stand::Out(_)) { end = end.min((g.end.s - 6.0).max(n.on_lane(l).unwrap_or(0.0)) - self.cars[*o as usize].long) }
        }
        let used: f32 = there.iter().filter(|o| { let n = self.near(**o); n.slide.is_none() && n.on_lane(l).is_some_and(|s| s <= end) }).map(|o| self.cars[*o as usize].long + GAP).sum();
        if used + coming + c.long + 0.8 > end {
            // A lane shorter than itself: only when it is empty, and when it can go on at once, or has waited long enough. And one at a time for both ways of that
            // street, or two of them would stand in each other's way with their tails
            let street = self.net.road(l) as usize & !1;
            let used = |k: u32| !self.on[k as usize].is_empty() || self.holds[self.net.lanes[k as usize].from as usize].iter().any(|h| h.car != id && h.until == f64::MAX && self.net.turns[h.turn as usize].to == k);
            if coming > 0.0 || end < long || self.net.roads[street].clone().chain(self.net.roads[street + 1].clone()).any(used) { return false }
            let Some(go) = &c.go else { return true };
            if go.waited > 25.0 || skip != NONE { return true }
            let Some(next) = go.way.get(go.leg + 2) else { return true };
            return self.net.turns_of(l).filter(|t| self.net.road(self.net.turns[*t as usize].to) == *next).any(|t| self.net.shows(l, self.clock) == Light::Green && self.room(id, self.net.turns[t as usize].to, l)
                && self.holds[self.net.turns[t as usize].node as usize].iter().all(|h| h.car == id));
        }
        // the last one there: far enough in, or going on
        let Some(last) = there.last() else { return true };
        let n = self.near(*last);
        let rear = self.rear_on(*last, l);
        rear > c.long + 1.0 || (n.v > 2.5 && n.slide.is_none() && rear > 0.0)
    }
    // where on a lane it ends for whoever is behind it
    fn rear_on(&self, id: u32, l: u32) -> f32 {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        match &n.slide {
            Some(s) if s.lane == l => s.a,
            _ => n.on_lane(l).map_or(f32::MAX, |s| (s - c.long).min(n.keep)),
        }
    }

    // ---- what is ahead
    // in the lane, beyond s: the rear of the next one that is not beside me, and how fast it goes. But that of nobody I am passing
    pub(super) fn next_on(&self, id: u32, l: u32, s: f32, me: (f32, f32)) -> Option<(f32, f32, u32)> {
        let mut best: Option<(f32, f32, u32)> = None;
        for o in self.on[l as usize].iter().rev().filter(|o| **o != id) {
            let n = self.near(*o);
            let front = if let Some(q) = &n.slide { if q.lane == l { q.b } else { continue } } else { n.on_lane(l).unwrap_or(f32::MIN) };
            if front < s || front == s && *o < id { continue }
            let w = self.cars[*o as usize].wide * 0.5 + 0.2;
            let (a, b) = if n.slide.is_some() || n.ghost.is_some() { (-9.0, 9.0) } else { (n.side.min(n.aim) - w, n.side.max(n.aim) + w) };
            if a > me.1 || b < me.0 { continue }
            let r = self.rear_on(*o, l);
            if best.is_none_or(|x| r < x.0) { best = Some((r, if n.slide.is_some() { 0.0 } else { n.v }, *o)) }
        }
        best
    }
    // from where to where across the lane it has not quite left yet
    fn still_in(&self, id: u32, l: u32, old: u32) -> (f32, f32) {
        let a = &self.net.lanes[l as usize];
        let x = self.near(id).side + if old == a.inner { a.wide } else { -a.wide };
        let w = self.cars[id as usize].wide * 0.5 + 0.1;
        (x - w, x + w)
    }
    // things and pieces of the lane somebody else uses
    fn wall_on(&self, id: u32, l: u32, s: f32, me: (f32, f32)) -> Option<(f32, u32)> {
        let a = self.claims[l as usize].iter().filter(|c| c.0 != id && c.1 > s - 0.2).map(|c| (c.1, NONE));
        let b = self.walls.iter().filter(|w| w.0 == Piece::Lane(l) && w.1.b > s && w.1.side.0 < me.1 + 0.15 && w.1.side.1 > me.0 - 0.15).map(|w| (w.1.a, w.1.id));
        a.chain(b).min_by(|a, b| a.0.total_cmp(&b.0))
    }
    fn pace_of(&self, thing: u32, on: Piece) -> f32 { self.walls.iter().find(|w| w.0 == on && w.1.id == thing).map_or(0.0, |w| w.1.go.max(0.0)) }
    // What is in the way, lane by lane and turn by turn
    fn lay_walls(&mut self) {
        self.walls.clear();
        if self.things.is_empty() { return }
        for t in &self.things {
            let r = t.half.length() + 2.0;
            let hull: Vec<Vec2> = [-1.0, -0.5, 0.0, 0.5, 1.0].iter().flat_map(|x| [-1.0, 0.0, 1.0].map(|y| t.at + t.way * (t.half.x * x) + right(t.way) * (t.half.y * y))).collect();
            let on = |p: Piece, wide: f32, o: &mut Vec<(Piece, Wall)>| {
                let long = self.long_of(p);
                let by = |q: Vec2| match p { Piece::Lane(l) => self.net.lane_by(l, q.into()), Piece::Turn(k) => self.net.turn_by(k, q.into()) };
                if self.at_of(p, by(t.at)).0.distance(t.at) > r + wide { return }
                let (mut a, mut side) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN));
                for h in &hull {
                    let s = by(*h);
                    let (q, d) = self.at_of(p, s);
                    let x = (*h - q).dot(right(d));
                    if (*h - q).dot(d).abs() > 0.6 { continue }
                    a = (a.0.min(s), a.1.max(s));
                    side = (side.0.min(x), side.1.max(x));
                }
                if a.0 > a.1 || side.0 > wide * 0.5 || side.1 < -wide * 0.5 || a.1 <= 0.0 && long > 0.0 { return }
                let d = self.at_of(p, by(t.at)).1;
                o.push((p, Wall { a: a.0 - 0.2, b: a.1 + 0.2, side, go: t.go.dot(d), id: t.id }));
            };
            let mut o = vec![];
            for l in 0..self.hot.len() as u32 {
                if !self.hot[l as usize] || self.lies[l as usize].0.distance(t.at) > self.lies[l as usize].1 + r { continue }
                on(Piece::Lane(l), self.net.lanes[l as usize].wide, &mut o);
            }
            // (a crossing is where its lanes end)
            for l in 0..self.hot.len() as u32 {
                let q = &self.net.lanes[l as usize];
                if self.hot[l as usize] && v2(self.net.lane_at(l, q.long).0).distance(t.at) < 60.0 { for k in q.turns.clone() { on(Piece::Turn(k), 2.4, &mut o) } }
            }
            self.walls.extend(o);
        }
    }
    // How hard to go on the gas or the brake, and how far it may get at the most
    pub(super) fn think(&self, id: u32) -> (f32, f32, u32) {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        let v = n.v;
        if let Some(s) = &n.slide {
            let long = s.ask.unwrap_or((s.legs[s.leg].0.len() - 1) as f32 * FINE) - s.at;
            let last = s.leg + 1 == s.legs.len() && s.then.is_some() && s.ask.is_none();
            // (fast where nothing is in the way: between the road and the yard)
            let most = if s.legs[s.leg].1 { 1.3 } else if s.at > s.free || s.ask.is_some() { 4.0 } else { 2.2 };
            if self.in_the_way(id, n) { return (-4.0, 0.0, NONE) }
            return (((most - v) * 2.0).min(halt(c, v, long, if last { most } else { 0.15 })).clamp(-3.0, c.acc.min(1.0)), long + if last { 1.0 } else { 0.0 }, NONE);
        }
        let go = c.go.as_ref().unwrap();
        let (piece, begin) = n.piece();
        let s = n.run - begin;
        let reach = 14.0 + v * 2.0 + v * v / (2.0 * c.brake);
        let me = (n.side.min(n.aim) - c.wide * 0.5, n.side.max(n.aim) + c.wide * 0.5);
        let pace = self.long_of(piece); // of the piece, metres
        let most = match piece { Piece::Lane(l) => self.net.lanes[l as usize].most, Piece::Turn(t) => self.net.turns[t as usize].most }.min(c.pace);
        let most = if let Some(p) = n.pass { most.min(if p.thing { 2.5 + self.pace_of(p.of, piece) * 1.4 } else { 9.0 }) } else { most };
        let mut a = if v <= most { c.acc * (1.0 - (v / most).powi(4)) } else { ((most - v) * 1.2).max(-2.5) };
        let mut way = f32::MAX;
        let mut why = NONE; // whom it waits for, when that is a thing or somebody on foot
        let see = |gap: f32, ahead: f32, a: &mut f32, way: &mut f32| {
            *a = a.min(follow(c, v, gap, ahead));
            *way = way.min(gap - 0.3);
        };
        let stop = |gap: f32, a: &mut f32, way: &mut f32| { *a = a.min(halt(c, v, gap, 0.0)); *way = way.min(gap) };
        let mut d = pace - s; // to the end of the piece
        let turn = match piece {
            Piece::Lane(l) => {
                if let Some((r, ov, _)) = self.next_on(id, l, s, me) { see(r - s, ov, &mut a, &mut way) }
                if let Some((w, i)) = self.wall_on(id, l, s, me) {
                    if w - s < way { why = i }
                    // behind what stays there it leaves room to swing out
                    let ov = self.pace_of(i, Piece::Lane(l));
                    if i == NONE || ov > 0.3 { see(w - s, ov, &mut a, &mut way) } else { stop(w - s - if n.pass.is_some() { 0.6 } else { ROOM }, &mut a, &mut way) }
                }
                if let Some((g, os)) = n.ghost { if let Some((r, ov, _)) = self.next_on(id, g, n.run - os, self.still_in(id, l, g)) { see(r - (n.run - os), ov, &mut a, &mut way) } }
                // the place where it stops for good
                if go.leg + 1 == go.way.len() && self.net.road(l) == *go.way.last().unwrap() {
                    let e = self.stop_at(id).min(self.held_back(id));
                    if l == go.end.it { stop(e - s, &mut a, &mut way) } else { stop((e - 6.0).max(1.0) - s, &mut a, &mut way) }
                    if matches!(go.goal, Stand::Out(_)) { a = a.max(0.0) }
                }
                if !n.go || n.next == NONE { stop(d, &mut a, &mut way); None } else { Some((n.next, 0.0)) }
            }
            Piece::Turn(t) => { d = 0.0; Some((t, s)) }
        };
        if let Some((t, in_)) = turn {
            let q = &self.net.turns[t as usize];
            if in_ == 0.0 && d < reach { a = a.min(halt(c, v, d, q.most)) }
            if n.to < f32::MAX { stop(d + n.to - in_, &mut a, &mut way) }
            if d < reach {
                for h in &self.holds[q.node as usize] {
                    if h.car == id || self.net.turns[h.turn as usize].from != q.from { continue }
                    let r = self.rear(h);
                    if r == f32::MAX || r == f32::MIN { continue }
                    let front = r + self.cars[h.car as usize].long;
                    if front < in_ || front == in_ && h.car < id { continue }
                    // the same way, or not parted from it yet
                    let part = if h.turn == t { f32::MAX } else { self.net.crosses_of(t).iter().find(|x| x.turn == h.turn).map_or(0.0, |x| x.its.1) };
                    if r < part { see(d + r - in_, self.cars[h.car as usize].near.as_ref().map_or(0.0, |o| o.v), &mut a, &mut way) }
                }
                for (_, w) in self.walls.iter().filter(|w| w.0 == Piece::Turn(t) && w.1.b > in_ && w.1.side.0 < me.1 + 0.15 && w.1.side.1 > me.0 - 0.15) {
                    if d + w.a - in_ < way { why = w.id }
                    see(d + w.a - in_, w.go.max(0.0), &mut a, &mut way);
                }
                let e = d + q.long - in_;
                if e < reach {
                    if self.hot[q.to as usize] {
                        if let Some((r, ov, _)) = self.next_on(id, q.to, -e, (-9.0, 9.0)) { see(e + r, ov, &mut a, &mut way) }
                        if let Some((w, i)) = self.wall_on(id, q.to, -0.5, me) { if e + w < way { why = i } see(e + w, self.pace_of(i, Piece::Lane(q.to)), &mut a, &mut way) }
                    }
                    let l = &self.net.lanes[q.to as usize];
                    stop(e + l.long, &mut a, &mut way);
                    a = a.min(halt(c, v, e, l.most.min(c.pace)));
                }
            }
        }
        // people
        if let Some(gap) = self.somebody(id, reach) {
            if gap < way { why = NONE - 1 }
            a = a.min(halt(c, v, gap - 1.4, 0.0));
            way = way.min(gap - 0.5);
        }
        // (for what is there all of a sudden nobody stops on the spot: it is run into)
        let way = if why != NONE { way.max(v * v / 14.0) } else { way.max(0.0) };
        (a.clamp(-7.0, c.acc), way, why)
    }
    // how far it is to somebody on foot who is on its way, or will be when it gets there
    fn somebody(&self, id: u32, reach: f32) -> Option<f32> {
        if self.bodies.is_empty() { return None }
        let (c, n) = (&self.cars[id as usize], self.near(id));
        let front = n.is.at + n.is.way * (c.long * 0.5);
        let mut near: Vec<&Body> = self.bodies.iter().filter(|b| b.at.distance_squared(front) < (reach + 3.0) * (reach + 3.0) && (b.at - front).dot(n.is.way) > -1.0).collect();
        if near.is_empty() { return None }
        near.truncate(12);
        // along its way, a metre at a time
        let (mut k, mut s) = (n.trail.len() - 1, n.s());
        let mut piece = n.trail[k].0;
        let mut d = 0.0;
        let half = c.wide * 0.5 + 0.45;
        while d < reach {
            let (p, w) = self.at_of(piece, s);
            let p = p + right(w) * n.side;
            let t = d / n.v.max(1.2);
            for b in &near {
                let q = b.at - p;
                if q.dot(w).abs() > 1.2 { continue }
                let (x0, x1) = (q.dot(right(w)), (q + b.go * t.min(4.0)).dot(right(w)));
                // on it now, or on it then
                if x0.abs() < half || x1.abs() < half || x0 * x1 < 0.0 && x1.abs() < half + 1.0 { return Some(d) }
            }
            d += 1.0;
            s += 1.0;
            if s > self.long_of(piece) {
                s -= self.long_of(piece);
                piece = match piece { Piece::Lane(_) if n.next != NONE && n.go => Piece::Turn(n.next), Piece::Turn(t) => Piece::Lane(self.net.turns[t as usize].to), _ => break };
                k += 1;
                if k > n.trail.len() + 1 { break }
            }
        }
        None
    }
    fn in_the_way(&self, id: u32, n: &Near) -> bool {
        let c = &self.cars[id as usize];
        let s = n.slide.as_ref().unwrap();
        let (l, back) = &s.legs[s.leg];
        [0.6, 1.4].iter().any(|m| {
            let (p, d) = on(l, s.at + m);
            let d = if *back { -d } else { d };
            let mid = p + d * (c.long * REAR);
            self.bodies.iter().any(|b| { let q = b.at + b.go * 0.4 - mid; q.dot(d).abs() < c.long * 0.5 + 0.5 && q.dot(right(d)).abs() < c.wide * 0.5 + 0.4 })
        })
    }

    // ---- places beside the road
    pub(super) fn bay_mid(&self, id: u32, b: u32) -> (Vec2, Vec2) {
        let q = &self.net.bays[b as usize];
        if !self.cars[id as usize].two() { return (v2(q.at), v2(q.way)) }
        let o = &self.net.bays[b as usize + 1];
        ((v2(q.at) + v2(o.at)) * 0.5, (v2(o.at) - v2(q.at)).normalize_or(v2(q.way)))
    }
    // the way into a yard: from the lane, round the corner, along the house and behind it
    fn drive_in(&self, lot: u32, long: f32, r: f32) -> (Vec2, Vec2, Vec2, Vec2, f32) {
        let l = &self.city.lots[lot as usize];
        let g = self.net.gate(lot).unwrap();
        let (sn, cs) = l.way.sin_cos();
        let (a, n) = (Vec2::new(cs, sn), Vec2::new(-sn, cs));
        let way = self.folk.drives[lot as usize].unwrap();
        let mid = v2(l.at) + a * way.x;
        let (p, d) = self.net.lane_at(g.it, self.net.lane_by(g.it, (mid + n * (l.half.1 + 4.0)).into()));
        let (p, d) = (v2(p), v2(d));
        // where the two lines meet
        let c = d.perp_dot(n);
        let at = p + d * ((mid - p).perp_dot(n) / if c.abs() < 0.3 { 0.3 } else { c });
        let r = r.min((at.distance(mid + n * l.half.1) - 0.4).max(2.6));
        // (behind the house, or beside it when there is not room enough)
        (at, d, mid - n * (l.half.1 + long.min(way.deep) - long * (0.5 + REAR)), n, r)
    }
    fn into_yard(&self, id: u32, lot: u32) -> (Vec2, Vec2, Vec2, Vec2, f32) { let c = &self.cars[id as usize]; self.drive_in(lot, c.long, round(c.long)) }
    // And out of it again: round the corner nearer to the kerb, as far as there is room, so that its front stays on its own side. -> how far from the middle
    // of the lane it is then, and the way its hind wheels go
    fn drive_out(&self, lot: u32, long: f32, wide: f32, r: f32) -> (f32, Vec<Vec2>) {
        let (x, d, end, _, r) = self.drive_in(lot, long, r);
        let l = &self.net.lanes[self.net.gate(lot).unwrap().it as usize];
        let over = (r * r + (long * (0.5 + REAR)).powi(2)).sqrt() - r + wide * 0.5;
        let off = (over - l.wide * 0.5 - 0.15).min(self.net.half(l.road) - l.u.abs() - wide * 0.5 - 0.15).max(0.0);
        let up = (end - x).normalize_or(right(d));
        let x = x + up * (off / up.dot(right(d)).abs().max(0.5));
        (off * up.dot(right(d)).signum(), bent(end, x, x + d * (r + 0.8), r))
    }
    // is there room on the lane to turn in and to come out again?
    pub(super) fn fits(&self, id: u32, lot: u32) -> bool {
        let Some(g) = self.net.gate(lot) else { return false };
        let (c, long) = (&self.cars[id as usize], self.net.lanes[g.it as usize].long);
        let (x, _, _, _, r) = self.into_yard(id, lot);
        let m = self.net.lane_by(g.it, x.into());
        v2(self.net.lane_at(g.it, m).0).distance(x) < 1.0 && m - r - 0.8 - c.long * (0.5 - REAR) > 0.5 && m + r + 0.9 + c.long * (0.5 + REAR) < long - 0.4
    }
    // long and wide: some of those that can get in there
    fn sizes(&self, lot: u32) -> impl Iterator<Item = (f32, f32)> {
        let way = self.folk.drives[lot as usize];
        [(7.9, 2.42), (5.4, 2.0), (4.8, 1.85), (4.1, 1.72), (1.8, 0.9)].into_iter().filter(move |s| way.is_some_and(|w| w.takes(s.1)))
    }
    // Two yards side by side can share the way in between the houses, and at a corner the ways into two of them can cross: then one at a time
    fn passage(&self, lot: u32) -> u32 { self.shares.get(&lot).copied().unwrap_or(lot) }
    pub(super) fn share(&mut self) {
        let mut all: HashMap<(i32, i32), Vec<(Vec2, u32)>> = HashMap::new();
        let mut lots: Vec<u32> = self.rooms.values().flatten().copied().collect();
        lots.sort();
        for lot in lots {
            let g = self.net.lanes[self.net.gate(lot).unwrap().it as usize].clone();
            let Some((long, wide)) = self.sizes(lot).next() else { continue };
            let (x, d, end, _, r) = self.drive_in(lot, long, round(long));
            let into = bent(x - d * (r + 0.6), x, end, r);
            // (what lies in the lane is seen to there: `needs`)
            for p in into.iter().chain(&self.drive_out(lot, long, wide, round(long)).1).step_by(3).filter(|p| (**p - x).dot(right(d)) > g.wide * 0.5 + 0.3) {
                let m = ((p.x / 3.0).floor() as i32, (p.y / 3.0).floor() as i32);
                for q in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (m.0 + i, m.1 + j))) {
                    for (o, other) in all.get(&q).into_iter().flatten() {
                        let (a, b) = (self.passage(lot), self.passage(*other));
                        if a != b && o.distance_squared(*p) < 2.6 * 2.6 { self.shares.iter_mut().filter(|s| *s.1 == a).for_each(|s| *s.1 = b); self.shares.insert(a, b); }
                    }
                }
                all.entry(m).or_default().push((*p, lot));
            }
        }
    }
    // Whoever parks before the way into a yard is in the way there: those places stay free
    pub(super) fn keep_free(&mut self) {
        // nor where the street bends so much that it would stand in the lane
        for b in 0..self.net.bays.len() {
            let q = &self.net.bays[b];
            let (at, d, l) = (v2(q.at), v2(q.way), q.lane);
            let inner = [-1.0f32, 0.0, 1.0].iter().any(|x| { let c = at + d * (x * 2.5) - right(d) * 1.0; let (p, w) = self.net.lane_at(l, self.net.lane_by(l, c.into())); (c - v2(p)).dot(right(v2(w))) < 1.4 });
            // and where two streets meet nobody runs into those who stand round the corner when they pull out
            let out = (at - right(d) * 0.6 + d * 0.8, d, Vec2::new(6.2, 1.7));
            let m = cell(at);
            let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (m.0 + i, m.1 + j))).filter_map(|c| self.bays.get(&c)).flatten();
            let corner = || near.filter(|o| { let o = &self.net.bays[**o as usize]; o.lane != l }).any(|o| { let k = &self.net.bays[*o as usize]; self.taken[*o as usize] != KEPT && v2(k.at).distance_squared(at) < 144.0 && deep(out, (v2(k.at), v2(k.way), Vec2::new(2.95, 1.05))) > 0.0 });
            // (or, at a bend, into the one behind when they go back first)
            let bend = b > 0 && self.net.bays[b - 1].lane == l && self.taken[b - 1] != KEPT && v2(self.net.bays[b - 1].way).dot(d) < 0.99;
            if inner || bend || corner() { self.taken[b] = KEPT }
        }
        let yards: Vec<u32> = self.rooms.values().flatten().copied().collect();
        for lot in yards {
            let along = |l: Vec<Vec2>| Slide { legs: vec![(l, false)], leg: 0, at: 0.0, lane: 0, a: 0.0, b: 0.0, ask: None, free: f32::MAX, then: None };
            let x = self.drive_in(lot, 1.8, 2.4).0;
            let mut all: Vec<Vec2> = vec![];
            for (long, wide) in self.sizes(lot) {
                let r = round(long);
                let (x, d, end, _, r) = self.drive_in(lot, long, r);
                let (off, mut out) = self.drive_out(lot, long, wide, r);
                // (once it is out it is over in the middle of its lane only a little later)
                let last = out[out.len() - 1];
                let mut left = off.abs();
                for k in 1..=30 { left -= left.min(1.0) * 0.13; out.push(last + d * (k as f32 * 0.5) - right(d) * (off - left * off.signum())) }
                for l in [bent(x - d * (r + 0.6), x, end, r), even(&out)] { all.extend(hull(&along(l), long, wide + 0.5)) }
            }
            let m = cell(x);
            for i in -1..=1 {
                for j in -1..=1 {
                    for b in self.bays.get(&(m.0 + i, m.1 + j)).into_iter().flatten() {
                        let q = &self.net.bays[*b as usize];
                        let (at, d) = (v2(q.at), v2(q.way));
                        if all.iter().any(|h| (*h - at).dot(d).abs() < 2.5 && (*h - at).dot(right(d)).abs() < 1.05) { self.taken[*b as usize] = KEPT }
                    }
                }
            }
        }
    }
    // where on the lane its front is when it begins to turn in
    fn stop_at(&self, id: u32) -> f32 {
        let c = &self.cars[id as usize];
        let go = c.go.as_ref().unwrap();
        match go.goal {
            Stand::Bay(_) => go.end.s + if c.forward() { -run_in(c) } else { run(c) } + c.long * 0.5,
            Stand::Yard(l) => { let (x, _, _, _, r) = self.into_yard(id, l); self.net.lane_by(go.end.it, x.into()) - r - 0.6 + c.long * (0.5 + REAR) }
            Stand::Out(_) => go.end.s + 50.0,
        }
    }
    // is somebody else on the way into that yard? Behind those who go in there too it can follow
    pub(super) fn taken_way(&self, id: u32) -> bool {
        let c = &self.cars[id as usize];
        let Stand::Yard(l) = c.go.as_ref().unwrap().goal else { return false };
        self.drives.get(&self.passage(l)).filter(|o| **o != id).map(|o| &self.cars[*o as usize]).is_some_and(|o| {
            let far = o.near.as_ref().and_then(|n| n.slide.as_ref()).filter(|s| s.then.is_none() && s.at > s.free).map_or(0.0, |s| s.at - o.long * (0.5 - REAR));
            o.go.as_ref().unwrap().goal != Stand::Yard(l) || far - c.long * (0.5 + REAR) < 5.0
        })
    }
    // somebody else is in the way into that yard: whoever wants to get in lets them out first
    fn held_back(&self, id: u32) -> f32 {
        let go = self.cars[id as usize].go.as_ref().unwrap();
        let Stand::Yard(l) = go.goal else { return f32::MAX };
        match self.drives.get(&self.passage(l)) { 
            Some(o) if *o != id => self.cars[*o as usize].near.as_ref().and_then(|n| n.slide.as_ref()).filter(|s| s.lane == go.end.it).map_or(f32::MAX, |s| s.a - 1.8),
            _ => f32::MAX,
        }
    }
    // The pieces of the other lanes of that street it needs while its front swings out
    fn swings(&self, id: u32, s: &Slide) -> Vec<(u32, f32, f32)> {
        let c = &self.cars[id as usize];
        let hull = hull(s, c.long, c.wide);
        let street = self.net.road(s.lane) & !1;
        let mut o = vec![];
        for k in self.net.roads[street as usize].clone().chain(self.net.roads[street as usize + 1].clone()).filter(|k| *k != s.lane) {
            if let Some(m) = self.across_lane(&hull, k) { o.push((k, m.0 - 0.7, m.1 + 0.7)) }
        }
        o
    }
    // from where to where on a lane those points lie
    fn across_lane(&self, hull: &[Vec2], k: u32) -> Option<(f32, f32)> {
        let mut m = (f32::MAX, f32::MIN);
        for h in hull {
            let at = self.net.lane_by(k, (*h).into());
            let (p, d) = self.net.lane_at(k, at);
            if (*h - v2(p)).dot(right(v2(d))).abs() < self.net.lanes[k as usize].wide * 0.5 - 0.02 && (*h - v2(p)).dot(v2(d)).abs() < 1.0 { m = (m.0.min(at), m.1.max(at)) }
        }
        (m.0 <= m.1).then_some(m)
    }
    // would it scrape along somebody who stands there?
    fn touches(&self, id: u32, s: &Slide) -> bool {
        let (long, wide) = (self.cars[id as usize].long, self.cars[id as usize].wide);
        let mid = on(&s.legs[0].0, 3.0).0;
        let m = cell(mid);
        let mut near: Vec<Box2> = vec![];
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
            for b in self.bays.get(&(m.0 + i, m.1 + j)).into_iter().flatten() {
                let o = self.taken[*b as usize];
                if o >= self.cars.len() as u32 || o == id || self.cars[o as usize].at != At::Stands(Stand::Bay(*b)) { continue }
                let (at, way) = self.bay_mid(o, *b);
                if at.distance(mid) < 26.0 { near.push((at, way, Vec2::new(self.cars[o as usize].long, self.cars[o as usize].wide) * 0.5)) }
            }
        }
        !near.is_empty() && s.legs.iter().any(|(l, back)| (0..l.len()).any(|k| {
            let (p, d) = on(l, k as f32 * FINE);
            let d = if *back { -d } else { d };
            near.iter().any(|b| deep((p + d * (long * REAR), d, Vec2::new(long, wide) * 0.5), *b) > 0.0)
        }))
    }
    // over to the kerb or into the yard, as soon as it is in nobody's way
    fn into_place(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let go = c.go.as_ref().unwrap();
        let (l, s, long) = (go.end.it, self.near(id).s(), c.long);
        let mut slide = match go.goal {
            Stand::Bay(b) => {
                let (m, d) = self.bay_mid(id, b);
                let hind = m - d * (long * REAR);
                if c.forward() {
                    let from = hind - d * run_in(c) - right(d) * SIDE;
                    Slide { legs: vec![(even(&double(from, d, SIDE, c.park.into)), false)], leg: 0, at: 0.0, lane: l, a: s - long, b: go.end.s + long * 0.5 + 0.5, ask: None, free: f32::MAX, then: None }
                } else {
                    // back as far as there is room, then on to the middle
                    let mut q = double(hind - d * c.park.creep, d, -SIDE, c.park.r);
                    q.reverse();
                    Slide { legs: if c.park.creep < 0.06 { vec![(even(&q), true)] } else { vec![(even(&q), true), (even(&[hind - d * c.park.creep, hind]), false)] }, leg: 0, at: 0.0, lane: l, a: (go.end.s - long * 0.5 - 0.8).min(s - long), b: s, ask: None, free: f32::MAX, then: None }
                }
            }
            Stand::Yard(lot) => {
                let (x, d, end, _, r) = self.into_yard(id, lot);
                let way = bent(x - d * (r + 0.6), x, end, r);
                let edge = self.net.lanes[l as usize].wide * 0.5 + 0.4 + long * (0.5 - REAR);
                let free = way.iter().position(|p| (*p - x).dot(right(d)).abs() > edge).unwrap_or(way.len()) as f32 * FINE;
                Slide { legs: vec![(way, false)], leg: 0, at: 0.0, lane: l, a: s - long - 0.3, b: s + 2.0, ask: None, free, then: None }
            }
            Stand::Out(_) => return,
        };
        if self.cars[id as usize].go.as_ref().unwrap().needs.is_none() {
            if matches!(self.cars[id as usize].go.as_ref().unwrap().goal, Stand::Bay(_)) && self.touches(id, &slide) { return self.elsewhere(id, l) }
            let (others, own) = (self.swings(id, &slide), self.across_lane(&hull(&slide, long, self.cars[id as usize].wide), l));
            slide.b = slide.b.max(own.map_or(0.0, |o| o.1 + 0.3));
            self.cars[id as usize].go.as_mut().unwrap().needs = Some(others);
            self.me(id).ahead = slide.b;
        }
        slide.b = self.near(id).ahead;
        // (nor into somebody who stands there just ahead)
        let free = self.on[l as usize].iter().all(|o| *o == id || self.near(*o).on_lane(l).is_none_or(|q| q < s) || self.rear_on(*o, l) > slide.b);
        if !free || !self.given(id) {
            // no use: somewhere else then
            if self.near(id).still > 22.0 { self.elsewhere(id, l) }
            return;
        }
        if let Stand::Yard(lot) = self.cars[id as usize].go.as_ref().unwrap().goal { let k = self.passage(lot); self.drives.insert(k, id); }
        let was = self.near(id).is;
        let n = self.me(id);
        n.slide = Some(slide);
        n.keep = f32::MAX;
        n.v = n.v.min(0.3);
        self.smooth(id, was);
    }
    fn round_the_block(&mut self, id: u32, l: u32) {
        self.drop_claims(id);
        self.cars[id as usize].go.as_mut().unwrap().needs = None;
        let n = self.me(id);
        (n.keep, n.still) = (f32::MAX, 0.0);
        self.another_way(id, l);
    }
    // another place to stand, farther on
    fn elsewhere(&mut self, id: u32, l: u32) {
        let go = self.cars[id as usize].go.as_ref().unwrap();
        let (old, lot) = (go.goal, go.trip.to);
        let Some(new) = self.find(id, lot, false) else { return };
        let end = self.beside(id, new);
        if end.it == l && end.s < self.near(id).s() + 14.0 { return }
        self.leave(id, old);
        self.take(id, new);
        self.drop_claims(id);
        self.count.gave_up += 1;
        let road = self.net.road(l);
        let go = self.cars[id as usize].go.as_mut().unwrap();
        (go.goal, go.end, go.needs, go.waited) = (new, end, None, 0.0);
        self.me(id).keep = f32::MAX;
        if end.it != l { self.cars[id as usize].go.as_mut().unwrap().way = vec![road]; self.cars[id as usize].go.as_mut().unwrap().leg = 0; self.another_way(id, l) }
    }
    // from where it was, however it goes on
    pub(super) fn smooth(&mut self, id: u32, was: Pose) {
        let p = self.place(id);
        self.me(id).off = (was.at - p.at, p.way.angle_to(was.way));
    }
    // `more`: farther back first, and round in tighter bends
    fn out_of_place(&self, id: u32, s: Stand, more: (f32, f32)) -> Option<Slide> {
        let c = &self.cars[id as usize];
        let (creep, r) = (c.park.creep + more.0, (c.park.r * more.1).max(c.park.r.min(4.4)));
        let at = self.beside(id, s);
        Some(match s {
            Stand::Bay(b) => {
                let (m, d) = self.bay_mid(id, b);
                let to = at.s + along(r) - creep + c.long * 0.5;
                let hind = m - d * (c.long * REAR);
                let out = (even(&double(hind - d * creep, d, -SIDE, r)), false);
                Slide { legs: if creep < 0.06 { vec![out] } else { vec![(even(&[hind, hind - d * creep]), true), out] }, leg: 0, at: 0.0, lane: at.it, a: at.s - c.long * 0.5 - 0.5, b: to, ask: None, free: f32::MAX, then: Some((at.it, to)) }
            }
            Stand::Yard(lot) => {
                let (x, _, end, _, r) = self.into_yard(id, lot);
                let mid = self.net.lane_by(at.it, x.into());
                let to = mid + r + 0.8 + c.long * (0.5 + REAR);
                Slide { legs: vec![(self.drive_out(lot, c.long, c.wide, round(c.long)).1, false)], leg: 0, at: 0.0, lane: at.it, a: mid - c.wide - 1.0, b: to, ask: Some((end.distance(x) - r - self.net.lanes[at.it as usize].wide * 0.5 - KERB - c.long * (0.5 + REAR)).max(0.0)), free: f32::MAX, then: Some((at.it, to)) }
            }
            Stand::Out(_) => return None,
        })
    }
    // may somebody use that piece of the lane across? behind it nobody who would have to brake hard, nobody in it
    fn clear(&self, id: u32, l: u32, a: f32, b: f32) -> bool {
        self.on[l as usize].iter().filter(|o| **o != id).all(|o| {
            let n = self.near(*o);
            let (front, rear) = (match &n.slide { Some(s) => s.b, None => n.on_lane(l).unwrap_or(f32::MIN) }, self.rear_on(*o, l));
            rear > b + 0.5 || front < a - 1.0 - n.v * 1.2 - n.v * n.v / (2.0 * self.cars[*o as usize].brake * 0.8)
        }) && self.claims[l as usize].iter().all(|c| c.0 == id || c.1 > b || c.2 < a) && self.walls.iter().all(|w| w.0 != Piece::Lane(l) || w.1.a > b || w.1.b < a)
            // nobody comes round the corner into it
            && self.holds[self.net.lanes[l as usize].from as usize].iter().all(|h| h.car == id || self.net.turns[h.turn as usize].to != l || self.on[l as usize].contains(&h.car) || a > 26.0 || self.on[l as usize].iter().any(|o| *o != id && self.near(*o).on_lane(l).is_some_and(|s| s > 0.0 && s < a)))
    }
    // Those at the kerb who want to go: when there is a gap, or somebody lets them
    fn leaving(&mut self) {
        let l = std::mem::take(&mut self.wants);
        for id in l {
            let At::Stands(here) = self.cars[id as usize].at else { continue };
            let at = self.beside(id, here);
            if !self.hot[at.it as usize] { self.pull_out(id); continue }
            if let Stand::Out(n) = here {
                // in from out of the city, at the end of the road
                if self.clear(id, at.it, -1.0, self.cars[id as usize].long + 1.0) { self.leave(id, Stand::Out(n)); self.appear(id, at.it, 1.0, 3.0) } else { self.wants.push(id) }
                continue;
            }
            if (self.ticks + id) % 5 != 0 { self.wants.push(id); continue }
            let mut slide = self.out_of_place(id, here, (0.0, 1.0)).unwrap();
            if let Stand::Yard(lot) = here {
                // One at a time, and those first who want to get in. After a while only those who cannot stop any more before the piece it needs
                let k = self.passage(lot);
                let waited = { let g = self.cars[id as usize].go.as_mut().unwrap(); g.waited += 0.5; g.waited };
                let comes = |o: &u32| self.cars[*o as usize].go.as_ref().is_some_and(|g| matches!(g.goal, Stand::Yard(q) if self.passage(q) == k) && g.leg + 1 == g.way.len()) && {
                    let n = self.near(*o);
                    let from = if waited > 25.0 { slide.a - 2.5 - n.v * 0.5 - n.v * n.v / (2.0 * self.cars[*o as usize].brake * 0.7) } else { at.s - 40.0 };
                    n.on_lane(at.it).is_some_and(|s| s > from)
                };
                if self.drives.contains_key(&k) || self.on[at.it as usize].iter().any(comes) { self.wants.push(id); continue }
                self.drives.insert(k, id);
            } else {
                // if it would scrape along somebody that way, another one; if there is none, it waits for them to go
                if self.touches(id, &slide) {
                    let other = [(0.4, 1.0), (0.0, 0.7), (0.4, 0.7), (0.8, 0.7), (0.0, 0.5), (0.4, 0.5), (0.8, 0.5), (0.0, 0.25), (0.4, 0.25), (0.8, 0.25), (1.2, 0.25)].into_iter().filter_map(|m| self.out_of_place(id, here, m)).find(|s| !self.touches(id, s));
                    let wait = &mut self.cars[id as usize].go.as_mut().unwrap().waited;
                    *wait += 0.5;
                    match other { Some(o) => slide = o, None if *wait < 60.0 => { self.wants.push(id); continue } _ => {} }
                }
                let mut need = self.swings(id, &slide);
                need.push((at.it, slide.a, slide.b));
                self.cars[id as usize].go.as_mut().unwrap().needs = Some(need);
                if !self.given(id) { self.wants.push(id); continue }
                slide.ask = None;
            }
            let (s, on) = (slide.b, slide.ask.is_none());
            self.leave(id, here);
            let n = Near { slide: Some(slide), ..Near::new((Piece::Lane(at.it), -s), 0.0) };
                let c = &mut self.cars[id as usize];
            c.near = Some(Box::new(n));
            c.at = At::Near;
            c.go.as_mut().unwrap().waited = 0.0;
            let lies = self.cars[id as usize].lies.take();
            if let Some(p) = lies { self.smooth(id, p) }
            let p = self.pose(id);
            let n = self.me(id);
            (n.was, n.is) = (p, p);
            self.live.push(id);
            if on { self.put_on(at.it, id, s) }
        }
    }
    // from the edge of the road into it
    fn out_into(&mut self, id: u32) {
        let s = self.near(id).slide.clone().unwrap();
        if self.cars[id as usize].go.as_ref().unwrap().needs.is_none() {
            let mut need = self.swings(id, &s);
            need.push((s.lane, s.a, s.b));
            self.cars[id as usize].go.as_mut().unwrap().needs = Some(need);
        }
        if !self.given(id) { return }
        self.me(id).slide.as_mut().unwrap().ask = None;
        self.put_on(s.lane, id, s.b);
    }
    // Those pieces of lanes, all of them or none. It blinks while it waits, and after a while whoever can still stop lets it
    fn given(&mut self, id: u32) -> bool {
        let l = self.cars[id as usize].go.as_mut().unwrap().needs.take().unwrap();
        let ok = self.ask(id, &l);
        if !ok { self.cars[id as usize].go.as_mut().unwrap().needs = Some(l) }
        ok
    }
    fn ask(&mut self, id: u32, l: &[(u32, f32, f32)]) -> bool {
        if l.iter().all(|n| self.clear(id, n.0, n.1, n.2)) {
            self.drop_claims(id);
            l.iter().for_each(|n| self.claims[n.0 as usize].push((id, n.1, n.2)));
            self.cars[id as usize].go.as_mut().unwrap().waited = 0.0;
            return true;
        }
        let w = &mut self.cars[id as usize].go.as_mut().unwrap().waited;
        *w += 0.5;
        let w = *w;
        let has = l.iter().any(|n| self.claims[n.0 as usize].iter().any(|c| c.0 == id));
        if w > 6.0 && !has && l.iter().all(|n| self.may_claim(id, n.0, n.1, n.2)) { l.iter().for_each(|n| self.claims[n.0 as usize].push((id, n.1, n.2))) }
        // (not for ever: it may be itself what those wait for who are in its way)
        if w > 30.0 && has { self.drop_claims(id); self.cars[id as usize].go.as_mut().unwrap().waited = -6.0 }
        false
    }
    fn drop_claims(&mut self, id: u32) { self.claims.iter_mut().filter(|c| !c.is_empty()).for_each(|c| c.retain(|c| c.0 != id)) }
    // nobody would have to brake hard for it, and nobody else has asked for that piece
    fn may_claim(&self, id: u32, l: u32, a: f32, b: f32) -> bool {
        self.claims[l as usize].iter().all(|c| c.0 == id || c.1 > b || c.2 < a) && self.on[l as usize].iter().filter(|o| **o != id).all(|o| {
            let n = self.near(*o);
            let s = match &n.slide { Some(s) => s.b, None => n.on_lane(l).unwrap_or(f32::MIN) };
            s > a || s < a - 0.5 - n.v * n.v / (2.0 * self.cars[*o as usize].brake) - n.v * 0.5
        })
    }

    // ---- a step
    pub(super) fn tick(&mut self) {
        let now = self.clock;
        self.holds.iter_mut().filter(|h| !h.is_empty()).for_each(|h| h.retain(|h| h.until > now));
        self.lay_walls();
        self.leaving();
        let ids = self.live.clone();
        for id in &ids { if self.cars[*id as usize].near.is_some() { self.decide(*id) } }
        let a: Vec<(f32, f32, u32)> = ids.iter().map(|id| if self.cars[*id as usize].near.is_some() { self.think(*id) } else { (0.0, 0.0, NONE) }).collect();
        for (id, a) in ids.iter().zip(a) { if self.cars[*id as usize].near.is_some() { self.drive(*id, a) } }
    }
    fn hoot(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let n = c.near.as_ref().unwrap();
        if n.horn > 0.0 || c.make == Make::Handcart { return }
        let (at, wait) = (n.is.at, 5.0 + 14.0 * c.calm);
        self.me(id).horn = wait;
        self.news.push(News::Horn { car: self.folk.owned[id as usize].id, at });
    }
    fn decide(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let n = c.near.as_ref().unwrap();
        if let Some(s) = &n.slide {
            if s.ask.is_some_and(|a| a - s.at < 0.4) && (self.ticks + id) % 5 == 0 { self.out_into(id) }
            return;
        }
        let go = c.go.as_ref().unwrap();
        let (piece, _) = n.piece();
        let (s, v, long) = (n.s(), n.v, c.long);
        let l = match piece {
            Piece::Turn(t) => {
                // in the middle of a crossing: may it go on now?
                if n.to < f32::MAX && s > n.to - 9.0 {
                    if let Some(to) = self.may(id, t, 0.0, v, s.max(0.01), NONE) {
                        self.me(id).to = to;
                        let node = self.net.turns[t as usize].node;
                        self.holds[node as usize].iter_mut().filter(|h| h.car == id && h.turn == t).for_each(|h| h.to = to);
                    }
                }
                return;
            }
            Piece::Lane(l) => l,
        };
        let lane = self.net.lanes[l as usize].clone();
        let d = lane.long - s;
        // ---- half in another lane, and no farther: back again
        if let (true, Some((g, os))) = (n.still > 8.0, n.ghost) {
            if (n.side - n.aim).abs() > lane.wide * 0.35 && !self.on[l as usize].iter().any(|o| *o != id && self.near(*o).ghost.is_some_and(|x| x.0 == g)) {
                let rest = self.rest(id, g);
                let old = self.net.lanes[l as usize].wide * if g == lane.inner { 1.0 } else { -1.0 };
                let n = self.me(id);
                *n.trail.last_mut().unwrap() = (Piece::Lane(g), os);
                (n.side, n.aim, n.next, n.still) = (n.side + old, rest, NONE, 0.0);
                n.ghost = Some((l, n.run - s));
                return;
            }
        }
        // ---- the last road: over to the kerb, and into the place there
        if go.leg + 1 == go.way.len() {
            if l == go.end.it {
                let e = self.stop_at(id);
                let (goal, place, forward, passing) = (go.goal, go.end.s, c.forward(), n.pass.is_some());
                if let Stand::Out(_) = goal { return self.overtake(id, l, s, d) }
                if e - s > 1.0 || passing {
                    // something lies there before its place
                    self.overtake(id, l, s, e - s);
                    if self.near(id).pass.is_some() { return }
                    // (too near to swing in again before it: past it, and round the block)
                    if self.near(id).still > 20.0 && self.wall_on(id, l, s, (-1.0, 1.0)).is_some_and(|w| w.1 != NONE && w.0 < s + ROOM + 1.0) { return self.round_the_block(id, l) }
                }
                if e - s < 30.0 && !forward && matches!(goal, Stand::Bay(_)) { self.me(id).keep = place - long * 0.5 - 1.0 }
                if e - s < 0.35 && self.near(id).v < 0.4 {
                    let a = place - long * 0.5 - 0.8;
                    // somebody may have stopped too near behind it
                    let ok = forward || matches!(goal, Stand::Yard(_)) || self.on[l as usize].iter().all(|o| *o == id || { let f = self.near(*o); let q = f.on_lane(l).unwrap_or(f32::MIN); q > s || q < a + 0.3 });
                    if ok && (self.ticks + id) % 5 == 0 && !self.taken_way(id) { self.into_place(id) }
                    // (whoever comes out of there may be waiting for those behind it: round the block then)
                    if self.cars[id as usize].near.as_ref().is_some_and(|n| n.slide.is_none() && n.still > 45.0) { self.round_the_block(id, l) }
                }
            } else {
                self.change(id, go.end.it);
                // (the gate can be too near to the crossing to get over there)
                if self.near(id).still > 15.0 { self.round_the_block(id, l) } else if self.near(id).still > 5.0 { self.elsewhere(id, l) }
            }
            return;
        }
        // ---- the turn it wants, from the lane it is in
        let to = go.way[go.leg + 1];
        let turn = self.turn_for(id, l);
        let waited = go.waited;
        let (granted, still) = (n.go, n.still);
        match turn {
            None => {
                let other = self.net.roads[lane.road as usize].clone().find(|k| self.net.turns_of(*k).any(|t| self.net.road(self.net.turns[t as usize].to) == to));
                if granted { self.take_back(id, lane.to) }
                self.me(id).next = NONE;
                match other { Some(o) if !(d < 13.0 && (still > 4.0 || d < 1.0)) => { let o = if o > l { l + 1 } else { l - 1 }; self.change(id, o) } _ => self.another_way(id, l) }
                return;
            }
            Some(t) => {
                if granted && self.near(id).next != t { self.take_back(id, lane.to) }
                self.me(id).next = t;
            }
        }
        let (t, granted) = (turn.unwrap(), self.near(id).go);
        if self.near(id).ghost.is_some() && self.near(id).side.abs() > 1.6 { return }
        // ---- may it?
        let c = &self.cars[id as usize];
        if granted {
            // not if it can still stop, and the light has changed or something else holds it up
            let red = self.net.rules[lane.to as usize] != Rule::Nobody && self.net.shows(l, self.clock) != Light::Green;
            if red && (d > v * v / (2.7 * c.brake) + 0.2 || v < 0.5) || d > 0.3 && still > 3.0 {
                self.take_back(id, lane.to);
            }
        } else if d < v * v / (2.0 * c.brake * 0.7) + v * 1.2 + 4.0 {
            let ahead = self.on[l as usize].iter().filter(|o| **o != id).all(|o| { let n = self.near(*o); n.on_lane(l).is_none_or(|q| q < s) || n.piece().0 != Piece::Lane(l) || n.go });
            if ahead {
                if let Some(to) = self.may(id, t, d, v, 0.0, NONE) {
                    self.holds[lane.to as usize].push(Hold { car: id, turn: t, to, until: f64::MAX });
                    if self.begs[lane.to as usize].is_some_and(|b| b.0 == id) { self.begs[lane.to as usize] = None }
                    let n = self.me(id);
                    (n.go, n.to) = (true, to);
                } else if d < 2.5 {
                    let red = self.net.rules[lane.to as usize] != Rule::Nobody && self.net.shows(l, self.clock) != Light::Green;
                    let go = self.cars[id as usize].go.as_mut().unwrap();
                    go.waited += TICK as f32 * if red { 0.35 } else { 1.0 };
                    let w = go.waited;
                    if w > 24.0 && !red && self.begs[lane.to as usize].is_none_or(|b| b.2 + 5.0 < self.clock) && self.room(id, self.net.turns[t as usize].to, NONE) { self.begs[lane.to as usize] = Some((id, t, self.clock + 14.0)) }
                    if w > 45.0 && waited <= 45.0 || w > 90.0 && (w / 12.0) as u32 != (waited / 12.0) as u32 { self.another_way(id, l) }
                }
            }
        }
        // ---- round somebody slow
        self.overtake(id, l, s, d);
    }

    // the turn into the next road of its way: into the lane from where it goes on best
    fn turn_for(&self, id: u32, l: u32) -> Option<u32> {
        let go = self.cars[id as usize].go.as_ref().unwrap();
        let to = *go.way.get(go.leg + 1)?;
        self.net.turns_of(l).filter(|t| self.net.road(self.net.turns[*t as usize].to) == to).min_by_key(|t| self.wrong(go, go.leg + 1, self.net.turns[*t as usize].to))
    }
    // it was given its turn, and does not take it
    fn take_back(&mut self, id: u32, node: u32) {
        if self.begs[node as usize].is_some_and(|b| b.0 == id) { self.begs[node as usize] = None }
        let n = self.me(id);
        (n.go, n.to) = (false, f32::MAX);
        let l = match n.piece().0 { Piece::Lane(l) => l, _ => return };
        let net = self.net.clone();
        self.holds[node as usize].retain(|h| h.car != id || net.turns[h.turn as usize].from != l);
    }
    // where across its lane it drives when nothing is in the way: bicycles near the edge
    fn rest(&self, id: u32, l: u32) -> f32 {
        let wide = self.net.lanes[l as usize].wide;
        if self.cars[id as usize].go.as_ref().is_some_and(|g| g.leg + 1 == g.way.len()) { return 0.0 }
        if self.cars[id as usize].make.sort().pull == Pull::Pedals && wide > 2.7 { wide * 0.5 - 0.55 } else { 0.0 }
    }
    // ---- to one side
    // into the lane beside it, if there is room now
    fn change(&mut self, id: u32, to: u32) {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        let Piece::Lane(l) = n.piece().0 else { return };
        if n.ghost.is_some() || n.pass.is_some() || n.go || !self.hot[to as usize] || n.s() < c.long || self.long_of(n.piece().0) - n.s() < 13.0 { return }
        let (a, b) = (&self.net.lanes[l as usize], &self.net.lanes[to as usize]);
        let s = n.s() * b.long / a.long;
        if s > b.long - 1.0 || n.v < 0.3 && b.long - s < 2.0 { return }
        let (v, long, brake) = (n.v, c.long, c.brake);
        let ok = self.on[to as usize].iter().all(|o| {
            let (m, k) = (self.near(*o), &self.cars[*o as usize]);
            let (front, rear) = (match &m.slide { Some(q) => q.b, None => m.on_lane(to).unwrap_or(f32::MIN) }, self.rear_on(*o, to));
            rear > s + 1.5 + 0.4 * v + ((v - m.v).max(0.0) * v / brake) || front < s - long - 1.5 - 0.3 * m.v - (m.v - v).max(0.0) * m.v / k.brake
        }) && self.wall_on(id, to, s - long, (-2.0, 2.0)).is_none_or(|w| w.0 > s + 8.0 + v * v / (2.0 * brake));
        if !ok { return }
        // (room to get past whoever is ahead of it where it is now)
        if self.next_on(id, l, n.s(), (-9.0, 9.0)).is_some_and(|o| o.0 - n.s() < 7.0 + v * 0.6) { return }
        let shift = b.wide * if to == a.inner { 1.0 } else { -1.0 };
        // (it leaves the way it came: what it was given behind it is free)
        self.holds[a.from as usize].retain(|h| h.car != id);
        let rest = self.rest(id, to);
        let n = self.me(id);
        let begin = n.run - s;
        let old = n.piece().1;
        n.ghost = Some((l, old));
        *n.trail.last_mut().unwrap() = (Piece::Lane(to), begin);
        n.trail.drain(..n.trail.len() - 1);
        (n.side, n.aim, n.next) = (n.side + shift, rest, NONE);
        self.count.changed += 1;
        self.put_on(to, id, s);
    }
    // the same place on the lane that comes towards it
    fn across(&self, l: u32, o: u32, s: f32) -> f32 {
        let (a, b) = (&self.net.lanes[l as usize], &self.net.lanes[o as usize]);
        let v = a.v.0 + (a.v.1 - a.v.0) * s / a.long;
        (v - b.v.0) / (b.v.1 - b.v.0) * b.long
    }
    fn overtake(&mut self, id: u32, l: u32, s: f32, d: f32) {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        let lane = &self.net.lanes[l as usize];
        if let Some(p) = n.pass {
            // back again behind it, or behind whatever has stopped there
            let of = &self.cars[p.of.min(self.cars.len() as u32 - 1) as usize];
            let (front, moving) = if p.thing { (self.walls.iter().find(|w| w.0 == Piece::Lane(l) && w.1.id == p.of).map_or(p.far, |w| w.1.b), false) } else { match of.near.as_ref().and_then(|o| o.on_lane(l).map(|f| (f, o.slide.is_none()))) { Some(f) => f, None => (f32::MIN, false) } };
            let (long, side) = (c.long, n.side);
            let rear = s - long;
            let mut p = p;
            p.stuck += TICK as f32;
            // (or the other one has gone on without it)
            let ahead = rear > front + 2.2;
            let behind = !p.thing && moving && of.near.as_ref().is_some_and(|o| o.on_lane(l).unwrap_or(0.0) - of.long > s + 1.0);
            let rest = self.rest(id, l);
            if ahead || behind || front == f32::MIN { self.me(id).aim = rest }
            let n = self.me(id);
            n.pass = Some(p);
            if n.aim == rest && (side - rest).abs() < 0.12 {
                n.pass = None;
                n.side = rest;
                if p.claim != NONE { self.claims[p.claim as usize].retain(|c| c.0 != id) }
            } else if p.claim != NONE {
                // what lies behind it is free again
                let b = self.across(l, p.claim, rear - 0.5);
                self.claims[p.claim as usize].iter_mut().filter(|c| c.0 == id).for_each(|c| c.2 = c.2.min(b));
            }
            return;
        }
        let rest = self.rest(id, l);
        if n.go || (n.side - rest).abs() > 0.05 || n.ghost.is_some() || s < c.long || d < 16.0 { return }
        // who is it that is slower?
        let me = (rest - c.wide * 0.5, rest + c.wide * 0.5);
        let ahead = self.next_on(id, l, s, me);
        let wall = self.wall_on(id, l, s, me);
        let pace = c.pace.min(lane.most);
        let (rear, front, ov, mid, wide, of, thing) = match (ahead, wall) {
            (a, Some(w)) if w.1 != NONE && a.is_none_or(|a| a.0 > w.0) => {
                // only after a look at it, unless it is known to stay
                if w.0 - s > 14.0 || n.still < 2.0 + 5.0 * c.calm && self.pace_of(w.1, Piece::Lane(l)) < 0.3 { return }
                let w = &self.walls.iter().find(|x| x.0 == Piece::Lane(l) && x.1.id == w.1).unwrap().1;
                if w.go < -0.3 || w.go > pace * 0.6 { return }
                // too near to it: back first, as far as whoever is behind leaves room
                let near = ROOM - 0.5 - (w.a - s);
                if w.go.abs() < 0.3 && near > 0.5 {
                    let behind = self.on[l as usize].iter().filter(|o| **o != id).filter_map(|o| self.near(*o).on_lane(l)).filter(|f| *f < s).fold(0.0, f32::max);
                    let by = near.min(s - c.long - behind - 0.7);
                    if by > 1.0 { self.me(id).back = by; return }
                    if near > 3.5 { return }
                }
                (w.a, w.b, w.go.max(0.0), (w.side.0 + w.side.1) * 0.5, w.side.1 - w.side.0, w.id, true)
            }
            (Some((r, ov, o)), _) => {
                let (oc, on) = (&self.cars[o as usize], self.near(o));
                if r - s > 8.0 + pace * 1.5 || ov < 0.7 || oc.pace > pace * 0.7 || on.slide.is_some() || on.keep < f32::MAX || on.pass.is_some() || on.ghost.is_some() { return }
                (r, r + oc.long, ov.max(oc.pace), on.side, oc.wide, o, false)
            }
            _ => return,
        };
        // on a wide road by the other lane of its own
        if !thing || lane.inner != NONE {
            for o in [lane.inner, lane.outer] {
                if o != NONE && (thing || o == lane.inner) && d > 45.0 { let k = o; return self.change(id, k) }
            }
        }
        // else as far to the left as it takes
        let need = mid - (wide + c.wide) * 0.5 - 0.38;
        let stays = need - c.wide * 0.5 >= -lane.wide * 0.5 - 0.02;
        let long = c.long;
        let fast = if thing { 2.5 + ov * 1.4 } else { pace.min(9.0) };
        let takes = ((rear - s).max(0.0) + (front - rear) + long + 5.0) / (fast - ov).max(0.4) + 2.0;
        let far = if thing && ov < 0.3 { front + long + 4.0 } else { s + fast * takes };
        if far > lane.long - 8.0 || far > s + d - 3.0 || takes > 16.0 { return }
        // room to come back into: before the one that is ahead of the slow one
        if self.next_on(id, l, front + 0.5, me).is_some_and(|o| o.2 != of && o.0 + o.1 * takes * 0.8 < far + 3.0) { return }
        let mut claim = NONE;
        if !stays {
            let o = lane.other;
            if o == NONE || !self.hot[o as usize] { return }
            let (a, b) = (self.across(l, o, far + 1.0), self.across(l, o, s - long - 0.5));
            let come = self.net.lanes[o as usize].most.min(12.0) * takes + 8.0;
            // (after a while whoever can still stop lets it, as at a crossing)
            let let_in = thing && n.still > 12.0 + 12.0 * c.calm;
            let free = a > 0.5 && self.on[o as usize].iter().all(|k| {
                let k_ = self.near(*k);
                let f = match &k_.slide { Some(q) => q.b, None => k_.on_lane(o).unwrap_or(f32::MIN) };
                self.rear_on(*k, o) > b || f < a - if let_in { 1.0 + k_.v * 0.5 + k_.v * k_.v / (2.0 * self.cars[*k as usize].brake) } else { (k_.v.max(1.5) * takes + 6.0).min(come) }
            }) && self.claims[o as usize].iter().all(|c| c.1 > b || c.2 < a) && self.walls.iter().all(|w| w.0 != Piece::Lane(o) || w.1.a > b || w.1.b < a || thing && w.1.id == of && w.1.side.0 > lane_side(need, lane.wide, c.wide))
                && (let_in && a > 14.0 || a > come.min(40.0) || self.holds[self.net.lanes[o as usize].from as usize].iter().all(|h| self.net.turns[h.turn as usize].to != o || self.on[o as usize].contains(&h.car)));
            if !free { return }
            self.claims[o as usize].push((id, a, b));
            claim = o;
        }
        let n = self.me(id);
        n.aim = need;
        n.pass = Some(Pass { of, thing, far: front, claim, stuck: 0.0 });
        self.count.passed += 1;
    }

    // ---- moving
    fn drive(&mut self, id: u32, (a, way, why): (f32, f32, u32)) {
        const DT: f32 = TICK as f32;
        let side = match self.cars[id as usize].near.as_ref().unwrap().slide.as_ref().map(|s| (s.lane, s.legs.last().unwrap().0.last().copied().unwrap())) {
            Some((l, end)) => { let (p, d) = self.net.lane_at(l, self.net.lane_by(l, end.into())); (end - v2(p)).dot(right(v2(d))) }
            None => 0.0,
        };
        let c = &mut self.cars[id as usize];
        let n = c.near.as_mut().unwrap();
        n.was = n.is;
        if n.off != (Vec2::ZERO, 0.0) {
            let k = (1.0 - n.v * DT * 0.5).max(0.0);
            n.off = if n.off.0.length() < 0.005 && n.off.1.abs() < 0.002 { (Vec2::ZERO, 0.0) } else { (n.off.0 * k, n.off.1 * k) };
        }
        let v = n.v;
        n.v = (n.v + a * DT).clamp(0.0, 60.0);
        let by = (n.v * DT).min(way.max(0.0));
        n.v = by / DT;
        if n.v < 0.02 { n.v = 0.0 }
        n.acc = (n.v - v) / DT;
        n.still = if n.v < 0.15 { n.still + DT } else { 0.0 };
        n.horn -= DT;
        c.rolled = (c.rolled + by) % 1000.0;
        let cross = why != NONE && n.still > 1.5 + 6.0 * c.calm;
        if let Some(s) = &mut n.slide {
            s.at += by;
            let free = s.at > s.free && s.a < f32::MAX;
            if free { (s.a, s.b) = (f32::MAX, f32::MAX) }
            let lane = s.lane;
            let end = (s.legs[s.leg].0.len() - 1) as f32 * FINE;
            if s.at >= end - 0.03 {
                if s.leg + 1 < s.legs.len() { s.leg += 1; s.at = 0.0; n.v = 0.0 } else {
                    let then = s.then;
                    let lane = s.lane;
                    if let Some((l, f)) = then {
                        n.slide = None;
                        // beside the middle of the lane, and over to it while it drives on
                        n.side = side;
                        n.trail = vec![(Piece::Lane(l), n.run - f)];
                        let was = n.is;
                        let rest = self.rest(id, l);
                        self.me(id).aim = rest;
                        self.smooth(id, was);
                        self.drop_claims(id);
                        self.drives.retain(|_, o| *o != id);
                        if l != lane { self.on[lane as usize].retain(|o| *o != id); self.put_on(l, id, f) }
                    } else {
                        self.vanish(id);
                        return self.arrived(id);
                    }
                }
            }
            if free { self.off_the_road(id, lane) }
            return self.is_there(id, by);
        }
        if n.back > 0.0 {
            let by = n.back.min(0.9 * DT);
            (n.back, n.run, n.v, n.still) = (n.back - by, n.run - by, 0.0, 0.0);
            return self.is_there(id, 0.0);
        }
        n.run += by;
        // sideways only while it moves
        let want = (n.aim - n.side).clamp(-1.0, 1.0) * (n.v * (0.32 + 0.25 * (1.0 - n.v / 4.0).max(0.0))).min(1.25);
        n.drift += (want - n.drift).clamp(-1.6 * DT, 1.6 * DT);
        if n.aim == n.side || n.v == 0.0 { n.drift = 0.0 }
        let step = n.drift * DT;
        n.side = if (n.aim - n.side).abs() <= step.abs().max(0.004) { n.aim } else { n.side + step };
        if n.ghost.is_some() && ((n.side - n.aim).abs() < 1.0 || !matches!(n.piece().0, Piece::Lane(_))) { let g = n.ghost.take().unwrap().0; self.on[g as usize].retain(|o| *o != id) }
        if cross { self.hoot(id) }
        // from one piece to the next
        loop {
            let n = self.near(id);
            let (piece, begin) = n.piece();
            let long = self.long_of(piece);
            if n.run - begin < long { break }
            match piece {
                Piece::Lane(l) => {
                    let out = matches!(self.cars[id as usize].go.as_ref().unwrap().goal, Stand::Out(_));
                    if !n.go {
                        if out && self.cars[id as usize].go.as_ref().unwrap().end.it == l { self.vanish(id); return self.arrived(id) }
                        let n = self.me(id);
                        n.run = begin + long - 0.01;
                        break;
                    }
                    if self.net.rules[self.net.lanes[l as usize].to as usize] != Rule::Nobody && self.net.shows(l, self.clock) == Light::Red { self.count.red += 1 }
                    let n = self.me(id);
                    let t = n.next;
                    n.trail.push((Piece::Turn(t), begin + long));
                }
                Piece::Turn(t) => {
                    let to = self.net.turns[t as usize].to;
                    let over = n.run - begin - long;
                    let go = self.cars[id as usize].go.as_mut().unwrap();
                    go.leg += 1;
                    go.waited = 0.0;
                    if !self.hot[to as usize] {
                        self.vanish(id);
                        self.holds[self.net.turns[t as usize].node as usize].iter_mut().filter(|h| h.car == id).for_each(|h| h.until = h.until.min(self.clock + 6.0));
                        let since = self.clock - (over / self.speed(id, to)) as f64;
                        return self.enter(to, id, since);
                    }
                    let n = self.me(id);
                    n.trail.push((Piece::Lane(to), begin + long));
                    (n.go, n.next, n.to) = (false, NONE, f32::MAX);
                    let rest = self.rest(id, to);
                    self.me(id).aim = rest;
                    self.put_on(to, id, over);
                }
            }
        }
        // what lies behind it is free
        let c = self.cars[id as usize].long;
        while self.near(id).trail.len() > 1 && self.near(id).run - c - 0.2 > self.near(id).trail[1].1 {
            let (p, _) = self.me(id).trail.remove(0);
            match p {
                Piece::Lane(l) => self.on[l as usize].retain(|o| *o != id),
                Piece::Turn(t) => { let node = self.net.turns[t as usize].node; self.holds[node as usize].retain(|h| h.car != id || h.turn != t) }
            }
        }
        let n = self.me(id);
        if n.run > 4000.0 { let by = n.run; n.run = 0.0; n.trail.iter_mut().for_each(|p| p.1 -= by); if let Some(g) = &mut n.ghost { g.1 -= by } }
        self.is_there(id, by);
    }
    fn is_there(&mut self, id: u32, by: f32) {
        let (p, long) = (self.pose(id), self.cars[id as usize].long);
        let n = self.me(id);
        n.is = p;
        // the wheels stand as it has turned
        if by > 0.02 { n.steer += ((long * 0.6 * n.was.way.angle_to(p.way) / by).atan().clamp(-0.6, 0.6) - n.steer) * 0.3 }
    }

    // it is in the way of nobody there any more
    fn off_the_road(&mut self, id: u32, lane: u32) {
        self.on[lane as usize].retain(|o| *o != id);
        self.drop_claims(id);
        let old = std::mem::take(&mut self.me(id).trail);
        for (p, _) in &old {
            match p {
                Piece::Lane(l) => self.on[*l as usize].retain(|o| *o != id),
                Piece::Turn(t) => { let node = self.net.turns[*t as usize].node; self.holds[node as usize].retain(|h| h.car != id) }
            }
        }
        self.me(id).trail = vec![*old.last().unwrap()];
    }

    // ---- for whoever looks
    // where a vehicle that stands has its place
    pub(super) fn standing(&self, id: u32, s: Stand) -> Option<Pose> {
        match s {
            Stand::Bay(b) => { let (at, way) = self.bay_mid(id, b); Some(self.cars[id as usize].lies.unwrap_or(Pose { at, way })) }
            Stand::Yard(l) => { let (_, _, end, n, _) = self.into_yard(id, l); Some(Pose { at: end - n * (self.cars[id as usize].long * REAR), way: -n }) }
            Stand::Out(_) => None,
        }
    }
    pub fn poses(&self, eye: Vec2, far: f32) -> Vec<(u32, Pose, f32, bool)> {
        // (which, where, how fast, whether it is on the road)
        let mut o: Vec<(u32, Pose, f32, bool)> = self.live.iter().map(|id| { let n = self.near(*id); (*id, n.is, n.v, true) }).filter(|p| p.1.at.distance(eye) < far).collect();
        let (a, b) = (cell(eye - far), cell(eye + far));
        for i in a.0..=b.0 {
            for j in a.1..=b.1 {
                for k in self.bays.get(&(i, j)).into_iter().flatten() {
                    let id = self.taken[*k as usize];
                    if id >= self.cars.len() as u32 || self.cars[id as usize].at != At::Stands(Stand::Bay(*k)) { continue }
                    let p = self.standing(id, Stand::Bay(*k)).unwrap();
                    if p.at.distance(eye) < far { o.push((id, p, 0.0, false)) }
                }
            }
        }
        o
    }
    // so much of the last step has gone by, 0 to 1
    pub fn part(&self) -> f32 { (self.rest / TICK) as f32 }
    pub fn turns_way(&self, id: u32) -> Option<Way> { self.cars[id as usize].near.as_ref().filter(|n| n.next != NONE).map(|n| self.net.turns[n.next as usize].way) }
}
fn lane_side(need: f32, wide: f32, mine: f32) -> f32 { -(need.abs() - wide) - mine * 0.5 }
impl Traffic {
    // what somebody waits for who wants to get out of a place or into one
    pub fn waits(&self, id: u32) -> String {
        let Some(g) = &self.cars[id as usize].go else { return String::new() };
        format!("{} waits {:?} {:?} {:?}: ", id, g.waited, g.goal, if let Stand::Yard(l) = g.goal { self.drives.get(&self.passage(l)).map(|o| self.tells(*o) + " // " + &self.cars[*o as usize].go.as_ref().map_or(String::new(), |g| format!("{:?} {:?}", g.needs, g.needs.iter().flatten().map(|k| (self.clear(*o, k.0, k.1, k.2), self.may_claim(*o, k.0, k.1, k.2))).collect::<Vec<_>>()))) } else { None }) + &g.needs.iter().flatten().map(|k| format!("lane {} {:.0}..{:.0} clear {} may {} holds {:?} there {:?} claims {:?}; ", k.0, k.1, k.2, self.clear(id, k.0, k.1, k.2), self.may_claim(id, k.0, k.1, k.2), self.holds[self.net.lanes[k.0 as usize].from as usize],
            self.on[k.0 as usize].iter().map(|o| (*o, self.near(*o).on_lane(k.0), self.rear_on(*o, k.0))).collect::<Vec<_>>(), self.claims[k.0 as usize])).collect::<String>()
    }
    pub fn claimers(&self, id: u32) -> String {
        let Some(n) = &self.cars[id as usize].near else { return String::new() };
        let Piece::Lane(l) = n.piece().0 else { return String::new() };
        self.claims[l as usize].iter().map(|c| self.waits(c.0)).collect()
    }
    pub fn first(&self, id: u32) -> bool { let Some(n) = &self.cars[id as usize].near else { return true }; match n.piece().0 { Piece::Lane(l) => self.on[l as usize].iter().filter(|o| **o != id).all(|o| self.near(*o).on_lane(l).unwrap_or(0.0) < n.s()), _ => true } }
    pub fn has_ahead(&self, id: u32) -> bool { let Some(n) = &self.cars[id as usize].near else { return false }; let Piece::Lane(l) = n.piece().0 else { return false }; self.next_on(id, l, n.s(), (n.side - 0.8, n.side + 0.8)).is_some_and(|a| a.0 - n.s() < 4.0) }
    pub fn why_not(&self, id: u32) -> String {
        let Some(n) = &self.cars[id as usize].near else { return String::new() };
        let (t, in_) = match n.piece().0 { Piece::Turn(t) => (t, n.s()), _ => (n.next, 0.0) };
        let mut o = String::new();
        if let Piece::Lane(l) = n.piece().0 {
            let me = (n.side.min(n.aim) - self.cars[id as usize].wide * 0.5, n.side.max(n.aim) + self.cars[id as usize].wide * 0.5);
            if let Some(a) = self.next_on(id, l, n.s(), me) { o += &format!("<ahead {:.1} m: {} {}>", a.0 - n.s(), a.2, self.tells(a.2).chars().take(140).collect::<String>()) }
            if let Some((g, os)) = n.ghost { o += &format!("<ghost in {g} at {:.1}>", n.run - os); if let Some(a) = self.next_on(id, g, n.run - os, self.still_in(id, l, g)) { o += &format!("<ahead there {:.1} m: {} {}>", a.0 - (n.run - os), a.2, self.tells(a.2).chars().take(140).collect::<String>()) } }
        }
        if t == NONE { return o }
        let q = &self.net.turns[t as usize];
        o += &format!("turn {t} {:?} to lane {} of {:.0} m, {:?} {:?}, room {}: ", q.way, q.to, self.net.lanes[q.to as usize].long, self.net.rules[q.node as usize], self.net.shows(q.from, self.clock), self.room(id, q.to, NONE));
        for o_ in self.on[q.to as usize].iter().rev().take(2) { o += &format!("[last there: {} {}]", o_, self.tells(*o_).chars().take(110).collect::<String>()) }
        for x in self.net.crosses_of(t) {
            for h in self.holds[q.node as usize].iter().filter(|h| h.turn == x.turn && h.car != id && h.to > x.its.0 - 0.1 && self.rear(h) < x.its.1) { o += &format!("held by {} {} its {:?} rear {:.1}; ", h.car, self.tells(h.car).chars().take(150).collect::<String>(), x.its, self.rear(h)) }
            if x.gives && self.comes(x.turn, x.its.0, 5.0, self.net.rules[q.node as usize] != Rule::Nobody, false) { o += &format!("gives way to turn {} from {}; ", x.turn, self.net.turns[x.turn as usize].from) }
        }
        o + &format!(" in {in_:.1}")
    }
    // for whoever looks for a mistake: what it is doing, in words
    pub fn tells(&self, id: u32) -> String {
        let c = &self.cars[id as usize];
        let Some(n) = &c.near else { return format!("{:?}", c.at) };
        format!("on {:?} at {:.1} of {:.1}, v {:.1}, side {:.1}, next {} given {} so far {:.0}, slide {}, pass {:?}, go {:?}", n.piece().0, n.s(), self.long_of(n.piece().0), n.v, n.side, n.next as i32, n.go, n.to.min(999.0), n.slide.is_some(), n.pass, c.go.as_ref().map(|g| (g.leg, g.way.len(), g.goal, g.waited)))
            + &if let (Some(g), Piece::Lane(l)) = (&c.go, n.piece().0) { format!(" goal at {:.1}, needs {:?} {:?}, claims {:?}", if g.leg + 1 == g.way.len() { self.stop_at(id) } else { -1.0 }, g.needs, g.needs.as_ref().map(|q| q.iter().map(|k| self.on[k.0 as usize].iter().map(|o| (*o, self.near(*o).on_lane(k.0), self.rear_on(*o, k.0))).collect::<Vec<_>>()).collect::<Vec<_>>()), self.claims[l as usize]) } else { String::new() }
    }
}
