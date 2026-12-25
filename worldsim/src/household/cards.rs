// What things, places and people offer somebody, as cards: files in worldsim/life/, no code (docs/DAILY_LIFE.md explains every word). A card says what a
// thing is and what one can do with it: how long that takes, what it gives, what it needs and leaves behind, who likes it, what can go wrong. It never
// says who does it or when: that is worked out in choose.rs from how somebody is and how things stand. A card that makes no sense is refused with
// words that say where and why.
use crate::people::trades::TRADES;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/life.rs")); // LIFE: name and text of every card

pub const NEEDS: [&str; N] = ["food", "sleep", "toilet", "wash", "company", "fun", "comfort", "quiet"];
pub const N: usize = 8;
pub const FOOD: usize = 0;
pub const SLEEP: usize = 1;
pub const TOILET: usize = 2;
pub const WASH: usize = 3;
pub const COMPANY: usize = 4;
pub const FUN: usize = 5;
pub const COMFORT: usize = 6;
pub const QUIET: usize = 7;
// what a home has more or less of. Portions, plates, days of one person's clothes, buckets; dirt and rubbish: 1 is as much as anybody can stand
pub const STOCKS: [&str; M] = ["groceries", "dishes", "laundry", "wet", "dirt", "rubbish", "lunch", "water", "fuel"];
pub const M: usize = 9;
pub const GROCERIES: usize = 0;
pub const DISHES: usize = 1;
pub const LAUNDRY: usize = 2;
pub const WET: usize = 3;
pub const DIRT: usize = 4;
pub const RUBBISH: usize = 5;
pub const RUNS_OUT: [usize; 5] = [GROCERIES, WET, LUNCH, WATER, FUEL]; // without enough of these it is not done
pub const LUNCH: usize = 6; // made to be taken along
pub const WATER: usize = 7; // buckets, where it has to be fetched
pub const FUEL: usize = 8; // for so many days of a fire, wood or coal
pub const SKILLS: [&str; 9] = ["cooking", "repairs", "cleaning", "sport", "music", "art", "knowledge", "games", "plants"];
// what a day is made of, to be counted
pub const USES: [&str; 16] = ["sleep", "work", "washing", "eating", "cooking", "housework", "shopping", "children", "screen", "reading", "hobby", "sport", "company", "out", "rest", "way"];
pub const WAY: usize = 15;
pub const ROOMS: [&str; 8] = ["kitchen", "bath", "living", "bedroom", "nursery", "hall", "balcony", "yard"];
pub const EVER: (f32, f32) = (0.0, 9999.0); // the years of what there has always been
pub const TRAITS: [&str; 5] = ["bold", "warm", "hard", "curious", "hot"];
const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
// what can be asked about whoever thinks of doing it, about their home and about the hour
pub const FACTS: [&str; 33] = [
    "hour", "weekend", "warm", "wet", "dark", "person.age", "person.woman", "person.bold", "person.warm", "person.hard", "person.curious", "person.hot", "person.mood", "person.rich", "person.works", "person.ill", "person.pair",
    "home.people", "home.children", "home.others", "home.groceries", "home.dishes", "home.laundry", "home.wet", "home.dirt", "home.rubbish", "home.meals", "person.home", "home.lunch", "home.water", "home.fuel", "year", "day",
];
pub const WHOM: std::ops::RangeInclusive<usize> = 5..=11; // of those: age, sex and character
pub const NEED: usize = 100; // "person.food": this and which need
pub const SKILL: usize = 200; // "skill.cooking"

// what the program itself has to know about it; everything else is plain
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum As { Plain, Sleep, Cook, Eat, Shop, Mend, Way, Work, Wait, Idle }
const ASES: [(&str, As); 9] = [("sleep", As::Sleep), ("cook", As::Cook), ("eat", As::Eat), ("shop", As::Shop), ("mend", As::Mend), ("way", As::Way), ("work", As::Work), ("wait", As::Wait), ("idle", As::Idle)];
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Each { Home, Room, Person, Pair, Single, Bath, Child }
const EACHES: [(&str, Each); 7] = [("home", Each::Home), ("bedroom", Each::Room), ("person", Each::Person), ("pair", Each::Pair), ("single", Each::Single), ("bath", Each::Bath), ("child", Each::Child)];

