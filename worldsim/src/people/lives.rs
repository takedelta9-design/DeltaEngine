// What people go through and what it leaves in them. Every year, after births, deaths and work: things turn up that somebody has to see to (jobs.rs), a
// real person who knows how, has the time and is near enough comes for it, or nobody does; something comes of it for both of them. What was strong
// enough stays as a memory, with what it came from. Memories fade, and until then they make somebody lead, work, marry and choose otherwise.
// Nothing here knows of any story. Chance comes from what it is about and when (`Dice`), not from the one row of numbers everybody shares: a card
// more or less moves nobody else's luck.
use super::jobs::{cards, Cards, Do, Effect, Times, To, Who, EVENTS, FACTS, MANY, MARK, THINGS};
use super::trades::{K, TRADES};
use super::work::{End as Ended, Why};
use super::*;
use crate::beasts::Dice;

pub const GRIEF: usize = 0;
pub const JOY: usize = 1;
pub const FEAR: usize = 2;
pub const ANGER: usize = 3;
pub const PRIDE: usize = 4;
pub const SHAME: usize = 5;
pub const WEARY: usize = 6;
const FADES: [f32; 7] = [2.6, 1.4, 9.0, 2.2, 3.0, 4.0, 0.6]; // years until a third is left
const NO: u16 = u16::MAX;
const WORKDAYS: f32 = 250.0; // a year's earnings are so many days' pay
const KEPT: usize = 8; // memories of one person
const DEEP: u8 = 5; // so many things may follow from each other within one year
const DECADES: usize = YEARS as usize / 10;

