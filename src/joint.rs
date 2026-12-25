// The joint between the traffic (traffic.rs), the vehicles as everybody finds them (fleet.rs) and those who play (driver.rs). In every picture, once the
// players' own have moved: who and what is in the way is told to the traffic, the traffic goes on, and what it says is there is there.
//   Whatever is run into at more than a walk is out of the traffic's hands: it slides, stands for a while, and then somebody brings it back into its lane. What a
//   player has left stays where it is, and goes home when nobody looks any more and it is in the way.
// Places count from the middle of the city. Nothing in here needs a picture.
use crate::cars::{self, Hit, Hurt, Make, Pull, Shown, Struck};
use crate::drive::{Around, Asks, Block, Rig};
use crate::fleet::{self, Fleet};
use crate::steer;
use crate::traffic::day::{stand_in, Has, Owned, DAY};
use crate::traffic::{Body, News, Thing, Traffic};
use glam::{Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Arc;
use worldsim::city::City;
use worldsim::grid::hash;
use worldsim::lanes::{self, BAY, HOUR};

pub const FAMILY: u32 = u32::MAX; // the number of the first vehicle of the family. Its books say what it has some day (docs/CARS_AND_TRAFFIC.md, J8)
const SEES: f32 = 420.0; // as far as the traffic drives by eye
const UNSEEN: f32 = 150.0;

// a picture, as the traffic is told of it
pub struct Moves<'a> {
    pub eyes: &'a [Vec2],
    pub held: &'a [(u32, Vec2)],        // what those who play sit on, and how it goes
    pub people: &'a [(u32, Vec2, f32)], // on their feet: number, place, the ground under them
    pub floor: &'a dyn Fn(Vec2) -> f32,
    pub round: &'a Around<'a>,
    pub stands: &'a dyn Fn(&Shown, f32) -> Vec<Block>, // houses, walls and things of the street round one
}

