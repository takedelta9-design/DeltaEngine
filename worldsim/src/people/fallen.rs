// Somebody is killed from outside: by the player. When that is known the whole year has been worked out already, with them in
// it, and what has been of it must not change any more. So it is worked out once more, just the same, up to the day of their death. That day begins
// with taking back what they would still have done: their wedding, their children, a business of their own, moving house, a new job, what somebody was
// to remember of them. Then they die like anybody else, and what follows, follows (lives.rs): who inherits, who takes over, who mourns.
// Whoever marries somebody who is played, or is played from some day on (lineage/), lives on, but by what the player decides: from them, too, is taken
// back what they would have decided themselves.
use super::homes::{Deal, Got};
use super::jobs::Cards;
use super::lives::{thing, Call, Happening};
use super::work::{End as Ended, Why};
use super::ledger::Where;
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fall {
    pub day: i32,
    pub who: u32, // their number in the book
    pub how: By,
    pub late: bool, // so late in the day that what was to be on it has been
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum By { Stranger }
// how somebody dies whose death was not to be when the year was worked out. `what`: what happened to them and what it had to do with, if that is known
#[derive(Clone)]
pub(super) struct Dying { pub who: u32, pub day: i32, pub late: bool, pub cause: Cause, pub what: Option<(u32, usize)>, pub text: &'static str, pub by: u32 }
impl Dying {
    fn of(f: &Fall) -> Dying {
        match f.how { By::Stranger => Dying { who: f.who, day: f.day, late: f.late, cause: Cause::Killed, what: None, text: "at the hands of a stranger", by: NONE } }
    }
    pub(super) fn cut(&self) -> i32 {
        self.day + self.late as i32
    }
}
pub(super) const NEVER: i32 = i32::MAX / 2; // who was to be born on some day, and now will not be. ALIVE is another day
// how much there was of everything when the year began, and who lived where
#[derive(Clone, Default)]
pub(super) struct Fresh { all: usize, pub(super) events: usize, past: usize, spells: usize, deals: usize, news: usize, cases: usize, homes: Vec<u32> }

impl Sim<'_> {
    // at the beginning of a year: is there anything to be taken back later in it?
    pub(super) fn remembers(&mut self) {
        let (start, played) = (self.now(), self.year_begins());
        let l = &mut self.lives;
        l.fallen = l.falls.iter().filter(|f| (start..start + YEAR).contains(&f.day)).map(Dying::of).collect();
        l.fallen.sort_by_key(|f| std::cmp::Reverse((f.cut(), f.day))); // (the last one is the next one)
        if played || !l.fallen.is_empty() {
            l.fresh = Fresh { all: self.all.len(), events: self.events.len(), past: l.past.len(), spells: self.spells.len(), deals: self.deals.len(), news: self.news.len(), cases: self.cases.len(), homes: self.all.iter().map(|p| p.home).collect() };
        }
    }
    // All who fall on one day, before anything of it happens. `calls`: what is still to come this year; `out`: what comes of this
    pub(super) fn fall(&mut self, c: &'static Cards, l: &[Dying], calls: &mut [Call], out: &mut Vec<Call>) {
        let day = l[0].day;
        let l: Vec<&Dying> = l.iter().filter(|f| self.all.get(f.who as usize).is_some_and(|q| q.born < day && q.died >= day)).collect();
        if l.is_empty() {
            return;
        }
        // (whoever has died this year until now is mourned first: with so many more to mourn they could be forgotten)
        self.mourn();
        self.lives.falling = l.iter().map(|f| f.who).collect();
        self.taken_back(c, day, l.iter().map(|f| (f.who, f.cut())).collect(), &HashSet::new(), calls, &mut |s| {
            for f in &l {
                let (home, was) = (s.all[f.who as usize].home, s.all[f.who as usize].died);
                if was == ALIVE {
                    s.die(f.who, day, f.cause);
                } else {
                    s.sooner(f.who, home, was, day, f.cause);
                }
                let place = s.homes[home as usize].place;
                let (id, of) = match f.what {
                    Some(w) => w,
                    None if f.text.is_empty() => continue, // of what one dies of
                    None => {
                        let text = s.lives.text(f.text);
                        (s.lives.write(Happening { day, who: f.who, by: f.by, and: NONE, text, place, because: NONE, card: NONE }), thing("stranger"))
                    }
                };
                s.lives.died_of(f.who, id, of);
            }
            s.lives.falling.clear();
        });
        for f in &l {
            self.death(c, f.who, day, self.lives.how.get(&f.who).copied().unwrap_or(NONE), 0, out);
        }
    }
    // What was to come of them does not. `cut`: from which day on, for each of them; `lives`: who of them lives on, and only decides anew;
    // `dying`: what happens to the others then
    #[allow(clippy::type_complexity)]
    pub(super) fn taken_back(&mut self, c: &'static Cards, day: i32, mut cut: HashMap<u32, i32>, lives: &HashSet<u32>, calls: &mut [Call], dying: &mut dyn FnMut(&mut Self)) {
        let Some(first) = cut.values().min().copied() else { return };
        let fresh = std::mem::take(&mut self.lives.fresh);
        // ---- children who would have been born to them
        let never: Vec<u32> = (fresh.all..self.all.len()).filter(|k| {
            let q = &self.all[*k];
            q.mother != NONE && (cut.get(&q.mother).is_some_and(|c| q.born >= *c && !lives.contains(&q.mother)) || (cut.contains_key(&q.father) || cut.contains_key(&q.mother)) && q.born > day + 280)
        }).map(|k| k as u32).collect();
        never.iter().for_each(|k| { cut.insert(*k, i32::MIN); });
        let gone = |p: u32, d: i32| p != NONE && cut.get(&p).is_some_and(|c| d >= *c);
        let lost = |p: u32, d: i32| gone(p, d) && !lives.contains(&p);
        self.unborn(&never);

        // ---- weddings, and moving house. `off`: on which day nobody goes to live where
        let mut off: HashSet<(i32, u32)> = self.went.iter().filter(|w| gone(w.1, w.0) && !never.contains(&w.1)).map(|w| (w.0, w.2)).collect();
        let mut unwed: HashSet<(u32, u32)> = HashSet::new();
        for k in fresh.events..self.events.len() {
            let (d, a, b) = (self.events[k].day, self.events[k].a, self.events[k].b);
            if self.events[k].kind != Kind::Wed || !gone(a, d) && !gone(b, d) {
                continue;
            }
            for (p, q) in [(a, b), (b, a)] {
                if self.all[p as usize].partner == q || self.all[p as usize].last == q {
                    (self.all[p as usize].partner, self.all[p as usize].last) = (NONE, NONE);
                }
                if lost(p, d) {
                    self.lives.promised.insert(p, q);
                }
                unwed.insert((p, q));
            }
            off.extend(self.went.iter().filter(|w| w.0 == d && (w.1 == a || w.1 == b)).map(|w| (w.0, w.2)));
        }
        let called_off = self.stay(&off, &lost, &fresh, first);
        // a child they would have taken in: whoever else is at home does, or it goes to somebody else (below)
        let mut later: Vec<(u32, i32)> = vec![];
        for k in fresh.events..self.events.len() {
            let (d, a, b) = (self.events[k].day, self.events[k].a, self.events[k].b);
            if self.events[k].kind == Kind::Taken && lost(b, d) && !lost(a, d) {
                match self.grown_at(self.all[a as usize].home, d, &lost) {
                    Some(p) => self.events[k].b = p,
                    None => later.push((a, d)),
                }
            }
        }
        let seen = self.lives.seen;
        let mut k = 0;
        self.events.retain(|e| {
            k += 1;
            let keep = k <= fresh.events || !(lost(e.a, e.day) || e.kind == Kind::Wed && (gone(e.a, e.day) || gone(e.b, e.day)) || e.kind == Kind::Move && called_off.contains(&(e.a, e.day)));
            self.lives.seen -= (!keep && k <= seen) as usize;
            keep
        });

        // ---- work
        self.no_work(&gone, lives, &fresh, day);
        // ---- sickness: whoever would have caught it from them has it from whom they had it
        let mut from: HashMap<u32, u32> = HashMap::new();
        for k in fresh.cases..self.cases.len() {
            let x = &mut self.cases[k];
            let s = &mut self.strains[x.strain as usize];
            if lost(x.who, x.day) {
                from.insert(x.who, x.by);
                x.day = NEVER;
                s.cases = s.cases.saturating_sub(1);
            } else if lost(x.by, x.day) {
                x.by = from.get(&x.by).copied().unwrap_or(NONE);
            }
            if x.dies && cut.contains_key(&x.who) && !lives.contains(&x.who) && x.ends >= first {
                x.dies = false;
                s.dead = s.dead.saturating_sub(1);
            }
        }
        for s in 0..self.strains.len() {
            if from.contains_key(&self.strains[s].first) {
                if let Some(x) = self.cases[fresh.cases..].iter().filter(|x| x.strain as usize == s && x.day != NEVER).min_by_key(|x| x.day) {
                    self.strains[s].first = x.who;
                }
            }
        }
        self.active.retain(|k| self.cases[*k as usize].day != NEVER);
        // ---- what somebody was to remember of it, what was to be in the news, and what else was to come of it
        let mut whom: HashSet<u32> = HashSet::new();
        let married = self.lives.text("married {by}");
        let void: HashSet<u32> = (fresh.past..self.lives.past.len()).filter(|k| { let h = &self.lives.past[*k]; [h.who, h.by, h.and].into_iter().any(|p| lost(p, h.day)) || h.text == married && h.day >= first && unwed.contains(&(h.who, h.by)) }).map(|k| k as u32).collect();
        for h in &void {
            let h = &mut self.lives.past[*h as usize];
            whom.insert(std::mem::replace(&mut h.who, NONE));
            h.because = NONE;
        }
        self.lives.past[fresh.past..].iter_mut().filter(|h| void.contains(&h.because)).for_each(|h| h.because = NONE);
        for p in whom.into_iter().filter(|p| *p != NONE) {
            self.lives.minds[p as usize].mem.retain(|m| !void.contains(&m.what));
        }
        let mut k = 0;
        self.news.retain(|n| { k += 1; k <= fresh.news || !gone(n.who, n.day) });
        for x in calls.iter_mut().filter(|x| x.day >= first) {
            let o = x.on;
            if [o.person, o.other, o.who, o.worker].into_iter().any(|p| lost(p, x.day)) || called_off.contains(&(o.person, x.day)) || !lives.is_empty() && x.is_of(c, "wedding") && unwed.contains(&(o.person, o.other)) || self.firms.get(o.firm as usize).is_some_and(|f| f.from == NEVER) {
                x.drop();
            }
        }
        self.lives.later.retain(|x| !lost(x.on.person, i32::MAX) && !lost(x.on.other, i32::MAX));

        // ---- and now they die
        dying(self);
        for (k, d) in later {
            // (whoever lived there has just been looked after, on the day they came)
            let q = &self.all[k as usize];
            if q.died == ALIVE && self.grown_at(q.home, d, &lost).is_none() {
                if let Some(by) = self.guardian(k, d) {
                    let to = self.all[by as usize].home;
                    self.enter(k, to, d);
                    let at = self.homes[to as usize].place;
                    self.tell(d, Kind::Taken, k, by, at);
                }
            }
        }
        self.not_bought(&cut, lives, &fresh);
        cut.retain(|p, _| !lives.contains(p));
        self.left_behind(&cut, &fresh, day, &off);
        self.passes_on(day);
        self.lives.fresh = fresh;
    }
    // they are not to be found anywhere, on any day
    fn unborn(&mut self, never: &[u32]) {
        for k in never {
            let q = &self.all[*k as usize];
            let (home, parents) = (q.home, [q.mother, q.father]);
            parents.iter().filter(|m| **m != NONE).for_each(|m| self.all[*m as usize].kids.retain(|x| x != k));
            self.homes[home as usize].who.retain(|x| x != k);
            let q = &mut self.all[*k as usize];
            (q.mother, q.father, q.partner, q.home, q.born, q.died, q.cause) = (NONE, NONE, NONE, NONE, NEVER, NEVER, Cause::None);
        }
        if !never.is_empty() {
            self.living.retain(|p| !never.contains(p));
            self.went.retain(|w| !never.contains(&w.1));
        }
    }
    // somebody of age who lives there, and does on that day
    fn grown_at(&self, home: u32, day: i32, gone: &dyn Fn(u32, i32) -> bool) -> Option<u32> {
        self.homes[home as usize].who.iter().copied().find(|p| self.all[*p as usize].died == ALIVE && !gone(*p, i32::MAX) && self.age(*p, day) >= 18.0)
    }
    // where somebody lived on the morning of a day of this year
    fn lived(&self, p: u32, day: i32, fresh: &Fresh) -> u32 {
        self.went.iter().rev().find(|w| w.1 == p && w.0 < day).map_or_else(|| fresh.homes.get(p as usize).copied().unwrap_or(NONE), |w| w.2)
    }
    // Nobody moves on these days to these homes: everybody stays where they are. If somebody else has their old home by then, they go all the same, and
    // only who has died does not. Who has called it off, and on which day
    fn stay(&mut self, off: &HashSet<(i32, u32)>, gone: &dyn Fn(u32, i32) -> bool, fresh: &Fresh, first: i32) -> HashSet<(u32, i32)> {
        let (kept, taken): (Vec<_>, Vec<_>) = std::mem::take(&mut self.went).into_iter().partition(|w| !off.contains(&(w.0, w.2)));
        self.went = kept;
        let mut who: Vec<u32> = taken.iter().map(|w| w.1).collect();
        who.sort();
        who.dedup();
        // to where each of them comes back
        let back: Vec<(u32, u32)> = who.iter().map(|p| (*p, self.lived(*p, i32::MAX, fresh))).collect();
        let free = back.iter().filter(|b| !gone(b.0, i32::MAX) && self.all[b.0 as usize].died == ALIVE).all(|(_, h)| {
            *h != NONE && self.homes[*h as usize].to == ALIVE && {
                let there = &self.homes[*h as usize].who;
                there.is_empty() || there.iter().any(|x| self.lived(*x, first, fresh) == *h || who.contains(x))
            }
        });
        let mut o: HashSet<(u32, i32)> = taken.iter().map(|w| (w.1, w.0)).collect();
        if !free {
            let stays = taken.iter().filter(|w| !gone(w.1, w.0)).copied().collect::<Vec<_>>();
            self.went.extend(&stays);
            stays.iter().for_each(|w| { o.remove(&(w.1, w.0)); });
        }
        for (p, h) in back {
            let dead = gone(p, i32::MAX);
            if !free && !dead || h == NONE || self.all[p as usize].home == h {
                continue;
            }
            let alive = self.all[p as usize].died == ALIVE;
            if alive {
                self.leave(p, first);
            }
            self.all[p as usize].home = h;
            if alive {
                self.homes[h as usize].who.push(p);
                let place = self.homes[h as usize].place as usize;
                self.estate.vacant[place].retain(|x| *x != h);
            }
            if !dead {
                let day = taken.iter().filter(|w| w.1 == p).map(|w| w.0).min().unwrap();
                self.same_work(p, day, fresh);
            }
        }
        o
    }
    // whoever does not move after all keeps the work they had, or has none of the kind they would have found over there
    fn same_work(&mut self, p: u32, day: i32, fresh: &Fresh) {
        let (at, reach) = (self.places[self.place(p) as usize].at, self.reach());
        for k in fresh.spells..self.spells.len() {
            let x = &self.spells[k];
            if x.who == p && x.from >= day && far(self.places[self.firms[x.firm as usize].place as usize].at, at) > reach {
                self.no_spell(k);
            }
        }
        let Some(k) = self.spells.iter().rposition(|x| x.who == p && x.why == Why::Moved && x.to >= day) else { return };
        let f = self.spells[k].firm;
        if self.all[p as usize].job == NONE && self.firms[f as usize].to == ALIVE && !self.spells[k].boss {
            (self.spells[k].to, self.spells[k].why) = (ALIVE, Why::Still);
            (self.all[p as usize].job, self.all[p as usize].spell) = (f, k as u32);
            self.firms[f as usize].staff.push(p);
        }
    }
    // a time at a business that never begins
    pub(super) fn no_spell(&mut self, k: usize) {
        let (p, f) = (self.spells[k].who, self.spells[k].firm);
        if self.all[p as usize].job == f && self.all[p as usize].spell == k as u32 {
            self.all[p as usize].job = NONE;
            let g = &mut self.firms[f as usize];
            g.staff.retain(|x| *x != p);
            if g.owner == p {
                g.owner = NONE;
            }
        }
        (self.spells[k].who, self.spells[k].firm) = (NONE, NONE);
    }
    fn no_work(&mut self, gone: &dyn Fn(u32, i32) -> bool, lives: &HashSet<u32>, fresh: &Fresh, day: i32) {
        // a business they would have opened is not opened, and nobody works there
        let shut: HashSet<u32> = (0..self.firms.len() as u32).filter(|f| { let f = &self.firms[*f as usize]; f.from >= day && f.from < NEVER && gone(f.founder, f.from) }).collect();
        for k in fresh.spells..self.spells.len() {
            let x = &self.spells[k];
            // (an apprentice who has learnt long enough goes on where they are)
            let same = |x: &Spell| lives.contains(&x.who) && self.spells[..k].iter().rev().find(|y| y.who == x.who).is_some_and(|y| y.firm == x.firm && y.why == Why::Grew);
            if x.who != NONE && (gone(x.who, x.from) && !same(x) || shut.contains(&x.firm)) {
                let (p, f, from) = (x.who, x.firm, x.from);
                let led = self.firms[f as usize].owner == p;
                self.no_spell(k);
                if led && !shut.contains(&f) {
                    self.left.push((f, p, from)); // somebody else has to take over then
                }
            }
        }
        for f in &shut {
            let g = &mut self.firms[*f as usize];
            let was = g.from;
            (g.from, g.to, g.owner) = (NEVER, NEVER, NONE);
            let (place, plot, founder) = (g.place, g.plot, g.founder);
            // (what they had put into it they still have)
            let (till, own) = (std::mem::take(&mut g.money), self.line.stakes.iter().find(|x| x.0 == *f).map_or(0.0, |x| x.1));
            self.puts(Where::Purse(founder), own);
            self.puts(Where::Shops, till - own);
            if self.in_town(place) { self.town.moves_out(*f, was) } else { self.free(place, plot) }
            self.lives.unbuilt.push((*f, was, day));
        }
        // and what they did on that day they did until then, whatever they would have done afterwards
        for x in self.spells.iter_mut().filter(|x| x.who != NONE && x.to != ALIVE && x.to > day && gone(x.who, i32::MAX) && !lives.contains(&x.who)) {
            (x.to, x.why) = (day, Why::Died);
        }
        // whoever would have left of their own will has not
        for p in lives {
            let Some(k) = self.spells.iter().rposition(|x| x.who == *p) else { continue };
            let x = &self.spells[k];
            if self.all[*p as usize].job == NONE && x.to != ALIVE && x.to > day && !x.boss && matches!(x.why, Why::Old | Why::Child | Why::Moved | Why::Hurt | Why::Afraid | Why::Quit | Why::Rose) && self.firms[x.firm as usize].to == ALIVE {
                let f = x.firm;
                (self.spells[k].to, self.spells[k].why) = (ALIVE, Why::Still);
                (self.all[*p as usize].job, self.all[*p as usize].spell) = (f, k as u32);
                self.firms[f as usize].staff.push(*p);
            }
        }
    }
    // Whoever lives on has not bought the houses they would have bought: whoever sold them still has them, and not the money
    fn not_bought(&mut self, cut: &HashMap<u32, i32>, lives: &HashSet<u32>, fresh: &Fresh) {
        let gone = |p: u32, d: i32| lives.contains(&p) && cut.get(&p).is_some_and(|c| d >= *c);
        let mut k = fresh.deals;
        while k < self.deals.len() {
            let d = self.deals[k].clone();
            let last = !self.deals[k + 1..].iter().any(|e| e.home == d.home);
            let away = !self.homes[d.home as usize].who.contains(&d.to);
            if !gone(d.to, d.day) || !last || !away {
                k += 1;
                continue;
            }
            match d.how {
                Got::Let | Got::Rent => { self.deals.remove(k); }
                Got::Bought => {
                    self.deals.remove(k);
                    let before = self.deals[..k].iter().rev().find(|e| e.home == d.home && e.how.owns()).map_or((NONE, d.day), |e| (e.to, e.day));
                    let old = if before.0 != NONE && self.all[before.0 as usize].died == ALIVE { before.0 } else { NONE };
                    let place = self.homes[d.home as usize].place as usize;
                    let purse = if old == NONE { &mut self.places[place].chest } else { &mut self.all[old as usize].purse };
                    let back = d.price.min(*purse);
                    *purse -= back;
                    self.all[d.to as usize].purse += back;
                    self.all[d.to as usize].owns.retain(|h| *h != d.home);
                    let h = &mut self.homes[d.home as usize];
                    (h.owner, h.since) = (old, before.1);
                    if old != NONE {
                        self.all[old as usize].owns.push(d.home);
                    } else if before.0 != NONE {
                        self.deals.push(Deal { day: self.all[before.0 as usize].died.max(before.1), home: d.home, to: NONE, price: 0.0, how: Got::Left });
                    }
                }
                _ => k += 1,
            }
        }
    }
    // They would have died this year anyway: it is sooner now
    fn sooner(&mut self, p: u32, home: u32, was: i32, day: i32, cause: Cause) {
        (self.all[p as usize].died, self.all[p as usize].cause) = (day, cause);
        self.lives.dies(p, day);
        let with = self.all[p as usize].last;
        if with != NONE && self.all[with as usize].last == p {
            self.all[with as usize].free = day;
        }
        let h = &mut self.homes[home as usize];
        if h.who.is_empty() && h.free == was {
            h.free = day;
        }
        // children who went to somebody because of it go sooner, too
        let q = &self.all[p as usize];
        let kids: Vec<u32> = self.events.iter().rev().take_while(|e| e.day >= self.now()).filter(|e| e.kind == Kind::Taken && e.day == was && q.kids.contains(&e.a)).map(|e| e.a).collect();
        self.events.iter_mut().rev().filter(|e| e.kind == Kind::Taken && e.day == was && kids.contains(&e.a)).for_each(|e| e.day = day);
        self.went.iter_mut().filter(|w| w.0 == was && kids.contains(&w.1)).for_each(|w| w.0 = day);
    }
    // What belonged to them on that day, but would not have any more at the end of the year, or not yet: whoever they leave it to sells and buys
    fn left_behind(&mut self, cut: &HashMap<u32, i32>, fresh: &Fresh, day: i32, off: &HashSet<(i32, u32)>) {
        let tail = self.deals.split_off(fresh.deals);
        let of: HashSet<u32> = tail.iter().map(|d| d.home).collect();
        let mut own: HashMap<u32, u32> = HashMap::new();
        self.deals.iter().filter(|d| d.how.owns() && of.contains(&d.home)).for_each(|d| { own.insert(d.home, d.to); });
        let gone = |p: u32, d: i32| p != NONE && cut.get(&p).is_some_and(|c| d >= *c);
        for mut d in tail {
            let had = own.get(&d.home).copied().unwrap_or(NONE);
            if !d.how.owns() {
                // nobody moves in there, or somebody else of the family pays
                if gone(d.to, d.day) || off.contains(&(d.day, d.home)) && !self.homes[d.home as usize].who.contains(&d.to) {
                    let Some(p) = self.grown_at(d.home, d.day, &gone) else { continue };
                    d.to = p;
                }
                self.deals.push(d);
                continue;
            }
            if gone(had, d.day) {
                if d.how == Got::Left {
                    d.day = day;
                } else {
                    let to = self.next_of(had, NONE).first().copied().unwrap_or(NONE);
                    self.deals.push(Deal { day, home: d.home, to, price: 0.0, how: Got::Left });
                }
            }
            if gone(d.to, d.day) {
                d.to = self.next_of(d.to, NONE).first().copied().unwrap_or(NONE);
            }
            if d.how == Got::Left && d.to == own.get(&d.home).copied().unwrap_or(NONE) {
                continue;
            }
            own.insert(d.home, d.to);
            self.homes[d.home as usize].since = d.day;
            self.deals.push(d);
        }
        // as it is in the deals it is in the books of everybody
        for h in of {
            let (old, new) = (self.homes[h as usize].owner, own.get(&h).copied().unwrap_or(NONE));
            if old != new {
                self.homes[h as usize].owner = new;
                if old != NONE { self.all[old as usize].owns.retain(|x| *x != h) }
                if new != NONE { self.all[new as usize].owns.push(h) }
            }
        }
    }
    // Who goes on with their businesses. Where there is nobody it is over on that day, not after those have come and gone who were still to be hired
    fn passes_on(&mut self, day: i32) {
        let of: Vec<u32> = self.left.iter().map(|l| l.0).collect();
        self.heirs();
        let shut: HashSet<u32> = of.into_iter().filter(|f| { let f = &self.firms[*f as usize]; f.to != ALIVE && f.to > day && f.from <= day && f.end == Ended::NoHeir }).collect();
        if shut.is_empty() {
            return;
        }
        shut.iter().for_each(|f| self.firms[*f as usize].to = day);
        let mut never = HashSet::new(); // who was still to be hired
        for k in 0..self.spells.len() {
            let x = &mut self.spells[k];
            if x.who == NONE || !shut.contains(&x.firm) || x.to <= day {
                continue;
            }
            if x.from > day {
                never.insert(x.who);
                self.no_spell(k);
            } else {
                (x.to, x.why) = (day, Why::Closed);
            }
        }
        self.lives.sooner_out(&shut, &never, day);
    }
}