#[derive(Clone, Copy)]
pub struct Memory { pub feel: u8, pub of: u8, pub by: f32, pub day: i32, pub what: u32 }
pub struct Happening { pub day: i32, pub who: u32, pub by: u32, pub text: u32, pub place: u32, pub because: u32, pub card: u32 }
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
struct On { person: u32, home: u32, firm: u32, place: u32, worker: u32, card: u16, who: u32, other: u32, dead: u32, dues: bool, team: u32 }
impl On {
    fn place(place: u32) -> On {
        On { person: NONE, home: NONE, firm: NONE, place, worker: NONE, card: NO, who: NONE, other: NONE, dead: 0, dues: false, team: NONE }
    }
}
struct Call { day: i32, card: u16, nth: u16, danger: bool, on: On, because: u32, deep: u8 }
// what a thing that turned up is called in everybody's memory; written down once somebody has a reason to remember it
struct Root { card: u32, says: &'static str, with: bool, crew: Vec<u32>, because: u32, id: u32, deep: u8, all: usize, of: usize }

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
    want: Vec<f32>, // place by card: days asked for against days there were
    gone: Vec<(u32, i32)>,
    quit: Vec<(u32, u32, i32, Why)>,
    fatal: HashMap<u32, (u32, usize)>, // what somebody died of: what happened, and what it had to do with
    pub how: HashMap<u32, u32>,
    later: Vec<Call>,
    starts: Vec<Vec<(u16, u16)>>, // by what happens: the works it starts
    asked: Vec<u16>,              // the card behind every job whose number is asked for
    many: Vec<u16>,               // place by card: how many there are
    kinds: Vec<u32>,              // of every place: which kinds of business, a bit each
    here: Vec<Vec<u32>>,          // and which businesses
    marks: HashMap<(u8, u32, usize), i32>, // what is marked, who or which one, with what: until when
    broke: Vec<(u32, u32, i32)>,
    seen: usize, // events that were looked at
    born: usize,
    told: HashMap<usize, i32>,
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
    fn new() -> Mind {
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
    fn tie(&self, p: u32) -> f32 {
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
        let asked = super::jobs::asked_jobs().iter().map(|j| c.all.iter().position(|c| c.job == *j).map_or(NO, |i| i as u16)).collect();
        Lives {
            values: vec![vec![]; FACTS.len()], minds: vec![], wear: vec![], past: vec![], texts: vec![], known: HashMap::new(), role: vec![], does, first, tally: vec![[Tally::default(); DECADES]; keys.len()], keys, hands: vec![[0.0; DECADES]; c.all.len()],
            want: vec![], gone: vec![], quit: vec![], fatal: HashMap::new(), how: HashMap::new(), later: vec![], starts, asked, many: vec![], kinds: vec![], here: vec![], marks: HashMap::new(), broke: vec![], seen: 0, born: 0, told: HashMap::new(), dead: 0, toll: 0.0,
        }
    }
    pub fn dies(&mut self, p: u32, day: i32) {
        self.gone.push((p, day));
    }
    pub fn quits(&mut self, p: u32, firm: u32, day: i32, why: Why) {
        if matches!(why, Why::LetGo | Why::Closed) {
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
    fn text(&mut self, t: &str) -> u32 {
        if let Some(i) = self.known.get(t) {
            return *i;
        }
        self.texts.push(t.into());
        self.known.insert(t.into(), self.texts.len() as u32 - 1);
        self.texts.len() as u32 - 1
    }
    fn write(&mut self, h: Happening) -> u32 {
        self.past.push(h);
        self.past.len() as u32 - 1
    }
    // what happens again and again is one memory that stays fresh
    fn remember(&mut self, p: u32, feel: usize, of: usize, by: f32, day: i32, what: &mut dyn FnMut(&mut Lives) -> u32, text: u32) {
        let by = by.clamp(0.0, 0.97);
        let m = &self.minds[p as usize];
        if let Some(i) = m.mem.iter().position(|m| m.feel as usize == feel && self.past[m.what as usize].text == text && m.day > day - 3 * YEAR && feel != GRIEF) {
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
    fn sweep(&mut self) {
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
impl Sim<'_> {
    fn on(&self, p: u32) -> On {
        let q = &self.all[p as usize];
        On { person: p, home: q.home, firm: q.job, ..On::place(self.homes[q.home as usize].place) }
    }
    fn fact(&self, k: usize, on: &On) -> f32 {
        let y = self.now() + YEAR - 1;
        let yes = |b: bool| b as u32 as f32;
        if k >= MANY {
            let card = self.lives.asked[k - MANY];
            return if card == NO { 0.0 } else { self.lives.many.get(on.place as usize * cards().all.len() + card as usize).map_or(0.0, |n| *n as f32) };
        }
        if k >= MARK {
            let (what, on_) = ((k - MARK) / 8, (k - MARK) % 8);
            let id = [on.person, on.who, on.home, on.place, on.firm][on_];
            return yes(id != NONE && self.marked(on_, id, what));
        }
        match k {
            0 => return self.year as f32,
            1..=19 => {
                if on.person == NONE { return 0.0 }
                let (p, m) = (&self.all[on.person as usize], &self.lives.minds[on.person as usize]);
                match k {
                    1 => self.age(on.person, y),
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
            62 | 63 => crate::grid::unit(crate::grid::hash2(self.year, self.places[on.place as usize].region as i32, self.land.seed as u32 ^ k as u32 * 7919)),
            _ => {
                if on.worker == NONE || on.card == NO { return 0.0 }
                self.lives.minds[on.worker as usize].skill.iter().find(|s| s.card == on.card).map_or(0.0, |s| if k == 36 { s.much } else { s.years })
            }
        }
    }
    // a person is the same one, whether asked for as `person` or as `who`
    fn marked(&self, on: usize, id: u32, what: usize) -> bool {
        self.lives.marks.get(&(on.max(1) as u8, id, what)).is_some_and(|until| *until > self.now())
    }
    fn times(&self, l: &[Times], on: &On) -> f32 {
        l.iter().map(|t| lerp(1.0, t.times, step(t.from, t.to, self.fact(t.fact, on)))).product()
    }

    pub fn lives(&mut self) {
        debug_assert_eq!(FACTS.len(), 64);
        let c = cards();
        let end = self.now() + YEAR - 1;
        self.lives.minds.resize(self.all.len(), Mind::new());
        self.lives.wear.resize(self.homes.len(), 0.0);
        self.lives.role.resize(self.spells.len(), 255);
        self.lives.wear.iter_mut().for_each(|w| *w = (*w + 0.009).min(1.0));
        self.lives.dead = 0;
        let (new, dead) = (self.lives.seen, self.lives.gone.clone());
        self.hearts();
        self.mourn();
        self.roles(c);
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
        self.lives.kinds = vec![0; np];
        self.lives.here = vec![vec![]; np];
        for (i, f) in self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE) {
            self.lives.kinds[f.place as usize] |= 1 << f.kind;
            self.lives.here[f.place as usize].push(i as u32);
        }
        let mut folk: Vec<Vec<u32>> = vec![vec![]; np];
        self.living.iter().filter(|p| self.all[**p as usize].died == ALIVE).for_each(|p| folk[self.place(*p) as usize].push(*p));
        let dec = (self.year - 1) as usize / 10;
        for (i, l) in hands.iter().enumerate() {
            self.lives.hands[i % nc.max(1)][dec] += l.len() as f32 / 10.0;
        }
        let mut asked = vec![0.0f32; np * nc];
        // all that turns up this year, day by day; what comes of it can be the next thing
        let (mut calls, later): (Vec<Call>, Vec<Call>) = std::mem::take(&mut self.lives.later).into_iter().partition(|c| c.day <= end);
        self.lives.later = later;
        calls.iter_mut().for_each(|k| self.now_there(c, k));
        self.happened(c, new, &dead, &mut calls);
        self.lives.broke.clear();
        if self.year >= 100 && self.year % 20 == 0 {
            self.values().into_iter().for_each(|(k, x)| self.lives.values[k].push(x));
        }
        self.turns_up(c, &hands, &mut calls);
        let mut row: BinaryHeap<std::cmp::Reverse<(i32, u32)>> = calls.iter().enumerate().map(|(i, c)| std::cmp::Reverse((c.day, i as u32))).collect();
        while let Some(std::cmp::Reverse((_, i))) = row.pop() {
            let mut more = vec![];
            self.see_to(c, &calls[i as usize], dec, &near, &hands, &folk, &mut asked, &mut more);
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
        self.heirs();
        self.mourn();
        self.roles(c);
        self.living.retain(|p| self.all[*p as usize].died == ALIVE);
        self.count();
        self.lives.toll = self.lives.dead as f32 / self.living.len().max(1) as f32;
        for p in &self.living {
            let m = &mut self.lives.minds[*p as usize];
            m.mem.retain(|m| m.now(end) > 0.03);
            m.feels(end);
            m.name *= 0.97;
        }
        if self.year % 10 == 0 {
            self.lives.sweep();
        }
    }
    // a memory of something everybody can go through, card or none
    fn mark(&mut self, p: u32, feel: usize, of: usize, by: f32, day: i32, other: u32, text: &str, because: u32) -> u32 {
        if self.all[p as usize].died != ALIVE || self.age(p, day) < 4.0 {
            return NONE;
        }
        let place = self.place(p);
        let text = self.lives.text(text);
        let mut id = NONE;
        self.lives.remember(p, feel, of, by, day, &mut |l| { id = l.write(Happening { day, who: p, by: other, text, place, because, card: NONE }); id }, text);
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
            if self.all[p as usize].died != ALIVE || self.all[p as usize].job == NONE || m.card == NO || m.feel[FEAR] < 0.4 && m.lame < 0.5 {
                continue;
            }
            let mut d = Dice::new(self.land.seed as u64 ^ 0xafa1d, (p as u64) << 32 | self.year as u64);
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
    fn mourn(&mut self) {
        let family = thing("family");
        for (p, day) in std::mem::take(&mut self.lives.gone) {
            let q = &self.all[p as usize];
            let (age, last, cause) = (self.age(p, day), q.last, q.cause);
            let mut near: Vec<(u32, f32)> = vec![];
            if last != NONE && self.all[last as usize].last == p {
                near.push((last, 0.85));
            }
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
                }
            }
        }
    }
    // Which of the jobs of a business somebody does there: what they can, what they like, and what is asked for
    fn roles(&mut self, c: &'static Cards) {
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
            for i in 0..self.firms[f].staff.len() {
                let p = self.firms[f].staff[i];
                let (spell, boss) = (self.all[p as usize].spell, p == owner);
                let mut d = Dice::new(self.land.seed as u64 ^ 0x701e5, (p as u64) << 32 | self.year as u64);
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
                if same && !idle {
                    continue;
                }
                let nth = self.takes_up(c, p, place, l, &mut d);
                let card = l[nth];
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
            self.lives.want[place * c.all.len() + k].clamp(0.05, 5.0) * (1.0 + 5.0 * m.knows(k as u16)) * (like * 0.8).exp() * (1.0 - 0.9 * m.fears(&c.all[k].of, self.now())) * if self.age(p, self.now()) < c.all[k].age { 0.001 } else { 1.0 }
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
    fn fits(&self, at: u32, to: To, on: &On) -> bool {
        at == 0 || at & if to == To::Firm { if on.firm == NONE { 0 } else { 1 << self.firms[on.firm as usize].kind } } else { self.lives.kinds[on.place as usize] } != 0
    }
    // who speaks for a home
    fn speaks(&self, h: u32) -> u32 {
        let w = &self.homes[h as usize].who;
        w.iter().copied().find(|p| self.age(*p, self.now()) >= 18.0).unwrap_or(w[0])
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
        (k.on.other, k.on.dues) = (if o.other != NONE && self.all[o.other as usize].died == ALIVE { o.other } else { NONE }, o.dues);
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
            self.starts(c, what, self.on(self.speaks(h as u32)), self.homes[h].from, NONE, 0, out);
        }
        let what = is("new business");
        for (i, f) in self.firms.iter().enumerate().filter(|f| f.1.from >= start && f.1.to == ALIVE && alive(f.1.owner)) {
            self.starts(c, what, On { firm: i as u32, place: f.place, ..self.on(f.owner) }, f.from, NONE, 0, out);
        }
        let what = is("broke");
        for (p, f, day) in self.lives.broke.iter().filter(|b| b.2 >= start && alive(b.0)) {
            self.starts(c, what, On { place: self.firms[*f as usize].place, ..self.on(*p) }, *day, self.lives.minds[*p as usize].most(SHAME, *day).map_or(NONE, |m| m.1), 0, out);
        }
        let what = is("illness");
        for k in self.cases.iter().rev().take_while(|k| k.day >= start - YEAR).filter(|k| k.day >= start && alive(k.who)) {
            self.starts(c, what, self.on(k.who), k.shows, NONE, 0, out);
        }
    }
    // somebody has died: it is their closest one who has to see to things
    fn death(&self, c: &'static Cards, p: u32, day: i32, because: u32, deep: u8, out: &mut Vec<Call>) {
        let q = &self.all[p as usize];
        let there = |k: &u32| *k != NONE && *k != p && self.all[*k as usize].died == ALIVE && self.age(*k, day) >= 16.0;
        let Some(by) = [q.last, q.partner].into_iter().chain(q.kids.iter().copied()).chain([q.mother, q.father]).chain(self.homes[q.home as usize].who.iter().copied()).find(there) else { return };
        let on = On { other: p, ..self.on(by) };
        let what = |w: &str| EVENTS.iter().position(|e| *e == w).unwrap();
        self.starts(c, what("death"), on, day, because, deep, out);
        if matches!(q.cause, Cause::Accident | Cause::Drowned | Cause::Fire) {
            self.starts(c, what("violent death"), on, day, because, deep, out);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn starts(&self, c: &'static Cards, what: usize, on: On, day: i32, because: u32, deep: u8, out: &mut Vec<Call>) {
        for (card, nth) in &self.lives.starts[what] {
            let w = &c.all[*card as usize].works[*nth as usize];
            let on = match w.to { To::Place => On { other: on.other, ..On::place(on.place) }, To::Firm if on.firm == NONE => continue, _ => on };
            let mut d = Dice::new(self.land.seed as u64 ^ self.lives.keys[self.lives.first[*card as usize] + *nth as usize] ^ 0xe7e, (day as u64) << 32 | if on.other != NONE { on.other } else { on.person } as u64);
            if (w.years.0..=w.years.1).contains(&(self.year as f32)) && self.fits(w.at, w.to, &on) && d.f() < w.rate * self.times(&w.more, &on) {
                out.push(Call { day: day.max(self.now()), card: *card, nth: *nth, danger: false, on, because, deep });
            }
        }
    }
    // Things that turn up by themselves. The gaps between them are thrown, not each home and each day: the more seldom, the cheaper
    fn turns_up(&self, c: &'static Cards, hands: &[Vec<u32>], out: &mut Vec<Call>) {
        let alive: Vec<u32> = self.living.iter().copied().filter(|p| self.all[*p as usize].died == ALIVE).collect();
        let homes: Vec<u32> = (0..self.homes.len() as u32).filter(|h| { let h = &self.homes[*h as usize]; h.to == ALIVE && !h.who.is_empty() }).collect();
        let firms: Vec<u32> = (0..self.firms.len() as u32).filter(|f| self.firms[*f as usize].to == ALIVE && self.firms[*f as usize].owner != NONE).collect();
        let places: Vec<u32> = (0..self.places.len() as u32).filter(|p| self.places[*p as usize].to == ALIVE && self.places[*p as usize].pop > 0).collect();
        let nc = c.all.len();
        let start = self.now();
        let speaks = |h: u32| { let w = &self.homes[h as usize].who; w.iter().copied().find(|p| self.age(*p, start) >= 18.0).unwrap_or(w[0]) };
        let mut throw = |l: &[u32], ci: usize, nth: usize, danger: bool, rate: f32, season: usize, more: &[Times], fits: &dyn Fn(&On) -> bool, on: &dyn Fn(u32) -> On| {
            let most = rate * more.iter().map(|t| t.times.max(1.0)).product::<f32>();
            if most <= 0.0 {
                return;
            }
            let all = self.lives.first[ci] + nth + if danger { c.all[ci].works.len() } else { 0 };
            let mut d = Dice::new(self.land.seed as u64 ^ self.lives.keys[all], self.year as u64);
            let mut x = 0.0f64;
            loop {
                x -= ((1.0 - d.f()).max(1e-7).ln() / most) as f64;
                if x >= l.len() as f64 {
                    break;
                }
                let on = on(l[x as usize]);
                if d.f() * most >= rate * self.times(more, &on) || !fits(&on) {
                    continue;
                }
                let t = x.fract() as f32;
                let t = if season == 0 { t } else { (0.04 + (season - 1) as f32 * 0.25 + (t - 0.5) * 0.36).rem_euclid(1.0) };
                out.push(Call { day: start + ((t * YEAR as f32) as i32).min(YEAR - 1), card: ci as u16, nth: nth as u16, danger, on, because: NONE, deep: 0 });
            }
        };
        let open = |y: (f32, f32)| (y.0..=y.1).contains(&(self.year as f32));
        for (ci, card) in c.all.iter().enumerate() {
            for (n, w) in card.works.iter().enumerate().filter(|w| w.1.when == 0 && open(w.1.years)) {
                let here = |o: &On| self.fits(w.at, w.to, o);
                match w.to {
                    To::Person => throw(&alive, ci, n, false, w.rate, w.season, &w.more, &here, &|p| self.on(p)),
                    To::Home => throw(&homes, ci, n, false, w.rate, w.season, &w.more, &here, &|h| self.on(speaks(h))),
                    To::Firm => throw(&firms, ci, n, false, w.rate, w.season, &w.more, &here, &|f| { let f_ = &self.firms[f as usize]; On { firm: f, place: f_.place, ..self.on(f_.owner) } }),
                    To::Place => throw(&places, ci, n, false, w.rate, w.season, &w.more, &here, &|p| On::place(p)),
                }
            }
            if card.dangers.is_empty() {
                continue;
            }
            let who: Vec<u32> = (0..self.places.len()).flat_map(|p| hands[p * nc + ci].iter().copied()).collect();
            for (n, g) in card.dangers.iter().enumerate().filter(|g| open(g.1.years)) {
                // who does two jobs is at each of them half the time
                throw(&who, ci, n, true, g.rate, g.season, &g.more, &|o| self.lives.minds[o.person as usize].also == NO || crate::grid::unit(crate::grid::hash2(o.person as i32, self.year, (ci * 16 + n) as u32)) < 0.5, &|p| On { worker: p, card: ci as u16, ..self.on(p) });
            }
        }
    }
    // the best one of those who could come in time
    fn send_for(&self, card: usize, nc: usize, on: &On, day: i32, wait: f32, urgent: bool, near: &[(u32, f32)], hands: &[Vec<u32>], d: &mut Dice) -> Option<(u32, f32)> {
        for (place, km) in near {
            let l = &hands[*place as usize * nc + card];
            if l.is_empty() {
                continue;
            }
            let from = d.below(l.len());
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
    #[allow(clippy::too_many_arguments)]
    fn see_to(&mut self, c: &'static Cards, call: &Call, dec: usize, near: &[Vec<(u32, f32)>], hands: &[Vec<u32>], folk: &[Vec<u32>], asked: &mut [f32], more: &mut Vec<Call>) {
        let (ci, card, nc) = (call.card as usize, &c.all[call.card as usize], c.all.len());
        let mut on = call.on;
        if on.person != NONE && (self.all[on.person as usize].died != ALIVE || self.all[on.person as usize].born > call.day) {
            return;
        }
        // asked for by another job: only in the years there is such a thing, and where there is
        let (years, to, at) = if call.danger { ((0.0, 9999.0), To::Person, 0) } else { let w = &card.works[call.nth as usize]; (w.years, w.to, w.at) };
        if !(years.0..=years.1).contains(&(self.year as f32)) || !self.fits(at, to, &on) || to == To::Home && on.home == NONE || to == To::Firm && (on.firm == NONE || self.firms[on.firm as usize].to != ALIVE) {
            return;
        }
        // what a mark rules out it rules out on the day itself too, and for who is sent by another job
        if !call.danger && card.works[call.nth as usize].more.iter().any(|t| (MARK..MANY).contains(&t.fact) && t.times == 0.0 && step(t.from, t.to, self.fact(t.fact, &on)) >= 1.0) {
            return;
        }
        let all = self.lives.first[ci] + call.nth as usize + if call.danger { card.works.len() } else { 0 };
        let mut d = Dice::new(self.land.seed as u64 ^ self.lives.keys[all] ^ 0x5ee, (call.day as u64) << 32 | if on.person == NONE { on.place } else { on.person } as u64);
        self.lives.tally[all][dec].calls += 1;
        if call.danger {
            let g = &card.dangers[call.nth as usize];
            on.team = self.all[on.worker as usize].job;
            let crew = if on.team == NONE { vec![] } else { self.firms[on.team as usize].staff.iter().copied().filter(|p| *p != on.worker && [self.lives.minds[*p as usize].card, self.lives.minds[*p as usize].also].contains(&(ci as u16))).take(6).collect() };
            let mut root = Root { card: ci as u32, says: &g.says, with: g.with, crew, because: call.because, id: NONE, deep: call.deep, all, of: g.of.first().or(card.of.first()).copied().unwrap_or(thing("work")) };
            return self.comes_of(c, &g.then, &on, call.day, &mut root, dec, folk, &mut d, more);
        }
        let w = &card.works[call.nth as usize];
        let mut root = Root { card: ci as u32, says: &w.says, with: w.with, crew: vec![], because: call.because, id: NONE, deep: call.deep, all, of: w.of.first().or(card.of.first()).copied().unwrap_or(thing("work")) };
        asked[on.place as usize * nc + ci] += w.days * w.hands as f32;
        let price = (w.days * w.hands as f32 + w.costs) / WORKDAYS;
        let afraid = !w.urgent && on.person != NONE && d.f() < self.lives.minds[on.person as usize].fears(&w.of, call.day) * 0.8;
        // for a child the grown-ups pay
        let pays = if on.person == NONE || self.age(on.person, call.day) >= 18.0 { on.person } else { self.homes[self.all[on.person as usize].home as usize].who.iter().copied().filter(|p| self.age(*p, call.day) >= 18.0).max_by(|a, b| self.all[*a as usize].purse.total_cmp(&self.all[*b as usize].purse)).unwrap_or(on.person) };
        // what a business needs all the time it pays out of what it runs on (work.rs); only one that is nearly broke cannot
        let firm = if w.to == To::Firm { on.firm } else { NONE };
        let dues = w.dues || on.dues || firm != NONE;
        let short = firm != NONE && !w.dues && { let f = &self.firms[firm as usize]; !TRADES[f.kind as usize].public && f.money < -0.4 - 0.35 * f.staff.len() as f32 };
        let poor = short || !dues && pays != NONE && self.all[pays as usize].purse + 0.04 < price;
        // their own people first, whoever leads it among them
        let mut found = if firm == NONE { None } else {
            self.firms[firm as usize].staff.iter().copied().filter(|p| [self.lives.minds[*p as usize].card, self.lives.minds[*p as usize].also].contains(&(ci as u16))).map(|p| {
                let m = &self.lives.minds[p as usize];
                (p, if w.urgent { m.well } else { m.till.max(m.well) }.max(call.day as f32), m.knows(ci as u16).max(0.08))
            }).filter(|x| x.1 - call.day as f32 <= w.wait).max_by(|a, b| (a.2 - (a.1 - call.day as f32) / (w.wait + 1.0) * 0.7).total_cmp(&(b.2 - (b.1 - call.day as f32) / (w.wait + 1.0) * 0.7)))
        };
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
            let well = w.alone > 0.0 && d.f() < w.alone;
            if well { t.alone += 1 } else { t.undone += 1 }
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
        let days = w.days / (0.45 + 0.65 * skill) * w.hands as f32 / many;
        for p in std::iter::once(who).chain(crew.iter().copied()) {
            let m = &mut self.lives.minds[p as usize];
            (m.load, m.till) = (m.load + days, m.till.max(start) + days * YEAR as f32 / WORKDAYS);
        }
        if !dues && on.person != NONE {
            let owner = self.firms[firm as usize].owner;
            let hers = w.days * w.hands as f32 / WORKDAYS * 0.6;
            self.all[pays as usize].purse = (self.all[pays as usize].purse - price).max(0.0);
            self.all[who as usize].purse += hers;
            self.all[if owner == NONE { who } else { owner } as usize].purse += price - hers;
        }
        let f = self.lives.minds[who as usize].feel;
        let bad = d.f() < (w.risk * (1.8 - 1.6 * skill).max(0.12) * (1.0 + 1.5 * f[WEARY] + f[GRIEF] + 0.5 * f[ANGER])).min(0.95);
        let t = &mut self.lives.tally[all][dec];
        t.days += days * many;
        if bad { t.bad += 1 } else { t.done += 1 }
        root.crew = crew;
        self.comes_of(c, if bad { &w.bad } else { &w.done }, &on, start as i32, &mut root, dec, folk, &mut d, more);
    }
    // `homes`: one for each home
    fn reached(&self, e: &Effect, who: Who, homes: bool, crew: &[u32], on: &On, day: i32, folk: &[Vec<u32>], d: &mut Dice) -> Vec<u32> {
        let some = |l: &[u32], but: u32, d: &mut Dice| -> Vec<u32> {
            let from = d.below(l.len().max(1));
            (0..l.len().min(7)).map(|i| l[(from + i) % l.len()]).filter(|p| *p != but).take(6).collect()
        };
        let at_home = |p: u32| self.homes[self.all[p as usize].home as usize].who.clone();
        let l = match who {
            Who::Client if on.person != NONE => vec![on.person],
            Who::Family if on.home != NONE => self.homes[on.home as usize].who.clone(),
            Who::All => folk[on.place as usize].iter().copied().filter(|p| (!homes || self.homes[self.all[*p as usize].home as usize].who.first() == Some(p)) && d.f() < e.share).collect(),
            Who::Street => some(&folk[on.place as usize], on.person, d),
            Who::Other if on.other != NONE => vec![on.other],
            Who::Worker if on.worker != NONE => vec![on.worker],
            Who::Kin if on.worker != NONE => at_home(on.worker).into_iter().filter(|p| *p != on.worker).collect(),
            Who::Crew => crew.to_vec(),
            Who::Mates | Who::Boss if on.team != NONE => {
                let f = &self.firms[on.team as usize];
                if who == Who::Mates { some(&f.staff, on.worker, d) } else if f.owner != NONE { vec![f.owner] } else { vec![] }
            }
            _ => vec![],
        };
        l.into_iter().filter(|p| self.all[*p as usize].died == ALIVE && self.all[*p as usize].born <= day).collect()
    }
    // the business it is about: the one that has the problem, the one that does the work, or where they work
    fn firm_of(&self, p: u32, on: &On) -> u32 {
        if p == on.person && on.firm != NONE { on.firm } else if p == on.worker { on.team } else { self.all[p as usize].job }
    }
    fn a_firm(&self, place: u32, at: u32, d: &mut Dice) -> u32 {
        let l: Vec<u32> = self.lives.here[place as usize].iter().copied().filter(|f| { let f = &self.firms[*f as usize]; f.to == ALIVE && f.owner != NONE && (at == 0 || at & 1 << f.kind != 0) }).collect();
        if l.is_empty() { NONE } else { l[d.below(l.len())] }
    }
    fn asks(&self, c: &'static Cards, job: &str, work: &str, deep: u8) -> Option<(usize, usize)> {
        let k = c.all.iter().position(|c| c.job == *job).filter(|_| deep < DEEP)?;
        Some((k, c.all[k].works.iter().position(|w| w.id == *work)?))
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
        (0..12).filter(|_| !l.is_empty()).map(|_| l[d.below(l.len())]).find(|p| fits(*p)).unwrap_or(NONE)
    }
    fn root(&mut self, r: &mut Root, on: &On, day: i32) -> u32 {
        if r.id == NONE {
            let text = self.lives.text(r.says);
            let who = if on.person != NONE { on.person } else { on.worker };
            r.id = self.lives.write(Happening { day, who, by: if r.with { on.other } else if on.worker == who { NONE } else { on.worker }, text, place: on.place, because: r.because, card: r.card });
        }
        r.id
    }
    #[allow(clippy::too_many_arguments)]
    fn comes_of(&mut self, c: &'static Cards, l: &'static [Effect], on: &On, day: i32, root: &mut Root, dec: usize, folk: &[Vec<u32>], d: &mut Dice, more: &mut Vec<Call>) {
        let card = root.card;
        let mut on = *on;
        if on.other == NONE && (root.with || l.iter().any(|e| e.who == Who::Other || e.with)) {
            on.other = self.somebody(&on, day, folk, d);
        }
        // whom the last effect that stands by itself has reached, whom it has missed, and whether it came about
        let (mut hit, mut missed, mut any): (Vec<u32>, Vec<u32>, bool) = (vec![], vec![], false);
        let mut of_nobody = false; // it was one that reaches nobody in particular, like what is said about somebody
        for e in l {
            on.who = NONE;
            let day = day.min(self.now() + YEAR - 1);
            let own = !e.so && !e.not;
            let whom = if e.who != Who::Above || !of_nobody { e.who } else if matches!(e.act, Do::Need(..)) { Who::Place } else { Who::Client };
            if whom != Who::Above && (e.so && !any || e.not && any) {
                continue;
            }
            let one = matches!(e.act, Do::Name(_) | Do::News(..)) || matches!(e.act, Do::Wear(_)) && !matches!(whom, Who::All | Who::Above) || whom == Who::Place;
            if own {
                of_nobody = one;
            }
            if one {
                let yes = d.f() < e.p * self.times(&e.more, &on);
                if own {
                    (hit, missed, any) = (vec![], vec![], yes);
                }
                if !yes {
                    continue;
                }
            }
            match &e.act {
                Do::Wear(by) if one => {
                    if on.home != NONE {
                        let w = &mut self.lives.wear[on.home as usize];
                        *w = (*w + by).clamp(0.0, 1.0);
                    }
                    continue;
                }
                Do::Name(by) => {
                    if on.worker != NONE {
                        let m = &mut self.lives.minds[on.worker as usize];
                        m.name = (m.name + by * (1.0 - m.name.abs())).clamp(-1.0, 1.0);
                    }
                    continue;
                }
                Do::News(weight, t) => {
                    let k = t.as_ptr() as usize;
                    if self.lives.told.get(&k).is_none_or(|y| self.year > y + 12) {
                        self.lives.told.insert(k, self.year);
                        let name = |p: u32| if p == NONE { "somebody".into() } else { self.called(p) };
                        let who = if on.person != NONE { on.person } else { on.worker };
                        let t = t.replace("{who}", &name(who)).replace("{by}", &name(if e.with { on.other } else { on.worker })).replace("{place}", &self.places[on.place as usize].name);
                        self.say(*weight, on.place, who, t);
                    }
                    continue;
                }
                Do::Need(job, work) if whom == Who::Place => {
                    let Some((k, n)) = self.asks(c, job, work, root.deep) else { continue };
                    // for the place, or for one of its people or businesses, and the place pays
                    let to = match c.all[k].works[n].to {
                        To::Place => On::place(on.place),
                        To::Firm => match self.a_firm(on.place, c.all[k].works[n].at, d) { NONE => continue, f => On { firm: f, ..self.on(self.firms[f as usize].owner) } },
                        _ => match if on.other != NONE { on.other } else { self.somebody(&on, day, folk, d) } { NONE => continue, p => On { dues: true, ..self.on(p) } },
                    };
                    let because = self.root(root, &on, day);
                    let after = e.after.0 + (e.after.1 - e.after.0 + 1.0) * d.f();
                    more.push(Call { day: day + (after as i32).max(1), card: k as u16, nth: n as u16, danger: false, on: On { other: if to.person == on.other { NONE } else { on.other }, ..to }, because, deep: root.deep + 1 });
                    continue;
                }
                Do::Mark { what, years, .. } if whom == Who::Place => {
                    self.lives.marks.insert((3, on.place, *what), day + (years * YEAR as f32) as i32);
                    continue;
                }
                _ => {}
            }
            let homes = match &e.act { Do::Wear(_) => true, Do::Need(job, work) => c.all.iter().find(|c| c.job == *job).and_then(|c| c.works.iter().find(|w| w.id == *work)).is_some_and(|w| w.to == To::Home), _ => false };
            let firms = matches!(e.act, Do::Till(_)) || matches!(&e.act, Do::Need(job, work) if c.all.iter().find(|c| c.job == *job).and_then(|c| c.works.iter().find(|w| w.id == *work)).is_some_and(|w| w.to == To::Firm));
            let l = match whom { Who::Above if e.so => hit.clone(), Who::Above => missed.clone(), _ => self.reached(e, whom, homes, &root.crew, &on, day, folk, d) };
            if own {
                (hit, missed, any) = (vec![], vec![], false);
            }
            let mut had: Vec<u32> = vec![]; // homes and businesses it has come to already
            for p in l {
                on.who = p;
                if self.all[p as usize].died != ALIVE {
                    continue;
                }
                if homes || firms {
                    let one = if homes { self.all[p as usize].home } else { self.firm_of(p, &on) };
                    if had.contains(&one) {
                        continue;
                    }
                    had.push(one);
                }
                if d.f() >= e.p * self.times(&e.more, &on) {
                    if own { missed.push(p) }
                    continue;
                }
                if own {
                    hit.push(p);
                    any = true;
                }
                let with = e.with || e.says.is_empty() && root.with;
                let other = if with && p != on.other { on.other } else if p == on.worker || p == on.other { if on.person == p { NONE } else if on.person == NONE && p == on.other { on.worker } else { on.person } } else { on.worker };
                match &e.act {
                    Do::Feel { what, by, of } => {
                        if self.age(p, day) < 4.0 {
                            continue;
                        }
                        let text = self.lives.text(if e.says.is_empty() { root.says } else { &e.says });
                        let by = by * (0.7 + 0.6 * d.f());
                        // written down only if it stays
                        let place = on.place;
                        let from = if by >= 0.03 { self.root(root, &on, day) } else { NONE };
                        let whole = e.says.is_empty() && self.lives.past.get(from as usize).is_some_and(|h| h.who == p);
                        self.lives.remember(p, *what, *of, by, day, &mut |l| if whole { from } else { l.write(Happening { day, who: p, by: other, text, place, because: from, card }) }, text);
                    }
                    Do::Hurt { days, lasting } => {
                        let n = days.0 + (days.1 - days.0) * d.f();
                        let m = &mut self.lives.minds[p as usize];
                        m.well = m.well.max(day as f32) + n;
                        m.lame = (m.lame + lasting * (0.5 + d.f())).clamp(0.0, 1.0);
                        self.lives.tally[root.all][dec].hurt += 1;
                        if (n > 20.0 || *lasting > 0.1) && self.age(p, day) >= 4.0 {
                            let (text, from) = (self.lives.text(if e.says.is_empty() { root.says } else { &e.says }), self.root(root, &on, day));
                            let place = on.place;
                            self.lives.remember(p, WEARY, thing("sickness"), (n / 150.0 + lasting).clamp(0.1, 0.6), day, &mut |l| l.write(Happening { day, who: p, by: other, text, place, because: from, card }), text);
                        }
                    }
                    Do::Kill(how) => {
                        // who is ill at the time has an end of their own
                        if self.all[p as usize].ill >= self.now() {
                            if own {
                                hit.pop();
                                any = !hit.is_empty();
                            }
                            continue;
                        }
                        let from = self.root(root, &on, day);
                        // nobody dies before what is written down about them already
                        let day = self.lives.minds[p as usize].mem.iter().map(|m| m.day).chain(self.all[p as usize].kids.iter().map(|k| self.all[*k as usize].born)).fold(day.max(self.all[p as usize].busy), i32::max);
                        let text = self.lives.text(how);
                        let id = self.lives.write(Happening { day, who: p, by: other, text, place: on.place, because: from, card });
                        self.lives.fatal.insert(p, (id, root.of));
                        self.lives.how.insert(p, id);
                        self.lives.dead += 1;
                        on.dead += 1;
                        self.lives.tally[root.all][dec].killed += 1;
                        self.die(p, day, Cause::Accident);
                        if root.deep < DEEP {
                            self.death(c, p, day, id, root.deep + 1, more);
                        }
                    }
                    Do::Pay(days) => {
                        let by = if on.worker == NONE { NONE } else { let j = self.all[on.worker as usize].job; if j == NONE { on.worker } else { self.firms[j as usize].owner } };
                        if by == NONE || by == p {
                            continue;
                        }
                        let (from, to, n) = if *days > 0.0 { (by, p, *days) } else { (p, by, -days) };
                        let n = (n / WORKDAYS).min(self.all[from as usize].purse);
                        self.all[from as usize].purse -= n;
                        self.all[to as usize].purse += n;
                    }
                    Do::Tie(by) => {
                        if other == NONE {
                            continue;
                        }
                        for (a, b) in [(p, other), (other, p)] {
                            let t = &mut self.lives.minds[a as usize].ties;
                            match t.iter().position(|t| t.0 == b) {
                                Some(i) => t[i].1 = (t[i].1 + by).clamp(-1.0, 1.0),
                                None => {
                                    if t.len() >= 12 {
                                        let i = (0..12).min_by(|a, b| t[*a].1.abs().total_cmp(&t[*b].1.abs())).unwrap();
                                        t.swap_remove(i);
                                    }
                                    t.push((b, *by));
                                }
                            }
                        }
                    }
                    Do::Learn(by) => {
                        if let Some(k) = Some(self.lives.minds[p as usize].card).filter(|k| *k != NO) {
                            self.lives.minds[p as usize].learns(k, *by, 0.0);
                        }
                    }
                    Do::Need(job, work) => {
                        let Some((k, n)) = self.asks(c, job, work, root.deep) else { continue };
                        let w = &c.all[k].works[n];
                        let to = match w.to {
                            To::Place => On::place(on.place),
                            To::Firm => {
                                let mut f = self.firm_of(p, &on);
                                if f == NONE || self.firms[f as usize].to != ALIVE || self.firms[f as usize].owner == NONE || !self.fits(w.at, w.to, &On { firm: f, ..on }) {
                                    f = self.a_firm(on.place, w.at, d);
                                }
                                if f == NONE { continue }
                                On { firm: f, ..self.on(self.firms[f as usize].owner) }
                            }
                            _ => self.on(p),
                        };
                        let because = self.root(root, &on, day);
                        // whoever else it is about goes along
                        let with = if on.other == NONE { NONE } else if p == on.other { if on.person != NONE { on.person } else { on.worker } } else { on.other };
                        let after = e.after.0 + (e.after.1 - e.after.0 + 1.0) * d.f();
                        more.push(Call { day: day + (after as i32).max(1), card: k as u16, nth: n as u16, danger: false, on: On { other: if with == to.person { NONE } else { with }, ..to }, because, deep: root.deep + 1 });
                    }
                    Do::Till(days) => {
                        let f = self.firm_of(p, &on);
                        if f != NONE {
                            let f = &mut self.firms[f as usize];
                            f.money = (f.money + days / WORKDAYS).min(3.0 * f.staff.len().max(1) as f32);
                        }
                    }
                    Do::Ease { what, by } => {
                        let m = &mut self.lives.minds[p as usize];
                        m.mem.iter_mut().filter(|m| m.feel as usize == *what).for_each(|m| m.by *= 1.0 - by);
                        m.feel[*what] *= 1.0 - by;
                    }
                    Do::Mark { what, on: k, years } => {
                        let id = match k { 0 | 1 => p, 2 => self.all[p as usize].home, 3 => on.place, _ => self.firm_of(p, &on) };
                        if id != NONE {
                            self.lives.marks.insert(((*k).max(1) as u8, id, *what), day + (years * YEAR as f32) as i32);
                        }
                    }
                    Do::Wear(by) => {
                        let w = &mut self.lives.wear[self.all[p as usize].home as usize];
                        *w = (*w + by).clamp(0.0, 1.0);
                    }
                    _ => unreachable!(),
                }
            }
        }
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
                    let shown = best.iter().any(|b| b.0 == card && b.1 > own + 0.1);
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
        let grown: Vec<&Mind> = self.living.iter().filter(|p| self.age(**p, YEARS * YEAR) >= 18.0).map(|p| &self.lives.minds[*p as usize]).collect();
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
        l.remember(0, feel, thing(of), by, day, &mut |l| l.write(Happening { day, who: 0, by: NONE, text: t, place: 0, because: NONE, card: NONE }), t);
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
        let h = |because| Happening { day: 1, who: 0, by: NONE, text: t, place: 0, because, card: NONE };
        l.write(h(NONE)); // nobody remembers this one
        let first = l.write(h(NONE));
        let second = l.write(h(first));
        l.minds[0].mem.push(Memory { feel: 0, of: 0, by: 0.5, day: 1, what: second });
        l.sweep();
        assert_eq!(l.past.len(), 2);
        assert_eq!((l.minds[0].mem[0].what, l.past[1].because), (1, 0));
    }
}
