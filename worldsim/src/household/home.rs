// A home: its rooms, what stands in them, what is in the fridge and in the sink, and the children who grow up in it. Until somebody furnishes it by
// hand it is furnished by rule, from how many live there and how well off they are.
use super::books::House;
use super::cards::*;
use super::T;
use crate::grid::{hash, unit};

pub const NOBODY: u32 = u32::MAX;
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub card: u16,
    pub room: u8,
    pub good: f32, // of its kind, 0 the cheapest to 1 the best
    pub worn: f32, // 0 new to 1 used up
    pub broken: bool,
    pub until: T,  // it runs by itself until then
    pub runs: u16, // and what comes of it then: which offer
    pub last: T,   // when somebody used it
    pub child: u8, // it is this one
    pub used: Vec<u32>, // by whom right now
}
#[derive(Clone, Debug, PartialEq)]
pub struct Room { pub kind: u8, pub shut: u32 } // who has the door closed
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meal { pub offer: u16, pub what: u8, pub left: f32, pub good: f32, pub made: T, pub by: u32 }
#[derive(Clone, Debug, PartialEq)]
pub struct Child {
    pub who: u32,
    pub name: String,
    pub age: i32,
    pub woman: bool,
    pub need: [f32; 4], // food, sleep, wash, company
    pub at: T,
    pub kept: bool, // by a neighbour, a grandmother or the nursery, until somebody is at home
    pub day: (f32, f32), // from when to when they are at school or in a nursery. The same twice: nowhere
}
#[derive(Clone, Debug, Default)]
pub struct Home {
    pub home: u32, // in the books
    pub spot: u32,
    pub at: (f32, f32),
    pub rich: f32, // 0 poor to 1 rich
    pub who: Vec<u32>, // the grown-ups, as numbers in Life::souls
    pub children: Vec<Child>,
    pub rooms: Vec<Room>,
    pub things: Vec<Thing>,
    pub stock: [f32; M],
    pub meals: Vec<Meal>,
    pub cooks: u32, // who is at the cooker right now
    pub money: f32, // what the household has
    pub last: Vec<T>, // when each offer was last done by any of them, if that is enough
    pub chores: Vec<f32>, // minutes each of them did lately
    pub at_chores: T,
    pub at_dust: T,
    pub near: Vec<u32>, // for each card of a place in town: the one they go to
    pub rides: f32, // metres a minute with what they have to go farther with, 0 without
    pub keeps: f32, // so many days what one buys stays good: with a fridge or without
    pub tap: u16,   // which stocks never run out: water where there is a sink, fuel where there is gas
    pub offers: Vec<(u16, u16)>, // what there is to do here, and with which thing: the first of its kind
}
impl Home {
    // how many mouths, in portions of a meal
    // whether there is such a thing yet, and they are well off enough for it, and have the room
    pub fn can_have(&self, card: &Card, year: i32) -> bool {
        let old = if card.spreads > 0.0 { ((year as f32 - card.years.0) / card.spreads).clamp(0.0, 1.0) } else { 1.0 };
        let room = self.rooms.iter().any(|r| r.kind as usize == card.room) || ![1, 6, 7].contains(&card.room);
        room && (card.years.0..=card.years.1).contains(&(year as f32)) && self.rich >= card.from + (1.0 - old) * (0.9 - card.from)
    }
    pub fn mouths(&self) -> f32 {
        self.who.len() as f32 + self.children.iter().map(|c| c.eats()).sum::<f32>()
    }
    // portions they would bring home from the shop: as much as one can carry (for a large family one takes a cart) and as will keep
    pub fn bags(&self) -> f32 {
        (22.0 + 8.0 * self.rich).max(self.mouths() * 5.0).min(self.mouths().max(1.6) * 2.6 * self.keeps - self.stock[GROCERIES]).max(0.0)
    }
    fn chores_at(&self) -> T {
        self.at_chores
    }
    // What happens by itself up to now: dust settles, the bin fills, machines finish
    pub fn settle(&mut self, t: T, empty: bool) {
        for k in &mut self.children {
            k.settle(t);
            k.kept = empty && k.small();
        }
        let days = (t - self.at_dust).max(0) as f32 / 1440.0;
        self.at_dust = t;
        let n = (self.who.len() + self.children.len()) as f32;
        self.stock[DIRT] = (self.stock[DIRT] + 0.12 * n.sqrt() * days).min(1.3);
        self.stock[RUBBISH] = (self.stock[RUBBISH] + 0.07 * n * days).min(1.3);
        for q in self.things.iter_mut().filter(|q| q.runs != u16::MAX && q.until <= t) {
            let o = &cards().offers[std::mem::replace(&mut q.runs, u16::MAX) as usize];
            (0..M).filter(|k| o.home[*k] > 0.0).for_each(|k| self.stock[k] += o.home[k]);
        }
    }
    // whether that child gets some of what somebody does for `kid`
    pub fn gets_along(&self, kid: usize, other: usize, x: &Offer, t: T) -> bool {
        let k = &self.children[other];
        other != kid && (x.ages.0..=x.ages.1).contains(&(k.age as f32)) && !k.away(t) && !k.asleep(t) && k.need[0].min(if x.tends[0] > 0.0 { 1.0 } else { 0.0 }) < 0.8
    }
    pub fn room_of(&self, thing: usize) -> usize {
        self.things[thing].room as usize
    }
    pub fn lasted(&self, offer: usize) -> T {
        self.last[offer]
    }
    pub fn did(&mut self, offer: usize, t: T) {
        self.last[offer] = t;
    }
    // how much more or less than the others somebody did in the house: 0.6 they did far more, 1.5 it is their turn
    pub fn turn(&self, nth: usize) -> f32 {
        if self.who.len() < 2 {
            return 1.0;
        }
        let all = self.chores.iter().sum::<f32>() / self.who.len() as f32;
        (1.0 + 0.7 * (all - self.chores[nth]) / (all + 60.0)).clamp(0.6, 1.5)
    }
    // How much it bothers whoever looks at it, 0 to about 1. `x`: so much of it as there would be
    pub fn pain(&self, stock: usize, x: f32) -> f32 {
        let n = (self.who.len() + self.children.len()) as f32;
        match stock {
            // enough for the next two days and a bit; and less than until tomorrow is far worse
            GROCERIES => { let (d, e) = ((1.0 - x / (self.mouths() * (2.0 + self.keeps))).max(0.0), (1.0 - x / (self.mouths() * 2.5)).max(0.0)); 1.3 * d * d + 2.0 * e * e }
            DISHES => { let d = x / (4.0 + n * 2.5); 0.75 * d * d }
            LAUNDRY => { let d = x / (n * 4.5); 0.7 * d * d }
            WET => if x > 0.5 { 0.5 } else { 0.0 },
            DIRT => 1.3 * x * x,
            RUBBISH => 0.7 * x * x,
            WATER if self.tap & 1 << WATER == 0 => { let d = (1.0 - x / (2.0 + n)).max(0.0); 1.2 * d * d }
            FUEL if self.tap & 1 << FUEL == 0 => { let d = (1.0 - x / 1.5).max(0.0); 0.9 * d * d }
            _ => 0.0,
        }
    }
    // the best there is to eat, and how good it still is
    pub fn meal(&self, t: T) -> Option<usize> {
        (0..self.meals.len()).filter(|k| self.meals[*k].left > 0.4 && t - self.meals[*k].made < 3 * 1440).max_by(|a, b| self.fresh(*a, t).total_cmp(&self.fresh(*b, t)))
    }
    pub fn fresh(&self, k: usize, t: T) -> f32 {
        self.meals[k].fresh(t)
    }
}
impl Meal {
    pub fn fresh(&self, t: T) -> f32 {
        self.good - ((t - self.made) as f32 / 1440.0).max(0.0) * 0.18
    }
}
impl Child {
    pub fn eats(&self) -> f32 {
        (0.2 + self.age as f32 * 0.06).min(1.0)
    }
    // when they are in bed, and when at school or in a nursery: from which hour to which
    pub fn night(&self) -> (f32, f32) {
        (19.0 + self.age as f32 * 0.21, if self.age < 6 { 6.5 } else { 6.9 })
    }
    pub fn away(&self, t: T) -> bool {
        let (day, h) = (t.div_euclid(1440).rem_euclid(7), t.rem_euclid(1440) as f32 / 60.0);
        self.kept || day < 5 && (self.day.0..self.day.1).contains(&h)
    }
    pub fn asleep(&self, t: T) -> bool {
        let h = t.rem_euclid(1440) as f32 / 60.0;
        let (a, b) = self.night();
        h >= a || h < b
    }
    // whether somebody has to be in the house for them
    pub fn small(&self) -> bool {
        self.age < 9
    }
    // whether they need what is to be had
    pub fn wants(&self, tends: &[f32; 4], evening: bool) -> bool {
        !(tends[0] > 0.0 && self.need[0] > if evening { 0.8 } else { 0.6 } || tends[2] > 0.5 && self.need[2] > 0.5)
    }
    // how they are by now
    pub fn settle(&mut self, t: T) {
        // (half an hour at a time: they fall asleep, wake up and go to school in between)
        while self.at < t {
            let from = self.at;
            self.at = t.min((from.div_euclid(30) + 1) * 30);
            let (n, away, asleep) = ((self.at - from) as f32 / 60.0, self.away(from), self.asleep(from));
            // (at school there is lunch, and other children)
            let by = [if away { 0.12 } else if !asleep { -0.12 } else if self.age == 0 { -0.07 } else { -0.02 }, if asleep { 0.12 } else { -0.05 }, if self.age == 0 { -0.03 } else { -0.018 }, if away { 0.12 } else if asleep { 0.0 } else { -0.10 + self.age as f32 * 0.005 }];
            (0..4).for_each(|k| self.need[k] = (self.need[k] + by[k] * n).clamp(0.0, 1.0));
            // whoever is old enough takes something to eat, washes, and has friends
            if self.age >= 11 {
                (0..4).for_each(|k| self.need[k] = self.need[k].max(0.45));
            } else if self.age >= 7 && !asleep {
                self.need[0] = self.need[0].max(0.25);
            }
        }
    }
}
// From when to when a child of that age is away by day. A nursery from the seventies on, before that a few older ones; a school for all since about 1870;
// and whoever is through with it goes to work or learns something
pub fn school(age: i32, year: i32) -> (f32, f32) {
    let (first, last) = match year { ..1840 => (99, 99), 1840..1870 => (7, 11), 1870..1920 => (6, 13), 1920..1950 => (6, 14), 1950..1975 => (4, 16), _ => (1, 18) };
    let work: f32 = if year < 1950 && age > last && age >= 12 { 17.5 } else { 0.0 };
    if (first..=last).contains(&age) { (8.0, if age < 7 && year > 1949 { 15.5 } else { 14.0 }) } else { (7.0, work.max(7.0)) }
}
// how well off: from what they have put aside and what they earn
// What a household has to go farther with, in metres a minute of the game: a carriage, later a bicycle, later a car
pub const CARRIAGE: f32 = 9.0;
pub const BICYCLE: f32 = 11.25;
pub const CAR: f32 = 14.75;
pub fn rides(rich: f32, v: f32, year: i32) -> f32 {
    let share = |l: &[(i32, f32)]| v < super::by_year(year, l) * (0.3 + 1.4 * rich);
    if share(&[(1900, 0.0), (1925, 0.06), (1950, 0.2), (1970, 0.6), (2000, 0.75)]) {
        CAR
    } else if share(&[(1887, 0.0), (1900, 0.15), (1935, 0.6), (1960, 0.7), (1980, 0.85)]) {
        BICYCLE
    } else if year < 1920 && rich > 0.93 {
        CARRIAGE
    } else {
        0.0
    }
}
pub fn rich(h: &House) -> f32 {
    let n = h.who.iter().filter(|p| p.age >= 18).count().max(1) as f32;
    let purse = h.who.iter().map(|p| p.purse).sum::<f32>() / n / crate::people::book::CROWNS;
    let earns = h.who.iter().filter_map(|p| p.job.as_ref()).map(|w| if w.boss { 1.8 } else { 1.0 }).sum::<f32>() / h.who.len() as f32;
    (0.06 + 0.33 * (1.0 + purse).ln() + 0.16 * earns).clamp(0.0, 1.0)
}
// Whether that thing stands in the home: there has to be such a thing in that year, they have to be well off enough for it, and nothing better does the
// same. What is new only the richest have
fn stands(k: usize, year: i32, home: &Home, key: &dyn Fn(usize) -> u32, grown: &[&super::books::Known], has: &mut [Option<bool>]) -> bool {
    if let Some(h) = has[k] {
        return h;
    }
    let card = &cards().all[k];
    let love = grown.iter().map(|p| (0..5).map(|i| card.love[i] * p.mind[i]).sum::<f32>()).fold(0.0, f32::max);
    let yes = home.can_have(card, year) && unit(key(k)) < card.shares * (1.0 + 1.5 * love)
        && !card.unless.iter().any(|o| stands(*o, year, home, key, grown, has));
    has[k] = Some(yes);
    yes
}
// What stands in it. `n`: how many grown-ups. Gives the bed of each of them as well
pub fn furnish(home: &mut Home, h: &House, n: usize, year: i32) -> Vec<u16> {
    let c = cards();
    let kids = home.children.len();
    let grown: Vec<_> = h.who.iter().filter(|p| p.age >= 18).collect();
    let v = |k: u32| unit(hash(hash(h.home ^ 0x5bd1) ^ k));
    // who shares a bed with whom: the lower one of two has it
    let pair: Vec<Option<usize>> = grown.iter().map(|p| grown.iter().position(|q| q.who == p.wed)).collect();
    let owns = |i: usize| pair[i].is_none_or(|q| i < q);
    // a room with a bath: the rich in 1870, nearly everybody a hundred years later. Before that there is what stands in the yard
    let bath = home.rich >= super::by_year(year, &[(1869, 9.0), (1870, 0.85), (1900, 0.6), (1930, 0.4), (1970, 0.0)]);
    let mut rooms: Vec<u8> = if bath { vec![0, 1, 2] } else { vec![0, 2] };
    if bath && (n + kids >= 5 || home.rich > 0.6 && n + kids > 2) {
        rooms.push(1);
    }
    let first = rooms.len();
    rooms.extend((0..n).filter(|i| owns(*i)).map(|_| 3));
    // (who lives alone and is poor has one room for everything)
    if n == 1 && kids == 0 && home.rich < 0.3 {
        rooms.pop();
    }
    let nursery = rooms.len();
    rooms.extend((0..kids.div_ceil(2)).map(|_| 4));
    rooms.push(5);
    if year >= 1900 && v(1) < 0.4 + home.rich * 0.5 {
        rooms.push(6);
    }
    if !bath || year < 1935 {
        rooms.push(7);
    }
    let living = rooms.iter().position(|r| *r == 2).unwrap();
    home.rooms = rooms.iter().map(|k| Room { kind: *k, shut: NOBODY }).collect();
    let bedroom = |i: usize| -> usize { let i = pair[i].filter(|q| *q < i).unwrap_or(i); if first == nursery { living } else { first + (0..i).filter(|i| owns(*i)).count() } };
    let mut beds = vec![0u16; n];
    let key = |k: usize| hash(h.home ^ (k as u32).wrapping_mul(0x9e37_79b1));
    let mut has: Vec<Option<bool>> = vec![None; c.all.len()];
    for (k, card) in c.all.iter().enumerate().filter(|c| !c.1.town) {
        if !stands(k, year, home, &key, &grown, &mut has) {
            continue;
        }
        let key = key(k);
        let mut put = |room: usize, child: u8, who: &[usize]| {
            let of = hash(key ^ home.things.len() as u32);
            let good = (home.rich * 0.8 + 0.35 * (unit(of) - 0.3)).clamp(0.0, 1.0);
            for w in who {
                beds[*w] = home.things.len() as u16;
            }
            home.things.push(Thing { card: k as u16, room: room as u8, good, worn: unit(hash(of)) * 0.7, broken: false, until: T::MIN, runs: u16::MAX, last: home.chores_at(), child, used: vec![] });
        };
        let here: Vec<usize> = rooms.iter().enumerate().filter(|r| *r.1 as usize == card.room).map(|r| r.0).collect();
        let sleeps = card.offers.clone().any(|o| c.offers[o].does == As::Sleep);
        match card.each {
            Each::Home => if let Some(r) = here.first() { put(*r, 0, &[]) } else if card.room == 3 { put(living, 0, &[]) },
            Each::Room | Each::Bath => if here.is_empty() { put(living, 0, &[]) } else { here.iter().for_each(|r| put(*r, 0, &[])) },
            Each::Person => (0..n).for_each(|i| if let Some(r) = if card.room == 3 { Some(bedroom(i)) } else { here.first().copied() } { put(r, 0, if sleeps { std::slice::from_ref(&i) } else { &[] }) }),
            Each::Pair => (0..n).filter(|i| pair[*i].is_some() && owns(*i)).for_each(|i| put(bedroom(i), 0, &if sleeps { vec![i, pair[i].unwrap()] } else { vec![] })),
            Each::Single => (0..n).filter(|i| pair[*i].is_none()).for_each(|i| put(bedroom(i), 0, if sleeps { std::slice::from_ref(&i) } else { &[] })),
            Each::Child => (0..kids).for_each(|i| put(if here.is_empty() { living } else { here[i / 2 % here.len()] }, i as u8, &[])),
        }
    }
    let c0 = |o: usize| c.known(o, year);
    home.keeps = if home.things.iter().any(|q| c.all[q.card as usize].name == "fridge") { 3.5 } else { 1.8 };
    home.offers = home.things.iter().enumerate().filter(|(i, t)| c.all[t.card as usize].each == Each::Child || home.things[..*i].iter().all(|o| o.card != t.card)).flat_map(|(i, t)| c.all[t.card as usize].offers.clone().filter(|o| c0(*o)).map(move |o| (o as u16, i as u16))).collect();
    home.tap = [WATER, FUEL].iter().filter(|k| home.offers.iter().all(|o| c.offers[o.0 as usize].home[**k] <= 0.0)).fold(0, |a, k| a | 1 << k);
    beds
}
