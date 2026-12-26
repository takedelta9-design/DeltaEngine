// What becomes of a case. Before 1856 there are watchmen and a parish that knows everybody; then there are police, few of them, and from 1905 on they can
// read what is left behind. They ask who could have done it, and mostly that is who did; the court wants to be shown something. A sentence costs the
// work, the good name and years, and those at home bear it too.
use super::super::jobs::cards;
use super::super::ledger::Where::*;
use super::super::lives::{thing, ANGER, FEAR, SHAME};
use super::super::*;
use super::cards::{ways, GOODS, LAWS};
use super::cases::Ends;
use super::{BRIBED, COURT, LOCKED, WRONG};

const RECORD: i32 = 15 * YEAR; // so long a sentence is held against somebody
const STALE: i32 = 4 * YEAR; // and after that nobody asks about a case any more
// what the court gives for each of LAWS: a fine in years' pay, and years in prison: the first time, and when it was not the first time
const GIVES: [(f32, f32, f32); 11] = [(0.0, 0.0, 0.0), (0.10, 0.0, 0.25), (0.0, 0.8, 2.0), (0.0, 5.0, 8.0), (0.0, 2.0, 3.5), (0.0, 4.0, 6.0), (0.8, 0.0, 1.5), (1.0, 0.0, 1.5), (0.0, 18.0, 25.0), (0.6, 0.0, 1.0), (0.0, 3.0, 5.0)];

