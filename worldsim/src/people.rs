// People: who came to the finished land, the families they had and the places they built, year by year, from 1727 to today. Everybody has a record of
// their own: parents, partner, children, home, what happened to them; nobody is only a number. It works from the files of a finished world alone,
// so worlds of before can get people as well (`worldsim people <folder>`). What it leaves: people.bin (all of them, see `write`), people.html
// (the same to read in a browser) and making_people.bin (pictures for the loading screen).
use crate::beasts::Dice;
use crate::grid::*;
use crate::look::{self, Moment, Tape, Watch};
use crate::names::FOLKS;
use crate::End;
use rayon::prelude::*;
use std::collections::{BinaryHeap, HashSet};
use std::collections::HashMap;
use std::path::Path;

pub mod ahead;
pub mod book;
pub mod jobs;
pub mod fallen;
#[path = "ways/firms.rs"]
pub mod firms;
mod fires;
mod grows;
mod homes;
pub mod ledger;
mod ills;
pub(crate) mod keep;
#[path = "lineage/mod.rs"]
pub mod lineage;
pub mod lives;
pub mod living;
pub mod map;
pub mod roads;
mod settled;
pub mod street;
pub mod town;
pub mod trades;
#[path = "ways/mod.rs"]
pub mod doings;
mod work;
use homes::{Deal, Estate, Got};
use ills::{Case, Strain, Wave, GERMS};
use trades::{over, K, W};
use work::{End as Ended, Firm, Market, Spell, Why};

pub const FIRST: i32 = 1727; // the year in which the first of them came: year 1 of all that is counted here
pub const YEARS: i32 = 299; // until New Year 2026. What changes with the times is given from year 1 to this one, in whatever year a world begins or goes on
pub const TODAY: i32 = 1890; // on the first day of this year a game begins if nobody says another one: this is the number to change
pub const SOONEST: i32 = FIRST + 8; // (by then there is a village)
const AHEAD: i32 = 2; // so many years more are worked out while a world is made, to keep land free for what will be built in them
const STAY: i32 = 6 * YEAR; // who has moved stays for a while
const YEAR: i32 = 365; // days; day 0 is the first of year 1
pub const NONE: u32 = u32::MAX;
const ALIVE: i32 = i32::MAX;
const N: usize = 512; // cells of 512 m
const R: usize = 1024; // the grid of the paths, cells of 256 m
const REACH: f32 = 9_600.0; // how far from the city the villages lie at most: behind them is wilderness
const APART: f32 = 4_900.0; // and how much room the city has for itself

