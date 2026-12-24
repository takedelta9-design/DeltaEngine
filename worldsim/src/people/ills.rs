// Sickness: it goes from one person to the next, day by day, at home, at work, at school, in the street and along the roads. Somebody is the
// first to have it; who gets over it is safe for a while; it ends when it finds nobody any more. Every case is kept: who, from whom, where, when.
use super::trades::*;
use super::*;

pub struct Germ {
    pub name: &'static str,
    pub catch: f32,        // how easily it passes on
    pub ways: [f32; 4],    // at home, at work, at school, in the street
    pub hatch: f32,        // days until it shows
    pub lasts: f32,        // days
    kill: f32,             // of a grown-up without any help
    kid: f32,              // so much worse for small children
    old: f32,              // and for the old
    keeps: f32,            // years somebody is safe afterwards
    winter: f32,           // stronger in the cold months; below 0: in the warm ones
    warm: f32,             // only where it is so warm in the year
    years: (i32, i32),     // when it goes round
    cure: (i32, f32),      // from which year on there is an inoculation, and how many take it in the end
    from: From,
}
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum From { Ship = 5, Animals, Water, Journey }
const AIR: [f32; 4] = [0.34, 0.050, 0.065, 0.035];
const TOUCH: [f32; 4] = [0.40, 0.045, 0.040, 0.020];
const WATER: [f32; 4] = [0.16, 0.020, 0.030, 0.160];
const BITE: [f32; 4] = [0.14, 0.0, 0.0, 0.190];
const fn germ(name: &'static str, catch: f32, ways: [f32; 4], hatch: f32, lasts: f32, kill: f32, kid: f32, old: f32, keeps: f32, winter: f32, warm: f32, years: (i32, i32), cure: (i32, f32), from: From) -> Germ {
    Germ { name, catch, ways, hatch, lasts, kill, kid, old, keeps, winter, warm, years, cure, from }
}
pub const GERMS: [Germ; 12] = [
    germ("red fever", 0.80, AIR, 9.0, 7.0, 0.012, 3.0, 2.0, 99.0, 0.25, -50.0, (4, 999), (212, 0.95), From::Ship),
    germ("spotted fever", 0.38, TOUCH, 11.0, 10.0, 0.17, 1.4, 1.5, 99.0, 0.10, -50.0, (4, 230), (148, 0.97), From::Ship),
    germ("winter flu", 0.52, AIR, 2.0, 5.0, 0.0035, 2.0, 14.0, 4.0, 0.55, -50.0, (4, 999), (252, 0.35), From::Animals),
    germ("grey cough", 0.46, AIR, 4.0, 7.0, 0.006, 0.2, 16.0, 3.0, 0.30, -50.0, (60, 999), (272, 0.60), From::Journey),
    germ("black cough", 0.40, AIR, 8.0, 14.0, 0.008, 7.0, 1.5, 15.0, 0.20, -50.0, (4, 999), (226, 0.92), From::Journey),
    germ("white throat", 0.35, TOUCH, 4.0, 10.0, 0.045, 3.5, 1.0, 22.0, 0.30, -50.0, (4, 260), (218, 0.94), From::Journey),
    germ("bloody flux", 0.30, WATER, 3.0, 7.0, 0.030, 2.6, 2.6, 2.0, -0.55, -50.0, (4, 250), (999, 0.0), From::Water),
    germ("river fever", 0.26, WATER, 5.0, 9.0, 0.11, 1.2, 1.6, 6.0, -0.40, -50.0, (4, 255), (240, 0.50), From::Water),
    germ("yellow fever", 0.34, BITE, 4.0, 8.0, 0.11, 0.9, 1.6, 99.0, -0.60, 19.0, (4, 270), (228, 0.85), From::Ship),
    germ("shaking sickness", 0.32, TOUCH, 9.0, 10.0, 0.10, 0.5, 2.4, 6.0, 0.45, -50.0, (4, 245), (999, 0.0), From::Journey),
    germ("sweating sickness", 0.50, AIR, 1.0, 3.0, 0.09, 0.4, 1.3, 3.0, -0.30, -50.0, (4, 118), (999, 0.0), From::Journey),
    germ("harbour fever", 0.34, TOUCH, 4.0, 7.0, 0.30, 1.1, 1.2, 9.0, -0.20, -50.0, (4, 190), (999, 0.0), From::Ship),
];
// one time that one of them went round
#[derive(Clone)]
pub struct Strain {
    pub germ: u8,
    pub from: i32,
    pub till: i32,
    pub first: u32, // the first one who had it
    pub place: u32,
    pub cases: u32,
    pub dead: u32,
    pub now: u32, // ill at the moment
    pub peak: u32,
    pub told: bool,
    pub seen: Vec<(u32, i32, u32)>, // the places it came to, when, and from which
}
#[derive(Clone)]
pub struct Case {
    pub who: u32,
    pub by: u32,
    pub day: i32,
    pub shows: i32,
    pub ends: i32,
    pub strain: u16,
    pub how: u8, // 0 at home, 1 at work, 2 at school, 3 in the street, 4 somebody on the road; then as in From
    pub dies: bool,
    pub place: u32,
}
// how many are ill in each place on a day, for the pictures
#[derive(Clone)]
pub struct Wave {
    pub day: i32,
    pub strain: usize,
    pub ill: Vec<u16>,
    pub all: u32,
    pub dead: u32,
}