impl Sim<'_> {
    // how much the police of each place can do for a case, 0..1, and who they are
    fn police(&self, folk: &[Vec<u32>]) -> Vec<(f32, Vec<u32>)> {
        let of = |job: &str| cards().all.iter().position(|c| c.job == job).map_or(u16::MAX, |i| i as u16);
        let who = [of("police officer"), of("watchman")];
        let means = lerp(0.55, 1.0, self.era(130, 200)) * lerp(1.0, 1.25, self.era(225, 285));
        folk.iter().map(|l| {
            let there: Vec<u32> = l.iter().copied().filter(|p| self.all[*p as usize].job != NONE && self.lives.minds.get(*p as usize).is_some_and(|m| who.contains(&m.card))).collect();
            // (two for a thousand people are many)
            let much = (there.len() as f32 / (l.len() as f32 / 1000.0).max(0.4) / 2.0).min(1.0);
            // where everybody knows everybody, it does not take a policeman
            let small = 0.45 * (1.0 - step(300.0, 3000.0, l.len() as f32));
            ((0.12 + (0.65 * much).max(small)) * means, there)
        }).collect()
    }
    pub(super) fn law(&mut self, folk: &[Vec<u32>]) {
        let start = self.now();
        let police = self.police(folk);
        for i in 0..self.doings.cases.len() {
            // (what whoever is played has done comes up on its day: lineage/deeds.rs)
            if !self.ours(self.doings.cases[i].by) {
                self.asks_about(i, folk, &police);
            }
        }
        // who was locked up this year does nothing else any more
        let mut going = std::mem::take(&mut self.doings.going);
        let doings = &mut self.doings;
        going.retain(|g| {
            let gone = doings.locks.get(&g.who).is_some_and(|l| l.0 >= start);
            if gone {
                doings.been.push(super::Been { who: g.who, way: g.way, from: g.since, to: doings.locks[&g.who].0, made: g.made, why: super::Over::Caught });
            }
            !gone
        });
        self.doings.going = going;
        self.heirs();
    }
    // on which day of this year somebody asks about a case, if anybody does
    pub(in crate::people) fn asked_on(&self, i: usize) -> Option<i32> {
        let c = &self.doings.cases[i];
        let day = c.day.max(self.now()) + 3 + self.dice(0x1a77, c.id, self.year).below(120) as i32;
        (c.ends == Ends::Open && day < self.now() + YEAR - 1).then_some(day) // (else that is for next year)
    }
    pub(in crate::people) fn asked_about(&mut self, i: usize, folk: &[Vec<u32>]) {
        let police = self.police(folk);
        self.asks_about(i, folk, &police);
    }
    fn asks_about(&mut self, i: usize, folk: &[Vec<u32>], police: &[(f32, Vec<u32>)]) {
        let Some(day) = self.asked_on(i) else { return };
        let (start, c) = (self.now(), &self.doings.cases[i]);
        let mut d = self.dice(0x1a77, c.id, self.year);
        d.below(120);
        let (by, shows) = (c.by, c.shows(day));
        let place = match c.of { Purse(p) if self.all[p as usize].died == ALIVE => self.place(p), Till(f) => self.firms[f as usize].place, Chest(p) => p, _ => self.place(by) };
        let (much, officers) = &police[place as usize];
        if c.day < start - STALE || shows <= 0.0 && c.day < start || self.all[by as usize].died != ALIVE && !c.with.iter().any(|k| self.there(*k)) {
            let c = &mut self.doings.cases[i];
            (c.ends, c.to) = (Ends::Never, day);
            return;
        }
        if !d.luck(shows * much) {
            // somebody had a thought about it all the same
            if shows > 0.3 {
                let v = self.doings.doubt.entry(by).or_default();
                *v = (*v + shows * 0.12).min(1.0);
            }
            return;
        }
        // whom they ask about it: who did it, or somebody people would sooner believe it of
        let l = &folk[place as usize];
        let mut held = (shows + self.thought_of(by, place) * 0.3, by);
        for _ in 0..6.min(l.len()) {
            let k = l[self.from_row(l, &mut d)];
            let v = self.thought_of(k, place) * (1.0 - shows) * (0.3 + d.f());
            if v > held.0 && self.there(k) && !self.ours(k) && self.age(k, day) >= 18.0 && self.locked(k, day).is_none() {
                held = (v, k);
            }
        }
        if !self.there(held.1) || self.age(held.1, day) < 18.0 {
            return;
        }
        let guard = (!officers.is_empty()).then(|| officers[d.below(officers.len())]).filter(|k| *k != held.1);
        self.before_court(i, held.1, day, shows, guard, &mut d);
    }
    // `held` has to answer for it
    fn before_court(&mut self, i: usize, held: u32, day: i32, shows: f32, guard: Option<u32>, d: &mut Dice) {
        let c = self.doings.cases[i].clone();
        let law = if c.way == super::cards::key("killing") { 8 } else { ways().by(c.way).map_or(2, |w| w.law) };
        let right = held == c.by;
        // money can make somebody look away. It is a card of its own to whoever wears the cap: a case that never was one
        if let Some(g) = guard {
            let (q, x) = (&self.all[held as usize], &self.all[g as usize]);
            let price = 0.15 + GIVES[law].1 * 0.15 + GIVES[law].0 * 0.3;
            let soft = (1.0 - x.traits[2] as f32 / 31.0) * lerp(0.30, 0.10, self.era(150, 260));
            if right && law < 8 && q.purse > price * 1.5 && d.luck(soft * (0.4 + q.traits[0] as f32 / 31.0)) {
                self.pays_on(Purse(held), Purse(g), price, day);
                self.tells(c.way, BRIBED, 1.0);
                let c = &mut self.doings.cases[i];
                (c.ends, c.to) = (Ends::Never, day);
                return;
            }
        }
        self.tells(c.way, COURT, 1.0);
        let before = self.has_record(held, day);
        let proof = if right { shows + 0.25 } else { shows * 0.35 } + if before { 0.12 } else { 0.0 };
        let word = LAWS[law];
        if d.f() > proof {
            // nothing that a court believes. It is not forgotten, by nobody
            let v = self.doings.doubt.entry(held).or_default();
            *v = (*v + 0.25).min(1.0);
            if !right {
                self.mark(held, ANGER, thing("law"), 0.45, day, NONE, &format!("was before the court for {word} that somebody else had done, and was let go"), NONE);
            } else {
                self.mark(held, FEAR, thing("law"), 0.35, day, NONE, &format!("was before the court for {word}, and nobody could prove it"), NONE);
                self.doings.cases[i].left.clear();
            }
            return;
        }
        self.tells(c.way, WRONG, (!right) as u32 as f32);
        // the things, or what is left of the money, go back to whom they belong
        if right && c.left.iter().any(|l| l.piece as usize == GOODS && l.until > day) {
            // (or to those who come after them)
            let to = match c.of {
                Purse(v) if self.all[v as usize].died != ALIVE => self.next_of(v, NONE, self.all[v as usize].died).first().map_or(Chest(self.place(v)), |k| Purse(*k)),
                Till(f) if self.firms[f as usize].to != ALIVE => Chest(self.firms[f as usize].place),
                of => of,
            };
            if self.ours(held) { self.given_back(held, to, c.what, c.much, day) } else { self.pays_on(Purse(held), to, c.much, day); }
        }
        let mut ends = Ends::Never;
        // and those who were in it with them, if one of them talks
        let all: Vec<u32> = [held].into_iter().chain(c.with.iter().copied().filter(|k| right && *k != held && self.there(*k) && self.locked(*k, day).is_none() && d.luck(0.6))).collect();
        for p in all {
            let e = self.sentence(p, law, day, d);
            if p == held { ends = e }
        }
        let c = &mut self.doings.cases[i];
        (c.ends, c.to, c.held) = (ends, day, held);
        if let Ends::Locked(until) = ends {
            self.tells(self.doings.cases[i].way, LOCKED, (until - day) as f32 / YEAR as f32);
        }
        // whom it was done to
        if let Purse(v) = self.doings.cases[i].of {
            if self.there(v) && v != held && (held as usize) < self.lives.minds.len() {
                self.lives.tie(v, held, -0.5);
            }
        }
    }
    fn sentence(&mut self, p: u32, law: usize, day: i32, d: &mut Dice) -> Ends {
        let before = self.has_record(p, day);
        let day = day.max(self.all[p as usize].busy);
        let (fine, first, again) = GIVES[law];
        let mut years = if before { again } else { first } * (0.7 + 0.6 * d.f());
        let paid = if fine > 0.0 && (first > 0.0 || !before) { self.pays_on(Purse(p), Chest(self.place(p)), fine, day) } else { 0.0 };
        if fine > 0.0 && !before && paid < fine * 0.5 {
            years = years.max(0.15); // who cannot pay sits it out
        }
        self.doings.records.insert(p, day + RECORD);
        self.doings.doubt.insert(p, 1.0);
        let m = &mut self.lives.minds[p as usize];
        m.name = (m.name - 0.35).max(-1.0);
        let word = LAWS[law];
        if years <= 0.0 {
            let says = format!("had to pay a fine for {word}");
            self.mark(p, SHAME, thing("law"), 0.4, day, NONE, &says, NONE);
            if self.ours(p) { self.is_told(p, day, 0.4, says) }
            return Ends::Fined(paid);
        }
        let until = day + (years * YEAR as f32) as i32;
        self.doings.locks.insert(p, (day, until));
        let says = format!("was sent to prison for {word}, for {}", long(years));
        self.mark(p, SHAME, thing("law"), 0.7, day, NONE, &says, NONE);
        if self.ours(p) { self.is_put_away(p, day, says) } else { self.stop(p, day, work::Why::Sacked) }
        // those at home and those they grew up with
        let q = &self.all[p as usize];
        let near: Vec<u32> = [q.partner, q.mother, q.father].into_iter().chain(q.kids.iter().copied()).filter(|k| *k != NONE && self.there(*k) && self.age(*k, day) >= 14.0).collect();
        for k in near {
            self.mark(k, SHAME, thing("family"), 0.45, day, p, "{by} was sent to prison", NONE);
        }
        Ends::Locked(until)
    }
}
// as people say it
fn long(years: f32) -> String {
    let months = (years * 12.0).round().max(1.0) as i32;
    match (months, months / 12) {
        (1, _) => "a month".into(),
        (2..=11, _) => format!("{months} months"),
        (12..=17, _) => "a year".into(),
        (_, _) => format!("{} years", (months + 6) / 12),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sentence_is_said_as_people_say_it() {
        assert_eq!([0.05, 0.15, 1.0, 1.6, 5.0].map(long), ["a month", "2 months", "a year", "2 years", "5 years"]);
    }
}
