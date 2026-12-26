// Money between people. Who opens a business puts in what they have; what is missing comes from the family, from a partner, who gets a part of it for
// good, or from somebody who lends it, and later on from the bank. A business can be sold like a house: to somebody who works there, to somebody who
// wants to lead one, or to somebody who only wants what it brings. From about 1900 on parts of the large ones are sold to anybody. What they cost goes by
// what people believe the business earns, and they believe what they heard last.
use super::jobs::name;
use super::keep::{keep, Keep};
use super::ledger::Where::{self, *};
use super::lives::{thing, ANGER};
use super::trades::{OFFICE, TRADES};
use super::work::Why as Stop;
use super::*;

pub const STAKE: f32 = 0.5; // what a new business needs in its till, in years' pay
const BACK: f32 = 0.1; // so much of a loan is paid back in a year, besides the rate
pub(super) const DEBTS: &str = "bad debts"; // the mark of whoever did not pay back
const PATIENCE: u8 = 3; // so many years somebody can miss it before the pledge is gone
const LEADS: f32 = 0.2; // of what a business brings to others goes to whoever leads it
const SOLD_IN_PARTS: i32 = 1900 - FIRST + 1; // from this year on
const MANY: usize = 25; // and so large it has to be

// Who owes whom. `firm`: it is that of a business, and whoever leads it owes it. `pledge`: a house
#[derive(Clone, Copy, Debug)]
pub struct Loan { pub who: u32, pub firm: u32, pub from: Where, pub much: f32, pub rate: f32, pub since: i32, pub missed: u8, pub pledge: u32 }
// so many of 100 parts of a business are somebody's who does not lead it. The rest belongs to whoever does
#[derive(Clone, Copy, Debug)]
pub struct Part { pub firm: u32, pub who: u32, pub of: f32 }
#[derive(Clone, Copy, Debug)]
pub struct Sale { pub day: i32, pub firm: u32, pub from: u32, pub to: u32, pub price: f32, pub of: f32 }
#[derive(Clone)]
pub struct Firms {
    pub loans: Vec<Loan>,
    pub parts: Vec<Part>,
    pub sales: Vec<Sale>,
    pub hope: f32, // 1: people pay for a part of a business what it is worth
    was: f32,      // what all those that can be bought in parts gained last year
    pub count: [[u32; 8]; 31], // by decade: founded with a partner, on a loan, with too little; sold; loans that were paid back, that were not; houses taken for them; crashes
}
impl Default for Firms {
    fn default() -> Self {
        Firms { loans: vec![], parts: vec![], sales: vec![], hope: 1.0, was: 0.0, count: [[0; 8]; 31] }
    }
}
keep!(Loan { who, firm, from, much, rate, since, missed, pledge });
keep!(Part { firm, who, of });
keep!(Sale { day, firm, from, to, price, of });
keep!(Firms { loans, parts, sales, hope, was, count });
impl Keep for Where {
    fn put(&self, o: &mut Vec<u8>) {
        match self { Purse(p) => (0u8, *p), Till(f) => (1, *f), Chest(p) => (2, *p), Bank => (3, 0), Shops => (4, 0), Outside => (5, 0) }.put(o);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let (k, n): (u8, u32) = Keep::get(i)?;
        [Purse(n), Till(n), Chest(n), Bank, Shops, Outside].get(k as usize).copied()
    }
}

