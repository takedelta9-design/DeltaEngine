// The traffic of a city: every vehicle there is, where it stands, and on which errand it is on its way. Nobody vanishes and nobody comes out of nothing:
// a vehicle stands in a place at the kerb or in a yard, sets out because somebody has somewhere to go (day.rs), and stands somewhere else afterwards.
//   Far from the players a vehicle is an entry in the queue of its lane: it may leave the lane when it can have got to its end, when the light is green, when the
//   one ahead has gone, and when there is room in the next one. So jams, delays and full crossings are there without anybody looking, for next to nothing.
//   Near a player it drives by eye (near.rs): keeps its lane and its distance, waits for the light, gives way, brakes for people, parks. A crossing of
//   streets belongs to the near ones as soon as one of its streets does.
//   Lanes, turns, lights and ways come from worldsim's lanes.rs. Nothing in here draws or needs the engine; places are those of the city.
use crate::cars::{Hit, Make, Pull};
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::sync::Arc;
use worldsim::city::{City, NONE};
use worldsim::grid::{hash, unit};
use worldsim::lanes::{Light, Net, On, Rule};

#[path = "traffic/day.rs"]
pub mod day;
#[path = "traffic/near.rs"]
pub mod near;
#[path = "traffic/shown.rs"]
mod shown;
#[cfg(test)]
#[path = "traffic/tests.rs"]
mod tests;
use day::{Folk, Has, Trip, Why, DAY};
use near::{Near, Pose};

pub const HOUR: f64 = worldsim::lanes::HOUR as f64;
pub const TICK: f64 = 0.1;
const HOT: f32 = 450.0; // so near to a player they drive by eye
const COLD: f32 = 520.0; // and farther than this no more
const GAP: f32 = 2.0; // between two that stand one behind the other
const CELL: f32 = 48.0;

fn v2(p: (f32, f32)) -> Vec2 { Vec2::new(p.0, p.1) }
fn right(d: Vec2) -> Vec2 { Vec2::new(-d.y, d.x) }

