// How I live: what whoever is played goes on doing by themselves while time passes, so that nobody has to live every day to stay who they are. It fills
// itself in from what they did on the days they lived, and can be set by hand. What comes of it are acts like all others, and they stand with them in the
// saved game. The years go on only with what has been begun: nobody is married, moved, taken on or sold up by a habit, and nobody begins with
// anything against the law who has not said so.
use super::line::Line;
use super::*;
use crate::people::doings::cards::{ways, From};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Money { #[default] Purse, Houses, Business }
pub const MONEYS: [Money; 3] = [Money::Purse, Money::Houses, Money::Business];
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Habits {
    pub evenings: [u32; 2], // with whom. NONE: at home
    pub money: Money,       // what is left over
    pub side: u32,          // one of the ways to money (cards::key), 0: none
    pub often: bool,        // whenever there is something, not only now and then
}
impl Default for Habits {
    fn default() -> Habits {
        Habits { evenings: [NONE; 2], money: Money::Purse, side: 0, often: false }
    }
}
const EVENINGS: i32 = 28; // days from one act for them to the next

impl Line {
    pub fn habits(&self, p: u32, day: i32) -> Habits {
        if let Some(h) = self.habits.iter().find(|h| h.0 == p) {
            return h.1;
        }
        let mut h = Habits::default();
        let mut met: Vec<(usize, u32)> = vec![];
        for a in self.acts.iter().rev().take_while(|a| a.day > day - YEAR).filter(|a| a.who == p) {
            match a.what {
                What::Meets(q) => match met.iter_mut().find(|m| m.1 == q) { Some(m) => m.0 += 1, None => met.push((1, q)) },
                What::Puts(..) if h.money == Money::Purse => h.money = Money::Business,
                What::Buys(_) => h.money = Money::Houses,
                _ => {}
            }
        }
        met.retain(|m| m.0 >= 2);
        met.sort_by_key(|m| (std::cmp::Reverse(m.0), m.1));
        met.iter().zip(&mut h.evenings).for_each(|(m, e)| *e = m.1);
        h
    }
    pub fn lives_so(&mut self, p: u32, h: Habits) {
        self.habits.retain(|x| x.0 != p);
        self.habits.push((p, h));
    }
    // Time passes for them from that morning on: what they will do until New Year if nothing comes between. `was`: the last one
    pub(super) fn goes_by(&mut self, was: &Sim, p: u32, from: i32) {
        self.stays(p, from);
        let h = self.habits(p, from);
        for a in was.by_habit(p, h, from, was.now() + 2 * YEAR) {
            self.does(a);
            self.own.push(a);
        }
    }
    // and something has: from that morning on they do nothing by themselves any more
    pub fn stays(&mut self, p: u32, from: i32) {
        // (what they did today by hand stays done)
        let own = std::mem::take(&mut self.own);
        self.acts.retain(|a| a.who != p || a.day < from || a.day == from && !own.contains(a));
        self.own = own.into_iter().filter(|a| a.who != p).collect();
    }
}
impl Sim<'_> {
    // `self` is as of the last New Year: whatever does not fit any more by then is refused, like everything else
    pub(super) fn by_habit(&self, p: u32, h: Habits, from: i32, to: i32) -> Vec<Act> {
        use What::*;
        if p as usize >= self.all.len() {
            return vec![]; // (they came this year, or were born in it)
        }
        let mut d = self.dice(0xab17, self.key(p), from);
        let mut o = vec![];
        let mut on = |day: i32, what: What| if day < to { o.push(Act::new(day, p, what)) };
        let (q, place) = (&self.all[p as usize], self.place(p));
        for (i, k) in h.evenings.iter().enumerate().filter(|k| *k.1 != NONE) {
            (0..YEAR / EVENINGS).for_each(|n| on(from + 6 + i as i32 * 9 + n * EVENINGS, Meets(*k)));
        }
        if q.purse > 0.3 {
            if let Some(x) = self.line.debts.iter().find(|x| x.who == p) { on(from + 8, Repays(x.to, q.purse * 0.5)) }
        }
        match h.money {
            Money::Purse => {}
            // the dearest one that leaves them something to live on
            Money::Houses => {
                if q.purse > 1.5 {
                    let best = (0..self.homes.len() as u32).filter(|h| { let x = &self.homes[*h as usize]; x.place == place && x.to == ALIVE && x.owner != p }).filter_map(|h| self.price_asked(h, p, from).ok().filter(|v| *v <= q.purse * 0.7).map(|v| (v, h))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                    if let Some((_, h)) = best { on(from + 40, Buys(h)) }
                }
            }
            Money::Business => if q.job != NONE && self.firms[q.job as usize].owner == p && q.purse > 1.0 { on(from + 40, Puts(q.job, (q.purse - 0.8) * 0.5)) },
        }
        if let Some(w) = ways().by(h.side) {
            let (gap, near) = (if h.often { 24 } else { 75 }, self.living.iter().copied().filter(|x| *x != p && self.place(*x) == place && self.age(*x, from) >= 18.0 && self.all[*x as usize].purse > 0.3).collect::<Vec<_>>());
            for k in 0..YEAR / gap {
                let day = from + 12 + k * gap + d.below(10) as i32;
                let left = self.stays_behind(p, w.key, day);
                if !w.victims() {
                    on(day, Does { way: w.key, stake: w.stake.0, went: ((d.f() + d.f()) * 127.0) as u8, left });
                } else if !near.is_empty() {
                    let x = near[d.below(near.len())];
                    let (of, there) = match (w.from, self.all[x as usize].job) {
                        (From::Work, _) if q.job != NONE => (Side::Firm(q.job), self.firms[q.job as usize].money),
                        (From::Firm, f) if f != NONE => (Side::Firm(f), self.firms[f as usize].money),
                        _ => (Side::Person(x), self.all[x as usize].purse),
                    };
                    on(day, Takes { way: w.key, of, much: (there * lerp(w.takes.0, w.takes.1, d.f())).min(w.most), left });
                }
            }
        }
        o
    }
    // with whom they could spend an evening: whoever likes them best
    pub(super) fn company(&self, p: u32) -> Vec<(u32, String)> {
        let place = self.place(p);
        let mut l: Vec<(f32, u32)> = self.living.iter().copied().filter(|q| *q != p && self.place(*q) == place && self.age(*q, self.now()) >= 18.0).filter_map(|q| self.lives.minds.get(q as usize).map(|m| (m.tie(p), q))).filter(|t| t.0 > 0.1).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        l.truncate(6);
        l.into_iter().map(|(_, q)| (q, self.called(q))).collect()
    }
    // and what they could do for money beside their work
    pub(super) fn sides(&self, p: u32) -> Vec<(u32, String)> {
        ways().all.iter().filter(|w| self.can_try(p, w)).map(|w| (w.key, w.way.clone())).collect()
    }
}