impl Sim<'_> {
    fn tallies(&mut self, what: usize) {
        self.trade.count[((self.year - 1) / 10).min(30) as usize][what] += 1;
    }
    pub(super) fn owes(&self, p: u32) -> f32 {
        self.trade.loans.iter().filter(|l| l.who == p).map(|l| l.much).sum()
    }
    // how many of 100 parts of a business belong to others than whoever leads it
    pub(super) fn others(&self, f: u32) -> f32 {
        self.trade.parts.iter().filter(|p| p.firm == f).map(|p| p.of).sum::<f32>().min(100.0)
    }
    // what a business owes to whoever has lent it something
    pub(super) fn owed_by(&self, f: u32) -> f32 {
        self.trade.loans.iter().filter(|l| l.firm == f).map(|l| l.much).sum()
    }
    // what somebody owns of businesses
    pub fn holds_of_firms(&self, p: u32) -> f32 {
        let q = &self.all[p as usize];
        let own = if q.job != NONE && self.firms[q.job as usize].owner == p && !TRADES[self.firms[q.job as usize].kind as usize].public { self.price_of(q.job) * (1.0 - self.others(q.job) / 100.0) } else { 0.0 };
        own + self.trade.parts.iter().filter(|x| x.who == p).map(|x| self.price_of(x.firm) * x.of / 100.0).sum::<f32>()
    }
    // is there a bank to be had? What it lends is what others have brought there
    fn bank_has(&self) -> f32 {
        if !self.firms.iter().any(|f| f.to == ALIVE && f.kind as usize == OFFICE) {
            return 0.0;
        }
        let saved: f32 = self.living.iter().map(|p| self.all[*p as usize].purse).filter(|n| *n > 0.5).sum();
        (saved * 0.25 - self.lent_by_bank()).max(0.0)
    }
    fn lent_by_bank(&self) -> f32 {
        self.trade.loans.iter().filter(|l| l.from == Bank).map(|l| l.much).sum()
    }
    // A loan, if anybody gives one to them: somebody they know, somebody with money, the bank. What it is
    pub(super) fn borrows(&mut self, p: u32, firm: u32, much: f32, day: i32, bank: f32) -> f32 {
        if much < 0.02 || self.marked(1, p, name(0, DEBTS), day) {
            return 0.0;
        }
        let q = &self.all[p as usize];
        let place = self.place(p);
        let pledge = q.owns.iter().copied().filter(|h| !self.trade.loans.iter().any(|l| l.pledge == *h)).max_by(|a, b| self.worth(*a).total_cmp(&self.worth(*b)).then(b.cmp(a))).unwrap_or(NONE);
        let good = q.purse + if pledge != NONE { self.worth(pledge) * 0.7 } else { 0.0 } + if q.job != NONE { 0.3 } else { 0.15 } + self.lives.minds.get(p as usize).map_or(0.0, |m| m.name).max(-0.3) * 0.5 - self.owes(p);
        let much = much.min(good * 1.2);
        if much < 0.05 {
            return 0.0;
        }
        let ties: Vec<(u32, f32)> = self.lives.minds.get(p as usize).map_or(vec![], |m| m.ties.clone());
        let can = |k: u32| { let x = &self.all[k as usize]; k != p && !self.ours(k) && x.died == ALIVE && x.purse > much * 1.6 + 0.3 };
        let friend = ties.iter().filter(|t| t.1 > 0.15 && can(t.0)).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|t| t.0);
        let rich = || self.estate.rich.get(place as usize).and_then(|l| l.iter().copied().filter(|k| can(*k) && ties.iter().all(|t| t.0 != *k || t.1 > -0.2)).min_by_key(|k| hash2(self.key(*k) as i32, self.key(p) as i32, day as u32)));
        let from = if let Some(k) = friend { Purse(k) } else if bank >= much && (pledge != NONE || firm != NONE) { Bank } else if let Some(k) = rich() { Purse(k) } else { return 0.0 };
        let rate = match from { Bank => 0.06, _ if friend.is_some() => 0.04, _ if pledge != NONE => 0.07, _ => 0.11 };
        let got = self.pays(from, if firm != NONE { Till(firm) } else { Purse(p) }, much);
        self.trade.loans.push(Loan { who: p, firm, from, much: got, rate, since: day, missed: 0, pledge });
        got
    }
    // what is in the till when a business opens
    pub(super) fn stake(&mut self, boss: u32, f: u32, day: i32) {
        let has = self.all[boss as usize].purse;
        let mut left = STAKE - self.pays(Purse(boss), Till(f), (has * 0.8).min(STAKE));
        // the family, as far as it can
        let q = &self.all[boss as usize];
        for k in [q.partner, q.father, q.mother] {
            if k != NONE && !self.ours(k) && self.all[k as usize].died == ALIVE && left > 0.0 {
                left -= self.pays(Purse(k), Till(f), left.min(self.all[k as usize].purse * 0.4));
            }
        }
        if left < 0.05 {
            return;
        }
        // somebody who puts in the rest and has a part of it from now on
        let place = self.firms[f as usize].place;
        let will = |k: u32| { let x = &self.all[k as usize]; let tie = self.lives.minds.get(k as usize).map_or(0.0, |m| m.tie(boss)); k != boss && !self.ours(k) && x.died == ALIVE && x.purse > left * 4.0 + 1.0 && x.traits[0] as f32 / 31.0 + tie > 0.8 };
        let with = self.estate.rich.get(place as usize).and_then(|l| l.iter().copied().filter(|k| will(*k)).min_by_key(|k| hash2(self.key(*k) as i32, self.key(boss) as i32, day as u32 ^ 0x9a7)));
        if let Some(k) = with {
            let got = self.pays(Purse(k), Till(f), left);
            self.trade.parts.push(Part { firm: f, who: k, of: (got / STAKE * 60.0).round().clamp(10.0, 49.0) });
            return self.tallies(0);
        }
        let bank = self.bank_has();
        left -= self.borrows(boss, f, left, day, bank);
        self.tallies(if left < 0.05 { 1 } else { 2 });
        if left > 0.02 {
            // what nobody lends is owed to those who sell: they wait for their money
            self.pays(Shops, Till(f), left);
            self.trade.loans.push(Loan { who: boss, firm: f, from: Shops, much: left, rate: 0.08, since: day, missed: 0, pledge: NONE });
        }
    }
    // Who gets what a business brings to whoever it belongs to. What whoever leads it gets
    pub(super) fn shares_out(&mut self, f: u32, much: f32) {
        let owner = self.firms[f as usize].owner;
        let mut left = much;
        for i in 0..self.trade.parts.len() {
            let x = self.trade.parts[i];
            if x.firm == f && self.all[x.who as usize].died == ALIVE {
                let n = (much * x.of / 100.0 * (1.0 - LEADS)).min(left);
                self.puts(Purse(x.who), n);
                self.ledger.had(x.who, ledger::BUSINESS, n);
                left -= n;
            }
        }
        self.puts(Purse(owner), left);
        self.ledger.had(owner, ledger::BUSINESS, left);
    }
    // Every year: what is owed, what is left behind by the dead, what is sold
    pub(super) fn trades_money(&mut self) {
        self.passes_parts();
        self.pays_back();
        self.sells_firms();
        if self.year >= SOLD_IN_PARTS {
            self.sells_parts();
        }
        let (firms, all) = (&self.firms, &self.all);
        self.trade.parts.retain(|x| x.of > 0.4 && firms[x.firm as usize].to == ALIVE && firms[x.firm as usize].owner != x.who && all[x.who as usize].died == ALIVE);
    }
    fn passes_parts(&mut self) {
        let mut l = std::mem::take(&mut self.trade.parts);
        let mut new = vec![];
        for x in l.iter_mut().filter(|x| self.all[x.who as usize].died != ALIVE) {
            let to = self.next_of(x.who, NONE, self.all[x.who as usize].died);
            to.iter().for_each(|k| new.push(Part { who: *k, of: x.of / to.len() as f32, ..*x }));
            x.of = 0.0;
        }
        l.extend(new);
        // (one entry for each of them, whoever leads it has none)
        l.sort_by_key(|x| (x.firm, x.who));
        l.dedup_by(|b, a| if a.firm == b.firm && a.who == b.who { a.of += b.of; true } else { false });
        l.retain(|x| x.of > 0.0 && self.firms[x.firm as usize].to == ALIVE && self.firms[x.firm as usize].owner != x.who);
        self.trade.parts = l;
    }
    fn pays_back(&mut self) {
        let start = self.now();
        let mut left = vec![];
        for mut l in std::mem::take(&mut self.trade.loans) {
            // whoever owes it or has lent it is dead: it is for those who come after them
            if l.firm != NONE {
                let f = &self.firms[l.firm as usize];
                if f.to != ALIVE { l.firm = NONE } else if f.owner != NONE { l.who = f.owner }
            }
            if self.all[l.who as usize].died != ALIVE {
                match self.next_of(l.who, NONE, self.all[l.who as usize].died).first() { Some(k) => l.who = *k, None => { self.tallies(5); continue } }
            }
            if let Purse(p) = l.from {
                if self.all[p as usize].died != ALIVE {
                    l.from = self.next_of(p, NONE, self.all[p as usize].died).first().map_or(Chest(self.place(p)), |k| Purse(*k));
                }
            }
            if l.from == Purse(l.who) {
                continue;
            }
            if l.since >= start {
                left.push(l);
                continue;
            }
            let (rate, due) = (l.much * l.rate, l.much * l.rate + (l.much * BACK).max(0.03).min(l.much));
            let mut paid = 0.0;
            if l.firm != NONE {
                let much = due.min(self.firms[l.firm as usize].money * 0.5);
                paid += self.pays(Till(l.firm), l.from, much);
            }
            paid += self.pays(Purse(l.who), l.from, (due - paid).min(self.all[l.who as usize].purse * 0.7));
            l.much += rate - paid;
            l.missed = if paid >= rate * 0.9 { 0 } else { l.missed + 1 };
            if l.much < 0.005 {
                self.tallies(4);
                continue;
            }
            if l.missed < PATIENCE {
                left.push(l);
                continue;
            }
            // that was too often
            self.tallies(5);
            let day = start + 30;
            let h = l.pledge;
            if h != NONE && self.homes[h as usize].to == ALIVE && self.homes[h as usize].owner == l.who && self.homes[h as usize].since < day && self.all[l.who as usize].busy < day {
                self.tallies(6);
                let price = self.worth(h);
                let to = match l.from { Purse(p) => p, _ => self.investor(self.homes[h as usize].place, h, price, day).filter(|k| *k != l.who).unwrap_or(NONE) };
                if to != NONE && (l.from == Purse(to) || self.all[to as usize].purse >= price) && self.all[to as usize].busy < day {
                    if l.from != Purse(to) {
                        let much = self.pays(Purse(to), l.from, l.much.min(price));
                        self.pays(Purse(to), Purse(l.who), price - much);
                    }
                    self.gets(h, to, day, price, Got::Bought);
                    if self.homes[h as usize].who.contains(&l.who) {
                        self.lets(h, l.who, day);
                    }
                }
            } else if let Purse(p) = l.from {
                if (p.max(l.who) as usize) < self.lives.minds.len() {
                    self.lives.tie(p, l.who, -0.45);
                    self.mark(p, ANGER, thing("debt"), 0.3, day, l.who, "{by} never paid it back", NONE);
                }
            }
            self.set_mark((1, l.who, name(0, DEBTS)), day, 5.0);
        }
        self.trade.loans = left;
        // what the bank has earned is for those who have something there, and what it has lost is lost to them
        let over = self.ledger.bank() + self.lent_by_bank();
        let savers: Vec<u32> = self.living.iter().copied().filter(|p| self.all[*p as usize].purse > 1.0).collect();
        let saved: f32 = savers.iter().map(|p| self.all[*p as usize].purse).sum();
        if saved > 0.0 && over.abs() > 0.01 {
            let each = (over / saved).max(-0.5);
            savers.iter().for_each(|p| { let n = self.all[*p as usize].purse * each; self.puts(Purse(*p), n); self.puts(Bank, -n); });
        }
    }
    fn sells_firms(&mut self) {
        let (start, y) = (self.now(), self.year);
        let bank = self.bank_has();
        for f in 0..self.firms.len() as u32 {
            let g = &self.firms[f as usize];
            if g.to != ALIVE || g.owner == NONE || self.ours(g.owner) || TRADES[g.kind as usize].public || g.from > start - 2 * YEAR {
                continue;
            }
            let (old, place, n) = (g.owner, g.place, g.staff.len());
            let mut d = self.dice(0x5e11f, g.key, y);
            let q = &self.all[old as usize];
            let age = self.age(old, start);
            let heir = q.kids.iter().any(|k| self.all[*k as usize].died == ALIVE && self.age(*k, start) >= 18.0);
            let tired = if age > 60.0 && !heir { 0.22 } else if age > 60.0 { 0.03 } else { 0.008 } * (1.3 - q.traits[2] as f32 / 40.0) + if g.money < 0.0 && q.purse < 0.2 { 0.12 } else { 0.0 };
            if !d.luck(tired) || self.dies_before(old, start + YEAR) {
                continue;
            }
            let price = self.price_of(f) * (0.9 + 0.25 * d.f());
            let day = (start + 1 + d.below(YEAR as usize - 40) as i32).max(q.busy + 1);
            if day >= start + YEAR {
                continue;
            }
            // somebody who works there and knows it, else somebody who has money and nothing to lead, else somebody who only wants what it brings
            let leads = |k: u32| { let j = self.all[k as usize].job; j != NONE && self.firms[j as usize].owner == k };
            let fits = |k: u32| { let x = &self.all[k as usize]; k != old && !self.ours(k) && x.died == ALIVE && x.busy < day && !self.dies_before(k, start + YEAR) };
            let own = |k: u32| fits(k) && !leads(k) && (21.0..58.0).contains(&self.age(k, start)) && self.all[k as usize].purse >= price * 0.45;
            let rich = self.estate.rich.get(place as usize).cloned().unwrap_or_default();
            let mine = self.firms[f as usize].staff.iter().copied().find(|k| own(*k)).or_else(|| rich.iter().copied().filter(|k| own(*k) && self.all[*k as usize].traits[0] > 12).min_by_key(|k| hash2(self.key(*k) as i32, f as i32, y as u32)));
            let only = || rich.iter().copied().filter(|k| fits(*k) && self.all[*k as usize].purse >= price * 1.3 + 1.0).min_by_key(|k| hash2(self.key(*k) as i32, f as i32, y as u32 ^ 0x77));
            let Some(new) = mine.or_else(|| only().filter(|_| n >= 3)) else { continue };
            // what they have not got they borrow
            let has = self.all[new as usize].purse;
            if has < price * 1.05 {
                self.borrows(new, NONE, price * 1.05 - has, day, bank);
            }
            if self.all[new as usize].purse < price {
                continue;
            }
            let gone = self.others(f);
            self.pays(Purse(new), Purse(old), price * (1.0 - gone / 100.0));
            for x in self.trade.parts.clone().iter().filter(|x| x.firm == f && x.who != new) {
                self.pays(Purse(new), Purse(x.who), price * x.of / 100.0);
            }
            self.trade.parts.retain(|x| x.firm != f);
            self.trade.sales.push(Sale { day, firm: f, from: old, to: new, price, of: 100.0 });
            self.tallies(3);
            if mine.is_some() {
                self.stop(old, day, if age > 58.0 { Stop::Old } else { Stop::Quit });
                self.left.retain(|l| l.0 != f);
                self.stop(new, day, Stop::Rose);
                self.start(new, f, day, true);
                self.heirs();
            } else {
                self.trade.parts.push(Part { firm: f, who: new, of: 100.0 });
                if age > 60.0 {
                    self.stop(old, day, Stop::Old);
                    self.heirs();
                }
            }
            if n >= 40 {
                let t = format!("{} has bought {} in {}.", self.called(new), self.firm(f), self.places[place as usize].name);
                self.say(day, 0.6, place, new, t);
            }
        }
    }
    // The parts anybody can buy: who hopes for more buys, who needs the money or has seen enough sells
    fn sells_parts(&mut self) {
        let (start, y) = (self.now(), self.year);
        let open: Vec<u32> = (0..self.firms.len() as u32).filter(|f| { let g = &self.firms[*f as usize]; g.to == ALIVE && g.owner != NONE && !TRADES[g.kind as usize].public && g.staff.len() >= MANY }).collect();
        let brings: f32 = open.iter().map(|f| self.gains_of(*f)).sum();
        // it went up, so it will go on: until it does not
        let (was, hope) = (self.trade.was, self.trade.hope);
        let better = if was > 0.0 { brings / was - 1.0 } else { 0.0 };
        let next = if better < -0.12 && hope > 1.25 { 0.55 } else { (hope + (better * 1.2).clamp(-0.25, 0.25) + (hope - 1.0) * 0.12 + 0.04 + self.dice(0x40bef, 0, y).range(-0.10, 0.10)).clamp(0.45, 2.4) };
        let next = if next < 1.0 { next + (1.0 - next) * 0.25 } else { next };
        (self.trade.was, self.trade.hope) = (brings, next);
        if hope > 1.25 && next < 0.75 {
            self.tallies(7);
            let place = self.city() as u32;
            self.say(start + 270, 1.6, place, NONE, "Everybody wants to sell parts of businesses, and nobody wants to buy them. Many have lost what they had put aside.".into());
        }
        let mut buyers: Vec<u32> = self.living.iter().copied().filter(|p| { let q = &self.all[*p as usize]; q.died == ALIVE && !self.ours(*p) && q.purse > 1.2 && self.age(*p, start) >= 21.0 && (q.traits[0].max(q.traits[3]) as f32 / 31.0) * next > 0.62 }).collect();
        buyers.sort_by_cached_key(|p| (hash2(self.key(*p) as i32, y, 0x6a1e), *p));
        let mut turn = 0;
        for f in open {
            let price = self.price_of(f) * next / 100.0; // of one part
            if price < 0.002 {
                continue;
            }
            let owner = self.firms[f as usize].owner;
            let mut d = self.dice(0x5a1ef, self.firms[f as usize].key, y);
            let out = self.others(f);
            let mut offers: Vec<(u32, f32)> = self.trade.parts.iter().filter(|x| x.firm == f && !self.ours(x.who)).filter_map(|x| {
                let q = &self.all[x.who as usize];
                let s = if q.purse < 0.3 { 0.5 } else if next < 0.75 { 0.35 } else { 0.03 + 0.10 * (next - 1.0).max(0.0) * q.traits[2] as f32 / 31.0 };
                d.luck(s).then_some((x.who, x.of))
            }).collect();
            // whoever leads it keeps a half, for as long as they can
            if out < 45.0 && d.luck(0.12 * next) && !self.ours(owner) {
                offers.push((owner, (49.0 - out).min(30.0)));
            }
            for (from, of) in offers {
                let mut left = of;
                for _ in 0..12 {
                    if left < 1.0 || turn >= buyers.len() { break }
                    let by = buyers[turn];
                    turn += 1;
                    if by == from || by == owner { continue }
                    let n = (self.all[by as usize].purse * 0.35 / price).floor().min(left);
                    if n < 1.0 { continue }
                    self.pays(Purse(by), Purse(from), n * price);
                    if from != owner {
                        if let Some(x) = self.trade.parts.iter_mut().find(|x| x.firm == f && x.who == from) { x.of -= n }
                    }
                    match self.trade.parts.iter_mut().find(|x| x.firm == f && x.who == by) { Some(x) => x.of += n, None => self.trade.parts.push(Part { firm: f, who: by, of: n }) }
                    self.trade.sales.push(Sale { day: start + 180, firm: f, from, to: by, price: n * price, of: n });
                    left -= n;
                }
            }
        }
    }
    pub(super) fn firms_report(&self) -> String {
        let m = &self.trade;
        let mut o = format!("{} loans, {:.0} years' pay in all, {:.0} of it from the bank; {} parts of {} businesses belong to others than those who lead them; people hope {:.2}\n", m.loans.len(), m.loans.iter().map(|l| l.much).sum::<f32>(), self.lent_by_bank(), m.parts.len(), m.parts.iter().map(|x| x.firm).collect::<HashSet<_>>().len(), m.hope);
        for (i, c) in m.count.iter().enumerate().filter(|c| c.1.iter().any(|n| *n > 0)).filter(|c| c.0 % 3 == 1) {
            o += &format!("  FIRMS {}s: founded with a partner {}, on a loan {}, with too little {}; {} sold; loans paid back {}, lost {}, houses taken {}; crashes {}\n", i as i32 * 10 + FIRST, c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]);
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // WORLD=<its folder>
    #[test]
    fn what_is_owed_and_owned_is_somebodys() {
        let Ok(w) = std::env::var("WORLD") else { return };
        let library = std::env::var("LIBRARY").unwrap_or("../library".into());
        let Some(l) = living::Living::read(Path::new(&w), Path::new(&library)) else { return println!("SKIPPED: no living.bin") };
        let land = Land::read(Path::new(&w), Path::new(&library)).unwrap();
        let s = Sim::again(&land, &l.kept).unwrap();
        println!("{}", s.firms_report());
        for l in &s.trade.loans {
            assert!(l.much > 0.0 && l.much < 500.0 && l.rate > 0.0 && l.missed < PATIENCE && l.from != Purse(l.who), "{l:?}");
        }
        let mut of: HashMap<u32, f32> = HashMap::new();
        for x in &s.trade.parts {
            *of.entry(x.firm).or_default() += x.of;
            assert!(x.of > 0.0 && s.firms[x.firm as usize].owner != x.who, "{x:?}");
        }
        assert!(of.values().all(|n| *n <= 100.01), "somebody sold what they had not got");
        // nobody buys from themselves, for nothing or before they were grown up
        for x in &s.trade.sales {
            assert!(x.from != x.to && x.price > 0.0 && s.age(x.to, x.day) >= 18.0 && x.day <= s.all[x.to as usize].died, "{x:?}");
        }
        assert!(!s.trade.sales.is_empty() && s.trade.count.iter().map(|c| c[1]).sum::<u32>() > 0);
        // one price for a business, and never nothing
        assert!((0..s.firms.len() as u32).filter(|f| s.firms[*f as usize].to == ALIVE).all(|f| s.price_of(f) >= 0.3));
    }
}
