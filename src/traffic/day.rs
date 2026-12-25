// Who goes where on a day, and with what: everybody to work and home again, to the shops, to friends; carts, vans and lorries with their loads; cabs with
// whoever takes one. Nobody drives for no reason: where streets look empty, more reasons are missing, not more cars.
//   `Folk` is who lives and works where, and what they drive. `stand_in` works one out of the city alone, for as long as the books of the world do not say it;
//   whoever has the books fills in the same lists.
use super::*;
use crate::cars::{self, Use};
use worldsim::city::{Build, NONE};
use worldsim::grid::{hash, unit};

pub const DAY: f64 = 24.0 * HOUR;
use worldsim::lanes::FOOT;
const ROUND: f32 = 1.22; // ways are longer than straight ahead

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Has { Person(u32), Firm(u32), Nobody }
// as `cars::number` wants it: people and businesses do not share their numbers
pub fn owner(w: Has) -> u32 { match w { Has::Person(k) => k * 2, Has::Firm(k) => k * 2 + 1, Has::Nobody => (1 << 29) - 1 } }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Owned {
    pub id: u32,
    pub make: Make,
    pub made: i16,
    pub paint: u8,
    pub worn: f32,
    pub who: Has,
    pub lot: u32, // where it belongs
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Soul {
    pub who: u32,
    pub home: u32, // which building
    pub work: u32, // or NONE
    pub hours: (f32, f32),
    pub wealth: f32, // 0 poor .. 1 rich
    pub drives: u32, // which of `owned`, or NONE
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Firm {
    pub id: u32,
    pub lot: u32,
    pub build: Build,
    pub drives: u32,
}
#[derive(Clone, Default)]
pub struct Folk {
    pub souls: Vec<Soul>,
    pub firms: Vec<Firm>,
    pub owned: Vec<Owned>,
    pub drives: Vec<Option<Drive>>, // for each building
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why { Work, Home, Shop, Visit, Load, Fare }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trip {
    pub leaves: f64, // seconds after midnight
    pub who: u32,    // the number in `souls` or, for loads and fares, in `firms`
    pub from: u32,   // from which building to which
    pub to: u32,
    pub by: u32,     // which of `owned`, or NONE: on foot
    pub why: Why,
}

struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = hash(self.0.wrapping_add(0x9e37_79b9));
        unit(self.0)
    }
    fn of(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.next() }
    fn one(&mut self, n: usize) -> usize { ((self.next() * n as f32) as usize).min(n.saturating_sub(1)) }
}
fn off(c: &City, a: u32, b: u32) -> f32 {
    let (a, b) = (c.lots[a as usize].at, c.lots[b as usize].at);
    (a.0 - b.0).hypot(a.1 - b.1) * ROUND
}
// how much larger the city is than one of 20,000 homes: small ones have fewer cabs, but they have some
fn from_when(b: Build, d: &mut Dice) -> (f32, f32) {
    match b {
        Build::Hospital => [(6.0, 14.0), (14.0, 22.0), (22.0, 6.0)][d.one(3)],
        Build::Hotel | Build::Leisure => [(9.5, 17.5), (15.0, 23.4)][d.one(2)],
        Build::Shop | Build::Mixed | Build::Mall | Build::Market => { let a = d.of(7.6, 9.2); (a, a + 9.3) }
        Build::Office | Build::Tower | Build::Civic => { let a = d.of(7.8, 9.3); (a, a + 8.6) }
        Build::School | Build::Worship => (7.6, 15.0),
        _ => { let a = d.of(6.2, 7.4); (a, a + 9.4) }
    }
}
// The way beside a house and behind it, out of the street. x: how far beside the middle of the house; free: the room to both sides of that line; deep: how far
// behind the house one can go
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Drive { pub x: f32, pub free: f32, pub deep: f32 }
impl Drive {
    pub fn takes(&self, wide: f32) -> bool { self.free >= wide * 0.5 + 0.2 }
}
// For every building: on the side where no other house stands in the way. Two houses side by side can share the way between them
pub fn drives(c: &City) -> Vec<Option<Drive>> {
    const CELL: f32 = 40.0;
    let cell = |p: Vec2| ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32);
    let mut near: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (k, l) in c.lots.iter().enumerate() {
        let r = Vec2::splat(l.half.0.hypot(l.half.1));
        let (a, b) = (cell(v2(l.at) - r), cell(v2(l.at) + r));
        for i in a.0..=b.0 { for j in a.1..=b.1 { near.entry((i, j)).or_default().push(k as u32) } }
    }
    c.lots.iter().enumerate().map(|(k, l)| {
        if matches!(l.build, Build::School | Build::Worship) || l.yard.0 - l.half.0 < 1.0 { return None }
        let (sn, cs) = l.way.sin_cos();
        let (a, n, at) = (Vec2::new(cs, sn), Vec2::new(-sn, cs), v2(l.at));
        // the others round it, as they lie to this one
        let r = Vec2::splat(l.yard.0.hypot(l.yard.1) + 12.0);
        let (p, q) = (cell(at - r), cell(at + r));
        let mut others: Vec<u32> = (p.0..=q.0).flat_map(|i| (p.1..=q.1).map(move |j| (i, j))).filter_map(|m| near.get(&m)).flatten().copied().filter(|o| *o != k as u32).collect();
        others.sort();
        others.dedup();
        let others: Vec<[Vec2; 4]> = others.iter().map(|o| c.lots[*o as usize].corners().map(|p| { let p = v2(p) - at; Vec2::new(p.dot(a), p.dot(n)) })).collect();
        // how far one gets to that side before one of them, for all that lies between these two depths
        let wall = |side: f32, lo: f32, hi: f32| others.iter().filter_map(|q| {
            let q = q.map(|p| Vec2::new(p.x * side, p.y));
            let mut at = (0..4).flat_map(|i| {
                let (p, r) = (q[i], q[(i + 1) % 4]);
                let cut = |y: f32| { let t = (y - p.y) / (r.y - p.y); (t > 0.0 && t < 1.0).then(|| p.x + (r.x - p.x) * t) };
                [(p.y >= lo && p.y <= hi).then_some(p.x), cut(lo), cut(hi)]
            }).flatten();
            let x = at.next()?;
            let (x0, x1) = at.fold((x, x), |m, x| (m.0.min(x), m.1.max(x)));
            (x1 > l.half.0).then_some(x0)
        }).fold(l.yard.0 + 1.6, f32::min);
        let first = if hash(k as u32) & 1 == 0 { 1.0 } else { -1.0 };
        [first, -first].into_iter().find_map(|side| {
            // (from the street on; a yard that is less deep than a car is long is no yard)
            let deep = [9.0, 7.0, 5.4, 4.2, 2.0].into_iter().find(|d| wall(side, -l.half.1 - d, l.yard.1 + 3.0) - l.half.0 > 2.4)?.min(l.yard.1 - l.half.1 + 0.5);
            let free = ((wall(side, -l.half.1 - deep, l.yard.1 + 3.0) - l.half.0) * 0.5).min(1.7);
            Some(Drive { x: side * (l.half.0 + free), free, deep: deep.max(0.0) })
        })
    }).collect()
}