// ---- what was run into
enum How {
    Rolls(Box<Rig>), // a motor car, with somebody's foot on the brake
    Slides { vel: Vec2, spin: f32, falls: f32 }, // everything else. falls: a bicycle lies down, to its left above 0
    Back { lane: u32, v: f32, turns: bool }, // somebody brings it back. turns: backwards, to have room
}
struct Loose {
    is: Shown,
    how: How,
    still: f32, // so many seconds it has not moved
    secs: f32,  // on the way back
}
fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
fn left(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}
fn how(s: &Shown) -> How {
    let v = s.way() * s.speed;
    Rig::from(s).map_or(How::Slides { vel: v, spin: 0.0, falls: 0.0 }, |r| How::Rolls(Box::new(r)))
}
impl Loose {
    fn struck(&mut self, h: &Hit, kg: f32) {
        (self.still, self.secs) = (0.0, 0.0);
        if let How::Back { .. } = self.how {
            self.how = how(&self.is);
        }
        let s = self.is.make.sort();
        match &mut self.how {
            How::Rolls(r) => r.struck(h.at, h.way, h.speed, kg),
            How::Slides { vel, spin, falls } => {
                let by = h.speed * kg / (kg + s.kg);
                let c = flat(h.at - self.is.at);
                *vel += h.way * by;
                *spin = (*spin + c.perp_dot(h.way) * by * 12.0 / (s.size.x * s.size.x + s.size.z * s.size.z)).clamp(-3.0, 3.0);
                let (ahead, side) = (h.way.dot(self.is.way()), h.way.dot(left(self.is.way())));
                if s.pull == Pull::Pedals && by > 0.7 && *falls == 0.0 {
                    *falls = if side < 0.0 { -1e-3 } else { 1e-3 };
                }
                // (wood gives way sooner than steel)
                let k = if ahead.abs() > side.abs() { (ahead > 0.0) as usize } else { 2 + (side < 0.0) as usize };
                let x = &mut self.is.hurt;
                x.sides[k] = (x.sides[k] + (by - 1.5).max(0.0) / 9.0).min(1.0);
                x.dead |= x.sides[k] >= 1.0;
            }
            How::Back { .. } => {}
        }
    }
    fn step(&mut self, w: &Around, floor: &dyn Fn(Vec2) -> f32, blocks: &[Block], dt: f32) -> Vec<Hit> {
        let mut hits: Vec<Hit> = vec![];
        let s = &mut self.is;
        let fast = match &mut self.how {
            How::Rolls(r) => {
                r.step(&Asks { gas: if r.speed() > 0.5 { -1.0 } else { 0.0 }, steer: 0.0, hand: true }, w, dt);
                hits.extend(blocks.iter().filter_map(|b| r.meet(b, dt)));
                hits.extend(r.ground);
                *s = Shown { worn: s.worn, ..r.shown(s.id, s.paint, s.lamps) };
                r.vel.length()
            }
            How::Slides { vel, spin, falls } => {
                let v = vel.length();
                *vel *= 1.0 - (5.5 * dt / v.max(1e-3)).min(1.0);
                *spin *= (1.0 - 3.0 * dt).max(0.0);
                let mut way = Vec2::from_angle(*spin * dt).rotate(s.way());
                let mut at = flat(s.at) + *vel * dt;
                let size = s.make.sort().size;
                for b in blocks.iter().filter(|b| b.high > s.at.y + 0.3 && b.low < s.at.y + size.y) {
                    let rel = *vel - b.vel;
                    let Some((n, deep, touch)) = cars::ran((b.at - at.as_dvec2()).as_vec2(), left(way), Vec2::new(size.x, size.z) * 0.5, b.way, b.half, rel, dt) else { continue };
                    let into = rel.dot(n);
                    if b.kg < f32::MAX || b.holds == f32::MAX {
                        at -= n * (deep + 0.002);
                        *vel -= n * into.max(0.0);
                        *spin = 0.0;
                    }
                    if into > 0.0 {
                        hits.push(Hit { vehicle: s.id, what: b.what, speed: into, at: Vec3::new(at.x + touch.x, s.at.y + 0.6, at.y + touch.y), way: n, broke: false });
                    }
                }
                way = way.normalize_or(s.way());
                (s.at.x, s.at.z, s.turn) = (at.x, at.y, cars::towards(way));
                s.speed = vel.dot(way);
                fleet::lie(s, floor);
                if *falls != 0.0 {
                    *falls = (*falls + falls.signum() * dt / 0.45).clamp(-1.0, 1.0);
                    s.turn *= Quat::from_rotation_z(-1.43 * *falls * falls.abs());
                    s.at.y += 0.13 * falls.abs();
                }
                v
            }
            How::Back { .. } => 1.0,
        };
        self.still = if fast < 0.15 { self.still + dt } else { 0.0 };
        hits.iter_mut().for_each(|h| h.vehicle = self.is.id);
        hits
    }
    fn vel(&self) -> Vec2 {
        match &self.how { How::Rolls(r) => flat(r.vel), How::Slides { vel, .. } => *vel, How::Back { .. } => self.is.way() * self.is.speed }
    }
    fn upright(&self) -> bool {
        (self.is.turn * Vec3::Y).y > 0.85
    }
}

