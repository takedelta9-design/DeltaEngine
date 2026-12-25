// The ways to money as cards: a file each in worldsim/ways/, no code. What the words mean is explained in docs/WAYS.md; how the cards of the jobs are
// read is in people/jobs.rs, and the same words mean the same here.
use super::super::jobs::{find, times, Part, Times, Wrong, FEELINGS, THINGS};
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/ways.rs")); // FILES

// what it is before the law; the first is allowed
pub const LAWS: [&str; 11] = ["", "petty theft", "theft", "robbery", "fraud", "forgery", "smuggling", "bribery", "killing", "gambling", "extortion"];
// whose money it is
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum From { Home, Firm, Work, Person, Chest, Buyers, Abroad }
const FROMS: [(&str, From); 7] = [("home", From::Home), ("firm", From::Firm), ("work", From::Work), ("person", From::Person), ("chest", From::Chest), ("buyers", From::Buyers), ("abroad", From::Abroad)];
// what can be left behind: how much it proves, how long it lasts, from which year on anybody knows what to do with it, and what it is called
pub struct Piece { pub word: &'static str, pub by: f32, pub years: f32, pub from: i32, pub until: i32, pub says: &'static str }
pub const PIECES: [Piece; 11] = [
    Piece { word: "face", by: 0.50, years: 5.0, from: 1, until: 999, says: "somebody saw who it was" },
    Piece { word: "stranger", by: 0.12, years: 2.0, from: 1, until: 999, says: "somebody saw a stranger" },
    Piece { word: "goods", by: 0.35, years: 2.0, from: 1, until: 999, says: "the things were found with them" },
    Piece { word: "paper", by: 0.35, years: 99.0, from: 1, until: 999, says: "there is a paper with their hand on it" },
    Piece { word: "talk", by: 0.50, years: 99.0, from: 1, until: 999, says: "one who was in it talked" },
    Piece { word: "money", by: 0.15, years: 3.0, from: 1, until: 999, says: "they had money nobody could explain" },
    Piece { word: "hand", by: 0.40, years: 99.0, from: 1905, until: 9999, says: "the print of a hand" },
    Piece { word: "blood", by: 0.50, years: 99.0, from: 1990, until: 9999, says: "a trace of blood" },
    Piece { word: "camera", by: 0.35, years: 0.2, from: 1995, until: 9999, says: "a camera saw it" },
    Piece { word: "wire", by: 0.30, years: 1.0, from: 2005, until: 9999, says: "where their telephone was" },
    Piece { word: "smell", by: 0.18, years: 1.0, from: 1, until: 999, says: "people noticed something" },
];
pub const TALK: usize = 4;
pub const GOODS: usize = 2;

