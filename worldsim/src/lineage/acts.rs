// What somebody who is played does: one list of acts for everything, each with its day. Whatever cannot be is refused, with a reason one can show,
// and changes nothing. Money only goes from one to another.
use super::*;
use crate::people::jobs::EVENTS;
use crate::people::ledger::Where;
use crate::people::trades::TRADES;
use crate::people::work::Why;

const STAKE: f32 = 0.3; // what one needs at least to open a business: half a year's pay goes into it, or as much of that as there is (work.rs)
const LENT: f32 = 0.06; // a year, for what somebody owes
const LIKES: f32 = 0.3; // from here on somebody can think of marrying

// who gives or gets money: somebody, the till of a business, or the chest of a place
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Side { Person(u32), Firm(u32), Place(u32) }
// what the day itself can do to somebody: the books only hear of it afterwards
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum How { Killed, Accident, Drowned, Fire, Fever, Hunger, Road }
const HOWS: [How; 7] = [How::Killed, How::Accident, How::Drowned, How::Fire, How::Fever, How::Hunger, How::Road];
// Numbers are those of the book: of people, homes, businesses, places. Money is in years' pay
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    Plays,                // from this day on they are played, or
    Leaves,               // no longer
    Meets(u32),           // spends an evening with somebody
    Helps(u32),
    Wrongs(u32),
    Weds(u32),
    Child,                // wants one with whom they are married to
    TakesIn(u32),         // a child that has no parents
    Names([u32; 3]),      // the will: the first of them who is there gets everything (NONE: nobody)
    Works(u32),           // begins at a business
    Quits,
    Opens(u8),            // a business of that kind (trades.rs), where they live
    BuysFirm(u32),
    SellsFirm(u32),
    Leads(u32),           // takes over what somebody else has led for them
    Moves(u32),           // with whoever belongs to them, into a home that stands empty
    Buys(u32),            // a house
    Sells(u32),
    Puts(u32, f32),       // money into the till of their business, or
    Draws(u32, f32),      // out of it
    Pays(Side, f32),
    // What is not theirs, by one of the ways to do it: `way` is cards::key of its name, `left` what stayed behind of it, a bit for each of cards::PIECES
    Takes { way: u32, of: Side, much: f32, left: u16 },
    Steals { way: u32, what: u32, worth: f32, of: Side, left: u16 }, // a thing: it is sold with Gives
    Does { way: u32, stake: f32, went: u8, left: u16 }, // a way that nobody has less for but those who buy. How well did it go?
    Borrows(Side, f32),
    Repays(Side, f32),
    Gets { what: u32, worth: f32, price: f32, of: Side }, // a thing
    Gives { what: u32, price: f32, to: Side },
    Day(f32),             // a day that was lived hour by hour: what it brought more than a usual one, or less
    Heeds,                // does something about what threatens them
    Kills(u32, How, u16), // Killed or Road, and what was left behind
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
impl Keep for Side {
    fn put(&self, o: &mut Vec<u8>) {
        let (k, n) = match self { Side::Person(n) => (0u8, n), Side::Firm(n) => (1, n), Side::Place(n) => (2, n) };
        (k, *n).put(o);
    }
    fn get(i: &mut &[u8]) -> Option<Self> {
        let (k, n): (u8, u32) = Keep::get(i)?;
        [Side::Person(n), Side::Firm(n), Side::Place(n)].get(k as usize).copied()
    }
}

