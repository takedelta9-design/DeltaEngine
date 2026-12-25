// Jobs as cards. A card says what turns up in the world that somebody has to see to (`works`), what comes of it when it is done well, badly or not at
// all, and what can happen to whoever does it (`dangers`). It is a file in worldsim/jobs/, no code. What the words mean is the same for all of them and
// is worked out in lives.rs; a card can only name causes and what they do, never a story. The words are explained in docs/JOBS.md.
use super::trades::TRADES;
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/cards.rs")); // FILES: name and text of every card

// what can be asked about whoever or whatever it happens to
pub const FACTS: [&str; 71] = [
    "year", "person.age", "person.woman", "person.purse", "person.kids", "person.alone", "person.lame", "person.bold", "person.warm", "person.hard", "person.curious", "person.hot", "person.grief", "person.joy", "person.fear",
    "person.anger", "person.pride", "person.shame", "person.weary", "person.works", "home.age", "home.wear", "home.people", "home.children", "place.people", "place.coast", "place.river", "place.warm", "place.rain", "place.sick",
    "place.idle", "place.hills", "place.woods", "firm.people", "firm.money", "firm.age", "worker.skill", "worker.years",
    // the same as `person.`, of whoever is reached; only where something comes of it
    "who.age", "who.woman", "who.purse", "who.kids", "who.alone", "who.lame", "who.bold", "who.warm", "who.hard", "who.curious", "who.hot", "who.grief", "who.joy", "who.fear", "who.anger", "who.pride", "who.shame", "who.weary",
    "who.works", "case.dead", "who.client",
    // about whoever does it; about the year, the same for a whole region
    "worker.boss", "worker.name", "place.harvest", "place.frost", "place.gales",
    // did anybody come, and how many; about the other one, who can be dead
    "case.came", "case.hands", "other.dead", "other.violent", "other.tie", "worker.tie", "who.worker",
];
// All that `person.` has can be asked of whoever does it and of the other one as well: this + 20 for the other + the number in FACTS
pub const OF: usize = 500;
// what really happens and starts a work by itself: then `rate` is the chance that it does
pub const EVENTS: [&str; 11] = ["never", "birth", "wedding", "death", "violent death", "new home", "moving in", "new business", "broke", "illness", "out of work"];
// what can be marked, and how it is asked for: "home.mark/water". And how many of a job there are: "place.job/watchman"
const MARKED: [&str; 8] = ["person", "who", "home", "place", "firm", "worker", "other", "who.home"];
pub const MARK: usize = 1000; // the fact is this + 8 * the name + what is marked
pub const MANY: usize = 1_000_000; // this + the name of the job
pub const IS: usize = 2_000_000; // "person.is/miner": this + 8 * the name of the job + who, as in MARKED
pub const KIND: usize = 3_000_000; // "firm.is/Mine", "place.has/Mine": this + 2 * the kind of business + 1 for the place
static NAMES: std::sync::Mutex<[Vec<String>; 2]> = std::sync::Mutex::new([vec![], vec![]]);
pub(super) fn name(list: usize, w: &str) -> usize {
    let l = &mut NAMES.lock().unwrap_or_else(|e| e.into_inner())[list];
    l.iter().position(|n| n == w).unwrap_or_else(|| { l.push(w.into()); l.len() - 1 })
}
pub fn marks() -> Vec<String> {
    NAMES.lock().unwrap_or_else(|e| e.into_inner())[0].clone()
}
pub fn asked_jobs() -> Vec<String> {
    NAMES.lock().unwrap_or_else(|e| e.into_inner())[1].clone()
}
// when it is known: 0 from the start, 1 as soon as something has started it (the other one), 2 when somebody has come, 3 when something has come of it
fn since(fact: usize) -> usize {
    let of = |k: usize| [0, 3, 0, 0, 0, 2, 1, 3][k];
    match fact {
        KIND.. => 0,
        IS.. => of((fact - IS) % 8),
        MANY.. => 0,
        MARK.. => of((fact - MARK) % 8),
        OF.. => if fact >= OF + 20 { 1 } else { 2 },
        _ => FACTS.get(fact).map_or(0, |f| match f.split('.').next() { Some("who" | "case") => 3, Some("worker") => 2, Some("other") => 1, _ => 0 }),
    }
}
pub const FEELINGS: [&str; 7] = ["grief", "joy", "fear", "anger", "pride", "shame", "weary"];
// what a feeling can be about. Who fears one of these keeps away from all work and all help that has to do with it
pub const THINGS: [&str; 44] = [
    "water", "fire", "height", "dark", "machine", "blade", "animal", "dog", "horse", "cattle", "wolf", "sea", "river", "storm", "cold", "sickness", "blood", "doctor", "medicine", "crowd", "stranger", "night", "road", "mine", "gas",
    "power", "drink", "debt", "law", "school", "faith", "child", "birth", "grave", "forest", "gun", "house", "noise", "food", "money", "work", "family", "tools", "poison",
];
pub const TRAITS: [&str; 5] = ["bold", "warm", "hard", "curious", "hot"];
const SEASONS: [&str; 5] = ["any", "winter", "spring", "summer", "autumn"];
const EVER: f32 = 999.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum To { Person, Home, Firm, Place }
const TOS: [(&str, To); 4] = [("person", To::Person), ("home", To::Home), ("firm", To::Firm), ("place", To::Place)];
// whom something that comes of it reaches
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who { Client, Family, Street, Worker, Kin, Mates, Boss, All, Other, Crew, Staff, Relatives, Bereaved, Place, Above }
const WHOS: [(&str, Who); 13] = [("staff", Who::Staff), ("relatives", Who::Relatives), ("bereaved", Who::Bereaved), ("client", Who::Client), ("family", Who::Family), ("street", Who::Street), ("worker", Who::Worker), ("kin", Who::Kin), ("mates", Who::Mates), ("boss", Who::Boss), ("all", Who::All), ("other", Who::Other), ("crew", Who::Crew)];

