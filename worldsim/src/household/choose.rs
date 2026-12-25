// What somebody does next. Everything there is to do here and in town is weighed: how much better off they are for it and the home with it, how much
// they like it, what it costs, how long it takes. The most for an hour wins. Nobody plans a whole day; but every need is judged as it will be at the
// next chance to see to it, so that they eat before work and wash before bed, and nothing is begun that does not fit before they have to go.
use super::home::Home;
use super::*;

// how bad it is to be so far from content; the last third is far worse than the first
pub fn pain(n: f32) -> f32 {
    let x = (1.0 - n).clamp(0.0, 1.3);
    let far = (x - 0.6).max(0.0);
    0.9 * x * x + 2.5 * far * far
}
const COUNTS: [f32; N] = [1.2, 1.3, 0.95, 0.8, 0.6, 0.7, 0.55, 0.4];
// of one awake, in a minute, sitting at home
pub const FALLS: [f32; N] = [0.115 / 60.0, 0.0535 / 60.0, 0.125 / 60.0, 0.032 / 60.0, 0.035 / 60.0, 0.05 / 60.0, 0.045 / 60.0, 0.0];
const START: f32 = 0.10; // getting up for something has to be worth this much

// what somebody has to go to: work, in two parts with a break between them
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Due { pub from: T, pub till: T, pub spot: u32, pub first: bool }
#[derive(Clone, Copy)]
struct Weighed { score: f32, mins: f32, why: Why, thing: u16 }
// minutes to get there and to come back from there, and how long they could stay
#[derive(Clone, Copy)]
struct Where { spot: u32, way: f32, back: f32, leave: f32, half: usize }

