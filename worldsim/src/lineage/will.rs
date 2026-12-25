// What becomes of all that somebody had who was played, and as whom one goes on. First what is owed is paid. Then, if there is a will, the first in it
// who is there gets everything. Without one it goes by the law as with everybody else, only that nothing of it is lost: to the partner, else to the
// children in equal parts, else to parents, brothers and sisters, and if there is nobody to the parish. One goes on as whoever it went to, if that is
// the partner or a child or stands in the will; who is not of age yet is looked after by somebody until then, and what is theirs is left alone.
// Where there is nobody like that one goes on as nobody: born again in some other family (line.rs), and has nothing.
use super::*;
use crate::people::work::Why;

impl Sim<'_> {
    // own children and those taken in, the eldest first, as far as they are there
    pub(super) fn heirs_of_body(&self, p: u32, day: i32) -> Vec<u32> {
        let mut l = self.all[p as usize].kids.clone();
        l.extend(self.line.wards.iter().filter(|w| w.1 == p).map(|w| w.0));
        l.retain(|k| self.can_have(*k, day));
        l.sort_by_key(|k| (self.all[*k as usize].born, *k));
        l.dedup();
        l
    }
    fn can_have(&self, k: u32, day: i32) -> bool {
        self.all.get(k as usize).is_some_and(|q| q.died == ALIVE && q.born <= day) && !self.lives.falling.contains(&k)
    }
    // to whom it would go today, and as whom one would go on
    pub(super) fn comes_after(&self, p: u32, with: u32, day: i32) -> (Goes, Vec<u32>, u32) {
        let will = self.line.wills.iter().find(|w| w.0 == p).map(|w| w.1);
        // (nobody gets anything from somebody they cannot stand)
        let hates = |k: u32| self.lives.minds.get(k as usize).is_some_and(|m| m.tie(p) < -0.2);
        let kids = self.heirs_of_body(p, day);
        let (goes, to) = if let Some(k) = will.iter().flatten().copied().find(|k| *k != p && self.can_have(*k, day) && !hates(*k)) {
            (Goes::Will, vec![k])
        } else if with != NONE && self.can_have(with, day) {
            (Goes::Partner, vec![with])
        } else if !kids.is_empty() {
            (Goes::Children, kids.clone())
        } else {
            match self.next_of(p, with) { l if l.is_empty() => (Goes::Nobody, l), l => (Goes::Law, l) }
        };
        // who is played by somebody else already stays with them
        let free = |k: &u32| !self.holds(*k) && !self.line.wait.contains(k);
        let of_age = |k: &u32| self.age(*k, day) >= AGE as f32;
        let mut can: Vec<u32> = if matches!(goes, Goes::Will | Goes::Partner | Goes::Children) { to.clone() } else { vec![] };
        can.extend(kids);
        can.retain(free);
        let next = match goes { Goes::Children => can.iter().copied().find(of_age), _ => None }.or(can.first().copied()).unwrap_or(NONE);
        (goes, to, next)
    }
    pub(in crate::people) fn bequeaths(&mut self, p: u32, with: u32, day: i32) {
        let much = self.money();
        let (goes, to, next) = self.comes_after(p, with, day);
        let worth = self.riches(p) + self.left.iter().filter(|l| l.1 == p).map(|l| self.price_of(l.0)).sum::<f32>();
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
                self.moves_money(Side::Person(p), d.to, much, day);
                d.much -= much;
            }
            owed += d.much;
            if let (Some(k), true) = (to.first(), d.much > 1e-5) {
                if d.to != Side::Person(*k) {
                    self.line.debts.push(Debt { who: *k, ..d });
                }
            }
        }
        // ---- money
        let purse = self.all[p as usize].purse;
        if purse > 0.0 {
            if to.is_empty() {
                self.moves_money(Side::Person(p), Side::Place(place), purse, day);
            }
            to.iter().for_each(|k| self.moves_money(Side::Person(p), Side::Person(*k), purse / to.len() as f32, day));
            self.all[p as usize].purse = 0.0;
        }
        // ---- houses: with a will to the one it names, else as with everybody
        let houses = self.all[p as usize].owns.len() as u32;
        if goes == Goes::Will || to.is_empty() {
            for h in std::mem::take(&mut self.all[p as usize].owns) {
                self.gets(h, to.first().copied().unwrap_or(NONE), day, 0.0, Got::Left);
            }
        } else {
            self.leaves(p, with, day);
        }
        self.line.odd += (self.money() - much).abs();
        // ---- things, and what was led for them
        let first = to.first().copied().unwrap_or(NONE);
        self.line.things.iter_mut().filter(|t| t.who == p).for_each(|t| t.who = first);
        self.line.things.retain(|t| t.who != NONE);
        self.line.trust.iter_mut().filter(|t| t.1 == p).for_each(|t| t.1 = first);
        self.line.trust.retain(|t| t.1 != NONE);
        // ---- businesses: whoever gets them leads them, if they can. Until then somebody else does it for them (`heirs` finds out who)
        let boss = if next != NONE && to.contains(&next) { next } else { first };
        let mine: Vec<u32> = self.left.iter().filter(|l| l.1 == p).map(|l| l.0).filter(|f| !trades::TRADES[self.firms[*f as usize].kind as usize].public && self.firms[*f as usize].to == ALIVE).collect();
        if boss != NONE {
            for f in &mine {
                let q = &self.all[boss as usize];
                let leads = q.job != NONE && self.firms[q.job as usize].owner == boss;
                let near = far(self.places[self.place(boss) as usize].at, self.places[self.firms[*f as usize].place as usize].at) <= self.reach();
                if self.age(boss, day) >= 18.0 && !leads && near {
                    self.left.retain(|l| l.0 != *f);
                    let day = day.max(q.busy);
                    self.stop(boss, day, Why::Rose);
                    self.start(boss, *f, day, true);
                } else {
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