// so many times as likely, or as much, once the fact has gone from `from` to `to`; in between it is in between
#[derive(Clone, Copy)]
pub struct Times { pub fact: usize, pub from: f32, pub to: f32, pub times: f32 }
impl Times {
    pub fn at(&self, x: f32) -> f32 {
        1.0 + (self.times - 1.0) * ((x - self.from) / (self.to - self.from)).clamp(0.0, 1.0)
    }
}
// one of several things it can be: a dish, a film
pub struct What { pub name: String, pub years: (f32, f32), pub takes: f32, pub hard: f32, pub good: f32, pub groceries: f32 }
pub struct Feel { pub by: f32, pub hours: f32, pub p: f32, pub says: String }
pub struct Wrong { pub p: f32, pub more: Vec<Times>, pub says: String, pub feel: f32, pub hours: f32, pub gives: [f32; N], pub home: [f32; M], pub breaks: bool }
pub struct Offer {
    pub id: String,
    pub card: usize, // the thing it is offered by
    pub does: As,
    pub years: (f32, f32), // from when to when anybody did it
    pub says: String, // after a name: "takes a shower". {what}: which one
    pub counts: usize, // of USES
    pub takes: (f32, f32), // minutes
    pub gives: [f32; N], // in all of it; less than 0: it takes
    pub joy: f32,        // how much people like doing it, for an hour of it
    pub home: [f32; M],  // what it changes at home, once
    pub all: [bool; M],  // or uses up whatever there is
    pub tends: [f32; 4], // what a child gets of it: food, sleep, wash, company
    pub ages: (f32, f32), // of the child
    pub costs: f32,      // crowns
    pub hours: [u8; 48], // how well the hour suits, by half hours: 4 well, 0 not at all
    pub every: f32,      // hours after which it is due again; 0: it never is
    pub urge: f32,       // how much that matters
    pub once: bool,      // one of the household is enough
    pub kids: bool,      // small children can come along
    pub draw: [f32; 5],
    pub age: (f32, f32),
    pub skill: Option<usize>,
    pub learns: f32,     // in an hour
    pub join: u8,        // so many others can join in
    pub shuts: bool,     // nobody else in the room meanwhile
    pub noise: f32,
    pub strain: f32,     // of the body, an hour
    pub whole: bool,     // it cannot be broken off
    pub runs: f32,       // then the thing goes on by itself for so many minutes, and only at the end of that something comes of it
    pub outside: bool,
    pub then: Option<usize>, // what it leads to
    pub what: Vec<What>,
    pub feel: Option<Feel>,
    pub wrong: Vec<Wrong>,
    pub more: Vec<Times>,
    pub whom: Vec<Times>, // those of them that only ask who somebody is
    // worked out once: which needs and stocks are not 0 above, a bit for each
    pub needs: u8,
    pub stocks: u16,
}
// What the first quick look at an offer needs of it (choose.rs), close together: everybody looks at all of them thirty times a day
#[derive(Clone, Copy)]
pub struct Quick {
    pub hours: [u8; 48],
    pub gives: [f32; N], // at the best
    pub short: u16, // which of the stocks there have to be enough of for it
    pub whole: bool,
    pub takes: (f32, f32),
    pub joy: f32,   // a minute
    pub often: f32, // 1 / `every`, in minutes
    pub urge: f32,
    pub costs: f32,
    pub most: f32,  // what `more` can come to
    pub age: (f32, f32),
    pub does: As,
    pub stocks: u16, // those it leaves better than they are
    pub join: u8,
    pub food: bool,
    pub once: bool,
    pub tends: bool,
}
impl Quick {
    fn of(o: &Offer) -> Quick {
        Quick {
            // (the best things are a quarter more comfortable)
            gives: std::array::from_fn(|k| o.gives[k] * if k != COMFORT && k != SLEEP { 1.0 } else if o.gives[k] > 0.0 { 1.25 } else { 0.75 }),
            short: (0..M).filter(|k| RUNS_OUT.contains(k) && (o.all[*k] || o.home[*k] < 0.0)).fold(0, |a, k| a | 1 << k), whole: o.whole,
            hours: o.hours, takes: o.takes, joy: o.joy.max(0.0) / 60.0, often: if o.every > 0.0 { 1.0 / (o.every * 60.0) } else { 0.0 }, urge: o.urge, costs: o.costs, age: o.age, does: o.does, join: o.join, once: o.once,
            most: o.more.iter().map(|m| m.times.max(1.0)).product(), stocks: (0..M).filter(|k| match *k { GROCERIES => false, WATER | FUEL => o.home[*k] > 0.0, k => o.all[k] || o.home[k] < 0.0 }).fold(0, |a, k| a | 1 << k), food: o.gives[FOOD] > 0.15 || o.does == As::Eat, tends: o.tends != [0.0; 4],
        }
    }
}
pub struct Card {
    pub name: String,
    pub about: String,
    pub looks: String, // the model it is drawn with
    pub town: bool,    // a place in town, not a thing at home
    pub room: usize,
    pub each: Each,
    pub years: (f32, f32), // from when to when there is such a thing
    pub spreads: f32,  // so many years until whoever can have one has one; in the first only the richest do
    pub unless: Vec<usize>, // and only where there is none of these, which do the same better
    pub from: f32,     // how well off a home is that has one, 0 to 1
    pub love: [f32; 5], // who has one though it is not needed
    pub shares: f32,   // of the homes that could
    pub price: f32,
    pub lasts: f32,    // years
    pub breaks: f32,   // how often in a year
    pub missed: f32,   // how much is given to have it mended when it is
    pub good: f32,     // what the best one gives more than the cheapest
    pub at: Vec<usize>, // the kinds of business that are one
    pub people: f32,   // or: every town of that size has one
    pub own: bool,     // or it is wherever somebody works, for them alone
    pub anywhere: bool, // or it needs no place at all
    pub shut: [bool; 7],
    pub offers: std::ops::Range<usize>,
}
#[derive(Default)]
pub struct Cards {
    pub all: Vec<Card>,
    pub offers: Vec<Offer>,
    pub quick: Vec<Quick>, // the same in short
    pub by: HashMap<String, usize>, // offers by what they are called
    pub sleep: usize, // and those the program itself needs
    pub walk: usize,
    pub work: usize,
    pub wait: usize,
    pub eat: usize,
    pub idle: usize,
}
struct Part<'a> { at: String, v: &'a Value, asked: Vec<&'static str> }
type Bad = Vec<String>;
impl<'a> Part<'a> {
    fn new(at: String, v: &'a Value, bad: &mut Bad) -> Part<'a> {
        if !v.is_object() {
            bad.push(format!("{at}: this has to be a {{ }}"));
        }
        Part { at, v, asked: vec![] }
    }
    fn get(&mut self, k: &'static str) -> Option<&'a Value> {
        self.asked.push(k);
        self.v.get(k)
    }
    fn num(&mut self, k: &'static str, usual: Option<f32>, lo: f32, hi: f32, bad: &mut Bad) -> f32 {
        let v = self.get(k);
        match (v, v.and_then(|v| v.as_f64()).map(|v| v as f32).filter(|v| (lo..=hi).contains(v)), usual) {
            (Some(_), Some(x), _) | (None, _, Some(x)) => x,
            (None, _, None) => { bad.push(format!("{}: `{k}` is missing, a number from {lo} to {hi}", self.at)); lo }
            (Some(v), None, _) => { bad.push(format!("{}: `{k}` is {v}, but has to be a number from {lo} to {hi}", self.at)); usual.unwrap_or(lo) }
        }
    }
    fn two(&mut self, k: &'static str, usual: Option<(f32, f32)>, hi: f32, bad: &mut Bad) -> (f32, f32) {
        let v = self.get(k);
        let n: Vec<f32> = v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
        match (v, usual) {
            (None, Some(u)) => u,
            _ if n.len() == 2 && n[0] >= 0.0 && n[0] <= n[1] && n[1] <= hi => (n[0], n[1]),
            _ => { bad.push(format!("{}: `{k}` has to be two numbers from 0 to {hi}, the smaller one first", self.at)); (1.0, 1.0) }
        }
    }
    fn yes(&mut self, k: &'static str, bad: &mut Bad) -> bool {
        let v = self.get(k);
        if v.is_some_and(|v| !v.is_boolean()) {
            bad.push(format!("{}: `{k}` is either true or false", self.at));
        }
        v.and_then(|v| v.as_bool()).unwrap_or(false)
    }
    fn text(&mut self, k: &'static str, must: bool, bad: &mut Bad) -> String {
        let v = self.get(k);
        let s = v.and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if v.is_some_and(|v| !v.is_string()) || must && s.is_empty() {
            bad.push(format!("{}: `{k}` has to be some words", self.at));
        }
        s
    }
    fn list(&mut self, k: &'static str, bad: &mut Bad) -> &'a [Value] {
        self.get(k).map_or(&[], |v| v.as_array().map_or_else(|| { bad.push(format!("{}: `{k}` has to be a list [ ]", self.at)); &[][..] }, |a| a))
    }
    // some of these, a number with each: { "food": 0.3, "fun": 0.1 }
    fn some<const K: usize>(&mut self, k: &'static str, of: &[&'static str; K], lo: f32, hi: f32, bad: &mut Bad) -> [f32; K] {
        let Some(v) = self.get(k) else { return [0.0; K] };
        let mut q = Part::new(format!("{}, {k}", self.at), v, bad);
        let o = std::array::from_fn(|i| q.num(of[i], Some(0.0), lo, hi, bad));
        q.end(bad);
        o
    }
    fn one(&mut self, k: &'static str, of: &[&str], bad: &mut Bad) -> Option<usize> {
        let w = self.text(k, true, bad);
        let i = of.iter().position(|a| *a == w);
        if i.is_none() && !w.is_empty() {
            bad.push(format!("{}: `{k}` is `{w}`, but has to be one of: {}", self.at, of.join(", ")));
        }
        i
    }
    fn words(&mut self, k: &'static str, bad: &mut Bad) -> Vec<String> {
        let at = self.at.clone();
        self.list(k, bad).iter().map(|w| w.as_str().map_or_else(|| { bad.push(format!("{at}: `{k}` is a list of words")); String::new() }, |w| w.trim().into())).collect()
    }
    fn end(self, bad: &mut Bad) {
        for k in self.v.as_object().iter().flat_map(|m| m.keys()).filter(|k| !self.asked.contains(&k.as_str())) {
            bad.push(format!("{}: nobody knows what `{k}` means. Known here: {}", self.at, self.asked.join(", ")));
        }
    }
}
fn times(p: &mut Part, bad: &mut Bad) -> Vec<Times> {
    let at = p.at.clone();
    p.list("more", bad).iter().enumerate().filter_map(|(i, v)| {
        let mut q = Part::new(format!("{at}, more {}", i + 1), v, bad);
        let w = q.text("if", true, bad);
        let of = |k: &str, l: &[&str], n: usize| w.strip_prefix(k).and_then(|f| l.iter().position(|g| *g == f)).map(|i| n + i);
        let fact = FACTS.iter().position(|f| *f == w).or(of("person.", &NEEDS, NEED)).or(of("skill.", &SKILLS, SKILL));
        if fact.is_none() {
            bad.push(format!("{}: `{w}` cannot be asked. Known: {}, person.<a need>, skill.<a skill>", q.at, FACTS.join(", ")));
        }
        let (from, to, times) = (q.num("from", None, -100.0, 3000.0, bad), q.num("to", None, -100.0, 3000.0, bad), q.num("times", None, 0.0, 20.0, bad));
        if from == to {
            bad.push(format!("{}: `from` and `to` are the same", q.at));
        }
        q.end(bad);
        fact.map(|fact| Times { fact, from, to, times })
    }).collect()
}
// from which hours on it is done, and between which it is usual. An hour over 24 is one of the next morning
fn hours(p: &mut Part, bad: &mut Bad) -> [u8; 48] {
    let mut o = [4; 48];
    for (k, else_) in [("usual", 1), ("hours", 0)] {
        let Some(v) = p.get(k) else { continue };
        let l: Vec<(f32, f32)> = v.as_array().map(|a| a.iter().filter_map(|w| Some((w.get(0)?.as_f64()? as f32, w.get(1)?.as_f64()? as f32))).collect()).unwrap_or_default();
        if l.is_empty() || l.iter().any(|w| !(0.0..24.0).contains(&w.0) || w.1 <= w.0 || w.1 > 30.0) {
            bad.push(format!("{}: `{k}` is a list of times of the day: [[6, 9.5], [18, 25]]", p.at));
            continue;
        }
        for (i, x) in o.iter_mut().enumerate() {
            let h = i as f32 * 0.5;
            if !l.iter().any(|w| (w.0..w.1).contains(&h) || (w.0..w.1).contains(&(h + 24.0))) {
                *x = else_.min(*x);
            }
        }
    }
    o
}
impl Offer {
    fn read(card: usize, name: &str, v: &Value, bad: &mut Bad) -> (Offer, String) {
        let mut p = Part::new(format!("{name}.json, an offer"), v, bad);
        let id = p.text("id", true, bad);
        p.at = format!("{name}.json, {id}");
        let does = if p.v.get("as").is_some() { p.one("as", &ASES.map(|a| a.0), bad).map_or(As::Plain, |i| ASES[i].1) } else { As::Plain };
        let at = p.at.clone();
        let (mut home, mut all) = ([0.0; M], [false; M]);
        if let Some(v) = p.get("home") {
            let mut q = Part::new(format!("{at}, home"), v, bad);
            for i in 0..M {
                all[i] = q.v.get(STOCKS[i]).is_some_and(|v| v == "all");
                if all[i] { q.asked.push(STOCKS[i]) } else { home[i] = q.num(STOCKS[i], Some(0.0), -30.0, 60.0, bad) }
            }
            q.end(bad);
        }
        let feel = |p: &mut Part, bad: &mut Bad| p.get("feel").map(|v| {
            let mut q = Part::new(format!("{at}, feel"), v, bad);
            let f = Feel { by: q.num("by", None, -0.6, 0.6, bad), hours: q.num("hours", Some(3.0), 0.2, 72.0, bad), p: q.num("p", Some(1.0), 0.01, 1.0, bad), says: q.text("says", true, bad) };
            q.end(bad);
            f
        });
        let feel = feel(&mut p, bad);
        let what = p.list("what", bad).iter().enumerate().map(|(i, v)| {
            let mut q = Part::new(format!("{at}, what {}", i + 1), v, bad);
            let w = What { name: q.text("name", true, bad), years: q.two("years", Some(EVER), 9999.0, bad), takes: q.num("takes", Some(1.0), 0.2, 4.0, bad), hard: q.num("hard", Some(0.0), 0.0, 1.0, bad), good: q.num("good", Some(0.5), 0.0, 1.0, bad), groceries: q.num("groceries", Some(1.0), 0.1, 3.0, bad) };
            q.end(bad);
            w
        }).collect();
        let wrong = p.list("wrong", bad).iter().enumerate().map(|(i, v)| {
            let mut q = Part::new(format!("{at}, wrong {}", i + 1), v, bad);
            let w = Wrong { p: q.num("p", None, 0.0, 0.5, bad), says: q.text("says", true, bad), feel: q.num("feel", Some(0.0), -0.6, 0.6, bad), hours: q.num("hours", Some(3.0), 0.2, 72.0, bad), gives: q.some("gives", &NEEDS, -1.0, 1.0, bad), home: q.some("home", &STOCKS, -30.0, 60.0, bad), breaks: q.yes("breaks", bad), more: times(&mut q, bad) };
            q.end(bad);
            w
        }).collect();
        let skill = p.v.get("skill").is_some().then(|| p.one("skill", &SKILLS, bad)).flatten();
        let mut o = Offer {
            needs: 0, stocks: 0, card, does, home, all, feel, what, wrong, skill,
            years: p.two("years", Some(EVER), 9999.0, bad), says: p.text("says", true, bad), counts: p.one("counts", &USES, bad).unwrap_or(0), takes: p.two("takes", None, 1440.0, bad), gives: p.some("gives", &NEEDS, -2.0, 2.0, bad), joy: p.num("joy", Some(0.0), -1.0, 1.0, bad),
            tends: p.some("tends", &["food", "sleep", "wash", "company"], 0.0, 1.0, bad), ages: p.two("ages", Some((0.0, 18.0)), 18.0, bad),
            costs: p.num("costs", Some(0.0), 0.0, 500.0, bad), hours: hours(&mut p, bad), every: p.num("every", Some(0.0), 0.0, 9000.0, bad), urge: p.num("urge", Some(0.0), 0.0, 2.0, bad), once: p.yes("once", bad), kids: p.yes("kids", bad), draw: p.some("draw", &TRAITS, -1.0, 1.0, bad),
            age: p.two("age", Some((18.0, 120.0)), 120.0, bad), learns: p.num("learns", Some(0.0), 0.0, 0.1, bad), join: p.num("join", Some(0.0), 0.0, 30.0, bad) as u8, shuts: p.yes("shuts", bad), noise: p.num("noise", Some(0.0), 0.0, 1.0, bad),
            strain: p.num("strain", Some(0.0), 0.0, 1.0, bad), whole: p.yes("whole", bad), runs: p.num("runs", Some(0.0), 0.0, 600.0, bad), outside: p.yes("outside", bad), then: None, more: times(&mut p, bad), whom: vec![], id,
        };
        o.needs = (0..N).filter(|k| o.gives[*k] != 0.0).fold(0, |a, k| a | 1 << k);
        o.stocks = (0..M).filter(|k| o.home[*k] != 0.0 || o.all[*k]).fold(0, |a, k| a | 1 << k);
        (o.whom, o.more) = std::mem::take(&mut o.more).into_iter().partition(|m| WHOM.contains(&m.fact));
        let then = p.text("then", false, bad);
        if o.urge > 0.0 && o.every == 0.0 {
            bad.push(format!("{at}: `urge` without `every`: after how many hours is it due?"));
        }
        if o.learns > 0.0 && o.skill.is_none() {
            bad.push(format!("{at}: `learns` what? `skill` is missing"));
        }
        if o.says.contains("{what}") == o.what.is_empty() {
            bad.push(format!("{at}: {{what}} in `says` and the list `what` belong together"));
        }
        if o.says.contains("{child}") != (o.tends != [0.0; 4]) || o.says.contains("{thing}") != (o.does == As::Mend) {
            bad.push(format!("{at}: `says` has to name the {{child}} it `tends`, or the {{thing}} it mends"));
        }
        if o.says.ends_with('.') {
            bad.push(format!("{at}: `says` goes on after a name, \"takes a shower\", and has no full stop"));
        }
        if o.does == As::Cook && o.what.is_empty() {
            bad.push(format!("{at}: whoever cooks, cooks something: `what` is missing"));
        }
        let some = |l: &[f32]| l.iter().any(|x| *x != 0.0);
        if o.does == As::Plain && !some(&o.gives) && !some(&o.home) && !some(&o.tends) && !o.all.contains(&true) && o.urge == 0.0 && o.joy == 0.0 {
            bad.push(format!("{at}: nothing comes of it (`gives`, `home`, `tends`, `every` with `urge`, `joy`). Nobody would ever do it"));
        }
        if o.hours.iter().all(|h| *h == 0) {
            bad.push(format!("{at}: there is no hour at which it can be done"));
        }
        p.end(bad);
        (o, then)
    }
}
impl Cards {
    pub fn read(files: &[(String, String)]) -> Result<Cards, Bad> {
        let (mut c, mut bad) = (Cards::default(), vec![]);
        let (mut then, mut unless): (Vec<String>, Vec<Vec<String>>) = (vec![], vec![]);
        let kinds: Vec<[&str; 2]> = TRADES.iter().map(|t| t.name).collect();
        for (file, text) in files {
            let v: Value = match serde_json::from_str(text) {
                Ok(v) => v,
                Err(e) => { bad.push(format!("{file}.json: {e}")); continue }
            };
            let b = &mut bad;
            let mut p = Part::new(format!("{file}.json"), &v, b);
            let town = p.v.get("place").is_some();
            let name = p.text(if town { "place" } else { "thing" }, true, b);
            if name.replace([' ', '\''], "-") != *file {
                b.push(format!("{file}.json: the file of `{name}` has to be called {}.json", name.replace([' ', '\''], "-")));
            }
            let first = c.offers.len();
            for v in p.list("offers", b) {
                let (o, t) = Offer::read(c.all.len(), file, v, b);
                if c.by.insert(o.id.clone(), c.offers.len()).is_some() {
                    b.push(format!("{file}.json: something is already called `{}`", o.id));
                }
                c.offers.push(o);
                then.push(t);
            }
            if c.offers.len() == first {
                b.push(format!("{file}.json: `offers` is empty: nobody can do anything with it"));
            }
            let mut shut = [false; 7];
            for w in p.list("shut", b) {
                match DAYS.iter().position(|d| w == d) { Some(i) => shut[i] = true, None => b.push(format!("{file}.json: `shut` is {w}, but has to be days: {}", DAYS.join(", "))) }
            }
            let at: Vec<usize> = p.list("at", b).iter().filter_map(|w| {
                let k = kinds.iter().position(|k| k.iter().any(|k| w == k));
                if k.is_none() { b.push(format!("{file}.json: there is no kind of business called {w}")) }
                k
            }).collect();
            let people = if town { p.num("people", Some(0.0), 0.0, 1e6, b) } else { 0.0 };
            let (own, anywhere) = (p.yes("own", b), p.yes("anywhere", b));
            if town && [!at.is_empty(), people > 0.0, own, anywhere].iter().filter(|x| **x).count() != 1 {
                b.push(format!("{file}.json: a place is either at a kind of business (`at`), or in every town with so many `people`, or where somebody works (`own`), or `anywhere`"));
            }
            let k = Card {
                looks: p.text("looks", !town, b), about: p.text("about", true, b), town, at, people, own, anywhere, shut,
                room: if town { 0 } else { p.one("room", &ROOMS, b).unwrap_or(0) }, each: if !town && p.v.get("each").is_some() { p.one("each", &EACHES.map(|e| e.0), b).map_or(Each::Home, |i| EACHES[i].1) } else { Each::Home },
                years: p.two("years", Some(EVER), 9999.0, b), spreads: p.num("spreads", Some(0.0), 0.0, 150.0, b), unless: vec![],
                from: p.num("from", Some(0.0), 0.0, 1.0, b), love: p.some("love", &TRAITS, -1.0, 1.0, b), shares: p.num("shares", Some(1.0), 0.0, 1.0, b), price: p.num("price", if town { Some(0.0) } else { None }, 0.0, 5000.0, b),
                lasts: p.num("lasts", if town { Some(99.0) } else { None }, 0.1, 99.0, b), breaks: p.num("breaks", Some(0.0), 0.0, 6.0, b), missed: p.num("missed", Some(0.5), 0.0, 5.0, b), good: p.num("good", Some(0.0), 0.0, 1.0, b), offers: first..c.offers.len(), name,
            };
            unless.push(p.words("unless", b));
            p.end(b);
            c.all.push(k);
        }
        for (i, l) in unless.iter().enumerate() {
            for w in l {
                match c.all.iter().position(|k| k.name == *w && !k.town) {
                    // (one that needs the other not to be there cannot be needed not to be there by it)
                    Some(k) if k != i && !unless[k].contains(&c.all[i].name) => c.all[i].unless.push(k),
                    _ => bad.push(format!("{}.json: `unless` there is a {w}? There is no such thing, or it says the same of this one", c.all[i].name)),
                }
            }
        }
        for (i, t) in then.iter().enumerate().filter(|t| !t.1.is_empty()) {
            c.offers[i].then = c.by.get(t).copied();
            if c.offers[i].then.is_none() {
                bad.push(format!("{}: `then` is `{t}`, but nothing is called so", c.offers[i].id));
            }
        }
        // what would stop the program in the first home that is a little different, or keep somebody at it for good
        for (k, o) in c.offers.iter().enumerate() {
            if o.tends != [0.0; 4] && (c.all[o.card].town || c.all[o.card].each != Each::Child) {
                bad.push(format!("{}: only a thing with \"each\": \"child\" can tend one", o.id));
            }
            let (mut next, mut n) = (o.then, 0);
            while let Some(x) = next.filter(|x| *x != k && n < 9) {
                (next, n) = (c.offers[x].then, n + 1);
            }
            if next.is_some() {
                bad.push(format!("{}: `then` leads back to where it began, and nobody would ever get away from it", o.id));
            }
        }
        // what the program cannot do without
        for (w, a, to) in [("sleep", As::Sleep, &mut c.sleep), ("walk", As::Way, &mut c.walk), ("work", As::Work, &mut c.work), ("wait", As::Wait, &mut c.wait), ("eat a meal", As::Eat, &mut c.eat), ("sit about", As::Idle, &mut c.idle)] {
            *to = c.by.get(w).copied().unwrap_or(0);
            if c.by.get(w).is_none_or(|i| c.offers[*i].does != a) {
                bad.push(format!("no card has the offer `{w}` with \"as\": \"{}\"", ASES.iter().find(|x| x.1 == a).unwrap().0));
            }
        }
        for o in c.offers.iter().filter(|o| !o.what.is_empty()) {
            let k = &c.all[o.card];
            let (from, to) = (o.years.0.max(k.years.0).max(1700.0) as i32, o.years.1.min(k.years.1).min(2100.0) as i32);
            if let Some(y) = (from..=to).find(|y| !o.what.iter().any(|w| (w.years.0..=w.years.1).contains(&(*y as f32)))) {
                bad.push(format!("{}: in {y} there is nothing in the list `what`", o.id));
            }
        }
        c.quick = c.offers.iter().map(Quick::of).collect();
        if bad.is_empty() { Ok(c) } else { Err(bad) }
    }
    pub fn folder(dir: &Path) -> Result<Cards, Bad> {
        let mut l: Vec<(String, String)> = vec![];
        for f in std::fs::read_dir(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            l.push((f.file_stem().unwrap_or_default().to_string_lossy().into(), std::fs::read_to_string(&f).map_err(|e| vec![format!("{}: {e}", f.display())])?));
        }
        l.sort();
        Cards::read(&l)
    }
    // whether anybody does it in that year
    pub fn known(&self, offer: usize, year: i32) -> bool {
        let (o, y) = (&self.offers[offer], year as f32);
        (o.years.0..=o.years.1).contains(&y) && { let k = self.card(offer).years; (k.0..=k.1).contains(&y) }
    }
    pub fn id(&self, offer: &str) -> usize {
        self.by[offer]
    }
    pub fn card(&self, offer: usize) -> &Card {
        &self.all[self.offers[offer].card]
    }
}
static CARDS: OnceLock<Cards> = OnceLock::new();
// LIFE=<folder>: the cards in it instead of those in the program, so that one can be tried without building anything
pub fn cards() -> &'static Cards {
    CARDS.get_or_init(|| {
        let own = || Cards::read(&LIFE.iter().map(|f| (f.0.to_string(), f.1.to_string())).collect::<Vec<_>>());
        std::env::var("LIFE").map_or_else(|_| own(), |d| Cards::folder(d.as_ref())).unwrap_or_else(|w| panic!("the cards of worldsim/life:\n{}", w.join("\n")))
    })
}
