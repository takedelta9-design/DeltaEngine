// The outbreak. Somebody comes home with a bite, falls ill, dies and gets up again, and whoever they bite goes the same way. It begins on the first day
// of the game, when everything is still as the 300 years left it, so nothing of it is in people.bin: it goes on from there while the game is
// played. The history itself stays as it is; the sicknesses are in ills.rs, and as there every case is kept: who, by whom, where and when.
// Bites only, and only people. Time goes in steps of half an hour, as for the animals. Every throw of the dice comes from who throws it and when
// (`Dice`), one thread, no sums whose order could change: the same world and the same number always give the same outbreak.
use super::super::trades::*;
use super::super::{cell, ALIVE, N, NONE};
use super::{Book, TODAY};
use crate::beasts::Dice;
use crate::grid::LONG;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::Path;

pub const DAY: i32 = 48; // steps
const HOUR: i32 = DAY / 24;
const NEVER: i32 = i32::MAX;

// All first guesses, in one place: change them here only. What happens "in a step" happens in half an hour
#[derive(Clone)]
pub struct Rules {
    pub shows: i32,   // steps from the bite until they feel ill
    pub dies: i32,    // until they are dead
    pub rises: i32,   // until they get up
    pub quick: f32,   // the share of them that is fast at first
    pub quick_for: i32, // and for how long
    pub meet: f32,    // how often a slow one comes upon somebody in a step, by day, where nobody knows of it yet
    pub meet_quick: f32, // a fast one so much more often
    pub night: f32,   // so much of that at night, when doors are shut
    pub bite: f32,    // a grown-up who is caught is bitten
    pub kill: f32,    // or puts it down, once they know what it is
    pub blind: f32,   // of that, while nobody has heard of it
    pub learn: f32,   // how fast a town understands what it sees
    pub hide: f32,    // how much less they are met once everybody stays inside
    pub watch: f32,   // how many of the ill are watched over once everybody knows, and do not get far when they get up
    pub sweep: f32,   // how many of them a town that knows finds in a step by day, as long as it has people enough
    pub band: f32,    // people it takes to go after one
    pub trip: f32,    // whoever has a bite and feels well goes to another town: in a step by day
    pub trip_carter: f32, // the same for those who do it for a living
    pub flee: f32,    // a household leaves, in a step, at the worst
    pub roam: f32,    // one of them walks out of a town, in a step; three times that where hardly anybody is left
    pub cart: f32,    // km an hour on the road
    pub ship: f32,    // at sea
    pub walk: f32,    // a slow one along a road
}
impl Default for Rules {
    fn default() -> Rules {
        Rules { shows: 3 * HOUR, dies: 8 * HOUR, rises: 8 * HOUR + 1, quick: 1.0 / 6.0, quick_for: 2 * HOUR, meet: 0.15, meet_quick: 2.2, night: 0.35, bite: 0.50, kill: 0.08, blind: 0.04, learn: 0.40, hide: 0.85, watch: 0.70, sweep: 0.07, band: 4.0, trip: 0.006, trip_carter: 0.07, flee: 0.01, roam: 0.004, cart: 15.0, ship: 18.0, walk: 1.5 }
    }
}

// ---- Who there is on the first day
pub struct Soul {
    pub who: u32, // their number in the book
    pub age: f32,
    pub bold: f32, // 0..1
    pub home: u32,
    pub trade: u8, // 255: none
}
#[derive(Clone)]
pub struct Town {
    pub name: String,
    pub at: (f32, f32),
    pub region: u32,
    pub place: u32, // its number in the book
}
pub struct Way {
    pub a: u32,
    pub b: u32,
    pub km: f32,
    pub load: f32,
    pub sea: bool,
}
// Everybody below is meant by their place in these lists, not by their number in the book
#[derive(Default)]
pub struct Land {
    pub souls: Vec<Soul>,
    pub homes: Vec<(u32, Vec<u32>)>, // the town, and who lives there
    pub towns: Vec<Town>,
    pub ways: Vec<Way>,
}
impl Land {
    // out of the folder of a finished world. Without height.bin there are no ships
    pub fn read(dir: &Path) -> Option<Land> {
        let b = Book::read(dir)?;
        let mut l = Land::of(&b);
        if let Some(sea) = Sea::read(dir) {
            let boats: Vec<bool> = l.towns.iter().map(|t| b.businesses(t.place).iter().any(|f| b.trade(*f) == BOATS && b.shop(*f).to > TODAY)).collect();
            l.ships(&sea, &boats);
        }
        Some(l)
    }
    pub fn of(b: &Book) -> Land {
        let mut l = Land::default();
        let mut town = vec![NONE; b.places.len()];
        for (k, p) in b.places.iter().enumerate().filter(|p| p.1.to == ALIVE) {
            town[k] = l.towns.len() as u32;
            l.towns.push(Town { name: p.name.clone(), at: p.at, region: p.region, place: k as u32 });
        }
        for h in 0..b.homes as u32 {
            let t = town[b.house(h).place as usize];
            if t == NONE || b.lives(h).is_empty() {
                continue;
            }
            let from = l.souls.len() as u32;
            for p in b.lives(h) {
                let trade = b.works_at(*p, TODAY - 1).map_or(255, |f| b.trade(f) as u8);
                l.souls.push(Soul { who: *p, age: (TODAY - b.born(*p)) as f32 / 365.0, bold: b.mind(*p)[0] * 0.5 + 0.5, home: l.homes.len() as u32, trade });
            }
            l.homes.push((t, (from..l.souls.len() as u32).collect()));
        }
        for k in 0..b.links {
            let (x, y, _, load, cells) = b.path(k);
            let (x, y) = (town[x as usize], town[y as usize]);
            if x != NONE && y != NONE && x != y {
                l.ways.push(Way { a: x, b: y, km: (cells as f32 * 0.29).max(0.3), load, sea: false });
            }
        }
        l
    }
    // Every harbour has a ship to the largest one of its region, and those go to one another, as far as the water reaches. boats: which towns fish
    fn ships(&mut self, sea: &Sea, boats: &[bool]) {
        let mut pop = vec![0usize; self.towns.len()];
        self.homes.iter().for_each(|h| pop[h.0 as usize] += h.1.len());
        let ports: Vec<(u32, usize)> = (0..self.towns.len()).filter(|t| boats[*t]).filter_map(|t| Some((t as u32, sea.near(self.towns[t].at)?))).collect();
        let mut main: Vec<(u32, usize)> = vec![];
        for p in &ports {
            let same = main.iter_mut().find(|m| self.towns[m.0 as usize].region == self.towns[p.0 as usize].region);
            match same {
                Some(m) => if pop[p.0 as usize] > pop[m.0 as usize] { *m = *p },
                None => main.push(*p),
            }
        }
        for (k, m) in main.iter().enumerate() {
            let km = sea.from(m.1);
            for p in &ports {
                let other = main.iter().position(|q| q.0 == p.0);
                let own = self.towns[p.0 as usize].region == self.towns[m.0 as usize].region;
                let d = km[p.1];
                // what is near is walked to
                if p.0 != m.0 && d.is_finite() && (own && d > 8.0 || other.is_some_and(|o| o > k)) {
                    self.ways.push(Way { a: m.0, b: p.0, km: d.max(1.0), load: if own { 0.5 } else { 1.5 }, sea: true });
                }
            }
        }
    }
}
// where ships can go: cells of 512 m that are mostly sea
struct Sea(Vec<bool>);
impl Sea {
    fn read(dir: &Path) -> Option<Sea> {
        let h = std::fs::read(dir.join("height.bin")).ok()?;
        let j: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("world.json")).or_else(|_| std::fs::read(dir.join("world.part"))).ok()?).ok()?;
        let (n, low, span) = (j["n"].as_u64()? as usize, j["low"].as_f64()? as f32, j["span"].as_f64()? as f32);
        if n < N || h.len() != n * n * 4 {
            return None;
        }
        let k = n / N;
        let wet = |i: usize| u16::from_le_bytes([h[i * 4], h[i * 4 + 1]]) as f32 / 65535.0 * span + low <= 0.0;
        Some(Sea((0..N * N).map(|c| (0..k * k).filter(|q| wet((c / N * k + q / k) * n + c % N * k + q % k)).count() * 2 > k * k).collect()))
    }
    // the water next to a town, within 1.5 km
    fn near(&self, at: (f32, f32)) -> Option<usize> {
        let d = LONG / N as f32;
        let near = (-3..=3).flat_map(|j| (-3..=3).map(move |i| (i, j))).map(|(i, j)| (i * i + j * j, cell((at.0 + i as f32 * d, at.1 + j as f32 * d), N)));
        near.filter(|c| self.0[c.1]).min().map(|c| c.1)
    }
    // km by water from there to everywhere
    fn from(&self, start: usize) -> Vec<f32> {
        let mut best = vec![u32::MAX; N * N];
        let mut heap = BinaryHeap::from([(Reverse(0u32), start)]);
        best[start] = 0;
        while let Some((Reverse(d), c)) = heap.pop() {
            if d > best[c] {
                continue;
            }
            for k in (0..9).filter(|k| *k != 4) {
                let (i, j) = (k % 3, k / 3);
                let e = (c / N + N + j - 1) % N * N + (c % N + N + i - 1) % N;
                let m = d + if i != 1 && j != 1 { 724 } else { 512 }; // metres
                if self.0[e] && m < best[e] {
                    best[e] = m;
                    heap.push((Reverse(m), e));
                }
            }
        }
        best.into_iter().map(|d| if d == u32::MAX { f32::INFINITY } else { d as f32 / 1000.0 }).collect()
    }
}

