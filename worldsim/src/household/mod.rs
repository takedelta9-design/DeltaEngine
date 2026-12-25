// What people do all day at home and in town: needs, moods, what they do with things and with one another (docs/MODERN_CITY_PLAN.md, lane 4;
// docs/DAILY_LIFE.md). The books know what becomes of a life, this knows what happens at 7:40 in the kitchen, and the two agree: whoever has a shift
// goes to it, whoever is ill in the books is ill at home.
//   books.rs  what the books know of somebody
//   cards.rs  what things and places offer, out of worldsim/life/*.json
//   home.rs   a home, its things, what is in the fridge, the children
//   choose.rs what somebody does next, and why
//   run.rs    beginning, breaking off and finishing it, and what comes of it
//   tell.rs   the same in words
// Everybody runs by the same rules at all times, near the player or far away: nothing is worked out by the minute, only when somebody has finished
// with something or something has become urgent. A person's day costs about 0.2 ms: enough for the
// thousands round a player. Days that are only let go by come from the books and not from here.
pub mod books;
pub mod cards;
mod choose;
pub mod home;
mod run;
#[cfg(test)]
mod sane;
pub mod sums;
pub mod tell;
use crate::beasts::Dice;
use crate::grid::{hash, unit};
use books::{Known, Town, Work, NONE};
use cards::*;
use home::{Home, NOBODY};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

