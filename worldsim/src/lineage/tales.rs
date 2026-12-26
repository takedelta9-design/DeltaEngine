// What is to be told of the lives that were played. All of it is read from the books, nothing is made up: a life is what is written down about
// somebody there. And what is left of them in the world: where they lie, which houses are still theirs, who still speaks of them.
use super::line::{Came, Life, Line, Now, Stop};
use super::*;
use crate::people::book::{ad, count, crowns, upper, CROWNS};
use crate::people::trades::TRADES;
use crate::people::work::Why;

// one thing that was in a life
#[derive(Clone, Debug)]
pub struct Told { pub day: i32, pub weight: f32, pub text: String }
fn cause_of(c: Cause) -> &'static str {
    match c {
        Cause::None => "",
        Cause::Infancy | Cause::Fever => "of a fever",
        Cause::Accident => "in an accident",
        Cause::Childbirth => "in childbirth",
        Cause::Drowned => "by drowning",
        Cause::Heart => "of a weak heart",
        Cause::Age => "of old age",
        Cause::Plague => "of what went round",
        Cause::Hunger => "of hunger",
        Cause::Fire => "in a fire",
        Cause::Flood => "in the flood",
        Cause::Killed => "at the hands of somebody else",
    }
}
fn small(n: usize) -> String {
    ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"].get(n).map_or_else(|| n.to_string(), |s| s.to_string())
}