// the numbers of the bits that are set
fn bits(mut b: u16) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || (b != 0).then(|| { let k = b.trailing_zeros() as usize; b &= b - 1; k }))
}
impl Life {
    // the next thing they have to be at, or the one that is on
    pub fn due(&self, i: usize, t: T) -> Option<Due> {
        let s = &self.souls[i];
        let (w, spot) = s.job.as_ref()?;
        let day = t.div_euclid(DAY);
        (day - 1..day + 3).filter_map(|d| w.shift.on(d)).filter(|x| x.0 >= s.skip).flat_map(|(a, b)| {
            // the break: in the middle, but at noon if there is one
            let noon = (a.div_euclid(DAY) * DAY + 735).clamp(a + (b - a) * 2 / 5, a + (b - a) * 3 / 5);
            // (and on a long day another one, for bread and cheese, in the longer half of it)
            let long = b - a > 510;
            let on = noon + if long { 60 } else { 40 };
            let (x, y) = ((a + noon) / 2, (on + b) / 2);
            let parts = if !long { [(a, noon), (on, b), (b, b)] } else if noon - a >= b - on { [(a, x), (x + 20, noon), (on, b)] } else { [(a, noon), (on, y), (y + 20, b)] };
            parts.map(|p| Due { from: p.0, till: p.1, spot: *spot, first: p.0 == a })
        }).find(|d| d.till > t + 5)
    }
    // how long somebody takes from getting up to leaving
    pub fn ready(&self, i: usize) -> T {
        let s = &self.souls[i];
        (38.0 + 40.0 * s.own(4) - 8.0 * s.mind[2]) as T + if self.home(i).children.iter().any(|c| c.small()) { 20 } else { 0 }
    }
    // When they go to bed, the next time: as they are used to, earlier if they have to be up early, after work if they work at night
    pub fn bedtime(&self, i: usize, t: T) -> T {
        let s = &self.souls[i];
        let evening = (t - 240).div_euclid(DAY) * DAY + (s.late_bird() * 60.0) as T;
        let mut bed = evening;
        if let Some(d) = self.due(i, t).filter(|d| d.first || d.from <= t).or_else(|| self.due(i, t + 240)) {
            let need = (s.sleeps() * 60.0) as T;
            let way = self.way(i, self.home(i).spot, d.spot) as T;
            if d.from < evening + 300 && d.till > evening - 60 {
                bed = if d.till > evening + 180 { d.till + way + 330 } else { d.till + way + 45 };
            } else if d.first && d.from > evening {
                bed = bed.min(d.from - way - self.ready(i) - need - 10);
            }
        }
        // (a short night is made up for the next evening, but nobody goes to bed in the afternoon)
        bed.min((s.up + 1020 + (s.own(3) * 60.0) as T).max(evening - 100))
    }
    pub(super) fn fact(&self, fact: usize, i: usize, h: &Home, t: T) -> f32 {
        let s = &self.souls[i];
        let yes = |b: bool| b as u32 as f32;
        match fact {
            0 => t.rem_euclid(DAY) as f32 / 60.0,
            // (Saturday was a day like others for a long time)
            1 => yes(t.div_euclid(DAY).rem_euclid(7) > if self.year < 1959 { 5 } else { 4 }),
            2 => self.warm(t),
            3 => yes(self.rains(t)),
            4 => { let h = (t.rem_euclid(DAY) as f32 / 60.0 - 12.5).abs(); yes(h > 6.0 + (self.warm(t) - 10.0) * 0.12) }
            5 => s.age as f32,
            6 => yes(s.woman),
            7..=11 => s.mind[fact - 7],
            12 => s.mood(t),
            13 => h.rich,
            14 => yes(s.job.is_some()),
            15 => yes(s.ill.is_some()),
            16 => yes(s.wed != NONE),
            17 => (h.who.len() + h.children.len()) as f32,
            18 => h.children.len() as f32,
            19 => (self.spots[h.spot as usize].here.len() - self.at_home(i) as usize) as f32,
            20..=25 => h.stock[fact - 20],
            26 => h.meals.iter().map(|m| m.left).sum(),
            27 => yes(self.at_home(i)),
            28..=30 => h.stock[fact - 28 + LUNCH],
            31 => self.year as f32,
            32 => t.div_euclid(DAY).rem_euclid(7) as f32,
            NEED.. if fact < SKILL => s.need[fact - NEED],
            _ => s.skill[(fact - SKILL).min(8)],
        }
    }
    // the day's warmth in degrees and whether it rains, until the game says what its sky is like
    pub fn warm(&self, t: T) -> f32 {
        let (day, hour) = (t.div_euclid(DAY), t.rem_euclid(DAY) as f32 / 60.0);
        let year = ((day.rem_euclid(365) - 20) as f32 / 365.0 * std::f32::consts::TAU).cos();
        10.0 - 9.5 * year + 6.0 * (unit(hash(day as u32 ^ self.seed as u32)) - 0.5) - 3.5 * ((hour - 3.0) / 24.0 * std::f32::consts::TAU).cos()
    }
    pub fn rains(&self, t: T) -> bool {
        unit(hash((t.div_euclid(360)) as u32 ^ self.seed as u32 ^ 0x4a11)) < 0.2
    }
    fn times(&self, l: &[Times], i: usize, h: &Home, t: T) -> f32 {
        l.iter().map(|m| m.at(self.fact(m.fact, i, h, t))).product()
    }
    pub(super) fn chance(&self, w: &Wrong, i: usize, t: T, skill: Option<usize>) -> f32 {
        w.p * skill.map_or(1.0, |k| 1.6 - 1.4 * self.souls[i].skill[k]) * self.times(&w.more, i, self.home(i), t)
    }