// ---- What happens
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage { Well, Bitten, Ill, Dead, Risen, Down }
// how somebody came by it: far from home before it began, under their own roof, in the street, while they went after them, on the road, aboard,
// or in the game itself, near the player
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How { Away, Home, Street, Hunt, Road, Ship, Seen }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where { Town(u32), Way(u32) }
#[derive(Clone, PartialEq, Debug)]
pub struct Bite {
    pub who: u32,
    pub by: u32, // NONE: nobody known
    pub at: i32,
    pub shows: i32,
    pub dies: i32,
    pub rises: i32,
    pub quick: bool,
    pub how: How,
    pub place: Where,
    pub down: i32, // when it was put down for good, and by whom
    pub down_by: u32,
}
impl Bite {
    pub fn stage(&self, now: i32) -> Stage {
        if now >= self.down { Stage::Down } else if now >= self.rises { Stage::Risen } else if now >= self.dies { Stage::Dead } else if now >= self.shows { Stage::Ill } else { Stage::Bitten }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Normal, Struck, Held, Fallen }
// how it came to a town
#[derive(Clone, PartialEq, Debug)]
pub struct Reached {
    pub town: u32,
    pub at: i32,
    pub from: u32, // the town before; NONE: it began here
    pub sea: bool,
    pub who: u32,
    pub stage: Stage, // what they were when they came
}
#[derive(Clone, PartialEq, Debug)]
struct Fate {
    state: State,
    since: i32,
    first: usize, // who lived there on the first day
    knows: f32,   // 0 nobody has heard of it, 1 everybody is on their guard
    quiet: i32,   // the last step with one of them or somebody bitten in it
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum At { Town(u32), Trip, Road { way: u32, from: u32, to: u32, left: f32 } }
#[derive(Clone, PartialEq, Debug)]
struct Trip {
    who: Vec<u32>,
    way: u32,
    from: u32,
    to: u32,
    left: f32, // km
}
pub struct Outbreak {
    pub land: Land,
    pub rules: Rules,
    pub now: i32, // steps since the midnight before the first morning
    pub bites: Vec<Bite>,
    pub reached: Vec<Reached>,
    seed: u64,
    case: Vec<u32>, // of everybody: their bite
    at: Vec<At>,
    slot: Vec<u32>, // where they stand in `here`
    fled: Vec<bool>,
    here: Vec<Vec<u32>>,  // of every town: who is there and lives
    risen: Vec<Vec<u32>>, // and who walks there
    roads: Vec<u32>,      // who walks along a road
    open: Vec<u32>,       // the bites of those who are not up yet
    guests: Vec<u32>,     // who is well and somewhere else for a while
    trips: Vec<Trip>,
    fate: Vec<Fate>,
    ways: Vec<Vec<u32>>, // of every town
}
// what a throw is for, so that two of the same person in the same step have nothing to do with each other
#[derive(Clone, Copy)]
enum For { First, Case, Trip, Hunt, Sweep, Flee, Roam, Aboard, Road, Watch }

impl Outbreak {
    // nobody is bitten yet
    pub fn new(land: Land, seed: u32, rules: Rules) -> Outbreak {
        let (n, m) = (land.souls.len(), land.towns.len());
        let mut here = vec![vec![]; m];
        let mut slot = vec![0; n];
        let mut at = vec![At::Town(0); n];
        for (t, who) in &land.homes {
            for p in who {
                slot[*p as usize] = here[*t as usize].len() as u32;
                at[*p as usize] = At::Town(*t);
                here[*t as usize].push(*p);
            }
        }
        let mut ways = vec![vec![]; m];
        for (k, w) in land.ways.iter().enumerate() {
            ways[w.a as usize].push(k as u32);
            ways[w.b as usize].push(k as u32);
        }
        let fate = here.iter().map(|h: &Vec<u32>| Fate { state: State::Normal, since: 0, first: h.len(), knows: 0.0, quiet: 0 }).collect();
        Outbreak { land, rules, now: 0, bites: vec![], reached: vec![], seed: (seed as u64) << 32 | 0x0dead, case: vec![NONE; n], at, slot, fled: vec![false; n], here, risen: vec![vec![]; m], roads: vec![], open: vec![], guests: vec![], trips: vec![], fate, ways }
    }
    // Somebody who travels for work comes home in the afternoon of the first day and has been bitten, nobody knows by whom. They do not live alone
    pub fn begin(land: Land, seed: u32) -> Outbreak {
        let mut o = Outbreak::new(land, seed, Rules::default());
        let mut d = o.dice(0, For::First);
        let fit = |s: &Soul, want: &[usize]| (20.0..60.0).contains(&s.age) && (want.is_empty() || want.contains(&(s.trade as usize))) && { let h = &o.land.homes[s.home as usize]; h.1.len() > 2 && o.here[h.0 as usize].len() >= 100 && !o.ways[h.0 as usize].is_empty() };
        let of = |want: &[usize]| -> Vec<u32> { (0..o.land.souls.len() as u32).filter(|p| fit(&o.land.souls[*p as usize], want)).collect() };
        let l = [&[CARTER][..], &[BOATS, INN, SHOP, OFFICE], &[]].into_iter().map(of).find(|l| !l.is_empty());
        let at = 15 * HOUR + d.below(3 * HOUR as usize) as i32;
        // a land of hamlets: then anybody
        let who = l.map(|l| l[d.below(l.len())]).or_else(|| (!o.land.souls.is_empty()).then(|| d.below(o.land.souls.len()) as u32));
        if let Some(who) = who {
            o.now = at;
            o.bitten(who, NONE, How::Away);
            o.now = 0;
        }
        o
    }
    fn dice(&self, who: u32, what: For) -> Dice {
        Dice::new(self.seed ^ who as u64, (self.now as u64) << 8 | what as u64)
    }
    pub fn stage(&self, p: u32) -> Stage {
        // the first one is chosen before it happens
        self.bites.get(self.case[p as usize] as usize).filter(|b| b.at <= self.now).map_or(Stage::Well, |b| b.stage(self.now))
    }
    fn lives(&self, p: u32) -> bool {
        matches!(self.stage(p), Stage::Well | Stage::Bitten | Stage::Ill)
    }
    // whether it is one of the fast ones, and still is
    pub fn is_quick(&self, p: u32) -> bool {
        self.bites.get(self.case[p as usize] as usize).is_some_and(|b| b.quick && b.stage(self.now) == Stage::Risen && self.now < b.rises + self.rules.quick_for)
    }
    pub fn state(&self, town: u32) -> State {
        self.fate[town as usize].state
    }
    pub fn living(&self, town: u32) -> usize {
        self.here[town as usize].len()
    }
    pub fn walking(&self, town: u32) -> usize {
        self.risen[town as usize].len()
    }
    // 0..1: how much a town knows
    pub fn knows(&self, town: u32) -> f32 {
        self.fate[town as usize].knows
    }
    // For the game: somebody near the player was bitten. Whether it became a case: nobody has two
    pub fn bite(&mut self, who: u32, by: u32) -> bool {
        self.lives(who) && (by == NONE || self.stage(by) == Stage::Risen) && self.bitten(who, by, How::Seen)
    }
    // the same for one that was put down; by: NONE for the player
    pub fn put_down(&mut self, who: u32, by: u32) -> bool {
        if self.stage(who) != Stage::Risen {
            return false;
        }
        let b = &mut self.bites[self.case[who as usize] as usize];
        (b.down, b.down_by) = (self.now, by);
        match self.at[who as usize] {
            At::Town(t) => self.risen[t as usize].retain(|p| *p != who),
            At::Road { .. } => self.roads.retain(|p| *p != who),
            At::Trip => {}
        }
        true
    }
    fn bitten(&mut self, who: u32, by: u32, how: How) -> bool {
        if self.case[who as usize] != NONE {
            return false;
        }
        let place = match self.at[if by == NONE { who } else { by } as usize] {
            At::Town(t) => Where::Town(t),
            At::Road { way, .. } => Where::Way(way),
            At::Trip => Where::Way(self.trips.iter().find(|t| t.who.contains(&who)).map_or(NONE, |t| t.way)),
        };
        let (r, at) = (&self.rules, self.now);
        let quick = self.dice(who, For::Case).f() < r.quick;
        self.case[who as usize] = self.bites.len() as u32;
        self.open.push(self.bites.len() as u32);
        self.bites.push(Bite { who, by, at, shows: at + r.shows, dies: at + r.dies, rises: at + r.rises, quick, how, place, down: NEVER, down_by: NONE });
        true
    }

