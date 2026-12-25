// Reads people.bin and tells what is in it: pages about a person, a place, a business, a sickness or the whole world, made of words and of links to
// other pages. The map in the game shows them (src/atlas.rs); `worldsim tell` prints them.
use super::ills::{From as Origin, GERMS};
use super::trades::{called, K, TRADES, W, WARES};
use super::work::{End as Ended, Why};
use super::roads::Road;
use super::town::{firm_size, home_size};
use super::*;

#[path = "folk.rs"]
pub mod folk;

#[path = "past.rs"]
pub mod past;

#[path = "page.rs"]
pub mod page;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To { World, Work, Ills, Place(u32), Person(u32), Firm(u32), Strain(u32), Home(u32) }
pub enum Bit { Say(String), Link(String, To) }
pub struct Line {
    pub when: String,
    pub day: i32, // NEVER: not at any one time
    pub bits: Vec<Bit>,
}
pub struct Page {
    pub title: String,
    pub kind: &'static str,
    pub lead: Vec<Bit>,
    pub parts: Vec<(String, Vec<Line>)>,
}
pub const NEVER: i32 = i32::MIN;
pub struct Place {
    pub name: String,
    pub at: (f32, f32),
    pub region: u32,
    pub from: i32,
    pub to: i32,
    pub mother: u32,
    pub founder: u32,
    pub pop: u32,
    pub peak: u32,
    pub food: f32,
    pub wide: f32,
}
pub struct News {
    pub year: i32,
    pub weight: f32,
    pub place: u32,
    pub who: u32,
    pub text: String,
}
pub struct Strain {
    pub germ: usize,
    pub from: i32,
    pub till: i32,
    pub first: u32,
    pub place: u32,
    pub cases: u32,
    pub dead: u32,
    pub peak: u32,
    pub seen: Vec<(u32, i32, u32)>, // the places it came to, when, and from which
}
#[derive(Clone, Copy)]
pub struct Ill {
    pub who: u32,
    pub by: u32,
    pub day: i32,
    pub shows: i32,
    pub ends: i32,
    pub strain: u32,
    pub how: u32,
    pub dies: bool,
    pub place: u32,
}
// where something stands, which way it faces, from and until when
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub place: u32,
    pub at: (f32, f32),
    pub way: f32,
    pub half: (f32, f32), // along its front, and deep
    pub from: i32,
    pub to: i32,
}
// somebody's time at a business
#[derive(Clone, Copy)]
struct Job {
    who: u32,
    firm: u32,
    boss: bool,
    from: i32,
    to: i32,
    why: u32,
}
// lists of numbers that belong to one thing each, one list behind the other
struct Index {
    from: Vec<u32>,
    all: Vec<u32>,
}
impl Index {
    fn new(n: usize, go: &dyn Fn(&mut dyn FnMut(u32, u32))) -> Index {
        let mut from = vec![0u32; n + 1];
        go(&mut |k, _| if k != NONE { from[k as usize + 1] += 1 });
        (0..n).for_each(|i| from[i + 1] += from[i]);
        let (mut at, mut all) = (from.clone(), vec![0; from[n] as usize]);
        go(&mut |k, v| if k != NONE {
            let a = &mut at[k as usize];
            all[*a as usize] = v;
            *a += 1;
        });
        Index { from, all }
    }
    fn of(&self, k: u32) -> &[u32] {
        &self.all[self.from[k as usize] as usize..self.from[k as usize + 1] as usize]
    }
}
// words that stand among the numbers
fn letters(d: &[u32]) -> Vec<u8> {
    d.iter().flat_map(|x| x.to_le_bytes()).collect()
}
// where the columns of each kind begin
pub(super) struct At { person: usize, home: usize, event: usize, link: usize, cell: usize, firm: usize, job: usize, case: usize, street: usize, pop: usize, hit: usize, market: usize, deal: usize, pub(super) flat: usize, pub(super) desk: usize, pub(super) house: usize }
pub struct Book {
    pub today: i32, // the first day that has not been yet
    pub nr: usize,  // no other book that was read since the program began has it
    pub years: i32, // so many have begun
    sizes: HashMap<u32, u32>, // for how many people a business was built, where more have worked there since
    pub(super) d: Vec<u32>,
    pub(super) at: At,
    pub houses: usize, // that ever stood in the city (street.rs)
    pub(super) named: Vec<String>, // its streets
    pub seed: u32,
    pub rooms: u32, // how the rooms of its homes are planned (the game's houses.rs). Worlds made before there was more than one plan: 1
    pub roads: Vec<Road>,
    pub people: usize,
    pub homes: usize,
    events: usize,
    pub links: usize,
    pub firms: usize,
    jobs: usize,
    pub cases: usize,
    pub streets: usize,
    pub places: Vec<Place>,
    pub news: Vec<News>,
    pub counts: Vec<[u32; 4]>,
    pub strains: Vec<Strain>,
    folks: Vec<[Vec<String>; 3]>,
    kids: Index,
    happened: Index,
    worked: Index,   // of a person: their jobs
    staffed: Index,  // of a business: the same
    sick: Index,     // of a person: their cases
    outbreak: Index, // of a strain: its cases
    lives: Index,    // of a home: who is there today
    built: Index,    // of a place: its homes
    trades: Index,   // of a place: its businesses
    pub past: Option<past::Past>, // what they went through; worlds of before have none
    pub deals: usize,
    pub ahead: super::ahead::Ahead, // what this day brings: for the game to show, not to be told
    owned: Index,  // of a person: the houses that are theirs
    dealt: Index,  // of a house: how it changed hands and was let
    dealer: Index, // of a person: what they bought, were left and rented
}
// how a house stands: whose it is (NONE: the parish's), the rent of a year and what it is worth, in crowns, and since when nobody lives in it
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Held { pub owner: u32, pub rent: f32, pub worth: f32, pub empty: Option<i32> }
const OLD: i32 = 70; // from then on the neighbours build for one
pub const CROWNS: f32 = 6000.0; // what one earns in a year
// nobody says 8,317
pub fn crowns(n: f32) -> String {
    let to = if n < 100.0 { 1.0 } else if n < 1000.0 { 10.0 } else { 100.0 };
    let n = (n / to).round() * to;
    format!("{} {}", thousands(n as usize), one(n as usize, "crown", "crowns"))
}

const CAUSE: [&str; 13] = ["", "in infancy", "of a fever", "in an accident", "in childbirth", "by drowning", "of a weak heart", "of old age", "of it", "of hunger", "in a fire", "in the flood", "at the hands of a stranger"];
const ORDER: [&str; 12] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth"];
const TRAIT: [[&str; 2]; 5] = [["careful", "bold"], ["cool", "warm-hearted"], ["easy-going", "hard-working"], ["set in their ways", "curious"], ["even-tempered", "hot-tempered"]];
const MONTHS: [(&str, i32); 12] = [("January", 31), ("February", 28), ("March", 31), ("April", 30), ("May", 31), ("June", 30), ("July", 31), ("August", 31), ("September", 30), ("October", 31), ("November", 30), ("December", 31)];