pub type T = i32; // minutes since the first day of year 1
pub const DAY: T = 1440;
pub const FIRST: i32 = 1727; // year 1 of the books
pub const TOWN: u16 = u16::MAX; // it is done with no thing of the home
// what makes somebody do something
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Why { Nothing, Need(u8), Before(u8), Due, Home(u8), Joy, Habit, Child(u8), Duty, Called(u32), Order, Again, Bed, Wait(u32), With(u32) }
// something to do: which offer, with which thing, where, which of its kinds, how long, how much of it is done already
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Step { pub offer: u16, pub thing: u16, pub spot: u32, pub what: u8, pub mins: f32, pub done: f32, pub why: Why }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Doing { pub step: Step, pub from: T, pub till: T }
// a cause for being glad or not. `half`: after so many minutes only half of it is left
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cause { Did(u16), Wrong(u16, u8), Slept(bool), Late, Woken(u32), Shared(u32), Day(bool), Ate(bool), Broke, Mended(bool) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mood { pub by: f32, pub at: T, pub half: f32, pub of: Cause }
impl Mood {
    pub fn now(&self, t: T) -> f32 {
        self.by * 0.5f32.powf((t - self.at).max(0) as f32 / self.half)
    }
}
// where something is: a home, a business, or a park
pub struct Spot { pub at: (f32, f32), pub home: u32, pub firm: u32, pub trade: usize, pub card: u16, pub name: String, pub here: Vec<u32> }
// what an offer is to somebody
#[derive(Clone, Copy, Debug)]
pub struct Own {
    pub taste: f32,    // how much they like it, -1 to 1
    pub whom: f32,     // so many times as much is it worth to somebody like them
    pub pace: f32,     // how long they take, 0 to 0.6
    pub last: T,       // when they did it last
    pub fed: f32,      // and how much they have had of it lately
    pub habit: [u8; 2], // at which hour they usually do it, in tenths, and how fixed that is
    pub which: u8,     // the kind of it they chose last
}
// a grown-up
pub struct Soul {
    pub who: u32,
    pub name: String,
    pub home: u32, // in Life::homes
    pub nth: usize, // which of those at home
    pub age: i32,
    pub woman: bool,
    pub mind: [f32; 5],
    pub key: u32,
    pub wed: u32, // in Life::souls
    pub bed: u16,
    pub job: Option<(Work, u32)>, // and where
    pub ill: Option<&'static str>, // until `skip`
    pub plate: Option<home::Meal>, // what they have taken of a meal
    pub need: [f32; N], // how it was at `at`: 1 as good as it gets, 0 as bad
    pub at: T,
    rate: [f32; N], // what changes in a minute of what they are doing
    pub moods: Vec<Mood>,
    pub skill: [f32; 9],
    to: Vec<Own>,  // what every offer is to them
    pub here: u32, // the spot
    pub doing: Doing,
    pub next: T,   // when they have to be asked again
    pub plan: Vec<Step>, // what comes then, the first at the end
    pub up: T,     // since when awake, or when they went to bed
    woken: f32,    // how badly they slept
    pub late: f32, // how often they came late, in the last weeks
    pub skip: T,   // no work until then
    pub spent: [f32; 16], // minutes for each of USES
    dusk: f32,     // so many hours earlier than today one goes to bed: candles cost money, and work begins at six
}
// The clock of the game: an hour lasts 150 seconds, and people walk as fast as people do. So a street takes its time: 3.25 m in a minute.
// (the same two numbers the traffic has in `lanes.rs`)
pub const HOUR: f32 = 150.0;
pub const FOOT: f32 = 1.3;
pub const WALKS: f32 = FOOT * HOUR / 60.0;
// Nobody is longer on the way than this. Whoever works farther off is at home and is at work, and is not seen in between
pub const FAR: f32 = 90.0;
pub struct Life {
    pub seed: u64,
    pub now: T,
    pub year: i32, // as people say it: 1890
    pub dear: f32, // how much longer than today one has to work for the same things
    pub souls: Vec<Soul>,
    pub homes: Vec<Home>,
    pub spots: Vec<Spot>,
    by: HashMap<u32, u32>,
    queue: BinaryHeap<Reverse<(T, u32)>>,
    town: Vec<(u16, u16)>, // what there is to do in town, and by which card
    pub told: Vec<tell::Line>,
    pub watched: Vec<bool>, // whose life is written down
    pub people: usize,
    pub did: Vec<u32>, // how often everything was begun
}
impl Life {
    // from three in the morning of the day of that town on
    pub fn new(town: &Town) -> Life {
        let c = cards();
        let now = town.day * DAY + 180;
        let year = town.year();
        let mut l = Life { seed: town.seed as u64, now, year, dear: by_year(year, &[(1800, 3.4), (1890, 2.3), (1930, 1.8), (1960, 1.3), (2000, 1.0)]), souls: vec![], homes: vec![], spots: vec![], by: HashMap::new(), queue: BinaryHeap::new(), town: vec![], told: vec![], watched: vec![], people: town.parts.iter().sum(), did: vec![0; c.offers.len()] };
        for f in &town.firms {
            l.spots.push(Spot { at: f.at, home: NONE, firm: f.firm, trade: f.trade, card: 0, name: f.name.clone(), here: vec![] });
        }
        let firms: HashMap<u32, u32> = town.firms.iter().enumerate().map(|(i, f)| (f.firm, i as u32)).collect();
        // what every town has: one for so many people, somewhere between the houses
        for (part, people) in town.parts.iter().enumerate() {
            let houses: Vec<&books::House> = town.houses.iter().filter(|h| h.part == part).collect();
            for (k, card) in c.all.iter().enumerate().filter(|c| c.1.people > 0.0 && c.1.offers.clone().any(|o| cards().known(o, year)) && !houses.is_empty()) {
                let of = hash(town.seed ^ hash((part * 64 + k) as u32));
                for n in 0..(*people as f32 / card.people + 0.5) as u32 {
                    let v = |k: u32| unit(hash(of ^ hash(n * 4 + k)));
                    let near = houses[(v(0) * houses.len() as f32) as usize].at;
                    l.spots.push(Spot { at: (near.0 + v(1) * 160.0 - 80.0, near.1 + v(2) * 160.0 - 80.0), home: NONE, firm: NONE, trade: usize::MAX, card: k as u16, name: format!("the {}", card.name), here: vec![] });
                }
            }
        }
        let shops = l.spots.len();
        for h in &town.houses {
            let (id, spot) = (l.homes.len() as u32, l.spots.len() as u32);
            l.spots.push(Spot { at: h.at, home: id, firm: NONE, trade: usize::MAX, card: 0, name: String::new(), here: vec![] });
            let grown: Vec<&Known> = h.who.iter().filter(|p| p.age >= 18).collect();
            let v = |k: u32| unit(hash(hash(h.home ^ 0x40e) ^ k));
            let children = h.who.iter().filter(|p| p.age < 18).map(|p| home::Child { who: p.who, name: p.name.clone(), age: p.age, woman: p.woman, need: [0.9, 0.5, 0.8, 0.8], at: now, kept: false, day: home::school(p.age, year) }).collect();
            let mut home = Home { home: h.home, spot, at: h.at, rich: home::rich(h), children, cooks: NOBODY, money: grown.iter().map(|p| p.purse).sum(), chores: vec![60.0; grown.len()], at_chores: now, at_dust: now, ..Default::default() };
            home.rides = home::rides(home.rich, v(9), year);
            // the place of each kind they go to: mostly the nearest, sometimes one that is hardly farther
            let reach = home.rides.max(WALKS) * 0.75 * FAR / 1.25;
            home.near = c.all.iter().enumerate().map(|(k, card)| {
                let mut o: Vec<(f32, u32)> = l.spots[..shops].iter().enumerate().filter(|s| if card.people > 0.0 { s.1.card == k as u16 && s.1.firm == NONE } else { s.1.firm != NONE && card.at.contains(&s.1.trade) }).map(|s| (away(s.1.at, h.at), s.0 as u32)).collect();
                o.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                // (nobody goes to the next town for a coffee, but for food if there is no other way)
                let far = o.first().map_or(0.0, |s| (s.0 * 1.3 + 30.0).min(reach));
                let shop = card.offers.clone().any(|o| c.offers[o].does == As::Shop);
                let near = o.iter().filter(|s| s.0 <= far).count().max(shop as usize).min(o.len());
                o[..near].get(((v(k as u32 + 40).powi(3) * 3.0) as usize).min(near.max(1) - 1)).map_or(NONE, |s| s.1)
            }).collect();
            let beds = home::furnish(&mut home, h, grown.len(), year);
            // (it was all done some time before today)
            home.last = c.offers.iter().enumerate().map(|(o, x)| now - (x.every * 60.0 * v(100 + o as u32)) as T).collect();
            let n = home.mouths();
            home.stock = [n * (5.0 + 5.0 * v(2)), n * 2.0 * v(3), n * 3.0 * v(4), 0.0, 0.5 * v(5), 0.5 * v(6), 0.0, 2.0 + 4.0 * v(7), 1.0 + 3.0 * v(8)];
            for (nth, p) in grown.iter().enumerate() {
                let i = l.souls.len() as u32;
                home.who.push(i);
                l.by.insert(p.who, i);
                l.souls.push(Soul::new(p, id, nth, beds[nth], spot, firms.get(&p.job.as_ref().map_or(NONE, |w| w.firm)).copied(), now, year));
            }
            l.homes.push(home);
        }
        for i in 0..l.souls.len() {
            l.souls[i].wed = NONE;
        }
        for h in &town.houses {
            for p in h.who.iter().filter(|p| p.wed != NONE) {
                if let (Some(a), Some(b)) = (l.by.get(&p.who).copied(), l.by.get(&p.wed)) {
                    l.souls[a as usize].wed = *b;
                }
            }
        }
        l.town = c.offers.iter().enumerate().filter(|o| c.all[o.1.card].town && c.known(o.0, year)).map(|o| (o.0 as u16, o.1.card as u16)).collect();
        l.watched = vec![false; l.souls.len()];
        for i in 0..l.souls.len() {
            l.souls[i].job = l.souls[i].job.take().map(|w| l.with_the_way(i, w));
        }
        (0..l.souls.len()).for_each(|i| l.wakes_up_in_it(i));
        l
    }
    pub fn of(&self, who: u32) -> Option<usize> {
        self.by.get(&who).map(|i| *i as usize)
    }
    fn dice(&self, what: u64, i: usize, t: T) -> Dice {
        Dice::new(self.seed ^ what, (self.souls[i].who as u64) << 32 | t as u32 as u64)
    }
    // minutes from one spot to another for somebody: on foot, or with what they have at home where that is quicker
    pub fn way(&self, i: usize, a: u32, b: u32) -> f32 {
        if a == b {
            return 0.0;
        }
        let (foot, ride) = self.goes_by(i, a, b);
        foot.min(ride).min(FAR)
    }
    // A long way to work is part of the working day: whoever has more than 25 minutes begins that much later and is off that much earlier. Beside ten
    // hours of work, two hours of walking to it and two back leave no time to eat and sleep
    fn with_the_way(&self, i: usize, (mut w, at): (books::Work, u32)) -> (books::Work, u32) {
        let more = ((self.way(i, self.home(i).spot, at) - 25.0) / 15.0).round().max(0.0) as T * 15;
        let s = &mut w.shift;
        (s.from, s.long, s.short) = (s.from + more, s.long - 2 * more, if s.short > 0 { (s.short - 2 * more).max(120) } else { 0 });
        (w, at)
    }
    // 1 if they take what they have
    fn by(&self, i: usize, a: u32, b: u32) -> u8 {
        let (foot, ride) = self.goes_by(i, a, b);
        (ride < foot) as u8
    }
    // the same on foot and by what they have, before anybody says that it is too far
    pub fn goes_by(&self, i: usize, a: u32, b: u32) -> (f32, f32) {
        let d = away(self.spots[a as usize].at, self.spots[b as usize].at) * 1.25;
        let ride = self.home(i).rides;
        (1.0 + d / WALKS, if ride > 0.0 { 8.0 + d / ride } else { f32::MAX })
    }
    pub fn home(&self, i: usize) -> &Home {
        &self.homes[self.souls[i].home as usize]
    }
    pub fn at_home(&self, i: usize) -> bool {
        self.souls[i].here == self.home(i).spot
    }
    pub fn asleep(&self, i: usize) -> bool {
        cards().offers[self.souls[i].doing.step.offer as usize].does == As::Sleep
    }
}
// what it is in that year, in between two of these in between
pub fn by_year(year: i32, l: &[(i32, f32)]) -> f32 {
    let k = l.iter().position(|p| p.0 > year).unwrap_or(l.len());
    match (k.checked_sub(1).map(|k| l[k]), l.get(k)) {
        (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (year - a.0) as f32 / (b.0 - a.0) as f32,
        (Some(a), None) => a.1,
        (None, b) => b.map_or(0.0, |b| b.1),
    }
}
pub fn away(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (x, y) = (a.0 - b.0, a.1 - b.1);
    (x * x + y * y).sqrt()
}
impl Soul {
    fn new(p: &Known, home: u32, nth: usize, bed: u16, spot: u32, work: Option<u32>, now: T, year: i32) -> Soul {
        let c = cards();
        let key = hash(p.who ^ 0x7ea1);
        let v = |k: u32| unit(hash(key ^ hash(k)));
        // what somebody can do: some of it learnt young, more with the years, and what they do for a living
        let years = ((p.age - 14) as f32 / 40.0).clamp(0.0, 1.0);
        let trade = p.job.as_ref().map_or(usize::MAX, |w| w.trade);
        let mut skill: [f32; 9] = std::array::from_fn(|k| (v(200 + k as u32).powi(2) * 0.6 + years * 0.25 * v(220 + k as u32)).min(0.95));
        use crate::people::trades::*;
        for (k, by) in [(0, [INN, BAKER].contains(&trade)), (1, [BUILDER, GARAGE, ENGINES, SMITH, JOINER, PLANT].contains(&trade)), (6, [TEACHER, OFFICE, DOCTOR, HOSPITAL].contains(&trade)), (8, trade == FARM)] {
            skill[k] = if by { skill[k] * 0.5 + 0.45 } else { skill[k] };
        }
        let to = c.offers.iter().enumerate().map(|(o, x)| {
            let of = (0..5).map(|k| x.draw[k] * p.mind[k]).sum::<f32>() + x.skill.map_or(0.0, |k| (skill[k] - 0.25) * 0.6);
            let v = |k: u32| unit(hash(key ^ hash(o as u32 ^ k)));
            let whom = x.whom.iter().map(|m| m.at(match m.fact { 5 => p.age as f32, 6 => p.woman as u32 as f32, k => p.mind[k - 7] })).product();
            Own { whom, pace: 0.6 * unit(hash(key ^ o as u32 * 77)), taste: (of + (v(0x7a57e) - 0.5) * 1.3).clamp(-1.0, 1.0), last: now - (x.every.max(24.0) * 60.0 * v(0x1a57)) as T, fed: 0.0, habit: [0; 2], which: u8::MAX }
        }).collect();
        let sleep = Step { offer: c.sleep as u16, thing: bed, spot, what: 0, mins: 0.0, done: 0.0, why: Why::Bed };
        Soul {
            who: p.who, name: p.name.clone(), home, nth, age: p.age, woman: p.woman, mind: p.mind, key, wed: p.wed, bed, job: p.job.clone().and_then(|w| Some((w, work?))), ill: p.ill,
            need: [0.75, 0.45, 0.8, 0.6 + 0.3 * v(1), 0.5 + 0.4 * v(2), 0.4 + 0.4 * v(3), 0.8, 0.8], at: now, rate: [0.0; N], moods: vec![], skill, to,
            here: spot, doing: Doing { step: sleep, from: now, till: now }, next: now, plan: vec![], up: now - 1200, woken: 0.0, late: 0.0, skip: if p.ill.is_some() { p.well } else { T::MIN }, plate: None, spent: [0.0; 16],
            dusk: by_year(year, &[(1850, 1.7), (1890, 1.2), (1920, 0.7), (1950, 0.3), (1980, 0.0)]),
        }
    }
    // a number of their own, the same every time
    fn own(&self, k: u32) -> f32 {
        unit(hash(self.key ^ hash(k)))
    }
    pub fn mood(&self, t: T) -> f32 {
        let of: f32 = self.moods.iter().map(|m| m.now(t)).sum();
        let bad = self.need.iter().map(|n| (0.45 - n).max(0.0)).sum::<f32>() * 0.35;
        // even-tempered people are moved less
        (of * (1.0 + 0.4 * self.mind[4]) - bad).clamp(-1.0, 1.0)
    }
    // hours of sleep they need
    pub fn sleeps(&self) -> f32 {
        7.8 + (self.own(1) + self.own(2) - 1.0) * 1.1 + if self.age > 64 { -0.4 } else if self.age < 25 { 0.4 } else { 0.0 } + if self.ill.is_some() { 1.5 } else { 0.0 }
    }
    // when they would go to bed if nobody wanted anything from them
    pub fn late_bird(&self) -> f32 {
        22.9 - self.dusk + (self.own(3) - 0.5) * 2.0 + ((38 - self.age) as f32 * 0.03).clamp(-0.6, 0.6)
    }
}
// worldsim live <folder> <person> [days] [all]: their household and everybody in their town live that long, and it is told what they did and why
pub fn command(a: &[String]) -> i32 {
    match tell::command(a) {
        Ok(t) => { println!("{t}"); 0 }
        Err(w) => { eprintln!("{w}"); 1 }
    }
}