pub struct Roads {
    x: Traffic,
    loose: Vec<Loose>,
    left: HashMap<u32, f64>, // what the players have left where the traffic has no place, and when
    hurts: HashMap<u32, (Hurt, f64)>, // and what those look like that go on with a dent: the traffic does not know of it. Since when
    was: HashMap<u32, (Vec2, Vec2)>,  // where everybody on foot was, and how they went
    placed: bool, // the family has its own
    turn: u32,
    pub horns: Vec<Vec2>, // that were sounded just now
}
impl Roads {
    // `here`: before whose door one of the time is to stand. clock: hours since the midnight before the first day. Takes from 0.05 to 1 s: on a thread
    pub fn new(city: City, seed: u32, clock: f64, here: Vec2) -> Roads {
        let mut folk = stand_in(&city, seed);
        let year = city.year as i16;
        let make = match year { ..1908 => Make::Cart, ..1926 => Make::Tourer, ..1950 => Make::Early, ..1968 => Make::Round, ..1993 => Make::Square, _ => Make::Hatch };
        let home = (0..city.lots.len() as u32).min_by(|a, b| { let d = |k: u32| Vec2::from(city.lots[k as usize].front()).distance_squared(here); d(*a).total_cmp(&d(*b)) });
        if let Some(lot) = home {
            folk.owned.push(Owned { id: FAMILY, make, made: year - 3, paint: cars::paint(make, year, 3), worn: 0.3, who: Has::Nobody, lot });
        }
        let net = Arc::new(lanes::of(&city));
        let (day, hour) = (clock.div_euclid(24.0), clock.rem_euclid(24.0));
        let x = Traffic::new(Arc::new(city), net, Arc::new(folk), seed, day as i32, hour as f32);
        let mut o = Roads { x, loose: vec![], left: HashMap::new(), hurts: HashMap::new(), was: HashMap::new(), placed: false, turn: 0, horns: vec![] };
        o.placed = home.is_some() && o.x.takes(FAMILY).is_some() && o.family(here);
        o
    }
    // Whatever the players have already is not the traffic's, when it comes later than they
    pub fn has(&mut self, f: &Fleet) {
        f.held().for_each(|s| { self.x.takes(s.id); });
    }
    // so many seconds the clock of the world is ahead of this one
    pub fn behind(&self, clock: f64) -> f64 {
        clock * HOUR as f64 - self.x.clock
    }
    pub fn skip(&mut self, seconds: f64) {
        self.x.skip(seconds);
    }
    pub fn many(&self) -> usize {
        self.x.cars.len()
    }
    // the family's own, to the next free place at the kerb. The traffic must not have it
    fn family(&mut self, here: Vec2) -> bool {
        let mut l: Vec<(f32, Vec2, Vec2)> = self.x.net.bays.iter().map(|b| (Vec2::from(b.at).distance(here), b.at.into(), b.way.into())).filter(|b| b.0 > 3.0 && b.0 < 400.0).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (one of the horses' length before it is free, or it does not get out)
        let mut on = vec![];
        self.x.shown(here, 420.0, &mut on);
        l.retain(|(_, at, way)| on.iter().all(|s| { let d = flat(s.at) - *at; !(d.dot(*way) > 0.0 && d.dot(*way) < 11.0 && d.dot(left(*way)).abs() < 1.5) }));
        let Some(o) = self.x.which(FAMILY).map(|k| self.x.folk.owned[k as usize]) else { return false };
        l.iter().take(400).any(|(_, at, way)| {
            [0.0, BAY * 0.5].into_iter().any(|by| {
                let p = *at + *way * by;
                self.x.gives(FAMILY, &Shown::new(FAMILY, o.make, o.paint, Vec3::new(p.x, 0.0, p.y), cars::towards(*way)))
            })
        })
    }

    // ---- a player's hands
    // Whether somebody can just get on: nobody is with it, and no lock keeps them out. Nothing: it is on its way, or none of these
    pub fn open(&self, car: u32) -> Option<bool> {
        let o = self.x.folk.owned[self.x.which(car).filter(|_| self.x.parked(car))? as usize];
        let luck = hash(car ^ 0x10c5) % 12;
        Some(car == FAMILY || match o.made { ..1950 => true, ..1998 => luck < 4, _ => luck == 0 })
    }
    pub fn takes(&mut self, f: &mut Fleet, car: u32) -> Option<Shown> {
        self.left.remove(&car);
        if let Some(s) = f.get(car).copied() {
            self.loose.retain(|l| l.is.id != car);
            return Some(s);
        }
        // (where it is seen, and on the ground)
        let seen = f.find(car).copied();
        let s = self.x.takes(car)?;
        let s = Shown { hurt: self.hurts.remove(&car).map_or(s.hurt, |h| h.0), ..seen.unwrap_or(s) };
        f.put(s);
        Some(s)
    }
    // Nobody who plays sits on it any more. At the kerb it is one of many again, elsewhere it is in the way
    pub fn leaves(&mut self, f: &mut Fleet, car: u32) {
        let Some(s) = f.get(car).map(|s| Shown { speed: 0.0, ..*s }) else { return };
        let (at, way) = (flat(s.at), s.way());
        let kerb = self.x.net.bays.iter().any(|b| Vec2::from(b.at).distance(at) < BAY && Vec2::from(b.way).dot(way) > 0.95 && (at - Vec2::from(b.at)).dot(left(way)).abs() < 0.8);
        if kerb && !s.hurt.dead && self.x.gives(car, &s) {
            self.back(f, &s);
        } else {
            f.put(s);
            self.left.insert(car, self.x.clock);
        }
    }
    // the traffic has it again
    fn back(&mut self, f: &mut Fleet, s: &Shown) {
        f.take(s.id);
        self.left.remove(&s.id);
        if s.hurt != Hurt::default() {
            self.hurts.insert(s.id, (s.hurt, self.x.clock));
        }
    }
    // Those that slide or are pushed about at the moment, and how
    pub fn loose(&self) -> Vec<(u32, Vec2)> {
        self.loose.iter().map(|l| (l.is.id, l.vel())).collect()
    }
    // the motor cars among them: whoever is in one himself runs into them as they are
    pub fn rolling(&mut self) -> impl Iterator<Item = (u32, &mut Rig)> {
        self.loose.iter_mut().filter_map(|l| match &mut l.how { How::Rolls(r) => Some((l.is.id, &mut **r)), _ => None })
    }
    // One of them was run into by something of so many kilos. What a player sits on feels it by itself
    pub fn struck(&mut self, f: &mut Fleet, h: &Hit, kg: f32) {
        let Struck::Vehicle(car) = h.what else { return };
        if h.speed < 1.0 {
            return;
        }
        let k = self.loose.iter().position(|l| l.is.id == car).or_else(|| {
            let is = self.takes(f, car)?;
            self.loose.push(Loose { is, how: how(&is), still: 0.0, secs: 0.0 });
            Some(self.loose.len() - 1)
        });
        if let Some(l) = k.map(|k| &mut self.loose[k]) {
            l.struck(h, kg);
        }
    }

    // ---- a picture. clock: as above. Gives which people were run into, by what nobody who plays drives
    pub fn step(&mut self, f: &mut Fleet, m: &Moves, clock: f64, dt: f32) -> Vec<Hit> {
        self.turn = self.turn.wrapping_add(1);
        let mut hits = self.slides(f, m, dt);
        if self.turn % 64 == 0 {
            self.tidies(f, m);
        }
        // ---- what is in the way of the others
        self.x.things = f.held().map(|s| {
            let size = s.make.sort().size;
            let go = m.held.iter().find(|h| h.0 == s.id).map_or(s.way() * s.speed, |h| h.1);
            Thing { id: s.id, at: flat(s.at), way: s.way(), half: Vec2::new(size.z, size.x) * 0.5, go }
        }).collect();
        let soft = (dt / 0.15).min(1.0);
        self.was = m.people.iter().map(|p| {
            let go = self.was.get(&p.0).filter(|w| w.0.distance(p.1) < 1.0 && dt > 0.0).map_or(Vec2::ZERO, |w| w.1.lerp((p.1 - w.0) / dt, soft));
            (p.0, (p.1, go))
        }).collect();
        self.x.bodies = self.was.iter().map(|(id, w)| Body { id: *id, at: w.0, go: w.1 }).collect();
        // (it goes in steps of a tenth of a second, and is half of one behind on average)
        let late = (self.behind(clock) - 0.05).clamp(-1.0, 1.0) * 0.2;
        self.x.step(dt as f64 * (1.0 + late), m.eyes);
        self.horns.clear();
        for n in std::mem::take(&mut self.x.news) {
            match n {
                News::Horn { at, .. } => self.horns.push(at),
                News::Hit { mut hit, .. } => {
                    hit.at.y = (m.floor)(flat(hit.at)) + 0.6;
                    match hit.what {
                        Struck::Vehicle(o) if m.held.iter().all(|h| h.0 != o) => {
                            let kg = self.x.one(hit.vehicle).map_or(900.0, |s| s.make.sort().kg);
                            self.struck(f, &hit, kg);
                        }
                        Struck::Person(_) => hits.push(hit),
                        _ => {}
                    }
                }
                // (until those who own and drive them are people of the books: J4)
                _ => {}
            }
        }
        // ---- and what is there
        let mut l = vec![];
        m.eyes.iter().for_each(|e| self.x.shown(*e, SEES, &mut l));
        if !self.hurts.is_empty() {
            l.iter_mut().for_each(|s| if let Some(h) = self.hurts.get(&s.id) { s.hurt = h.0 });
        }
        f.says(l, m.eyes, dt, m.floor);
        hits
    }
    fn slides(&mut self, f: &mut Fleet, m: &Moves, dt: f32) -> Vec<Hit> {
        let mut hits = vec![];
        let goes: Vec<(u32, Vec2)> = m.held.iter().copied().chain(self.loose()).collect();
        let mut on = std::mem::take(&mut self.loose);
        on.retain_mut(|l| {
            let id = l.is.id;
            if m.held.iter().any(|h| h.0 == id) || f.take(id).is_none() {
                return false;
            }
            let (at, r) = (flat(l.is.at), l.is.make.sort().size.z * 0.5 + 1.5);
            let others = f.near(at, r + 6.0).flat_map(|s| fleet::boxes(s).map(|b| {
                let go = goes.iter().find(|h| h.0 == s.id).map(|h| h.1);
                Block { vel: go.unwrap_or(s.way() * s.speed), ..steer::block(&b, s) }
            }));
            if let How::Back { lane, v, turns } = &mut l.how {
                // at a walk, and no farther while something is in front of it
                let half = l.is.make.sort().size * 0.5;
                let front = at + l.is.way() * (half.z + 1.0) * if *turns { -1.0 } else { 1.0 };
                let free = !others.map(|b| (b.at, b.way, b.half)).chain(m.people.iter().map(|p| (p.1.as_dvec2(), Vec2::X, Vec2::splat(0.3)))).any(|b| cars::overlap((b.0 - front.as_dvec2()).as_vec2(), left(l.is.way()), Vec2::new(half.x + 0.15, 0.9), b.1, b.2).is_some());
                *v = (*v + if free { 0.8 } else { -4.0 } * dt).clamp(0.0, 1.6);
                l.secs += dt;
                drives(&mut l.is, &self.x.net, *lane, turns, *v, dt);
                fleet::lie(&mut l.is, m.floor);
                let s = l.is;
                if self.x.gives(id, &s) {
                    self.back(f, &s);
                    return false;
                }
                if l.secs < 60.0 {
                    f.put(s);
                    return true;
                }
                f.put(Shown { speed: 0.0, ..s });
                self.left.insert(id, self.x.clock);
                return false;
            }
            let people = m.people.iter().filter(|p| p.1.distance(at) < r + 1.0).map(|p| Block { at: p.1.as_dvec2(), way: Vec2::X, half: Vec2::splat(0.21), low: p.2, high: p.2 + 1.7, what: Struck::Person(p.0), holds: 40.0, kg: f32::MAX, vel: Vec2::ZERO });
            let blocks: Vec<Block> = others.chain(people).chain((m.stands)(&l.is, r)).collect();
            hits.extend(l.step(m.round, m.floor, &blocks, dt));
            f.put(l.is);
            // whoever drove it gets their breath again, and looks what is broken
            if l.still < 4.0 + (hash(id) % 5) as f32 {
                return true;
            }
            let s = Shown { speed: 0.0, lamps: l.is.lamps & cars::HEAD, ..l.is };
            f.put(s);
            if id != FAMILY && !s.hurt.dead && l.upright() {
                if self.x.gives(id, &s) {
                    self.back(f, &s);
                    return false;
                }
                if let Some(lane) = self.lane(at, Some(s.way()), 14.0) {
                    (l.is, l.how) = (s, How::Back { lane, v: 0.0, turns: false });
                    return true;
                }
            }
            self.left.insert(id, self.x.clock);
            false
        });
        on.append(&mut self.loose);
        self.loose = on;
        // one pushes the next
        let kg = |r: &Self, id: u32| r.loose.iter().find(|l| l.is.id == id).map_or(900.0, |l| l.is.make.sort().kg);
        let held = |id: u32| m.held.iter().any(|h| h.0 == id);
        hits.retain(|h| match h.what {
            Struck::Vehicle(o) if !held(o) => { let kg = kg(self, h.vehicle); self.struck(f, h, kg); false }
            Struck::Person(_) => true,
            _ => false,
        });
        hits
    }
    // which lane goes past there, about that way and for a while yet
    fn lane(&self, at: Vec2, way: Option<Vec2>, far: f32) -> Option<u32> {
        let n = &self.x.net;
        (0..n.lanes.len() as u32).filter_map(|l| {
            let on = n.lane_by(l, at.into());
            let (p, d) = n.lane_at(l, on);
            let off = Vec2::from(p).distance(at);
            (off < far && way.is_none_or(|w| Vec2::from(d).dot(w) > -0.2 && n.lanes[l as usize].long - on > 12.0)).then_some((off, l))
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|l| l.1)
    }
    // What was left somewhere goes home when nobody sees it: soon if it stands in a lane, after a day if it is in nobody's way
    fn tidies(&mut self, f: &mut Fleet, m: &Moves) {
        let now = self.x.clock;
        self.hurts.retain(|_, h| now - h.1 < DAY);
        let near = |p: Vec2| m.eyes.iter().map(|e| e.distance(p)).fold(f32::MAX, f32::min);
        if !self.placed {
            // (they began outside of the city, or everything was full)
            if let Some(e) = m.eyes.first().copied() {
                self.placed = f.find(FAMILY).is_some() || self.x.takes(FAMILY).is_some() && self.family(e);
            }
        }
        for s in f.held().copied().collect::<Vec<_>>() {
            let at = flat(s.at);
            if m.held.iter().any(|h| h.0 == s.id) || self.loose.iter().any(|l| l.is.id == s.id) || near(at) < UNSEEN {
                continue;
            }
            let old = self.left.get(&s.id).is_none_or(|t| now - t > DAY);
            let Some(l) = self.lane(at, None, if old { 80.0 } else { 2.5 }) else { continue };
            if s.id == FAMILY {
                if self.family(at) {
                    self.back(f, &Shown { hurt: Hurt { dead: false, ..s.hurt }, ..s });
                }
                continue;
            }
            // (somebody has come for it)
            let (p, d) = self.x.net.lane_at(l, self.x.net.lane_by(l, at.into()));
            if near(p.into()) > UNSEEN && self.x.gives(s.id, &Shown { at: Vec3::new(p.0, 0.0, p.1), turn: cars::towards(d.into()), speed: 0.0, ..s }) {
                self.back(f, &Shown { hurt: Hurt::default(), ..s });
            }
        }
    }
}
// one of them a little farther on, towards the middle of its lane. Where it cannot turn so sharply it goes back a little first
fn drives(s: &mut Shown, net: &lanes::Net, lane: u32, turns: &mut bool, v: f32, dt: f32) {
    let (at, way) = (flat(s.at), s.way());
    let size = s.make.sort().size;
    let to = Vec2::from(net.lane_at(lane, net.lane_by(lane, at.into()) + 5.0 + size.z * 0.3).0) - at;
    // (`left` turns the other way than from x to z)
    let (ahead, side) = (to.dot(way), -to.dot(left(way)));
    let off = side.abs().atan2(ahead);
    *turns = off > if *turns { 0.45 } else { 1.2 };
    let most = 1.0 / (size.z * 0.95);
    let (v, bend) = if *turns { (-v, -most * side.signum()) } else { (v, (2.0 * side / to.length_squared().max(1.0)).clamp(-most, most)) };
    let way = Vec2::from_angle(bend * v * dt).rotate(way);
    let at = at + way * (v * dt);
    (s.at.x, s.at.z, s.turn) = (at.x, at.y, cars::towards(way));
    (s.speed, s.rolled, s.steer) = (v, s.rolled + v * dt, (bend * size.z * 0.6).atan());
}

#[cfg(test)]
#[path = "joint_test.rs"]
mod tests;