// since the fifties whoever builds large builds a garage below it, if one can get in: for how many
pub fn garage(c: &City, ways: &[Option<Drive>], lot: u32) -> u32 { let l = &c.lots[lot as usize]; if l.year >= 1955 && ways[lot as usize].is_some_and(|d| d.takes(2.0)) { l.storeys as u32 * 3 } else { 0 } }

pub fn stand_in(c: &City, seed: u32) -> Folk {
    let mut f = Folk { drives: drives(c), ..Default::default() };
    let year = c.year as i16;
    // ---- work: by how much room there is
    let mut many = vec![0u32; c.lots.len()];
    c.units.iter().for_each(|u| many[u.lot as usize] += 1);
    let mut jobs: Vec<f32> = vec![];
    for u in c.units.iter().filter(|u| u.firm != NONE) {
        let l = &c.lots[u.lot as usize];
        let room = l.half.0 * l.half.1 * 4.0 * l.storeys as f32 / many[u.lot as usize].max(1) as f32;
        let each = match l.build { Build::Works | Build::Storage | Build::Station => 60.0, Build::School | Build::Worship | Build::Leisure => 90.0, _ => 32.0 };
        f.firms.push(Firm { id: u.firm, lot: u.lot, build: l.build, drives: NONE });
        jobs.push((room / each).clamp(1.0, 260.0));
    }
    // ---- those who work, home by home
    let grown = if year < 1940 { 1.9 } else { 1.25 };
    // (a number of their own: the plan alone does not know who lives in a home)
    for (n, u) in c.units.iter().enumerate().filter(|u| u.1.home != NONE) {
        let mut d = Dice(hash(n as u32 ^ seed ^ 0x50a1));
        let l = &c.lots[u.lot as usize];
        let wealth = (match l.build { Build::Villa => 0.85, Build::Tower => 0.7, Build::Terrace => 0.45, Build::Mixed => 0.4, _ => 0.33 } + d.of(-0.28, 0.28)).clamp(0.0, 1.0);
        for k in 0..(grown + d.next()) as u32 {
            f.souls.push(Soul { who: n as u32 * 4 + k, home: u.lot, work: NONE, hours: (0.0, 0.0), wealth, drives: NONE });
        }
    }
    let all: f32 = jobs.iter().sum();
    let mut left: Vec<f32> = jobs.iter().map(|j| (j / all.max(1.0) * f.souls.len() as f32 * 1.04).max(1.0)).collect();
    let heap: Vec<f32> = jobs.iter().scan(0.0, |s, j| { *s += j; Some(*s) }).collect();
    // ---- vehicles: whoever can pay for one, and every trade that has something to carry
    let mut owned: Vec<Owned> = vec![];
    // (it follows from whose it is, the same in every year, and never from its place in the list)
    let own = |o: &mut Vec<Owned>, lot: u32, who: Has, what: Use| -> u32 {
        match cars::some(year, what, hash(owner(who) ^ seed ^ 0x0c4a)) {
            Some(k) => { o.push(Owned { id: cars::number(owner(who), k.nth), make: k.make, made: k.made, paint: k.paint, worn: k.worn, who, lot }); o.len() as u32 - 1 }
            None => NONE,
        }
    };
    let have = |w: f32| { let y = year as f32; ((y - 1902.0) / 90.0).clamp(0.0, 0.75).powf(1.4) * (0.35 + w) + if y < 1920.0 { ((w - 0.72) * 2.0).max(0.0) } else { 0.0 } };
    let mut home = NONE;
    let mut here = vec![0u32; c.lots.len()];
    for s in &mut f.souls {
        let mut d = Dice(hash(s.who ^ seed ^ 0xd21e));
        // (one for each home, mostly)
        if s.who / 4 != home || d.next() < 0.12 {
            home = s.who / 4;
            // (nobody buys what they have no room for: the garage below the house, and the kerb before it, but for what others need)
            let l = &c.lots[s.home as usize];
            let room = garage(c, &f.drives, s.home) + (l.yard.0 * 2.0 / 5.9 * 0.55).ceil() as u32;
            if d.next() < have(s.wealth) && here[s.home as usize] < room { here[s.home as usize] += 1; s.drives = own(&mut owned, s.home, Has::Person(s.who), Use::Home) }
            else if year >= 1893 && d.next() < 0.07 {
                // (a new one every nine years)
                let off = (hash(s.who ^ seed) % 9) as i16;
                let nth = (year - 1700 + off) / 9;
                let made = (nth * 9 + 1700 - off).max(1890);
                let who = Has::Person(s.who);
                s.drives = owned.len() as u32;
                owned.push(Owned { id: cars::number(owner(who), nth as u32), make: Make::Bicycle, made, paint: cars::paint(Make::Bicycle, made, s.who), worn: cars::worn(year - made), who, lot: s.home });
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (k, g) in f.firms.iter_mut().enumerate() {
        // (some have more than one floor)
        if !seen.insert(g.id) { continue }
        let mut d = Dice(hash(g.id ^ seed ^ 0xf12a));
        let (share, what) = match g.build {
            Build::Works => (0.42, Use::Trade), Build::Storage => (0.6, Use::Trade), Build::Shop | Build::Market => (0.30, Use::Trade), Build::Mixed => (0.14, Use::Trade),
            Build::Station => (0.9, Use::Hire), Build::Hotel => (0.12, Use::Hire), Build::Civic => (0.1, Use::Hire), _ => (0.02, Use::Trade),
        };
        if d.next() < share * (0.6 + jobs[k] / 60.0).min(1.3) { g.drives = own(&mut owned, g.lot, Has::Firm(g.id), what) }
    }
    f.owned = owned;
    // ---- and where each works: of a few that need somebody the nearest; who drives looks about less
    for s in &mut f.souls {
        let mut d = Dice(hash(s.who ^ seed ^ 0x30b5));
        let mut best = (f32::MAX, 0);
        for _ in 0..if s.drives == NONE { 14 } else { 5 } {
            let x = d.next() * all;
            let k = heap.partition_point(|h| *h < x).min(heap.len().saturating_sub(1));
            if heap.is_empty() || left[k] < 1.0 { continue }
            let far = off(c, s.home, f.firms[k].lot);
            if far < best.0 { best = (far, k) }
        }
        if best.0 < 1.6e3 || s.drives != NONE && best.0 < f32::MAX {
            left[best.1] -= 1.0;
            s.work = f.firms[best.1].lot;
            s.hours = from_when(f.firms[best.1].build, &mut d);
        }
    }
    f
}

// Everybody's ways on one day (0: a Monday), in the order they set out
pub fn day(c: &City, f: &Folk, day: i32, seed: u32) -> Vec<Trip> {
    let mut o = vec![];
    let (week, sunday) = (day.rem_euclid(7), day.rem_euclid(7) == 6);
    let kind = |l: &[Build]| -> Vec<u32> { let mut v: Vec<u32> = f.firms.iter().filter(|g| l.contains(&g.build)).map(|g| g.lot).collect(); v.dedup(); v };
    let shops = kind(&[Build::Shop, Build::Mixed, Build::Market, Build::Mall]);
    let loads = kind(&[Build::Works, Build::Storage, Build::Station, Build::Market]);
    let fares = kind(&[Build::Station, Build::Hotel, Build::Hospital, Build::Civic, Build::Leisure, Build::Mixed]);
    let motors = c.year >= 1925;
    let at = |h: f32| h.rem_euclid(24.0) as f64 * HOUR;
    let near = |d: &mut Dice, l: &[u32], from: u32, n: usize| (0..n).filter_map(|_| l.get(d.one(l.len())).copied()).filter(|x| *x != from).min_by(|a, b| off(c, from, *a).total_cmp(&off(c, from, *b)));
    for (k, s) in f.souls.iter().enumerate() {
        let who = k as u32;
        let mut d = Dice(hash(s.who ^ seed ^ (day as u32).wrapping_mul(0x51ed)));
        let hours = |far: f32, by: u32| far / if by == NONE { FOOT } else if f.owned[by as usize].make == Make::Bicycle { 3.6 } else if motors { 5.0 } else { 3.0 } / HOUR as f32;
        let mut free = if d.next() < 0.5 { d.of(9.0, 15.0) } else { d.of(16.5, 20.0) }; // when there is time for something else
        let works = s.work != NONE && s.work != s.home && !(sunday && s.hours.0 < 12.0) && !(week == 5 && d.next() < 0.45);
        if works {
            let far = off(c, s.home, s.work);
            // whoever has a vehicle takes it where the way is worth it, and not every day
            let bike = s.drives != NONE && f.owned[s.drives as usize].make == Make::Bicycle;
            let by = if s.drives != NONE && far > 420.0 && d.next() < if bike { 0.6 } else { 0.055 } { s.drives } else { NONE };
            let need = hours(far, by) + if by == NONE { 0.05 } else { 0.45 };
            o.push(Trip { leaves: at(s.hours.0 - need - d.of(0.0, 0.35)), who, from: s.home, to: s.work, by, why: Why::Work });
            // some go for something to eat at noon
            let noon = d.of(11.8, 12.9);
            if noon > s.hours.0 + 2.0 && noon < s.hours.1 - 3.0 && d.next() < 0.35 {
                if let Some(x) = near(&mut d, &shops, s.work, 9) {
                    o.push(Trip { leaves: at(noon), who, from: s.work, to: x, by: NONE, why: Why::Shop });
                    o.push(Trip { leaves: at(noon + hours(off(c, s.work, x), NONE) + d.of(0.3, 0.6)), who, from: x, to: s.work, by: NONE, why: Why::Work });
                }
            }
            o.push(Trip { leaves: at(s.hours.1 + d.of(0.0, 0.4)), who, from: s.work, to: s.home, by, why: Why::Home });
            free = s.hours.1 + need + d.of(0.6, 2.0);
        }
        // the shops, a visit, a walk round
        for _ in 0..if works { 1 } else { 2 } {
            if free > 21.5 || d.next() > if works { 0.38 } else { 0.72 } { continue }
            let visit = d.next() < 0.36;
            let to = if visit { let l = &f.souls; (0..6).map(|_| l[d.one(l.len())].home).filter(|x| *x != s.home).min_by(|a, b| off(c, s.home, *a).total_cmp(&off(c, s.home, *b))) } else { near(&mut d, &shops, s.home, 7) };
            let Some(to) = to else { continue };
            let far = off(c, s.home, to);
            let by = if s.drives != NONE && far > 500.0 && d.next() < 0.12 { s.drives } else { NONE };
            if by == NONE && far > 900.0 { continue }
            o.push(Trip { leaves: at(free), who, from: s.home, to, by, why: if visit { Why::Visit } else { Why::Shop } });
            free += hours(far, by) + if by == NONE { 0.0 } else { 0.4 } + if visit { d.of(1.0, 2.6) } else { d.of(0.2, 0.9) };
            o.push(Trip { leaves: at(free.min(23.6)), who, from: to, to: s.home, by, why: Why::Home });
            free += hours(far, by) + d.of(0.8, 2.5);
        }
    }
    // ---- loads and fares: from here to there, there and back, until the evening
    for (k, g) in f.firms.iter().enumerate().filter(|g| g.1.drives != NONE) {
        let mut d = Dice(hash(g.id ^ seed ^ (day as u32).wrapping_mul(0xf1e5)));
        let hire = matches!(g.build, Build::Station | Build::Hotel | Build::Civic);
        if sunday && !hire { continue }
        let make = f.owned[g.drives as usize].make;
        let pace = make.sort().usual.min(7.0) * 0.62;
        let (mut h, till) = if hire { (d.of(6.5, 10.0), d.of(19.0, 23.0)) } else { (d.of(5.0, 8.5), d.of(15.0, 18.0)) };
        let mut at_ = g.lot;
        while h < till {
            let l = if hire { &fares } else if d.next() < 0.5 { &shops } else { &loads };
            let to = near(&mut d, l, at_, if hire { 3 } else { 4 });
            let Some(to) = to else { break };
            o.push(Trip { leaves: at(h), who: k as u32, from: at_, to, by: g.drives, why: if hire { Why::Fare } else { Why::Load } });
            h += off(c, at_, to) / pace / HOUR as f32 + if hire { d.of(0.4, 2.2) } else { d.of(0.7, 2.6) };
            at_ = to;
        }
        if at_ != g.lot {
            o.push(Trip { leaves: at(h.min(23.8)), who: k as u32, from: at_, to: g.lot, by: g.drives, why: Why::Home });
        }
    }
    o.sort_by(|a, b| a.leaves.total_cmp(&b.leaves).then(a.who.cmp(&b.who)));
    o
}
