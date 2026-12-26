// The ways to money that are not a job, on both sides of the law. Each is a card (cards.rs, worldsim/ways/, docs/WAYS.md): in which years there is such
// a thing, who comes upon it, what it needs, what it brings and from whom, and what it leaves behind that can be found. Everybody can take one, by
// chance and by how they stand, and whoever does goes on for as long as it pays. What was done to somebody becomes a case (cases.rs), and the law has
// its own means in every age (law.rs). All of it goes through the ledger: what one gains another has less, or those who buy have spent it, or it came
// from outside.
pub mod cards;
mod careers;
pub mod cases;
mod law;
use super::keep::keep;
use super::ledger::Where::{self, *};
use super::lives::{thing, JOY, SHAME};
use super::trades::TRADES;
use super::*;
use cards::{ways, From, Way};
use cases::Case;

const LEARNT: f32 = 0.92; // what they knew of it is worth so much less every year they do something else

// Who lives from one of them now, and since when. `with`: who else is in it. `made`: what it has brought them so far, less what it cost
#[derive(Clone)]
pub struct Going { pub who: u32, pub way: u32, pub since: i32, pub with: Vec<u32>, pub made: f32, pub last: f32, pub poor: u8 }
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Over { Enough, Poor, Caught, Gone }
// and who has done so once
#[derive(Clone)]
pub struct Been { pub who: u32, pub way: u32, pub from: i32, pub to: i32, pub made: f32, pub why: Over }
#[derive(Clone, Default)]
pub struct Doings {
    pub going: Vec<Going>,
    pub been: Vec<Been>,
    pub cases: Vec<Case>,
    next: u32,                        // the number of the next case
    knows: HashMap<(u32, u32), f32>,  // who, and of which kind of way: how well, 0..1
    records: HashMap<u32, i32>,       // who has been before a court and was found to have done it: until when that counts
    locks: HashMap<u32, (i32, i32)>,  // who is locked up: from which day until which
    doubt: HashMap<u32, f32>,         // what people think somebody could have done, 0..1
    pub tally: HashMap<(u32, u8), [f32; TOLD]>, // by way and decade
}
// what is counted of each way: years somebody lived from it, what it brought, years in which it brought less than nothing, who began, how many times
// it was done to somebody, and how many of those were before a court; whether it was the right one; years they got
const TOLD: usize = 9;
const YEARS_OF: usize = 0;
const MADE: usize = 1;
const POOR: usize = 2;
const BEGAN: usize = 3;
const TIMES: usize = 4;
const COURT: usize = 5;
const WRONG: usize = 6;
const LOCKED: usize = 7;
const BRIBED: usize = 8;
keep!(Going { who, way, since, with, made, last, poor });
super::keep::keep_one_of!(Over: Enough, Poor, Caught, Gone);
keep!(Been { who, way, from, to, made, why });
keep!(Doings { going, been, cases, next, knows, records, locks, doubt, tally });