    // The best there is to do right now
    pub fn choose(&self, i: usize, t: T) -> Step {
        let c = cards();
        let (s, h) = (&self.souls[i], self.home(i));
        let here = s.here;
        let home = h.spot;
        let there = here == home;
        let work = self.due(i, t);
        // (whoever has been woken long before the night is over lies down again)
        let clock = t.rem_euclid(DAY);
        let early = clock < 540 && s.need[SLEEP] < if clock < 300 { 0.88 } else { 0.75 } && t - s.up < 100 && work.is_none_or(|d| d.from - t > 180);
        let bed = if early { t - 120 } else { self.bedtime(i, t) };
        // on the way to work already, or in the break of it
        let away = work.map_or(0.0, |d| self.way(i, here, d.spot));
        let shift = work.filter(|d| d.from - t < 200 + away as T);
        let half = |x: f32| ((x / 30.0) as usize) % 48;
        let minute = t.rem_euclid(DAY) as f32;
        let week = t.div_euclid(DAY).rem_euclid(7) as usize;
        // ---- how each need will stand at the next chance to see to it
        let mut falls = [0.0f32; N];
        let to_bed = (bed - t) as f32;
        for k in 0..N {
            let mut wait = 45.0;
            if let Some(d) = shift {
                let left = (d.from - t) as f32 - away;
                let till = (d.till - t) as f32;
                match k {
                    // (at the end of the first part there is a break)
                    FOOD => wait = if left < 130.0 { till } else { wait },
                    WASH | COMFORT if d.first && left < 130.0 => wait = till + 240.0,
                    TOILET => wait += 30.0,
                    _ => {}
                }
            }
            if to_bed < 70.0 {
                match k { TOILET => wait += 150.0, FOOD => wait += 60.0, WASH => wait += 200.0, _ => {} }
            }
            falls[k] = FALLS[k] * wait * self.pace(i, k);
        }
        let now: [f32; N] = std::array::from_fn(|k| pain(s.need[k] - falls[k]) * self.counts(i, k));
        // what a crown is worth to them: a day's pay is 24
        let (mood, crown) = (s.mood(t), 0.06 * self.dear / (0.2 + 1.6 * h.rich * h.rich));
        let turn = h.turn(s.nth);
        let care = (0.75 + 0.35 * s.mind[2]) * turn;
        let alone_with = there && h.children.iter().any(|k| k.small() && !k.away(t)) && self.spots[home as usize].here.iter().all(|j| *j as usize == i || self.asleep(*j as usize));
        let meals = h.meal(t);
        let cooking = h.cooks != NOBODY && h.cooks != i as u32;
        let place = |spot: u32| {
            let way = self.way(i, here, spot);
            let back = if spot == home { 0.0 } else if there { way } else { (self.way(i, spot, home) - self.way(i, here, home)).max(-way) };
            Where { spot, way, back, leave: work.map_or(f32::MAX, |d| (d.from - t) as f32 - self.way(i, spot, d.spot)) - way, half: half(way + minute) }
        };

        // ---- the most it could be worth in an hour. Quick, and never too little: most of what there is to do needs no closer look
        let pains: [f32; M] = std::array::from_fn(|k| h.pain(k, h.stock[k]) * care);
        // how far they are from content, how much the first bit of it helps, and how much less every further one
        let far: [f32; N] = std::array::from_fn(|k| (1.0 - s.need[k] + falls[k]).clamp(0.0, 1.3));
        let steep: [f32; N] = std::array::from_fn(|k| (1.8 * far[k] + 5.0 * (far[k] - 0.6).max(0.0)) * self.counts(i, k));
        let less: [f32; N] = std::array::from_fn(|k| 0.9 * self.counts(i, k));
        let sleepy = early || s.need[SLEEP] < 0.8 && (to_bed <= 20.0 || s.need[SLEEP] < if s.ill.is_some() { 0.6 } else { 0.12 });
        let broken = h.things.iter().any(|q| q.broken && q.used.is_empty());
        // (luck of its own for every offer)
        let seed = hash(s.key ^ t as u32);
        let dice = |o: usize, k: u32| unit(hash(seed ^ (o as u32) << 2 ^ k));
        let since = |o: usize| { let x = &c.quick[o]; if x.often > 0.0 { (t - if x.once { h.last[o] } else { s.to[o].last }) as f32 * x.often } else { 1.0 } };
        let due_for = |urge: f32, o: usize, due: f32| urge * ((due - 0.75) * 2.0).clamp(0.0, 1.5) * (1.0 + 0.6 * s.to[o].taste);
        let habit = |o: usize, way: f32| {
            let [at, much] = s.to[o].habit;
            if much <= 40 {
                return 0.0;
            }
            let off = ((minute + way) / 6.0 - at as f32).abs();
            0.16 * (much as f32 / 255.0) * (1.0 - 0.3 * s.mind[3]) * (1.0 - off.min(240.0 - off) / 12.0).max(0.0)
        };
        // everybody has their own pace, and takes longer one day than another
        let whole = |o: usize| { let x = &c.quick[o]; x.takes.0 + (x.takes.1 - x.takes.0) * (s.to[o].pace + 0.4 * dice(o, 0)) };
        // (nobody likes the third helping)
        let hungry = (1.8 * far[FOOD]).min(1.0);
        let others = if meals.is_some() || h.cooks != NOBODY { 0.0 } else {
            h.who.iter().filter(|j| **j != i as u32 && self.souls[**j as usize].here == home).map(|j| (0.8 - self.souls[*j as usize].need[FOOD]).max(0.0)).sum::<f32>() + h.children.iter().filter(|k| !k.away(t)).map(|k| (0.8 - k.need[0]).max(0.0)).sum::<f32>()
        };
        let lacks = |o: usize, k: usize| { let x = &c.offers[o]; h.tap & 1 << k == 0 && (x.home[k] < 0.0 && h.stock[k] + 0.01 < -x.home[k] || x.all[k] && h.stock[k] < 0.5) };
        let busy = h.things.iter().any(|q| !q.used.is_empty());
        let most = |o: usize, thing: u16, to: &Where| -> f32 {
            let (x, own) = (&c.quick[o], &s.to[o]);
            let hour = x.hours[to.half];
            if hour == 0 || !(x.age.0..=x.age.1).contains(&(s.age as f32)) {
                return f32::MIN;
            }
            let due = since(o);
            if due < 0.35 || bits(x.short).any(|k| lacks(o, k)) {
                return f32::MIN;
            }
            let (mins, way) = (whole(o), to.way + to.back + 5.0);
            if mins > to.leave && x.does != As::Sleep && (x.whole || to.leave < 6.0 || to.leave < x.takes.0 * 0.4) && (to.way > 0.0 || mins - to.leave.max(0.0) > 0.3 * mins + 2.0) {
                return f32::MIN;
            }
            if x.tends {
                let (x, q) = (&c.offers[o], &h.things[thing as usize]);
                let kid = &h.children[q.child as usize];
                let can = !self.at_it(i, o) && q.used.is_empty() && kid.wants(&x.tends, kid.age > 0 && minute > 1020.0) && (x.ages.0..=x.ages.1).contains(&(kid.age as f32)) && !kid.away(t) && (!kid.asleep(t) || x.tends[1] > 0.0 || x.tends[0] > 0.0 && kid.age == 0 && kid.need[0] < 0.3);
                return if can { f32::MAX } else { f32::MIN };
            }
            let mut v = match x.does {
                As::Plain | As::Idle => 0.0,
                As::Sleep => return if sleepy { f32::MAX } else { f32::MIN },
                As::Mend => return if broken { f32::MAX } else { f32::MIN },
                As::Eat if meals.is_some() => 0.72 * steep[FOOD] + 0.14 * steep[FUN],
                As::Cook if h.cooks == NOBODY && h.stock[GROCERIES] >= 1.0 => if meals.is_some() { 0.05 * steep[FOOD] } else { 0.66 * steep[FOOD] + others.min(1.5) * 0.35 * turn },
                // (one of them is enough)
                As::Shop if !h.who.iter().any(|j| *j != i as u32 && { let q = &self.souls[*j as usize]; q.doing.step.offer as usize == o || q.plan.last().is_some_and(|p| p.offer as usize == o) }) => 1.6 * (0.6 + 0.4 * turn) * (h.pain(GROCERIES, h.stock[GROCERIES]) - h.pain(GROCERIES, h.stock[GROCERIES] + h.bags())) + if h.stock[GROCERIES] < 1.0 { 0.4 * steep[FOOD] } else { 0.0 },
                _ => return f32::MIN,
            };
            let fresh = 1.0 / (1.0 + 2.0 * s.fed(o, t));
            let mut gives = x.gives;
            gives[FUN] *= fresh;
            // (what it takes from them counts in full only if it is not cut short)
            let least = if to.leave > mins + 30.0 { -9.0 } else { 0.0 };
            for k in 0..N {
                let g = if gives[k] < far[k] { gives[k] } else { far[k] };
                let g = if g < least { least } else { g };
                let g = if far[k] - g > 1.3 { 0.0 } else { g };
                gives[k] = g * (steep[k] - less[k] * g);
            }
            let half: [f32; 4] = std::array::from_fn(|k| gives[k] + gives[k + 4]);
            v += half[0] + half[1] + half[2] + half[3] + bits(x.stocks).map(|k| pains[k]).sum::<f32>() + due_for(x.urge, o, due) + habit(o, to.way);
            if x.join > 0 && busy && thing != TOWN {
                v += 0.15 * (1.0 + s.mind[1]);
            }
            // (without the time for all of it the first part could be the best)
            let least = if mins <= to.leave { mins } else { x.takes.0.min(to.leave.max(6.0)) };
            if thing == TOWN && mins <= to.leave {
                v -= x.costs * crown;
            }
            let joy = x.joy * if x.food { hungry } else { 1.0 } * (1.0 + 0.9 * own.taste) * fresh * (1.0 + 0.3 * mood) * if thing == TOWN { 1.0 } else { 1.2 };
            let times = x.most * own.whom * hour as f32 * 0.25 * (0.8 + 0.4 * dice(o, 1)) * if x.does == As::Cook { turn.max(1.0) } else { 1.0 };
            ((v * times - START).max(0.0) / (least + way) + joy * times * mins / (mins + way)) * 60.0
        };
        // ---- and what it is worth
        let weigh = |o: usize, thing: u16, to: &Where, more: f32| -> Option<Weighed> {
            let x = &c.offers[o];
            let mut fits = x.hours[to.half] as f32 * 0.25;
            let (spot, way) = (to.spot, to.way);
            let own = spot == home;
            let due = since(o);
            // ---- whether there is what it takes
            let mut thing = thing;
            let (mut wait, mut with) = (0.0f32, None);
            let mut good = 0.5;
            if (spot != home || x.outside) && alone_with && (!x.kids || h.children.iter().any(|k| k.small() && k.asleep(t))) {
                return None;
            }
            if x.does == As::Mend {
                // what is missed most first
                let missed = |k: usize| c.all[h.things[k].card as usize].missed;
                thing = (0..h.things.len()).rev().filter(|k| h.things[*k].broken && h.things[*k].used.is_empty()).max_by(|a, b| missed(*a).total_cmp(&missed(*b)))? as u16;
            } else if thing != TOWN {
                let card = h.things[thing as usize].card;
                let whose = x.does == As::Sleep || c.all[card as usize].each == Each::Child;
                if x.does == As::Sleep {
                    thing = s.bed;
                }
                // a free one of its kind, or one where others can join in, or one that will be free soon
                let mut best = (f32::MAX, thing);
                for (k, q) in h.things.iter().enumerate().skip(thing as usize).take_while(|q| q.1.card == card) {
                    let room = &h.rooms[q.room as usize];
                    let shut = room.shut != NOBODY && room.shut != i as u32;
                    let full = q.used.len() > x.join as usize;
                    let busy = if q.broken { f32::MAX } else if q.until > t { (q.until - t) as f32 } else if whose && !shut { 0.0 } else if shut || full {
                        let by = if shut { room.shut } else { q.used[0] };
                        (self.souls[by as usize].doing.till - t).max(1) as f32
                    } else { 0.0 };
                    if busy < best.0 || busy == best.0 && q.good > h.things[best.1 as usize].good {
                        best = (busy, k as u16);
                    }
                    if whose {
                        break;
                    }
                }
                // (nobody queues for anything but the bathroom)
                if best.0 > if x.shuts { 25.0 } else { 2.0 } {
                    return None;
                }
                (wait, thing) = best;
                let q = &h.things[thing as usize];
                good = q.good;
                if wait == 0.0 && !q.used.is_empty() && !whose && x.join > 0 {
                    // together only what they are doing there
                    let other = &self.souls[q.used[0] as usize].doing.step;
                    if other.offer as usize == o { with = Some(q.used[0]) }
                }
            }
            // ---- how long
            let whole = whole(o);
            // (what is cooked wants to be eaten too)
            let leave = to.leave - wait - if x.does == As::Cook { 20.0 } else { 0.0 };
            let mut mins = whole;
            let mut late = 0.0;
            if mins > leave {
                if x.whole || leave < 6.0 || leave < x.takes.0 * 0.4 { late = mins - leave.max(0.0) } else { mins = leave }
            }
            if if x.does == As::Sleep { leave < 90.0 } else { late > 0.0 && (way > 0.0 || late > 0.3 * whole + 2.0) } {
                return None;
            }
            let part = mins / whole;
            let mut time = mins + way + to.back + wait * 1.3 + 5.0;
            // (nobody goes to the cinema starving)
            if x.whole && mins > 40.0 && [FOOD, TOILET].iter().any(|k| s.need[*k] < 0.1 + FALLS[*k] * (mins + way)) {
                return None;
            }
            // ---- what it is worth
            let mut v = 0.0f32;
            let mut why = (0.0f32, Why::Nothing);
            let mut add = |much: f32, w: Why| {
                v += much;
                if much > why.0 { why = (much, w) }
            };
            let mut gives = x.gives;
            match x.does {
                As::Sleep => {
                    // (not by the hour: the night is long)
                    time = 60.0 + way;
                    add(0.45 + (-to_bed).max(0.0) / 60.0 * (0.7 + 0.4 * s.mind[2]), Why::Bed);
                    gives[SLEEP] = 1.0;
                }
                As::Eat => {
                    let m = meals?;
                    gives[FOOD] = 0.72;
                    gives[FUN] += (h.fresh(m, t) - 0.45) * 0.25;
                }
                As::Cook => {
                    // for the sake of the meal: theirs, and that of whoever is hungry too
                    gives[FOOD] = if meals.is_some() { 0.05 } else { 0.66 };
                    time += 15.0;
                    if meals.is_none() {
                        add(others.min(1.5) * 0.35 * turn, Why::Called(NONE));
                    }
                    fits *= turn;
                }
                As::Mend => add(c.all[h.things[thing as usize].card as usize].missed * if x.skill.is_some() { 0.8 + 1.2 * (s.skill[1] - 0.3) } else { 1.0 }, Why::Home(M as u8)),
                As::Shop => {
                    let more = h.bags();
                    // (with nothing in the house the first bite is on the way back)
                    if h.stock[GROCERIES] < 1.0 && meals.is_none() {
                        gives[FOOD] = 0.4;
                    }
                    add((h.pain(GROCERIES, h.stock[GROCERIES]) - h.pain(GROCERIES, h.stock[GROCERIES] + more)) * (0.6 + 0.4 * turn) * if c.card(o).shut[(week + 1) % 7] { 1.6 } else { 1.0 }, Why::Home(GROCERIES as u8));
                }
                _ => {}
            }
            if cooking && gives[FOOD] > 0.0 && s.need[FOOD] > 0.2 {
                gives[FOOD] *= 0.2;
                fits *= if gives[FOOD] > 0.1 { 0.3 } else { 1.0 };
            }
            // (the same again is only half the fun)
            let fresh = 1.0 / (1.0 + 2.0 * s.fed(o, t));
            for k in bits(if x.does == As::Plain { x.needs } else { u8::MAX } as u16) {
                if gives[k] != 0.0 {
                    let g = gives[k] * part * if k == FUN { fresh } else { 1.0 } * if k == COMFORT || k == SLEEP { 0.75 + 0.5 * good } else { 1.0 };
                    let better = now[k] - pain((s.need[k] + g).min(1.0) - falls[k]) * self.counts(i, k);
                    add(better, if s.need[k] > 0.6 && k != FUN { Why::Before(k as u8) } else { Why::Need(k as u8) });
                }
            }
            for k in bits(x.stocks) {
                let after = if x.all[k] { 0.0 } else { (h.stock[k] + x.home[k] * part).max(0.0) };
                let better = h.pain(k, h.stock[k]) - h.pain(k, after);
                if k != GROCERIES || better < 0.0 {
                    add(better * care, Why::Home(k as u8));
                }
            }
            if x.every > 0.0 {
                add(due_for(x.urge, o, due), Why::Due);
            }
            if x.tends != [0.0; 4] {
                let nth = h.things.get(thing as usize)?.child;
                let kid = &h.children[nth as usize];
                for k in 0..4 {
                    if x.tends[k] > 0.0 {
                        // (supper before they go to bed)
                        let night = k == 0 && (0.0..2.5).contains(&(kid.night().0 - minute / 60.0));
                        let n = (kid.need[k] - if night { 0.3 } else { 0.05 }).max(0.0);
                        add((pain(n) - pain((n + x.tends[k] * part).min(1.0))) * [1.5, 1.0, 0.6, 0.8][k] * (0.6 + 0.4 * turn) * (1.0 + 0.25 * s.mind[1]), Why::Child(nth));
                    }
                }
            }
            if x.joy != 0.0 {
                let fresh = if x.joy < 0.0 { 1.0 } else if c.quick[o].food { fresh * hungry } else { fresh };
                add(x.joy * (1.0 + 0.9 * s.to[o].taste * x.joy.signum()) * fresh * (1.0 + 0.3 * mood) * (0.8 + 0.4 * good) * mins / 60.0, Why::Joy);
            }
            add(habit(o, way), Why::Habit);
            if let Some(j) = with {
                add(0.10 * (1.0 + s.mind[1]) * mins.min(90.0) / 60.0, Why::With(j));
            }
            add(-x.costs * part * crown, Why::Nothing);
            // (what goes on into the night, with work in the morning)
            let night = mins + way + to.back + 20.0 - to_bed;
            if night > 0.0 && to_bed > 0.0 && mins > 60.0 {
                add(-night / 60.0 * if work.is_some_and(|d| d.from - bed < 720) { 0.3 + 0.1 * s.mind[2] } else { 0.08 }, Why::Nothing);
            }
            if s.ill.is_some() && (x.strain > 0.1 || !own) {
                add(-1.0, Why::Nothing);
            }
            add(-x.strain * mins / 60.0 * 0.25 * (1.4 - s.need[SLEEP] - 0.4 * s.need[COMFORT]).max(0.0), Why::Nothing);
            v *= more * s.to[o].whom;
            if v > 0.0 {
                v *= fits;
            }
            let luck = 0.8 + 0.4 * dice(o, 1);
            Some(Weighed { score: (v * luck - START - late * 0.02) / time * 60.0, mins, why: why.1, thing })
        };
        // ---- everything there is, here and in town
        let mut all: Vec<(u16, u16, u8)> = Vec::with_capacity(h.offers.len() + self.town.len());
        let mut at_most: Vec<f32> = Vec::with_capacity(h.offers.len() + self.town.len());
        let mut to = Vec::with_capacity(24);
        to.push(place(home));
        for (o, thing) in &h.offers {
            all.push((*o, *thing, 0));
            at_most.push(most(*o as usize, *thing, &to[0]));
        }
        let mut last = u16::MAX;
        for (o, card) in &self.town {
            let k = &c.all[*card as usize];
            let spot = if k.anywhere { here } else if k.own { if s.job.as_ref().is_some_and(|j| j.1 == here) { here } else { continue } } else { h.near[*card as usize] };
            if spot == NONE || k.shut[week] {
                continue;
            }
            if last != *card {
                last = *card;
                to.push(place(spot));
            }
            all.push((*o, TOWN, to.len() as u8 - 1));
            at_most.push(most(*o as usize, TOWN, &to[to.len() - 1]));
        }
        let mut best: Option<(Weighed, usize, u32)> = None;
        // the most promising first, and then whatever could still be better: first without what the card says it depends on, then with it, then closely
        let first = (0..all.len()).fold(0, |a: usize, b| if at_most[b] > at_most[a] { b } else { a });
        for k in std::iter::once(first).chain(0..all.len()) {
            let m = std::mem::replace(&mut at_most[k], f32::MIN);
            if m <= best.map_or(f32::MIN, |b| b.0.score) {
                continue;
            }
            let (o, thing, at) = all[k];
            let more = self.times(&c.offers[o as usize].more, i, h, t);
            let m = if m < f32::MAX { m * more / c.quick[o as usize].most } else { m };
            if m <= best.map_or(f32::MIN, |b| b.0.score) {
                continue;
            }
            if let Some(w) = weigh(o as usize, thing, &to[at as usize], more) {
                // (whoever weighs more than they could is a mistake in `most`)
                assert!(!cfg!(test) || w.score <= m + 0.001, "{}: {} but at most {m}", c.offers[o as usize].id, w.score);
                if best.is_none_or(|b| w.score > b.0.score) { best = Some((w, o as usize, to[at as usize].spot)) }
            }
        }
        let (w, o, spot) = best.unwrap_or((Weighed { score: 0.0, mins: 10.0, why: Why::Nothing, thing: TOWN }, c.idle, here));
        let leave = to.iter().find(|x| x.spot == spot).map_or(f32::MAX, |x| x.leave);
        self.step(i, o, w.thing, spot, w.mins, w.why, t, leave - 20.0)
    }
    // Whether somebody else at home does for the children what they are about to do: one makes them supper. Playing with them is another thing
    pub(super) fn at_it(&self, i: usize, o: usize) -> bool {
        let x = &cards().offers[o];
        x.kids && x.tends[..3].iter().any(|n| *n > 0.0) && self.home(i).who.iter().any(|j| *j != i as u32 && self.souls[*j as usize].doing.step.offer as usize == o)
    }
    // which kind of it, and what follows from that. `left`: so many minutes there are for something that cannot be broken off
    pub(super) fn step(&self, i: usize, o: usize, thing: u16, spot: u32, mins: f32, why: Why, t: T, left: f32) -> Step {
        let (x, s) = (&cards().offers[o], &self.souls[i]);
        let mut step = Step { offer: o as u16, thing, spot, what: 0, mins, done: 0.0, why };
        if !x.what.is_empty() {
            let mut d = self.dice(0x3a7, i, t);
            let like = |k: usize| unit(hash(s.key ^ hash((o * 64 + k) as u32))) * 0.7;
            let rich = self.home(i).rich;
            let short = x.what.iter().filter(|w| (w.years.0..=w.years.1).contains(&(self.year as f32))).map(|w| w.takes).fold(f32::MAX, f32::min);
            let fits = |k: &usize| !x.whole || x.what[*k].takes <= short || mins * x.what[*k].takes * 1.1 <= left;
            let best = (0..x.what.len()).filter(|k| (x.what[*k].years.0..=x.what[*k].years.1).contains(&(self.year as f32))).filter(fits).max_by(|a, b| {
                let v = |k: usize, r: f32| like(k) + r + x.what[k].good * 0.3 - (x.what[k].hard - x.skill.map_or(1.0, |n| s.skill[n])).max(0.0) * 2.0 - (x.what[k].groceries - 1.0) * (0.8 - rich) - if s.to[o].which == k as u8 { 0.8 } else { 0.0 };
                v(*a, unit(hash(t as u32 ^ hash(*a as u32) ^ s.key)) * 1.1).total_cmp(&v(*b, unit(hash(t as u32 ^ hash(*b as u32) ^ s.key)) * 1.1))
            }).unwrap();
            step.what = best as u8;
            step.mins = mins * x.what[best].takes * (0.9 + 0.2 * d.f());
        }
        step
    }
    // how much a need matters to them
    fn counts(&self, i: usize, k: usize) -> f32 {
        let m = &self.souls[i].mind;
        COUNTS[k] * match k { WASH => 1.0 + 0.3 * m[2], COMPANY => 1.0 + 0.5 * m[1], QUIET => 1.0 - 0.5 * m[1], FUN => 1.0 - 0.25 * m[2], _ => 1.0 }
    }
    // how fast it falls
    pub(super) fn pace(&self, i: usize, k: usize) -> f32 {
        let s = &self.souls[i];
        match k { FOOD => 0.85 + 0.3 * s.own(10), TOILET => 0.8 + 0.3 * s.own(11) + if s.age > 60 { 0.25 } else { 0.0 }, COMPANY => 1.0 + 0.5 * s.mind[1], FUN => 1.0 + 0.2 * s.mind[3], _ => 1.0 }
    }
}
pub const PORTION: f32 = 0.45; // crowns, of what one eats at a meal
