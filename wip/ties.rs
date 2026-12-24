// What people are to one another and what comes of it when they talk. Every tie goes one way: what A thinks of B need not be what B thinks of A.
// What can be said stands on cards ("talk" in worldsim/life); here is who says what to whom and how it is taken. Nobody can be won over by saying the
// same nice thing ten times: what somebody has heard lately from the same person counts for little and begins to sound false, and how far two can come to
// like each other depends on what they are like and what they have been through together, not on the number of words.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grudge { Chores, Noise, Door, Words, Waited, Unkind }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sore { pub what: Grudge, pub by: f32, pub at: T }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tie {
    pub who: u32,   // in Life::souls
    pub like: f32,  // -1 to 1
    pub trust: f32, // -1 to 1
    pub love: f32,  // 0 to 1
    pub known: f32, // 0 a stranger to 1 inside out
    pub kin: bool,
    pub seen: T,    // when they last talked
    pub day: (i32, f32), // how much better they have come to like them today
    pub said: Vec<(u16, T, f32)>, // what they have said to them lately, and how often
    pub sore: Vec<Sore>, // what they hold against them
    pub knows: Vec<T>, // of the news of the one the other was told: which, by when it happened
    pub shared: Vec<(u16, T)>, // what they did together that was good
}
impl Tie {
    pub fn soreness(&self, t: T) -> f32 {
        self.sore.iter().map(|s| s.now(t)).sum()
    }
}
impl Sore {
    // half forgotten after twelve days
    pub fn now(&self, t: T) -> f32 {
        self.by * 0.5f32.powf((t - self.at).max(0) as f32 / (12.0 * 1440.0))
    }
}
// something that happened to somebody and is worth telling
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lived { pub who: u32, pub what: Cause, pub at: T, pub by: f32 }
// they have agreed to do something together
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Date { pub from: T, pub till: T, pub spot: u32, pub offer: u16, pub with: u32 }

