// One line of lives, or two in one world: who is played now, who was before, and how it goes on when somebody dies. `Line` is what has to be known
// besides the books, and `Played` is both together, for the game: a world that goes on (people/living.rs) in which somebody is played.
use super::*;
use crate::people::book::{self, Book};
use crate::people::living::{Living, Passed};

pub const RULES: u32 = 1; // which form of the rules a line was played by. The same acts give another life by others

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Now {
    Plays(u32),
    Waits(u32),                      // for this one to come of age
    Unborn { since: i32, key: u32 }, // nobody was left. Somebody born after that day will be the next, once they are of age; `key`: whose luck it is
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Came { First, Heir, Again }
#[derive(Clone, Debug)]
pub struct Life {
    pub player: usize,
    pub who: u32,
    pub came: Came,
    pub from: i32,         // the first day they were played
    pub to: i32,           // the day of their death; i32::MAX: not yet
    pub rich: (f32, i32),  // the most they ever had, and when that was
    pub best: (usize, usize, i32), // the highest place among all who are grown, of how many, and when
}
#[derive(Clone, Default, Debug)]
pub struct Line {
    pub now: Vec<Now>, // of each player
    pub lives: Vec<Life>,
    pub acts: Vec<Act>, // all that was done in all these lives, in the order of the days
}

impl Line {
    pub fn does(&mut self, a: Act) {
        let k = self.acts.iter().rposition(|b| (b.cut(), b.day) <= (a.cut(), a.day)).map_or(0, |k| k + 1);
        self.acts.insert(k, a);
    }
    // one player more, from that day on
    pub(super) fn joins(&mut self, who: u32, day: i32) {
        self.now.push(Now::Plays(who));
        self.begins(self.now.len() - 1, who, Came::First, day);
    }
    pub fn life(&self, player: usize) -> Option<&Life> {
        self.lives.iter().rev().find(|l| l.player == player)
    }
    pub(super) fn begins(&mut self, player: usize, who: u32, came: Came, day: i32) {
        self.now[player] = Now::Plays(who);
        self.lives.push(Life { player, who, came, from: day, to: ALIVE, rich: (0.0, day), best: (usize::MAX, 0, day) });
        if !self.acts.iter().any(|a| (a.day, a.who, a.what) == (day, who, What::Plays)) {
            self.does(Act::new(day, who, What::Plays));
        }
    }
    // On the evening before New Year: is there somebody again to be played from tomorrow on?
    pub(super) fn new_year(&mut self, s: &Sim) {
        let day = s.now() + YEAR;
        for k in 0..self.now.len() {
            // (whoever was waited for can have died, and somebody else have come after them)
            while let Now::Waits(p) = self.now[k] {
                if s.all[p as usize].died == ALIVE {
                    break;
                }
                let e = s.line.ends.iter().rev().find(|e| e.who == p);
                self.now[k] = match e { Some(e) if e.next != NONE => Now::Waits(e.next), _ => Now::Unborn { since: s.all[p as usize].died, key: s.key(p) } };
            }
            match self.now[k] {
                Now::Waits(p) if s.age(p, day) >= AGE as f32 => self.begins(k, p, Came::Heir, day),
                Now::Unborn { since, key } if day >= since + (AGE + 1) * YEAR => {
                    let taken: Vec<u32> = self.now.iter().filter_map(|n| match n { Now::Plays(p) | Now::Waits(p) => Some(*p), _ => None }).collect();
                    if let Some(p) = s.born_again(since, key, day, &taken) {
                        self.begins(k, p, Came::Again, day);
                    }
                }
                _ => {}
            }
        }
    }
    // A year has been worked out until the evening of the day before `today`: has somebody died in it, and somebody of age goes on from the next
    // morning? Then the rest of the year is another one
    pub(super) fn settles(&mut self, then: &Sim, today: i32) -> bool {
        let mut again = false;
        for k in 0..self.now.len() {
            let Now::Plays(p) = self.now[k] else { continue };
            let Some(e) = then.line.ends.iter().rev().find(|e| e.who == p && e.day < today) else { continue };
            if let Some(l) = self.lives.iter_mut().rev().find(|l| l.player == k) {
                l.to = e.day;
                if e.worth > l.rich.0 {
                    l.rich = (e.worth, e.day);
                }
            }
            if e.next == NONE {
                self.now[k] = Now::Unborn { since: e.day, key: then.key(p) };
            } else if then.age(e.next, e.day + 1) >= AGE as f32 {
                // (on the last day of a year it is the next one that begins)
                self.begins(k, e.next, Came::Heir, e.day + 1);
                again = true;
            } else {
                self.now[k] = Now::Waits(e.next);
            }
        }
        again
    }
    // at the end of a year: how well they did
    pub(super) fn counts(&mut self, s: &Sim) {
        let day = s.now() + YEAR;
        for k in 0..self.now.len() {
            let Now::Plays(p) = self.now[k] else { continue };
            if s.all[p as usize].died != ALIVE {
                continue;
            }
            let (much, (at, of)) = (s.riches(p), s.rank(p));
            if let Some(l) = self.lives.iter_mut().rev().find(|l| l.player == k) {
                if much > l.rich.0 {
                    l.rich = (much, day);
                }
                // (by the share of those who have more: there are more and more people)
                if at as f32 / (of as f32) < l.best.0 as f32 / l.best.1.max(1) as f32 {
                    l.best = (at, of, day);
                }
            }
        }
    }
}
impl Sim<'_> {
    pub(super) fn beginners(&self, many: usize) -> Vec<u32> {
        let mut l = vec![];
        (0..many.clamp(1, MOST)).for_each(|_| l.extend(self.beginner(&l)));
        l
    }
    // who is threatened on that day, and what can be seen of it
    fn signs(&self, day: i32) -> Vec<(u32, &'static str)> {
        self.line.omens.iter().filter(|o| (o.warns..=o.day).contains(&day)).map(|o| (o.who, o.sign())).collect()
    }
    // The first one: somebody real of 21, in the city, alone, with next to nothing
    fn beginner(&self, taken: &[u32]) -> Option<u32> {
        let day = self.now() + YEAR;
        let city = self.city() as u32;
        let fits = |p: u32, years: f32, strict: bool| {
            let q = &self.all[p as usize];
            (AGE as f32..AGE as f32 + years).contains(&self.age(p, day)) && q.partner == NONE && q.owns.is_empty() && q.kids.is_empty() && !taken.contains(&p) && q.ill < day
                && (!strict || self.place(p) == city && q.purse < 0.3 && !self.at_parents(p))
        };
        // (whoever has a home of their own first, else anybody of that age)
        [(1.0, true), (3.0, true), (6.0, false)].into_iter().find_map(|(years, strict)| self.living.iter().copied().filter(|p| fits(*p, years, strict)).min_by_key(|p| (self.homes[self.all[*p as usize].home as usize].who.len(), hash(self.key(*p) ^ self.land.seed), *p)))
    }
    // whoever is born in the year after a death, in the city, and has come of age
    fn born_again(&self, since: i32, key: u32, day: i32, taken: &[u32]) -> Option<u32> {
        let city = self.city() as u32;
        let l = |years: i32, city: Option<u32>| -> Option<u32> {
            self.living.iter().copied().filter(|p| { let q = &self.all[*p as usize]; q.born > since && q.born <= since + years * YEAR && self.age(*p, day) >= AGE as f32 && q.mother != NONE && city.is_none_or(|c| q.from == c) && !taken.contains(p) })
                .min_by_key(|p| (hash2(self.key(*p) as i32, key as i32, since as u32), *p))
        };
        l(1, Some(city)).or_else(|| l(1, None)).or_else(|| l(YEARS, None))
    }
}

