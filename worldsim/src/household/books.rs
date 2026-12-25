// What the books know of somebody, as far as a day needs it: who lives in which home, where they work and from when to when, who is ill, how well off
// they are. Everything else in this folder works on what stands here, so it can be tried without a world.
use super::{DAY, T};
use crate::grid::{hash, unit};
use crate::people::book::{Bit, Book, To};
use crate::people::jobs;
use crate::people::trades::*;
use std::collections::{HashMap, HashSet};

pub const NONE: u32 = u32::MAX;
#[derive(Clone, Debug)]
pub struct Known {
    pub who: u32,
    pub name: String,
    pub age: i32,
    pub woman: bool,
    pub mind: [f32; 5], // careful - bold, cool - warm, easy-going - hard-working, set in their ways - curious, even - hot-tempered: -1 to 1 each
    pub wed: u32,
    pub purse: f32, // crowns put aside
    pub ill: Option<&'static str>,
    pub well: T, // and until when
    pub job: Option<Work>,
}
#[derive(Clone, Debug)]
pub struct Work { pub firm: u32, pub title: String, pub boss: bool, pub trade: usize, pub shift: Shift, pub hard: f32 }
// `days`: 0 the five days of the week, else five (or so many) out of seven, and not the same for everybody. From and how long, in minutes of the day
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shift { pub from: T, pub long: T, pub days: u8, pub key: u32 }
#[derive(Clone, Debug)]
pub struct House { pub home: u32, pub part: usize, pub at: (f32, f32), pub owner: u32, pub rent: f32, pub worth: f32, pub who: Vec<Known> }
#[derive(Clone, Debug)]
pub struct Firm { pub firm: u32, pub at: (f32, f32), pub trade: usize, pub name: String }
#[derive(Clone, Debug, Default)]
// `parts`: how many people live in each place of it
pub struct Town { pub name: String, pub seed: u32, pub day: i32, pub parts: Vec<usize>, pub houses: Vec<House>, pub firms: Vec<Firm> }

