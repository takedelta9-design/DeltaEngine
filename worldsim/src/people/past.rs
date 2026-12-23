// What people went through and what of it they still carry, out of lives.bin (worked out in lives.rs). The file stands beside people.bin and belongs to
// exactly that one; a world without it, or from before there was one, reads as it always did.
use super::*;
use crate::people::jobs::{cards, FEELINGS};
use crate::people::Sim;

const LIVES: u32 = 0x3256_494C;
pub struct Told { pub day: i32, pub who: u32, pub by: u32, pub and: u32, pub text: u32, pub place: u32, pub because: u32, pub card: u32 }
pub struct Kept { pub who: u32, pub feel: usize, pub by: f32, pub day: i32, pub what: u32 }
pub struct Can { pub who: u32, pub card: u32, pub much: f32, pub years: f32 }
// somebody has waited since that day, and nobody comes: `why`, as in lives.rs. Until `till` they hope for it. `taught`: nobody can do it who has not learnt it `days`: what work it is for one who knows how
pub struct Trouble { pub who: u32, pub since: i32, pub what: u64, pub card: u32, pub text: u32, pub by: u32, pub and: u32, pub why: u8, pub days: f32, pub till: i32, pub taught: bool }
pub struct Past {
    role: Vec<u32>,
    pub told: Vec<Told>,
    pub(super) texts: Vec<String>,
    pub(super) cards: Vec<String>,
    pub open: Vec<Trouble>, // who waits for help this morning
    pub(super) kept: Vec<Kept>,
    pub(super) skills: Vec<Can>,
    pub(super) how: HashMap<u32, u32>, // who died of something with a name: what it was
    mine: Index,  // of a person: what happened to them
    pub(super) keeps: Index, // what they remember
    can: Index,
    pub(super) after: Index, // of something that happened: what came of it
}
fn sum(d: &[u32]) -> u32 {
    d.iter().fold(7, |a, x| a.wrapping_mul(16777619) ^ x)
}
// what stands in lives.bin, beside these columns of people.bin
pub(in crate::people) fn columns(s: &Sim, people: &[u32]) -> Vec<u32> {
    let l = &s.lives;
    let open: Vec<serde_json::Value> = l.open.iter().map(|o| serde_json::json!([o.who, o.since, format!("{:x}", o.what), o.card, o.text, o.by, o.and, o.why, o.days, o.till, o.taught])).collect();
    let words = serde_json::json!({ "open": open, "texts": l.texts, "cards": cards().all.iter().map(|c| c.job.as_str()).collect::<Vec<_>>() }).to_string();
    let mut words = words.into_bytes();
    words.resize(words.len().div_ceil(4) * 4, b' ');
    let mut how: Vec<(u32, u32)> = l.how.iter().map(|h| (*h.0, *h.1)).collect();
    how.sort();
    let (kept, skills): (usize, usize) = (l.minds.iter().map(|m| m.mem.len()).sum(), l.minds.iter().map(|m| m.skill.len()).sum());
    let mut o: Vec<u32> = vec![LIVES, sum(people), s.all.len() as u32, s.spells.len() as u32, l.past.len() as u32, kept as u32, skills as u32, how.len() as u32, words.len() as u32 / 4, s.homes.len() as u32];
    o.extend(words.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())));
    o.extend((0..s.spells.len()).map(|k| l.role.get(k).copied().unwrap_or(255) as u32));
    o.extend(l.past.iter().flat_map(|h| [h.day as u32, h.who, h.by, h.and, h.text, h.place, h.because, h.card]));
    o.extend(l.minds.iter().enumerate().flat_map(|(p, m)| m.mem.iter().flat_map(move |m| [p as u32, m.feel as u32 | (m.of as u32) << 8, m.by.to_bits(), m.day as u32, m.what])));
    o.extend(l.minds.iter().enumerate().flat_map(|(p, m)| m.skill.iter().flat_map(move |s| [p as u32, s.card as u32, s.much.to_bits(), s.years.to_bits()])));
    o.extend(how.iter().flat_map(|h| [h.0, h.1]));
    o.extend((0..s.homes.len()).map(|h| l.wear.get(h).copied().unwrap_or(0.0).to_bits()));
    o
}
impl Past {
    pub fn of(d: &[u32], people: &[u32]) -> Option<Past> {
        if d.len() < 10 || d[0] != LIVES || d[1] != sum(people) {
            return None;
        }
        let n = |i: usize| d[i] as usize;
        let (many, spells, told, kept, skills, how, words, homes) = (n(2), n(3), n(4), n(5), n(6), n(7), n(8), n(9));
        if d.len() != 10 + words + spells + told * 8 + kept * 5 + skills * 4 + how * 2 + homes {
            return None;
        }
        let v: serde_json::Value = serde_json::from_slice(&letters(&d[10..10 + words])).ok()?;
        let list = |k: &str| v[k].as_array().map(|l| l.iter().map(|t| t.as_str().unwrap_or("").to_string()).collect::<Vec<_>>()).unwrap_or_default();
        let mut at = 10 + words;
        let mut take = |n: usize| { at += n; &d[at - n..at] };
        let role = take(spells).to_vec();
        let told: Vec<Told> = take(told * 8).chunks_exact(8).map(|c| Told { day: c[0] as i32, who: c[1], by: c[2], and: c[3], text: c[4], place: c[5], because: c[6], card: c[7] }).collect();
        let kept: Vec<Kept> = take(kept * 5).chunks_exact(5).map(|c| Kept { who: c[0], feel: (c[1] & 255) as usize, by: f32::from_bits(c[2]), day: c[3] as i32, what: c[4] }).collect();
        let skills: Vec<Can> = take(skills * 4).chunks_exact(4).map(|c| Can { who: c[0], card: c[1], much: f32::from_bits(c[2]), years: f32::from_bits(c[3]) }).collect();
        let how = take(how * 2).chunks_exact(2).map(|c| (c[0], c[1])).collect();
        let mine = Index::new(many, &|put| told.iter().enumerate().for_each(|(i, t)| put(t.who, i as u32)));
        let after = Index::new(told.len(), &|put| told.iter().enumerate().for_each(|(i, t)| put(t.because, i as u32)));
        let keeps = Index::new(many, &|put| kept.iter().enumerate().for_each(|(i, t)| put(t.who, i as u32)));
        let can = Index::new(many, &|put| skills.iter().enumerate().for_each(|(i, t)| put(t.who, i as u32)));
        let num = |v: &serde_json::Value| v.as_i64().unwrap_or(0) as u32;
        let open = v["open"].as_array().map_or(vec![], |l| l.iter().map(|o| Trouble {
            who: num(&o[0]), since: num(&o[1]) as i32, what: u64::from_str_radix(o[2].as_str().unwrap_or(""), 16).unwrap_or(0), card: num(&o[3]), text: num(&o[4]), by: num(&o[5]), and: num(&o[6]), why: num(&o[7]) as u8, days: o[8].as_f64().unwrap_or(1.0) as f32, till: num(&o[9]) as i32, taught: o[10].as_bool().unwrap_or(false),
        }).collect());
        Some(Past { open, role, told, texts: list("texts"), cards: list("cards"), kept, skills, how, mine, keeps, can, after })
    }
}
impl Book {
    // what somebody is called who has learnt it: "roofer"
    pub fn job_name(&self, card: u32) -> String {
        self.past.as_ref().and_then(|l| l.cards.get(card as usize)).cloned().unwrap_or_default()
    }
    // what somebody was at a business on a day
    pub fn title_in(&self, firm: u32, boss: bool, p: u32, day: i32) -> &'static str {
        let t = &TRADES[self.trade(firm)];
        let late = (year(day) >= t.turn) as usize;
        let k = self.past.as_ref().filter(|_| !boss).and_then(|l| {
            let k = self.worked.of(p).iter().find(|k| { let j = self.spell(**k); j.firm == firm && !j.boss && j.from <= day && day <= j.to })?;
            Some(l.role[*k as usize] >> (late * 4) & 15)
        });
        k.and_then(|k| t.words(late == 1).nth(k as usize)).unwrap_or_else(|| t.title(boss, p, day))
    }
    // of something with a name: "in a fall from a roof"
    pub fn killed(&self, p: u32) -> Option<&str> {
        let l = self.past.as_ref()?;
        Some(&l.texts[l.told[*l.how.get(&p)? as usize].text as usize])
    }
    fn words(&self, l: &Past, h: u32) -> Vec<Bit> {
        let t = &l.told[h as usize];
        let text = &l.texts[t.text as usize];
        let mut o = vec![];
        let mut rest = text.as_str();
        // {by} is the first one named, {and} the second
        while let Some((i, w, who)) = [("{by}", t.by), ("{and}", t.and)].into_iter().filter_map(|(w, who)| rest.find(w).map(|i| (i, w, who))).min_by_key(|x| x.0) {
            o.extend([s(&rest[..i]), if who == NONE { s("somebody") } else { self.who(who) }]);
            rest = &rest[i + w.len()..];
        }
        o.push(s(rest));
        o
    }
    // what was behind it, back to where it began. Somebody else's part comes with their name
    fn behind(&self, l: &Past, h: u32) -> Vec<Bit> {
        let mut o = vec![];
        let (mut at, mut who) = (l.told[h as usize].because, l.told[h as usize].who);
        for k in 0..6 {
            if at == NONE {
                break;
            }
            let t = &l.told[at as usize];
            o.push(s(if k == 0 { " Behind it: " } else { "; and behind that: " }));
            if t.who != who && t.who != NONE {
                o.extend([self.who(t.who), s(", ")]);
                who = t.who;
            }
            o.extend(self.words(l, at));
            o.push(s(format!(" ({})", year(t.day))));
            at = t.because;
        }
        if !o.is_empty() {
            o.push(s("."));
        }
        o
    }
    // for a life: what no other line of it tells
    pub(super) fn marks(&self, p: u32) -> Vec<Line> {
        let Some(l) = &self.past else { return vec![] };
        l.mine.of(p).iter().filter(|h| {
            let t = &l.told[**h as usize];
            let text = &l.texts[t.text as usize];
            l.how.get(&p) != Some(h) && !l.after.of(**h).iter().any(|a| l.told[*a as usize].who == p) && (t.card != NONE || t.because != NONE && !text.contains("{by}"))
        }).map(|h| {
            let mut b = vec![s("To remember: ")];
            b.extend(self.words(l, *h));
            b.push(s("."));
            b.extend(self.behind(l, *h));
            line(l.told[*h as usize].day, b)
        }).collect()
    }
    pub(super) fn carries(&self, p: u32) -> Vec<Line> {
        let Some(l) = &self.past else { return vec![] };
        let day = if self.alive(p) { self.today - 1 } else { self.died(p) };
        let now = |k: &Kept| crate::people::lives::Memory { feel: k.feel as u8, of: 0, by: k.by, day: k.day, what: k.what }.now(day);
        let mut o: Vec<&Kept> = l.keeps.of(p).iter().map(|k| &l.kept[*k as usize]).collect();
        o.sort_by(|a, b| now(b).total_cmp(&now(a)));
        o.into_iter().map(|k| {
            let much = now(k);
            let mut b = vec![s(format!("{}{}: ", upper(FEELINGS[k.feel]), if much > 0.5 { ", deep" } else if much > 0.2 { "" } else { ", fading" }))];
            b.extend(self.words(l, k.what));
            b.push(s("."));
            b.extend(self.behind(l, k.what));
            line(k.day, b)
        }).collect()
    }
    pub(super) fn skilled(&self, p: u32) -> Vec<Line> {
        let Some(l) = &self.past else { return vec![] };
        l.can.of(p).iter().map(|k| &l.skills[*k as usize]).filter(|c| c.much > 0.1).map(|c| {
            line(NEVER, vec![s(format!("{}: {}, {} at it", upper(&l.cards[c.card as usize]), if c.much > 0.85 { "one of the best" } else if c.much > 0.6 { "good" } else if c.much > 0.3 { "knows the work" } else { "a beginner" }, count(c.years.round().max(1.0) as usize, "year", "years")))])
        }).collect()
    }
    // what is on somebody's mind, in their own words
    pub fn weighs(&self, p: u32) -> Option<String> {
        let l = self.past.as_ref()?;
        let day = self.today - 1;
        let now = |k: &Kept| crate::people::lives::Memory { feel: k.feel as u8, of: 0, by: k.by, day: k.day, what: k.what }.now(day);
        let k = l.keeps.of(p).iter().map(|k| &l.kept[*k as usize]).filter(|k| now(k) > 0.25).max_by(|a, b| now(a).total_cmp(&now(b)))?;
        let t = &l.told[k.what as usize];
        let name = |q: u32| if q == NONE { "somebody".to_string() } else { let r = self.related(p, q); if r.is_empty() { self.name(q) } else { format!("my {r} {}", self.first(q)) } };
        let what = super::folk::of_me(&l.texts[t.text as usize]).replace("{by}", &name(t.by)).replace("{and}", &name(t.and));
        Some(match k.feel {
            0 if what.starts_with("lost ") => format!("I {what} in year {}. Some days are longer than others.", year(t.day)),
            0 => format!("{}. It does not leave me.", upper(&what)),
            1 => format!("I am happy these days. You know: {what}."),
            2 => format!("I still see it before me: {what}."),
            3 => format!("Don't get me started. {}.", upper(&what)),
            4 => format!("I am proud of one thing: {what}."),
            5 => format!("I would rather not talk about it. {}.", upper(&what)),
            _ => format!("I am tired. {}.", upper(&what)),
        })
    }
    // what came of one job, for whoever writes its card: some of all there was, spread over the years
    pub fn job_tales(&self, job: &str, most: usize) -> String {
        let Some(l) = &self.past else { return "This world has no lives.bin that belongs to it".into() };
        let Some(c) = l.cards.iter().position(|c| c == job) else { return format!("No card called {job} was there when this world was made. There were: {}", l.cards.join(", ")) };
        let all: Vec<u32> = (0..l.told.len() as u32).filter(|h| { let t = &l.told[*h as usize]; t.card == c as u32 && !l.after.of(*h).iter().any(|a| l.told[*a as usize].card == c as u32) }).collect();
        let mut o = format!("{} things of {job} are still remembered or led to something. {} of them:\n", all.len(), all.len().min(most));
        for h in all.iter().step_by((all.len() / most.max(1)).max(1)).take(most) {
            o += &self.tale(l, *h);
        }
        let mut best: Vec<&Can> = l.skills.iter().filter(|x| x.card == c as u32 && self.alive(x.who)).collect();
        best.sort_by(|a, b| b.much.total_cmp(&a.much));
        o += &format!("alive and good at it: {}\n", best.iter().take(8).map(|x| format!("{} ({}: {:.2} after {:.0} years)", self.name(x.who), x.who, x.much, x.years)).collect::<Vec<_>>().join(", "));
        o
    }
    fn tale(&self, l: &Past, h: u32) -> String {
        let plain = |b: Vec<Bit>| b.into_iter().map(|b| match b { Bit::Say(t) | Bit::Link(t, _) => t }).collect::<String>();
        let t = &l.told[h as usize];
        let who = if t.who == NONE { "nobody in particular".into() } else { format!("{} (person {}), {}", self.name(t.who), t.who, self.age(t.who, t.day)) };
        format!("{:>4}  {}, {who}: {}.{}\n", year(t.day), self.places[t.place as usize].name, plain(self.words(l, h)), plain(self.behind(l, h)))
    }
    // the longest chains of one thing that came from another, no two of the same pattern
    pub fn stories(&self, most: usize) -> String {
        let Some(l) = &self.past else { return "This world has no lives.bin that belongs to it".into() };
        let chain = |h: u32| { let mut o = vec![h]; while l.told[o[o.len() - 1] as usize].because != NONE { o.push(l.told[o[o.len() - 1] as usize].because); } o };
        let mut found: Vec<(f32, u32, Vec<u32>)> = (0..l.told.len() as u32).filter(|h| l.after.of(*h).is_empty() && l.told[*h as usize].because != NONE).map(|h| {
            let c = chain(h);
            let t = |k: &u32| &l.told[*k as usize];
            let who: HashSet<u32> = c.iter().map(|k| t(k).who).collect();
            let jobs: HashSet<u32> = c.iter().map(|k| t(k).card).collect();
            let years = (t(&c[0]).day - t(&c[c.len() - 1]).day) as f32 / YEAR as f32;
            (c.len() as f32 + who.len() as f32 * 1.5 + jobs.len() as f32 * 1.5 + years.min(12.0) * 0.25, h, c.iter().map(|k| t(k).text).collect())
        }).collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut lens: Vec<usize> = vec![0; 8];
        found.iter().for_each(|f| lens[f.2.len().min(7)] += 1);
        let mut kinds: HashMap<&[u32], usize> = HashMap::new();
        found.iter().for_each(|f| *kinds.entry(&f.2).or_default() += 1);
        let mut o = format!("{} chains of 2, {} of 3, {} of 4, {} of 5, {} longer; {} patterns\n", lens[2], lens[3], lens[4], lens[5], lens[6] + lens[7], kinds.len());
        let mut seen = HashSet::new();
        for f in found.iter().filter(|f| seen.insert(&f.2)).take(most) {
            o += &format!("{} like it. {}", kinds[&f.2[..]], self.tale(l, f.1));
        }
        o
    }
}