// ---- The land, as far as it matters to people
pub struct Land {
    high: Field,      // 4096: metres above the sea
    wet: Field,       // 4096: 0 dry, 1 sea or lake; between them a river, by its width in metres / 200
    crop: Field,      // 512: the share of the cell that can be a field
    site: Field,      // 512: how good a place is to live in
    coast: Vec<bool>, // 512: the sea is next door
    river: Vec<bool>, // 512: a river to drink from
    warm: Field,      // 512: at the height of the sea
    rain: Field,
    tint: Vec<[f32; 4]>, // 512: the colour of the woods and how dense they are
    way: Field,       // 1024: how hard it is to walk there
    steep: Field,     // 512
    dug: Vec<u8>,     // 512: what is in the rock: 1 coal, 2 salt, 4 and 8 ores
    pub seed: u32,
    levels: Vec<[u16; 2]>, // 4096: as they are in the files, for the exact shape of the ground (ground.rs)
    nodes: Vec<u32>,
}
fn wrap(d: f32) -> f32 {
    (d + LONG * 0.5).rem_euclid(LONG) - LONG * 0.5
}
fn far(a: (f32, f32), b: (f32, f32)) -> f32 {
    wrap(a.0 - b.0).hypot(wrap(a.1 - b.1))
}
fn cell(p: (f32, f32), n: usize) -> usize {
    let c = |v: f32| (v.rem_euclid(LONG) / LONG * n as f32) as usize % n;
    c(p.1) * n + c(p.0)
}
fn middle(i: usize, n: usize) -> (f32, f32) {
    let m = |k: usize| wrap((k as f32 + 0.5) * LONG / n as f32);
    (m(i % n), m(i / n))
}
impl Land {
    pub fn read(dir: &Path, library: &Path) -> Result<Land, End> {
        let get = |f: &str| std::fs::read(dir.join(f)).map_err(|e| End::Broke(format!("{f}: {e}")));
        let j: serde_json::Value = serde_json::from_slice(&get("world.part").or_else(|_| get("world.json"))?).map_err(|e| End::Broke(e.to_string()))?;
        let num = |k: &str| j[k].as_f64().unwrap_or(0.0) as f32;
        let (n, low, span) = (num("n") as usize, num("low"), num("span"));
        let (h, r, c, t, rock) = (get("height.bin")?, get("river.bin")?, get("climate.bin")?, get("trees.bin")?, get("rock.bin")?);
        if n != 4096 || h.len() != n * n * 4 || r.len() != n * n * 4 || c.len() != N * N * 4 || rock.len() != N * N * 4 || t.len() != N * N * 16 {
            return Err(End::Broke("the world's files do not have the size they should have".into()));
        }
        let two = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
        let high = Field { n, v: h.par_chunks_exact(4).map(|b| two(b) as f32 / 65535.0 * span + low).collect() };
        let wet = Field { n, v: h.par_chunks_exact(4).zip(r.par_chunks_exact(4)).zip(&high.v).map(|((h, r), z)| {
            let r = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
            if *z <= 0.0 || two(&h[2..]) > 0 { 1.0 } else if r >> 12 & 15 != 0 { (1.2 * ((r >> 16 & 255) as f32 / 255.0 * 150f32.ln()).exp() / 200.0).min(0.95) } else { 0.0 }
        }).collect() };
        let k = n / N;
        let part = |k: usize, m: usize, g: &(dyn Fn(usize) -> f32 + Sync)| Field::make(m, |x, y| { let mut s = 0.0; for j in 0..k { for i in 0..k { s += g((y * k + j) * n + x * k + i); } } s / (k * k) as f32 });
        let slope = Field::make(n, |x, y| { let (a, b) = high.slope(x as i32, y as i32); a.hypot(b) });
        let warm = Field { n: N, v: c.chunks(4).map(|c| c[0] as f32 / 255.0 * 80.0 - 40.0).collect() };
        let rain = Field { n: N, v: c.chunks(4).map(|c| (c[2] as f32 / 255.0).powi(2) * 5000.0).collect() };
        let flat = part(k, N, &|i| (high.v[i] > 1.5 && wet.v[i] < 1.0) as u32 as f32 * (1.0 - step(0.08, 0.16, slope.v[i])));
        let mean = part(k, N, &|i| high.v[i].max(0.0));
        let most = |g: &(dyn Fn(usize) -> f32 + Sync)| Field::make(N, |x, y| { let mut s = 0.0f32; for j in 0..k { for i in 0..k { s = s.max(g((y * k + j) * n + x * k + i)); } } s });
        let sea = most(&|i| (high.v[i] <= 0.0) as u32 as f32);
        let brook = most(&|i| if wet.v[i] < 1.0 { wet.v[i] } else { 0.0 });
        let crop = Field::make(N, |x, y| {
            let i = y * N + x;
            let t = warm.v[i] - 0.0065 * mean.v[i];
            let soil = rock[i * 4 + 1] as f32 / 255.0 * 2.5;
            flat.v[i] * step(1.0, 8.0, t) * (1.0 - 0.8 * step(24.0, 29.0, t)) * step(200.0, 600.0, rain.v[i]) * step(0.2, 1.1, soil)
        });
        let near = |f: &Field, x: usize, y: usize| (-1..2).any(|j| (-1..2).any(|i| f.at(x as i32 + i, y as i32 + j) > 0.5));
        let coast: Vec<bool> = (0..N * N).map(|i| flat.v[i] > 0.2 && near(&sea, i % N, i / N)).collect();
        let river: Vec<bool> = brook.v.iter().map(|b| *b > 0.012).collect();
        let food = crop.blur(3.0);
        let site = Field::make(N, |x, y| {
            let i = y * N + x;
            if crop.v[i] < 0.22 { 0.0 } else { food.v[i] * 2.0 + crop.v[i] * 0.3 + river[i] as u32 as f32 * 0.5 + coast[i] as u32 as f32 * 0.35 }
        });
        let names: Vec<String> = j["trees"].as_array().map(|a| a.iter().map(|s| s.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
        let kinds = crate::life::kinds(&library.join("trees"), "species.json");
        let col: Vec<look::Rgb> = names.iter().map(|s| kinds.iter().find(|k| k.name == *s).map_or([0.05, 0.10, 0.03], |k| k.col)).collect();
        let tint = t.chunks(16).map(|b| {
            let mut o = [0.0f32; 4];
            for (s, c) in col.iter().enumerate().take(32) {
                let v = (b[s / 2] >> (s % 2 * 4) & 15) as f32 / 15.0;
                (0..3).for_each(|k| o[k] += c[k] * v);
                o[3] += v;
            }
            let all = o[3].max(1e-4);
            [o[0] / all, o[1] / all, o[2] / all, (all * 1.15).min(1.0)]
        }).collect();
        let steep = part(k, N, &|i| slope.v[i]);
        let dug = rock.chunks(4).map(|r| r[3]).collect();
        let way = part(4, R, &|i| 1.0 + slope.v[i] * 14.0 + if wet.v[i] >= 1.0 { 60.0 } else { wet.v[i] * 40.0 });
        Ok(Land { high, wet, crop, site, coast, river, warm, rain, tint, way, steep, dug, seed: num("seed") as u32, levels: h.par_chunks_exact(4).map(|b| [two(b), two(&b[2..])]).collect(), nodes: r.par_chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect() })
    }
    // the driest, flattest spot of a cell of 512 m, near its water
    fn spot(&self, i: usize) -> (f32, f32) {
        let (x, y) = ((i % N * 8) as i32, (i / N * 8) as i32);
        let mut best = (f32::MIN, middle(i, N));
        for b in 0..8 {
            for a in 0..8 {
                let (p, q) = (x + a, y + b);
                let (u, v) = self.high.slope(p, q);
                let damp = (-2..3).any(|d| self.wet.at(p + d, q) > 0.01 || self.wet.at(p, q + d) > 0.01);
                let s = -u.hypot(v) * 10.0 + damp as u32 as f32 * 0.6 - (self.wet.at(p, q) > 0.0) as u32 as f32 * 5.0 - (self.high.at(p, q) < 3.0) as u32 as f32;
                if s > best.0 {
                    best = (s, (wrap((p as f32 + 0.5) * 64.0), wrap((q as f32 + 0.5) * 64.0)));
                }
            }
        }
        best.1
    }
}

// ---- Who they are
#[derive(Clone)]
pub struct Person {
    key: u32, // whose luck it is: it stays the same, whatever comes to others. The number does not: one birth more, and all after it have another
    name: u16,
    family: u16,
    folk: u8,
    woman: bool,
    same: bool, // loves their own sex
    traits: [u8; 5], // bold, warm, hard-working, curious, hot-tempered: 0..31
    born: i32,
    died: i32,
    cause: Cause,
    mother: u32,
    father: u32,
    partner: u32,
    kids: Vec<u32>,
    home: u32,
    from: u32, // where born; NONE: over the sea
    busy: i32, // the day of the last thing that happened to them: the next one comes after it
    free: i32, // since when without a partner
    birth: i32, // the day of the last child
    moved: i32, // since when in this place
    last: u32,  // the partner they had, when one of them has died
    job: u32,   // the business they work at
    spell: u32, // since when: the entry in `spells`
    trade: u8,  // what kind of work they know; 255: none yet
    purse: f32, // what they have put aside, in what one earns in a year
    ill: i32,   // until when
    had: Vec<(u8, u16, i32)>, // what they are safe from, and until when
    owns: Vec<u32>, // houses
}
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum Cause { None, Infancy, Fever, Accident, Childbirth, Drowned, Heart, Age, Plague, Hunger, Fire, Flood, Killed }
#[derive(Clone)]
struct Home {
    key: u32, // as with people
    place: u32,
    from: i32,
    to: i32,
    who: Vec<u32>, // the first one speaks for it
    plot: u32,   // which one of its place; in the city: which of the rooms there (city/)
    space: f32,  // square metres, in the city
    owner: u32,  // NONE: the parish
    since: i32,  // since when it is theirs
    free: i32,   // the day the last one left
    rent: f32,   // a year, in a year's pay; 0: none
    owed: f32,   // rent that was not paid
    leased: i32, // since when the tenants pay
    worth: f32,  // at the end of last year
    built: bool, // by a building firm, for money
    notice: i32, // the day the tenants were told to go; 0: they were not
}
impl Home {
    fn new(day: i32) -> Home {
        Home { key: 0, place: 0, from: day, to: ALIVE, who: vec![], plot: NONE, space: 0.0, owner: NONE, since: day, free: day, rent: 0.0, owed: 0.0, leased: day, worth: 0.0, built: false, notice: 0 }
    }
}
#[derive(Clone)]
pub struct Place {
    name: String,
    at: (f32, f32),
    region: usize,
    from: i32,
    to: i32,
    mother: u32,
    founder: u32,
    pop: usize,
    peak: usize,
    food: f32, // square kilometres of fields around it
    room: f32,
    suits: [f32; K], // for each kind of business
    market: Market,
    sick: u32,  // ill at the moment
    hit: u32,   // fell ill this year
    fever: f32, // for the picture: how badly it was hit lately, 0..1
    empty: BinaryHeap<std::cmp::Reverse<u32>>, // plots that are free again
    plots: u32,
    dear: f32,  // what houses cost here: 1 as usual
    chest: f32, // what the parish has got for houses nobody was left
}
#[derive(Clone)]
struct Region {
    at: (f32, f32),
    folk: usize,
    first: u32,
    pop: usize,
    wealth: f32,  // how much more than the least people want
    harvest: f32, // of this year, 1 is a usual one
}
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
enum Kind { Wed, Move, Found, Taken, Came, End }
#[derive(Clone)]
struct Event {
    day: i32,
    kind: Kind,
    place: u32,
    a: u32,
    b: u32,
}
#[derive(Clone)]
struct Link {
    a: u32,
    b: u32,
    from: i32,
    cells: Vec<u32>,
    load: f32, // what was carried on it this year
}
#[derive(Clone)]
struct News {
    year: i32,
    day: i32,
    weight: f32,
    place: u32,
    who: u32,
    text: String,
}
#[derive(Clone)]
struct Lists {
    women: Vec<&'static str>,
    men: Vec<&'static str>,
    families: Vec<&'static str>,
}
#[derive(Clone)]
struct Sim<'a> {
    land: &'a Land,
    lists: Vec<Lists>,
    all: Vec<Person>,
    living: Vec<u32>,
    homes: Vec<Home>,
    places: Vec<Place>,
    regions: Vec<Region>,
    events: Vec<Event>,
    links: Vec<Link>,
    trod: Vec<bool>,
    news: Vec<News>,
    used: HashSet<String>,
    year: i32,
    counts: Vec<[u32; 4]>, // of every year: people, places, born, died
    firms: Vec<Firm>,
    spells: Vec<Spell>,
    left: Vec<(u32, u32, i32)>, // businesses nobody leads any more, who did, since when
    firsts: HashSet<u32>,       // what there has been once
    strains: Vec<Strain>,
    cases: Vec<Case>,
    active: Vec<u32>, // the cases that are not over
    waves: Vec<Wave>, // of this year
    pops: Vec<Vec<u16>>, // of every year: people in each place
    freed: Vec<(u32, u32)>, // places and plots that somebody left this year: nothing new stands there before the next, while the game is played
    went: Vec<(i32, u32, u32)>, // of this year: on which day who came to live in which home
    there: usize, // how many people there had been until then
    hits: Vec<Vec<u16>>, // and how many fell ill there
    lives: lives::Lives,
    deals: Vec<Deal>, // all that ever happened to houses
    estate: Estate,
    ledger: ledger::Ledger, // where the money is
    trade: firms::Firms,    // who owes whom, and who owns a part of what
    doings: doings::Doings, // who lives from something that is no job, what was done to whom, and what the law made of it
    ways: grows::Ways,
    town: crate::city::grown::Town, // the plan of the city: every house and every room of it
    line: lineage::Books, // who is played, and what is written down about them
}
impl Sim<'_> {
    // Chance comes from what it is about, whom, and when. There is no row of numbers everybody shares: what comes to one changes nothing for
    // strangers. `what` is another number wherever it is asked for
    fn dice(&self, what: u64, who: u32, when: i32) -> Dice {
        Dice::new(self.land.seed as u64 ^ what, (who as u64) << 32 | when as u32 as u64)
    }
    fn key(&self, p: u32) -> u32 {
        if p == NONE { NONE } else { self.all[p as usize].key }
    }
    fn now(&self) -> i32 {
        (self.year - 1) * YEAR
    }
    fn age(&self, p: u32, day: i32) -> f32 {
        (day - self.all[p as usize].born) as f32 / YEAR as f32
    }
    // the day on which somebody from elsewhere came
    fn since(&self, p: u32) -> i32 {
        if (p as usize) < self.there || self.all[p as usize].from != NONE {
            return i32::MIN;
        }
        self.went.iter().find(|w| w.1 == p).map_or(i32::MIN, |w| w.0)
    }
    fn place(&self, p: u32) -> u32 {
        self.homes[self.all[p as usize].home as usize].place
    }
    fn called(&self, p: u32) -> String {
        let p = &self.all[p as usize];
        let l = &self.lists[p.folk as usize];
        format!("{} {}", if p.woman { l.women[p.name as usize] } else { l.men[p.name as usize] }, self.family(p.family))
    }
    fn family(&self, f: u16) -> &'static str {
        self.lists[f as usize >> 8].families[f as usize & 255]
    }
    // a day of this year on which all of them have time
    fn day(&self, who: &[u32], d: &mut Dice) -> Option<i32> {
        let from = who.iter().map(|p| self.all[*p as usize].busy + 1).fold(self.now(), i32::max);
        let left = self.now() + YEAR - from;
        (left > 0).then(|| from + d.below(left as usize) as i32)
    }
    fn tell(&mut self, day: i32, kind: Kind, a: u32, b: u32, place: u32) {
        self.all[a as usize].busy = self.all[a as usize].busy.max(day);
        self.events.push(Event { day, kind, place, a, b });
    }
    fn say(&mut self, day: i32, weight: f32, place: u32, who: u32, text: String) {
        self.news.push(News { year: self.year, day, weight, place, who, text });
    }
    // somewhere on the ground, from the middle of its place, in quarters of a metre
    fn packed(&self, place: u32, p: (f32, f32)) -> u32 {
        let d = self.places.get(place as usize).map_or((0.0, 0.0), |q| roads::to(q.at, p));
        let q = |v: f32| (v * 4.0).round().clamp(-32000.0, 32000.0) as i16 as u16 as u32;
        q(d.0) | q(d.1) << 16
    }
    // how far along the years are, 0..1, between two of them
    fn era(&self, a: i32, b: i32) -> f32 {
        step(a as f32, b as f32, self.year as f32)
    }

    // ---- Homes
    fn open(&mut self, place: u32, day: i32, by: u32) -> u32 {
        let plot = self.plot(place);
        self.homes.push(Home { key: hash2(by as i32, day, 0x40e), place, plot, ..Home::new(day) });
        self.homes.len() as u32 - 1
    }
    // a piece of land to build on, the nearest to the middle that is free
    fn plot(&mut self, place: u32) -> u32 {
        let p = &mut self.places[place as usize];
        p.empty.pop().map_or_else(|| { p.plots += 1; p.plots - 1 }, |r| r.0)
    }
    fn free(&mut self, place: u32, plot: u32) {
        // (until New Year it is still theirs: a morning of this year has to find them there)
        if plot != NONE {
            self.freed.push((place, plot));
        }
    }
    fn leave(&mut self, p: u32, day: i32) {
        let home = self.all[p as usize].home;
        let h = &mut self.homes[home as usize];
        let there = h.who.len();
        h.who.retain(|q| *q != p);
        if h.who.is_empty() && there > 0 && h.to == ALIVE {
            // it stands empty until somebody buys or rents it, or it falls down (homes.rs)
            (h.free, h.rent, h.owed) = (h.free.max(day), 0.0, 0.0);
            self.estate.vacant[h.place as usize].push(home);
        }
    }
    fn enter(&mut self, p: u32, home: u32, day: i32) {
        let home = self.stands_again(home, day);
        self.leave(p, day);
        self.all[p as usize].home = home;
        self.went.push((day, p, home));
        if self.homes[home as usize].who.is_empty() {
            let place = self.homes[home as usize].place as usize;
            self.estate.vacant[place].retain(|h| *h != home);
        }
        self.homes[home as usize].who.push(p);
        if self.homes[home as usize].owner == p {
            (self.homes[home as usize].rent, self.homes[home as usize].owed) = (0.0, 0.0);
        }
        if self.homes[home as usize].to != ALIVE && self.in_town(self.homes[home as usize].place) {
            self.homes[home as usize].to = ALIVE;
        } else if self.homes[home as usize].to != ALIVE {
            // on the same ground as before, if nothing else has been built there
            let (place, old) = (self.homes[home as usize].place, self.homes[home as usize].plot);
            let (empty, freed) = (&mut self.places[place as usize].empty, &mut self.freed);
            let there = empty.len() + freed.len();
            empty.retain(|r| r.0 != old);
            freed.retain(|r| *r != (place, old));
            let plot = if empty.len() + freed.len() < there { old } else { self.plot(place) };
            (self.homes[home as usize].to, self.homes[home as usize].plot) = (ALIVE, plot);
        }
    }
    // with a parent under the same roof
    fn at_parents(&self, p: u32) -> bool {
        let q = &self.all[p as usize];
        [q.mother, q.father].iter().any(|m| *m != NONE && self.all[*m as usize].died == ALIVE && self.all[*m as usize].home == q.home)
    }
    // somebody and the children that belong to them
    fn with_kids(&self, p: u32) -> Vec<u32> {
        let home = self.all[p as usize].home;
        let mut o = vec![p];
        o.extend(self.all[p as usize].kids.iter().filter(|k| { let k = &self.all[**k as usize]; k.died == ALIVE && k.home == home && k.partner == NONE }).filter(|k| !self.holds(**k)));
        o
    }
    fn shift(&mut self, who: &[u32], home: u32, day: i32) {
        let place = self.homes[home as usize].place;
        for p in who {
            let other = self.place(*p) != place;
            self.enter(*p, home, day);
            if other {
                self.all[*p as usize].moved = day;
                self.tell(day, Kind::Move, *p, NONE, place);
                let job = self.all[*p as usize].job;
                if job != NONE && far(self.places[self.firms[job as usize].place as usize].at, self.places[place as usize].at) > self.reach() {
                    self.stop(*p, day, Why::Moved);
                }
            } else {
                self.all[*p as usize].busy = self.all[*p as usize].busy.max(day);
            }
        }
    }

    // ---- Living and dying
    fn die(&mut self, p: u32, day: i32, cause: Cause) {
        if self.looms(p, day, cause, None) {
            return; // (whoever is played is warned first: lineage/)
        }
        let home = self.all[p as usize].home;
        // whoever comes from elsewhere this year is there from that day on
        let day = day.max(self.homes[home as usize].from).max(self.since(p));
        self.stop(p, day, Why::Died);
        self.leave(p, day);
        let q = &mut self.all[p as usize];
        (q.died, q.cause, q.busy) = (day, cause, day);
        self.lives.dies(p, day);
        let q = &mut self.all[p as usize];
        let with = std::mem::replace(&mut q.partner, NONE);
        let ours = self.ours(p);
        let q = &mut self.all[p as usize];
        let purse = if ours { 0.0 } else { q.purse };
        if with != NONE {
            q.last = with;
            let w = &mut self.all[with as usize];
            (w.partner, w.last, w.free, w.busy) = (NONE, p, day, w.busy.max(day));
        }
        if ours { self.bequeaths(p, with, day) } else {
            self.hands_down(p);
            self.leaves_money(p, with, purse, day);
            self.leaves(p, with, day);
        }
        // children who are left alone go to their kin, else to neighbours
        let left = self.homes[home as usize].who.clone();
        if left.is_empty() || left.iter().any(|k| self.age(*k, day) >= 18.0) {
            return;
        }
        for k in left {
            // (who only comes to live here later on goes elsewhere on that day)
            let day = self.went.iter().rev().find(|w| w.1 == k).filter(|w| w.2 == home).map_or(day, |w| day.max(w.0));
            if self.dies_before(k, day) || self.lives.falling.contains(&k) {
                continue; // taken ill, and gone before that
            }
            let by = self.guardian(k, day);
            if let Some(by) = by {
                let to = self.all[by as usize].home;
                self.enter(k, to, day);
                let at = self.homes[to as usize].place;
                self.tell(day, Kind::Taken, k, by, at);
            }
        }
    }
    // whoever took a child in can marry and move out: then others do
    fn alone(&mut self) {
        let day = self.now() + YEAR - 1;
        for i in 0..self.living.len() {
            let k = self.living[i];
            let home = self.all[k as usize].home as usize;
            if self.age(k, day) >= 17.0 || self.homes[home].who.iter().any(|p| self.age(*p, day) >= 18.0) {
                continue;
            }
            if let Some(by) = self.guardian(k, day) {
                let to = self.all[by as usize].home;
                self.enter(k, to, day);
                let at = self.homes[to as usize].place;
                self.tell(day, Kind::Taken, k, by, at);
            }
        }
    }
    fn guardian(&self, child: u32, day: i32) -> Option<u32> {
        let c = &self.all[child as usize];
        let mut kin = vec![];
        let parents = [c.mother, c.father];
        for m in parents.iter().filter(|m| **m != NONE) {
            kin.extend(self.all[*m as usize].kids.iter().copied());
        }
        for m in parents.iter().filter(|m| **m != NONE) {
            let m = &self.all[*m as usize];
            for g in [m.mother, m.father].iter().filter(|g| **g != NONE) {
                kin.push(*g);
                kin.extend(self.all[*g as usize].kids.iter().copied());
            }
        }
        let fit = |p: u32| self.all[p as usize].died == ALIVE && self.age(p, day) >= 18.0 && !self.lives.falling.contains(&p) && !self.holds(p);
        if let Some(k) = kin.iter().copied().find(|k| fit(*k)) {
            return Some(k);
        }
        // somebody of the same place, else of the nearest
        let here = self.homes[c.home as usize].place;
        let at = self.places[here as usize].at;
        let start = ((unit(hash(c.key ^ day as u32)) * self.living.len() as f32) as usize).min(self.living.len() - 1);
        let mut best = (f32::MAX, None);
        for i in 0..self.living.len() {
            let p = self.living[(start + i) % self.living.len()];
            if fit(p) && self.age(p, day) < 65.0 {
                let d = far(self.places[self.place(p) as usize].at, at);
                if d < best.0 {
                    best = (d, Some(p));
                }
                if d == 0.0 {
                    break;
                }
            }
        }
        best.1
    }
    fn child(&mut self, mother: u32, father: u32, day: i32) -> u32 {
        let (m, f) = (mother as usize, father as usize);
        let key = hash2(self.all[m].key as i32, self.all[m].kids.len() as i32, 0xc41d);
        let mut d = self.dice(0xc41d, key, 0);
        let like = if d.luck(0.5) { m } else { f };
        let folk = self.all[like].folk;
        let woman = d.luck(0.488);
        let many = { let l = &self.lists[folk as usize]; if woman { l.women.len() } else { l.men.len() } };
        // often after a grandparent, never like a living brother or sister
        let taken: Vec<u16> = self.all[m].kids.iter().map(|k| &self.all[*k as usize]).filter(|k| k.woman == woman && k.folk == folk && k.died == ALIVE).map(|k| k.name).collect();
        let old: Vec<u16> = [m, f].iter().flat_map(|p| [self.all[*p].mother, self.all[*p].father]).filter(|g| *g != NONE).map(|g| &self.all[g as usize]).filter(|g| g.woman == woman && g.folk == folk && !taken.contains(&g.name)).map(|g| g.name).collect();
        let mut name = d.below(many) as u16;
        if !old.is_empty() && d.luck(0.3) {
            name = old[d.below(old.len())];
        }
        for _ in 0..8 {
            if taken.contains(&name) {
                name = d.below(many) as u16;
            }
        }
        let line = if d.luck(0.45 * self.era(200, 290)) { m } else { f };
        let family = self.all[line].family;
        let traits = std::array::from_fn(|i| { let a = (self.all[m].traits[i] + self.all[f].traits[i]) as f32 * 0.5; (lerp(a, 15.5, 0.25) + (d.f() + d.f() - 1.0) * 15.0).clamp(0.0, 31.0) as u8 });
        let same = d.luck(0.04);
        let home = self.all[m].home;
        let id = self.all.len() as u32;
        self.all.push(Person { key, name, family, folk, woman, same, traits, born: day, died: ALIVE, cause: Cause::None, mother, father, partner: NONE, kids: vec![], home, from: self.homes[home as usize].place, busy: day, free: i32::MIN, birth: i32::MIN, moved: i32::MIN, last: NONE, job: NONE, spell: 0, trade: 255, purse: 0.0, ill: i32::MIN, had: vec![], owns: vec![] });
        self.went.push((day, id, home));
        self.homes[home as usize].who.push(id);
        self.all[m].kids.push(id);
        self.all[f].kids.push(id);
        self.all[m].birth = day;
        self.living.push(id);
        id
    }
    // somebody who comes over the sea
    fn stranger(&mut self, folk: usize, family: u16, woman: bool, years: f32, home: u32, day: i32, d: &mut Dice) -> u32 {
        let key = d.next() as u32;
        let many = if woman { self.lists[folk].women.len() } else { self.lists[folk].men.len() };
        let name = d.below(many) as u16;
        let traits = std::array::from_fn(|i| ((d.f() + d.f()) * 15.5 + if i == 0 { 4.0 } else { 0.0 }).min(31.0) as u8);
        let born = day - (years * YEAR as f32) as i32 - d.below(300) as i32;
        let same = d.luck(0.04);
        let id = self.all.len() as u32;
        self.all.push(Person { key, name, family, folk: folk as u8, woman, same, traits, born, died: ALIVE, cause: Cause::None, mother: NONE, father: NONE, partner: NONE, kids: vec![], home, from: NONE, busy: day, free: i32::MIN, birth: i32::MIN, moved: day, last: NONE, job: NONE, spell: 0, trade: 255, purse: 0.0, ill: i32::MIN, had: vec![], owns: vec![] });
        self.went.push((day, id, home));
        self.homes[home as usize].who.push(id);
        self.living.push(id);
        id
    }
    // a ship full of families and a few who come alone; how many came
    fn ship(&mut self, place: u32, folk: usize, about: usize, day: i32, d: &mut Dice) -> usize {
        let start = self.all.len();
        while self.all.len() - start < about {
            let (by, alone) = (d.next() as u32, d.luck(0.25));
            let home = self.new_home(place, day, by, if alone { 1 } else { 4 }, 0.0);
            let head = self.household(folk, home, day, alone, d);
            self.first_in(home, head, day);
        }
        for p in start..self.all.len() {
            self.tell(day, Kind::Came, p as u32, NONE, place);
        }
        self.all.len() - start
    }
    // one household from elsewhere moves into this home; who speaks for it
    fn household(&mut self, folk: usize, home: u32, day: i32, alone: bool, d: &mut Dice) -> u32 {
        let families = self.lists[folk].families.len();
        let family = (folk << 8 | d.below(families)) as u16;
        if alone {
            let (w, y) = (d.luck(0.45), d.range(19.0, 34.0));
            return self.stranger(folk, family, w, y, home, day, d);
        }
        let hers = d.range(20.0, 38.0);
        let his = (hers + d.range(-2.0, 7.0)).max(19.5);
        let of = (folk << 8 | d.below(families)) as u16;
        let w = self.stranger(folk, of, true, hers, home, day, d);
        let m = self.stranger(folk, family, false, his, home, day, d);
        (self.all[w as usize].same, self.all[m as usize].same) = (false, false);
        (self.all[w as usize].partner, self.all[m as usize].partner) = (m, w);
        let wed = (d.range(18.0, hers.min(26.0)).max(18.0)).min(hers - 0.5);
        let on = (self.all[w as usize].born + (wed * YEAR as f32) as i32 + 1).max(self.all[m as usize].born + 18 * YEAR + 1).min(day - 60);
        self.events.push(Event { day: on, kind: Kind::Wed, place: NONE, a: w, b: m });
        let mut next = on + 300 + d.below(500) as i32;
        while next < day - 30 && d.luck(lerp(0.72, 0.5, self.era(150, 260))) {
            let k = self.child(w, m, next);
            let q = &mut self.all[k as usize];
            (q.from, q.busy, q.moved) = (NONE, day, day);
            // (born elsewhere: they come along on that day)
            self.went.last_mut().unwrap().0 = day;
            next += 560 + d.below(900) as i32;
        }
        m
    }

    // ---- Places
    fn name_place(&mut self, at: (f32, f32), folk: usize) -> String {
        let i = cell(at, N);
        let (a, b) = self.land.high.slope((at.0 / 64.0).floor() as i32, (at.1 / 64.0).floor() as i32);
        let f = &FOLKS[folk];
        let ends = if self.land.coast[i] { f.coast } else if self.land.river[i] { f.river } else if a.hypot(b) > 0.05 || self.land.high.v[cell(at, 4096)] > 260.0 { f.hill } else { f.flat };
        let (begin, ends): (Vec<&str>, Vec<&str>) = (f.begin.split(' ').collect(), ends.split(' ').chain(f.flat.split(' ').take(3)).collect());
        let mut d = self.dice(0x4a3e, i as u32, 0);
        for k in 0..400 {
            let (a, b) = (begin[d.below(begin.len())], ends[d.below(ends.len())]);
            if a.to_lowercase().ends_with(&b[..1]) && k < 60 || a.to_lowercase() == b {
                continue;
            }
            let s = match k { 0..=199 => format!("{a}{b}"), 200..=299 => format!("New {a}{b}"), _ => format!("Little {a}{b}") };
            if self.used.insert(s.clone()) {
                return s;
            }
        }
        format!("Place {}", self.places.len() + 1)
    }
    fn found(&mut self, at: (f32, f32), region: usize, mother: u32, folk: usize, day: i32) -> u32 {
        // the city stands on dry ground, to the metre: its plan is drawn from there
        let city = self.places.is_empty();
        let at = if city { self.land.dry_near(at, 14.0, 215.0).map_or(at, |q| (q.0.round(), q.1.round())) } else { at };
        let name = self.name_place(at, folk);
        if city {
            self.town = crate::city::grown::Town::found(self.land, at, self.land.seed, &name);
        }
        self.places.push(Place { name, at, region, from: day, to: ALIVE, mother, founder: NONE, pop: 0, peak: 0, food: 0.0, room: 60.0, suits: [1.0; K], market: Market::new(), sick: 0, hit: 0, fever: 0.0, empty: BinaryHeap::new(), plots: 0, dear: 0.8, chest: 0.0 });
        self.estate.vacant.push(vec![]);
        self.estate.rich.push(vec![]);
        self.estate.builders.push(vec![]);
        let id = self.places.len() as u32 - 1;
        self.places[id as usize].suits = self.suits(at);
        if mother != NONE {
            self.link(id, mother, day);
            let near = (0..id).filter(|p| *p != mother && self.places[*p as usize].to == ALIVE).min_by(|a, b| far(self.places[*a as usize].at, at).total_cmp(&far(self.places[*b as usize].at, at)));
            if let Some(n) = near.filter(|n| far(self.places[*n as usize].at, at) < 7500.0) {
                self.link(id, n, day);
            }
        }
        self.share_land();
        id
    }
    // fields belong to the nearest place, within half an hour's walk
    fn share_land(&mut self) {
        let mut best = vec![(f32::MAX, NONE); N * N];
        for (k, p) in self.places.iter().enumerate().filter(|p| p.1.to == ALIVE) {
            for j in -7..=7 {
                for i in -7..=7 {
                    let c = cell((p.at.0 + i as f32 * 512.0, p.at.1 + j as f32 * 512.0), N);
                    let d = far(middle(c, N), p.at);
                    if d < 3200.0 && d < best[c].0 {
                        best[c] = (d, k as u32);
                    }
                }
            }
        }
        self.places.iter_mut().for_each(|p| p.food = 0.0);
        for (c, (_, p)) in best.iter().enumerate().filter(|b| b.1.1 != NONE) {
            self.places[*p as usize].food += self.land.crop.v[c] * 0.262;
        }
    }
    // the easiest way on foot from one place to another, rather where somebody has walked before
    fn link(&mut self, a: u32, b: u32, day: i32) -> bool {
        let (p, q) = (self.door(a, self.places[b as usize].at), self.door(b, self.places[a as usize].at));
        let to = |v: f32| (v / LONG * R as f32).floor() as i32;
        let (ax, ay) = (to(p.0), to(p.1));
        let (bx, by) = (to(p.0 + wrap(q.0 - p.0)), to(p.1 + wrap(q.1 - p.1)));
        let m = 10 + ((bx - ax).abs().max((by - ay).abs())) / 4;
        let (x0, y0) = (ax.min(bx) - m, ay.min(by) - m);
        let (w, h) = ((ax.max(bx) + m - x0 + 1) as usize, (ay.max(by) + m - y0 + 1) as usize);
        let id = |x: i32, y: i32| ((y & 1023) * 1024 + (x & 1023)) as usize;
        let mut cost = vec![u32::MAX; w * h];
        let mut from = vec![u32::MAX; w * h];
        let mut heap = BinaryHeap::new();
        let s = (ay - y0) as usize * w + (ax - x0) as usize;
        let e = (by - y0) as usize * w + (bx - x0) as usize;
        cost[s] = 0;
        heap.push((std::cmp::Reverse(0u32), s));
        while let Some((std::cmp::Reverse(c), i)) = heap.pop() {
            if i == e {
                break;
            }
            if c > cost[i] {
                continue;
            }
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (u, v) = (x + dx, y + dy);
                if u < 0 || v < 0 || u >= w as i32 || v >= h as i32 {
                    continue;
                }
                let g = id(u + x0, v + y0);
                let long = if dx != 0 && dy != 0 { 141.0 } else { 100.0 };
                // (not across the land the city grows on)
                let n = c + (long * self.land.way.v[g] * if self.trod[g] { 0.45 } else { 1.0 } * if self.keeps_off(middle(g, R)) { 30.0 } else { 1.0 }) as u32;
                let j = v as usize * w + u as usize;
                if n < cost[j] {
                    (cost[j], from[j]) = (n, i as u32);
                    heap.push((std::cmp::Reverse(n), j));
                }
            }
        }
        let mut cells = vec![];
        let mut i = e;
        while i != s && from[i] != u32::MAX {
            cells.push(id((i % w) as i32 + x0, (i / w) as i32 + y0) as u32);
            i = from[i] as usize;
        }
        cells.push(id(ax, ay) as u32);
        // nobody walks over a lake
        if i != s || cells.iter().filter(|c| self.land.way.v[**c as usize] > 30.0).count() > 4 {
            return false;
        }
        cells.iter().for_each(|c| self.trod[*c as usize] = true);
        self.links.push(Link { a, b, from: day, cells, load: 0.0 });
        true
    }
    fn count(&mut self) {
        self.places.iter_mut().for_each(|p| p.pop = 0);
        self.regions.iter_mut().for_each(|r| r.pop = 0);
        for p in &self.living {
            let k = self.homes[self.all[*p as usize].home as usize].place as usize;
            self.places[k].pop += 1;
            self.regions[self.places[k].region].pop += 1;
        }
        // how many each can feed: fields, fish, and what the towns earn
        let yields = lerp(20.0, 62.0, self.era(60, 290));
        for p in self.places.iter_mut() {
            p.peak = p.peak.max(p.pop);
            p.room = 22.0 + p.food * yields + if self.land.coast[cell(p.at, N)] { 60.0 } else { 0.0 };
        }
        // (before the first of them have landed there is nobody it could feed)
        if !self.places.is_empty() {
            let c = self.city();
            self.places[c].room += self.ways.served * self.mouths();
        }
    }
}
fn one<'a>(n: usize, a: &'a str, b: &'a str) -> &'a str {
    if n == 1 { a } else { b }
}
pub fn thousands(n: usize) -> String {
    if n >= 1000 { format!("{},{:03}", n / 1000, n % 1000) } else { n.to_string() }
}

