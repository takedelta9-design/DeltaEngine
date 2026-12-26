// One line of lives, or two in one world: who is played now, who was before, and how it goes on when somebody dies. `Line` is what has to be known
// besides the books, and `Played` is both together, for the game: a world that goes on (people/living.rs) in which somebody is played.
use super::*;
use crate::people::book::{self, Book};
use crate::people::fallen::Fall;
use crate::people::lives::Deed;
use crate::people::living::{Living, Passed};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

pub const RULES: u32 = 2; // which form of the rules a line was played by. The same acts give another life by others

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
    pub habits: Vec<(u32, Habits)>, // of whoever has set them by hand (habits.rs)
    pub(super) own: Vec<Act>, // those of the acts that they do by themselves while time passes. Of a saved game only what has not been yet matters, and that is taken back
}
// Whether whoever begins shall be a woman, as the person the player has made for it: 0 no, 1 yes, 2 it does not matter
static LIKE: AtomicU8 = AtomicU8::new(2);
pub fn begins_as(woman: bool) {
    LIKE.store(woman as u8, Relaxed);
}

impl Line {
    pub fn does(&mut self, a: Act) {
        let k = self.acts.iter().rposition(|b| (b.cut(), b.day) <= (a.cut(), a.day)).map_or(0, |k| k + 1);
        self.acts.insert(k, a);
    }
    // Whoever begins in the year after `was`, on the morning of that day, until there are so many: somebody of 21 who is alone and has next to nothing, as
    // things stand then
    pub(super) fn first(&mut self, was: &Sim, did: Done, many: usize, day: i32) {
        let then = a_year(was, did, self, day);
        let now = if day > then.now() { then.clone().morning(was, day) } else { was.clone() };
        for k in self.now.len()..many.clamp(1, MOST) {
            let taken: Vec<u32> = self.lives.iter().map(|l| l.who).collect();
            // (not whoever dies later this year, and nobody who has only just come from elsewhere)
            let free = |p: u32| (p as usize) < was.all.len() && then.all[p as usize].died == ALIVE && !taken.contains(&p);
            let like = LIKE.load(Relaxed);
            let one = (k == 0 && like < 2).then(|| now.beginner(day, &|p| free(p) && now.all[p as usize].woman == (like == 1))).flatten();
            if let Some(p) = one.or_else(|| now.beginner(day, &free)) {
                self.now.push(Now::Plays(p));
                self.begins(k, p, Came::First, day);
            }
        }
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
    // Somebody else than whoever it was shall come after them. That is as if the will had said so: `start`: only in the year that is not over
    pub(super) fn goes_on_as(&mut self, player: usize, heir: u32, start: i32) -> bool {
        let Some(i) = self.lives.iter().rposition(|l| l.player == player && l.to != ALIVE).filter(|i| self.lives[*i].to >= start) else { return false };
        let (who, day) = (self.lives[i].who, self.lives[i].to);
        // (whoever has gone on already did not)
        while self.lives.iter().rposition(|l| l.player == player).is_some_and(|k| k > i) {
            let k = self.lives.iter().rposition(|l| l.player == player).unwrap();
            let l = self.lives.remove(k);
            self.acts.retain(|a| a.who != l.who || a.day <= day);
        }
        self.lives[i].to = ALIVE;
        self.now[player] = Now::Plays(who);
        self.acts.retain(|a| a.who != who || a.day != day || !matches!(a.what, What::Names(_)));
        // (in front of all that was done on that day: the last of it can be what they died of)
        let k = self.acts.iter().position(|a| a.cut() >= day).unwrap_or(self.acts.len());
        self.acts.insert(k, Act::new(day, who, What::Names([heir, NONE, NONE])));
        true
    }
    // On the evening before New Year: is there somebody again to be played from tomorrow on?
    pub(super) fn new_year(&mut self, s: &Sim) {
        let day = s.now() + YEAR;
        for k in 0..self.now.len() {
            // (whoever was waited for can have died, and somebody else have come after them. When years are gone through again that were played already,
            // they may not even be born)
            while let Now::Waits(p) = self.now[k] {
                if s.all.get(p as usize).is_none_or(|q| q.died == ALIVE) {
                    break;
                }
                let e = s.line.ends.iter().rev().find(|e| e.who == p);
                self.now[k] = match e { Some(e) if e.next != NONE => Now::Waits(e.next), _ => Now::Unborn { since: s.all[p as usize].died, key: s.key(p) } };
            }
            match self.now[k] {
                Now::Waits(p) if (p as usize) < s.all.len() && s.age(p, day) >= AGE as f32 => self.begins(k, p, Came::Heir, day),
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
            if s.all.get(p as usize).is_none_or(|q| q.died != ALIVE) {
                continue;
            }
            let (much, (at, of)) = (s.riches(p), s.rank(p));
            // (not of the years before: they can be gone through again)
            if let Some(l) = self.lives.iter_mut().rev().find(|l| l.player == k).filter(|l| l.from < day) {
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
impl<'a> Sim<'a> {
    // `self` is the year after `was` with everything done until the evening of that day
    pub(super) fn mine(&self, was: &Sim<'a>, line: &Line, today: i32) -> Vec<Mine> {
        let now = self.clone().morning(was, today + 1);
        let plays = line.now.iter().enumerate().filter_map(|(k, n)| match n { Now::Plays(p) => Some((k, *p)), _ => None });
        plays.map(|(player, p)| {
            let q = &now.all[p as usize];
            let after: Vec<(Heir, String)> = now.after(p, today).into_iter().map(|h| (h, self.called(h.who))).collect();
            let to = if after.is_empty() { now.next_of(p, q.partner, today) } else { vec![] };
            Mine {
                player, who: p, name: self.called(p), age: self.age(p, today) as i32, home: q.home, job: q.job, pay: self.day_of(p, q.job).pay,
                purse: self.purse_on(p, today), owes: now.in_debt(p), riches: now.riches(p), rank: now.rank(p), locked: now.locked(p, today),
                warned: self.line.omens.iter().find(|o| o.who == p && (o.warns..=o.day).contains(&today)).map(|o| o.sign()),
                lost_to: to.iter().map(|k| self.called(*k)).collect::<Vec<_>>().join(", "),
                habits: line.habits(p, today), company: now.company(p), sides: now.sides(p), stop: self.next_morning(p, today), after,
            }
        }).collect()
    }
    // who is threatened on that day, and what can be seen of it
    pub(super) fn signs(&self, day: i32) -> impl Iterator<Item = &Omen> {
        self.line.warned.iter().filter(move |o| (o.warns..=o.day).contains(&day))
    }
    // who comes after somebody, as things stand
    pub(super) fn after(&self, p: u32, day: i32) -> Vec<Heir> {
        self.line_up(p, self.all[p as usize].partner, day).into_iter().map(|(who, by)| Heir { who, by, years: self.age(who, day), gets: self.riches(p) }).collect()
    }
    // Somebody real of 21, in the city, alone, with next to nothing, in a small home that is theirs to live in
    fn beginner(&self, day: i32, free: &dyn Fn(u32) -> bool) -> Option<u32> {
        let city = self.city() as u32;
        let fits = |p: u32, years: f32, strict: u8| {
            let q = &self.all[p as usize];
            (AGE as f32..AGE as f32 + years).contains(&self.age(p, day)) && q.partner == NONE && q.owns.is_empty() && q.kids.is_empty() && free(p) && q.ill < day && self.locked(p, day).is_none() && !self.has_record(p, day)
                && (strict < 1 || self.place(p) == city) && (strict < 2 || q.purse < 0.3 && !self.at_parents(p)) && (strict < 3 || q.purse > 0.03 && self.owes(p) == 0.0)
        };
        // (whoever has a home of their own and a month's money first, else anybody of that age)
        [(1.0, 3), (3.0, 3), (1.0, 2), (3.0, 2), (3.0, 1), (6.0, 1), (6.0, 0)].into_iter().find_map(|(years, strict)| self.living.iter().copied().filter(|p| fits(*p, years, strict)).min_by_key(|p| (self.homes[self.all[*p as usize].home as usize].who.len(), hash(self.key(*p) ^ self.land.seed), *p)))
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
    disk: i32, // which year of it is in the folder of the family; 0: none
}
// The folder of a family: the world as it was on the last New Year; the one before it, for whoever goes back to an evening before that, or if the last
// one cannot be read; and the text of the line, which is written down by whoever knows the day. All that was done is in that text: whichever of the two
// is taken, and even if there is only the world the family began in, it comes out the same
const BEFORE: &str = "before.bin";
pub(super) fn found(dir: &Path, world: &Path, library: &Path, today: i32) -> Option<(Living, i32)> {
    let at = |d: &Path, f: &str| Living::of(&d.join(f), world, library).filter(|l| l.year < book::year(today));
    let mine = at(dir, living::FILE).map(|l| { let y = l.year; (l, y) });
    mine.or_else(|| at(dir, BEFORE).or_else(|| at(world, living::FILE)).map(|l| (l, 0)))
}
// `disk`: which year is there already, 0 if what is there has nothing to do with this one
pub(super) fn keeps(l: &Living, dir: &Path, disk: &mut i32) -> Result<(), End> {
    if *disk != l.year {
        std::fs::create_dir_all(dir)?;
        // (unless somebody has cleared the folder away)
        if *disk != 0 && dir.join(living::FILE).is_file() {
            std::fs::rename(dir.join(living::FILE), dir.join(BEFORE))?;
        }
        *disk = 0;
        l.write(&dir.join(living::FILE))?;
        *disk = l.year;
    }
    Ok(())
}
// what the game has to know each morning besides the book
#[derive(Clone, Debug, Default)]
pub struct Morning {
    pub signs: Vec<(u32, &'static str)>,   // who is threatened, and what can be seen of it
    pub refused: Vec<(Act, &'static str)>, // what came of nothing this year, and why
    pub mine: Vec<Mine>,                   // of whoever is played right now
    pub tales: Vec<(u32, String)>,         // what is still told of whoever was played once, and in which place
    pub plates: Vec<(u32, String)>,        // and what is written on the houses they had
}
// How whoever is played stands on a day, with everything done on it so far. Money is in years' pay
#[derive(Clone, PartialEq, Debug)]
pub struct Mine {
    pub player: usize,
    pub who: u32,
    pub name: String,
    pub age: i32,
    pub home: u32,
    pub job: u32, // NONE: none
    pub pay: f32, // for a day, before anything is taken off it
    pub purse: f32,
    pub owes: f32,
    pub riches: f32,          // all of it, houses and businesses too, less what they owe
    pub rank: (usize, usize), // which place that gives them among all who are grown
    pub locked: Option<i32>,  // until when they are locked up, if they are
    pub warned: Option<&'static str>, // what threatens them, as far as it can be seen
    pub habits: Habits,
    pub company: Vec<(u32, String)>, // who likes to see them
    pub sides: Vec<(u32, String)>,   // and what they could do for money beside their work
    pub after: Vec<(Heir, String)>,   // who comes after them, the first one first, and their names. None: everything would be lost
    pub lost_to: String,              // to whom it would go then
    pub stop: Option<Stop>,           // the next morning on which there is something to say to them, if it is of this year
}
// somebody one could go on as: by what, how old, and what they would have from one
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Heir { pub who: u32, pub by: Goes, pub years: f32, pub gets: f32 }
// a day on which something happens that counts for whoever is played. `loud`: nobody would let it pass
#[derive(Clone, PartialEq, Debug)]
pub struct Stop { pub day: i32, pub who: u32, pub text: String, pub loud: bool }

impl Played {
    // `many` players begin in a world, on the morning of that day: it is in the year that has begun
    pub fn begins(living: Living, many: usize, day: i32) -> Option<Played> {
        let mut line = Line::default();
        living.at_new_year(|s| line.first(s, (&[], &[]), many, day))?;
        (!line.now.is_empty()).then_some(Played { living, line, disk: 0 })
    }
    // one more plays, from the morning of that day on
    pub fn joins(&mut self, day: i32) -> bool {
        let mut line = self.line.clone();
        let many = line.now.len() + 1;
        if many > MOST || self.living.at_new_year(|s| line.first(s, self.did(), many, day)).is_none() || line.now.len() < many {
            return false;
        }
        self.line = line;
        true
    }
    // A family that goes on, on that day. An empty line: a world in which nobody is played
    pub fn goes_on(dir: Option<&Path>, world: &Path, library: &Path, line: Line, today: i32) -> Option<Played> {
        let (living, disk) = match dir { Some(d) => found(d, world, library, today)?, None => (Living::read(world, library)?, 0) };
        Some(Played { living, line, disk })
    }
    // Into the folder of the family, as far as it is not there yet. (It is as much as a world that goes on is: only a new year is written)
    pub fn keeps(&mut self, dir: &Path) -> Result<(), End> {
        keeps(&self.living, dir, &mut self.disk)
    }
    // Something was done, today or late last night
    pub fn does(&mut self, a: Act) {
        self.line.does(a);
    }
    // Time passes for this player from that morning on, and they go on as they live (habits.rs), until Line::stays
    pub fn goes_by(&mut self, player: usize, from: i32) {
        if let Some(Now::Plays(p)) = self.line.now.get(player).copied() {
            let mut line = std::mem::take(&mut self.line);
            self.living.at_new_year(|s| line.goes_by(s, p, from));
            self.line = line;
        }
    }
    // Would anything come of it, and if not, why? (The year is worked out for it, as for everything here that asks for a day: that is work for a
    // thread of its own)
    pub fn would(&self, a: Act) -> Result<(), &'static str> {
        let mut line = self.line.clone();
        line.does(a);
        let said = self.living.at_new_year(|s| a_year(s, self.did(), &line, a.day + 1).line.said.iter().find(|s| s.0 == a).map(|s| s.1));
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
        let then = until(&was, (&self.living.deeds, &self.living.falls), &mut self.line, today);
        // (what was done today is not in the book of this morning, but they know what is left in their purse)
        let all = if self.line.acts.iter().any(|a| a.day == today) { a_year(&was, self.did(), &self.line, today + 1) } else { then.clone() };
        let mut mine = all.mine(&was, &self.line, today);
        // (time passes: what they will do by themselves counts for what is going to happen)
        if self.line.acts.iter().any(|a| a.day > today) {
            let ahead = a_year(&was, self.did(), &self.line, i32::MAX);
            mine.iter_mut().for_each(|m| m.stop = ahead.next_morning(m.who, today));
        }
        let m = Morning { signs: then.signs(today).map(|o| (o.who, o.sign())).collect(), refused: all.line.said.clone(), mine, tales: then.still_told(today), plates: then.plates(&self.line, today) };
        Some((self.living.book_of(&was, then, today)?, m))
    }
    // who would come after them if they died today, the first of them first. Nobody: everything would be lost
    pub fn after(&self, who: u32, day: i32) -> Vec<Heir> {
        self.living.at_new_year(|s| a_year(s, self.did(), &self.line, day).morning(s, day).after(who, day)).unwrap_or_default()
    }
    // whoever is dead since the last night (or the last nights: it is good until New Year) has somebody else come after them
    pub fn goes_on_as(&mut self, player: usize, heir: u32) -> bool {
        let start = self.living.new_year();
        self.line.goes_on_as(player, heir, start)
    }
    // the next day of this year, from that one on, on which something happens that counts for any of them
    pub fn next_stop(&self, from: i32) -> Option<Stop> {
        self.living.at_new_year(|s| {
            let then = a_year(s, self.did(), &self.line, from);
            self.line.now.iter().filter_map(|n| match n { Now::Plays(p) => then.halts(*p, from).into_iter().next(), _ => None }).min_by_key(|s| s.day)
        })?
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
    fn years(&mut self, on: &mut dyn FnMut(&mut Played, &Sim) -> bool, year: i32) -> Option<bool> {
        if self.living.year >= year {
            return Some(true);
        }
        let land = Land::read(&self.living.dir, &self.living.library).ok()?;
        let mut s = Sim::again(&land, &self.living.kept)?;
        loop {
            s = the_year(&s, (&self.living.deeds, &self.living.falls), &mut self.line);
            if !on(self, &s) {
                break;
            }
        }
        (self.living.kept, self.living.year) = (s.keep(), s.year);
        Some(s.year >= year)
    }
    fn did(&self) -> Done<'_> {
        (&self.living.deeds, &self.living.falls)
    }
    // ---- What there is to read, as it was on New Year (tales.rs): one life; the years until somebody could be played, each with something to tell
    // of it; and the whole family book
    pub fn tells(&self, life: usize) -> Option<String> {
        self.living.at_new_year(|s| s.tells_life(&self.line, life, s.now() + YEAR))
    }
    pub fn grew_up(&self, life: usize) -> Option<Vec<(i32, String)>> {
        self.living.at_new_year(|s| s.grew_up(&self.line, life))
    }
    pub fn family_book(&self) -> Option<String> {
        self.living.at_new_year(|s| s.family_book(&self.line, s.now() + YEAR))
    }
}
// what the game did before there were acts, and still does: help for somebody, and who was killed
pub(super) type Done<'l> = (&'l [Deed], &'l [Fall]);
// how the year after `was` goes on with everything that was done in it before `today`
pub(super) fn a_year<'a>(was: &Sim<'a>, did: Done, line: &Line, today: i32) -> Sim<'a> {
    let mut then = was.clone();
    let start = was.now() + YEAR;
    then.line.acts = line.acts.iter().filter(|a| (start..today).contains(&a.day)).copied().collect();
    (then.lives.deeds, then.lives.falls) = (did.0.to_vec(), did.1.to_vec());
    then.goes_on();
    then
}
// the same, and whoever has died in it before `today` has somebody come after them
pub(super) fn until<'a>(was: &Sim<'a>, did: Done, line: &mut Line, today: i32) -> Sim<'a> {
    loop {
        let then = a_year(was, did, line, today);
        if !line.settles(&then, today) {
            return then;
        }
    }
}
// the whole of it
pub(super) fn the_year<'a>(was: &Sim<'a>, did: Done, line: &mut Line) -> Sim<'a> {
    let then = until(was, did, line, was.now() + 2 * YEAR);
    line.counts(&then);
    line.new_year(&then);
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
        for (p, h) in &self.habits {
            writeln!(o, "habit {p} {} {} {} {} {}", h.evenings[0], h.evenings[1], h.money as u8, h.side, h.often as u8)?;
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
                    "habit" => o.habits.push((n(&w, 1)?, Habits { evenings: [n(&w, 2)?, n(&w, 3)?], money: *MONEYS.get(n::<usize>(&w, 4)?)?, side: n(&w, 5)?, often: n::<u8>(&w, 6)? != 0 })),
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