// it is this many times as likely once the fact has gone from `from` to `to`, and in between it is in between
#[derive(Clone, Copy)]
pub struct Times { pub fact: usize, pub from: f32, pub to: f32, pub times: f32 }
pub enum Do {
    Feel { what: usize, by: f32, of: usize },
    Hurt { days: (f32, f32), lasting: f32 },
    Kill(String, usize),  // how: "in a fall from a roof", and which of CAUSES; 0: what it has to do with tells
    Wear(f32),            // of the home: 0 like new, 1 a ruin
    Pay(f32),             // days' pay from whoever did the work to them; less than 0: the other way
    Tie(f32),             // what they think of whoever did it (or of `to`), and the other way round
    Purse(f32),           // days' pay into their own purse or out of it; from or to `to`, else nobody
    Need(String, String), // another job's work turns up because of this one
    Learn(f32),
    Name(f32),            // what is said about whoever did it
    News(f32, String),
    Till(f32),                             // days' pay into the till of their business, or out of it; nobody gets or pays it
    Ease { what: usize, by: f32 },         // a feeling gets weaker
    Mark { what: usize, on: usize, years: f32 }, // stays true for so long
    Leave(bool),                           // the work: true sent away, false of their own accord
    Shut(f32),                             // their business stands still for so many days, without wages
    Fewer(f32),                            // this share of its people is let go
}
pub const CAUSES: [&str; 8] = ["", "accident", "illness", "childbed", "heart", "drowned", "fire", "hunger"];
// whose name stands in a text: the first one as {by}, the second as {and}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Name { By, Other, Client }
fn names(says: &str, at: &str, wrong: &mut Wrong) -> (String, Vec<Name>) {
    let mut l: Vec<(usize, &str, Name)> = [("{by}", Name::By), ("{other}", Name::Other), ("{client}", Name::Client)].into_iter().filter_map(|(w, n)| says.find(w).map(|i| (i, w, n))).collect();
    l.sort_by_key(|n| n.0);
    if l.len() > 2 {
        wrong.push(format!("{at}: `says` can name two people, not three"));
        l.truncate(2);
    }
    let t = l.iter().enumerate().fold(says.to_string(), |t, (i, n)| t.replace(n.1, ["{1}", "{2}"][i]));
    (t.replace("{1}", "{by}").replace("{2}", "{and}"), l.iter().map(|n| n.2).collect())
}
// `so` and `not` go on from the effect `from`: 0 the last one that stands by itself, else the one that is called so
pub struct Effect {
    pub act: Do, pub who: Who, pub so: bool, pub not: bool, pub from: usize, pub call: usize, pub after: (f32, f32), pub names: Vec<Name>, pub to: Option<Who>, pub same: bool, pub nobody: bool, pub share: f32,
    pub p: f32, pub more: Vec<Times>, pub says: String,
}
pub struct Work {
    pub id: String,
    pub to: To,
    pub rate: f32, // how often a year, for each of them
    pub when: usize, // what starts it, of EVENTS; 0: by itself, so often
    pub years: (f32, f32),
    pub season: usize,
    pub more: Vec<Times>,
    pub days: f32,  // it takes somebody who knows how
    pub hands: u8,
    pub wait: f32,  // so many days before it is too late
    pub costs: f32, // what it takes besides the work, in days' pay
    pub risk: f32,  // that it is done badly, by somebody of middling skill
    pub risk_more: Vec<Times>, // here whoever does it is known
    pub days_more: Vec<Times>,
    pub costs_more: Vec<Times>,
    pub alone: f32, // how well they do it themselves when nobody comes: 0 they cannot
    pub dues: bool, // the place pays, not whoever needs it
    pub urgent: bool, // everything else is dropped for it
    pub near: Vec<String>, // who else can do this one; empty: as the card says
    pub at: u32, // only where there is one of these kinds of business, a bit each; 0: anywhere
    pub around: bool, // or in one of the places around
    pub of: Vec<usize>,
    pub says: String,
    pub names: Vec<Name>,
    pub done: Vec<Effect>,
    pub bad: Vec<Effect>,
    pub undone: Vec<Effect>,
}
pub struct Danger { pub id: String, pub rate: f32, pub years: (f32, f32), pub season: usize, pub more: Vec<Times>, pub of: Vec<usize>, pub says: String, pub names: Vec<Name>, pub then: Vec<Effect> }
pub struct Card {
    pub job: String,
    pub about: String,
    pub titles: Vec<(String, Option<usize>)>, // and at which kind of business, where two share a word
    pub years: f32,         // until somebody has learnt it
    pub age: (f32, f32),    // nobody younger or older is taken on for it
    pub grows: Option<(String, f32)>, // after so many years they do this job instead, at the same business
    pub taught: bool,       // only beside somebody who can, or at a school
    pub near: Vec<String>,  // jobs that can do some of it when there is nobody else
    pub draw: [f32; 5],     // who is drawn to it
    pub hours: (f32, f32),
    pub of: Vec<usize>,     // what it has to do with
    pub works: Vec<Work>,
    pub dangers: Vec<Danger>,
}
// one { } of a card. What was asked for is remembered, so that a word that means nothing is found
pub(super) struct Part<'a> { pub(super) at: String, v: &'a Value, asked: Vec<&'static str> }
pub(super) type Wrong = Vec<String>;
impl<'a> Part<'a> {
    pub(super) fn new(at: String, v: &'a Value, wrong: &mut Wrong) -> Part<'a> {
        if !v.is_object() {
            wrong.push(format!("{at}: this has to be a {{ }}"));
        }
        Part { at, v, asked: vec![] }
    }
    pub(super) fn get(&mut self, k: &'static str) -> Option<&'a Value> {
        self.asked.push(k);
        self.v.get(k)
    }
    pub(super) fn num(&mut self, k: &'static str, usual: Option<f32>, lo: f32, hi: f32, wrong: &mut Wrong) -> f32 {
        let at = &self.at.clone();
        match (self.get(k), usual) {
            (None, Some(u)) => u,
            (None, None) => { wrong.push(format!("{at}: `{k}` is missing, a number from {lo} to {hi}")); lo }
            (Some(v), _) => match v.as_f64().map(|v| v as f32).filter(|v| (lo..=hi).contains(v)) {
                Some(v) => v,
                None => { wrong.push(format!("{at}: `{k}` is {v}, but has to be a number from {lo} to {hi}")); lo }
            },
        }
    }
    pub(super) fn two(&mut self, k: &'static str, usual: (f32, f32), hi: f32, wrong: &mut Wrong) -> (f32, f32) {
        let Some(v) = self.get(k) else { return usual };
        let n: Vec<f32> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect()).unwrap_or_default();
        if n.len() == 2 && n[0] >= 0.0 && n[0] <= n[1] && n[1] <= hi {
            return (n[0], n[1]);
        }
        wrong.push(format!("{}: `{k}` is {v}, but has to be two numbers from 0 to {hi}, the smaller one first", self.at));
        usual
    }
    pub(super) fn yes(&mut self, k: &'static str, wrong: &mut Wrong) -> bool {
        let v = self.get(k);
        if v.is_some_and(|v| !v.is_boolean()) {
            wrong.push(format!("{}: `{k}` is either true or false", self.at));
        }
        v.and_then(|v| v.as_bool()).unwrap_or(false)
    }
    pub(super) fn text(&mut self, k: &'static str, must: bool, wrong: &mut Wrong) -> String {
        let v = self.get(k);
        let s = v.and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if v.is_some_and(|v| !v.is_string()) || must && s.is_empty() {
            wrong.push(format!("{}: `{k}` has to be some words", self.at));
        }
        s
    }
    pub(super) fn list(&mut self, k: &'static str, wrong: &mut Wrong) -> &'a [Value] {
        match self.get(k) {
            None => &[],
            Some(v) => v.as_array().map(|a| a.as_slice()).unwrap_or_else(|| { wrong.push(format!("{}: `{k}` has to be a list [ ]", self.at)); &[] }),
        }
    }
    fn words(&mut self, k: &'static str, wrong: &mut Wrong) -> Vec<String> {
        self.list(k, wrong).iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect()
    }
    // words out of a list of those that are known
    fn known(&mut self, k: &'static str, all: &[&str], wrong: &mut Wrong) -> Vec<usize> {
        let at = self.at.clone();
        self.words(k, wrong).iter().filter_map(|w| find(w, all, &format!("{at}: `{k}`"), wrong)).collect()
    }
    pub(super) fn end(self, wrong: &mut Wrong) {
        for k in self.v.as_object().iter().flat_map(|m| m.keys()).filter(|k| !self.asked.contains(&k.as_str())) {
            wrong.push(format!("{}: nobody knows what `{k}` means. Known here: {}", self.at, self.asked.join(", ")));
        }
    }
}
pub(super) fn find(w: &str, all: &[&str], at: &str, wrong: &mut Wrong) -> Option<usize> {
    let i = all.iter().position(|a| *a == w);
    if i.is_none() {
        wrong.push(format!("{at}: `{w}` is not one of: {}", all.join(", ")));
    }
    i
}
pub(super) fn times(p: &mut Part, key: &'static str, wrong: &mut Wrong) -> Vec<Times> {
    let at = p.at.clone();
    p.list(key, wrong).iter().enumerate().filter_map(|(i, v)| {
        let mut q = Part::new(format!("{at}, {key} {}", i + 1), v, wrong);
        let fact = q.text("if", true, wrong);
        let fact = match fact.split_once('/') {
            Some(("place.job", w)) => Some(MANY + name(1, w.trim())),
            Some((k @ ("firm.is" | "place.has"), w)) => match TRADES.iter().position(|t| t.name.contains(&w.trim())) {
                Some(n) => Some(KIND + 2 * n + (k == "place.has") as usize),
                None => { wrong.push(format!("{}: there is no kind of business called `{w}`", q.at)); None }
            },
            Some((k, w)) if k.ends_with(".is") => match MARKED.iter().position(|m| *m == k.trim_end_matches(".is")).filter(|k| [0, 1, 5, 6].contains(k)) {
                Some(k) => Some(IS + 8 * name(1, w.trim()) + k),
                None => { wrong.push(format!("{}: `{k}/` is not known; person.is/, who.is/, worker.is/, other.is/ and firm.is/ are", q.at)); None }
            },
            Some((k, w)) if k.ends_with(".mark") => find(k.trim_end_matches(".mark"), &MARKED, &q.at, wrong).map(|k| MARK + 8 * name(0, w.trim()) + k),
            _ => {
                let of = |k: &str, n: usize| fact.strip_prefix(k).and_then(|f| FACTS.iter().position(|g| *g == format!("person.{f}"))).map(|i| OF + n + i);
                FACTS.iter().position(|f| *f == fact).or(of("worker.", 0)).or(of("other.", 20)).or_else(|| find(&fact, &FACTS, &q.at, wrong))
            }
        };
        let (from, to) = (q.num("from", None, -1e6, 1e6, wrong), q.num("to", None, -1e6, 1e6, wrong));
        let times = q.num("times", None, 0.0, 50.0, wrong);
        if from == to {
            wrong.push(format!("{}: `from` and `to` are the same", q.at));
        }
        q.end(wrong);
        fact.map(|fact| Times { fact, from, to, times })
    }).collect()
}
const ACTS: [&str; 17] = ["feel", "hurt", "kill", "wear", "pay", "tie", "need", "learn", "name", "news", "till", "ease", "mark", "purse", "leave", "shut", "fewer"];
fn effects(p: &mut Part, k: &'static str, wrong: &mut Wrong) -> Vec<Effect> {
    let at = p.at.clone();
    let mut called: Vec<String> = vec![String::new()];
    p.list(k, wrong).iter().enumerate().filter_map(|(i, v)| {
        let mut q = Part::new(format!("{at}, {k} {}", i + 1), v, wrong);
        let is: Vec<&str> = ACTS.iter().copied().filter(|a| v.get(a).is_some()).collect();
        q.asked.extend(ACTS);
        if is.len() != 1 {
            wrong.push(format!("{}: has to have exactly one of: {}", q.at, ACTS.join(", ")));
            return None;
        }
        let (mut after, mut on) = ((1.0, 5.0), 0);
        let act = match is[0] {
            "feel" => {
                let (w, by, of) = (q.text("feel", true, wrong), q.num("by", None, 0.02, 1.0, wrong), q.text("of", true, wrong));
                Do::Feel { what: find(&w, &FEELINGS, &q.at, wrong)?, by, of: find(&of, &THINGS, &q.at, wrong)? }
            }
            "hurt" => Do::Hurt { days: q.two("hurt", (1.0, 1.0), 365.0, wrong), lasting: q.num("lasting", Some(0.0), -0.5, 1.0, wrong) },
            "kill" => { let (t, c) = (q.text("kill", true, wrong), q.text("cause", false, wrong)); Do::Kill(t, find(&c, &CAUSES, &q.at, wrong)?) }
            "wear" => Do::Wear(q.num("wear", None, -1.0, 1.0, wrong)),
            "pay" => Do::Pay(q.num("pay", None, -2000.0, 2000.0, wrong)),
            "tie" => Do::Tie(q.num("tie", None, -1.0, 1.0, wrong)),
            "need" => {
                let w = q.text("need", true, wrong);
                let Some((a, b)) = w.split_once('/') else { wrong.push(format!("{}: `need` is written \"job/work\"", q.at)); return None };
                after = q.two("after", after, 14600.0, wrong);
                Do::Need(a.trim().into(), b.trim().into())
            }
            "till" => Do::Till(q.num("till", None, -5000.0, 5000.0, wrong)),
            "ease" => {
                let w = q.text("ease", true, wrong);
                Do::Ease { what: find(&w, &FEELINGS, &q.at, wrong)?, by: q.num("by", None, 0.02, 1.0, wrong) }
            }
            "mark" => {
                let (w, k) = (q.text("mark", true, wrong), q.text("on", false, wrong));
                on = find(if k.is_empty() { "home" } else { &k }, &MARKED[..5], &q.at, wrong)?;
                Do::Mark { what: name(0, &w), on, years: q.num("for", Some(EVER), 0.0, EVER, wrong) }
            }
            "purse" => Do::Purse(q.num("purse", None, -2000.0, 2000.0, wrong)),
            "leave" => {
                let w = q.text("leave", true, wrong);
                Do::Leave(find(&w, &["quits", "sacked"], &q.at, wrong)? == 1)
            }
            "shut" => Do::Shut(q.num("shut", None, 1.0, 200.0, wrong)),
            "fewer" => Do::Fewer(q.num("fewer", None, 0.01, 0.9, wrong)),
            "learn" => Do::Learn(q.num("learn", None, 0.0, 0.5, wrong)),
            "name" => Do::Name(q.num("name", None, -1.0, 1.0, wrong)),
            _ => { let t = q.text("news", true, wrong); Do::News(q.num("weight", None, 0.1, 2.5, wrong), t) }
        };
        // a death that is certain each time would be a story, not a danger
        let hi = if matches!(act, Do::Kill(..)) { 0.6 } else { 1.0 };
        // `true`, or what the effect it goes on from is called
        let mut from = 0;
        let mut on_from = |q: &mut Part, k: &'static str, wrong: &mut Wrong| match q.get(k) {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => match called.iter().position(|c| c == s) {
                Some(n) if n > 0 => { from = n; true }
                _ => { wrong.push(format!("{}: `{k}`: nothing above is called `{s}`. An effect gets a name with `\"call\": \"...\"`", q.at)); false }
            },
            Some(_) => { wrong.push(format!("{}: `{k}` is true, or what an effect above is called", q.at)); false }
        };
        let (so, not) = (on_from(&mut q, "so", wrong), on_from(&mut q, "else", wrong));
        let call = q.text("call", false, wrong);
        let call = if call.is_empty() { 0 } else if called.contains(&call) { wrong.push(format!("{}: `{call}` is there twice", q.at)); 0 } else { called.push(call); called.len() - 1 };
        if (so || not) && i == 0 || so && not {
            wrong.push(format!("{}: `so` and `else` go on from the effect above: one of them, and not in the first one", q.at));
        }
        let free = matches!(act, Do::Wear(_) | Do::Name(_) | Do::News(..));
        let who = q.text("who", !free && !so && !not && !matches!(act, Do::Need(..) | Do::Mark { .. }), wrong);
        let who = if on == 3 {
            Who::Place // the place is marked
        } else if (so || not) && !free && who.is_empty() {
            Who::Above
        } else if !who.is_empty() { WHOS[find(&who, &WHOS.map(|w| w.0), &q.at, wrong)?].1 } else if matches!(act, Do::Need(..)) { Who::Place } else { Who::Client };
        let share = q.num("share", if who == Who::All { None } else { Some(1.0) }, 0.0001, 1.0, wrong);
        let says = q.text("says", false, wrong);
        let (says, names) = names(&says, &q.at, wrong);
        // who it is between, or who goes along
        let (mut to, mut same, mut nobody) = (None, false, false);
        if matches!(act, Do::Tie(_) | Do::Purse(_) | Do::Need(..)) {
            let k = if matches!(act, Do::Need(..)) { "with" } else { "to" };
            let w = q.text(k, false, wrong);
            nobody = k == "with" && w == "nobody";
            if !w.is_empty() && !nobody {
                to = Some([Who::Client, Who::Worker, Who::Other, Who::Boss][find(&w, &["client", "worker", "other", "boss"], &q.at, wrong)?]);
            }
            same = k == "with" && q.yes("same", wrong);
        }
        let e = Effect { act, who, so, not, from, call, after, names, to, same, nobody, share, p: q.num("p", if hi < 1.0 { None } else { Some(1.0) }, 0.0, hi, wrong), more: times(&mut q, "more", wrong), says };
        q.end(wrong);
        Some(e)
    }).collect()
}
impl Card {
    pub fn read(name: &str, text: &str, wrong: &mut Wrong) -> Option<Card> {
        let v: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => { wrong.push(format!("{name}.json: {e}")); return None }
        };
        let mut p = Part::new(format!("{name}.json"), &v, wrong);
        let job = p.text("job", true, wrong);
        if job.replace([' ', '\''], "-") != name {
            wrong.push(format!("{name}.json: the file of `{job}` has to be called {}.json", job.replace([' ', '\''], "-")));
        }
        let kinds: Vec<[&str; 2]> = TRADES.iter().map(|t| t.name).collect();
        let titles: Vec<(String, Option<usize>)> = p.words("titles", wrong).iter().map(|t| match t.split_once(" at ") {
            Some((a, b)) => {
                let k = kinds.iter().position(|k| k.contains(&b));
                if k.is_none() {
                    wrong.push(format!("{name}.json: there is no kind of business called `{b}`"));
                }
                (a.to_string(), k)
            }
            None => (t.clone(), None),
        }).collect();
        if titles.is_empty() {
            wrong.push(format!("{name}.json: `titles` names at least one title of the game"));
        }
        for (t, k) in &titles {
            if !slots().any(|s| s.word == t && k.map_or(true, |k| k == s.kind)) {
                wrong.push(format!("{name}.json: `{t}` is no title in trades.rs{}", if k.is_some() { " at that business" } else { "" }));
            }
        }
        let mut draw = [0.0; 5];
        if let Some(d) = p.get("draw") {
            let mut q = Part::new(format!("{name}.json, draw"), d, wrong);
            (0..5).for_each(|i| draw[i] = q.num(TRAITS[i], Some(0.0), -1.0, 1.0, wrong));
            q.end(wrong);
        }
        let age = if p.v.get("age").is_some_and(|a| a.is_array()) { p.two("age", (0.0, 99.0), 99.0, wrong) } else { (p.num("age", Some(0.0), 0.0, 40.0, wrong), 99.0) };
        let grows = p.get("grows").and_then(|g| match (g.get(0).and_then(|w| w.as_str()), g.get(1).and_then(|n| n.as_f64())) {
            (Some(w), Some(n)) if (0.5..=30.0).contains(&n) => Some((w.to_string(), n as f32)),
            _ => { wrong.push(format!("{name}.json: `grows` is a job and after how many years: [\"joiner\", 4]")); None }
        });
        let mut c = Card {
            age, grows,
            job, titles, draw, about: p.text("about", true, wrong), years: p.num("years", None, 0.1, 12.0, wrong), taught: p.yes("taught", wrong), near: p.words("near", wrong),
            hours: p.two("hours", (7.0, 17.0), 36.0, wrong), of: p.known("of", &THINGS, wrong), works: vec![], dangers: vec![],
        };
        for v in p.list("works", wrong) {
            let mut q = Part::new(format!("{name}.json, a work"), v, wrong);
            let id = q.text("id", true, wrong);
            q.at = format!("{name}.json, {id}");
            let to = q.text("to", true, wrong);
            let to = find(&to, &TOS.map(|t| t.0), &q.at, wrong).map_or(To::Place, |i| TOS[i].1);
            let season = q.text("season", false, wrong);
            let (when, says) = (q.text("when", false, wrong), q.text("says", true, wrong));
            let (says, names) = names(&says, &q.at, wrong);
            let w = Work {
                to, when: if when.is_empty() { 0 } else { find(&when, &EVENTS, &q.at, wrong).unwrap_or(0) }, names, says, rate: q.num("rate", None, 0.0, 60.0, wrong), years: q.two("years", (1.0, EVER), EVER, wrong), season: if season.is_empty() { 0 } else { find(&season, &SEASONS, &q.at, wrong).unwrap_or(0) },
                more: times(&mut q, "more", wrong), risk_more: times(&mut q, "risk_more", wrong), days_more: times(&mut q, "days_more", wrong), costs_more: times(&mut q, "costs_more", wrong), around: q.yes("around", wrong), days: q.num("days", None, 0.01, 400.0, wrong), hands: q.num("hands", Some(1.0), 1.0, 40.0, wrong) as u8, wait: q.num("wait", None, 0.0, 365.0, wrong),
                costs: q.num("costs", Some(0.0), 0.0, 2000.0, wrong), risk: q.num("risk", None, 0.0, 0.6, wrong), alone: q.num("alone", Some(0.0), 0.0, 0.9, wrong), dues: q.yes("dues", wrong), urgent: q.yes("urgent", wrong), near: q.words("near", wrong),
                at: q.words("at", wrong).iter().filter_map(|w| { let k = kinds.iter().position(|k| k.contains(&w.as_str())); if k.is_none() { wrong.push(format!("{}: there is no kind of business called `{w}`", q.at)); } k }).fold(0, |a, k| a | 1 << k),
                of: q.known("of", &THINGS, wrong), done: effects(&mut q, "done", wrong), bad: effects(&mut q, "bad", wrong), undone: effects(&mut q, "undone", wrong), id,
            };
            q.end(wrong);
            if w.done.is_empty() || w.undone.is_empty() || w.risk > 0.0 && w.bad.is_empty() {
                wrong.push(format!("{name}.json, {}: something has to come of it when it is done, when it is not (`undone`), and when it is done badly (`bad`, unless `risk` is 0). Else the job makes no difference", w.id));
            }
            for (k, l) in [("done", &w.done), ("bad", &w.bad), ("undone", &w.undone)] {
                for (i, e) in l.iter().enumerate() {
                    let news = matches!(e.act, Do::News(..));
                    if w.to == To::Place && !news && !matches!(e.act, Do::Name(_)) && matches!(e.who, Who::Client | Who::Family | Who::Staff | Who::Relatives) {
                        wrong.push(format!("{name}.json, {}, {k} {}: it happens to a place, which has no client, no family and no home. Use street or all", w.id, i + 1));
                    }
                    if k == "undone" && (matches!(e.who, Who::Worker | Who::Kin | Who::Mates | Who::Boss | Who::Crew) || matches!(e.act, Do::Name(_) | Do::Pay(_)) || matches!(e.to, Some(Who::Worker | Who::Boss)) || matches!(e.act, Do::Tie(_)) && e.who != Who::Other && e.to.is_none() && !e.names.contains(&Name::Other)) {
                        wrong.push(format!("{name}.json, {}, {k} {}: nobody came, so there is no worker it could reach", w.id, i + 1));
                    }
                }
            }
            if w.when > 0 && (w.rate > 1.0 || w.season > 0) {
                wrong.push(format!("{name}.json, {}: `when` starts it, so `rate` is the chance that it does, at most 1, and there is no `season`", w.id));
            }
            if w.more.iter().chain(&w.days_more).chain(&w.costs_more).any(|t| since(t.fact) > (w.when > 0) as usize) {
                wrong.push(format!("{name}.json, {}: `who.`, `case.` and `worker.` are not known yet when something turns up, and `other.` only where `when` starts it. `risk_more` knows `worker.`", w.id));
            }
            if w.risk_more.iter().any(|t| since(t.fact) > 2) {
                wrong.push(format!("{name}.json, {}: `risk_more` can ask about `worker.`, not `who.` or `case.`", w.id));
            }
            c.works.push(w);
        }
        for v in p.list("dangers", wrong) {
            let mut q = Part::new(format!("{name}.json, a danger"), v, wrong);
            let id = q.text("id", true, wrong);
            q.at = format!("{name}.json, {id}");
            let season = q.text("season", false, wrong);
            let says = q.text("says", true, wrong);
            let (says, names) = names(&says, &q.at, wrong);
            let d = Danger {
                names, says,
                rate: q.num("rate", None, 0.000001, 12.0, wrong), years: q.two("years", (1.0, EVER), EVER, wrong), season: if season.is_empty() { 0 } else { find(&season, &SEASONS, &q.at, wrong).unwrap_or(0) },
                more: times(&mut q, "more", wrong), of: q.known("of", &THINGS, wrong), then: effects(&mut q, "then", wrong), id,
            };
            q.end(wrong);
            c.dangers.push(d);
        }
        if c.works.is_empty() {
            wrong.push(format!("{name}.json: `works` is empty: nobody needs this job"));
        }
        let mut ids: Vec<&str> = c.works.iter().map(|w| w.id.as_str()).chain(c.dangers.iter().map(|d| d.id.as_str())).collect();
        ids.sort();
        ids.windows(2).filter(|w| w[0] == w[1]).for_each(|w| wrong.push(format!("{name}.json: `{}` is there twice", w[0])));
        p.end(wrong);
        Some(c)
    }
}