// ---- As a line of text, in a saved game: the day, L if it was late, who, what
fn side(s: Side) -> String {
    match s { Side::Person(n) => format!("p{n}"), Side::Firm(n) => format!("f{n}"), Side::Place(n) => format!("c{n}") }
}
fn side_of(t: &str) -> Option<Side> {
    let n = t.get(1..)?.parse().ok()?;
    match t.as_bytes()[0] { b'p' => Some(Side::Person(n)), b'f' => Some(Side::Firm(n)), b'c' => Some(Side::Place(n)), _ => None }
}
impl std::fmt::Display for Act {
    fn fmt(&self, o: &mut std::fmt::Formatter) -> std::fmt::Result {
        use What::*;
        write!(o, "{}{} {} ", self.day, if self.late { "L" } else { "" }, self.who)?;
        match self.what {
            Plays => write!(o, "plays"), Leaves => write!(o, "leaves"), Child => write!(o, "child"), Quits => write!(o, "quits"), Heeds => write!(o, "heeds"), Day(m) => write!(o, "day {m}"),
            Meets(p) => write!(o, "meets {p}"), Helps(p) => write!(o, "helps {p}"), Wrongs(p) => write!(o, "wrongs {p}"), Weds(p) => write!(o, "weds {p}"), TakesIn(p) => write!(o, "takes-in {p}"),
            Names(l) => write!(o, "names {} {} {}", l[0], l[1], l[2]),
            Works(f) => write!(o, "works {f}"), Opens(k) => write!(o, "opens {k}"), BuysFirm(f) => write!(o, "buys-firm {f}"), SellsFirm(f) => write!(o, "sells-firm {f}"), Leads(f) => write!(o, "leads {f}"),
            Moves(h) => write!(o, "moves {h}"), Buys(h) => write!(o, "buys {h}"), Sells(h) => write!(o, "sells {h}"),
            Puts(f, m) => write!(o, "puts {f} {m}"), Draws(f, m) => write!(o, "draws {f} {m}"), Pays(s, m) => write!(o, "pays {} {m}", side(s)),
            Takes { way, of, much, left } => write!(o, "takes {way} {} {much} {left}", side(of)), Steals { way, what, worth, of, left } => write!(o, "steals {way} {what} {worth} {} {left}", side(of)),
            Does { way, stake, went, left } => write!(o, "does {way} {stake} {went} {left}"), Borrows(s, m) => write!(o, "borrows {} {m}", side(s)), Repays(s, m) => write!(o, "repays {} {m}", side(s)),
            Gets { what, worth, price, of } => write!(o, "gets {what} {worth} {price} {}", side(of)), Gives { what, price, to } => write!(o, "gives {what} {price} {}", side(to)),
            Kills(p, how, left) => write!(o, "kills {p} {} {left}", how as u8), Dies(h) => write!(o, "dies {}", h as u8),
        }
    }
}
impl std::str::FromStr for Act {
    type Err = ();
    fn from_str(t: &str) -> Result<Act, ()> {
        fn n<T: std::str::FromStr>(l: &mut std::str::SplitWhitespace) -> Result<T, ()> {
            l.next().ok_or(())?.parse().map_err(|_| ())
        }
        fn s(l: &mut std::str::SplitWhitespace) -> Result<Side, ()> {
            l.next().and_then(side_of).ok_or(())
        }
        // (the number of a way, or its name with - for the spaces)
        fn w(l: &mut std::str::SplitWhitespace) -> Result<u32, ()> {
            let t = l.next().ok_or(())?;
            t.parse().or_else(|_| Some(crate::people::doings::cards::key(&t.replace('-', " "))).filter(|k| crate::people::doings::cards::ways().by(*k).is_some()).ok_or(()))
        }
        fn how(l: &mut std::str::SplitWhitespace) -> Result<How, ()> {
            HOWS.get(n::<usize>(l)?).copied().ok_or(())
        }
        use What::*;
        let l = &mut t.split_whitespace();
        let day = l.next().ok_or(())?;
        let (late, who) = (day.ends_with('L'), n(l)?);
        let day = day.trim_end_matches('L').parse().map_err(|_| ())?;
        let what = match l.next().ok_or(())? {
            "plays" => Plays, "leaves" => Leaves, "child" => Child, "quits" => Quits, "heeds" => Heeds, "day" => Day(n(l)?),
            "meets" => Meets(n(l)?), "helps" => Helps(n(l)?), "wrongs" => Wrongs(n(l)?), "weds" => Weds(n(l)?), "takes-in" => TakesIn(n(l)?),
            "names" => Names([n(l)?, n(l)?, n(l)?]),
            "works" => Works(n(l)?), "opens" => Opens(n(l)?), "buys-firm" => BuysFirm(n(l)?), "sells-firm" => SellsFirm(n(l)?), "leads" => Leads(n(l)?),
            "moves" => Moves(n(l)?), "buys" => Buys(n(l)?), "sells" => Sells(n(l)?),
            "puts" => Puts(n(l)?, n(l)?), "draws" => Draws(n(l)?, n(l)?), "pays" => Pays(s(l)?, n(l)?),
            "takes" => Takes { way: w(l)?, of: s(l)?, much: n(l)?, left: n(l)? }, "steals" => Steals { way: w(l)?, what: n(l)?, worth: n(l)?, of: s(l)?, left: n(l)? },
            "does" => Does { way: w(l)?, stake: n(l)?, went: n(l)?, left: n(l)? }, "borrows" => Borrows(s(l)?, n(l)?), "repays" => Repays(s(l)?, n(l)?),
            "gets" => Gets { what: n(l)?, worth: n(l)?, price: n(l)?, of: s(l)? }, "gives" => Gives { what: n(l)?, price: n(l)?, to: s(l)? },
            "kills" => Kills(n(l)?, how(l)?, n(l)?), "dies" => Dies(how(l)?),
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
        "does not have it" => "You do not have it",
        "has a small one, or one on the way" => "There is a small one already, or one on the way",
        "has done what can be done" => "You have done what can be done",
        "has no work" => "You have no work",
        "has nobody to have one with" => "There is nobody to have one with",
        "has not enough money" => "There is not enough money",
        "is locked up" => "You are locked up",
        "is not theirs" => "That is not yours",
        "is theirs already" => "That is yours already",
        "is not for them to open" => "That is not for you to open",
        "is not for somebody of that age" => "You are not of the age for it",
        "is not to be had from this land" => "There is nothing on this land to make it from",
        "owes enough already" => "You owe enough already",
        "owes them nothing" => "You owe them nothing",
        "works there already" => "You work there already",
        "will not have them back" => "They will not have you back",
        "does not know them well enough" => "You do not know each other well enough",
        "does not see them that way" => "They do not see you that way",
        "does not trust them" => "They do not trust you",
        "no child came of it" => "No child came of it yet",
        "nobody wants to buy it" => "Nobody wants to buy it",
        "nothing is the matter" => "Nothing is the matter",
        _ => return format!("{} {why}", match what { Works(_) | BuysFirm(_) | SellsFirm(_) | Leads(_) | Puts(..) | Draws(..) => "That business", Moves(_) | Buys(_) | Sells(_) => "That house", Meets(_) | Helps(_) | Wrongs(_) | Weds(_) | Kills(..) | TakesIn(_) | Names(_) => "That person", _ => "That" }),
    }.into()
}
impl Side {
    pub(super) fn purse(self) -> Where {
        match self { Side::Person(p) => Where::Purse(p), Side::Firm(f) => Where::Till(f), Side::Place(p) => Where::Chest(p) }
    }
}
pub(super) type Done = Result<(), &'static str>;
impl Sim<'_> {
    pub(super) fn act(&mut self, c: &'static Cards, a: &Act, calls: &mut [Call], out: &mut Vec<Call>) -> Done {
        use What::*;
        let (p, day, cut) = (a.who, a.day, a.cut());
        if !self.is_there(p, day) {
            return Err("is not there any more");
        }
        // what one person can do to another anybody can; the rest is for those who are played
        if !matches!(a.what, Plays | Leaves | Meets(_) | Helps(_) | Wrongs(_) | Pays(..) | Takes { .. } | Kills(..) | Dies(_)) && !self.holds(p) {
            return Err("is not played");
        }
        if !matches!(a.what, Plays | Leaves | Meets(_) | Names(_) | Pays(..) | Repays(..) | Heeds | Dies(_)) && self.locked(p, day).is_some() {
            return Err("is locked up");
        }
        let ok = |yes: bool, no: &'static str| if yes { Ok(()) } else { Err(no) };
        match a.what {
            Plays => {
                ok(self.all[p as usize].died == ALIVE, "has not long to live")?;
                ok(self.age(p, day) >= AGE as f32, "is not of age")?;
                ok(!self.holds(p) && self.line.held.len() < MOST, "is played already")?;
                self.taken_back(c, day, [(p, cut)].into(), &[p].into(), calls, &mut |_| {});
                self.plays(p, true, day)
            }
            Leaves => self.plays(p, false, day),
            Meets(q) => {
                ok(q != p && self.is_there(q, day) && self.age(q, day) >= 4.0, "is not there")?;
                let (x, y) = (&self.all[p as usize].traits, &self.all[q as usize].traits);
                let unlike: f32 = x.iter().zip(y).map(|(a, b)| (*a as f32 - *b as f32).abs()).sum::<f32>() / 80.0;
                let by = 0.17 - 0.22 * unlike + 0.08 * (self.dice(0x3ee7, self.key(p) ^ self.key(q), day).f() - 0.4);
                self.lives.tie(p, q, by);
                Ok(())
            }
            Helps(q) => {
                ok(q != p && self.is_there(q, day), "is not there")?;
                self.lives.tie(p, q, 0.22);
                self.mark(q, JOY, thing("stranger"), 0.3, day, p, "{by} helped when it was needed", NONE);
                self.spoken_of(p, 0.04);
                Ok(())
            }
            Wrongs(q) => {
                ok(q != p && self.is_there(q, day), "is not there")?;
                self.lives.tie(p, q, -0.35);
                self.mark(q, ANGER, thing("stranger"), 0.35, day, p, "what {by} did", NONE);
                self.spoken_of(p, -0.05);
                Ok(())
            }
            Weds(q) => self.weds(c, p, q, day, cut, calls, out),
            Child => self.wants_child(p, day),
            TakesIn(k) => {
                ok(k != p && self.is_there(k, day) && self.all[k as usize].died == ALIVE && self.age(k, day) < 17.0, "is no child")?;
                let x = &self.all[k as usize];
                ok([x.mother, x.father].iter().all(|m| *m == NONE || !self.is_there(*m, day)), "has parents")?;
                ok(!self.line.wards.iter().any(|w| w.0 == k) && !self.all[p as usize].kids.contains(&k), "is with them already")?;
                let home = self.all[p as usize].home;
                self.enter(k, home, day);
                let place = self.homes[home as usize].place;
                self.tell(day, Kind::Taken, k, p, place);
                self.line.wards.push((k, p));
                self.lives.tie(p, k, 0.6);
                self.mark(k, JOY, thing("family"), 0.5, day, p, "{by} took them in", NONE);
                Ok(())
            }
            Names(l) => {
                ok(l.iter().all(|k| *k == NONE || *k != p && self.is_there(*k, day)), "is not there")?;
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
                self.turns(p, day, |s| {
                    s.frees(p, day, Why::Quit);
                    s.start(p, f, day, false);
                });
                Ok(())
            }
            Quits => {
                ok(self.spells.iter().any(|x| x.who == p && x.from <= day && x.to > day), "has no work")?;
                self.turns(p, day, |s| s.frees(p, day, Why::Quit));
                Ok(())
            }
            Opens(k) => {
                let t = TRADES.get(k as usize).ok_or("is no trade")?;
                let place = self.place(p);
                ok(!t.public && self.year >= t.from, "is not for them to open")?;
                ok(self.places[place as usize].suits[k as usize] > 0.3, "is not to be had from this land")?;
                ok(self.purse_on(p, day) >= STAKE, "has not enough money")?;
                // (only what they have on that day can go into it, not what the rest of the year will bring)
                let has = self.purse_on(p, day);
                self.scrapes(p, has, day);
                let later = self.all[p as usize].purse - has;
                let f = self.turns(p, day, |s| {
                    s.frees(p, day, Why::Quit);
                    let had = s.all[p as usize].purse;
                    s.all[p as usize].purse -= later;
                    let f = s.open_firm(k as usize, place, p, day);
                    s.all[p as usize].purse += later;
                    let paid = s.all[p as usize].purse - had;
                    s.line.paid.push((day, p, paid, false));
                    f
                });
                self.is_told(p, day, 0.3, format!("opened {}", self.firm(f)));
                self.mark(p, PRIDE, thing("work"), 0.35, day, NONE, "opened a business of their own", NONE);
                Ok(())
            }
            BuysFirm(f) => {
                let old = self.leader(f, day)?;
                ok(old != p, "is theirs already")?;
                ok(!self.ours(old), "is not for sale")?;
                let (price, much) = (self.price_of(f) * 1.1, self.purse_on(p, day));
                ok(much >= price, "has not enough money")?;
                // (some would never, others are tired of it)
                let q = &self.all[old as usize];
                let tired = 0.35 + 0.02 * (self.age(old, day) - 50.0).max(0.0) + if self.firms[f as usize].money < 0.0 { 0.4 } else { 0.0 } - q.traits[2] as f32 / 90.0;
                ok(self.tie_of(old, p) > -0.3 && self.dice(0xb0f1, self.firms[f as usize].key, self.year).f() < tired, "is not for sale")?;
                self.moves_money(Side::Person(p), Side::Person(old), price, day);
                self.parts_paid(f, old, p, price, day);
                self.turns(p, day, |s| s.turns(old, day, |s| {
                    s.frees(p, day, Why::Quit);
                    s.changes_hands(f, old, p, day);
                }));
                Ok(())
            }
            SellsFirm(f) => {
                ok(self.leader(f, day)? == p, "is not theirs")?;
                let price = self.price_of(f);
                let g = &self.firms[f as usize];
                let near = |q: u32| far(self.places[self.place(q) as usize].at, self.places[g.place as usize].at) <= self.reach();
                let can = |q: u32| { let x = &self.all[q as usize]; q != p && !self.holds(q) && x.died == ALIVE && x.busy < day && (AGE as f32..63.0).contains(&self.age(q, day)) && x.purse >= price && near(q) && (x.job == NONE || self.firms[x.job as usize].owner != q) };
                let new = g.staff.iter().copied().find(|q| can(*q)).or_else(|| self.living.iter().copied().filter(|q| can(*q)).max_by(|a, b| self.all[*a as usize].purse.total_cmp(&self.all[*b as usize].purse).then(b.cmp(a)))).ok_or("nobody wants to buy it")?;
                self.moves_money(Side::Person(new), Side::Person(p), price, day);
                self.parts_paid(f, p, new, price, day);
                self.turns(p, day, |s| s.turns(new, day, |s| {
                    s.stop(new, day, Why::Rose);
                    s.changes_hands(f, p, new, day);
                }));
                Ok(())
            }
            Leads(f) => {
                ok(self.line.trust.contains(&(f, p)), "is not theirs")?;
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
            Puts(f, much) => {
                ok(self.leader(f, day)? == p, "is not theirs")?;
                let g = &self.firms[f as usize];
                ok(g.money + much <= 3.0 * g.staff.len() as f32, "would only lie about there")?;
                self.hands_over(Side::Person(p), Side::Firm(f), much, day)
            }
            Draws(f, much) => {
                ok(self.leader(f, day)? == p, "is not theirs")?;
                self.hands_over(Side::Firm(f), Side::Person(p), much, day)
            }
            Pays(to, much) => {
                self.hands_over(Side::Person(p), to, much, day)?;
                if let Side::Person(q) = to {
                    let by = (much * 0.4 / (0.1 + self.all[q as usize].purse)).min(0.3);
                    self.lives.tie(p, q, by);
                }
                Ok(())
            }
            Takes { way, of, much, left } => self.steals(a, way, of, much, left, None),
            Steals { way, what, worth, of, left } => self.steals(a, way, of, worth, left, Some(what)),
            Does { way, stake, went, left } => self.does_a_way(a, way, stake, went, left),
            Borrows(of, much) => {
                let has = self.has(of, day)?;
                ok(much > 0.0 && has >= much * 1.25, "has not that much to lend")?;
                // against what they have, and what they earn
                let good = 0.8 * (self.riches(p) + self.in_debt(p)) + if self.all[p as usize].job != NONE { 0.4 } else { 0.0 };
                ok(self.in_debt(p) + much <= good, "owes enough already")?;
                if let Side::Person(q) = of {
                    ok(self.tie_of(q, p) > -0.1, "does not trust them")?;
                }
                self.hands_over(of, Side::Person(p), much, day)?;
                match self.line.debts.iter_mut().find(|d| d.who == p && d.to == of) {
                    Some(d) => d.much += much,
                    None => self.line.debts.push(Debt { who: p, to: of, much, since: day }),
                }
                Ok(())
            }
            Repays(to, much) => {
                let i = self.line.debts.iter().position(|d| d.who == p && d.to == to).ok_or("owes them nothing")?;
                let much = much.min(self.line.debts[i].much);
                self.hands_over(Side::Person(p), to, much, day)?;
                self.line.debts[i].much -= much;
                self.line.debts.retain(|d| d.much > 1e-5);
                Ok(())
            }
            Gets { what, worth, price, of } => {
                if price > 0.0 {
                    self.hands_over(Side::Person(p), of, price, day)?;
                }
                self.line.things.push(Thing { who: p, what, worth });
                Ok(())
            }
            Gives { what, price, to } => {
                let i = self.line.things.iter().position(|t| t.who == p && t.what == what).ok_or("does not have it")?;
                if price > 0.0 {
                    self.hands_over(to, Side::Person(p), price, day)?;
                }
                let t = self.line.things.remove(i);
                match to {
                    Side::Person(q) if self.ours(q) => self.line.things.push(Thing { who: q, ..t }),
                    _ => {}
                }
                Ok(())
            }
            // (what they made or spent on it more than on others was bought from them, or by them, by those who sell)
            Day(much) => {
                ok(much.is_finite(), "is no sum")?;
                let much = much.clamp(-self.purse_on(p, day), 0.1);
                self.scrapes(p, -much, day);
                self.line.paid.push((day, p, much, false));
                self.puts(Where::Purse(p), much);
                self.puts(Where::Shops, -much);
                Ok(())
            }
            Heeds => self.heeds(p, day),
            Kills(q, how, left) => self.kills(c, a, q, how, left, calls, out),
            Dies(how) => {
                let (cause, text) = match how { How::Killed => (Cause::Killed, "at the hands of a stranger"), How::Accident => (Cause::Accident, ""), How::Drowned => (Cause::Drowned, ""), How::Fire => (Cause::Fire, ""), How::Fever => (Cause::Fever, ""), How::Hunger => (Cause::Hunger, ""), How::Road => (Cause::Accident, "under the wheels") };
                self.fall(c, &[Dying { who: p, day, late: a.late, cause, what: None, text, by: NONE }], calls, out);
                Ok(())
            }
        }
    }

    // ---- What they all need
    pub(super) fn is_there(&self, p: u32, day: i32) -> bool {
        self.all.get(p as usize).is_some_and(|q| q.born < day && q.died >= day && q.home != NONE)
    }
    fn tie_of(&self, a: u32, b: u32) -> f32 {
        self.lives.minds.get(a as usize).map_or(0.0, |m| m.tie(b))
    }
    pub(super) fn spoken_of(&mut self, p: u32, by: f32) {
        let m = &mut self.lives.minds[p as usize];
        m.name = (m.name + by).clamp(-1.0, 1.0);
    }
    pub(super) fn has(&self, s: Side, day: i32) -> Result<f32, &'static str> {
        match s {
            Side::Person(p) if self.is_there(p, day) => Ok(self.purse_on(p, day)),
            Side::Firm(f) if self.firms.get(f as usize).is_some_and(|f| f.to == ALIVE && f.from <= day) => Ok(self.firms[f as usize].money.max(0.0)),
            Side::Place(p) if (p as usize) < self.places.len() => Ok(self.places[p as usize].chest),
            _ => Err("is not there"),
        }
    }
    // Whoever dies later in the year has left everything to somebody already: what they still give and get is taken from there and goes there
    pub(super) fn stands_for(&self, s: Side) -> Side {
        match s {
            Side::Person(p) if self.all[p as usize].died != ALIVE => self.next_of(p, NONE, self.all[p as usize].died).first().map_or(Side::Place(self.place(p)), |k| Side::Person(*k)),
            _ => s,
        }
    }
    pub(super) fn moves_money(&mut self, from: Side, to: Side, much: f32, day: i32) {
        let (from, to) = (self.stands_for(from), self.stands_for(to));
        self.moves_left(from, to, much, day);
    }
    // the same with what somebody dead leaves
    pub(super) fn moves_left(&mut self, from: Side, to: Side, much: f32, day: i32) {
        if let Side::Person(p) = from {
            self.scrapes(p, much, day);
        }
        for (s, much) in [(from, -much), (to, much)] {
            if let Side::Person(p) = s {
                self.line.paid.push((day, p, much, false));
            }
            self.puts(s.purse(), much);
        }
    }
    // Other work from that day on, or none: the rest of the year pays what that work pays. (What somebody makes is sold, and what they live on is
    // bought: so the other side of both is those who sell)
    pub(super) fn turns<R>(&mut self, p: u32, day: i32, f: impl FnOnce(&mut Self) -> R) -> R {
        let job = self.line.paid_for.iter().find(|x| x.0 == p).map_or(self.all[p as usize].job, |x| x.1);
        let was = self.day_of(p, job).left;
        let r = f(self);
        let now = self.all[p as usize].job;
        let left = (self.now() + YEAR - day).max(0) as f32;
        let much = ((self.day_of(p, now).left - was) * left).max(-self.all[p as usize].purse);
        self.line.paid_for.retain(|x| x.0 != p);
        self.line.paid_for.push((p, now));
        self.puts(Where::Purse(p), much);
        self.puts(Where::Shops, -much);
        self.line.paid.push((day, p, much, true));
        r
    }
    fn hands_over(&mut self, from: Side, to: Side, much: f32, day: i32) -> Done {
        if !(much > 0.0 && much.is_finite()) {
            return Err("is no sum");
        }
        self.has(to, day)?;
        if self.has(from, day)? < much {
            return Err("has not enough money");
        }
        self.moves_money(from, to, much, day);
        Ok(())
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
    // who leads a business on that day: it is theirs, unless it belongs to the place
    pub(super) fn leader(&self, f: u32, day: i32) -> Result<u32, &'static str> {
        let g = self.firms.get(f as usize).filter(|g| g.to == ALIVE && g.from <= day).ok_or("is not open")?;
        if TRADES[g.kind as usize].public || self.line.trust.iter().any(|t| t.0 == f) {
            return Err("is not for sale");
        }
        // (somebody else takes over later in the year: that is settled already)
        Some(g.owner).filter(|p| *p != NONE && self.spells[self.all[*p as usize].spell as usize].from <= day).ok_or("is not for sale")
    }
    // A business is bought or sold as a whole: whoever owned a part of it gets theirs from whoever led it
    fn parts_paid(&mut self, f: u32, old: u32, new: u32, price: f32, day: i32) {
        for x in self.trade.parts.iter().filter(|x| x.firm == f && x.who != new).copied().collect::<Vec<_>>() {
            self.moves_money(Side::Person(old), Side::Person(x.who), price * x.of / 100.0, day);
        }
        self.trade.parts.retain(|x| x.firm != f);
        self.trade.sales.push(firms::Sale { day, firm: f, from: old, to: new, price, of: 100.0 });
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
        let old = self.firms[f as usize].owner;
        self.turns(p, day, |s| {
            s.frees(p, day, Why::Rose);
            if old == NONE {
                s.start(p, f, day, true);
            } else {
                let day = day.max(s.all[old as usize].busy);
                s.changes_hands(f, old, p, day);
                s.start(old, f, day, false); // who has done it so far stays on
            }
        });
    }
    pub(super) fn plays(&mut self, p: u32, on: bool, day: i32) -> Done {
        if !on {
            self.line.held.retain(|q| *q != p);
            return Ok(());
        }
        if !self.is_there(p, day + 1) || self.age(p, day) < AGE as f32 {
            return Err("is not of age, or not there");
        }
        if self.holds(p) || self.line.held.len() >= MOST {
            return Err("is played already");
        }
        self.line.held.push(p);
        self.lives.played = self.line.held.clone();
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
        ok(q != p && self.is_there(q, day), "is not there")?;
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
        if !self.is_there(d.mother, d.day) || self.all[d.mother as usize].died < ALIVE && self.all[d.mother as usize].died <= d.day {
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
        let small: Vec<u32> = self.line.wards.iter().filter(|w| (w.1 == p || w.1 == with) && self.all[w.0 as usize].home == self.all[p as usize].home && self.all[w.0 as usize].partner == NONE).map(|w| w.0).collect();
        who.extend(small.into_iter().filter(|k| !self.holds(*k)));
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

    // ---- New Year: what is owed costs something. Who cannot pay owes more, and whoever has lent it takes a house in the end
    pub(super) fn dues(&mut self, start: i32) {
        let l = std::mem::take(&mut self.line.debts);
        for mut d in l {
            if self.all[d.who as usize].died != ALIVE {
                continue;
            }
            // (whoever has lent it is dead, or closed: it is owed to who comes after them)
            d.to = match d.to {
                Side::Person(q) if self.all[q as usize].died != ALIVE => match self.next_of(q, NONE, self.all[q as usize].died).first() { Some(k) if *k != d.who => Side::Person(*k), Some(_) => continue, None => Side::Place(self.place(q)) },
                Side::Firm(f) if self.firms[f as usize].to != ALIVE => Side::Place(self.firms[f as usize].place),
                s => s,
            };
            let due = d.much * LENT;
            let paid = due.min(self.all[d.who as usize].purse);
            if paid > 0.0 {
                self.moves_money(Side::Person(d.who), d.to, paid, start);
            }
            d.much += due - paid;
            if paid < due && start - d.since > 3 * YEAR {
                if let Some(h) = self.all[d.who as usize].owns.iter().copied().max_by(|a, b| self.worth(*a).total_cmp(&self.worth(*b)).then(b.cmp(a))) {
                    let much = self.worth(h).min(d.much);
                    let to = match d.to { Side::Person(q) => q, Side::Firm(f) => self.firms[f as usize].owner, Side::Place(_) => NONE };
                    self.gets(h, to, start, much, Got::Bought);
                    if self.homes[h as usize].who.contains(&d.who) && to != NONE {
                        self.lets(h, d.who, start);
                    }
                    d.much -= much;
                }
            }
            if d.much > 1e-5 {
                self.line.debts.push(d);
            }
        }
    }
}
