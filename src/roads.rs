// The streets of the city while the game runs: the traffic (traffic.rs), whoever plays and sits at a wheel or on a box (steer.rs), and what they run into,
// put together once in every step of the world. What is on the streets then stands in fleet.rs, where feet, cameras and the drawing ask for it.
//   The traffic is made on a thread of its own when a game begins, and goes by the clock of the people (folk.rs).
//   A vehicle a player gets into is taken out of the traffic. Left in a place at the kerb or in its lane it goes back into it; left elsewhere it stands
//   there, and the others go round it. One that is hit hard rolls on by itself until it rests.
// Places count from the middle of the city here, and nowhere else but in the files named above.
use crate::cars::{self, Hit, Make, Shown, Struck};
use crate::downtown::{self, Town};
use crate::drive::{Around, Asks, Block, Rig};
use crate::fleet::{self, boxes};
use crate::ride::Ride;
use crate::seat::{Came, Press, Seat, Table, Wish};
use crate::steer::{self, AtWheel, Hands, Rider};
use crate::traffic::{day, Body, News, Thing, Traffic, HOUR};
use crate::{creator::Scene, world};
use glam::{DVec2, Vec2, Vec3};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex};

const FAR: f32 = 900.0; // so far from a player vehicles are shown
const ME: u32 = u32::MAX - 8; // the players, for those who watch the road: this one and the next
// one that nobody steers and that was hit: it rolls until it rests
struct Loose {
    id: u32,
    rig: Box<Rig>,
    paint: u8,
    lamps: u8,
    worn: f32,
    rests: f32,
}
#[derive(Default)]
pub struct Roads {
    town: Option<Arc<Town>>,
    traffic: Option<Traffic>,
    making: Option<mpsc::Receiver<Traffic>>,
    wheel: [Option<AtWheel>; 2],
    beside: [Option<Rider>; 2], // in a vehicle the other one drives
    loose: Vec<Loose>,
    left: Vec<(u32, f32)>,      // what they have got out of and nobody has taken back yet, and when that is tried again
    struck: HashMap<u32, f32>,  // who was hit a moment ago
    list: Vec<Shown>,
    parked: (f32, Vec<Vec2>), // when the parked ones are looked through again at the latest, and from where that was last done
    pub bangs: Vec<(Vec3, Bang)>, // what is to be heard once: sound.rs takes them out
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bang { Door, Horn(f32), Call, Crash(f32) } // how heavy the car is, in tons; how fast it hit
// what can be heard of a vehicle. rpm 0: it has no engine that runs
pub struct Noise { pub id: u32, pub at: Vec3, pub make: Make, pub rpm: f32, pub gas: f32, pub v: f32, pub own: bool }
static ROADS: Mutex<Option<Roads>> = Mutex::new(None);
pub fn with<R>(f: impl FnOnce(&mut Roads) -> R) -> R {
    f(ROADS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
// from the middle of the city to where the simulation counts from, and back
fn here(t: &Town, p: Vec3) -> Vec3 {
    let q = world::to_local2(t.org + DVec2::new(p.x as f64, p.z as f64));
    Vec3::new(q.x, p.y, q.y)
}
fn there(t: &Town, p: Vec2) -> Vec2 {
    t.mine(world::to_abs2(p))
}
fn make_traffic(t: Arc<Town>, clock: f64) -> mpsc::Receiver<Traffic> {
    let (to, from) = mpsc::channel();
    let _ = std::thread::Builder::new().name("traffic".into()).spawn(move || {
        let t0 = std::time::Instant::now();
        let city = Arc::new(t.city.clone());
        let net = Arc::new(worldsim::lanes::of(&city));
        let folk = Arc::new(day::stand_in(&city, 7));
        let x = Traffic::new(city, net, folk, 7, (clock / 24.0).floor() as i32, clock.rem_euclid(24.0) as f32);
        println!("traffic: {} vehicles, {} of them on the way, after {:.1} s", x.cars.len(), x.count.now, t0.elapsed().as_secs_f32());
        let _ = to.send(x);
    });
    from
}
// what is in the way of somebody who drives: houses and what stands in the street, and the vehicles but those named
fn blocks(t: &Town, p: Vec2, r: f32, but: &[u32]) -> Vec<Block> {
    let mut o = t.walls_near(p, r);
    fleet::with(|f| f.near(p, r + 6.0).filter(|s| !but.contains(&s.id)).for_each(|s| o.extend(boxes(s).map(|b| steer::block(&b, s)))));
    o
}
impl Roads {
    // another game, another world
    pub fn clear(&mut self) {
        *self = Roads::default();
        fleet::with(|f| f.empty());
    }
    pub fn rides(&self, who: usize) -> bool {
        self.wheel[who].is_some() || self.beside[who].is_some()
    }
    // the vehicles that can be heard from there, the nearest first. Of those the townspeople drive nobody knows the gears: they are made up from how fast they go
    pub fn noises(&self, ears: &[Vec3], far: f32) -> Vec<Noise> {
        let Some(t) = self.town.as_ref() else { return vec![] };
        let mut o: Vec<Noise> = self.wheel.iter().flatten().map(|w| {
            let (rpm, gas) = match &w.drive { steer::Drive::Engine(r) if r.running => (r.rpm, r.gas), _ => (0.0, 0.0) };
            Noise { id: w.by.car, at: here(t, w.shown().at), make: w.make(), rpm, gas, v: w.speed().abs(), own: true }
        }).collect();
        for e in ears {
            fleet::with(|f| for s in f.near(there(t, flat(*e)), far) {
                let goes = s.speed.abs() > 0.2;
                if o.iter().any(|n| n.id == s.id) || !goes && self.traffic.as_ref().is_none_or(|x| x.parked(s.id)) || self.left.iter().any(|l| l.0 == s.id) { continue }
                let g = s.speed.abs() / 6.5;
                let rpm = if !s.make.engine() { 0.0 } else if goes { 1100.0 + (g - g.floor().min(4.0)) * 1300.0 } else { 800.0 };
                o.push(Noise { id: s.id, at: here(t, s.at), make: s.make, rpm, gas: if goes { 0.35 } else { 0.0 }, v: s.speed.abs(), own: false });
            });
        }
        let near = |n: &Noise| ears.iter().map(|e| e.distance_squared(n.at)).fold(f32::MAX, f32::min);
        o.sort_by(|a, b| b.own.cmp(&a.own).then(near(a).total_cmp(&near(b))));
        o
    }
    pub fn count(&self) -> Option<(usize, u32)> {
        self.traffic.as_ref().map(|t| (t.cars.len(), t.count.now))
    }
    // ---- getting on and off
    // what they could get on from where they stand: which vehicle, which seat, from which side
    fn reach(&self, sc: &Scene) -> Option<(Shown, u8, bool)> {
        let t = self.town.as_ref()?;
        let me = there(t, sc.place);
        let taken = |car: u32, seat: u8| self.wheel.iter().flatten().map(|w| w.by).chain(self.beside.iter().flatten().copied()).any(|r| r.car == car && r.seat == seat);
        fleet::with(|f| {
            // (somebody of the town sits in those that are on the way)
            // (nobody can ride a bicycle or push a cart yet)
            let l: Vec<Shown> = f.near(me, 9.0).filter(|s| !matches!(s.make.sort().pull, cars::Pull::Pedals | cars::Pull::Hand)).filter(|s| self.traffic.as_ref().is_none_or(|x| x.parked(s.id) || f.get(s.id).is_some())).copied().collect();
            let (id, seat, left) = steer::reach(me, l.iter(), &|c, k| !taken(c, k) && (k == 0 || taken(c, 0)))?;
            let s = *l.iter().find(|s| s.id == id)?;
            ((s.at.y - sc.act.ground()).abs() < 1.0).then_some((s, seat, left))
        })
    }
    // what the screen says of it
    pub fn hint(&self, sc: &Scene) -> Option<(&'static str, &'static str)> {
        let (s, seat, _) = self.reach(sc)?;
        Some((if s.make.engine() { "Get in" } else { "Get on" }, if seat == 0 { s.make.sort().name } else { "beside the driver" }))
    }
    fn gets_on(&mut self, me: &mut Seat, sc: &mut Scene) -> bool {
        let (Some((s, seat, left)), Some(t)) = (self.reach(sc), self.town.clone()) else { return false };
        if seat > 0 {
            self.beside[me.who] = Some(Rider::new(s.id, seat, left));
        } else {
            let Some(w) = AtWheel::new(&s, left, t.city.year as i16) else { return false };
            if let Some(x) = &mut self.traffic {
                x.takes(s.id);
            }
            self.left.retain(|l| l.0 != s.id);
            self.loose.retain(|l| l.id != s.id);
            fleet::with(|f| f.put(s));
            self.wheel[me.who] = Some(w);
        }
        let half = s.make.sort().size * 0.5;
        me.ride = Some(Ride::new(me.who, here(&t, s.at), s.turn, half));
        if s.make.engine() { self.bangs.push((here(&t, s.at), Bang::Door)) }
        true
    }
    // A key of somebody who sits there. What the screen is to say of it
    fn pressed(&mut self, me: &mut Seat, p: Press) -> Option<&'static str> {
        let t = self.town.clone()?;
        let who = me.who;
        let floor = |s: &Shown, q: Vec2| { let y = t.high(q); (y - s.at.y).abs() < 1.2 && t.out(q, y, 0.3, 1.8, 0.4).length() < 0.35 };
        match p {
            Press::Use => {
                if let Some(w) = &mut self.wheel[who] {
                    let s = w.shown();
                    return Some(if w.off(&|q| floor(&s, q)) { "Gets off" } else { "Not while it moves, or there is no room" });
                }
                let s = self.shown(self.beside[who]?.car)?;
                let r = self.beside[who].as_mut()?;
                Some(if r.off(&s, &|q| floor(&s, q)) { "Gets off" } else { "Not while it moves, or there is no room" })
            }
            Press::Hop | Press::Emote => { let w = self.wheel[who].as_mut()?; w.horn = 0.5; let k = w.make(); self.bangs.push((here(&t, w.shown().at), if k.engine() { Bang::Horn(k.sort().kg / 1000.0) } else { Bang::Call })); Some(if w.make().engine() { "Horn" } else { "Calls out" }) }
            Press::Swap => { self.wheel[who].as_mut()?.light(); Some("Lamps") }
            _ => None,
        }
    }
    fn shown(&self, car: u32) -> Option<Shown> {
        self.wheel.iter().flatten().find(|w| w.by.car == car).map(|w| w.shown()).or_else(|| fleet::with(|f| f.seen().find(|s| s.id == car).copied()))
    }
    // ---- a step of it all
    fn step(&mut self, t: &mut Table, w: &[Wish; 2], came: &mut Came, dt: f32) {
        let town = downtown::get();
        if self.town.as_ref().map(Arc::as_ptr) != town.as_ref().map(Arc::as_ptr) {
            self.clear();
            self.town = town;
        }
        let Some(town) = self.town.clone() else { return };
        let clock = t.folk.clock;
        self.clocked(&town, clock);
        self.struck.retain(|_, s| { *s -= dt; *s > 0.0 });
        let wet = t.folk.rain.clamp(0.0, 1.0);
        self.wheels(&town, t, w, came, wet, dt);
        self.rolls(&town, wet, dt);
        self.people(&town, t, came);
        self.goes(&town, t, dt);
        self.sits(&town, t);
        crate::lamps::set_round(self.traffic.as_ref().map_or(clock * HOUR, |x| x.clock));
    }
    // the traffic is there, and it is as late there as it is here
    fn clocked(&mut self, t: &Arc<Town>, clock: f64) {
        if let Some(x) = self.making.as_ref().and_then(|m| m.try_recv().ok()) {
            (self.traffic, self.making) = (Some(x), None);
        }
        let now = clock * HOUR;
        // (they have slept, worked or gone back to an older game)
        if self.traffic.as_ref().is_some_and(|x| now < x.clock - 5.0 || now > x.clock + 30.0 * HOUR) {
            self.traffic = None;
        }
        let Some(x) = &mut self.traffic else {
            if self.making.is_none() {
                self.making = Some(make_traffic(t.clone(), clock));
            }
            return;
        };
        if now > x.clock + 20.0 {
            x.skip(now - x.clock);
        }
    }
    // whoever has a wheel in their hands
    fn wheels(&mut self, town: &Town, t: &mut Table, w: &[Wish; 2], came: &mut Came, wet: f32, dt: f32) {
        for who in 0..2 {
            let asks = if who == t.me.who { &w[0] } else { &w[1] };
            let Some(mut a) = self.wheel[who].take() else { continue };
            let car = a.by.car;
            let ground = |p: DVec2| town.rolls(p.as_vec2());
            let around = Around { ground: &ground, wet, frost: false };
            let but: Vec<u32> = std::iter::once(car).chain(self.loose.iter().map(|l| l.id)).collect();
            let hits = if asks.menu {
                a.step(&Hands { hand: true, ..Default::default() }, &around, &|p, r| blocks(town, p, r, &but), dt)
            } else {
                a.step(&Hands { wheel: asks.wheel.clamp(-1.0, 1.0), gas: asks.gas.clamp(-1.0, 1.0), hand: asks.hand }, &around, &|p, r| blocks(town, p, r, &but), dt)
            };
            for h in hits.iter().filter(|h| h.speed > 0.8) {
                let k = (h.speed / 9.0).clamp(0.2, 1.0);
                came.rumble.push((who, k * 0.8, k, 0.18));
                self.bangs.push((here(town, a.shown().at), Bang::Crash(h.speed)));
                if let Struck::Vehicle(o) = h.what {
                    self.sets_loose(o, h.speed);
                }
            }
            // two that are both free to move
            if let steer::Drive::Engine(r) = &mut a.drive {
                for l in &mut self.loose {
                    if let Some(h) = r.crash(&mut l.rig, dt) {
                        l.rests = 0.0;
                        let k = (h.speed / 9.0).clamp(0.0, 1.0);
                        came.rumble.push((who, k * 0.8, k, 0.18));
                    }
                }
            }
            let s = a.shown();
            if a.by.gone() {
                if s.make.engine() { self.bangs.push((here(town, s.at), Bang::Door)) }
                self.left.push((car, 0.0));
            } else {
                self.wheel[who] = Some(a);
            }
            fleet::with(|f| f.put(s));
        }
        for r in self.beside.iter_mut().flatten() {
            r.step(dt);
        }
    }
    // hit hard, it is nobody's any more until it rests
    fn sets_loose(&mut self, id: u32, speed: f32) {
        let had = self.wheel.iter().flatten().any(|w| w.by.car == id) || self.loose.iter().any(|l| l.id == id);
        if speed < 1.0 || had {
            return;
        }
        let Some(s) = fleet::with(|f| f.get(id).copied()).or_else(|| self.shown(id)) else { return };
        let Some(rig) = Rig::from(&s) else { return };
        if let Some(x) = &mut self.traffic {
            x.takes(id);
        }
        self.left.retain(|l| l.0 != id);
        fleet::with(|f| f.put(s));
        self.loose.push(Loose { id, rig: Box::new(rig), paint: s.paint, lamps: s.lamps & cars::HEAD, worn: s.worn, rests: 0.0 });
    }
    fn rolls(&mut self, town: &Town, wet: f32, dt: f32) {
        let ground = |p: DVec2| town.rolls(p.as_vec2());
        let w = Around { ground: &ground, wet, frost: false };
        let ids: Vec<u32> = self.loose.iter().map(|l| l.id).chain(self.wheel.iter().flatten().map(|w| w.by.car)).collect();
        for k in 0..self.loose.len() {
            let (a, b) = self.loose.split_at_mut(k + 1);
            let l = &mut a[k];
            l.rig.step(&Asks { gas: 0.0, steer: 0.0, hand: true }, &w, dt);
            let f = l.rig.foot();
            for o in blocks(town, Vec2::new(f.x as f32, f.z as f32), 6.0 + l.rig.vel.length() * dt, &ids) {
                l.rig.meet(&o, dt);
            }
            for o in b {
                l.rig.crash(&mut o.rig, dt);
            }
            l.rests = if l.rig.vel.length() < 0.08 { l.rests + dt } else { 0.0 };
            let mut s = l.rig.shown(l.id, l.paint, l.lamps);
            s.worn = l.worn;
            fleet::with(|f| f.put(s));
        }
        let (done, on): (Vec<Loose>, Vec<Loose>) = self.loose.drain(..).partition(|l| l.rests > 2.0);
        self.loose = on;
        self.left.extend(done.iter().map(|l| (l.id, 0.0)));
    }
    // who is run over by a player, and who by the others. Speed is what hurts
    fn people(&mut self, town: &Town, t: &mut Table, came: &mut Came) {
        let mut hits: Vec<(u32, Vec2, f32, Option<usize>)> = vec![]; // whom, which way, how fast, by which player
        for (who, w) in self.wheel.iter().enumerate().filter_map(|w| Some((w.0, w.1.as_ref()?))) {
            let v = w.vel();
            let v = flat(v);
            if v.length() < 1.2 {
                continue;
            }
            let s = w.shown();
            let l: Vec<fleet::Bulk> = boxes(&s).collect();
            for n in t.npcs.npcs.iter().filter(|n| !n.hidden) {
                let (p, y) = (there(town, n.scene.place), n.scene.act_ground());
                let hit = |b: &fleet::Bulk| { let q = p - b.at; q.dot(b.way).abs() < b.half.x + 0.28 && q.dot(b.way.perp()).abs() < b.half.y + 0.28 && y < b.high && y + 1.6 > b.low };
                if !self.struck.contains_key(&n.id) && l.iter().any(hit) {
                    hits.push((n.id, v.normalize(), v.length(), Some(who)));
                }
            }
        }
        if let Some(x) = &mut self.traffic {
            for n in x.news.drain(..) {
                if let News::Hit { hit: Hit { what: Struck::Person(id), speed, way, .. }, .. } = n {
                    hits.push((id, way, speed, None));
                }
            }
        }
        for (id, way, v, by) in hits {
            if self.struck.insert(id, 1.5).is_some() {
                continue;
            }
            let push = Vec3::new(way.x, 0.05, way.y) * (620.0 * v).min(8700.0);
            if id >= ME {
                // one of the players on foot
                let who = (id - ME) as usize;
                let fall = |sc: &mut Scene| {
                    sc.world_shove(crate::creator::stage::body::PART_CHEST, push, 0.12);
                    if v > 2.5 {
                        sc.world_fell(Vec3::new(way.x, 0.0, way.y));
                    }
                };
                if t.me.who == who { fall(t.sc) } else { t.second(|t| fall(t.sc)); }
                came.rumble.push((who, 0.8, 0.9, 0.3));
                continue;
            }
            if let Some(n) = t.npcs.npcs.iter_mut().find(|n| n.id == id) {
                n.scene.world_shove(crate::creator::stage::body::PART_CHEST, push, 0.12);
                (n.hit_cd, n.goal) = (0.6, None);
                if v > 2.5 {
                    n.scene.world_fell(Vec3::new(way.x, 0.0, way.y));
                }
            }
            // whoever plays answers for it, as for a blow
            if let Some(who) = by {
                came.rumble.push((who, 0.4, 0.5, 0.15));
                let harm = (v / 14.0).powi(2);
                if harm > 0.03 {
                    let dead = if t.me.who == who { t.folk.beaten(t.npcs, t.sc, who, id, harm) } else { t.second(|t| t.folk.beaten(t.npcs, t.sc, who, id, harm)).flatten() };
                    came.dead.extend(dead.map(|d| (who, d)));
                }
            }
        }
    }
    // the others go on, and everything is shown where it is now
    fn goes(&mut self, town: &Town, t: &mut Table, dt: f32) {
        let mut eyes = vec![there(town, flat(t.me.pos))];
        if let Some(o) = t.other.as_ref() {
            eyes.push(there(town, flat(o.pos)));
        }
        let Some(x) = &mut self.traffic else {
            self.list.clear();
            return;
        };
        x.bodies.clear();
        let rides = [0, 1].map(|k| self.wheel[k].is_some() || self.beside[k].is_some());
        let mut walks = |id: u32, sc: &Scene| {
            let (p, go) = (there(town, sc.place), sc.world_speed());
            // (on the road, or there in a moment)
            if town.on_road(p) || town.on_road(p + go * 0.8) {
                x.bodies.push(Body { id, at: p, go });
            }
        };
        if !rides[t.me.who] {
            walks(ME + t.me.who as u32, t.sc);
        }
        if let (Some(g), false) = (&t.npcs.guest, rides[1 - t.me.who]) {
            walks(ME + 1 - t.me.who as u32, &g.scene);
        }
        t.npcs.npcs.iter().filter(|n| !n.hidden).for_each(|n| walks(n.id, &n.scene));
        // what is not the traffic's stands or moves in its way
        x.things.clear();
        fleet::with(|f| x.things.extend(f.ours().map(|s| {
            let size = s.make.sort().size;
            Thing { id: s.id, at: flat(s.at), way: s.way(), half: Vec2::new(size.z, size.x) * 0.5, go: s.way() * s.speed }
        })));
        x.step(dt as f64, &eyes);
        // whoever left one somewhere: does the town take it back
        for l in &mut self.left {
            l.1 -= dt;
        }
        let mut back = vec![];
        for l in self.left.iter_mut().filter(|l| l.1 <= 0.0) {
            l.1 = 1.0;
            if fleet::with(|f| f.get(l.0).copied()).is_none_or(|s| x.gives(l.0, &s)) {
                back.push(l.0);
            }
        }
        self.left.retain(|l| !back.contains(&l.0));
        back.iter().for_each(|b| { fleet::with(|f| f.take(*b)); });
        self.list.clear();
        for e in &eyes {
            x.moves(*e, FAR, &mut self.list);
        }
        let mut l = std::mem::take(&mut self.list);
        let mut again = fleet::with(|f| f.says(l.iter().copied(), eyes[0], dt, &|p| town.high(p))) || !back.is_empty();
        // (hundreds stand at the kerbs, and seldom one of them goes)
        self.parked.0 -= dt;
        again |= self.parked.0 <= 0.0 || self.parked.1.len() != eyes.len() || self.parked.1.iter().zip(&eyes).any(|(a, b)| a.distance(*b) > 40.0);
        if again {
            l.clear();
            for e in &eyes {
                x.rests(*e, FAR, &mut l);
            }
            fleet::with(|f| f.rests(&l, &|p| town.high(p)));
            self.parked = (3.0, eyes);
        }
        self.list = l;
    }
    // each on their seat, and the middle of their picture goes along
    fn sits(&mut self, town: &Town, t: &mut Table) {
        self.sits_one(town, t.me, t.sc);
        let me = &mut *self;
        t.second(|t| me.sits_one(town, t.me, t.sc));
        // (whoever was set down somewhere else, or has gone, has left it where it stands)
        for who in 0..2 {
            let still = std::iter::once(&*t.me).chain(t.other.as_deref()).any(|m| m.who == who && m.ride.is_some());
            if !still {
                self.beside[who] = None;
                if let Some(w) = self.wheel[who].take() {
                    fleet::with(|f| f.put(Shown { speed: 0.0, ..w.shown() }));
                    self.left.push((w.by.car, 0.0));
                }
            }
        }
    }
    fn sits_one(&mut self, town: &Town, me: &mut Seat, sc: &mut Scene) {
        if me.ride.is_none() {
            return;
        }
        let who = me.who;
        // (put down somewhere else, by a new life or the map: then that is where they are)
        if me.ride.as_ref().is_some_and(|r| flat(r.at).distance(sc.place) > 15.0) {
            let at = Vec3::new(sc.place.x, downtown::ground(sc.place.x, sc.place.y), sc.place.y);
            return self.stands(me, sc, Some(at));
        }
        let by = self.wheel[who].as_ref().map(|w| w.by).or(self.beside[who]);
        let s = by.and_then(|b| self.shown(b.car));
        let (Some(by), Some(s)) = (by, s) else { return self.stands(me, sc, None) };
        let (seat, ground) = by.sits(&s);
        if by.gone() {
            self.beside[who] = None;
            return self.stands(me, sc, Some(here(town, Vec3::new(ground.x, town.high(flat(ground)), ground.z))));
        }
        let k = by.on * by.on * (3.0 - 2.0 * by.on);
        let p = here(town, ground.lerp(seat, k));
        // (what their feet rest on: on a box a board, in a car its floor)
        let rest = if s.make.engine() && s.make.sort().size.y < 1.75 { 0.27 } else { 0.42 };
        let low = ground.y + (seat.y - rest - ground.y) * k;
        let ahead = s.way();
        sc.rides(p, low, rest - 0.09, ahead.x.atan2(ahead.y), by.on);
        let r = me.ride.as_mut().unwrap();
        (r.at, r.turn) = (here(town, s.at), s.turn);
        r.vel = s.turn * Vec3::Z * s.speed;
        let e = steer::seats(s.make)[by.seat as usize];
        r.eye = Some(Vec3::new(e[0], e[1] + 0.64, e[2] + 0.12));
    }
    // on their feet again
    fn stands(&mut self, me: &mut Seat, sc: &mut Scene, at: Option<Vec3>) {
        me.ride = None;
        let p = at.unwrap_or(Vec3::new(sc.place.x, sc.act.ground(), sc.place.y));
        sc.gets_off(p);
        me.arm = me.orbit_dist;
    }
}
// ---- somebody who drives by themselves, for films and trials (speed.rs): along the lanes, straight on where that goes, behind the others, and not over red
pub struct Guide {
    line: Vec<Vec2>,
    on: usize,
    lines: Vec<(usize, u32)>, // where a lane ends, and which
    stuck: i32, // for so many pictures it has not moved though it should; below 0: they back out
}
impl Roads {
    // parked ones near a place that one can get on: beside its door, and which way it stands
    pub fn stand_near(&self, p: Vec2, r: f32, ok: &dyn Fn(Make) -> bool) -> Option<(DVec2, Vec2, Make)> {
        let (t, x) = (self.town.as_ref()?, self.traffic.as_ref()?);
        let room = |f: &fleet::Fleet, s: &Shown| { let q = flat(s.at) + s.way() * (s.make.sort().size.z * 0.5 + 3.0); !f.near(q, 8.0).filter(|o| o.id != s.id).any(|o| boxes(o).any(|b| (q - b.at).dot(b.way).abs() < b.half.x + 3.0 && (q - b.at).dot(b.way.perp()).abs() < b.half.y + 0.8)) };
        let l: Vec<Shown> = fleet::with(|f| f.near(p, r).filter(|s| room(f, s) && ok(s.make) && x.parked(s.id) && !matches!(s.make.sort().pull, cars::Pull::Pedals | cars::Pull::Hand)).copied().collect());
        let mut l: Vec<(f32, Vec2, Vec2, Make)> = l.iter().flat_map(|s| [true, false].into_iter().filter_map(|left| {
            let d = steer::door(s, 0, left)?;
            let y = t.high(d);
            let street = (0..x.net.lanes.len() as u32).any(|l| { let m = x.net.lane_by(l, flat(s.at).into()); let (q, w) = x.net.lane_at(l, m); Vec2::new(w.0, w.1).dot(s.way()) > 0.7 && Vec2::new(q.0, q.1).distance(flat(s.at)) < 6.0 && x.net.lanes[l as usize].long - m > 30.0 });
            (street && t.out(d, y, 0.28, 1.8, 0.4).length() < 0.1).then_some((d.distance(p), d, s.way(), s.make))
        })).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        l.first().map(|l| (t.org + l.1.as_dvec2(), l.2, l.3))
    }
    pub fn guide(&self, who: usize) -> Option<Guide> {
        let (x, s) = (self.traffic.as_ref()?, self.wheel[who].as_ref()?.shown());
        let (p, way, n) = (flat(s.at), s.way(), &x.net);
        let v2 = |p: (f32, f32)| Vec2::new(p.0, p.1);
        let mut l = (0..n.lanes.len() as u32).filter_map(|l| { let m = n.lane_by(l, p.into()); let (q, d) = n.lane_at(l, m); (v2(d).dot(way) > 0.7).then_some((v2(q).distance(p), l, m)) }).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let (mut line, mut lines) = (vec![], vec![]);
        let mut from = l.2 + 9.0;
        for k in 0..30 {
            let long = n.lanes[l.1 as usize].long;
            while from < long { line.push(v2(n.lane_at(l.1, from).0)); from += 1.0 }
            lines.push((line.len(), l.1));
            use worldsim::lanes::Way::*;
            let Some(t) = n.turns_of(l.1).min_by_key(|t| match (n.turns[*t as usize].way, k % 3) { (Right, 1) => 0, (Straight, _) => 1, (Right, _) => 2, (Left, _) => 3, (Back, _) => 9 }) else { break };
            let t0 = &n.turns[t as usize];
            let mut at = 0.0;
            while at < t0.long { line.push(v2(n.turn_at(t, at).0)); at += 1.0 }
            (l.1, from) = (t0.to, 0.0);
        }
        Some(Guide { line, on: 0, lines, stuck: 0 })
    }
    // the wheel and the pedals
    pub fn steers(&self, who: usize, g: &mut Guide) -> Option<(f32, f32)> {
        let (x, w) = (self.traffic.as_ref()?, self.wheel[who].as_ref()?);
        let s = w.shown();
        let (p, ahead, v) = (flat(s.at), s.way(), w.speed());
        let l = &g.line;
        while g.on + 2 < l.len() && (l[g.on] - p).dot(l[g.on + 1] - l[g.on]) < 0.0 { g.on += 1 }
        let at = |k: usize| l[(g.on + k).min(l.len() - 1)];
        let to = at(3 + (v.max(0.0) * 0.7) as usize) - p;
        let wheel = (ahead.perp_dot(to.normalize_or(ahead)) * 2.4).clamp(-1.0, 1.0);
        // so fast the bends ahead let them, with room to stop before a red light and before whoever is there
        let mut most = if s.make.engine() { 11.0f32 } else { 3.2 };
        let brake = if s.make.engine() { 2.2f32 } else { 0.8 };
        for k in (2..46).step_by(2) {
            let (a, b, c) = (at(k), at(k + 3), at(k + 6));
            let bend = (b - a).normalize_or(ahead).perp_dot((c - b).normalize_or(ahead)).abs().asin() / 3.0;
            most = most.min(((1.7 / bend.max(1e-3)).min(400.0) + 2.0 * brake * k as f32).sqrt());
        }
        let nose = s.make.sort().size.z * 0.5;
        let mut stop = |far: f32| most = most.min((2.0 * brake * (far - 1.0).max(0.0)).sqrt());
        if let Some((e, lane)) = g.lines.iter().find(|e| e.0 > g.on + nose as usize) {
            if x.net.shows(*lane, x.clock) != worldsim::lanes::Light::Green { stop((*e - g.on) as f32 - nose) }
        }
        fleet::with(|f| for o in f.near(p, 45.0).filter(|o| o.id != s.id) {
            for k in 1..36 {
                if boxes(o).any(|b| { let q = at(k) - b.at; q.dot(b.way).abs() < b.half.x + 1.0 && q.dot(b.way.perp()).abs() < b.half.y + 1.0 }) { stop(k as f32 - nose - 1.5); break }
            }
        });
        let gas = if most < 0.4 { if v > 0.15 { -1.0 } else { 0.0 } } else if v < most - 0.4 { ((most - v) * 0.4).clamp(0.25, 0.8) } else if v > most + 0.6 { -((v - most) * 0.35).clamp(0.2, 1.0) } else { 0.12 };
        g.stuck += if g.stuck < 0 || gas > 0.0 && v.abs() < 0.2 { 1 } else { -g.stuck };
        if g.stuck > 40 { g.stuck = -100 }
        Some(if g.stuck < 0 { (-wheel.signum(), -0.45) } else { (wheel, gas) })
    }
    pub fn on(&self, who: usize) -> f32 {
        self.wheel[who].as_ref().map_or(0.0, |w| w.by.on)
    }
}
// ---- what seat.rs calls
pub fn step(t: &mut Table, w: &[Wish; 2], came: &mut Came, dt: f32) {
    with(|r| r.step(t, w, came, dt));
}
pub fn gets_on(me: &mut Seat, sc: &mut Scene) -> bool {
    with(|r| r.gets_on(me, sc))
}
pub fn pressed(me: &mut Seat, p: Press) -> Option<&'static str> {
    with(|r| r.pressed(me, p))
}