// of `n` a year on average, how many it were
fn many(n: f32, d: &mut Dice) -> usize {
    n as usize + d.luck(n.fract()) as usize
}
impl Sim<'_> {
    pub(super) fn tells(&mut self, way: u32, what: usize, much: f32) {
        let dec = ((self.year - 1) / 10).min(30) as u8;
        self.doings.tally.entry((way, dec)).or_insert([0.0; TOLD])[what] += much;
    }
    fn there(&self, p: u32) -> bool {
        self.all[p as usize].died == ALIVE && (p as usize) < self.lives.minds.len() && self.since(p) < self.now()
    }
    // how well somebody knows such a thing, 0..1
    pub fn knack(&self, p: u32, w: &Way) -> f32 {
        self.doings.knows.get(&(p, cards::key(&w.kin))).copied().unwrap_or(0.0)
    }
    // (once by hand is less than a year of it)
    pub(in crate::people) fn learns_by_hand(&mut self, p: u32, w: &Way) {
        let v = self.doings.knows.entry((p, cards::key(&w.kin))).or_default();
        *v += (1.0 - *v) * w.learns * 0.25;
    }
    // whether they could begin with it now: the age, the money, the times
    pub fn can_try(&self, p: u32, w: &Way) -> bool {
        let day = self.now();
        w.there_in(self.year) && (w.age.0..w.age.1).contains(&self.age(p, day)) && self.all[p as usize].purse >= w.stake.0 * 1.1 && (w.from != From::Work || self.all[p as usize].job != NONE && self.firms[self.all[p as usize].job as usize].owner != p) && self.locked(p, day).is_none()
    }

    // The year of everybody who lives from one of the ways, wholly or beside their work. `folk`: who lives in each place
    pub(super) fn goes_ways(&mut self, folk: &[Vec<u32>]) {
        let (w, y, start) = (ways(), self.year, self.now());
        self.forgets();
        // ---- who begins with one
        let mut in_it: HashMap<u32, usize> = HashMap::new(); // who is in one already, and which
        let mut crowd: HashMap<(u32, u32), f32> = HashMap::new(); // how many there are of each in each place
        for g in &self.doings.going {
            let Some(i) = w.all.iter().position(|w| w.key == g.way) else { continue };
            g.with.iter().chain([&g.who]).for_each(|p| { in_it.insert(*p, i); });
            *crowd.entry((g.way, self.place(g.who))).or_default() += 1.0;
        }
        let there: Vec<(usize, &'static Way)> = w.all.iter().enumerate().filter(|c| c.1.there_in(y)).collect();
        let mut new = vec![];
        for p in self.living.iter().copied().filter(|p| self.there(*p) && !self.ours(*p) && !in_it.contains_key(p) && self.age(*p, start) >= 18.0) {
            let mut d = self.dice(0x3a75_0001, self.key(p), y);
            for (i, c) in &there {
                // (most of them are not even looked at: nothing makes it more than twenty times as likely)
                let u = d.f();
                if u > c.rate * 20.0 || !self.can_try(p, c) {
                    continue;
                }
                let ties = &self.lives.minds[p as usize].ties;
                let known = ties.iter().any(|t| t.1 > 0.1 && in_it.get(&t.0).is_some_and(|k| w.all[*k].kin == c.kin));
                let before = if c.law > 0 && self.has_record(p, start) { 3.0 } else { 1.0 };
                let full = crowd.get(&(c.key, self.place(p))).copied().unwrap_or(0.0) / (c.room * self.places[self.place(p) as usize].pop as f32 / 1000.0).max(0.5);
                let v = c.rate * self.times(&c.more, &self.on(p)) * if known { c.company } else { 1.0 } * before * (1.5 - full).clamp(0.0, 1.0) * (1.0 + 2.0 * self.knack(p, c));
                if u < v.min(0.5) {
                    new.push((p, *i));
                    break;
                }
            }
        }
        for (p, i) in new {
            if in_it.contains_key(&p) {
                continue;
            }
            let c = &w.all[i];
            let mut d = self.dice(0x3a75_0002, self.key(p), y);
            // those they take along: people they trust, who have something of the same in them
            let hands = (c.hands.0 + (c.hands.1 - c.hands.0 + 0.99) * d.f()) as usize;
            let with: Vec<u32> = self.lives.minds[p as usize].ties.iter().filter(|t| t.1 > 0.05 && !in_it.contains_key(&t.0) && self.there(t.0) && !self.ours(t.0) && (18.0..60.0).contains(&self.age(t.0, start)) && self.locked(t.0, start).is_none() && self.all[t.0 as usize].traits[2] > 11).map(|t| t.0).take(hands.saturating_sub(1)).collect();
            if with.len() + 1 < c.hands.0 as usize {
                continue;
            }
            // what has to be there before anything comes in
            if c.on_stake == (0.0, 0.0) {
                let much = c.stake.0 + (c.stake.1.min(self.all[p as usize].purse * 0.6) - c.stake.0).max(0.0) * d.f();
                self.pays(Purse(p), Shops, much);
                self.tells(c.key, MADE, -much);
            }
            with.iter().chain([&p]).for_each(|k| { in_it.insert(*k, i); });
            self.tells(c.key, BEGAN, 1.0);
            *crowd.entry((c.key, self.place(p))).or_default() += 1.0;
            self.doings.going.push(Going { who: p, way: c.key, since: start, with, made: 0.0, last: 0.0, poor: 0 });
        }
        // ---- and what their year is like
        for mut g in std::mem::take(&mut self.doings.going) {
            g.with.retain(|k| self.there(*k) && !self.ours(*k) && self.locked(*k, start).is_none());
            let over = match w.by(g.way) {
                Some(c) if self.there(g.who) && !self.ours(g.who) && c.there_in(y) && self.age(g.who, start) < c.age.1 + 8.0 && self.locked(g.who, start).is_none() && (c.from != From::Work || self.all[g.who as usize].job != NONE) => {
                    let full = crowd.get(&(g.way, self.place(g.who))).copied().unwrap_or(1.0);
                    self.lives_from(&mut g, c, full, folk)
                }
                _ => Some(Over::Gone),
            };
            match over {
                Some(why) => self.doings.been.push(Been { who: g.who, way: g.way, from: g.since, to: start + YEAR - 1, made: g.made, why }),
                None => self.doings.going.push(g),
            }
        }
        self.law(folk);
    }
    fn forgets(&mut self) {
        let (start, all) = (self.now(), &self.all);
        self.doings.doubt.retain(|p, v| { *v *= 0.75; *v > 0.05 && all[*p as usize].died == ALIVE });
        self.doings.knows.retain(|k, v| { *v *= LEARNT; *v > 0.03 && all[k.0 as usize].died == ALIVE });
        self.doings.records.retain(|p, until| *until > start && all[*p as usize].died == ALIVE);
        self.doings.locks.retain(|p, l| l.1 > start && all[*p as usize].died == ALIVE);
        self.doings.cases.retain(|c| c.day > start - 40 * YEAR);
    }
    // What a year of it brings, and whether they go on
    fn lives_from(&mut self, g: &mut Going, c: &'static Way, full: f32, folk: &[Vec<u32>]) -> Option<Over> {
        let (start, p) = (self.now(), g.who);
        let mut d = self.dice(0x3a75_0003, self.key(p) ^ g.way, self.year);
        let (place, knows) = (self.place(p), self.knack(p, c));
        let day = |d: &mut Dice| start + 1 + d.below(YEAR as usize - 2) as i32;
        let mut made = 0.0;
        if c.victims() {
            let n = many(lerp(c.often.0, c.often.1, d.f()) * (0.6 + 0.8 * knows), &mut d);
            for _ in 0..n {
                let day = day(&mut d);
                made += self.does(g, c, place, day, folk, &mut d);
            }
        } else {
            made += self.earns_by(g, c, place, full, &mut d);
        }
        g.made += made;
        g.last = made;
        self.tells(g.way, YEARS_OF, 1.0);
        self.tells(g.way, MADE, made);
        self.tells(g.way, POOR, (made <= 0.0) as u32 as f32);
        for k in g.with.iter().chain([&p]) {
            self.ledger.had(*k, if c.law > 0 { ledger::NOT_ALLOWED } else { ledger::ALLOWED }, made);
            let v = self.doings.knows.entry((*k, cards::key(&c.kin))).or_default();
            *v += (1.0 - *v) * c.learns;
        }
        // what they say of it later
        let (text, feel) = if made > 1.0 { (&c.good, JOY) } else if made < -0.4 { (&c.bad, SHAME) } else { return self.stops(g, c, made, &mut d) };
        if !text.is_empty() {
            self.mark(p, feel, thing("money"), 0.35, start + YEAR - 2, NONE, text, NONE);
        }
        self.stops(g, c, made, &mut d)
    }
    fn stops(&self, g: &mut Going, c: &Way, made: f32, d: &mut Dice) -> Option<Over> {
        let q = &self.all[g.who as usize];
        g.poor = if made < 0.08 { g.poor + 1 } else { 0 };
        if g.poor >= 2 || made < -0.3 && d.luck(0.6) {
            return Some(Over::Poor);
        }
        let bold = q.traits[0] as f32 / 31.0;
        (q.purse > c.enough * (0.5 + bold) && d.luck(0.6) || !d.luck(c.stays)).then_some(Over::Enough)
    }
    // Once, to somebody. What it brought
    fn does(&mut self, g: &Going, c: &'static Way, place: u32, day: i32, folk: &[Vec<u32>], d: &mut Dice) -> f32 {
        let p = g.who;
        let Some((of, who)) = self.whom(g, c, place, folk, d) else { return 0.0 };
        let there = match of { Purse(v) => self.all[v as usize].purse, Till(f) => self.firms[f as usize].money, _ => 0.0 };
        let much = (there * lerp(c.takes.0, c.takes.1, d.f())).min(c.most * (0.5 + d.f() * 0.5)) * (0.6 + 0.4 * self.knack(p, c));
        if much < 0.002 {
            return 0.0;
        }
        // what was a thing is worth less to whoever buys it
        let gone = self.pays(of, Shops, much);
        let got = gone * c.sells;
        let n = (g.with.len() + 1) as f32;
        g.with.iter().chain([&p]).for_each(|k| { self.pays(Shops, Purse(*k), got / n); });
        if !c.says.is_empty() {
            for v in who {
                self.mark(v, c.feels.0, c.feels.2, c.feels.1 * (0.7 + 0.6 * d.f()), day, NONE, &c.says, NONE);
            }
        }
        self.tells(c.key, TIMES, 1.0);
        let left = self.leaves_behind(p, c, d);
        self.case_of(c.key, p, &g.with, of, gone, left, day);
        got / n
    }
    // what can be found of it afterwards, a bit for each of PIECES. Who knows more leaves less
    pub(in crate::people) fn leaves_behind(&self, p: u32, c: &Way, d: &mut Dice) -> u16 {
        let on = self.on(p);
        let less = 1.25 - 0.6 * self.knack(p, c);
        c.leaves.iter().map(|l| ((d.f() < l.p * less * self.times(&l.more, &on)) as u16) << l.piece).fold(0, |a, b| a | b)
    }
    // Whose money it is this time, and who has to live with it. They look at some and take the one who has most and is easiest to come by
    fn whom(&self, g: &Going, c: &Way, place: u32, folk: &[Vec<u32>], d: &mut Dice) -> Option<(Where, Vec<u32>)> {
        let mine = |k: u32| k == g.who || g.with.contains(&k) || self.all[k as usize].home == self.all[g.who as usize].home || self.kin(k, g.who);
        match c.from {
            From::Work => {
                let f = self.all[g.who as usize].job;
                let f = (f != NONE && self.firms[f as usize].to == ALIVE).then_some(f)?;
                let boss = self.firms[f as usize].owner;
                Some((Till(f), if boss == NONE { vec![] } else { vec![boss] }))
            }
            From::Firm => {
                let l = self.lives.here.get(place as usize)?;
                let mut best = (0.0, NONE);
                for _ in 0..6.min(l.len()) {
                    let f = l[d.below(l.len())];
                    let x = &self.firms[f as usize];
                    if x.to != ALIVE || x.owner == NONE || TRADES[x.kind as usize].public || mine(x.owner) || !self.there(x.owner) || x.money < 0.1 {
                        continue;
                    }
                    let v = (x.money.min(8.0) + 0.5) * self.times(&c.picks, &self.on(x.owner)) * (0.4 + d.f());
                    if v > best.0 { best = (v, f) }
                }
                (best.1 != NONE).then(|| (Till(best.1), vec![self.firms[best.1 as usize].owner]))
            }
            _ => {
                let l = folk.get(place as usize).filter(|l| !l.is_empty())?;
                let mut best = (0.0, NONE);
                for _ in 0..8 {
                    let k = l[self.from_row(l, d)];
                    if !self.there(k) || mine(k) || self.age(k, self.now()) < 18.0 || self.locked(k, self.now()).is_some() {
                        continue;
                    }
                    let v = (self.all[k as usize].purse.min(12.0) + 0.05) * self.times(&c.picks, &self.on(k)) * (0.4 + d.f());
                    if v > best.0 { best = (v, k) }
                }
                let k = (best.1 != NONE).then_some(best.1)?;
                // (a home: all the grown-ups who live in it)
                let who = if c.from == From::Home { self.homes[self.all[k as usize].home as usize].who.iter().copied().filter(|k| self.age(*k, self.now()) >= 18.0).collect() } else { vec![k] };
                Some((Purse(k), who))
            }
        }
    }
    // A year of what nobody in particular has to pay for: those who buy, the place, the rest of the country
    fn earns_by(&mut self, g: &Going, c: &'static Way, place: u32, full: f32, d: &mut Dice) -> f32 {
        let p = g.who;
        let (from, pop) = (match c.from { From::Chest => Chest(place), From::Abroad => Outside, _ => Shops }, self.places[place as usize].pop as f32);
        let share = (c.room * pop / 1000.0 / full.max(1.0)).min(1.0);
        let n = (g.with.len() + 1) as f32;
        let good = 0.55 + 0.45 * self.knack(p, c);
        let works = c.works >= 1.0 || self.dice(0x3a75_0004, self.key(p) ^ g.way, g.since).luck(c.works);
        let mut much = lerp(c.earns.0, c.earns.1, d.f() * d.f().max(0.3)) * good * share * works as u32 as f32;
        if from == Chest(place) {
            much = much.min(self.places[place as usize].chest * 0.2);
        }
        let mut made = self.pays(from, Purse(p), much) / n;
        for k in g.with.clone() {
            self.pays(Purse(p), Purse(k), made);
        }
        // what was put into it, and comes back as more or as less
        if c.on_stake != (0.0, 0.0) {
            let put = (self.all[p as usize].purse * lerp(0.2, 0.6, self.all[p as usize].traits[0] as f32 / 31.0)).min(c.stake.1);
            let swing = (d.f() + d.f() + d.f() - 1.5) / 0.75; // -2..2, mostly near 0
            let r = (c.on_stake.0 * (0.6 + 0.8 * self.knack(p, c)) + c.on_stake.1 * swing).max(-1.0);
            made += if r > 0.0 { self.pays(Outside, Purse(p), put * r) } else { -self.pays(Purse(p), Outside, -put * r) };
        }
        if d.luck(c.loses * (1.3 - 0.6 * self.knack(p, c))) {
            made -= self.pays(Purse(p), Shops, c.stake.1.max(0.3).min(self.all[p as usize].purse * 0.8) * c.lost);
        }
        if c.dues > 0.0 {
            // what the place should have had of it
            self.pays(Chest(place), Shops, much * c.dues);
        }
        if c.law > 0 {
            let day = self.now() + 1 + d.below(YEAR as usize - 2) as i32;
            self.tells(c.key, TIMES, 1.0);
            let left = self.leaves_behind(p, c, d);
            if left != 0 {
                self.case_of(c.key, p, &g.with, Chest(place), much * c.dues, left, day);
            }
        }
        made
    }
    pub(super) fn ways_report(&self) -> String {
        let (w, m) = (ways(), &self.doings);
        let mut o = format!("{} people live from one of the ways, {} have; {} cases, {} locked up\n", m.going.len(), m.been.len(), m.cases.len(), m.locks.len());
        for c in &w.all {
            for (a, b) in [(1, 16), (16, 23), (23, 30)] {
                let t = m.tally.iter().filter(|t| t.0.0 == c.key && (a..b).contains(&(t.0.1 as i32))).fold([0.0f32; TOLD], |s, t| std::array::from_fn(|i| s[i] + t.1[i]));
                if t[BEGAN] > 0.0 {
                    let years = t[YEARS_OF].max(1.0);
                    o += &format!("  WAY {:<22} {}-{}: {:.0} began, {:.0} years, {:.2} a year, {:.0} % of the years for nothing; {:.0} times, {:.0} before a court, {:.0} of them the wrong one, {:.0} years locked up, {:.0} bribes\n", c.way, (a * 10 + FIRST).max(FIRST), b * 10 + FIRST - 1, t[BEGAN], t[YEARS_OF], t[MADE] / years, t[POOR] / years * 100.0, t[TIMES], t[COURT], t[WRONG], t[LOCKED], t[BRIBED]);
                }
            }
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::cards::{key, From};
    use super::cases::Ends;
    use super::*;
    fn world(f: impl Fn(&mut Sim)) {
        let Ok(w) = std::env::var("WORLD") else { return };
        let library = std::env::var("LIBRARY").unwrap_or("../library".into());
        let Some(l) = living::Living::read(Path::new(&w), Path::new(&library)) else { return println!("SKIPPED: no living.bin") };
        let land = Land::read(Path::new(&w), Path::new(&library)).unwrap();
        f(&mut Sim::again(&land, &l.kept).unwrap());
    }
    fn folk(s: &Sim) -> Vec<Vec<u32>> {
        let mut l = vec![vec![]; s.places.len()];
        s.living.iter().for_each(|p| l[s.place(*p) as usize].push(*p));
        l.iter_mut().for_each(|l: &mut Vec<u32>| l.sort_by_cached_key(|p| (s.stands(*p), *p)));
        l
    }
    // WORLD=<its folder>
    #[test]
    fn what_one_gains_another_has_less() {
        world(|s| {
            println!("{}", s.ways_report());
            s.year += 1;
            let (l, before) = (folk(s), s.money());
            let c = ways().by(key("burglary")).unwrap();
            let homes: Vec<u32> = s.living.iter().copied().filter(|p| s.there(*p) && s.age(*p, s.now()) > 20.0).step_by(7).take(400).collect();
            let mut times = 0;
            for p in homes {
                let g = Going { who: p, way: c.key, since: s.now(), with: vec![], made: 0.0, last: 0.0, poor: 0 };
                let (was, had): (Vec<f32>, f32) = (s.all.iter().map(|q| q.purse).collect(), s.all[p as usize].purse);
                let (n, day) = (s.doings.cases.len(), s.now() + 10);
                let made = s.does(&g, c, s.place(p), day, &l, &mut Dice::new(9, p as u64));
                let less: Vec<(u32, f32)> = (0..s.all.len()).filter(|k| *k != p as usize && s.all[*k].purse != was[*k]).map(|k| (k as u32, was[k] - s.all[k].purse)).collect();
                if made == 0.0 {
                    assert!(less.is_empty());
                    continue;
                }
                times += 1;
                let x = s.doings.cases[n].clone();
                assert!(less.len() == 1 && x.of == Where::Purse(less[0].0) && (less[0].1 - x.much).abs() < 0.01 && s.age(less[0].0, day) >= 18.0);
                assert!((s.all[p as usize].purse - had - made).abs() < 0.01 && made < x.much);
            }
            assert!(times > 200, "{times}");
            assert!((s.money() - before).abs() < 0.5, "{} came out of nothing", s.money() - before);
        });
    }
    #[test]
    fn whoever_was_seen_is_asked_sooner() {
        world(|s| {
            s.year += 1;
            let (l, start) = (folk(s), s.now());
            s.doings.cases.clear();
            // people nobody has anything against, each once: a face, a stranger, nothing at all
            let some: Vec<u32> = s.living.iter().copied().filter(|p| s.there(*p) && (20.0..60.0).contains(&s.age(*p, start)) && s.thought_of(*p, s.place(*p)) == 0.0).step_by(5).take(900).collect();
            let way = key("burglary");
            for (i, p) in some.iter().enumerate() {
                let of = some[(i + 1) % some.len()];
                s.case(way, *p, Where::Purse(of), 0.01, NONE, [1, 2, 0][i % 3], start + 1);
            }
            for _ in 0..3 {
                s.law(&l);
                s.year += 1;
            }
            let mut held = [0; 3];
            for (i, c) in s.doings.cases.iter().enumerate() {
                held[i % 3] += (c.held == c.by) as u32;
                assert!(c.held == NONE || s.age(c.held, c.to) >= 18.0);
            }
            let wrong = s.doings.cases.iter().filter(|c| c.held != NONE && c.held != c.by).count();
            println!("of 300 each: seen {}, a stranger {}, nothing {}; the wrong one {wrong} times", held[0], held[1], held[2]);
            assert!(held[0] > held[1] * 2 && held[2] == 0 && wrong as u32 <= (held[0] + held[1]) / 4);
            // who is locked up has no work, and nobody is for ever
            for c in s.doings.cases.iter().filter(|c| c.held != NONE) {
                if let Ends::Locked(until) = c.ends {
                    assert!(s.all[c.held as usize].job == NONE && until > c.to && until < c.to + 40 * YEAR);
                }
            }
        });
    }
    #[test]
    fn nobody_who_is_a_child_is_in_it() {
        world(|s| {
            let c = &s.doings;
            for g in &c.going {
                assert!(g.with.iter().chain([&g.who]).all(|p| s.age(*p, g.since) >= 18.0));
            }
            for c in &c.cases {
                assert!(s.age(c.by, c.day) >= 18.0 && (c.held == NONE || s.age(c.held, c.to) >= 18.0));
                if let (Where::Purse(v), Some(w)) = (c.of, ways().by(c.way)) {
                    assert!(s.age(v, c.day) >= 17.9 && matches!(w.from, From::Home | From::Person));
                }
            }
            assert!(c.locks.iter().all(|(p, l)| s.all[*p as usize].died != ALIVE || s.all[*p as usize].job == NONE || l.1 < s.now() + YEAR));
        });
    }
}
