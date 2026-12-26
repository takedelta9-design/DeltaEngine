// What becomes of all that somebody had who was played, and as whom one goes on. First what is owed is paid. Then whoever one goes on as gets all of it:
// the first in the will who is there, else husband or wife, else the eldest child who is of age, else the eldest. Who is not of age yet is looked after
// by somebody until then, and what is theirs is left alone. Whoever cannot stand them wants nothing of it. Where there is nobody it goes by the law as
// with everybody else, to parents, brothers and sisters, or to the parish: then one goes on as nobody, is born again in some other family (line.rs), and
// has nothing.
use super::*;
use crate::people::ledger::Where;
use crate::people::work::Why;

impl Sim<'_> {
    // own children and those taken in, whoever is of age first, then the eldest, as far as they are there
    pub(super) fn heirs_of_body(&self, p: u32, day: i32) -> Vec<u32> {
        let mut l = self.all[p as usize].kids.clone();
        l.extend(self.line.wards.iter().filter(|w| w.1 == p).map(|w| w.0));
        l.retain(|k| self.can_have(*k, day));
        l.sort_by_key(|k| (self.age(*k, day) < AGE as f32, self.all[*k as usize].born, *k));
        l.dedup();
        l
    }
    fn can_have(&self, k: u32, day: i32) -> bool {
        self.all.get(k as usize).is_some_and(|q| q.died == ALIVE && q.born <= day) && !self.lives.falling.contains(&k)
    }
    // who would want what they have
    fn wants(&self, k: u32, of: u32, day: i32) -> bool {
        k != of && self.can_have(k, day) && self.lives.minds.get(k as usize).is_none_or(|m| m.tie(of) >= -0.2)
    }
    // Everybody one could go on as, in the order in which they come
    pub(super) fn line_up(&self, p: u32, with: u32, day: i32) -> Vec<(u32, Goes)> {
        let will = self.line.wills.iter().find(|w| w.0 == p).map(|w| w.1);
        let mut l: Vec<(u32, Goes)> = will.iter().flatten().map(|k| (*k, Goes::Will)).chain([(with, Goes::Partner)]).chain(self.heirs_of_body(p, day).into_iter().map(|k| (k, Goes::Children))).collect();
        // (who is played by somebody else already stays with them)
        l.retain(|k| self.wants(k.0, p, day) && !self.ours(k.0));
        let mut seen = HashSet::new();
        l.retain(|k| seen.insert(k.0));
        l
    }
    // to whom it would go today, and as whom one would go on
    pub(super) fn comes_after(&self, p: u32, with: u32, day: i32) -> (Goes, Vec<u32>, u32) {
        let next = self.line_up(p, with, day).first().copied();
        let named = self.line.wills.iter().find(|w| w.0 == p).and_then(|w| w.1.into_iter().find(|k| self.wants(*k, p, day)));
        match (named, next) {
            // (the will counts even if somebody else plays whoever it names)
            (Some(k), n) => (Goes::Will, vec![k], n.map_or(NONE, |n| n.0)),
            (None, Some((k, goes))) => (goes, vec![k], k),
            (None, None) => match self.next_of(p, with, day) { l if l.is_empty() => (Goes::Nobody, l, NONE), l => (Goes::Law, l, NONE) },
        }
    }
    pub(in crate::people) fn bequeaths(&mut self, p: u32, with: u32, day: i32) {
        self.has_kept(p, day);
        // (what the rest of the year would have brought them does not come any more)
        let has = self.purse_on(p, day);
        let later = std::mem::replace(&mut self.all[p as usize].purse, has) - has;
        self.puts(Where::Shops, later);
        let much = self.money() + has as f64;
        let (goes, to, next) = self.comes_after(p, with, day);
        let worth = self.riches(p) + self.left.iter().filter(|l| l.1 == p).map(|l| self.own_part(l.0)).sum::<f32>();
        let place = self.place(p);
        // ---- what is owed. The rest of it goes along with the houses, as far as they are worth it
        let mut owed = 0.0;
        for mut d in std::mem::take(&mut self.line.debts) {
            if d.who != p {
                self.line.debts.push(d);
                continue;
            }
            let much = d.much.min(self.all[p as usize].purse);
            if much > 0.0 {
                self.moves_left(Side::Person(p), self.stands_for(d.to), much, day);
                d.much -= much;
            }
            owed += d.much;
            if let (Some(k), true) = (to.first(), d.much > 1e-5) {
                if d.to != Side::Person(*k) {
                    self.line.debts.push(Debt { who: *k, ..d });
                }
            }
        }
        // (the same with what they owe a bank or a rich neighbour, and what others owe them is owed to whoever comes after them)
        let first = to.first().copied().unwrap_or(NONE);
        for mut l in std::mem::take(&mut self.trade.loans) {
            if l.who == p && l.firm == NONE {
                let much = l.much.min(self.all[p as usize].purse);
                match l.from { Where::Purse(k) => self.moves_left(Side::Person(p), self.stands_for(Side::Person(k)), much, day), from => { self.pays(Where::Purse(p), from, much); } }
                l.much -= much;
                owed += l.much;
            }
            if l.who == p { l.who = first }
            if l.from == Where::Purse(p) { l.from = if first != NONE { Where::Purse(first) } else { Where::Chest(place) } }
            if l.much > 1e-5 && l.who != NONE && l.from != Where::Purse(l.who) {
                self.trade.loans.push(l);
            }
        }
        // ---- money
        let purse = self.all[p as usize].purse;
        if purse > 0.0 {
            if to.is_empty() {
                self.moves_left(Side::Person(p), Side::Place(place), purse, day);
            }
            to.iter().for_each(|k| self.moves_left(Side::Person(p), Side::Person(*k), purse / to.len() as f32, day));
            self.all[p as usize].purse = 0.0;
        }
        // ---- houses
        let houses = self.all[p as usize].owns.len() as u32;
        if goes != Goes::Law {
            for h in std::mem::take(&mut self.all[p as usize].owns) {
                self.gets(h, to.first().copied().unwrap_or(NONE), day, 0.0, Got::Left);
            }
        } else {
            self.leaves(p, with, day);
        }
        self.line.odd += (self.money() - much).abs();
        // ---- things, and what was led for them
        self.line.things.iter_mut().filter(|t| t.who == p).for_each(|t| t.who = first);
        self.line.things.retain(|t| t.who != NONE);
        // (whoever leads a business for somebody has it, if that somebody is nobody's to play)
        let keeps = first != NONE && (first == next || self.ours(first));
        self.line.trust.iter_mut().filter(|t| t.1 == p).for_each(|t| t.1 = if keeps { first } else { NONE });
        self.line.trust.retain(|t| t.1 != NONE);
        self.trade.parts.iter_mut().filter(|x| x.who == p).for_each(|x| x.who = first);
        self.trade.parts.retain(|x| x.who != NONE);
        // ---- businesses: whoever gets them leads them, if they can. Until then somebody else does it for them (`heirs` finds out who)
        let boss = first;
        let mine: Vec<u32> = self.left.iter().filter(|l| l.1 == p).map(|l| l.0).filter(|f| !trades::TRADES[self.firms[*f as usize].kind as usize].public && self.firms[*f as usize].to == ALIVE).collect();
        if boss != NONE {
            for f in &mine {
                let q = &self.all[boss as usize];
                let leads = q.job != NONE && self.firms[q.job as usize].owner == boss;
                let near = far(self.places[self.place(boss) as usize].at, self.places[self.firms[*f as usize].place as usize].at) <= self.reach();
                // (whoever has something else to do until some day later in the year takes it over when they are played: that day would be taken back)
                if self.age(boss, day) >= 18.0 && !leads && near && (q.busy <= day || !keeps) {
                    self.left.retain(|l| l.0 != *f);
                    let day = day.max(q.busy);
                    self.turns(boss, day, |s| {
                        s.stop(boss, day, Why::Rose);
                        s.start(boss, *f, day, true);
                    });
                } else if keeps {
                    self.line.trust.push((*f, boss));
                }
            }
        }
        // ---- the name, friends and enemies, and those they looked after
        let m = &self.lives.minds[p as usize];
        let (name, ties) = (m.name, m.ties.iter().copied().filter(|t| t.1.abs() >= 0.3).collect::<Vec<_>>());
        if next != NONE {
            let known = self.lives.minds.len() as u32; // (who was born this year has no mind of their own yet)
            for (q, t) in ties {
                if q != next && next < known && q < known && self.all[q as usize].died == ALIVE {
                    self.lives.tie(next, q, t * 0.6);
                }
            }
            if let Some(m) = self.lives.minds.get_mut(next as usize) {
                m.name = (m.name + name * 0.5).clamp(-1.0, 1.0);
            }
            if self.age(next, day) < AGE as f32 {
                self.line.wait.push(next);
                // (nobody lives on it until then, whoever brings them up)
                let much = self.pays_on(Where::Purse(next), Where::Bank, purse, day);
                self.line.kept.push((next, much));
            }
        }
        let l = &mut self.line;
        l.wards.retain(|w| w.0 != p);
        l.wards.iter_mut().filter(|w| w.1 == p).for_each(|w| w.1 = with);
        l.wards.retain(|w| w.1 != NONE);
        l.wills.retain(|w| w.0 != p);
        l.omens.retain(|o| o.who != p);
        l.held.retain(|q| *q != p);
        l.wait.retain(|q| *q != p);
        l.known.iter_mut().filter(|k| k.1 == p).for_each(|k| k.1 = next);
        l.ends.push(Passing { who: p, day, next, goes, to, purse, houses, firms: mine.len() as u32, debts: owed, worth });
    }
    // What was kept for them is theirs to spend now
    pub(super) fn has_kept(&mut self, p: u32, day: i32) {
        while let Some(i) = self.line.kept.iter().position(|k| k.0 == p) {
            let (_, much) = self.line.kept.remove(i);
            if day == self.now() { self.pays(Where::Bank, Where::Purse(p), much) } else { self.pays_on(Where::Bank, Where::Purse(p), much, day) };
        }
    }
    // Somebody dies who loved or hated one of those who were played: their children do so too, half as much, whoever it is by now
    pub(in crate::people) fn hands_down(&mut self, p: u32) {
        if self.line.known.is_empty() {
            return;
        }
        let Some(m) = self.lives.minds.get(p as usize) else { return };
        let l: Vec<(u32, f32)> = m.ties.iter().filter(|t| t.1.abs() >= 0.5).filter_map(|t| self.line.known.iter().find(|k| k.0 == t.0).map(|k| (k.1, t.1 * 0.5))).filter(|t| t.0 != NONE && self.all[t.0 as usize].died == ALIVE).collect();
        let mut kids = self.all[p as usize].kids.clone();
        kids.retain(|k| self.all[*k as usize].died == ALIVE && (*k as usize) < self.lives.minds.len());
        for k in kids {
            l.iter().filter(|t| t.0 != k).for_each(|t| self.lives.tie(k, t.0, t.1));
        }
    }
}
