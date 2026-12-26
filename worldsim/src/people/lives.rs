// What people go through and what it leaves in them. Every year, after births, deaths and work: things turn up that somebody has to see to (jobs.rs), a
// real person who knows how, has the time and is near enough comes for it, or nobody does; something comes of it for both of them. What was strong
// enough stays as a memory, with what it came from. Memories fade, and until then they make somebody lead, work, marry and choose otherwise.
// Nothing here knows of any story. Chance comes from what it is about and when (`Dice`), not from the one row of numbers everybody shares: a card
// more or less moves nobody else's luck.
use super::jobs::{cards, Cards, Do, Effect, Name, Times, To, Who, CAUSES, EVENTS, FACTS, IS, KIND, MANY, MARK, OF, THINGS};
use super::trades::{K, TRADES};
use super::work::{End as Ended, Why};
use super::fallen::Fall;
use super::*;
use super::keep::{keep, Keep};
use super::ledger::Where;
use crate::beasts::Dice;

pub const GRIEF: usize = 0;
pub const JOY: usize = 1;
pub const FEAR: usize = 2;
pub const ANGER: usize = 3;
pub const PRIDE: usize = 4;
pub const SHAME: usize = 5;
pub const WEARY: usize = 6;
pub const FADES: [f32; 7] = [2.6, 1.4, 9.0, 2.2, 3.0, 4.0, 0.6]; // years until a third is left
const NO: u16 = u16::MAX;
const WORKDAYS: f32 = 250.0; // a year's earnings are so many days' pay
const KEPT: usize = 8; // memories of one person
const DEEP: u8 = 5; // so many things may follow from each other within one year
const DECADES: usize = YEARS as usize / 10 + 1; // the last one is for all the years after 2016

#[derive(Clone, Copy)]
pub struct Memory { pub feel: u8, pub of: u8, pub by: f32, pub day: i32, pub what: u32 }
#[derive(Clone)]
pub struct Happening { pub day: i32, pub who: u32, pub by: u32, pub and: u32, pub text: u32, pub place: u32, pub because: u32, pub card: u32 }
#[derive(Clone, Copy)]
pub struct Skill { pub card: u16, pub much: f32, pub years: f32 }
#[derive(Clone)]
pub struct Mind {
    pub mem: Vec<Memory>,
    pub skill: Vec<Skill>,
    pub ties: Vec<(u32, f32)>,
    pub feel: [f32; 7],
    pub lame: f32,
    pub name: f32, // what is said about their work, -1..1
    load: f32,     // days of work this year
    till: f32,     // the day they have time again
    well: f32,     // laid up until then
    spell: u32,    // the time at a business `card` is for
    late: bool,
    pub card: u16,
    pub also: u16, // who leads a small business does the work of one of its people as well
}
#[derive(Clone, Copy, Default)]
pub struct Tally { pub calls: u32, pub done: u32, pub bad: u32, pub undone: u32, pub alone: u32, pub near: u32, pub poor: u32, pub afraid: u32, pub hurt: u32, pub killed: u32, pub days: f32 }
#[derive(Clone, Copy)]
pub(super) struct On { pub(super) person: u32, pub(super) home: u32, pub(super) firm: u32, pub(super) place: u32, pub(super) worker: u32, pub(super) card: u16, pub(super) who: u32, pub(super) other: u32, pub(super) dead: u32, pub(super) dues: bool, pub(super) team: u32, pub(super) day: i32, pub(super) crew: u8 }
impl On {
    fn place(place: u32) -> On {
        On { person: NONE, home: NONE, firm: NONE, place, worker: NONE, card: NO, who: NONE, other: NONE, dead: 0, dues: false, team: NONE, day: i32::MIN, crew: 0 }
    }
}
#[derive(Clone)]
pub(super) struct Call { pub(super) day: i32, card: u16, nth: u16, danger: bool, pub(super) on: On, because: u32, deep: u8, by: u32, since: i32 } // `by`: who is to do it, if they still can. `since`: nobody comes for it, and that long somebody has waited
impl Call {
    // nothing comes of it any more
    pub(super) fn drop(&mut self) {
        self.card = NO;
    }
    // does it come of such an event?
    pub(super) fn is_of(&self, c: &Cards, what: &str) -> bool {
        self.card != NO && !self.danger && EVENTS[c.all[self.card as usize].works[self.nth as usize].when] == what
    }
}
// Somebody has a trouble and nobody comes for it. `what`: the work, by its name and that of its job, as `keys` has it
#[derive(Clone)]
pub struct Open { pub who: u32, pub since: i32, pub till: i32, pub what: u64, pub card: u32, pub text: u32, pub by: u32, pub and: u32, pub why: u8, pub taught: bool, pub days: f32 }
pub const NOBODY: u8 = 0; // nobody has the time, or there is nobody who can
pub const POOR: u8 = 1;
pub const AFRAID: u8 = 2;
pub const LANDLORD: u8 = 3; // the house belongs to somebody who does not want to pay for it
pub const OWES: u8 = 4; // they are to be put out of the house: there is somebody to talk to, not something to do
// The player saw to it, on this day. What they did is all a saved game holds of the world: the rest follows from it
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Deed { pub day: i32, pub who: u32, pub what: u64, pub since: i32 }
const WAITS: f32 = 60.0; // nobody hopes for longer than that
// what a thing that turned up is called in everybody's memory; written down once somebody has a reason to remember it
struct Root { card: u32, says: &'static str, names: &'static [Name], crew: Vec<u32>, lost: Vec<u32>, because: u32, id: u32, deep: u8, all: usize, of: usize }

// whom an effect has reached, whom it has missed, whether it came about, and whether it is one that reaches nobody in particular
#[derive(Clone, Default)]
struct Came { hit: Vec<u32>, missed: Vec<u32>, any: bool, nobody: bool }