impl Soul {
    pub fn tie(&self, j: u32) -> Option<&Tie> {
        self.knows.iter().find(|k| k.who == j)
    }
    pub(super) fn to_them(&mut self, j: u32, t: T) -> &mut Tie {
        let k = match self.knows.iter().position(|k| k.who == j) {
            Some(k) => k,
            None => {
                // who is hardly known makes room
                if self.knows.len() >= 60 {
                    let k = (0..self.knows.len()).filter(|k| !self.knows[*k].kin).min_by(|a, b| (self.knows[*a].known + self.knows[*a].like.abs()).total_cmp(&(self.knows[*b].known + self.knows[*b].like.abs()))).unwrap_or(0);
                    self.knows.swap_remove(k);
                }
                self.knows.push(Tie { who: j, seen: t - 30 * DAY, ..Default::default() });
                self.knows.len() - 1
            }
        };
        &mut self.knows[k]
    }
    pub fn likes(&self, j: u32) -> f32 {
        self.tie(j).map_or(0.0, |k| k.like)
    }
}
impl Life {
    // How well two suit each other, about -0.5 to 1: whether they are curious about the same things and keep the same order, whether somebody is warm,
    // whether both flare up, and something nobody can explain
    pub fn suits(&self, i: usize, j: usize) -> f32 {
        let (a, b) = (&self.souls[i], &self.souls[j]);
        let near = |k: usize| 1.0 - (a.mind[k] - b.mind[k]).abs();
        let chance = unit(hash(a.key.min(b.key) ^ hash(a.key.max(b.key)))) - 0.5;
        let years = ((a.age - b.age).abs() as f32 / 40.0).min(1.0);
        (0.28 + 0.17 * near(3) + 0.10 * near(2) + 0.08 * near(0) + 0.14 * b.mind[1] - 0.20 * a.mind[4].max(0.0) * b.mind[4].max(0.0) - 0.10 * b.mind[4].max(0.0) - 0.15 * years + 0.7 * chance).clamp(-0.6, 1.0)
    }
    // how much somebody can come to like somebody else as things are
    fn most(&self, i: usize, j: usize) -> f32 {
        let k = self.souls[i].tie(j as u32);
        let (known, shared, trust, kin) = k.map_or((0.0, 0.0, 0.0, false), |k| (k.known, k.shared.len() as f32 / 6.0, k.trust, k.kin));
        (0.05 + 0.55 * self.suits(i, j) + 0.12 * known + 0.18 * shared.min(1.0) + 0.15 * trust + if kin { 0.2 } else { 0.0 }).clamp(-0.3, 1.0)
    }
    pub(super) fn warms(&mut self, i: usize, j: usize, by: f32, t: T) {
        let most = self.most(i, j);
        let day = t.div_euclid(DAY);
        let k = self.souls[i].to_them(j as u32, t);
        if by <= 0.0 {
            k.like = (k.like + by).max(-1.0);
            return;
        }
        if k.day.0 != day {
            k.day = (day, 0.0);
        }
        // the nearer to what is possible, and the more there was today already, the less comes of it
        let much = by * ((most - k.like) / 0.4).clamp(0.0, 1.0) * (1.0 - k.day.1 / 0.08).max(0.0);
        k.day.1 += much;
        k.like += much;
    }
    pub(super) fn holds(&mut self, i: usize, j: usize, what: Grudge, by: f32, t: T) {
        // the hot-tempered take it harder, the warm less so
        let by = by * (1.0 + 0.5 * self.souls[i].mind[4] - 0.3 * self.souls[i].mind[1]);
        let k = self.souls[i].to_them(j as u32, t);
        match k.sore.iter_mut().find(|s| s.what == what) {
            Some(s) => *s = Sore { what, by: (s.now(t) + by).min(1.0), at: t },
            None => k.sore.push(Sore { what, by, at: t }),
        }
        k.like = (k.like - by * 0.25).max(-1.0);
    }
    // Two of them could become a couple. (The books know whom somebody loves; as long as they do not say so, it is taken to be the sex of the one they are
    // or were with, else the other one)
    pub fn may_love(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.souls[i], &self.souls[j]);
        let free = |x: &Soul, y: u32| x.wed == NONE || x.wed == y;
        let (old, young) = (a.age.max(b.age), a.age.min(b.age));
        young >= 18 && young * 2 >= old + if old > 40 { 10 } else { 6 } && free(a, j as u32) && free(b, i as u32) && a.loves == b.woman && b.loves == a.woman && !a.tie(j as u32).is_some_and(|k| k.kin) && a.home != b.home | (a.wed == j as u32)
    }
    // ---- what there is to talk about
    fn topic(&self, i: usize, j: usize, what: Topic, t: T) -> Option<(String, Option<Lived>)> {
        let (a, b) = (&self.souls[i], &self.souls[j]);
        let c = cards();
        let tie = a.tie(j as u32);
        let new = |l: &&Lived| t - l.at < 3 * DAY && !tie.is_some_and(|k| k.knows.contains(&l.at)) && l.who != j as u32;
        match what {
            Topic::Weather => Some((if self.rains(t) { "the rain" } else { let w = self.warm(t); if w > 24.0 { "the heat" } else if w > 14.0 { "the fine weather" } else if w > 4.0 { "the grey sky" } else { "the cold" } }.into(), None)),
            Topic::News => a.lived.iter().filter(new).filter(|l| l.who == i as u32).max_by(|x, y| x.by.abs().total_cmp(&y.by.abs())).map(|l| (self.cause(l.what), Some(*l))),
            // (what they know of somebody whom both know)
            Topic::Gossip => a.lived.iter().filter(new).filter(|l| l.who != i as u32 && b.tie(l.who).is_some_and(|k| k.known > 0.12)).max_by_key(|l| l.at).map(|l| (format!("{}: {}", self.souls[l.who as usize].name, self.cause(l.what)), Some(*l))),
            Topic::Common => {
                let l: Vec<usize> = (0..c.offers.len()).filter(|o| !c.offers[*o].noun.is_empty() && a.to[*o].taste > 0.3 && b.to[*o].taste > 0.3).collect();
                (!l.is_empty()).then(|| (c.offers[l[hash(a.key ^ b.key ^ (t / DAY) as u32) as usize % l.len()]].noun.clone(), None))
            }
            Topic::Shared => tie?.shared.last().filter(|s| t - s.1 > DAY).map(|s| (c.offers[s.0 as usize].noun.clone(), None)),
            Topic::Child => { let h = self.home(i); (!h.children.is_empty()).then(|| (h.children[hash(t as u32) as usize % h.children.len()].name.clone(), None)) }
            Topic::Work => a.job.as_ref().map(|w| (self.spots[w.1 as usize].name.clone(), None)),
            Topic::Grudge => {
                let k = tie?.sore.iter().max_by(|x, y| x.now(t).total_cmp(&y.now(t))).filter(|s| s.now(t) > 0.06)?;
                Some((grudge(k.what).into(), None))
            }
            Topic::Guilt => {
                let k = b.tie(i as u32)?.sore.iter().max_by(|x, y| x.now(t).total_cmp(&y.now(t))).filter(|s| s.now(t) > 0.06)?;
                Some((grudge(k.what).into(), None))
            }
            Topic::Worry => a.moods.iter().filter(|m| m.now(t) < -0.05).min_by(|x, y| x.now(t).total_cmp(&y.now(t))).map(|m| (self.cause(m.of), None)),
            Topic::Trouble => b.moods.iter().filter(|m| m.now(t) < -0.05).min_by(|x, y| x.now(t).total_cmp(&y.now(t))).map(|m| (self.cause(m.of), None)),
        }
    }
    // Whether this can be said now, and how likely it is that somebody says it
    fn wants_to_say(&self, k: usize, i: usize, j: usize, t: T) -> f32 {
        let x = &cards().says[k];
        let (a, b) = (&self.souls[i], &self.souls[j]);
        let none = Tie { seen: t - 30 * DAY, ..Default::default() };
        let tie = a.tie(j as u32).unwrap_or(&none);
        let within = |r: (f32, f32), v: f32| r.0 <= v && v <= r.1;
        if !within(x.known, tie.known) || !within(x.like, tie.like) || !within(x.trust, tie.trust) || !within(x.love, tie.love) {
            return 0.0;
        }
        let state = match x.when {
            When::Any => 1.0,
            When::Low => (-b.mood(t) - 0.08).max(0.0) * 8.0,
            When::Worried => (-a.mood(t) - 0.08).max(0.0) * 6.0,
            When::Sore => (tie.soreness(t) - 0.08).max(0.0) * 7.0 * (1.0 + 0.6 * a.mind[4] - a.mood(t)),
            When::Guilty => b.tie(i as u32).map_or(0.0, |k| (k.soreness(t) - 0.08).max(0.0)) * 6.0 * (1.0 + 0.5 * a.mind[1] - 0.4 * a.mind[4]),
            When::Sweet => if self.may_love(i, j) { 1.0 + 2.0 * tie.love } else { 0.0 },
            When::Pair => if a.wed == j as u32 { 1.0 } else { 0.0 },
            When::Both => if self.may_love(i, j) && a.wed == NONE { b.tie(i as u32).map_or(0.0, |k| if k.love > 0.3 { 1.0 } else { 0.25 }) } else { 0.0 },
        };
        if state <= 0.0 || x.topic.is_some_and(|w| self.topic(i, j, w, t).is_none()) {
            return 0.0;
        }
        let of: f32 = (0..5).map(|n| x.draw[n] * a.mind[n]).sum();
        // nobody likes to repeat themselves (some do)
        let again = tie.said.iter().find(|s| s.0 == k as u16).map_or(0.0, |s| s.2 * (-((t - s.1) as f32 / 60.0 / x.again)).exp());
        x.often * state * (1.0 + of).max(0.05) / (1.0 + 4.0 * again)
    }
    // One of them says something, the other takes it well or not. What it was and how it went, in words
    pub(super) fn speaks(&mut self, i: usize, j: usize, t: T) -> bool {
        let c = cards();
        let w: Vec<f32> = (0..c.says.len()).map(|k| self.wants_to_say(k, i, j, t)).collect();
        let all = w.iter().sum::<f32>();
        if all <= 0.0 {
            return true;
        }
        let mut at = self.dice(0x5a1d ^ (j as u64) << 20, i, t).f() * all;
        let k = w.iter().position(|w| { at -= w; at < 0.0 }).unwrap_or(0);
        self.says_it(k, i, j, t)
    }
    pub(super) fn says_it(&mut self, k: usize, i: usize, j: usize, t: T) -> bool {
        let c = cards();
        let x = &c.says[k];
        let mut dice = self.dice(0x5a1e ^ (j as u64) << 20 ^ (k as u64) << 44, i, t);
        let topic = x.topic.and_then(|w| self.topic(i, j, w, t));
        let day = t.div_euclid(DAY);
        // ---- how it is taken: whether they like each other, what mood the other is in, and whether they have heard it before
        let again = {
            let tie = self.souls[i].to_them(j as u32, t);
            match tie.said.iter_mut().find(|s| s.0 == k as u16) {
                Some(s) => { let much = s.2 * (-((t - s.1) as f32 / 60.0 / x.again)).exp(); (s.1, s.2) = (t, much + 1.0); much }
                None => {
                    if tie.said.len() >= 16 {
                        let old = (0..tie.said.len()).min_by_key(|k| tie.said[*k].1).unwrap();
                        tie.said.swap_remove(old);
                    }
                    tie.said.push((k as u16, t, 1.0));
                    0.0
                }
            }
        };
        let (a, b) = (&self.souls[i], &self.souls[j]);
        let back = b.tie(i as u32).map_or((0.0, 0.0, 0.0), |k| (k.like, k.trust, k.soreness(t)));
        let suits = self.suits(j, i);
        let p = 0.72 + 0.25 * back.0 + 0.10 * back.1 + 0.15 * suits + 0.30 * b.mood(t) + 0.08 * a.mind[1] + 0.06 * b.mind[1] - 0.10 * b.mind[4].max(0.0) - 0.4 * back.2.min(1.0) - 0.7 * x.hard - x.wears * again.min(3.0);
        let well = dice.luck(p.clamp(0.02, 0.98));
        // ---- in words
        let what = if x.what.is_empty() { "" } else { x.what[dice.below(x.what.len())].as_str() };
        let (one, other) = (self.souls[i].name.clone(), self.souls[j].name.clone());
        let (his, him, he) = if self.souls[j].woman { ("her", "her", "she") } else { ("his", "him", "he") };
        let mine = if self.souls[i].woman { "her" } else { "his" };
        let fill = |s: &str| s.replace("{what}", what).replace("{topic}", topic.as_ref().map_or("", |x| x.0.as_str())).replace("{other}", &other).replace("{one}", &one).replace("{his}", his).replace("{him}", him).replace("{he}", he).replace("{mine}", mine);
        let answers = if well { &x.well } else { &x.badly };
        let answer = if answers.is_empty() { String::new() } else { fill(&answers[dice.below(answers.len())]) };
        let text = format!("{}{}{answer}", fill(&x.says), if answer.is_empty() { "" } else { ". " });
        let weight = if x.leads != Leads::Nothing || x.feel.is_some() { 0.9 } else { 0.35 };
        self.talked(i, j, t, text, weight);
        // ---- and what comes of it
        let fresh = 1.0 / (1.0 + 2.0 * again);
        for (n, m) in [(i, j), (j, i)] {
            let known = self.souls[n].to_them(m as u32, t);
            known.known = (known.known + x.by[3] * (1.0 - known.known)).min(1.0);
            known.seen = t;
            let s = &mut self.souls[n];
            (0..N).filter(|k| well && x.gives[*k] != 0.0).for_each(|k| s.need[k] = (s.need[k] + x.gives[k] * fresh).clamp(0.0, 1.0));
        }
        if let Some((_, Some(l))) = topic {
            // now the other knows it as well, and may pass it on
            let tie = self.souls[i].to_them(j as u32, t);
            tie.knows.push(l.at);
            if tie.knows.len() > 8 { tie.knows.remove(0); }
            self.remembers(j, l);
        }
        if well {
            self.warms(j, i, x.by[0] * fresh, t);
            self.warms(i, j, x.by[0] * 0.6 * fresh, t);
            let most = 0.25 + 0.75 * self.souls[j].to_them(i as u32, t).known;
            let k = self.souls[j].to_them(i as u32, t);
            k.trust = (k.trust + x.by[1] * fresh * (1.0 - k.trust / most).clamp(0.0, 1.0)).clamp(-1.0, 1.0);
            if x.by[2] > 0.0 && self.may_love(j, i) {
                for (n, m, much) in [(j, i, 1.0), (i, j, 0.7)] {
                    // (love needs somebody one likes)
                    let most = (self.souls[n].likes(m as u32) * 1.1 + 0.3 * self.suits(n, m) + 0.1).clamp(0.0, 1.0);
                    let k = self.souls[n].to_them(m as u32, t);
                    k.love += x.by[2] * much * fresh * ((most - k.love) / 0.3).clamp(0.0, 1.0);
                }
            }
            if let Some(f) = &x.feel {
                self.feels(j, f.by * fresh, f.hours, Cause::Said(k as u16, i as u32, true), t);
                self.feels(i, f.by * 0.7 * fresh, f.hours, Cause::Said(k as u16, j as u32, true), t);
            }
        } else {
            self.warms(j, i, -x.hurts * (1.0 + again), t);
            if again > 1.0 {
                // it begins to sound as if somebody wanted something
                let k = self.souls[j].to_them(i as u32, t);
                k.trust = (k.trust - 0.03).max(-1.0);
            }
            if let Some(f) = &x.sting {
                self.feels(i, f.by, f.hours, Cause::Said(k as u16, j as u32, false), t);
                if x.leads == Leads::Quarrel {
                    self.feels(j, f.by, f.hours, Cause::Said(k as u16, i as u32, false), t);
                }
            }
        }
        match (x.leads, well) {
            // whoever has said it is easier, and the other tries harder for a while
            (Leads::Quarrel, true) => {
                let of = self.souls[i].to_them(j as u32, t).sore.iter().map(|s| (s.what, s.now(t))).max_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((what, _)) = of {
                    self.souls[i].to_them(j as u32, t).sore.iter_mut().filter(|s| s.what == what).for_each(|s| s.by *= 0.35);
                    match what { Grudge::Chores => self.souls[j].promise[0] = t + 12 * DAY, Grudge::Noise | Grudge::Door => self.souls[j].promise[1] = t + 20 * DAY, _ => {} }
                }
            }
            (Leads::Quarrel, false) => {
                self.holds(j, i, Grudge::Words, 0.14, t);
                self.holds(i, j, Grudge::Words, 0.12, t);
                self.quarrels.push((day, i as u32, j as u32));
            }
            (Leads::Peace, true) => {
                self.souls[j].to_them(i as u32, t).sore.iter_mut().for_each(|s| s.by *= 0.2);
                self.souls[i].to_them(j as u32, t).sore.iter_mut().filter(|s| s.what == Grudge::Words).for_each(|s| s.by *= 0.3);
            }
            (Leads::Pair, true) => {
                (self.souls[i].wed, self.souls[j].wed) = (j as u32, i as u32);
                self.pairs.push((day, i as u32, j as u32));
            }
            (Leads::Meet, true) => self.meets(i, j, t),
            _ => {}
        }
        for n in [i, j] {
            for k in self.souls[n].knows.iter_mut() { k.sore.retain(|s| s.now(t) > 0.02); }
        }
        well || x.leads != Leads::Quarrel
    }
    // something worth telling later
    pub(super) fn remembers(&mut self, i: usize, l: Lived) {
        let of = &mut self.souls[i].lived;
        if of.iter().any(|m| m.at == l.at && m.who == l.who) {
            return;
        }
        if of.len() >= 8 {
            of.remove(0);
        }
        of.push(l);
    }
    // They agree on when and where: something both like, on an evening or a free day on which neither has anything else
    fn meets(&mut self, i: usize, j: usize, t: T) {
        let c = cards();
        let mut dice = self.dice(0x3ee7, i, t);
        let mut l: Vec<(f32, usize)> = self.town.iter().map(|o| o.0 as usize).filter(|o| { let x = &c.offers[*o]; x.join > 0 && !x.noun.is_empty() && !c.card(*o).anywhere && !c.card(*o).own }).map(|o| (self.souls[i].to[o].taste + self.souls[j].to[o].taste + dice.f() * 0.8, o)).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0));
        let first = t.div_euclid(DAY) + 1;
        for (_, o) in l.into_iter().take(4) {
            let (x, card) = (&c.offers[o], c.offers[o].card);
            let spot = self.home(i).near[card];
            if spot == NONE || self.way(self.home(j).spot, spot) > 40.0 {
                continue;
            }
            for day in first..first + 6 {
                let week = day.rem_euclid(7);
                if c.all[card].shut[week as usize] {
                    continue;
                }
                for hour in if week > 4 { [15.0, 19.0, 11.0] } else { [19.0, 19.5, 18.0] } {
                    if x.hours[(hour * 2.0) as usize] < 4 {
                        continue;
                    }
                    let (from, long) = (day * DAY + (hour * 60.0) as T, ((x.takes.0 + x.takes.1) * 0.55) as T);
                    let date = Date { from, till: from + long, spot, offer: o as u16, with: NONE };
                    if [i, j].iter().all(|n| self.free(*n, from - 75, from + long + 45)) {
                        self.souls[i].dates.push(Date { with: j as u32, ..date });
                        self.souls[j].dates.push(Date { with: i as u32, ..date });
                        let text = format!("They will meet for {} on {} at {}", x.noun, tell::WEEK[week as usize], tell::clock(from));
                        self.talked(i, j, t, text, 0.8);
                        return;
                    }
                }
            }
        }
    }
    // whether they have nothing to do at that time
    fn free(&self, i: usize, from: T, till: T) -> bool {
        let s = &self.souls[i];
        let work = s.ill.is_none() && s.job.as_ref().is_some_and(|(w, _)| (from.div_euclid(DAY) - 1..=till.div_euclid(DAY)).filter_map(|d| w.shift.on(d)).any(|w| w.0 < till && w.1 > from));
        !work && s.ill.is_none() && s.dates.iter().all(|d| d.till + 60 < from || d.from > till + 60) && s.dates.len() < 3
    }
    // Whoever is about where somebody does something: they get talking
    pub(super) fn mixes(&mut self, i: usize, o: usize, mins: f32, t: T) {
        let c = cards();
        let s = &self.souls[i];
        let work = c.offers[o].does == As::Work;
        let home = self.at_home(i);
        let mut dice = self.dice(0x31c5, i, t);
        let own: Vec<u32> = self.spots[s.here as usize].here.iter().copied().filter(|j| {
            let q = &self.souls[*j as usize];
            // (at home whoever does the same thing; elsewhere whoever is there)
            *j != i as u32 && !self.asleep(*j as usize) && (!home || q.doing.step.offer == o as u16) && (work || c.offers[q.doing.step.offer as usize].does != As::Work)
        }).collect();
        if own.is_empty() || !dice.luck((mins / if home { 35.0 } else { 90.0 }).min(1.0) * (0.75 + 0.25 * s.mind[1])) {
            return;
        }
        // mostly whom they like and know, now and then a stranger, and more often if they are bold
        let w: Vec<f32> = own.iter().map(|j| 0.10 + 0.08 * s.mind[0] + s.tie(*j).map_or(0.0, |k| (k.known * 0.7 + k.like).max(0.0) * 1.5)).collect();
        let mut at = dice.f() * w.iter().sum::<f32>();
        let j = own[w.iter().position(|w| { at -= w; at < 0.0 }).unwrap_or(0)] as usize;
        self.speaks(i, j, t);
        if mins > 40.0 {
            self.speaks(j, i, t);
        }
        let x = &c.offers[o];
        if !work && !x.noun.is_empty() && x.join > 0 && mins > 30.0 {
            for (n, m) in [(i, j), (j, i)] {
                let k = self.souls[n].to_them(m as u32, t);
                if k.like > 0.1 && k.shared.last().is_none_or(|s| s.0 != o as u16 || t - s.1 > 5 * DAY) {
                    k.shared.push((o as u16, t));
                    if k.shared.len() > 6 { k.shared.remove(0); }
                }
            }
        }
    }
}
// what somebody holds against somebody, as it goes on after "complains about"
pub fn grudge(g: Grudge) -> &'static str {
    match g { Grudge::Chores => "who does all the work in the house", Grudge::Noise => "the noise at night", Grudge::Door => "the bathroom door that is always locked", Grudge::Words => "what was said the other day", Grudge::Waited => "having waited in vain", Grudge::Unkind => "being treated like air" }
}
// ---- how it comes about
impl Life {
    // Who knows whom when it all begins: the family, whom they work with, the neighbours and one or two old friends
    pub(super) fn meet_first(&mut self, town: &Town) {
        let t = self.now;
        let n = self.souls.len();
        let v = |a: u32, b: u32, k: u32| unit(hash(hash(a.min(b) ^ hash(a.max(b))) ^ k));
        let mut knows = |l: &mut Life, i: usize, j: usize, like: f32, known: f32, trust: f32, love: f32, kin: bool| {
            for (a, b) in [(i, j), (j, i)] {
                let suits = l.suits(a, b);
                let k = l.souls[a].to_them(b as u32, t);
                if known > k.known {
                    // (no two think quite the same of each other)
                    let own = unit(hash(a as u32 ^ hash(b as u32))) - 0.5;
                    (k.like, k.known, k.trust, k.love, k.kin) = ((like + 0.45 * suits + 0.15 * own).clamp(-0.4, 0.95), known, trust, love * (0.8 + 0.4 * (own + 0.5)), k.kin || kin);
                    k.seen = t - (DAY as f32 * 6.0 * v(a as u32, b as u32, 9)) as T;
                }
            }
        };
        for h in 0..self.homes.len() {
            let who = self.homes[h].who.clone();
            for (k, i) in who.iter().enumerate() {
                for j in &who[k + 1..] {
                    let (i, j) = (*i as usize, *j as usize);
                    let u = v(i as u32, j as u32, 1);
                    if self.souls[i].wed == j as u32 { knows(self, i, j, 0.18 + 0.3 * u, 0.9, 0.5, 0.3 + 0.55 * u, false) } else { knows(self, i, j, 0.12 + 0.2 * u, 0.7, 0.3, 0.0, false) }
                }
            }
        }
        for p in town.houses.iter().flat_map(|h| &h.who) {
            let Some(i) = self.of(p.who) else { continue };
            for j in p.kin.iter().filter_map(|k| self.of(*k)).filter(|j| *j != i).collect::<Vec<_>>() {
                knows(self, i, j, 0.25, 0.92, 0.45, 0.0, true);
                for (a, b) in [(i, j), (j, i)] {
                    self.souls[a].to_them(b as u32, t).kin = true;
                }
            }
        }
        // at work, next door, and from long ago
        let mut staff: HashMap<u32, Vec<u32>> = HashMap::new();
        for i in 0..n {
            if let Some((_, at)) = &self.souls[i].job { staff.entry(*at).or_default().push(i as u32) }
        }
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        let cell = |at: (f32, f32)| ((at.0 / 60.0).floor() as i32, (at.1 / 60.0).floor() as i32);
        for (k, h) in self.homes.iter().enumerate() {
            cells.entry(cell(h.at)).or_default().push(k as u32);
        }
        for k in 0..self.homes.len() {
            let (at, c) = (self.homes[k].at, cell(self.homes[k].at));
            let mut l: Vec<(f32, u32)> = (-1..2).flat_map(|x| (-1..2).map(move |y| (c.0 + x, c.1 + y))).filter_map(|c| cells.get(&c)).flatten().filter(|j| **j != k as u32).map(|j| (away(self.homes[*j as usize].at, at), *j)).filter(|j| j.0 < 45.0).collect();
            l.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            self.homes[k].beside = l.iter().take(4).map(|j| j.1).collect();
        }
        for i in 0..n {
            if let Some((_, at)) = self.souls[i].job.clone() {
                let l = &staff[&at];
                for k in 0..l.len().min(6) as u32 {
                    let j = l[(hash(i as u32 ^ hash(k)) as usize) % l.len()] as usize;
                    if i != j { knows(self, i, j, 0.0, 0.25 + 0.3 * v(i as u32, j as u32, 2), 0.1, 0.0, false) }
                }
            }
            for h in self.home(i).beside.clone() {
                for j in self.homes[h as usize].who.clone() {
                    knows(self, i, j as usize, -0.05, 0.08 + 0.25 * v(i as u32, j, 3), 0.05, 0.0, false);
                }
            }
            for k in 0..1 + (self.souls[i].own(60) * 2.4 + 0.6 * self.souls[i].mind[1]).max(0.0) as u32 {
                // the one of a dozen of their age that suits them best
                let best = (0..12).map(|q| hash(i as u32 ^ hash(k * 16 + q + 0xf1e)) as usize % n).filter(|j| *j != i && self.souls[*j].home != self.souls[i].home && (self.souls[*j].age - self.souls[i].age).abs() < 11).max_by(|a, b| self.suits(i, *a).total_cmp(&self.suits(i, *b)));
                if let Some(j) = best { knows(self, i, j, 0.2, 0.65, 0.35, 0.0, false) }
            }
        }
    }
    // whether somebody can be spoken to: not in the bathroom, not at work, not in the middle of something that cannot wait
    fn free_for_a_word(&self, j: usize) -> bool {
        let x = &cards().offers[self.souls[j].doing.step.offer as usize];
        matches!(x.does, As::Plain | As::Eat | As::Idle) && !x.whole && !x.shuts && self.souls[j].doing.step.why != Why::Date
    }
    // Whom somebody would like to talk to right now, how much, for how long, and why
    pub(super) fn talk_to(&self, i: usize, t: T, lonely: f32, leave: f32, dice: &mut Dice) -> Option<(f32, u32, f32, usize, Why)> {
        let c = cards();
        let s = &self.souls[i];
        if leave < 12.0 {
            return None;
        }
        let home = self.at_home(i);
        let mut best: Option<(f32, u32, f32, usize, Why)> = None;
        let mut weigh = |j: u32, k: &Tie, phone: bool| {
            let o = if phone { c.phone } else { c.talk };
            let x = &c.offers[o];
            let since = (t - k.seen).max(0) as f32 / 60.0;
            let rest = (since / if phone { 60.0 } else { 2.5 }).min(1.3);
            let other = &self.souls[j as usize];
            let mut v = 0.0;
            let mut why = (0.0, 0u8);
            let mut add = |much: f32, w: u8| { v += much; if much > why.0 { why = (much, w) } };
            add((0.05 + 0.25 * k.like.max(0.0)) * (1.0 + 0.5 * s.mind[1]) * rest, 0);
            add((lonely - pain((s.need[COMPANY] + 0.3 * (0.5 + k.like)).min(1.0)) * COUNTS[COMPANY]).max(0.0) * (0.4 + k.like).max(0.0), 0);
            let sore = k.soreness(t);
            add((sore - 0.12).max(0.0) * (1.0 + 0.8 * s.mind[4] + 0.3 * s.mind[0]).max(0.1) * rest * 1.2, 1);
            add((other.tie(i as u32).map_or(0.0, |k| k.soreness(t)) - 0.1).max(0.0) * (1.0 + s.mind[1] - 0.6 * s.mind[4]).max(0.1) * rest * 1.2, 2);
            add((-other.mood(t) - 0.12).max(0.0) * k.like.max(0.0) * (1.5 + s.mind[1]) * rest, 3);
            if s.lived.iter().any(|l| l.who == i as u32 && t - l.at < 2 * DAY && !k.knows.contains(&l.at)) { add(0.08 * rest.min(1.0), 4) }
            if k.love > 0.05 && self.may_love(i, j as usize) { add(0.12 * k.love * rest, 5) }
            // (but not with somebody they are angry with, unless to have it out)
            v -= (-k.like).max(0.0) * 0.3;
            let mins = (x.takes.0 + (x.takes.1 - x.takes.0) * dice.f() * (0.5 + 0.5 * k.like.max(0.0))).min(leave - 4.0);
            let score = (v * (0.8 + 0.4 * dice.f()) - START) / (mins + 4.0) * 60.0;
            if best.is_none_or(|b| score > b.0) { best = Some((score, j, mins, o, Why::Talk(why.1))) }
        };
        let none = Tie { seen: t - 2 * DAY, ..Default::default() };
        for j in self.spots[s.here as usize].here.iter().filter(|j| **j != i as u32 && self.free_for_a_word(**j as usize)).take(12) {
            let k = s.tie(*j).unwrap_or(&none);
            if home || k.known > 0.1 { weigh(*j, k, false) }
        }
        let minute = t.rem_euclid(DAY);
        if home && self.home(i).phone && (540..1290).contains(&minute) {
            // whom they like and have not heard for some time
            let far = s.knows.iter().filter(|k| k.like > 0.15 && k.known > 0.3 && t - k.seen > DAY && self.souls[k.who as usize].home != s.home && self.at_home(k.who as usize) && self.free_for_a_word(k.who as usize)).max_by(|a, b| (a.like * (t - a.seen) as f32).total_cmp(&(b.like * (t - b.seen) as f32)));
            if let Some(k) = far { weigh(k.who, k, true) }
        }
        best
    }
    // the other lays down what they were at
    pub(super) fn talk_begins(&mut self, i: usize, step: Step, t: T) {
        let j = step.with as usize;
        self.interrupt(j, Step { spot: self.souls[j].here, with: i as u32, why: Why::With(i as u32), ..step }, t);
        if self.souls[j].doing.step.with != i as u32 {
            // they had to go
            self.souls[i].doing.step.with = NONE;
            self.souls[i].doing.till = t + 1;
            self.souls[i].next = t + 1;
            self.queue.push(Reverse((t + 1, i as u32)));
        }
    }
    pub(super) fn talk_ends(&mut self, i: usize, d: Doing, t: T) {
        let j = d.step.with;
        if j == NONE {
            return;
        }
        let mins = t - d.from;
        // whoever goes first ends it for both
        let q = &mut self.souls[j as usize];
        if q.doing.step.with == i as u32 && q.doing.step.offer == d.step.offer && q.doing.till > t {
            (q.doing.till, q.next) = (t, t);
            self.queue.push(Reverse((t, j)));
        }
        if matches!(d.step.why, Why::With(_)) || mins < 4 {
            return;
        }
        for k in 0..(1 + mins / 6).min(6) {
            let (a, b) = if k % 2 == 0 { (i, j as usize) } else { (j as usize, i) };
            if !self.speaks(a, b, t) {
                break;
            }
        }
    }
    // They had arranged to meet: whether the other was there, and what it was like
    pub(super) fn met(&mut self, i: usize, step: Step, t: T) {
        let j = step.with as usize;
        let o = step.offer as usize;
        let q = &self.souls[j];
        if !(q.doing.step.offer == step.offer && q.here == step.spot || t - q.to[o].last < 60) {
            self.holds(i, j, Grudge::Waited, 0.18, t);
            self.feels(i, -0.15, 12.0, Cause::Waited(j as u32), t);
            return;
        }
        for _ in 0..3 {
            if !self.speaks(i, j, t) { break }
        }
        self.warms(i, j, 0.02, t);
        let k = self.souls[i].to_them(j as u32, t);
        if k.like > 0.1 {
            k.shared.push((step.offer, t));
            if k.shared.len() > 6 { k.shared.remove(0); }
        }
    }
    // before they fall asleep: who did what in the house lately, and who did not
    pub(super) fn thinks_it_over(&mut self, i: usize, t: T) {
        let h = self.home(i);
        let mine = h.chores[self.souls[i].nth];
        let l: Vec<u32> = h.who.iter().copied().filter(|j| *j != i as u32 && self.souls[*j as usize].ill.is_none() && mine > 2.0 * h.chores[self.souls[*j as usize].nth] && mine - h.chores[self.souls[*j as usize].nth] > 200.0).collect();
        for j in l {
            self.holds(i, j as usize, Grudge::Chores, 0.03 * (1.0 + 0.5 * self.souls[i].mind[2]), t);
        }
    }
    // whoever sleeps here or next door may wake up
    pub(super) fn is_loud(&mut self, i: usize, noise: f32, t: T) {
        let h = self.home(i);
        let night = !(390..1320).contains(&t.rem_euclid(DAY));
        let mut l: Vec<(u32, f32)> = h.who.iter().map(|j| (*j, 0.45)).collect();
        if night {
            l.extend(h.beside.iter().flat_map(|b| &self.homes[*b as usize].who).map(|j| (*j, 0.10)));
        }
        let l: Vec<(u32, f32)> = l.into_iter().filter(|(j, _)| *j != i as u32 && self.asleep(*j as usize)).collect();
        for (j, near) in l {
            let j = j as usize;
            if self.dice(0x1a7d ^ (i as u64) << 20, j, t).luck(noise * near) {
                let s = &mut self.souls[j];
                s.woken += noise + 0.4;
                s.need[SLEEP] = (s.need[SLEEP] - 0.04).max(0.0);
                self.holds(j, i, Grudge::Noise, 0.05 + 0.05 * noise, t);
                self.feels(j, -0.05, 7.0, Cause::Woken(i as u32), t);
            }
        }
    }
}