// ---- For the game
// A world that goes on, and those who are played in it
pub struct Played {
    pub living: Living,
    pub line: Line,
}
// what the game has to know each morning besides the book
#[derive(Clone, Debug, Default)]
pub struct Morning {
    pub signs: Vec<(u32, &'static str)>,   // who is threatened, and what can be seen of it
    pub refused: Vec<(Act, &'static str)>, // what came of nothing this year, and why
}
impl Played {
    // `many` players begin in a world, on the morning of its New Year
    pub fn begins(living: Living, many: usize) -> Option<Played> {
        let mut p = Played { living, line: Line::default() };
        let l = p.living.at_new_year(|s| s.beginners(many))?;
        let day = p.living.new_year();
        l.into_iter().for_each(|who| p.line.joins(who, day));
        (!p.line.now.is_empty()).then_some(p)
    }
    // Something was done, today or late last night
    pub fn does(&mut self, a: Act) {
        self.line.does(a);
    }
    // Would anything come of it, and if not, why? (The year is worked out for it: that is work for a thread of its own)
    pub fn would(&self, a: Act) -> Result<(), &'static str> {
        let mut line = self.line.clone();
        line.does(a);
        let said = self.living.at_new_year(|was| a_year(&self.living, was, &line, a.day + 1).line.said.iter().find(|s| s.0 == a).map(|s| s.1));
        match said { None => Err("the world cannot be read"), Some(Some(why)) => Err(why), Some(None) => Ok(()) }
    }
    // Everything there is to know on the morning of a day, as `Living::book`. Whoever was played and is dead since last night has gone over to
    // somebody else by then: `line.now` says to whom
    pub fn morning(&mut self, today: i32) -> Option<(Book, Morning)> {
        if book::year(today) <= self.living.year || !self.goes_to(book::ad(today), &mut |_| true)? {
            return None;
        }
        let land = Land::read(&self.living.dir, &self.living.library).ok()?;
        let was = Sim::again(&land, &self.living.kept)?;
        let then = loop {
            let then = a_year(&self.living, &was, &self.line, today);
            if !self.line.settles(&then, today) {
                break then;
            }
        };
        let m = Morning { signs: then.signs(today), refused: then.line.said.clone() };
        Some((self.living.book_of(&was, then, today)?, m))
    }
    // The years until New Year of `ad`, one after the other
    pub fn goes_to(&mut self, ad: i32, seen: &mut dyn FnMut(&Passed) -> bool) -> Option<bool> {
        let year = ad - FIRST;
        self.years(&mut |p, s| p.living.passed(s, seen) && s.year < year, year)
    }
    // Nobody can be played right now: the years go by until somebody can, or `seen` has had enough
    pub fn waits(&mut self, player: usize, seen: &mut dyn FnMut(&Passed) -> bool) -> Option<bool> {
        self.years(&mut |p, s| p.living.passed(s, seen) && !matches!(p.line.now.get(player), Some(Now::Plays(_)) | None), i32::MAX)?;
        Some(matches!(self.line.now.get(player)?, Now::Plays(_)))
    }
    // year after year until the given one, or until `on` says that it is enough
    fn years(&mut self, on: &mut dyn FnMut(&mut Played, &Sim) -> bool, until: i32) -> Option<bool> {
        if self.living.year >= until {
            return Some(true);
        }
        let land = Land::read(&self.living.dir, &self.living.library).ok()?;
        let mut s = Sim::again(&land, &self.living.kept)?;
        loop {
            let end = s.now() + 2 * YEAR;
            s = loop {
                let then = a_year(&self.living, &s, &self.line, end);
                if !self.line.settles(&then, end) {
                    break then;
                }
            };
            self.line.counts(&s);
            self.line.new_year(&s);
            if !on(self, &s) {
                break;
            }
        }
        (self.living.kept, self.living.year) = (s.keep(), s.year);
        Some(s.year >= until)
    }
    // ---- What there is to read, as it was on New Year (tales.rs): one life; the years until somebody could be played, each with something to tell
    // of it; and the whole family book
    pub fn tells(&self, life: usize) -> Option<String> {
        self.living.at_new_year(|s| s.tells_life(&self.line, life))
    }
    pub fn grew_up(&self, life: usize) -> Option<Vec<(i32, String)>> {
        self.living.at_new_year(|s| s.grew_up(&self.line, life))
    }
    pub fn family_book(&self) -> Option<String> {
        self.living.at_new_year(|s| s.family_book(&self.line))
    }
}
// How the year after `was` goes on with everything that was done in it before `today`
fn a_year<'a>(l: &Living, was: &Sim<'a>, line: &Line, today: i32) -> Sim<'a> {
    let mut then = was.clone();
    let start = was.now() + YEAR;
    then.line.acts = line.acts.iter().filter(|a| (start..today).contains(&a.day)).copied().collect();
    (then.lives.deeds, then.lives.falls) = (l.deeds.clone(), l.falls.clone());
    then.goes_on();
    then
}
impl Living {
    // how it stood at the end of the last year
    pub(super) fn at_new_year<R>(&self, f: impl FnOnce(&Sim) -> R) -> Option<R> {
        let land = Land::read(&self.dir, &self.library).ok()?;
        Some(f(&Sim::again(&land, &self.kept)?))
    }
}