pub fn year(day: i32) -> i32 {
    day.div_euclid(YEAR) + 1
}
// the year as people say it: 1727 is when the first of them came
pub fn ad(day: i32) -> i32 {
    year(day) + FIRST - 1
}
pub fn date(day: i32) -> String {
    format!("{} {}", day_of(day), ad(day))
}
// without the year
pub fn day_of(day: i32) -> String {
    let mut k = day.rem_euclid(YEAR);
    for (m, n) in MONTHS {
        if k < n {
            return format!("{} {m}", k + 1);
        }
        k -= n;
    }
    String::new()
}
// how whoever was not born here came: at first over the sea, then by train
fn came(day: i32) -> &'static str {
    match ad(day) { ..=1850 => "Comes over the sea to ", 1851..=1959 => "Comes by train from far away to ", _ => "Comes from far away to " }
}
fn when(day: i32) -> String {
    ad(day).to_string()
}
pub fn count(n: usize, a: &str, b: &str) -> String {
    format!("{} {}", thousands(n), one(n, a, b))
}
fn s(t: impl Into<String>) -> Bit {
    Bit::Say(t.into())
}
fn line(day: i32, bits: Vec<Bit>) -> Line {
    Line { when: if day == NEVER { String::new() } else { when(day) }, day, bits }
}
pub fn upper(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
// "a" or "an"
fn an(t: &str) -> String {
    format!("{} {t}", if "aeiou".contains(t.chars().next().unwrap_or('x')) { "an" } else { "a" })
}

// the year in which the game begins in the world of this folder, whether the rest of the file can still be read or not
pub fn year_of(dir: &Path) -> Option<i32> {
    use std::io::Read;
    let mut b = [0; 12];
    std::fs::File::open(dir.join("people.bin")).ok()?.read_exact(&mut b).ok()?;
    let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    // (before the fifth form the years had no numbers people know)
    (n(0) & 0xff_ffff == MAGIC & 0xff_ffff && b[3] >= b'5').then(|| FIRST + n(8) as i32)
}
impl Book {
    pub fn read(dir: &Path) -> Option<Book> {
        let numbers = |name: &str| std::fs::read(dir.join(name)).ok().map(|b| b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<u32>>());
        Book::of(numbers("people.bin")?, numbers("lives.bin"))
    }
    pub(super) fn of(d: Vec<u32>, went: Option<Vec<u32>>) -> Option<Book> {
        if d.len() < 16 || d[0] != MAGIC || d[2] == 0 || d[14] != W as u32 {
            return None;
        }
        let n = |i: usize| d[i] as usize;
        let (people, homes, many, events, links, cells, words, firms, jobs, cases, streets) = (n(3), n(4), n(5), n(6), n(7), n(8), n(9), n(10), n(11), n(12), n(13));
        let v: serde_json::Value = serde_json::from_slice(&letters(d.get(16..16 + words / 4)?)).ok()?;
        let years = d[2] as i32;
        let (deals, houses) = (v["deals"].as_u64()? as usize, v["houses"].as_u64()? as usize);
        let named = v["streets"].as_array()?.iter().map(|s| s.as_str().unwrap_or("").to_string()).collect();
        let half = many.div_ceil(2) * years as usize;
        let mut next = 16 + words / 4;
        let mut take = |n: usize| { next += n; next - n };
        let at = At { person: take(11 * people), home: take(9 * homes), event: take(5 * events), link: take(5 * links), cell: take(cells), firm: take(9 * firms), job: take(4 * jobs), case: take(4 * cases), street: take(4 * streets), pop: take(half), hit: take(half), market: take(many * 5 * W), deal: take(4 * deals) , flat: take(2 * homes), desk: take(2 * firms), house: take(super::street::COLS * houses) };
        let paths = *d.get(next)? as usize;
        if d.len() != next + 1 + paths * 7 {
            return None;
        }
        let f = f32::from_bits;
        let roads = d[next + 1..].chunks_exact(7).map(|r| Road { a: (f(r[0]), f(r[1])), b: (f(r[2]), f(r[3])), from: r[4] as i32, load: f(r[5]), kind: r[6] }).collect();
        let num = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0) as f32;
        let id = |v: &serde_json::Value| v.as_i64().filter(|x| *x >= 0).map_or(NONE, |x| x as u32);
        let day = |v: &serde_json::Value| v.as_i64().map_or(ALIVE, |x| x as i32);
        let text = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
        let places: Vec<Place> = v["places"].as_array()?.iter().map(|q| Place {
            name: text(&q["name"]),
            at: (num(&q["x"]), num(&q["y"])),
            region: id(&q["region"]),
            from: day(&q["from"]),
            to: day(&q["to"]),
            mother: id(&q["mother"]),
            founder: id(&q["founder"]),
            pop: id(&q["pop"]),
            peak: id(&q["peak"]),
            food: num(&q["food"]),
            wide: num(&q["wide"]),
        }).collect();
        let news = v["news"].as_array()?.iter().map(|q| News { year: day(&q[0]), weight: num(&q[1]), place: id(&q[2]), who: id(&q[3]), text: text(&q[4]) }).collect();
        let counts = v["counts"].as_array()?.iter().map(|q| [0, 1, 2, 3].map(|k| id(&q[k]))).collect();
        let strains: Vec<Strain> = v["strains"].as_array()?.iter().map(|q| Strain {
            germ: id(&q["germ"]) as usize,
            from: day(&q["from"]),
            till: day(&q["till"]),
            first: id(&q["first"]),
            place: id(&q["place"]),
            cases: id(&q["cases"]),
            dead: id(&q["dead"]),
            peak: id(&q["peak"]),
            seen: q["seen"].as_array().map_or(vec![], |l| l.iter().map(|w| (id(&w[0]), day(&w[1]), id(&w[2]))).collect()),
        }).collect();
        let folks = v["folks"].as_array()?.iter().map(|q| ["women", "men", "families"].map(|k| q[k].as_str().unwrap_or("").split(' ').map(String::from).collect())).collect();
        // an index over a column: what the number in it belongs to
        let of = |n: usize, start: usize, rows: usize, col: usize, mask: u32| Index::new(n, &|put| (0..rows).for_each(|k| { let x = d[start + col * rows + k]; put(if x == NONE { NONE } else { x & mask }, k as u32) }));
        let kids = Index::new(people, &|put| (0..people).for_each(|k| {
            put(d[at.person + 3 * people + k], k as u32);
            put(d[at.person + 4 * people + k], k as u32);
        }));
        let happened = Index::new(people, &|put| (0..events).for_each(|k| {
            put(d[at.event + 3 * events + k], k as u32);
            if d[at.event + events + k] == Kind::Wed as u32 {
                put(d[at.event + 4 * events + k], k as u32);
            }
        }));
        let outbreak = Index::new(strains.len(), &|put| (0..cases).for_each(|k| put(d[at.case + 2 * cases + k] >> 17 & 16383, k as u32)));
        let lives = Index::new(homes, &|put| (0..people).filter(|k| d[at.person + 2 * people + k] as i32 == ALIVE).for_each(|k| put(d[at.person + 6 * people + k], k as u32)));
        let worked = of(people, at.job, jobs, 0, NONE);
        let staffed = of(firms, at.job, jobs, 1, NONE >> 1);
        let sick = of(people, at.case, cases, 0, NONE);
        let built = of(many, at.home, homes, 0, NONE);
        let trades = of(many, at.firm, firms, 2, NONE);
        let rooms = v["rooms"].as_u64().unwrap_or(1) as u32;
        let owned = of(people, at.home, homes, 5, NONE);
        let dealt = of(homes, at.deal, deals, 1, NONE);
        let dealer = of(people, at.deal, deals, 2, NONE);
        let past = went.and_then(|l| past::Past::of(&l, &d));
        let today = v["today"].as_i64().map_or(years * YEAR, |t| t as i32);
        let sizes = v["built"].as_array().map_or(HashMap::new(), |l| l.iter().map(|b| (id(&b[0]), id(&b[1]))).collect());
        static READ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nr = READ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(Book { houses, named, today, nr, years, sizes, past, seed: d[1], rooms, roads, people, homes, events, links, firms, jobs, cases, streets, at, d, places, news, counts, strains, folks, kids, happened, worked, staffed, sick, outbreak, lives, built, trades, deals, owned, dealt, dealer, ahead: Default::default() })
    }

    // ---- What is in the columns
    fn pe(&self, c: usize, p: u32) -> u32 {
        self.d[self.at.person + c * self.people + p as usize]
    }
    pub fn born(&self, p: u32) -> i32 {
        self.pe(1, p) as i32
    }
    pub fn died(&self, p: u32) -> i32 {
        self.pe(2, p) as i32
    }
    pub fn alive(&self, p: u32) -> bool {
        self.died(p) == ALIVE
    }
    pub fn age(&self, p: u32, day: i32) -> i32 {
        (day - self.born(p)).div_euclid(YEAR)
    }
    fn woman(&self, p: u32) -> bool {
        self.pe(8, p) & 1 == 1
    }
    pub fn home(&self, p: u32) -> u32 {
        self.pe(6, p)
    }
    fn first(&self, p: u32) -> &str {
        &self.folks[(self.pe(8, p) >> 8 & 255) as usize][!self.woman(p) as usize][(self.pe(0, p) & 65535) as usize]
    }
    fn family(&self, f: u32) -> &str {
        &self.folks[(f >> 8) as usize][2][(f & 255) as usize]
    }
    pub fn name(&self, p: u32) -> String {
        format!("{} {}", self.first(p), self.family(self.pe(0, p) >> 16))
    }
    fn parents(&self, p: u32) -> impl Iterator<Item = u32> + '_ {
        [self.pe(3, p), self.pe(4, p)].into_iter().filter(|m| *m != NONE)
    }
    pub(super) fn near(&self, xy: u32, place: u32) -> (f32, f32) {
        let p = self.places.get(place as usize).map_or((0.0, 0.0), |p| p.at); // what is not built yet has none
        (p.0 + (xy & 65535) as u16 as i16 as f32 * 0.25, p.1 + (xy >> 16) as u16 as i16 as f32 * 0.25)
    }
    pub fn held(&self, h: u32) -> Held {
        let c = |k: usize| self.d[self.at.home + k * self.homes + h as usize];
        let money = |x: u32| f32::from_bits(x) * CROWNS;
        Held { owner: c(5), rent: money(c(6)), worth: money(c(7)), empty: Some(c(8) as i32).filter(|d| *d != ALIVE) }
    }
    // the houses that are theirs
    pub fn owns(&self, p: u32) -> impl Iterator<Item = u32> + '_ {
        self.owned.of(p).iter().copied().filter(|h| self.house(*h).to == ALIVE)
    }
    pub(super) fn deals_of(&self, h: u32) -> Vec<Deal> {
        self.dealt.of(h).iter().map(|k| self.deal(*k)).collect()
    }
    fn deal(&self, k: u32) -> Deal {
        let c = |i: usize| self.d[self.at.deal + i * self.deals + k as usize];
        Deal { day: (c(0) & 0xff_ffff) as i32, home: c(1), to: c(2), price: f32::from_bits(c(3)) * CROWNS, how: homes::GOT[(c(0) >> 24) as usize % homes::GOT.len()] }
    }
    pub fn house(&self, h: u32) -> Spot {
        let c = |k: usize| self.d[self.at.home + k * self.homes + h as usize];
        Spot { place: c(0), at: self.near(c(3), c(0)), way: c(4) as f32 / 65536.0 * std::f32::consts::TAU, half: self.room_of(h).map_or(home_size(h), |r| self.part(r)), from: c(1) as i32, to: c(2) as i32 }
    }
    // half as wide and as deep as this part of a house in the city
    fn part(&self, r: super::street::Room) -> (f32, f32) {
        let h = self.stood(r.house).half;
        (h.0 / r.of as f32, h.1)
    }
    fn fi(&self, c: usize, f: u32) -> u32 {
        self.d[self.at.firm + c * self.firms + f as usize]
    }
    pub fn trade(&self, f: u32) -> usize {
        (self.fi(0, f) & 255) as usize
    }
    fn ended(&self, f: u32) -> u32 {
        self.fi(0, f) >> 16
    }
    pub fn shop(&self, f: u32) -> Spot {
        Spot { place: self.fi(2, f), at: self.near(self.fi(7, f), self.fi(2, f)), way: self.fi(8, f) as f32 / 65536.0 * std::f32::consts::TAU, half: self.rooms_of(f).map_or(firm_size(self.size(f)), |r| self.part(r)), from: self.fi(3, f) as i32, to: self.fi(4, f) as i32 }
    }
    // how many worked there at most
    pub fn most(&self, f: u32) -> u32 {
        self.fi(1, f) >> 16
    }
    // and for how many it was built
    pub fn size(&self, f: u32) -> u32 {
        self.sizes.get(&f).copied().unwrap_or(self.most(f))
    }
    pub fn firm(&self, f: u32) -> String {
        called(self.trade(f), (self.fi(0, f) >> 8 & 255) as usize, self.family(self.fi(1, f) & 65535), &self.places[self.fi(2, f) as usize].name, f)
    }
    fn spell(&self, k: u32) -> Job {
        let c = |j: usize| self.d[self.at.job + j * self.jobs + k as usize];
        Job { who: c(0), firm: c(1) & (NONE >> 1), boss: c(1) >> 31 == 1, from: (c(2) & 0xff_ffff) as i32, to: c(3) as i32, why: c(2) >> 24 }
    }
    pub fn case(&self, k: u32) -> Ill {
        let c = |j: usize| self.d[self.at.case + j * self.cases + k as usize];
        let (a, b) = (c(2), c(3));
        let from = self.strains[(a >> 17 & 16383) as usize].from;
        let day = from + ((a as i32 - from) & 0x1_ffff);
        Ill { who: c(0), by: c(1), day, shows: day + (b & 63) as i32, ends: day + (b >> 6 & 255) as i32, strain: a >> 17 & 16383, how: b >> 14 & 15, dies: a >> 31 == 1, place: b >> 18 }
    }
    // the cases that are open on a day
    pub fn ill_on(&self, day: i32) -> impl Iterator<Item = Ill> + '_ {
        let first = |d: i32| {
            let (mut a, mut b) = (0usize, self.cases);
            while a < b {
                let m = (a + b) / 2;
                if self.case(m as u32).day < d { a = m + 1 } else { b = m }
            }
            a
        };
        (first(day - 70)..first(day + 1)).map(|k| self.case(k as u32)).filter(move |c| c.ends > day)
    }
    // from which place to which, since when, how much is carried on it, how many cells it has
    pub fn path(&self, l: usize) -> (u32, u32, i32, f32, usize) {
        let d = &self.d[self.at.link + l * 5..];
        (d[0], d[1], d[2] as i32, f32::from_bits(d[4]), d[3] as usize)
    }
    // the cells of all paths, one behind the other, 1024 across
    pub fn cells(&self) -> &[u32] {
        &self.d[self.at.cell..self.at.firm]
    }
    // a piece of a street: from, to, and since when
    pub fn street(&self, k: usize) -> ((f32, f32), (f32, f32), i32) {
        let d = &self.d[self.at.street + k * 4..];
        (self.near(d[1], d[0]), self.near(d[2], d[0]), d[3] as i32)
    }
    fn yearly(&self, from: usize, year: i32, place: u32) -> u32 {
        if !(1..=self.years).contains(&year) {
            return 0;
        }
        self.d[from + (year as usize - 1) * self.places.len().div_ceil(2) + place as usize / 2] >> (16 * (place % 2)) & 65535
    }
    pub fn pop(&self, year: i32, place: u32) -> u32 {
        self.yearly(self.at.pop, year, place)
    }
    pub fn fell_ill(&self, year: i32, place: u32) -> u32 {
        self.yearly(self.at.hit, year, place)
    }
    // 0 price, 1 wanted, 2 made, 3 sent away, 4 brought
    fn market(&self, place: u32, what: usize, ware: usize) -> f32 {
        f32::from_bits(self.d[self.at.market + (place as usize * 5 + what) * W + ware])
    }
    pub fn staff(&self, f: u32, day: i32) -> Vec<u32> {
        self.staffed.of(f).iter().map(|k| self.spell(*k)).filter(|x| x.from <= day && x.to > day).map(|x| x.who).collect()
    }
    fn job(&self, p: u32, day: i32) -> Option<Job> {
        self.worked.of(p).iter().map(|k| self.spell(*k)).find(|x| x.from <= day && x.to > day)
    }
    // at which business somebody works on a day, and whether they lead it
    pub fn work(&self, p: u32, day: i32) -> Option<(u32, bool)> {
        self.job(p, day).map(|j| (j.firm, j.boss))
    }
    pub fn lives(&self, home: u32) -> &[u32] {
        self.lives.of(home)
    }
    pub fn houses(&self, place: u32) -> &[u32] {
        self.built.of(place)
    }
    pub fn businesses(&self, place: u32) -> &[u32] {
        self.trades.of(place)
    }
    pub fn ill_name(&self, strain: u32) -> &'static str {
        GERMS[self.strains[strain as usize].germ].name
    }
    // for people.html: the names of all businesses, what they are, what somebody was at every one of their jobs, and what the sicknesses are called
    pub fn names(&self) -> String {
        let mut titles: Vec<&str> = vec![];
        let mut known: HashMap<&str, usize> = HashMap::new();
        let job: Vec<usize> = (0..self.jobs as u32).map(|k| {
            let x = self.spell(k);
            let t = self.title_in(x.firm, x.boss, x.who, x.from);
            *known.entry(t).or_insert_with(|| { titles.push(t); titles.len() - 1 })
        }).collect();
        let firms: Vec<String> = (0..self.firms as u32).map(|f| self.firm(f)).collect();
        let what: Vec<String> = (0..self.firms as u32).map(|f| { let t = &TRADES[self.trade(f)]; t.word(&t.name, self.shop(f).to.min(self.today - 1)).to_lowercase() }).collect();
        let ills: Vec<&str> = (0..self.strains.len() as u32).map(|k| self.ill_name(k)).collect();
        serde_json::json!({ "firms": firms, "what": what, "titles": titles, "job": job, "ills": ills, "public": TRADES.iter().map(|t| t.public).collect::<Vec<_>>() }).to_string()
    }
    // all that somebody worked at: the business, from and until when
    pub fn jobs(&self) -> impl Iterator<Item = (u32, i32, i32)> + '_ {
        (0..self.jobs as u32).map(|k| self.spell(k)).filter(|x| x.who != NONE).map(|x| (x.firm, x.from, x.to))
    }
    pub fn works_at(&self, p: u32, day: i32) -> Option<u32> {
        self.job(p, day).map(|j| j.firm)
    }
    pub fn cases_of(&self, strain: u32) -> &[u32] {
        self.outbreak.of(strain)
    }
    // how many have had it until a day, and how many of them have died of it
    pub fn so_far(&self, strain: u32, day: i32) -> (u32, usize) {
        self.cases_of(strain).iter().map(|k| self.case(*k)).take_while(|c| c.day <= day).fold((0, 0), |a, c| (a.0 + 1, a.1 + (c.dies && c.ends <= day) as usize))
    }
    // the home somebody lay ill in. Only the last one of everybody is kept: before that it is one of those that stood there then
    pub fn sick_at(&self, c: &Ill) -> u32 {
        let own = self.home(c.who);
        let fits = |h: u32| { let s = self.house(h); s.place == c.place && s.from <= c.day && s.to > c.day };
        let l = self.houses(c.place);
        if l.is_empty() || fits(own) {
            return own;
        }
        (0..14u32).map(|k| l[hash(self.pe(3, c.who) ^ k.wrapping_mul(0x9e37)) as usize % l.len()]).find(|h| fits(*h)).unwrap_or(l[0])
    }
    // the case somebody caught theirs from
    pub fn sick_before(&self, c: &Ill) -> Option<Ill> {
        self.sick.of(c.by).iter().map(|k| self.case(*k)).find(|x| x.strain == c.strain)
    }
    // the closest ones who are alive
    pub fn kin(&self, p: u32) -> Vec<u32> {
        let mut l: Vec<u32> = self.parents(p).chain(self.partners(p)).chain(self.kids.of(p).iter().copied()).chain(self.parents(p).flat_map(|m| self.kids.of(m).to_vec())).filter(|q| *q != p && self.alive(*q)).collect();
        l.sort();
        l.dedup();
        l
    }
    // whose home it is, and how many live there
    pub fn about_home(&self, h: u32) -> (String, String) {
        let l = self.lives(h);
        let mut names: Vec<&str> = vec![];
        for p in l.iter().filter(|p| self.age(**p, self.today) > 17) {
            let n = self.family(self.pe(0, *p) >> 16);
            if !names.contains(&n) {
                names.push(n);
            }
        }
        if names.is_empty() {
            let worth = self.held(h).worth;
            return match self.to_let(h) {
                Some(true) => ("An empty house".into(), format!("to let, for about {} a month", crowns(worth * super::homes::RENT / 12.0))),
                Some(false) => ("An empty house".into(), format!("for sale, for about {}", crowns(worth))),
                None => ("An empty house".into(), "it belongs to nobody".into()),
            };
        }
        (names[..names.len().min(2)].join(" and "), count(l.len(), "person lives here", "people live here"))
    }
    // what the owner of an empty house wants: whoever has two more that are lived in lets it, others would sell. None: it has no owner
    pub fn to_let(&self, h: u32) -> Option<bool> {
        let owner = self.held(h).owner;
        (owner != NONE).then(|| self.owns(owner).filter(|x| *x != h && !self.lives(*x).is_empty()).nth(1).is_some())
    }
    // where something is on the map, and how far one sees around it
    pub fn spot(&self, to: To) -> Option<((f32, f32), f32)> {
        Some(match to {
            To::World | To::Work | To::Ills => return None,
            To::Place(p) => (self.places[p as usize].at, (self.places[p as usize].wide * 3.2).max(1200.0)),
            To::Person(p) => (self.house(self.home(p)).at, 700.0),
            To::Firm(f) => (self.shop(f).at, 900.0),
            To::Home(h) => (self.house(h).at, 700.0),
            To::Strain(x) => (self.places[self.strains[x as usize].place as usize].at, 60_000.0),
        })
    }

    // ---- Words
    fn who(&self, p: u32) -> Bit {
        Bit::Link(self.name(p), To::Person(p))
    }
    fn place(&self, p: u32) -> Bit {
        if p == NONE { s("far away") } else { Bit::Link(self.places[p as usize].name.clone(), To::Place(p)) }
    }
    fn at_work(&self, f: u32) -> Bit {
        Bit::Link(self.firm(f), To::Firm(f))
    }
    fn list(&self, l: &[u32], f: &dyn Fn(u32) -> Bit) -> Vec<Bit> {
        let mut o = vec![];
        for (i, p) in l.iter().enumerate() {
            if i > 0 {
                o.push(s(if i + 1 == l.len() { " and " } else { ", " }));
            }
            o.push(f(*p));
        }
        o
    }
    fn nature(&self, p: u32) -> String {
        let mut l: Vec<(f32, &str)> = TRAIT.iter().enumerate().map(|(i, t)| {
            let v = (self.pe(9, p) >> (i * 5) & 31) as f32 - 15.5;
            (v.abs(), t[(v > 0.0) as usize])
        }).filter(|t| t.0 > 4.5).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        let l: Vec<String> = l.iter().map(|t| format!("{}{}", if t.0 > 9.0 { "very " } else { "" }, t.1)).collect();
        // said of one person, with "He" or "She" before it
        let l: Vec<String> = l.into_iter().map(|t| t.replace("their ways", if self.woman(p) { "her ways" } else { "his ways" })).collect();
        match l.len() {
            0 => "of an ordinary nature".into(),
            1 => l[0].clone(),
            n => format!("{} and {}", l[..n - 1].join(", "), l[n - 1]),
        }
    }
    fn children(&self, p: u32) -> Vec<u32> {
        let mut l = self.kids.of(p).to_vec();
        l.sort_by_key(|k| self.born(*k));
        l
    }
    // what b is to a
    fn related(&self, a: u32, b: u32) -> &'static str {
        let w = self.woman(b);
        let is = |x: &'static str, y: &'static str| if w { x } else { y };
        let share = |x: u32, y: u32| self.parents(x).any(|m| self.parents(y).any(|n| n == m));
        if self.parents(a).any(|m| m == b) {
            is("mother", "father")
        } else if self.parents(b).any(|m| m == a) {
            is("daughter", "son")
        } else if share(a, b) {
            is("sister", "brother")
        } else if self.partners(a).contains(&b) {
            is("wife", "husband")
        } else if self.parents(a).any(|m| self.parents(m).any(|g| g == b)) {
            is("grandmother", "grandfather")
        } else if self.parents(b).any(|m| self.parents(m).any(|g| g == a)) {
            is("granddaughter", "grandson")
        } else if self.parents(a).any(|m| share(m, b)) {
            is("aunt", "uncle")
        } else {
            ""
        }
    }
    // what somebody has in their purse, in years' pay, just as the books have it
    pub fn purse(&self, p: u32) -> f32 {
        f32::from_bits(self.pe(10, p))
    }
    // what happened: the day, what, where, to whom, with whom
    fn event(&self, e: u32) -> (i32, u32, u32, u32, u32) {
        let c = |k: usize| self.d[self.at.event + k * self.events + e as usize];
        (c(0) as i32, c(1), c(2), c(3), c(4))
    }
    // who married on a day that has been
    #[cfg(test)]
    pub fn wed_on(&self, day: i32) -> Vec<(u32, u32)> {
        // (they lie in order)
        let c = &self.d[self.at.event..self.at.event + self.events];
        let from = c.partition_point(|d| (*d as i32) < day);
        (from..self.events).map(|e| self.event(e as u32)).take_while(|e| e.0 == day).filter(|e| e.1 == Kind::Wed as u32).map(|e| (e.3, e.4)).collect()
    }
    fn partners(&self, p: u32) -> Vec<u32> {
        self.happened.of(p).iter().map(|e| self.event(*e)).filter(|e| e.1 == Kind::Wed as u32).map(|e| if e.3 == p { e.4 } else { e.3 }).collect()
    }
    fn dies(&self, p: u32) -> String {
        let c = CAUSE[(self.pe(8, p) >> 4 & 15) as usize % 13];
        if let Some(how) = self.killed(p) {
            return how.into();
        }
        if c != "of it" {
            return c.into();
        }
        self.sick.of(p).last().map_or("of a sickness".into(), |k| format!("of the {}", self.ill_name(self.case(*k).strain)))
    }
    fn life(&self, p: u32) -> Vec<Line> {
        let (he, his, him) = if self.woman(p) { ("She", "Her", "her") } else { ("He", "His", "him") };
        let end = if self.alive(p) { self.today } else { self.died(p) };
        let mut o: Vec<(i32, i32, Vec<Bit>)> = vec![];
        let mine = self.children(p);
        let (mother, from) = (self.pe(3, p), self.pe(7, p));
        if mother == NONE {
            o.push((self.born(p), 0, vec![s(if ad(self.born(p)) < 1800 { "Born over the sea." } else { "Born far away." })]));
        } else {
            let l = self.children(mother);
            let k = l.iter().position(|q| *q == p).unwrap_or(0);
            let nth = if l.len() == 1 { "only".into() } else { ORDER.get(k).map_or(format!("{}th", k + 1), |t| t.to_string()) };
            o.push((self.born(p), 0, vec![s(if from == NONE { "Born " } else { "Born in " }), self.place(from), s(format!(", the {nth} child of ")), self.who(mother), s(" and "), self.who(self.pe(4, p)), s(".")]));
        }
        for e in self.happened.of(p) {
            let (d, kind, t, a, b) = self.event(*e);
            let b = if a == p { b } else { a };
            if kind == Kind::Wed as u32 {
                o.push((d, 1, vec![s("Marries "), self.who(b), s(format!(", {}. {he} is {}.", self.age(b, d), self.age(p, d)))]));
                if self.died(b) <= end {
                    let n = self.age(b, self.died(b)) - self.age(b, d);
                    o.push((self.died(b), 2, vec![s(format!("{} dies {}. They were married for {}.", self.first(b), self.dies(b), if n < 1 { "less than a year".into() } else { count(n as usize, "year", "years") }))]));
                }
            } else if kind == Kind::Move as u32 {
                let q = &self.places[t as usize];
                if q.founder != p || q.from != d {
                    o.push((d, 1, vec![s(if self.age(p, d) < 18 { "Moves with the family to " } else { "Moves to " }), self.place(t), s(".")]));
                }
            } else if kind == Kind::Found as u32 {
                o.push((d, 2, vec![s("Leads the first people to a new place and founds "), self.place(t), s(".")]));
            } else if kind == Kind::Taken as u32 {
                let r = self.related(p, b);
                let r = if r.is_empty() { "a neighbour".into() } else { format!("{} {r}", his.to_lowercase()) };
                o.push((d, 3, vec![s("Is left without parents. "), self.who(b), s(format!(", {r}, takes {him} in, in ")), self.place(t), s(".")]));
            } else if kind == Kind::Came as u32 {
                let a = self.age(p, d);
                o.push((d, 1, vec![s(came(d)), self.place(t), s(if a < 1 { ", still a baby.".into() } else { format!(", {} old.", count(a as usize, "year", "years")) })]));
            } else if kind == Kind::End as u32 {
                o.push((d, 2, vec![s("Is among the last to leave "), self.place(t), s(".")]));
            }
        }
        for k in &mine {
            let what = if self.woman(*k) { "daughter" } else { "son" };
            o.push((self.born(*k), 1, vec![s(format!("{his} {what} ")), self.who(*k), s(" is born.")]));
            if self.died(*k) <= end {
                let a = self.age(*k, self.died(*k));
                let a = if a < 1 { String::new() } else { format!(", {} old", count(a as usize, "year", "years")) };
                o.push((self.died(*k), 2, vec![s(format!("{his} {what} {} dies {}{a}.", self.first(*k), self.dies(*k)))]));
            }
        }
        for m in self.parents(p) {
            if self.died(m) <= end && self.died(m) > self.born(p) {
                o.push((self.died(m), 2, vec![s(format!("{his} {} {} dies {}.", if self.woman(m) { "mother" } else { "father" }, self.first(m), self.dies(m)))]));
            }
        }
        // work
        let l: Vec<Job> = self.worked.of(p).iter().map(|k| self.spell(*k)).collect();
        for (i, x) in l.iter().enumerate() {
            let t = &TRADES[self.trade(x.firm)];
            let rose = i > 0 && l[i - 1].firm == x.firm && l[i - 1].why == Why::Rose as u32;
            let title = an(self.title_in(x.firm, x.boss, p, x.from));
            let at = self.shop(x.firm);
            let town = &self.places[at.place as usize].name;
            o.push((x.from, 4, if x.boss && self.fi(6, x.firm) == p && at.from == x.from {
                vec![s(if t.public { "Is the first to lead " } else { "Opens " }), self.at_work(x.firm), s(" in "), self.place(at.place), s(format!(", as {title}."))]
            } else if x.boss {
                vec![s(if t.public { "Is chosen to lead " } else { "Takes over " }), self.at_work(x.firm), s(if rose { ".".into() } else { format!(" in {town}.") })]
            } else {
                let grew = i > 0 && l[i - 1].firm == x.firm && l[i - 1].why == Why::Grew as u32;
                vec![s(format!("{} as {title} at ", if grew { "Has learnt enough, and goes on" } else { "Starts" })), self.at_work(x.firm), s(format!(" in {town}."))]
            }));
            if x.to == ALIVE || x.to > end {
                continue;
            }
            let broke = self.ended(x.firm) == Ended::Broke as u32;
            let t = match x.why {
                w if w == Why::Old as u32 => "Is too old to work any longer.",
                w if w == Why::Child as u32 => "Stays at home for the children.",
                w if w == Why::LetGo as u32 => "Is let go: there is not enough work.",
                w if w == Why::Sacked as u32 => "Is sent away.",
                w if w == Why::Quit as u32 => "Gives up the work.",
                w if w == Why::Afraid as u32 => "Gives up the work, for fear of what it can do.",
                w if w == Why::Hurt as u32 => "Cannot do the work any longer.",
                w if w == Why::Closed as u32 && x.boss && broke => "Cannot pay the debts any more and closes the business.",
                w if w == Why::Closed as u32 && broke => "Loses the work: the business cannot pay its debts.",
                w if w == Why::Closed as u32 => "The business closes.",
                _ => continue,
            };
            o.push((x.to, 3, vec![s(t)]));
        }
        // houses
        let all: Vec<Deal> = self.dealer.of(p).iter().map(|k| self.deal(*k)).collect();
        for d in &all {
            let at = self.house(d.home).place;
            let left: Vec<u32> = all.iter().filter(|x| x.day == d.day && x.how == Got::Left && d.how == Got::Left).map(|x| x.home).collect();
            if left.first().is_some_and(|h| *h != d.home) {
                continue; // all that is left them on one day is told at once
            }
            let a_house = Bit::Link("a house".into(), To::Home(d.home));
            // a house in the city has many homes
            let same: Vec<u32> = all.iter().filter(|x| x.day == d.day && matches!(x.how, Got::Built | Got::Raised) && x.how == d.how).map(|x| x.home).collect();
            if same.len() > 1 {
                if same[0] == d.home {
                    let much: f32 = all.iter().filter(|x| same.contains(&x.home) && x.day == d.day && x.how == d.how).map(|x| x.price).sum();
                    let what = Bit::Link(count(same.len(), "new home", "new homes"), To::Home(d.home));
                    o.push((d.day, 3, if d.how == Got::Raised { vec![s("Builds a house with "), what, s(" in "), self.place(at), s(format!(" with {} own hands.", his.to_lowercase()))] } else { vec![s("Has "), what, s(" built in "), self.place(at), s(format!(", for {}.", crowns(much)))] }));
                }
                continue;
            }
            let l = match d.how {
                Got::Raised if self.age(p, d.day) >= OLD => vec![s("The neighbours build "), a_house, s(format!(" for {him} in ")), self.place(at), s(".")],
                Got::Raised => vec![s("Builds "), a_house, s(" in "), self.place(at), s(format!(" with {} own hands.", his.to_lowercase()))],
                Got::Built => vec![s("Has "), a_house, s(" built in "), self.place(at), s(format!(", for {}.", crowns(d.price)))],
                Got::Bought => vec![s("Buys "), a_house, s(" in "), self.place(at), s(format!(" for {}.", crowns(d.price)))],
                Got::Left => {
                    let mut l = if left.len() == 1 { vec![s("Is left "), a_house, s(" in "), self.place(at)] } else {
                        let mut n: Vec<(u32, usize)> = vec![];
                        for t in left.iter().map(|h| self.house(*h).place) {
                            match n.iter_mut().find(|x| x.0 == t) { Some(x) => x.1 += 1, None => n.push((t, 1)) }
                        }
                        n.sort_by_key(|x| std::cmp::Reverse(x.1));
                        let mut l = vec![s(format!("Is left {} houses", left.len()))];
                        for (i, (t, k)) in n.iter().enumerate() {
                            l.extend([s(if n.len() == 1 { " in ".into() } else { format!("{}{k} in ", if i == 0 { ", " } else if i + 1 == n.len() { " and " } else { ", " }) }), self.place(*t)]);
                        }
                        if n.len() > 1 { l.push(s(",")) }
                        l
                    };
                    let by = self.dealt.of(d.home).iter().map(|k| self.deal(*k)).take_while(|x| x.day <= d.day).filter(|x| x.how.owns() && x.to != p && x.to != NONE).last();
                    by.into_iter().for_each(|b| l.extend([s(" by "), self.who(b.to)]));
                    l.push(s("."));
                    l
                }
                Got::Given => vec![s("The parish of "), self.place(at), s(format!(" gives {him} ")), a_house, s(" nobody was left.")],
                Got::Out => vec![s("Is put out of "), Bit::Link("the house".into(), To::Home(d.home)), s(format!(", {} behind with the rent.", crowns(d.price)))],
                _ => continue,
            };
            o.push((d.day, 3, l));
        }
        // sickness
        for k in self.sick.of(p) {
            let c = self.case(*k);
            let mut l = vec![s("Has the "), Bit::Link(self.ill_name(c.strain).into(), To::Strain(c.strain))];
            if c.by == NONE {
                l.push(s(match c.how {
                    x if x == Origin::Ship as u32 => ", brought by a ship. Nobody here had it before.",
                    x if x == Origin::Animals as u32 => ", caught from the animals.",
                    x if x == Origin::Water as u32 => ", from bad water.",
                    _ => ", brought back from a journey.",
                }));
            } else {
                let r = self.related(p, c.by);
                l.push(s(if r.is_empty() { ", caught from ".into() } else { format!(", caught from {} {r} ", his.to_lowercase()) }));
                l.push(self.who(c.by));
                l.push(s(match c.how { 1 => " at work.", 2 => " at school.", 4 => ", who came through.", _ => "." }));
            }
            o.push((c.shows.min(end), 5, l));
        }
        if !self.alive(p) {
            let n = mine.iter().filter(|k| self.died(**k) > end).count();
            let a = self.age(p, end);
            let a = if a < 1 { String::new() } else { format!(" at {a}") };
            o.push((end, 9, vec![s(format!("Dies {}{a}, in ", self.dies(p))), self.place(self.house(self.home(p)).place), s(if n > 0 { format!(". {he} leaves {} behind.", count(n, "child", "children")) } else { ".".into() })]));
        }
        o.extend(self.marks(p).into_iter().map(|l| (l.day, 6, l.bits)));
        o.sort_by_key(|l| (l.0, l.1));
        o.into_iter().map(|l| line(l.0, l.2)).collect()
    }
    // all who come from them, and how many of those are alive
    fn after(&self, p: u32) -> (usize, usize) {
        let (mut seen, mut l, mut n) = (HashSet::new(), vec![p], 0);
        while let Some(q) = l.pop() {
            for k in self.kids.of(q) {
                if seen.insert(*k) {
                    l.push(*k);
                    n += self.alive(*k) as usize;
                }
            }
        }
        (seen.len(), n)
    }
    // a name in a piece of news leads to its page
    fn told(&self, n: &News) -> Line {
        let mut bits = vec![s(n.text.clone())];
        let mut find = |name: String, to: To| {
            for i in 0..bits.len() {
                let Bit::Say(t) = &bits[i] else { continue };
                if let Some(at) = t.find(&name) {
                    let (a, b) = (t[..at].to_string(), t[at + name.len()..].to_string());
                    bits.splice(i..=i, [s(a), Bit::Link(name, to), s(b)]);
                    return;
                }
            }
        };
        if n.who != NONE {
            find(self.name(n.who), To::Person(n.who));
        }
        if n.place != NONE {
            find(self.places[n.place as usize].name.clone(), To::Place(n.place));
        }
        Line { when: (n.year + FIRST - 1).to_string(), day: (n.year - 1) * YEAR, bits }
    }

    // ---- Pages
    pub fn page(&self, to: To) -> Page {
        match to {
            To::World => self.world(),
            To::Work => self.economy(),
            To::Ills => self.sicknesses(),
            To::Place(p) => self.town(p),
            To::Person(p) => self.person(p),
            To::Firm(f) => self.business(f),
            To::Strain(x) => self.strain(x),
            To::Home(h) => self.home_page(h),
        }
    }
    // Whoever is not born yet, and what is not built yet, has a number already in a year that is under way, but nobody knows of them
    pub fn known(&self, p: u32) -> bool {
        self.born(p) < self.today
    }
    fn begun(&self, f: u32) -> bool {
        self.fi(2, f) != NONE
    }
    fn open(&self, f: u32) -> bool {
        self.fi(4, f) as i32 == ALIVE
    }
    fn world(&self) -> Page {
        let c = self.counts.last().unwrap();
        let open = (0..self.firms as u32).filter(|f| self.open(*f)).count();
        let lead = vec![
            s(format!("{} people have lived here in {} years. {} of them are alive today, in {} places, with {} businesses. See ", thousands((0..self.people as u32).filter(|p| self.known(*p)).count()), self.years, thousands(c[0] as usize), c[1], thousands(open))),
            Bit::Link("what they do".into(), To::Work),
            s(" and "),
            Bit::Link("what made them ill".into(), To::Ills),
            s("."),
        ];
        let mut large: Vec<u32> = (0..self.places.len() as u32).filter(|p| self.places[*p as usize].to == ALIVE).collect();
        large.sort_by_key(|p| std::cmp::Reverse(self.places[*p as usize].pop));
        let large = large.iter().take(12).map(|p| line(NEVER, vec![self.place(*p), s(format!("  {}", count(self.places[*p as usize].pop as usize, "person", "people")))])).collect();
        let up: Vec<u32> = (0..self.homes as u32).filter(|h| self.house(*h).to == ALIVE).collect();
        Page { title: format!("World {}", self.seed), kind: "", lead, parts: vec![("The largest places".into(), large), ("Who owns the most houses".into(), self.landlords(&up, 10)), ("What happened".into(), self.news.iter().filter(|n| n.weight >= 0.8).map(|n| self.told(n)).collect())] }
    }
    fn person(&self, p: u32) -> Page {
        let alive = self.alive(p);
        let day = if alive { self.today - 1 } else { self.died(p) };
        let a = self.age(p, day);
        let mut lead = if alive {
            vec![s(if a < 1 { "Born this year, lives in ".into() } else { format!("{} old, lives in ", count(a as usize, "year", "years")) }), self.place(self.house(self.home(p)).place), s(".")]
        } else {
            vec![s(format!("{} to {}.", date(self.born(p)), date(day)))]
        };
        let job = if alive { self.job(p, day) } else { None };
        if let Some(j) = &job {
            lead.extend([s(format!(" {}, {} ", upper(self.title_in(j.firm, j.boss, p, day)), if j.boss { "leads" } else { "works at" })), self.at_work(j.firm), s(".")]);
        } else if alive && a >= 16 {
            lead.push(s(if a >= 60 { " Does not work any more." } else if self.children(p).last().is_some_and(|k| self.age(*k, day) < 3) { " Is at home with the children." } else { " Has no work." }));
        }
        if a > 5 {
            lead.push(s(format!(" {} {} {}.", if self.woman(p) { "She" } else { "He" }, if alive { "is" } else { "was" }, self.nature(p))));
        }
        if alive && a > 18 {
            let home = self.home(p);
            let at = self.held(home);
            if at.owner == p {
                lead.push(s(" The house is their own."));
            } else if at.rent > 0.0 {
                lead.extend([s(" Rents "), Bit::Link("the house".into(), To::Home(home)), s(" from "), self.who(at.owner), s(format!(" for {} a month.", crowns(at.rent / 12.0)))]);
            } else if at.owner != NONE {
                lead.extend([s(" "), Bit::Link("The house".into(), To::Home(home)), s(" belongs to "), self.who(at.owner), s(".")]);
            }
            let more: Vec<u32> = self.owns(p).filter(|h| *h != home).collect();
            let let_ = more.iter().filter(|h| self.held(**h).rent > 0.0).count();
            if !more.is_empty() {
                lead.push(s(format!(" Owns {}{}{}.", if at.owner == p { if more.len() == 1 { "another house".into() } else { format!("{} more houses", more.len()) } } else { count(more.len(), "house", "houses") }, if at.owner == p { "" } else { " somewhere else" },
                    if let_ == 0 { String::new() } else { format!(", and gets {} a month in rent", crowns(more.iter().map(|h| self.held(*h).rent).sum::<f32>() / 12.0)) })));
            }
            let purse = self.purse(p) + more.iter().map(|h| self.held(*h).worth).sum::<f32>() / CROWNS;
            lead.push(s(if purse > 3.0 { " Rich, by the measure of the place." } else if purse > 1.4 { " Has something put aside." } else if purse < 0.15 { " Lives from hand to mouth." } else { "" }));
        }
        let (all, living) = self.after(p);
        if all > 0 {
            lead.push(s(format!(" {}, {} of them alive today.", count(all, "descendant", "descendants"), thousands(living))));
        }
        let mut kin = vec![];
        let mut row = |t: &str, l: Vec<u32>| if !l.is_empty() {
            let mut b = vec![s(format!("{t}: "))];
            b.extend(self.list(&l, &|q| self.who(q)));
            kin.push(line(NEVER, b));
        };
        row("Grandparents", self.parents(p).flat_map(|m| self.parents(m).collect::<Vec<_>>()).collect());
        row("Parents", self.parents(p).collect());
        let mut sib: Vec<u32> = self.parents(p).flat_map(|m| self.kids.of(m).to_vec()).filter(|k| *k != p).collect();
        sib.sort_by_key(|k| (self.born(*k), *k));
        sib.dedup();
        row("Siblings", sib.clone());
        let wed = self.partners(p);
        row(if wed.len() > 1 { "Partners" } else { "Partner" }, wed.clone());
        let mine = self.children(p);
        row("Children", mine.clone());
        if alive {
            row("Also at home", self.lives(self.home(p)).iter().copied().filter(|q| *q != p && !wed.contains(q) && !mine.contains(q) && !sib.contains(q) && self.parents(p).all(|m| m != *q)).collect());
        }
        if let Some(j) = &job {
            row("Works with", self.staff(j.firm, day).into_iter().filter(|q| *q != p).take(9).collect());
        }
        let mut own: Vec<u32> = if alive { self.owns(p).collect() } else { vec![] };
        own.sort_by_key(|h| std::cmp::Reverse(self.held(*h).rent.to_bits()));
        let own = if own.len() < 2 { vec![] } else { own.iter().map(|h| {
            let (x, l) = (self.held(*h), self.lives(*h));
            let mut b = vec![Bit::Link("A house".into(), To::Home(*h)), s(" in "), self.place(self.house(*h).place), s(format!(", worth {}. ", crowns(x.worth)))];
            match l.first() {
                None => b.push(s("Nobody lives there.")),
                Some(q) if self.home(p) == *h => b.push(s(if *q == p && l.len() == 1 { "Lives there alone." } else { "Lives there." })),
                Some(q) => { b.extend([self.who(*q), s(if l.len() > 1 { format!(" and {} live there", count(l.len() - 1, "other", "others")) } else { " lives there".into() })]); b.push(s(if x.rent > 0.0 { format!(", for {} a month.", crowns(x.rent / 12.0)) } else { ", and pays no rent.".into() })) }
            }
            Line { when: String::new(), day: NEVER, bits: b }
        }).collect() };
        Page { title: self.name(p), kind: "Person", lead, parts: [("Family", kin), ("Houses", own), (if alive { "What stays with them" } else { "What stayed with them" }, self.carries(p)), ("What they know how to do", self.skilled(p)), ("Life", self.life(p))].into_iter().filter(|l| !l.1.is_empty()).map(|l| (l.0.to_string(), l.1)).collect() }
    }
    fn town(&self, t: u32) -> Page {
        let q = &self.places[t as usize];
        let mut lead = vec![s(format!("Founded in {}", ad(q.from)))];
        if q.founder != NONE {
            lead.extend([s(" by "), self.who(q.founder)]);
        }
        if q.mother != NONE {
            lead.extend([s(if q.founder == NONE { ", by people from " } else { ", with people from " }), self.place(q.mother)]);
        }
        let mut homes: Vec<u32> = self.houses(t).iter().copied().filter(|h| !self.lives(*h).is_empty()).collect();
        let mut firms: Vec<(u32, usize)> = self.businesses(t).iter().filter(|f| self.open(**f)).map(|f| (*f, self.staff(*f, self.today - 1).len())).collect();
        firms.sort_by_key(|f| std::cmp::Reverse(f.1));
        lead.push(s(if q.to != ALIVE {
            format!(". Nobody has lived here since {}.", ad(q.to))
        } else {
            format!(". {} {} here in {}, and there {} {}.", count(q.pop as usize, "person", "people"), one(q.pop as usize, "lives", "live"), count(homes.len(), "home", "homes"), one(firms.len(), "is", "are"), count(firms.len(), "business", "businesses"))
        }));
        if q.peak as f32 > q.pop as f32 * 1.1 {
            lead.push(s(format!(" At most there were {}.", thousands(q.peak as usize))));
        }
        // what it costs to live here
        let up: Vec<u32> = self.houses(t).iter().copied().filter(|h| self.house(*h).to == ALIVE).collect();
        if q.to == ALIVE && !up.is_empty() {
            let mid = |mut l: Vec<f32>| { l.sort_by(f32::total_cmp); l.get(l.len() / 2).copied() };
            lead.push(s(format!(" A house costs about {}", crowns(mid(up.iter().map(|h| self.held(*h).worth).collect()).unwrap_or(0.0)))));
            if let Some(r) = mid(up.iter().map(|h| self.held(*h).rent).filter(|r| *r > 0.0).collect()) {
                lead.push(s(format!(", the rent about {} a month", crowns(r / 12.0))));
            }
            lead.push(s(match up.iter().filter(|h| self.held(**h).empty.is_some()).count() { 0 => ".".into(), n => format!("; {n} {} empty.", one(n, "stands", "stand")) }));
        }
        let from: Vec<u32> = (0..self.places.len() as u32).filter(|i| self.places[*i as usize].mother == t).collect();
        if !from.is_empty() {
            lead.push(s(" From here people went on to build "));
            lead.extend(self.list(&from, &|p| self.place(p)));
            lead.push(s("."));
        }
        let mut parts = vec![];
        if q.to == ALIVE {
            parts.push(("Trade".to_string(), self.trade_of(t)));
            let mut l: Vec<Line> = firms.iter().take(60).map(|f| {
                let t = &TRADES[self.trade(f.0)];
                line(NEVER, vec![self.at_work(f.0), s(format!("  {}, {}", t.word(&t.name, self.today - 1).to_lowercase(), count(f.1, "person", "people")))])
            }).collect();
            if firms.len() > 60 {
                l.push(line(NEVER, vec![s(format!("And {} smaller ones.", firms.len() - 60))]));
            }
            parts.push(("Businesses".into(), l));
            let l = self.landlords(&up, 8);
            if !l.is_empty() {
                parts.push(("Who owns the most houses here".into(), l));
            }
        }
        let story: Vec<Line> = self.news.iter().filter(|n| n.place == t).map(|n| self.told(n)).collect();
        if !story.is_empty() {
            parts.push(("What happened here".into(), story));
        }
        let mut ill: Vec<Line> = vec![];
        for (k, x) in self.strains.iter().enumerate().filter(|x| x.1.cases > 60) {
            let Some(w) = x.seen.iter().find(|w| w.0 == t) else { continue };
            let (n, dead) = self.outbreak.of(k as u32).iter().map(|c| self.case(*c)).filter(|c| c.place == t).fold((0, 0), |a, c| (a.0 + 1, a.1 + c.dies as usize));
            if n > 4 {
                let mut l = vec![s("The "), Bit::Link(self.ill_name(k as u32).into(), To::Strain(k as u32))];
                l.extend(if w.2 == NONE || w.2 == t { vec![s(" begins here")] } else { vec![s(" comes from "), self.place(w.2)] });
                l.push(s(format!(". {n} fall ill{}.", if dead > 0 { format!(", {dead} {}", one(dead, "dies", "die")) } else { String::new() })));
                ill.push(line(w.1, l));
            }
        }
        ill.sort_by_key(|l| l.day);
        if !ill.is_empty() {
            parts.push(("Sickness".into(), ill));
        }
        homes.sort_by_key(|h| std::cmp::Reverse(self.lives(*h).len()));
        let mut l: Vec<Line> = homes.iter().take(90).map(|h| line(NEVER, self.house_of(*h))).collect();
        if homes.len() > 90 {
            l.push(line(NEVER, vec![s(format!("And {} more homes.", thousands(homes.len() - 90)))]));
        }
        if !l.is_empty() {
            parts.push(("Homes".into(), l));
        }
        Page { title: q.name.clone(), kind: "Place", lead, parts }
    }
    fn home_page(&self, h: u32) -> Page {
        let at = self.house(h);
        let held = self.held(h);
        let room = self.room_of(h);
        let mut lead = match room {
            Some(r) => vec![s(format!("A home {} in ", self.floor(r))), self.place(at.place), s(format!(", there since {}", ad(at.from)))],
            None => vec![s("A house in "), self.place(at.place), s(format!(", built in {}", ad(at.from)))],
        };
        if at.to != ALIVE {
            lead.push(s(format!(" and gone since {}.", ad(at.to))));
        } else {
            lead.push(s(format!(". It is worth {}", crowns(held.worth))));
            lead.extend(if held.owner == NONE { vec![s(" and belongs to the parish.")] } else { vec![s(" and belongs to "), self.who(held.owner), s(".")] });
            if held.rent > 0.0 {
                lead.push(s(format!(" The rent is {} a month.", crowns(held.rent / 12.0))));
            }
            if let Some(d) = held.empty {
                lead.push(s(format!(" It has stood empty since {}.", date(d))));
            }
        }
        lead.extend(room.map(|r| s(format!(" {}", self.history(r.house)))));
        let mut parts = vec![];
        let mut now = self.lives(h).to_vec();
        now.sort_by_key(|p| self.born(*p));
        let about = |p: u32| {
            let mut b = vec![self.who(p), s(format!("  {}", self.age(p, self.today - 1)))];
            if let Some(j) = self.job(p, self.today - 1) {
                b.extend([s(format!(", {} at ", self.title_in(j.firm, j.boss, p, self.today - 1))), self.at_work(j.firm)]);
            }
            line(NEVER, b)
        };
        if !now.is_empty() {
            parts.push(("Who lives here".to_string(), now.iter().map(|p| about(*p)).collect()));
        }
        // who had it, who rented it and for how much
        let mut l = vec![];
        let all = self.deals_of(h);
        let month = |p: f32| crowns(p / 12.0);
        for (i, d) in all.iter().enumerate() {
            let who = self.who(d.to);
            let rent = |k: usize| all.get(k).filter(|d| d.how == Got::Rent);
            if rent(i).is_some() && rent(i + 1).is_some() {
                continue; // one line for all of them, at the last
            }
            l.push(line(d.day, match d.how {
                Got::Raised if d.to != NONE && self.age(d.to, d.day) >= OLD => vec![s("The neighbours build it for "), who, s(".")],
                Got::Raised => vec![who, s(" builds it with their own hands.")],
                Got::Built => vec![who, s(format!(" has it built for {}.", crowns(d.price)))],
                Got::Bought => vec![who, s(format!(" buys it for {}.", crowns(d.price)))],
                Got::Left if d.to == NONE => vec![s("There is nobody to leave it to, and it falls to the parish.")],
                Got::Left => vec![who, s(" is left it.")],
                Got::Given => vec![s("The parish gives it to "), who, s(".")],
                Got::Fell => vec![s("It falls down.")],
                Got::Razed => vec![s("It comes down: something else is built there.")],
                Got::Burnt => vec![s("It burns down.")],
                Got::Let => vec![who, s(format!(" rents it for {} a month.", month(d.price)))],
                Got::Rent => {
                    let n = (0..i).rev().take_while(|k| rent(*k).is_some()).count();
                    let was = all[..i - n].iter().rev().find(|d| d.how == Got::Let).map_or(d.price, |d| d.price);
                    let way = if d.price > was * 1.1 { "goes up" } else if d.price < was * 0.9 { "goes down" } else { "" };
                    vec![s(if way.is_empty() { format!("The rent {} {} a month.", if n == 0 { "is now" } else { "goes up and down, and is now" }, month(d.price)) } else if n == 0 { format!("The rent {way} to {} a month.", month(d.price)) } else { format!("The rent {way}, from {} to {} a month in {} years.", thousands((was / 12.0).round() as usize), month(d.price), (year(d.day) - year(all[i - n - 1].day)).max(1)) })]
                }
                Got::Out => vec![who, s(format!(" is put out, {} behind with the rent.", crowns(d.price)))],
            }));
        }
        if !l.is_empty() {
            parts.push(("Whose it was".to_string(), l));
        }
        let mut gone: Vec<u32> = (0..self.people as u32).filter(|p| self.home(*p) == h && !self.alive(*p)).collect();
        gone.sort_by_key(|p| self.died(*p));
        if !gone.is_empty() {
            parts.push(("Who died here".into(), gone.iter().map(|p| {
                let (age, how) = (self.age(*p, self.died(*p)), self.dies(*p));
                line(self.died(*p), vec![self.who(*p), s(if age < 1 { format!("  {how}") } else { format!("  at {age}, {how}") })])
            }).collect()));
        }
        let (name, _) = self.about_home(h);
        Page { title: if now.is_empty() { name } else { format!("Home of {name}") }, kind: "Home", lead, parts }
    }
    // who owns the most of these houses
    fn landlords(&self, of: &[u32], most: usize) -> Vec<Line> {
        let mut n: HashMap<u32, (usize, f32)> = HashMap::new();
        for h in of {
            let x = self.held(*h);
            if x.owner != NONE {
                let e = n.entry(x.owner).or_default();
                *e = (e.0 + 1, e.1 + x.rent);
            }
        }
        let mut l: Vec<(u32, (usize, f32))> = n.into_iter().filter(|x| x.1.0 > 2).collect();
        l.sort_by(|a, b| b.1.0.cmp(&a.1.0).then(b.1.1.total_cmp(&a.1.1)).then(a.0.cmp(&b.0)));
        l.into_iter().take(most).map(|(p, (n, rent))| line(NEVER, vec![self.who(p), s(format!("  {n} houses{}", if rent > 0.0 { format!(", {} a month", crowns(rent / 12.0)) } else { String::new() }))])).collect()
    }
    // who lives in a home today, the oldest first
    pub fn house_of(&self, h: u32) -> Vec<Bit> {
        let mut w = self.lives(h).to_vec();
        w.sort_by_key(|p| self.born(*p));
        let mut b = vec![];
        for (i, p) in w.iter().enumerate() {
            if i > 0 {
                b.push(s(", "));
            }
            b.push(self.who(*p));
            b.push(s(format!(" {}", self.age(*p, self.today - 1))));
        }
        b
    }
    fn trade_of(&self, t: u32) -> Vec<Line> {
        let mut o = vec![];
        for (what, says) in [(3, "Sends away"), (4, "Has to get from elsewhere")] {
            let mut l: Vec<(usize, f32)> = (0..W).filter(|w| WARES[*w].goods).map(|w| (w, self.market(t, what, w))).filter(|x| x.1 > 0.8).collect();
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            if !l.is_empty() {
                o.push(line(NEVER, vec![s(format!("{says}: {}.", l.iter().take(4).map(|x| WARES[x.0].name.to_lowercase()).collect::<Vec<_>>().join(", ")))]));
            }
        }
        let mut p: Vec<(usize, f32)> = (0..W).filter(|w| WARES[*w].goods && WARES[*w].need[3] > 0.0 && *w != trades::MACHINES).map(|w| (w, self.market(t, 0, w))).collect();
        p.sort_by(|a, b| b.1.ln().abs().total_cmp(&a.1.ln().abs()));
        let say = |x: &(usize, f32)| {
            let c = WARES[x.0].usual * x.1;
            format!("{} {} crowns{}", upper(WARES[x.0].unit), if c < 10.0 { format!("{c:.1}") } else { format!("{c:.0}") }, if x.1 > 1.08 { ", dear" } else if x.1 < 0.93 { ", cheap" } else { "" })
        };
        o.push(line(NEVER, vec![s(format!("{}.", p.iter().take(5).map(say).collect::<Vec<_>>().join(". ")))]));
        o
    }
    fn business(&self, f: u32) -> Page {
        let at = self.shop(f);
        let t = &TRADES[self.trade(f)];
        let open = at.to == ALIVE;
        let day = if open { self.today - 1 } else { at.to };
        let staff = self.staff(f, day).len();
        let mut lead = vec![s(format!("{} in ", t.word(&t.name, day))), self.place(at.place), s(format!(", opened in {} by ", ad(at.from))), self.who(self.fi(6, f)), s(".")];
        lead.push(s(if open {
            format!(" {} {} here", count(staff, "person", "people"), one(staff, "works", "work"))
        } else {
            format!(" Closed in {}: {}", ad(at.to), match self.ended(f) {
                x if x == Ended::Broke as u32 => "it could not pay its debts",
                x if x == Ended::NoHeir as u32 => "there was nobody to take it over",
                _ => "nobody was left",
            })
        }));
        lead.push(s(if self.most(f) as usize > staff + 1 { format!(", at most there were {}.", self.most(f)) } else { ".".into() }));
        lead.extend(self.rooms_of(f).map(|r| s(format!(" It is {}. {}", self.floor(r), self.history(r.house)))));
        if open {
            let uses: Vec<String> = t.needs(self.years).filter(|u| u.1 > 0.0).map(|u| WARES[u.0].name.to_lowercase()).collect();
            lead.push(s(format!(" Here {} costs {:.0} % of the usual price.{}", WARES[t.ware].unit, self.market(at.place, 0, t.ware) * 100.0, if uses.is_empty() { String::new() } else { format!(" It needs {}.", uses.join(" and ")) })));
        }
        let l: Vec<Job> = self.staffed.of(f).iter().map(|k| self.spell(*k)).collect();
        let led: Vec<Line> = l.iter().filter(|x| x.boss).map(|x| line(x.from, vec![self.who(x.who), s(if x.to == ALIVE { ", until today".into() } else { format!(", until {}", ad(x.to)) })])).collect();
        let mut parts = vec![(if t.public { "Who led it".to_string() } else { "Whose it was".into() }, led)];
        let mut now: Vec<&Job> = l.iter().filter(|x| !x.boss && x.to == ALIVE && open).collect();
        now.sort_by_key(|x| x.from);
        let mut here: Vec<Line> = now.iter().take(80).map(|x| line(x.from, vec![self.who(x.who), s(format!("  {}, {}", self.title_in(f, false, x.who, day), self.age(x.who, day)))])).collect();
        if now.len() > 80 {
            here.push(line(NEVER, vec![s(format!("And {} more.", now.len() - 80))]));
        }
        if !here.is_empty() {
            parts.push(("Who works here".into(), here));
        }
        let mut once: Vec<&Job> = l.iter().filter(|x| !x.boss && x.to != ALIVE).collect();
        once.sort_by_key(|x| x.from - x.to);
        if !once.is_empty() {
            parts.push(("Who was here the longest, before".into(), once.iter().take(12).map(|x| line(x.from, vec![self.who(x.who), s(format!("  {}, {}", self.title_in(f, false, x.who, x.from), count(((x.to - x.from) / YEAR).max(1) as usize, "year", "years")))])).collect()));
        }
        Page { title: self.firm(f), kind: "Business", lead, parts }
    }
    fn strain(&self, k: u32) -> Page {
        let x = &self.strains[k as usize];
        let name = self.ill_name(k);
        let lead = vec![
            self.who(x.first),
            s(format!(", {}, was the first to have it, in ", self.age(x.first, x.from))),
            self.place(x.place),
            s(format!(", on {}. {} fell ill in {}, {}. At worst {} had it at the same time. {}", date(x.from), thousands(x.cases as usize), count(x.seen.len(), "place", "places"), if x.dead == 0 { "nobody died".into() } else { format!("{} died", thousands(x.dead as usize)) }, thousands(x.peak as usize), if x.till >= self.today { "It still goes round.".into() } else { format!("The last one got over it on {}.", date(x.till)) })),
        ];
        let l: Vec<Ill> = self.outbreak.of(k).iter().map(|c| self.case(*c)).collect();
        // the shares are of those who caught it here, from somebody or the water: not of the first one, who brought it
        let caught = l.iter().filter(|c| c.how <= 4).count();
        let n = caught.max(1) as f32;
        let how = |h: u32| l.iter().filter(|c| c.how == h).count() as f32 / n * 100.0;
        let shares = if caught == 0 { "Nobody else caught it.".into() } else { format!("{:.0} % caught it at home, {:.0} % at work, {:.0} % at school, {:.0} % in the street or from the water there, {:.0} % from somebody on a journey.", how(0), how(1), how(2), how(3), how(4)) };
        let mut round = vec![line(NEVER, vec![s(shares)])];
        let mut gave: HashMap<u32, u32> = HashMap::new();
        l.iter().filter(|c| c.by != NONE).for_each(|c| *gave.entry(c.by).or_default() += 1);
        let mut gave: Vec<(u32, u32)> = gave.into_iter().collect();
        gave.sort_by_key(|g| (std::cmp::Reverse(g.1), g.0));
        for (p, n) in gave.into_iter().take(5).filter(|g| g.1 > 2) {
            let job = self.job(p, x.from).map_or(String::new(), |j| format!(", {},", self.title_in(j.firm, j.boss, p, x.from)));
            round.push(line(NEVER, vec![self.who(p), s(format!("{job} gave it to {n} others."))]));
        }
        let mut places: HashMap<u32, (u32, u32)> = HashMap::new();
        l.iter().for_each(|c| {
            let e = places.entry(c.place).or_default();
            *e = (e.0 + 1, e.1 + c.dies as u32);
        });
        let went = x.seen.iter().take(120).map(|w| {
            let e = places.get(&w.0).copied().unwrap_or_default();
            let mut b = vec![self.place(w.0)];
            if w.2 != NONE && w.2 != w.0 {
                b.extend([s(", from "), self.place(w.2)]);
            }
            b.push(s(format!(": {} ill{}", e.0, if e.1 > 0 { format!(", {} died", e.1) } else { String::new() })));
            Line { when: day_of(w.1), day: w.1, bits: b }
        }).collect();
        let mut parts = vec![("How it went round".to_string(), round), ("Where it went".into(), went)];
        let dead: Vec<&Ill> = l.iter().filter(|c| c.dies && c.ends <= self.today).collect();
        if !dead.is_empty() {
            let mut o: Vec<Line> = dead.iter().take(60).map(|c| Line { when: day_of(c.ends), day: c.ends, bits: vec![self.who(c.who), s(format!(", {}, in {}", self.age(c.who, c.ends), self.places[c.place as usize].name))] }).collect();
            if dead.len() > 60 {
                o.push(line(NEVER, vec![s(format!("And {} more.", thousands(dead.len() - 60)))]));
            }
            parts.push(("Who died of it".into(), o));
        }
        Page { title: format!("{}, {}", upper(name), ad(x.from)), kind: "Sickness", lead, parts }
    }
    fn sicknesses(&self) -> Page {
        let (mut dead, mut ill) = ([0u32; GERMS.len()], [0u32; GERMS.len()]);
        self.strains.iter().for_each(|x| {
            ill[x.germ] += x.cases;
            dead[x.germ] += x.dead;
        });
        let lead = vec![s(format!("Something went round {} times, and {} people died of it. Every sickness here began with one person and went from one to the next. Pick one to watch it, day by day.", self.strains.len(), thousands(dead.iter().sum::<u32>() as usize)))];
        let mut l: Vec<u32> = (0..self.strains.len() as u32).filter(|k| self.strains[*k as usize].cases >= 100).collect();
        l.sort_by_key(|k| self.strains[*k as usize].from);
        let l = l.iter().map(|k| {
            let x = &self.strains[*k as usize];
            line(x.from, vec![Bit::Link(upper(self.ill_name(*k)), To::Strain(*k)), s(format!("  {} ill, {} died, {}", thousands(x.cases as usize), thousands(x.dead as usize), count(x.seen.len(), "place", "places")))])
        }).collect();
        let mut o: Vec<usize> = (0..GERMS.len()).collect();
        o.sort_by_key(|g| std::cmp::Reverse(dead[*g]));
        let all = o.iter().map(|g| line(NEVER, vec![s(format!("{}: {} cases, {} died.", upper(GERMS[*g].name), thousands(ill[*g] as usize), thousands(dead[*g] as usize)))])).collect();
        Page { title: "Sickness".into(), kind: "", lead, parts: vec![("The large ones".into(), l), ("All of them together".into(), all)] }
    }
    fn economy(&self) -> Page {
        let mut n = [0usize; K];
        let mut size = vec![0u32; self.firms];
        for k in 0..self.jobs as u32 {
            let x = self.spell(k);
            if x.to == ALIVE {
                n[self.trade(x.firm)] += 1;
                size[x.firm as usize] += 1;
            }
        }
        let all: usize = n.iter().sum();
        let shut = (0..self.firms as u32).filter(|f| self.ended(*f) == Ended::Broke as u32).count();
        let lead = vec![s(format!("{} people work today, in {} businesses. {} businesses have been opened in all the years, {} of them could not pay their debts.", thousands(all), thousands(size.iter().filter(|s| **s > 0).count()), thousands((0..self.firms as u32).filter(|f| self.begun(*f)).count()), thousands(shut)))];
        let mut o: Vec<usize> = (0..K).filter(|k| n[*k] > 0).collect();
        o.sort_by_key(|k| std::cmp::Reverse(n[*k]));
        let what = o.iter().map(|k| line(NEVER, vec![s(format!("{}: {} people, {:.1} %", TRADES[*k].name[1], thousands(n[*k]), n[*k] as f32 / all as f32 * 100.0))])).collect();
        let mut l: Vec<u32> = (0..self.firms as u32).filter(|f| self.begun(*f)).collect();
        l.sort_by_key(|f| std::cmp::Reverse(size[*f as usize]));
        let large = l.iter().take(25).map(|f| line(NEVER, vec![self.at_work(*f), s(" in "), self.place(self.fi(2, *f)), s(format!("  {} people", size[*f as usize]))])).collect();
        let mut old: Vec<u32> = (0..self.firms as u32).filter(|f| self.open(*f) && !TRADES[self.trade(*f)].public).collect();
        old.sort_by_key(|f| self.fi(3, *f));
        let old = old.iter().take(15).map(|f| line(self.fi(3, *f) as i32, vec![self.at_work(*f), s(" in "), self.place(self.fi(2, *f))])).collect();
        Page { title: "Work".into(), kind: "", lead, parts: vec![("The largest businesses".into(), large), ("The oldest ones".into(), old), ("What people do".into(), what)] }
    }
    // what is called like that: its name, what it is, where it leads
    pub fn search(&self, t: &str, most: usize) -> Vec<(String, String, To)> {
        let t = t.trim().to_lowercase();
        let mut o: Vec<(String, String, To)> = vec![];
        if t.len() < 2 {
            return o;
        }
        for (i, p) in self.places.iter().enumerate().filter(|p| p.1.name.to_lowercase().starts_with(&t)) {
            o.push((p.name.clone(), if p.to == ALIVE { count(p.pop as usize, "person", "people") } else { "empty".into() }, To::Place(i as u32)));
        }
        for (i, x) in self.strains.iter().enumerate().filter(|x| x.1.cases >= 100 && GERMS[x.1.germ].name.contains(&t)).take(8) {
            o.push((upper(GERMS[x.germ].name), format!("{}, {} ill", ad(x.from), thousands(x.cases as usize)), To::Strain(i as u32)));
        }
        let inside = format!(" {t}");
        let hit = |n: &str| n.starts_with(&t) || n.contains(&inside);
        // who is alive first, then the latest
        let mut l: Vec<(bool, u32)> = (0..self.people as u32).rev().filter(|p| self.known(*p)).filter(|p| hit(&self.name(*p).to_lowercase())).take(400).map(|p| (!self.alive(p), p)).collect();
        l.sort();
        let mut f: Vec<(bool, u32)> = (0..self.firms as u32).filter(|f| self.begun(*f)).filter(|f| hit(&self.firm(*f).to_lowercase())).map(|f| (!self.open(f), f)).collect();
        f.sort();
        for (_, f) in f.iter().take(most.saturating_sub(o.len()) / 3) {
            let x = self.shop(*f);
            o.push((self.firm(*f), if x.to == ALIVE { self.places[x.place as usize].name.clone() } else { format!("until {}", ad(x.to)) }, To::Firm(*f)));
        }
        for (gone, p) in l {
            if o.len() >= most {
                break;
            }
            let about = if gone { format!("{} to {}", ad(self.born(p)), ad(self.died(p))) } else { format!("{}, {}", self.age(p, self.today - 1), self.places[self.house(self.home(p)).place as usize].name) };
            o.push((self.name(p), about, To::Person(p)));
        }
        o
    }
}
impl Page {
    pub fn plain(&self) -> String {
        let bits = |l: &[Bit]| l.iter().map(|b| match b { Bit::Say(t) => t.clone(), Bit::Link(t, _) => format!("[{t}]") }).collect::<String>();
        let mut o = format!("{}{}\n{}\n", self.title, if self.kind.is_empty() { String::new() } else { format!(" ({})", self.kind) }, bits(&self.lead));
        for (t, l) in &self.parts {
            o += &format!("\n-- {t}\n");
            l.iter().for_each(|l| o += &format!("{:>12}  {}\n", l.when, bits(&l.bits)));
        }
        o
    }
}

#[cfg(test)]
#[path = "sane.rs"]
pub(super) mod sane;
