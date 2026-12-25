// What somebody who is played does: one list of acts for everything, each with its day. Whatever cannot be is refused, with a reason one can show,
// and changes nothing. Money only goes from one to another.
use super::*;
use crate::people::jobs::EVENTS;
use crate::people::trades::TRADES;
use crate::people::work::Why;

const STAKE: f32 = 0.5; // what a new business has in the till, from whoever opens it
const LIKES: f32 = 0.3; // from here on somebody can think of marrying

// who gives or gets money: somebody, the chest of a place, or what is kept for a child (will.rs)
#[derive(Clone, Copy)]
pub(super) enum Side { Person(u32), Place(u32), Kept(u32) }
// what the day itself can do to somebody: the books only hear of it afterwards
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum How { Killed, Accident, Drowned, Fire, Fever }
const HOWS: [How; 5] = [How::Killed, How::Accident, How::Drowned, How::Fire, How::Fever];
// Numbers are those of the book: of people, homes, businesses
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Plays,                // from this day on they are played
    Meets(u32),           // spends an evening with somebody
    Weds(u32),
    Child,                // wants one with whom they are married to
    Names([u32; 3]),      // the will: the first of them who is there gets everything (NONE: nobody)
    Works(u32),           // begins at a business
    Quits,
    Opens(u8),            // a business of that kind (trades.rs), where they live
    Leads(u32),           // takes over what somebody else has led for them
    Moves(u32),           // with whoever belongs to them, into a home that stands empty
    Buys(u32),            // a house
    Sells(u32),
    Heeds,                // does something about what threatens them
    Dies(How),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Act { pub day: i32, pub late: bool, pub who: u32, pub what: What } // `late`: so late that what was to be on that day has been
impl Act {
    pub fn new(day: i32, who: u32, what: What) -> Act {
        Act { day, late: false, who, what }
    }
    // the first day that knows of it
    pub(super) fn cut(&self) -> i32 {
        self.day + self.late as i32
    }
}

// ---- As a line of text, in a saved game: the day, L if it was late, who, what
impl std::fmt::Display for Act {
    fn fmt(&self, o: &mut std::fmt::Formatter) -> std::fmt::Result {
        use What::*;
        write!(o, "{}{} {} ", self.day, if self.late { "L" } else { "" }, self.who)?;
        match self.what {
            Plays => write!(o, "plays"), Child => write!(o, "child"), Quits => write!(o, "quits"), Heeds => write!(o, "heeds"),
            Meets(p) => write!(o, "meets {p}"), Weds(p) => write!(o, "weds {p}"),
            Names(l) => write!(o, "names {} {} {}", l[0], l[1], l[2]),
            Works(f) => write!(o, "works {f}"), Opens(k) => write!(o, "opens {k}"), Leads(f) => write!(o, "leads {f}"),
            Moves(h) => write!(o, "moves {h}"), Buys(h) => write!(o, "buys {h}"), Sells(h) => write!(o, "sells {h}"),
            Dies(h) => write!(o, "dies {}", h as u8),
        }
    }
}
impl std::str::FromStr for Act {
    type Err = ();
    fn from_str(t: &str) -> Result<Act, ()> {
        fn n<T: std::str::FromStr>(l: &mut std::str::SplitWhitespace) -> Result<T, ()> {
            l.next().ok_or(())?.parse().map_err(|_| ())
        }
        use What::*;
        let l = &mut t.split_whitespace();
        let day = l.next().ok_or(())?;
        let (late, who) = (day.ends_with('L'), n(l)?);
        let day = day.trim_end_matches('L').parse().map_err(|_| ())?;
        let what = match l.next().ok_or(())? {
            "plays" => Plays, "child" => Child, "quits" => Quits, "heeds" => Heeds,
            "meets" => Meets(n(l)?), "weds" => Weds(n(l)?),
            "names" => Names([n(l)?, n(l)?, n(l)?]),
            "works" => Works(n(l)?), "opens" => Opens(n(l)?), "leads" => Leads(n(l)?),
            "moves" => Moves(n(l)?), "buys" => Buys(n(l)?), "sells" => Sells(n(l)?),
            "dies" => Dies(*HOWS.get(n::<usize>(l)?).ok_or(())?),
            _ => return Err(()),
        };
        Ok(Act { day, late, who, what })
    }
}

