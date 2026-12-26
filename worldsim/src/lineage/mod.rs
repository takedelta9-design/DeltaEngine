// The family line: one or two of the people in the books are played. They are real people like everybody else, only that for them the yearly rules do
// not decide what somebody decides for themselves: whom they marry, where they work and live, what they buy. That comes in from outside as a list of
// acts (acts.rs), each on its day, and goes into the year at the place where killing goes in, too (people/fallen.rs): the year is worked out as if
// nothing had been done, and on the morning of an act is taken back what it changes. So every morning that has been stays as it was.
// What comes to everybody comes to them as well, and by the same chances: sickness, a business that closes, an accident. But nobody who is played
// dies without a warning (`Omen`). What happens then to all they had, and as whom one goes on, is in will.rs. A world in which nobody is played is the
// same as one that has never heard of this: nothing in here throws a dice for it.
use super::fallen::Dying;
use super::jobs::Cards;
use super::keep::{keep, keep_one_of, Keep};
use super::ledger::Where;
use super::lives::{thing, Call, On, ANGER, JOY, PRIDE};
use super::*;

mod acts;
mod auto;
mod deeds;
mod habits;
mod line;
mod play;
mod tales;
mod will;
#[cfg(test)]
mod tests;
pub use acts::{why_not, Act, How, Side, What};
pub use auto::command;
pub use deeds::FACE;
pub use habits::{Habits, Money, MONEYS};
pub use line::{begins_as, Heir, Life, Line, Mine, Morning, Now, Played, Stop};

pub const AGE: i32 = 21; // nobody is played, or seen on the way there, before that
pub const MOST: usize = 2; // so many can play in one world

// What will happen to somebody who is played, if nobody sees to it. From `warns` on there is something to be seen of it
#[derive(Clone)]
pub struct Omen { pub who: u32, pub warns: i32, pub day: i32, cause: Cause, what: Option<(u32, usize)>, pub tried: bool }
#[derive(Clone)]
struct Due { day: i32, mother: u32, father: u32 } // a child on the way
#[derive(Clone, Copy)]
pub struct Debt { pub who: u32, pub to: Side, pub much: f32, pub since: i32 }
// what somebody has besides houses, businesses and money: a car, a picture. What `what` stands for only the game knows
#[derive(Clone, Copy)]
pub struct Thing { pub who: u32, pub what: u32, pub worth: f32 }
// What is told of somebody who was played, by people who never knew them
#[derive(Clone)]
pub struct Tale { pub about: u32, pub day: i32, pub place: u32, pub weight: f32, pub text: String }
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Goes { Will, Partner, Children, Law, Nobody }
// somebody who was played is dead: to whom it went, by what, and as whom one goes on (NONE: as nobody)
#[derive(Clone)]
pub struct Passing { pub who: u32, pub day: i32, pub next: u32, pub goes: Goes, pub to: Vec<u32>, pub purse: f32, pub houses: u32, pub firms: u32, pub debts: f32, pub worth: f32 }