    // ---- Who is where
    fn come(&mut self, p: u32, t: u32) {
        self.at[p as usize] = At::Town(t);
        if self.lives(p) {
            self.slot[p as usize] = self.here[t as usize].len() as u32;
            self.here[t as usize].push(p);
        } else if self.stage(p) == Stage::Risen {
            self.risen[t as usize].push(p);
        }
    }
    fn gone(&mut self, p: u32, t: u32) {
        let (l, k) = (&mut self.here[t as usize], self.slot[p as usize] as usize);
        l.swap_remove(k);
        if let Some(q) = l.get(k) {
            self.slot[*q as usize] = k as u32;
        }
    }
    fn town(&self, p: u32) -> Option<u32> {
        match self.at[p as usize] { At::Town(t) => Some(t), _ => None }
    }
    fn home(&self, p: u32) -> u32 {
        self.land.homes[self.land.souls[p as usize].home as usize].0
    }
    // those of the same household who are in the same town and live
    fn family(&self, p: u32) -> Vec<u32> {
        self.land.homes[self.land.souls[p as usize].home as usize].1.iter().copied().filter(|q| *q != p && self.at[*q as usize] == self.at[p as usize] && self.lives(*q)).collect()
    }
    fn end(&self, way: u32, from: u32) -> u32 {
        let w = &self.land.ways[way as usize];
        if w.a == from { w.b } else { w.a }
    }
    fn leave(&mut self, who: Vec<u32>, way: u32, from: u32) {
        for p in &who {
            self.gone(*p, from);
            self.at[*p as usize] = At::Trip;
        }
        let (to, left) = (self.end(way, from), self.land.ways[way as usize].km);
        self.trips.push(Trip { who, way, from, to, left });
    }
    fn arrives(&mut self, p: u32, from: u32, to: u32, way: u32) {
        self.come(p, to);
        let stage = self.stage(p);
        if stage != Stage::Well && stage != Stage::Down && !self.reached.iter().any(|r| r.town == to) {
            self.reached.push(Reached { town: to, at: self.now, from, sea: self.land.ways[way as usize].sea, who: p, stage });
        }
        if stage == Stage::Well && !self.fled[p as usize] && self.home(p) != to {
            self.guests.push(p);
        }
    }