// ---- One year
impl<'a> Sim<'a> {
    // the next year. It is the same whether it is worked out before a game begins or while it is played
    fn goes_on(&mut self) {
        self.year += 1;
        self.this_year();
    }
    fn this_year(&mut self) {
        self.count();
        self.year();
        for (place, plot) in std::mem::take(&mut self.freed) {
            self.places[place as usize].empty.push(std::cmp::Reverse(plot));
        }
    }
    // the land before anybody has come
    fn new(land: &'a Land) -> Sim<'a> {
        let lists = FOLKS.iter().map(|f| Lists { women: f.women.split(' ').collect(), men: f.men.split(' ').collect(), families: f.families.split(' ').collect() }).collect();
        Sim { line: Default::default(), deals: vec![], estate: Estate::default(), ledger: Default::default(), trade: Default::default(), doings: Default::default(), ways: Default::default(), town: Default::default(), lives: lives::Lives::new(), land, lists, all: vec![], living: vec![], homes: vec![], places: vec![], regions: vec![], events: vec![], links: vec![], trod: vec![false; R * R], news: vec![], used: HashSet::new(), year: 1, counts: vec![], firms: vec![], spells: vec![], left: vec![], firsts: HashSet::new(), strains: vec![], cases: vec![], active: vec![], waves: vec![], pops: vec![], hits: vec![], went: vec![], there: 0, freed: vec![] }
    }
    fn year(&mut self) {
        let start = self.now();
        self.went.clear();
        self.there = self.all.len();
        // (at the turn of a decade, not in the middle of what is told of a year)
        if self.year % 10 == 1 {
            self.lives.sweep();
        }
        self.remembers();
        self.estate();
        self.renews();
        self.out_they_go();
        let before = self.all.len();
        self.hardship();
        self.spread();
        self.fires();
        self.deaths();
        self.weddings();
        self.births();
        self.moves();
        self.ships();
        self.living.retain(|p| self.all[*p as usize].died == ALIVE);
        self.count();
        self.ways();
        self.settle();
        self.empty();
        self.houses();
        self.roads();
        self.count();
        self.work();
        self.lives();
        self.spoken_for();
        self.alone();
        self.pops.push(self.places.iter().map(|p| p.pop.min(65535) as u16).collect());
        self.hits.push(self.places.iter().map(|p| p.hit as u16).collect());
        self.places.iter_mut().for_each(|p| p.fever = (p.fever * 0.4).max((p.hit as f32 / p.pop.max(1) as f32 * 2.5).min(1.0)));
        let born = self.all.len() - before;
        let died = self.all.iter().filter(|p| p.died != ALIVE && p.died >= start && p.home != NONE).count();
        let places = self.places.iter().filter(|p| p.to == ALIVE).count();
        self.counts.push([self.living.len() as u32, places as u32, born as u32, died as u32]);
        for (n, w) in [(1000, 2.0), (5000, 2.0), (10000, 2.6), (20000, 2.2), (30000, 2.2), (40000, 2.2)] {
            let was = self.counts.iter().rev().nth(1).map_or(0, |c| c[0]);
            if (was as usize) < n && self.living.len() >= n && !self.news.iter().any(|x| x.text.starts_with(&format!("{} people", thousands(n)))) {
                let top = (0..self.places.len()).max_by_key(|p| self.places[*p].pop).unwrap();
                let t = format!("{} people live in this land now. The largest place is {} with {}.", thousands(n), self.places[top].name, thousands(self.places[top].pop));
                self.say(self.now() + YEAR - 1, w, top as u32, NONE, t);
            }
        }
        for p in 0..self.places.len() {
            if self.places[p].pop >= 1000 && !self.news.iter().any(|n| n.text.ends_with("has become a town.") && n.place == p as u32) {
                let first = !self.news.iter().any(|n| n.text.ends_with("has become a town."));
                let t = format!("{} has become a town.", self.places[p].name);
                self.say(self.now() + YEAR - 1, if first { 2.5 } else { 1.1 }, p as u32, NONE, t);
            }
        }
    }
    // bad harvests and high water; sickness: ills.rs, fire: fires.rs
    fn hardship(&mut self) {
        let day = self.now() + 20 + self.dice(0x4a2d, NONE, self.year).below(300) as i32;
        for r in 0..self.regions.len() {
            let in_it: Vec<usize> = (0..self.places.len()).filter(|p| self.places[*p].region == r && self.places[*p].to == ALIVE && self.places[*p].pop > 0).collect();
            let mut d = self.dice(0x4a2e, r as u32, self.year);
            self.regions[r].harvest = d.range(0.90, 1.12);
            if in_it.is_empty() || self.year < 4 {
                continue;
            }
            if d.luck(lerp(0.020, 0.004, self.era(110, 190))) {
                self.regions[r].harvest = d.range(0.45, 0.65);
                // later on there is enough in store, and it is only dear
                let bad = d.range(0.02, 0.07) * lerp(1.0, 0.0, self.era(120, 200));
                let main = self.regions[r].first;
                let dead: usize = in_it.iter().map(|p| self.strike(*p as u32, day, bad, Cause::Hunger)).sum();
                if dead > 0 {
                    let t = format!("The harvest fails around {}. {} {} of hunger.", self.places[main as usize].name, thousands(dead), one(dead, "dies", "die"));
                    self.say(day, 1.0 + (dead as f32 / 60.0).min(1.2), main, NONE, t);
                }
            }
        }
        for p in 0..self.places.len() {
            if self.places[p].pop < 40 || self.places[p].to != ALIVE {
                continue;
            }
            let mut d = self.dice(0xf12e, p as u32, self.year);
            if self.land.river[cell(self.places[p].at, N)] && d.luck(0.0012) {
                let dead = self.strike(p as u32, day, 0.012, Cause::Flood);
                if dead > 0 {
                    let t = format!("The river rises over {}. {dead} {}.", self.places[p].name, one(dead, "drowns", "drown"));
                    self.say(day, 0.9, p as u32, NONE, t);
                }
            }
        }
    }
    // the very young and the old are hit the hardest
    fn weak(&self, p: u32, day: i32) -> f32 {
        let a = self.age(p, day);
        if a < 5.0 { 2.2 } else if a < 50.0 { 0.75 } else { 1.0 + (a - 50.0) * 0.05 }
    }
    fn strike(&mut self, place: u32, day: i32, share: f32, cause: Cause) -> usize {
        let day = day.clamp(self.now(), self.now() + YEAR - 1);
        let here: Vec<u32> = self.living.iter().copied().filter(|p| self.all[*p as usize].died == ALIVE && self.place(*p) == place && self.all[*p as usize].busy < day && self.all[*p as usize].ill < self.now()).collect();
        let mut n = 0;
        for p in here {
            if self.dice(0x57e1 + cause as u64, self.key(p), self.year).luck(share * self.weak(p, day)) {
                self.die(p, day, cause);
                n += 1;
            }
        }
        n
    }
    fn deaths(&mut self) {
        let better = self.era(50, 270);
        for k in 0..self.living.len() {
            let p = self.living[k];
            if self.all[p as usize].died != ALIVE {
                continue;
            }
            let mut d = self.dice(0xdea7, self.key(p), self.year);
            let Some(day) = self.day(&[p], &mut d) else { continue };
            let a = self.age(p, day);
            let old = 0.00004 * (0.092 * a).exp() * lerp(1.9, 1.0, better);
            let q = if a < 1.0 { lerp(0.16, 0.005, better) } else if a < 5.0 { lerp(0.026, 0.0004, better) } else if a < 15.0 { lerp(0.0055, 0.0002, better) } else { lerp(0.0075, 0.0010, better) + old };
            let here = &self.places[self.place(p) as usize];
            let tight = (here.pop as f32 / here.room - 1.1).clamp(0.0, 0.6) * lerp(0.012, 0.0, better);
            let water = self.land.coast[cell(here.at, N)] || self.land.river[cell(here.at, N)];
            let q = if a < 15.0 { q } else { (q - self.lives.toll).max(q * 0.35) * self.lives.ails(p) };
            if !d.luck((q + tight).min(0.62)) {
                continue;
            }
            let x = d.f();
            let cause = if a < 1.0 { Cause::Infancy } else if a > 74.0 && x < lerp(0.75, 0.85, better) { Cause::Age } else if a > 45.0 && x < lerp(0.5, 0.82, better) { Cause::Heart } else if x > 0.95 && water && a > 3.0 && (a < 45.0 || x > 0.985) { Cause::Drowned } else if x > if a > 45.0 { lerp(0.88, 0.95, better) } else { lerp(0.82, 0.45, better) } { Cause::Accident } else { Cause::Fever };
            if a >= 100.0 && !self.news.iter().any(|n| n.text.ends_with("the first to live that long.")) {
                let t = format!("{} dies at {}, the first to live that long.", self.called(p), a as i32);
                let at = self.place(p);
                self.say(day, 1.6, at, p, t);
            }
            self.die(p, day, cause);
        }
        self.living.retain(|p| self.all[*p as usize].died == ALIVE);
    }
    // parents, grandparents, brothers and sisters, cousins, uncles and aunts
    fn kin(&self, a: u32, b: u32) -> bool {
        let up = |p: u32| {
            let mut o = vec![p];
            for _ in 0..2 {
                let more: Vec<u32> = o.iter().flat_map(|p| [self.all[*p as usize].mother, self.all[*p as usize].father]).filter(|p| *p != NONE && !o.contains(p)).collect();
                o.extend(more);
            }
            o
        };
        let (x, y) = (up(a), up(b));
        x.iter().any(|p| y.contains(p))
    }
    fn weddings(&mut self) {
        let start = self.now();
        let single = |s: &Sim, p: u32| { let q = &s.all[p as usize]; q.partner == NONE && q.died == ALIVE && q.born + 18 * YEAR < start && q.free < start && !s.holds(p) && s.locked(p, start).is_none() };
        let mut pool: Vec<[Vec<u32>; 2]> = (0..self.places.len()).map(|_| [vec![], vec![]]).collect();
        let l: Vec<u32> = self.living.iter().copied().filter(|p| single(self, *p) && self.age(*p, start) < 70.0).collect();
        l.iter().for_each(|p| pool[self.place(*p) as usize][!self.all[*p as usize].woman as usize].push(*p));
        let near: Vec<Vec<u32>> = (0..self.places.len()).map(|a| (0..self.places.len()).filter(|b| a != *b && self.places[*b].to == ALIVE && far(self.places[a].at, self.places[*b].at) < 9000.0).map(|b| b as u32).collect()).collect();
        let late = self.era(150, 290);
        for p in l {
            let a = self.age(p, start);
            let early = if a < 21.0 { 0.10 } else if a < 30.0 { 0.24 } else if a < 40.0 { 0.15 } else if a < 55.0 { 0.06 } else { 0.015 };
            let modern = if a < 21.0 { 0.01 } else if a < 25.0 { 0.05 } else if a < 36.0 { 0.15 } else if a < 50.0 { 0.06 } else { 0.015 };
            let mut d = self.dice(0x3edd, self.key(p), self.year);
            if !d.luck(lerp(early, modern, late) * self.lives.courts(p)) || !single(self, p) {
                continue;
            }
            let here = self.place(p) as usize;
            let from = if near[here].is_empty() || d.luck(0.68) { here } else { near[here][d.below(near[here].len())] as usize };
            let sex = (self.all[p as usize].woman != self.all[p as usize].same) as usize;
            let mut best = (-1.1f32, NONE);
            // whom they meet of all who are there: the same ones, whoever else comes or goes
            let mut meets: Vec<(u32, u32)> = pool[from][sex].iter().map(|q| (hash2(self.key(p) as i32, self.key(*q) as i32, self.year as u32), *q)).collect();
            if meets.len() > 14 {
                meets.select_nth_unstable(13);
                meets.truncate(14);
            }
            meets.sort_unstable();
            for (_, q) in meets {
                let apart = (self.age(q, start) - a).abs();
                if q == p || !single(self, q) || self.all[q as usize].same != self.all[p as usize].same || apart > 3.0 + a * 0.22 || self.kin(p, q) {
                    continue;
                }
                let (x, y) = (&self.all[p as usize].traits, &self.all[q as usize].traits);
                let unlike: f32 = x.iter().zip(y).map(|(a, b)| (*a as f32 - *b as f32).abs()).sum::<f32>() / 80.0;
                let s = d.f() - unlike - apart / 12.0;
                if s > best.0 {
                    best = (s, q);
                }
            }
            if best.1 != NONE {
                self.wed(p, best.1, &mut d);
            }
        }
    }
    fn wed(&mut self, a: u32, b: u32, d: &mut Dice) {
        let Some(day) = self.day(&[a, b], d) else { return };
        (self.all[a as usize].partner, self.all[b as usize].partner) = (b, a);
        let (pa, pb) = (self.place(a), self.place(b));
        let (own_a, own_b) = (!self.at_parents(a), !self.at_parents(b));
        let free = |s: &Sim, p: u32| { let p = &s.places[p as usize]; p.room - p.pop as f32 };
        // into the home of the one who has one; two who live with their parents get a new one
        let home = if own_a && own_b {
            if self.homes[self.all[a as usize].home as usize].who.len() >= self.homes[self.all[b as usize].home as usize].who.len() { self.all[a as usize].home } else { self.all[b as usize].home }
        } else if own_a {
            self.all[a as usize].home
        } else if own_b {
            self.all[b as usize].home
        } else {
            let at = if pa == pb || free(self, pa) >= free(self, pb) { pa } else { pb };
            self.roof(at, &[a, b], day, self.key(a))
        };
        let at = self.homes[home as usize].place;
        for p in [a, b] {
            if self.all[p as usize].home != home {
                let mut l = self.with_kids(p);
                l.retain(|k| *k == p || self.all[*k as usize].busy < day);
                self.shift(&l, home, day);
                // nobody under age stays behind alone
                let left: Vec<u32> = self.all[p as usize].kids.iter().copied().filter(|k| { let k = &self.all[*k as usize]; k.died == ALIVE && k.partner == NONE && k.home != home }).filter(|k| { let h = &self.homes[self.all[*k as usize].home as usize]; !h.who.iter().any(|q| self.age(*q, day) >= 18.0) }).collect();
                for k in left {
                    self.enter(k, home, day);
                }
            }
        }
        self.tell(day, Kind::Wed, a, b, at);
        self.all[b as usize].busy = day;
    }
    fn births(&mut self) {
        let fewer = over(&[0.95, 0.95, 0.92, 0.80, 0.56, 0.46, 0.42], 1.0, YEARS as f32, self.year);
        let risk = lerp(0.010, 0.0001, self.era(60, 250));
        let start = self.now();
        for k in 0..self.living.len() {
            let w = self.living[k];
            let p = &self.all[w as usize];
            if !p.woman || p.partner == NONE || self.all[p.partner as usize].woman || p.died != ALIVE || p.birth > start - 500 || self.holds(w) || self.holds(p.partner) || self.locked(w, start).or(self.locked(p.partner, start)).is_some() {
                continue;
            }
            let a = self.age(w, start);
            let f = if a < 18.8 { 0.0 } else if a < 30.0 { 0.40 } else if a < 35.0 { 0.33 } else if a < 40.0 { 0.20 } else if a < 44.5 { 0.07 } else { 0.0 };
            let here = &self.places[self.place(w) as usize];
            let tight = 1.0 - 0.5 * step(0.95, 1.5, here.pop as f32 / here.room);
            let mut d = self.dice(0xb121, self.key(w), self.year);
            if !d.luck(f * fewer * tight) {
                continue;
            }
            let m = self.all[w as usize].partner;
            let Some(day) = self.day(&[w], &mut d) else { continue };
            let first = self.year < 4 && !self.all.iter().any(|p| p.from != NONE);
            let kid = self.child(w, m, day);
            if first {
                let at = self.place(kid);
                let t = format!("{} is the first child born in this land.", self.called(kid));
                self.say(day, 2.2, at, kid, t);
            }
            if d.luck(0.012) {
                self.child(w, m, day);
            }
            self.all[w as usize].busy = day;
            if d.luck(risk) {
                self.die(w, day, Cause::Childbirth);
            }
        }
    }
    fn moves(&mut self) {
        let alive: Vec<u32> = (0..self.places.len() as u32).filter(|p| self.places[*p as usize].to == ALIVE).collect();
        let (late, start) = (self.era(110, 270), self.now());
        for k in 0..self.living.len() {
            let p = self.living[k];
            let q = &self.all[p as usize];
            if q.died != ALIVE || q.born + 20 * YEAR > start || q.moved > start - STAY || self.holds(p) {
                continue;
            }
            let bold = 0.5 + q.traits[0] as f32 / 31.0;
            let here = self.place(p);
            let t = &self.places[here as usize];
            let tight = (t.pop as f32 / t.room - 0.9).clamp(0.0, 1.5);
            // work goes to the towns: where few are left, more leave
            let lonely = 1.0 + 8.0 * late * step(150.0, 30.0, t.pop as f32);
            let home = q.home;
            let alone = q.partner == NONE && self.at_parents(p);
            let head = self.homes[home as usize].who[0] == p;
            // who has no work looks elsewhere, who leads a business stays with it
            let ties = if q.job == NONE { 2.0 } else if self.firms[q.job as usize].owner == p { 0.12 } else { 0.8 };
            let head = head && !self.homes[home as usize].who.iter().any(|q| self.holds(*q));
            let chance = ties * if alone { lerp(0.006, 0.07, late) * bold } else if head { (lerp(0.0025, 0.011, late) * lonely + 0.035 * tight) * bold } else { 0.0 };
            let mut d = self.dice(0x30fe, self.key(p), self.year);
            if !d.luck(chance) {
                continue;
            }
            // towards work, room and people, not too far
            let mut best = (if alone { 0.55 } else { f32::MIN }, here);
            for _ in 0..9 {
                let to = alive[d.below(alive.len())];
                let t = &self.places[to as usize];
                let other = t.region != self.places[here as usize].region;
                if to == here || t.pop as f32 > t.room * 1.05 || t.pop < 8 || other && !(self.year > 60 && d.luck(0.10)) {
                    continue;
                }
                let s = (t.pop as f32 / 60.0).ln().max(0.0) * lerp(0.15, 0.75, late) + (1.0 - t.pop as f32 / t.room) * 0.8 - far(t.at, self.places[here as usize].at) / 14000.0 * if other { 0.3 } else { 1.0 } + (t.market.open * 5.0 - t.market.idle * 3.0).clamp(-0.5, 0.6) + d.f() * 0.8;
                if s > best.0 {
                    best = (s, to);
                }
            }
            if best.1 == here && !alone {
                continue;
            }
            let who = if alone { vec![p] } else { self.homes[home as usize].who.clone() };
            let Some(day) = self.day(&who, &mut d) else { continue };
            let new = self.roof(best.1, &who, day, self.key(p));
            self.shift(&who, new, day);
        }
    }
    // when a place grows too large some leave together and build one of their own
    fn settle(&mut self) {
        for m in 0..self.places.len() {
            let p = &self.places[m];
            let (full, at, region) = (p.pop as f32 / p.room, p.at, p.region);
            let mut d = self.dice(0x5e77, m as u32, self.year);
            if p.to != ALIVE || p.pop < 72 || !d.luck((0.045 + 0.20 * step(0.5, 1.1, full)) * lerp(1.0, 0.25, self.era(200, 290))) {
                continue;
            }
            let centre = self.regions[region].at;
            let mut best = (0.50f32, NONE);
            for j in -19i32..=19 {
                for i in -19i32..=19 {
                    let c = cell((at.0 + i as f32 * 512.0, at.1 + j as f32 * 512.0), N);
                    let q = middle(c, N);
                    let km = far(q, at);
                    if self.land.site.v[c] < 0.35 || !(3200.0..9600.0).contains(&km) || !(APART..REACH).contains(&far(q, centre)) {
                        continue;
                    }
                    let s = self.land.site.v[c] - km / 26000.0 + d.f() * 0.15;
                    if s > best.0 && self.places.iter().all(|o| far(o.at, q) > if o.to == ALIVE { 4400.0 } else { 900.0 }) {
                        best = (s, c as u32);
                    }
                }
            }
            if best.1 == NONE {
                continue;
            }
            // young and bold families
            let mut l: Vec<(f32, u32)> = self.homes.iter().enumerate().filter(|h| h.1.place == m as u32 && h.1.to == ALIVE && !h.1.who.is_empty()).map(|h| { let q = h.1.who[0]; (self.age(q, self.now()) / 40.0 - self.all[q as usize].traits[0] as f32 / 31.0, h.0 as u32) }).filter(|h| h.0 < 1.3 && self.all[self.homes[h.1 as usize].who[0] as usize].moved < self.now() - STAY && !self.homes[h.1 as usize].who.iter().any(|q| self.holds(*q))).collect();
            l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let want = 18 + d.below(26);
            let (mut who, mut go) = (vec![], vec![]);
            for (_, h) in l {
                if who.len() >= want {
                    break;
                }
                let w = &self.homes[h as usize].who;
                if w.iter().all(|p| self.all[*p as usize].busy < self.now() + YEAR - 20) {
                    who.extend(w.iter().copied());
                    go.push(w.clone());
                }
            }
            let leader = who.iter().copied().filter(|p| self.age(*p, self.now()) >= 21.0).max_by_key(|p| (self.all[*p as usize].traits[0], std::cmp::Reverse(*p)));
            let (Some(leader), true) = (leader, who.len() >= 14) else { continue };
            let Some(day) = self.day(&who, &mut d) else { continue };
            let spot = self.land.spot(best.1 as usize);
            let folk = self.all[leader as usize].folk as usize;
            let id = self.found(spot, region, m as u32, folk, day);
            self.places[id as usize].founder = leader;
            for w in go {
                let h = self.open(id, day, self.key(w[0]));
                self.shift(&w, h, day);
                let head = w.iter().copied().find(|p| self.age(*p, day) >= 18.0).unwrap_or(w[0]);
                self.raised(h, head, day);
            }
            self.tell(day, Kind::Found, leader, NONE, id);
            let t = format!("{} leads {} people out of {} and founds {}.", self.called(leader), who.len(), self.places[m].name, self.places[id as usize].name);
            let weight = 0.5 + d.f() * 0.5;
            self.say(day, weight, id, leader, t);
            self.places[m].pop -= who.len();
            self.places[id as usize].pop = who.len();
        }
    }
    // the last ones leave
    fn empty(&mut self) {
        for p in 0..self.places.len() {
            if self.places[p].to != ALIVE || self.places[p].pop >= 14 || self.now() - self.places[p].from < 4 * YEAR {
                continue;
            }
            let who: Vec<u32> = self.living.iter().copied().filter(|q| self.place(*q) == p as u32).collect();
            let to = (0..self.places.len()).filter(|q| *q != p && self.places[*q].to == ALIVE && self.places[*q].pop > 15).min_by(|a, b| far(self.places[*a].at, self.places[p].at).total_cmp(&far(self.places[*b].at, self.places[p].at)));
            let (Some(to), Some(day)) = (to, self.day(&who, &mut self.dice(0xe3d0, p as u32, self.year))) else { continue };
            let mut homes: Vec<u32> = who.iter().map(|q| self.all[*q as usize].home).collect();
            homes.sort();
            homes.dedup();
            for h in homes {
                let l = self.homes[h as usize].who.clone();
                let new = self.roof(to as u32, &l, day, self.key(l[0]));
                self.shift(&l, new, day);
            }
            self.places[p].to = day;
            for h in std::mem::take(&mut self.estate.vacant[p]) {
                let day = day.max(self.homes[h as usize].since);
                self.falls(h, day);
            }
            if let Some(q) = who.first() {
                self.tell(day, Kind::End, *q, NONE, p as u32);
            }
            let t = match who.len() { 0 => format!("{} stands empty.", self.places[p].name), n => format!("The last {n} {} {}. It stands empty from now on.", one(n, "person leaves", "people leave"), self.places[p].name) };
            self.say(day, 0.9, p as u32, NONE, t);
            self.share_land();
        }
    }
    // roads between the regions, once there is enough to carry
    fn roads(&mut self) {
        if self.year < 70 || self.year % 11 != 0 {
            return;
        }
        let mains: Vec<u32> = (0..self.regions.len()).filter_map(|r| (0..self.places.len()).filter(|p| self.places[*p].region == r && self.places[*p].to == ALIVE).max_by_key(|p| self.places[*p].pop).map(|p| p as u32)).collect();
        let mut l: Vec<(f32, u32, u32)> = vec![];
        for (i, a) in mains.iter().enumerate() {
            for b in &mains[i + 1..] {
                l.push((far(self.places[*a as usize].at, self.places[*b as usize].at), *a, *b));
            }
        }
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, a, b) in l {
            let (ra, rb) = (self.places[a as usize].region, self.places[b as usize].region);
            let there = self.links.iter().any(|l| { let (x, y) = (self.places[l.a as usize].region, self.places[l.b as usize].region); (x, y) == (ra, rb) || (y, x) == (ra, rb) });
            let many = self.links.iter().filter(|l| { let (x, y) = (self.places[l.a as usize].region, self.places[l.b as usize].region); x != y && (x == ra || y == ra) }).count();
            if there || many > 1 || d > 95_000.0 {
                continue;
            }
            let day = self.now() + self.dice(0x20ad, NONE, self.year).below(360) as i32;
            if self.link(a, b, day) {
                let t = format!("The road from {} to {} is finished, {:.0} km through the wilderness.", self.places[a as usize].name, self.places[b as usize].name, self.links.last().unwrap().cells.len() as f32 * 0.29);
                self.say(day, 2.3, a, NONE, t);
                return;
            }
        }
    }
}

