// Who the houses belong to. Every house that stands has an owner: whoever built it, bought it or was left it, or the parish if there is nobody.
// What it is worth goes by how large and how worn it is and by how many want to live in the place. When the last one leaves it stays, to be sold or
// let, and falls down only after years of nobody caring. Who cannot buy pays rent to the owner, and who falls too far behind is put out. All that
// ever happened to a house is in `deals`; `owner`, `rent` and `owns` only say how it stands now.
use super::jobs::{Do, To, Work};
use super::lives::{thing, Happening, Open, ANGER, FEAR, JOY, OWES, SHAME};
use super::*;
use trades::BUILDING;

const USUAL: f32 = 2.4; // years' pay for a house of the middling size, in good repair and in a usual place
pub(super) const COST: f32 = 1.9; // and to have one built
pub(super) const RENT: f32 = 0.045; // of what it is worth, a year
const TIGHT: f32 = 0.08; // of a year's pay: so much rent somebody can find who has put nothing aside
const OUT: u64 = 0x6f75_7420_6f66_2069; // the trouble of whoever is to be put out, as a deed calls it
const ENOUGH: f32 = 0.03; // so many of the homes in the city can stand empty before nobody builds any more
const RICH: f32 = 3.5; // from here on money looks for something to buy

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Got { Raised, Built, Bought, Left, Given, Fell, Let, Rent, Out, Razed, Burnt }
pub const GOT: [Got; 11] = [Got::Raised, Got::Built, Got::Bought, Got::Left, Got::Given, Got::Fell, Got::Let, Got::Rent, Got::Out, Got::Razed, Got::Burnt];
// `to`: the new owner, or the tenant; `price`: paid for it, or the rent of a year
#[derive(Clone)]
pub struct Deal {
    pub day: i32,
    pub home: u32,
    pub to: u32,
    pub price: f32,
    pub how: Got,
}
impl Got {
    // it belongs to somebody else from now on
    pub fn owns(self) -> bool {
        matches!(self, Got::Raised | Got::Built | Got::Bought | Got::Left | Got::Given | Got::Fell | Got::Razed | Got::Burnt)
    }
}
// What is worked out anew every year and never kept
#[derive(Clone, Default)]
pub struct Estate {
    pub vacant: Vec<Vec<u32>>, // of each place: the houses nobody lives in
    pub rich: Vec<Vec<u32>>,   // and who has money to put into houses
    pub builders: Vec<Vec<u32>>, // and the building firms within reach
    pub up: usize, // how many homes there are in the city
    pub odd: usize, // years in which the money did not add up
}
// is it work on the house itself? Then whoever owns it pays, and not who lives in it
pub fn mends(w: &Work) -> bool {
    w.to == To::Home && w.done.iter().any(|e| matches!(e.act, Do::Wear(x) if x < 0.0))
}