// a word in the tables of trades.rs: at which business, whether it leads, early or late, the how manieth
pub struct Slot { pub kind: usize, pub boss: bool, pub late: bool, pub nth: usize, pub word: &'static str }
pub fn slots() -> impl Iterator<Item = Slot> {
    TRADES.iter().enumerate().flat_map(|(kind, t)| [false, true].into_iter().flat_map(move |late| {
        std::iter::once(Slot { kind, boss: true, late, nth: 0, word: t.boss[late as usize] }).chain(t.words(late).enumerate().map(move |(nth, word)| Slot { kind, boss: false, late, nth, word }))
    }))
}
pub struct Cards {
    pub all: Vec<Card>,
    pub waits: Vec<String>, // work that is asked for from a job that has no card yet
}
impl Cards {
    pub fn read<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> Result<Cards, Wrong> {
        let mut wrong = vec![];
        let all: Vec<Card> = files.filter_map(|(n, t)| Card::read(n, t, &mut wrong)).collect();
        for s in slots().filter(|s| s.boss || TRADES[s.kind].words(s.late).position(|w| w == s.word) == Some(s.nth)) {
            let by: Vec<&str> = all.iter().filter(|c| c.has(&s)).map(|c| c.job.as_str()).collect();
            if by.len() > 1 {
                wrong.push(format!("`{}` at {} belongs to more than one card: {}. Write \"{} at {}\" in `titles` to share a word", s.word, TRADES[s.kind].name[1], by.join(", "), s.word, TRADES[s.kind].name[1]));
            }
        }
        let mut waits = vec![];
        for c in &all {
            for e in c.works.iter().flat_map(|w| w.done.iter().chain(&w.bad).chain(&w.undone)).chain(c.dangers.iter().flat_map(|d| &d.then)) {
                let Do::Need(job, work) = &e.act else { continue };
                match all.iter().find(|d| d.job == *job) {
                    None => waits.push(format!("{} asks for {job}/{work}", c.job)),
                    Some(d) if !d.works.iter().any(|w| w.id == *work) => wrong.push(format!("{} asks for `{job}/{work}`, but {job} has only: {}", c.job, d.works.iter().map(|w| w.id.as_str()).collect::<Vec<_>>().join(", "))),
                    _ => {}
                }
            }
        }
        waits.sort();
        waits.dedup();
        wrong.sort();
        wrong.dedup();
        if wrong.is_empty() { Ok(Cards { all, waits }) } else { Err(wrong) }
    }
    pub fn folder(dir: &Path) -> Result<Cards, Wrong> {
        let mut l: Vec<(String, String)> = vec![];
        for f in std::fs::read_dir(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            l.push((f.file_stem().unwrap().to_string_lossy().into(), std::fs::read_to_string(&f).map_err(|e| vec![format!("{}: {e}", f.display())])?));
        }
        l.sort();
        Cards::read(l.iter().map(|f| (f.0.as_str(), f.1.as_str())))
    }
    // titles nobody has written a card for
    pub fn bare(&self) -> Vec<&'static str> {
        let mut o: Vec<&str> = slots().filter(|s| !self.all.iter().any(|c| c.has(s))).map(|s| s.word).collect();
        o.sort();
        o.dedup();
        o
    }
}
impl Card {
    pub fn has(&self, s: &Slot) -> bool {
        self.titles.iter().any(|(t, k)| t == s.word && k.map_or(true, |k| k == s.kind))
    }
}
static CARDS: OnceLock<Cards> = OnceLock::new();
// the cards of the program, unless `take` came first
pub fn cards() -> &'static Cards {
    CARDS.get_or_init(|| Cards::read(FILES.iter().copied()).unwrap_or_else(|w| panic!("jobs/:\n{}", w.join("\n"))))
}
pub fn take(c: Cards) {
    let _ = CARDS.set(c);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_card_can_be_read() {
        match Cards::read(FILES.iter().copied()) {
            Ok(c) => println!("{} cards, {} titles without one\n{}", c.all.len(), c.bare().len(), c.waits.join("\n")),
            Err(w) => panic!("\n{}", w.join("\n")),
        }
    }
    #[test]
    fn what_is_wrong_is_said() {
        let bad = r#"{"job": "plumber", "titles": ["plumer"], "about": "x", "years": 3, "colour": 1, "works": [{"id": "leak", "to": "home", "rate": -1, "days": 1, "wait": 3, "risk": 0.1, "says": "x", "done": [{"feel": "glee", "by": 0.2, "of": "water", "who": "client"}]}]}"#;
        let w = Card::read("plumber", bad, &mut vec![]).map(|_| ()).and(Cards::read([("plumber", bad)].into_iter()).err()).unwrap().join("\n");
        for part in ["`plumer` is no title", "`colour`", "`rate` is -1", "`glee` is not one of", "`undone`"] {
            assert!(w.contains(part), "{part} is not in:\n{w}");
        }
    }
    #[test]
    fn a_title_belongs_to_one_card() {
        let card = |job: &str, title: &str| format!(r#"{{"job": "{job}", "titles": ["{title}"], "about": "x", "years": 1, "works": [{{"id": "w", "to": "home", "rate": 1, "days": 1, "wait": 3, "risk": 0, "says": "x", "done": [{{"wear": 0}}], "undone": [{{"wear": 0.1}}]}}]}}"#);
        let two = |a: &str, b: &str| Cards::read([("a", card("a", a).as_str()), ("b", card("b", b).as_str())].into_iter()).err().map(|w| w.join("\n"));
        assert!(two("plumber", "plumber").unwrap().contains("more than one card"));
        assert_eq!(two("porter at Hospital", "porter at Carters"), None);
        assert_eq!(two("plumber", "mason"), None);
    }
    #[test]
    fn what_could_reach_nobody_is_said() {
        let card = |to: &str, more: &str, done: &str, undone: &str| format!(r#"{{"job": "a", "titles": ["plumber"], "about": "x", "years": 1, "works": [{{"id": "w", "to": "{to}", "rate": 1, "more": [{more}], "at": ["Mine"], "urgent": true, "days": 1, "wait": 3, "risk": 0, "says": "x", "done": [{done}], "undone": [{undone}]}}]}}"#);
        let read = |c: String| Cards::read([("a", c.as_str())].into_iter()).err().map_or(String::new(), |w| w.join("\n"));
        let (joy, all, other) = (|who: &str| format!(r#"{{"feel": "joy", "by": 0.2, "of": "work", "who": "{who}"}}"#), r#"{"wear": 0.1, "who": "all", "share": 0.1}"#, r#"{"tie": 0.2, "who": "other", "says": "with {other}", "more": [{"if": "who.age", "from": 18, "to": 30, "times": 2}, {"if": "case.dead", "from": 1, "to": 0, "times": 0}]}"#);
        assert_eq!(read(card("place", "", all, all)), "");
        assert_eq!(read(card("person", "", other, all)), "");
        assert!(read(card("place", "", &joy("client"), all)).contains("no client"));
        assert!(read(card("person", "", &joy("client"), &joy("worker"))).contains("nobody came"));
        assert!(read(card("person", r#"{"if": "who.age", "from": 1, "to": 2, "times": 2}"#, other, all)).contains("not known yet"));
        assert!(read(card("person", "", r#"{"wear": 0.1, "who": "all"}"#, all)).contains("`share`"));
        // what goes on from the effect above
        let pair = r#"{"kill": "of it", "who": "worker", "p": 0.1}, {"feel": "shame", "by": 0.3, "of": "work", "who": "boss", "so": true}, {"need": "b/w", "else": true, "after": [300, 900]}, {"mark": "water", "so": true}, {"till": -5, "who": "boss"}, {"ease": "grief", "by": 0.3, "who": "crew"}"#;
        assert_eq!(read(card("person", r#"{"if": "home.mark/water", "from": 0, "to": 1, "times": 0}, {"if": "place.job/doctor", "from": 0, "to": 3, "times": 0.5}, {"if": "place.frost", "from": 0.5, "to": 1, "times": 3}"#, pair, all)), "");
        assert!(read(card("person", "", r#"{"tie": 0.2, "who": "client", "so": true}"#, all)).contains("not in the first one"));
        assert!(read(card("person", r#"{"if": "who.mark/water", "from": 0, "to": 1, "times": 0}"#, all, all)).contains("not known yet"));
        assert_eq!(read(card("person", "", all, all).replace(r#""rate": 1"#, r#""rate": 1, "when": "birth""#)), "");
        assert!(read(card("person", "", all, all).replace(r#""rate": 1"#, r#""rate": 2, "when": "birth""#)).contains("the chance"));
        // chains by name, the same hands again, what others are like, and what it is between
        let chain = r#"{"hurt": [3, 9], "who": "client", "p": 0.3, "call": "hurt", "more": [{"if": "worker.age", "from": 40, "to": 70, "times": 2}, {"if": "other.is/doctor", "from": 0, "to": 1, "times": 0}]}, {"kill": "of it", "cause": "illness", "who": "client", "p": 0.1, "so": "hurt", "call": "dead"}, {"feel": "anger", "by": 0.3, "of": "work", "who": "bereaved", "so": "dead", "says": "never forgave {by} what became of {client}"}, {"leave": "sacked", "who": "worker", "so": "dead"}, {"need": "b/w", "same": true, "with": "worker", "else": "hurt", "after": [7000, 14000]}, {"purse": -9, "who": "client", "to": "other"}, {"shut": 9, "who": "boss"}, {"fewer": 0.3, "who": "boss"}"#;
        assert_eq!(read(card("person", r#"{"if": "place.has/Mine", "from": 0, "to": 1, "times": 2}"#, chain, all)), "");
        assert!(read(card("person", "", &chain.replace(r#""so": "hurt""#, r#""so": "hurd""#), all)).contains("nothing above is called `hurd`"));
        assert!(read(card("person", "", &chain.replace("illness", "ilness"), all)).contains("`ilness`"));
        assert!(read(card("person", "", &chain.replace("other.is/", "home.is/"), all)).contains("`home.is/` is not known"));
        assert!(read(card("person", "", all, r#"{"tie": 0.1, "who": "client", "to": "worker"}"#)).contains("nobody came"));
        assert!(read(card("person", r#"{"if": "other.age", "from": 1, "to": 2, "times": 2}"#, all, all)).contains("not known yet"));
        assert_eq!(names("saw {client} hit {by}", "", &mut vec![]), ("saw {by} hit {and}".into(), vec![Name::Client, Name::By]));
    }
}