#[derive(Clone)]
pub struct Lives {
    pub minds: Vec<Mind>,
    pub wear: Vec<f32>, // of every home, 0..1
    pub past: Vec<Happening>,
    pub texts: Vec<String>,
    known: HashMap<String, u32>,
    pub role: Vec<u8>, // of every time at a business: which of the early words, and which of the late ones (<< 4); 15: none
    does: Vec<Vec<u16>>, // by kind, boss and late: the card behind each word
    first: Vec<usize>,   // of every card: where its works and dangers begin in `tally`
    keys: Vec<u64>,
    pub tally: Vec<[Tally; DECADES]>,
    values: Vec<Vec<f32>>, // of every fact what it was for some, to tell which values there are
    pub hands: Vec<[f32; DECADES]>, // how many did each job, on average
    pub(super) want: Vec<f32>, // place by card: days asked for against days there were
    gone: Vec<(u32, i32)>,
    quit: Vec<(u32, u32, i32, Why)>,
    fatal: HashMap<u32, (u32, usize)>, // what somebody died of: what happened, and what it had to do with
    pub how: HashMap<u32, u32>,
    pub(super) later: Vec<Call>,
    pub open: Vec<Open>, // in the years while the game is played
    pub deeds: Vec<Deed>, // from outside, not in `keep`
    pub stints: Vec<super::ahead::Stint>, // of this year, and neither is this: who worked at whose house
    // from outside too, and what goes with it (fallen.rs)
    pub falls: Vec<Fall>,
    pub(super) played: Vec<u32>, // whom nobody forgets, and who forgets nobody (not in `keep`: `line` has it)
    pub(super) fallen: Vec<super::fallen::Dying>, // those of this year who are still to come, the next one at the end
    pub(super) falling: HashSet<u32>, // whose turn it is right now: nobody is left in their care
    pub(super) fresh: super::fallen::Fresh,
    pub(super) promised: HashMap<u32, u32>, // who would have been married to whom
    pub(super) unbuilt: Vec<(u32, i32, i32)>, // businesses nobody will open: from which day it was to be, and on which one that was over
    starts: Vec<Vec<(u16, u16)>>, // by what happens: the works it starts
    asked: Vec<u16>,              // the card behind every job whose number is asked for
    many: Vec<u16>,               // place by card: how many there are
    kinds: Vec<u32>,              // of every place: which kinds of business, a bit each
    pub(super) here: Vec<Vec<u32>>,          // and which businesses
    marks: HashMap<(u8, u32, usize), i32>, // what is marked, who or which one, with what: until when
    broke: Vec<(u32, u32, i32)>,
    idle: Vec<(u32, u32, i32)>,       // who lost their work this year, and where
    barred: HashMap<(u32, u32), i32>, // who is not taken on again there, until when
    beside: Vec<Vec<u16>>,            // of every card: those it can stand in for
    around: Vec<u32>,                 // the kinds of business of a place and of those around it
    pub(super) seen: usize, // events that were looked at
    pub(super) born: usize,
    told: HashMap<String, i32>, // what was in the news, and when
    dead: u32,
    pub toll: f32, // the share of all that died of something with a name last year
}
fn key(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}
pub fn thing(w: &str) -> usize {
    THINGS.iter().position(|t| *t == w).unwrap()
}
fn at(kind: usize, boss: bool, late: bool) -> usize {
    kind * 4 + boss as usize * 2 + late as usize
}
impl Memory {
    pub fn now(&self, day: i32) -> f32 {
        self.by * (-((day - self.day).max(0) as f32) / (FADES[self.feel as usize] * YEAR as f32)).exp()
    }
}
impl Mind {
    pub(super) fn new() -> Mind {
        Mind { mem: vec![], skill: vec![], ties: vec![], feel: [0.0; 7], lame: 0.0, name: 0.0, load: 0.0, till: 0.0, well: 0.0, spell: NONE, late: false, card: NO, also: NO }
    }
    fn feels(&mut self, day: i32) {
        let mut left = [1.0f32; 7];
        self.mem.iter().for_each(|m| left[m.feel as usize] *= 1.0 - m.now(day));
        self.feel = left.map(|l| 1.0 - l);
    }
    pub fn knows(&self, card: u16) -> f32 {
        self.skill.iter().find(|s| s.card == card).map_or(0.0, |s| s.much)
    }
    pub(super) fn tie(&self, p: u32) -> f32 {
        self.ties.iter().find(|t| t.0 == p).map_or(0.0, |t| t.1)
    }
    fn fears(&self, of: &[usize], day: i32) -> f32 {
        self.mem.iter().filter(|m| m.feel as usize == FEAR && of.contains(&(m.of as usize))).map(|m| m.now(day)).fold(0.0, f32::max)
    }
    fn learns(&mut self, card: u16, by: f32, years: f32) {
        let i = self.skill.iter().position(|s| s.card == card).unwrap_or_else(|| {
            if self.skill.len() >= 4 {
                let least = (0..4).min_by(|a, b| self.skill[*a].much.total_cmp(&self.skill[*b].much)).unwrap();
                self.skill.swap_remove(least);
            }
            self.skill.push(Skill { card, much: 0.0, years: 0.0 });
            self.skill.len() - 1
        });
        let s = &mut self.skill[i];
        (s.much, s.years) = (s.much + (1.0 - s.much) * by, s.years + years);
    }
    // the strongest one of a kind
    fn most(&self, feel: usize, day: i32) -> Option<(f32, u32)> {
        self.mem.iter().filter(|m| m.feel as usize == feel).map(|m| (m.now(day), m.what)).max_by(|a, b| a.0.total_cmp(&b.0))
    }
}
keep!(Memory { feel, of, by, day, what });
keep!(Happening { day, who, by, and, text, place, because, card });
keep!(Skill { card, much, years });
keep!(Mind { mem, skill, ties, feel, lame, name, load, till, well, spell, late, card, also });
keep!(On { person, home, firm, place, worker, card, who, other, dead, dues, team, day, crew });
keep!(Call { day, card, nth, danger, on, because, deep, by, since });
keep!(Open { who, since, till, what, card, text, by, and, why, taught, days });
// The names behind the numbers of cards, works, things and marks: every one of them can be another one tomorrow
#[derive(PartialEq)]
struct Named { cards: Vec<(String, usize, usize)>, works: Vec<u64>, things: Vec<String>, marks: Vec<String> } // of a card: how many works, and those and dangers together
keep!(Named { cards, works, things, marks });
impl Lives {
    pub fn new() -> Lives {
        let c = cards();
        let mut does = vec![vec![]; K * 4];
        for s in super::jobs::slots() {
            does[at(s.kind, s.boss, s.late)].push(c.all.iter().position(|c| c.has(&s)).map_or(NO, |i| i as u16));
        }
        let (mut first, mut keys) = (vec![], vec![]);
        for c in &c.all {
            first.push(keys.len());
            keys.extend(c.works.iter().map(|w| &w.id).chain(c.dangers.iter().map(|d| &d.id)).map(|id| key(&format!("{}/{id}", c.job))));
        }
        let mut starts = vec![vec![]; super::jobs::EVENTS.len()];
        for (k, c) in c.all.iter().enumerate() {
            c.works.iter().enumerate().for_each(|(n, w)| starts[w.when].push((k as u16, n as u16)));
        }
        super::doings::cards::ways(); // (they ask for jobs too)
        super::jobs::name(0, super::firms::DEBTS); // (known from the beginning: `form` counts the marks)
        let asked = super::jobs::asked_jobs().iter().map(|j| c.all.iter().position(|c| c.job == *j).map_or(NO, |i| i as u16)).collect();
        Lives {
            played: vec![],
            values: vec![vec![]; FACTS.len()], minds: vec![], wear: vec![], past: vec![], texts: vec![], known: HashMap::new(), role: vec![], does, first, tally: vec![[Tally::default(); DECADES]; keys.len()], keys, hands: vec![[0.0; DECADES]; c.all.len()],
            want: vec![], gone: vec![], quit: vec![], fatal: HashMap::new(), how: HashMap::new(), later: vec![], open: vec![], deeds: vec![], stints: vec![], falls: vec![], fallen: vec![], falling: HashSet::new(), fresh: Default::default(), promised: HashMap::new(), unbuilt: vec![], starts, asked, many: vec![], kinds: vec![], here: vec![], marks: HashMap::new(), broke: vec![], idle: vec![], barred: HashMap::new(), around: vec![], seen: 0,
            beside: c.all.iter().map(|k| k.near.iter().filter_map(|n| c.all.iter().position(|c| c.job == *n).map(|i| i as u16)).collect()).collect(), born: 0, told: HashMap::new(), dead: 0, toll: 0.0,
        }
    }
    pub fn keep(&self, o: &mut Vec<u8>) {
        self.named().put(o);
        macro_rules! all { ($($f:ident)*) => { $(self.$f.put(o);)* } }
        all!(minds wear past texts role want gone quit fatal how later open marks broke idle barred seen born told dead toll);
    }
    pub fn again(&mut self, i: &mut &[u8]) -> Option<()> {
        let was = Named::get(i)?;
        macro_rules! all { ($($f:ident)*) => { $(self.$f = Keep::get(i)?;)* } }
        all!(minds wear past texts role want gone quit fatal how later open marks broke idle barred seen born told dead toll);
        self.known = self.texts.iter().enumerate().map(|(i, t)| (t.clone(), i as u32)).collect();
        if was != self.named() {
            self.renamed(&was);
        }
        Some(())
    }
    fn named(&self) -> Named {
        let c = cards();
        Named { cards: c.all.iter().map(|c| (c.job.clone(), c.works.len(), c.works.len() + c.dangers.len())).collect(), works: self.keys.clone(), things: THINGS.map(String::from).to_vec(), marks: super::jobs::marks() }
    }
    // The job cards are not those it was written with: everything that hangs on one finds it by its name, and what has none any more drops out
    fn renamed(&mut self, was: &Named) {
        let c = cards();
        let card: Vec<u16> = was.cards.iter().map(|o| c.all.iter().position(|c| c.job == o.0).map_or(NO, |i| i as u16)).collect();
        let card = |k: u16| card.get(k as usize).copied().unwrap_or(NO);
        let far = |k: u32| if k == NONE || card(k as u16) == NO { NONE } else { card(k as u16) as u32 };
        let thing: Vec<Option<usize>> = was.things.iter().map(|o| THINGS.iter().position(|t| t == o)).collect();
        for m in &mut self.minds {
            (m.card, m.also) = (card(m.card), card(m.also));
            m.skill.iter_mut().for_each(|s| s.card = card(s.card));
            m.skill.retain(|s| s.card != NO);
            m.mem.retain_mut(|x| thing[x.of as usize].map(|t| x.of = t as u8).is_some());
        }
        self.past.iter_mut().for_each(|h| h.card = far(h.card));
        self.fatal.values_mut().for_each(|f| f.1 = thing[f.1].unwrap_or(self::thing("work")));
        let (n, nc) = (was.cards.len().max(1), c.all.len());
        let new = vec![1.0; self.want.len() / n * nc];
        let old = std::mem::replace(&mut self.want, new);
        for (i, w) in old.into_iter().enumerate().filter(|x| card((x.0 % n) as u16) != NO) {
            self.want[i / n * nc + card((i % n) as u16) as usize] = w;
        }
        // a work or a danger: by its own name and that of its card
        let mut first = vec![0];
        was.cards.iter().for_each(|k| first.push(first[first.len() - 1] + k.2));
        let now: HashMap<u64, usize> = self.keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        for mut x in std::mem::take(&mut self.later) {
            let k = card(x.card);
            if k == NO {
                continue;
            }
            let i = first[x.card as usize] + x.nth as usize + if x.danger { was.cards[x.card as usize].1 } else { 0 };
            let nth = now.get(&was.works[i]).map_or(usize::MAX, |i| i - self.first[k as usize]);
            let works = c.all[k as usize].works.len();
            if nth != usize::MAX && (nth >= works) == x.danger {
                (x.card, x.nth, x.on.card) = (k, (nth - if x.danger { works } else { 0 }) as u16, card(x.on.card));
                self.later.push(x);
            }
        }
        // (what has no card at all has nothing to do with them)
        self.open.retain(|o| o.card == NONE || far(o.card) != NONE && now.contains_key(&o.what));
        self.open.iter_mut().for_each(|o| o.card = far(o.card));
        let marks = super::jobs::marks();
        let old = std::mem::take(&mut self.marks);
        self.marks = old.into_iter().filter_map(|((on, id, m), till)| Some(((on, id, marks.iter().position(|n| *n == was.marks[m])?), till))).collect();
    }
    pub fn dies(&mut self, p: u32, day: i32) {
        self.gone.push((p, day));
    }
    // what it was, and what it had to do with
    pub(super) fn died_of(&mut self, p: u32, what: u32, of: usize) {
        self.fatal.insert(p, (what, of));
        self.how.insert(p, what);
        // (whoever is mourned once is not mourned again)
        let day = self.past[what as usize].day;
        self.gone.retain(|g| g.0 != p || g.1 == day);
    }
    // these businesses have closed on another day than was thought: whoever was still to come there loses nothing
    pub(super) fn sooner_out(&mut self, firms: &HashSet<u32>, never: &HashSet<u32>, day: i32) {
        self.quit.retain(|q| !firms.contains(&q.1) || !never.contains(&q.0));
        self.quit.iter_mut().filter(|q| firms.contains(&q.1)).for_each(|q| q.2 = q.2.min(day));
    }
    pub fn quits(&mut self, p: u32, firm: u32, day: i32, why: Why) {
        if matches!(why, Why::LetGo | Why::Closed | Why::Sacked) {
            self.quit.push((p, firm, day, why));
        }
    }
    fn feel(&self, p: u32, what: usize) -> f32 {
        self.minds.get(p as usize).map_or(0.0, |m| m.feel[what])
    }
    // what is on somebody's mind shows in how they lead
    pub fn steers(&self, p: u32) -> f32 {
        self.minds.get(p as usize).map_or(0.0, |m| m.name * 0.10 + m.feel[PRIDE] * 0.05 + m.feel[JOY] * 0.03 - m.feel[GRIEF] * 0.34 - m.feel[WEARY] * 0.14 - m.feel[FEAR] * 0.06 - m.feel[SHAME] * 0.06)
    }
    // who mourns marries less, and is likelier to die
    pub fn courts(&self, p: u32) -> f32 {
        1.0 - 0.8 * self.feel(p, GRIEF)
    }
    pub fn ails(&self, p: u32) -> f32 {
        self.minds.get(p as usize).map_or(1.0, |m| 1.0 + 0.5 * m.feel[GRIEF] + 0.3 * m.feel[WEARY] + 0.6 * m.lame)
    }
    // how much somebody keeps away from a kind of business, for what they are afraid of
    pub fn shuns(&self, p: u32, kind: usize, day: i32) -> f32 {
        let Some(m) = self.minds.get(p as usize).filter(|m| m.feel[FEAR] > 0.1) else { return 0.0 };
        let l = &self.does[at(kind, false, day / YEAR + 1 >= TRADES[kind].turn)];
        l.iter().filter(|c| **c != NO).map(|c| m.fears(&cards().all[*c as usize].of, day)).sum::<f32>() / l.len().max(1) as f32
    }
    // what they learnt that is of use at a kind of business
    pub fn suited(&self, p: u32, kind: usize, year: i32) -> f32 {
        let Some(m) = self.minds.get(p as usize).filter(|m| !m.skill.is_empty()) else { return 0.0 };
        let late = year >= TRADES[kind].turn;
        self.does[at(kind, false, late)].iter().chain(&self.does[at(kind, true, late)]).filter(|c| **c != NO).map(|c| m.knows(*c)).fold(0.0, f32::max)
    }
    // whoever was sent away from a business is not taken on there again for some years
    pub fn barred(&self, p: u32, firm: u32, day: i32) -> bool {
        self.barred.get(&(p, firm)).is_some_and(|until| *until > day)
    }
    pub(super) fn text(&mut self, t: &str) -> u32 {
        if let Some(i) = self.known.get(t) {
            return *i;
        }
        self.texts.push(t.into());
        self.known.insert(t.into(), self.texts.len() as u32 - 1);
        self.texts.len() as u32 - 1
    }
    pub(super) fn write(&mut self, h: Happening) -> u32 {
        self.past.push(h);
        self.past.len() as u32 - 1
    }
    // what happens again and again is one memory that stays fresh
    // what two of them think of each other
    pub(super) fn tie(&mut self, a: u32, b: u32, by: f32) {
        for (a, b) in [(a, b), (b, a)] {
            let most = if self.played.contains(&a) { 48 } else { 12 };
            let t = &mut self.minds[a as usize].ties;
            match t.iter().position(|t| t.0 == b) {
                Some(i) => t[i].1 = (t[i].1 + by).clamp(-1.0, 1.0),
                None => {
                    if t.len() >= most {
                        let i = (0..t.len()).min_by(|a, b| (self.played.contains(&t[*a].0), t[*a].1.abs()).partial_cmp(&(self.played.contains(&t[*b].0), t[*b].1.abs())).unwrap()).unwrap();
                        t.swap_remove(i);
                    }
                    t.push((b, by));
                }
            }
        }
    }
    pub(super) fn remember(&mut self, p: u32, feel: usize, of: usize, by: f32, day: i32, what: &mut dyn FnMut(&mut Lives) -> u32, text: u32) {
        let by = by.clamp(0.0, 0.97);
        let m = &self.minds[p as usize];
        if let Some(i) = m.mem.iter().position(|m| m.feel as usize == feel && self.past[m.what as usize].text == text && m.day > day - 3 * YEAR && (feel != GRIEF || !self.texts[text as usize].contains("{by}"))) {
            let m = &mut self.minds[p as usize].mem[i];
            (m.by, m.day) = (1.0 - (1.0 - m.now(day)) * (1.0 - by), m.day.max(day));
        } else {
            let weakest = m.mem.iter().enumerate().map(|(i, m)| (m.now(day), i)).min_by(|a, b| a.0.total_cmp(&b.0));
            if m.mem.len() >= KEPT {
                let (much, i) = weakest.unwrap();
                if much > by {
                    return;
                }
                self.minds[p as usize].mem.swap_remove(i);
            }
            let what = what(self);
            self.minds[p as usize].mem.push(Memory { feel: feel as u8, of: of as u8, by, day, what });
        }
        self.minds[p as usize].feels(day);
    }
    // forgets what nobody remembers and nothing came from
    pub(super) fn sweep(&mut self) {
        let mut keep = vec![false; self.past.len()];
        let mut l: Vec<u32> = self.minds.iter().flat_map(|m| m.mem.iter().map(|m| m.what)).chain(self.how.values().copied()).chain(self.fatal.values().map(|f| f.0)).chain(self.later.iter().map(|c| c.because)).filter(|w| *w != NONE).collect();
        while let Some(w) = l.pop() {
            if !std::mem::replace(&mut keep[w as usize], true) && self.past[w as usize].because != NONE {
                l.push(self.past[w as usize].because);
            }
        }
        let mut n = 0;
        let new: Vec<u32> = keep.iter().map(|k| { n += *k as u32; if *k { n - 1 } else { NONE } }).collect();
        let to = |w: &mut u32| if *w != NONE { *w = new[*w as usize] };
        let mut i = 0;
        self.past.retain(|_| { i += 1; keep[i - 1] });
        self.past.iter_mut().for_each(|h| to(&mut h.because));
        self.minds.iter_mut().flat_map(|m| m.mem.iter_mut()).for_each(|m| to(&mut m.what));
        self.how.values_mut().for_each(to);
        self.fatal.values_mut().for_each(|f| to(&mut f.0));
        self.later.iter_mut().for_each(|c| to(&mut c.because));
    }
}
// among whom something turns up: all there ever were, as far as they are still there, and which of the three counts in `old` is theirs; or these
enum Of<'a> { All(&'a [(u32, u32)]), Each(&'a [u32]) }
impl Sim<'_> {
    // Where somebody stands in a row that is mixed anew every year. Who is picked out of it by a number stays the same when others come or go
    pub(super) fn stands(&self, p: u32) -> u32 {
        crate::grid::hash2(self.key(p) as i32, self.year, 0x57a4)
    }
    pub(super) fn from_row(&self, l: &[u32], d: &mut Dice) -> usize {
        let at = d.next() as u32;
        let i = l.partition_point(|p| self.stands(*p) < at);
        if i == l.len() { 0 } else { i }
    }
    pub(super) fn on(&self, p: u32) -> On {
        let q = &self.all[p as usize];
        On { person: p, home: q.home, firm: q.job, ..On::place(self.homes[q.home as usize].place) }
    }
    fn fact(&self, k: usize, on: &On) -> f32 {
        let y = self.now() + YEAR - 1;
        let yes = |b: bool| b as u32 as f32;
        if k >= KIND {
            let n = (k - KIND) / 2;
            return yes(if k % 2 == KIND % 2 { on.firm != NONE && self.firms[on.firm as usize].kind as usize == n } else { self.lives.kinds.get(on.place as usize).is_some_and(|l| l >> n & 1 == 1) });
        }
        if k >= IS {
            let (card, p) = (self.lives.asked[(k - IS) / 8], self.whose((k - IS) % 8, on));
            return yes(card != NO && p != NONE && { let m = &self.lives.minds[p as usize]; m.card == card || m.also == card });
        }
        if k >= MANY {
            let card = self.lives.asked[k - MANY];
            return if card == NO { 0.0 } else { self.lives.many.get(on.place as usize * cards().all.len() + card as usize).map_or(0.0, |n| *n as f32) };
        }
        if k >= MARK {
            let (what, on_) = ((k - MARK) / 8, (k - MARK) % 8);
            let id = self.whose(on_, on);
            return yes(id != NONE && self.marked(on_, id, what, on.day));
        }
        if k >= OF {
            let p = if k >= OF + 20 { on.other } else { on.worker };
            return if p == NONE { 0.0 } else { self.fact((k - OF) % 20, &On { person: p, ..*on }) };
        }
        let tie = |p: u32| if on.person == NONE || p == NONE { 0.0 } else { self.lives.minds[on.person as usize].tie(p) };
        match k {
            0 => return self.year as f32,
            1..=19 => {
                if on.person == NONE { return 0.0 }
                let (p, m) = (&self.all[on.person as usize], &self.lives.minds[on.person as usize]);
                match k {
                    1 => self.age(on.person, y.min(p.died)),
                    2 => yes(p.woman),
                    3 => p.purse,
                    4 => p.kids.iter().filter(|k| self.all[**k as usize].died == ALIVE).count() as f32,
                    5 => yes(self.homes[p.home as usize].who.len() == 1),
                    6 => m.lame,
                    7..=11 => p.traits[k - 7] as f32 / 31.0,
                    12..=18 => m.feel[k - 12],
                    _ => yes(p.job != NONE),
                }
            }
            20..=23 => {
                if on.home == NONE { return 0.0 }
                let h = &self.homes[on.home as usize];
                match k {
                    20 => (y - h.from) as f32 / YEAR as f32,
                    21 => self.lives.wear[on.home as usize],
                    22 => h.who.len() as f32,
                    _ => h.who.iter().filter(|p| self.age(**p, y) < 14.0).count() as f32,
                }
            }
            24..=32 => {
                let p = &self.places[on.place as usize];
                let c = cell(p.at, N);
                match k {
                    24 => p.pop as f32,
                    25 => yes(self.land.coast[c]),
                    26 => yes(self.land.river[c]),
                    27 => self.land.warm.v[c],
                    28 => self.land.rain.v[c],
                    29 => p.hit as f32 / p.pop.max(1) as f32,
                    30 => p.market.idle,
                    31 => self.land.steep.v[c],
                    _ => self.land.tint[c][3],
                }
            }
            33..=35 => {
                if on.firm == NONE { return 0.0 }
                let f = &self.firms[on.firm as usize];
                match k { 33 => f.staff.len() as f32, 34 => f.money, _ => (y - f.from) as f32 / YEAR as f32 }
            }
            38..=56 => if on.who == NONE { 0.0 } else { self.fact(k - 37, &On { person: on.who, ..*on }) },
            57 => on.dead as f32,
            58 => yes(on.who != NONE && on.who == on.person),
            59 => yes(on.worker != NONE && on.team != NONE && self.firms[on.team as usize].owner == on.worker),
            60 => if on.worker == NONE { 0.0 } else { self.lives.minds[on.worker as usize].name },
            61 => self.regions[self.places[on.place as usize].region].harvest,
            64 => yes(on.worker != NONE),
            65 => on.crew as f32,
            66 => yes(on.other != NONE && self.all[on.other as usize].died != ALIVE),
            67 => if on.other == NONE { 0.0 } else { yes(matches!(self.all[on.other as usize].cause, Cause::Accident | Cause::Drowned | Cause::Fire | Cause::Killed)) },
            68 => tie(on.other),
            69 => tie(on.worker),
            70 => yes(on.who != NONE && on.who == on.worker),
            62 | 63 => crate::grid::unit(crate::grid::hash2(self.year, self.places[on.place as usize].region as i32, self.land.seed as u32 ^ k as u32 * 7919)),
            _ => {
                if on.worker == NONE || on.card == NO { return 0.0 }
                self.lives.minds[on.worker as usize].skill.iter().find(|s| s.card == on.card).map_or(0.0, |s| if k == 36 { s.much } else { s.years })
            }
        }
    }
    // a person is the same one, whether asked for as `person` or as `who`
    pub(super) fn marked(&self, on: usize, id: u32, what: usize, day: i32) -> bool {
        let on = if matches!(on, 0 | 1 | 5 | 6) { 1 } else if on == 7 { 2 } else { on };
        self.lives.marks.get(&(on as u8, id, what)).is_some_and(|until| *until > day.max(self.now()))
    }
    fn whose(&self, k: usize, on: &On) -> u32 {
        [on.person, on.who, on.home, on.place, on.firm, on.worker, on.other, if on.who == NONE { NONE } else { self.all[on.who as usize].home }][k]
    }
    pub(super) fn times(&self, l: &[Times], on: &On) -> f32 {
        l.iter().map(|t| lerp(1.0, t.times, step(t.from, t.to, self.fact(t.fact, on)))).product()
    }

    pub fn lives(&mut self) {
        debug_assert_eq!(FACTS.len(), 71);
        let c = cards();
        let end = self.now() + YEAR - 1;
        self.lives.minds.resize(self.all.len(), Mind::new());
        self.lives.wear.resize(self.homes.len(), 0.0);
        self.lives.role.resize(self.spells.len(), 255);
        self.lives.wear.iter_mut().for_each(|w| *w = (*w + 0.009).min(1.0));
        self.lives.dead = 0;
        self.lives.stints.clear();
        let (new, dead) = (self.lives.seen, self.lives.gone.clone());
        self.hearts();
        self.mourn();
        self.roles(c, self.now());
        // who can be sent for, and how far it is
        let (np, nc) = (self.places.len(), c.all.len());
        let near: Vec<Vec<(u32, f32)>> = (0..np).map(|a| {
            if self.places[a].to != ALIVE { return vec![] }
            let mut l: Vec<(u32, f32)> = (0..np).filter(|b| self.places[*b].to == ALIVE).map(|b| (b as u32, far(self.places[a].at, self.places[b].at))).filter(|b| b.1 <= self.reach() * 1.3).collect();
            l.sort_by(|a, b| a.1.total_cmp(&b.1));
            l.truncate(8);
            l
        }).collect();
        let mut hands: Vec<Vec<u32>> = vec![vec![]; np * nc];
        for f in self.firms.iter().filter(|f| f.to == ALIVE) {
            for p in &f.staff {
                let m = &mut self.lives.minds[*p as usize];
                (m.load, m.till) = (0.0, m.till.max(self.spells[self.all[*p as usize].spell as usize].from as f32));
                for k in [m.card, m.also].into_iter().filter(|k| *k != NO) {
                    hands[f.place as usize * nc + k as usize].push(*p);
                }
            }
        }
        self.lives.many = hands.iter().map(|l| l.len() as u16).collect();
        self.lives.barred.retain(|_, until| *until > end);
        self.lives.kinds = vec![0; np];
        self.lives.here = vec![vec![]; np];
        for (i, f) in self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE) {
            self.lives.kinds[f.place as usize] |= 1 << f.kind;
            self.lives.here[f.place as usize].push(i as u32);
        }
        self.lives.around = near.iter().map(|l| l.iter().fold(0, |a, b| a | self.lives.kinds[b.0 as usize])).collect();
        let mut folk: Vec<Vec<u32>> = vec![vec![]; np];
        self.living.iter().filter(|p| self.all[**p as usize].died == ALIVE).for_each(|p| folk[self.place(*p) as usize].push(*p));
        folk.iter_mut().chain(hands.iter_mut()).for_each(|l| l.sort_by_cached_key(|p| (self.stands(*p), *p)));
        let dec = ((self.year - 1) as usize / 10).min(DECADES - 1);
        for (i, l) in hands.iter().enumerate() {
            self.lives.hands[i % nc.max(1)][dec] += l.len() as f32 / 10.0;
        }
        let mut asked = vec![0.0f32; np * nc];
        // all that turns up this year, day by day; what comes of it can be the next thing
        let (mut calls, later): (Vec<Call>, Vec<Call>) = std::mem::take(&mut self.lives.later).into_iter().partition(|c| c.day <= end);
        self.lives.later = later;
        // who waited over New Year still does, and somebody may have seen to it
        let start = self.now();
        self.lives.open.retain(|o| o.till >= start);
        for k in calls.iter_mut() {
            if k.since == NONE as i32 { self.now_there(c, k) } else if let Some(d) = self.seen_to(k) { k.day = d.day }
        }
        self.happened(c, new, &dead, &mut calls);
        self.lives.broke.clear();
        self.lives.idle.clear();
        if self.year >= 100 && self.year % 20 == 0 {
            self.values().into_iter().for_each(|(k, x)| self.lives.values[k].push(x));
        }
        self.turns_up(c, &hands, &mut calls);
        let mut row: BinaryHeap<std::cmp::Reverse<(i32, u32)>> = calls.iter().enumerate().map(|(i, c)| std::cmp::Reverse((c.day, i as u32))).collect();
        loop {
            let mut more = vec![];
            // whoever falls does so before anything of that day happens, and so does what the player does (lineage/)
            let next = row.peek().map_or(i32::MAX, |r| r.0 .0);
            // (and whoever has died before it is mourned before it: what is told of a day does not hang on what comes later in the year)
            if self.lives.gone.iter().any(|g| g.1 < next) {
                let (now, later) = std::mem::take(&mut self.lives.gone).into_iter().partition(|g| g.1 < next);
                self.lives.gone = now;
                self.mourn();
                self.lives.gone = later;
            }
            if let Some(turn) = self.next_turn().filter(|t| t.0 <= next) {
                self.take_turn(c, turn, &mut calls, &mut more);
            } else {
                let Some(std::cmp::Reverse((_, i))) = row.pop() else { break };
                if calls[i as usize].card == NO {
                    continue;
                }
                // (what threatens whoever is played from here on can be seen from the next morning on, and not before it has happened: they could do nothing about it)
                self.line.at = self.line.at.max(next + 1);
                self.see_to(c, &calls[i as usize], dec, &near, &hands, &folk, &mut asked, &mut more);
            }
            for m in more {
                if m.day > end {
                    self.lives.later.push(m);
                } else {
                    row.push(std::cmp::Reverse((m.day, calls.len() as u32)));
                    calls.push(m);
                }
            }
        }
        // where more is asked for than there are hands, more learn that job
        self.lives.want.resize(np * nc, 1.0);
        for (i, a) in asked.iter().enumerate() {
            let there = hands[i].len() as f32 * WORKDAYS * 0.7;
            let w = &mut self.lives.want[i];
            *w = lerp(*w, ((a + 8.0) / (there + 8.0)).clamp(0.05, 8.0), 0.4);
        }
        self.learn(c);
        self.goes_ways(&folk);
        self.heirs();
        self.mourn();
        self.roles(c, end);
        self.living.retain(|p| self.all[*p as usize].died == ALIVE);
        self.count();
        self.lives.toll = self.lives.dead as f32 / self.living.len().max(1) as f32;
        for p in &self.living {
            let m = &mut self.lives.minds[*p as usize];
            m.mem.retain(|m| m.now(end) > 0.03);
            m.feels(end);
            m.name *= 0.97;
        }
    }
    // a memory of something everybody can go through, card or none
    pub fn mark(&mut self, p: u32, feel: usize, of: usize, by: f32, day: i32, other: u32, text: &str, because: u32) -> u32 {
        if self.all[p as usize].died != ALIVE || self.age(p, day) < 4.0 {
            return NONE;
        }
        let place = self.place(p);
        let text = self.lives.text(text);
        let mut id = NONE;
        self.lives.remember(p, feel, of, by, day, &mut |l| { id = l.write(Happening { day, who: p, by: other, and: NONE, text, place, because, card: NONE }); id }, text);
        id
    }
    // weddings, births, lost work
    fn hearts(&mut self) {
        let family = thing("family");
        for i in self.lives.seen..self.events.len() {
            let e = &self.events[i];
            let (day, kind, a, b) = (e.day, e.kind, e.a, e.b);
            if kind == Kind::Wed && day >= self.now() {
                self.mark(a, JOY, family, 0.55, day, b, "married {by}", NONE);
                self.mark(b, JOY, family, 0.55, day, a, "married {by}", NONE);
            }
        }
        self.lives.seen = self.events.len();
        for k in self.lives.born..self.all.len() {
            let (m, f, day) = (self.all[k].mother, self.all[k].father, self.all[k].born);
            if m != NONE && day >= self.now() {
                [m, f].into_iter().for_each(|p| { self.mark(p, JOY, thing("child"), 0.4, day, k as u32, "{by} was born", NONE); });
            }
        }
        self.lives.born = self.all.len();
        for (p, f, day, why) in std::mem::take(&mut self.lives.quit) {
            let (work, money) = (thing("work"), thing("money"));
            self.lives.idle.push((p, f, day));
            if why == Why::Sacked {
                continue; // whoever sent them away has said why
            }
            let led = self.spells.iter().rev().take(60_000).find(|s| s.who == p && s.firm == f && s.to >= day).is_some_and(|s| s.boss);
            if why == Why::Closed && led && self.firms[f as usize].end == Ended::Broke {
                // what was on their mind when it went wrong
                let from = self.lives.minds[p as usize].most(GRIEF, day).filter(|g| g.0 > 0.3).map_or(NONE, |g| g.1);
                self.mark(p, SHAME, money, 0.5, day, NONE, "the business went under", from);
                self.lives.broke.push((p, f, day));
            } else if why == Why::LetGo || why == Why::Closed {
                self.mark(p, if self.all[p as usize].traits[4] > 15 { ANGER } else { SHAME }, work, 0.22, day, NONE, if why == Why::LetGo { "was let go" } else { "lost the work when the business closed" }, NONE);
            }
        }
        // what they cannot do any more
        let end = self.now() + YEAR - 1;
        for i in 0..self.living.len() {
            let p = self.living[i];
            let m = &self.lives.minds[p as usize];
            if self.all[p as usize].died != ALIVE || self.holds(p) || self.all[p as usize].job == NONE || !self.has_time(p) || m.card == NO || m.feel[FEAR] < 0.4 && m.lame < 0.5 {
                continue;
            }
            let mut d = self.dice(0xafa1d, self.key(p), self.year);
            let (fear, lame) = (m.fears(&cards().all[m.card as usize].of, end), m.lame);
            let day = self.all[p as usize].busy.max(self.now() + d.below(YEAR as usize) as i32);
            if d.f() < (fear - 0.45) * 1.4 {
                self.stop(p, day, Why::Afraid);
            } else if d.f() < (lame - 0.5) * 0.6 {
                self.stop(p, day, Why::Hurt);
            }
        }
        self.heirs();
    }
    // whoever was close to somebody who died; and what took them is feared
    pub(super) fn mourn(&mut self) {
        let family = thing("family");
        for (p, day) in std::mem::take(&mut self.lives.gone) {
            let q = &self.all[p as usize];
            let (age, last, cause) = (self.age(p, day), q.last, q.cause);
            let mut near: Vec<(u32, f32)> = vec![];
            if last != NONE && self.all[last as usize].last == p {
                near.push((last, 0.85));
            }
            if let Some(q) = self.lives.promised.remove(&p) {
                near.push((q, 0.8));
            }
            let killed = matches!(cause, Cause::Killed);
            near.extend(q.kids.iter().map(|k| (*k, if age > 70.0 { 0.35 } else { 0.6 })));
            for m in [q.mother, q.father].into_iter().filter(|m| *m != NONE) {
                near.push((m, if age < 1.0 { 0.55 } else { 0.9 }));
                near.extend(self.all[m as usize].kids.iter().filter(|k| **k != p).map(|k| (*k, 0.3)));
            }
            near.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
            near.dedup_by_key(|n| n.0);
            let (from, by) = self.lives.fatal.get(&p).map_or((NONE, None), |f| (f.0, Some(f.1)));
            let by = by.or(match cause {
                Cause::Drowned => Some(thing("water")),
                Cause::Fire => Some(thing("fire")),
                Cause::Flood => Some(thing("river")),
                _ => None,
            });
            for (n, close) in near {
                let warm = 0.7 + 0.5 * self.all[n as usize].traits[1] as f32 / 31.0;
                let id = self.mark(n, GRIEF, family, close * warm, day, p, "lost {by}", from);
                if let (Some(of), true) = (by, id != NONE) {
                    let bold = 1.3 - 0.8 * self.all[n as usize].traits[0] as f32 / 31.0;
                    self.mark(n, FEAR, of, close * 0.6 * bold, day, p, "what happened to {by}", id);
                    if killed {
                        let hot = 0.6 + 0.8 * self.all[n as usize].traits[4] as f32 / 31.0;
                        self.mark(n, ANGER, of, close * 0.8 * hot, day, p, "what a stranger did to {by}", id);
                    }
                }
            }
        }
    }
    // Which of the jobs of a business somebody does there: what they can, what they like, and what is asked for
    // `from`: the day it is settled on
    fn roles(&mut self, c: &'static Cards, from: i32) {
        let nc = c.all.len();
        self.lives.want.resize(self.places.len() * nc, 1.0);
        self.lives.role.resize(self.spells.len(), 255); // heirs have just begun
        let schools: Vec<(f32, f32)> = self.firms.iter().filter(|f| f.to == ALIVE && f.kind as usize == super::trades::TEACHER).map(|f| self.places[f.place as usize].at).collect();
        for f in 0..self.firms.len() {
            if self.firms[f].to != ALIVE {
                continue;
            }
            let (kind, place, owner) = (self.firms[f].kind as usize, self.firms[f].place as usize, self.firms[f].owner);
            let late = self.year >= TRADES[kind].turn;
            // (a list of its own: who has learnt long enough stops and starts again below, and goes to its end)
            for p in self.firms[f].staff.clone() {
                let (spell, boss) = (self.all[p as usize].spell, p == owner);
                let mut d = self.dice(0x701e5, self.key(p), self.year);
                let m = &self.lives.minds[p as usize];
                let also = if !boss || self.firms[f].staff.len() >= 8 { NO } else if m.spell == spell && m.late == late && m.also != NO { m.also } else { let l = &self.lives.does[at(kind, false, late)]; l[self.takes_up(c, p, place, l, &mut d)] };
                // the same work is not done twice
                self.lives.minds[p as usize].also = if also == self.lives.minds[p as usize].card { NO } else { also };
                let m = &self.lives.minds[p as usize];
                let l = &self.lives.does[at(kind, boss, late)];
                let shift = if late { 4 } else { 0 };
                let same = m.spell == spell && m.late == late && self.lives.role[spell as usize] >> shift & 15 != 15;
                // hardly anything to do, and somebody else has too much
                let idle = same && !boss && m.card != NO && self.lives.want[place * nc + m.card as usize] < 0.5 && d.f() < 0.12;
                // who has learnt long enough is a hand like the others (whoever is busy with something else on that day is so next time)
                let grown = if same && !boss && m.card != NO && self.all[p as usize].busy <= from { c.all[m.card as usize].grows.as_ref().filter(|g| m.skill.iter().any(|s| s.card == m.card && s.years >= g.1)).and_then(|g| l.iter().position(|k| *k != NO && c.all[*k as usize].job == g.0)) } else { None };
                if same && !idle && grown.is_none() {
                    continue;
                }
                let nth = grown.unwrap_or_else(|| self.takes_up(c, p, place, l, &mut d));
                let card = l[nth];
                let mut spell = spell;
                if grown.is_some() {
                    self.stop(p, from, Why::Grew);
                    self.start(p, f as u32, from, false);
                    spell = self.all[p as usize].spell;
                    self.lives.role.resize(self.spells.len(), 255);
                    let m = &mut self.lives.minds[p as usize];
                    let by = m.knows(m.card) * 0.8;
                    if m.knows(card) < by {
                        let by = 1.0 - (1.0 - by) / (1.0 - m.knows(card));
                        m.learns(card, by, 0.0);
                    }
                    self.mark(p, PRIDE, thing("work"), 0.3, from, NONE, &format!("had learnt long enough, and worked as {} from then on", c.all[card as usize].job), NONE);
                }
                let r = &mut self.lives.role[spell as usize];
                *r = *r & !(15 << shift) | (nth as u8) << shift;
                let m = &mut self.lives.minds[p as usize];
                (m.spell, m.late, m.card) = (spell, late, card);
                if m.also == card {
                    m.also = NO;
                }
                // what has to be taught is not begun from nothing, where there is a school
                for k in [m.card, m.also].into_iter().filter(|k| *k != NO && c.all[*k as usize].taught) {
                    if m.knows(k) < 0.3 && schools.iter().any(|s| far(*s, self.places[place].at) < 12_000.0) {
                        let by = 1.0 - 0.7 / (1.0 - m.knows(k));
                        m.learns(k, by, 0.0);
                    }
                }
            }
        }
    }
    fn takes_up(&self, c: &'static Cards, p: u32, place: usize, l: &[u16], d: &mut Dice) -> usize {
        let m = &self.lives.minds[p as usize];
        let v: Vec<f32> = l.iter().map(|k| {
            if *k == NO { return 1.0 }
            let k = *k as usize;
            let like: f32 = c.all[k].draw.iter().zip(self.all[p as usize].traits).map(|(a, b)| a * (b as f32 - 15.5) / 15.5).sum();
            self.lives.want[place * c.all.len() + k].clamp(0.05, 5.0) * (1.0 + 5.0 * m.knows(k as u16)) * (like * 0.8).exp() * (1.0 - 0.9 * m.fears(&c.all[k].of, self.now())) * if (c.all[k].age.0..=c.all[k].age.1).contains(&self.age(p, self.now())) { 1.0 } else { 0.001 }
        }).collect();
        let mut x = d.f() * v.iter().sum::<f32>();
        v.iter().position(|v| { x -= v; x <= 0.0 }).unwrap_or(v.len() - 1)
    }
    // which values the facts really have: whoever writes a card has to know
    fn values(&self) -> Vec<(usize, f32)> {
        let mut out = vec![];
        let mut see = |k: std::ops::RangeInclusive<usize>, on: On| k.for_each(|k| out.push((k, self.fact(k, &on))));
        let grown: Vec<u32> = self.living.iter().copied().filter(|p| self.age(*p, self.now()) >= 18.0).collect();
        for p in grown.iter().step_by(29) {
            see(2..=19, self.on(*p));
            see(20..=23, self.on(*p));
        }
        self.living.iter().step_by(29).for_each(|p| see(1..=1, self.on(*p)));
        (0..self.places.len()).filter(|p| self.places[*p].to == ALIVE && self.places[*p].pop > 0).for_each(|p| { see(24..=32, On::place(p as u32)); see(61..=63, On::place(p as u32)) });
        (0..self.firms.len()).filter(|f| self.firms[*f].to == ALIVE).step_by(5).for_each(|f| see(33..=35, On { firm: f as u32, ..On::place(self.firms[f].place) }));
        for p in grown.iter().filter(|p| self.lives.minds[**p as usize].card != NO).step_by(5) {
            see(36..=37, On { worker: *p, card: self.lives.minds[*p as usize].card, ..self.on(*p) });
        }
        out
    }
    fn fits(&self, at: u32, around: bool, to: To, on: &On) -> bool {
        at == 0 || at & if to == To::Firm { if on.firm == NONE { 0 } else { 1 << self.firms[on.firm as usize].kind } } else if around { self.lives.around[on.place as usize] } else { self.lives.kinds[on.place as usize] } != 0
    }
    // who speaks for a home
    fn speaks(&self, h: u32) -> u32 {
        let w = &self.homes[h as usize].who;
        w.iter().copied().find(|p| self.age(*p, self.now()) >= 18.0).unwrap_or(w[0])
    }
    fn seen_to(&self, k: &Call) -> Option<Deed> {
        let what = self.lives.keys[self.lives.first[k.card as usize] + k.nth as usize];
        self.lives.deeds.iter().find(|d| d.who == k.on.person && d.what == what && d.since == k.since && d.day >= self.now()).copied()
    }
    // what was to come back later finds things as they are by then: others may live in the house, or it stands empty
    fn now_there(&self, c: &'static Cards, k: &mut Call) {
        let o = k.on;
        let to = if k.danger { To::Person } else { c.all[k.card as usize].works[k.nth as usize].to };
        k.on = match to {
            To::Home if o.home != NONE => match &self.homes[o.home as usize] {
                h if h.to != ALIVE || h.who.is_empty() => On { home: NONE, ..o },
                _ => self.on(self.speaks(o.home)),
            },
            To::Person if o.person != NONE && self.all[o.person as usize].died == ALIVE => self.on(o.person),
            To::Firm if o.firm != NONE => On { person: self.firms[o.firm as usize].owner, ..o },
            _ => o,
        };
        (k.on.other, k.on.dues) = (if o.other != NONE && self.all[o.other as usize].died == ALIVE && o.other != k.on.person { o.other } else { NONE }, o.dues);
    }
    // what really happened this year and gives somebody work: births, weddings, deaths, new houses...
    fn happened(&self, c: &'static Cards, new: usize, dead: &[(u32, i32)], out: &mut Vec<Call>) {
        let start = self.now();
        let is = |w: &str| EVENTS.iter().position(|e| *e == w).unwrap();
        let alive = |p: u32| p != NONE && self.all[p as usize].died == ALIVE;
        let what = is("birth");
        for k in self.living.iter().copied().filter(|k| self.all[*k as usize].born >= start) {
            let q = &self.all[k as usize];
            if let Some(m) = [q.mother, q.father].into_iter().find(|m| alive(*m)) {
                self.starts(c, what, On { other: k, ..self.on(m) }, q.born, NONE, 0, out);
            }
        }
        let (wedding, moving) = (is("wedding"), is("moving in"));
        for e in self.events[new.min(self.events.len())..].iter().filter(|e| e.day >= start && alive(e.a)) {
            if e.kind == Kind::Wed && alive(e.b) {
                self.starts(c, wedding, On { other: e.b, ..self.on(e.a) }, e.day, NONE, 0, out);
            } else if e.kind == Kind::Move && self.homes[self.all[e.a as usize].home as usize].who[0] == e.a {
                self.starts(c, moving, self.on(e.a), e.day, NONE, 0, out);
            }
        }
        for (p, day) in dead.iter().filter(|d| d.1 >= start) {
            self.death(c, *p, *day, self.lives.fatal.get(p).map_or(NONE, |f| f.0), 0, out);
        }
        let what = is("new home");
        for (h, _) in self.homes.iter().enumerate().filter(|h| h.1.from >= start && h.1.to == ALIVE && !h.1.who.is_empty()) {
            // (whoever had it built has paid for all of it already)
            self.starts(c, what, On { dues: self.homes[h].built, ..self.on(self.speaks(h as u32)) }, self.homes[h].from, NONE, 0, out);
        }
        let what = is("new business");
        for (i, f) in self.firms.iter().enumerate().filter(|f| f.1.from >= start && f.1.to == ALIVE && alive(f.1.owner)) {
            self.starts(c, what, On { firm: i as u32, place: f.place, ..self.on(f.owner) }, f.from, NONE, 0, out);
        }
        let what = is("broke");
        for (p, f, day) in self.lives.broke.iter().filter(|b| b.2 >= start && alive(b.0)) {
            self.starts(c, what, On { place: self.firms[*f as usize].place, ..self.on(*p) }, *day, self.lives.minds[*p as usize].most(SHAME, *day).map_or(NONE, |m| m.1), 0, out);
        }
        let what = is("out of work");
        for (p, _, day) in self.lives.idle.iter().filter(|b| alive(b.0) && self.all[b.0 as usize].job == NONE) {
            self.starts(c, what, self.on(*p), *day, NONE, 0, out);
        }
        let what = is("illness");
        for k in self.cases.iter().rev().take_while(|k| k.day >= start - YEAR).filter(|k| k.day >= start && alive(k.who)) {
            self.starts(c, what, self.on(k.who), k.shows, NONE, 0, out);
        }
    }
    // somebody has died: it is their closest one who has to see to things
    pub(super) fn death(&self, c: &'static Cards, p: u32, day: i32, because: u32, deep: u8, out: &mut Vec<Call>) {
        let q = &self.all[p as usize];
        let there = |k: &u32| *k != NONE && *k != p && self.all[*k as usize].died == ALIVE && self.age(*k, day) >= 16.0;
        let Some(by) = [q.last, q.partner].into_iter().chain(q.kids.iter().copied()).chain([q.mother, q.father]).chain(self.homes[q.home as usize].who.iter().copied()).find(there) else { return };
        let on = On { other: p, ..self.on(by) };
        let what = |w: &str| EVENTS.iter().position(|e| *e == w).unwrap();
        self.starts(c, what("death"), on, day, because, deep, out);
        if matches!(q.cause, Cause::Accident | Cause::Drowned | Cause::Fire | Cause::Killed) {
            self.starts(c, what("violent death"), on, day, because, deep, out);
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn starts(&self, c: &'static Cards, what: usize, on: On, day: i32, because: u32, deep: u8, out: &mut Vec<Call>) {
        for (card, nth) in &self.lives.starts[what] {
            let w = &c.all[*card as usize].works[*nth as usize];
            let on = match w.to { To::Place => On { other: on.other, ..On::place(on.place) }, To::Firm if on.firm == NONE => continue, _ => on };
            let mut d = self.dice(self.lives.keys[self.lives.first[*card as usize] + *nth as usize] ^ 0xe7e, self.key(if on.other != NONE { on.other } else { on.person }), day);
            let on = On { day: day.max(self.now()), ..on };
            if (w.years.0..=w.years.1).contains(&(self.year as f32)) && self.fits(w.at, w.around, w.to, &on) && d.f() < w.rate * self.times(&w.more, &on) {
                out.push(Call { day: day.max(self.now()), card: *card, nth: *nth, danger: false, on, because, deep, by: NONE, since: NONE as i32 });
            }
        }
    }
    // Things that turn up by themselves. For most of them it is thrown when it comes, and in most years that is not at all
    fn turns_up(&self, c: &'static Cards, hands: &[Vec<u32>], out: &mut Vec<Call>) {
        // each throws for itself, by its key: so nothing changes for anybody because somebody else has come or gone
        let alive: Vec<(u32, u32)> = self.living.iter().map(|p| (*p, &self.all[*p as usize])).filter(|p| p.1.died == ALIVE).map(|p| (p.0, p.1.key)).collect();
        let homes: Vec<(u32, u32)> = self.homes.iter().enumerate().filter(|h| h.1.to == ALIVE && !h.1.who.is_empty()).map(|h| (h.0 as u32, h.1.key)).collect();
        let firms: Vec<(u32, u32)> = self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE && f.1.owner != NONE).map(|f| (f.0 as u32, f.1.key)).collect();
        let places: Vec<(u32, u32)> = (0..self.places.len() as u32).filter(|p| { let p = &self.places[*p as usize]; p.to == ALIVE && p.pop > 0 }).map(|p| (p, p)).collect();
        let nc = c.all.len();
        let start = self.now();
        let speaks = |h: u32| { let w = &self.homes[h as usize].who; w.iter().copied().find(|p| self.age(*p, start) >= 18.0).unwrap_or(w[0]) };
        let throw = |out: &mut Vec<Call>, l: Of, ci: usize, nth: usize, danger: bool, rate: f32, season: usize, more: &[Times], fits: &dyn Fn(&On) -> bool, on: &dyn Fn(u32) -> On| {
            // what goes by the year alone is the same for all of them
            let (of_year, more): (Vec<Times>, Vec<Times>) = more.iter().copied().partition(|t| t.fact == 0);
            let rate = rate * self.times(&of_year, &On::place(NONE));
            let most = rate * more.iter().map(|t| t.times.max(1.0)).product::<f32>();
            if most <= 0.0 {
                return;
            }
            // most of them are ruled out by one question or two: those that take away the most are asked first
            let mut order: Vec<usize> = (0..more.len()).collect();
            order.sort_by(|a, b| (more[*a].times.min(1.0) / more[*a].times.max(1.0)).total_cmp(&(more[*b].times.min(1.0) / more[*b].times.max(1.0))));
            let mut is = vec![1.0f32; more.len()];
            let all = self.lives.first[ci] + nth + if danger { c.all[ci].works.len() } else { 0 };
            let gap = |d: &mut Dice| -((1.0 - d.f()).max(1e-7).ln() / most) as f64;
            let mut see = |who: u32, t: f32, d: &mut Dice| {
                let t = if season == 0 { t } else { (0.04 + (season - 1) as f32 * 0.25 + (t - 0.5) * 0.36).rem_euclid(1.0) };
                let day = start + ((t * YEAR as f32) as i32).min(YEAR - 1);
                let on = On { day, ..on(who) };
                let at = d.f() * most;
                if at >= most || !fits(&on) {
                    return;
                }
                let mut can = most * 1.0001;
                let out_ = order.iter().any(|k| {
                    let t = &more[*k];
                    is[*k] = lerp(1.0, t.times, step(t.from, t.to, self.fact(t.fact, &on)));
                    can *= is[*k] / t.times.max(1.0);
                    at >= can
                });
                if out_ || at >= rate * is.iter().product::<f32>() {
                    return;
                }
                out.push(Call { day, card: ci as u16, nth: nth as u16, danger, on, because: NONE, deep: 0, by: NONE, since: NONE as i32 });
            };
            match l {
                Of::All(there) => {
                    // nearly all of them see nothing of it this year: that is the first throw
                    let none = (-most).exp();
                    for (k, key) in there {
                        let mut d = self.dice(self.lives.keys[all] ^ 0x2e3, *key, self.year);
                        if 1.0 - d.clone().f() <= none {
                            continue;
                        }
                        let mut x = gap(&mut d);
                        while x < 1.0 {
                            see(*k, x as f32, &mut d);
                            x += gap(&mut d);
                        }
                    }
                }
                Of::Each(l) => for p in l {
                    let mut d = self.dice(self.lives.keys[all], self.key(*p), self.year);
                    let mut x = gap(&mut d);
                    while x < 1.0 {
                        see(*p, x as f32, &mut d);
                        x += gap(&mut d);
                    }
                },
            }
        };
        let open = |y: (f32, f32)| (y.0..=y.1).contains(&(self.year as f32));
        // every card has dice of its own, so it is the same in whatever order
        let found: Vec<Vec<Call>> = c.all.par_iter().enumerate().map(|(ci, card)| {
            let mut o = vec![];
            let out = &mut o;
            for (n, w) in card.works.iter().enumerate().filter(|w| w.1.when == 0 && open(w.1.years)) {
                let here = |o: &On| self.fits(w.at, w.around, w.to, o);
                match w.to {
                    To::Person => throw(out, Of::All(&alive), ci, n, false, w.rate, w.season, &w.more, &here, &|p| self.on(p)),
                    To::Home => throw(out, Of::All(&homes), ci, n, false, w.rate, w.season, &w.more, &here, &|h| self.on(speaks(h))),
                    To::Firm => throw(out, Of::All(&firms), ci, n, false, w.rate, w.season, &w.more, &here, &|f| { let f_ = &self.firms[f as usize]; On { firm: f, place: f_.place, ..self.on(f_.owner) } }),
                    To::Place => throw(out, Of::All(&places), ci, n, false, w.rate, w.season, &w.more, &here, &|p| On::place(p)),
                }
            }
            if card.dangers.is_empty() {
                return o;
            }
            let who: Vec<u32> = (0..self.places.len()).flat_map(|p| hands[p * nc + ci].iter().copied()).collect();
            for (n, g) in card.dangers.iter().enumerate().filter(|g| open(g.1.years)) {
                // who does two jobs is at each of them half the time
                throw(out, Of::Each(&who), ci, n, true, g.rate, g.season, &g.more, &|o| self.lives.minds[o.person as usize].also == NO || crate::grid::unit(crate::grid::hash2(self.key(o.person) as i32, self.year, (ci * 16 + n) as u32)) < 0.5, &|p| On { worker: p, card: ci as u16, team: self.all[p as usize].job, ..self.on(p) });
            }
            o
        }).collect();
        out.extend(found.into_iter().flatten());
    }
    // the best one of those who could come in time
    fn send_for(&self, card: usize, nc: usize, on: &On, day: i32, wait: f32, urgent: bool, near: &[(u32, f32)], hands: &[Vec<u32>], d: &mut Dice) -> Option<(u32, f32)> {
        for (place, km) in near {
            let l = &hands[*place as usize * nc + card];
            if l.is_empty() {
                continue;
            }
            let from = self.from_row(l, d);
            let mut best = (f32::MIN, NONE, 0.0);
            for i in 0..l.len().min(12) {
                let w = l[(from + i) % l.len()];
                let q = &self.all[w as usize];
                let m = &self.lives.minds[w as usize];
                let start = if urgent { m.well } else { m.till.max(m.well) }.max(day as f32);
                if w == on.person || q.died != ALIVE || q.job == NONE || start - day as f32 > wait {
                    continue;
                }
                let tie = if on.person == NONE { 0.0 } else { self.lives.minds[on.person as usize].tie(w) };
                let s = m.name * 0.5 + m.knows(card as u16) * 0.6 + tie - (start - day as f32) / (wait + 1.0) * 0.7 - km / 9000.0;
                if s > best.0 {
                    best = (s, w, start);
                }
            }
            if best.1 != NONE {
                return Some((best.1, best.2));
            }
        }
        None
    }
    fn ruled_out(&self, more: &[Times], on: &On) -> bool {
        more.iter().any(|t| (MARK..MANY).contains(&t.fact) && t.times == 0.0 && step(t.from, t.to, self.fact(t.fact, on)) >= 1.0)
    }
    #[allow(clippy::too_many_arguments)]
    fn see_to(&mut self, c: &'static Cards, call: &Call, dec: usize, near: &[Vec<(u32, f32)>], hands: &[Vec<u32>], folk: &[Vec<u32>], asked: &mut [f32], more: &mut Vec<Call>) {
        let (ci, card, nc) = (call.card as usize, &c.all[call.card as usize], c.all.len());
        let mut on = On { day: call.day, ..call.on };
        if on.person != NONE && (self.all[on.person as usize].died != ALIVE || self.all[on.person as usize].born > call.day) {
            return;
        }
        // asked for by another job: only in the years there is such a thing, and where there is
        let (years, to, at, around) = if call.danger { ((0.0, 9999.0), To::Person, 0, false) } else { let w = &card.works[call.nth as usize]; (w.years, w.to, w.at, w.around) };
        if !(years.0..=years.1).contains(&(self.year as f32)) || !self.fits(at, around, to, &on) || to == To::Home && on.home == NONE || to == To::Firm && (on.firm == NONE || self.firms[on.firm as usize].to != ALIVE) {
            return;
        }
        if call.danger && self.all[on.worker as usize].job == NONE {
            return; // sent away or gone since
        }
        // what a mark rules out it rules out on the day itself too, and for who is sent by another job
        if self.ruled_out(if call.danger { &card.dangers[call.nth as usize].more } else { &card.works[call.nth as usize].more }, &on) {
            return;
        }
        let all = self.lives.first[ci] + call.nth as usize + if call.danger { card.works.len() } else { 0 };
        let mut d = self.dice(self.lives.keys[all] ^ 0x5ee, if on.person == NONE { on.place } else { self.key(on.person) }, call.day);
        if call.since != NONE as i32 {
            // they have waited long enough, or somebody from far away has seen to it
            let w = &card.works[call.nth as usize];
            let mut root = Root { card: ci as u32, says: &w.says, names: &w.names, crew: vec![], lost: vec![], because: call.because, id: NONE, deep: call.deep, all, of: w.of.first().or(card.of.first()).copied().unwrap_or(thing("work")) };
            let deed = self.seen_to(call);
            if deed.is_some() {
                if let Some(o) = self.lives.open.iter_mut().find(|o| o.who == on.person && o.what == self.lives.keys[all] && o.since == call.since) {
                    o.till = call.day;
                }
                // (within the year, as everything that comes of it)
                let day = call.day.min(self.now() + YEAR - 1);
                let (because, text, place) = (self.root(&mut root, &on, day), self.lives.text("a stranger came and helped"), on.place);
                self.lives.remember(on.person, JOY, thing("stranger"), 0.45, day, &mut |l| l.write(Happening { day, who: on.person, by: NONE, and: NONE, text, place, because, card: ci as u32 }), text);
            }
            let well = deed.is_some() || w.alone > 0.0 && d.f() < w.alone;
            let t = &mut self.lives.tally[all][dec];
            if well { t.alone += 1 } else { t.undone += 1 }
            return self.comes_of(c, if well { &w.done } else { &w.undone }, &on, call.day, &mut root, dec, folk, &mut d, more);
        }
        self.lives.tally[all][dec].calls += 1;
        if call.danger {
            let g = &card.dangers[call.nth as usize];
            on.team = self.all[on.worker as usize].job;
            let crew: Vec<u32> = { self.firms[on.team as usize].staff.iter().copied().filter(|p| *p != on.worker && [self.lives.minds[*p as usize].card, self.lives.minds[*p as usize].also].contains(&(ci as u16))).take(6).collect() };
            on.crew = 1 + crew.len() as u8;
            let mut root = Root { card: ci as u32, says: &g.says, names: &g.names, crew, lost: vec![], because: call.because, id: NONE, deep: call.deep, all, of: g.of.first().or(card.of.first()).copied().unwrap_or(thing("work")) };
            return self.comes_of(c, &g.then, &on, call.day, &mut root, dec, folk, &mut d, more);
        }
        let w = &card.works[call.nth as usize];
        let mut root = Root { card: ci as u32, says: &w.says, names: &w.names, crew: vec![], lost: vec![], because: call.because, id: NONE, deep: call.deep, all, of: w.of.first().or(card.of.first()).copied().unwrap_or(thing("work")) };
        let long = w.days * self.times(&w.days_more, &on);
        asked[on.place as usize * nc + ci] += long * w.hands as f32;
        let price = (long * w.hands as f32 + w.costs * self.times(&w.costs_more, &on)) / WORKDAYS;
        let afraid = !w.urgent && on.person != NONE && d.f() < self.lives.minds[on.person as usize].fears(&w.of, call.day) * 0.8;
        // for a child the grown-ups pay
        let pays = if on.person == NONE || self.age(on.person, call.day) >= 18.0 { on.person } else { self.homes[self.all[on.person as usize].home as usize].who.iter().copied().filter(|p| self.age(*p, call.day) >= 18.0).max_by(|a, b| self.all[*a as usize].purse.total_cmp(&self.all[*b as usize].purse)).unwrap_or(on.person) };
        // what has to be done to the house itself is for whoever it belongs to, and some of those put it off
        let landlord = if on.home != NONE && self.homes[on.home as usize].rent > 0.0 && super::homes::mends(w) { self.homes[on.home as usize].owner } else { NONE };
        let pays = if landlord != NONE { landlord } else { pays };
        let puts_off = landlord != NONE && !w.urgent && d.f() < lerp(0.55, 0.0, self.all[landlord as usize].traits[1] as f32 / 24.0);
        // what a business needs all the time it pays out of what it runs on (work.rs); only one that is nearly broke cannot
        let firm = if w.to == To::Firm { on.firm } else { NONE };
        let dues = w.dues || on.dues || firm != NONE;
        let short = firm != NONE && !w.dues && { let f = &self.firms[firm as usize]; !TRADES[f.kind as usize].public && f.money < -0.4 - 0.35 * f.staff.len() as f32 };
        let poor = puts_off || short || !dues && pays != NONE && self.all[pays as usize].purse + 0.04 < price;
        // their own people first, whoever leads it among them
        let mut found = if firm == NONE { None } else {
            self.firms[firm as usize].staff.iter().copied().filter(|p| [self.lives.minds[*p as usize].card, self.lives.minds[*p as usize].also].contains(&(ci as u16))).map(|p| {
                let m = &self.lives.minds[p as usize];
                (p, if w.urgent { m.well } else { m.till.max(m.well) }.max(call.day as f32), m.knows(ci as u16).max(0.08))
            }).filter(|x| x.1 - call.day as f32 <= w.wait).max_by(|a, b| (a.2 - (a.1 - call.day as f32) / (w.wait + 1.0) * 0.7).total_cmp(&(b.2 - (b.1 - call.day as f32) / (w.wait + 1.0) * 0.7)))
        };
        // whoever did it the last time has to answer for it
        if call.by != NONE && !afraid && !poor && call.by != on.person {
            let (q, m) = (&self.all[call.by as usize], &self.lives.minds[call.by as usize]);
            let from = if w.urgent { m.well } else { m.till.max(m.well) }.max(call.day as f32);
            if q.died == ALIVE && q.job != NONE && from - call.day as f32 <= w.wait && (m.card == ci as u16 || m.also == ci as u16 || w.near.iter().chain(&card.near).any(|n| m.card != NO && c.all[m.card as usize].job == *n)) {
                found = Some((call.by, from, m.knows(ci as u16).max(0.08)));
            }
        }
        if found.is_none() && !afraid && !poor {
            found = self.send_for(ci, nc, &on, call.day, w.wait, w.urgent, &near[on.place as usize], hands, &mut d).map(|f| (f.0, f.1, self.lives.minds[f.0 as usize].knows(ci as u16).max(0.08)));
            if found.is_none() {
                for n in if w.near.is_empty() { &card.near } else { &w.near } {
                    let Some(k) = c.all.iter().position(|c| c.job == *n) else { continue };
                    found = self.send_for(k, nc, &on, call.day, w.wait, w.urgent, &near[on.place as usize], hands, &mut d).map(|f| (f.0, f.1, (self.lives.minds[f.0 as usize].knows(k as u16) * 0.5).max(self.lives.minds[f.0 as usize].knows(ci as u16)).max(0.05)));
                    if found.is_some() {
                        self.lives.tally[all][dec].near += 1;
                        break;
                    }
                }
            }
        }
        let Some((who, start, skill)) = found else {
            // nobody comes: by themselves, or not at all
            let t = &mut self.lives.tally[all][dec];
            (t.poor, t.afraid) = (t.poor + poor as u32, t.afraid + afraid as u32);
            // what comes of it waits as long as they do: until then somebody may still see to it
            if w.wait >= 1.0 && on.person != NONE {
                let mut wait = Call { day: call.day + w.wait.min(WAITS) as i32, since: call.day, on, ..call.clone() };
                let (by, and) = self.named(&w.names, on.person, &on);
                let text = self.lives.text(&w.says);
                self.lives.open.push(Open { who: on.person, since: call.day, till: wait.day, what: self.lives.keys[all], card: ci as u32, text, by, and, why: if puts_off { LANDLORD } else if poor { POOR } else if afraid { AFRAID } else { NOBODY }, taught: card.taught, days: w.days });
                if let Some(d) = self.seen_to(&wait) {
                    wait.day = d.day.max(call.day);
                }
                return more.push(wait);
            }
            let well = w.alone > 0.0 && d.f() < w.alone;
            if well { t.alone += 1 } else { t.undone += 1 }
            if puts_off && !well && on.person != NONE {
                self.lives.tie(on.person, landlord, -0.12);
            }
            // the one who did it is nobody: what is said about them goes nowhere
            return self.comes_of(c, if well { &w.done } else { &w.undone }, &on, call.day, &mut root, dec, folk, &mut d, more);
        };
        (on.worker, on.card) = (who, ci as u16);
        // others of the same business help, as far as they are free
        let firm = self.all[who as usize].job;
        on.team = firm;
        let mut crew: Vec<u32> = if w.hands > 1 { self.firms[firm as usize].staff.iter().copied().filter(|p| { let m = &self.lives.minds[*p as usize]; *p != who && *p != on.person && m.well <= start && (w.urgent || m.till <= start + w.wait) }).collect() } else { vec![] };
        crew.sort_by_key(|p| self.lives.minds[*p as usize].card != ci as u16);
        crew.truncate(w.hands as usize - 1);
        let many = 1.0 + crew.len() as f32;
        let days = long / (0.45 + 0.65 * skill) * w.hands as f32 / many;
        for p in std::iter::once(who).chain(crew.iter().copied()) {
            let m = &mut self.lives.minds[p as usize];
            let from = m.till.max(start);
            (m.load, m.till) = (m.load + days, from + days * YEAR as f32 / WORKDAYS);
            if on.home != NONE && super::homes::mends(w) {
                let to = m.till.ceil() as i32;
                self.lives.stints.push(super::ahead::Stint { who: p, home: on.home, card: ci as u32, from: from as i32, to });
            }
        }
        if !dues && on.person != NONE {
            let owner = self.firms[firm as usize].owner;
            let hers = long * w.hands as f32 / WORKDAYS * 0.6;
            // (what it took besides the work goes to whoever sells it; and who is a little short pays a little less)
            let paid = self.takes(&[pays], price) / price.max(1e-6);
            self.puts(Where::Purse(who), hers * paid);
            self.puts(Where::Purse(if owner == NONE { who } else { owner }), (long * w.hands as f32 / WORKDAYS - hers) * paid);
            self.puts(Where::Shops, (price - long * w.hands as f32 / WORKDAYS) * paid);
        }
        on.crew = 1 + crew.len() as u8;
        let f = self.lives.minds[who as usize].feel;
        let risk = w.risk * self.times(&w.risk_more, &on);
        let bad = d.f() < (risk * (1.8 - 1.6 * skill).max(0.12) * (1.0 + 1.5 * f[WEARY] + f[GRIEF] + 0.5 * f[ANGER])).min(0.95);
        let t = &mut self.lives.tally[all][dec];
        t.days += days * many;
        if bad { t.bad += 1 } else { t.done += 1 }
        root.crew = crew;
        self.comes_of(c, if bad { &w.bad } else { &w.done }, &on, start as i32, &mut root, dec, folk, &mut d, more);
    }
    // `homes`: one for each home
    fn reached(&self, e: &Effect, who: Who, homes: bool, root: &Root, on: &On, day: i32, folk: &[Vec<u32>], d: &mut Dice) -> Vec<u32> {
        let some = |l: &[u32], but: u32, d: &mut Dice| -> Vec<u32> {
            let from = self.from_row(l, d);
            (0..l.len().min(7)).map(|i| l[(from + i) % l.len()]).filter(|p| *p != but).take(6).collect()
        };
        let (k, share) = (d.next(), |p: u32, k: u64| crate::grid::unit(crate::grid::hash2(self.key(p) as i32, k as i32, (k >> 32) as u32)) < e.share);
        let at_home = |p: u32| self.homes[self.all[p as usize].home as usize].who.clone();
        let l = match who {
            Who::Client if on.person != NONE => vec![on.person],
            // who does it for their own family is not one more of them
            Who::Family if on.home != NONE => self.homes[on.home as usize].who.iter().copied().filter(|p| *p != on.worker || *p == on.person).collect(),
            // (NONE: who was to be born this year and now will not be, fallen.rs)
            Who::All => folk[on.place as usize].iter().copied().filter(|p| self.all[*p as usize].home != NONE && (!homes || self.homes[self.all[*p as usize].home as usize].who.first() == Some(p)) && share(*p, k)).collect(),
            Who::Street => some(&folk[on.place as usize], on.person, d).into_iter().filter(|p| *p != on.worker).collect(),
            Who::Other if on.other != NONE => vec![on.other],
            Who::Worker if on.worker != NONE => vec![on.worker],
            Who::Kin if on.worker != NONE => at_home(on.worker).into_iter().filter(|p| *p != on.worker).collect(),
            Who::Crew => root.crew.clone(),
            // all who work where the trouble is, but for whoever has it
            Who::Staff if on.firm != NONE => self.firms[on.firm as usize].staff.iter().copied().filter(|p| *p != on.person && share(*p, k)).collect(),
            Who::Relatives if on.person != NONE => self.closest(on.person),
            Who::Bereaved => { let mut l: Vec<u32> = root.lost.iter().flat_map(|p| self.closest(*p)).collect(); l.sort(); l.dedup(); l }
            Who::Mates | Who::Boss if on.team != NONE => {
                let f = &self.firms[on.team as usize];
                if who == Who::Mates { some(&f.staff, on.worker, d) } else if f.owner != NONE { vec![f.owner] } else { vec![] }
            }
            _ => vec![],
        };
        l.into_iter().filter(|p| self.all[*p as usize].died == ALIVE && self.all[*p as usize].born <= day).collect()
    }
    // the closest of somebody, wherever they live
    fn closest(&self, p: u32) -> Vec<u32> {
        let q = &self.all[p as usize];
        let mut l: Vec<u32> = [q.partner, if q.died == ALIVE { NONE } else { q.last }, q.mother, q.father].into_iter().chain(q.kids.iter().copied()).collect();
        for m in [q.mother, q.father].into_iter().filter(|m| *m != NONE) {
            l.extend(self.all[m as usize].kids.iter().filter(|k| **k != p));
        }
        l.sort();
        l.dedup();
        l.retain(|k| *k != NONE && self.all[*k as usize].died == ALIVE);
        l
    }
    // the business it is about: the one that has the problem, the one that does the work, or where they work
    fn firm_of(&self, p: u32, on: &On) -> u32 {
        if p == on.person && on.firm != NONE { on.firm } else if p == on.worker { on.team } else { self.all[p as usize].job }
    }
    fn a_firm(&self, place: u32, at: u32, d: &mut Dice) -> u32 {
        let l: Vec<u32> = self.lives.here[place as usize].iter().copied().filter(|f| { let f = &self.firms[*f as usize]; f.to == ALIVE && f.owner != NONE && (at == 0 || at & 1 << f.kind != 0) }).collect();
        let k = d.next() as i32;
        l.into_iter().min_by_key(|f| (crate::grid::hash2(self.firms[*f as usize].key as i32, k, 0xf12a), *f)).unwrap_or(NONE)
    }
    // if there is such a work, and will be by then
    fn asks(&self, c: &'static Cards, job: &str, work: &str, deep: u8, after: (f32, f32)) -> Option<(usize, usize)> {
        let k = c.all.iter().position(|c| c.job == *job).filter(|_| deep < DEEP)?;
        let n = c.all[k].works.iter().position(|w| w.id == *work)?;
        let (y, w) = (self.year as f32, &c.all[k].works[n]);
        (w.years.1 >= y + (after.0 / YEAR as f32).floor() && w.years.0 <= y + (after.1 / YEAR as f32).ceil()).then_some((k, n))
    }
    // one other grown-up of the place: every second time somebody there is something with already, good or bad
    fn somebody(&self, on: &On, day: i32, folk: &[Vec<u32>], d: &mut Dice) -> u32 {
        let me = if on.person != NONE { on.person } else { on.worker };
        let fits = |p: u32| p != me && p != on.worker && self.all[p as usize].died == ALIVE && self.age(p, day) >= 18.0 && (me == NONE || self.all[p as usize].home != self.all[me as usize].home);
        let near = |p: u32| self.homes[self.all[p as usize].home as usize].place == on.place;
        if me != NONE && d.f() < 0.5 {
            if let Some(t) = self.lives.minds[me as usize].ties.iter().filter(|t| fits(t.0) && near(t.0)).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())) {
                return t.0;
            }
        }
        let l = &folk[on.place as usize];
        (0..12).filter(|_| !l.is_empty()).map(|_| l[self.from_row(l, d)]).find(|p| fits(*p)).unwrap_or(NONE)
    }
    fn root(&mut self, r: &mut Root, on: &On, day: i32) -> u32 {
        if r.id == NONE {
            let text = self.lives.text(r.says);
            let who = if on.person != NONE { on.person } else { on.worker };
            let (by, and) = self.named(r.names, who, on);
            r.id = self.lives.write(Happening { day, who, by, and, text, place: on.place, because: r.because, card: r.card });
        }
        r.id
    }
    // whose names stand in what somebody remembers: for whoever did it the client is `{by}`, and nobody is called by name to themselves
    fn named(&self, names: &[Name], p: u32, on: &On) -> (u32, u32) {
        let of = |n: Name| {
            let k = match n {
                Name::Client => on.person,
                Name::Other if p != on.other => on.other,
                Name::By if p != on.worker && (p != on.other || names.len() > 1 || on.person == NONE) => on.worker,
                _ if on.person == NONE => on.worker,
                _ => on.person,
            };
            if k == p { NONE } else { k }
        };
        (names.first().map_or(NONE, |n| of(*n)), names.get(1).map_or(NONE, |n| of(*n)))
    }
    #[allow(clippy::too_many_arguments)]
    fn comes_of(&mut self, c: &'static Cards, l: &'static [Effect], on: &On, day: i32, root: &mut Root, dec: usize, folk: &[Vec<u32>], d: &mut Dice, more: &mut Vec<Call>) {
        let day = day.min(self.now() + YEAR - 1);
        let mut on = On { day, ..*on };
        if on.other == NONE && (root.names.contains(&Name::Other) || l.iter().any(|e| e.who == Who::Other || e.to == Some(Who::Other) || e.names.contains(&Name::Other))) {
            on.other = self.somebody(&on, day, folk, d);
        }
        // what came of those so far: first the last one that stands by itself, then those that have a name
        let mut came = vec![Came::default(); 1 + l.iter().map(|e| e.call).max().unwrap_or(0)];
        for e in l {
            let now = self.effect(c, e, &mut on, day, root, dec, folk, d, more, &came[e.from]);
            if e.call > 0 {
                came[e.call] = now.clone();
            }
            if !e.so && !e.not {
                came[0] = now;
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn effect(&mut self, c: &'static Cards, e: &'static Effect, on: &mut On, day: i32, root: &mut Root, dec: usize, folk: &[Vec<u32>], d: &mut Dice, more: &mut Vec<Call>, from: &Came) -> Came {
        let card = root.card;
        let mut now = Came::default();
        on.who = NONE;
        // one that goes on from what reached nobody in particular, like what is said about somebody
        let whom = if e.who != Who::Above || !from.nobody { e.who } else if matches!(e.act, Do::Need(..)) { Who::Place } else { Who::Client };
        if whom != Who::Above && (e.so && !from.any || e.not && from.any) {
            return now;
        }
        now.nobody = matches!(e.act, Do::Name(_) | Do::News(..)) || matches!(e.act, Do::Wear(_)) && !matches!(whom, Who::All | Who::Above) || whom == Who::Place;
        // what nobody can be asked for then has not come about
        let asks = match &e.act {
            Do::Need(job, work) => match self.asks(c, job, work, root.deep, e.after) { None => return now, some => some },
            _ => None,
        };
        let boss = if on.team == NONE { NONE } else { self.firms[on.team as usize].owner };
        let to = e.to.map(|w| match w { Who::Client => on.person, Who::Worker => on.worker, Who::Boss => boss, _ => on.other });
        let by = if e.same { on.worker } else { NONE };
        if now.nobody {
            now.any = d.f() < e.p * self.times(&e.more, on);
            if !now.any {
                return now;
            }
            match &e.act {
                Do::Wear(by) if on.home != NONE => {
                    let w = &mut self.lives.wear[on.home as usize];
                    *w = (*w + by).clamp(0.0, 1.0);
                }
                Do::Name(by) if on.worker != NONE => {
                    let m = &mut self.lives.minds[on.worker as usize];
                    m.name = (m.name + by * (1.0 - m.name.abs())).clamp(-1.0, 1.0);
                }
                Do::News(weight, t) => {
                    if self.lives.told.get(t).is_none_or(|y| self.year > y + 12) {
                        self.lives.told.insert(t.to_string(), self.year);
                        let name = |p: u32| if p == NONE { "somebody".into() } else { self.called(p) };
                        let who = if on.person != NONE { on.person } else { on.worker };
                        let t = t.replace("{who}", &name(who)).replace("{by}", &name(on.worker)).replace("{other}", &name(on.other)).replace("{client}", &name(on.person)).replace("{place}", &self.places[on.place as usize].name);
                        self.say(day, *weight, on.place, who, t);
                    }
                }
                Do::Need(..) => {
                    let (k, n) = asks.unwrap();
                    // for the place, or for one of its people or businesses, and the place pays
                    let it = match c.all[k].works[n].to {
                        To::Place => On::place(on.place),
                        To::Firm => match self.a_firm(on.place, c.all[k].works[n].at, d) { NONE => return now, f => On { firm: f, ..self.on(self.firms[f as usize].owner) } },
                        _ => match if on.other != NONE && self.all[on.other as usize].died == ALIVE { on.other } else { self.somebody(on, day, folk, d) } { NONE => return now, p => On { dues: true, ..self.on(p) } },
                    };
                    let with = if e.nobody { NONE } else { to.unwrap_or(on.other) };
                    let because = self.root(root, on, day);
                    let after = e.after.0 + (e.after.1 - e.after.0 + 1.0) * d.f();
                    more.push(Call { day: day + (after as i32).max(1), card: k as u16, nth: n as u16, danger: false, on: On { other: if it.person == with { NONE } else { with }, ..it }, because, deep: root.deep + 1, by, since: NONE as i32 });
                }
                Do::Mark { what, years, .. } => self.set_mark((3, on.place, *what), day, *years),
                _ => {}
            }
            return now;
        }
        let work = asks.map(|(k, n)| &c.all[k].works[n]);
        let homes = matches!(e.act, Do::Wear(_)) || work.is_some_and(|w| w.to == To::Home);
        let firms = matches!(e.act, Do::Till(_) | Do::Shut(_) | Do::Fewer(_)) || work.is_some_and(|w| w.to == To::Firm);
        let l = match whom { Who::Above if e.so => from.hit.clone(), Who::Above => from.missed.clone(), _ => self.reached(e, whom, homes, root, on, day, folk, d) };
        let (says, names): (&'static str, &'static [Name]) = if e.says.is_empty() { (root.says, root.names) } else { (&e.says, &e.names) };
        let mut had: Vec<u32> = vec![]; // homes and businesses it has come to already
        for p in l {
            on.who = p;
            if self.all[p as usize].died != ALIVE {
                continue;
            }
            // a memory of what somebody did, where nobody did it: there is none
            let (by_, and) = self.named(names, p, on);
            if matches!(e.act, Do::Feel { .. }) && !e.says.is_empty() && (!names.is_empty() && by_ == NONE || names.len() > 1 && and == NONE) {
                continue;
            }
            let chance = e.p * self.times(&e.more, on);
            if (homes || firms) && chance > 0.0 {
                let one = if homes { self.all[p as usize].home } else { self.firm_of(p, on) };
                if had.contains(&one) {
                    continue;
                }
                had.push(one);
            }
            if d.f() >= chance {
                now.missed.push(p);
                continue;
            }
            now.hit.push(p);
            now.any = true;
            // the other side of it
            let other = self.named(if names.contains(&Name::Other) { &[Name::Other] } else { &[Name::By] }, p, on).0;
            match &e.act {
                Do::Feel { what, by, of } => {
                    if self.age(p, day) < 4.0 {
                        continue;
                    }
                    let text = self.lives.text(says);
                    let by = by * (0.7 + 0.6 * d.f());
                    // written down only if it stays
                    let place = on.place;
                    let because = if by >= 0.03 { self.root(root, on, day) } else { NONE };
                    let whole = e.says.is_empty() && self.lives.past.get(because as usize).is_some_and(|h| h.who == p);
                    self.lives.remember(p, *what, *of, by, day, &mut |l| if whole { because } else { l.write(Happening { day, who: p, by: by_, and, text, place, because, card }) }, text);
                }
                Do::Hurt { days, lasting } => {
                    let n = days.0 + (days.1 - days.0) * d.f();
                    let m = &mut self.lives.minds[p as usize];
                    // what heals at the same time does not take longer for it: the fall, and what the doctor says about it
                    m.well = m.well.max(day as f32 + n);
                    let stays = lasting * (0.5 + d.f());
                    m.lame = (m.lame + stays).clamp(0.0, 1.0);
                    self.lives.tally[root.all][dec].hurt += 1;
                    if (n > 20.0 || *lasting > 0.1) && self.age(p, day) >= 4.0 {
                        let (text, because) = (self.lives.text(says), self.root(root, on, day));
                        let place = on.place;
                        // what does not heal is mourned
                        let feel = if stays > 0.2 { GRIEF } else { WEARY };
                        self.lives.remember(p, feel, thing("sickness"), (n / 150.0 + lasting).clamp(0.1, 0.6), day, &mut |l| l.write(Happening { day, who: p, by: by_, and, text, place, because, card }), text);
                    }
                }
                Do::Kill(how, cause) => {
                    // who is ill at the time has an end of their own, and so has who has been warned
                    if self.all[p as usize].ill >= self.now() || self.warned(p) {
                        now.hit.pop();
                        now.any = !now.hit.is_empty();
                        continue;
                    }
                    let because = self.root(root, on, day);
                    // nobody dies before what is written down about them already
                    let day = self.lives.minds[p as usize].mem.iter().map(|m| m.day).chain(self.all[p as usize].kids.iter().map(|k| self.all[*k as usize].born)).fold(day.max(self.all[p as usize].busy), i32::max);
                    let text = self.lives.text(how);
                    let id = self.lives.write(Happening { day, who: p, by: other, and: NONE, text, place: on.place, because, card });
                    let of = if *cause > 0 { CAUSES[*cause] } else {
                        match THINGS[root.of] { "sickness" | "medicine" | "doctor" | "cold" | "food" => "illness", "birth" => "childbed", "fire" => "fire", "water" | "sea" | "river" => "drowned", _ => "accident" }
                    };
                    let of = match of { "illness" => Cause::Fever, "childbed" => Cause::Childbirth, "heart" => Cause::Heart, "drowned" => Cause::Drowned, "fire" => Cause::Fire, "hunger" => Cause::Hunger, _ => Cause::Accident };
                    if self.looms(p, day, of, Some((id, root.of))) {
                        continue; // whoever is played is warned first
                    }
                    self.lives.fatal.insert(p, (id, root.of));
                    self.lives.how.insert(p, id);
                    self.lives.dead += 1;
                    on.dead += 1;
                    self.lives.tally[root.all][dec].killed += 1;
                    self.die(p, day, of);
                    root.lost.push(p);
                    if root.deep < DEEP {
                        self.death(c, p, day, id, root.deep + 1, more);
                    }
                }
                Do::Pay(days) => {
                    let by = if on.worker == NONE { NONE } else { let j = self.all[on.worker as usize].job; if j == NONE { on.worker } else { self.firms[j as usize].owner } };
                    if by != NONE && by != p {
                        let (a, b, n) = if *days > 0.0 { (by, p, *days) } else { (p, by, -days) };
                        self.gives(a, b, n);
                    }
                }
                Do::Purse(days) => {
                    let to = to.unwrap_or(NONE);
                    if to == p {
                        continue;
                    }
                    if *days > 0.0 { self.gives(to, p, *days) } else { self.gives(p, to, -days) }
                }
                Do::Tie(by) => {
                    let other = to.unwrap_or(other);
                    if other == NONE || other == p {
                        continue;
                    }
                    self.lives.tie(p, other, *by);
                }
                Do::Learn(by) => {
                    if let Some(k) = Some(self.lives.minds[p as usize].card).filter(|k| *k != NO) {
                        self.lives.minds[p as usize].learns(k, *by, 0.0);
                    }
                }
                Do::Need(..) => {
                    let (k, n) = asks.unwrap();
                    let w = &c.all[k].works[n];
                    let it = match w.to {
                        To::Place => On::place(on.place),
                        To::Firm => {
                            let mut f = self.firm_of(p, on);
                            if f == NONE || self.firms[f as usize].to != ALIVE || self.firms[f as usize].owner == NONE || !self.fits(w.at, w.around, w.to, &On { firm: f, ..*on }) {
                                f = self.a_firm(on.place, w.at, d);
                            }
                            if f == NONE { continue }
                            On { firm: f, ..self.on(self.firms[f as usize].owner) }
                        }
                        _ => self.on(p),
                    };
                    let because = self.root(root, on, day);
                    // whoever else it is about goes along
                    let with = if e.nobody || to.is_none() && on.other == NONE { NONE } else if let Some(to) = to { to } else if p == on.other { if on.person != NONE { on.person } else { on.worker } } else { on.other };
                    let after = e.after.0 + (e.after.1 - e.after.0 + 1.0) * d.f();
                    more.push(Call { day: day + (after as i32).max(1), card: k as u16, nth: n as u16, danger: false, on: On { other: if with == it.person { NONE } else { with }, ..it }, because, deep: root.deep + 1, by, since: NONE as i32 });
                }
                Do::Till(days) => {
                    let f = self.firm_of(p, on);
                    if f != NONE {
                        self.puts(Where::Till(f), days / WORKDAYS);
                        self.puts(Where::Shops, -days / WORKDAYS);
                    }
                }
                Do::Shut(days) => {
                    let f = self.firm_of(p, on);
                    if f != NONE {
                        let staff = self.firms[f as usize].staff.clone();
                        self.puts(Where::Till(f), -days / WORKDAYS * staff.len() as f32 * 0.7);
                        self.puts(Where::Shops, days / WORKDAYS * staff.len() as f32 * 0.7);
                        for q in staff {
                            let m = &mut self.lives.minds[q as usize];
                            m.till = m.till.max(day as f32 + days);
                            self.pays(Where::Purse(q), Where::Till(f), days / WORKDAYS * 0.4);
                        }
                    }
                }
                Do::Fewer(share) => {
                    let f = self.firm_of(p, on);
                    if f != NONE && self.firms[f as usize].to == ALIVE {
                        let g = &self.firms[f as usize];
                        // the last who came go first
                        let off: Vec<u32> = g.staff.iter().rev().copied().filter(|q| *q != g.owner).take((g.staff.len() as f32 * share).round() as usize).collect();
                        self.firms[f as usize].size = (self.firms[f as usize].size - off.len() as f32).max(1.0);
                        off.into_iter().for_each(|q| self.stop(q, day, Why::LetGo));
                    }
                }
                Do::Leave(sacked) => {
                    let f = if !*sacked && self.holds(p) { NONE } else { self.all[p as usize].job };
                    // nobody can send away whoever it belongs to
                    if f == NONE || *sacked && self.firms[f as usize].owner == p && !TRADES[self.firms[f as usize].kind as usize].public {
                        now.hit.pop();
                        now.any = !now.hit.is_empty();
                        continue;
                    }
                    self.stop(p, day, if *sacked { Why::Sacked } else { Why::Quit });
                    if *sacked {
                        self.lives.barred.insert((p, f), day + 6 * YEAR);
                    }
                    if *sacked || !e.says.is_empty() {
                        let (says, by, and) = if e.says.is_empty() { ("was sent away from the work", NONE, NONE) } else { (says, by_, and) };
                        let (text, because, place) = (self.lives.text(says), self.root(root, on, day), on.place);
                        let feel = if !*sacked { WEARY } else if self.all[p as usize].traits[4] > 15 { ANGER } else { SHAME };
                        self.lives.remember(p, feel, thing("work"), 0.3, day, &mut |l| l.write(Happening { day, who: p, by, and, text, place, because, card }), text);
                    }
                }
                Do::Ease { what, by } => {
                    let m = &mut self.lives.minds[p as usize];
                    m.mem.iter_mut().filter(|m| m.feel as usize == *what).for_each(|m| m.by *= 1.0 - by);
                    m.feel[*what] *= 1.0 - by;
                }
                Do::Mark { what, on: k, years } => {
                    let id = match k { 0 | 1 => p, 2 => self.all[p as usize].home, 3 => on.place, _ => self.firm_of(p, on) };
                    if id != NONE {
                        self.set_mark(((*k).max(1) as u8, id, *what), day, *years);
                    }
                }
                Do::Wear(by) => {
                    let w = &mut self.lives.wear[self.all[p as usize].home as usize];
                    *w = (*w + by).clamp(0.0, 1.0);
                }
                Do::Name(_) | Do::News(..) => unreachable!(),
            }
        }
        now
    }
    pub(super) fn set_mark(&mut self, k: (u8, u32, usize), day: i32, years: f32) {
        if years <= 0.0 {
            self.lives.marks.remove(&k);
        } else {
            self.lives.marks.insert(k, day + ((years * YEAR as f32) as i32).max(1));
        }
    }
    // days' pay out of one purse into another, as far as it goes; NONE: found or lost. For a child the grown-ups pay
    fn gives(&mut self, from: u32, to: u32, days: f32) {
        let there = |p: u32| if p != NONE && self.all[p as usize].died == ALIVE { Where::Purse(p) } else { Where::Outside };
        let from = if from != NONE && self.age(from, self.now()) < 18.0 { self.speaks(self.all[from as usize].home) } else { from };
        self.pays(there(from), there(to), days / WORKDAYS);
    }
    // by doing it, and faster beside somebody who is better
    fn learn(&mut self, c: &'static Cards) {
        for f in self.firms.iter().filter(|f| f.to == ALIVE) {
            let mut best: Vec<(u16, f32)> = vec![];
            for p in &f.staff {
                let m = &self.lives.minds[*p as usize];
                for k in [m.card, m.also] {
                    match best.iter_mut().find(|b| b.0 == k) {
                        Some(b) => b.1 = b.1.max(m.knows(k)),
                        None => best.push((k, m.knows(k))),
                    }
                }
            }
            for p in &f.staff {
                let curious = self.all[*p as usize].traits[3] as f32 / 31.0;
                let m = &mut self.lives.minds[*p as usize];
                m.skill.iter_mut().filter(|s| s.card != m.card && s.card != m.also).for_each(|s| s.much *= 0.98);
                for card in [m.card, m.also].into_iter().filter(|k| *k != NO) {
                    let (k, own) = (&c.all[card as usize], m.knows(card));
                    let shown = best.iter().any(|b| (b.0 == card || self.lives.beside[card as usize].contains(&b.0)) && b.1 > own + 0.1);
                    let rate = (1.0 - (-1.0 / k.years).exp()) * (0.35 + 0.65 * (m.load / 120.0).min(1.0)) * (0.8 + 0.4 * curious) * if shown { 1.3 } else if k.taught && own < 0.4 { 0.2 } else { 0.8 };
                    m.learns(card, rate.min(0.9), 1.0);
                }
            }
        }
    }
    // how each job fared, for `report`: the last fifty years
    pub fn jobs_report(&self) -> String {
        let c = cards();
        let mut o = format!("{} jobs have a card, {} titles have none\n", c.all.len(), c.bare().len());
        for (i, k) in c.all.iter().enumerate() {
            // the last fifty years; for a job of the old days those in which most did it
            let of = |h: usize| self.lives.hands[i][h * 5..h * 5 + 5].iter().sum::<f32>() / 5.0;
            let h = if of(DECADES / 5 - 1) >= 1.0 { DECADES / 5 - 1 } else { (0..DECADES / 5).max_by(|a, b| of(*a).total_cmp(&of(*b))).unwrap() };
            let (n, last) = (of(h), h * 5..h * 5 + 5);
            let sum = |j: usize| self.lives.tally[self.lives.first[i] + j][last.clone()].iter().fold(Tally::default(), |a, t| Tally { calls: a.calls + t.calls, done: a.done + t.done, bad: a.bad + t.bad, undone: a.undone + t.undone, alone: a.alone + t.alone, near: a.near + t.near, poor: a.poor + t.poor, afraid: a.afraid + t.afraid, hurt: a.hurt + t.hurt, killed: a.killed + t.killed, days: a.days + t.days });
            let days: f32 = (0..k.works.len()).map(|j| sum(j).days).sum::<f32>() / 50.0;
            o += &format!("{}: {n:.0} people, busy {:.0} % of their days (year {} to {})\n", k.job, if n < 0.5 { 0.0 } else { days / (n * WORKDAYS) * 100.0 }, h * 50 + 1, h * 50 + 50);
            let fifty = |f: &dyn Fn(usize) -> f32| (0..DECADES / 5).map(|h| (h * 5..h * 5 + 5).map(f).sum::<f32>()).collect::<Vec<_>>();
            let row = |l: Vec<f32>, n: usize| l.iter().map(|x| format!(" {x:.n$}")).collect::<String>();
            o += &format!("  = from year 1, 51, 101 ... on: people{}\n", row(fifty(&|d| self.lives.hands[i][d] / 5.0), 0));
            for j in 0..k.works.len() + k.dangers.len() {
                let t = &self.lives.tally[self.lives.first[i] + j];
                let id = if j < k.works.len() { &k.works[j].id } else { &k.dangers[j - k.works.len()].id };
                o += &format!("  = {id}:{} a year; dead{}\n", row(fifty(&|d| t[d].calls as f32 / 50.0), 1), row(fifty(&|d| t[d].killed as f32 / 50.0), 2));
            }
            for (j, w) in k.works.iter().enumerate() {
                let t = sum(j);
                let of = |x: u32| x as f32 / t.calls.max(1) as f32 * 100.0;
                o += &format!("  {:24} {:8.1} a year: {:3.0} % done well, {:2.0} % badly, {:2.0} % by themselves, {:2.0} % not ({:.0} % cannot pay, {:.0} % afraid); {:.0} % by another job; {:.1} hurt, {:.2} dead a year\n", w.id, t.calls as f32 / 50.0, of(t.done), of(t.bad), of(t.alone), of(t.undone), of(t.poor), of(t.afraid), of(t.near), t.hurt as f32 / 50.0, t.killed as f32 / 50.0);
            }
            for (j, g) in k.dangers.iter().enumerate() {
                let t = sum(k.works.len() + j);
                o += &format!("  ! {:22} {:8.1} a year, {:.1} of 100 who do it; {:.1} hurt, {:.2} dead a year\n", g.id, t.calls as f32 / 50.0, t.calls as f32 / 50.0 / n.max(1.0) * 100.0, t.hurt as f32 / 50.0, t.killed as f32 / 50.0);
            }
        }
        o += "facts: 1, 10, 50, 90 and 99 of 100 are at or below\n";
        for (k, l) in self.lives.values.iter().enumerate().filter(|s| !s.1.is_empty()) {
            let mut l = l.clone();
            l.sort_by(f32::total_cmp);
            o += &format!("  # {:16}{}\n", FACTS[k], [0.01, 0.1, 0.5, 0.9, 0.99].map(|q| format!(" {:9.3}", l[((l.len() - 1) as f32 * q) as usize])).concat());
        }
        let grown: Vec<&Mind> = self.living.iter().filter(|p| self.age(**p, self.now() + YEAR) >= 18.0).map(|p| &self.lives.minds[*p as usize]).collect();
        let share = |f: &dyn Fn(&&&Mind) -> bool| grown.iter().filter(f).count() as f32 / grown.len().max(1) as f32 * 100.0;
        o += &format!("of all grown-ups: {}; {:.1} % lame, {:.1} memories each; {} things written down\n", super::jobs::FEELINGS.iter().enumerate().map(|(i, f)| format!("{:.1} % deep in {f}", share(&|m| m.feel[i] > 0.4))).collect::<Vec<_>>().join(", "), share(&|m| m.lame > 0.4), grown.iter().map(|m| m.mem.len()).sum::<usize>() as f32 / grown.len().max(1) as f32, self.lives.past.len());
        o
    }
    pub fn lives_wrong(&self) -> Vec<(&'static str, usize)> {
        let l = &self.lives;
        vec![
            ("things remembered by the dead or the unborn", l.minds.iter().enumerate().map(|(p, m)| m.mem.iter().filter(|m| m.day > self.all[p].died || m.day < self.all[p].born).count()).sum()),
            ("what happened because of something later", l.past.iter().filter(|h| h.because != NONE && l.past[h.because as usize].day > h.day).count()),
            ("the same work twice", l.minds.iter().filter(|m| m.card != NO && m.card == m.also).count()),
            ("less than nothing in a purse", self.all.iter().filter(|p| p.purse < 0.0 || !p.purse.is_finite()).count()),
            ("work of those who have a card and no role", self.living.iter().filter(|p| { let q = &self.all[**p as usize]; q.job != NONE && l.minds[**p as usize].spell != q.spell }).count()),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::people::jobs::{FEELINGS, TRAITS};
    // `fact` goes by numbers: whoever adds a word in jobs.rs has to put it where it is counted
    #[test]
    fn facts_are_where_they_are_looked_for() {
        let is = |k: usize, w: &str| assert_eq!(FACTS[k], w);
        [(0, "year"), (1, "person.age"), (3, "person.purse"), (6, "person.lame"), (19, "person.works"), (20, "home.age"), (21, "home.wear"), (23, "home.children"), (24, "place.people"), (27, "place.warm"), (32, "place.woods"), (33, "firm.people"), (35, "firm.age"), (36, "worker.skill"), (37, "worker.years")]
            .into_iter()
            .for_each(|(k, w)| is(k, w));
        [(64, "case.came"), (65, "case.hands"), (66, "other.dead"), (67, "other.violent"), (68, "other.tie"), (69, "worker.tie"), (70, "who.worker")].into_iter().for_each(|(k, w)| is(k, w));
        (0..5).for_each(|i| is(7 + i, &format!("person.{}", TRAITS[i])));
        (0..7).for_each(|i| is(12 + i, &format!("person.{}", FEELINGS[i])));
        assert_eq!([FEELINGS[GRIEF], FEELINGS[JOY], FEELINGS[FEAR], FEELINGS[ANGER], FEELINGS[PRIDE], FEELINGS[SHAME], FEELINGS[WEARY]], FEELINGS);
    }
    fn lives() -> Lives {
        let mut l = Lives::new();
        l.minds.push(Mind::new());
        l
    }
    fn feel(l: &mut Lives, feel: usize, of: &str, by: f32, day: i32, text: &str) {
        let t = l.text(text);
        l.remember(0, feel, thing(of), by, day, &mut |l| l.write(Happening { day, who: 0, by: NONE, and: NONE, text: t, place: 0, because: NONE, card: NONE }), t);
    }
    // A family goes on although the cards have changed: here all stood the other way round when it was written, and one has gone since
    #[test]
    fn what_hangs_on_a_card_is_found_by_its_name() {
        let (mut l, c) = (Lives::new(), cards());
        let (n, now) = (c.all.len(), l.named());
        let old = |k: usize| (n - k) as u16;
        let mut was = Named { cards: vec![("gone".into(), 2, 3)], works: vec![1, 2, 3], things: now.things.iter().rev().cloned().collect(), marks: ["gone".to_string()].into_iter().chain(now.marks.iter().rev().cloned()).collect() };
        for k in (0..n).rev() {
            was.cards.push(now.cards[k].clone());
            was.works.extend(&now.works[l.first[k]..l.first[k] + now.cards[k].2]);
        }
        let a = (0..n).find(|k| !c.all[*k].dangers.is_empty()).unwrap();
        let b = (0..n).rev().find(|k| c.all[*k].works.len() > 1).unwrap();
        let fire = THINGS.len() - 1 - thing("fire");
        let mem = Memory { feel: FEAR as u8, of: fire as u8, by: 1.0, day: 5, what: 0 };
        l.minds.push(Mind { card: old(a), also: 0, skill: vec![Skill { card: old(b), much: 0.5, years: 2.0 }, Skill { card: 0, much: 0.9, years: 9.0 }], mem: vec![mem], ..Mind::new() });
        let past = |card: u32| Happening { day: 1, who: 0, by: NONE, and: NONE, text: 0, place: 0, because: NONE, card };
        l.past.extend([past(old(a) as u32), past(0), past(NONE)]);
        l.fatal.insert(0, (0, fire));
        l.want = (0..2 * (n + 1)).map(|i| i as f32).collect();
        let call = |card: u16, nth: u16, danger: bool| Call { day: 9, card, nth, danger, on: On { card, ..On::place(0) }, because: NONE, deep: 0, by: NONE, since: NONE as i32 };
        l.later.extend([call(old(a), 0, true), call(0, 1, false), call(old(b), 1, false)]);
        let open = |card: u32, what: u64| Open { who: 0, since: 1, till: 90, what, card, text: 0, by: NONE, and: NONE, why: 0, taught: false, days: 1.0 };
        l.open.extend([open(old(b) as u32, now.works[l.first[b]]), open(0, 1), open(NONE, 77)]);
        l.marks.extend([((0, 7, now.marks.len()), 50), ((0, 7, 0), 60)]);
        l.renamed(&was);
        let m = &l.minds[0];
        assert!(m.card == a as u16 && m.also == NO && m.skill.len() == 1 && m.skill[0].card == b as u16 && m.mem[0].of as usize == thing("fire"));
        assert_eq!(l.past.iter().map(|h| h.card).collect::<Vec<_>>(), [a as u32, NONE, NONE]);
        assert!(l.fatal[&0].1 == thing("fire") && l.want.len() == 2 * n && (0..2 * n).all(|i| l.want[i] == (i / n * (n + 1) + old(i % n) as usize) as f32));
        assert_eq!(l.later.iter().map(|x| (x.card, x.nth, x.danger, x.on.card)).collect::<Vec<_>>(), [(a as u16, 0, true, a as u16), (b as u16, 1, false, b as u16)]);
        assert_eq!(l.open.iter().map(|o| (o.card, o.what)).collect::<Vec<_>>(), [(b as u32, now.works[l.first[b]]), (NONE, 77)]);
        assert_eq!(l.marks, HashMap::from([((0, 7, 0), 50)]));
    }
    #[test]
    fn who_did_it_comes_after_who_had_it() {
        // `who.` stands where `person.` stands, 37 further on
        (1..=19).for_each(|k| assert_eq!(FACTS[k].strip_prefix("person.").unwrap(), FACTS[k + 37].strip_prefix("who.").unwrap()));
        assert_eq!((FACTS[57], FACTS[58], FACTS[59], FACTS[61]), ("case.dead", "who.client", "worker.boss", "place.harvest"));
    }
    #[test]
    fn grief_fades_and_steers_until_then() {
        let mut l = lives();
        assert_eq!(l.steers(0), 0.0);
        feel(&mut l, GRIEF, "family", 0.85, 1000, "lost somebody");
        let now = l.steers(0);
        assert!(now < -0.25 && l.courts(0) < 0.4);
        l.minds[0].feels(1000 + 6 * YEAR);
        assert!(l.steers(0) > now * 0.2 && l.steers(0) < 0.0, "after six years most of it is over, but not all");
    }
    #[test]
    fn fear_goes_to_what_is_like_it_and_nothing_else() {
        let mut l = lives();
        feel(&mut l, FEAR, "height", 0.6, 1000, "fell from a roof");
        assert!(l.minds[0].fears(&[thing("tools"), thing("height")], 1000) > 0.55);
        assert_eq!(l.minds[0].fears(&[thing("water")], 1000), 0.0);
    }
    #[test]
    fn what_happens_again_is_one_memory_and_what_is_small_goes_first() {
        let mut l = lives();
        (0..5).for_each(|i| feel(&mut l, WEARY, "house", 0.1, 1000 + i * 30, "carrying water in from the yard"));
        assert_eq!(l.minds[0].mem.len(), 1);
        assert!(l.minds[0].feel[WEARY] > 0.3);
        (0..KEPT + 4).for_each(|i| feel(&mut l, PRIDE, "work", 0.2 + i as f32 * 0.05, 1200, &format!("piece {i}")));
        let m = &l.minds[0].mem;
        assert_eq!(m.len(), KEPT);
        assert!(m.iter().all(|m| m.by > 0.35), "the weak ones made room");
    }
    #[test]
    fn sweeping_keeps_what_somebody_remembers_and_what_was_behind_it() {
        let mut l = lives();
        let t = l.text("x");
        let h = |because| Happening { day: 1, who: 0, by: NONE, and: NONE, text: t, place: 0, because, card: NONE };
        l.write(h(NONE)); // nobody remembers this one
        let first = l.write(h(NONE));
        let second = l.write(h(first));
        l.minds[0].mem.push(Memory { feel: 0, of: 0, by: 0.5, day: 1, what: second });
        l.sweep();
        assert_eq!(l.past.len(), 2);
        assert_eq!((l.minds[0].mem[0].what, l.past[1].because), (1, 0));
    }
}