// Why nothing came of it, as it is said to whoever is played
pub fn why_not(what: What, why: &str) -> String {
    use What::*;
    match why {
        "cannot pay the rent" => "You cannot pay the rent",
        "has a small one, or one on the way" => "There is a small one already, or one on the way",
        "has done what can be done" => "You have done what can be done",
        "has no work" => "You have no work",
        "has nobody to have one with" => "There is nobody to have one with",
        "has not enough money" => "There is not enough money",
        "is not theirs" => "That is not yours",
        "is theirs already" => "That is yours already",
        "is not for them to open" => "That is not for you to open",
        "is not to be had from this land" => "There is nothing on this land to make it from",
        "works there already" => "You work there already",
        "will not have them back" => "They will not have you back",
        "does not know them well enough" => "You do not know each other well enough",
        "does not see them that way" => "They do not see you that way",
        "no child came of it" => "No child came of it yet",
        "nobody wants to buy it" => "Nobody wants to buy it",
        "nothing is the matter" => "Nothing is the matter",
        _ => return format!("{} {why}", match what { Works(_) | Leads(_) => "That business", Moves(_) | Buys(_) | Sells(_) => "That house", Meets(_) | Weds(_) | Names(_) => "That person", _ => "That" }),
    }.into()
}
type Done = Result<(), &'static str>;
impl Sim<'_> {
    pub(super) fn act(&mut self, c: &'static Cards, a: &Act, calls: &mut [Call], out: &mut Vec<Call>) -> Done {
        use What::*;
        let (p, day, cut) = (a.who, a.day, a.cut());
        if !self.there(p, day) {
            return Err("is not there any more");
        }
        // (what can happen to anybody; the rest is for those who are played)
        if !matches!(a.what, Plays | Meets(_) | Dies(_)) && !self.holds(p) {
            return Err("is not played");
        }
        let ok = |yes: bool, no: &'static str| if yes { Ok(()) } else { Err(no) };
        match a.what {
            Plays => {
                ok(self.all[p as usize].died == ALIVE, "has not long to live")?;
                ok(self.age(p, day) >= AGE as f32, "is not of age")?;
                ok(!self.holds(p) && self.line.held.len() < MOST, "is played already")?;
                self.taken_back(c, day, [(p, cut)].into(), &[p].into(), calls, &mut |_| {});
                self.plays(p, day)
            }
            Meets(q) => {
                ok(q != p && self.there(q, day) && self.age(q, day) >= 4.0, "is not there")?;
                let (x, y) = (&self.all[p as usize].traits, &self.all[q as usize].traits);
                let unlike: f32 = x.iter().zip(y).map(|(a, b)| (*a as f32 - *b as f32).abs()).sum::<f32>() / 80.0;
                let by = 0.17 - 0.22 * unlike + 0.08 * (self.dice(0x3ee7, self.key(p) ^ self.key(q), day).f() - 0.4);
                self.lives.tie(p, q, by);
                Ok(())
            }
            Weds(q) => self.weds(c, p, q, day, cut, calls, out),
            Child => self.wants_child(p, day),
            Names(l) => {
                ok(l.iter().all(|k| *k == NONE || *k != p && self.there(*k, day)), "is not there")?;
                self.line.wills.retain(|w| w.0 != p);
                if l != [NONE; 3] {
                    self.line.wills.push((p, l));
                }
                Ok(())
            }
            Works(f) => {
                let g = self.firms.get(f as usize).ok_or("is not there")?;
                ok(g.to == ALIVE && g.from <= day, "is not open")?;
                ok(self.all[p as usize].job != f, "works there already")?;
                ok((g.staff.len() as f32) < g.size.round() + 0.5, "takes nobody on")?;
                ok(self.age(p, self.now() + YEAR - 1) <= 67.0, "takes nobody of that age")?;
                ok(!self.lives.barred(p, f, day), "will not have them back")?;
                ok(far(self.places[self.place(p) as usize].at, self.places[g.place as usize].at) <= self.reach(), "is too far away")?;
                self.frees(p, day, Why::Quit);
                self.start(p, f, day, false);
                Ok(())
            }
            Quits => {
                ok(self.spells.iter().any(|x| x.who == p && x.from <= day && x.to > day), "has no work")?;
                self.frees(p, day, Why::Quit);
                Ok(())
            }
            Opens(k) => {
                let t = TRADES.get(k as usize).ok_or("is no trade")?;
                let place = self.place(p);
                ok(!t.public && self.year >= t.from, "is not for them to open")?;
                ok(self.places[place as usize].suits[k as usize] > 0.3, "is not to be had from this land")?;
                ok(self.purse_on(p, day) >= STAKE, "has not enough money")?;
                self.frees(p, day, Why::Quit);
                // (the books put the same into the till of every new business)
                self.purse_moves(p, -STAKE, day);
                let f = self.open_firm(k as usize, place, p, day);
                self.tells(p, day, 0.3, format!("opened {}", self.firm(f)));
                self.mark(p, PRIDE, thing("work"), 0.35, day, NONE, "opened a business of their own", NONE);
                Ok(())
            }
            Leads(f) => {
                ok(self.line.trust.contains(&(f, p)), "is not theirs")?;
                self.frees(p, day, Why::Quit);
                self.takes_over(p, day);
                Ok(())
            }
            Moves(h) => self.moves_to(p, h, day),
            Buys(h) => {
                let price = self.price_asked(h, p, day)?;
                ok(self.purse_on(p, day) >= price, "has not enough money")?;
                let (old, place) = (self.homes[h as usize].owner, self.homes[h as usize].place);
                self.moves_money(Side::Person(p), if old == NONE { Side::Place(place) } else { Side::Person(old) }, price, day);
                self.gets(h, p, day, price, Got::Bought);
                if self.homes[h as usize].who.contains(&p) {
                    (self.homes[h as usize].rent, self.homes[h as usize].owed) = (0.0, 0.0);
                    self.mark(p, JOY, thing("house"), 0.4, day, NONE, "the house is their own at last", NONE);
                }
                self.landlord(p, day);
                Ok(())
            }
            Sells(h) => {
                ok(self.homes.get(h as usize).is_some_and(|x| x.owner == p && x.since <= day), "is not theirs")?;
                let (price, place) = (self.asked_for(h), self.homes[h as usize].place);
                let to = self.investor(place, h, price, day).filter(|q| *q != p && !self.holds(*q)).ok_or("nobody wants to buy it")?;
                self.moves_money(Side::Person(to), Side::Person(p), price, day);
                self.gets(h, to, day, price, Got::Bought);
                if self.homes[h as usize].who.contains(&p) {
                    self.lets(h, p, day); // they stay, and pay for it
                }
                self.landlord(to, day);
                Ok(())
            }
            Heeds => self.heeds(p, day),
            Dies(how) => {
                let (cause, text) = match how { How::Killed => (Cause::Killed, "at the hands of a stranger"), How::Accident => (Cause::Accident, ""), How::Drowned => (Cause::Drowned, ""), How::Fire => (Cause::Fire, ""), How::Fever => (Cause::Fever, "") };
                self.fall(c, &[Dying { who: p, day, late: a.late, cause, what: None, text, by: NONE }], calls, out);
                Ok(())
            }
        }
    }

    // ---- What they all need
    pub(super) fn there(&self, p: u32, day: i32) -> bool {
        self.all.get(p as usize).is_some_and(|q| q.born < day && q.died >= day && q.home != NONE)
    }
    fn tie_of(&self, a: u32, b: u32) -> f32 {
        self.lives.minds.get(a as usize).map_or(0.0, |m| m.tie(b))
    }
    pub(super) fn purse_moves(&mut self, p: u32, much: f32, day: i32) {
        self.all[p as usize].purse += much;
        if !self.line.purses.is_empty() {
            self.line.paid.push((day, p, much));
        }
    }
    pub(super) fn moves_money(&mut self, from: Side, to: Side, much: f32, day: i32) {
        for (s, much) in [(from, -much), (to, much)] {
            match s {
                Side::Person(p) => self.purse_moves(p, much, day),
                Side::Place(p) => self.places[p as usize].chest += much,
                Side::Kept(p) => match self.line.kept.iter_mut().find(|k| k.0 == p) { Some(k) => k.1 += much, None => self.line.kept.push((p, much)) },
            }
        }
    }
    // They are free of any work from that day on, and of what the rest of the year would have made of it
    pub(super) fn frees(&mut self, p: u32, day: i32, why: Why) {
        while let Some(k) = self.spells.iter().rposition(|x| x.who == p && x.from > day) {
            let (f, from, led) = (self.spells[k].firm, self.spells[k].from, self.spells[k].boss);
            self.no_spell(k);
            if led {
                self.left.push((f, p, from));
            }
        }
        if self.all[p as usize].job != NONE {
            self.stop(p, day, why);
        } else if let Some(x) = self.spells.iter_mut().rev().find(|x| x.who == p && x.to > day) {
            (x.to, x.why) = (day, why);
        }
        self.heirs();
    }
    // What a business is worth: what is in the till, and what those who work there earn it in some years
    pub(super) fn price_of(&self, f: u32) -> f32 {
        let g = &self.firms[f as usize];
        (g.money + 0.5 * g.staff.len() as f32).max(0.3)
    }
    // whoever led it goes, and somebody else leads it from that day on. `new` has no other work
    fn changes_hands(&mut self, f: u32, old: u32, new: u32, day: i32) {
        self.stop(old, day, Why::Quit);
        self.left.retain(|l| l.0 != f);
        self.start(new, f, day, true);
        self.heirs();
    }
    // Everything that was led for them until now, if they lead nothing yet: the first of it
    pub(super) fn takes_over(&mut self, p: u32, day: i32) {
        let leads = { let j = self.all[p as usize].job; j != NONE && self.firms[j as usize].owner == p };
        self.line.trust.retain(|t| self.firms[t.0 as usize].to == ALIVE);
        let Some(i) = self.line.trust.iter().position(|t| t.1 == p).filter(|_| !leads) else { return };
        let (f, _) = self.line.trust.remove(i);
        self.frees(p, day, Why::Rose);
        let old = self.firms[f as usize].owner;
        if old == NONE {
            self.start(p, f, day, true);
        } else {
            self.changes_hands(f, old, p, day.max(self.all[old as usize].busy));
            self.start(old, f, day.max(self.all[old as usize].busy), false); // who has done it so far stays on
        }
    }
    pub(super) fn plays(&mut self, p: u32, day: i32) -> Done {
        if !self.there(p, day + 1) || self.age(p, day) < AGE as f32 {
            return Err("is not of age, or not there");
        }
        if self.holds(p) || self.line.held.len() >= MOST {
            return Err("is played already");
        }
        self.line.held.push(p);
        self.line.wait.retain(|q| *q != p);
        if !self.line.was_played(p) {
            self.line.known.push((p, p));
        }
        self.has_kept(p, day);
        self.takes_over(p, day);
        Ok(())
    }

    // ---- Family
    #[allow(clippy::too_many_arguments)]
    fn weds(&mut self, c: &'static Cards, p: u32, q: u32, day: i32, cut: i32, calls: &mut [Call], out: &mut Vec<Call>) -> Done {
        let ok = |yes: bool, no: &'static str| if yes { Ok(()) } else { Err(no) };
        ok(q != p && self.there(q, day), "is not there")?;
        let (x, y) = (&self.all[p as usize], &self.all[q as usize]);
        ok(x.partner == NONE && x.free < day, "is married")?;
        // (a wedding later in the year has not been yet)
        let promised = y.partner != NONE && self.events[self.lives.fresh.events..].iter().any(|e| e.kind == Kind::Wed && e.day >= cut && [(e.a, e.b), (e.b, e.a)].contains(&(q, y.partner)));
        ok((y.partner == NONE || promised) && y.free < day, "is married")?;
        ok(y.died == ALIVE, "has other plans")?;
        ok(self.age(q, day) >= 18.0, "is too young")?;
        ok(x.same == y.same && (x.woman != y.woman) != x.same, "does not see them that way")?;
        ok(!self.kin(p, q), "is of the family")?;
        ok(self.tie_of(q, p) >= LIKES, "does not know them well enough")?;
        if !self.holds(q) {
            self.taken_back(c, day, [(q, cut)].into(), &[q].into(), calls, &mut |_| {});
        }
        (self.all[p as usize].partner, self.all[q as usize].partner) = (q, p);
        let home = self.all[if !self.at_parents(p) || self.at_parents(q) { p } else { q } as usize].home;
        for k in [p, q] {
            if self.all[k as usize].home != home {
                let l = self.with_kids(k);
                self.shift(&l, home, day);
            }
        }
        let place = self.homes[home as usize].place;
        self.tell(day, Kind::Wed, p, q, place);
        self.lives.tie(p, q, 0.4);
        for (a, b) in [(p, q), (q, p)] {
            self.mark(a, JOY, thing("family"), 0.55, day, b, "married {by}", NONE);
        }
        self.starts(c, EVENTS.iter().position(|e| *e == "wedding").unwrap(), On { other: q, ..self.on(p) }, day, NONE, 0, out);
        Ok(())
    }
    fn wants_child(&mut self, p: u32, day: i32) -> Done {
        let q = self.all[p as usize].partner;
        if q == NONE || self.all[p as usize].woman == self.all[q as usize].woman {
            return Err("has nobody to have one with");
        }
        let (mother, father) = if self.all[p as usize].woman { (p, q) } else { (q, p) };
        let a = self.age(mother, day);
        if self.line.due.iter().any(|d| d.mother == mother) || self.all[mother as usize].birth > day - 300 {
            return Err("has a small one, or one on the way");
        }
        let luck = if a < 30.0 { 0.85 } else if a < 35.0 { 0.75 } else if a < 40.0 { 0.5 } else if a < 44.5 { 0.18 } else { 0.0 };
        let mut d = self.dice(0xdbe5, self.key(mother), day);
        if !d.luck(luck) {
            return Err("no child came of it");
        }
        self.line.due.push(Due { day: day + 262 + d.below(22) as i32, mother, father });
        Ok(())
    }
    pub(super) fn is_born(&mut self, c: &'static Cards, d: Due, out: &mut Vec<Call>) {
        if !self.there(d.mother, d.day) || self.all[d.mother as usize].died < ALIVE && self.all[d.mother as usize].died <= d.day {
            return;
        }
        let mut luck = self.dice(0xb0b1, self.key(d.mother), d.day);
        for _ in 0..1 + luck.luck(0.012) as u32 {
            let k = self.child(d.mother, d.father, d.day);
            self.lives.minds.resize(self.all.len(), lives::Mind::new());
            for p in [d.mother, d.father] {
                self.mark(p, JOY, thing("child"), 0.4, d.day, k, "{by} was born", NONE);
                self.lives.tie(p, k, 0.5);
            }
            self.starts(c, EVENTS.iter().position(|e| *e == "birth").unwrap(), On { other: k, ..self.on(d.mother) }, d.day, NONE, 0, out);
        }
        self.lives.born = self.all.len();
        self.all[d.mother as usize].busy = self.all[d.mother as usize].busy.max(d.day);
        if luck.luck(lerp(0.010, 0.0001, self.era(60, 250))) && !self.looms(d.mother, d.day, Cause::Childbirth, None) {
            self.lives.fallen.push(Dying { who: d.mother, day: d.day, late: true, cause: Cause::Childbirth, what: None, text: "", by: NONE });
            self.lives.fallen.sort_by_key(|f| std::cmp::Reverse((f.cut(), f.day)));
        }
    }

    // ---- Houses
    // what the owner asks for it
    pub(super) fn price_asked(&self, h: u32, p: u32, day: i32) -> Result<f32, &'static str> {
        let x = self.homes.get(h as usize).filter(|x| x.to == ALIVE && x.from <= day).ok_or("does not stand")?;
        if x.owner == p {
            return Err("is theirs already");
        }
        let settled = self.deals.iter().rev().take_while(|d| d.day >= self.now()).any(|d| d.home == h && d.day > day && d.how.owns());
        if x.owner != NONE && (self.ours(x.owner) || self.all[x.owner as usize].home == h || self.tie_of(x.owner, p) < -0.4) || x.since > day || settled {
            return Err("is not for sale");
        }
        Ok(self.asked_for(h) * if x.owner == NONE { 0.5 } else if self.keeps(x.owner) { 1.3 } else { 1.0 })
    }
    fn moves_to(&mut self, p: u32, h: u32, day: i32) -> Done {
        let x = self.homes.get(h as usize).filter(|x| x.to == ALIVE && x.from <= day).ok_or("does not stand")?;
        let with = self.all[p as usize].partner;
        let own = x.owner != NONE && (x.owner == p || x.owner == with);
        // (whoever is going to live there this year has it already)
        if self.all[p as usize].home == h || !x.who.is_empty() || x.free > day {
            return Err("is not empty");
        }
        if x.owner == NONE {
            return Err("belongs to the parish, and nobody lets it");
        }
        let rent = self.asked_for(h) * homes::RENT;
        if !own && rent > 0.1 * self.purse_on(p, day) + if self.all[p as usize].job != NONE { 0.12 } else { 0.0 } {
            return Err("cannot pay the rent");
        }
        let mut who = self.with_kids(p);
        if with != NONE && self.all[with as usize].home == self.all[p as usize].home {
            for k in self.with_kids(with) {
                if !who.contains(&k) {
                    who.push(k);
                }
            }
        }
        self.shift(&who, h, day);
        if own {
            (self.homes[h as usize].rent, self.homes[h as usize].owed) = (0.0, 0.0);
        } else {
            self.lets(h, p, day);
        }
        Ok(())
    }

    // ---- What threatens
    fn heeds(&mut self, p: u32, day: i32) -> Done {
        let Some(i) = self.line.omens.iter().position(|o| o.who == p && o.warns <= day && o.day >= day) else { return Err("nothing is the matter") };
        if self.line.omens[i].tried {
            return Err("has done what can be done");
        }
        let o = &self.line.omens[i];
        let late = self.era(110, 285);
        let help = match o.cause {
            Cause::Accident | Cause::Drowned | Cause::Fire | Cause::Flood | Cause::Killed | Cause::None => 0.92,
            Cause::Hunger => if self.purse_on(p, day) > 0.05 { 0.95 } else { 0.2 },
            Cause::Fever | Cause::Infancy => lerp(0.30, 0.90, late),
            Cause::Plague => lerp(0.20, 0.75, late),
            Cause::Childbirth => lerp(0.30, 0.95, late),
            Cause::Heart => lerp(0.15, 0.65, late),
            Cause::Age => (lerp(0.30, 0.55, late) - (self.age(p, day) - 70.0).max(0.0) * 0.015).max(0.05),
        };
        let luck = self.dice(0x4eed, self.key(p), o.day).f() < help;
        let o = Omen { tried: true, ..self.line.omens.remove(i) };
        self.line.warned.retain(|w| (w.who, w.day) != (p, o.day));
        if !luck {
            self.line.warned.push(o.clone());
            self.line.omens.push(o);
        }
        Ok(())
    }

}