// ---- Where they come ashore
// The best place for a town that shall become a city one day: fields to live on, the sea or a river for ships, and level ground to grow on. Not far
// from the middle of the world, where the game begins, if there is one
pub(crate) fn regions(land: &Land) -> Vec<(f32, f32)> {
    let good = land.crop.blur(9.0);
    // the share of the land within 2.3 km that can be built on
    let firm = |i: usize| {
        let (x, y) = ((i % N) as i32, (i / N) as i32);
        let l = (-4..=4).flat_map(|b| (-4..=4).map(move |a| (a, b))).filter(|o| o.0 * o.0 + o.1 * o.1 <= 20);
        let (ok, all) = l.fold((0, 0), |s, (a, b)| { let c = ((y + b) & (N as i32 - 1)) as usize * N + ((x + a) & (N as i32 - 1)) as usize; let p = middle(c, N); (s.0 + (land.steep.v[c] < 0.07 && land.high.v[cell(p, 4096)] > 2.0 && land.wet.v[cell(p, 4096)] < 1.0) as u32, s.1 + 1) });
        ok as f32 / all as f32
    };
    for reach in [30_000.0, 50_000.0, 80_000.0, 131_000.0] {
        let best = (0..N * N).into_par_iter().filter(|i| { let p = middle(*i, N); p.0.hypot(p.1) < reach && land.site.v[*i] >= 0.35 }).filter_map(|i| {
            let ground = firm(i);
            if ground < 0.52 {
                return None;
            }
            // a river a ship can go up, next to it
            let (x, y) = ((i % N * 8) as i32, (i / N * 8) as i32);
            let river = (-4..12).flat_map(|b| (-4..12).map(move |a| (a, b))).map(|(a, b)| land.wet.at(x + a, y + b)).filter(|w| *w < 1.0).fold(0.0, f32::max) * 200.0;
            let water = (land.coast[i] as u32 as f32 * 0.8).max(step(8.0, 45.0, river));
            Some((good.v[i] * (0.35 + water) * step(0.45, 0.85, ground).max(0.2) * (0.85 + 0.3 * unit(hash2((i % N) as i32 / 16, (i / N) as i32 / 16, land.seed + 70))), i))
        }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        if let Some((s, i)) = best {
            if s > 0.12 || reach > 100_000.0 {
                return vec![land.spot(i)];
            }
        }
    }
    vec![]
}

// ---- The pictures: the part of the world they live in, from above
struct View {
    from: (f32, f32),
    wide: f32,
    wild: Vec<[u8; 4]>,
    farmed: Vec<[u8; 4]>,
    can: Vec<f32>, // where a field can be
}
impl View {
    fn new(land: &Land, regions: &[Region]) -> View {
        let m = look::M;
        let (lo, hi) = regions.iter().fold(((f32::MAX, f32::MAX), (f32::MIN, f32::MIN)), |(a, b), r| ((a.0.min(r.at.0), a.1.min(r.at.1)), (b.0.max(r.at.0), b.1.max(r.at.1))));
        let wide = ((hi.0 - lo.0).max(hi.1 - lo.1) + 2.35 * REACH).min(LONG);
        let from = ((lo.0 + hi.0 - wide) * 0.5, (lo.1 + hi.1 - wide) * 0.5);
        let at = |i: usize| (from.0 + ((i % m) as f32 + 0.5) * wide / m as f32, from.1 + ((i / m) as f32 + 0.5) * wide / m as f32);
        let on = |f: &Field, p: (f32, f32)| { let k = f.n as f32 / LONG; f.line(p.0 * k - 0.5, p.1 * k - 0.5) };
        let zoom = LONG / wide;
        let high = Field::make(m, |x, y| { let p = at(y * m + x); on(&land.high, p) });
        let part = |j: usize| Field { n: N, v: land.tint.iter().map(|t| t[j]).collect() };
        let tint = [part(0), part(1), part(2), part(3)];
        // rivers are narrower than what one point of the picture shows
        let wet = Field::make(2048, |x, y| { let (x, y) = (x as i32 * 2, y as i32 * 2); [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|o| land.wet.at(x + o.0, y + o.1)).fold(0.0, f32::max) });
        let ground = |farm: bool| -> Vec<look::Rgb> {
            (0..m * m).into_par_iter().map(|i| {
                let p = at(i);
                let (a, b) = high.slope((i % m) as i32, (i / m) as i32);
                let steep = a.hypot(b) * zoom;
                let t = on(&land.warm, p) - 0.0065 * high.v[i].max(0.0);
                let rough = fbm(p.0 / LONG, p.1 / LONG, 512, 3, 0.6, land.seed + 60);
                let mut g = look::open(t, on(&land.rain, p), steep);
                let full = (on(&tint[3], p) + rough * 0.35).clamp(0.0, 1.0) * (1.0 - step(0.5, 0.95, steep));
                g = look::mix(g, [on(&tint[0], p), on(&tint[1], p), on(&tint[2], p)].map(|v| v.max(0.0) * (0.95 + rough * 0.35)), full);
                if farm {
                    // a patchwork: every field a colour of its own
                    let (u, v) = (p.0 + 150.0 * noise(p.0 / 1700.0, p.1 / 1700.0, 1 << 20, 5), p.1 + 150.0 * noise(p.0 / 1700.0, p.1 / 1700.0, 1 << 20, 6));
                    let h = hash2((u * 0.94 + v * 0.34).div_euclid(390.0) as i32, (v * 0.94 - u * 0.34).div_euclid(300.0) as i32, 9);
                    g = [[0.46, 0.36, 0.12], [0.20, 0.27, 0.075], [0.24, 0.16, 0.085], [0.135, 0.21, 0.05], [0.40, 0.34, 0.17], [0.28, 0.31, 0.10]][h as usize % 6];
                }
                g = look::mix(g, [0.85, 0.88, 0.92], step(-5.0, -9.0, t) * 0.9);
                let lake = on(&land.wet, p);
                look::mix(g, [0.030, 0.10, 0.17], if lake > 0.6 { 0.95 } else { step(0.012, 0.10, on(&wet, p)) * 0.85 })
            }).collect()
        };
        let draw = |g: &[look::Rgb]| {
            let mut px = look::draw_near(&look::Scene { high: &high, level: 0.0, ground: g, ice: None, lava: None, edge: None }, zoom);
            // the fields close on themselves, this part of the world does not
            for i in 0..m {
                (px[i], px[(m - 1) * m + i]) = (px[m + i], px[(m - 2) * m + i]);
            }
            for i in 0..m {
                (px[i * m], px[i * m + m - 1]) = (px[i * m + 1], px[i * m + m - 2]);
            }
            px
        };
        let can = (0..m * m).into_par_iter().map(|i| { let p = at(i); (on(&land.crop, p) * 2.2).min(1.0) * (high.v[i] > 0.0) as u32 as f32 * (1.0 - step(0.02, 0.3, on(&land.wet, p))) }).collect();
        View { from, wide, wild: draw(&ground(false)), farmed: draw(&ground(true)), can }
    }
    fn draw(&self, s: &Sim) -> Vec<[u8; 4]> {
        let m = look::M;
        let k = m as f32 / self.wide;
        let on = |p: (f32, f32)| ((wrap(p.0 - self.from.0 - self.wide * 0.5) + self.wide * 0.5) * k - 0.5, (wrap(p.1 - self.from.1 - self.wide * 0.5) + self.wide * 0.5) * k - 0.5);
        let today = s.now() + YEAR;
        // cleared land around every place, as much as it needs
        let mut clear = vec![0.0f32; m * m];
        let per = lerp(0.021, 0.013, s.era(60, 290));
        for p in s.places.iter().filter(|p| p.pop > 0) {
            let share = (p.food / 24.0).clamp(0.12, 0.8);
            let r = (p.pop.min(900) as f32 * per / share / 3.1416).sqrt().min(3.4) * 1000.0 * k;
            let (cx, cy) = on(p.at);
            let b = (r * 1.4) as i32 + 2;
            for y in (cy as i32 - b).max(0)..(cy as i32 + b).min(m as i32) {
                for x in (cx as i32 - b).max(0)..(cx as i32 + b).min(m as i32) {
                    let d = (x as f32 - cx).hypot(y as f32 - cy) + r * 0.45 * noise(x as f32 / 7.0, y as f32 / 7.0, 1 << 20, 11);
                    let v = 1.0 - step(r * 0.80, r * 1.08, d);
                    let c = &mut clear[y as usize * m + x as usize];
                    *c = c.max(v);
                }
            }
        }
        // the paths, more to be seen the more walk on them
        let mut worn = Field::new(R, 0.0);
        for l in &s.links {
            let (a, b) = (&s.places[l.a as usize], &s.places[l.b as usize]);
            let road = a.region != b.region;
            let alive = if a.to == ALIVE && b.to == ALIVE { 1.0 } else { 0.25 };
            let v = ((today - l.from) as f32 / (8.0 * YEAR as f32)).clamp(0.0, 1.0) * if road { 1.0 } else { (0.3 + a.pop.min(b.pop) as f32 / 220.0).min(1.0) } * alive;
            l.cells.iter().for_each(|c| { let w = &mut worn.v[*c as usize]; *w = w.max(v); });
        }
        let modern = s.era(170, 280);
        let mut px: Vec<[u8; 4]> = (0..m * m).into_par_iter().map(|i| {
            let mix = |a: [u8; 4], b: [f32; 3], k: f32| -> [u8; 4] { [0, 1, 2, 3].map(|j| if j == 3 { 255 } else { (a[j] as f32 + (b[j] - a[j] as f32) * k) as u8 }) };
            let f = self.farmed[i];
            let mut c = mix(self.wild[i], [f[0] as f32, f[1] as f32, f[2] as f32], clear[i] * self.can[i] * 0.92);
            let p = (self.from.0 + ((i % m) as f32 + 0.5) / k, self.from.1 + ((i / m) as f32 + 0.5) / k);
            let w = worn.line(p.0 / 256.0 - 0.5, p.1 / 256.0 - 0.5);
            if w > 0.05 {
                c = mix(c, [lerp(206.0, 226.0, modern), lerp(178.0, 216.0, modern), lerp(126.0, 196.0, modern)], step(0.12, 0.75, w) * 0.72);
            }
            c
        }).collect();
        // the places
        let mut dot = |at: (f32, f32), r: f32, edge: f32, col: [f32; 3], k: f32| dot(&mut px, at, r, edge, col, k);
        for p in &s.places {
            let at = on(p.at);
            if p.to != ALIVE {
                dot(at, 1.6, 0.0, [70.0, 62.0, 56.0], 0.9);
                continue;
            }
            // (a city is as wide as it is)
            let r = (0.9 + 0.085 * (p.pop as f32).sqrt()).max((p.pop as f32 / lerp(11_000.0, 4_600.0, modern) / 3.1416).sqrt() * 1000.0 * k);
            dot(at, r + 1.3, 0.0, [38.0, 24.0, 18.0], 0.85);
            dot(at, r, 0.0, [lerp(235.0, 240.0, modern), lerp(196.0, 222.0, modern), lerp(138.0, 200.0, modern)], 1.0);
            let young = (today - p.from) as f32 / (9.0 * YEAR as f32);
            if young < 1.0 {
                dot(at, 4.0 + 16.0 * young, 1.6, [255.0, 226.0, 150.0], 0.9 * (1.0 - young));
            }
            if p.fever > 0.12 {
                dot(at, r + 4.0, 2.4, [205.0, 40.0, 28.0], 0.85 * p.fever);
            }
        }
        px
    }
    // while a sickness goes round: who has it on one day, and which way it came
    fn ill(&self, px: &mut [[u8; 4]], s: &Sim, w: &Wave) {
        let k = look::M as f32 / self.wide;
        let on = |p: (f32, f32)| ((wrap(p.0 - self.from.0 - self.wide * 0.5) + self.wide * 0.5) * k - 0.5, (wrap(p.1 - self.from.1 - self.wide * 0.5) + self.wide * 0.5) * k - 0.5);
        for (to, day, from) in s.strains[w.strain].seen.iter().filter(|x| x.1 <= w.day && x.2 != NONE && x.2 != x.0) {
            let (a, b) = (on(s.places[*from as usize].at), on(s.places[*to as usize].at));
            let n = (b.0 - a.0).hypot(b.1 - a.1) as i32;
            let new = 1.0 - ((w.day - day) as f32 / 60.0).min(0.75);
            (0..=n).for_each(|i| { let t = i as f32 / n.max(1) as f32; dot(px, (lerp(a.0, b.0, t), lerp(a.1, b.1, t)), 0.6, 0.0, [214.0, 60.0, 36.0], 0.8 * new); });
        }
        for (p, n) in s.places.iter().zip(&w.ill).filter(|p| *p.1 > 0) {
            let share = (*n as f32 / p.pop.max(1) as f32 * 4.0).min(1.0);
            let r = 1.6 + 0.085 * (p.pop as f32).sqrt();
            dot(px, on(p.at), r + 7.0 * share, 0.0, [214.0, 44.0, 28.0], 0.25 + 0.35 * share);
            dot(px, on(p.at), r, 0.0, [232.0, 70.0, 44.0], 0.4 + 0.6 * share);
        }
    }
}
fn dot(px: &mut [[u8; 4]], at: (f32, f32), r: f32, edge: f32, col: [f32; 3], k: f32) {
    let m = look::M;
    let b = (r + edge) as i32 + 2;
    for y in (at.1 as i32 - b).max(0)..(at.1 as i32 + b + 1).min(m as i32) {
        for x in (at.0 as i32 - b).max(0)..(at.0 as i32 + b + 1).min(m as i32) {
            let d = (x as f32 - at.0).hypot(y as f32 - at.1);
            let v = if edge > 0.0 { 1.0 - ((d - r).abs() / edge).min(1.0) } else { (r + 0.5 - d).clamp(0.0, 1.0) } * k;
            let c = &mut px[y as usize * m + x as usize];
            (0..3).for_each(|j| c[j] = (c[j] as f32 + (col[j] - c[j] as f32) * v) as u8);
        }
    }
}

// ---- The whole of it
// People for a world, until today. If it had some before, today is the same as it was for them
pub fn run(dir: &Path, library: &Path, watch: &dyn Watch) -> Result<String, End> {
    until(dir, library, book::year_of(dir).unwrap_or(TODAY), watch)
}
// `today`: the year on whose first day the game begins, 1800 or 2026 or any other. The years before are worked out here, the others while it is
// played, by the same rules (living.rs)
pub fn until(dir: &Path, library: &Path, today: i32, watch: &dyn Watch) -> Result<String, End> {
    let many = today.max(SOONEST) - FIRST;
    let land = Land::read(dir, library)?;
    let ats = regions(&land);
    if ats.is_empty() {
        return Err(End::Broke("there is no land here that could feed anybody".into()));
    }
    let mut s = Sim::new(&land);
    let turn = s.dice(0xf01c, NONE, 0).below(FOLKS.len());
    for (k, at) in ats.iter().enumerate() {
        let folk = (turn + k) % FOLKS.len();
        s.regions.push(Region { at: *at, folk, first: k as u32, pop: 0, wealth: 1.0, harvest: 1.0 });
    }
    let view = View::new(&land, &s.regions);
    let mut tape = Tape::at(&dir.join("making_people.new"))?;
    let mut line = (String::new(), 0, 0.0f32); // what is being told, since when, how much it matters
    let mut laid = None;
    let (mut plagues, mut seen) = (0, 0); // how many were shown week by week, and the year of the last one
    let quick = std::env::var_os("JOBS").is_some(); // somebody tries a card (docs/JOBS.md): no pictures for the loading screen
    while s.year <= many {
        // the ships come one after the other, over the first years
        for r in 0..s.regions.len() {
            if s.year == 1 + r as i32 * 3 {
                let mut d = s.dice(0x1a2d, r as u32, 0);
                let (at, folk, day) = (s.regions[r].at, s.regions[r].folk, s.now() + 100 + d.below(60) as i32);
                let id = s.found(at, r, NONE, folk, day);
                s.regions[r].first = id;
                let n = s.ship(id, folk, 88 + r * 6, day, &mut d);
                let lead = s.all.iter().enumerate().rev().take(n).filter(|p| p.1.born + 28 * YEAR < day).max_by_key(|p| p.1.traits[0]).map_or(NONE, |p| p.0 as u32);
                s.places[id as usize].founder = lead;
                if lead != NONE {
                    s.tell(day, Kind::Found, lead, NONE, id);
                }
                let by = if land.coast[cell(at, N)] { "come ashore" } else { "come up the river" };
                let t = format!("{n} settlers {by} and build {}.", s.places[id as usize].name);
                s.say(day, if r == 0 { 3.0 } else { 2.0 }, id, lead, t);
            }
        }
        s.this_year();
        let last = s.year == many;
        // a year in which many are ill goes by slowly: how it travels is worth seeing
        let worst = s.waves.iter().map(|w| w.all).max().unwrap_or(0) as usize;
        if watch.looks() && !last && s.year > 20 && plagues < 8 && s.year > seen + 30 && s.waves.len() > 4 && worst > (s.living.len() / 28).min(300) {
            (plagues, seen) = (plagues + 1, s.year);
            let base = view.draw(&s);
            let few = s.waves.len().div_ceil(12);
            for w in s.waves.iter().step_by(few) {
                let mut px = base.clone();
                view.ill(&mut px, &s, w);
                let month = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"][((w.day % YEAR) as f32 / 30.42) as usize % 12];
                let g = &GERMS[s.strains[w.strain].germ as usize];
                watch.show(&Moment { px, when: format!("{month} {}", said(s.year)), what: format!("The {}: {} {} ill, {} have died.", g.name, thousands(w.all as usize), one(w.all as usize, "person is", "people are"), thousands(w.dead as usize)) });
                watch.wait();
                if watch.stop() {
                    return Err(End::Stopped);
                }
            }
        }
        // one piece of news stays long enough to be read
        let held = s.year - line.1;
        if held >= 24 || held >= 12 && line.2 < 2.0 || line.0.is_empty() {
            if let Some(n) = s.news.iter().filter(|n| n.year > s.year - 7 && n.year > line.1 || line.0.is_empty()).max_by(|a, b| a.weight.total_cmp(&b.weight)).filter(|n| n.weight > 0.75 || held >= 24) {
                line = (n.text.clone(), s.year, n.weight);
            }
        }
        if watch.looks() || last || !quick && (s.year % 10 == 0 || s.year == 1) {
            let people = thousands(s.living.len());
            let (when, what) = if last { (format!("Today: {people} people"), "The land as you will find it, and everybody who lives on it.".into()) } else { (format!("{}: {people} people", said(s.year)), line.0.clone()) };
            let shot = Moment { px: view.draw(&s), when, what };
            watch.show(&shot);
            if s.year % 10 == 0 || s.year == 1 {
                tape.add(&shot)?;
            }
            if last {
                let kept = s.keep();
                let mut then = s.clone();
                (0..AHEAD).for_each(|_| then.goes_on());
                let l = town::Laid::of(&mut s, &then);
                write(&s, &l, &view, &shot, dir)?;
                living::write(&kept, &l, [view.from.0, view.from.1, view.wide], &dir.join(living::FILE))?;
                laid = Some(l);
            }
        }
        watch.part(s.year as f32 / many as f32);
        watch.wait();
        if watch.stop() {
            return Err(End::Stopped);
        }
        if last {
            break;
        }
        s.year += 1;
    }
    drop(tape);
    std::fs::rename(dir.join("making_people.new"), dir.join("making_people.bin"))?;
    Ok(report(&s, laid.as_ref()))
}
// A world lives on until New Year of `today`, and is written anew as it is then
pub fn on(dir: &Path, library: &Path, today: i32, watch: &dyn Watch) -> Result<String, End> {
    let mut l = living::Living::read(dir, library).ok_or_else(|| End::Broke("there is no living.bin here that can be read".into()))?;
    let land = Land::read(dir, library)?;
    let from = l.year();
    if !l.goes_to(today, &mut |y| {
        println!("{}", y.told());
        watch.part((y.ad + 1 - from) as f32 / (today - from) as f32);
        !watch.stop()
    }) {
        return Err(End::Stopped);
    }
    let mut s = Sim::again(&land, &l.kept).ok_or_else(|| End::Broke("what was kept cannot be read again".into()))?;
    s.places.iter_mut().zip(&l.laid.at).for_each(|(p, q)| p.at = *q);
    let view = View::new(&land, &s.regions);
    let shot = Moment { px: view.draw(&s), when: String::new(), what: String::new() };
    write(&s, &l.laid, &view, &shot, dir)?;
    l.write(&dir.join(living::FILE))?;
    Ok(report(&s, Some(&l.laid)))
}
// people.bin: 16 numbers (below), then words as JSON, then columns of 4 bytes each: people, homes, what happened, paths, businesses, who worked
// there, who was ill, streets, then for every year and place how many lived there and fell ill, and what things cost. Little endian. `book.rs`
// and people.html read it.
const MAGIC: u32 = 0x364F4550;
fn write(s: &Sim, laid: &town::Laid, v: &View, shot: &Moment, dir: &Path) -> Result<(), End> {
    map::write(s.land, dir)?;
    let today = s.now() + YEAR;
    let o = columns(s, laid, [v.from.0, v.from.1, v.wide], today);
    let bytes = |d: &[u32]| d.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    for (name, d) in [("people", &o), ("lives", &book::past::columns(s, &o))] {
        std::fs::write(dir.join(name).with_extension("new"), bytes(d))?;
        std::fs::rename(dir.join(name).with_extension("new"), dir.join(name).with_extension("bin"))?;
    }
    s.plan_of(today).write(dir)?;
    let b = book::Book::read(dir).ok_or_else(|| End::Broke("people.bin cannot be read again".into()))?;
    let map = ["making_people.new", "making_people.bin"].iter().map(|f| book::page::found(&dir.join(f))).find(|m| !m.is_empty()).unwrap_or_default();
    book::page::write(&b, &if map.is_empty() { look::pack(&shot.px) } else { map }, dir)?;
    Ok(())
}
// a way round, as the files hold it
fn round(a: f32) -> u32 {
    (a.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * 65536.0) as u32 & 65535
}
// what stands in people.bin. `today`: the first day that has not been yet
fn columns(s: &Sim, laid: &town::Laid, view: [f32; 3], today: i32) -> Vec<u32> {
    let q = |t: &str| serde_json::to_string(t).unwrap();
    let list = |l: Vec<String>| format!("[{}]", l.join(","));
    let words_of = |l: &[&str]| list(l.iter().map(|w| q(w)).collect());
    let folks = list(s.lists.iter().map(|l| format!("{{\"women\":{},\"men\":{},\"families\":{}}}", q(&l.women.join(" ")), q(&l.men.join(" ")), q(&l.families.join(" ")))).collect());
    let id = |p: u32| if p == NONE { -1 } else { p as i64 };
    let end = |d: i32| if d == ALIVE { "null".into() } else { d.to_string() };
    let plans = &laid.plans;
    let xy = |place: u32, p: (f32, f32)| s.packed(place, p);
    let places = list(s.places.iter().zip(plans).map(|(p, l)| format!("{{\"name\":{},\"x\":{:.0},\"y\":{:.0},\"region\":{},\"from\":{},\"to\":{},\"mother\":{},\"founder\":{},\"pop\":{},\"peak\":{},\"food\":{:.1},\"wide\":{:.0}}}", q(&p.name), p.at.0, p.at.1, p.region, p.from, end(p.to), id(p.mother), id(p.founder), p.pop, p.peak, p.food, l.wide)).collect());
    let news = list(s.news.iter().map(|n| format!("[{},{:.2},{},{},{}]", n.year, n.weight, id(n.place), id(n.who), q(&n.text))).collect());
    let counts = list(s.counts.iter().map(|c| format!("[{},{},{},{}]", c[0], c[1], c[2], c[3])).collect());
    let strains = list(s.strains.iter().map(|x| format!("{{\"germ\":{},\"from\":{},\"till\":{},\"first\":{},\"place\":{},\"cases\":{},\"dead\":{},\"peak\":{},\"seen\":{}}}", x.germ, x.from, if x.now > 0 { today } else { x.till }, x.first, x.place, x.cases, x.dead, x.peak, list(x.seen.iter().map(|w| format!("[{},{},{}]", w.0, w.1, id(w.2))).collect()))).collect());
    let germs = list(GERMS.iter().map(|g| q(g.name)).collect());
    let wares = list(trades::WARES.iter().map(|w| format!("{{\"name\":{},\"unit\":{},\"usual\":{:.1},\"goods\":{}}}", q(w.name), q(w.unit), w.usual, w.goods)).collect());
    let kinds = list(trades::TRADES.iter().map(|t| format!("{{\"name\":{},\"ware\":{},\"turn\":{},\"public\":{},\"boss\":{},\"hand\":{},\"called\":{}}}", words_of(&t.name), t.ware, t.turn, t.public, words_of(&t.boss), words_of(&t.hand.map(|h| h.split('+').next().unwrap())), words_of(&t.called.iter().map(|c| c.0).collect::<Vec<_>>()))).collect());
    let built = list(s.firms.iter().zip(&laid.built).enumerate().filter(|(_, (f, n))| f.peak != **n).map(|(i, (_, n))| format!("[{i},{n}]")).collect());
    let mut words = format!("{{\"rooms\":2,\n\"houses\":{},\n\"streets\":{},\n\"deals\":{},\n\"today\":{today},\n\"built\":{built},\n\"folks\":{folks},\n\"places\":{places},\n\"news\":{news},\n\"counts\":{counts},\n\"strains\":{strains},\n\"germs\":{germs},\n\"wares\":{wares},\n\"kinds\":{kinds},\n\"inns\":[{},{}],\n\"view\":[{:.0},{:.0},{:.0}]}}", s.town.houses.len(), list(s.town.roads.iter().map(|r| q(&r.name)).collect()), s.deals.len(), q(trades::INNS_1), q(trades::INNS_2), view[0], view[1], view[2]).into_bytes();
    words.resize(words.len().div_ceil(4) * 4, b' ');
    let mut o: Vec<u32> = vec![];
    let cells: usize = s.links.iter().map(|l| l.cells.len()).sum();
    // (to what may be built on one day there is no street yet)
    let there = |s: &&(roads::P, roads::P, i32)| s.2 <= today;
    let streets: usize = plans.iter().map(|p| p.streets.iter().filter(there).count()).sum();
    o.extend([MAGIC, s.land.seed, s.year as u32, s.all.len() as u32, s.homes.len() as u32, s.places.len() as u32, s.events.len() as u32, s.links.len() as u32, cells as u32, words.len() as u32, s.firms.len() as u32, s.spells.len() as u32, s.cases.len() as u32, streets as u32, W as u32, s.strains.len() as u32]);
    o.extend(words.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())));
    let mut put = |l: &mut dyn Iterator<Item = u32>| o.extend(l);
    let mut col = |f: &dyn Fn(&Person) -> u32| put(&mut s.all.iter().map(f));
    col(&|p| p.name as u32 | (p.family as u32) << 16);
    col(&|p| p.born as u32);
    col(&|p| p.died as u32);
    col(&|p| p.mother);
    col(&|p| p.father);
    col(&|p| p.partner);
    col(&|p| p.home);
    col(&|p| p.from);
    col(&|p| p.woman as u32 | (p.same as u32) << 1 | (p.cause as u32) << 4 | (p.folk as u32) << 8 | (p.trade as u32) << 16);
    col(&|p| p.traits.iter().enumerate().fold(0, |a, (i, t)| a | (*t as u32) << (i * 5)));
    col(&|p| p.purse.to_bits());
    put(&mut s.homes.iter().map(|h| h.place));
    put(&mut s.homes.iter().map(|h| h.from as u32));
    put(&mut s.homes.iter().map(|h| h.to as u32));
    put(&mut s.homes.iter().zip(&laid.homes).map(|(h, p)| xy(h.place, p.at)));
    put(&mut laid.homes.iter().map(|p| round(p.way)));
    put(&mut s.homes.iter().map(|h| h.owner));
    put(&mut s.homes.iter().map(|h| h.rent.to_bits()));
    put(&mut s.homes.iter().map(|h| if h.to == ALIVE { h.worth } else { 0.0 }.to_bits()));
    put(&mut s.homes.iter().map(|h| if h.who.is_empty() { h.free } else { ALIVE } as u32));
    let mut order: Vec<&Event> = s.events.iter().collect();
    order.sort_by_key(|e| e.day);
    put(&mut order.iter().map(|e| e.day as u32));
    put(&mut order.iter().map(|e| e.kind as u32));
    put(&mut order.iter().map(|e| e.place));
    put(&mut order.iter().map(|e| e.a));
    put(&mut order.iter().map(|e| e.b));
    put(&mut s.links.iter().flat_map(|l| [l.a, l.b, l.from as u32, l.cells.len() as u32, l.load.to_bits()]));
    put(&mut s.links.iter().flat_map(|l| l.cells.iter().copied()));
    put(&mut s.firms.iter().map(|f| f.kind as u32 | (f.name as u32) << 8 | (f.end as u32) << 16));
    put(&mut s.firms.iter().map(|f| f.family as u32 | f.peak << 16));
    put(&mut s.firms.iter().map(|f| f.place));
    put(&mut s.firms.iter().map(|f| f.from as u32));
    put(&mut s.firms.iter().map(|f| f.to as u32));
    put(&mut s.firms.iter().map(|f| f.owner));
    put(&mut s.firms.iter().map(|f| f.founder));
    put(&mut s.firms.iter().zip(&laid.firms).map(|(f, p)| xy(f.place, p.at)));
    put(&mut laid.firms.iter().map(|p| round(p.way)));
    put(&mut s.spells.iter().map(|x| x.who));
    put(&mut s.spells.iter().map(|x| x.firm | (x.boss as u32) << 31));
    put(&mut s.spells.iter().map(|x| x.from as u32 | (x.why as u32) << 24));
    put(&mut s.spells.iter().map(|x| x.to as u32));
    put(&mut s.cases.iter().map(|c| c.who));
    put(&mut s.cases.iter().map(|c| c.by));
    // (17 bits of the day: which one it was follows from the day that sickness began, or they were full after 359 years)
    put(&mut s.cases.iter().map(|c| c.day as u32 & 0x1_ffff | (c.strain as u32) << 17 | (c.dies as u32) << 31));
    put(&mut s.cases.iter().map(|c| (c.shows - c.day).min(63) as u32 | ((c.ends - c.day).min(255) as u32) << 6 | (c.how as u32) << 14 | c.place << 18));
    put(&mut plans.iter().enumerate().flat_map(|(i, p)| p.streets.iter().filter(there).flat_map(move |s| [i as u32, xy(i as u32, s.0), xy(i as u32, s.1), s.2 as u32])));
    for m in [&s.pops, &s.hits] {
        let l: Vec<u16> = m.iter().flat_map(|y| (0..s.places.len() + s.places.len() % 2).map(move |p| y.get(p).copied().unwrap_or(0))).collect();
        put(&mut l.chunks(2).map(|c| c[0] as u32 | (c[1] as u32) << 16));
    }
    put(&mut s.places.iter().flat_map(|p| [&p.market.price, &p.market.want, &p.market.made, &p.market.sent, &p.market.got].into_iter().flatten().map(|x| x.to_bits())));
    let mut deals: Vec<&Deal> = s.deals.iter().collect();
    deals.sort_by_key(|d| d.day);
    put(&mut deals.iter().map(|d| d.day as u32 | (d.how as u32) << 24));
    put(&mut deals.iter().map(|d| d.home));
    put(&mut deals.iter().map(|d| d.to));
    put(&mut deals.iter().map(|d| d.price.to_bits()));
    // where in the city: the rooms of every home and business, and the houses
    put(&mut s.room_columns(&s.homes.iter().map(|h| if s.in_town(h.place) { h.plot } else { NONE }).collect::<Vec<_>>()).into_iter());
    put(&mut s.room_columns(&s.firms.iter().map(|f| if s.in_town(f.place) { f.plot } else { NONE }).collect::<Vec<_>>()).into_iter());
    put(&mut s.house_columns(today).into_iter());
    // at the end the paths as they run over the ground, how many first
    put(&mut std::iter::once(laid.roads.len() as u32));
    put(&mut laid.roads.iter().flat_map(|r| [r.a.0.to_bits(), r.a.1.to_bits(), r.b.0.to_bits(), r.b.1.to_bits(), r.from as u32, r.load.to_bits(), r.kind]));
    o
}
fn base64(b: &[u8]) -> String {
    let t = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = Vec::with_capacity(b.len() / 3 * 4 + 4);
    for c in b.chunks(3) {
        let x = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).for_each(|i| o.push(if i <= c.len() { t[(x >> (18 - 6 * i) & 63) as usize] } else { b'=' }));
    }
    String::from_utf8(o).unwrap()
}