// All of it that the books keep
#[derive(Clone, Default)]
pub struct Books {
    pub(super) held: Vec<u32>,     // who is played right now
    wait: Vec<u32>,                // who will be, but is not of age yet: what is theirs is left alone
    omens: Vec<Omen>,
    due: Vec<Due>,
    wills: Vec<(u32, [u32; 3])>,   // who shall have everything: the first of them who is there
    wards: Vec<(u32, u32)>,        // a child somebody took in, and who
    trust: Vec<(u32, u32)>,        // a business somebody leads for somebody else, and for whom
    kept: Vec<(u32, f32)>,         // money that is kept for a child until they are played
    debts: Vec<Debt>,
    things: Vec<Thing>,
    known: Vec<(u32, u32)>,        // everybody who was ever played, and who stands for them now
    pub ends: Vec<Passing>,
    pub tales: Vec<Tale>,
    // ---- of this year only, and not kept
    pub acts: Vec<Act>,            // from outside: all of them, of all years
    todo: Vec<Act>,                // those of this year that are still to come, the next one at the end
    courts: Vec<(i32, u32)>,       // and the cases they will be asked about, on which day
    pub said: Vec<(Act, &'static str)>, // those nothing came of, and why
    pub(super) paid: Vec<(i32, u32, f32, bool)>, // what came into a purse by an act, or went out of it, and when: on that day, or bit by bit from then on
    paid_for: Vec<(u32, u32)>,     // whose year is no longer paid as `pays_out` had it, and for which work it is now
    stakes: Vec<(u32, u32, f32)>,  // what was put into a business that opened this year, and by whom
    purses: Vec<f32>,              // what everybody had at New Year
    wear: Vec<f32>,                // and how worn each house was
    pub(super) at: i32,                       // the first day of which nothing has happened yet
    odd: f64,                      // money that came from nowhere or went nowhere while something was done
    warned: Vec<Omen>,             // all there were this year, also those that have come true: whoever looks at a day in spring knows nothing of autumn
}
keep_one_of!(Goes: Will, Partner, Children, Law, Nobody);
keep!(Omen { who, warns, day, cause, what, tried });
keep!(Due { day, mother, father });
keep!(Debt { who, to, much, since });
keep!(Thing { who, what, worth });
keep!(Tale { about, day, place, weight, text });
keep!(Passing { who, day, next, goes, to, purse, houses, firms, debts, worth });
impl<T: Keep> Keep for Option<T> {
    fn put(&self, o: &mut Vec<u8>) {
        self.is_some().put(o);
        self.iter().for_each(|x| x.put(o));
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        Some(if bool::get(i)? { Some(T::get(i)?) } else { None })
    }
}
impl Books {
    // are they played, or were they once?
    pub(super) fn was_played(&self, p: u32) -> bool {
        self.known.iter().any(|k| k.0 == p)
    }
}
impl Keep for Books {
    fn put(&self, o: &mut Vec<u8>) {
        macro_rules! all { ($($f:ident)*) => { $(self.$f.put(o);)* } }
        all!(held wait omens due wills wards trust kept debts things known ends tales);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let mut s = Self::default();
        macro_rules! all { ($($f:ident)*) => { $(s.$f = Keep::get(i)?;)* } }
        all!(held wait omens due wills wards trust kept debts things known ends tales);
        Some(s)
    }
}
// how many days before one can know, at least: somebody coughs, the rope is worn, the heart stumbles
fn lead(cause: Cause) -> i32 {
    match cause {
        Cause::Age => 60,
        Cause::Heart | Cause::Hunger => 21,
        Cause::Fever | Cause::Plague | Cause::Infancy => 6,
        _ => 2,
    }
}

impl Sim<'_> {
    // does somebody play them, on this day of the year?
    pub(super) fn holds(&self, p: u32) -> bool {
        self.line.held.contains(&p)
    }
    // is it for the player to say what becomes of what they have?
    pub(super) fn ours(&self, p: u32) -> bool {
        self.holds(p) || self.line.wait.contains(&p)
    }
    pub(super) fn warned(&self, p: u32) -> bool {
        self.line.omens.iter().any(|o| o.who == p)
    }
    // They were to die on this day. Whoever is played gets a warning instead, and dies then if nothing comes in between. Nobody is warned of two things
    pub(super) fn looms(&mut self, p: u32, day: i32, cause: Cause, what: Option<(u32, usize)>) -> bool {
        if !self.holds(p) || self.lives.falling.contains(&p) {
            return false;
        }
        if !self.warned(p) {
            let lead = lead(cause);
            let day = day.max(self.line.at + lead);
            let o = Omen { who: p, warns: day - lead, day, cause, what, tried: false };
            self.line.warned.push(o.clone());
            self.line.omens.push(o);
        }
        true
    }
    // At the beginning of a year: what is to be done in it. Whoever is played from New Year on is so before the rules look at anybody.
    // Is there anything at all?
    pub(super) fn year_begins(&mut self) -> bool {
        let start = self.now();
        let l = &mut self.line;
        l.at = start;
        l.said.clear();
        l.paid.clear();
        l.wear.clear();
        l.purses.clear(); // (until it is written down below what everybody has, whatever moves was there from the first day on)
        l.paid_for.clear();
        l.stakes.clear();
        l.odd = 0.0;
        l.warned = l.omens.clone();
        l.todo = l.acts.iter().filter(|a| (start..start + YEAR).contains(&a.day)).copied().collect();
        l.todo.reverse();
        l.todo.sort_by_key(|a| std::cmp::Reverse((a.cut(), a.day))); // (what is said first of a day comes first)
        while let Some(a) = self.line.todo.last().copied().filter(|a| a.cut() == start && matches!(a.what, What::Plays | What::Leaves)) {
            self.line.todo.pop();
            if let Err(why) = self.plays(a.who, a.what == What::Plays, start) {
                self.line.said.push((a, why));
            }
        }
        self.lives.played = self.line.held.clone();
        let l = &self.line;
        if l.held.is_empty() && l.wait.is_empty() && l.todo.is_empty() && l.omens.is_empty() && l.due.is_empty() && l.debts.is_empty() {
            self.line.purses.clear();
            return false;
        }
        self.line.purses = self.all.iter().map(|p| p.purse).collect();
        self.line.wear = self.lives.wear.clone();
        self.dues(start);
        self.cases_open();
        true
    }
    // what is next in the year, of all that only the played bring into it: from which day on it changes anything, the day itself, and what it is.
    // Children are born first, then everybody does what they do, and whoever dies does so in the evening
    pub(super) fn next_turn(&self) -> Option<(i32, i32, u8)> {
        let (l, end) = (&self.line, self.now() + YEAR);
        let born = l.due.iter().filter(|d| d.day < end).map(|d| (d.day, d.day, 0));
        let done = l.todo.last().map(|a| (a.cut(), a.day, 1));
        let dies = self.lives.fallen.last().map(|f| (f.cut(), f.day, 2));
        let asked = l.courts.last().map(|c| (c.0, c.0, 3));
        born.chain(done).chain(asked).chain(dies).chain(l.omens.iter().filter(|o| o.day < end).map(|o| (o.day + 1, o.day, 2))).min()
    }
    pub(super) fn take_turn(&mut self, c: &'static Cards, turn: (i32, i32, u8), calls: &mut [Call], out: &mut Vec<Call>) {
        let (cut, day, what) = turn;
        self.line.at = cut;
        match what {
            0 => {
                let i = self.line.due.iter().position(|d| d.day == day).unwrap();
                let d = self.line.due.remove(i);
                self.is_born(c, d, out);
            }
            1 => {
                let a = self.line.todo.pop().unwrap();
                let much = self.money();
                if let Err(why) = self.act(c, &a, calls, out) {
                    self.line.said.push((a, why));
                    return; // and nothing is another one than before
                }
                self.line.odd += (self.money() - much).abs();
            }
            3 => {
                let much = self.money();
                let (_, id) = self.line.courts.pop().unwrap();
                self.is_asked(id);
                self.line.odd += (self.money() - much).abs();
            }
            _ => {
                let mut l = vec![];
                while let Some(f) = self.lives.fallen.last().filter(|f| (f.cut(), f.day) == (cut, day)) {
                    l.push(f.clone());
                    self.lives.fallen.pop();
                }
                self.line.omens.retain(|o| {
                    let now = (o.day + 1, o.day) == (cut, day);
                    if now {
                        l.push(Dying { who: o.who, day, late: true, cause: o.cause, what: o.what, text: "", by: NONE });
                    }
                    !now
                });
                self.fall(c, &l, calls, out);
            }
        }
        self.lives.minds.resize(self.all.len(), lives::Mind::new());
        self.lives.wear.resize(self.homes.len(), 0.0);
        self.lives.role.resize(self.spells.len(), 255);
        if self.went.last().is_some_and(|w| w.0 >= day) {
            self.went.sort_by_key(|w| w.0);
        }
    }
    // What they have in their purse on that day: what comes in over the year has not come yet, and what they will live on is still there
    pub(super) fn purse_on(&self, p: u32, day: i32) -> f32 {
        let (end, was) = (self.all[p as usize].purse, self.line.purses.get(p as usize).copied().unwrap_or(0.0));
        if self.line.purses.is_empty() {
            return end;
        }
        // (they die in the evening, and until then have what they leave)
        if let Some(e) = self.line.ends.iter().rev().find(|e| (e.who, e.day) == (p, day)) {
            return e.purse;
        }
        let t = ((day - self.now()) as f32 / YEAR as f32).clamp(0.0, 1.0);
        let (all, sofar) = self.paid(p, day + 1);
        (was + (end - was - all) * t + sofar).max(0.0)
    }
    // They need so much on that day, and some of it was put by for the rest of the year: from now on they live on less, and those who sell sell less
    pub(super) fn scrapes(&mut self, p: u32, much: f32, day: i32) {
        let less = much - self.all[p as usize].purse;
        if less > 0.0 && !self.line.purses.is_empty() {
            self.puts(Where::Purse(p), less);
            self.puts(Where::Shops, -less);
            self.line.paid.push((day, p, less, true));
        }
    }
    // what acts brought into a purse this year: all of them, and those before that day
    pub(super) fn paid(&self, p: u32, day: i32) -> (f32, f32) {
        let end = self.now() + YEAR;
        let part = |from: i32, slow: bool| if day <= from { 0.0 } else if slow { (day - from) as f32 / (end - from) as f32 } else { 1.0 };
        self.line.paid.iter().filter(|x| x.1 == p).fold((0.0, 0.0), |s, x| (s.0 + x.2, s.1 + x.2 * part(x.0, x.3)))
    }
    // What a house costs all through this year: what wears off it or is mended in it counts from New Year on, so it is the same on every day one asks
    pub(super) fn asked_for(&self, h: u32) -> f32 {
        self.line.wear.get(h as usize).map_or_else(|| self.worth(h), |w| self.worth_with(h, *w))
    }
    // everything somebody has, with what they owe taken off
    pub(super) fn riches(&self, p: u32) -> f32 {
        let q = &self.all[p as usize];
        let l = &self.line;
        q.purse + q.owns.iter().map(|h| self.asked_for(*h)).sum::<f32>() + self.holds_of_firms(p) + l.things.iter().filter(|t| t.who == p).map(|t| t.worth).sum::<f32>()
            + l.trust.iter().filter(|t| t.1 == p).map(|t| self.own_part(t.0)).sum::<f32>()
            + l.kept.iter().filter(|k| k.0 == p).map(|k| k.1).sum::<f32>() - self.in_debt(p)
    }
    pub(super) fn in_debt(&self, p: u32) -> f32 {
        // (what a business owes is taken off its price)
        self.line.debts.iter().filter(|d| d.who == p).map(|d| d.much).sum::<f32>() + self.trade.loans.iter().filter(|l| l.who == p && l.firm == NONE).map(|l| l.much).sum::<f32>()
    }
    // what a business is worth to whoever leads it: others can own a part of it
    fn own_part(&self, f: u32) -> f32 {
        self.price_of(f) * (1.0 - self.others(f) / 100.0)
    }
    // Whoever opens a business puts in what they have, and others the rest (ways/firms.rs). Who put in how much is remembered until New Year: it can be
    // that it never opens
    pub(super) fn stakes(&mut self, boss: u32, f: u32, day: i32) {
        let q = &self.all[boss as usize];
        let was: Vec<(u32, f32)> = [boss, q.partner, q.father, q.mother].into_iter().filter(|k| *k != NONE).map(|k| (k, self.all[k as usize].purse)).collect();
        let parts = self.trade.parts.len();
        self.stake(boss, f, day);
        let mut l: Vec<(u32, u32, f32)> = was.into_iter().map(|(k, n)| (f, k, n - self.all[k as usize].purse)).filter(|x| x.2 > 0.0).collect();
        if let Some(x) = self.trade.parts.get(parts) {
            l.push((f, x.who, (firms::STAKE - l.iter().map(|x| x.2).sum::<f32>()).max(0.0)));
        }
        self.line.stakes.extend(l);
    }
    // It has never opened: everybody has back what they put into it. What is left of the till
    pub(super) fn stakes_back(&mut self, f: u32, till: f32) {
        let mut left = till;
        for (_, k, n) in self.line.stakes.iter().filter(|x| x.0 == f).copied().collect::<Vec<_>>() {
            self.puts(Where::Purse(k), n);
            left -= n;
        }
        for l in self.trade.loans.iter().filter(|l| l.firm == f).copied().collect::<Vec<_>>() {
            self.puts(l.from, l.much);
            left -= l.much;
        }
        self.trade.loans.retain(|l| l.firm != f);
        self.trade.parts.retain(|x| x.firm != f);
        self.puts(Where::Shops, left);
    }
    // which place somebody has among all who are grown, by what they have, and how many there are
    pub(super) fn rank(&self, p: u32) -> (usize, usize) {
        let (mine, end) = (self.riches(p), self.now() + YEAR);
        let grown = self.living.iter().filter(|q| self.age(**q, end) >= AGE as f32);
        grown.fold((1, 0), |s, q| (s.0 + (*q != p && self.riches(*q) > mine) as usize, s.1 + 1))
    }
    // people talk about it, some for a long time
    pub(super) fn is_told(&mut self, about: u32, day: i32, weight: f32, text: String) {
        let place = self.place(about);
        let l = &mut self.line.tales;
        l.push(Tale { about, day, place, weight, text });
        if l.len() > 300 {
            let i = (0..l.len()).min_by(|a, b| l[*a].now(day).total_cmp(&l[*b].now(day))).unwrap();
            l.remove(i);
        }
    }
}
impl Tale {
    // how much it still matters to anybody: half as much after thirty years
    pub fn now(&self, day: i32) -> f32 {
        self.weight * 0.5f32.powf((day - self.day).max(0) as f32 / (30.0 * YEAR as f32))
    }
}
impl Omen {
    // what can be seen of it: never when, and never how likely
    pub fn sign(&self) -> &'static str {
        match self.cause {
            Cause::Age => "is tired in the mornings, and the stairs have become long",
            Cause::Heart => "has a pain in the chest that comes and goes",
            Cause::Fever | Cause::Infancy => "is hot and shivers",
            Cause::Plague => "has what goes round, and it is getting worse",
            Cause::Hunger => "has not had enough to eat for weeks",
            Cause::Childbirth => "does not get up after the birth",
            Cause::Drowned => "has been out on the water in a boat that leaks",
            Cause::Fire => "smells smoke in the house",
            Cause::Flood => "sees the river stand higher every day",
            Cause::Killed => "is followed in the street",
            Cause::Accident | Cause::None => "works where something is about to give way",
        }
    }
}
