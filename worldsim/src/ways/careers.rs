// Who is rich and through what, and the lives of some of them and of some of those who went another way, for whoever tunes the cards: WEALTH=1 while a
// world is made
use super::super::ledger::{HAD, PAY};
use super::super::trades::TRADES;
use super::super::*;
use super::cards::ways;
use super::cases::Ends;

impl Sim<'_> {
    pub(in crate::people) fn tells_careers(&self) {
        let (end, ad) = (self.now() + YEAR, self.year + FIRST - 1);
        let worth = |p: u32| { let q = &self.all[p as usize]; q.purse + q.owns.iter().filter(|h| **h != q.home).map(|h| self.worth(*h)).sum::<f32>() };
        let there: Vec<u32> = self.living.iter().copied().filter(|p| self.age(*p, end) >= 21.0 && self.all[*p as usize].died == ALIVE).collect();
        let mut rich: Vec<u32> = there.iter().copied().filter(|p| worth(*p) > 3.0).collect();
        // through what: the largest of what came in, where of the pay only what can be put aside of it counts, and of the rest what it was more than that
        let from = |p: u32| { let h = self.ledger.had.get(p as usize).copied().unwrap_or_default(); (0..HAD.len()).max_by(|a, b| { let v = |i: usize| h[i] * if i == PAY { 0.25 } else { 1.0 }; v(*a).total_cmp(&v(*b)) }).unwrap() };
        for (name, least) in [("rich", 3.0), ("very rich", 20.0)] {
            let l: Vec<u32> = rich.iter().copied().filter(|p| worth(*p) > least).collect();
            println!("THROUGH {ad}: {} {name}:{}", l.len(), (0..HAD.len()).map(|i| format!(" {} {:.1} %,", HAD[i], l.iter().filter(|p| from(**p) == i).count() as f32 / l.len().max(1) as f32 * 100.0)).collect::<String>());
        }
        let bent = self.doings.going.iter().filter(|g| ways().by(g.way).is_some_and(|w| w.law > 0)).map(|g| 1 + g.with.len()).sum::<usize>();
        let stolen = self.doings.cases.iter().filter(|c| (self.now() - YEAR..self.now()).contains(&c.day) && !matches!(c.of, ledger::Where::Chest(_))).count();
        println!("BENT {ad}: {bent} of {} live from something that is not allowed ({:.2} %), {} are locked up, {:.1} thefts and the like among 1,000 people in the year before", there.len(), bent as f32 / there.len().max(1) as f32 * 100.0, self.doings.locks.len(), stolen as f32 / self.living.len().max(1) as f32 * 1000.0);
        rich.sort_by_cached_key(|p| hash2(self.key(*p) as i32, 5, 5));
        rich.iter().take(7).for_each(|p| println!("RICH {}", self.career(*p, worth(*p))));
        let mut bent: Vec<u32> = self.doings.been.iter().filter(|b| b.to > end - 25 * YEAR && ways().by(b.way).is_some_and(|w| w.law > 1)).map(|b| b.who).collect();
        bent.sort_by_cached_key(|p| (hash2(self.key(*p) as i32, 6, 6), *p));
        bent.dedup();
        bent.iter().take(7).for_each(|p| println!("THIEF {}", self.career(*p, worth(*p))));
    }
    // a life by its work, its money and what the law had to say
    fn career(&self, p: u32, worth: f32) -> String {
        let q = &self.all[p as usize];
        let ad = |day: i32| day.div_euclid(YEAR) + FIRST;
        let mut l: Vec<(i32, String)> = vec![];
        for s in self.spells.iter().filter(|s| s.who == p) {
            let f = &self.firms[s.firm as usize];
            l.push((s.from, format!("{}{} at {}", if s.boss { "leads as " } else { "" }, TRADES[f.kind as usize].title(s.boss, p, s.from), self.firm(s.firm))));
        }
        for b in &self.doings.been {
            if b.who == p { l.push((b.from, format!("{} until {} ({:?}), {:+.2}", ways().by(b.way).map_or("?", |w| &w.way), ad(b.to), b.why, b.made))) }
        }
        for g in self.doings.going.iter().filter(|g| g.who == p || g.with.contains(&p)) {
            l.push((g.since, format!("{}{}, {:+.2} so far", if g.who == p { "" } else { "with others: " }, ways().by(g.way).map_or("?", |w| &w.way), g.made)));
        }
        for c in self.doings.cases.iter().filter(|c| c.held == p) {
            let what = ways().by(c.way).map_or("?", |w| &w.way);
            l.push((c.to, match c.ends { Ends::Locked(until) => format!("LOCKED UP until {} for {what}{}", ad(until), if c.by == p { "" } else { " (did not do it)" }), Ends::Fined(n) => format!("fined {n:.2} for {what}"), _ => continue }));
        }
        for s in &self.trade.sales {
            if s.to == p { l.push((s.day, format!("buys {:.0} of 100 of {} for {:.2}", s.of, self.firm(s.firm), s.price))) }
            if s.from == p { l.push((s.day, format!("sells {:.0} of 100 of {} for {:.2}", s.of, self.firm(s.firm), s.price))) }
        }
        l.sort_by_key(|l| l.0);
        let h = self.ledger.had.get(p as usize).copied().unwrap_or_default();
        let had: String = h.iter().zip(HAD).filter(|h| h.0.abs() > 0.05).map(|(n, w)| format!("{w} {n:.1}, ")).collect();
        let parents = [q.father, q.mother].iter().filter(|m| **m != NONE).map(|m| self.all[*m as usize].trade).map(|k| TRADES.get(k as usize).map_or("nothing", |t| t.name[0])).collect::<Vec<_>>().join(" and ");
        format!("{}, born {}{} (parents: {parents}), {} children, {} houses, purse {:.1}, all {worth:.1}. Had: {had}\n      {}", self.called(p), ad(q.born), if q.died == ALIVE { String::new() } else { format!(", died {}", ad(q.died)) }, q.kids.len(), q.owns.len(), q.purse, l.iter().map(|(d, t)| format!("{}: {t}", ad(*d))).collect::<Vec<_>>().join("; "))
    }
}
