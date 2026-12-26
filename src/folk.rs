// The people of the towns, as they live today. Everybody in people.bin has a home and most have work; from that each of them gets a plan for the
// day: up, wash, eat, off to work, shopping, the inn, a visit, bed. Where somebody is follows from the hour alone, so nobody has to be simulated
// to be in the right place. Only those the player could meet get a body (npc.rs), walk (paths.rs), sit and lie down (settle.rs) and talk.
//   - a thread of its own chooses where they go, finds the way there and makes the bodies
//   - a day lasts an hour; the sun goes with it
//   - nobody under eighteen has a body
use crate::creator::settle::Settle;
use crate::doings::Dress;
use crate::doings::{self, Part, GROUND};
use crate::yards::works;
use crate::creator::{Looks, Scene, Stock};
use crate::human::motion::Carriage;
use crate::houses::{way_of, Use, HOME};
use crate::npc::{Npc, NpcManager, MAX_NPCS};
use crate::paths::{self, Step};
use crate::studio::Studio;
use crate::downtown::{self, flat as lot};
use crate::{inside, things, towns, world};
use glam::{DVec2, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use worldsim::people::book::Book;
use worldsim::people::trades::*;

pub const HOUR: f32 = 150.0; // seconds
pub const PACE: f32 = 1.3; // metres a second, about
const ROUND: f32 = 1.22; // ways are longer than straight ahead
pub const MOST: usize = 34; // bodies
const SEEN: f32 = 78.0; // from so far they have one, outside
const GONE: f32 = 100.0;
const ROOMS: f32 = 13.0; // the same for people in a house, from its walls
pub const ADULT: i32 = 18;
const SHAFT: f32 = 1.7; // metres from the middle of a cart to whoever pulls it
const STANDS_BY: f32 = 35.0; // seconds
const TURNS: f32 = 0.5; // radians: less than this the head turns alone, more they step round

// ---------------------------------------------------------------- the day
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Do { Sleep, Wash, Cook, Eat, Rest, Work, Buy, Drink, Visit, Garden, Stroll, Wed, Mourn, Haul, Away }
impl Do {
    pub fn outside(self) -> bool {
        matches!(self, Do::Garden | Do::Stroll | Do::Wed | Do::Mourn | Do::Haul | Do::Away)
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Deed {
    pub what: Do,
    pub house: u32, // a place in Towns::solids: where, or near which. From FLAT on: a building of the city (downtown.rs), in which
    // nobody is seen. From GROUND on: one of those of doings.rs, under the sky
}
impl Deed {
    pub fn outside(self) -> bool {
        self.what.outside() || self.house >= GROUND
    }
    // behind a door of the city, where there are no rooms
    pub fn shut(self) -> bool {
        !self.what.outside() && lot(self.house).is_some()
    }
}
pub struct Dweller {
    pub who: u32,
    pub home: u32,
    pub job: Option<(u32, u8)>, // which building, which trade
    pub woman: bool,
    pub age: i32,
    pub wealth: f32, // of the household, 0 poor .. 1 rich: it shows in their clothes
    pub part: Option<Arc<Part>>, // what is out of the ordinary for them today
    kin: u32,
    rank: u32, // which of those at home
    seed: u32,
    day: i32,
    plan: Vec<(f32, Deed)>, // from that hour on
}
pub struct Town {
    pub place: u32,
    pub all: Vec<Dweller>,
    #[cfg(test)]
    shops: Vec<u32>,
    rows: HashMap<u32, u32>, // the homes, numbered; and which one everybody in `all` has
    row: Vec<u32>,
    close: HashMap<u32, [Option<u32>; 2]>, // the shop and the inn nearest to each home, if they are not too far
    #[cfg(test)]
    inns: Vec<u32>,
    homes: HashMap<u32, u32>, // person -> building, for visits
    hauls: Vec<doings::Haul>, // who moves house today
}
struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = worldsim::grid::hash(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    fn one<T: Copy>(&mut self, l: &[T]) -> Option<T> {
        l.get((self.next() * l.len() as f32) as usize).copied()
    }
}
// from when to when they work. day: 0 Monday .. 6 Sunday
fn hours(trade: usize, shift: u32, day: i32) -> Option<(f32, f32)> {
    Some(match trade {
        BAKER => (4.6, 13.0),
        FARM | HERDS => if day == 6 { (6.6, 10.0) } else { (6.2, 16.8) },
        HOSPITAL => [(6.0, 14.0), (14.0, 22.0), (22.0, 6.0)][shift as usize % 3],
        INN => [(9.5, 17.5), (15.0, 23.4)][shift as usize % 2],
        _ if day == 6 => return None,
        SHOP | CHEMIST => if day == 5 { (7.8, 13.0) } else { [(7.7, 17.0), (9.0, 18.3)][shift as usize % 2] },
        TEACHER => if day == 5 { return None } else { (7.6, 15.0) },
        OFFICE | HALL | DOCTOR => if day == 5 { return None } else { (8.2, 16.8) },
        _ => if day == 5 { (6.9, 12.5) } else { (6.9, 16.3) },
    })
}
// when a shop shuts
fn shuts(s: &towns::Solid, week: i32) -> f32 {
    if week == 5 || s.inner.is_some_and(|i| i.trade as usize == BAKER) { 12.6 } else { 17.0 }
}
pub fn walk(t: &towns::Towns, a: u32, b: u32) -> f32 {
    if a == b { 0.0 } else { towns::off(lies(t, a), lies(t, b)).length() * ROUND / PACE / HOUR }
}
pub fn lies(t: &towns::Towns, k: u32) -> DVec2 {
    if let Some(n) = lot(k) {
        return downtown::get().and_then(|c| c.door(n)).map_or(DVec2::ZERO, |d| d.0);
    }
    match t.solids.get(k as usize) { Some(s) => s.at, None => doings::ground(k).map_or(DVec2::ZERO, |g| g.at) }
}
// near: which of these is the closest to a building
fn nearest(t: &towns::Towns, l: &[u32], to: u32) -> Option<u32> {
    l.iter().copied().min_by(|a, b| walk(t, *a, to).total_cmp(&walk(t, *b, to)))
}
impl Town {
    fn new(b: &Book, place: u32) -> Option<Town> {
        let t = towns::get()?;
        let (homes, firms) = numbers();
        // (who has no house of their own has a flat in the city, or works in one of its buildings)
        let [flats, offices] = downtown::get().map_or(Default::default(), |c| c.flats());
        let mut all: Vec<Dweller> = vec![];
        for h in b.houses(place).iter().filter(|h| b.house(**h).to > b.today) {
            let Some(home) = homes.get(h).or_else(|| flats.get(h)).copied() else { continue };
            let mut l: Vec<u32> = b.lives(*h).iter().copied().filter(|p| b.alive(*p) && b.home(*p) == *h && b.age(*p, b.today) >= ADULT).collect();
            l.sort_by_key(|p| b.born(*p));
            let wealth = crate::build::of_home(b, *h, 0.0).wealth;
            for (rank, p) in l.into_iter().enumerate() {
                let job = b.works_at(p, b.today - 1).and_then(|f| Some((*firms.get(&f).or_else(|| offices.get(&f))?, b.trade(f) as u8)));
                all.push(Dweller { who: p, home, job, woman: b.is_woman(p), age: b.age(p, b.today), wealth, part: None, kin: b.family_of(p), rank: rank as u32, seed: worldsim::grid::hash(p ^ 0x7ea1), day: i32::MIN, plan: vec![] });
            }
        }
        let of = |kinds: &[usize]| -> Vec<u32> { b.businesses(place).iter().filter(|f| b.shop(**f).to > b.today && kinds.contains(&b.trade(**f))).filter_map(|f| firms.get(f).copied()).collect() };
        let homes = all.iter().map(|d| (d.who, d.home)).collect();
        let (shops, inns) = (of(&[SHOP, BAKER]), of(&[INN]));
        let mut close = HashMap::new();
        for d in &all {
            close.entry(d.home).or_insert_with(|| [&shops, &inns].map(|l| nearest(t, l, d.home).filter(|k| walk(t, *k, d.home) < 1.2)));
        }
        // who has something out of the ordinary to do, and who comes from elsewhere for it
        if let Some(day) = doings::of(b) {
            all.iter_mut().for_each(|d| d.part = day.part(place, d.who));
            for p in day.strangers(place) {
                let Some((part, edge)) = day.part(place, *p).and_then(|q| Some((q.clone(), q.away?))) else { continue };
                let home = part.home.unwrap_or(edge);
                let wealth = if (b.home(*p) as usize) < b.homes { crate::build::of_home(b, b.home(*p), 0.0).wealth } else { 0.4 };
                all.push(Dweller { who: *p, home, job: None, woman: b.is_woman(*p), age: b.age(*p, b.today), wealth, part: Some(part), kin: b.family_of(*p), rank: 0, seed: worldsim::grid::hash(p ^ 0x7ea1), day: i32::MIN, plan: vec![] });
            }
        }
        let hauls = doings::of(b).map_or(vec![], |d| d.hauls.iter().filter(|h| h.places.contains(&place)).cloned().collect());
        let mut rows = HashMap::new();
        let row = all.iter().map(|d| { let n = rows.len() as u32; *rows.entry(d.home).or_insert(n) }).collect();
        Some(Town {
            hauls, place, all, homes, rows, row, close,
            #[cfg(test)]
            shops,
            #[cfg(test)]
            inns,
        })
    }
    // everybody's day at once, on some threads: ten thousand people in a city are two seconds for one
    fn plans(&mut self, b: &Book, day: i32) {
        let n = std::thread::available_parallelism().map_or(4, |n| n.get() / 2).clamp(1, 6);
        let each = self.all.len().div_ceil(n).max(1);
        let me = &*self;
        let l: Vec<_> = std::thread::scope(|s| {
            let on: Vec<_> = (0..me.all.len()).step_by(each).map(|from| s.spawn(move || (from..(from + each).min(me.all.len())).map(|i| me.plan(b, i, day)).collect::<Vec<_>>())).collect();
            on.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
        });
        if l.len() == self.all.len() {
            self.all.iter_mut().zip(l).for_each(|(d, p)| (d.plan, d.day) = (p, day));
        }
    }
    // their day: an ordinary one, and over it what is out of the ordinary
    fn plan(&self, b: &Book, i: usize, day: i32) -> Vec<(f32, Deed)> {
        let (Some(t), d) = (towns::get(), &self.all[i]) else { return vec![] };
        let l = if d.home < GROUND { self.ordinary(b, i, day) } else { vec![] };
        let mut l = match &d.part {
            Some(p) => with_part(t, d, l, p, day.rem_euclid(7)),
            None => l,
        };
        // (who comes to the shop from somewhere else than they thought in the morning, and too late for it, goes home)
        for i in 1..l.len() {
            if l[i].1.what == Do::Buy && t.solids.get(l[i].1.house as usize).is_some_and(|s| l[i].0 + walk(t, l[i - 1].1.house, l[i].1.house) >= shuts(s, day.rem_euclid(7))) {
                l[i].1 = Deed { what: Do::Rest, house: d.home };
            }
        }
        l
    }
    fn ordinary(&self, b: &Book, i: usize, day: i32) -> Vec<(f32, Deed)> {
        let (Some(t), d) = (towns::get(), &self.all[i]) else { return vec![] };
        let mut r = Dice(d.seed ^ (day as u32).wrapping_mul(0x85eb_ca77));
        let mut habit = Dice(d.seed ^ 0x33);
        let friends = std::cell::OnceCell::new();
        // (nobody has a garden before a flat)
        let home = |what| Deed { what: if what == Do::Garden && (lot(d.home).is_some() || t.flat(d.home).is_some()) { Do::Stroll } else { what }, house: d.home };
        let week = day.rem_euclid(7);
        let work = d.job.and_then(|(k, trade)| Some((k, trade, hours(trade as usize, d.seed >> 9, week)?)));
        let mut l: Vec<(f32, Deed)> = vec![(0.0, home(Do::Sleep))];
        // what they do when nothing has to be done
        let [shop, inn] = self.close.get(&d.home).copied().unwrap_or_default();
        // nobody sets out for a door that is shut by then: the baker's at one, the shops in the late afternoon, on Saturday at one too. Nor for one
        // that is not open yet: the baker is up before everybody, the shops are not
        let baker = shop.is_some_and(|k| t.solids[k as usize].inner.is_some_and(|i| i.trade as usize == BAKER));
        let (opens, shuts) = if shop.is_none() { (0.0, 0.0) } else { (if baker { 0.0 } else { 7.8 }, if week == 5 || baker { 12.6 } else { 17.0 }) };
        let free = |l: &mut Vec<(f32, Deed)>, r: &mut Dice, from: f32, to: f32| {
            let mut h = from;
            while h < to - 0.3 {
                let (late, cold) = (h >= 19.0, h < 6.5);
                let k = r.next();
                let (deed, long) = if late {
                    if k < 0.24 && inn.is_some() { (Deed { what: Do::Drink, house: inn.unwrap() }, r.of(1.2, 2.6)) }
                    else if k < 0.36 { (self.visit(&friends, b, t, d, r).unwrap_or(home(Do::Rest)), r.of(1.0, 2.2)) }
                    else if k < 0.44 && h < 20.5 { (home(Do::Stroll), r.of(0.5, 1.0)) }
                    else { (home(Do::Rest), r.of(0.8, 2.0)) }
                } else if week >= 5 && k > 0.62 {
                    if k < 0.75 { (self.visit(&friends, b, t, d, r).unwrap_or(home(Do::Rest)), r.of(0.7, 1.8)) } else { (home(Do::Rest), r.of(0.7, 2.0)) }
                } else if k < 0.24 && !cold && (opens..shuts).contains(&(h + shop.map_or(0.0, |s| walk(t, l.last().unwrap().1.house, s)))) && week != 6 { (Deed { what: Do::Buy, house: shop.unwrap() }, r.of(0.25, 0.6)) }
                else if k < 0.42 && !cold { (home(Do::Garden), r.of(0.6, 1.6)) }
                else if k < 0.60 && !cold { (home(Do::Stroll), r.of(0.6, 1.4)) }
                else if k < 0.80 && !cold { (self.visit(&friends, b, t, d, r).unwrap_or(home(Do::Garden)), r.of(0.7, 1.6)) }
                else { (home(Do::Rest), r.of(0.4, 1.2)) };
                let there = walk(t, d.home, deed.house);
                l.push((h, deed));
                h += (long + there).min(to - h);
                if there > 0.05 && h < to - 0.2 && r.next() < 0.6 {
                    l.push((h, home(Do::Rest)));
                    h += there + r.of(0.2, 0.6);
                }
            }
        };
        let bed = habit.of(21.6, 23.3) + r.of(-0.25, 0.25);
        match work {
            // through the night
            Some((k, _, (a, e))) if a > e => {
                let way = walk(t, d.home, k).min(1.5);
                l[0] = (0.0, Deed { what: Do::Work, house: k });
                l.push((e, home(Do::Eat)));
                l.push((e + way + 0.5, home(Do::Sleep)));
                l.push((14.2 + r.of(0.0, 0.8), home(Do::Wash)));
                l.push((15.2, home(Do::Eat)));
                free(&mut l, &mut r, 15.8, a - way - 0.1);
                l.push((a - way, Deed { what: Do::Work, house: k }));
            }
            Some((k, trade, (a, e))) => {
                let way = walk(t, d.home, k).min(1.6);
                let set = a - way + r.of(-0.12, 0.10);
                let up = set - habit.of(0.9, 1.5);
                l.push((up.max(0.3), home(Do::Wash)));
                l.push((up.max(0.3) + 0.25, home(if d.rank == 0 { Do::Cook } else { Do::Eat })));
                l.push((up.max(0.3) + 0.55, home(Do::Eat)));
                l.push((set, Deed { what: Do::Work, house: k }));
                let noon = r.of(11.8, 12.6);
                if a < noon - 1.0 && e > noon + 1.5 && trade as usize != INN {
                    l.push((noon, if way < 0.3 { home(Do::Eat) } else { Deed { what: Do::Eat, house: k } }));
                    l.push((noon + 0.6, Deed { what: Do::Work, house: k }));
                }
                let end = e + r.of(-0.05, 0.25);
                let mut h = end;
                if (opens..shuts).contains(&(end + shop.map_or(0.0, |s| walk(t, k, s)))) && r.next() < 0.3 && week != 6 {
                    l.push((h, Deed { what: Do::Buy, house: shop.unwrap() }));
                    h += walk(t, k, shop.unwrap()) + r.of(0.3, 0.5);
                }
                if h < 15.5 {
                    l.push((h, home(Do::Rest)));
                    let from = h + way + 0.5;
                    free(&mut l, &mut r, from, 17.6);
                    h = 17.6;
                }
                if h < 21.0 {
                    l.push((h, home(if d.rank < 2 { Do::Cook } else { Do::Rest })));
                    h += way + 0.7;
                    l.push((h, home(Do::Eat)));
                    free(&mut l, &mut r, h + 0.6, bed - 0.3);
                }
                l.push((bed.max(h + 0.3) - 0.2, home(Do::Wash)));
                l.push((bed.max(h + 0.3), home(Do::Sleep)));
            }
            None => {
                let up = habit.of(6.2, 8.4) + r.of(-0.2, 0.3);
                l.push((up, home(Do::Wash)));
                l.push((up + 0.25, home(Do::Cook)));
                l.push((up + 0.6, home(Do::Eat)));
                let noon = r.of(11.6, 12.4);
                free(&mut l, &mut r, up + 1.1, noon - 0.5);
                l.push((noon - 0.45, home(Do::Cook)));
                l.push((noon + 0.1, home(Do::Eat)));
                if d.age > 62 && r.next() < 0.7 {
                    l.push((noon + 0.7, home(if r.next() < 0.5 { Do::Sleep } else { Do::Rest })));
                    free(&mut l, &mut r, noon + 1.9, 17.6);
                } else {
                    free(&mut l, &mut r, noon + 0.7, 17.6);
                }
                l.push((17.6, home(if d.rank < 2 { Do::Cook } else { Do::Rest })));
                l.push((18.3, home(Do::Eat)));
                free(&mut l, &mut r, 18.9, bed - 0.3);
                l.push((bed - 0.2, home(Do::Wash)));
                l.push((bed, home(Do::Sleep)));
            }
        }
        l.retain(|x| x.0 < 24.0);
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        l
    }
    fn visit(&self, friends: &std::cell::OnceCell<Vec<u32>>, b: &Book, t: &towns::Towns, d: &Dweller, r: &mut Dice) -> Option<Deed> {
        // (whom they like is asked once for the day)
        let l = friends.get_or_init(|| b.bonds(d.who).into_iter().filter(|x| x.like > 0.0).filter_map(|x| self.homes.get(&x.who).copied()).filter(|h| *h != d.home && walk(t, *h, d.home) < 1.0).collect());
        Some(Deed { what: Do::Visit, house: r.one(l)? })
    }
}
fn with_part(t: &towns::Towns, d: &Dweller, mut l: Vec<(f32, Deed)>, p: &Part, week: i32) -> Vec<(f32, Deed)> {
    // the same work somewhere else
    if let Some((at, to)) = p.swap {
        for x in l.iter_mut().filter(|x| x.1.house == at && matches!(x.1.what, Do::Work | Do::Eat)) {
            x.1.house = to;
        }
    }
    if let Some(to) = p.spare.filter(|_| week != 6) {
        for x in l.iter_mut().filter(|x| (7.0..18.5).contains(&x.0) && matches!(x.1.what, Do::Garden | Do::Stroll | Do::Buy)) {
            x.1 = Deed { what: Do::Work, house: to };
        }
    }
    let Some(first) = p.deeds.first() else { return l };
    // ---- up to then, in the middle, and afterwards
    let gone = p.away.map(|house| Deed { what: Do::Away, house });
    let from = gone.map_or(d.home, |g| g.house);
    let set = first.0 - if first.1 { walk(t, from, first.2.house) } else { 0.0 };
    let mut o: Vec<(f32, Deed)> = match gone {
        Some(g) => vec![(0.0, g)],
        None => {
            // (they get ready at home, unless it is so early that they get up for it)
            let ready = (set - 0.7).max(0.1);
            let mut o: Vec<(f32, Deed)> = l.iter().copied().filter(|x| x.0 < ready).collect();
            o.push((ready, Deed { what: if p.dress == Dress::Own { Do::Eat } else { Do::Wash }, house: d.home }));
            o
        }
    };
    let mut at = from;
    for (h, by, deed) in &p.deeds {
        let h = (h - if *by { walk(t, at, deed.house) } else { 0.0 }).max(o.last().map_or(0.0, |x| x.0 + 0.02));
        o.push((h, *deed));
        at = deed.house;
    }
    if p.till < 24.0 {
        match (gone, p.home) {
            (Some(g), None) => o.push((p.till, g)),
            // (a house that is not finished: they go in at its door, and are not seen again today)
            (_, Some(home)) if home >= GROUND => o.push((p.till, Deed { what: Do::Away, house: home })),
            (_, home) => {
                let home = home.unwrap_or(d.home);
                let moved = |x: Deed| if x.house == d.home { Deed { house: home, ..x } } else { x };
                let now = l.iter().rposition(|x| x.0 <= p.till);
                o.push((p.till, now.map_or(Deed { what: Do::Rest, house: home }, |i| moved(l[i].1))));
                o.extend(l.iter().filter(|x| x.0 > p.till).map(|x| (x.0, moved(x.1))));
            }
        }
    }
    o
}
// where in its list a home and a business stands: by their numbers in the book
pub fn numbers() -> &'static (HashMap<u32, u32>, HashMap<u32, u32>) {
    static ALL: OnceLock<(HashMap<u32, u32>, HashMap<u32, u32>)> = OnceLock::new();
    ALL.get_or_init(|| {
        let (mut h, mut f) = (HashMap::new(), HashMap::new());
        for s in towns::get().iter().flat_map(|t| &t.solids) {
            if let Some(i) = s.inner {
                if i.trade == HOME { h.insert(i.seed, s.k); } else { f.insert(i.seed ^ towns::FIRM, s.k); }
            }
        }
        (h, f)
    })
}
pub struct Now {
    pub i: usize,
    pub deed: Deed,
    pub from: Deed, // what they did before
    pub part: f32,  // how much of the way there is behind them, 1: they are there
    pub at: DVec2,
}
impl Now {
    // out of the place, and not to be seen
    pub fn gone(&self) -> bool {
        (self.deed.what == Do::Away || self.deed.shut()) && self.part >= 1.0
    }
}
impl Dweller {
    pub fn dress(&self) -> Dress {
        self.part.as_ref().map_or(Dress::Own, |p| p.dress)
    }
    // what they do at an hour of the day, and where on the way they are
    pub fn now(&self, hour: f32) -> Option<Now> {
        let t = towns::get()?;
        let i = self.plan.iter().rposition(|p| p.0 <= hour)?;
        let deed = self.plan[i].1;
        let from = if i > 0 { self.plan[i - 1].1 } else { deed };
        let way = walk(t, from.house, deed.house);
        let part = if way < 0.004 { 1.0 } else { ((hour - self.plan[i].0) / way).min(1.0) };
        let (a, b) = (lies(t, from.house), lies(t, deed.house));
        Some(Now { i, deed, from, part, at: a + (towns::off(a, b) * part).as_dvec2() })
    }
}

// ---------------------------------------------------------------- where in a house one can do what
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort { Bed, Seat, Cook, Wash, Work, Goods, Stand }
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub sort: Sort,
    pub storey: u8,
    pub stand: Vec2, // where they stand for it, as the house counts
    pub face: Vec2,
    pub seat: Option<(Vec2, f32, Vec2, bool, (Vec2, Vec2))>, // where the hips are, how high it is, which way, lying, the edge of the bed
    soft: bool,
    table: bool,
    desk: bool,
    room: Use,
}
pub fn spots(k: u32) -> Option<Arc<Vec<Spot>>> {
    static ALL: OnceLock<Mutex<HashMap<u32, Arc<Vec<Spot>>>>> = OnceLock::new();
    let all = ALL.get_or_init(Default::default);
    if let Some(s) = all.lock().unwrap().get(&k) {
        return Some(s.clone());
    }
    let m = inside::make(k)?;
    let models = things::all();
    let id = |p: &crate::houses::Put| models[p.what as usize].id.as_str();
    let mut o = vec![];
    for p in &m.plan.puts {
        let model = &models[p.what as usize];
        let Some(grid) = paths::floor(k, p.storey as usize) else { continue };
        let (at, f) = (Vec2::new(p.at.x, p.at.z), way_of(p.turn));
        let side = f.perp();
        let turn = Quat::from_rotation_y(std::f32::consts::PI - p.turn as f32 * std::f32::consts::FRAC_PI_2);
        let room = m.plan.rooms.get(p.room as usize).map_or(Use::Passage, |r| r.what);
        let put = Spot { sort: Sort::Stand, storey: p.storey, stand: at, face: -f, seat: None, soft: false, table: false, desk: false, room };
        // the first of some places where one can stand
        let stand = |l: &[Vec2], off: f32| l.iter().filter_map(|q| grid.nearest(*q, off)).next();
        let high = model.slots.first().map_or(0.45, |s| s.y);
        match id(p) {
            "bed_single" | "hospital_bed" | "bed_double" => {
                let two = id(p) == "bed_double";
                for s in if two { vec![-1.0f32, 1.0] } else { vec![1.0] } {
                    let mid = at + side * (s * if two { 0.35 } else { 0.0 });
                    for w in [s, -s] {
                        let edge = at + side * (w * (model.size.x * 0.5 - 0.17)) + f * 0.12;
                        if let Some(q) = stand(&[at + side * (w * (model.size.x * 0.5 + 0.34)) + f * 0.12], 0.42) {
                            o.push(Spot { sort: Sort::Bed, stand: q, face: side * w, seat: Some((mid + f * 0.06, high - 0.02, f, true, (edge, side * w))), ..put });
                            break;
                        }
                    }
                }
            }
            n @ ("chair" | "stool" | "armchair" | "sofa" | "bench" | "church_bench") => {
                let back = if matches!(n, "stool" | "bench") { 0.0 } else { -0.06 };
                let near = |what: &[&str]| m.plan.puts.iter().any(|q| q.storey == p.storey && what.contains(&id(q)) && { let d = Vec2::new(q.at.x, q.at.z) - at; d.length() < 1.15 && d.dot(f) > 0.1 });
                let (table, desk) = (near(&["table"]), near(&["desk", "school_desk", "workbench"]));
                for s in &model.slots {
                    let q = turn * Vec3::new(s.x, 0.0, 0.0);
                    let hip = at + Vec2::new(q.x, q.z) + f * back;
                    if let Some(st) = stand(&[hip + f * 0.5, hip + side * 0.55 + f * 0.1, hip - side * 0.55 + f * 0.1, hip + f * 0.75, hip - f * 0.6], 0.32) {
                        o.push(Spot { sort: Sort::Seat, stand: st, face: f, seat: Some((hip, s.y - 0.02, f, false, (hip, f))), soft: matches!(n, "armchair" | "sofa"), table, desk, ..put });
                    }
                }
            }
            n => {
                let sort = match n {
                    "stove" | "sink" | "kitchen_counter" => Sort::Cook,
                    "washstand" | "bath_tub" | "medicine_cabinet" => Sort::Wash,
                    "desk" | "workbench" | "anvil" | "counter" | "school_desk" => Sort::Work,
                    "shelf" | "shop_shelf" | "bookcase" | "cupboard" | "crate_box" | "barrel" | "drawers" | "wardrobe" | "hay_bale" | "fridge" => Sort::Goods,
                    _ => continue,
                };
                // whoever serves stands behind the counter
                let w = if n == "counter" { -1.0 } else { 1.0 };
                let far = model.size.z * 0.5 + 0.36;
                if let Some(q) = stand(&[at + f * (w * far), at + f * (w * (far + 0.2))], 0.45) {
                    let d = at - q;
                    let look = if d.dot(f).abs() > d.dot(side).abs() { f * d.dot(f).signum() } else { side * d.dot(side).signum() };
                    o.push(Spot { sort, stand: q, face: look, ..put });
                }
            }
        }
    }
    // (one cooks on an open fire as well)
    for (storey, room, at, turn) in &m.plan.hearths {
        let f = way_of(*turn);
        if let Some(q) = paths::floor(k, *storey as usize).and_then(|g| g.nearest(*at + f * 0.45, 0.45)) {
            let room = m.plan.rooms.get(*room as usize).map_or(Use::Kitchen, |r| r.what);
            o.push(Spot { sort: Sort::Cook, storey: *storey, stand: q, face: -f, seat: None, soft: false, table: false, desk: false, room });
        }
    }
    for r in &m.plan.rooms {
        let Some(grid) = paths::floor(k, r.storey as usize) else { continue };
        for (x, y) in [(0.5, 0.5), (0.25, 0.3), (0.75, 0.7), (0.3, 0.75), (0.7, 0.25)] {
            let q = r.lo + (r.hi - r.lo) * Vec2::new(x, y);
            if let Some(q) = grid.nearest(q, 0.6) {
                let face = if r.what == Use::Passage { Vec2::X } else { ((r.lo + r.hi) * 0.5 - q).try_normalize().unwrap_or(-Vec2::Y) };
                o.push(Spot { sort: Sort::Stand, storey: r.storey, stand: q, face, seat: None, soft: false, table: false, desk: false, room: r.what });
            }
        }
    }
    let o = Arc::new(o);
    all.lock().unwrap().insert(k, o.clone());
    Some(o)
}
// how well a spot suits them
fn suits(what: Do, s: &Spot, trade: Option<u8>) -> f32 {
    let private = matches!(s.room, Use::Bed | Use::Bath);
    let low = if s.storey == 0 { 0.0 } else { -4.0 };
    match (what, s.sort) {
        (Do::Sleep, Sort::Bed) => 20.0,
        (Do::Sleep, Sort::Seat) if s.soft => 6.0,
        (Do::Wash, Sort::Wash) => 12.0,
        (Do::Wash, Sort::Cook) => 3.0,
        (Do::Cook, Sort::Cook) => 12.0,
        (Do::Eat, Sort::Seat) => if s.table { 12.0 } else { 6.0 },
        (Do::Rest, Sort::Seat) => if s.soft { 11.0 } else { 7.0 },
        (Do::Rest, Sort::Goods) if s.room == Use::Living => 4.0,
        (Do::Work, Sort::Seat) if s.desk => if matches!(trade.map(|t| t as usize), Some(OFFICE | HALL | TEACHER | DOCTOR | ENGINES)) { 12.0 } else { 8.0 },
        (Do::Work, Sort::Work) => 11.0,
        (Do::Work, Sort::Cook) if matches!(trade.map(|t| t as usize), Some(INN | BAKER)) => 11.0,
        (Do::Work, Sort::Goods) => 7.5,
        (Do::Work, Sort::Stand) if !private => 5.0,
        (Do::Buy, Sort::Goods) => 11.0 + low,
        (Do::Buy, Sort::Stand) if !private => 7.0 + low,
        (Do::Drink, Sort::Seat) => 11.0 + low + if s.table { 1.0 } else { 0.0 },
        (Do::Drink, Sort::Stand) if !private => 5.0 + low,
        (Do::Visit, Sort::Seat) => 11.0 + low,
        (Do::Visit, Sort::Stand) if !private => 6.0 + low,
        (_, Sort::Stand) if !private => 1.0,
        _ => -1.0,
    }
}

// which of the places in a house that are free. Whoever goes to sleep has a bed of their own: counted among all beds of the house, taken or not
fn choose(l: &[Spot], taken: impl Fn(usize) -> bool, what: Do, trade: Option<u8>, rank: u32, r: &mut Dice) -> Option<usize> {
    let mut beds = 0;
    let mine = l.iter().map(|s| s.sort == Sort::Bed && { beds += 1; what == Do::Sleep && beds - 1 == rank });
    l.iter().zip(mine).enumerate().filter(|(i, _)| !taken(*i)).map(|(i, (s, mine))| {
        (i, suits(what, s, trade) + if mine { 9.0 } else { 0.0 } + r.next() * 4.0)
    }).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

// ---------------------------------------------------------------- the thread that finds places and ways, and makes bodies
#[derive(Clone, Copy, Debug)]
pub enum From {
    Here { house: Option<(u32, usize, Vec2)>, at: DVec2 },
    Doing(Deed), // somebody without a body
}
struct Errand {
    who: u32,
    home: u32,
    seed: u32,
    rank: u32,
    trade: Option<u8>,
    wealth: f32,
    dress: Dress,
    from: From,
    deed: Deed,
    turn: u32,   // the how manieth place for the same deed
    part: f32,   // how much of the way is behind them
    make: Option<Looks>,
}
#[derive(Clone, Debug)]
pub struct Goal {
    pub way: f32,
    pub seat: Option<Settle>,
    pub stay: f32, // seconds until they go somewhere else for the same deed
    pub sort: Option<Sort>, // what stands there; none: under the sky
}
struct Arrival {
    who: u32,
    turn: u32,
    deed: Deed,
    route: Vec<Step>,
    goal: Goal,
    part: f32,
    body: Option<Box<Scene>>,
    dress: Dress,
}
enum Ask { Book(Arc<Book>), Town(u32, i32), Way(Box<Errand>) } // Town: with everybody's plan for that day. Book: another day has come, from now on this one counts
enum Told { Town(Box<Town>), Way(Box<Arrival>), Lost(u32) }
type Taken = Arc<Mutex<HashMap<(u32, u16), u32>>>;

fn yaw(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}
// somewhere under the sky round a house
fn garden(k: u32, r: &mut Dice, far: (f32, f32)) -> Option<DVec2> {
    let t = towns::get()?;
    let s = &t.solids[k as usize];
    (0..24).find_map(|_| {
        let a = r.of(0.0, std::f32::consts::TAU);
        let d = Vec2::from_angle(a);
        let edge = (s.half.x / d.x.abs().max(1e-3)).min(s.half.y / d.y.abs().max(1e-3));
        let p = s.at + s.turn(d * (edge + r.of(far.0, far.1))).as_dvec2();
        dry(t, p).then_some(p)
    })
}
fn dry(t: &towns::Towns, p: DVec2) -> bool {
    let (h, water) = world::land_abs(p.x, p.y);
    h > water + 0.3 && !t.at(p).any(|s| !s.deck && s.mine(p).abs().cmplt(s.half + 0.8).all())
}
struct Errands {
    stock: Stock,
    taken: Taken,
}
impl Errands {
    fn run(&mut self, e: Errand) -> Option<Arrival> {
        let who = e.who;
        let a = self.find(e);
        if a.is_none() {
            // the place that was kept for them is free for others
            self.taken.lock().unwrap().retain(|_, w| *w != who);
        }
        a
    }
    fn find(&mut self, e: Errand) -> Option<Arrival> {
        let t = towns::get()?;
        let mut r = Dice(e.seed ^ e.turn.wrapping_mul(0x51ed_270b) ^ (e.deed.what as u32) << 7 ^ e.deed.house);
        self.taken.lock().unwrap().retain(|_, w| *w != e.who);
        // ---- where to
        let open = e.deed.what == Do::Work && t.flat(e.deed.house).is_none() && matches!(e.trade.map(|t| t as usize), Some(FARM | HERDS | WOODS | QUARRY | BUILDER | BOATS | CARTER)) && e.turn % 3 != 2;
        let mut goal = Goal { way: r.of(-3.1, 3.1), seat: None, stay: f32::MAX, sort: None };
        let mut to: Option<(u32, usize, Vec2)> = None;
        let mut end: Option<DVec2> = None;
        let there = doings::ground(e.deed.house);
        if let Some(g) = &there {
            let (p, way, stay) = g.stand(e.who, e.turn);
            end = Some(p);
            (goal.way, goal.stay) = (way, stay);
        } else if e.deed.shut() {
            let (p, out) = downtown::get()?.door(lot(e.deed.house)?)?;
            (end, goal.way) = (Some(p), yaw(-out));
        } else if e.deed.what.outside() || open {
            end = match e.deed.what {
                Do::Stroll => {
                    let s = lies(t, e.deed.house);
                    let mut l: Vec<DVec2> = t.ways().flat_map(|w| [w.0, w.1]).filter(|p| (20.0..170.0).contains(&towns::off(s, *p).length()) && dry(t, *p)).collect();
                    l.extend(downtown::get().map_or(vec![], |c| c.pavements(s, 20.0, 170.0)));
                    r.one(&l)
                }
                Do::Garden => garden(e.deed.house, &mut r, (1.4, 6.0)),
                _ => garden(e.deed.house, &mut r, (1.5, 15.0)),
            };
            goal.stay = if e.deed.what == Do::Stroll { r.of(3.0, 14.0) } else { r.of(9.0, 32.0) };
        }
        if end.is_none() {
            let l = spots(e.deed.house)?;
            let mut taken = self.taken.lock().unwrap();
            let best = choose(&l, |i| taken.contains_key(&(e.deed.house, i as u16)), e.deed.what, e.trade, e.rank, &mut r)?;
            taken.insert((e.deed.house, best as u16), e.who);
            let (s, h) = (&l[best], &t.solids[e.deed.house as usize]);
            let abs = |q: Vec2| h.at + h.turn(q).as_dvec2();
            to = Some((e.deed.house, s.storey as usize, s.stand));
            goal.way = yaw(h.turn(s.face));
            goal.sort = Some(s.sort);
            goal.seat = s.seat.map(|(at, high, way, lie, edge)| Settle { at: abs(at), high, way: yaw(h.turn(way)), lie, edge: (abs(edge.0), yaw(h.turn(edge.1))), k: 0.0 });
            goal.stay = match e.deed.what {
                Do::Work if s.seat.is_some() => r.of(70.0, 200.0),
                Do::Work => r.of(22.0, 70.0),
                Do::Buy => r.of(8.0, 22.0),
                Do::Cook => r.of(18.0, 45.0),
                _ => f32::MAX,
            };
        }
        // ---- from where
        let door = paths::way_out;
        let (from, at) = match e.from {
            From::Here { house, at } => (house, at),
            From::Doing(d) if d.house >= GROUND => (None, doings::ground(d.house)?.stand(e.who, 0).0),
            From::Doing(d) if lot(d.house).is_some() => (None, door(d.house)?.2),
            // they were in the first room, or before the house
            From::Doing(d) if !d.outside() || d.house == e.deed.house => {
                let (i, ..) = door(d.house)?;
                (Some((d.house, 0, i)), DVec2::ZERO)
            }
            From::Doing(d) => (None, door(d.house)?.2),
        };
        let mut route: Vec<Step> = vec![];
        let rooms = |route: &mut Vec<Step>, k: u32, a: (usize, Vec2), b: (usize, Vec2)| -> Option<()> {
            let s = &t.solids[k as usize];
            route.extend(paths::indoors(k, a, b)?.into_iter().map(|(st, p)| paths::world_of(s, st, p)));
            Some(())
        };
        match (from, to) {
            (Some(a), Some(b)) if a.0 == b.0 => rooms(&mut route, a.0, (a.1, a.2), (b.1, b.2))?,
            _ => {
                let mut start = at;
                if let Some((k, st, p)) = from {
                    let (i, down, o) = door(k)?;
                    rooms(&mut route, k, (st, p), (0, i))?;
                    route.extend(down);
                    start = o;
                }
                let stop = match (to, end) { (Some((k, ..)), _) => door(k)?.2, (_, Some(p)) => p, _ => return None };
                route.extend(paths::outside(start, stop, e.seed)?.into_iter().map(|at| Step { at, y: None }));
                if let Some((k, st, p)) = to {
                    let (i, down, _) = door(k)?;
                    route.extend(down.into_iter().rev());
                    rooms(&mut route, k, (0, i), (st, p))?;
                }
            }
        }
        let body = e.make.map(|l| {
            let mut s = Box::new(Scene::from_stock(&self.stock, e.seed, Some(l)));
            // what is slow about them is done here, so that it does not hold up the picture
            crate::studio::read_ahead(s.skin_file());
            s.ready_for_hero();
            s
        });
        Some(Arrival { who: e.who, turn: e.turn, deed: e.deed, route, goal, part: e.part, body, dress: e.dress })
    }
}

// ---------------------------------------------------------------- how they go and stand
// Nobody was recorded as an old woman or a tired smith. The one recorded walk is made many: how fast and how long the steps are, the back, the
// head and the arms
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    pub pace: f32, // of the recorded walk, at most 1: the steps get shorter and slower
    pub carry: Carriage,
}
impl Manner {
    // with something heavy in the right hand: slower, that arm hangs, the back leans the other way
    pub fn burdened(mut self) -> Manner {
        self.pace = (self.pace * 0.9).max(0.55);
        self.carry.load = 1.0;
        self
    }
}
impl Default for Manner {
    fn default() -> Manner {
        Manner { pace: 1.0, carry: Carriage::default() }
    }
}
// trades whose day is felt in the back
fn heavy(trade: usize) -> bool {
    matches!(trade, FARM | HERDS | WOODS | QUARRY | BUILDER | BOATS | CARTER | SMITH | MINE)
}
pub fn manner(seed: u32, day: i32, hour: f32, age: i32, trade: Option<u8>, what: Do, rain: f32, warm: f32) -> Manner {
    let mut own = Dice(seed ^ 0x6a17);
    let mut mood = Dice(seed ^ (day as u32).wrapping_mul(0x2545_f491));
    let old = ((age - 45) as f32 / 40.0).clamp(0.0, 1.0);
    let wet = ((rain - 0.08) / 0.3).clamp(0.0, 1.0);
    let mut pace = 1.0 - 0.38 * old * old.sqrt() - own.of(0.0, 0.08);
    let mut c = Carriage { tempo: own.of(0.94, 1.07) - 0.08 * old, stoop: own.of(-0.02, 0.05) + 0.45 * old * old * own.of(0.6, 1.0), nod: own.of(-0.04, 0.07), swing: own.of(0.75, 1.2) - 0.35 * old, ..Default::default() };
    // a good day or a bad one
    let m = mood.next();
    if m < 0.18 {
        (pace, c.nod, c.swing) = (pace * 0.9, c.nod + 0.14, c.swing * 0.7);
    } else if m > 0.82 {
        (c.tempo, c.nod, c.swing) = (c.tempo * 1.06, c.nod - 0.04, c.swing * 1.15);
    }
    // worn out: somebody of a heavy trade on the way from it, in the afternoon
    if what != Do::Work && hour > 15.0 && trade.is_some_and(|t| heavy(t as usize)) {
        (pace, c.stoop, c.nod, c.swing) = (pace * 0.9, c.stoop + 0.09, c.nod + 0.08, c.swing * 0.8);
    }
    match what {
        Do::Stroll | Do::Garden => pace *= 0.8,
        Do::Mourn => (pace, c.nod, c.swing) = (pace * 0.78, c.nod + 0.2, c.swing * 0.6),
        Do::Haul => (pace, c.stoop) = (pace * 0.85, c.stoop + 0.08),
        Do::Work if hour < 9.0 => c.tempo *= 1.05,
        _ => {}
    }
    // cold: the shoulders in, the arms close, a brisker step. Heat: nobody hurries
    let (cold, hot) = (((4.0 - warm) / 10.0).clamp(0.0, 1.0), ((warm - 21.0) / 8.0).clamp(0.0, 1.0));
    c.tempo *= 1.0 + 0.08 * cold * (1.0 - old) - 0.07 * hot;
    (c.stoop, c.nod, c.swing) = (c.stoop + 0.07 * cold, c.nod + 0.07 * cold + 0.06 * hot, c.swing * (1.0 - 0.35 * cold));
    pace *= 1.0 - 0.14 * hot;
    // rain: the head down and the shoulders in; who can, hurries. Under the freezing point it is snow: careful steps
    if wet > 0.0 {
        if warm > 0.5 {
            c.tempo *= 1.0 + wet * 0.16 * (1.0 - old);
            pace = pace.max(pace + (1.0 - pace) * wet * (1.0 - old));
        } else {
            pace *= 1.0 - 0.16 * wet;
        }
        (c.stoop, c.nod, c.swing) = (c.stoop + 0.10 * wet, c.nod + 0.22 * wet, c.swing * (1.0 - 0.45 * wet));
    }
    (c.tempo, c.stoop) = (c.tempo.clamp(0.85, 1.2), c.stoop.min(0.55));
    Manner { pace: pace.clamp(0.55, 1.0), carry: c }
}

// ---------------------------------------------------------------- a body
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Ask, Walk, Turn, Down, Stay, Up }
pub struct Body {
    pub who: u32,
    pub name: String,
    pub woman: bool,
    pub deed: Deed,
    pub state: State,
    pub house: Option<(u32, usize)>, // where they are, and on which storey
    turn: u32,
    route: Vec<Step>,
    at: usize,
    goal: Goal,
    t: f32,
    asked: bool,
    pub talk: bool,         // with the player
    chat: Option<(u32, f32)>, // with this one, so many seconds more
    group: Group,
    pub manner: Manner,
    weight: (f32, f32),       // on which leg they stand (metres to the left), and seconds until they change
    glance: (f32, f32),       // where they look besides ahead (radians), and seconds until they look elsewhere
    noticed: f32,             // seconds since they last looked up at the player
    since: f32,             // the last chat
    pub say: Option<(String, f32)>,
    greeted: f32,
    emote: f32,
    was: (DVec2, f32),
    stuck: u32,
    halt: f32,              // seconds they still stand, having got no further
    pub push: bool,         // through whatever holds them
    pub trade: Option<u8>,
    dress: Dress,
    laden: bool,            // on the way from the shop, with what they bought
    dead: Option<f64>,      // since then: they lie where they fell
}
fn flat(way: f32) -> Vec3 {
    Vec3::new(way.sin(), 0.0, way.cos())
}
// where somebody stands among those they talk with
#[derive(Clone, Copy, Default)]
struct Group {
    key: u32,        // the same for all who stand together
    spot: Vec2,      // their place in the ring
    middle: Vec2,
    speaker: Vec2,   // where the one stands who has the word; own place: they have it
    speaks: bool,
    arrived: bool,
    walked: f32,     // seconds on the way to the spot
}
const RING: usize = 4; // no more stand together
// a place in a ring of people: `from` where the newcomer comes, `others` where those stand who are there
fn ring_place(middle: Vec2, from: Vec2, others: &[Vec2]) -> Vec2 {
    let r = if others.len() < 2 { 0.55 } else { 0.72 };
    let start = (from - middle).try_normalize().unwrap_or(Vec2::X);
    (0..12).map(|i| {
        // nearest to where they come from first, to one side and the other
        let a = ((i + 1) / 2) as f32 * std::f32::consts::TAU / 12.0 * if i % 2 == 0 { 1.0 } else { -1.0 };
        middle + Vec2::from_angle(a).rotate(start) * r
    }).find(|p| others.iter().all(|o| o.distance(*p) > 0.75)).unwrap_or(middle + start * (r + 0.4))
}
// what hands and back do at what stands there (motion.rs, play_emote: 8 table, 9 and 10 shelf, 12 table, 13 and 14 down to the ground)
fn work_moves(what: Do, sort: Option<Sort>) -> &'static [usize] {
    if !matches!(what, Do::Work | Do::Cook | Do::Wash | Do::Buy | Do::Garden | Do::Haul) {
        return &[];
    }
    match sort {
        None => &[13, 14, 13],
        Some(Sort::Goods) => &[9, 10],
        Some(Sort::Cook | Sort::Wash) => &[8, 12],
        Some(Sort::Work) => &[8, 12, 14],
        _ if what == Do::Buy => &[9, 10],
        _ => &[8, 9],
    }
}
impl Body {
    // one step of somebody on their feet. others: where people stand, itself is one of them
    pub fn drive(&mut self, sc: &mut Scene, dt: f32, player: (Vec2, Vec3), others: &[Vec2], rnd: f32) {
        self.t += dt;
        self.since += dt;
        self.greeted += dt;
        self.emote -= dt;
        self.noticed += dt;
        let fresh = |r: f32, k: f32| (r * k).fract(); // more dice out of the one
        // nobody stands on both legs for long
        self.weight.1 -= dt;
        if self.weight.1 <= 0.0 {
            let side = if self.weight.0 > 0.0 { -1.0 } else { 1.0 };
            self.weight = (if fresh(rnd, 7.3) < 0.2 { 0.0 } else { side * (0.035 + 0.025 * fresh(rnd, 13.7)) }, 4.0 + 6.0 * fresh(rnd, 29.3));
        }
        // and nobody stares ahead: a look to the side, then ahead again for a while
        self.glance.1 -= dt;
        if self.glance.1 <= 0.0 {
            self.glance = if self.glance.0 == 0.0 { ((fresh(rnd, 3.7) - 0.5) * if self.state == State::Walk { 1.1 } else { 2.2 }, 0.8 + 1.8 * fresh(rnd, 11.1)) } else { (0.0, 2.5 + 5.0 * fresh(rnd, 17.9)) };
        }
        if let Some(s) = &mut self.say {
            s.1 -= dt;
            if s.1 <= 0.0 {
                self.say = None;
            }
        }
        let (me, head, way) = (sc.place, sc.world_head(), sc.world_facing());
        let to_player = player.1 - head;
        let turned = |w: f32| { let d = w - way; d.sin().atan2(d.cos()) };
        let ahead = to_player.normalize_or_zero().dot(flat(way));
        // whoever comes near is looked at; from further off now and then, for a moment
        let near = to_player.length() < 3.6 && ahead > 0.1;
        if !near && (3.6..11.0).contains(&to_player.length()) && ahead > 0.25 && self.noticed > 7.0 + 12.0 * fresh(rnd, 5.1) {
            self.noticed = 0.0;
        }
        let meets = near || self.noticed < 1.4 && ahead > 0.0;
        let look = if meets { to_player.normalize_or(Vec3::Z) } else { flat(way + self.glance.0) };
        // how they hold themselves: the weight goes to one leg only while they stand
        let stands = sc.settle.is_none() && (self.talk || self.chat.is_some_and(|_| self.group.arrived) || self.state == State::Stay);
        sc.world_carry(Carriage { shift: if stands { self.weight.0 } else { 0.0 }, ..self.manner.carry });
        let still = |sc: &mut Scene, look: Vec3| sc.set_world_steer(Vec2::ZERO, None, 0, (head - look * 2.5, look));
        let sits = sc.settle.is_some();
        // at work the hand holds what the work is done with
        sc.world_hold(match self.state {
            State::Stay if !sits && !self.talk && self.chat.is_none() => crate::held::choose(self.trade, self.deed.what, self.goal.sort),
            _ if self.laden && !sits => Some(crate::held::Item::Basket),
            _ => None,
        });
        let between = matches!(self.state, State::Down | State::Up);
        // (whoever has just been talked to does not say hello again when it is over)
        if self.talk {
            self.greeted = 0.0;
        }
        if self.talk && !between {
            let look = to_player.normalize_or(Vec3::Z);
            // (they may have been walking: they stop before whoever talks to them, not against them)
            sc.world_room(player.0.distance(me) - 0.9);
            still(sc, look);
            // (a little to the side, the head does it: a body turned that little slides round on its soles)
            let w = to_player.x.atan2(to_player.z);
            if !sits && turned(w).abs() > TURNS {
                sc.world_turn(w);
            } else if !sits && self.emote <= 0.0 && self.say.is_some() {
                let _ = sc.world_emote(4 + (rnd * 4.0) as usize % 4);
                self.emote = 4.0 + rnd * 4.0;
            }
            return;
        }
        if let (Some((_, t)), false) = (&mut self.chat, between) {
            *t -= dt;
            let over = *t <= 0.0;
            let gap = self.group.spot - me;
            // first to their place: an arm's length from each other, not wherever they happened to meet
            self.group.walked += dt;
            self.group.arrived |= gap.length() < 0.3 || self.group.walked > 2.5;
            if !self.group.arrived {
                let dir = gap.normalize_or_zero();
                sc.world_room(gap.length());
                sc.set_world_steer(dir * 0.55, None, 0, (head - Vec3::new(dir.x, 0.0, dir.y) * 2.5, Vec3::new(dir.x, 0.0, dir.y)));
            } else {
                // whoever has the word is looked at; who has it looks round the others
                let to = if self.group.speaks { self.group.middle } else { self.group.speaker } - me;
                let w = if to.length() > 0.1 { to.x.atan2(to.y) } else { self.goal.way };
                let m = self.group.middle - me;
                let body = if m.length() > 0.1 { m.x.atan2(m.y) } else { w };
                still(sc, flat(if self.group.speaks { w + self.glance.0 * 0.4 } else { w }));
                if turned(body).abs() > TURNS {
                    sc.world_turn(body);
                } else if self.emote <= 0.0 {
                    // the one who speaks moves their hands, the others shift and nod
                    let i = (rnd * 4.0) as usize % 4;
                    let _ = sc.world_emote(if self.group.speaks { 4 + i } else { i });
                    self.emote = if self.group.speaks { 2.0 + rnd * 2.0 } else { 7.0 + rnd * 8.0 };
                }
            }
            if over {
                (self.chat, self.state, self.since, self.asked) = (None, State::Ask, 0.0, false);
            }
            return;
        }
        match self.state {
            State::Ask => still(sc, look),
            State::Walk => {
                let place = |s: &Step| world::to_local2(s.at);
                while self.at < self.route.len() {
                    let (p, last) = (place(&self.route[self.at]), self.at + 1 == self.route.len());
                    let d = p - me;
                    let tight = self.route[self.at].y.is_some();
                    let before = if self.at > 0 { place(&self.route[self.at - 1]) } else { me };
                    let past = !last && d.length() < 0.7 && d.dot(p - before) < 0.0;
                    if d.length() < if last { 0.17 } else if tight { 0.26 } else { 0.8 } || past || last && self.t > 0.0 && d.length() < 0.5 && sc.going.length() < 0.1 && self.was.1 > 1.0 {
                        self.at += 1;
                        self.push = false;
                    } else {
                        break;
                    }
                }
                let Some(s) = self.route.get(self.at) else {
                    (self.state, self.t, self.stuck, self.push, self.laden) = (State::Turn, 0.0, 0, false, false);
                    still(sc, look);
                    return;
                };
                // whoever got no further stands a moment: legs that walk on the spot slide
                if self.halt > 0.0 {
                    self.halt -= dt;
                    still(sc, look);
                    self.was.1 = 0.0;
                    return;
                }
                let d = place(s) - me;
                let far = d.length();
                let mut dir = d.normalize_or(Vec2::Y);
                // round each other, to the right, and round the player (not one on another floor)
                let beside = ((player.1.y - head.y).abs() < 1.5).then_some(&player.0);
                for o in others.iter().chain(beside) {
                    let q = *o - me;
                    let l = q.length();
                    if l > 0.05 && l < 1.5 && q.dot(dir) > 0.0 && far > 0.6 {
                        dir += (-q.perp().normalize_or_zero() * 0.55 - q / l * 0.35) * (1.5 - l) * if s.y.is_some() { 0.35 } else { 1.0 };
                    }
                }
                let dir = dir.normalize_or(Vec2::Y);
                let last = self.at + 1 == self.route.len();
                let go = dir * self.manner.pace * if last { (far / 0.7).clamp(0.55, 1.0) } else { 1.0 };
                // eyes on the way, with a look to the side now and then (not on stairs and between furniture)
                let look = if meets { look } else { flat(dir.x.atan2(dir.y) + if s.y.is_none() { self.glance.0 } else { 0.0 }) };
                sc.set_world_steer(go, None, 0, (head - look * 2.5, look));
                // no nearer for a while: they stop and try again, then ask for another way, and only then go through
                let here = world::to_abs2(me);
                if self.was.1 == 0.0 {
                    self.was.0 = here;
                }
                self.was.1 += dt;
                if self.was.1 > 1.2 {
                    if towns::off(self.was.0, here).length() < 0.18 {
                        self.stuck += 1;
                        match self.stuck {
                            1 => self.halt = 0.8 + rnd,
                            2 => (self.state, self.asked) = (State::Ask, false),
                            3 | 4 => self.push = true,
                            _ => (self.state, self.asked, self.push, self.stuck) = (State::Ask, false, false, 2),
                        }
                    } else {
                        self.stuck = self.stuck.saturating_sub(1);
                        self.push &= self.stuck > 0;
                    }
                    self.was.1 = 0.0;
                }
                if self.push {
                    sc.world_press(d.normalize_or_zero() * (1.0 * dt).min(far));
                }
            }
            State::Turn => {
                still(sc, flat(self.goal.way));
                if turned(self.goal.way).abs() >= TURNS {
                    sc.world_turn(self.goal.way);
                }
                if turned(self.goal.way).abs() < TURNS || self.t > 1.8 {
                    if let Some(s) = self.goal.seat {
                        sc.settle = Some(s);
                        self.state = State::Down;
                    } else {
                        self.state = State::Stay;
                    }
                    self.t = 0.0;
                }
            }
            State::Down => {
                still(sc, flat(self.goal.way));
                match &mut sc.settle {
                    Some(s) if s.k < 1.0 => s.k = (s.k + dt / s.takes()).min(1.0),
                    _ => (self.state, self.t) = (State::Stay, 0.0),
                }
            }
            State::Up => {
                still(sc, flat(way));
                match &mut sc.settle {
                    Some(s) if s.k > 0.0 => s.k = (s.k - dt / s.takes()).max(0.0),
                    _ => {
                        sc.settle = None;
                        (self.state, self.asked) = (State::Ask, false);
                    }
                }
            }
            State::Stay => {
                let look = if sits { sc.settle.map_or(look, |s| if s.lie { flat(way) } else if meets { look } else { flat(s.way + self.glance.0 * 0.6) }) } else { look };
                still(sc, look);
                if !sits && self.emote <= 0.0 {
                    // who works uses their hands: at the table, on the shelf, in the drawer, on the ground
                    let i = (rnd * 4.0) as usize % 4;
                    let moves = work_moves(self.deed.what, self.goal.sort);
                    let busy = !moves.is_empty() && rnd < 0.85;
                    let done = sc.world_emote(if busy { moves[(rnd / 0.85 * moves.len() as f32) as usize % moves.len()] } else { i }).is_ok();
                    self.emote = if !done { 0.5 } else if busy { 2.5 + (rnd * 37.0).fract() * 4.0 } else { 8.0 + rnd * 16.0 };
                }
                if self.t > self.goal.stay {
                    self.turn += 1;
                    self.leave(sc);
                }
            }
        }
    }
    // on to something else, once they are on their feet
    fn leave(&mut self, sc: &Scene) {
        self.t = 0.0;
        (self.state, self.asked) = (if sc.settle.is_some() { State::Up } else { State::Ask }, false);
    }
    // they fell and are up again
    pub fn shaken(&mut self) {
        (self.state, self.asked, self.chat) = (State::Ask, false, None);
    }
    pub fn tell(&mut self, t: impl Into<String>, secs: f32) {
        self.say = Some((t.into(), secs));
    }
    // seats and beds are left standing, everything else walking
    pub fn at_rest(&self, sc: &Scene) -> bool {
        sc.settle.is_some()
    }
}

