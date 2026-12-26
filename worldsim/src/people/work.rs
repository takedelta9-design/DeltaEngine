// Work: the businesses, who works there, what they make, where it is carried to and what it costs. One step a year. Nobody gets a job out of thin
// air: what people want is worked out place by place, carried along the paths to where it is short, and where something stays short a business
// takes on more people, or somebody who has no work opens one.
use super::ledger::Where;
use super::trades::*;
use super::*;

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Why { Still, Died, Old, Child, Moved, Closed, LetGo, Rose, Hurt, Afraid, Grew, Sacked, Quit }
#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum End { Open, Broke, NoHeir, Empty }
#[derive(Clone)]
pub struct Firm {
    pub key: u32, // as with people
    pub kind: u8,
    pub name: u8, // which of the names of its kind
    pub family: u16,
    pub place: u32,
    pub from: i32,
    pub to: i32,
    pub owner: u32, // who leads it, if it belongs to the place
    pub founder: u32,
    pub staff: Vec<u32>, // with the owner, the longest there first
    pub size: f32,       // how many it wants
    pub money: f32,      // in a year's work of one
    pub gains: [f32; 3], // of the last years, the newest first
    pub peak: u32,
    pub busy: i32, // the last day somebody came or went
    pub plot: u32,
    pub end: End,
}
// somebody's time at a business
#[derive(Clone)]
pub struct Spell {
    pub who: u32,
    pub firm: u32,
    pub from: i32,
    pub to: i32,
    pub boss: bool,
    pub why: Why,
}
#[derive(Clone)]
pub struct Market {
    pub want: [f32; W],
    pub have: [f32; W], // after what was carried away and what came
    pub made: [f32; W],
    pub sent: [f32; W],
    pub got: [f32; W],
    pub price: [f32; W], // 1: the usual one
    pub idle: f32,       // the share without work
    pub open: f32,       // and of work without somebody
}
impl Market {
    pub fn new() -> Market {
        Market { want: [0.0; W], have: [0.0; W], made: [0.0; W], sent: [0.0; W], got: [0.0; W], price: [1.0; W], idle: 0.0, open: 0.1 }
    }
    pub(super) fn short(&self, w: usize) -> f32 {
        (self.want[w] + 0.01) / (self.have[w] + 0.01)
    }
}
// what needs many people around it
const CROWD: [(usize, f32); 15] = [(OFFICE, 0.65), (SHOP, 0.35), (INN, 0.30), (ENGINES, 0.50), (WEAVER, 0.35), (SMITH, 0.30), (BUILDER, 0.20), (CARTER, 0.20), (GARAGE, 0.25), (CHEMIST, 0.50), (DOCTOR, 0.35), (JOINER, 0.20), (BREWER, 0.20), (BAKER, 0.12), (TEACHER, 0.20)];

