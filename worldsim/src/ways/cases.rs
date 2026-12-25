// What was done to somebody, and what can be known of it. A case holds who it was (nobody in the land knows that), what was left behind and until when
// that is of any use, and how it ended. What is asked for here is the same whoever did it: the people of the books by their cards, and whoever is played
// by hand.
use super::super::keep::{keep, Keep};
use super::super::ledger::Where::{self, *};
use super::super::*;
use super::cards::PIECES;

// `piece`: which of PIECES; `who`: who saw it or has it
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Left { pub piece: u8, pub who: u32, pub until: i32 }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ends { Open, Never, Fined(f32), Locked(i32) }
// `way`: the number of the card; `of`: whose money it was; `with`: who was in it besides `by`. `held`: who had to answer for it, on the day `to`: it is
// not always the one who did it
#[derive(Clone, Debug)]
pub struct Case { pub id: u32, pub way: u32, pub by: u32, pub with: Vec<u32>, pub of: Where, pub day: i32, pub much: f32, pub what: u32, pub left: Vec<Left>, pub ends: Ends, pub to: i32, pub held: u32 }
keep!(Left { piece, who, until });
keep!(Case { id, way, by, with, of, day, much, what, left, ends, to, held });
impl Keep for Ends {
    fn put(&self, o: &mut Vec<u8>) {
        match self { Ends::Open => (0u8, 0.0f32), Ends::Never => (1, 0.0), Ends::Fined(n) => (2, *n), Ends::Locked(until) => (3, *until as f32) }.put(o);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let (k, n): (u8, f32) = Keep::get(i)?;
        [Ends::Open, Ends::Never, Ends::Fined(n), Ends::Locked(n as i32)].get(k as usize).copied()
    }
}

impl Case {
    // what can still be shown on that day, 0..1: whom it points to is another question
    pub fn shows(&self, day: i32) -> f32 {
        let year = day / YEAR + 1;
        1.0 - self.left.iter().filter(|l| l.until > day && l.who_can(year)).map(|l| 1.0 - PIECES[l.piece as usize].by).product::<f32>()
    }
}
impl Left {
    // from which year on anybody knows what to do with it
    fn who_can(&self, year: i32) -> bool {
        PIECES[self.piece as usize].from <= year
    }
}
impl Sim<'_> {
    // Something was done. `left`: a bit for each of PIECES that stayed behind; `what`: a thing, if it was one, else NONE. Its number
    pub fn case(&mut self, way: u32, by: u32, of: Where, much: f32, what: u32, left: u16, day: i32) -> u32 {
        let id = self.case_of(way, by, &[], of, much, left, day);
        if let Some(c) = self.doings.cases.last_mut() {
            c.what = what;
        }
        id
    }
    pub(super) fn case_of(&mut self, way: u32, by: u32, with: &[u32], of: Where, much: f32, left: u16, day: i32) -> u32 {
        let id = self.doings.next;
        self.doings.next += 1;
        // who saw it: one of those it was done to, or one of the neighbours
        let near = match of { Purse(v) => v, Till(f) => self.firms[f as usize].owner, _ => self.living[(hash2(id as i32, day, 0x5ee) as usize) % self.living.len()] };
        let left = (0..PIECES.len()).filter(|k| left >> k & 1 == 1).map(|k| Left { piece: k as u8, who: near, until: day + (PIECES[k].years * YEAR as f32) as i32 }).collect();
        self.doings.cases.push(Case { id, way, by, with: with.to_vec(), of, day, much, what: NONE, left, ends: Ends::Open, to: ALIVE, held: NONE });
        id
    }
    // until which day somebody is locked up, if they are on that one
    pub fn locked(&self, p: u32, day: i32) -> Option<i32> {
        self.doings.locks.get(&p).filter(|l| (l.0..l.1).contains(&day)).map(|l| l.1)
    }
    pub fn has_record(&self, p: u32, day: i32) -> bool {
        self.doings.records.get(&p).is_some_and(|until| *until > day)
    }
    pub(in crate::people) fn suspected(&mut self, p: u32, much: f32) {
        let v = self.doings.doubt.entry(p).or_default();
        *v = (*v + much).min(1.0);
    }
    // What the people of a place think somebody could have done, 0..1: what is said about them, whether they were before a court, and that nobody knows
    // them or knows what they live from
    pub fn thought_of(&self, p: u32, place: u32) -> f32 {
        let (q, day) = (&self.all[p as usize], self.now());
        let said = self.doings.doubt.get(&p).copied().unwrap_or(0.0) + if self.has_record(p, day) { 0.35 } else { 0.0 };
        let new = if q.moved > day - 2 * YEAR { 0.10 } else { 0.0 } + if q.job == NONE && q.purse < 0.1 { 0.08 } else { 0.0 };
        (said * if self.place(p) == place { 1.0 } else { 0.4 } + new).min(1.0)
    }
    // A morning in the middle of a year knows nothing of what is still to come of it
    pub(in crate::people) fn not_yet(&mut self, today: i32) {
        let m = &mut self.doings;
        m.cases.retain(|c| c.day < today);
        for c in m.cases.iter_mut().filter(|c| c.to >= today) {
            (c.ends, c.to, c.held) = (Ends::Open, ALIVE, NONE);
        }
        m.locks.retain(|_, l| l.0 < today);
    }
}
