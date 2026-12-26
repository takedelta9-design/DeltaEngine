// What a world goes on from, in living.bin: everything the simulation knows at the end of a year (keep.rs), and where every plot lies, so that no
// house ever moves. The years before the game and those in it come about by the same rules: whoever makes a world until 1800 and lets it live on
// until 2026 has the same people in the same rooms as whoever makes it until 2026. (Only where a house of a village stands can be another place:
// how large each plot has to be is known better afterwards.) Worlds from before have no such file: there life stands still.
use super::book::{self, Book};
use super::fallen::{Fall, NEVER};
use super::keep::Keep;
use super::lives::Deed;
use super::town::Laid;
use super::*;
use crate::city::City;
use std::io::{Read, Write};
use std::path::PathBuf;

pub(super) const FILE: &str = "living.bin";
type View = [f32; 3]; // from where the whole land is seen on the map
pub(super) fn write(kept: &[u8], laid: &Laid, view: View, to: &Path) -> Result<(), End> {
    let mut o = vec![];
    laid.put(&mut o);
    view.put(&mut o);
    let mut z = flate2::write::ZlibEncoder::new((kept.len() as u64).to_le_bytes().to_vec(), flate2::Compression::fast());
    z.get_mut().extend(kept);
    z.write_all(&o)?;
    std::fs::write(to.with_extension("new"), z.finish()?)?;
    Ok(std::fs::rename(to.with_extension("new"), to)?)
}
// A year that has just passed, for whoever watches them go by
pub struct Passed<'a> {
    pub ad: i32,
    pub people: usize,
    pub city: usize, // how many of them live there
    pub news: Vec<&'a str>, // the weightiest first
}
impl Passed<'_> {
    pub fn told(&self) -> String {
        format!("{}: {} people, {} of them in the city. {}", self.ad, thousands(self.people), thousands(self.city), self.news.first().unwrap_or(&""))
    }
}
// A world that goes on. It is worked out a year at a time, from what was known at the end of the year before, and shown as far as it has come
pub struct Living {
    pub(super) dir: PathBuf,
    pub(super) library: PathBuf,
    pub(super) kept: Vec<u8>, // how it stood at the end of a year
    pub(super) year: i32, // which one, counted from 1
    pub(super) laid: Laid,
    pub(super) view: View,
    pub(super) deeds: Vec<Deed>, // what the player did, from the first day of the game on
    pub(super) falls: Vec<Fall>, // and who was killed since then, by whomever
    pub(super) acts: Vec<lineage::Act>, // what those did who are played
    pub(super) city: Option<City>, // as it was on the morning of the last book
}
impl Living {
    pub fn read(dir: &Path, library: &Path) -> Option<Living> {
        Living::of(&dir.join(FILE), dir, library)
    }
    // Whether that world can go on: one that an older version made cannot, and nobody can be played in it. Only the beginning of the file is looked at
    pub fn goes(dir: &Path) -> bool {
        let mut b = vec![];
        let Ok(f) = std::fs::File::open(dir.join(FILE)) else { return false };
        f.take(4096).read_to_end(&mut b).is_ok() && b.len() > 8 && Sim::is_ours(&b[8..])
    }
    // from a file that `write` has written: a game that has come far goes on from the last New Year and not from the beginning
    pub fn of(file: &Path, dir: &Path, library: &Path) -> Option<Living> {
        let b = std::fs::read(file).ok()?;
        let (n, b) = b.split_first_chunk()?;
        let (kept, z) = b.split_at_checked(u64::from_le_bytes(*n) as usize)?;
        let mut o = vec![];
        flate2::read::ZlibDecoder::new(z).read_to_end(&mut o).ok()?;
        let o = &mut o.as_slice();
        Some(Living { dir: dir.into(), library: library.into(), year: Sim::year_of(kept)?, kept: kept.to_vec(), laid: Laid::get(o)?, view: View::get(o)?, deeds: vec![], falls: vec![], acts: vec![], city: None })
    }
    // All of it as it was on the last New Year. What the player has done since then (`did`, `fell`) is not in it
    pub fn write(&self, file: &Path) -> Result<(), End> {
        write(&self.kept, &self.laid, self.view, file)
    }
    // the year that has begun, as people say it: the books of its days can be asked for
    pub fn year(&self) -> i32 {
        self.year + FIRST
    }
    // the day on which it began, as the books count them: nothing is known of it yet
    pub fn new_year(&self) -> i32 {
        self.year * YEAR
    }
    // The years until New Year of `ad`, one after the other. `seen` hears of each when it is over, and can stop it there: false. It is the same as if
    // every day of them had been asked for
    pub fn goes_to(&mut self, ad: i32, seen: &mut dyn FnMut(&Passed) -> bool) -> bool {
        let Ok(land) = Land::read(&self.dir, &self.library) else { return false };
        let Some(mut s) = Sim::again(&land, &self.kept) else { return false };
        (s.lives.deeds, s.lives.falls, s.line.acts) = (self.deeds.clone(), self.falls.clone(), self.acts.clone());
        let mut on = true;
        while on && s.year < ad - FIRST {
            s.goes_on();
            on = self.passed(&s, seen);
        }
        if s.year != self.year {
            (self.kept, self.year) = (s.keep(), s.year);
        }
        on
    }
    pub(super) fn passed(&mut self, s: &Sim, seen: &mut dyn FnMut(&Passed) -> bool) -> bool {
        self.laid = self.laid.later(s);
        let mut news: Vec<&News> = s.news.iter().filter(|n| n.day >= s.now()).collect();
        news.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        seen(&Passed { ad: said(s.year), people: s.living.len(), city: s.places[s.city()].pop, news: news.iter().map(|n| n.text.as_str()).collect() })
    }
    // The player has seen to somebody's trouble. The book of the next morning knows of it, and all that follows does
    pub fn did(&mut self, d: Deed) {
        if !self.deeds.contains(&d) {
            self.deeds.push(d);
        }
    }
    // Somebody is dead who was not to die. Nobody does twice
    pub fn fell(&mut self, f: Fall) {
        if !self.falls.iter().any(|g| g.who == f.who) {
            self.falls.push(f);
        }
    }
    pub fn deeds(&self) -> &[Deed] {
        &self.deeds
    }
    // everything there is to know on the morning of a day from this year on. Days only go forward
    pub fn book(&mut self, today: i32) -> Option<Book> {
        if book::year(today) <= self.year || !self.goes_to(book::ad(today), &mut |_| true) {
            return None;
        }
        let land = Land::read(&self.dir, &self.library).ok()?;
        let mut was = Sim::again(&land, &self.kept)?;
        (was.lives.deeds, was.lives.falls, was.line.acts) = (self.deeds.clone(), self.falls.clone(), self.acts.clone());
        let mut then = was.clone();
        then.goes_on();
        self.book_of(&was, then, today)
    }
    pub(super) fn book_of(&mut self, was: &Sim, then: Sim, today: i32) -> Option<Book> {
        let mut laid = self.laid.later(&then);
        let mut now = then.clone().morning(was, today);
        now.places.iter_mut().zip(&laid.at).for_each(|(p, q)| p.at = *q);
        laid.rooms_of(&now);
        let mut b = Self::shown(&now, &laid, self.view, today)?;
        b.ahead = then.ahead(&now, &laid, &b);
        self.city = Some(now.plan_of(today));
        Some(b)
    }
    // its streets and houses on the same morning. What is in city.bin is the city on the first day of the game
    pub fn city(&self) -> Option<&City> {
        self.city.as_ref()
    }
    pub(super) fn shown(s: &Sim, laid: &Laid, view: View, today: i32) -> Option<Book> {
        let o = columns(s, laid, view, today);
        let l = book::past::columns(s, &o);
        Book::of(o, Some(l))
    }
}
impl Sim<'_> {
    // The land as it is on the morning of a day of the year that has been worked out: whatever comes after it nobody knows yet. `was`: how it stood at
    // the end of the year before. Numbers stay what they are; who is not born yet, and what is not built yet, is not to be found anywhere
    pub(super) fn morning(mut self, was: &Sim, today: i32) -> Self {
        let s = &mut self;
        let start = s.now();
        let (people, homes, firms) = (was.all.len(), was.homes.len(), was.firms.len());
        let there = |day: i32| day < today;
        // who lives where, and with whom
        let mut home: Vec<u32> = was.all.iter().map(|p| p.home).collect();
        home.resize(s.all.len(), NONE);
        // and since when nobody has lived in the houses that stand empty
        let mut free: Vec<i32> = was.homes.iter().map(|h| h.free).collect();
        free.resize(s.homes.len(), i32::MIN);
        for w in s.went.iter().filter(|w| there(w.0)) {
            let of = std::mem::replace(&mut home[w.1 as usize], w.2);
            if of != NONE {
                free[of as usize] = free[of as usize].max(w.0);
            }
        }
        for (p, of) in s.all.iter().zip(&home).filter(|p| *p.1 != NONE && p.0.died >= start && there(p.0.died)) {
            free[*of as usize] = free[*of as usize].max(p.died);
        }
        let mut with: Vec<u32> = was.all.iter().map(|p| p.partner).collect();
        with.resize(s.all.len(), NONE);
        for e in s.events[was.events.len()..].iter().filter(|e| e.kind == Kind::Wed && there(e.day)) {
            (with[e.a as usize], with[e.b as usize]) = (e.b, e.a);
        }
        // who has not come yet, be it into the world or from elsewhere: until that day nobody knows of them
        let mut comes = HashMap::new();
        s.went.iter().filter(|w| home[w.1 as usize] == NONE).for_each(|w| { comes.entry(w.1).or_insert(w.0); });
        for (k, p) in s.all.iter_mut().enumerate() {
            if p.born == NEVER || k >= people && home[k] == NONE {
                p.born = comes.get(&(k as u32)).map_or(p.born, |d| p.born.max(*d));
                (p.mother, p.father, p.partner, p.home, p.died) = (NONE, NONE, NONE, NONE, p.born);
                continue;
            }
            if !there(p.died) {
                (p.died, p.cause) = (ALIVE, Cause::None);
            }
            (p.home, p.partner) = (home[k], with[k]);
        }
        for k in 0..s.all.len() {
            let q = s.all[k].partner;
            if s.all[k].died != ALIVE || q != NONE && s.all[q as usize].died != ALIVE {
                s.all[k].partner = NONE;
            }
        }
        let alive: Vec<u32> = (0..s.all.len() as u32).filter(|p| s.all[*p as usize].died == ALIVE).collect();
        let born: Vec<i32> = s.all.iter().map(|p| p.born).collect();
        s.all.iter_mut().for_each(|p| p.kids.retain(|k| there(born[*k as usize])));
        s.homes.iter_mut().for_each(|h| h.who.clear());
        alive.iter().for_each(|p| s.homes[s.all[*p as usize].home as usize].who.push(*p));
        for (k, h) in s.homes.iter_mut().enumerate() {
            if k >= homes && !there(h.from) {
                (h.place, h.to) = (NONE, today);
            } else if !h.who.is_empty() || !there(h.to) {
                h.to = ALIVE;
            }
            h.free = free[k].max(h.from);
        }
        // whom they belong to
        s.deals.retain(|d| there(d.day));
        s.deeds_say();
        s.not_yet(today);
        // work
        for x in &mut s.spells[..] {
            if !there(x.from) {
                (x.who, x.firm) = (NONE, NONE);
            } else if !there(x.to) {
                (x.to, x.why) = (ALIVE, Why::Still);
            }
        }
        for (k, f) in s.firms.iter_mut().enumerate() {
            f.owner = NONE;
            f.staff.clear();
            if f.from == NEVER || k >= firms && !there(f.from) {
                (f.place, f.to, f.end) = (NONE, today, Ended::Open);
            } else if !there(f.to) {
                (f.to, f.end) = (ALIVE, Ended::Open);
            }
        }
        s.all.iter_mut().for_each(|p| p.job = NONE);
        for (k, x) in s.spells.iter().enumerate().filter(|x| x.1.to == ALIVE && x.1.who != NONE) {
            let (p, f) = (&mut s.all[x.who as usize], &mut s.firms[x.firm as usize]);
            (p.job, p.spell) = (x.firm, k as u32);
            f.staff.push(x.who);
            if x.boss {
                f.owner = x.who;
            }
        }
        for (f, w) in s.firms.iter_mut().zip(&was.firms) {
            f.peak = f.peak.min(w.peak.max(f.staff.len() as u32));
        }
        // (whoever has other rooms by the end of the year is still where they were)
        for k in 0..s.firms.len() as u32 {
            if s.firms[k as usize].to == ALIVE && s.firms[k as usize].place != NONE && s.in_rooms(k) {
                if let Some(r) = s.town.room_on(k, &[was.firms.get(k as usize).map_or(NONE, |f| f.plot), s.firms[k as usize].plot], today) {
                    s.firms[k as usize].plot = r;
                }
            }
        }
        // what there is to tell
        s.events.retain(|e| there(e.day) && !comes.contains_key(&e.a));
        s.links.retain(|l| there(l.from));
        s.news.retain(|n| there(n.day));
        s.cases.retain(|c| there(c.day));
        for (k, x) in s.strains.iter_mut().enumerate().filter(|x| !there(x.1.till) || x.1.now > 0) {
            let of = |c: &&Case| c.strain as usize == k;
            x.cases = s.cases.iter().filter(of).count() as u32;
            x.dead = s.cases.iter().filter(of).filter(|c| c.dies && there(c.ends)).count() as u32;
            x.now = s.cases.iter().filter(of).filter(|c| !there(c.ends)).count() as u32;
            x.seen.retain(|p| there(p.1));
        }
        let l = &mut s.lives;
        let hidden: Vec<bool> = l.past.iter().map(|h| !there(h.day) || comes.contains_key(&h.who)).collect();
        l.past.iter_mut().zip(&hidden).filter(|h| *h.1).for_each(|(h, _)| (h.who, h.because) = (NONE, NONE));
        l.minds.iter_mut().for_each(|m| m.mem.retain(|m| !hidden[m.what as usize]));
        l.how.retain(|p, h| s.all[*p as usize].died != ALIVE && !hidden[*h as usize]);
        // (whoever waits for help still does, or has just died)
        l.open.retain(|o| there(o.since) && !there(o.till) && s.all[o.who as usize].died == ALIVE);
        // the places
        s.places.iter_mut().filter(|p| !there(p.to)).for_each(|p| p.to = ALIVE);
        s.places.iter_mut().for_each(|p| p.pop = 0);
        alive.iter().for_each(|p| s.places[s.homes[s.all[*p as usize].home as usize].place as usize].pop += 1);
        let now: Vec<u16> = s.places.iter().map(|p| p.pop as u16).collect();
        if let Some(l) = s.pops.last_mut() {
            *l = now;
        }
        let of_year = |d: i32| d >= start && there(d);
        if let Some(c) = s.counts.last_mut() {
            *c = [alive.len() as u32, s.places.iter().filter(|p| p.to == ALIVE).count() as u32, s.all.iter().filter(|p| of_year(p.born)).count() as u32, s.all.iter().filter(|p| p.home != NONE && of_year(p.died)).count() as u32];
        }
        if let Some(l) = s.hits.last_mut() {
            l.iter_mut().for_each(|n| *n = 0);
            s.cases.iter().filter(|c| of_year(c.day)).for_each(|c| if let Some(n) = l.get_mut(c.place as usize) { *n += 1 });
        }
        // what grew bit by bit has grown as far as the year has come
        let t = (today - start) as f32 / YEAR as f32;
        // (what somebody was given or paid was so on that day)
        let paid: HashMap<u32, (f32, f32)> = s.line.paid.iter().map(|x| (x.1, s.paid(x.1, today))).collect();
        let paid = |k: usize| paid.get(&(k as u32)).copied().unwrap_or((0.0, 0.0));
        s.all.iter_mut().enumerate().zip(&was.all).filter(|_| t < 1.0).for_each(|((k, p), w)| {
            let (all, sofar) = paid(k);
            let end = p.purse - all + sofar;
            p.purse = w.purse + (end - sofar - w.purse) * t + sofar;
            // (whoever is played has no more in it than they can spend, `purse_on`)
            if s.line.was_played(k as u32) { p.purse = p.purse.min(end).max(0.0) }
        });
        s.living = alive;
        self
    }
}
