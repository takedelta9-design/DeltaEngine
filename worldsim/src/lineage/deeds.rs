// The ways to money that are no work, done by hand: the same cards as for everybody (worldsim/ways/), so a burglary is a burglary whoever does it. What
// one gets another has less, what is left behind can be found, and what comes of it before the court is settled on its own day, like everything
// somebody who is played has to do with: what they did before it they did.
//   What the game says is what happened there: what was carried off, how well it went, and what stayed behind (a bit for each of cards::PIECES).
use super::acts::Done;
use super::*;
use crate::people::doings::cards::{self, ways, From, Way, PIECES};
use crate::people::trades::TRADES;
use crate::people::work::Why;

pub const FACE: u16 = 1; // somebody saw who it was: the first of PIECES
const A_YEAR: f32 = 12.0; // so many times by hand are what somebody who lives from it gets done in a year. After that it brings less and less

impl Sim<'_> {
    fn way(&self, key: u32) -> Result<&'static Way, &'static str> {
        ways().by(key).filter(|w| w.there_in(self.year)).ok_or("is nothing anybody does these days")
    }
    // Money of somebody, or a thing that is worth so much: `what`
    pub(super) fn steals(&mut self, a: &Act, way: u32, of: Side, much: f32, left: u16, what: Option<u32>) -> Done {
        let ok = |yes: bool, no: &'static str| if yes { Ok(()) } else { Err(no) };
        let (p, day, w) = (a.who, a.day, self.way(way)?);
        ok(w.victims() && w.law > 0, "is not done to anybody")?;
        let whom = match of { Side::Person(q) => q, Side::Firm(f) if (f as usize) < self.firms.len() => self.firms[f as usize].owner, _ => NONE };
        ok(whom != p, "is theirs already")?;
        ok(whom == NONE || self.age(whom, day) >= 18.0, "is a child")?;
        // (nobody has all they own lying about)
        let much = much.min(self.has(of, day)? * (w.takes.1 * 2.0).min(1.0)).min(w.most * 1.5);
        ok(much > 1e-4, "has nothing")?;
        match what {
            None => self.moves_money(of, Side::Person(p), much, day),
            // whom it is missing to buys it again
            Some(t) => {
                match of { Side::Person(q) if self.line.things.iter().any(|x| (x.who, x.what) == (q, t)) => self.line.things.retain(|x| (x.who, x.what) != (q, t)), _ => { self.pays_on(self.stands_for(of).purse(), Where::Shops, much, day); } }
                self.line.things.push(Thing { who: p, what: t, worth: much });
            }
        }
        let seen = left & FACE != 0;
        let by = (much * 3.0 / (much + if whom != NONE { self.all[whom as usize].purse } else { 0.0 } + 0.05)).clamp(0.15, 0.7);
        let who = match of { Side::Person(q) if w.from == From::Home => self.homes[self.all[q as usize].home as usize].who.iter().copied().filter(|k| *k != p && self.is_there(*k, day) && self.age(*k, day) >= 18.0).collect(), _ if whom != NONE => vec![whom], _ => vec![] };
        for k in who {
            if seen {
                self.mark(k, ANGER, thing("money"), by, day, p, "{by} stole from them", NONE);
                self.lives.tie(p, k, -0.6);
            } else {
                self.mark(k, w.feels.0, w.feels.2, by, day, NONE, &w.says, NONE);
            }
        }
        if seen {
            self.spoken_of(p, -0.12);
            self.is_told(p, day, 0.35, "was seen stealing".into());
        }
        self.learns_by_hand(p, w);
        self.is_known_of(way, p, of.purse(), much, what.unwrap_or(NONE), left, day);
        Ok(())
    }
    // One of the other ways: a cart of goods, a night on the coast, a pamphlet, a stake. `went`: how well, 0 to 255
    pub(super) fn does_a_way(&mut self, a: &Act, way: u32, stake: f32, went: u8, left: u16) -> Done {
        let ok = |yes: bool, no: &'static str| if yes { Ok(()) } else { Err(no) };
        let (p, day, w) = (a.who, a.day, self.way(way)?);
        ok(!w.victims(), "is done to somebody")?;
        ok((w.age.0..w.age.1 + 8.0).contains(&self.age(p, day)), "is not for somebody of that age")?;
        let has = self.purse_on(p, day);
        let before = self.line.acts.iter().filter(|b| b.who == p && b.day < day && b.day >= self.now() && matches!(b.what, What::Does { way: k, .. } if k == way)).count() as f32;
        // what it needs to begin with is spent once a year, what is put at stake each time
        let first = if w.on_stake == (0.0, 0.0) && before == 0.0 { w.stake.0 } else { 0.0 };
        let stake = if w.on_stake == (0.0, 0.0) { 0.0 } else { stake.clamp(w.stake.0, w.stake.1.max(w.stake.0)) };
        ok(stake.is_finite() && has >= first + stake, "has not enough money")?;
        self.pays_on(Where::Purse(p), Where::Shops, first, day);
        let (go, knows) = (went as f32 / 255.0, self.knack(p, w));
        let brake = A_YEAR / (A_YEAR + before) / A_YEAR;
        let place = self.place(p);
        let of = &self.places[place as usize];
        let from = match w.from { From::Chest => Where::Chest(place), From::Abroad => Where::Outside, _ => Where::Shops };
        let others = self.doings.going.iter().filter(|g| g.way == way && self.place(g.who) == place).count() as f32 + 1.0;
        // (most inventions are none: that is settled for the year, and one sees it only by trying)
        let works = w.works >= 1.0 || self.dice(0x3a75_0004, self.key(p) ^ way, self.year).luck(w.works);
        let mut much = works as u32 as f32 * lerp(w.earns.0, w.earns.1, go * go.max(0.3)) * (0.55 + 0.45 * knows) * (w.room * of.pop as f32 / 1000.0 / others).min(1.0) * brake;
        if from == Where::Chest(place) {
            much = much.min(of.chest * 0.2);
        }
        self.pays_on(from, Where::Purse(p), much, day);
        let r = (w.on_stake.0 * (0.6 + 0.8 * knows) + w.on_stake.1 * (go * 4.0 - 2.0)) * brake;
        if stake > 0.0 {
            if r > 0.0 { self.pays_on(Where::Outside, Where::Purse(p), stake * r, day); } else { self.pays_on(Where::Purse(p), Where::Outside, stake * (-r).min(1.0), day); }
        }
        if w.dues > 0.0 {
            self.pays(Where::Chest(place), Where::Shops, much * w.dues);
        }
        self.learns_by_hand(p, w);
        if w.law > 0 {
            self.is_known_of(way, p, Where::Chest(place), much * w.dues, NONE, left, day);
        }
        Ok(())
    }
    pub(super) fn kills(&mut self, c: &'static Cards, a: &Act, q: u32, how: How, left: u16, calls: &mut [Call], out: &mut Vec<Call>) -> Done {
        let (p, day, seen) = (a.who, a.day, left & FACE != 0);
        if q == p || !self.is_there(q, day) {
            return Err("is not there");
        }
        // (whoever gains by it is the first one people think of)
        if self.after(q, day).iter().any(|h| h.who == p) || self.next_of(q, self.all[q as usize].partner, day).contains(&p) {
            self.suspected(p, 0.4);
        }
        let near: Vec<u32> = { let x = &self.all[q as usize]; [x.partner, x.mother, x.father].into_iter().chain(x.kids.iter().copied()).filter(|k| *k != NONE && *k != p).collect() };
        let (cause, text) = match (how, seen) { (How::Road, true) => (Cause::Accident, "under the wheels of {by}"), (How::Road, false) => (Cause::Accident, "under the wheels"), (_, true) => (Cause::Killed, "at the hands of {by}"), _ => (Cause::Killed, "at the hands of a stranger") };
        self.fall(c, &[Dying { who: q, day, late: a.late, cause, what: None, text, by: if seen { p } else { NONE } }], calls, out);
        if seen {
            for k in near {
                if self.all[k as usize].died != ALIVE {
                    continue;
                }
                self.lives.tie(p, k, -0.9);
                self.mark(k, ANGER, thing("family"), 0.7, day, p, "{by} has their blood on the hands", NONE);
            }
            self.spoken_of(p, -0.5);
            let t = format!("killed {}", self.called(q));
            self.is_told(p, day, 1.0, t);
        }
        self.is_known_of(cards::key("killing"), p, Where::Purse(q), 0.0, NONE, left, day);
        Ok(())
    }

    // ---- What becomes of it
    // Something of it was left behind: there is a case, and it comes up this year or later
    #[allow(clippy::too_many_arguments)]
    fn is_known_of(&mut self, way: u32, p: u32, of: Where, much: f32, what: u32, left: u16, day: i32) {
        let left = left & (1 << PIECES.len()) - 1;
        if left == 0 {
            return;
        }
        let id = self.case(way, p, of, much, what, left, day);
        self.comes_up(id);
    }
    fn comes_up(&mut self, id: u32) {
        let Some(day) = self.doings.cases.iter().position(|c| c.id == id).and_then(|i| self.asked_on(i)) else { return };
        self.line.courts.push((day, id));
        self.line.courts.sort_by_key(|c| std::cmp::Reverse(*c)); // (the last one is the next one)
    }
    // at the beginning of a year: what was done before, and nobody has had to answer for yet
    pub(super) fn cases_open(&mut self) {
        self.line.courts.clear();
        for id in self.doings.cases.iter().filter(|c| self.ours(c.by) && c.to == ALIVE).map(|c| c.id).collect::<Vec<_>>() {
            self.comes_up(id);
        }
    }
    pub(super) fn is_asked(&mut self, id: u32) {
        let Some(i) = self.doings.cases.iter().position(|c| c.id == id) else { return };
        let mut folk: Vec<Vec<u32>> = vec![vec![]; self.places.len()];
        self.living.iter().filter(|p| self.all[**p as usize].died == ALIVE).for_each(|p| folk[self.place(*p) as usize].push(*p));
        self.asked_about(i, &folk);
        self.heirs();
    }
    // What was stolen goes back to whom it belongs: the thing itself, if they still have it, else what it was worth
    pub(in crate::people) fn given_back(&mut self, held: u32, to: Where, what: u32, much: f32, day: i32) {
        match self.line.things.iter().position(|t| (t.who, t.what) == (held, what)).filter(|_| what != NONE) {
            Some(i) => {
                self.line.things.remove(i);
                self.pays_on(Where::Shops, to, much, day);
            }
            None => { self.pays_on(Where::Purse(held), to, much, day); }
        }
    }
    // Whoever is played loses the work, not what is theirs: somebody else leads their business until they are free
    pub(in crate::people) fn is_put_away(&mut self, p: u32, day: i32, says: String) {
        self.is_told(p, day, 1.0, says);
        let f = self.all[p as usize].job;
        let own = f != NONE && self.firms[f as usize].owner == p && !TRADES[self.firms[f as usize].kind as usize].public;
        self.turns(p, day, |s| s.frees(p, day, Why::Sacked));
        if own {
            self.line.trust.push((f, p));
        }
    }
    // Money that moves on a day in the middle of the year: whoever is played has it from then on, or not any more
    pub(in crate::people) fn pays_on(&mut self, from: Where, to: Where, much: f32, day: i32) -> f32 {
        if let Where::Purse(p) = from {
            self.scrapes(p, much.min(self.purse_on(p, day)), day);
        }
        let much = self.pays(from, to, much);
        if !self.line.purses.is_empty() && much > 0.0 {
            for (w, n) in [(from, -much), (to, much)] {
                if let Where::Purse(p) = w { self.line.paid.push((day, p, n, false)) }
            }
        }
        much
    }
    // What stays behind when somebody does that, by their card and by how much they know of it. For whoever cannot see it for themselves
    pub(super) fn stays_behind(&self, p: u32, way: u32, day: i32) -> u16 {
        self.way(way).map_or(0, |w| self.leaves_behind(p, w, &mut self.dice(0x1ef7, self.key(p) ^ way, day)))
    }
}
