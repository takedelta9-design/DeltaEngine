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
struct Slide {
    legs: Vec<(Vec<Vec2>, bool)>, // where the hind wheels go, a quarter of a metre from point to point; true: backwards
    leg: usize,
    at: f32,
    lane: u32,    // it is in the way of others there, from .. to
    a: f32,
    b: f32,
    ask: Option<f32>,         // out of a yard: at the edge of the road it waits, so far along, until it is given the road
    then: Option<(u32, f32)>, // the lane it goes on in, and where its front is on it; or it stays where it is
}
// round something slow or in the way
#[derive(Clone, Copy, Debug)]
struct Pass { of: u32, thing: bool, far: f32, claim: u32, stuck: f32 } // far: where on the lane that ends. claim: the lane it uses for it, or NONE
pub struct Near {
    trail: Vec<(Piece, f32)>, // what it is on, its front last, and where each piece begins in the metres it has run
    run: f32,
    v: f32,
    side: f32, // to the right of the middle of its lane
    aim: f32,
    drift: f32,
    off: (Vec2, f32), // what is left of a difference between where it was and where it should be: worked off while it moves
    ghost: Option<(u32, f32)>, // the lane it is still partly in while it changes
    next: u32,  // the turn it wants
    go: bool,   // and has been given
    to: f32,    // so far for now
    still: f32, // seconds
    keep: f32,  // whoever is behind it stays behind this place of the lane
    slide: Option<Slide>,
    pass: Option<Pass>,
    was: Pose,
    is: Pose,
    horn: f32,
    wish: u32,  // the lane it wants to be in, or NONE
}
const FINE: f32 = 0.25;
const REAR: f32 = 0.30; // from its middle to its hind wheels, as part of its length
const KERB: f32 = 2.9; // from the lane to the edge of the pavement, where one waits who comes out of a yard
const KEPT: u32 = u32::MAX - 1; // a place at the kerb where nobody may stand
const SIDE: f32 = 2.65; // from the middle of the lane to the middle of a place at the kerb

