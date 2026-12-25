// What somebody does and why, in words; and whole days of a household, told so that somebody else would want to read them.
use super::books::{Town, NONE};
use super::cards::As;
use super::*;
use super::books::calendar;
use crate::people::book::{day_of, Book, To};
use std::path::Path;

// something somebody did: from when to when, and why. `dull`: the reason is nothing anybody would ask about
#[derive(Clone, Debug)]
pub struct Line { pub at: T, pub till: T, pub who: u32, pub offer: u16, pub text: String, pub why: String, pub weight: f32, pub dull: bool, pub kind: Kind }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Did, Note, Bed, Up, Walk }

pub const WEEK: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub fn clock(t: T) -> String {
    format!("{}:{:02}", t.rem_euclid(DAY) / 60, t.rem_euclid(60))
}
pub fn long(mins: f32) -> String {
    let m = mins.round() as i32;
    match (m / 60, m % 60) { (0, m) => format!("{m} min"), (h, 0) => format!("{h} h"), (h, m) => format!("{h} h {m} min") }
}
impl Life {
    // what they are doing right now: "takes a shower"
    pub fn says(&self, i: usize, step: &Step) -> String {
        let c = cards();
        let (x, h) = (&c.offers[step.offer as usize], self.home(i));
        let mut t = x.says.clone();
        if let Some(w) = x.what.get(step.what as usize) {
            t = t.replace("{what}", &w.name);
        }
        if t.contains("{child}") {
            let all: Vec<&str> = h.things.get(step.thing as usize).map_or(vec![], |q| (0..h.children.len()).filter(|k| *k == q.child as usize || x.kids && h.gets_along(q.child as usize, *k, x, self.now)).map(|k| h.children[k].name.as_str()).collect());
            t = t.replace("{child}", &match all.len() { 0 => "the child".into(), 1 => all[0].to_string(), n => format!("{} and {}", all[..n - 1].join(", "), all[n - 1]) });
        }
        if t.contains("{thing}") {
            t = t.replace("{thing}", h.things.get(step.thing as usize).map_or("something", |q| c.all[q.card as usize].name.as_str()));
        }
        // (on the way `what` is how: 1 with what they have at home)
        t = t.replace("{goes}", if x.does != As::Way || step.what == 0 { "goes" } else if h.rides == home::BICYCLE { "cycles" } else { "drives" });
        t = t.replace("to {place}", &if step.spot == h.spot { "home".into() } else { format!("to {}", self.place(i, step.spot)) }).replace("{place}", &self.place(i, step.spot));
        // the cards say "their" of everybody
        let (his, him) = if self.souls[i].woman { ("her", "herself") } else { ("his", "himself") };
        t.split(' ').map(|w| match w { "their" => his, "themselves" => him, w => w }).collect::<Vec<_>>().join(" ")
    }
    // who somebody is, in a line
    pub fn who(&self, i: usize) -> String {
        let s = &self.souls[i];
        let mut traits: Vec<(f32, &str)> = (0..5).map(|k| (s.mind[k].abs(), [["timid", "bold"], ["cool", "warm"], ["easy-going", "hard-working"], ["of fixed habits", "curious"], ["calm", "hot-tempered"]][k][(s.mind[k] > 0.0) as usize])).filter(|x| x.0 > 0.3).collect();
        traits.sort_by(|a, b| b.0.total_cmp(&a.0));
        let job = s.job.as_ref().map_or("no work".into(), |(w, at)| format!("{} at {}", w.title, self.spots[*at as usize].name));
        format!("{}, {}, {job}{}{}", s.name, s.age, if traits.is_empty() { String::new() } else { format!("; {}", traits.iter().take(3).map(|x| x.1).collect::<Vec<_>>().join(", ")) }, s.ill.map_or(String::new(), |w| format!("; ill: {w}")))
    }
    pub fn place(&self, i: usize, spot: u32) -> String {
        if spot == self.home(i).spot { "home".into() } else { self.spots[spot as usize].name.clone() }
    }
    // and why, in words that go on from "because" or stand by themselves
    pub fn why(&self, i: usize) -> String {
        let s = &self.souls[i];
        let d = s.doing;
        let level = |k: usize| s.need[k];
        let name = |j: u32| if j == NONE || j == i as u32 { "somebody".to_string() } else { self.souls[j as usize].name.clone() };
        match d.step.why {
            Why::Nothing => "nothing better to do".into(),
            Why::Need(k) | Why::Before(k) => {
                let l = level(k as usize);
                let before = matches!(d.step.why, Why::Before(_)).then(|| self.due(i, d.till)).flatten().filter(|x| x.from - d.till < 150);
                let much = if l < 0.18 { 0 } else if l < 0.42 { 1 } else { 2 };
                if let Some(x) = before {
                    return match k as usize { FOOD => format!("nothing to eat until {} otherwise", clock(x.till)), WASH => "work is soon".into(), _ => "there is time for it before work".into() };
                }
                [["very hungry", "hungry", "could eat something"], ["can hardly keep the eyes open", "tired", "a little tired"], ["it is urgent", "has to", "to be on the safe side"], ["cannot stand the own smell any more", "does not feel clean", "likes to be clean"], ["lonely", "has not talked to anybody for a while", "likes company"], ["bored stiff", "bored", "for fun"], ["everything aches", "wants to sit comfortably", "to rest a little"], ["needs to be alone for once", "wants some peace", "likes the quiet"]][k as usize][much].into()
            }
            Why::Due => "it is time for it again".into(),
            Why::Home(k) => match k as usize { GROCERIES => "there is hardly anything left to eat at home".into(), DISHES => "the dirty dishes pile up".into(), LAUNDRY => "clean clothes are running out".into(), WET => "wet washing does not dry in a heap".into(), DIRT => "cannot stand the dirt any longer".into(), RUBBISH => "the bin is full".into(), WATER => "the buckets are nearly empty".into(), FUEL => "there is hardly anything left to burn".into(), _ => "it is broken".into() },
            Why::Joy => if s.to[d.step.offer as usize].taste > 0.45 { "loves it".into() } else { "feels like it".into() },
            Why::Habit => "as always at this hour".into(),
            Why::Child(k) => self.home(i).children.get(k as usize).map_or("for the child".into(), |c| match cards().offers[d.step.offer as usize].tends {
                [f, ..] if f > 0.0 && c.need[0] < 0.4 => format!("{} is hungry", c.name),
                // (the sentence says already whom it is for)
                q if q != [0.0; 4] => String::new(),
                _ => format!("for {}", c.name),
            }),
            Why::Duty => String::new(),
            Why::Called(j) => if j == NONE { "the others are hungry too".into() } else { format!("{} called that dinner is ready", name(j)) },
            Why::Order => "was told to".into(),
            Why::Again => String::new(),
            Why::Bed => match self.due(i, d.from).filter(|x| x.first && x.from - d.from < 900) { Some(x) => format!("has to be at work at {}", clock(x.from)), None if s.need[SLEEP] < 0.2 => "dead tired".into(), None => "bedtime".into() },
            Why::Wait(j) => if j == NOBODY { "it is still running".into() } else { format!("{} is {}", name(j), if d.step.thing != TOWN && ROOMS[cards().all[self.home(i).things[d.step.thing as usize].card as usize].room] == "bath" { "in there" } else { "at it" }) },
            Why::With(j) => format!("{} is doing it too", name(j)),
        }
    }
    pub(super) fn tells(&mut self, i: usize) {
        if !self.watched[i] {
            return;
        }
        let d = self.souls[i].doing;
        let x = &cards().offers[d.step.offer as usize];
        let weight = if x.feel.is_some() || !x.what.is_empty() { 0.4 } else { 0.2 } + (d.step.mins / 240.0).min(0.3);
        let dull = match d.step.why { Why::Need(k) | Why::Before(k) => self.souls[i].need[k as usize] > 0.42, Why::Due | Why::Habit | Why::Duty | Why::Nothing | Why::Again => true, Why::Joy => self.souls[i].to[d.step.offer as usize].taste < 0.45, Why::Bed => self.due(i, d.from).filter(|x| x.first && x.from - d.from < 900).is_none(), _ => false };
        let kind = match x.does { As::Sleep => Kind::Bed, As::Way => Kind::Walk, _ => Kind::Did };
        let text = if kind == Kind::Bed { format!("goes to bed{}", self.feels_so(i, d.from).map_or(String::new(), |w| format!(" {w}"))) } else { self.says(i, &d.step) };
        let line = Line { at: d.from, till: d.till, who: i as u32, offer: d.step.offer, text, why: self.why(i), weight, dull, kind };
        self.told.push(line);
    }
    pub(super) fn note(&mut self, i: usize, t: T, text: String, weight: f32) {
        self.says_so(i, t, text, weight, Kind::Note);
    }
    pub(super) fn says_so(&mut self, i: usize, t: T, text: String, weight: f32, kind: Kind) {
        if self.watched[i] {
            self.told.push(Line { at: t, till: t, who: i as u32, offer: 0, text, why: String::new(), weight, dull: true, kind });
        }
    }
    // how somebody feels and what that comes from: "glad: ran, and feels ten years younger"
    pub fn feels_so(&self, i: usize, t: T) -> Option<String> {
        let s = &self.souls[i];
        let mood = s.mood(t);
        let word = [(0.28, "happy"), (0.13, "glad"), (0.04, "content")].iter().find(|w| mood > w.0).or([(-0.35, "miserable"), (-0.18, "low"), (-0.07, "a little low")].iter().find(|w| mood < w.0))?.1;
        let mut l: Vec<&Mood> = s.moods.iter().filter(|m| m.now(t) * mood > 0.0 && m.now(t).abs() > 0.02).collect();
        l.sort_by(|a, b| b.now(t).abs().total_cmp(&a.now(t).abs()));
        let mut why: Vec<String> = l.iter().take(2).map(|m| self.cause(m.of)).collect();
        if why.is_empty() && mood < 0.0 {
            let k = (0..N).min_by(|a, b| s.need[*a].total_cmp(&s.need[*b])).unwrap();
            why.push(["hungry", "worn out", "unwell", "has not washed", "nobody to talk to", "a dull day", "everything aches", "never a moment alone"][k].into());
        }
        Some(if why.is_empty() { word.into() } else { format!("{word}: {}", why.join(", and ")) })
    }
    pub fn cause(&self, c: Cause) -> String {
        let l = &cards().offers;
        let name = |j: u32| self.souls[j as usize].name.clone();
        match c {
            Cause::Did(o) => l[o as usize].feel.as_ref().map_or(String::new(), |f| f.says.clone()),
            Cause::Wrong(o, k) => l[o as usize].wrong[k as usize].says.split('.').next().unwrap_or("").into(),
            Cause::Slept(well) => if well { "slept well" } else { "slept badly" }.into(),
            Cause::Late => "came late to work".into(),
            Cause::Woken(j) => format!("{} was so loud at night", name(j)),
            Cause::Shared(j) => format!("what {} cooked", name(j)),
            Cause::Day(good) => if good { "a good day at work" } else { "a bad day at work" }.into(),
            Cause::Ate(good) => if good { "the meal turned out well" } else { "the meal was a failure" }.into(),
            Cause::Broke => "something is broken again".into(),
            Cause::Mended(well) => if well { "repaired it" } else { "could not repair it" }.into(),
        }
    }
    // The days of one person, or of all who are watched, the small things of a morning in one line
    pub fn days(&self, only: Option<u32>) -> String {
        let c = cards();
        let mut o = String::new();
        let mut day = T::MIN;
        let l: Vec<&Line> = self.told.iter().filter(|x| only.is_none_or(|w| w == x.who)).collect();
        let mut k = 0;
        while k < l.len() {
            let x = l[k];
            // (the day ends when they are in bed)
            if (x.at - 210).div_euclid(DAY) != day {
                day = (x.at - 210).div_euclid(DAY);
                let noon = day * DAY + 780;
                o += &format!("\n{}, {} {}: {:.0} degrees{}\n", WEEK[day.rem_euclid(7) as usize], day_of(day), calendar(day), self.warm(noon), if self.rains(noon) { ", rain" } else { "" });
            }
            let name = if only.is_some() { String::new() } else { format!("{} ", self.souls[x.who as usize].name) };
            let small = |x: &Line| x.kind == Kind::Did && x.dull && x.till - x.at < 13 && c.offers[x.offer as usize].does != As::Work;
            let mut parts = vec![];
            let from = x.at;
            let mut till = x.till;
            while k < l.len() && l[k].who == x.who && small(l[k]) && parts.len() < 6 {
                let step = l[k].text.clone();
                if !parts.contains(&step) { parts.push(step) }
                till = l[k].till;
                k += 1;
            }
            if parts.len() > 1 {
                let last = parts.pop().unwrap();
                o += &format!("  {:>5}  {name}{} and {last}\n", clock(from), parts.join(", "));
                continue;
            }
            if let Some(p) = parts.pop() {
                o += &format!("  {:>5}  {name}{p}, {}\n", clock(from), long((till - from) as f32));
                continue;
            }
            k += 1;
            // the way there is part of what is done there
            let next = l.get(k).filter(|n| n.who == x.who);
            if x.kind == Kind::Walk && next.is_some_and(|n| n.kind != Kind::Walk && x.text.split_once(" to ").map(|p| p.1).is_some_and(|p| n.text.contains(p) || p == "home")) && x.till - x.at < 25 {
                continue;
            }
            let long = if x.till - x.at < 3 || matches!(x.kind, Kind::Note | Kind::Up | Kind::Bed) { String::new() } else { format!(", {}", long((x.till - x.at) as f32)) };
            o += &format!("  {:>5}  {name}{}{long}{}\n", clock(x.at), x.text, if x.why.is_empty() || x.dull { String::new() } else { format!(" ({})", x.why) });
        }
        o
    }
}
// whom somebody means: a number, or a part of a name of somebody who is alive
fn find(b: &Book, w: &str) -> Option<u32> {
    if let Ok(n) = w.parse::<u32>() {
        return ((n as usize) < b.people && b.alive(n)).then_some(n);
    }
    b.search(w, 40).into_iter().find_map(|(_, _, to)| match to { To::Person(p) if b.alive(p) && b.age(p, b.today) >= 18 => Some(p), _ => None })
}
pub fn command(a: &[String]) -> Result<String, String> {
    let [folder, who, rest @ ..] = a else { return Err("worldsim live <folder of a world, or a year: a town made up for it> <person: number or name> [days] [all]".into()) };
    let made = folder.parse::<i32>().ok().filter(|y| (1700..2200).contains(y) && !Path::new(folder).exists());
    let book = || Book::read(Path::new(folder)).ok_or(format!("{folder}: nobody lives there"));
    let days: i32 = rest.first().and_then(|d| d.parse().ok()).unwrap_or(7);
    if who == "count" {
        let n = |k: usize, usual: usize| rest.get(k).and_then(|d| d.parse().ok()).unwrap_or(usual);
        let town = if let Some(y) = made { Town::made_up_in(7, n(0, 1000), y) } else { sums::many(&book()?, n(0, 1000)) };
        return Ok(sums::count(&mut Life::new(&town), n(1, 30) as i32).text());
    }
    let (town, p) = if let Some(y) = made {
        (Town::made_up_in(7, 300, y), who.parse().map_err(|_| "in a made-up town somebody is a number")?)
    } else {
        let b = book()?;
        let p = find(&b, who).ok_or(format!("nobody alive is called {who}"))?;
        (Town::of(&b, &Town::place(&b, b.house(b.home(p)).place)), p)
    };
    let mut l = Life::new(&town);
    let i = l.of(p).ok_or("they have no home, or are not grown up")?;
    for j in l.home(i).who.clone() {
        l.watched[j as usize] = true;
    }
    let start = l.now;
    l.run(start + days * DAY);
    let h = l.home(i);
    let mut o = format!("{}\n", l.who(i));
    for j in h.who.iter().filter(|j| **j != i as u32) {
        o += &format!("At home with {}\n", l.who(*j as usize));
    }
    for k in &h.children {
        o += &format!("and {}, {}\n", k.name, k.age);
    }
    o += &l.days((!rest.iter().any(|r| r == "all")).then_some(i as u32));
    Ok(o)
}