    // ---- Half an hour
    pub fn go(&mut self, steps: i32) {
        (0..steps).for_each(|_| self.step());
    }
    pub fn step(&mut self) {
        self.now += 1;
        let hour = self.now.rem_euclid(DAY) / HOUR;
        let day = (6..20).contains(&hour);
        let mut seen = vec![0.0f32; self.here.len()]; // what the people of each town see of it in this step
        self.turn(&mut seen);
        self.travel(day);
        self.under_way(&mut seen);
        self.hunt(day, &mut seen);
        self.sweep(day, &mut seen);
        self.flee(day);
        self.roam(&mut seen);
        self.word(&seen);
        self.judge();
    }
    // the bitten die, and get up
    fn turn(&mut self, seen: &mut [f32]) {
        // first all who die now, so that nobody of them lifts a hand any more
        for k in 0..self.open.len() {
            let b = &self.bites[self.open[k] as usize];
            if let (true, At::Town(t)) = (self.now == b.dies, self.at[b.who as usize]) {
                self.gone(b.who, t);
            }
        }
        let mut k = 0;
        while k < self.open.len() {
            let b = &self.bites[self.open[k] as usize];
            let p = b.who;
            if self.now < b.rises {
                k += 1;
                continue;
            }
            self.open.remove(k);
            match self.at[p as usize] {
                At::Town(t) => {
                    self.risen[t as usize].push(p);
                    self.wakes(p, t, seen);
                }
                At::Road { .. } => self.roads.push(p),
                At::Trip => {}
            }
        }
    }
    // it gets up among its own: watched over by those who know, or by a bed where nobody expects it
    fn wakes(&mut self, p: u32, t: u32, seen: &mut [f32]) {
        let ti = t as usize;
        let knows = self.fate[ti].knows;
        let mut d = self.dice(p, For::Watch);
        let hands = self.here[ti].len() as f32 / (self.here[ti].len() + 2 * self.risen[ti].len()) as f32;
        let family = self.family(p);
        seen[ti] += 1.0;
        if d.f() < self.rules.watch * knows * hands {
            let by = family.iter().copied().filter(|q| self.land.souls[*q as usize].age >= 16.0).max_by(|a, b| self.strong(*a).total_cmp(&self.strong(*b)).then(b.cmp(a))).or_else(|| self.one_of(t, &mut d));
            if let Some(by) = by {
                self.put_down(p, by);
                return;
            }
        }
        let help = family.len() as f32;
        for q in family {
            if self.stage(p) == Stage::Risen && d.f() < 0.55 * (1.0 - 0.5 * knows) {
                self.fight(p, q, help - 1.0, knows, How::Home, &mut d);
            }
        }
    }
    fn one_of(&self, t: u32, d: &mut Dice) -> Option<u32> {
        let l = &self.here[t as usize];
        (!l.is_empty()).then(|| l[d.below(l.len())])
    }
    // how well somebody can look after themselves; 1 is a usual grown-up
    fn strong(&self, p: u32) -> f32 {
        let s = &self.land.souls[p as usize];
        let body = if s.age < 8.0 { 0.15 } else if s.age < 15.0 { 0.45 } else if s.age < 55.0 { 1.0 } else { (1.0 - (s.age - 55.0) * 0.022).max(0.3) };
        body * (0.7 + 0.6 * s.bold) * if s.trade as usize == HALL { 1.6 } else { 1.0 } * if self.stage(p) == Stage::Ill { 0.4 } else { 1.0 }
    }
    // one of them has got hold of somebody. help: how many stand by
    fn fight(&mut self, z: u32, p: u32, help: f32, knows: f32, how: How, d: &mut Dice) {
        let (r, s, quick) = (&self.rules, self.strong(p), self.is_quick(z));
        let down = (r.kill * s * (r.blind + (1.0 - r.blind) * knows) * (1.0 + 0.25 * help.min(4.0)) * if quick { 0.6 } else { 1.0 }).min(0.85);
        let bite = (r.bite * (1.0 - 0.35 * knows) / (0.5 + 0.5 * s) * if quick { 1.4 } else { 1.0 }).min(0.95);
        let x = d.f();
        if x < down {
            self.put_down(z, p);
        } else if x < down + (1.0 - down) * bite {
            self.bitten(p, z, how);
        }
    }