// ---------------------------------------------------------------- all of them
pub struct Folk {
    pub on: bool,
    pub sun: bool, // the sun goes with the hour
    pub clock: f64, // hours since the midnight before the first morning
    pub rain: f32,  // how much it rains, 0..1: they feel it (manner)
    warm: f32,      // degrees where the player is, this day of the year
    pub known: HashMap<u32, f32>, // whom the player has talked to, and what they think of them, -1 to 1
    moods: HashMap<u32, f32>, // the same for those whose name the player does not know
    hurts: HashMap<u32, (f32, f64)>, // whom the player has beaten: how much they had to take, of 1, and when that was
    book: Option<Arc<Book>>,
    pub towns: Vec<Town>,
    ask: Option<mpsc::Sender<Ask>>,
    told: Option<mpsc::Receiver<Told>>,
    taken: Taken,
    waits: HashMap<u32, f32>, // who is to get a body: seconds since that was asked for. Below 0: they are not asked for until it is 0
    asked: Vec<u32>, // towns on their way
    since: f32,
    turn: usize,
    carts: HashMap<u32, works::Cart>, // of those who move house
    stood: (u32, f32), // at whose wedding or burial the player stands, and for how many seconds
    been: Vec<u32>, // and where they have stood long enough
    trouble: f32, // seconds since somebody told them off
    fresh: (f32, DVec2), // seconds since the player came here from far away
}
impl Default for Folk {
    fn default() -> Folk {
        Folk { on: true, sun: true, rain: 0.0, warm: 10.0, clock: 8.2, known: HashMap::new(), moods: HashMap::new(), hurts: HashMap::new(), book: None, towns: vec![], ask: None, told: None, taken: Default::default(), waits: HashMap::new(), asked: vec![], since: 1.0, turn: 0, carts: HashMap::new(), stood: (0, 0.0), been: vec![], trouble: 100.0, fresh: (0.0, DVec2::splat(1.0e9)) }
    }
}
// how high the sun stands at an hour, and where. It never goes far under the horizon: nights are blue, not black
pub fn sun(hour: f32) -> (f32, f32) {
    let x = (hour - 5.6) / 14.4; // up at 5:36, down at 20:00
    if (0.0..=1.0).contains(&x) {
        return (58.0 * (x.powf(1.2) * std::f32::consts::PI).sin(), 180.0 * x); // (low for longer in the morning: long shadows)
    }
    let n = if hour >= 20.0 { hour - 20.0 } else { hour + 4.0 }; // hours since it went down, of 9.6
    let low = (n / 0.8).min((9.6 - n) / 0.8).clamp(0.0, 1.0);
    (-6.0 * low, 180.0 + 180.0 * n / 9.6)
}
// (whoever is seen in two places today, at home and where they are on a visit: where they are now)
fn found(towns: &[Town], who: u32, hour: f32) -> Option<&Dweller> {
    let mut l = towns.iter().filter_map(|t| t.all.iter().find(|d| d.who == who));
    let first = l.next()?;
    let here = |d: &Dweller| d.now(hour).is_none_or(|n| !n.gone());
    if here(first) { Some(first) } else { l.find(|d| here(d)).or(Some(first)) }
}
impl Folk {
    pub fn hour(&self) -> f32 {
        self.clock.rem_euclid(24.0) as f32
    }
    pub fn day(&self) -> i32 {
        self.clock.div_euclid(24.0) as i32
    }
    pub fn time(&self) -> String {
        let h = self.hour();
        format!("{}, {:02}:{:02}", ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"][self.day().rem_euclid(7) as usize], h as u32, (h.fract() * 60.0) as u32)
    }
    #[cfg(test)]
    pub fn with(book: Arc<Book>) -> Folk {
        Folk { book: Some(book), ..Default::default() }
    }
    pub fn book(&self) -> Option<&Arc<Book>> {
        self.book.as_ref()
    }
    pub fn like(&self, who: u32) -> f32 {
        self.known.get(&who).or_else(|| self.moods.get(&who)).copied().unwrap_or(0.0)
    }
    // they have said their name
    pub fn meet_by_name(&mut self, who: u32) {
        let l = self.moods.remove(&who).unwrap_or(0.0);
        self.known.entry(who).or_insert(l);
    }
    pub fn feel(&mut self, who: u32, by: f32) {
        let l = if self.known.contains_key(&who) { &mut self.known } else { &mut self.moods }.entry(who).or_insert(0.0);
        *l = (*l + by).clamp(-1.0, 1.0);
    }
    fn send(&mut self, player: &mut Scene, a: Ask) {
        if self.ask.is_none() {
            let (Some(mut book), stock) = (self.book.clone(), player.stock()) else { return };
            let (tx, rx) = mpsc::channel::<Ask>();
            let (out, back) = mpsc::channel::<Told>();
            let taken = self.taken.clone();
            std::thread::Builder::new().name("folk".into()).spawn(move || {
                let mut w = Errands { stock, taken };
                for a in rx {
                    let r = match a {
                        Ask::Book(b) => { book = b; None }
                        Ask::Town(p, day) => Town::new(&book, p).map(|mut t| {
                            t.plans(&book, day);
                            Told::Town(Box::new(t))
                        }),
                        Ask::Way(e) => { let who = e.who; Some(w.run(*e).map_or(Told::Lost(who), |a| Told::Way(Box::new(a)))) }
                    };
                    if let Some(r) = r {
                        if out.send(r).is_err() {
                            return;
                        }
                    }
                }
            }).ok();
            (self.ask, self.told) = (Some(tx), Some(back));
        }
        if let Some(q) = &self.ask {
            let _ = q.send(a);
        }
    }
    // everybody in the towns near the player, and what they do right now
    pub fn dweller(&self, who: u32) -> Option<&Dweller> {
        found(&self.towns, who, self.hour())
    }
    // every home of the towns that are loaded, and whether somebody is in it and awake: the light in its windows. A home whose people have no
    // plan for today yet is left out. It looks through everybody: call it now and then, not every picture
    pub fn homes_now(&self) -> Vec<(u32, bool)> {
        let (hour, day) = (self.hour(), self.day());
        let mut o = vec![];
        for t in &self.towns {
            let mut lit: Vec<Option<bool>> = vec![None; t.rows.len()];
            // (those who are visiting light the house they are in)
            let mut guests = vec![];
            for (d, row) in t.all.iter().zip(&t.row).filter(|d| d.0.day == day) {
                let on = d.now(hour).filter(|n| n.part >= 1.0 && !n.deed.outside() && n.deed.what != Do::Sleep).map(|n| n.deed.house);
                let own = lit[*row as usize].get_or_insert(false);
                match on {
                    Some(h) if h == d.home => *own = true,
                    Some(h) => guests.push(h),
                    None => (),
                }
            }
            for h in guests {
                if let Some(Some(on)) = t.rows.get(&h).map(|r| &mut lit[*r as usize]) {
                    *on = true;
                }
            }
            o.extend(t.rows.iter().filter_map(|(h, r)| Some((*h, lit[*r as usize]?))));
        }
        o.sort_unstable();
        o
    }
    fn free_spots(&self, who: u32) {
        self.taken.lock().unwrap().retain(|_, w| *w != who);
    }
    // time goes on when nobody is moved: free flight far from the character, or no character at all
    pub fn pass(&mut self, dt: f32) {
        self.clock += dt as f64 / HOUR as f64;
    }
    // once a frame, before the bodies are moved
    pub fn tick(&mut self, npcs: &mut NpcManager, player: &mut Scene, st: &Studio, dt: f32, over: bool) {
        // the hours pass with nobody about too: the sun and the day go by this clock
        self.clock += dt as f64 / HOUR as f64;
        if towns::get().is_none() || !self.on {
            if npcs.npcs.iter().any(|n| n.folk.is_some()) {
                let ids: Vec<u32> = npcs.npcs.iter().filter(|n| n.folk.is_some()).map(|n| n.id).collect();
                ids.into_iter().for_each(|i| npcs.remove(player, st, i));
                self.taken.lock().unwrap().clear();
                self.waits.clear();
            }
            return;
        }
        crate::today::tick(self.day());
        if let Some(b) = towns::people().filter(|b| self.book.as_ref().is_none_or(|o| !Arc::ptr_eq(o, b))) {
            // Another day: the towns that are here are looked up again, and stay as they are until that is done
            let first = self.book.replace(b.clone()).is_none();
            if !first && self.ask.is_some() {
                self.send(player, Ask::Book(b));
                for p in self.towns.iter().map(|t| t.place).collect::<Vec<_>>() {
                    self.send(player, Ask::Town(p, self.day()));
                }
            }
        }
        let Some(book) = self.book.clone() else { return };
        self.trouble += dt;
        while let Some(t) = self.told.as_ref().and_then(|r| r.try_recv().ok()) {
            match t {
                Told::Town(t) => {
                    self.asked.retain(|p| *p != t.place);
                    self.towns.retain(|o| o.place != t.place); // as it was yesterday
                    self.towns.push(*t);
                }
                Told::Lost(who) => {
                    self.waits.insert(who, -45.0); // not again at once
                    for n in npcs.npcs.iter_mut().filter_map(|n| n.folk.as_mut()).filter(|f| f.who == who) {
                        // there is no way there: they stay where they are for a while
                        (n.state, n.t, n.goal.stay, n.goal.seat) = (State::Stay, 0.0, 12.0, None);
                    }
                }
                Told::Way(a) => self.arrive(npcs, player, st, *a),
            }
        }
        // (two players: everybody goes by the nearer one)
        let mut all = vec![Stands::of(player, over)];
        all.extend(npcs.guest.iter().map(|g| Stands::of(&g.scene, g.over)));
        self.carts(npcs, &all);
        self.since += dt;
        if self.since < 0.35 {
            return;
        }
        let long = std::mem::take(&mut self.since);
        let here = world::to_abs2(player.place);
        self.fresh = (if towns::off(self.fresh.1, here).length() > 40.0 { 0.0 } else { self.fresh.0 + long }, here);
        // ---- which towns
        let near = |p: u32| { let l = &book.places[p as usize]; closest(&all, DVec2::new(l.at.0 as f64, l.at.1 as f64)).1 - l.wide };
        self.towns.retain(|t| near(t.place) < 520.0);
        for p in 0..book.places.len() as u32 {
            if book.places[p as usize].to > book.today && near(p) < 300.0 && !self.asked.contains(&p) && !self.towns.iter().any(|t| t.place == p) {
                self.asked.push(p);
                self.send(player, Ask::Town(p, self.day()));
            }
        }
        let (hour, day) = (self.hour(), self.day());
        // ---- plans for the day, some at a time: for whom the thread has not made one (the day has just begun)
        let t0 = std::time::Instant::now();
        for t in &mut self.towns {
            for i in 0..t.all.len() {
                if t.all[i].day != day && t0.elapsed().as_micros() < 1500 {
                    let p = t.plan(&book, i, day);
                    (t.all[i].plan, t.all[i].day) = (p, day);
                }
            }
        }
        // ---- those who have a body
        self.warm = crate::wild::warmth(player.place.x, player.place.y, crate::start_day() + day as f32);
        self.waits.retain(|_, w| {
            let left_alone = *w < 0.0;
            *w += long;
            if left_alone { *w < 0.0 } else { *w < 25.0 }
        });
        let mut errands = vec![];
        let mut gone = vec![];
        let mut told_off = None;
        // (each of them needs the physics as long as they lie there)
        let lie: Vec<(u32, f32)> = npcs.npcs.iter().filter(|n| n.folk.as_ref().is_some_and(|f| f.dead.is_some())).map(|n| (n.id, closest(&all, world::to_abs2(n.scene.place)).1)).collect();
        let too_many = lie.iter().filter(|_| lie.len() > LIE).max_by(|a, b| a.1.total_cmp(&b.1)).map(|l| l.0);
        for n in npcs.npcs.iter_mut() {
            let place = n.scene.place;
            let floor = n.scene.act_ground();
            let down = n.is_ragdoll_busy();
            let Some(f) = n.folk.as_mut() else { continue };
            f.house = inside::at(place, floor).map(|(k, s, _)| (k, s));
            let mut with = all.iter().filter_map(|s| Some((s.over, f.house?, s.house?))).filter(|(_, a, b)| a.0 == b.0).peekable();
            n.hidden = with.peek().is_some() && with.all(|(over, a, b)| over && a.1 > b.1);
            let at = world::to_abs2(place);
            let (whom, far) = closest(&all, at);
            let (eyes, mine) = (all[whom].head, all[whom].house);
            if let Some(since) = f.dead {
                // until they are fetched, and nobody stands by
                if far > 60.0 || Some(n.id) == too_many || self.clock - since > FETCHED && far > 16.0 && !in_sight(eyes, n.scene.world_hips()) {
                    gone.push((n.id, f.who));
                }
                continue;
            }
            let out = match f.house { Some((k, _)) => all.iter().all(|s| { let up = storeys_off(k, s); inside::gap(&towns::get().unwrap().solids[k as usize], s.at) + up > ROOMS + 9.0 && (far > 20.0 || up > ROOMS) }), None => far > GONE };
            let d = found(&self.towns, f.who, hour);
            // (gone down the road, or in other clothes than an hour ago: not before the player's eyes)
            let unseen = far > 30.0 || f.house.is_some_and(|h| mine.is_none_or(|m| m.0 != h.0));
            // (behind a door of the city they are not seen; right before the player they stand at it a moment first)
            let out = out || f.state == State::Stay && (f.deed.what == Do::Away && far > 16.0 || f.deed.shut() && !f.talk && (far > 8.0 || f.t > 2.5)) || unseen && d.is_some_and(|d| d.dress() != f.dress);
            let (Some(d), false) = (d, out) else {
                if !f.talk {
                    gone.push((n.id, f.who));
                    // (they are elsewhere than the plan of their day says, on some stairs or at the far end of a walk. Made again at once, over and over,
                    // they took the turn of everybody else)
                    if !f.deed.shut() {
                        self.waits.insert(f.who, 16.0);
                    }
                }
                continue;
            };
            // awake in their own home, and somebody they do not know stands in it
            if let (Some((k, _)), Some((q, _)), false) = (f.house, mine, down) {
                if k == q && k == d.home && self.trouble > 40.0 && f.deed.what != Do::Sleep && far < 6.0 && self.like(f.who) < 0.25 && !f.talk {
                    told_off = Some((f.who, hour));
                    let night = !(6.0..21.5).contains(&hour);
                    let c = worldsim::grid::hash(f.who ^ self.day() as u32) as usize;
                    f.tell(if night { ["Get out of my house! Now!", "What are you doing in here at this hour?"][c % 2] } else { ["Who let you in?", "This is my home. What do you want?", "Can I help you? This is a private house."][c % 3] }, 5.0);
                }
            }
            f.trade = d.job.map(|j| j.1);
            f.manner = manner(d.seed, day, hour, d.age, f.trade, f.deed.what, self.rain, self.warm);
            if f.laden {
                f.manner = f.manner.burdened();
            }
            if down || f.talk || f.chat.is_some() {
                continue;
            }
            if let Some(now) = d.now(hour) {
                if now.deed != f.deed && f.state != State::Up && f.state != State::Down {
                    f.laden = f.deed.what == Do::Buy && now.deed.what != Do::Buy;
                    (f.deed, f.turn) = (now.deed, now.i as u32 * 16);
                    f.leave(&n.scene);
                }
            }
            if f.state == State::Ask && !f.asked {
                (f.asked, f.t) = (true, 0.0);
                let house = f.house.map(|(k, s)| (k, s, towns::get().unwrap().solids[k as usize].mine(at)));
                errands.push(Errand { who: f.who, home: d.home, seed: d.seed, rank: d.rank, trade: d.job.map(|j| j.1), wealth: d.wealth, from: From::Here { house, at }, deed: f.deed, turn: f.turn, dress: d.dress(), part: 0.0, make: None });
            } else if f.state == State::Ask && f.t > 12.0 {
                f.asked = false;
            }
        }
        if let Some((who, h)) = told_off {
            self.trouble = 0.0;
            self.feel(who, if (6.0..21.5).contains(&h) { -0.04 } else { -0.2 });
        }
        for (id, who) in gone {
            npcs.remove(player, st, id);
            self.free_spots(who);
        }
        self.meet(npcs, player, &book);
        self.stand_by(npcs, player, long);
        // ---- who else would be seen
        let bodies: Vec<(u32, u32, f32)> = npcs.npcs.iter().filter_map(|n| Some((n.folk.as_ref()?.who, n.id, closest(&all, world::to_abs2(n.scene.place)).1))).collect();
        let t = towns::get().unwrap();
        let mut want: Vec<(f32, usize, usize)> = vec![];
        for (a, town) in self.towns.iter().enumerate() {
            for (b, d) in town.all.iter().enumerate() {
                let Some(n) = d.now(hour).filter(|n| !n.gone()) else { continue };
                let far = closest(&all, n.at).1;
                if far > SEEN + 25.0 {
                    continue;
                }
                let inside = n.part >= 1.0 && !n.deed.outside();
                // (in the city homes lie one over the other: whoever is three storeys up is not near)
                let gap = if inside { all.iter().map(|s| inside::gap(&t.solids[n.deed.house as usize], s.at) + storeys_off(n.deed.house, s)).fold(f32::MAX, f32::min) } else { far };
                if gap < if inside { ROOMS } else { SEEN } && !self.waits.contains_key(&d.who) && !bodies.iter().any(|b| b.0 == d.who) && !crate::today::fallen(d.who) {
                    want.push((gap + if inside { 0.0 } else { 4.0 }, a, b));
                }
            }
        }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        let busy = self.waits.values().filter(|w| (0.0..6.0).contains(*w)).count();
        for (far, a, b) in want.into_iter().take(4usize.saturating_sub(busy)) {
            if bodies.len() + self.waits.values().filter(|w| (0.0..6.0).contains(*w)).count() >= MOST {
                // room for somebody much nearer
                if let Some(b) = bodies.iter().max_by(|a, b| a.2.total_cmp(&b.2)).filter(|b| b.2 > far + 18.0) {
                    npcs.remove(player, st, b.1);
                    self.free_spots(b.0);
                }
                break;
            }
            // spawned people can fill the whole list: a body made then would only be thrown away, and asked for again
            if npcs.npcs.len() + self.waits.values().filter(|w| (0.0..6.0).contains(*w)).count() >= MAX_NPCS {
                break;
            }
            let d = &self.towns[a].all[b];
            let n = d.now(hour).unwrap();
            let e = Errand { who: d.who, home: d.home, seed: d.seed, rank: d.rank, trade: d.job.map(|j| j.1), wealth: d.wealth, dress: d.dress(), from: From::Doing(n.from), deed: n.deed, turn: n.i as u32 * 16, part: n.part, make: Some(Looks { woman: d.woman, age: d.age as f32, kin: worldsim::grid::hash(d.kin) }) };
            self.waits.insert(d.who, 0.0);
            errands.push(e);
        }
        for e in errands {
            self.send(player, Ask::Way(Box::new(e)));
        }
    }
    // the thread has found a way, or made somebody
    fn arrive(&mut self, npcs: &mut NpcManager, player: &mut Scene, st: &Studio, a: Arrival) {
        let Some(mut sc) = a.body else {
            let Some(f) = npcs.npcs.iter_mut().filter_map(|n| n.folk.as_mut()).find(|f| f.who == a.who) else {
                // gone while the way was looked for: the place kept at its end is free for others
                if !self.waits.contains_key(&a.who) {
                    self.free_spots(a.who);
                }
                return;
            };
            if f.state == State::Ask && f.deed == a.deed && f.turn == a.turn {
                (f.route, f.at, f.goal, f.state, f.t) = (a.route, 0, a.goal, State::Walk, 0.0);
                (f.push, f.halt, f.was.1) = (false, 0.0, 0.0);
            }
            return;
        };
        self.waits.remove(&a.who);
        if npcs.npcs.iter().filter_map(|n| n.folk.as_ref()).any(|f| f.who == a.who) || crate::today::fallen(a.who) {
            return;
        }
        if a.route.is_empty() {
            self.free_spots(a.who);
            return;
        }
        // as far along the way as they have come
        let long: Vec<f32> = std::iter::once(0.0).chain(a.route.windows(2).map(|w| towns::off(w[0].at, w[1].at).length())).scan(0.0, |s, l| { *s += l; Some(*s) }).collect();
        let all = *long.last().unwrap();
        let i = if a.part >= 1.0 { a.route.len() } else { long.iter().position(|l| *l >= all * a.part).unwrap_or(0).max(1).min(a.route.len() - 1) };
        let (at, y, way) = if i >= a.route.len() {
            let s = a.route[a.route.len() - 1];
            (s.at, s.y, a.goal.way)
        } else {
            let (p, q) = (a.route[i - 1], a.route[i]);
            let d = towns::off(p.at, q.at);
            // (in a house or on its stairs: at the last place that is known)
            let k = if p.y.is_some() { 0.0 } else { ((all * a.part - long[i - 1]) / (long[i] - long[i - 1]).max(0.01)).clamp(0.0, 1.0) };
            (p.at + (d * k).as_dvec2(), if k == 0.0 { p.y } else { None }, yaw(d))
        };
        let p = world::to_local2(at);
        // nobody appears right before the player's eyes if it can be helped
        if y.is_none() && std::iter::once(player.place).chain(npcs.guest.iter().map(|g| g.scene.place)).any(|q| p.distance(q) < 14.0) && a.part < 1.0 && self.fresh.0 > 15.0 {
            self.waits.insert(a.who, 15.0);
            self.free_spots(a.who);
            return;
        }
        let y = y.unwrap_or_else(|| { let g = crate::downtown::ground(p.x, p.y); towns::top(p, g + 0.5).unwrap_or(f32::MIN).max(g) });
        sc.finish(st);
        let there = i >= a.route.len();
        if let (true, Some(s)) = (there, a.goal.seat) {
            sc.settle = Some(Settle { k: 1.0, ..s });
        }
        sc.place_crowd_on(p, way, y);
        let Some(book) = &self.book else { return };
        let state = if !there { State::Walk } else { State::Stay };
        let stay = if a.goal.stay < 1.0e6 { a.goal.stay * (worldsim::grid::hash(a.who) >> 24) as f32 / 256.0 } else { f32::MAX };
        let goal = if there { Goal { stay, ..a.goal } } else { a.goal };
        let body = Body { who: a.who, name: book.name(a.who), woman: book.is_woman(a.who), deed: a.deed, state, house: None, turn: a.turn, route: a.route, at: i, goal, t: 0.0, asked: false, talk: false, chat: None, group: Group::default(), manner: manner(worldsim::grid::hash(a.who ^ 0x7ea1), self.day(), self.hour(), book.age(a.who, book.today), None, a.deed.what, self.rain, self.warm), weight: (0.0, (worldsim::grid::hash(a.who) % 7) as f32), glance: (0.0, (worldsim::grid::hash(a.who) % 5) as f32), noticed: 20.0, since: 0.0, say: None, greeted: 100.0, emote: 6.0, was: (at, 0.0), stuck: 0, halt: 0.0, push: false, trade: None, dress: a.dress, laden: false, dead: None };
        if !npcs.add(player, *sc, body, way) {
            self.free_spots(a.who);
        }
    }
    // friends who come across each other stop for a word; whoever knows the player says hello
    fn meet(&mut self, npcs: &mut NpcManager, player: &Scene, book: &Book) {
        let hour = self.hour();
        // whoever stands talking to somebody who has gone, fallen or walked on goes their way too
        let chats: Vec<u32> = npcs.npcs.iter().filter(|n| !n.is_ragdoll_busy()).filter_map(|n| n.folk.as_ref()).filter(|f| f.chat.is_some()).map(|f| f.who).collect();
        for f in npcs.npcs.iter_mut().filter_map(|n| n.folk.as_mut()) {
            if f.chat.is_some_and(|(other, _)| !chats.contains(&other)) {
                (f.chat, f.state, f.since, f.asked) = (None, State::Ask, 0.0, false);
            }
        }
        let walks: Vec<(usize, Vec2, u32)> = npcs.npcs.iter().enumerate().filter_map(|(i, n)| {
            let f = n.folk.as_ref()?;
            (f.state == State::Walk && f.house.is_none() && f.chat.is_none() && !f.talk && f.since > 45.0 && !matches!(f.deed.what, Do::Work | Do::Wed | Do::Mourn | Do::Haul | Do::Away) && !n.is_ragdoll_busy()).then_some((i, n.scene.place, f.who))
        }).collect();
        let knows = |a: u32, b: u32| book.home(a) == book.home(b) || book.bonds(a).iter().any(|k| k.who == b && k.like > 0.0);
        let mut busy = vec![false; walks.len()]; // stopped with somebody already: one word at a time
        // who comes by friends who stand talking stops with them
        for (x, a) in walks.iter().enumerate() {
            let there: Vec<(Group, u32, f32)> = npcs.npcs.iter().filter_map(|n| n.folk.as_ref()).filter_map(|f| Some((f.group, f.who, f.chat?.1))).collect();
            let Some(&(g, friend, left)) = there.iter().find(|t| t.0.middle.distance(a.1) < 2.6 && t.2 > 4.0 && knows(a.2, t.1)) else { continue };
            let others: Vec<Vec2> = there.iter().filter(|t| t.0.key == g.key).map(|t| t.0.spot).collect();
            if others.len() >= RING {
                continue;
            }
            busy[x] = true;
            let spot = ring_place(g.middle, a.1, &others);
            let f = npcs.npcs[a.0].folk.as_mut().unwrap();
            (f.chat, f.since, f.emote) = (Some((friend, left)), 0.0, 1.5);
            f.group = Group { key: g.key, spot, middle: g.middle, speaker: g.speaker, ..Default::default() };
        }
        for (x, a) in walks.iter().enumerate() {
            for (y, b) in walks.iter().enumerate().skip(x + 1) {
                if busy[x] || busy[y] || a.1.distance(b.1) > 2.6 {
                    continue;
                }
                let good = knows(a.2, b.2);
                (busy[x], busy[y]) = (good, good);
                let secs = 9.0 + (worldsim::grid::hash(a.2 ^ b.2 ^ self.turn as u32) >> 24) as f32 * 0.07;
                self.turn += 1;
                let middle = (a.1 + b.1) * 0.5;
                for (i, p, other) in [(a.0, a.1, b.2), (b.0, b.1, a.2)] {
                    let f = npcs.npcs[i].folk.as_mut().unwrap();
                    f.since = 0.0;
                    if good {
                        let spot = middle + (p - middle).try_normalize().unwrap_or(Vec2::X) * 0.55;
                        (f.chat, f.emote) = (Some((other, secs)), 0.6);
                        f.group = Group { key: a.2, spot, middle, speaker: middle, ..Default::default() };
                    }
                }
            }
        }
        // whose turn it is to speak, in each ring
        let ring: Vec<(u32, u32, Vec2)> = npcs.npcs.iter().filter_map(|n| n.folk.as_ref()).filter(|f| f.chat.is_some()).map(|f| (f.group.key, f.who, f.group.spot)).collect();
        for f in npcs.npcs.iter_mut().filter_map(|n| n.folk.as_mut()).filter(|f| f.chat.is_some()) {
            let mut l: Vec<(u32, Vec2)> = ring.iter().filter(|r| r.0 == f.group.key).map(|r| (r.1, r.2)).collect();
            l.sort_by_key(|r| r.0);
            let (who, at) = l[word(self.clock, f.group.key, l.len())];
            (f.group.speaks, f.group.speaker) = (who == f.who, at);
        }
        for n in &mut npcs.npcs {
            let sees = |s: &Scene| n.scene.place.distance(s.place) < 3.4 && in_sight(s.world_head(), n.scene.world_head());
            let seen = sees(player) || npcs.guest.as_ref().is_some_and(|g| sees(&g.scene));
            let Some(f) = n.folk.as_mut() else { continue };
            if seen && f.greeted > 90.0 && !f.talk && f.state != State::Ask && self.known.get(&f.who).is_some_and(|l| *l > 0.05) && !matches!(f.deed.what, Do::Sleep | Do::Mourn) {
                f.greeted = 0.0;
                let t = book.hello(f.who, true, self.known[&f.who], hour);
                f.tell(t.split_inclusive(['.', '!']).next().unwrap_or("Hello.").to_string(), 3.0);
            }
        }
    }
    // The carts of those who move house: behind whoever pulls them, else where they were left
    fn carts(&mut self, npcs: &NpcManager, all: &[Stands]) {
        let hour = self.hour();
        let hauls: Vec<&doings::Haul> = self.towns.iter().flat_map(|t| &t.hauls).collect();
        self.carts.retain(|k, _| hauls.iter().any(|h| h.key == *k));
        for h in hauls {
            // (on their first way there; after that they go to and fro between the cart and the door)
            let pulls = npcs.npcs.iter().filter_map(|n| Some((n, n.folk.as_ref()?))).find(|(_, f)| f.who == h.puller && hour >= h.go && matches!(f.deed.what, Do::Haul | Do::Away) && Some(f.deed.house) != h.old && f.turn & 15 == 0 && f.state == State::Walk);
            let load = h.load(hour);
            match (pulls, h.parked(hour)) {
                (Some((n, _)), _) => {
                    let (p, f) = (world::to_abs2(n.scene.place), flat(n.scene.world_facing()));
                    let f = Vec2::new(f.x, f.z);
                    let c = self.carts.entry(h.key).or_insert(works::Cart { at: p - (f * SHAFT).as_dvec2(), way: f, seed: h.puller, load });
                    let d = towns::off(c.at, p);
                    if d.length() > SHAFT {
                        c.way = d.normalize();
                        c.at = p - (c.way * SHAFT).as_dvec2();
                    }
                }
                (None, Some((at, way))) => {
                    let c = self.carts.entry(h.key).or_insert(works::Cart { at, way, seed: h.puller, load });
                    let far = |p: DVec2| closest(all, p).1 > 60.0;
                    if towns::off(c.at, at).length() > 2.5 && far(c.at) && far(at) {
                        (c.at, c.way) = (at, way);
                    }
                }
                (None, None) => { self.carts.retain(|k, c| *k != h.key || closest(all, c.at).1 < 60.0); }
            }
            if let Some(c) = self.carts.get_mut(&h.key) {
                c.load = load;
            }
        }
        works::roll(self.carts.values().copied().collect());
    }
    // Whoever stands by for a while when somebody is married or buried is not forgotten by those who are there
    fn stand_by(&mut self, npcs: &mut NpcManager, player: &Scene, long: f32) {
        let mut l: Vec<(f32, usize, u32)> = npcs.npcs.iter().enumerate().filter_map(|(i, n)| {
            let f = n.folk.as_ref()?;
            let d = std::iter::once(player.place).chain(npcs.guest.iter().map(|g| g.scene.place)).map(|p| n.scene.place.distance(p)).fold(f32::MAX, f32::min);
            (matches!(f.deed.what, Do::Wed | Do::Mourn) && f.state == State::Stay && d < 12.0).then_some((d, i, f.deed.house))
        }).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(_, first, at)) = l.first() else { return self.stood = (0, 0.0) };
        l.retain(|x| x.2 == at);
        self.stood = (at, if self.stood.0 == at { self.stood.1 + long } else { 0.0 });
        if self.stood.1 < STANDS_BY || self.been.contains(&at) || l.len() < 2 {
            return;
        }
        self.been.push(at);
        for (_, i, _) in &l {
            let who = npcs.npcs[*i].folk.as_ref().unwrap().who;
            self.feel(who, 0.12);
        }
        let f = npcs.npcs[first].folk.as_mut().unwrap();
        let k = worldsim::grid::hash(f.who) as usize % 2;
        f.tell(if f.deed.what == Do::Wed { ["How good of you to come!", "Come and drink with us afterwards!"][k] } else { ["Thank you for coming.", "It is good of you to stand by us."][k] }, 5.0);
    }
    // somebody shoved them
    pub fn shoved(&mut self, npcs: &mut NpcManager, id: u32) {
        let Some(f) = npcs.npcs.iter_mut().find(|n| n.id == id).and_then(|n| n.folk.as_mut()) else { return };
        let who = f.who;
        if f.dead.is_some() {
            return;
        }
        f.tell(["Hey! Watch it!", "Are you out of your mind?", "Don't touch me!", "What was that for?"][worldsim::grid::hash(who ^ self.turn as u32) as usize % 4], 3.5);
        self.turn += 1;
        self.feel(who, -0.25);
    }
    // A blow from the player, `harm` of the 1 that anybody can take. It wears off again within a day. Whoever has had too much dies of it: from then on
    // the world goes on without them (today.rs). Whoever sees it does not forget it, nor does the family if somebody has seen it. Who has died of it,
    // in the words the player has for them
    pub fn beaten(&mut self, npcs: &mut NpcManager, player: &Scene, id: u32, harm: f32) -> Option<String> {
        let n = npcs.npcs.iter_mut().find(|n| n.id == id)?;
        let (at, head, down) = (n.scene.place, n.scene.world_head(), !n.scene.on_their_feet());
        let f = n.folk.as_mut().filter(|f| f.dead.is_none())?;
        let who = f.who;
        let was = self.hurts.get(&who).map_or(0.0, |h| (h.0 - ((self.clock - h.1) / 24.0) as f32).max(0.0));
        let now = was + harm * if down { 1.4 } else { 1.0 };
        self.hurts.insert(who, (now, self.clock));
        let dies = now >= 1.0;
        let k = worldsim::grid::hash(who ^ self.turn as u32) as usize % 4;
        self.turn += 1;
        if dies {
            (f.dead, f.say, f.chat) = (Some(self.clock), None, None);
        } else {
            f.tell(["Stop! Please!", "Help! Somebody help me!", "What do you want from me?", "No! Leave me alone!"][k], 3.5);
        }
        if dies || was < 0.55 && now >= 0.55 {
            npcs.fell(id, player.place, dies);
        }
        // ---- who sees it
        let mut saw: Vec<(f32, u32)> = vec![];
        for o in &npcs.npcs {
            let Some(f) = o.folk.as_ref().filter(|f| f.who != who && f.dead.is_none() && (f.deed.what != Do::Sleep || f.state != State::Stay)) else { continue };
            let (far, eyes) = (o.scene.place.distance(at), o.scene.world_head());
            if far < WITNESS && (in_sight(eyes, head) || in_sight(eyes, player.world_head())) {
                saw.push((far, f.who));
            }
        }
        saw.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.feel(who, -0.6);
        saw.iter().for_each(|s| self.feel(s.1, if dies { -1.0 } else { -0.3 }));
        // (the nearest cries out; not all of them at once)
        for (i, (_, s)) in saw.iter().take(1 + dies as usize).enumerate() {
            if let Some(f) = npcs.npcs.iter_mut().filter_map(|n| n.folk.as_mut()).find(|f| f.who == *s && !f.talk) {
                f.tell(if dies { ["What have you done?", "Somebody help! Quick!", "Get away from there!", "No! No, no..."][(k + i) % 4] } else { ["Stop that!", "Leave them alone!", "Have you gone mad?", "Somebody do something!"][k] }, 4.0);
            }
        }
        if !dies {
            return None;
        }
        if let (Some(b), false) = (self.book.clone(), saw.is_empty()) {
            let near = b.kin(who).into_iter().chain(b.lives(b.home(who)).to_vec()).filter(|q| *q != who);
            near.for_each(|q| self.feel(q, -1.0));
        }
        crate::today::fell(who, worldsim::people::fallen::By::Stranger, self.hour());
        self.free_spots(who);
        let f = npcs.npcs.iter().find(|n| n.id == id)?.folk.as_ref()?;
        Some(if self.known.contains_key(&who) { format!("{} is", f.name) } else if f.woman { "She is".into() } else { "He is".into() })
    }
}
const WITNESS: f32 = 26.0; // metres
const FETCHED: f64 = 1.5; // hours until whoever lies dead somewhere is fetched
const LIE: usize = 3; // at most so many of them
// where a player is
struct Stands {
    at: DVec2, // from the middle of the world
    head: Vec3,
    house: Option<(u32, usize)>, // and which floor of it
    over: bool,                  // seen from above
}
impl Stands {
    fn of(s: &Scene, over: bool) -> Stands {
        Stands { at: world::to_abs2(s.place), head: s.world_head(), house: inside::at(s.place, s.act_ground()).map(|(k, f, _)| (k, f)), over }
    }
}
// how far over or under them a home of the city lies, for as much as walls and floors between count
fn storeys_off(k: u32, s: &Stands) -> f32 {
    let Some((t, _)) = towns::get().and_then(|t| Some((t, t.flat(k)?))) else { return 0.0 };
    let (h, feet) = (&t.solids[k as usize], s.head.y - 1.6);
    (h.floor() - feet).max(feet - h.eave).max(0.0) * 4.0
}
// which of the players is nearest, and how far that is
fn closest(all: &[Stands], p: DVec2) -> (usize, f32) {
    all.iter().map(|s| towns::off(s.at, p).length()).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX))
}
// whose turn it is among so many: it goes on every few seconds
fn word(clock: f64, key: u32, of: usize) -> usize {
    ((clock * HOUR as f64 / 3.5) as u64).wrapping_add(key as u64) as usize % of.max(1)
}
// no wall, floor or roof between two heads
fn in_sight(a: Vec3, b: Vec3) -> bool {
    let d = b - a;
    towns::hit(a, d.normalize_or_zero(), d.length()).is_none()
}
// whom the player could talk to: who is right before them. A place in NpcManager::npcs
pub fn before(npcs: &NpcManager, player: &Scene) -> Option<usize> {
    let f = flat(player.world_facing());
    let me = player.place;
    let there = |n: &Npc| {
        let q = n.scene.settle.map_or(n.scene.place, |s| world::to_local2(s.at));
        let d = q - me;
        (d.length(), d.normalize_or_zero().dot(Vec2::new(f.x, f.z)), (n.scene.floor - player.act_ground()).abs())
    };
    let two = npcs.guest.is_some(); // (who talks with the other player is not to be had)
    npcs.npcs.iter().enumerate().filter(|(_, n)| n.folk.as_ref().is_some_and(|f| (f.deed.what != Do::Sleep || f.state != State::Stay) && !(two && f.talk)) && !n.hidden && !n.is_ragdoll_busy()).filter(|(_, n)| { let (d, c, h) = there(n); d < 2.1 && c > 0.45 && h < 1.0 && in_sight(player.world_head(), n.scene.world_head()) }).min_by(|a, b| there(a.1).0.total_cmp(&there(b.1).0)).map(|x| x.0)
}
// A seat for the player: the nearest one that is free and stands before them in the house they are in, and its number there
pub type Seat = ((u32, u16), Settle);
impl Folk {
    pub fn seat(&self, player: &Scene) -> Option<Seat> {
        let (k, storey, _) = inside::at(player.place, player.act_ground())?;
        let h = &towns::get()?.solids[k as usize];
        let (me, f) = (world::to_abs2(player.place), flat(player.world_facing()));
        let taken = self.taken.lock().unwrap();
        let l = spots(k)?;
        let there = l.iter().enumerate().filter(|(i, s)| s.storey as usize == storey && s.sort == Sort::Seat && !taken.contains_key(&(k, *i as u16)));
        let (_, i, on) = there.filter_map(|(i, s)| {
            let (at, high, way, lie, _) = s.seat?;
            let at = h.at + h.turn(at).as_dvec2();
            let d = towns::off(me, at);
            let on = Settle { at, high, way: yaw(h.turn(way)), lie, edge: (at, 0.0), k: 0.0 };
            (d.length() < 1.15 && (d.length() < 0.35 || d.normalize().dot(Vec2::new(f.x, f.z)) > 0.2)).then_some((d.length(), i, on))
        }).min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some(((k, i as u16), on))
    }
    // nobody else sits down there until free_spots
    pub fn sit(&self, who: usize, seat: (u32, u16)) {
        self.taken.lock().unwrap().insert(seat, u32::MAX - who as u32);
    }
    #[cfg(test)]
    pub fn is_taken(&self, seat: (u32, u16)) -> bool {
        self.taken.lock().unwrap().contains_key(&seat)
    }
    pub fn sits_no_more(&self, who: usize) {
        self.free_spots(u32::MAX - who as u32);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::downtown::FLAT;
    use crate::keys_test::Try;
    fn biggest(b: &Book) -> u32 {
        (0..b.places.len() as u32).filter(|p| b.places[*p as usize].to > b.today).max_by_key(|p| b.places[*p as usize].pop).unwrap()
    }
    // #89: the day goes on while nobody is being moved
    #[test]
    fn clock_passes() {
        let mut f = Folk { clock: 8.0, ..Default::default() };
        f.pass(HOUR * 2.0);
        assert!((f.clock - 10.0).abs() < 1e-6);
        f.pass(0.0); // the pause menu
        assert!((f.clock - 10.0).abs() < 1e-6);
        f.on = false; // the townsfolk switched off: the hours still pass
        f.pass(HOUR);
        assert!((f.clock - 11.0).abs() < 1e-6);
    }
    // age, the hour's work and the weather show in how somebody goes; nobody goes faster than the recorded walk in longer steps
    #[test]
    fn manners() {
        let avg = |age, rain, trade, what| {
            let l: Vec<Manner> = (0..200).map(|s| manner(worldsim::grid::hash(s), 3, 17.0, age, trade, what, rain, 12.0)).collect();
            assert!(l.iter().all(|m| (0.55..=1.0).contains(&m.pace) && (0.8..1.3).contains(&m.carry.tempo) && m.carry.stoop < 0.6));
            let n = l.len() as f32;
            [l.iter().map(|m| m.pace * m.carry.tempo).sum::<f32>() / n, l.iter().map(|m| m.carry.stoop).sum::<f32>() / n, l.iter().map(|m| m.carry.nod).sum::<f32>() / n]
        };
        let (young, old, wet) = (avg(28, 0.0, None, Do::Stroll), avg(80, 0.0, None, Do::Stroll), avg(28, 1.0, None, Do::Stroll));
        let (home, weary) = (avg(40, 0.0, Some(OFFICE as u8), Do::Rest), avg(40, 0.0, Some(MINE as u8), Do::Rest));
        println!("RESULT pace, stoop, nod: 28 {young:.2?}, 80 {old:.2?}, 28 in rain {wet:.2?}, home from the office {home:.2?}, from the mine {weary:.2?}");
        assert!(old[0] < young[0] * 0.8 && old[1] > young[1] + 0.15);
        assert!(wet[0] > young[0] * 1.08 && wet[2] > young[2] + 0.15);
        assert!(weary[0] < home[0] * 0.95 && weary[1] > home[1] + 0.05);
        // the season shows: hunched and close in frost, slow in heat, careful in snow; a load slows and hangs one arm
        let at = |warm, rain| manner(5, 3, 12.0, 30, None, Do::Stroll, rain, warm);
        let (mild, frost, heat, snow) = (at(12.0, 0.0), at(-8.0, 0.0), at(30.0, 0.0), at(-8.0, 1.0));
        println!("RESULT mild {mild:.2?}\nRESULT frost {frost:.2?}\nRESULT heat {heat:.2?}\nRESULT snow {snow:.2?}");
        assert!(frost.carry.stoop > mild.carry.stoop + 0.05 && frost.carry.swing < mild.carry.swing * 0.8);
        assert!(heat.pace * heat.carry.tempo < mild.pace * mild.carry.tempo * 0.9 && snow.pace < frost.pace * 0.9);
        assert!(mild.burdened().pace < mild.pace && mild.burdened().carry.load == 1.0);
    }
    // whoever joins a ring finds room in it, and the word goes round
    #[test]
    fn rings() {
        let middle = Vec2::new(3.0, -2.0);
        let mut there = vec![middle + Vec2::X * 0.55, middle - Vec2::X * 0.55];
        for i in 2..RING {
            let p = ring_place(middle, middle + Vec2::new(2.0, i as f32 - 2.5), &there);
            assert!(there.iter().all(|o| o.distance(p) > 0.6) && p.distance(middle) < 1.2, "{p} among {there:?}");
            there.push(p);
        }
        for n in 2..=RING {
            let said: std::collections::HashSet<usize> = (0..40).map(|s| word(8.0 + s as f64 / HOUR as f64, 7, n)).collect();
            assert_eq!(said.len(), n);
        }
    }
    // WORLD=worlds/<seed>, one with living.bin: days pass as in a game, and on each of them those who walk about are those who live there that morning
    #[test]
    fn days_pass() {
        let dir = crate::landmap::dir();
        if !std::path::Path::new(&dir).join("living.bin").is_file() {
            return println!("SKIPPED: no living.bin in {dir}");
        }
        crate::world::set_world(&crate::params::Params::default());
        crate::today::begin(8.2, &[], &[]);
        towns::load(&|_| {});
        let w = towns::get().unwrap();
        let first = towns::people().unwrap();
        let city = downtown::get();
        let begin = crate::today::date(0);
        let mut before = first.clone();
        let mut helped: Option<(u32, u64, i32)> = None;
        for day in [0, 1, 2, 60, 200, 201] {
            let t0 = std::time::Instant::now();
            crate::today::tick(day);
            while towns::people().unwrap().today != begin + day {
                assert!(t0.elapsed().as_secs() < 60, "day {day} does not come");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let b = towns::people().unwrap();
            let (mut here, mut work, mut died, mut away) = (0, 0, 0, 0);
            for p in (0..b.places.len() as u32).filter(|p| b.places[*p as usize].to > b.today) {
                let (t, old) = (Town::new(&b, p).unwrap(), Town::new(&before, p).unwrap());
                for d in t.all.iter().filter(|d| d.part.as_ref().is_none_or(|p| p.away.is_none())) {
                    assert!(b.alive(d.who) && b.known(d.who) && b.born(d.who) < b.today, "{} walks about", d.who);
                    // (which home and which business it is: in the city, whether it has one of that number there)
                    let units = |k: u32| city.as_ref().unwrap().city.units.iter().filter(move |u| Some(u.lot) == lot(k));
                    let (home, first_job) = (b.home(d.who), b.works_at(d.who, b.today - 1).filter(|f| b.shop(*f).from < first.today));
                    assert!(if d.home < FLAT { w.solids[d.home as usize].inner.unwrap().seed == home } else { units(d.home).any(|u| u.home == home) }, "{} lives elsewhere", d.who);
                    let there = d.job.is_none_or(|j| first_job.is_some_and(|f| if j.0 < FLAT { w.solids[j.0 as usize].inner.unwrap().seed ^ towns::FIRM == f } else { units(j.0).any(|u| u.firm == f) }));
                    assert!(there && d.job.is_some() == first_job.is_some(), "{} works elsewhere: {:?}, {first_job:?}", d.who, d.job);
                    work += d.job.is_some() as usize;
                }
                here += t.all.len();
                let now: std::collections::HashSet<u32> = t.all.iter().map(|d| d.who).collect();
                for d in old.all.iter().filter(|d| !now.contains(&d.who)) {
                    if b.alive(d.who) { away += 1 } else { died += 1 }
                }
            }
            let new = (0..b.homes as u32).filter(|h| b.house(*h).to > b.today && !b.lives(*h).is_empty() && b.house(*h).from >= first.today).count();
            println!("RESULT day {day}: {here} grown people about, {work} of them at work; since the day before {died} have died and {away} live elsewhere; {new} homes are not on the ground yet; {:.1} s", t0.elapsed().as_secs_f32());
            // somebody is asked whether anybody needs help, and gets it: they do not wait any more on the next morning, and remember it
            let open = &b.past.as_ref().unwrap().open;
            if let Some(h) = helped.take() {
                assert!(open.iter().all(|t| (t.who, t.what, t.since) != h), "nobody has seen to it");
                let on_their_mind = b.weighs(h.0).unwrap_or_default();
                println!("RESULT {} the next morning: {on_their_mind}", b.name(h.0));
            }
            if day < 2 {
                let none = |_: &worldsim::people::book::past::Trouble| false;
                let (said, t) = open.iter().find_map(|t| match b.help(t.who, b.house(b.home(t.who)).at, 0.0, &none) { (s, Some(t)) => Some((s, t)), _ => None }).unwrap();
                println!("RESULT {}: {said} ({:.1} days, {})", b.name(t.who), t.days, if t.taught { "somebody is fetched" } else { "the player does it" });
                crate::today::did(t.who, t.what, t.since);
                assert!(b.help(t.who, (0.0, 0.0), 0.0, &|t| crate::today::seen_to(t.who, t.what, t.since)).1.is_none_or(|o| (o.what, o.since) != (t.what, t.since)), "it is offered again");
                helped = Some((t.who, t.what, t.since));
            }
            before = b;
        }
    }
    // WORLD=worlds/<seed>, DAYS=<how many>: what is out of the ordinary on a day. Everybody who has a part in it has a place of their own, dry and clear
    // of walls, and a way there from where they were; their day goes on in order, and nobody is in two places at once
    #[test]
    fn out_of_the_ordinary() {
        let dir = crate::landmap::dir();
        if !std::path::Path::new(&dir).join("living.bin").is_file() {
            return println!("SKIPPED: no living.bin in {dir}");
        }
        crate::world::set_world(&crate::params::Params::default());
        crate::today::begin(8.2, &[], &[]);
        let t0 = std::time::Instant::now();
        towns::load(&|_| {});
        let (w, b) = (towns::get().unwrap(), towns::people().unwrap());
        let alive: Vec<u32> = (0..b.places.len() as u32).filter(|p| b.places[*p as usize].to > b.today).collect();
        let with = alive.iter().filter(|p| w.graves[**p as usize].is_some()).count();
        let far: Vec<f32> = alive.iter().filter_map(|p| Some(towns::off(w.graves[*p as usize]?.at, DVec2::new(b.places[*p as usize].at.0 as f64, b.places[*p as usize].at.1 as f64)).length())).collect();
        println!("RESULT {with} of {} places have a graveyard, {:.0} to {:.0} m from their middle; loaded in {:.1} s", alive.len(), far.iter().copied().fold(f32::MAX, f32::min), far.iter().copied().fold(0.0, f32::max), t0.elapsed().as_secs_f32());
        assert!(with * 20 >= alive.len() * 19);
        let days: i32 = std::env::var("DAYS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
        let begin = b.today;
        let (mut routes, mut lost, mut tight, mut places) = (0, 0, 0, 0);
        let mut narrow: HashMap<String, usize> = HashMap::new();
        for day in 0..days {
            let t0 = std::time::Instant::now();
            crate::today::tick(day);
            while towns::people().unwrap().today != begin + day {
                assert!(t0.elapsed().as_secs() < 60, "day {day} does not come");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            let b = towns::people().unwrap();
            let t0 = std::time::Instant::now();
            let d = doings::of(&b).unwrap();
            let took = t0.elapsed().as_secs_f32();
            let mut roles: HashMap<String, usize> = HashMap::new();
            let mut told: HashMap<String, String> = HashMap::new();
            let mut there: HashMap<u32, Vec<(f32, u32)>> = HashMap::new(); // who is seen where, hour by hour
            for p in &alive {
                let mut t = Town::new(&b, *p).unwrap();
                for i in 0..t.all.len() {
                    let Some(part) = t.all[i].part.clone() else { continue };
                    t.all[i].plan = t.plan(&b, i, day);
                    let x = &t.all[i];
                    assert!(x.plan.first().is_some_and(|x| x.0 == 0.0) && x.plan.windows(2).all(|w| w[0].0 <= w[1].0), "{}: {:?}", b.name(x.who), x.plan);
                    *roles.entry(format!("{:?}{}", part.role, if part.away.is_some() { " from elsewhere" } else { "" })).or_default() += 1;
                    for h in [6.0f32, 9.0, 11.2, 12.3, 16.0, 20.0, 23.9] {
                        let n = x.now(h).unwrap();
                        if !n.gone() {
                            there.entry(x.who).or_default().push((h, *p));
                        }
                        if let Some(s) = doings::said(&b, x.who, &part, h).filter(|_| h == 9.0 || h == 12.3) {
                            told.entry(format!("{:?} {h}", part.role)).or_insert(format!("{}: {s}", b.name(x.who)));
                        }
                    }
                    // the ways of the day (some of them: they are looked for as in the game)
                    let many = matches!(part.role, doings::Role::Mender | doings::Role::Crew) && worldsim::grid::hash(x.who) % 6 != 0;
                    for k in x.plan.windows(2).filter(|_| !many).filter(|k| k[0].1.house != k[1].1.house && (k[0].1.house >= GROUND || k[1].1.house >= GROUND)) {
                        let at = |d: Deed| match doings::ground(d.house) {
                            Some(g) => Some(g.stand(x.who, 0).0),
                            None if lot(d.house).is_some() => Some(lies(w, d.house)),
                            None => { let s = &w.solids[d.house as usize]; paths::door(inside::make(d.house)?).map(|o| s.at + s.turn(o.1).as_dvec2()) }
                        };
                        let (Some(a), Some(z)) = (at(k[0].1), at(k[1].1)) else { continue };
                        if towns::off(a, z).length() > 1400.0 {
                            continue; // (their work is in another town: on an ordinary day too)
                        }
                        routes += 1;
                        if paths::outside(a, z, x.seed).is_none() {
                            lost += 1;
                            let water = |p: DVec2| { let (g, w) = crate::world::land_abs(p.x, p.y); w > g - 0.05 };
                            let n = (towns::off(a, z).length() / 3.0).ceil() as i32;
                            let wet = (0..=n).filter(|i| water(a.lerp(z, *i as f64 / n as f64))).count();
                            // from which end it does not go: to the nearest street that is not under the house
                            let street = |p: DVec2| w.ways().map(|s| (s.0 + s.1) * 0.5).min_by(|a, b| towns::off(p, *a).length().total_cmp(&towns::off(p, *b).length())).and_then(|q| paths::outside(p, q, 1)).is_some();
                            println!("no way for {} ({:?}) from {:?} to {:?}, {:.0} m, {wet} of {n} under water; to a street from there {}, from here {}", b.name(x.who), part.role, k[0], k[1], towns::off(a, z).length(), street(a), street(z));
                        }
                    }
                    for g in x.plan.iter().filter_map(|k| doings::ground(k.1.house)) {
                        let p = g.stand(x.who, 0).0;
                        places += 1;
                        if !crate::yards::free(p, 0.22) {
                            tight += 1;
                            *narrow.entry(format!("{:?}", g.kind)).or_default() += 1;
                        }
                        if matches!(g.kind, doings::Kind::Wedding | doings::Kind::Burial) {
                            assert!(g.spots.len() >= g.who.len() && g.spots.iter().enumerate().all(|(i, a)| g.spots[..i].iter().all(|b| towns::off(a.0, b.0).length() > 0.6)), "{g:?}");
                        }
                    }
                }
                // everybody of an ordinary day still has one
                for i in (0..t.all.len()).filter(|i| t.all[*i].part.is_none()).take(20) {
                    assert!(!t.plan(&b, i, day).is_empty());
                }
            }
            // what is seen of it near the player: made quickly, and nobody goes through a wall of it but by the gate
            let (mut made, mut things, mut longest, mut through, mut ways) = (0, 0, 0.0f32, 0, 0);
            let mut seen = (0, 0);
            for (h, spots) in d.stages() {
                let t0 = std::time::Instant::now();
                doings::show(h, &[spots[0].0]);
                longest = longest.max(t0.elapsed().as_secs_f32());
                let l = works::laid();
                if seen.0 == 0 {
                    let yards = crate::yards::things_near(spots[0].0, 200.0);
                    seen = (l.iter().filter(|g| towns::off(g.at, spots[0].0).length() < 200.0).map(|g| g.things()).sum::<usize>().max(1), yards.1);
                }
                made += l.len();
                things = things.max(l.iter().map(|g| g.things()).sum());
                let door = spots[0].0 + DVec2::new(45.0, 38.0);
                let from = (0..60).map(|k| door + DVec2::new((k % 8) as f64 * 3.0, (k / 8) as f64 * 3.0)).find(|p| crate::yards::free(*p, 0.5));
                for s in spots.iter().step_by(3) {
                    let Some(way) = from.and_then(|f| paths::outside(f, s.0, 7)) else { continue };
                    ways += 1;
                    let mut hit = false;
                    works::each_block(s.0, 120.0, |at, along, half| {
                        let c = |p: DVec2| { let d = towns::off(at, p); Vec2::new(d.dot(along), d.dot(along.perp())) };
                        hit |= half.x > 0.8 && way.windows(2).any(|w| { let (a, b) = (c(w[0]), c(w[1])); (0..=20).any(|i| a.lerp(b, i as f32 / 20.0).abs().cmplt(half - 0.02).all()) });
                    });
                    through += hit as usize;
                }
            }
            println!("RESULT {made} things to see round the {} places of the day, at most {things} pieces at once, made in {:.0} ms at most; {through} of {ways} ways lead through a wall; within 200 m of the first {} pieces, and {} in the yards", d.stages().len(), longest * 1000.0, seen.0, seen.1);
            assert!(through * 20 <= ways);
            let twice = there.iter().filter(|(_, l)| l.iter().any(|a| l.iter().any(|b| a.0 == b.0 && a.1 != b.1))).count();
            let mut roles: Vec<_> = roles.into_iter().collect();
            roles.sort();
            println!("RESULT day {day} ({}): {roles:?}; {} carts, {} people in two places at once; worked out in {took:.2} s", ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][day.rem_euclid(7) as usize], d.hauls.len(), twice);
            let mut told: Vec<_> = told.into_iter().collect();
            told.sort();
            told.iter().for_each(|t| println!("   {} | {}", t.0, t.1));
            assert!(twice == 0);
        }
        println!("RESULT {routes} ways, {lost} of them not found; {tight} of {places} places too tight {narrow:?}");
        // (some live across a river, or behind their own fence)
        assert!(routes > 50 && lost * 16 < routes && tight * 12 < places);
    }
    // heads see each other in a room and through the front door, and not through the wall under the windows
    #[test]
    fn walls_hide() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return };
        // (in the city people live behind doors: the houses one can go into are elsewhere)
        let all: Vec<Town> = (0..b.places.len() as u32).filter(|p| b.places[*p as usize].to > b.today).filter_map(|p| Town::new(&b, p)).collect();
        let (mut out, mut seen, mut doors, mut shut) = (0, 0, 0, 0);
        for h in all.iter().flat_map(|t| &t.all).map(|d| d.home).filter(|h| *h < FLAT).step_by(7).take(150) {
            let (s, m) = (&w.solids[h as usize], inside::make(h).unwrap());
            let head = |q: Vec2, high: f32| { let p = world::to_local2(s.at + s.turn(q).as_dvec2()); Vec3::new(p.x, s.floor() + high, p.y) };
            // from outside, over the nearest outer wall, at the height of a knee: there are no windows that low
            let half = s.inner.unwrap().half;
            for q in spots(h).unwrap().iter().filter(|a| a.storey == 0).map(|a| a.stand) {
                let o = if half.x - q.x.abs() < half.y - q.y.abs() { Vec2::new((s.half.x + 0.5) * q.x.signum(), q.y) } else { Vec2::new(q.x, (s.half.y + 0.5) * q.y.signum()) };
                if o.distance(q) < 2.1 {
                    out += 1;
                    seen += in_sight(head(o, 0.5), head(q, 0.5)) as i32;
                }
            }
            if let Some((i, o)) = paths::door(m) {
                doors += 1;
                shut += (!in_sight(head(o, 1.6), head(i, 1.6))) as i32;
            }
        }
        println!("RESULT seen through an outer wall {seen} of {out}, front doors that hide {shut} of {doors}");
        assert!(out > 0 && seen * 10 < out && doors > 0 && shut * 20 < doors);
    }
    // #87: each their own bed, whoever went to bed before; and nobody but a sleeper is drawn to a bed
    #[test]
    fn own_bed() {
        let spot = |sort| Spot { sort, storey: 0, stand: Vec2::ZERO, face: Vec2::Y, seat: None, soft: false, table: false, desk: false, room: Use::Bed };
        let l = [spot(Sort::Bed), spot(Sort::Seat), spot(Sort::Bed), spot(Sort::Bed)];
        for seed in 0..200 {
            let mut r = Dice(seed);
            // the first is in bed: the second takes the second bed, not the third
            assert_eq!(choose(&l, |i| i == 0, Do::Sleep, None, 1, &mut r), Some(2));
            assert_eq!(choose(&l, |_| false, Do::Sleep, None, 2, &mut r), Some(3));
            // a visitor or somebody at rest sits down, though the first bed is free
            for what in [Do::Visit, Do::Rest, Do::Eat] {
                assert_eq!(choose(&l, |_| false, what, None, 0, &mut r), Some(1), "{what:?}");
            }
        }
    }
    // PLACE=<nr>: who does what at which hour
    #[test]
    fn town_day() {
        needs!(Assets);
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let Some(b) = towns::people() else { return };
        let place = std::env::var("PLACE").ok().and_then(|v| v.parse().ok()).unwrap_or(biggest(&b));
        let t0 = std::time::Instant::now();
        let mut t = Town::new(&b, place).unwrap();
        println!("{}: {} adults, {} of them with work, {} shops, {} inns, read in {:.0} ms", b.places[place as usize].name, t.all.len(), t.all.iter().filter(|d| d.job.is_some()).count(), t.shops.len(), t.inns.len(), t0.elapsed().as_secs_f32() * 1000.0);
        assert!(!t.all.is_empty());
        let (least, most) = t.all.iter().fold((1.0f32, 0.0f32), |(a, b), d| (a.min(d.wealth), b.max(d.wealth)));
        println!("RESULT households from {least:.2} to {most:.2} in means");
        assert!(least >= 0.0 && most <= 1.0 && most - least > 0.2);
        let t0 = std::time::Instant::now();
        for day in [0, 5, 6] {
            for i in 0..t.all.len() {
                t.all[i].plan = t.plan(&b, i, day);
                let p = &t.all[i].plan;
                assert!(p.windows(2).all(|w| w[0].0 <= w[1].0) && p.first().is_some_and(|x| x.0 == 0.0), "{p:?}");
            }
            println!("RESULT day {day}\n  hour  walk {}", ["sleep", "wash", "cook", "eat", "rest", "work", "buy", "drink", "visit", "garden", "stroll"].map(|n| format!("{n:>7}")).concat());
            for h in 0..24 {
                let mut n = [0; 64]; // on the way at 63
                for d in &t.all {
                    let w = d.now(h as f32 + 0.5).unwrap();
                    n[if w.part < 1.0 { 63 } else { w.deed.what as usize }] += 1;
                }
                println!("  {h:>4} {:>5} {}", n[63], n[..11].iter().map(|n| format!("{n:>7}")).collect::<String>());
            }
        }
        println!("RESULT {:.3} ms a plan", t0.elapsed().as_secs_f32() * 1000.0 / 3.0 / t.all.len() as f32);
        // the windows: many homes lit in the evening, few in the middle of the night
        for i in 0..t.all.len() {
            (t.all[i].plan, t.all[i].day) = (t.plan(&b, i, 0), 0);
        }
        let mut f = Folk { towns: vec![t], ..Default::default() };
        let mut lit = |h: f64| {
            f.clock = h;
            let t0 = std::time::Instant::now();
            let l = f.homes_now();
            println!("RESULT {h:>4}: somebody awake in {} of {} homes, {:.2} ms", l.iter().filter(|h| h.1).count(), l.len(), t0.elapsed().as_secs_f64() * 1000.0);
            l.iter().filter(|h| h.1).count() * 100 / l.len().max(1)
        };
        let (evening, night) = (lit(20.5), lit(2.0));
        // (a building of flats has many homes in it, and somebody is always up there)
        assert!(evening > 40 && night < 25, "{evening} {night}");
        let t = f.towns.pop().unwrap();
        for d in t.all.iter().step_by(t.all.len() / 4) {
            println!("  {} ({}), {}: {}", b.name(d.who), d.age, b.title(d.who).map_or("no work".into(), |t| t.0.to_string()), d.plan.iter().map(|p| format!("{:02}:{:02} {:?}", p.0 as u32, (p.0.fract() * 60.0) as u32, p.1.what)).collect::<Vec<_>>().join(", "));
        }
        // what there is to sit on and lie in
        let mut sorts: HashMap<String, usize> = HashMap::new();
        let mut none = 0;
        let homes: std::collections::HashSet<u32> = t.all.iter().map(|d| d.home).filter(|h| *h < FLAT).collect(); // who has no house sleeps under the sky, or in a flat
        for h in &homes {
            let s = spots(*h).unwrap();
            none += (!s.iter().any(|s| s.sort == Sort::Bed)) as usize;
            for s in s.iter() { *sorts.entry(format!("{:?}", s.sort)).or_default() += 1; }
        }
        println!("RESULT {} homes, {none} without a bed one can reach, places: {sorts:?}", homes.len());
    }
    fn alone(test: &str) -> bool {
        crate::keys_test::alone(&format!("{}::{test}", module_path!().split_once("::").unwrap().1))
    }
    // nobody sets out shopping once the door is shut, on any day of the week
    #[test]
    fn town_shops_open() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return };
        let mut t = Town::new(&b, biggest(&b)).unwrap();
        let mut bought = 0;
        for day in 0..7 {
            for i in 0..t.all.len() {
                for (h, deed) in t.plan(&b, i, day).into_iter().filter(|p| p.1.what == Do::Buy) {
                    let baker = w.solids[deed.house as usize].inner.is_some_and(|i| i.trade as usize == BAKER);
                    assert!(day != 6 && h < if day == 5 || baker { 12.6 } else { 17.0 }, "day {day}, {} at {h:.2}", if baker { "baker" } else { "shop" });
                    // (from home or from work, nobody is an hour on the way)
                    assert!(baker || h > 6.6, "day {day}, the shop is not open yet at {h:.2}");
                    bought += 1;
                }
            }
        }
        println!("RESULT {bought} errands to a shop in the week");
        assert!(bought > 0);
    }
    // and nobody who goes on to the shop from somewhere else, a visit say, gets there after it has shut
    #[test]
    fn town_shops_reached() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return };
        let (mut bought, mut late) = (0, 0);
        for p in (0..b.places.len() as u32).filter(|p| b.places[*p as usize].to > b.today) {
            let Some(t) = Town::new(&b, p) else { continue };
            for day in 0..14 {
                for i in 0..t.all.len() {
                    for a in t.plan(&b, i, day).windows(2).filter(|a| a[1].1.what == Do::Buy) {
                        let baker = w.solids[a[1].1.house as usize].inner.is_some_and(|i| i.trade as usize == BAKER);
                        let shuts = if day % 7 == 5 || baker { 12.6 } else { 17.0 };
                        late += (a[1].0 + walk(w, a[0].1.house, a[1].1.house) >= shuts + 0.01) as i32;
                        bought += 1;
                    }
                }
            }
        }
        println!("RESULT {late} of {bought} errands to a shop end at a shut door");
        assert!(bought > 0 && late == 0);
    }
    // the way to a seat comes back after its walker has gone, and a body that could not be made: neither keeps the place
    #[test]
    fn places_are_given_back() {
        if !std::path::Path::new("assets").is_dir() {
            return println!("SKIPPED: no assets/");
        }
        let mut t = Try::new();
        let (mut f, mut n) = (Folk::default(), NpcManager::default());
        let goal = || Goal { way: 0.0, seat: None, stay: 1.0, sort: None };
        f.taken.lock().unwrap().insert((3, 1), 7);
        let deed = Deed { what: Do::Rest, house: 3 };
        f.arrive(&mut n, &mut t.sc, &t._st, Arrival { who: 7, turn: 0, deed, route: vec![], goal: goal(), part: 1.0, body: None, dress: Dress::Own });
        assert!(f.taken.lock().unwrap().is_empty(), "still kept for somebody without a body");
        // a body is on its way: what is kept may be for that one
        f.taken.lock().unwrap().insert((3, 1), 7);
        f.waits.insert(7, 0.0);
        f.arrive(&mut n, &mut t.sc, &t._st, Arrival { who: 7, turn: 0, deed, route: vec![], goal: goal(), part: 1.0, body: None, dress: Dress::Own });
        assert_eq!(f.taken.lock().unwrap().len(), 1);
    }
    // WORLD=worlds/<seed>, one with living.bin: somebody is shoved, and nothing comes of it. Then they are beaten until they die: they lie there and do
    // not get up, who saw it does not forget it, they are nowhere to be found any more, and so it is the next morning and in a saved game
    #[test]
    fn beaten_to_death() {
        needs!(Assets);
        if !alone("beaten_to_death") {
            return;
        }
        let mut t = Try::new();
        crate::today::begin(8.2, &[], &[]);
        towns::load(&|_| ());
        let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return println!("SKIPPED: no world") };
        let place = biggest(&b) as usize;
        let mid = DVec2::new(b.places[place].at.0 as f64, b.places[place].at.1 as f64);
        let s = w.solids.iter().filter(|s| s.inner.is_some()).min_by(|a, b| towns::off(a.at, mid).length().total_cmp(&towns::off(b.at, mid).length())).unwrap();
        let door = paths::door(inside::make(s.k).unwrap()).unwrap().1;
        crate::world::set_org(crate::world::org_near(s.at));
        t.sc.place_world(world::to_local2(s.at + s.turn(door * 1.1).as_dvec2()), 0.0);
        let mut f = Folk { clock: 12.4, ..Default::default() };
        let mut n = NpcManager::default();
        n.at_once = false;
        let dt = 1.0 / 30.0;
        let mut victim: Option<(u32, u32)> = None;
        let (mut blows, mut shoves, mut dead, mut hit_at, mut states) = (0, 0, None, 0.0f32, vec![]);
        let mut low = f32::MAX;
        let (mut up, mut least) = (false, 1.0f32); // how far the hands go down when they strike
        for k in 0..30 * 70 {
            let now = k as f32 * dt;
            let (mut go, mut face) = (Vec2::ZERO, None);
            let mut near = false;
            if let Some(v) = victim.and_then(|v| n.npcs.iter().find(|p| p.id == v.0)) {
                let d = v.scene.place - t.sc.place;
                near = d.length() < 1.15;
                (go, face) = (if near { Vec2::ZERO } else { d.normalize() }, Some(yaw(d)));
            } else if now > 12.0 && dead.is_none() {
                assert!(victim.is_none(), "they were taken away before they were dead");
                let free = |p: &&crate::npc::Npc| p.folk.as_ref().is_some_and(|f| f.state != State::Ask && f.house.is_none()) && p.scene.settle.is_none() && !p.hidden && !p.is_ragdoll_busy();
                if let Some(p) = n.npcs.iter().filter(free).min_by(|a, b| a.scene.place.distance(t.sc.place).total_cmp(&b.scene.place.distance(t.sc.place))) {
                    victim = Some((p.id, p.folk.as_ref().unwrap().who));
                    let way = flat(p.scene.world_facing());
                    let (q, turn, floor) = (p.scene.place + Vec2::new(way.x, way.z) * 1.4, p.scene.world_facing() + std::f32::consts::PI, p.scene.floor);
                    t.sc.place_crowd_on(q, turn, floor);
                    hit_at = now + 0.4;
                }
            }
            let shoved = shoves >= 2;
            if k % 60 == 0 && std::env::var("SAY").is_ok() {
                let v = victim.and_then(|v| n.npcs.iter().find(|p| p.id == v.0));
                println!("  {now:5.1} s {} people, guard {:.2}, me {} {}, them {:?}", n.npcs.len(), t.sc.world_guarding(), t.sc.world_ragdoll_state(), t.sc.act.name(), v.map(|v| (v.scene.place.distance(t.sc.place), v.scene.world_ragdoll_state(), v.folk.as_ref().unwrap().state, v.in_phys)));
            }
            t.sc.world_guard(shoved && dead.is_none() && victim.is_some());
            (up, least) = (up || t.sc.world_guarding() > 0.95, if up && dead.is_none() && t.sc.act.hands.strikes() { least.min(t.sc.world_guarding()) } else { least });
            t.sc.set_world_steer(go, face, 1, (t.sc.world_head(), face.map_or(Vec3::Z, flat)));
            if victim.is_some() && dead.is_none() && near && now > hit_at && (!shoved || t.sc.world_guarding() > 0.7) && crate::creator::act::hands::shove(&mut t.sc) {
                assert_eq!(t.sc.act.hands.strikes(), shoved);
                hit_at = now + if shoved { 0.7 } else { 2.5 };
            }
            f.tick(&mut n, &mut t.sc, &t._st, dt, false);
            let eye = t.sc.world_head();
            let _ = n.step_all(&mut t.sc, &t._st, eye, dt);
            if let Some(newton) = t.sc.act.hands.struck.take() {
                let (hit, harm) = (n.shoved(&mut t.sc, newton), std::mem::take(&mut t.sc.act.hands.harm));
                println!("  {now:5.1} s {} {newton:.0} N, harm {harm:.2}: hits {hit:?}", if shoved { "blow" } else { "shove" });
                assert_eq!(harm > 0.0, shoved);
                match hit {
                    Some(id) if harm > 0.0 => {
                        blows += (victim.unwrap().0 == id) as u32;
                        if let Some(said) = f.beaten(&mut n, &t.sc, id, harm) {
                            dead = Some((now, id, said));
                            if victim.unwrap().0 != id { victim = n.npcs.iter().find(|p| p.id == id).map(|p| (id, p.folk.as_ref().unwrap().who)) }
                        }
                    }
                    Some(id) => {
                        shoves += 1;
                        f.shoved(&mut n, id);
                        assert!(f.hurts.is_empty(), "a shove hurts nobody");
                    }
                    None => {}
                }
            }
            if let Some((at, id, _)) = &dead {
                let p = n.npcs.iter().find(|p| p.id == *id).expect("they are gone, right before the player");
                let state = p.scene.world_ragdoll_state();
                if states.last() != Some(&state) { states.push(state) }
                if now > at + 5.0 {
                    low = low.min(p.scene.world_hips().y - p.scene.floor);
                    assert_eq!(state, "down", "{:.1} s after", now - at);
                }
                if now > at + 14.0 { break }
            }
            std::thread::sleep(std::time::Duration::from_millis(3)); // the thread needs its time too
        }
        let ((_, who), (at, _, said)) = (victim.expect("nobody is about"), dead.expect("they are still alive"));
        println!("RESULT {} shoved {shoves} times, then {blows} blows, dead after {at:.1} s: \"{said} dead.\" Then {states:?}, hips {low:.2} m over the floor; {} people think badly of the player", b.name(who), f.moods.values().chain(f.known.values()).filter(|l| **l <= -0.3).count());
        assert!((4..=7).contains(&blows) && low < 0.45 && least > 0.9, "guard {least}");
        // the same day without them, then the next morning
        let falls = crate::today::falls();
        assert!(falls.len() == 1 && falls[0].who == who && falls[0].day == b.today && !falls[0].late, "{falls:?}");
        let wait = |day: i32, not: &Arc<Book>| {
            let t0 = std::time::Instant::now();
            loop {
                crate::today::tick(day);
                let b2 = towns::people().unwrap();
                if !Arc::ptr_eq(&b2, not) && b2.today == b.today + day { return b2 }
                assert!(t0.elapsed().as_secs() < 60, "the day is not worked out again");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        let same = wait(0, &b);
        assert!(same.today == b.today && same.ahead.weds.iter().all(|w| w.0 != who && w.1 != who) && same.ahead.moves.iter().all(|m| m.0 != who));
        let next = wait(1, &same);
        assert!(!next.alive(who) && next.died(who) == b.today);
        assert!(Town::new(&next, b.house(b.home(who)).place).is_none_or(|t| t.all.iter().all(|d| d.who != who)), "they walk about");
        let kin: Vec<String> = next.kin(who).into_iter().filter(|k| next.alive(*k)).filter_map(|k| Some(format!("{}: {}", next.name(k), next.weighs(k)?))).take(4).collect();
        println!("RESULT the next morning: {kin:#?}");
        // and as a saved game would have it
        crate::today::begin(24.0 + 8.2, &[], &falls);
        assert!(crate::today::fallen(who) && !crate::today::fallen(who + 1));
        let dir = crate::landmap::dir();
        let again = crate::today::first(std::path::Path::new(&dir), 2).unwrap();
        assert!(again.today == next.today && again.people == next.people && (0..next.people as u32).all(|p| again.died(p) == next.died(p) && again.home(p) == next.home(p)), "a saved game goes on differently");
    }
    // HOUR=8 SECS=60: a town lives round the player. Nobody goes through walls, gets stuck or stands where the ground is not
    #[test]
    fn town_lives() {
        needs!(Assets);
        let ask = |n: &str, d: f32| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        if !alone("town_lives") {
            return;
        }
        let mut t = Try::new();
        towns::load(&|_| ());
        let (Some(b), Some(w)) = (towns::people(), towns::get()) else { return };
        let place = ask("PLACE", biggest(&b) as f32) as usize;
        let mid = DVec2::new(b.places[place].at.0 as f64, b.places[place].at.1 as f64);
        // before a house near the middle
        let s = w.solids.iter().filter(|s| s.inner.is_some() && w.flat(s.k).is_none()).min_by(|a, b| towns::off(a.at, mid).length().total_cmp(&towns::off(b.at, mid).length())).unwrap();
        let door = paths::door(inside::make(s.k).unwrap()).unwrap().1;
        crate::world::set_org(crate::world::org_near(s.at));
        let at = world::to_local2(s.at + s.turn(door * 1.1).as_dvec2());
        t.sc.place_world(at, 0.0);
        let mut f = Folk { clock: ask("HOUR", 12.4) as f64, ..Default::default() };
        let mut n = NpcManager::default();
        n.at_once = false;
        let (dt, secs) = (1.0 / 30.0, ask("SECS", 60.0));
        let mut wall = [0u32; 3];
        let mut worst: HashMap<u32, f32> = HashMap::new();
        let mut seen: HashMap<u32, (Do, State)> = HashMap::new();
        let (mut pushed, mut lost, mut deep, mut ms, mut most) = (0u32, 0u32, 0.0f32, 0.0f64, 0);
        let frames = (secs / dt) as i32;
        let (mut tick, mut slow, mut all) = (0.0f64, 0.0f64, vec![]);
        let mut part = [(0.0f32, 0.0f32); 6];
        let mut talk = crate::ui_talk::Talk::default();
        let (mut near, mut turned) = (0.0, 0.0f32);
        // (the other thread plans the day of everybody first)
        let t0 = std::time::Instant::now();
        while f.towns.is_empty() && t0.elapsed().as_secs() < 30 {
            f.tick(&mut n, &mut t.sc, &t._st, 1e-3, false);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        println!("RESULT the town is there after {:.1} s", t0.elapsed().as_secs_f32());
        for k in 0..frames {
            t.sc.set_world_steer(Vec2::ZERO, None, 0, (t.sc.world_head(), Vec3::Z));
            let t0 = std::time::Instant::now();
            f.tick(&mut n, &mut t.sc, &t._st, dt, false);
            tick += t0.elapsed().as_secs_f64() * 1000.0;
            slow = slow.max(t0.elapsed().as_secs_f64() * 1000.0);
            let eye = t.sc.world_head();
            let _ = n.step_all(&mut t.sc, &t._st, eye, dt);
            ms += t0.elapsed().as_secs_f64() * 1000.0;
            if (dt as f64 * 1000.0) > t0.elapsed().as_secs_f64() * 1000.0 && k < 900 {
                std::thread::sleep(std::time::Duration::from_millis(3)); // the thread needs its time too
            }
            all.push(t0.elapsed().as_secs_f64() * 1000.0);
            for (a, b) in part.iter_mut().zip(n.took) { a.0 += b; a.1 = a.1.max(b); }
            most = most.max(n.npcs.len());
            // halfway through, the player steps before somebody and talks to them
            if k == frames / 2 {
                // (somebody on their feet under the sky: who sleeps cannot be talked to, who sits is somewhere else than their body counts, and in a
                // house there may be a wall between. Who is about at that moment depends on how fast the other thread was)
                if let Some(p) = n.npcs.iter().filter(|p| p.folk.as_ref().is_some_and(|f| f.state != State::Ask && f.house.is_none()) && p.scene.settle.is_none() && !p.hidden && !p.is_ragdoll_busy()).min_by(|a, b| a.scene.place.distance(at).total_cmp(&b.scene.place.distance(at))) {
                    let f = flat(p.scene.world_facing());
                    let (q, way) = (p.scene.place + Vec2::new(f.x, f.z) * 1.6, p.scene.world_facing() + std::f32::consts::PI);
                    t.sc.place_crowd_on(q, way, p.scene.floor);
                }
            }
            if k == frames / 2 + 2 {
                let who = before(&n, &t.sc).expect("somebody is there to talk to");
                talk.begin(&mut f, &mut n, who);
                println!("RESULT talks to {} who was at {:?} {:?}", n.npcs[who].folk.as_ref().unwrap().name, n.npcs[who].folk.as_ref().unwrap().deed.what, n.npcs[who].folk.as_ref().unwrap().state);
            }
            if talk.open() && k % 60 == 0 {
                talk.key(winit::keyboard::KeyCode::Digit1, false);
            }
            talk.tick(&mut f, &mut n, &t.sc, dt);
            if let Some(p) = n.npcs.iter().find(|p| p.folk.as_ref().unwrap().talk) {
                let d = t.sc.place - p.scene.place;
                let w = yaw(d) - p.scene.world_facing();
                (near, turned) = (d.length(), w.sin().atan2(w.cos()).abs());
            }
            if k == frames / 2 + 240 {
                println!("RESULT after 8 s of talk: {near:.2} m apart, turned away by {:.0} degrees, still talking {}, knows {:?}", turned.to_degrees(), talk.open(), f.known);
                assert!(talk.open() && (0.7..2.4).contains(&near) && turned < 0.5 && f.known.len() == 1);
                talk.end(&mut n);
                t.sc.place_world(at, 0.0);
            }
            for p in &n.npcs {
                let q = p.folk.as_ref().unwrap();
                wall[2] += 1;
                pushed += q.push as u32;
                lost += (q.state == State::Ask && q.t > 2.0) as u32;
                if p.scene.settle.is_none() {
                    let o = towns::out(p.scene.place, p.scene.floor, 0.12, 1.6, 0.35).length();
                    wall[0] += (o > 0.05) as u32;
                    if o > 0.05 && k % 60 == 0 { println!("  WALL {:.1} s {} {:?} {:?} house {:?} floor {:.2} step {} of {} phys {} {:.2} m", k as f32 * dt, q.name, q.deed.what, q.state, q.house, p.scene.floor, q.at, q.route.len(), p.in_phys, o); }
                    deep = deep.max(o);
                    let e = worst.entry(q.who).or_default();
                    *e = e.max(o);
                }
                let g = world::terrain_h(p.scene.place.x, p.scene.place.y);
                let floor = towns::top(p.scene.place, p.scene.floor + 0.4).unwrap_or(f32::MIN).max(g);
                wall[1] += ((p.scene.floor - floor).abs() > 0.35) as u32;
                if (p.scene.floor - floor).abs() > 0.35 && k % 60 == 0 { println!("  OFF {:.1} s {} {:?} {:?} house {:?} floor {:.2} not {floor:.2}, ground {g:.2}, step {} of {} phys {} hero {:?}", k as f32 * dt, q.name, q.deed.what, q.state, q.house, p.scene.floor, q.at, q.route.len(), p.in_phys, p.hero_slot); }
                if seen.insert(q.who, (q.deed.what, q.state)) != Some((q.deed.what, q.state)) && ask("SAY", 0.0) > 0.0 {
                    println!("  {:6.1} s {} {:?} {:?} house {:?} {:.0?}", k as f32 * dt, q.name, q.deed.what, q.state, q.house, p.scene.place - at);
                }
            }
        }
        let hands: Vec<&String> = n.npcs.iter().flat_map(|p| p.scene.act.log.iter()).filter(|l| l.contains("door")).collect();
        println!("RESULT hands on doors, by those still there: {hands:?}");
        let mut how: HashMap<String, usize> = HashMap::new();
        for p in &n.npcs {
            let q = p.folk.as_ref().unwrap();
            *how.entry(format!("{:?} {:?}{}", q.deed.what, q.state, if p.scene.settle.is_some() { " (seat)" } else { "" })).or_default() += 1;
        }
        println!("RESULT {} at {}: {} there at the end, at most {most}, {} met; {:.1} ms a frame", b.places[place].name, f.time(), n.npcs.len(), seen.len(), ms / frames as f64);
        all.sort_by(|a: &f64, b| a.total_cmp(b));
        println!("RESULT frame: half under {:.1} ms, 95 of 100 under {:.1}, the longest {:.1}; the plans {:.2} ms, at most {slow:.1}", all[all.len() / 2], all[all.len() * 95 / 100], all[all.len() - 1], tick / frames as f64);
        println!("RESULT parts (choosing, player, others, bumps, physics, skin): {}", part.iter().map(|p| format!("{:.2} (most {:.0})", p.0 / frames as f32, p.1)).collect::<Vec<_>>().join(", "));
        println!("RESULT in walls {:.2} %, deepest {deep:.2} m; off the floor {:.2} %; pushing {:.2} %; waiting for a way {:.2} %", wall[0] as f32 * 100.0 / wall[2] as f32, wall[1] as f32 * 100.0 / wall[2] as f32, pushed as f32 * 100.0 / wall[2] as f32, lost as f32 * 100.0 / wall[2] as f32);
        println!("RESULT {how:?}");
        assert!(!n.npcs.is_empty());
    }
}