pub struct Leaves { pub piece: usize, pub p: f32, pub more: Vec<Times> }
pub struct Way {
    pub way: String,
    pub about: String,
    pub key: u32, // of its name: what a case or somebody who lives from it remembers
    pub says: String, // what whoever it was done to says of it
    pub feels: (usize, f32, usize), // what it leaves in them, how much, and what that has to do with
    pub good: String, // and what whoever did it says after a very good year, and after one in which it went wrong
    pub bad: String,
    pub law: usize,       // of LAWS
    pub kin: String,      // those with the same word are learnt together
    pub years: (f32, f32),
    pub age: (f32, f32),
    pub rate: f32,        // the chance in a year that a grown-up begins with it
    pub more: Vec<Times>,
    pub company: f32,     // so many times as likely with a friend who does the like
    pub stays: f32,       // the chance to go on for another year when it went well
    pub enough: f32,      // whoever has so much stops, if they are not bold
    pub learns: f32,      // how much of what there is to know a year of it teaches
    pub stake: (f32, f32), // money that has to be put into it: at least, at most
    pub hands: (f32, f32), // how many do it together
    pub from: From,
    pub often: (f32, f32), // how many times a year
    pub picks: Vec<Times>, // whom it hits, or which business
    pub takes: (f32, f32), // the share of what is there, each time
    pub most: f32,         // and no more than that
    pub sells: f32,        // things: what is left of it once somebody has bought them. 1: it is money
    pub lasting: bool,     // from the same ones again and again
    pub earns: (f32, f32), // what it brings in a year, where nobody has to have less for it but the buyers
    pub on_stake: (f32, f32), // and what it brings on what was put into it
    pub room: f32,         // so many can live from it among a thousand people
    pub works: f32,        // the chance that it is one that works at all: that is settled before it begins, and seen only afterwards
    pub dues: f32,         // the share of it that the chest of the place goes without
    pub loses: f32,        // the chance in a year that it goes wrong by itself
    pub lost: f32,         // and the share of the stake that is gone then
    pub leaves: Vec<Leaves>,
}
impl Way {
    pub fn read(file: &str, text: &str, wrong: &mut Wrong) -> Option<Way> {
        let v: Value = match serde_json::from_str(text) {
            Ok(v) => v,
            Err(e) => { wrong.push(format!("{file}.json: {e}")); return None }
        };
        let mut p = Part::new(format!("{file}.json"), &v, wrong);
        let way = p.text("way", true, wrong);
        if way.replace(' ', "-") != file {
            wrong.push(format!("{file}.json: the file of `{way}` has to be called {}.json", way.replace(' ', "-")));
        }
        let (law, from) = (p.text("law", false, wrong), p.text("from", true, wrong));
        let mut w = Way {
            law: find(&law, &LAWS, &p.at, wrong).unwrap_or(0), from: find(&from, &FROMS.map(|f| f.0), &p.at, wrong).map_or(From::Buyers, |i| FROMS[i].1), key: key(&way), way, says: p.text("says", false, wrong), good: p.text("good", false, wrong), bad: p.text("bad", false, wrong), feels: (0, 0.0, 0),
            about: p.text("about", true, wrong), kin: p.text("kin", false, wrong), years: p.two("years", (1.0, 999.0), 999.0, wrong), age: p.two("age", (18.0, 60.0), 90.0, wrong), rate: p.num("rate", None, 0.0, 0.2, wrong), more: times(&mut p, "more", wrong),
            company: p.num("company", Some(1.0), 0.0, 20.0, wrong), stays: p.num("stays", Some(0.7), 0.0, 1.0, wrong), enough: p.num("enough", Some(1e6), 0.0, 1e6, wrong), learns: p.num("learns", Some(0.2), 0.0, 1.0, wrong), stake: p.two("stake", (0.0, 0.0), 1e4, wrong), hands: p.two("hands", (1.0, 1.0), 12.0, wrong),
            often: p.two("often", (0.0, 0.0), 200.0, wrong), picks: times(&mut p, "picks", wrong), takes: p.two("takes", (0.0, 0.0), 1.0, wrong), most: p.num("most", Some(1e6), 0.0, 1e6, wrong), sells: p.num("sells", Some(1.0), 0.0, 1.0, wrong), lasting: p.yes("lasting", wrong),
            earns: p.two("earns", (0.0, 0.0), 50.0, wrong), on_stake: (p.num("on_stake", Some(0.0), -1.0, 5.0, wrong), p.num("spread", Some(0.0), 0.0, 3.0, wrong)), room: p.num("room", Some(1e6), 0.0, 1e6, wrong), works: p.num("works", Some(1.0), 0.0, 1.0, wrong), dues: p.num("dues", Some(0.0), 0.0, 1.0, wrong), loses: p.num("loses", Some(0.0), 0.0, 1.0, wrong), lost: p.num("lost", Some(1.0), 0.0, 1.0, wrong),
            leaves: vec![],
        };
        for (i, v) in p.list("leaves", wrong).iter().enumerate() {
            let mut q = Part::new(format!("{file}.json, leaves {}", i + 1), v, wrong);
            let k = q.text("piece", true, wrong);
            if let Some(piece) = find(&k, &PIECES.each_ref().map(|p| p.word), &q.at, wrong) {
                w.leaves.push(Leaves { piece, p: q.num("p", None, 0.0, 1.0, wrong), more: times(&mut q, "more", wrong) });
            }
            q.end(wrong);
        }
        if let Some(v) = p.get("feels") {
            let mut q = Part::new(format!("{file}.json, feels"), v, wrong);
            let (what, of) = (q.text("feel", true, wrong), q.text("of", true, wrong));
            w.feels = (find(&what, &FEELINGS, &q.at, wrong).unwrap_or(0), q.num("by", None, 0.0, 1.0, wrong), find(&of, &THINGS, &q.at, wrong).unwrap_or(0));
            q.end(wrong);
        }
        if w.victims() != (w.often.1 > 0.0) {
            wrong.push(format!("{file}.json: `often` and `takes` are for what is taken from a home, a person or a business, `earns` and `on_stake` for what comes from the others"));
        }
        if w.law > 0 && w.leaves.is_empty() {
            wrong.push(format!("{file}.json: nothing outside the law leaves nothing behind: `leaves`"));
        }
        if w.victims() && w.says.is_empty() {
            wrong.push(format!("{file}.json: `says` is missing: what whoever it was done to says of it"));
        }
        p.end(wrong);
        Some(w)
    }
    // does somebody have less for it?
    pub fn victims(&self) -> bool {
        matches!(self.from, From::Home | From::Person | From::Firm | From::Work)
    }
    pub fn there_in(&self, year: i32) -> bool {
        (self.years.0..=self.years.1).contains(&(year as f32))
    }
}
pub struct Ways { pub all: Vec<Way>, pub form: u32 }
impl Ways {
    pub fn read<'a>(files: impl Iterator<Item = (&'a str, &'a str)>) -> Result<Ways, Wrong> {
        super::super::jobs::cards(); // (its marks have their numbers first)
        let (mut wrong, mut form) = (vec![], 0xcbf29ce484222325u64);
        let all: Vec<Way> = files.filter_map(|(n, t)| { n.bytes().for_each(|b| form = (form ^ b as u64).wrapping_mul(0x100000001b3)); Way::read(n, t, &mut wrong) }).collect();
        if wrong.is_empty() { Ok(Ways { all, form: (form >> 32) as u32 }) } else { Err(wrong) }
    }
    pub fn folder(dir: &Path) -> Result<Ways, Wrong> {
        let mut l: Vec<(String, String)> = vec![];
        for f in std::fs::read_dir(dir).map_err(|e| vec![format!("{}: {e}", dir.display())])?.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "json")) {
            l.push((f.file_stem().unwrap().to_string_lossy().into(), std::fs::read_to_string(&f).map_err(|e| vec![format!("{}: {e}", f.display())])?));
        }
        l.sort();
        Ways::read(l.iter().map(|f| (f.0.as_str(), f.1.as_str())))
    }
    pub fn by(&self, key: u32) -> Option<&Way> {
        self.all.iter().find(|w| w.key == key)
    }
}
// the number of a way: that of its name, so that a card more or less changes no other
pub fn key(way: &str) -> u32 {
    way.bytes().fold(0x811c9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x01000193))
}
static WAYS: OnceLock<Ways> = OnceLock::new();
// those of the program, or of the folder WAYS says, to try cards without building anything
pub fn ways() -> &'static Ways {
    WAYS.get_or_init(|| match std::env::var_os("WAYS") { Some(d) => Ways::folder(d.as_ref()), None => Ways::read(FILES.iter().copied()) }.unwrap_or_else(|w| panic!("ways/:\n{}", w.join("\n"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_way_can_be_read_and_what_it_asks_for_is_there() {
        let w = Ways::read(FILES.iter().copied()).unwrap_or_else(|w| panic!("\n{}", w.join("\n")));
        assert!(w.all.iter().all(|a| w.all.iter().filter(|b| b.key == a.key).count() == 1));
        // in every age there is something to do on both sides of the law
        for y in [5, 60, 100, 164, 200, 224, 260, 299] {
            let n = |law: bool| w.all.iter().filter(|w| w.there_in(y) && (w.law > 0) == law).count();
            assert!(n(false) >= 3 && n(true) >= 5, "year {y}: {} allowed, {} not", n(false), n(true));
        }
    }
    #[test]
    fn what_is_wrong_with_a_way_is_said() {
        let bad = r#"{"way": "loafing", "about": "x", "law": "laziness", "from": "home", "rate": 3, "earns": [0, 1], "colour": 1, "leaves": [{"piece": "hat", "p": 0.2}]}"#;
        let w = Ways::read([("loaf", bad)].into_iter()).err().unwrap().join("\n");
        for part in ["has to be called loafing.json", "`laziness` is not one of", "`rate` is 3", "`colour`", "`hat` is not one of", "`often` and `takes`", "`says` is missing"] {
            assert!(w.contains(part), "{part} is not in:\n{w}");
        }
    }
}