// where a vehicle can be left
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stand {
    Bay(u32),  // a place at the kerb: `Net::bays`. A long one takes the next, too
    Yard(u32), // on the ground of a building
    Out(u32),  // out of the city, by that crossing
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum At {
    Stands(Stand),
    Queue(u32, f64), // in that lane, since when
    Near,
    Gone, // with a player
}
// on the way
#[derive(Clone, Debug)]
struct Go {
    trip: Trip,
    way: Vec<u32>, // the roads
    leg: usize,
    goal: Stand,
    end: On,       // the lane of the goal, and where on it
    waited: f32,   // at this crossing so far, seconds
    needs: Option<Vec<(u32, f32, f32)>>, // the pieces of lanes it is in the way on while it gets out of its place, or into the next
    due: f64,      // when it would be there if nothing held it up
}
pub struct Car {
    pub make: Make,
    pub paint: u8,
    pub worn: f32,
    pub long: f32,
    pub wide: f32,
    pace: f32,  // what its driver goes at the most
    acc: f32,
    brake: f32,
    gap: f32,   // seconds behind the one ahead
    calm: f32,  // 0 hot-tempered .. 1 patient
    at: At,
    go: Option<Go>,
    near: Option<Box<Near>>,
    park: near::Park,
    late: VecDeque<Trip>, // what it should have set out for already
    rolled: f32,
    lies: Option<Pose>, // not quite in the middle of its place: a player has left it so
    missed: bool,       // it was not there, and somebody knows
}
impl Car {
    fn horses(&self) -> bool { matches!(self.make.sort().pull, Pull::Horses(_) | Pull::Hand) }
    // into a place at the kerb without going back
    fn forward(&self) -> bool { self.horses() || self.long < 2.0 }
    // two places at the kerb
    fn two(&self) -> bool { self.long > 5.2 }
}
#[derive(Default)]
struct Queue {
    cars: VecDeque<u32>,
    used: f32,   // metres
    next: f64,   // when the next one may leave
    asked: bool, // an event for its head is under way
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Ev {
    Go(u32),   // a trip of today
    Again(u32), // a vehicle that could not set out
    Head(u32), // whoever is first in that lane
    Stop(u32, u32), // a vehicle is at its goal in that lane
}
// somebody has the right to use a turn
#[derive(Clone, Copy, Debug)]
struct Hold { car: u32, turn: u32, to: f32, until: f64 } // to: so far for the time being
// what others make of the traffic. Vehicles are called by the number of their owner's list (`Owned::id`)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum News {
    Horn { car: u32, at: Vec2 },
    Missing { car: u32, who: Has },  // whoever it belongs to wanted to set out with it, and it was not there
    Hit { by: Has, hit: Hit },       // a vehicle of the traffic ran into somebody or something
    There { car: u32, who: u32, why: Why, lot: u32, late: f32 }, // somebody has got there, so many seconds later than they had to
}
// something that lies or stands in the street: a vehicle a player has left there, somebody who lies on the ground
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thing { pub id: u32, pub at: Vec2, pub way: Vec2, pub half: Vec2, pub go: Vec2 } // half: along `way`, across it. go: how fast it moves, m/s
// somebody on foot, on the road or about to step onto it
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Body { pub id: u32, pub at: Vec2, pub go: Vec2 }

pub struct Traffic {
    pub city: Arc<City>,
    pub net: Arc<Net>,
    pub folk: Arc<Folk>,
    pub clock: f64, // seconds since the midnight before the first day
    pub cars: Vec<Car>,
    pub news: Vec<News>,
    pub bodies: Vec<Body>, // whoever is on the roads on foot, told anew before each step
    seed: u32,
    today: i32,
    trips: Vec<Trip>,
    lanes: Vec<Queue>,
    events: BinaryHeap<Reverse<(u64, u32, Ev)>>,
    told: u32,
    // ---- near
    hot: Vec<bool>,           // whoever is on that lane drives by eye: every lane near a player, and every one that leads to a crossing of such a one
    core: Vec<bool>,          // the first of these
    meets: Vec<Vec<u32>>,     // of every crossing: its lanes
    near_nodes: Vec<bool>,
    on: Vec<Vec<u32>>,         // who is on each of the near lanes, from the front to the back
    holds: Vec<Vec<Hold>>,     // of every crossing
    begs: Vec<Option<(u32, u32, f64)>>, // of every crossing: who has waited too long there, for which turn, and until when they are let in
    narrow: HashMap<u32, (u32, f64)>, // of streets shorter than a vehicle: whose turn it is there, and until when
    claims: Vec<Vec<(u32, f32, f32)>>, // of every lane: a piece of it that somebody uses who does not go along it
    walls: Vec<(near::Piece, Wall)>,
    pub things: Vec<Thing>,    // told anew before each step, as `bodies` are
    drives: HashMap<u32, u32>, // the way into a yard, and who is on it
    shares: HashMap<u32, u32>, // and with which other yard it shares that
    live: Vec<u32>,
    wants: Vec<u32>,           // near, and wants to get out into the street
    ticks: u32,
    rest: f64,
    lies: Vec<(Vec2, f32)>,    // of every lane: its middle, and how far it reaches from there
    busy: Vec<f32>,            // of every road: how much longer it takes
    // ---- places to stand
    taken: Vec<u32>,           // of every bay: by whom
    yards: Vec<u16>,           // of every building: how many are in there
    bays: HashMap<(i32, i32), Vec<u32>>,
    rooms: HashMap<(i32, i32), Vec<u32>>, // buildings with a yard
    numbers: HashMap<u32, u32>, // from the number of a vehicle to its place in `cars`
    pub count: Count,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Count { pub begun: u32, pub ended: u32, pub events: u64, pub ways: u32, pub most: u32, pub now: u32, pub red: u32, pub passed: u32, pub changed: u32, pub gave_up: u32, pub kept: u32, pub no_home: u32, pub no_place: u32, pub no_way: u32 } // the last three: vehicles without a place for the night, trips nobody could make
#[derive(Clone, Copy, Debug)]
struct Wall { a: f32, b: f32, side: (f32, f32), go: f32, id: u32 } // from where to where on the lane, across it, and how fast it goes along

fn cell(p: Vec2) -> (i32, i32) { ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32) }
fn key(t: f64) -> u64 { (t * 1000.0).max(0.0) as u64 }

impl Traffic {
    // `hour`: of the first day, when it begins; the hours before that are gone through quickly, so that whoever should be on the way is
    pub fn new(city: Arc<City>, net: Arc<Net>, folk: Arc<Folk>, seed: u32, day: i32, hour: f32) -> Traffic {
        let mut parks: HashMap<Make, near::Park> = HashMap::new();
        let cars = folk.owned.iter().map(|o| {
            let s = o.make.sort();
            let d = |k: u32| unit(hash(o.id ^ seed ^ k.wrapping_mul(0x9e37_79b9)));
            let (acc, brake) = match s.pull { Pull::Engine if s.kg > 2400.0 => (1.0, 1.8), Pull::Engine => (if s.years.0 < 1925 { 0.9 } else { 1.7 }, if s.years.0 < 1925 { 1.5 } else { 2.2 }), Pull::Pedals => (0.8, 2.0), _ => (0.6, 1.3) };
            let two = s.size.z > 5.2;
            let park = *parks.entry(o.make).or_insert_with(|| near::parking(s.size.z, s.size.x, two, matches!(s.pull, Pull::Horses(_) | Pull::Hand)));
            Car {
                park, make: o.make, paint: o.paint, worn: o.worn, long: s.size.z, wide: s.size.x, pace: s.usual * (0.88 + 0.26 * d(1)), acc, brake, gap: 0.9 + 0.7 * d(2), calm: d(3),
                at: At::Stands(Stand::Out(NONE)), go: None, near: None, late: VecDeque::new(), rolled: d(4) * 9.0, lies: None, missed: false,
            }
        }).collect();
        let n = net.lanes.len();
        let mut t = Traffic {
            cars, news: vec![], bodies: vec![], seed, today: day, trips: vec![], lanes: (0..n).map(|_| Queue::default()).collect(), events: BinaryHeap::new(), told: 0, hot: vec![false; n], core: vec![false; n], meets: { let mut m = vec![vec![]; city.nodes.len()]; for (k, l) in net.lanes.iter().enumerate() { m[l.from as usize].push(k as u32); if l.to != l.from { m[l.to as usize].push(k as u32) } } m }, near_nodes: vec![false; city.nodes.len()], on: vec![vec![]; n],
            holds: vec![vec![]; city.nodes.len()], begs: vec![None; city.nodes.len()], narrow: HashMap::new(), claims: vec![vec![]; n], walls: vec![], things: vec![], drives: HashMap::new(), shares: HashMap::new(), live: vec![], wants: vec![], ticks: 0, rest: 0.0,
            lies: (0..n as u32).map(|l| { let q = net.lane_line(l); let m = v2(q[q.len() / 2]); (m, q.iter().map(|p| v2(*p).distance(m)).fold(0.0, f32::max)) }).collect(),
            busy: vec![0.0; net.roads.len()], taken: vec![NONE; net.bays.len()], yards: vec![0; city.lots.len()], bays: HashMap::new(), rooms: HashMap::new(), numbers: folk.owned.iter().enumerate().map(|(k, o)| (o.id, k as u32)).collect(), count: Count::default(),
            clock: day as f64 * DAY, city, net, folk,
        };
        for (k, b) in t.net.bays.iter().enumerate().filter(|b| !t.net.cut[t.net.road(b.1.lane) as usize]) { t.bays.entry(cell(v2(b.at))).or_default().push(k as u32) }
        for k in (0..t.city.lots.len() as u32).filter(|k| t.folk.drives[*k as usize].is_some()) { t.rooms.entry(cell(v2(t.city.lots[k as usize].at))).or_default().push(k) }
        t.keep_free();
        t.share();
        t.count.kept = t.taken.iter().filter(|k| **k != NONE).count() as u32;
        // in the night everything stands at home
        for k in 0..t.cars.len() as u32 {
            let lot = t.folk.owned[k as usize].lot;
            match t.find(k, lot, true) { Some(s) => { t.take(k, s); t.cars[k as usize].at = At::Stands(s) } None => t.count.no_home += 1 }
        }
        t.plan(day);
        t.until(day as f64 * DAY + hour as f64 * HOUR);
        t
    }
    fn plan(&mut self, day: i32) {
        self.today = day;
        self.trips = day::day(&self.city, &self.folk, day, self.seed);
        for k in 0..self.trips.len() as u32 {
            if self.trips[k as usize].by != NONE { self.tell(day as f64 * DAY + self.trips[k as usize].leaves, Ev::Go(k)) }
        }
    }
    pub fn trips(&self) -> &[Trip] { &self.trips }
    pub fn hour(&self) -> f32 { (self.clock.rem_euclid(DAY) / HOUR) as f32 }
    fn tell(&mut self, t: f64, e: Ev) {
        self.told = self.told.wrapping_add(1);
        self.events.push(Reverse((key(t), self.told, e)));
    }

    // ---- places to stand
    fn bay_free(&self, b: u32, car: u32) -> bool {
        let c = &self.cars[car as usize];
        let ok = |k: u32| self.taken[k as usize] == NONE;
        let b0 = &self.net.bays[b as usize];
        let long = self.net.lanes[b0.lane as usize].long;
        let next = |k: u32| self.net.bays.get(k as usize).is_some_and(|n| n.lane == b0.lane);
        // (whoever is long would scrape along the others where the street bends)
        let straight = |k: u32, least: f32| v2(b0.way).dot(v2(self.net.bays[k as usize].way)) > least;
        let mid = b0.s + if c.two() { worldsim::lanes::BAY * 0.5 } else { 0.0 };
        // nobody on their way to the next place who has to get there over this one
        let last = if c.two() { b + 1 } else { b };
        let over = |k: u32| next(k) && self.cars.get(self.taken[k as usize] as usize).is_some_and(|o| o.horses() && o.at != At::Stands(Stand::Bay(k)));
        // there has to be room to get in and out again before the end of the lane
        ok(b) && (!c.two() || next(b + 1) && ok(b + 1) && straight(b + 1, 0.9995) && (!next(b + 2) || straight(b + 2, 0.998)) && (b == 0 || !next(b - 1) || straight(b - 1, 0.998))) && mid + near::run(c) + c.long * 0.5 < long - 0.3 && (!c.forward() || mid - near::run_in(c) - c.long * 0.5 > -1.0 && (!c.horses() || b == 0 || !next(b - 1) || ok(b - 1))) && !over(last + 1)
    }
    fn room_in(&self, lot: u32, car: u32) -> bool {
        let l = &self.city.lots[lot as usize];
        use worldsim::city::Build::*;
        let below = day::garage(&self.city, &self.folk.drives, lot) as u16;
        let many = match l.build { Station | Hospital | Mall => 7 + below * 6, Works | Storage => 7 + below, CarPark => 60 * l.storeys as u16, Villa => 2, Terrace => 3, _ => 3 + below };
        // (bicycles stand in the hall)
        let many = if self.cars[car as usize].long < 2.0 { many + 20 } else { many };
        self.folk.drives[lot as usize].is_some_and(|d| d.takes(self.cars[car as usize].wide)) && self.yards[lot as usize] < many && self.cars[car as usize].long < 9.0 && self.fits(car, lot)
    }
    // a place for it near a building. home: for the night
    fn find(&self, car: u32, lot: u32, home: bool) -> Option<Stand> {
        let c = &self.cars[car as usize];
        let p = v2(self.city.lots[lot as usize].front());
        let bike = c.make.sort().pull == Pull::Pedals;
        if self.room_in(lot, car) { return Some(Stand::Yard(lot)) }
        let mut best = (f32::MAX, None);
        let far: i32 = if home { 6 } else { 5 };
        let at = cell(p);
        // horses are not left in the street overnight, where there is a stable
        let look = |t: &Traffic, stable: bool, best: &mut (f32, Option<Stand>)| for r in 0..=far {
            if best.0 < (r as f32 - 1.0) * CELL { break }
            for i in -r..=r {
                for j in -r..=r {
                    if i32::max(i.abs(), j.abs()) != r { continue }
                    if stable {
                        for l in t.rooms.get(&(at.0 + i, at.1 + j)).into_iter().flatten() {
                            let d = v2(t.city.lots[*l as usize].front()).distance(p);
                            if d < best.0 && t.room_in(*l, car) { *best = (d, Some(Stand::Yard(*l))) }
                        }
                    } else {
                        for b in t.bays.get(&(at.0 + i, at.1 + j)).into_iter().flatten() {
                            let d = v2(t.net.bays[*b as usize].at).distance(p);
                            if d < best.0 && t.bay_free(*b, car) { *best = (d, Some(Stand::Bay(*b))) }
                        }
                    }
                }
            }
        };
        if (c.horses() || bike) && home { look(self, true, &mut best) }
        look(self, false, &mut best);
        if best.1.is_none() { look(self, true, &mut best) }
        best.1
    }
    fn take(&mut self, car: u32, s: Stand) {
        match s {
            Stand::Bay(b) => { self.taken[b as usize] = car; if self.cars[car as usize].two() { self.taken[b as usize + 1] = car } }
            Stand::Yard(l) => self.yards[l as usize] += 1,
            Stand::Out(_) => {}
        }
    }
    fn leave(&mut self, car: u32, s: Stand) {
        match s {
            Stand::Bay(b) => for k in [b as usize, b as usize + 1] { if self.taken.get(k) == Some(&car) { self.taken[k] = NONE } },
            Stand::Yard(l) => self.yards[l as usize] = self.yards[l as usize].saturating_sub(1),
            Stand::Out(_) => {}
        }
    }
    // the lane it is at, and where along it
    fn beside(&self, car: u32, s: Stand) -> On {
        match s {
            Stand::Bay(b) => { let b = &self.net.bays[b as usize]; On { it: b.lane, s: b.s + if self.cars[car as usize].two() { worldsim::lanes::BAY * 0.5 } else { 0.0 } } }
            Stand::Yard(l) => self.net.gate(l).unwrap_or(On { it: 0, s: 0.0 }),
            Stand::Out(n) => { let k = self.net.lanes.iter().position(|l| l.to == n || l.from == n).unwrap_or(0); let l = &self.net.lanes[k]; On { it: k as u32, s: if l.to == n { l.long } else { 0.0 } } }
        }
    }

    // ---- setting out
    fn set_out(&mut self, trip: Trip) {
        let id = trip.by;
        let c = &mut self.cars[id as usize];
        if c.at == At::Gone {
            if !c.missed { c.missed = true; let o = &self.folk.owned[id as usize]; self.news.push(News::Missing { car: o.id, who: o.who }) }
            return;
        }
        let At::Stands(here) = c.at else { c.late.push_back(trip); return };
        if c.go.is_some() { c.late.push_back(trip); return }
        if here == Stand::Out(NONE) { return }
        let Some(goal) = self.find(id, trip.to, trip.why == Why::Home) else { self.count.no_place += 1; return };
        if goal == here { return }
        let (a, b) = (self.beside(id, here), self.beside(id, goal));
        let c = &self.cars[id as usize];
        self.count.ways += 1;
        // (a place on the same lane but behind it: round the block)
        let Some((way, takes)) = self.net.way(On { it: a.it, s: a.s + near::run(c) + c.long }, b, c.pace, &|r| self.busy[r as usize]) else { self.count.no_way += 1; return };
        self.take(id, goal);
        let due = self.clock.max(self.today as f64 * DAY + trip.leaves) + takes as f64;
        self.cars[id as usize].go = Some(Go { trip, way, leg: 0, goal, end: b, waited: 0.0, needs: None, due });
        self.count.begun += 1;
        self.pull_out(id);
    }
    // into the lane it stands beside: as soon as that has room
    fn pull_out(&mut self, id: u32) {
        let c = &self.cars[id as usize];
        let (At::Stands(here), Some(_)) = (c.at, &c.go) else { return };
        let a = self.beside(id, here);
        if self.hot[a.it as usize] {
            if !self.wants.contains(&id) { self.wants.push(id) }
            return;
        }
        let long = c.long + GAP;
        if self.lanes[a.it as usize].used + long > self.net.lanes[a.it as usize].long.max(long) { self.tell(self.clock + 6.0, Ev::Again(id)); return }
        self.leave(id, here);
        let since = self.clock - (a.s / self.speed(id, a.it)) as f64;
        self.enter(a.it, id, since);
    }
    // how fast it goes along a lane
    fn speed(&self, id: u32, l: u32) -> f32 { self.cars[id as usize].pace.min(self.net.lanes[l as usize].most) }
    // which lane of a road of its way: one from where it can go on as it wants to, and the emptier one of two
    fn lane_for(&self, go: &Go, leg: usize) -> u32 {
        let r = self.net.roads[go.way[leg] as usize].clone();
        r.clone().min_by(|a, b| self.wrong(go, leg, *a).cmp(&self.wrong(go, leg, *b)).then(self.used(*a).total_cmp(&self.used(*b)))).unwrap_or(r.start)
    }
    fn wrong(&self, go: &Go, leg: usize, l: u32) -> bool {
        match go.way.get(leg + 1) { Some(next) => !self.net.turns_of(l).any(|t| self.net.road(self.net.turns[t as usize].to) == *next), None => l != go.end.it }
    }
    fn used(&self, l: u32) -> f32 {
        if self.hot[l as usize] { self.on[l as usize].iter().map(|c| self.cars[*c as usize].long + GAP).sum() } else { self.lanes[l as usize].used }
    }

    // ---- far: queues
    fn enter(&mut self, l: u32, id: u32, since: f64) {
        let v = self.speed(id, l);
        let place = |t: &Traffic, k: u32, at: f64| (t.clock - at) as f32 * t.speed(k, l);
        let mine = place(self, id, since);
        let q = &self.lanes[l as usize].cars;
        // behind everybody who is farther on already
        let k = q.iter().position(|o| match self.cars[*o as usize].at { At::Queue(_, at) => place(self, *o, at) < mine, _ => false }).unwrap_or(q.len());
        let long = self.cars[id as usize].long + GAP;
        let q = &mut self.lanes[l as usize];
        q.cars.insert(k, id);
        q.used += long;
        self.cars[id as usize].at = At::Queue(l, since);
        self.busy_now(l);
        let go = self.cars[id as usize].go.as_ref().unwrap();
        if go.leg + 1 == go.way.len() {
            let s = go.end.s;
            self.tell(since + (s / v) as f64, Ev::Stop(id, l));
        } else if !self.lanes[l as usize].asked {
            self.lanes[l as usize].asked = true;
            self.tell((since + (self.net.lanes[l as usize].long / v) as f64).max(self.lanes[l as usize].next), Ev::Head(l));
        }
    }
    fn busy_now(&mut self, l: u32) {
        let r = self.net.road(l);
        let (used, long) = self.net.roads[r as usize].clone().fold((0.0, 0.0), |o, k| (o.0 + self.used(k), o.1 + self.net.lanes[k as usize].long));
        // a full road takes a minute longer, one that is half full hardly
        self.busy[r as usize] = 60.0 * (used / f32::max(long, 1.0)).min(1.0).powi(3);
    }
    fn out_of(&mut self, l: u32, id: u32) {
        let long = self.cars[id as usize].long + GAP;
        let q = &mut self.lanes[l as usize];
        if let Some(k) = q.cars.iter().position(|c| *c == id) {
            q.cars.remove(k);
            q.used = if q.cars.is_empty() { 0.0 } else { (q.used - long).max(0.0) };
        }
        self.busy_now(l);
    }
    // the first in that lane that wants to go on
    fn head(&self, l: u32) -> Option<u32> {
        self.lanes[l as usize].cars.iter().copied().find(|c| self.cars[*c as usize].go.as_ref().is_some_and(|g| g.leg + 1 < g.way.len()))
    }
    fn head_leaves(&mut self, l: u32) {
        self.lanes[l as usize].asked = false;
        if self.hot[l as usize] { return }
        let Some(id) = self.head(l) else { return };
        let again = |t: &mut Traffic, at: f64| { t.lanes[l as usize].asked = true; t.tell(at, Ev::Head(l)) };
        let At::Queue(_, since) = self.cars[id as usize].at else { return };
        let ready = (since + (self.net.lanes[l as usize].long / self.speed(id, l)) as f64).max(self.lanes[l as usize].next);
        if ready > self.clock + 0.002 { return again(self, ready) }
        let lane = &self.net.lanes[l as usize];
        let (node, phase) = (lane.to, self.net.phase_of(lane.road));
        let ruled = self.net.rules[node as usize] != Rule::Nobody;
        if ruled {
            let wait = worldsim::lanes::green_in(node, phase, self.clock);
            if wait > 0.0 { return again(self, self.clock + wait as f64 + 0.8) }
        }
        // where to: the turn that leads to the next road of its way, into the lane from where it goes on
        let go = self.cars[id as usize].go.as_ref().unwrap();
        let next = self.lane_for(go, go.leg + 1);
        let long = self.cars[id as usize].long + GAP;
        let turn = self.net.roads[lane.road as usize].clone().flat_map(|k| self.net.turns_of(k)).filter(|t| self.net.road(self.net.turns[*t as usize].to) == go.way[go.leg + 1])
            .min_by_key(|t| (self.net.turns[*t as usize].from != l) as u8 * 2 + (self.net.turns[*t as usize].to != next) as u8);
        let Some(turn) = turn else { self.another_way(id, l); return again(self, self.clock + 2.0) };
        // a crossing with somebody near who sees it: by the rules of near.rs, from the line on
        if self.near_node(node) {
            let from = self.net.turns[turn as usize].from;
            if from == l && self.join(id, turn) { return self.gone(l, id) }
        } else if self.hot[next as usize] {
            if self.from_far(id, l, next) { return }
        } else if self.free_for(next, long) {
            let t = &self.net.turns[turn as usize];
            let takes = (t.long / t.most.min(self.speed(id, next))) as f64;
            self.gone(l, id);
            let go = self.cars[id as usize].go.as_mut().unwrap();
            go.leg += 1;
            go.waited = 0.0;
            return self.enter(next, id, self.clock + takes);
        }
        // no room: a look again in a moment, after a while another way, then any
        let seen = self.near_node(node);
        let step = if seen { 0.5 } else { 2.0 };
        let go = self.cars[id as usize].go.as_mut().unwrap();
        go.waited += step;
        let w = go.waited;
        // (and where others drive by eye they let it in)
        if seen && w % 20.0 == 14.0 && self.begs[node as usize].is_none_or(|b| b.2 < self.clock) { self.begs[node as usize] = Some((id, turn, self.clock + 12.0)) }
        if w == 46.0 || w > 90.0 && w % 30.0 == 0.0 { self.another_way(id, l) }
        again(self, self.clock + step as f64);
    }
    fn gone(&mut self, l: u32, id: u32) {
        self.out_of(l, id);
        let c = &self.cars[id as usize];
        // so long after it the next one gets there
        let after = 0.9 + (c.long + GAP) / c.pace.min(6.0);
        self.lanes[l as usize].next = self.clock + after as f64;
        if self.head(l).is_some() && !self.lanes[l as usize].asked {
            self.lanes[l as usize].asked = true;
            self.tell(self.clock + after as f64, Ev::Head(l));
        }
    }
    fn free_for(&self, l: u32, long: f32) -> bool { self.lanes[l as usize].cars.is_empty() || self.lanes[l as usize].used + long <= self.net.lanes[l as usize].long }
    // from the end of the lane it is in, by whatever turn there is, to its goal
    fn another_way(&mut self, id: u32, l: u32) {
        let c = &self.cars[id as usize];
        let Some(go) = &c.go else { return };
        self.count.ways += 1;
        let waited = go.waited;
        let mut best = (f32::MAX, vec![]);
        for t in self.net.turns_of(l) {
            let t = &self.net.turns[t as usize];
            let r = self.net.road(t.to);
            let full = self.used(t.to) + c.long + GAP > self.net.lanes[t.to as usize].long;
            if let Some((w, takes)) = self.net.way(On { it: t.to, s: 0.0 }, go.end, c.pace, &|r| self.busy[r as usize]) {
                let takes = takes + self.busy[r as usize] + if full { if waited > 80.0 { 900.0 } else { 40.0 } } else { 0.0 };
                if takes < best.0 { best = (takes, w) }
            }
        }
        if best.1.is_empty() { return }
        let r = self.net.road(l);
        let go = self.cars[id as usize].go.as_mut().unwrap();
        go.way = std::iter::once(r).chain(best.1).collect();
        go.leg = 0;
    }
    // at its goal, or as near as whoever is ahead of it lets it
    fn stops(&mut self, id: u32, l: u32) {
        match self.cars[id as usize].at { At::Queue(k, _) if k == l => {} _ => return }
        let go = self.cars[id as usize].go.as_ref().unwrap();
        if go.leg + 1 < go.way.len() { return }
        // those who stand before it
        let mut slot = self.net.lanes[l as usize].long;
        for c in &self.lanes[l as usize].cars {
            if *c == id { break }
            let o = &self.cars[*c as usize];
            let At::Queue(_, at) = o.at else { continue };
            slot = slot.min((self.clock - at).max(0.0) as f32 * self.speed(*c, l)) - o.long - GAP;
        }
        if slot < go.end.s - 6.0 { return self.tell(self.clock + 3.0, Ev::Stop(id, l)) }
        self.out_of(l, id);
        self.arrived(id);
    }
    fn arrived(&mut self, id: u32) {
        let c = &mut self.cars[id as usize];
        let Some(go) = c.go.take() else { return };
        c.at = At::Stands(go.goal);
        c.near = None;
        self.count.ended += 1;
        self.news.push(News::There { car: self.folk.owned[id as usize].id, who: go.trip.who, why: go.trip.why, lot: go.trip.to, late: (self.clock - go.due) as f32 });
        // the next errand that has waited for this one
        if let Some(t) = self.cars[id as usize].late.pop_front() { self.set_out(t) }
    }
    // everything that happens far away until then
    fn until(&mut self, t: f64) {
        let end = key(t);
        loop {
            // a new day
            let midnight = (self.today + 1) as f64 * DAY;
            let next = self.events.peek().map_or(u64::MAX, |e| e.0 .0);
            if next.min(end) >= key(midnight) && t >= midnight { self.clock = midnight; self.plan(self.today + 1); continue }
            if next > end { break }
            let Reverse((at, _, e)) = self.events.pop().unwrap();
            self.clock = self.clock.max(at as f64 / 1000.0);
            self.count.events += 1;
            match e {
                Ev::Go(k) => { let t = self.trips[k as usize]; self.set_out(t) }
                Ev::Again(id) => self.pull_out(id),
                Ev::Head(l) => self.head_leaves(l),
                Ev::Stop(id, l) => self.stops(id, l),
            }
            self.count.now = self.count.begun - self.count.ended;
            self.count.most = self.count.most.max(self.count.now);
        }
        self.clock = self.clock.max(t);
    }

    // ---- the whole of it: so much time goes by, and the players are there
    pub fn step(&mut self, dt: f64, eyes: &[Vec2]) {
        if self.news.len() > 4000 { self.news.drain(..2000); }
        self.rest += dt;
        while self.rest >= TICK {
            self.rest -= TICK;
            if self.ticks % 10 == 0 { self.warm(eyes) }
            self.ticks = self.ticks.wrapping_add(1);
            self.until(self.clock + TICK);
            self.tick();
            self.strikes();
        }
    }
    // Skips far ahead, with nobody looking
    pub fn skip(&mut self, seconds: f64) {
        self.warm(&[]);
        self.until(self.clock + seconds);
    }
    fn near_node(&self, n: u32) -> bool { self.near_nodes[n as usize] }
}