impl Sim<'_> {
    pub fn spread(&mut self) {
        let start = self.now();
        self.waves.clear();
        self.places.iter_mut().for_each(|p| p.hit = 0);
        // what comes into the land this year
        let mut come: Vec<i32> = vec![];
        if self.year >= 4 {
            let mut left = lerp(0.50, 0.85, self.era(60, 250));
            let mut d = self.dice(0xc03e, NONE, self.year);
            while d.luck(left) {
                come.push(start + d.below(YEAR as usize) as i32);
                left *= 0.5;
            }
        }
        come.sort();
        if self.active.is_empty() && come.is_empty() {
            return;
        }
        let np = self.places.len();
        let mut folk: Vec<Vec<u32>> = vec![vec![]; np];
        let mut pupils: Vec<Vec<u32>> = vec![vec![]; np];
        let school: Vec<bool> = { let mut s = vec![false; np]; self.firms.iter().filter(|f| f.to == ALIVE && f.kind as usize == TEACHER).for_each(|f| s[f.place as usize] = true); s };
        for p in &self.living {
            let at = self.place(*p) as usize;
            folk[at].push(*p);
            if school[at] && (6.0..16.0).contains(&self.age(*p, start)) {
                pupils[at].push(*p);
            }
        }
        // where people go, the more there is carried on a road the more of them
        let mut roads: Vec<Vec<(u32, f32)>> = vec![vec![]; np];
        for l in &self.links {
            if self.places[l.a as usize].to == ALIVE && self.places[l.b as usize].to == ALIVE {
                let k = 1.0 + l.load;
                roads[l.a as usize].push((l.b, k));
                roads[l.b as usize].push((l.a, k));
            }
        }
        let travel = lerp(0.014, 0.050, self.era(80, 270));
        let shy = lerp(4.0, 12.0, self.era(120, 270)); // how much people keep to themselves once they see it
        let mut k = 0;
        for d in 0..YEAR {
            let day = start + d;
            while k < come.len() && come[k] == day {
                self.arrive(day, &folk);
                k += 1;
            }
            if self.active.is_empty() {
                if k == come.len() {
                    break;
                }
                continue;
            }
            let cold = ((d as f32 - 15.0) / YEAR as f32 * std::f32::consts::TAU).cos();
            let mut i = 0;
            while i < self.active.len() {
                let c = self.active[i] as usize;
                let (who, strain, shows, ends, dies, at) = (self.cases[c].who, self.cases[c].strain, self.cases[c].shows, self.cases[c].ends, self.cases[c].dies, self.cases[c].place as usize);
                if day >= ends {
                    self.active.swap_remove(i);
                    self.over(who, strain, day, dies, at);
                    continue;
                }
                i += 1;
                if day < shows - 1 {
                    continue;
                }
                let mut luck = self.dice(0x5b2e, self.key(who), day);
                let g = &GERMS[self.strains[strain as usize].germ as usize];
                let careful = 1.0 / (1.0 + shy * self.places[at].sick as f32 / folk[at].len().max(8) as f32);
                let p = g.catch * (1.0 + g.winter * cold);
                let out = if day >= shows { 0.45 } else { 1.0 } * careful; // who feels ill stays at home more
                let home = self.all[who as usize].home as usize;
                for j in 0..self.homes[home].who.len() {
                    let q = self.homes[home].who[j];
                    self.meet(c, q, day, p * g.ways[0], 0, &mut luck);
                }
                let job = self.all[who as usize].job;
                if job != NONE && g.ways[1] > 0.0 {
                    let n = self.firms[job as usize].staff.len();
                    for _ in 0..n.saturating_sub(1).min(4) {
                        let j = luck.below(n);
                        let q = self.firms[job as usize].staff[j];
                        self.meet(c, q, day, p * g.ways[1] * out, 1, &mut luck);
                    }
                }
                let a = self.age(who, day);
                if (6.0..16.0).contains(&a) && !pupils[at].is_empty() {
                    for _ in 0..5 {
                        let q = pupils[at][luck.below(pupils[at].len())];
                        self.meet(c, q, day, p * g.ways[2] * out, 2, &mut luck);
                    }
                }
                if !folk[at].is_empty() {
                    for _ in 0..4 {
                        let q = folk[at][luck.below(folk[at].len())];
                        self.meet(c, q, day, p * g.ways[3] * out, 3, &mut luck);
                    }
                }
                // on the road: carters more than anybody
                let goes = if job != NONE && self.firms[job as usize].kind as usize == CARTER { 0.35 } else if a > 15.0 { travel } else { travel * 0.3 };
                if !roads[at].is_empty() && luck.luck(goes * out) {
                    let all: f32 = roads[at].iter().map(|r| r.1).sum();
                    let mut x = luck.f() * all;
                    let to = roads[at].iter().find(|r| { x -= r.1; x <= 0.0 }).unwrap_or(&roads[at][0]).0 as usize;
                    if !folk[to].is_empty() {
                        for _ in 0..4 {
                            let q = folk[to][luck.below(folk[to].len())];
                            self.meet(c, q, day, p * 0.16, 4, &mut luck);
                        }
                    }
                }
            }
            if d % 9 == 0 && self.active.len() as f32 > self.living.len() as f32 * 0.008 {
                let main = (0..self.strains.len()).rev().take(12).max_by_key(|s| self.strains[*s].now).unwrap_or(0);
                self.waves.push(Wave { day, strain: main, ill: self.places.iter().map(|p| p.sick as u16).collect(), all: self.active.len() as u32, dead: self.strains[main].dead });
            }
        }
    }
    // the first one of a new time round: somebody off a ship, from the animals, from bad water or from a journey
    fn arrive(&mut self, day: i32, folk: &[Vec<u32>]) {
        let y = self.year;
        let lately = |s: &Sim, g: usize| s.strains.iter().rev().find(|t| t.germ as usize == g).map_or(60.0, |t| (day - t.from) as f32 / YEAR as f32);
        let w: Vec<f32> = GERMS.iter().enumerate().map(|(i, g)| if y < g.years.0 || y > g.years.1 { 0.0 } else { (lately(self, i) / 12.0).min(3.0) * if i == 2 { 2.4 } else { 1.0 } }).collect();
        let mut d = self.dice(0xa221, NONE, day);
        let mut x = d.f() * w.iter().sum::<f32>();
        let Some(gi) = w.iter().position(|w| { x -= w; x < 0.0 }) else { return };
        let g = &GERMS[gi];
        // the larger a place the more comes to it
        let fit: Vec<(usize, f32)> = (0..self.places.len()).filter(|p| { let q = &self.places[*p]; let c = cell(q.at, N); q.to == ALIVE && folk[*p].len() > 20 && self.land.warm.v[c] > g.warm && (g.from != From::Ship || self.land.coast[c] || self.land.river[c]) }).map(|p| (p, folk[p].len() as f32)).collect();
        if fit.is_empty() {
            return;
        }
        let mut x = d.f() * fit.iter().map(|f| f.1).sum::<f32>();
        let at = fit.iter().find(|f| { x -= f.1; x <= 0.0 }).unwrap_or(&fit[0]).0;
        // whoever is near to where it comes from
        let want: &[usize] = match g.from { From::Ship => &[CARTER, BOATS, INN], From::Animals => &[HERDS, FARM], From::Water => &[], From::Journey => &[CARTER, INN, SHOP, OFFICE] };
        let mut who = NONE;
        for k in 0..60 {
            let q = folk[at][d.below(folk[at].len())];
            let x = &self.all[q as usize];
            if x.died != ALIVE || x.ill >= day || self.at_sea(q, day) || k < 45 && !want.is_empty() && (x.job == NONE || !want.contains(&(self.firms[x.job as usize].kind as usize))) {
                continue;
            }
            who = q;
            break;
        }
        if who == NONE || self.safe(who, gi, self.strains.len() as u16, day) {
            return;
        }
        self.strains.push(Strain { germ: gi as u8, from: day, till: day, first: who, place: at as u32, cases: 0, dead: 0, now: 0, peak: 0, told: false, seen: vec![] });
        let s = self.strains.len() as u16 - 1;
        self.falls_ill(who, NONE, s, day, g.from as u8);
    }
    // who comes by ship is in the lists of the whole year, and cannot catch anything here before it lands
    fn at_sea(&self, q: u32, day: i32) -> bool {
        self.homes[self.all[q as usize].home as usize].from > day || self.since(q) > day
    }
    // somebody who has had it, or was inoculated. What comes round again has changed a little
    fn safe(&self, q: u32, germ: usize, strain: u16, day: i32) -> bool {
        let g = &GERMS[germ];
        let x = &self.all[q as usize];
        if let Some(i) = x.had.iter().find(|h| h.0 as usize == germ && h.2 > day) {
            return i.1 == strain || g.keeps > 50.0 || unit(hash(x.key ^ (strain as u32) << 18)) < 0.72;
        }
        self.year >= g.cure.0 && unit(hash(x.key.wrapping_mul(31) ^ germ as u32)) < g.cure.1 * ((self.year - g.cure.0) as f32 / 35.0 + 0.25).min(1.0)
    }
    fn meet(&mut self, case: usize, q: u32, day: i32, p: f32, how: u8, d: &mut Dice) {
        if !d.luck(p) {
            return;
        }
        let (by, strain) = (self.cases[case].who, self.cases[case].strain);
        let x = &self.all[q as usize];
        if q == by || x.died != ALIVE || x.ill >= day || self.at_sea(q, day) || self.safe(q, self.strains[strain as usize].germ as usize, strain, day) {
            return;
        }
        self.falls_ill(q, by, strain, day, how);
    }
    fn falls_ill(&mut self, q: u32, by: u32, strain: u16, day: i32, how: u8) {
        let g = &GERMS[self.strains[strain as usize].germ as usize];
        let at = self.place(q);
        let a = self.age(q, day);
        let weak = if a < 5.0 { g.kid } else if a < 15.0 { lerp(1.0, g.kid, 0.3) } else if a < 48.0 { 1.0 } else { lerp(1.0, g.old, step(48.0, 84.0, a)) };
        // what is known, and whether there is anybody to look after them
        let m = &self.places[at as usize].market;
        let help = (m.have[CARE] / m.want[CARE].max(0.1)).min(1.0);
        let med = lerp(1.0, 0.10, self.era(130, 285)) * (1.25 - 0.45 * help);
        let mut d = self.dice(0x1115, self.key(q), day);
        let dies = d.luck((g.kill * weak * med).min(0.85));
        let shows = day + (g.hatch * d.range(0.7, 1.4)).round().max(1.0) as i32;
        let ends = shows + (g.lasts * d.range(0.7, 1.4) * if dies { 0.85 } else { 1.0 }).round().max(2.0) as i32;
        self.cases.push(Case { who: q, by, day, shows, ends, strain, how, dies, place: at });
        self.active.push(self.cases.len() as u32 - 1);
        let x = &mut self.all[q as usize];
        (x.ill, x.busy) = (ends, x.busy.max(ends));
        let p = &mut self.places[at as usize];
        (p.sick, p.hit) = (p.sick + 1, p.hit + 1);
        let from = if by == NONE { NONE } else { self.place(by) };
        let s = &mut self.strains[strain as usize];
        (s.cases, s.now) = (s.cases + 1, s.now + 1);
        s.peak = s.peak.max(s.now);
        if !s.seen.iter().any(|x| x.0 == at) {
            s.seen.push((at, day, from));
        }
        if !s.told && s.cases as f32 > 30.0 + self.living.len() as f32 * 0.004 {
            s.told = true;
            let (first, place, name) = (s.first, s.place, g.name);
            let t = format!("The {name} breaks out in {}. {}, {}, was the first to fall ill.", self.places[place as usize].name, self.called(first), self.age(first, day) as i32);
            self.say(day, 0.8, place, first, t);
        }
    }
    fn over(&mut self, who: u32, strain: u16, day: i32, dies: bool, at: usize) {
        self.places[at].sick -= 1;
        let dies = dies && self.all[who as usize].died == ALIVE;
        let g = &GERMS[self.strains[strain as usize].germ as usize];
        if dies {
            self.strains[strain as usize].dead += 1;
            self.die(who, day, Cause::Plague);
        } else {
            let had = &mut self.all[who as usize].had;
            had.retain(|h| h.0 != self.strains[strain as usize].germ && h.2 > day);
            had.push((self.strains[strain as usize].germ, strain, day + (g.keeps * YEAR as f32) as i32));
        }
        let s = &mut self.strains[strain as usize];
        (s.now, s.till) = (s.now - 1, day);
        if s.now == 0 && s.told {
            let (cases, dead, n, place) = (s.cases, s.dead, s.seen.len(), s.place);
            let months = ((s.till - s.from) as f32 / 30.4).round().max(1.0) as i32;
            let share = cases as f32 / self.living.len().max(1) as f32;
            let t = format!("The {} is over after {}. {} fell ill in {n} {}, {}.", g.name, if months == 1 { "a month".into() } else { format!("{months} months") }, thousands(cases as usize), one(n, "place", "places"), if dead == 0 { "nobody died".into() } else { format!("{} died", thousands(dead as usize)) });
            self.say(day, 0.75 + (share * 1.6).min(0.9) + (dead as f32 / self.living.len().max(1) as f32 * 14.0).min(1.2), place, NONE, t);
        }
    }
}