impl Shift {
    // on this day, from when to when
    pub fn on(&self, day: i32) -> Option<(T, T)> {
        let week = day.rem_euclid(7);
        let works = match self.days {
            0 => week < 5,
            // six days a week, one of them free
            6 => week < 6 && week != (self.key >> 5) as i32 % 6,
            n => (day + (self.key >> 7) as i32 % 7).rem_euclid(7) < n as i32,
        };
        // five weeks of a year off: two in summer, the others whenever
        let (of_year, own) = (day.rem_euclid(365) / 7, (self.key >> 11) as i32);
        // (the week of Christmas only where the place is closed then: somebody has to be at the hospital)
        let christmas = if self.days == 0 { 51 } else { 36 + (own >> 13) % 4 };
        let off = (of_year - (24 + own % 11)).rem_euclid(52) < 2 || of_year == (own >> 4) % 23 || of_year == 40 + (own >> 9) % 11 || of_year == christmas;
        (works && !off).then(|| (day * 1440 + self.from, day * 1440 + self.from + self.long))
    }
    pub fn new(trade: usize, title: &str, boss: bool, key: u32) -> Shift {
        let c = jobs::cards().all.iter().find(|c| c.titles.iter().any(|t| t.0 == title && t.1.is_none_or(|k| k == trade)));
        let (a, b) = c.map_or((7.0, 17.0), |c| c.hours);
        let q = |h: f32| (h * 4.0).round() as T * 15;
        let one = |from: f32, long: f32, days: u8| Shift { from: q(from), long: q(long), days, key };
        let turn = key as usize;
        let on_duty = ["nurse", "orderly", "hospital porter", "porter", "police officer", "fire fighter", "station engineer", "stoker", "technician"].contains(&title);
        match trade {
            _ if title == "watchman" => one(22.0, 8.0, 5),
            HOSPITAL | PLANT | HALL if on_duty && !boss => one([6.0, 14.0, 22.0][turn % 3], 8.25, 5),
            INN => if boss { one(12.0, 10.0, 6) } else { one([10.0, 15.5][turn % 2], 8.0, 5) },
            FARM | HERDS => one(6.0, 9.0, 6),
            SHOP | CHEMIST => if boss { one(8.0, 10.0, 6) } else { one([7.5, 11.0][turn % 2], 8.0, 6) },
            _ => {
                // within the hours of the job; whoever leads stays longer
                let long = if boss { 9.5 } else { 8.5 };
                let room = (b - a - long).clamp(0.0, 3.0);
                one(a + if a < 5.0 { room } else { room * unit(hash(key ^ 0x51)) * 0.8 }, long, 0)
            }
        }
    }
}
// how hard on the body, 0 to 1
fn hard(trade: usize, title: &str) -> f32 {
    let sits = ["clerk", "banker", "lawyer", "programmer", "receptionist", "accountant", "bookkeeper", "dispatcher", "secretary", "director", "mayor", "teacher", "head teacher"];
    if sits.iter().any(|s| title.contains(s)) {
        return 0.05;
    }
    match trade {
        FARM | HERDS | BOATS | WOODS | QUARRY | MINE | COLLIERY | BUILDER => 0.8,
        SMITH | JOINER | ENGINES | GARAGE | CARTER | BREWER => 0.55,
        BAKER | INN | HOSPITAL | WEAVER | SHOP => 0.35,
        OFFICE | HALL | TEACHER => 0.1,
        _ => 0.2,
    }
}
pub fn work(firm: u32, trade: usize, title: &str, boss: bool, key: u32) -> Work {
    Work { firm, title: title.into(), boss, trade, shift: Shift::new(trade, title, boss, key), hard: hard(trade, title) }
}
// What is put aside. The books have the exact sum, but say only so much of it (asked of lane 1: `Book::purse`)
fn purse(b: &Book, p: u32, key: u32) -> f32 {
    let page = b.page(To::Person(p));
    let said = |w: &str| page.lead.iter().any(|b| matches!(b, Bit::Say(t) if t.contains(w)));
    let years = if said("Rich, by") { 4.5 } else if said("something put aside") { 2.0 } else if said("hand to mouth") { 0.05 } else { 0.6 };
    years * (0.7 + 0.6 * unit(hash(key ^ 0x9a))) * crate::people::book::CROWNS
}
impl Town {
    // Everybody who lives in these homes, as the book has them on its day
    pub fn of(b: &Book, homes: &[u32]) -> Town {
        let day = b.today;
        let ill: HashMap<u32, (&'static str, i32)> = b.ill_on(day).filter(|c| c.shows <= day).map(|c| (c.who, (b.ill_name(c.strain), c.ends.min(day + 90)))).collect();
        let mut firms: Vec<Firm> = vec![];
        let mut known = HashSet::new();
        let mut places: Vec<u32> = homes.iter().map(|h| b.house(*h).place).collect();
        places.sort();
        places.dedup();
        for f in places.iter().flat_map(|p| b.businesses(*p)).filter(|f| b.shop(**f).to > day) {
            known.insert(*f);
            firms.push(Firm { firm: *f, at: b.shop(*f).at, trade: b.trade(*f), name: b.firm(*f) });
        }
        let mut houses = vec![];
        for h in homes {
            let (spot, held) = (b.house(*h), b.held(*h));
            let who: Vec<Known> = b.lives(*h).iter().filter(|p| b.alive(**p) && b.known(**p)).map(|p| {
                let (p, key) = (*p, hash(*p ^ 0x7ea1));
                let age = b.age(p, day);
                let job = b.work(p, day - 1).filter(|_| age >= 14).map(|(f, boss)| {
                    if known.insert(f) {
                        firms.push(Firm { firm: f, at: b.shop(f).at, trade: b.trade(f), name: b.firm(f) });
                    }
                    work(f, b.trade(f), b.title_in(f, boss, p, day - 1), boss, key)
                });
                Known { who: p, name: b.called(p).into(), age, woman: b.is_woman(p), mind: b.mind(p), wed: b.wed(p).unwrap_or(NONE), purse: if age >= 18 { purse(b, p, key) } else { 0.0 }, ill: ill.get(&p).map(|i| i.0), well: ill.get(&p).map_or(T::MIN, |i| i.1 * DAY), job }
            }).collect();
            if who.iter().any(|p| p.age >= 18) {
                houses.push(House { home: *h, part: places.iter().position(|p| *p == spot.place).unwrap_or(0), at: spot.at, owner: held.owner, rent: held.rent / 12.0, worth: held.worth, who });
            }
        }
        // whoever lives in a village without a shop goes to the nearest one there is, however far
        let shop = |f: &u32| b.trade(*f) == SHOP && b.shop(*f).to > day;
        for p in places.iter().filter(|p| !b.businesses(**p).iter().any(shop)) {
            let far = |f: &u32| super::away(b.shop(*f).at, b.places[*p as usize].at);
            let next = (0..b.places.len() as u32).flat_map(|q| b.businesses(q)).copied().filter(shop).min_by(|x, y| far(x).total_cmp(&far(y)).then(x.cmp(y)));
            if let Some(f) = next.filter(|f| known.insert(*f)) {
                firms.push(Firm { firm: f, at: b.shop(f).at, trade: SHOP, name: b.firm(f) });
            }
        }
        let place = &b.places[places.first().copied().unwrap_or(0) as usize];
        Town { name: place.name.clone(), seed: b.seed, day, parts: places.iter().map(|p| b.places[*p as usize].pop as usize).collect(), houses, firms }
    }
    // the homes of a place
    pub fn place(b: &Book, place: u32) -> Vec<u32> {
        b.houses(place).iter().copied().filter(|h| b.house(*h).to > b.today && !b.lives(*h).is_empty()).collect()
    }
    // A town out of nothing, for the tests: every kind of household, and businesses to work at
    pub fn made_up(seed: u32, homes: usize) -> Town {
        let u = |k: u32, n: u32| unit(hash(hash(seed ^ k.wrapping_mul(0x9e37_79b9)) ^ n));
        let side = (homes as f32 * 1600.0).sqrt();
        let spot = |k: u32| ((u(k, 1) - 0.5) * side, (u(k, 2) - 0.5) * side);
        let kinds = [SHOP, INN, BAKER, TEACHER, HOSPITAL, DOCTOR, OFFICE, BUILDER, ENGINES, GARAGE, HALL, CHEMIST, CARTER, FARM, JOINER];
        let firms: Vec<Firm> = (0..(homes / 6).max(kinds.len()) as u32).map(|f| { let trade = kinds[f as usize % kinds.len()]; Firm { firm: f, at: spot(f ^ 0xf000), trade, name: format!("{} {f}", TRADES[trade].name[1]) } }).collect();
        let mut n = 0u32;
        let now = 300 * 365 + 135;
        let mut one = |k: u32, age: i32, wed: u32| {
            n += 1;
            let key = hash(seed ^ n.wrapping_mul(0x85eb_ca77));
            let v = |i: u32| unit(hash(key ^ i));
            let f = &firms[(v(20) * firms.len() as f32) as usize];
            let title = TRADES[f.trade].words(true).nth((v(21) * 2.0) as usize).unwrap_or(TRADES[f.trade].hand[1]);
            let works = (18..66).contains(&age) && v(22) < 0.8;
            Known { who: n - 1, name: format!("P{}", n - 1), age, woman: (k + n) % 2 == 0, mind: std::array::from_fn(|i| v(i as u32) * 2.0 - 1.0), wed, purse: v(30).powi(3) * 30_000.0, ill: (v(31) < 0.006).then_some("a fever"), well: (now + 3) * DAY, job: works.then(|| work(f.firm, f.trade, title, v(32) < 0.08, key)) }
        };
        let mut next = 0;
        let houses = (0..homes as u32).map(|h| {
            let v = |i: u32| u(h ^ 0x40e, i);
            let mut who = vec![];
            let age = 20 + (v(3) * 62.0) as i32;
            if v(4) < 0.62 {
                who.extend([one(h, age, next + 1), one(h, (age + (v(5) * 8.0) as i32 - 4).max(18), next)]);
                let kids = if (24..52).contains(&age) { (v(6) * 3.4) as i32 } else { 0 };
                who.extend((0..kids).map(|k| one(h, ((age - 23) as f32 * v(7 + k as u32)) as i32 % 18, NONE)));
            } else if v(4) > 0.99 {
                // (seldom, but there are such homes)
                who.extend((0..7 + (v(6) * 4.0) as i32).map(|k| one(h, 20 + (v(20 + k as u32) * 50.0) as i32, NONE)));
            } else if v(4) > 0.95 && (22..50).contains(&age) {
                who.push(one(h, age, NONE));
                who.extend((0..1 + (v(6) * 2.0) as i32).map(|k| one(h, ((age - 21) as f32 * v(7 + k as u32)) as i32 % 18, NONE)));
            } else {
                who.extend((0..1 + (v(6) * 1.5) as i32).map(|k| one(h, age + k, NONE)));
            }
            next += who.len() as u32;
            House { home: h, part: 0, at: spot(h), owner: NONE, rent: 30.0 + 40.0 * v(8), worth: 6000.0 + 9000.0 * v(9), who }
        }).collect();
        Town { name: "Nowhere".into(), seed, day: now, parts: vec![homes * 3], houses, firms }
    }
}