fn said(year: i32) -> i32 {
    if year == 0 { 0 } else { year + FIRST - 1 }
}
// ---- Does it all fit together? In numbers, for whoever works on it
fn report(s: &Sim, laid: Option<&town::Laid>) -> String {
    let today = s.now() + YEAR;
    let mut o = String::new();
    let mut wrong = vec![];
    let mut wrong_places: Vec<String> = vec![];
    let mut bad = |what: &str, n: usize| if n > 0 { wrong.push(format!("{what}: {n}")) };
    let old = |p: &Person, d: i32| (d - p.born) as f32 / YEAR as f32;
    bad("died before they were born", s.all.iter().filter(|p| p.died <= p.born && p.died != p.born).count());
    bad("mothers too young, too old or dead", s.all.iter().filter(|p| p.mother != NONE).filter(|p| { let m = &s.all[p.mother as usize]; !(18.0..46.5).contains(&old(m, p.born)) || m.died < p.born || !m.woman }).count());
    bad("fathers too young or long dead", s.all.iter().filter(|p| p.father != NONE).filter(|p| { let f = &s.all[p.father as usize]; old(f, p.born) < 18.0 || f.died < p.born - 300 || f.woman }).count());
    bad("weddings under 18, with the dead or of kin", s.events.iter().filter(|e| e.kind == Kind::Wed).filter(|e| { let (a, b) = (&s.all[e.a as usize], &s.all[e.b as usize]); old(a, e.day) < 18.0 || old(b, e.day) < 18.0 || a.died < e.day || b.died < e.day || s.kin(e.a, e.b) }).count());
    bad("partners who do not know of each other", s.living.iter().filter(|p| { let q = s.all[**p as usize].partner; q != NONE && (s.all[q as usize].partner != **p || s.all[q as usize].died != ALIVE) }).count());
    bad("partners under two roofs", s.living.iter().filter(|p| { let p = &s.all[**p as usize]; p.partner != NONE && s.all[p.partner as usize].home != p.home }).count());
    bad("not in the home they should be in", s.living.iter().filter(|p| !s.homes[s.all[**p as usize].home as usize].who.contains(p)).count());
    bad("homes of the living in places that stand empty", s.living.iter().filter(|p| s.places[s.place(**p) as usize].to != ALIVE).count());
    bad("children without a grown-up at home", s.living.iter().filter(|p| old(&s.all[**p as usize], today) < 17.0 && !s.homes[s.all[**p as usize].home as usize].who.iter().any(|q| old(&s.all[*q as usize], today) >= 18.0)).count());
    bad("things that happened to the dead", s.events.iter().filter(|e| s.all[e.a as usize].died < e.day).count());
    bad("things that happened to the unborn", s.events.iter().filter(|e| s.all[e.a as usize].born > e.day).count());
    // work
    let mut by: Vec<Vec<usize>> = vec![vec![]; s.all.len()];
    s.spells.iter().enumerate().for_each(|(i, x)| by[x.who as usize].push(i));
    bad("two jobs at once", by.iter().filter(|l| l.windows(2).any(|w| s.spells[w[1]].from < s.spells[w[0]].to)).count());
    bad("work that ends before it begins", s.spells.iter().filter(|x| x.to < x.from).count());
    bad("who worked as a child or after death", s.spells.iter().filter(|x| { let p = &s.all[x.who as usize]; old(p, x.from) < 14.9 || x.from > p.died || x.to > p.died && p.died != ALIVE }).count());
    bad("businesses that do not know who works there", s.firms.iter().filter(|f| f.to == ALIVE && f.staff.iter().any(|p| s.firms.get(s.all[*p as usize].job as usize).is_none_or(|g| !std::ptr::eq(g, *f)) || s.all[*p as usize].died != ALIVE)).count());
    bad("businesses nobody leads", s.firms.iter().filter(|f| f.to == ALIVE && (f.owner == NONE || !f.staff.contains(&f.owner))).count());
    bad("work before or after the business was there", s.spells.iter().filter(|x| { let f = &s.firms[x.firm as usize]; x.from < f.from || x.from > f.to || x.to > f.to && f.to != ALIVE }).count());
    if let Some(l) = laid {
        let all = l.today(s);
        let streets: Vec<_> = l.plans.iter().flat_map(|p| p.streets.iter().copied()).collect();
        town::faults(s.land, &all, &streets, &l.roads).into_iter().for_each(|w| wrong_places.push(w));
        let long = |k: u32| l.roads.iter().filter(|r| r.kind & k != 0).map(|r| far(r.a, r.b)).fold((0, 0.0f32), |s, d| (s.0 + 1, s.1.max(d)));
        o += &format!("{} buildings stand; {} pieces of street, {:.0} km; {} of path, {:.0} km; bridges {:?}, ferries {:?} (how many, the longest); the widest place {:.0} m\n", all.len(), streets.len(), streets.iter().map(|s| far(s.0, s.1)).sum::<f32>() / 1000.0, l.roads.len(), l.roads.iter().map(|r| far(r.a, r.b)).sum::<f32>() / 1000.0, long(roads::BRIDGE), long(roads::FERRY), l.plans.iter().map(|p| p.wide).fold(0.0, f32::max));
    }
    s.plan_wrong(s.now() + YEAR).into_iter().for_each(|(w, n)| bad(w, n));
    s.lives_wrong().into_iter().for_each(|(w, n)| bad(w, n));
    s.homes_wrong().into_iter().for_each(|(w, n)| bad(w, n));
    // sickness
    let mut first: std::collections::HashMap<(u32, u16), usize> = std::collections::HashMap::new();
    let mut odd = 0;
    for (i, c) in s.cases.iter().enumerate() {
        first.insert((c.who, c.strain), i);
        if c.by != NONE && !first.get(&(c.by, c.strain)).is_some_and(|b| { let b = &s.cases[*b]; (b.shows - 1..=b.ends).contains(&c.day) }) {
            odd += 1;
        }
    }
    bad("caught it from somebody who did not have it", odd);
    bad("ill after death", s.cases.iter().filter(|c| s.all[c.who as usize].died < c.day).count());
    bad("died of it, and did not", s.cases.iter().filter(|c| c.dies && c.ends < today && s.all[c.who as usize].died != c.ends).count());
    o += &format!("{} people ever, {} alive, {} homes ever, {} lived in, {} places ever, {} lived in, {} events, {} paths\n", s.all.len(), s.living.len(), s.homes.len(), s.homes.iter().filter(|h| h.to == ALIVE && !h.who.is_empty()).count(), s.places.len(), s.places.iter().filter(|p| p.to == ALIVE).count(), s.events.len(), s.links.len());
    for c in s.counts.iter().enumerate().filter(|c| c.0 % 25 == 24 || c.0 == 0) {
        let y = c.0 as i32 * YEAR;
        let grown: Vec<f32> = s.all.iter().filter(|p| p.died != ALIVE && (y - 12 * YEAR..y + 13 * YEAR).contains(&p.died)).map(|p| old(p, p.died)).collect();
        let mean = |l: &[f32]| l.iter().sum::<f32>() / l.len().max(1) as f32;
        let past: Vec<f32> = grown.iter().copied().filter(|a| *a >= 20.0).collect();
        let mothers: Vec<f32> = s.all.iter().filter(|p| p.woman && p.born > y - 60 * YEAR && p.born <= y - 45 * YEAR && p.died > p.born + 45 * YEAR).map(|p| p.kids.len() as f32).collect();
        o += &format!("year {:3}: {:6} people {:4} places {:5} born {:5} died | age at death {:4.1}, past 20: {:4.1} | {:3.1} children\n", c.0 + 1, c.1[0], c.1[1], c.1[2], c.1[3], mean(&grown), mean(&past), mean(&mothers));
    }
    for (r, g) in s.regions.iter().enumerate() {
        let mut l: Vec<&Place> = s.places.iter().filter(|p| p.region == r && p.to == ALIVE).collect();
        l.sort_by_key(|p| std::cmp::Reverse(p.pop));
        let mid = l.get(l.len() / 2).map_or(0, |p| p.pop);
        o += &format!("region {r} at {:.0} {:.0} km: {} people in {} places: {} ... middle {mid}, smallest {}; {:.0} km2 of fields\n", g.at.0 / 1000.0, g.at.1 / 1000.0, g.pop, l.len(), l.iter().take(5).map(|p| format!("{} {}", p.name, p.pop)).collect::<Vec<_>>().join(", "), l.last().map_or(0, |p| p.pop), l.iter().map(|p| p.food).sum::<f32>());
    }
    let up_to = |l: &[i32]| l.iter().copied().filter(|y| *y < s.year).chain([s.year]).collect::<Vec<i32>>();
    let city = s.city();
    o += &format!("{} was home to {}; the railway came in {}, the university in {}, the motorway in {} (0: never)\n", s.places[city].name, up_to(&[26, 51, 76, 101, 126, 151, 176, 201, 226, 251, 276, 299, 324, 349]).into_iter().map(|y| format!("{} in {}", s.pops[y as usize - 1][city], y + FIRST - 1)).collect::<Vec<_>>().join(", "), said(s.ways.rail), said(s.ways.study), said(s.ways.fast));
    o += &format!("the city: {}\n", crate::city::draw::says(&s.plan_of(today)));
    let grown = |d: i32| s.all.iter().filter(|p| p.born <= d && p.died > d && (16.0..67.0).contains(&old(p, d))).count();
    for y in up_to(&[5, 50, 100, 150, 200, 250, 299, 349]) {
        let d = y * YEAR - 1;
        let mut n = [0usize; K];
        s.spells.iter().filter(|x| x.from <= d && x.to > d).for_each(|x| n[s.firms[x.firm as usize].kind as usize] += 1);
        let all: usize = n.iter().sum();
        let open = s.firms.iter().filter(|f| f.from <= d && f.to > d).count();
        o += &format!("year {y:3}: {:2.0} % of those between 16 and 67 work, {open} businesses, {:.1} each |{}\n", all as f32 / grown(d).max(1) as f32 * 100.0, all as f32 / open.max(1) as f32, (0..K).filter(|k| n[*k] > 0).map(|k| format!(" {} {:.1}", trades::TRADES[k].name[1], n[k] as f32 / all as f32 * 100.0)).collect::<Vec<_>>().join(","));
    }
    let shut = |e: Ended| s.firms.iter().filter(|f| f.end == e).count();
    let mut large: Vec<usize> = (0..s.firms.len()).filter(|f| s.firms[*f].to == ALIVE).collect();
    large.sort_by_key(|f| std::cmp::Reverse(s.firms[*f].staff.len()));
    o += &format!("{} businesses ever, {} went broke, {} had nobody to go on, {} were left; {} times somebody took over; the largest: {}\n", s.firms.len(), shut(Ended::Broke), shut(Ended::NoHeir), shut(Ended::Empty), s.spells.iter().filter(|x| x.why == Why::Rose).count(), large.iter().take(8).map(|f| format!("{} ({}) {}", s.firm(*f as u32), s.places[s.firms[*f].place as usize].name, s.firms[*f].staff.len())).collect::<Vec<_>>().join(", "));
    let dear = |q: f32| { let mut l: Vec<f32> = s.places.iter().filter(|p| p.to == ALIVE).flat_map(|p| p.market.price).collect(); l.sort_by(f32::total_cmp); l[((l.len() - 1) as f32 * q) as usize] };
    o += &format!("prices: a tenth below {:.2}, the middle {:.2}, a tenth above {:.2}; wealth {:?}\n", dear(0.1), dear(0.5), dear(0.9), s.regions.iter().map(|r| (r.wealth * 100.0).round() / 100.0).collect::<Vec<_>>());
    o += &format!("{} cases of sickness, {} times something went round:\n", s.cases.len(), s.strains.len());
    for (g, q) in GERMS.iter().enumerate() {
        let l: Vec<&Strain> = s.strains.iter().filter(|x| x.germ as usize == g).collect();
        let big = l.iter().filter(|x| x.told).count();
        let share: Vec<String> = l.iter().filter(|x| x.told).map(|x| { let y = (x.from / YEAR) as usize; format!("{}:{:.0}%/{:.1}%{}", y + 1, x.cases as f32 / s.counts[y][0] as f32 * 100.0, x.dead as f32 / x.cases as f32 * 100.0, if (x.till - x.from) > 500 { "!" } else { "" }) }).collect();
        o += &format!("  {:18} {:3} times, {big:3} large; year:ill/died of them {}\n", q.name, l.len(), share.join(" "));
    }
    let mut sizes = [0; 9];
    s.homes.iter().filter(|h| !h.who.is_empty()).for_each(|h| sizes[h.who.len().min(8)] += 1);
    o += &format!("homes of 1..8 and more: {:?}; {} news\n", &sizes[1..], s.news.len());
    wrong.extend(wrong_places);
    o += &s.homes_report();
    o += &s.ledger_report();
    o += &s.firms_report();
    o += &s.ways_report();
    o += &s.jobs_report();
    o += &if wrong.is_empty() { "everything fits together".into() } else { format!("WRONG: {}", wrong.join("; ")) };
    o
}