// how many times as large as in a small town some of them get in a city
const LARGE: [(usize, f32); 18] = [(MINE, 3.0), (COLLIERY, 4.0), (BAKER, 2.0), (WEAVER, 4.5), (SMITH, 6.0), (JOINER, 3.0), (BREWER, 2.5), (ENGINES, 4.0), (CHEMIST, 6.0), (SHOP, 3.5), (INN, 2.5), (HOSPITAL, 5.0), (TEACHER, 1.3), (BUILDER, 3.0), (CARTER, 4.0), (OFFICE, 5.0), (PLANT, 2.0), (HALL, 8.0)];
fn large(kind: usize, pop: f32) -> f32 {
    let k = LARGE.iter().find(|l| l.0 == kind).map_or(1.0, |l| l.1);
    1.0 + (k - 1.0) * (pop / 2200.0).max(1.0).ln() / 20f32.ln()
}
// how many work at one business at most, in a place of so many people
fn room(kind: usize, pop: f32, y: i32) -> f32 {
    let all = TRADES[kind].most(y) * (0.4 + 0.6 * step(80.0, 2200.0, pop)) * if TRADES[kind].public { large(kind, pop) } else { 1.0 };
    match kind {
        HALL => all.min(1.0 + pop * 0.028),
        TEACHER => all.min(1.0 + pop * 0.045),
        HOSPITAL => all.min(4.0 + pop * 0.075),
        _ => all,
    }
    .max(1.0)
}
// not everybody wants to lead a large one, and hardly anybody one of those that only a city has
fn own_size(f: u32, kind: usize, pop: f32) -> f32 {
    let u = unit(hash(f ^ 0x3c3c));
    0.4 + 0.8 * u + (large(kind, pop) - 1.0) * unit(hash(f ^ 0x91e7)).powi(4)
}
const PRICE: f32 = 3.5; // years of what it gains: so much a business costs
const FAR: f32 = 0.8; // how much it counts against work that it is 200 m further away
const STUDY: u8 = 1; // which of the names of a school is that of the university
const STUDENTS: f32 = 1000.0; // so many work there at most (who learns there does not work)
impl Sim<'_> {
    pub(super) fn studies(&self, f: u32) -> bool {
        let f = &self.firms[f as usize];
        f.kind as usize == TEACHER && f.name == STUDY
    }
    // how good a place is for each kind, from the land around it
    pub fn suits(&self, at: (f32, f32)) -> [f32; K] {
        let mut s = [1.0; K];
        let near = |r: i32, f: &dyn Fn(usize) -> f32| { let mut o = vec![]; for j in -r..=r { for i in -r..=r { if i * i + j * j <= r * r { o.push(f(cell((at.0 + i as f32 * 512.0, at.1 + j as f32 * 512.0), N))); } } } o };
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
        let most = |v: &[f32]| v.iter().copied().fold(0.0, f32::max);
        let i = cell(at, N);
        let (coast, river) = (self.land.coast[i], self.land.river[i]);
        s[FARM] = 0.45 + 0.75 * mean(&near(5, &|c| self.land.crop.v[c])).sqrt();
        s[HERDS] = 0.75 + 0.35 * mean(&near(5, &|c| step(300.0, 900.0, self.land.rain.v[c]) * (1.0 - self.land.tint[c][3] * 0.5)));
        s[BOATS] = if coast { 1.15 } else if river { 0.6 } else if most(&near(3, &|c| self.land.coast[c] as u32 as f32)) > 0.0 { 0.7 } else { 0.0 };
        s[WOODS] = 0.3 + 0.9 * mean(&near(6, &|c| self.land.tint[c][3]));
        let hills = most(&near(6, &|c| step(0.05, 0.25, self.land.steep.v[c])));
        s[QUARRY] = 0.35 + 0.75 * hills;
        let dug = |bits: u8, r: i32| most(&near(r, &|c| (self.land.dug[c] & bits != 0) as u32 as f32));
        s[MINE] = if dug(12, 5) > 0.0 { 1.25 } else if dug(12, 11) > 0.0 { 0.85 } else { 0.25 * hills };
        s[COLLIERY] = if dug(1, 5) > 0.0 { 1.25 } else if dug(1, 11) > 0.0 { 0.85 } else { 0.0 };
        s[BAKER] = if river { 1.08 } else { 0.95 };
        s[CARTER] = if coast || river { 1.08 } else { 1.0 };
        s
    }
    // how much one gets done there
    fn good(&self, kind: usize, place: usize, staff: f32) -> f32 {
        let p = &self.places[place];
        let town = ((p.pop as f32 / 60.0).max(1.0).ln() / 40f32.ln()).min(1.0);
        let crowd = CROWD.iter().find(|c| c.0 == kind).map_or(0.0, |c| c.1) * self.era(40, 220);
        let large = if TRADES[kind].most[2] > 30.0 { 0.07 * staff.max(1.0).ln() * self.era(90, 240) } else { 0.0 };
        p.suits[kind] * (1.0 - crowd * (1.0 - town)) * (1.0 + large)
    }
    pub fn start(&mut self, p: u32, f: u32, day: i32, boss: bool) {
        let day = day.max(self.firms[f as usize].from);
        self.spells.push(Spell { who: p, firm: f, from: day, to: ALIVE, boss, why: Why::Still });
        let q = &mut self.all[p as usize];
        (q.job, q.spell, q.trade) = (f, self.spells.len() as u32 - 1, self.firms[f as usize].kind);
        q.busy = q.busy.max(day);
        let f = &mut self.firms[f as usize];
        f.busy = f.busy.max(day);
        f.staff.push(p);
        f.peak = f.peak.max(f.staff.len() as u32);
        if boss {
            f.owner = p;
        }
    }
    // they leave their work; who led it leaves it without a head
    pub fn stop(&mut self, p: u32, day: i32, why: Why) {
        let q = &mut self.all[p as usize];
        let f = std::mem::replace(&mut q.job, NONE);
        if f == NONE {
            return;
        }
        let s = &mut self.spells[q.spell as usize];
        (s.to, s.why) = (day.max(s.from), why);
        q.busy = q.busy.max(s.to);
        self.lives.quits(p, f, s.to, why);
        let g = &mut self.firms[f as usize];
        g.busy = g.busy.max(s.to);
        g.staff.retain(|x| *x != p);
        if g.owner == p {
            g.owner = NONE;
            self.left.push((f, p, day));
        }
    }
    // `head`: who led it last
    fn close(&mut self, f: u32, day: i32, end: End, head: u32) {
        let day = day.max(self.firms[f as usize].busy);
        let many = self.firms[f as usize].staff.len();
        self.firms[f as usize].owner = NONE;
        for p in self.firms[f as usize].staff.clone() {
            self.stop(p, day, Why::Closed);
        }
        let g = &mut self.firms[f as usize];
        (g.to, g.end) = (day, end);
        let (plot, place) = (g.plot, g.place);
        self.clears(f, head);
        if self.in_town(place) { self.town.moves_out(f, day) } else { self.free(place, plot) }
        if many >= 25 {
            let t = format!("{} in {} closes. {many} people lose their work.", self.firm(f), self.places[place as usize].name);
            self.say(day, 0.7 + (many as f32 / 90.0).min(1.2), place, NONE, t);
        }
    }
    pub fn firm(&self, f: u32) -> String {
        let g = &self.firms[f as usize];
        called(g.kind as usize, g.name as usize, self.family(g.family), &self.places[g.place as usize].name, f)
    }
    // Is there a day left in this year for it? Whoever is ill beyond New Year's Eve changes nothing about their work before they are well: what
    // was settled now for a day of next year could come after a death nobody knows of yet
    pub(super) fn has_time(&self, p: u32) -> bool {
        self.all[p as usize].busy < self.now() + YEAR
    }
    // What a business is worth to whoever buys it: what is in the till, and what it gains in some years. For one that is new nobody knows that yet
    pub fn price_of(&self, f: u32) -> f32 {
        let g = &self.firms[f as usize];
        (g.money + PRICE * self.gains_of(f) - self.owed_by(f)).max(0.3)
    }
    // what it gained in a year, of the last three
    pub(super) fn gains_of(&self, f: u32) -> f32 {
        let g = &self.firms[f as usize];
        let years = ((self.now() + YEAR - g.from) / YEAR).clamp(1, 3) as usize;
        g.gains[..years].iter().sum::<f32>() / years as f32
    }
    // where in the city somebody lives and where a business is, as far as both have a place there
    fn from_home(&self, p: u32, f: u32) -> Option<f32> {
        let (h, g) = (&self.homes[self.all[p as usize].home as usize], &self.firms[f as usize]);
        if h.place != g.place || !self.in_town(h.place) || h.plot == NONE || g.plot == NONE || !self.in_rooms(f) {
            return None;
        }
        let at = |r: u32| self.town.houses[self.town.rooms[r as usize].house as usize].at;
        Some(far(at(h.plot), at(g.plot)))
    }
    // whether they have the money for a horse, later on for a bicycle or a car: that takes them three times as far
    fn rides(&self, p: u32) -> bool {
        self.all[p as usize].purse > lerp(6.0, 1.2, self.era(150, 230))
    }
    // How much less somebody wants work that is so far away, in metres as the crow flies: half as much at 400 and a tenth at 900, on foot
    fn too_far(&self, p: u32, m: f32) -> f32 {
        let m = m / if self.rides(p) { 3.0 } else { 1.0 };
        FAR * ((m - 200.0).max(0.0) / 200.0).min(6.0)
    }
    // How far it is to work in the city: how many have a way, the middle of it, and the share of those who need more than two hours of the game for it
    pub fn ways_to_work(&self) -> (usize, f32, f32) {
        let mut l: Vec<(f32, bool)> = self.living.iter().filter(|p| self.all[**p as usize].job != NONE).filter_map(|p| self.from_home(*p, self.all[*p as usize].job).map(|m| (m, m > if self.rides(*p) { 1230.0 } else { 410.0 }))).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        (l.len(), l.get(l.len() / 2).map_or(0.0, |m| m.0), l.iter().filter(|m| m.1).count() as f32 / l.len().max(1) as f32)
    }
    // a day of this year for something about work, after all that happened to them
    fn workday(&self, p: u32, d: &mut Dice) -> i32 {
        let r = self.now() + d.below(YEAR as usize) as i32;
        r.max(self.all[p as usize].busy)
    }
    pub fn reach(&self) -> f32 {
        lerp(3600.0, 11_000.0, self.era(120, 280)) // how far people go to work
    }
    // with a small child at home one of the parents stays there, at times
    fn cares(&self, p: u32) -> bool {
        let q = &self.all[p as usize];
        let Some(k) = q.kids.last() else { return false };
        let c = &self.all[*k as usize];
        if c.died != ALIVE || c.home != q.home || self.now() + YEAR - c.born > 3 * YEAR {
            return false;
        }
        let h = hash(c.key ^ 0x5151);
        if q.woman { unit(h) < lerp(0.75, 0.32, self.era(150, 290)) } else { unit(hash(h)) < lerp(0.0, 0.10, self.era(220, 290)) }
    }
    // taken ill, and will not live to see that day. Their days are only counted on, so it would not be noticed otherwise
    pub fn dies_before(&self, p: u32, day: i32) -> bool {
        let day = day.max(self.all[p as usize].busy);
        self.active.iter().map(|c| &self.cases[*c as usize]).any(|c| c.who == p && c.dies && c.ends < day)
    }
    // who takes over: somebody of the family, best one who works there, else the one who has been there the longest
    pub fn heirs(&mut self) {
        while let Some((f, gone, day)) = self.left.pop() {
            let g = &self.firms[f as usize];
            if g.to != ALIVE || g.owner != NONE {
                continue;
            }
            let (place, public) = (g.place, TRADES[g.kind as usize].public);
            let mut best = (0.0f32, NONE);
            let q = &self.all[gone as usize];
            let mut look = |p: u32, s: f32| {
                let a = self.age(p, day);
                let x = &self.all[p as usize];
                if x.died != ALIVE || !self.has_time(p) || self.dies_before(p, day) || p == gone || !(18.0..68.0).contains(&a) || far(self.places[self.place(p) as usize].at, self.places[place as usize].at) > self.reach() {
                    return;
                }
                let leads = x.job != NONE && x.job != f && self.firms[x.job as usize].owner == p;
                let s = s + if public { self.lives.suited(p, g.kind as usize, self.year) * 1.2 } else { 0.0 } + (x.job == f) as u32 as f32 * 1.6 + x.traits[2] as f32 / 62.0 - leads as u32 as f32 * 2.2;
                if s > best.0 {
                    best = (s, p);
                }
            };
            if !public {
                q.kids.iter().enumerate().for_each(|(i, k)| look(*k, 1.6 - i as f32 * 0.12));
                let with = if q.partner != NONE { q.partner } else { q.last };
                if with != NONE {
                    look(with, 1.2);
                }
            }
            g.staff.iter().enumerate().for_each(|(i, k)| look(*k, if public { 1.0 } else { 0.15 } - i as f32 * 0.05));
            let heir = if best.1 == NONE && public { g.staff.iter().copied().find(|k| self.has_time(*k) && !self.dies_before(*k, day)).unwrap_or(NONE) } else { best.1 };
            if heir == NONE {
                self.close(f, day, End::NoHeir, gone);
                continue;
            }
            let day = day.max(self.all[heir as usize].busy);
            self.stop(heir, day, Why::Rose);
            self.start(heir, f, day, true);
            let g = &self.firms[f as usize];
            if g.staff.len() >= 60 && !public {
                let t = format!("{} takes over {} in {}, with {} people.", self.called(heir), self.firm(f), self.places[place as usize].name, g.staff.len());
                self.say(day, 0.8, place, heir, t);
            }
        }
    }

    pub fn work(&mut self) {
        let (start, end) = (self.now(), self.now() + YEAR - 1);
        self.heirs();
        // too old, or a small child at home
        for k in 0..self.living.len() {
            let p = self.living[k];
            let f = self.all[p as usize].job;
            if f == NONE || !self.has_time(p) {
                continue;
            }
            let (a, boss) = (self.age(p, end), self.firms[f as usize].owner == p);
            let mut d = self.dice(0x01d0, self.key(p), self.year);
            // (whoever is played stops when they say so, but nobody employs them for ever)
            let ours = self.holds(p);
            if if ours { !boss && a > 67.0 } else if boss { a > 67.0 && d.luck(0.22) || a > 80.0 } else { a > 67.0 || a > 60.0 && d.luck(0.12) } {
                let day = self.workday(p, &mut d);
                self.stop(p, day, Why::Old);
            } else if !boss && !ours && self.cares(p) {
                let day = self.workday(p, &mut d);
                self.stop(p, day, Why::Child);
            }
        }
        self.heirs();
        self.market();
        self.sizes();
        // who looks for work
        let doomed: HashSet<u32> = self.active.iter().map(|c| &self.cases[*c as usize]).filter(|c| c.dies).map(|c| c.who).collect();
        let mut seek: Vec<u32> = self.living.iter().copied().filter(|p| !doomed.contains(p) && self.has_time(*p) && !self.holds(*p) && self.all[*p as usize].job == NONE && (16.0..67.0).contains(&self.age(*p, end)) && !self.cares(*p) && self.locked(*p, start).is_none()).collect();
        // who asks first is another one every year
        seek.sort_by_cached_key(|p| (hash2(self.key(*p) as i32, self.year, 0x5ee4), *p));
        let reach = self.reach();
        let np = self.places.len();
        let near: Vec<Vec<(u32, f32)>> = (0..np).map(|a| if self.places[a].to != ALIVE { vec![] } else { (0..np).filter(|b| self.places[*b].to == ALIVE).map(|b| (b as u32, far(self.places[a].at, self.places[b].at))).filter(|b| b.1 < reach).collect() }).collect();
        let mut vacant: Vec<Vec<u32>> = vec![vec![]; np];
        for (i, f) in self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE) {
            if f.size.round() as usize > f.staff.len() {
                vacant[f.place as usize].push(i as u32);
            }
        }
        let mut rest: Vec<Vec<u32>> = vec![vec![]; np];
        for p in seek {
            let here = self.place(p) as usize;
            let q = &self.all[p as usize];
            let kin = [q.mother, q.father, q.partner].map(|m| if m == NONE { NONE } else { self.all[m as usize].job });
            let (mother, traits, trade) = (kin, q.traits, q.trade);
            let mut d = self.dice(0x5ee4, self.key(p), self.year);
            let mut best = (-0.9f32, NONE);
            for (b, km) in &near[here] {
                // the own place first; in large ones not everybody asks everywhere
                let l = &vacant[*b as usize];
                let mut some: Vec<(u32, u32)> = vec![];
                if l.len() > 24 {
                    // (and in the city sooner where it is not far)
                    let far = |f: u32| self.from_home(p, f).map_or(0, |m| (self.too_far(p, m) * 2e9) as u32);
                    some.extend(l.iter().map(|f| ((hash2(self.key(p) as i32, self.firms[*f as usize].key as i32, self.year as u32) / 2).saturating_add(far(*f)), *f)));
                    some.select_nth_unstable(23);
                    some[..24].sort_unstable();
                }
                for i in 0..l.len().min(24) {
                    let f = if some.is_empty() { l[i] } else { some[i].1 };
                    if self.lives.barred(p, f, start) {
                        continue;
                    }
                    let t = &TRADES[self.firms[f as usize].kind as usize];
                    let like: f32 = t.like.iter().zip(traits).map(|(a, b)| a * (b as f32 - 15.5) / 15.5).sum();
                    let s = mother.contains(&f) as u32 as f32 * 1.1 + (trade == self.firms[f as usize].kind) as u32 as f32 * 0.9 + like * 0.5 + self.lives.suited(p, self.firms[f as usize].kind as usize, self.year) * 0.8 - self.lives.shuns(p, self.firms[f as usize].kind as usize, start) * 3.0 - km * 0.00016 - self.from_home(p, f).map_or(0.0, |m| self.too_far(p, m)) + unit(hash2(self.key(p) as i32, self.firms[f as usize].key as i32, 7919)) * 0.6;
                    if s > best.0 {
                        best = (s, f);
                    }
                }
            }
            if best.1 == NONE {
                rest[here].push(p);
                continue;
            }
            let f = best.1;
            let day = self.workday(p, &mut d).max(self.firms[f as usize].from);
            self.start(p, f, day, false);
            let g = &self.firms[f as usize];
            if g.staff.len() >= g.size.round() as usize {
                vacant[g.place as usize].retain(|x| *x != f);
            }
        }
        self.open_firms(&mut rest, &near, start);
        self.trades_money();
        // what is left, for those who think about moving
        for p in 0..np {
            let pop = self.places[p].pop.max(1) as f32;
            let m = &mut self.places[p].market;
            m.idle = rest[p].len() as f32 / pop;
            m.open = vacant[p].iter().map(|f| self.firms[*f as usize].size - self.firms[*f as usize].staff.len() as f32).sum::<f32>().max(0.0) / pop;
        }
        self.pays_out();
        self.adds_up();
        if std::env::var_os("WEALTH").is_some() {
            self.tells_wealth();
        }
    }
    // What everybody wants and what there is of it, and the carrying from where there is plenty to where it is short
    fn market(&mut self) {
        let y = self.year;
        let end = self.now() + YEAR - 1;
        let need: [f32; W] = std::array::from_fn(|w| over(&WARES[w].need, 1.0, 300.0, y));
        let mut hands = vec![0.0f32; self.regions.len()];
        for p in &self.living {
            if (16.0..67.0).contains(&self.age(*p, end)) && !self.cares(*p) {
                hands[self.places[self.place(*p) as usize].region] += 1.0;
            }
        }
        for p in self.places.iter_mut() {
            let m = &mut p.market;
            let k = p.pop as f32 * 0.48 * self.regions[p.region].wealth;
            (m.want, m.have, m.sent, m.got) = (need.map(|n| n * k), [0.0; W], [0.0; W], [0.0; W]);
        }
        // what the rest of the country wants of the city
        let (city, calls) = (self.city(), self.calls());
        (0..W).for_each(|w| self.places[city].market.want[w] += calls[w]);
        // only so many can work the same fields
        let mut tilled = vec![0.0f32; self.places.len()];
        self.firms.iter().filter(|f| f.to == ALIVE && f.kind as usize <= HERDS).for_each(|f| tilled[f.place as usize] += f.staff.len() as f32);
        let per = lerp(30.0, 5.0, self.era(60, 260));
        for i in 0..self.firms.len() {
            let f = &self.firms[i];
            if f.to != ALIVE || f.staff.is_empty() {
                continue;
            }
            let (kind, p, n) = (f.kind as usize, f.place as usize, f.staff.len() as f32);
            let mut out = n * self.good(kind, p, n);
            if kind <= HERDS {
                out *= self.regions[self.places[p].region].harvest * (self.places[p].food * per / tilled[p].max(1.0)).min(1.0).max(0.25);
            }
            let m = &mut self.places[p].market;
            m.have[TRADES[kind].ware] += out;
            TRADES[kind].needs(y).for_each(|(w, k)| m.want[w] += out * k);
        }
        for r in 0..self.regions.len() {
            let wanted: f32 = self.places.iter().filter(|p| p.region == r).map(|p| p.market.want.iter().sum::<f32>()).sum();
            let g = &mut self.regions[r];
            g.wealth = (g.wealth * (1.04 * hands[r] / wanted.max(1.0)).powf(0.5).clamp(0.75, 1.35)).clamp(0.2, 5.0);
        }
        let cheaper = lerp(1.0, 0.25, self.era(80, 270));
        let alive: Vec<usize> = (0..self.links.len()).filter(|l| { let l = &self.links[*l]; self.places[l.a as usize].to == ALIVE && self.places[l.b as usize].to == ALIVE }).collect();
        self.places.iter_mut().for_each(|p| p.market.made = p.market.have);
        self.links.iter_mut().for_each(|l| l.load = 0.0);
        for round in 0..12 {
            for i in 0..alive.len() {
                let l = alive[if round % 2 == 0 { i } else { alive.len() - 1 - i }];
                let (a, b, km) = (self.links[l].a as usize, self.links[l].b as usize, self.links[l].cells.len() as f32 * 0.29);
                for w in 0..W {
                    let c = 1.0 + WARES[w].far * cheaper * km;
                    let (sa, sb) = (self.places[a].market.short(w), self.places[b].market.short(w));
                    let (from, to) = if sb > sa * c { (a, b) } else if sa > sb * c { (b, a) } else { continue };
                    let (x, y) = (&self.places[from].market, &self.places[to].market);
                    let t = ((y.want[w] * x.have[w] - c * x.want[w] * y.have[w]) / (y.want[w] + c * x.want[w] + 1e-4) * 0.6).clamp(0.0, x.have[w] * 0.9);
                    let x = &mut self.places[from].market;
                    (x.have[w], x.sent[w]) = (x.have[w] - t, x.sent[w] + t);
                    let y = &mut self.places[to].market;
                    (y.have[w], y.got[w]) = (y.have[w] + t, y.got[w] + t);
                    self.links[l].load += t * if WARES[w].goods { 1.0 } else { 0.4 };
                }
            }
        }
        let m = &self.places[city].market;
        let served: f32 = (0..W).map(|w| calls[w] / m.short(w).max(1.0)).sum();
        self.ways.served = lerp(self.ways.served, served, 0.25);
        for p in self.places.iter_mut().filter(|p| p.to == ALIVE) {
            let m = &mut p.market;
            for w in 0..W {
                let now = m.short(w).powf(0.6).clamp(0.45, 4.0);
                m.price[w] = lerp(m.price[w], now, 0.5);
                // what passes through counts once
                let t = m.sent[w].min(m.got[w]);
                (m.sent[w], m.got[w]) = (m.sent[w] - t, m.got[w] - t);
            }
        }
    }
    // How each business did, and what it makes of it: larger, smaller, or the end
    fn sizes(&mut self) {
        let y = self.year;
        let base = self.base();
        self.ledger.did = vec![0.0; self.firms.len()];
        for i in 0..self.firms.len() {
            if self.firms[i].to != ALIVE {
                continue;
            }
            let mut d = self.dice(0x512e, self.firms[i].key, self.year);
            let (kind, place, n) = (self.firms[i].kind as usize, self.firms[i].place as usize, self.firms[i].staff.len());
            let t = &TRADES[kind];
            if n == 0 || self.places[place].to != ALIVE {
                let day = self.now() + d.below(YEAR as usize) as i32;
                self.close(i as u32, day, End::Empty, self.firms[i].owner);
                continue;
            }
            let good = self.good(kind, place, n as f32);
            let m = &self.places[place].market;
            let s = m.short(t.ware);
            let cost: f32 = t.needs(y).map(|(w, k)| k * base[w] * m.price[w]).sum();
            let each = good * (base[t.ware] * m.price[t.ware] * 1.12 * s.min(1.0).powf(0.5) - cost);
            // a good year or a bad one, and whoever leads it makes a difference
            let head = self.firms[i].owner;
            let wits = if head == NONE { 0.0 } else { let t = &self.all[head as usize].traits; (t[2] as f32 + t[3] as f32 * 0.6 - t[4] as f32 * 0.4 - 18.6) / 160.0 + self.lives.steers(head) };
            let each = each + d.range(-0.22, 0.22) + wits;
            let gain = (n as f32 * each - (n as f32 - 1.0) - 0.9).clamp(-0.6 * n as f32, 1.5 * n as f32);
            let pop = self.places[place].pop as f32;
            let most = if self.studies(i as u32) { STUDENTS } else { (room(kind, pop, y) * if t.public { 1.0 } else { own_size(self.firms[i].key, kind, pop) }).max(1.0) };
            self.ledger.did[i] = gain / (n as f32 - 0.1);
            let f = &mut self.firms[i];
            // (how the till will stand once the year is settled: ledger.rs)
            let money = if t.public { f.money } else { f.money * 0.9 + gain * 0.5 };
            let v = (s * good.max(0.2).sqrt() * (1.0 + 0.1 * wits)).powf(0.9).clamp(0.78, 1.35);
            let one_more = if v > 1.03 && money > -0.3 { 0.75 } else { 0.0 };
            f.size = (f.size * 0.3 + (n as f32 * v + one_more) * 0.7).clamp(0.5, most.max(n as f32 * 0.9));
            // early on nobody is sent away as long as there is bread
            if y < 150 && money > 0.0 {
                f.size = f.size.max(n as f32);
            }
            let (owner, size) = (f.owner, f.size);
            if !t.public && money < -(0.8 + 0.55 * n as f32) || t.public && pop < 25.0 {
                let day = self.now() + d.below(YEAR as usize) as i32;
                self.close(i as u32, day, End::Broke, owner);
                continue;
            }
            // fewer: the last who came go first
            let keep = (size.round() as usize).max(1);
            let off = n.saturating_sub(keep).min(1 + n / 5);
            for _ in 0..off {
                let Some(p) = self.firms[i].staff.iter().rev().copied().find(|p| *p != owner && self.has_time(*p)) else { break };
                let day = self.workday(p, &mut d).max(self.spells[self.all[p as usize].spell as usize].from);
                self.stop(p, day, Why::LetGo);
            }
            if n >= 100 && !self.firsts.contains(&1000) {
                self.firsts.insert(1000);
                let t = format!("{} in {} is the first business with more than 100 people.", self.firm(i as u32), self.places[place].name);
                self.say(self.now() + YEAR - 1, 1.8, place as u32, NONE, t);
            }
        }
        self.heirs();
    }
    // Those who found nothing: where something is short, the boldest of them opens a business and takes others along
    fn open_firms(&mut self, rest: &mut [Vec<u32>], near: &[Vec<(u32, f32)>], start: i32) {
        let y = self.year;
        let np = self.places.len();
        // what is missing, after those who were just taken on. Small places do a bit of everything
        let little = lerp(0.22, 0.55, self.era(60, 220));
        let mut lack: Vec<[f32; W]> = self.places.iter().map(|p| std::array::from_fn(|w| if p.to == ALIVE { p.market.want[w] - p.market.have[w] } else { 0.0 })).collect();
        let mut more = vec![[0.0f32; W]; np];
        for f in &self.firms {
            if f.to == ALIVE {
                let new = f.staff.iter().filter(|p| self.spells[self.all[**p as usize].spell as usize].from >= start).count();
                more[f.place as usize][TRADES[f.kind as usize].ware] += new as f32;
            }
        }
        for p in 0..np {
            (0..W).for_each(|w| lack[p][w] -= more[p][w]);
        }
        let nr = self.regions.len();
        let mut wide = vec![[0.0f32; W]; nr];
        for p in 0..np {
            let r = self.places[p].region;
            (0..W).for_each(|w| wide[r][w] += lack[p][w]);
        }
        let mut here: Vec<Vec<(usize, u32)>> = vec![vec![]; np];
        self.firms.iter().enumerate().filter(|f| f.1.to == ALIVE).for_each(|(i, f)| here[f.place as usize].push((f.kind as usize, i as u32)));
        for p in 0..np {
            if rest[p].is_empty() || self.places[p].to != ALIVE {
                continue;
            }
            let (pop, r) = (self.places[p].pop as f32, self.places[p].region);
            let mut d = self.dice(0x09e4, p as u32, self.year);
            let mut own: Vec<(usize, u32)> = here[p].clone();
            let room = |k: usize| room(k, pop, y);
            for _ in 0..60 + rest[p].len() / 3 {
                if rest[p].is_empty() {
                    break;
                }
                let mut best = (0.0f32, NONE as usize, 0.0f32);
                for (k, t) in TRADES.iter().enumerate() {
                    let few = match k { HOSPITAL => 600.0, PLANT => 1200.0, HALL => 45.0, TEACHER => 45.0, OFFICE => 260.0, ENGINES => 350.0, _ => 0.0 };
                    let same = own.iter().filter(|o| o.0 == k).count() as f32;
                    if y < t.from || pop < few || t.public && same >= if k == TEACHER { 1.0 + pop / 2600.0 } else { 1.0 } {
                        continue;
                    }
                    let good = self.good(k, p, 1.0);
                    if good < 0.28 {
                        continue;
                    }
                    let w = t.ware;
                    let g = if WARES[w].goods { wide[r][w].max(lack[p][w]) } else { near[p].iter().map(|b| lack[b.0 as usize][w]).sum::<f32>().max(lack[p][w]) };
                    if g < little {
                        continue;
                    }
                    let m = &self.places[p].market;
                    let s = (m.want[w] + 0.05) / ((m.want[w] - lack[p][w]).max(0.0) + 0.05);
                    let v = s.clamp(0.75, 3.0) * good.powf(0.9) * (1.0 + 0.25 * d.f()) * (1.0 + 0.1 * g.min(6.0));
                    if v > best.0 {
                        best = (v, k, g);
                    }
                }
                let (_, k, g) = best;
                if k == NONE as usize {
                    break;
                }
                let t = &TRADES[k];
                // where there is one already, they ask there first
                let one = own.iter().filter(|o| o.0 == k && (self.firms[o.1 as usize].staff.len() as f32) < if self.studies(o.1) { STUDENTS } else { room(k) * own_size(self.firms[o.1 as usize].key, k, pop) } && self.firms[o.1 as usize].money > -0.5).map(|o| o.1).min_by_key(|f| hash(self.firms[*f as usize].key ^ y as u32));
                if let Some(f) = one.filter(|_| d.luck(0.82)) {
                    let many = (g.ceil() as usize).min(1 + self.firms[f as usize].staff.len() / 3).min(rest[p].len());
                    let with: Vec<u32> = rest[p].drain(..many).collect();
                    for q in with {
                        let day = self.workday(q, &mut self.dice(0x10b5, self.key(q), y));
                        self.start(q, f, day, false);
                    }
                    let n = self.firms[f as usize].staff.len() as f32;
                    self.firms[f as usize].size = self.firms[f as usize].size.max(n);
                    let out = many as f32 * self.good(k, p, n);
                    lack[p][t.ware] -= out;
                    wide[r][t.ware] -= out;
                    for (w, c) in t.needs(y) {
                        lack[p][w] += out * c;
                        wide[r][w] += out * c;
                    }
                    continue;
                }
                let plan = (g * 0.6).min(room(k) * 0.5).max(1.0).round() as usize;
                // who dares
                let who = (0..rest[p].len()).max_by(|a, b| {
                    let v = |i: usize| { let q = rest[p][i]; let x = &self.all[q as usize]; let a = self.age(q, start); x.traits[0] as f32 + x.traits[2] as f32 + (x.trade == k as u8) as u32 as f32 * 14.0 + self.lives.suited(q, k, y) * 24.0 - self.lives.shuns(q, k, start) * 40.0 + x.purse * 4.0 - (a - 36.0).abs() * 0.8 + t.like.iter().zip(x.traits).map(|(a, b)| a * b as f32).sum::<f32>() * 0.4 };
                    v(*a).total_cmp(&v(*b)).then(rest[p][*b].cmp(&rest[p][*a]))
                }).unwrap();
                if self.age(rest[p][who], start) < 18.0 {
                    break;
                }
                let boss = rest[p].swap_remove(who);
                let day = self.workday(boss, &mut d);
                let f = self.open_firm(k, p as u32, boss, day);
                own.push((k, f));
                // the partner and the grown children first, then who else is there
                let home = self.all[boss as usize].home;
                rest[p].sort_by_key(|q| (self.all[*q as usize].home != home) as u32);
                let many = (plan - 1).min(rest[p].len());
                let with: Vec<u32> = rest[p].drain(..many).collect();
                for q in with {
                    let day = self.workday(q, &mut self.dice(0x10b5, self.key(q), y)).max(day);
                    self.start(q, f, day, false);
                }
                let n = self.firms[f as usize].staff.len() as f32;
                self.firms[f as usize].size = n;
                let out = n * self.good(k, p, n);
                lack[p][t.ware] -= out;
                wide[r][t.ware] -= out;
                for (w, c) in t.needs(y) {
                    lack[p][w] += out * c;
                    wide[r][w] += out * c;
                }
            }
            // who is left helps where the family works
            let help = lerp(0.95, 0.15, self.era(60, 200));
            for q in std::mem::take(&mut rest[p]) {
                let x = &self.all[q as usize];
                let f = [x.partner, x.father, x.mother].into_iter().filter(|m| *m != NONE).map(|m| self.all[m as usize].job).find(|f| *f != NONE && !TRADES[self.firms[*f as usize].kind as usize].public && self.firms[*f as usize].place == p as u32 && (self.firms[*f as usize].staff.len() as f32) < room(self.firms[*f as usize].kind as usize) * 1.3);
                let f = f.or_else(|| (y < 120).then(|| own.iter().filter(|o| o.0 <= WOODS && (self.firms[o.1 as usize].staff.len() as f32) < room(o.0)).map(|o| o.1).min_by_key(|f| hash(self.firms[*f as usize].key ^ x.key))).flatten());
                match f {
                    Some(f) if self.dice(0x4e19, self.key(q), y).luck(help) => {
                        let day = self.workday(q, &mut self.dice(0x10b5, self.key(q), y));
                        self.start(q, f, day, false);
                        let g = &mut self.firms[f as usize];
                        g.size = g.size.max(g.staff.len() as f32);
                    }
                    _ => rest[p].push(q),
                }
            }
        }
    }
    pub fn open_firm(&mut self, kind: usize, place: u32, boss: u32, day: i32) -> u32 {
        let y = self.year;
        let fit: Vec<u8> = TRADES[kind].called.iter().enumerate().filter(|c| (c.1.1..c.1.2).contains(&y)).map(|c| c.0 as u8).collect();
        let key = hash2(self.key(boss) as i32, day, 0xf12a + kind as u32);
        let mut name = fit[self.dice(0xf12a, key, 0).below(fit.len())];
        if kind == TEACHER {
            // the university first, once the city is to have one; then each school a name of its own
            let l = &TRADES[TEACHER].called;
            let mine: Vec<u8> = self.firms.iter().filter(|f| f.place == place && f.kind as usize == TEACHER && f.to == ALIVE).map(|f| f.name).collect();
            let free = |n: &u8| *n != STUDY && !mine.contains(n);
            name = if self.ways.study > 0 && place as usize == self.city() && !mine.contains(&STUDY) { STUDY } else { fit.iter().copied().find(free).unwrap_or(l.len() as u8 - 1) };
        }
        // a name after the place only once
        if TRADES[kind].called[name as usize].0.contains("{P}") && !TRADES[kind].public && self.firms.iter().any(|f| f.place == place && f.kind as usize == kind && f.name == name) {
            name = fit.iter().copied().find(|n| !TRADES[kind].called[*n as usize].0.contains("{P}")).unwrap_or(name);
        }
        let plot = if matches!(TRADES[kind].site, Site::Town) && !self.in_town(place) { self.plot(place) } else { NONE };
        self.firms.push(Firm { key, kind: kind as u8, name, family: self.all[boss as usize].family, place, from: day, to: ALIVE, owner: NONE, founder: boss, staff: vec![], size: 1.0, money: 0.0, gains: [0.0; 3], peak: 0, busy: day, plot, end: End::Open });
        let f = self.firms.len() as u32 - 1;
        if TRADES[kind].public { self.pays(Where::Shops, Where::Till(f), firms::STAKE); } else { self.stakes(boss, f, day) }
        if self.in_rooms(f) {
            // (room for those it hopes for)
            let pop = self.places[place as usize].pop as f32;
            let hopes = if name == STUDY && kind == TEACHER { 120.0 } else { (room(kind, pop, y) * if TRADES[kind].public { 1.0 } else { own_size(key, kind, pop) } * 0.45).min(40.0) };
            self.rooms_for(f, hopes, day);
        }
        self.start(boss, f, day, true);
        if self.firsts.insert(kind as u32) && y > 2 {
            let (p, who, f) = (self.places[place as usize].name.clone(), self.called(boss), self.firm(f));
            let t = match kind {
                TEACHER => Some((2.1, format!("{p} gets the first school. {who} teaches there."))),
                MINE => Some((2.0, format!("{who} finds ore near {p} and opens the first mine."))),
                COLLIERY => Some((2.2, format!("Coal burns in the hearths: {who} opens the first pit near {p}."))),
                QUARRY => Some((0.9, format!("{who} opens the first quarry, near {p}."))),
                OFFICE => Some((1.7, format!("{who} opens the first bank, in {p}."))),
                ENGINES => Some((2.4, format!("The first engines: {who} opens {f} in {p}."))),
                CHEMIST => Some((1.2, format!("{who} opens the first apothecary, in {p}."))),
                HOSPITAL => Some((2.2, format!("The first hospital opens, in {p}. {who} leads it."))),
                GARAGE => Some((2.1, format!("Cars are on the roads. {who} opens the first garage, in {p}."))),
                PLANT => Some((2.6, format!("The first power station runs. The lights go on in {p}."))),
                _ => None,
            };
            if let Some((w, t)) = t {
                self.say(day, w, place, boss, t);
            }
        }
        f
    }
}