impl Sim<'_> {
    pub(super) fn first_name(&self, p: u32) -> String {
        self.called(p).split(' ').next().unwrap_or("").into()
    }
    // everything the books know of somebody between two days
    pub(super) fn went_through(&self, p: u32, from: i32, to: i32) -> Vec<Told> {
        let mut o: Vec<Told> = vec![];
        let mut say = |day: i32, weight: f32, text: String| if (from..=to).contains(&day) { o.push(Told { day, weight, text }) };
        let q = &self.all[p as usize];
        for e in &self.events {
            match e.kind {
                Kind::Wed if e.a == p || e.b == p => say(e.day, 0.9, format!("married {}", self.called(if e.a == p { e.b } else { e.a }))),
                Kind::Taken if e.b == p => say(e.day, 0.7, format!("took in {}, {} years old", self.called(e.a), self.age(e.a, e.day) as i32)),
                Kind::Taken if e.a == p => say(e.day, 0.9, format!("was taken in by {}", self.called(e.b))),
                Kind::Move if e.a == p => say(e.day, 0.4, format!("moved to {}", self.places[e.place as usize].name)),
                _ => {}
            }
        }
        for k in &q.kids {
            let x = &self.all[*k as usize];
            say(x.born, 0.8, format!("{} was born", self.first_name(*k)));
            if x.died != ALIVE {
                say(x.died, 0.9, format!("lost {}, {} years old", self.first_name(*k), self.age(*k, x.died) as i32));
            }
        }
        for m in [q.mother, q.father, q.last].into_iter().filter(|m| *m != NONE) {
            let x = &self.all[m as usize];
            if x.died != ALIVE {
                let who = if m == q.last { String::new() } else { format!("{} {}, ", if q.woman { "her" } else { "his" }, if x.woman { "mother" } else { "father" }) };
                say(x.died, 0.85, format!("lost {who}{}", self.called(m)));
            }
        }
        for m in [q.mother, q.father].into_iter().filter(|m| *m != NONE).take(1) {
            for k in self.all[m as usize].kids.iter().filter(|k| **k != p) {
                let x = &self.all[*k as usize];
                say(x.born, 0.5, format!("got a {}, {}", if x.woman { "sister" } else { "brother" }, self.first_name(*k)));
            }
        }
        let mut led: Vec<u32> = vec![];
        for x in self.spells.iter().filter(|x| x.who == p) {
            let (f, g) = (self.firm(x.firm), &self.firms[x.firm as usize]);
            if g.founder == p && x.from == g.from {
                say(x.from, 1.0, format!("opened {f}"));
            } else if x.boss {
                say(x.from, 0.9, format!("took over {f}"));
            } else if !led.contains(&x.firm) {
                say(x.from, 0.4, format!("began at {f}"));
            }
            led.push(x.firm);
            match x.why {
                Why::Closed if x.boss => say(x.to, 0.9, format!("{f} went under")),
                Why::Closed => say(x.to, 0.45, format!("lost the work when {f} closed")),
                Why::LetGo => say(x.to, 0.4, format!("was let go by {f}")),
                Why::Old if !x.boss => say(x.to, 0.6, format!("was too old for the work at {f}")),
                Why::Sacked => say(x.to, 0.6, format!("was thrown out of {f}")),
                Why::Quit if x.boss => say(x.to, 0.6, format!("gave up {f}")),
                _ => {}
            }
        }
        let (mut whose, mut bought): (HashMap<u32, u32>, i32) = Default::default();
        for d in &self.deals {
            let place = || self.places[self.homes[d.home as usize].place as usize].name.clone();
            let much = |v: f32| crowns(v * CROWNS);
            let old = if d.how.owns() { whose.insert(d.home, d.to).unwrap_or(NONE) } else { NONE };
            if d.to == p {
                match d.how {
                    Got::Bought if self.homes[d.home as usize].who.contains(&p) || self.went_to(p, d.home) => say(d.day, 0.85, format!("bought the house in {} they lived in, for {}", place(), much(d.price))),
                    // (nobody tells of every one)
                    Got::Bought => say(d.day, { bought += 1; if bought > 2 { 0.3 } else { 0.6 } }, format!("bought a house in {} for {}", place(), much(d.price))),
                    Got::Built => say(d.day, 0.9, format!("had a house built in {} for {}", place(), much(d.price))),
                    Got::Left => say(d.day, 0.6, format!("was left a house in {}", place())),
                    Got::Out => say(d.day, 0.9, "was put out of the house".into()),
                    _ => {}
                }
            } else if old == p && d.how == Got::Bought {
                say(d.day, 0.5, format!("sold a house in {} for {}", place(), much(d.price)));
            }
        }
        for c in self.cases.iter().filter(|c| c.who == p && c.day != fallen::NEVER) {
            say(c.shows, 0.3, format!("had the {}", GERMS[self.strains[c.strain as usize].germ as usize].name));
        }
        for t in self.line.tales.iter().filter(|t| t.about == p && !t.text.starts_with("opened ")) {
            say(t.day, 1.0, t.text.clone());
        }
        // (the same thing once a year is enough)
        o.sort_by(|a, b| a.day.cmp(&b.day).then(a.text.cmp(&b.text)));
        o.dedup_by(|a, b| a.text == b.text && a.day - b.day < YEAR);
        // (nor does anybody tell of work they had for a week)
        let work: Vec<i32> = o.iter().filter(|t| t.text.starts_with("began at ")).map(|t| t.day).collect();
        o.retain(|t| !t.text.starts_with("began at ") || !work.iter().any(|d| *d > t.day && *d < t.day + 30));
        o
    }
    fn went_to(&self, p: u32, h: u32) -> bool {
        self.all[p as usize].home == h
    }
    // The days of this year, from that one on, that count for somebody: what happens to them and theirs, what threatens them, and a child of age
    pub(super) fn halts(&self, p: u32, from: i32) -> Vec<Stop> {
        let end = self.now() + YEAR - 1;
        let she = |p: u32| if self.all[p as usize].woman { "she" } else { "he" };
        let mut o: Vec<Stop> = self.went_through(p, from, end).into_iter().filter(|t| t.weight >= 0.35).map(|t| {
            let own = t.text.contains(" was born") || t.text.contains(" went under");
            Stop { day: t.day, who: p, loud: t.weight >= 0.55, text: if own { t.text } else { t.text.strip_prefix("was ").map_or(format!("You {}", t.text), |t| format!("You were {t}")) }.replace("their own", "your own").replace("lost her ", "lost your ").replace("lost his ", "lost your ") }
        }).collect();
        for w in self.line.warned.iter().filter(|w| w.who == p && !w.tried && (from..=end).contains(&w.warns)) {
            o.push(Stop { day: w.warns, who: p, loud: true, text: format!("Take care: {} {}", self.first_name(p), w.sign()) });
        }
        if let Some(day) = self.locked(p, from).filter(|d| *d <= end) {
            o.push(Stop { day, who: p, loud: true, text: "You are free again".into() });
        }
        // (nobody sleeps through that: they need work, or something to sell)
        if self.purse_on(p, from) >= BROKE {
            if let Some(day) = (from..=end).find(|d| self.purse_on(p, *d) < BROKE) { o.push(Stop { day, who: p, loud: true, text: "There is next to nothing left in the purse".into() }) }
        }
        let q = &self.all[p as usize];
        if q.died < ALIVE && (from..=end).contains(&q.died) {
            o.push(Stop { day: q.died, who: p, loud: true, text: format!("{} died {}, {} years old", self.called(p), cause_of(q.cause), self.age(p, q.died) as i32) });
        }
        for k in &q.kids {
            let x = &self.all[*k as usize];
            for years in [18, 21] {
                let day = x.born + years * YEAR;
                if x.died > day && (from..=end).contains(&day) {
                    o.push(Stop { day, who: p, loud: true, text: format!("{} is {years}{}", self.first_name(*k), if years == 18 { format!(": {} stands in the door", she(*k)) } else { String::new() }) });
                }
            }
            for x in self.spells.iter().filter(|x| x.who == *k && (from..=end).contains(&x.from) && self.age(*k, x.from) >= 18.0) {
                o.push(Stop { day: x.from, who: p, loud: false, text: format!("{} begins at {}", self.first_name(*k), self.firm(x.firm)) });
            }
        }
        // (whom they are married to is ill, and it is not a cold)
        for c in self.cases.iter().filter(|c| c.dies && c.day != fallen::NEVER && (c.who == q.partner || q.kids.contains(&c.who)) && (from..=end).contains(&c.shows)) {
            o.push(Stop { day: c.shows, who: p, loud: true, text: format!("{} has the {}, and it is bad", self.first_name(c.who), GERMS[self.strains[c.strain as usize].germ as usize].name) });
        }
        // what the whole city talks of
        for n in self.news.iter().rev().take_while(|n| n.day >= from - YEAR).filter(|n| n.weight >= 2.0 && (from..=end).contains(&n.day)) {
            o.push(Stop { day: n.day, who: NONE, loud: n.weight >= 2.2, text: n.text.trim_end_matches('.').into() });
        }
        o.sort_by(|a, b| (a.day, !a.loud, &a.text).cmp(&(b.day, !b.loud, &b.text)));
        o.dedup_by(|a, b| a.text == b.text);
        o
    }
    // The next morning on which there is something to say to them: a threat can be seen on its day, everything else is known on the next
    pub(super) fn next_morning(&self, p: u32, today: i32) -> Option<Stop> {
        let known = |s: Stop| if s.text.starts_with("Take care") { s } else { Stop { day: s.day + 1, ..s } };
        self.halts(p, today).into_iter().map(known).filter(|s| s.day > today).min_by_key(|s| (s.day, !s.loud))
    }
    // how somebody stands: what they have, and what that means among all others
    pub(super) fn stands_there(&self, much: f32, at: usize, of: usize) -> String {
        let share = at as f32 / of.max(1) as f32;
        let place = match at { 1 => "the richest of all".into(), 2..=20 => format!("number {at} of {}", thousands(of)), _ if share < 0.5 => format!("richer than {} of 100", ((1.0 - share) * 100.0) as i32), _ => format!("poorer than {} of 100", (share * 100.0) as i32) };
        format!("{}, {place}", crowns(much.max(0.0) * CROWNS))
    }
    // One life, as somebody would tell it on that day
    pub(super) fn tells_life(&self, line: &Line, life: usize, today: i32) -> String {
        let l: &Life = &line.lives[life];
        let (p, q) = (l.who, &self.all[l.who as usize]);
        let she = if q.woman { "she" } else { "he" };
        let end = if q.died == ALIVE { today } else { q.died };
        let name = self.called(p);
        let mut o = format!("{name}, born {}{}", ad(q.born), if q.died == ALIVE { String::new() } else { format!(", died {}", ad(q.died)) });
        o += ".\n";
        // ---- how it began
        let home = &self.places[self.homes[q.home as usize].place as usize].name;
        o += &match l.came {
            Came::First => format!("{} is {} and lives in {home} when it begins in {}, with next to nothing.", self.first_name(p), self.age(p, l.from) as i32, ad(l.from)),
            Came::Heir => {
                let before = line.lives[..life].iter().rev().find(|b| b.player == l.player).unwrap().who;
                let b = &self.all[before as usize];
                let of = if b.kids.contains(&p) { format!("{} of {}", if q.woman { "the daughter" } else { "the son" }, self.called(before)) } else if b.last == p || q.last == before { format!("{} of {}", if q.woman { "the widow" } else { "the widower" }, self.called(before)) } else if self.line.ends.iter().any(|e| e.who == before && e.goes == Goes::Will) { format!("whom {} named", self.called(before)) } else { format!("who came after {}", self.called(before)) };
                format!("{}, {of}, is {} when {she} goes on in {}.", upper(&self.first_name(p)), self.age(p, l.from) as i32, ad(l.from))
            }
            Came::Again => {
                let [m, f] = [q.mother, q.father].map(|m| if m == NONE { "somebody nobody knows".into() } else { self.called(m) });
                format!("Nothing is left of the life before. {} grew up as the child of {m} and {f}, and is {} in {}.", self.first_name(p), self.age(p, l.from) as i32, ad(l.from))
            }
        };
        // ---- what weighs most of what came
        let mut t = self.went_through(p, l.from, end);
        if t.len() > 14 {
            let mut w: Vec<f32> = t.iter().map(|t| t.weight).collect();
            w.sort_by(|a, b| b.total_cmp(a));
            let least = w[13];
            let mut left = 14 - w.iter().take(14).filter(|x| **x > least).count();
            t.retain(|t| t.weight > least || t.weight == least && { left = left.wrapping_sub(1); left < 14 });
        }
        let mut last = 0;
        for t in &t {
            let y = ad(t.day);
            // (a name, or something of its own, begins a sentence for itself)
            let text = if t.text.ends_with(" was born") || t.text.ends_with(" went under") { t.text.clone() } else { format!("{} {}", upper(she), t.text) };
            o += &if y == last { format!(" {text}.") } else { format!(" In {y}: {text}.") };
            last = y;
        }
        let houses = self.deals.iter().filter(|d| d.to == p && d.how == Got::Bought && (l.from..=end).contains(&d.day)).count();
        if houses > 2 { o += &format!(" In all {she} bought {houses} houses.") }
        // ---- how it stood
        if l.best.1 > 0 {
            o += &format!(" At the best of times {she} had {} ({}).", self.stands_there(l.rich.0, l.best.0, l.best.1), ad(l.rich.1));
        }
        if q.died == ALIVE {
            let (at, of) = self.rank(p);
            o += &format!(" Now, in {}, {she} is {} and has {}.", ad(end), self.age(p, end) as i32, self.stands_there(self.riches(p), at, of));
            let (goes, _, next) = self.comes_after(p, q.partner, end);
            o += &if next == NONE { " Nobody would come after them.".into() } else { format!(" After {}: {}{}.", if q.woman { "her" } else { "him" }, self.called(next), if goes == Goes::Will { ", by will" } else { "" }) };
        } else {
            let how = self.lives.how.get(&p).map(|h| self.lives.texts[self.lives.past[*h as usize].text as usize].replace("{by}", "somebody"));
            o += &format!(" {} died {}, {} years old{}.", upper(she), cause_of(q.cause), self.age(p, q.died) as i32, how.filter(|h| !h.contains('{') && !h.starts_with("at the hands")).map_or(String::new(), |h| format!(": {h}")));
            if let Some(e) = self.line.ends.iter().rev().find(|e| e.who == p) {
                let mut has = vec![];
                if e.houses > 0 { has.push(count(e.houses as usize, "house", "houses")) }
                if e.firms > 0 { has.push(count(e.firms as usize, "business", "businesses")) }
                has.push(crowns(e.purse * CROWNS));
                let has = if has.len() > 1 { format!("{} and {}", has[..has.len() - 1].join(", "), has[has.len() - 1]) } else { has.remove(0) };
                let to = match e.goes {
                    Goes::Will => format!("went to {}, as the will said", self.called(e.to[0])),
                    Goes::Partner => format!("went to {}, who had been married to {}", self.called(e.to[0]), if q.woman { "her" } else { "him" }),
                    Goes::Children if e.to.len() == 1 => format!("went to {}, the only child", self.called(e.to[0])),
                    Goes::Children => format!("was divided among {} children", small(e.to.len())),
                    Goes::Law if e.to.len() == 1 => format!("went to {}, of the family", self.called(e.to[0])),
                    Goes::Law => format!("was divided among {} of the family", small(e.to.len())),
                    Goes::Nobody => "went to the parish, for there was nobody".into(),
                };
                let much = if e.debts > 0.01 { format!(", and {} were still owed", crowns(e.debts * CROWNS)) } else { String::new() };
                o += &format!(" What {she} left, {has}, {to}{much}.");
            }
        }
        o + "\n"
    }
    // The way to 21 of somebody nobody has seen as a child: a line for each year. Where nothing is written down about them it says what was going on
    pub(super) fn grew_up(&self, line: &Line, life: usize) -> Vec<(i32, String)> {
        let l = &line.lives[life];
        let q = &self.all[l.who as usize];
        let t = self.went_through(l.who, q.born + 1, l.from - 1);
        let she = if q.woman { "she" } else { "he" };
        let before = line.lives[..life].iter().rev().find(|b| b.player == l.player);
        (ad(q.born)..ad(l.from)).map(|y| {
            let mut o = if y == ad(q.born) {
                let m = [q.mother, q.father].iter().filter(|m| **m != NONE).map(|m| self.called(*m)).collect::<Vec<_>>().join(" and ");
                format!("{} is born in {} to {m}.", self.first_name(l.who), self.places[q.from as usize].name)
            } else {
                match t.iter().filter(|t| ad(t.day) == y).max_by(|a, b| a.weight.total_cmp(&b.weight)) {
                    Some(t) => format!("{}, {}: {she} {}.", self.first_name(l.who), y - ad(q.born), t.text),
                    None => self.news.iter().filter(|n| ad(n.day) == y).max_by(|a, b| a.weight.total_cmp(&b.weight)).map_or("A quiet year.".into(), |n| n.text.clone()),
                }
            };
            // what has become of the life before
            if let Some(b) = before {
                if let Some(d) = self.deals.iter().rev().filter(|d| ad(d.day) == y && d.how == Got::Bought && d.day > b.to && d.to != b.who).find(|d| self.deals.iter().any(|e| e.home == d.home && e.to == b.who && e.how.owns())) {
                    o += &format!(" The house that was {}'s is sold to {}.", self.called(b.who), if d.to == NONE { "the parish".into() } else { self.called(d.to) });
                }
            }
            (y, o)
        }).collect()
    }
    // What is still to be seen of somebody who was played
    pub(super) fn left_of(&self, p: u32) -> Vec<String> {
        let q = &self.all[p as usize];
        let mut o = vec![];
        if q.died != ALIVE {
            o.push(format!("lies in {}: {}, {} to {}", self.places[self.place(p) as usize].name, self.called(p), ad(q.born), ad(q.died)));
        }
        let n = self.deals.iter().filter(|d| d.to == p && matches!(d.how, Got::Built | Got::Raised) && self.homes[d.home as usize].to == ALIVE).count();
        if n > 0 { o.push(format!("{} built for them still {}", count(n, "house", "houses"), if n == 1 { "stands" } else { "stand" })) }
        for (i, _) in self.firms.iter().enumerate().filter(|f| f.1.founder == p && f.1.to == ALIVE) {
            o.push(format!("{} is still open", self.firm(i as u32)));
        }
        let (mut good, mut bad) = (0, 0);
        for k in &self.living {
            match self.lives.minds.get(*k as usize).map_or(0.0, |m| m.tie(p)) { t if t > 0.25 => good += 1, t if t < -0.25 => bad += 1, _ => {} }
        }
        if q.died != ALIVE && good > 0 { o.push(format!("{} well of them", count(good, "person still thinks", "people still think"))) }
        if q.died != ALIVE && bad > 0 { o.push(format!("{} not forgiven them", count(bad, "person has", "people have"))) }
        let day = self.now() + YEAR;
        if let Some(t) = self.line.tales.iter().filter(|t| t.about == p && t.now(day) > 0.1).max_by(|a, b| a.now(day).total_cmp(&b.now(day))) {
            o.push(format!("people in {} still say that {} {}", self.places[t.place as usize].name, if q.woman { "she" } else { "he" }, t.text));
        }
        o
    }
    // What people still tell each other of the dead who were played, what is best known first
    pub(super) fn still_told(&self, day: i32) -> Vec<(u32, String)> {
        let mut l: Vec<&Tale> = self.line.tales.iter().filter(|t| t.day < day && self.all[t.about as usize].died < day && t.now(day) > 0.1).collect();
        l.sort_by(|a, b| b.now(day).total_cmp(&a.now(day)));
        l.into_iter().map(|t| (t.place, format!("{} {}, that was in {}", self.called(t.about), t.text, ad(t.day)))).collect()
    }
    // The houses that still stand of those who were played and are dead, and what is written there. What was built for them counts most, then what was theirs
    pub(super) fn plates(&self, line: &Line, today: i32) -> Vec<(u32, String)> {
        let mut l: Vec<(u8, i32, u32, String)> = vec![];
        for p in line.lives.iter().filter(|l| l.to < today).map(|l| l.who) {
            let (name, q) = (self.called(p), &self.all[p as usize]);
            for d in self.deals.iter().filter(|d| d.to == p && d.day < today && d.how.owns()) {
                l.push(if d.how == Got::Built { (0, d.day, d.home, format!("Built in {} for {name}", ad(d.day))) } else { (1, d.day, d.home, format!("{name} had this house from {} on", ad(d.day))) });
            }
            if q.home != NONE { l.push((2, q.died, q.home, format!("{name} lived here until {}", ad(q.died)))) }
        }
        l.retain(|x| self.homes[x.2 as usize].to == ALIVE);
        l.sort();
        let mut has = HashSet::new();
        l.into_iter().filter(|x| has.insert(x.2)).map(|x| (x.2, x.3)).collect()
    }
    // The family book: every life one after the other, what is left of it, and who comes next
    pub(super) fn family_book(&self, line: &Line, today: i32) -> String {
        let mut o = String::new();
        for k in 0..line.now.len() {
            if line.now.len() > 1 { o += &format!("==== Player {}\n\n", k + 1) }
            for (i, l) in line.lives.iter().enumerate().filter(|l| l.1.player == k) {
                o += &self.tells_life(line, i, today);
                let left = self.left_of(l.who);
                if !left.is_empty() { o += &format!("  ({})\n", left.join("; ")) }
                o.push('\n');
            }
            o += &match line.now[k] {
                Now::Plays(_) => String::new(),
                Now::Waits(p) => format!("{} is {} and will go on when of age.\n", self.called(p), self.age(p, today) as i32),
                Now::Unborn { since, .. } => format!("Nobody was left after {}. Somebody born since then will be the next.\n", ad(since)),
            };
        }
        o
    }
}
const BROKE: f32 = 0.02; // a week of a wage
// what a business makes, for whoever thinks about opening one
pub(super) fn kinds(year: i32) -> impl Iterator<Item = usize> {
    (0..TRADES.len()).filter(move |k| !TRADES[*k].public && TRADES[*k].from <= year)
}