fn round(c: &Car) -> f32 { if c.long < 2.0 { 2.4 } else if c.long < 5.0 { 4.4 } else if c.long < 6.0 { 5.2 } else { 6.6 } }
// so far it goes back first to get out from between two others, and too far back to get in
fn creep(c: &Car) -> f32 { (BAY - (c.long + 5.0) * 0.5 - 0.15).clamp(0.3, 0.9) }
// how far along it moves while it gets over to the kerb
pub fn run(c: &Car) -> f32 { let r = round(c); (4.0 * r * SIDE - SIDE * SIDE).sqrt() }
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
    fn piece(&self) -> (Piece, f32) { *self.trail.last().unwrap() }
    fn s(&self) -> f32 { self.run - self.piece().1 }
    // where its front is, in the metres of a lane it is on
    fn on_lane(&self, l: u32) -> Option<f32> {
        self.trail.iter().rev().find(|p| p.0 == Piece::Lane(l)).map(|p| self.run - p.1).or(self.ghost.filter(|g| g.0 == l).map(|g| self.run - g.1))
    }
}
impl Traffic {
    fn near(&self, id: u32) -> &Near { self.cars[id as usize].near.as_ref().unwrap() }
    fn me(&mut self, id: u32) -> &mut Near { self.cars[id as usize].near.as_mut().unwrap() }
    fn long_of(&self, p: Piece) -> f32 { match p { Piece::Lane(l) => self.net.lanes[l as usize].long, Piece::Turn(t) => self.net.turns[t as usize].long } }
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
        let at = |back: f32| {
            let r = n.run - back;
            let k = n.trail.iter().rposition(|p| p.1 <= r).unwrap_or(0);
            let (p, d) = self.at_of(n.trail[k].0, r - n.trail[k].1);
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
            if !self.hot[l as usize] && d < HOT { self.heat(l) } else if self.hot[l as usize] && d > COLD { self.cool(l) }
        }
    }
    fn count_node(&mut self, l: u32) {
        for n in [self.net.lanes[l as usize].from, self.net.lanes[l as usize].to] {
            self.near_nodes[n as usize] = self.net.lanes.iter().enumerate().any(|(k, q)| (q.from == n || q.to == n) && self.hot[k]);
        }
    }
    // Those in its queue get their places: who has waited stands behind the others, who is on the way is as far as they can have got
    fn heat(&mut self, l: u32) {
        self.hot[l as usize] = true;
        self.count_node(l);
        let q = std::mem::take(&mut self.lanes[l as usize]);
        self.lanes[l as usize].next = q.next;
        let mut room = self.net.lanes[l as usize].long;
        for id in q.cars {
            let At::Queue(_, since) = self.cars[id as usize].at else { continue };
            let v = self.speed(id, l);
            let far = (self.clock - since).max(0.0) as f32 * v;
            let s = far.min(room);
            let long = self.cars[id as usize].long;
            let c = &self.cars[id as usize];
            let v = (v * 0.8).min((c.brake * (self.net.lanes[l as usize].long - s).max(0.0)).sqrt());
            self.appear(id, l, s, if far < room { v } else { 0.0 });
            room = s - long - GAP;
        }
        // whoever is in the way of the crossings behind is so for a moment only: nobody sees that from here
    }
    fn appear(&mut self, id: u32, l: u32, s: f32, v: f32) {
        // the way behind it, for its hind wheels: straight back
        let mut n = Near { trail: vec![(Piece::Lane(l), -s)], run: 0.0, v, side: 0.0, aim: 0.0, drift: 0.0, off: (Vec2::ZERO, 0.0), ghost: None, next: NONE, go: false, to: f32::MAX, still: 0.0, keep: f32::MAX, slide: None, pass: None, was: Pose::default(), is: Pose::default(), horn: 0.0, wish: NONE };
        n.is.way = Vec2::X;
        self.cars[id as usize].near = Some(Box::new(n));
        self.cars[id as usize].at = At::Near;
        let p = self.pose(id);
        let n = self.me(id);
        (n.was, n.is) = (p, p);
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
        let busy = |n: &Near| n.slide.is_some() || n.pass.is_some() || n.ghost.is_some() || n.side.abs() > 0.05;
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
    fn vanish(&mut self, id: u32) {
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
        let Some(to) = self.may(id, turn, 0.0, v, 0.0, NONE) else { return false };
        // (not one that would have to wait in the middle: it comes from where nobody sees it)
        if to < f32::MAX { return false }
        self.holds[t.node as usize].push(Hold { car: id, turn, to, until: f64::MAX });
        let n = Near { trail: vec![(Piece::Turn(turn), 0.0)], run: 0.0, v, side: 0.0, aim: 0.0, drift: 0.0, off: (Vec2::ZERO, 0.0), ghost: None, next: turn, go: true, to, still: 0.0, keep: f32::MAX, slide: None, pass: None, was: Pose::default(), is: Pose { at: Vec2::ZERO, way: Vec2::X }, horn: 0.0, wish: NONE };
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
    fn rear(&self, h: &Hold) -> f32 {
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
                Light::Amber if v * v / (2.0 * c.brake) < d || v < 1.0 => return None,
                _ => {}
            }
        }
        if !self.room(id, t.to, skip) { return None }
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
                bad = self.comes(x.turn, x.its.0, clear, ruled);
            }
            if bad {
                // among those who come towards one: on, as far as one is in nobody's way, to wait there
                if x.gives && t.wait > 0.0 && x.mine.0 > t.wait && in_ <= t.wait { to = t.wait } else { return None }
            }
        }
        if to < f32::MAX && in_ <= 0.0 && self.holds[t.node as usize].iter().any(|h| h.turn == turn && h.car != id && h.to < f32::MAX) { return None }
        Some(to)
    }
    // is somebody on their way to that turn who would be there within so many seconds?
    fn comes(&self, turn: u32, at: f32, clear: f32, ruled: bool) -> bool {
        let t = &self.net.turns[turn as usize];
        if ruled && self.net.shows(t.from, self.clock) == Light::Red { return false }
        let long = self.net.lanes[t.from as usize].long;
        for o in &self.on[t.from as usize] {
            let n = self.near(*o);
            if n.piece().0 != Piece::Lane(t.from) || n.slide.is_some() { continue }
            if n.next != turn && n.next != NONE { return false } // the first of them goes another way, so the next is a while off
            // (somebody who has stood for a while waits for something else)
            if n.v < 0.4 && n.still > 2.5 { return false }
            let way = long - n.s() + at;
            return way / n.v.max(2.0) < clear;
        }
        // from a lane nobody sees: whoever is due there soon
        !self.hot[t.from as usize] && self.lanes[t.from as usize].asked && self.lanes[t.from as usize].next < self.clock + clear as f64 && self.head(t.from).is_some_and(|h| matches!(self.cars[h as usize].at, At::Queue(_, since) if since + (long / self.speed(h, t.from)) as f64 <= self.clock + clear as f64)) && !ruled
    }
    // is there room for it behind the crossing, however slowly it goes on there?
    fn room(&self, id: u32, l: u32, skip: u32) -> bool {
        let c = &self.cars[id as usize];
        let long = self.net.lanes[l as usize].long;
        let coming: f32 = self.holds[self.net.lanes[l as usize].from as usize].iter().filter(|h| h.car != id && self.net.turns[h.turn as usize].to == l && !self.on[l as usize].contains(&h.car) && h.until == f64::MAX).map(|h| self.cars[h.car as usize].long + GAP).sum();
        if !self.hot[l as usize] {
            return coming == 0.0 && self.lanes[l as usize].cars.is_empty() || self.lanes[l as usize].used + coming + c.long + GAP <= long;
        }
        let there = &self.on[l as usize];
        let used: f32 = there.iter().map(|o| self.cars[*o as usize].long + GAP).sum();
        if used + coming + c.long + 0.8 > long {
            // a lane shorter than itself: only when it is empty, and when it can go on at once, or has waited long enough
            if !there.is_empty() || coming > 0.0 { return false }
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
    fn next_on(&self, id: u32, l: u32, s: f32, me: (f32, f32)) -> Option<(f32, f32, u32)> {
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
    // things and pieces of the lane somebody else uses
    fn wall_on(&self, id: u32, l: u32, s: f32, me: (f32, f32)) -> Option<(f32, u32)> {
        let a = self.claims[l as usize].iter().filter(|c| c.0 != id && c.1 > s - 0.2).map(|c| (c.1, NONE));
        let b = self.walls.iter().filter(|w| w.0 == l && w.1.b > s && w.1.side.0 < me.1 && w.1.side.1 > me.0).map(|w| (w.1.a, w.1.id));
        a.chain(b).min_by(|a, b| a.0.total_cmp(&b.0))
    }
    // How hard to go on the gas or the brake, and how far it may get at the most
    fn think(&self, id: u32) -> (f32, f32, u32) {
        let (c, n) = (&self.cars[id as usize], self.near(id));
        let v = n.v;
        if let Some(s) = &n.slide {
            let long = s.ask.unwrap_or((s.legs[s.leg].0.len() - 1) as f32 * FINE) - s.at;
            let last = s.leg + 1 == s.legs.len() && s.then.is_some() && s.ask.is_none();
            let most = if s.legs[s.leg].1 { 1.3 } else { 2.2 };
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
        let most = if n.pass.is_some() { most.min(9.0) } else { most };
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
                if let Some((w, i)) = self.wall_on(id, l, s, me) { if w - s < way { why = i } see(w - s, 0.0, &mut a, &mut way) }
                if let Some((g, os)) = n.ghost { if let Some((r, ov, _)) = self.next_on(id, g, n.run - os, (-9.0, 9.0)) { see(r - (n.run - os), ov, &mut a, &mut way) } }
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
                let e = d + q.long - in_;
                if e < reach {
                    if self.hot[q.to as usize] {
                        if let Some((r, ov, _)) = self.next_on(id, q.to, -e, (-9.0, 9.0)) { see(e + r, ov, &mut a, &mut way) }
                        if let Some((w, i)) = self.wall_on(id, q.to, -0.5, me) { if e + w < way { why = i } see(e + w, 0.0, &mut a, &mut way) }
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
        (a.clamp(-7.0, c.acc), way.max(0.0), why)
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
    fn bay_mid(&self, id: u32, b: u32) -> (Vec2, Vec2) {
        let b = &self.net.bays[b as usize];
        let d = v2(b.way);
        (v2(b.at) + if self.cars[id as usize].two() { d * (BAY * 0.5) } else { Vec2::ZERO }, d)
    }
    // the way into a yard: from the lane, round the corner, along the house and behind it
    fn drive_in(&self, lot: u32, long: f32, wide: f32, r: f32) -> (Vec2, Vec2, Vec2, Vec2, f32) {
        let l = &self.city.lots[lot as usize];
        let g = self.net.gate(lot).unwrap();
        let (sn, cs) = l.way.sin_cos();
        let (a, n) = (Vec2::new(cs, sn), Vec2::new(-sn, cs));
        let room = l.yard.0 - l.half.0;
        let x = if room > wide * 0.5 + 0.35 { (l.half.0 + room * 0.5) * if hash(lot) & 1 == 0 { 1.0 } else { -1.0 } } else { 0.0 };
        let mid = v2(l.at) + a * x;
        let (p, d) = self.net.lane_at(g.it, self.net.lane_by(g.it, (mid + n * (l.half.1 + 4.0)).into()));
        let (p, d) = (v2(p), v2(d));
        // where the two lines meet
        let c = d.perp_dot(n);
        let at = p + d * ((mid - p).perp_dot(n) / if c.abs() < 0.3 { 0.3 } else { c });
        let r = r.min((at.distance(mid + n * l.half.1) - 0.4).max(2.6));
        (at, d, mid - n * (l.half.1 + long * (0.5 - REAR)), n, r)
    }
    fn into_yard(&self, id: u32, lot: u32) -> (Vec2, Vec2, Vec2, Vec2, f32) { let c = &self.cars[id as usize]; self.drive_in(lot, c.long, c.wide, round(c)) }
    // is there room on the lane to turn in and to come out again?
    pub(super) fn fits(&self, id: u32, lot: u32) -> bool {
        let Some(g) = self.net.gate(lot) else { return false };
        let (c, long) = (&self.cars[id as usize], self.net.lanes[g.it as usize].long);
        let (x, _, _, _, r) = self.into_yard(id, lot);
        let m = self.net.lane_by(g.it, x.into());
        v2(self.net.lane_at(g.it, m).0).distance(x) < 1.0 && m - r - 0.8 - c.long * (0.5 - REAR) > 0.5 && m + r + 0.9 + c.long * (0.5 + REAR) < long - 0.4
    }
    // Whoever parks before the way into a yard is in the way there: those places stay free
    pub(super) fn keep_free(&mut self) {
        let yards: Vec<u32> = self.rooms.values().flatten().copied().collect();
        for lot in yards {
            use worldsim::city::Build::*;
            let (long, wide, r) = if matches!(self.city.lots[lot as usize].build, Works | Storage) { (7.4, 2.4, 6.6) } else { (5.0, 2.0, 4.4) };
            let (x, d, end, _, r) = self.drive_in(lot, long, wide, r);
            let into = Slide { legs: vec![(bent(x - d * (r + 0.6), x, end, r), false)], leg: 0, at: 0.0, lane: 0, a: 0.0, b: 0.0, ask: None, then: None };
            let out = Slide { legs: vec![(bent(end, x, x + d * (r + 0.8), r), false)], leg: 0, at: 0.0, lane: 0, a: 0.0, b: 0.0, ask: None, then: None };
            let hull: Vec<Vec2> = [into, out].iter().flat_map(|s| hull(s, long, wide + 0.6)).collect();
            let m = cell(x);
            for i in -1..=1 {
                for j in -1..=1 {
                    for b in self.bays.get(&(m.0 + i, m.1 + j)).into_iter().flatten() {
                        let q = &self.net.bays[*b as usize];
                        let (at, d) = (v2(q.at), v2(q.way));
                        if hull.iter().any(|h| (*h - at).dot(d).abs() < 2.5 && (*h - at).dot(right(d)).abs() < 1.05) { self.taken[*b as usize] = KEPT }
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
            Stand::Bay(_) => go.end.s + if c.horses() { -run(c) } else { run(c) - creep(c) } + c.long * 0.5,
            Stand::Yard(l) => { let (x, _, _, _, r) = self.into_yard(id, l); self.net.lane_by(go.end.it, x.into()) - r - 0.6 + c.long * (0.5 + REAR) }
            Stand::Out(_) => go.end.s + 50.0,
        }
    }
    // somebody else is in the way into that yard: whoever wants to get in lets them out first
    fn held_back(&self, id: u32) -> f32 {
        let go = self.cars[id as usize].go.as_ref().unwrap();
        let Stand::Yard(l) = go.goal else { return f32::MAX };
        match self.drives.get(&l) { Some(o) if *o != id => self.net.lane_by(go.end.it, self.into_yard(id, l).0.into()) - self.cars[*o as usize].wide - 2.8, _ => f32::MAX }
    }
    // The pieces of the other lanes of that street it needs while its front swings out
    fn swings(&self, id: u32, s: &Slide) -> Vec<(u32, f32, f32)> {
        let c = &self.cars[id as usize];
        let hull = hull(s, c.long, c.wide);
        let street = self.net.road(s.lane) & !1;
        let mut o = vec![];
        for k in self.net.roads[street as usize].clone().chain(self.net.roads[street as usize + 1].clone()).filter(|k| *k != s.lane) {
            let mut m = (f32::MAX, f32::MIN);
            for h in &hull {
                let at = self.net.lane_by(k, (*h).into());
                let (p, d) = self.net.lane_at(k, at);
                if (*h - v2(p)).dot(right(v2(d))).abs() < 1.4 && (*h - v2(p)).dot(v2(d)).abs() < 1.0 { m = (m.0.min(at), m.1.max(at)) }
            }
            if m.0 <= m.1 { o.push((k, m.0 - 0.7, m.1 + 0.7)) }
        }
        o
    }
    // over to the kerb or into the yard, as soon as it is in nobody's way
    fn into_place(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let go = c.go.as_ref().unwrap();
        let (l, s, long) = (go.end.it, self.near(id).s(), c.long);
        let slide = match go.goal {
            Stand::Bay(b) => {
                let (m, d) = self.bay_mid(id, b);
                let hind = m - d * (long * REAR);
                if c.horses() {
                    let from = hind - d * run(c) - right(d) * SIDE;
                    Slide { legs: vec![(double(from, d, SIDE, round(c)), false)], leg: 0, at: 0.0, lane: l, a: s - long, b: go.end.s + long * 0.5 + 0.5, ask: None, then: None }
                } else {
                    // back as far as there is room, then on to the middle
                    let mut q = double(hind - d * creep(c), d, -SIDE, round(c));
                    q.reverse();
                    Slide { legs: vec![(even(&q), true), (even(&[hind - d * creep(c), hind]), false)], leg: 0, at: 0.0, lane: l, a: (go.end.s - long * 0.5 - 0.8).min(s - long), b: s, ask: None, then: None }
                }
            }
            Stand::Yard(lot) => {
                let (x, d, end, _, r) = self.into_yard(id, lot);
                Slide { legs: vec![(bent(x - d * (r + 0.6), x, end, r), false)], leg: 0, at: 0.0, lane: l, a: s - long - 0.3, b: s + 2.0, ask: None, then: None }
            }
            Stand::Out(_) => return,
        };
        if self.cars[id as usize].go.as_ref().unwrap().needs.is_none() {
            let others = self.swings(id, &slide);
            self.cars[id as usize].go.as_mut().unwrap().needs = Some(others);
        }
        if !self.given(id) { return }
        if let Stand::Yard(lot) = self.cars[id as usize].go.as_ref().unwrap().goal { self.drives.insert(lot, id); }
        let was = self.near(id).is;
        let n = self.me(id);
        n.slide = Some(slide);
        n.keep = f32::MAX;
        n.v = n.v.min(0.3);
        self.smooth(id, was);
    }
    // from where it was, however it goes on
    fn smooth(&mut self, id: u32, was: Pose) {
        let p = self.place(id);
        self.me(id).off = (was.at - p.at, p.way.angle_to(was.way));
    }
    fn out_of_place(&self, id: u32, s: Stand) -> Option<Slide> {
        let c = &self.cars[id as usize];
        let at = self.beside(id, s);
        Some(match s {
            Stand::Bay(b) => {
                let (m, d) = self.bay_mid(id, b);
                let to = at.s + run(c) + c.long * 0.5 - creep(c);
                let hind = m - d * (c.long * REAR);
                Slide { legs: vec![(even(&[hind, hind - d * creep(c)]), true), (even(&double(hind - d * creep(c), d, -SIDE, round(c))), false)], leg: 0, at: 0.0, lane: at.it, a: at.s - c.long * 0.5 - 0.5, b: to, ask: None, then: Some((at.it, to)) }
            }
            Stand::Yard(lot) => {
                let (x, d, end, _, r) = self.into_yard(id, lot);
                let mid = self.net.lane_by(at.it, x.into());
                let to = mid + r + 0.8 + c.long * (0.5 + REAR);
                Slide { legs: vec![(bent(end, x, x + d * (r + 0.8), r), false)], leg: 0, at: 0.0, lane: at.it, a: mid - c.wide - 1.0, b: to, ask: Some((end.distance(x) - r - self.net.lanes[at.it as usize].wide * 0.5 - KERB - c.long * (0.5 + REAR)).max(0.0)), then: Some((at.it, to)) }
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
        }) && self.claims[l as usize].iter().all(|c| c.0 == id || c.1 > b || c.2 < a) && self.walls.iter().all(|w| w.0 != l || w.1.a > b || w.1.b < a)
            // nobody comes round the corner into it
            && self.holds[self.net.lanes[l as usize].from as usize].iter().all(|h| h.car == id || self.net.turns[h.turn as usize].to != l || self.on[l as usize].contains(&h.car) || a > 26.0)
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
            let mut slide = self.out_of_place(id, here).unwrap();
            if let Stand::Yard(lot) = here {
                // one at a time, and those first who want to get in
                let comes = |o: &u32| self.cars[*o as usize].go.as_ref().is_some_and(|g| g.goal == here && g.leg + 1 == g.way.len()) && self.near(*o).on_lane(at.it).is_some_and(|s| s > at.s - 40.0);
                if self.drives.contains_key(&lot) || self.on[at.it as usize].iter().any(comes) { self.wants.push(id); continue }
                self.drives.insert(lot, id);
            } else {
                if self.cars[id as usize].go.as_ref().unwrap().needs.is_none() {
                    let mut need = self.swings(id, &slide);
                    need.push((at.it, slide.a, slide.b));
                    self.cars[id as usize].go.as_mut().unwrap().needs = Some(need);
                }
                if !self.given(id) { self.wants.push(id); continue }
                slide.ask = None;
            }
            let (s, on) = (slide.b, slide.ask.is_none());
            self.leave(id, here);
            let mut n = Near { trail: vec![(Piece::Lane(at.it), -s)], run: 0.0, v: 0.0, side: 0.0, aim: 0.0, drift: 0.0, off: (Vec2::ZERO, 0.0), ghost: None, next: NONE, go: false, to: f32::MAX, still: 0.0, keep: f32::MAX, slide: Some(slide), pass: None, was: Pose::default(), is: Pose::default(), horn: 0.0, wish: NONE };
            n.is.way = Vec2::X;
            let c = &mut self.cars[id as usize];
            c.near = Some(Box::new(n));
            c.at = At::Near;
            c.go.as_mut().unwrap().waited = 0.0;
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
        self.news.push(News::Horn { car: id, at });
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
        // ---- the last road: over to the kerb, and into the place there
        if go.leg + 1 == go.way.len() {
            if l == go.end.it {
                let e = self.stop_at(id);
                if let Stand::Out(_) = go.goal { return }
                if e - s < 30.0 && !c.horses() && matches!(go.goal, Stand::Bay(_)) { let k = go.end.s - long * 0.5 - 1.0; self.me(id).keep = k }
                if e - s < 0.35 && self.near(id).v < 0.4 {
                    let a = self.cars[id as usize].go.as_ref().unwrap().end.s - long * 0.5 - 0.8;
                    // somebody may have stopped too near behind it
                    let ok = self.cars[id as usize].horses() || matches!(self.cars[id as usize].go.as_ref().unwrap().goal, Stand::Yard(_)) || self.on[l as usize].iter().all(|o| *o == id || { let f = self.near(*o); let q = f.on_lane(l).unwrap_or(f32::MIN); q > s || q < a + 0.3 });
                    if ok && (self.ticks + id) % 5 == 0 && self.held_back(id) == f32::MAX { self.into_place(id) }
                }
            } else { self.change(id, go.end.it) }
            return;
        }
        // ---- the turn it wants, from the lane it is in
        let to = go.way[go.leg + 1];
        let turn = self.net.turns_of(l).find(|t| self.net.road(self.net.turns[*t as usize].to) == to);
        let waited = go.waited;
        let (granted, still) = (n.go, n.still);
        match turn {
            None => {
                let other = self.net.roads[lane.road as usize].clone().find(|k| self.net.turns_of(*k).any(|t| self.net.road(self.net.turns[t as usize].to) == to));
                self.me(id).next = NONE;
                match other { Some(o) if !(d < 13.0 && (still > 4.0 || d < 1.0)) => { let o = if o > l { l + 1 } else { l - 1 }; self.change(id, o) } _ => self.another_way(id, l) }
                return;
            }
            Some(t) => self.me(id).next = t,
        }
        let t = turn.unwrap();
        if self.near(id).ghost.is_some() && self.near(id).side.abs() > 1.6 { return }
        // ---- may it?
        let c = &self.cars[id as usize];
        if granted {
            // not if it can still stop, and the light has changed or something else holds it up
            let red = self.net.rules[lane.to as usize] != Rule::Nobody && self.net.shows(l, self.clock) != Light::Green;
            if red && d > v * v / (2.0 * c.brake) + 0.2 || d > 0.3 && still > 3.0 {
                let n = self.me(id);
                (n.go, n.to) = (false, f32::MAX);
                self.holds[lane.to as usize].retain(|h| h.car != id || h.turn != t);
            }
        } else if d < v * v / (2.0 * c.brake * 0.7) + v * 1.2 + 4.0 {
            let ahead = self.on[l as usize].iter().filter(|o| **o != id).all(|o| { let n = self.near(*o); n.on_lane(l).is_none_or(|q| q < s) || n.piece().0 != Piece::Lane(l) || n.go });
            if ahead {
                if let Some(to) = self.may(id, t, d, v, 0.0, NONE) {
                    self.holds[lane.to as usize].push(Hold { car: id, turn: t, to, until: f64::MAX });
                    let n = self.me(id);
                    (n.go, n.to) = (true, to);
                } else if d < 2.5 {
                    let red = self.net.rules[lane.to as usize] != Rule::Nobody && self.net.shows(l, self.clock) != Light::Green;
                    let go = self.cars[id as usize].go.as_mut().unwrap();
                    go.waited += TICK as f32 * if red { 0.35 } else { 1.0 };
                    let w = go.waited;
                    if w > 45.0 && waited <= 45.0 || w > 90.0 && (w / 12.0) as u32 != (waited / 12.0) as u32 { self.another_way(id, l) }
                }
            }
        }
        // ---- round somebody slow
        self.overtake(id, l, s, d);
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
        let shift = b.wide * if to == a.inner { 1.0 } else { -1.0 };
        let n = self.me(id);
        let begin = n.run - s;
        let old = n.piece().1;
        n.ghost = Some((l, old));
        *n.trail.last_mut().unwrap() = (Piece::Lane(to), begin);
        n.trail.drain(..n.trail.len() - 1);
        (n.side, n.aim, n.next) = (n.side + shift, 0.0, NONE);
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
            let (front, moving) = if p.thing { (p.far, false) } else { match of.near.as_ref().and_then(|o| o.on_lane(l).map(|f| (f, o.slide.is_none()))) { Some(f) => f, None => (f32::MIN, false) } };
            let (long, side) = (c.long, n.side);
            let rear = s - long;
            let mut p = p;
            p.stuck += TICK as f32;
            // (or the other one has gone on without it)
            let ahead = rear > front + 2.2;
            let behind = !p.thing && moving && of.near.as_ref().is_some_and(|o| o.on_lane(l).unwrap_or(0.0) - of.long > s + 1.0);
            if ahead || behind || front == f32::MIN { self.me(id).aim = 0.0 }
            let n = self.me(id);
            n.pass = Some(p);
            if n.aim == 0.0 && side.abs() < 0.12 {
                n.pass = None;
                n.side = 0.0;
                if p.claim != NONE { self.claims[p.claim as usize].retain(|c| c.0 != id) }
            } else if p.claim != NONE {
                // what lies behind it is free again
                let b = self.across(l, p.claim, rear - 0.5);
                self.claims[p.claim as usize].iter_mut().filter(|c| c.0 == id).for_each(|c| c.2 = c.2.min(b));
            }
            return;
        }
        if n.go || n.side.abs() > 0.05 || n.ghost.is_some() || s < c.long || d < 16.0 { return }
        // who is it that is slower?
        let me = (-c.wide * 0.5, c.wide * 0.5);
        let ahead = self.next_on(id, l, s, me);
        let wall = self.wall_on(id, l, s, me);
        let pace = c.pace.min(lane.most);
        let (rear, front, ov, mid, wide, of, thing) = match (ahead, wall) {
            (a, Some(w)) if w.1 != NONE && a.is_none_or(|a| a.0 > w.0) => {
                // only after a look at it, unless it is known to stay
                if w.0 - s > 14.0 || n.still < 2.0 + 5.0 * c.calm { return }
                let w = &self.walls.iter().find(|x| x.0 == l && x.1.id == w.1).unwrap().1;
                (w.a, w.b, 0.0, (w.side.0 + w.side.1) * 0.5, w.side.1 - w.side.0, w.id, true)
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
        let need = mid - (wide + c.wide) * 0.5 - 0.45;
        let stays = need - c.wide * 0.5 >= -lane.wide * 0.5 - 0.02;
        let (long, brake) = (c.long, c.brake);
        let fast = if thing { 2.5 } else { pace.min(9.0) };
        let takes = ((rear - s).max(0.0) + (front - rear) + long + 5.0) / (fast - ov).max(0.4) + 2.0;
        let far = if thing { front + long + 4.0 } else { s + fast * takes };
        if far > lane.long - 8.0 || takes > 16.0 { return }
        // room to come back into: before the one that is ahead of the slow one
        if self.next_on(id, l, front + 0.5, me).is_some_and(|o| o.2 != of && o.0 + o.1 * takes * 0.8 < far + 3.0) { return }
        let _ = brake;
        let mut claim = NONE;
        if !stays {
            let o = lane.other;
            if o == NONE || !self.hot[o as usize] { return }
            let (a, b) = (self.across(l, o, far + 1.0), self.across(l, o, s - long - 0.5));
            let come = self.net.lanes[o as usize].most.min(12.0) * takes + 8.0;
            let free = a > 0.5 && self.on[o as usize].iter().all(|k| {
                let k_ = self.near(*k);
                let f = match &k_.slide { Some(q) => q.b, None => k_.on_lane(o).unwrap_or(f32::MIN) };
                self.rear_on(*k, o) > b || f < a - (k_.v.max(1.5) * takes + 6.0).min(come)
            }) && self.claims[o as usize].iter().all(|c| c.1 > b || c.2 < a) && self.walls.iter().all(|w| w.0 != o || w.1.a > b || w.1.b < a || thing && w.1.id == of && w.1.side.0 > lane_side(need, lane.wide, c.wide))
                && (a > come.min(40.0) || self.holds[self.net.lanes[o as usize].from as usize].iter().all(|h| self.net.turns[h.turn as usize].to != o || self.on[o as usize].contains(&h.car)));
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
        let c = &mut self.cars[id as usize];
        let n = c.near.as_mut().unwrap();
        n.was = n.is;
        if n.off != (Vec2::ZERO, 0.0) {
            let k = (1.0 - n.v * DT * 0.5).max(0.0);
            n.off = if n.off.0.length() < 0.005 && n.off.1.abs() < 0.002 { (Vec2::ZERO, 0.0) } else { (n.off.0 * k, n.off.1 * k) };
        }
        n.v = (n.v + a * DT).clamp(0.0, 60.0);
        let by = (n.v * DT).min(way.max(0.0));
        n.v = by / DT;
        if n.v < 0.02 { n.v = 0.0 }
        n.still = if n.v < 0.15 { n.still + DT } else { 0.0 };
        n.horn -= DT;
        c.rolled = (c.rolled + by) % 1000.0;
        let cross = why != NONE && n.still > 1.5 + 6.0 * c.calm;
        if let Some(s) = &mut n.slide {
            s.at += by;
            let end = (s.legs[s.leg].0.len() - 1) as f32 * FINE;
            if s.at >= end - 0.03 {
                if s.leg + 1 < s.legs.len() { s.leg += 1; s.at = 0.0; n.v = 0.0 } else {
                    let then = s.then;
                    let lane = s.lane;
                    if let Some((l, f)) = then {
                        n.slide = None;
                        n.trail = vec![(Piece::Lane(l), n.run - f)];
                        let was = n.is;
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
            let p = self.pose(id);
            self.me(id).is = p;
            return;
        }
        n.run += by;
        // sideways only while it moves
        let want = (n.aim - n.side).clamp(-1.0, 1.0) * (n.v * 0.32).min(1.25);
        n.drift += (want - n.drift).clamp(-1.6 * DT, 1.6 * DT);
        if n.aim == n.side || n.v == 0.0 { n.drift = 0.0 }
        let step = n.drift * DT;
        n.side = if (n.aim - n.side).abs() <= step.abs().max(0.004) { n.aim } else { n.side + step };
        if n.ghost.is_some() && n.side.abs() < 1.0 { let g = n.ghost.take().unwrap().0; self.on[g as usize].retain(|o| *o != id) }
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
        let p = self.pose(id);
        self.me(id).is = p;
    }

    // ---- for whoever looks
    // where a vehicle that stands has its place
    fn standing(&self, id: u32, s: Stand) -> Option<Pose> {
        match s {
            Stand::Bay(b) => { let (at, way) = self.bay_mid(id, b); Some(Pose { at, way }) }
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
        format!("{} waits {:?} {:?} {:?}: ", id, g.waited, g.goal, if let Stand::Yard(l) = g.goal { self.drives.get(&l).map(|o| self.tells(*o) + " // " + &self.cars[*o as usize].go.as_ref().map_or(String::new(), |g| format!("{:?} {:?}", g.needs, g.needs.iter().flatten().map(|k| (self.clear(*o, k.0, k.1, k.2), self.may_claim(*o, k.0, k.1, k.2))).collect::<Vec<_>>()))) } else { None }) + &g.needs.iter().flatten().map(|k| format!("lane {} {:.0}..{:.0} clear {} may {} holds {:?} there {:?} claims {:?}; ", k.0, k.1, k.2, self.clear(id, k.0, k.1, k.2), self.may_claim(id, k.0, k.1, k.2), self.holds[self.net.lanes[k.0 as usize].from as usize],
            self.on[k.0 as usize].iter().map(|o| (*o, self.near(*o).on_lane(k.0), self.rear_on(*o, k.0))).collect::<Vec<_>>(), self.claims[k.0 as usize])).collect::<String>()
    }
    pub fn claimers(&self, id: u32) -> String {
        let Some(n) = &self.cars[id as usize].near else { return String::new() };
        let Piece::Lane(l) = n.piece().0 else { return String::new() };
        self.claims[l as usize].iter().map(|c| self.waits(c.0)).collect()
    }
    // for whoever looks for a mistake: what it is doing, in words
    pub fn tells(&self, id: u32) -> String {
        let c = &self.cars[id as usize];
        let Some(n) = &c.near else { return format!("{:?}", c.at) };
        format!("on {:?} at {:.1} of {:.1}, v {:.1}, side {:.1}, next {} given {} so far {:.0}, slide {}, pass {:?}, go {:?}", n.piece().0, n.s(), self.long_of(n.piece().0), n.v, n.side, n.next as i32, n.go, n.to.min(999.0), n.slide.is_some(), n.pass, c.go.as_ref().map(|g| (g.leg, g.way.len(), g.goal, g.waited)))
            + &if let (Some(g), Piece::Lane(l)) = (&c.go, n.piece().0) { format!(" goal at {:.1}, needs {:?} {:?}, claims {:?}", if g.leg + 1 == g.way.len() { self.stop_at(id) } else { -1.0 }, g.needs, g.needs.as_ref().map(|q| q.iter().map(|k| self.on[k.0 as usize].iter().map(|o| (*o, self.near(*o).on_lane(k.0), self.rear_on(*o, k.0))).collect::<Vec<_>>()).collect::<Vec<_>>()), self.claims[l as usize]) } else { String::new() }
    }
}