impl Sim<'_> {
    // 1: a house of the middling size
    pub(super) fn large(&self, h: u32) -> f32 {
        let (s, space) = (town::home_size(h), self.homes[h as usize].space);
        if space > 0.0 { (space / 88.0).powf(1.2).min(2.6) } else { (s.0 * s.1 / 22.0).powf(1.4) }
    }
    pub(super) fn worth(&self, h: u32) -> f32 {
        self.worth_with(h, self.lives.wear.get(h as usize).copied().unwrap_or(0.0))
    }
    pub(super) fn worth_with(&self, h: u32, wear: f32) -> f32 {
        USUAL * self.large(h) * (1.0 - 0.7 * wear) * self.places[self.homes[h as usize].place as usize].dear
    }
    fn worth_a_year(&self, h: u32) -> f32 {
        // (in thousandths, so that nobody argues over less)
        (self.worth(h) * RENT * 1000.0).round().max(1.0) / 1000.0
    }
    // it belongs to `to` from that day on
    pub(super) fn gets(&mut self, h: u32, to: u32, day: i32, price: f32, how: Got) {
        let old = std::mem::replace(&mut self.homes[h as usize].owner, to);
        if old != NONE {
            let q = &mut self.all[old as usize];
            q.owns.retain(|x| *x != h);
            if how == Got::Bought {
                q.busy = q.busy.max(day); // whoever sells is still alive on that day
            }
        }
        if to != NONE {
            let q = &mut self.all[to as usize];
            q.owns.push(h);
            q.busy = q.busy.max(day);
        }
        self.homes[h as usize].since = day;
        self.deals.push(Deal { day, home: h, to, price, how });
    }
    // with their own hands, and as well as they could
    pub(super) fn raised(&mut self, h: u32, to: u32, day: i32) {
        let rough = 0.18 + 0.2 * unit(hash(self.homes[h as usize].key ^ 0x5bed));
        self.lives.wear.resize(self.homes.len(), 0.0);
        self.lives.wear[h as usize] = rough;
        self.gets(h, to, day, 0.0, Got::Raised);
    }
    // it falls down, or is left behind with all of the place
    pub(super) fn falls(&mut self, h: u32, day: i32) {
        self.homes[h as usize].to = day;
        self.gets(h, NONE, day, 0.0, Got::Fell);
        let (place, plot) = (self.homes[h as usize].place, self.homes[h as usize].plot);
        if !self.in_town(place) {
            self.free(place, plot);
        }
        self.estate.vacant[place as usize].retain(|x| *x != h);
    }
    // the share of the homes in the city that stand empty; 0 in the villages, where everybody builds for themselves
    pub(super) fn spare(&self, place: u32) -> f32 {
        if self.in_town(place) { self.estate.vacant[place as usize].len() as f32 / self.estate.up.max(1) as f32 } else { 0.0 }
    }
    // something that stands empty and can be had for a rent, for so many
    pub(super) fn to_let(&self, place: u32, day: i32, many: usize, by: u32) -> Option<u32> {
        let fits = |h: u32| -(self.large(h) - 0.7 - 0.12 * many as f32).abs() * 0.5 + unit(hash2(self.homes[h as usize].key as i32, by as i32, day as u32)) * 0.6;
        let many_empty = self.spare(place) > ENOUGH;
        self.estate.vacant[place as usize].iter().copied().filter(|h| { let x = &self.homes[*h as usize]; x.owner != NONE && x.free < day && x.since < day && x.from <= day && self.all[x.owner as usize].died == ALIVE && (many_empty || self.worth_a_year(*h) <= 1.6 * TIGHT) })
            .map(|h| (fits(h), h)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|h| h.1)
    }
    pub(super) fn lets(&mut self, h: u32, to: u32, day: i32) {
        let rent = self.worth_a_year(h);
        let x = &mut self.homes[h as usize];
        (x.rent, x.owed, x.leased) = (rent, 0.0, day);
        self.all[to as usize].busy = self.all[to as usize].busy.max(day);
        self.deals.push(Deal { day, home: h, to, price: rent, how: Got::Let });
    }
    // out of their purses, from each as much as they have a share in it; what there really was
    pub(super) fn takes(&mut self, from: &[u32], much: f32) -> f32 {
        let all: f32 = from.iter().map(|p| self.all[*p as usize].purse).sum();
        let pay = much.min(all);
        if pay > 0.0 {
            let left = 1.0 - pay / all;
            from.iter().for_each(|p| self.all[*p as usize].purse *= left);
        }
        pay.max(0.0)
    }
    fn to_owner(&mut self, h: u32, much: f32) {
        let h = &self.homes[h as usize];
        if h.owner == NONE { self.places[h.place as usize].chest += much } else { self.all[h.owner as usize].purse += much }
    }
    // what the builders get: some for whoever leads them and for the hands, and the rest runs the business
    pub(super) fn builds(&mut self, firm: u32, cost: f32) {
        let f = &mut self.firms[firm as usize];
        f.money = f.money + cost * 0.75;
        let (owner, staff) = (f.owner, f.staff.clone());
        self.all[owner as usize].purse += cost * 0.15;
        staff.iter().for_each(|p| self.all[*p as usize].purse += cost * 0.10 / staff.len() as f32);
    }
    // they would rather let a house than sell it
    pub(super) fn keeps(&self, p: u32) -> bool {
        if self.ours(p) {
            return true; // that is for the player to say
        }
        let q = &self.all[p as usize];
        q.traits[2] as f32 / 31.0 + if q.owns.len() > 2 { 0.35 } else { 0.0 } + if q.purse > 2.0 { 0.15 } else if q.purse < 0.1 { -0.5 } else { 0.0 } > 0.78
    }
    // somebody with money who puts it into this house: more likely who has more of it, works hard for it and is not too soft for rents
    pub(super) fn investor(&self, place: u32, h: u32, price: f32, day: i32) -> Option<u32> {
        let key = self.homes.get(h as usize).map_or(h, |x| x.key);
        let will = |p: u32| { let q = &self.all[p as usize]; (q.purse / price).min(60.0) * (0.3 + q.traits[2] as f32 / 31.0) * (1.4 - q.traits[1] as f32 / 31.0) };
        self.estate.rich[place as usize].iter().copied().filter(|p| { let q = &self.all[*p as usize]; q.died == ALIVE && q.purse > price * 1.25 + 0.8 && q.busy < day })
            .map(|p| (-unit(hash2(key as i32, self.key(p) as i32, day as u32 ^ 0x1e7)).max(1e-6).ln() / will(p), p)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|x| x.1)
    }
    fn grown_of(&self, who: &[u32], day: i32) -> Vec<u32> {
        who.iter().copied().filter(|p| self.age(*p, day) >= 18.0).collect()
    }
    fn purse_of(&self, who: &[u32]) -> f32 {
        who.iter().map(|p| self.all[*p as usize].purse).sum()
    }
    // whoever has the most pays, and it is theirs
    fn head_of(&self, grown: &[u32], who: &[u32]) -> u32 {
        grown.iter().copied().max_by(|a, b| self.all[*a as usize].purse.total_cmp(&self.all[*b as usize].purse).then(b.cmp(a))).unwrap_or(who[0])
    }
    fn buys(&mut self, h: u32, who: &[u32], price: f32, day: i32) {
        let head = self.head_of(who, who);
        let paid = self.takes(who, price);
        self.to_owner(h, paid);
        self.homes[h as usize].rent = 0.0;
        self.homes[h as usize].owed = 0.0;
        self.gets(h, head, day, price, Got::Bought);
        self.landlord(head, day);
    }
    // somebody owns more and more of it
    pub(super) fn landlord(&mut self, p: u32, day: i32) {
        let n = self.all[p as usize].owns.len();
        if [10, 25, 50, 100, 200].contains(&n) && self.year > 20 {
            let mut at: HashMap<u32, usize> = HashMap::new();
            self.all[p as usize].owns.iter().for_each(|h| *at.entry(self.homes[*h as usize].place).or_default() += 1);
            let (place, here) = at.into_iter().max_by_key(|a| (a.1, a.0)).unwrap();
            let t = if here == n { format!("{} owns {n} houses in {} now.", self.called(p), self.places[place as usize].name) } else { format!("{} owns {n} houses now, {here} of them in {}.", self.called(p), self.places[place as usize].name) };
            self.say(day, 0.35 + 0.25 * (n as f32 / 10.0).log2(), place, p, t);
        }
    }
    // who builds it, if there is anybody within reach
    pub(super) fn builder(&self, place: u32, h: u32, day: i32) -> Option<u32> {
        let near = &self.estate.builders[place as usize];
        near.iter().copied().filter(|f| { let f = &self.firms[*f as usize]; f.to == ALIVE && f.from <= day && f.owner != NONE && self.all[f.owner as usize].died == ALIVE }).min_by_key(|f| hash2(self.homes[h as usize].key as i32, self.firms[*f as usize].key as i32, 0xb1d))
    }
    // A home for people who are looking for one: a house of their own that stands empty, else one they can buy or rent, else a new one
    pub(super) fn roof(&mut self, place: u32, who: &[u32], day: i32, by: u32) -> u32 {
        let mut d = self.dice(0x400f, by, day);
        let grown = self.grown_of(who, day);
        let purse = self.purse_of(&grown);
        let earn = grown.iter().filter(|p| self.age(**p, day) < 67.0).count() as f32;
        let spare = self.spare(place);
        let mut best = (0.0f32, NONE, false);
        for h in &self.estate.vacant[place as usize] {
            let x = &self.homes[*h as usize];
            if x.free >= day || x.since >= day || x.from > day {
                continue;
            }
            if x.owner != NONE && grown.contains(&x.owner) {
                best = (f32::MAX, *h, false);
                break;
            }
            let price = self.worth(*h);
            let rent = self.worth_a_year(*h);
            let room = -(self.large(*h) - 0.7 - 0.12 * who.len() as f32).abs() * 0.5;
            let like = 1.0 + room + unit(hash2(x.key as i32, by as i32, day as u32)) * 0.6;
            let (buy, let_) = if x.owner == NONE { (true, false) } else { (!self.keeps(x.owner) && price <= purse * 0.9, rent <= purse * 0.08 + earn * TIGHT) };
            // (where many stand empty nobody builds for somebody who cannot pay the rent: they take the cheapest)
            let s = if buy { like + 0.5 } else if let_ { like } else if spare > ENOUGH && x.owner != NONE { 0.1 / (1.0 + rent) } else { continue };
            if s > best.0 {
                best = (s, *h, buy);
            }
        }
        let (s, h, buy) = best;
        if h != NONE && (s == f32::MAX || purse < 3.0 * COST || !d.luck(0.3 * (1.0 - spare / 0.06).clamp(0.0, 1.0))) {
            let head = self.head_of(&grown, who);
            if s == f32::MAX {
                self.homes[h as usize].rent = 0.0;
            } else if !buy {
                self.lets(h, head, day);
            } else if self.homes[h as usize].owner == NONE && purse < self.worth(h) * 0.5 {
                self.gets(h, head, day, 0.0, Got::Given); // the parish is glad if somebody keeps the rain out
            } else {
                let price = self.worth(h) * if self.homes[h as usize].owner == NONE { 0.5 } else { 1.0 };
                self.buys(h, &grown, price, day);
            }
            return h;
        }
        let h = self.new_home(place, day, by, who.len(), purse);
        let cost = COST * self.large(h);
        let head = self.head_of(&grown, who);
        let firm = self.builder(place, h, day);
        if let Some(firm) = firm {
            if purse >= cost * 1.03 {
                self.takes(&grown, cost);
                self.builds(firm, cost);
                self.homes[h as usize].built = true;
                self.gets(h, head, day, cost, Got::Built);
                return h;
            }
            // somebody else builds it to let
            if (earn > 0.0 || purse > 1.0) && self.places[place as usize].dear > 0.7 && d.luck(0.85 * self.era(15, 70)) {
                if let Some(l) = self.investor(place, h, cost, day).filter(|l| !who.contains(l)) {
                    self.takes(&[l], cost);
                    self.builds(firm, cost);
                    self.homes[h as usize].built = true;
                    self.gets(h, l, day, cost, Got::Built);
                    self.landlord(l, day);
                    self.lets(h, head, day);
                    return h;
                }
            }
        }
        self.first_in(h, head, day);
        h
    }
    // Who gets what somebody leaves behind: the partner, else the children, else parents or brothers and sisters. `with`: the partner, if they have been
    // told apart already
    // (on that day: a child who is born later in the year is known already, and has nothing yet)
    pub(super) fn next_of(&self, p: u32, with: u32, day: i32) -> Vec<u32> {
        let there = |s: &Sim, k: u32| k != NONE && k != p && s.all[k as usize].died == ALIVE && s.all[k as usize].born < day;
        let q = &self.all[p as usize];
        let with = if with == NONE { q.last } else { with };
        let mut to: Vec<u32> = if there(self, with) { vec![with] } else { q.kids.iter().copied().filter(|k| there(self, *k)).collect() };
        if to.is_empty() {
            to = [q.mother, q.father].into_iter().filter(|k| there(self, *k)).take(1).collect();
        }
        if to.is_empty() {
            to = [q.mother, q.father].into_iter().filter(|k| *k != NONE).flat_map(|m| self.all[m as usize].kids.iter().copied()).filter(|k| there(self, *k)).collect();
        }
        to
    }
    // Who is left the houses: the partner, else the children, whoever lives in one that one, else parents or brothers and sisters
    pub(super) fn leaves(&mut self, p: u32, with: u32, day: i32) {
        let mut mine = std::mem::take(&mut self.all[p as usize].owns);
        if mine.is_empty() {
            return;
        }
        let to = self.next_of(p, with, day);
        // the dearest first, in turn
        mine.sort_by(|a, b| self.worth(*b).total_cmp(&self.worth(*a)).then(a.cmp(b)));
        let mut turn = 0;
        for h in mine {
            let late = self.homes[h as usize].since > day;
            let heir = if to.is_empty() { NONE } else if let Some(k) = to.iter().find(|k| self.all[**k as usize].home == h) { *k } else { turn += 1; to[(turn - 1) % to.len()] };
            if late {
                // left to somebody who, as it turns out, was no longer there by then
                self.homes[h as usize].owner = heir;
                if heir != NONE {
                    self.all[heir as usize].owns.push(h);
                }
                if let Some(d) = self.deals.iter_mut().rev().find(|d| d.home == h && d.how.owns()) {
                    d.to = heir;
                }
            } else {
                self.gets(h, heir, day, 0.0, Got::Left);
            }
        }
    }

    // What is there at the start of a year
    pub(super) fn estate(&mut self) {
        let n = self.places.len();
        let e = &mut self.estate;
        (e.vacant, e.rich, e.builders) = (vec![vec![]; n], vec![vec![]; n], vec![vec![]; n]);
        for (h, x) in self.homes.iter().enumerate().filter(|h| h.1.to == ALIVE && h.1.who.is_empty()) {
            e.vacant[x.place as usize].push(h as u32);
        }
        let city = self.city();
        self.estate.up = self.homes.iter().filter(|h| h.to == ALIVE && h.place as usize == city).count();
        self.town.spare = self.spare(city as u32);
        let e = &mut self.estate;
        for p in &self.living {
            let q = &self.all[*p as usize];
            if q.purse > RICH && q.born + 21 * YEAR < (self.year - 1) * YEAR && !self.line.held.contains(p) {
                e.rich[self.homes[q.home as usize].place as usize].push(*p);
            }
        }
        let firms: Vec<(u32, (f32, f32))> = self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE && trades::TRADES[f.1.kind as usize].ware == BUILDING && !trades::TRADES[f.1.kind as usize].public).map(|f| (f.0 as u32, self.places[f.1.place as usize].at)).collect();
        for (p, l) in self.places.iter().zip(&mut e.builders).filter(|p| p.0.to == ALIVE) {
            // those of the place, else the nearest within half a day
            let mut near: Vec<(f32, u32)> = firms.iter().map(|f| (far(f.1, p.at), f.0)).filter(|f| f.0 < 12_000.0).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let own = near.iter().filter(|f| f.0 < 1.0).count();
            l.extend(near.iter().take(own.max(2)).map(|f| f.1));
        }
    }
    // everything there is in purses, chests and tills
    pub(super) fn money(&self) -> f64 {
        self.living.iter().map(|p| self.all[*p as usize].purse as f64).sum::<f64>() + self.places.iter().map(|p| p.chest as f64).sum::<f64>() + self.firms.iter().filter(|f| f.to == ALIVE).map(|f| f.money as f64).sum::<f64>()
    }
    // The year of the houses: what they are worth, the rents, who is behind with them, who buys
    pub(super) fn houses(&mut self) {
        let (start, money) = (self.now(), self.money());
        self.lives.wear.resize(self.homes.len(), 0.0);
        let known = self.lives.minds.len();
        // how dear it is to live here: whether there is room, whether more come than go, and work
        let mut stand = vec![(0u32, 0u32); self.places.len()];
        for h in self.homes.iter().filter(|h| h.to == ALIVE) {
            let s = &mut stand[h.place as usize];
            *s = (s.0 + 1, s.1 + h.who.is_empty() as u32);
        }
        for p in 0..self.places.len() {
            let x = &self.places[p];
            if x.to != ALIVE || stand[p].0 == 0 {
                continue;
            }
            let empty = stand[p].1 as f32 / stand[p].0 as f32;
            let was = self.pops.iter().rev().nth(4).and_then(|y| y.get(p)).copied().filter(|n| *n > 0).map_or(x.pop as f32, |n| n as f32);
            let grows = (x.pop as f32 / was - 1.0).clamp(-0.3, 0.5);
            let full = (x.pop as f32 / x.room - 0.85).clamp(-0.4, 0.6);
            let size = 0.75 + 0.12 * (x.pop as f32 / 100.0).max(1.0).ln();
            let aim = ((1.12 - 3.2 * empty + 0.5 * full + 1.6 * grows - 1.2 * (x.market.idle - 0.06).max(0.0)) * size).clamp(0.12, 3.5);
            let (was, now) = (x.dear, x.dear + (aim - x.dear) * 0.3);
            self.places[p].dear = now;
            for (over, t) in [(1.6, "Houses in {} cost half as much again as they used to."), (2.4, "Hardly anybody can afford a house in {} any more.")] {
                if was < over && now >= over && x_large(self.places[p].pop) && !self.news.iter().rev().take(4000).any(|n| n.place == p as u32 && n.text == t.replace("{}", &self.places[p].name) && n.year > self.year - 25) {
                    let t = t.replace("{}", &self.places[p].name);
                    self.say(start + 40, 0.5, p as u32, NONE, t);
                }
            }
        }
        let mut tight = 0.0f64; // rent that comes out of what they earn this year
        for h in 0..self.homes.len() as u32 {
            if self.homes[h as usize].to != ALIVE {
                continue;
            }
            let mut d = self.dice(0x4e47, self.homes[h as usize].key, self.year);
            if self.homes[h as usize].who.is_empty() {
                self.stands_empty(h, start, &mut d);
            } else if self.homes[h as usize].who.iter().all(|p| (*p as usize) < known) {
                tight += self.lived_in(h, start, &mut d) as f64;
            }
        }
        // what has come together in the chest goes to those who have nothing
        let mut need: Vec<Vec<u32>> = vec![vec![]; self.places.len()];
        for p in self.living.iter().copied().filter(|p| { let q = &self.all[*p as usize]; q.purse < 0.05 && q.job == NONE && q.born + 18 * YEAR < start }) {
            need[self.place(p) as usize].push(p);
        }
        for (p, l) in need.iter().enumerate().filter(|n| !n.1.is_empty()) {
            let each = (self.places[p].chest / l.len() as f32).min(0.15);
            self.places[p].chest -= each * l.len() as f32;
            l.iter().for_each(|q| self.all[*q as usize].purse += each);
        }
        // what one pays another gets
        let odd = self.money() - money - tight;
        self.estate.odd += (odd.abs() > 0.02 + money * 2e-6) as usize;
        for h in 0..self.homes.len() {
            if self.homes[h].to == ALIVE {
                self.homes[h].worth = self.worth(h as u32);
            }
        }
    }
    fn stands_empty(&mut self, h: u32, start: i32, d: &mut Dice) {
        let x = &self.homes[h as usize];
        let (place, owner, since) = (x.place, x.owner, x.since.max(x.free).max(x.from));
        if since >= start {
            return;
        }
        // nobody lights a fire in it, nobody mends the roof
        let w = &mut self.lives.wear[h as usize];
        *w = (*w + 0.022).min(1.0);
        let (worn, day) = (*w, start + d.below(YEAR as usize) as i32);
        if worn > 0.93 || (start - self.homes[h as usize].free) as f32 / YEAR as f32 > 10.0 + 18.0 * unit(hash(self.homes[h as usize].key)) {
            // (a flat does not fall down on its own)
            if !self.shared(h) {
                return self.falls(h, day);
            }
            self.lives.wear[h as usize] = worn.min(0.93);
        }
        // somebody buys it to let it
        let dear = self.places[place as usize].dear;
        let price = self.worth(h) * if owner == NONE { 0.5 } else { 1.0 };
        if (owner == NONE || !self.keeps(owner)) && d.luck(if dear < 0.6 { 0.45 } else { 0.25 } * self.era(15, 60)) {
            if let Some(by) = self.investor(place, h, price, day).filter(|by| *by != owner) {
                self.buys(h, &[by], price, day);
            }
        }
    }
    // how much of the rent came out of this year's pay
    fn lived_in(&mut self, h: u32, start: i32, d: &mut Dice) -> f32 {
        let x = &self.homes[h as usize];
        let (owner, rent) = (x.owner, x.rent);
        let who = x.who.clone();
        let grown = self.grown_of(&who, start);
        if grown.is_empty() {
            return 0.0;
        }
        let from = x.since.max(x.leased).max(x.from) + 1;
        let when = |s: &Sim, d: &mut Dice, of: &[u32]| { let from = of.iter().map(|p| s.all[*p as usize].busy + 1).fold(start.max(from), i32::max); let left = start + YEAR - from; (left > 0).then(|| from + d.below(left as usize) as i32) };
        if owner == NONE {
            // somebody has to answer for it
            if let Some(day) = when(self, d, &grown) {
                let head = self.head_of(&grown, &who);
                (self.homes[h as usize].rent, self.homes[h as usize].owed) = (0.0, 0.0);
                self.gets(h, head, day, 0.0, Got::Given);
            }
            return 0.0;
        }
        // nobody takes rent from their own
        if who.contains(&owner) || grown.iter().any(|p| self.all[*p as usize].partner == owner || self.kin(*p, owner)) {
            (self.homes[h as usize].rent, self.homes[h as usize].owed) = (0.0, 0.0);
            return 0.0;
        }
        let head = self.head_of(&grown, &who);
        if rent <= 0.0 {
            if let Some(day) = when(self, d, &[head]) {
                self.lets(h, head, day);
            }
            return 0.0;
        }
        if self.homes[h as usize].leased >= start {
            return 0.0; // from next year on
        }
        // the rent of the year
        let due = rent + self.homes[h as usize].owed;
        let work = grown.iter().filter(|p| self.all[**p as usize].job != NONE).count() as f32;
        let earned = due.min(TIGHT * work);
        let saved = self.takes(&grown, due - earned);
        self.to_owner(h, earned + saved);
        let owed = (due - earned - saved).max(0.0);
        self.homes[h as usize].owed = if owed < 0.001 { 0.0 } else { owed };
        let (warm, hot) = (self.all[owner as usize].traits[1] as f32 / 31.0, |s: &Sim, p: u32| s.all[p as usize].traits[4] > 15);
        // too far behind: some wait longer than others
        if owed > rent * (0.35 + 2.4 * warm * warm) && self.year > 20 {
            let day = start + 20 + d.below(YEAR as usize - 60) as i32;
            self.told_to_go(h, head, owner, day);
            return earned;
        }
        // to buy it
        let fixed = self.ours(owner) || who.iter().any(|p| self.holds(*p)); // (the player buys, sells and moves, nobody else)
        let price = self.worth(h);
        let purse = self.purse_of(&grown);
        let poor = self.all[owner as usize].purse < 0.1;
        if !fixed && purse > price * 1.12 && d.luck(if poor { 0.6 } else if self.keeps(owner) { 0.04 } else { 0.22 }) {
            if let Some(day) = when(self, d, &grown) {
                self.buys(h, &grown, price, day);
                grown.iter().for_each(|p| { self.mark(*p, JOY, thing("house"), 0.3, day, NONE, "the house is their own at last", NONE); });
                grown.iter().for_each(|p| self.all[*p as usize].busy = day);
                return earned;
            }
        }
        // who could buy one buys the best there is
        if !fixed && purse > USUAL * self.places[self.homes[h as usize].place as usize].dear * 1.6 && d.luck(0.12) {
            if let Some(day) = when(self, d, &who) {
                let (place, key) = (self.homes[h as usize].place, self.key(head));
                let new = self.roof(place, &who, day, key);
                self.shift(&who, new, day);
                return earned;
            }
        }
        // what others pay by now
        let asks = self.worth_a_year(h);
        let up = asks > rent * 1.12 && d.luck(0.22 + 0.5 * (1.0 - warm));
        if up || asks < rent * 0.86 && d.luck(0.6) {
            let new = asks.min(rent * 1.6);
            let day = (start + 1 + d.below(40) as i32).max(self.all[head as usize].busy);
            self.all[head as usize].busy = day;
            self.homes[h as usize].rent = new;
            self.deals.push(Deal { day, home: h, to: head, price: new, how: Got::Rent });
            if new > rent * 1.3 {
                self.mark(head, if hot(self, head) { ANGER } else { FEAR }, thing("house"), 0.16, day, owner, "{by} put the rent up", NONE);
            }
        }
        earned
    }
    // Whoever is too far behind is told some day of the year, and has to be out by New Year. (On the day itself nothing else changes yet: so somebody
    // from far away can still talk to the owner, and all that has happened until then stays as it was)
    fn told_to_go(&mut self, h: u32, head: u32, owner: u32, day: i32) {
        self.homes[h as usize].notice = day;
        let text = self.lives.text("cannot pay the rent, and {by} wants them out by New Year");
        self.lives.open.push(Open { who: head, since: day, till: self.now() + YEAR, what: OUT, card: NONE, text, by: owner, and: NONE, why: OWES, taught: false, days: 0.25 });
    }
    // at the end of a year: for whom has somebody spoken? They have another year for it
    pub(super) fn spoken_for(&mut self) {
        let end = self.now() + YEAR;
        let deeds: Vec<_> = self.lives.deeds.iter().filter(|d| d.what == OUT && (self.now()..end).contains(&d.day)).copied().collect();
        for d in deeds {
            let Some(o) = self.lives.open.iter_mut().find(|o| o.who == d.who && o.what == OUT && o.since == d.since && d.day < o.till) else { continue };
            o.till = d.day;
            let by = o.by;
            if self.all[d.who as usize].died <= d.day {
                continue;
            }
            let (h, card) = (self.all[d.who as usize].home, NONE);
            let x = &mut self.homes[h as usize];
            (x.notice, x.owed) = (0, x.owed * 0.5);
            let (text, place) = (self.lives.text("a stranger talked to {by}, and they could stay"), x.place);
            self.lives.remember(d.who, JOY, thing("stranger"), 0.45, d.day, &mut |l| l.write(Happening { day: d.day, who: d.who, by, and: NONE, text, place, because: NONE, card }), text);
        }
    }
    // New Year's Day
    pub(super) fn out_they_go(&mut self) {
        let day = self.now();
        for h in 0..self.homes.len() as u32 {
            if std::mem::take(&mut self.homes[h as usize].notice) == 0 {
                continue;
            }
            // much can have changed since: they have died, or married into the family of the owner
            let x = &self.homes[h as usize];
            let (who, owner) = (x.who.clone(), x.owner);
            let grown = self.grown_of(&who, day);
            if x.rent > 0.0 && owner != NONE && !grown.is_empty() && !who.contains(&owner) && who.iter().all(|p| self.all[*p as usize].busy < day) {
                self.put_out(h, &who, owner, day);
            }
        }
    }
    // out into the street, to whoever has room for them, or into what they can put together themselves
    fn put_out(&mut self, h: u32, who: &[u32], owner: u32, day: i32) {
        let grown = self.grown_of(who, day);
        let head = self.head_of(&grown, who);
        let place = self.homes[h as usize].place;
        self.deals.push(Deal { day, home: h, to: head, price: self.homes[h as usize].owed, how: Got::Out });
        let kin = grown.iter().flat_map(|p| { let q = &self.all[*p as usize]; [q.mother, q.father].into_iter().chain(q.kids.iter().copied()).chain([q.mother, q.father].into_iter().filter(|m| *m != NONE).flat_map(|m| self.all[m as usize].kids.iter().copied())) })
            .filter(|k| *k != NONE && !who.contains(k) && self.all[*k as usize].died == ALIVE && self.age(*k, day) >= 18.0).map(|k| self.all[k as usize].home)
            .filter(|x| { let x = &self.homes[*x as usize]; x.from < day && x.who.len() + who.len() <= 7 }).collect::<Vec<u32>>();
        // whoever is old, and nobody at home earns: also far away
        let old = grown.iter().all(|p| self.age(*p, day) >= 62.0 || self.all[*p as usize].job == NONE) && grown.iter().any(|p| self.age(*p, day) >= 62.0);
        let kin = kin.iter().find(|x| self.homes[**x as usize].place == place).or(kin.first().filter(|_| old)).copied();
        for p in who {
            if self.age(*p, day) < 6.0 {
                continue;
            }
            let (feel, by) = if self.age(*p, day) < 16.0 { (FEAR, 0.4) } else if self.all[*p as usize].traits[4] > 17 { (ANGER, 0.5) } else { (SHAME, 0.5) };
            self.mark(*p, feel, thing("house"), by, day, owner, "was put out of the house by {by}", NONE);
        }
        grown.iter().for_each(|p| self.lives.tie(*p, owner, -0.55));
        self.lives.minds[owner as usize].name = (self.lives.minds[owner as usize].name - 0.06).max(-1.0);
        let to = kin.unwrap_or_else(|| { let key = self.key(head); self.roof(place, who, day, key) });
        self.shift(who, to, day);
        (self.homes[h as usize].rent, self.homes[h as usize].owed) = (0.0, 0.0);
    }
    // whom every house belongs to by what is written down, for the checks and for a morning in the middle of a year
    pub(super) fn deeds_say(&mut self) {
        self.homes.iter_mut().for_each(|h| (h.owner, h.since, h.rent) = (NONE, h.from, 0.0));
        self.all.iter_mut().for_each(|p| p.owns.clear());
        for d in &self.deals {
            let h = &mut self.homes[d.home as usize];
            if d.how.owns() { (h.owner, h.since) = (d.to, d.day) } else { h.rent = if d.how == Got::Out { 0.0 } else { d.price } }
        }
        for h in 0..self.homes.len() {
            let x = &mut self.homes[h];
            if x.who.is_empty() || x.who.contains(&x.owner) {
                x.rent = 0.0;
            }
            if x.owner != NONE {
                self.all[x.owner as usize].owns.push(h as u32);
            }
        }
    }
    pub(super) fn homes_wrong(&self) -> Vec<(&'static str, usize)> {
        let up = || self.homes.iter().enumerate().filter(|h| h.1.to == ALIVE);
        vec![
            ("houses of the dead", up().filter(|h| h.1.owner != NONE && self.all[h.1.owner as usize].died != ALIVE).count()),
            ("houses whose owner does not know of them", up().filter(|h| h.1.owner != NONE && !self.all[h.1.owner as usize].owns.contains(&(h.0 as u32))).count()),
            ("houses somebody owns that are gone", self.living.iter().flat_map(|p| &self.all[*p as usize].owns).filter(|h| self.homes[**h as usize].to != ALIVE).count()),
            ("rent paid for an empty house or to oneself", up().filter(|h| h.1.rent > 0.0 && (h.1.who.is_empty() || h.1.who.contains(&h.1.owner))).count()),
            ("homes with people that are gone", self.homes.iter().filter(|h| h.to != ALIVE && !h.who.is_empty()).count()),
            ("deals with the dead or the unborn", self.deals.iter().filter(|d| d.to != NONE && { let p = &self.all[d.to as usize]; d.day < p.born || d.day > p.died }).count()),
            ("houses sold by the dead", {
                let mut whose = vec![NONE; self.homes.len()];
                self.deals.iter().filter(|d| d.how.owns()).filter(|d| {
                    let old = std::mem::replace(&mut whose[d.home as usize], d.to);
                    d.how == Got::Bought && old != NONE && self.all[old as usize].died < d.day
                }).count()
            }),
            ("deals before the house was there or after", self.deals.iter().filter(|d| { let h = &self.homes[d.home as usize]; d.day < h.from || d.day > h.to }).count()),
            ("years in which the money did not add up", self.estate.odd),
        ]
    }
    pub(super) fn homes_report(&self) -> String {
        let up: Vec<(u32, &Home)> = self.homes.iter().enumerate().filter(|h| h.1.to == ALIVE).map(|h| (h.0 as u32, h.1)).collect();
        let n = |f: &dyn Fn(&Home) -> bool| up.iter().filter(|h| f(h.1)).count();
        let lived = n(&|h| !h.who.is_empty()).max(1);
        let pc = |k: usize| k as f32 / lived as f32 * 100.0;
        let q = |mut l: Vec<f32>, p: f32| { l.sort_by(f32::total_cmp); l.get(((l.len().max(1) - 1) as f32 * p) as usize).copied().unwrap_or(0.0) };
        let mut o = format!("{} houses stand, {} of them empty; of those lived in {:.0} % are owned by who lives there, {:.0} % by kin, {:.0} % let, {:.1} % the parish's; {:.1} % behind with the rent\n", up.len(), n(&|h| h.who.is_empty()),
            pc(n(&|h| h.who.contains(&h.owner))), pc(n(&|h| !h.who.is_empty() && h.rent <= 0.0 && h.owner != NONE && !h.who.contains(&h.owner))), pc(n(&|h| h.rent > 0.0)), pc(n(&|h| !h.who.is_empty() && h.owner == NONE)), pc(n(&|h| h.owed > 0.0)));
        let worth: Vec<f32> = up.iter().map(|h| self.worth(h.0)).collect();
        let rent: Vec<f32> = up.iter().filter(|h| h.1.rent > 0.0).map(|h| h.1.rent).collect();
        let dear: Vec<f32> = self.places.iter().filter(|p| p.to == ALIVE).map(|p| p.dear).collect();
        let many: Vec<usize> = { let mut l: Vec<usize> = self.living.iter().map(|p| self.all[*p as usize].owns.len()).filter(|n| *n > 1).collect(); l.sort_by_key(|n| std::cmp::Reverse(*n)); l };
        o += &format!("  worth, in years' pay: a tenth below {:.2}, middle {:.2}, a tenth above {:.2}; rent {:.3} {:.3} {:.3}; how dear the places are {:.2} {:.2} {:.2}\n", q(worth.clone(), 0.1), q(worth.clone(), 0.5), q(worth, 0.9), q(rent.clone(), 0.1), q(rent.clone(), 0.5), q(rent, 0.9), q(dear.clone(), 0.1), q(dear.clone(), 0.5), q(dear, 0.9));
        o += &format!("  {} people own more than one, {} five or more, the most {:?}\n", many.len(), many.iter().filter(|n| **n >= 5).count(), &many[..many.len().min(8)]);
        for y in [20, 60, 100, 150, 200, 250, 299].into_iter().filter(|y| *y < self.year).chain([self.year]) {
            let mut k = [0usize; GOT.len()];
            self.deals.iter().filter(|d| (y - 10) * YEAR <= d.day && d.day < y * YEAR).for_each(|d| k[d.how as usize] += 1);
            o += &format!("  a year around {:3}: {}\n", y - 5, GOT.iter().map(|g| format!("{g:?} {:.1}", k[*g as usize] as f32 / 10.0)).collect::<Vec<_>>().join(", "));
        }
        o + &format!("  {} deals\n", self.deals.len())
    }
}
fn x_large(pop: usize) -> bool {
    pop >= 250
}
