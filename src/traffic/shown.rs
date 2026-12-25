// The traffic for whoever draws it, and for the players: which vehicle is where in this picture, one of them taken out by a player and handed back again, and
// who was run into.
use super::near::{Piece, Pose};
use super::*;
use crate::cars::{self, Hit, Shown, Struck};
use glam::Vec3;
use worldsim::lanes::Way;

impl Traffic {
    pub fn which(&self, car: u32) -> Option<u32> { self.numbers.get(&car).copied() }
    // it stands somewhere, and whoever it belongs to is not with it
    pub fn parked(&self, car: u32) -> bool { self.which(car).is_some_and(|k| matches!(self.cars[k as usize].at, At::Stands(_))) }
    fn dark(&self) -> bool { !(7.0..18.5).contains(&self.hour()) }
    fn show(&self, id: u32, p: Pose, v: f32) -> Shown {
        let (c, o) = (&self.cars[id as usize], &self.folk.owned[id as usize]);
        let mut s = Shown::new(o.id, c.make, c.paint, Vec3::new(p.at.x, 0.0, p.at.y), cars::towards(p.way));
        (s.speed, s.rolled, s.worn) = (v, c.rolled, c.worn);
        s
    }
    // Where those are who are in the queue of a lane far away, the first one first: who has waited stands behind the others, who is on the way is as far as they
    // can have got. -> who, how far along the lane, how fast
    pub(super) fn queued(&self, l: u32, now: f64) -> impl Iterator<Item = (u32, f32, f32)> + '_ {
        let q = &self.lanes[l as usize];
        let lane = &self.net.lanes[l as usize];
        // (whoever came out of it into a crossing that is near may have its tail in it yet)
        let tail = self.holds[lane.to as usize].iter().filter(|h| self.net.turns[h.turn as usize].from == l && h.until == f64::MAX).map(|h| self.rear(h)).filter(|r| *r > -99.0).fold(0.0, f32::min);
        let mut room = lane.long + if tail < 0.0 { tail - GAP } else { 0.0 };
        let mut behind: f32 = q.cars.iter().map(|c| self.cars[*c as usize].long + GAP).sum();
        q.cars.iter().filter_map(move |id| {
            let c = &self.cars[*id as usize];
            let At::Queue(_, since) = c.at else { return None };
            let v = self.speed(*id, l);
            let far = (now - since).max(0.0) as f32 * v;
            let s = far.max(behind - GAP).min(room);
            behind -= c.long + GAP;
            let v = if far < room { (v * 0.8).min((c.brake * (self.net.lanes[l as usize].long - s).max(0.0)).sqrt()) } else { 0.0 };
            room = s - c.long - GAP;
            Some((*id, s, v))
        })
    }
    // Everything within `far` of a place, on the way and standing, as it is now. Places are those of the city, on the flat: how high the ground lies there is for
    // others to say (`Fleet::says`)
    #[allow(dead_code)] // (the tests ask for all at once)
    pub fn shown(&self, eye: Vec2, far: f32, o: &mut Vec<Shown>) {
        self.moves(eye, far, o);
        self.rests(eye, far, o);
    }
    // those on the way
    pub fn moves(&self, eye: Vec2, far: f32, o: &mut Vec<Shown>) {
        let part = self.part();
        let lamps = if self.dark() { cars::HEAD } else { 0 };
        for id in &self.live {
            let (c, n) = (&self.cars[*id as usize], self.cars[*id as usize].near.as_ref().unwrap());
            let p = Pose { at: n.was.at.lerp(n.is.at, part), way: (n.was.way.lerp(n.is.way, part)).normalize_or(n.is.way) };
            if p.at.distance(eye) > far { continue }
            let back = n.slide.as_ref().is_some_and(|s| s.legs[s.leg].1);
            let mut s = self.show(*id, p, if back { -n.v } else { n.v });
            s.rolled -= n.v * TICK as f32 * (1.0 - part);
            s.steer = n.steer;
            if !matches!(c.make.sort().pull, Pull::Pedals | Pull::Hand) { s.lamps |= lamps }
            if c.make.engine() {
                if n.acc < -0.7 || n.v < 0.1 { s.lamps |= cars::BRAKE }
                if back { s.lamps |= cars::BACK }
                let turn = if n.next != NONE && matches!(n.piece().0, Piece::Turn(_)) || n.next != NONE && self.long_of(n.piece().0) - n.s() < 35.0 { Some(self.net.turns[n.next as usize].way) } else { None };
                s.lamps |= match (&n.slide, turn) {
                    (Some(q), _) => if q.then.is_some() { cars::LEFT } else { cars::RIGHT },
                    (_, Some(Way::Left | Way::Back)) => cars::LEFT,
                    (_, Some(Way::Right)) => cars::RIGHT,
                    _ if (n.aim - n.side).abs() > 0.8 => if n.aim < n.side { cars::LEFT } else { cars::RIGHT },
                    _ => 0,
                };
            }
            o.push(s);
        }
        // far away: out of the queues
        let now = self.clock - TICK + self.rest;
        for l in (0..self.lanes.len() as u32).filter(|l| !self.hot[*l as usize] && !self.lanes[*l as usize].cars.is_empty()) {
            let (m, r) = self.lies[l as usize];
            if m.distance(eye) - r > far { continue }
            for (id, s, v) in self.queued(l, now) {
                let c = &self.cars[id as usize];
                let (f, b) = (v2(self.net.lane_at(l, s - c.long * 0.18).0), v2(self.net.lane_at(l, (s - c.long * 0.8).max(0.0)).0));
                let way = (f - b).normalize_or(v2(self.net.lane_at(l, s).1));
                let mut q = self.show(id, Pose { at: f - way * (c.long * 0.32), way }, v);
                if !matches!(c.make.sort().pull, Pull::Pedals | Pull::Hand) { q.lamps |= lamps }
                if Vec2::new(q.at.x, q.at.z).distance(eye) < far { o.push(q) }
            }
        }
    }
    // and what stands at the kerb
    pub fn rests(&self, eye: Vec2, far: f32, o: &mut Vec<Shown>) {
        let (a, b) = (cell(eye - far), cell(eye + far));
        for m in (a.0..=b.0).flat_map(|i| (a.1..=b.1).map(move |j| (i, j))) {
            for k in self.bays.get(&m).into_iter().flatten() {
                let id = self.taken[*k as usize];
                if id >= self.cars.len() as u32 || self.cars[id as usize].at != At::Stands(Stand::Bay(*k)) { continue }
                let p = self.standing(id, Stand::Bay(*k)).unwrap();
                if p.at.distance(eye) < far { o.push(self.show(id, p, 0.0)) }
            }
        }
    }
    // one of them, wherever it is
    pub fn one(&self, car: u32) -> Option<Shown> {
        let id = self.which(car)?;
        match self.cars[id as usize].at {
            At::Stands(s) => self.standing(id, s).map(|p| self.show(id, p, 0.0)),
            At::Near => { let n = self.cars[id as usize].near.as_ref()?; let mut s = self.show(id, n.is, n.v); s.steer = n.steer; Some(s) }
            At::Queue(l, _) => { let (_, s, v) = self.queued(l, self.clock).find(|q| q.0 == id)?; let (p, d) = self.net.lane_at(l, s - self.cars[id as usize].long * 0.5); Some(self.show(id, Pose { at: v2(p), way: v2(d) }, v)) }
            At::Gone => None,
        }
    }
    // ---- a player's hands
    // Out of the traffic: its place is free, what it was on its way for is off, and whoever waits behind it goes on. While it is with the player it is a `Thing`
    // in the way of the others, told anew before each step
    pub fn takes(&mut self, car: u32) -> Option<Shown> {
        let (id, s) = (self.which(car)?, self.one(car)?);
        match self.cars[id as usize].at {
            At::Stands(p) => { self.leave(id, p); self.wants.retain(|o| *o != id) }
            At::Near => { self.vanish(id); for h in &mut self.holds { h.retain(|h| h.car != id) } }
            At::Queue(l, _) => self.gone(l, id),
            At::Gone => return None,
        }
        for b in &mut self.begs { if b.is_some_and(|b| b.0 == id) { *b = None } }
        if let Some(go) = self.cars[id as usize].go.take() { self.leave(id, go.goal); self.count.begun -= 1 }
        let c = &mut self.cars[id as usize];
        c.late.clear();
        (c.at, c.lies, c.missed) = (At::Gone, None, false);
        Some(s)
    }
    // Back again. In a place at the kerb it stands there from now on. On the road, slower than 8 m/s and along a lane, somebody drives it home from there. False:
    // neither, and it stays where it is as a thing that is in the way
    pub fn gives(&mut self, car: u32, s: &Shown) -> bool {
        let Some(id) = self.which(car).filter(|k| self.cars[*k as usize].at == At::Gone) else { return false };
        let (at, way, v) = (Vec2::new(s.at.x, s.at.z), s.way(), s.speed);
        let long = self.cars[id as usize].long;
        let is = Pose { at, way };
        if v.abs() < 0.3 {
            let m = cell(at);
            let bays = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (m.0 + i, m.1 + j))).filter_map(|m| self.bays.get(&m)).flatten();
            let best = bays.map(|b| (self.bay_mid(id, *b), *b)).filter(|((p, d), b)| p.distance(at) < 0.9 && d.dot(way) > 0.95 && self.bay_free(*b, id)).min_by(|a, b| a.0 .0.distance(at).total_cmp(&b.0 .0.distance(at)));
            if let Some((_, b)) = best {
                self.take(id, Stand::Bay(b));
                self.back(id, s);
                self.cars[id as usize].at = At::Stands(Stand::Bay(b));
                self.cars[id as usize].lies = Some(is);
                return true;
            }
        }
        if !(-0.3..8.0).contains(&v) { return false }
        let lane = (0..self.hot.len() as u32).filter(|l| self.hot[*l as usize] && self.lies[*l as usize].0.distance(at) < self.lies[*l as usize].1 + 3.0).find_map(|l| {
            let m = self.net.lane_by(l, at.into());
            let (p, d) = self.net.lane_at(l, m);
            let (p, d) = (v2(p), v2(d));
            let f = m + long * 0.5;
            (p.distance(at) < 1.2 && d.dot(way) > 0.966 && m > long * 0.5 - 0.5 && f < self.net.lanes[l as usize].long - 0.5).then_some((l, f, (at - p).dot(right(d))))
        });
        let Some((l, f, side)) = lane else { return false };
        // somebody has come too near meanwhile
        if self.on[l as usize].iter().any(|o| { let q = self.cars[*o as usize].near.as_ref().unwrap(); q.on_lane(l).is_some_and(|s| s > f - long - 0.5 && s - self.cars[*o as usize].long < f + 0.5) }) { return false }
        let home = self.folk.owned[id as usize].lot;
        let Some(goal) = self.find(id, home, true) else { return false };
        let end = self.beside(id, goal);
        let Some((way, takes)) = self.net.way(On { it: l, s: f }, end, self.cars[id as usize].pace, &|r| self.busy[r as usize]) else { return false };
        self.take(id, goal);
        self.back(id, s);
        let trip = Trip { leaves: self.clock - self.today as f64 * DAY, who: NONE, from: home, to: home, by: id, why: Why::Home };
        self.cars[id as usize].go = Some(Go { trip, way, leg: 0, goal, end, waited: 0.0, needs: None, due: self.clock + takes as f64 });
        self.count.begun += 1;
        self.appear(id, l, f, v.max(0.0));
        let n = self.cars[id as usize].near.as_mut().unwrap();
        n.side = side;
        self.smooth(id, is);
        let n = self.cars[id as usize].near.as_mut().unwrap();
        (n.was, n.is) = (is, is);
        true
    }
    fn back(&mut self, id: u32, s: &Shown) {
        let c = &mut self.cars[id as usize];
        (c.worn, c.rolled, c.missed) = (s.worn, s.rolled, false);
    }
    // ---- whoever is run into
    pub(super) fn strikes(&mut self) {
        for id in &self.live {
            let c = &mut self.cars[*id as usize];
            let (long, wide) = (c.long * 0.5, c.wide * 0.5);
            let n = c.near.as_mut().unwrap();
            n.struck -= TICK as f32;
            if n.v < 0.5 || n.struck > 0.0 { continue }
            let (at, way) = (n.is.at, n.is.way);
            let near = |p: Vec2, r: f32| p.distance_squared(at) < (long + r) * (long + r);
            let person = self.bodies.iter().filter(|b| near(b.at, 0.6)).find(|b| { let q = b.at - at; q.dot(way).abs() < long + 0.2 && q.dot(right(way)).abs() < wide + 0.2 }).map(|b| (Struck::Person(b.id), b.at, b.go));
            let what = person.or_else(|| self.things.iter().filter(|t| near(t.at, t.half.length())).find(|t| near::deep((at, way, Vec2::new(long, wide)), (t.at, t.way, t.half)) > 0.02).map(|t| (Struck::Vehicle(t.id), (at + t.at) * 0.5, t.go)));
            if let Some((what, p, go)) = what {
                n.struck = 2.0;
                let o = &self.folk.owned[*id as usize];
                self.news.push(News::Hit { by: o.who, hit: Hit { vehicle: o.id, what, speed: (way * n.v - go).length(), at: Vec3::new(p.x, 0.0, p.y), way, broke: false } });
            }
        }
    }
}