    // ---- From town to town
    // who has a bite and feels well does what they always do; who is away goes home
    fn travel(&mut self, day: bool) {
        if !day {
            return;
        }
        let bitten: Vec<u32> = self.open.iter().map(|c| self.bites[*c as usize].who).filter(|p| self.stage(*p) == Stage::Bitten && self.bites[self.case[*p as usize] as usize].how != How::Away).collect();
        for p in bitten {
            let Some(t) = self.town(p) else { continue };
            let s = &self.land.souls[p as usize];
            let mut d = self.dice(p, For::Trip);
            let back = self.home(p) != t && !self.fled[p as usize];
            let often = if back { 0.15 } else if s.age < 16.0 { 0.0 } else if s.trade as usize == CARTER { self.rules.trip_carter } else { self.rules.trip };
            if d.f() >= often {
                continue;
            }
            let way = if back { self.ways[t as usize].iter().copied().find(|w| self.end(*w, t) == self.home(p)) } else { self.some_way(t, &mut d, |w| 1.0 + w.load) };
            let Some(w) = way else { continue };
            self.set_out(p, w, t, &mut d);
        }
        for p in std::mem::take(&mut self.guests) {
            let Some(t) = self.town(p).filter(|t| self.stage(p) == Stage::Well && *t != self.home(p)) else { continue };
            let mut d = self.dice(p, For::Trip);
            let way = self.ways[t as usize].iter().copied().find(|w| self.end(*w, t) == self.home(p) && self.fate[self.home(p) as usize].state != State::Fallen);
            match way {
                Some(w) if d.f() < 0.12 => self.leave(vec![p], w, t),
                Some(_) => self.guests.push(p),
                None => {}
            }
        }
    }
    // a ship takes others along as well
    fn set_out(&mut self, p: u32, way: u32, from: u32, d: &mut Dice) {
        let mut who = vec![p];
        for _ in 0..if self.land.ways[way as usize].sea { 3 + d.below(8) } else { 0 } {
            if let Some(q) = self.one_of(from, d).filter(|q| self.land.souls[*q as usize].age >= 16.0 && self.stage(*q) == Stage::Well && !who.contains(q)) {
                who.push(q);
            }
        }
        self.leave(who, way, from);
    }
    fn some_way(&self, t: u32, d: &mut Dice, good: impl Fn(&Way) -> f32) -> Option<u32> {
        let l = &self.ways[t as usize];
        let all: f32 = l.iter().map(|w| good(&self.land.ways[*w as usize])).sum();
        let mut x = d.f() * all;
        l.iter().copied().filter(|w| good(&self.land.ways[*w as usize]) > 0.0).find(|w| { x -= good(&self.land.ways[*w as usize]); x <= 0.0 })
    }
    fn under_way(&mut self, seen: &mut [f32]) {
        for mut t in std::mem::take(&mut self.trips) {
            // one that got up among them. (`bitten` looks for the trip in the list)
            for z in t.who.clone() {
                if self.stage(z) != Stage::Risen {
                    continue;
                }
                let l: Vec<u32> = t.who.iter().copied().filter(|p| self.lives(*p)).collect();
                if l.is_empty() {
                    break;
                }
                let mut d = self.dice(z, For::Aboard);
                let p = l[d.below(l.len())];
                self.trips.push(t.clone());
                self.fight(z, p, l.len() as f32 - 1.0, 0.0, if self.land.ways[t.way as usize].sea { How::Ship } else { How::Road }, &mut d);
                self.trips.pop();
            }
            let sea = self.land.ways[t.way as usize].sea;
            let steered = t.who.iter().any(|p| self.lives(*p));
            if !steered && !sea {
                // they lie or walk where it stopped
                for p in t.who {
                    self.at[p as usize] = At::Road { way: t.way, from: t.from, to: t.to, left: t.left.max(0.0) };
                    if self.stage(p) == Stage::Risen {
                        self.roads.push(p);
                    }
                }
                continue;
            }
            // a ship nobody steers any more drifts ashore in the end
            t.left -= if !sea { self.rules.cart } else if steered { self.rules.ship } else { self.rules.ship * 0.1 } / HOUR as f32;
            if t.left > 0.0 {
                self.trips.push(t);
                continue;
            }
            for p in &t.who {
                self.arrives(*p, t.from, t.to, t.way);
                seen[t.to as usize] += (self.stage(*p) == Stage::Risen) as u32 as f32;
            }
        }
    }

    // ---- In the towns
    fn hunt(&mut self, day: bool, seen: &mut [f32]) {
        for t in 0..self.here.len() as u32 {
            let ti = t as usize;
            for z in self.risen[ti].clone() {
                let (n, m) = (self.here[ti].len() as f32, self.risen[ti].len() as f32);
                if n == 0.0 {
                    break;
                }
                let knows = self.fate[ti].knows;
                let r = &self.rules;
                // doors hold against a few and not against many
                let hide = r.hide * knows * (1.0 - 1.5 * m / n).max(0.0);
                let meet = r.meet * if self.is_quick(z) { r.meet_quick } else { 1.0 } * if day { 1.0 } else { r.night } * (1.0 - hide) * (n / 40.0).min(1.0);
                let mut d = self.dice(z, For::Hunt);
                if self.stage(z) != Stage::Risen || d.f() >= meet {
                    continue;
                }
                let Some(p) = self.one_of(t, &mut d) else { break };
                seen[ti] += 0.5;
                self.fight(z, p, if day { 1.0 } else { 0.0 }, knows, How::Street, &mut d);
            }
        }
    }
    // a town that knows goes after them, by day and together. It needs people enough for each
    fn sweep(&mut self, day: bool, seen: &mut [f32]) {
        for t in 0..self.here.len() as u32 {
            let ti = t as usize;
            let knows = self.fate[ti].knows;
            if !day || knows < 0.25 || self.risen[ti].is_empty() {
                continue;
            }
            let able: Vec<u32> = self.here[ti].iter().copied().filter(|p| self.stage(*p) == Stage::Well && (17.0..62.0).contains(&self.land.souls[*p as usize].age)).filter(|p| { let s = &self.land.souls[*p as usize]; s.trade as usize == HALL || s.bold > 0.62 }).collect();
            if able.is_empty() {
                continue;
            }
            let enough = (able.len() as f32 * knows / (self.rules.band * self.risen[ti].len() as f32)).min(1.0);
            for z in self.risen[ti].clone() {
                let mut d = self.dice(z, For::Sweep);
                if d.f() < self.rules.sweep * knows * enough {
                    let p = able[d.below(able.len())];
                    if self.lives(p) {
                        self.fight(z, p, 4.0 * enough, 1.0, How::Hunt, &mut d);
                        seen[ti] += 0.5;
                    }
                }
            }
        }
    }
    // households leave for another town, with whoever of them has a bite
    fn flee(&mut self, day: bool) {
        for t in 0..self.here.len() as u32 {
            let ti = t as usize;
            let f = &self.fate[ti];
            let bad = (self.risen[ti].len() as f32 / self.here[ti].len().max(1) as f32 * 6.0).min(1.0);
            if f.knows < 0.3 || bad < 0.06 {
                continue;
            }
            let p = self.rules.flee * bad * f.knows * if day { 1.0 } else { 0.3 };
            for head in self.here[ti].clone() {
                // the first grown-up of a household who is there speaks for it
                if self.at[head as usize] != At::Town(t) || self.dice(head, For::Flee).f() >= p {
                    continue;
                }
                let mut who = self.family(head);
                let grown = |q: u32| self.land.souls[q as usize].age >= 16.0;
                if !grown(head) || who.iter().any(|q| *q < head && grown(*q)) {
                    continue;
                }
                who.insert(0, head);
                let mut d = self.dice(head, For::Trip);
                // word of the towns around is a day old at best: they know which have fallen, and go where many live
                let good = |w: &Way| { let to = if w.a == t { w.b } else { w.a }; if self.fate[to as usize].state == State::Fallen || w.sea && !day { 0.0 } else { (self.here[to as usize].len() as f32 + 20.0).sqrt() / (4.0 + w.km) } };
                let Some(way) = self.some_way(t, &mut d, good) else { continue };
                who.iter().for_each(|q| self.fled[*q as usize] = true);
                self.leave(who, way, t);
            }
        }
    }
    // some walk out along the roads, and whoever comes along there meets them
    fn roam(&mut self, seen: &mut [f32]) {
        let day = (6..20).contains(&(self.now.rem_euclid(DAY) / HOUR));
        for z in std::mem::take(&mut self.roads) {
            let At::Road { way, from, to, left } = self.at[z as usize] else { continue };
            let km = self.land.ways[way as usize].km;
            let mut d = self.dice(z, For::Road);
            let left = left - self.rules.walk / HOUR as f32 * if self.is_quick(z) { 3.0 } else { 1.0 };
            if left <= 0.0 {
                self.arrives(z, from, to, way);
                seen[to as usize] += 0.5;
                continue;
            }
            self.at[z as usize] = At::Road { way, from, to, left };
            let end = if left < km * 0.5 { to } else { from };
            if day && d.f() < 0.05 {
                if let Some(p) = self.one_of(end, &mut d).filter(|p| self.land.souls[*p as usize].age >= 12.0) {
                    let knows = self.fate[end as usize].knows;
                    // who knows does not go out alone
                    if d.f() > knows * 0.8 {
                        self.fight(z, p, 0.0, knows, How::Road, &mut d);
                        seen[end as usize] += 0.5;
                    }
                }
            }
            if self.stage(z) == Stage::Risen {
                self.roads.push(z);
            }
        }
        for t in 0..self.here.len() as u32 {
            let few = self.here[t as usize].len() * 20 < self.fate[t as usize].first;
            for z in self.risen[t as usize].clone() {
                let mut d = self.dice(z, For::Roam);
                if d.f() >= self.rules.roam * if few { 3.0 } else { 1.0 } {
                    continue;
                }
                let Some(way) = self.some_way(t, &mut d, |w| if w.sea { 0.0 } else { 1.0 / (1.0 + w.km) }) else { continue };
                self.risen[t as usize].retain(|q| *q != z);
                self.at[z as usize] = At::Road { way, from: t, to: self.end(way, t), left: self.land.ways[way as usize].km };
                self.roads.push(z);
            }
        }
    }
    // what is seen is told, in the town and along the roads; where it stays quiet they grow careless again
    fn word(&mut self, seen: &[f32]) {
        let learn = self.rules.learn;
        for (f, (s, l)) in self.fate.iter_mut().zip(seen.iter().zip(&self.here)) {
            let k = s * learn / (8.0 + (l.len() as f32).sqrt());
            f.knows += (1.0 - f.knows) * k.min(0.5);
            if self.now - f.quiet > 3 * DAY {
                f.knows *= 0.997;
            }
        }
        let was: Vec<f32> = self.fate.iter().map(|f| f.knows).collect();
        for w in &self.land.ways {
            for (x, y) in [(w.a as usize, w.b as usize), (w.b as usize, w.a as usize)] {
                self.fate[y].knows += (was[x] * 0.7 - was[y]).max(0.0) * if w.sea { 0.004 } else { 0.05 / (1.0 + w.km * 0.2) };
            }
        }
        self.fate.iter_mut().for_each(|f| f.knows = f.knows.min(1.0));
    }
    fn judge(&mut self) {
        let mut ill = vec![false; self.here.len()];
        for c in &self.open {
            let b = &self.bites[*c as usize];
            if let (true, At::Town(t)) = (b.at <= self.now, self.at[b.who as usize]) {
                ill[t as usize] = true;
                if b.by == NONE && !self.reached.iter().any(|r| r.town == t) {
                    self.reached.push(Reached { town: t, at: self.now, from: NONE, sea: false, who: b.who, stage: Stage::Bitten });
                }
            }
        }
        for t in 0..self.here.len() {
            let trouble = ill[t] || !self.risen[t].is_empty();
            let (n, now) = (self.here[t].len(), self.now);
            let f = &mut self.fate[t];
            if trouble {
                f.quiet = now;
            }
            let next = match f.state {
                State::Fallen => State::Fallen, // whoever comes there later does not make it a town again
                _ if f.first > 0 && n * 20 <= f.first && (trouble || f.state != State::Normal) => State::Fallen,
                State::Normal | State::Held if trouble => State::Struck,
                State::Struck if now - f.quiet >= 2 * DAY => State::Held,
                s => s,
            };
            if next != f.state {
                (f.state, f.since) = (next, now);
            }
        }
    }