// ---- A saved game: what was done, and by which rules. The world itself is another file (`Living::write`)
impl std::fmt::Display for Line {
    fn fmt(&self, o: &mut std::fmt::Formatter) -> std::fmt::Result {
        writeln!(o, "line {RULES}")?;
        for n in &self.now {
            match n {
                Now::Plays(p) => writeln!(o, "now plays {p}")?,
                Now::Waits(p) => writeln!(o, "now waits {p}")?,
                Now::Unborn { since, key } => writeln!(o, "now unborn {since} {key}")?,
            }
        }
        for l in &self.lives {
            writeln!(o, "life {} {} {} {} {} {} {} {} {} {}", l.player, l.who, l.came as u8, l.from, l.to, l.rich.0, l.rich.1, l.best.0, l.best.1, l.best.2)?;
        }
        self.acts.iter().try_for_each(|a| writeln!(o, "act {a}"))
    }
}
impl std::str::FromStr for Line {
    type Err = String;
    fn from_str(t: &str) -> Result<Line, String> {
        let mut o = Line::default();
        for (i, l) in t.lines().enumerate() {
            let no = || format!("line {}: {l}", i + 1);
            let w: Vec<&str> = l.split_whitespace().collect();
            fn n<T: std::str::FromStr>(w: &[&str], i: usize) -> Option<T> {
                w.get(i)?.parse().ok()
            }
            let ok = (|| {
                match *w.first()? {
                    "line" => (n::<u32>(&w, 1)? == RULES).then_some(())?,
                    "now" => o.now.push(match *w.get(1)? { "plays" => Now::Plays(n(&w, 2)?), "waits" => Now::Waits(n(&w, 2)?), "unborn" => Now::Unborn { since: n(&w, 2)?, key: n(&w, 3)? }, _ => return None }),
                    "life" => o.lives.push(Life { player: n(&w, 1)?, who: n(&w, 2)?, came: *[Came::First, Came::Heir, Came::Again].get(n::<usize>(&w, 3)?)?, from: n(&w, 4)?, to: n(&w, 5)?, rich: (n(&w, 6)?, n(&w, 7)?), best: (n(&w, 8)?, n(&w, 9)?, n(&w, 10)?) }),
                    "act" => o.acts.push(l[3..].parse().ok()?),
                    _ => return None,
                }
                Some(())
            })();
            ok.ok_or_else(no)?;
        }
        Ok(o)
    }
}