    // ---- What came of it
    // whether it all fits together: nothing in it if it does
    pub fn faults(&self) -> Vec<String> {
        let mut o = vec![];
        let mut bad = |what: &str, n: usize| if n > 0 { o.push(format!("{what}: {n}")) };
        let b = &self.bites;
        bad("stages out of order", b.iter().filter(|b| !(b.at < b.shows && b.shows < b.dies && b.dies < b.rises && b.rises <= b.down)).count());
        bad("bitten by somebody who was not up", b.iter().filter(|x| x.by != NONE && b.get(self.case[x.by as usize] as usize).is_none_or(|z| x.at < z.rises || x.at > z.down)).count());
        bad("bitten by nobody", b.iter().skip(1).filter(|x| x.by == NONE && x.how != How::Seen).count());
        bad("more than one case, or another's", b.iter().enumerate().filter(|(k, b)| self.case[b.who as usize] != *k as u32).count());
        bad("put down by somebody who could not", b.iter().filter(|x| x.down_by != NONE && b.get(self.case[x.down_by as usize] as usize).is_some_and(|z| z.dies <= x.down)).count());
        let mut times = vec![0u8; self.at.len()];
        self.here.iter().chain(&self.risen).chain([&self.roads]).chain(self.trips.iter().map(|t| &t.who)).flatten().for_each(|p| times[*p as usize] += 1);
        // the dead who lie somewhere are in no list
        bad("in no place or in two", (0..times.len()).filter(|p| { let there = self.lives(*p as u32) || self.stage(*p as u32) == Stage::Risen; if self.at[*p] == At::Trip { times[*p] != 1 } else { times[*p] != there as u8 } }).count());
        bad("dead among the living", self.here.iter().flatten().filter(|p| !self.lives(**p)).count());
        bad("not up and walking", self.risen.iter().flatten().chain(&self.roads).filter(|p| self.stage(**p) != Stage::Risen).count());
        o
    }
    // living, bitten and not dead yet, dead for now, walking, put down
    pub fn count(&self) -> [usize; 5] {
        let mut o = [0; 5];
        for p in 0..self.at.len() as u32 {
            match self.stage(p) {
                Stage::Well => o[0] += 1,
                Stage::Bitten | Stage::Ill => { o[0] += 1; o[1] += 1 }
                Stage::Dead => o[2] += 1,
                Stage::Risen => o[3] += 1,
                Stage::Down => o[4] += 1,
            }
        }
        o
    }
    pub fn towns(&self, s: State) -> usize {
        self.fate.iter().filter(|f| f.state == s).count()
    }
    // one number for all of it, to see whether two are the same
    pub fn sum(&self) -> u64 {
        let mut h = Dice::new(self.now as u64, self.bites.len() as u64);
        let mut put = |a: u32, b: i32| h = Dice::new(h.next() ^ a as u64, b as u32 as u64);
        self.bites.iter().for_each(|b| { put(b.who, b.at); put(b.by, b.down); put(b.down_by, b.how as i32) });
        self.reached.iter().for_each(|r| put(r.town, r.at));
        self.fate.iter().for_each(|f| { put(f.state as u32, f.since); put(f.knows.to_bits(), f.quiet) });
        self.here.iter().chain(&self.risen).for_each(|l| { put(NONE, l.len() as i32); l.iter().for_each(|p| put(*p, 0)) });
        h.next()
    }
    // in words. name: what somebody is called, by their number in the book
    pub fn tell(&self, name: &dyn Fn(u32) -> String) -> String {
        let who = |p: u32| if p == NONE { "nobody known".into() } else { name(self.land.souls[p as usize].who) };
        let town = |t: u32| &self.land.towns[t as usize].name;
        let place = |w: Where| match w { Where::Town(t) => town(t).clone(), Where::Way(w) => self.land.ways.get(w as usize).map_or("under way".into(), |w| format!("between {} and {}", town(w.a), town(w.b))) };
        let mut o = String::from("The first bites:\n");
        for b in self.bites.iter().take(12) {
            o += &format!("  {}: {}, by {}, {} ({:?})\n", clock(b.at), who(b.who), who(b.by), place(b.place), b.how);
        }
        o += "How it travelled:\n";
        for r in self.reached.iter().take(40) {
            o += &match r.from { NONE => format!("  {}: it begins in {} with {}\n", clock(r.at), town(r.town), who(r.who)), f => format!("  {}: {} brings it from {} to {} {} ({:?})\n", clock(r.at), who(r.who), town(f), town(r.town), if r.sea { "by ship" } else { "by road" }, r.stage) };
        }
        o += &format!("Towns: {} untouched, {} struck, {} held, {} fallen\n", self.towns(State::Normal), self.towns(State::Struck), self.towns(State::Held), self.towns(State::Fallen));
        let mut l: Vec<usize> = (0..self.fate.len()).filter(|t| self.fate[*t].state != State::Normal).collect();
        l.sort_by_key(|t| Reverse(self.fate[*t].first));
        for t in l.into_iter().take(25) {
            let f = &self.fate[t];
            o += &format!("  {:24} {:?} since {}: {} lived there, {} do now, {} walk\n", self.land.towns[t].name, f.state, clock(f.since), f.first, self.here[t].len(), self.risen[t].len());
        }
        let wrong = self.faults();
        o + &if wrong.is_empty() { "everything fits together".into() } else { format!("WRONG: {}", wrong.join("; ")) }
    }
}
pub fn clock(step: i32) -> String {
    let h = step.rem_euclid(DAY);
    format!("day {}, {:02}:{:02}", step.div_euclid(DAY) + 1, h / HOUR, h % HOUR * 60 / HOUR)
}

#[cfg(test)]
mod tests {
    use super::*;
    // A made-up land: two regions of nine towns with roads between neighbours, and one ship from the one to the other. No world is needed
    fn land(seed: u32, roads: bool, ship: bool) -> Land {
        let mut d = Dice::new(seed as u64, 77);
        let mut l = Land::default();
        for t in 0..18u32 {
            let k = t % 9;
            l.towns.push(Town { name: format!("Town {t}"), at: ((k % 3) as f32 * 4000.0 + (t / 9) as f32 * 60_000.0, (k / 3) as f32 * 4000.0), region: t / 9, place: t });
            let pop = [3000, 900, 400, 250, 150, 600, 120, 200, 300][k as usize];
            let from = l.souls.len();
            while l.souls.len() - from < pop {
                let first = l.souls.len() as u32;
                let old = 24.0 + d.f() * 50.0;
                for i in 0..1 + d.below(5) {
                    let trade = match d.below(100) { 0..=2 => CARTER, 3..=5 => HALL, 6..=9 => SHOP, 10..=40 => FARM, _ => 255 };
                    let age = if i < 2 { old } else { d.f() * 18.0 };
                    l.souls.push(Soul { who: l.souls.len() as u32, age, bold: (d.f() + d.f()) * 0.5, home: l.homes.len() as u32, trade: if age < 16.0 { 255 } else { trade as u8 } });
                }
                l.homes.push((t, (first..l.souls.len() as u32).collect()));
            }
            if roads {
                for (near, o) in [(k % 3 < 2, t + 1), (k < 6, t + 3)] {
                    if near {
                        l.ways.push(Way { a: t, b: o, km: 4.6, load: 0.5, sea: false });
                    }
                }
            }
        }
        if ship {
            l.ways.push(Way { a: 0, b: 9, km: 60.0, load: 1.0, sea: true });
        }
        l
    }
    // what must hold whatever happens, looked at every hour
    fn play(o: &mut Outbreak, days: i32) {
        for _ in 0..days * DAY / HOUR {
            o.go(HOUR);
            assert_eq!(o.faults(), Vec::<String>::new(), "{}", clock(o.now));
        }
    }
    #[test]
    fn risen_rules() {
        let run = || {
            let mut o = Outbreak::new(land(1, false, false), 5, Rules { meet: 0.0, sweep: 0.0, ..Default::default() });
            let r = o.rules.clone();
            for p in 0..1000 {
                assert!(o.bite(p * 5, NONE) && !o.bite(p * 5, NONE)); // nobody has it twice
                assert!(!o.put_down(p * 5, NONE)); // nor can the living be put down
                assert!(!o.bite(p * 5 + 1, p * 5)); // and who is not up bites nobody
            }
            for at in 1..=3 * DAY {
                o.step();
                let want = if at < r.shows { Stage::Bitten } else if at < r.dies { Stage::Ill } else if at < r.rises { Stage::Dead } else { Stage::Risen };
                (0..1000).for_each(|p| assert_eq!(o.stage(p * 5), if o.stage(p * 5) == Stage::Down && at >= r.rises { Stage::Down } else { want }));
            }
            assert_eq!(o.faults(), Vec::<String>::new());
            // the rest of the land has nothing
            assert!((0..o.land.souls.len() as u32).all(|p| o.stage(p) == Stage::Well || o.bites.iter().any(|b| b.who == p)));
            o
        };
        let (a, b) = (run(), run());
        assert!(a.bites == b.bites && a.sum() == b.sum());
        let quick = a.bites.iter().take(1000).filter(|b| b.quick).count();
        assert!((120..220).contains(&quick), "{quick} of 1000 are fast");
        assert!(a.bites.iter().all(|b| !a.is_quick(b.who))); // and by now they are slow
    }
    // the first day is a day as any other
    #[test]
    fn begins_with_one() {
        for seed in 0..20 {
            let mut o = Outbreak::begin(land(seed, true, true), seed);
            let b = o.bites[0].clone();
            assert!(b.by == NONE && b.at < DAY && b.rises >= DAY - HOUR && o.land.souls[b.who as usize].trade as usize == CARTER);
            for _ in 0..b.rises - 1 {
                o.step();
                assert!(o.bites.len() == 1 && o.count()[3] == 0 && o.towns(State::Fallen) == 0);
                assert!(o.at.iter().all(|a| matches!(a, At::Town(_))));
            }
            assert!(o.towns(State::Struck) == 1);
        }
    }
    #[test]
    fn towns_fall_or_hold() {
        let (mut fell, mut held, mut over, mut ended) = (0, 0, 0, 0);
        for seed in 0..12 {
            let mut o = Outbreak::begin(land(seed, true, true), seed);
            let mut l = String::new();
            for day in [3, 7, 14, 30] {
                let d = day - o.now / DAY;
                play(&mut o, d);
                l += &format!(" | day {day}: {:?} {}/{}/{}/{}", o.count(), o.towns(State::Normal), o.towns(State::Struck), o.towns(State::Held), o.towns(State::Fallen));
            }
            println!("RESULT {seed}{l}");
            fell += o.towns(State::Fallen);
            held += o.towns(State::Held);
            over += (o.towns(State::Fallen) > 0) as u32;
            ended += (o.bites.len() < 10) as u32;
        }
        println!("RESULT {fell} towns fell and {held} held; {over} of 12 outbreaks took a town, {ended} went out at once");
        assert!(fell > 0 && held > 0);
    }
    // why one town falls and another holds: how fast its people understand what goes on
    #[test]
    fn who_knows_holds() {
        let alone = |learn: f32, seed: u32| {
            let mut o = Outbreak::begin(land(seed, false, false), seed);
            o.rules.learn = learn;
            let t = o.home(o.bites[0].who);
            play(&mut o, 40);
            o.state(t)
        };
        let count = |learn: f32, s: State| (0..10).filter(|k| alone(learn, *k) == s).count();
        let (blind, wise) = (count(0.0, State::Fallen), count(4.0, State::Held));
        println!("RESULT of 10 towns that never understand {blind} fall; of 10 that do at once {wise} hold");
        assert!(blind >= 9 && wise >= 9);
        // with the numbers as they are it can go either way
        let usual = Rules::default().learn;
        let (fall, hold) = (count(usual, State::Fallen), count(usual, State::Held));
        println!("RESULT with the usual numbers {fall} fall and {hold} hold");
        assert!(fall > 0 && hold > 0);
    }
    #[test]
    fn same_number_same_outbreak() {
        let run = |seed: u32, by: i32| { let mut o = Outbreak::begin(land(3, true, true), seed); (0..20 * DAY / by).for_each(|_| o.go(by)); (o.sum(), o.bites, o.reached) };
        let a = run(11, 1);
        assert!(a.1.len() > 50);
        // in one go, by the half hour, and on another thread
        assert!(a == run(11, DAY) && a == std::thread::spawn(move || run(11, 4)).join().unwrap());
        assert!(a.0 != run(12, 1).0);
    }
    #[test]
    fn goes_by_road_and_ship() {
        // without roads and ships it stays where it began
        for seed in 0..6 {
            let mut o = Outbreak::begin(land(seed, false, false), seed);
            // (it does not begin where no way leads)
            let who = o.bites[0].who;
            play(&mut o, 15);
            let t = o.home(who);
            assert!(o.reached.len() == 1 && o.bites.iter().all(|b| b.place == Where::Town(t)));
        }
        // the other region is reached by the ship alone
        let (mut road, mut sea) = (0, 0);
        for seed in 0..12 {
            let mut o = Outbreak::begin(land(seed, true, true), seed);
            play(&mut o, 30);
            let first = o.land.towns[o.reached[0].town as usize].region;
            for r in &o.reached[1..] {
                let (a, b) = (&o.land.towns[r.from as usize], &o.land.towns[r.town as usize]);
                assert!(r.sea == (a.region != b.region) && r.stage != Stage::Well);
                assert!(o.reached.iter().any(|q| q.town == r.from && q.at <= r.at), "it came from where it had not been");
                (road, sea) = (road + !r.sea as u32, sea + r.sea as u32);
            }
            let there = o.reached.iter().any(|r| r.sea);
            assert!(there || o.reached.iter().all(|r| o.land.towns[r.town as usize].region == first));
        }
        println!("RESULT {road} towns reached by road, {sea} by ship");
        assert!(road > 0 && sea > 0);
    }
    // somebody who has it walks aboard, and the ship brings it over
    #[test]
    fn a_ship_carries_it() {
        let mut brought = 0;
        for seed in 0..20 {
            let mut o = Outbreak::new(land(seed, false, true), seed, Rules::default());
            o.go(9 * HOUR);
            let p = (0..).find(|p| o.home(*p) == 0 && o.land.souls[*p as usize].age > 20.0).unwrap();
            o.bite(p, NONE);
            let mut d = o.dice(p, For::Trip);
            o.set_out(p, o.land.ways.len() as u32 - 1, 0, &mut d);
            let aboard = o.trips[0].who.len();
            assert!(aboard > 1 && o.here[0].len() + aboard == o.fate[0].first);
            play(&mut o, 4);
            assert!(o.reached.iter().any(|r| r.town == 9 && r.sea && r.from == 0 && r.who == p));
            brought += (o.bites.len() > 1) as u32;
        }
        assert!(brought > 5, "{brought}");
    }
    // WORLD=<folder of a finished world> cargo test --release outbreak_in_a_world -- --ignored --nocapture. It fails without one
    #[test]
    #[ignore = "needs a finished world: WORLD=<folder>"]
    fn outbreak_in_a_world() {
        let dir = std::env::var("WORLD").expect("WORLD=<folder of a finished world>");
        let read = || Land::read(dir.as_ref()).expect("no people.bin there that can be read");
        let mut o = Outbreak::begin(read(), 1);
        println!("RESULT {} people, {} towns, {} roads, {} ships", o.land.souls.len(), o.land.towns.len(), o.land.ways.iter().filter(|w| !w.sea).count(), o.land.ways.iter().filter(|w| w.sea).count());
        for _ in 0..30 {
            o.go(DAY);
            assert_eq!(o.faults(), Vec::<String>::new());
        }
        let mut again = Outbreak::begin(read(), 1);
        again.go(30 * DAY);
        assert!(o.sum() == again.sum() && o.bites == again.bites);
    }
}
