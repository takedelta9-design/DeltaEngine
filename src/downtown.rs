// The living modern city on the card and underfoot: the ground of its streets (streets.rs, streets.wgsl), what stands along them (stands.rs, kit.rs,
// kit.wgsl), its buildings from outside (facades.rs, facade.wgsl), all of it out of one `City` of the world maker, or of its small sample.
//   What there is once: `Town` (the plan and what follows from it, for everybody) and `Drawn` (the same on the card). A city changes from year to year:
//   `change` puts another one in its place, whoever still holds the old one keeps it until then.
//   What each camera has of its own: `Eye`, which knows what that camera sees. pick, then shade and draw.
// Places in here count from the middle of the city, in metres, so that they are as fine at the edge of the world as in its middle.
use super::*;
use crate::facades::{self, Facades, House, Piece as Part, Wares};
use crate::kit::{self, Kind};
use crate::stands::{self, Stands, Thing};
use crate::streets::{self, Feet, Level, Plan, Told, Vert, SQUARE};
use crate::surfaces::Surfaces;
pub use crate::streets::Under;
use crate::towns::Look3;
use glam::{DVec2, Quat, Vec2};
use std::cell::RefCell;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, RwLock};
use worldsim::city::{City, Class};

// a Deed's house from here on is a building of the city, by its place in City::lots
pub const FLAT: u32 = 1 << 28;
pub fn flat(k: u32) -> Option<u32> {
    (FLAT..crate::doings::GROUND).contains(&k).then(|| k - FLAT)
}

pub struct Town {
    pub city: City,
    pub org: DVec2, // the middle of it, from the middle of the world
    pub level: Level,
    pub plan: Plan,
    pub stands: Stands,
    pub walls: Facades,
    ground: Feet,          // the ground for feet
    solid: Net<u32>,       // which of `bodies` lie there
    bodies: Vec<Body>,
    doors: Vec<(DVec2, Vec2)>, // see `door`, of every lot
    hollow: Vec<AtomicU64>, // of each house the storeys that have rooms (inside::open), a bit each
}
// what one can bump into: its middle, the way it lies, half of it, from what height to what height
#[derive(Clone, Copy)]
struct Body {
    mid: Vec2,
    way: Vec2,
    half: Vec2,
    low: f32,
    top: f32,
    house: Option<u32>, // a piece of this one
    rooms: u64,         // the storeys that can have rooms in it, a bit each: it is not there where they are open (Town::hollow)
    shops: u64,         // the same for those with shops to the street: they have walls of their own (shops.rs), always
}
// in `floors` (facade.wgsl): the rooms of a storey are drawn, and the shops to the street of the ground floor are
const ROOMS_IN: u32 = 1 << 31;
const SHOPS_IN: u32 = 1 << 30;
static TOWN: RwLock<Option<Arc<Town>>> = RwLock::new(None);
pub fn get() -> Option<Arc<Town>> {
    TOWN.read().unwrap().clone()
}
// the city of this world, if the world maker has made one
// sells: what a firm of the book has to sell
pub fn load(sells: &dyn Fn(u32) -> Option<Wares>) {
    let dir = landmap::dir();
    let dir: &std::path::Path = dir.as_ref();
    if get().is_some() || !dir.join("city.bin").exists() {
        return;
    }
    let t0 = Instant::now();
    match City::read(dir) {
        Ok(c) if c.nodes.is_empty() || c.streets.is_empty() => eprintln!("the city of this world has no streets, so there is none"),
        Ok(c) => {
            let t = Town::new(c, DVec2::ZERO, sells);
            println!("city: {} buildings, {} streets, {} things along them, after {:.1} s", t.city.lots.len(), t.city.streets.len(), t.stands.all.len(), t0.elapsed().as_secs_f32());
            change(t);
        }
        Err(e) => eprintln!("no city in this world: {e}"),
    }
}
// Before the first picture: what is on the card, and the map of where nothing grows (`towns::pack`), are worked out once from it.
// (`Town::new` takes a second or two for a large one)
pub fn change(t: Town) {
    *TOWN.write().unwrap() = Some(Arc::new(t));
}
// one made by hand, its middle at `at`
pub fn set(c: City, at: DVec2) {
    change(Town::new(c, at, &|f| Some(facades::wares_of(towns::made_trade(f)))));
}
// how high one stands there, on the land or on what the city has laid on it. A place as the simulation counts them
pub fn ground(x: f32, z: f32) -> f32 {
    get().map_or_else(|| world::terrain_h(x, z), |t| t.stood(Vec2::new(x, z)))
}
// what the city is made of under somebody's feet; None: they stand on something else
pub fn underfoot(p: Vec3) -> Option<Under> {
    get()?.under(p)
}

// so little room over the height of a step is none for somebody on their feet
const LOW: f32 = 1.1;
// what lies where, by squares
const CELL: f32 = 8.0;
struct Net<T>(std::collections::HashMap<(i32, i32), Vec<T>>);
impl<T: Copy> Net<T> {
    fn of(l: impl Iterator<Item = (Vec2, Vec2, T)>) -> Net<T> {
        let mut o = Net(Default::default());
        for (lo, hi, t) in l {
            let (a, b) = ((lo / CELL).floor(), (hi / CELL).floor());
            (a.x as i32..=b.x as i32).for_each(|i| (a.y as i32..=b.y as i32).for_each(|j| o.0.entry((i, j)).or_default().push(t)));
        }
        o
    }
    fn at(&self, p: Vec2) -> &[T] {
        let c = (p / CELL).floor();
        self.0.get(&(c.x as i32, c.y as i32)).map_or(&[], |l| l)
    }
}

impl Town {
    // from what the world maker wrote; its places count from `at`
    pub fn new(mut city: City, at: DVec2, sells: &dyn Fn(u32) -> Option<Wares>) -> Town {
        // the middle, in whole metres
        let (lo, hi) = city.nodes.iter().fold((DVec2::MAX, DVec2::MIN), |(a, b), n| { let p = DVec2::new(n.at.0 as f64, n.at.1 as f64); (a.min(p), b.max(p)) });
        let mid = ((lo + hi) * 0.5).round();
        let by = |p: &mut (f32, f32)| *p = ((p.0 as f64 - mid.x) as f32, (p.1 as f64 - mid.y) as f32);
        city.nodes.iter_mut().for_each(|n| by(&mut n.at));
        city.streets.iter_mut().flat_map(|s| &mut s.line).for_each(by);
        city.lots.iter_mut().for_each(|l| by(&mut l.at));
        city.areas.iter_mut().flat_map(|a| &mut a.edge).for_each(by);
        city.districts.iter_mut().for_each(|d| by(&mut d.at));
        let org = at + mid;
        let level = Level::of(&city, move |p| world::land_abs(org.x + p.x as f64, org.y + p.y as f64));
        let plan = streets::plan(&city, &level);
        let mut walls = facades::facades(&city, &level, (city.names.len() + stands::ADS.len()) as u32, sells);
        let mut stands = stands::stands(&city, &plan, &walls.shops, &level);
        stands.all.append(&mut walls.things);
        stands.lamps.append(&mut walls.lamps);
        let ground = Feet::of(&plan.mesh, |t| streets::carries(&city, t));
        let mut bodies: Vec<Body> = stands.all.iter().filter(|t| kit::tall(t.0) > 0.0).map(|(kind, t)| Body { mid: Vec2::new(t.at[0], t.at[2]), way: Vec2::from_angle(t.turn), half: kit::footprint(*kind) * t.size, low: t.at[1], top: t.at[1] + kit::tall(*kind) * t.size, house: None, rooms: 0, shops: 0 }).collect();
        for (n, (h, r)) in walls.houses.iter().zip(&walls.of).enumerate() {
            let way = Vec2::from_angle(h.at[3]);
            let l = &walls.main[r[0].start as usize..r[0].end as usize];
            let which = crate::within::rooms_in(h, l);
            let house = Some(n as u32);
            let mine = walls.fronts(n as u32);
            // (what lies behind and between the shops is of stone until it has rooms)
            if let (Some(a), Some(p)) = (mine.first(), which[0].map(|k| &l[k])) {
                let (lo, hi) = (Vec2::new(p.lo[0], p.lo[2]), Vec2::new(p.hi[0], p.hi[2]));
                let behind = (lo, Vec2::new(hi.x, a.lo.y));
                let between = mine.get(1).map(|b| (Vec2::new(a.hi.x, a.lo.y), Vec2::new(b.lo.x, b.hi.y)));
                bodies.extend(Some(behind).into_iter().chain(between).filter(|b| (b.1 - b.0).min_element() > 0.05).map(|(lo, hi)| Body { mid: Vec2::new(h.at[0], h.at[2]) + way.rotate((lo + hi) * 0.5), way, half: (hi - lo) * 0.5, low: h.at[1], top: h.at[1] + h.half[2], house, rooms: 1, shops: 0 }));
            }
            bodies.extend(l.iter().enumerate().map(|(k, p)| {
                let rooms = which.iter().take(64).enumerate().fold(0u64, |a, w| a | ((*w.1 == Some(k)) as u64) << w.0);
                let (lo, hi) = (Vec2::new(p.lo[0], p.lo[2]), Vec2::new(p.hi[0], p.hi[2]));
                Body { mid: Vec2::new(h.at[0], h.at[2]) + way.rotate((lo + hi) * 0.5), way, half: (hi - lo) * 0.5, low: h.at[1] + p.lo[1], top: h.at[1] + if p.inset == [0; 4] { p.hi[1] } else { (p.lo[1] + p.hi[1]) * 0.5 }, house, rooms, shops: if mine.is_empty() { 0 } else { rooms & 1 } }
            }));
        }
        bodies.extend(plan.walls.iter().map(|w| Body { mid: (w.a + w.b) * 0.5, way: (w.b - w.a).normalize_or(Vec2::X), half: Vec2::new(w.a.distance(w.b) * 0.5 + 0.02, 0.1), low: w.low, top: w.top, house: None, rooms: 0, shops: 0 }));
        let solid = Net::of(bodies.iter().enumerate().map(|(k, b)| {
            let r = Vec2::new((b.way.x * b.half.x).abs() + (b.way.y * b.half.y).abs(), (b.way.y * b.half.x).abs() + (b.way.x * b.half.y).abs()) + 0.6;
            (b.mid - r, b.mid + r, k as u32)
        }));
        let hollow = walls.houses.iter().map(|_| AtomicU64::new(0)).collect();
        let mut t = Town { city, org, level, plan, stands, walls, ground, solid, bodies, doors: vec![], hollow };
        t.doors = t.city.lots.iter().map(|l| {
            let out = Vec2::from_angle(l.way).perp();
            let p = Vec2::from(l.front()) + out * 0.9;
            let p = p + t.floor(p).map_or(Vec2::ZERO, |y| t.out(p, y, 0.3, 1.8, 0.5));
            (t.org + p.as_dvec2(), out)
        }).collect();
        t
    }
    // the houses closer than r to a place of the world, and how far off each is
    pub fn houses_near(&self, p: DVec2, r: f32) -> Vec<(f32, u32)> {
        let p = self.mine(p);
        let gap = |h: &House| { let q = Vec2::from_angle(h.at[3]).back(p - Vec2::new(h.at[0], h.at[2])).abs() - Vec2::new(h.half[0], h.half[1]); q.max(Vec2::ZERO).length() };
        self.walls.houses.iter().enumerate().map(|(n, h)| (gap(h), n as u32)).filter(|h| h.0 < r).collect()
    }
    // whether a storey has its rooms: walls, floors and doors to walk between in place of a block of stone (inside.rs)
    pub fn hollow(&self, house: u32, j: u8) -> bool {
        self.hollow[house as usize].load(Relaxed) >> j.min(63) & 1 != 0
    }
    pub fn open(&self, house: u32, j: u8) {
        self.hollow[house as usize].fetch_or(1 << j.min(63), Relaxed);
    }
    // what there is of a body, from what height to what height: without the storeys that have rooms
    fn parts_of<'a>(&'a self, b: &'a Body) -> impl Iterator<Item = (f32, f32)> + 'a {
        let gone = match b.house { Some(n) if b.rooms != 0 => b.rooms & self.hollow[n as usize].load(Relaxed) | b.shops, _ => 0 };
        let (base, high) = match b.house { Some(n) if gone != 0 => { let h = &self.walls.houses[n as usize]; (h.at[1], h.half[2]) } _ => (0.0, 0.0) };
        let mut from = b.low;
        (0..=64 - gone.leading_zeros()).filter_map(move |j| {
            let last = j > 63 || gone >> j == 0;
            if !last && gone >> j & 1 == 0 {
                return None;
            }
            let part = (from, if last { b.top } else { base + j as f32 * high });
            from = base + (j + 1) as f32 * high;
            (part.1 > part.0 + 0.01).then_some(part)
        })
    }
    // does this place of the world lie on the ground of the city
    pub fn holds(&self, p: DVec2) -> bool {
        self.floor(self.mine(p)).is_some()
    }
    // a place of the city, from one of the world (the world closes on itself)
    pub fn mine(&self, p: DVec2) -> Vec2 {
        towns::off(self.org, p)
    }
    // ---- for feet
    // how high the ground of the city lies there, where it has any
    pub fn floor(&self, p: Vec2) -> Option<f32> {
        self.ground.top(&self.plan.mesh, p, f32::MAX)
    }
    // the same for a place as the simulation counts them, or how high the land is
    fn stood(&self, p: Vec2) -> f32 {
        let land = world::terrain_h(p.x, p.y);
        self.floor(self.mine(world::to_abs2(p))).map_or(land, |h| h.max(land))
    }
    // ---- for what drives. Places from the middle of the city
    // how high it lies there, in the city or beside it
    pub fn high(&self, p: Vec2) -> f32 {
        self.stood(world::to_local2(self.org + p.as_dvec2()))
    }
    // whether that is where vehicles go
    pub fn on_road(&self, p: Vec2) -> bool {
        self.ground.under(&self.plan.mesh, p, f32::MAX).is_some_and(|u| matches!(u.1 & 255, streets::ROAD | streets::CROSSING))
    }
    // the ground for wheels and hooves
    pub fn rolls(&self, p: Vec2) -> crate::drive::Under {
        use crate::drive::Road;
        let land = || { let q = world::to_local2(self.org + p.as_dvec2()); world::land(q.x, q.y) };
        match self.ground.under(&self.plan.mesh, p, f32::MAX) {
            Some((y, tag)) => crate::drive::Under { y, what: match streets::made_of(&self.city, tag) {
                Under::Asphalt | Under::Concrete => Road::Asphalt,
                Under::Setts | Under::Cobbles => Road::Setts,
                Under::Flags => Road::Slabs,
                Under::Gravel | Under::Rails => Road::Gravel,
                Under::Earth => Road::Earth,
                Under::Grass => Road::Grass,
                Under::Water => Road::Water,
            } },
            None => { let (y, water) = land(); crate::drive::Under { y, what: if water > y + 0.1 { Road::Water } else { Road::Grass } } }
        }
    }
    // what stands there and does not give way
    pub fn walls_near(&self, p: Vec2, r: f32) -> Vec<crate::drive::Block> {
        let n = (r / CELL).ceil() as i32;
        let mut have: Vec<u32> = (-n..=n).flat_map(|i| (-n..=n).map(move |j| Vec2::new(i as f32, j as f32) * CELL)).flat_map(|d| self.solid.at(p + d).iter().copied()).collect();
        have.sort_unstable();
        have.dedup();
        let near = have.iter().map(|k| (*k, &self.bodies[*k as usize])).filter(|b| b.1.mid.distance(p) < r + b.1.half.length());
        near.flat_map(|(k, b)| self.parts_of(b).map(move |(low, high)| crate::drive::Block {
            at: b.mid.as_dvec2(), way: b.way, half: b.half, low, high, what: if b.house.is_some() { crate::cars::Struck::Wall } else { crate::cars::Struck::Thing(k) }, holds: f32::MAX, vel: Vec2::ZERO,
        })).collect()
    }
    // what it is made of under feet, wheels and hooves at p; None: they are on something else
    fn under(&self, p: Vec3) -> Option<Under> {
        let (y, tag) = self.ground.under(&self.plan.mesh, self.mine(world::to_abs2(Vec2::new(p.x, p.z))), p.y + 0.3)?;
        (p.y - y < 0.25).then(|| streets::made_of(&self.city, tag))
    }
    // the highest thing to stand on that is not above `most`
    pub fn top(&self, p: Vec2, most: f32) -> Option<f32> {
        let on = self.solid.at(p).iter().map(|k| &self.bodies[*k as usize]).filter(|b| { let q = b.way.back(p - b.mid); q.x.abs() <= b.half.x && q.y.abs() <= b.half.y }).flat_map(|b| self.parts_of(b).map(|p| p.1));
        // (where a slope begins a little over the land nobody fits in under it: up they go. In a river one may well be under a bridge)
        let low = self.floor(p).filter(|h| *h <= most || *h < most + LOW && !self.level.wet(p));
        let cars = crate::fleet::with(|f| f.top(p, most));
        on.filter(|h| *h <= most).chain(low).chain(cars).max_by(f32::total_cmp)
    }
    // how far somebody round has to move to be clear of everything: see towns::out
    pub fn out(&self, p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
        let mut by = Vec2::ZERO;
        for k in self.solid.at(p) {
            let b = &self.bodies[*k as usize];
            if b.top > y + step && b.low < y + tall && self.parts_of(b).any(|p| p.1 > y + step && p.0 < y + tall) {
                by += b.way.rotate(towns::push_out(b.way.back(p + by - b.mid), b.half, r));
            }
        }
        by + crate::fleet::with(|f| f.out(p + by, y, r, tall, step))
    }
    // how far along a ray the first thing is
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> Option<f32> {
        let mut best = None;
        let mut last = None;
        // (through every square on the way)
        let flat = Vec2::new(d.x, d.z).length();
        let n = (far.min(200.0) * flat / (CELL * 0.5)).ceil() as usize;
        for i in 0..=n {
            let t = if flat > 0.0 { i as f32 * CELL * 0.5 / flat } else { 0.0 };
            let p = Vec2::new(o.x + d.x * t, o.z + d.z * t);
            let c = (p / CELL).floor();
            if last == Some(c) {
                continue;
            }
            last = Some(c);
            for k in self.solid.at(p) {
                let b = &self.bodies[*k as usize];
                let (q, w) = (b.way.back(Vec2::new(o.x, o.z) - b.mid), b.way.back(Vec2::new(d.x, d.z)));
                for (low, top) in self.parts_of(b) {
                    best = towns::into_box(Vec3::new(q.x, o.y, q.y), Vec3::new(w.x, d.y, w.y), Vec3::new(-b.half.x, low, -b.half.y), Vec3::new(b.half.x, top, b.half.y), best.unwrap_or(far)).or(best);
                }
            }
            if best.is_some_and(|b| b < t) {
                break;
            }
        }
        crate::fleet::with(|f| f.hit(o, d, best.unwrap_or(far))).or(best)
    }
    // ---- for those who live there
    // Before the door of a building, on the pavement, and which way its front looks: there people come out of buildings that have no
    // rooms (car parks), and go in again
    pub fn door(&self, lot: u32) -> Option<(DVec2, Vec2)> {
        self.doors.get(lot as usize).copied()
    }
    // where the homes and businesses of the book are in it: by their numbers the building, as a place in a Deed
    pub fn flats(&self) -> [std::collections::HashMap<u32, u32>; 2] {
        let of = |f: fn(&worldsim::city::Unit) -> u32| self.city.units.iter().filter(|u| f(u) != worldsim::city::NONE).map(|u| (f(u), FLAT + u.lot)).collect();
        [of(|u| u.home), of(|u| u.firm)]
    }
    // places on its pavements round one, none nearer than `from` and none further than `to`
    pub fn pavements(&self, round: DVec2, from: f32, to: f32) -> Vec<DVec2> {
        let me = self.mine(round);
        let mut o = vec![];
        for s in self.city.streets.iter().filter(|s| s.class != Class::Motorway && s.pave > 0.8) {
            let long: f32 = s.line.windows(2).map(|l| Vec2::from(l[0]).distance(Vec2::from(l[1]))).sum();
            if Vec2::from(s.line[0]).distance(me) > to + long {
                continue;
            }
            for (k, side) in (0..(long / 12.0) as i32).flat_map(|k| [(k, -1.0), (k, 1.0)]) {
                let p = streets::place(s, k as f32 * 12.0 + 6.0, side * (s.half + s.pave * 0.5));
                if (from..to).contains(&p.distance(me)) && self.floor(p).is_some_and(|y| self.out(p, y, 0.35, 1.8, 0.5) == Vec2::ZERO) {
                    o.push(self.org + p.as_dvec2());
                }
            }
        }
        o
    }
    // whether there is room for something with that reach; None: it is not on the ground of the city
    pub fn free(&self, p: DVec2, r: f32) -> Option<bool> {
        let p = self.mine(p);
        self.floor(p).map(|y| self.out(p, y, r, 1.8, 0.5) == Vec2::ZERO)
    }
    // what is in the way of somebody on their feet there: the middle, the way it lies, half of it, and whether it is a part of a house
    pub fn obstacles(&self, at: DVec2, r: f32) -> Vec<(Vec2, Vec2, Vec2, bool)> {
        let me = self.mine(at);
        let near = self.bodies.iter().filter(|b| b.mid.distance(me) < r + b.half.length());
        near.filter(|b| { let y = self.level.at(b.mid); b.low < y + 1.6 && b.top > y + 0.5 }).map(|b| (b.mid - me, b.way, b.half, b.house.is_some())).collect()
    }
    // its roadways and pavements there: from where to where, from the place asked for, how wide the half of the roadway is and how wide a pavement
    pub fn roads(&self, at: DVec2, r: f32) -> Vec<(Vec2, Vec2, f32, f32)> {
        let me = self.mine(at);
        let l = self.city.streets.iter().filter(|s| s.class != Class::Motorway).flat_map(|s| s.line.windows(2).map(move |l| (Vec2::from(l[0]) - me, Vec2::from(l[1]) - me, s.half, s.pave)));
        l.filter(|l| ((l.0 + l.1) * 0.5).length() < r + l.0.distance(l.1) * 0.5 + l.2 + l.3).collect()
    }
    // the middle of every piece of its streets that people walk along, from the middle of the world
    pub fn middles(&self) -> Vec<DVec2> {
        let on = self.city.streets.iter().filter(|s| !matches!(s.class, Class::Motorway));
        on.flat_map(|s| s.line.windows(2)).map(|l| self.org + ((Vec2::from(l[0]) + Vec2::from(l[1])) * 0.5).as_dvec2()).collect()
    }
    // all it covers, as rows as wide as `half` twice: there grows no grass and no tree of the land (towns::pack)
    pub fn paved(&self) -> Vec<(DVec2, DVec2, f32)> {
        // (narrow ones: where they reach over its edge the grass of the land is missing beside it)
        const WIDE: f32 = 4.0;
        let (c, half) = (&self.plan.cover, WIDE * 0.5 + 0.3);
        let n = (c.size() / WIDE).ceil();
        let at = |i: i32, j: i32| c.lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * WIDE;
        let has = |i: i32, j: i32| c.has(at(i, j));
        let mut o = vec![];
        for j in 0..n.y as i32 {
            let mut from = None;
            for i in 0..=n.x as i32 {
                let here = i < n.x as i32 && has(i, j);
                // (none longer than a map of what is built can say)
                if let Some(f) = from.filter(|f| !here || i - f >= 64) {
                    o.push((self.org + at(f, j).as_dvec2(), self.org + at(i - 1, j).as_dvec2(), half));
                    from = None;
                }
                if here && from.is_none() {
                    from = Some(i);
                }
            }
        }
        o
    }
    // what stands near a place, for the physics: middle, half its size, turned (inside::boxes). at: as the simulation counts places
    pub fn boxes(&self, at: Vec2, r: f32, o: &mut Vec<(Vec3, Vec3, Quat)>) {
        let p = self.mine(world::to_abs2(at));
        let mut have: Vec<u32> = vec![];
        for i in -(r / CELL).ceil() as i32..=(r / CELL).ceil() as i32 {
            for j in -(r / CELL).ceil() as i32..=(r / CELL).ceil() as i32 {
                have.extend(self.solid.at(p + Vec2::new(i as f32, j as f32) * CELL));
            }
        }
        have.sort();
        have.dedup();
        for b in have.iter().map(|k| &self.bodies[*k as usize]).filter(|b| b.mid.distance(p) < r + b.half.length()) {
            let m = at + b.mid - p;
            o.extend(self.parts_of(b).map(|(low, top)| (Vec3::new(m.x, (low + top) * 0.5, m.y), Vec3::new(b.half.x, (top - low) * 0.5, b.half.y), Quat::from_rotation_y(-b.way.to_angle()))));
        }
    }
    // what throws a shadow where rays are traced, the nearest first: houses, then crowns and trunks of trees, shelters, cabinets. See towns::rayed, which has the shapes. day: of the year
    pub fn rayed(&self, eye: DVec2, half: f32, day: f32, most: usize, o: &mut Vec<(usize, [f32; 12], u32)>) {
        let me = self.mine(eye);
        let mut near: Vec<(f32, usize)> = self.walls.houses.iter().enumerate().map(|(k, h)| (Vec2::new(h.at[0], h.at[2]).distance(me) - Vec2::new(h.half[0], h.half[1]).length(), k)).filter(|h| h.0 < half).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, k) in near {
            let h = &self.walls.houses[k];
            let (x, z, (s, c)) = ((eye.x + (h.at[0] - me.x) as f64) as f32, (eye.y + (h.at[2] - me.y) as f64) as f32, h.at[3].sin_cos());
            for f in self.walls.forms(k) {
                let (m, r) = ((f.lo + f.hi) * 0.5, (f.hi - f.lo) * 0.5);
                // (a ridge that runs from front to back: the same shape a quarter round)
                let (rx, rz, s2, c2) = if f.across { (r.z, r.x, c, -s) } else { (r.x, r.z, s, c) };
                o.push((f.shape, [c2 * rx, 0.0, -s2 * rz, x + c * m.x - s * m.z, 0.0, r.y * 2.0, 0.0, h.at[1] + f.lo.y, s2 * rx, 0.0, c2 * rz, z + s * m.x + c * m.z], towns::ray_tag(f.tone) | if f.shape == 1 { 0x20_0000 } else { 0 }));
            }
            if o.len() > most * 2 / 3 {
                break;
            }
        }
        let mut l: Vec<(f32, &(Kind, Thing))> = self.stands.all.iter().filter(|t| kit::crown(t.0).is_some() || kit::tall(t.0) > 1.0 && kit::footprint(t.0).max_element() > 0.3).map(|t| (Vec2::new(t.1.at[0], t.1.at[2]).distance(me), t)).filter(|t| t.0 < half).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, (kind, t)) in l {
            let (x, z) = ((eye.x + (t.at[0] - me.x) as f64) as f32, (eye.y + (t.at[2] - me.y) as f64) as f32);
            let mut put = |hx: f32, hz: f32, y0: f32, high: f32, turn: f32, tag: u32| { let (s, c) = turn.sin_cos(); o.push((0, [c * hx, 0.0, -s * hz, x, 0.0, high, 0.0, t.at[1] + y0, s * hx, 0.0, c * hz, z], tag)) };
            match kit::crown(*kind) {
                // (two boxes across one another are round enough for a shadow. Most leaves are outside of them, or they would lie in their own shadow; without
                // leaves there is only the trunk: leaves_left in kit.wgsl)
                Some((wide, low, high)) => {
                    let (w, h, tag) = (wide * t.size, high - low, towns::ray_tag([0.05, 0.10, 0.03]));
                    if (107.0..311.0).contains(&day) {
                        put(w * 0.48, w * 0.48, (low + h * 0.18) * t.size, h * 0.64 * t.size, t.turn, tag);
                        put(w * 0.42, w * 0.42, (low + h * 0.12) * t.size, h * 0.76 * t.size, t.turn + 0.785, tag);
                    }
                    put(0.13 * t.size, 0.13 * t.size, 0.0, low * t.size, t.turn, towns::ray_tag([0.10, 0.08, 0.06]));
                }
                // (its walls are glass)
                None if *kind == Kind::Shelter => { let f = kit::footprint(*kind) * t.size; put(f.x, f.y, 2.4 * t.size, 0.1 * t.size, t.turn, towns::ray_tag([0.2, 0.2, 0.2])) }
                None => { let f = kit::footprint(*kind) * t.size; put(f.x, f.y, 0.0, kit::tall(*kind) * t.size, t.turn, towns::ray_tag([0.2, 0.2, 0.2])) }
            }
            if o.len() + 3 > most {
                break;
            }
        }
    }
}
// what `rotate` does, undone
trait Back {
    fn back(self, p: Vec2) -> Vec2;
}
impl Back for Vec2 {
    fn back(self, p: Vec2) -> Vec2 {
        Vec2::new(self.x, -self.y).rotate(p)
    }
}

// ---- how much of the sky the houses leave open over the ground: what makes a narrow street darker than a square
const OPEN: f32 = 4.0;
struct Open {
    lo: Vec2,
    n: (usize, usize),
    px: Vec<[u16; 4]>,
}
fn open_sky(c: &City, level: &Level) -> Open {
    let (lo, hi) = c.nodes.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), n| (a.min(Vec2::new(n.at.0, n.at.1)), b.max(Vec2::new(n.at.0, n.at.1))));
    let (lo, hi) = (((lo - 60.0) / OPEN).floor() * OPEN, hi + 60.0);
    let n = ((hi - lo) / OPEN).ceil();
    let n = (n.x as usize + 1, n.y as usize + 1);
    // how high it is built on every square
    let mut high = vec![0.0f32; n.0 * n.1];
    for l in &c.lots {
        let (s, co) = l.way.sin_cos();
        let r = Vec2::new(l.half.0, l.half.1).length();
        let (a, b) = ((Vec2::new(l.at.0 - r, l.at.1 - r) - lo) / OPEN, (Vec2::new(l.at.0 + r, l.at.1 + r) - lo) / OPEN);
        for j in a.y.max(0.0) as usize..=(b.y.max(0.0) as usize).min(n.1 - 1) {
            for i in a.x.max(0.0) as usize..=(b.x.max(0.0) as usize).min(n.0 - 1) {
                let p = lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * OPEN - Vec2::new(l.at.0, l.at.1);
                if (co * p.x + s * p.y).abs() <= l.half.0 && (-s * p.x + co * p.y).abs() <= l.half.1 {
                    high[j * n.0 + i] = high[j * n.0 + i].max(l.storeys as f32 * l.high);
                }
            }
        }
    }
    let at = |i: i32, j: i32| if i < 0 || j < 0 || i >= n.0 as i32 || j >= n.1 as i32 { 0.0 } else { high[j as usize * n.0 + i as usize] };
    let mut o = vec![[0.0f32; 2]; n.0 * n.1];
    let mut rows: Vec<(usize, &mut [[f32; 2]])> = o.chunks_mut(n.0).enumerate().collect();
    worldsim::each(&mut rows, |(j, row)| {
        for (i, v) in row.iter_mut().enumerate() {
            if at(i as i32, *j as i32) > 0.0 {
                *v = [-1.0, 0.0];
                continue;
            }
            // sixteen ways, up to 110 m
            let (mut sum, mut most) = (0.0, 0.0f32);
            for k in 0..16 {
                let d = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0);
                let mut up = 0.0f32;
                for r in [1.0f32, 2.0, 3.0, 4.5, 6.5, 9.0, 13.0, 19.0, 27.0] {
                    let h = at((i as f32 + d.x * r).round() as i32, (*j as f32 + d.y * r).round() as i32);
                    up = up.max(h / (r * OPEN - 1.0));
                    if r < 8.0 {
                        most = most.max(h);
                    }
                }
                sum += 1.0 / (1.0 + up * up);
            }
            *v = [sum / 16.0, most];
        }
    });
    // under the houses: what their walls have in front of them
    for _ in 0..3 {
        let was = o.clone();
        for j in 0..n.1 as i32 {
            for i in 0..n.0 as i32 {
                let k = j as usize * n.0 + i as usize;
                if was[k][0] < 0.0 {
                    let l: Vec<[f32; 2]> = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].iter().map(|d| (i + d.0, j + d.1)).filter(|p| p.0 >= 0 && p.1 >= 0 && p.0 < n.0 as i32 && p.1 < n.1 as i32).map(|p| was[p.1 as usize * n.0 + p.0 as usize]).filter(|v| v[0] >= 0.0).collect();
                    if !l.is_empty() {
                        o[k] = [l.iter().map(|v| v[0]).sum::<f32>() / l.len() as f32, l.iter().map(|v| v[1]).sum::<f32>() / l.len() as f32];
                    }
                }
            }
        }
    }
    let px = o.iter().enumerate().map(|(k, v)| {
        let p = lo + Vec2::new((k % n.0) as f32 + 0.5, (k / n.0) as f32 + 0.5) * OPEN;
        [half(v[0].max(0.0)), half(v[1]), half(level.at(p)), 0]
    }).collect();
    Open { lo, n, px }
}
// a number of 16 bits
fn half(v: f32) -> u16 {
    if v.abs() < 6.2e-5 {
        return 0;
    }
    let b = v.to_bits();
    ((b >> 16) & 0x8000) as u16 | ((((b >> 23) & 255) as i32 - 112).clamp(0, 31) as u16) << 10 | ((b >> 13) & 0x3ff) as u16
}

// ---- names, as the signs have them
pub const NAME: (usize, usize) = (256, 56); // of one, in points
// (each with whether it is written as they did in the old days)
fn names(gpu: &Gpu, l: &[(String, bool)]) -> wgpu::TextureView {
    let bold = ["C:/Windows/Fonts/seguisb.ttf", "C:/Windows/Fonts/arialbd.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"];
    let serif = ["C:/Windows/Fonts/georgiab.ttf", "C:/Windows/Fonts/timesbd.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"];
    let font = |l: &[&str]| l.iter().chain(&ui_gpu::FONTS).find_map(|f| std::fs::read(f).ok()).and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
    let fonts = [font(&bold), font(&serif)];
    // (no higher than any card can have it)
    let rows = l.len().div_ceil(8).clamp(1, 8192 / NAME.1);
    let (w, h) = (NAME.0 * 8, (rows * NAME.1).next_multiple_of(64));
    let mut px = vec![0u8; w * h];
    for (k, (s, old)) in l.iter().enumerate().take(8 * (8192 / NAME.1)) {
        let Some(f) = &fonts[*old as usize] else { break };
        let wide = |size: f32| s.chars().map(|c| f.metrics(c, size).advance_width).sum::<f32>();
        let size = (34.0 * (NAME.0 as f32 - 22.0) / wide(34.0).max(1.0)).min(34.0);
        let mut x = (NAME.0 as f32 - wide(size)) * 0.5;
        let (ox, oy) = (k % 8 * NAME.0, k / 8 * NAME.1);
        let base = NAME.1 as f32 * 0.5 + size * 0.36;
        for c in s.chars() {
            let (m, b) = f.rasterize(c, size);
            let (gx, gy) = ((x + m.xmin as f32).round() as i32, (base - m.ymin as f32 - m.height as f32).round() as i32);
            for j in 0..m.height as i32 {
                for i in 0..m.width as i32 {
                    let (a, e) = (gx + i, gy + j);
                    if (0..NAME.0 as i32).contains(&a) && (0..NAME.1 as i32).contains(&e) {
                        let p = &mut px[(oy + e as usize) * w + ox + a as usize];
                        *p = (*p).max(b[(j * m.width as i32 + i) as usize]);
                    }
                }
            }
            x += m.advance_width;
        }
    }
    // smaller ones for farther away, as long as the names stay apart
    let mut levels = vec![(w, h, px)];
    while levels.len() < 5 {
        let (w, h, p) = levels.last().unwrap();
        let (a, b) = (w / 2, h / 2);
        let q = (0..a * b).map(|k| { let (x, y) = (k % a * 2, k / a * 2); ((p[y * w + x] as u32 + p[y * w + x + 1] as u32 + p[(y + 1) * w + x] as u32 + p[(y + 1) * w + x + 1] as u32) / 4) as u8 }).collect();
        levels.push((a, b, q));
    }
    texture(gpu, "names of the city", wgpu::TextureFormat::R8Unorm, 1, &levels.iter().map(|l| (l.0, l.1, &l.2[..])).collect::<Vec<_>>())
}
// a picture with its smaller ones; each point takes so many bytes
fn texture(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, bytes: usize, levels: &[(usize, usize, &[u8])]) -> wgpu::TextureView {
    let size = |l: &(usize, usize, &[u8])| wgpu::Extent3d { width: l.0 as u32, height: l.1 as u32, depth_or_array_layers: 1 };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: size(&levels[0]), mip_level_count: levels.len() as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    for (k, l) in levels.iter().enumerate() {
        gpu.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &t, mip_level: k as u32, origin: Default::default(), aspect: wgpu::TextureAspect::All }, l.2, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((l.0 * bytes) as u32), rows_per_image: Some(l.1 as u32) }, size(l));
    }
    t.create_view(&Default::default())
}

// ---- the lamps, by squares
const LAMPS: f32 = 16.0;
fn lamp_squares(l: &[stands::Lamp]) -> ([f32; 4], Vec<u32>) {
    let (lo, hi) = l.iter().fold((Vec2::ZERO, Vec2::ONE), |(a, b), l| { let p = Vec2::new(l.at[0], l.at[2]); (a.min(p - l.at[3]), b.max(p + l.at[3])) });
    let lo = (lo / LAMPS).floor() * LAMPS;
    let n = ((hi - lo).max_element() / LAMPS).ceil().max(1.0) as usize;
    let mut cells: Vec<Vec<u32>> = vec![vec![]; n * n];
    for (k, l) in l.iter().enumerate() {
        let p = (Vec2::new(l.at[0], l.at[2]) - lo) / LAMPS;
        let r = l.at[3] / LAMPS;
        for j in (p.y - r).max(0.0) as usize..=((p.y + r) as usize).min(n - 1) {
            for i in (p.x - r).max(0.0) as usize..=((p.x + r) as usize).min(n - 1) {
                let near = p.clamp(Vec2::new(i as f32, j as f32), Vec2::new(i as f32 + 1.0, j as f32 + 1.0));
                if near.distance(p) < r {
                    cells[j * n + i].push(k as u32);
                }
            }
        }
    }
    let mut o = vec![0u32; n * n + 1];
    for (k, c) in cells.iter().enumerate() {
        o[k] = o.len() as u32;
        o.extend(c);
    }
    o[n * n] = o.len() as u32;
    // (the end of one square is where the next begins)
    ([lo.x, lo.y, LAMPS, n as f32], o)
}

// ---- on the card
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    org: [f32; 4],
    grid: [f32; 4],
    sky: [f32; 4],
    now: [f32; 4],
}
pub struct Drawn {
    town: Arc<Town>,
    kit: kit::Kit,
    surfaces: Surfaces,
    uniform: wgpu::Buffer,
    lamps: wgpu::Buffer,
    cells: wgpu::Buffer,
    sky: wgpu::TextureView,
    names: wgpu::TextureView,
    ground: (wgpu::Buffer, wgpu::Buffer),
    pieces: Vec<Piece>,
    ways: wgpu::Buffer,
    first: wgpu::Buffer,
    shapes: (wgpu::Buffer, wgpu::Buffer),
    things: wgpu::Buffer,
    squares: Vec<(Vec3, f32, Range<u32>)>, // the things, by squares
    list: Vec<(Kind, Vec3, f32)>,          // each with its place and size, in the order of `things`
    houses: wgpu::Buffer,
    floors: wgpu::Buffer,
    lights: wgpu::Buffer,
    parts: [wgpu::Buffer; 3],                    // walls and roofs, what is drawn near by only, railings
    blocks: Vec<(Vec3, f32, [Range<u32>; 3])>,   // the same by squares
    of: Vec<Range<u32>>,                         // which walls and roofs are those of a house
    rooms: RefCell<Vec<(u32, u32, u32)>>,        // the storeys whose rooms are drawn: house, storey, and which bits that puts into `floors`
    corners: wgpu::Buffer,
    hour: std::cell::Cell<f32>,                  // for which the windows are lit
    pipe_part: wgpu::RenderPipeline,
    pipe_cut: [wgpu::RenderPipeline; 2], // walls and things as seen from above, where what is in the way is left out
    cut: std::cell::Cell<bool>,
    pipe_rail: wgpu::RenderPipeline,
    pipe_glass: wgpu::RenderPipeline,
    pipe_part_casc: wgpu::RenderPipeline,
    pipe_part_sun: wgpu::RenderPipeline,
    pipe_ground: wgpu::RenderPipeline,
    pipe_kit: wgpu::RenderPipeline,
    pipe_kit_casc: wgpu::RenderPipeline,
    pipe_kit_sun: wgpu::RenderPipeline,
    cars: cardraw::Drawn,
    bytes: u64,
}
// what is drawn together: the ball round it, its triangles
struct Piece {
    mid: Vec3,
    wide: f32,
    i: Range<u32>,
}
pub fn sources() -> [(&'static str, String); 3] {
    let common = include_str!("city.wgsl");
    [("city streets", format!("{common}\n{}", include_str!("streets.wgsl"))), ("city things", format!("{common}\n{}", include_str!("kit.wgsl"))), ("city buildings", format!("{common}\n{}", include_str!("facade.wgsl")))]
}
fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}
impl Drawn {
    pub fn new(gpu: &Gpu, l: &Look3) -> Option<Drawn> {
        let town = get()?;
        let d = &gpu.device;
        let mut bytes = Surfaces::bytes();
        let mut init = |label, data: &[u8], usage| { bytes += data.len() as u64; d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: if data.is_empty() { &[0u8; 64] } else { data }, usage }) };
        // ---- the ground, by squares that lie beside one another
        let m = &town.plan.mesh;
        let square = |t: &[u32]| { let p = t.iter().map(|k| Vec3::from(m.v[*k as usize].at)).sum::<Vec3>() / 3.0; ((p.x / SQUARE).floor() as i32, (p.z / SQUARE).floor() as i32) };
        let mut l3: Vec<(u32, [u32; 3])> = m.i.chunks(3).map(|t| (curve(square(t)), [t[0], t[1], t[2]])).collect();
        l3.sort_by_key(|t| t.0);
        let mut pieces: Vec<Piece> = vec![];
        let mut at = 0u32;
        for g in l3.chunk_by(|a, b| a.0 == b.0) {
            let (lo, hi) = g.iter().flat_map(|t| t.1).map(|k| Vec3::from(m.v[k as usize].at)).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p)));
            pieces.push(Piece { mid: (lo + hi) * 0.5, wide: (hi - lo).length() * 0.5, i: at..at + g.len() as u32 * 3 });
            at += g.len() as u32 * 3;
        }
        // (points in the order they are asked for: the card has them at hand)
        let mut order = vec![u32::MAX; m.v.len()];
        let mut v: Vec<Vert> = Vec::with_capacity(m.v.len());
        let i: Vec<u32> = l3.iter().flat_map(|t| t.1).map(|k| { let o = &mut order[k as usize]; if *o == u32::MAX { *o = v.len() as u32; v.push(m.v[k as usize]) } *o }).collect();
        let ground = (init("city ground", bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX), init("city ground triangles", bytemuck::cast_slice(&i), wgpu::BufferUsages::INDEX));
        let c = &town.city;
        let told: Vec<Told> = c.streets.iter().zip(&town.plan.laid).enumerate().map(|(k, (s, l))| streets::told_street(s, l, k as u32, c.year)).chain(c.lots.iter().map(|l| streets::told_yard(l, c.year))).chain(c.areas.iter().enumerate().map(|(k, a)| streets::told_area(a, k as u32))).collect();
        let ways = init("city ways", bytemuck::cast_slice(&told), wgpu::BufferUsages::STORAGE);
        let first = init("city ways begin", bytemuck::cast_slice(&[c.streets.len() as u32, (c.streets.len() + c.lots.len()) as u32, 0, 0]), wgpu::BufferUsages::UNIFORM);
        // ---- the things, by squares as well
        let kit = kit::make();
        let shapes = (init("city shapes", bytemuck::cast_slice(&kit.v), wgpu::BufferUsages::VERTEX), init("city shapes triangles", bytemuck::cast_slice(&kit.i), wgpu::BufferUsages::INDEX));
        let (squares, list, all) = town.by_squares();
        let things = init("city things", bytemuck::cast_slice(&all), wgpu::BufferUsages::STORAGE);
        // ---- the buildings, by squares
        let (blocks, houses, parts, of) = town.blocks();
        let store = wgpu::BufferUsages::STORAGE;
        let houses = init("city houses", bytemuck::cast_slice(&houses), store);
        let floors = init("city floors", bytemuck::cast_slice(&town.walls.floors), store | wgpu::BufferUsages::COPY_DST);
        let lights = init("city windows", bytemuck::cast_slice(&facades::lights(&town.walls.units, 12.0, c.year)), store | wgpu::BufferUsages::COPY_DST);
        let parts = [0, 1, 2].map(|k| init("city buildings", bytemuck::cast_slice(&parts[k]), wgpu::BufferUsages::VERTEX));
        let corners: Vec<u16> = (0..6u16).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|c| f * 4 + c)).collect();
        let corners = init("city corners", bytemuck::cast_slice(&corners), wgpu::BufferUsages::INDEX);
        // ---- light
        let (grid, cells) = lamp_squares(&town.stands.lamps);
        let lamps = init("city lamps", bytemuck::cast_slice(&town.stands.lamps), wgpu::BufferUsages::STORAGE);
        let cells = init("city lamp squares", bytemuck::cast_slice(&cells), wgpu::BufferUsages::STORAGE);
        let open = open_sky(c, &town.level);
        let sky = texture(gpu, "city sky", wgpu::TextureFormat::Rgba16Float, 8, &[(open.n.0, open.n.1, bytemuck::cast_slice(&open.px))]);
        // (the names of streets stand on enamel plates, and before those on painted ones)
        let all: Vec<(String, bool)> = c.names.iter().map(|n| (n.clone(), c.year < 1900)).chain(stands::ADS.iter().map(|n| (n.to_string(), false))).chain(facades::SIGNS.iter().map(|s| (s.1.to_string(), s.2 == 0))).collect();
        let names = names(gpu, &all);
        let u = Uniform { org: [town.org.x as f32, 0.0, town.org.y as f32, 0.0], grid, sky: [open.lo.x, open.lo.y, 1.0 / (open.n.0 as f32 * OPEN), 1.0 / (open.n.1 as f32 * OPEN)], now: [12.0, c.year as f32, 0.0, 0.0] };
        let uniform = init("city", bytemuck::bytes_of(&u), wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        bytes += open.px.len() as u64 * 8 + (NAME.0 * NAME.1 * (c.names.len() + stands::ADS.len() + facades::SIGNS.len())) as u64 * 4 / 3;
        // ---- programs
        let [street, thing, building] = sources().map(|(label, s)| shader(gpu, label, &s));
        let pipe = |label: &str, m: &wgpu::ShaderModule, vs: &str, fs: Option<&str>, buffers: &[Option<wgpu::VertexBufferLayout>], depth: Option<wgpu::DepthStencilState>, cull: Option<wgpu::Face>| {
            // (glass lies over what is there already)
            let glass = fs.is_some_and(|f| f.ends_with("_glass"));
            let targets = [Some(wgpu::ColorTargetState { format: l.fmt, blend: glass.then_some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: if glass { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL } })];
            let lit = fs.is_some_and(|f| !f.ends_with("_dark"));
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: depth,
                multisample: if lit { l.ms } else { Default::default() },
                fragment: fs.map(|fs| wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: if lit { &targets } else { &[] } }),
                multiview_mask: None,
                cache: None,
            })
        };
        let dark = |bias| Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias });
        let ga = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Uint32];
        let gb = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ga })];
        let ka = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4, 3 => Unorm16x2];
        let kb = [
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<kit::Point>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ka }),
            Some(wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![4 => Uint32] }),
        ];
        let pipe_ground = pipe("city ground", &street, "vs_ground", Some("fs_ground"), &gb, l.depth.clone(), None);
        let pipe_kit = pipe("city things", &thing, "vs_kit", Some("fs_kit"), &kb, l.depth.clone(), None);
        let pipe_kit_casc = pipe("city things shadow", &thing, "vs_kit_casc", Some("fs_kit_dark"), &kb, dark(wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), None);
        let pipe_kit_sun = pipe("city things near shadow", &thing, "vs_kit_sun", Some("fs_kit_dark"), &kb, dark(Default::default()), None);
        let pa = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Unorm16x4, 4 => Uint32x2];
        let pb = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Part>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &pa })];
        let back = Some(wgpu::Face::Back);
        let pipe_part = pipe("city buildings", &building, "vs_facade", Some("fs_facade"), &pb, l.depth.clone(), back);
        let pipe_rail = pipe("city railings", &building, "vs_facade", Some("fs_facade_holes"), &pb, l.depth.clone(), None);
        let glass = l.depth.clone().map(|d| wgpu::DepthStencilState { depth_write_enabled: Some(false), ..d });
        let pipe_glass = pipe("city glass", &building, "vs_facade", Some("fs_facade_glass"), &pb, glass, back);
        let pipe_cut = [pipe("city buildings from above", &building, "vs_facade", Some("fs_facade_cut"), &pb, l.depth.clone(), None), pipe("city things from above", &thing, "vs_kit", Some("fs_kit_cut"), &kb, l.depth.clone(), None)];
        let pipe_part_casc = pipe("city buildings shadow", &building, "vs_facade_casc", None, &pb, dark(wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), None);
        let pipe_part_sun = pipe("city buildings near shadow", &building, "vs_facade_sun", None, &pb, dark(Default::default()), None);
        let cars = cardraw::Drawn::new(gpu, l);
        bytes += cars.bytes;
        Some(Drawn { cars, houses, floors, lights, parts, blocks, of, rooms: Default::default(), cut: Default::default(), pipe_cut, pipe_glass, corners, hour: 12.0.into(), pipe_part, pipe_rail, pipe_part_casc, pipe_part_sun, town, kit, surfaces: Surfaces::new(gpu), uniform, lamps, cells, sky, names, ground, pieces, ways, first, shapes, things, squares, list, pipe_ground, pipe_kit, pipe_kit_casc, pipe_kit_sun, bytes })
    }
    // What is drawn from now on of the rooms behind the windows, in place of what is painted there. shops: the houses whose shops to the street are; storeys: the storeys
    // on which everything else is. cut: seen from above; seen: the house that is open then, counted from 1
    pub fn open(&self, q: &wgpu::Queue, shops: &[u32], storeys: &[(u32, u8)], cut: bool, seen: f32) {
        self.cut.set(cut);
        q.write_buffer(&self.uniform, 56, bytemuck::bytes_of(&seen));
        let w = &self.town.walls;
        let mut l: Vec<(u32, u32, u32)> = shops.iter().map(|n| (*n, 0, SHOPS_IN)).collect();
        for (lot, j) in storeys {
            // (a house without shops has all of its ground floor behind one front)
            let on = if *j == 0 && w.fronts(*lot).is_empty() { ROOMS_IN | SHOPS_IN } else { ROOMS_IN };
            match l.iter_mut().find(|r| (r.0, r.1) == (*lot, *j as u32)) { Some(r) => r.2 |= on, None => l.push((*lot, *j as u32, on)) }
        }
        let mut now = self.rooms.borrow_mut();
        let tell = |(lot, j, _): (u32, u32, u32), on: u32| { let k = (w.houses[lot as usize].id[1] + j) as usize; q.write_buffer(&self.floors, k as u64 * 4, bytemuck::bytes_of(&(w.floors[k] | on))) };
        now.iter().filter(|r| !l.iter().any(|k| (k.0, k.1) == (r.0, r.1))).for_each(|r| tell(*r, 0));
        l.iter().filter(|r| !now.contains(r)).for_each(|r| tell(*r, r.2));
        *now = l;
    }
    // what all of it takes on the card
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    // windows go bright and dark with the hour, a few each time
    fn tell(&self, q: &wgpu::Queue, hour: f32) {
        if (hour - self.hour.get()).abs() > 0.05 {
            self.hour.set(hour);
            q.write_buffer(&self.uniform, 48, bytemuck::bytes_of(&hour));
            q.write_buffer(&self.lights, 0, bytemuck::cast_slice(&facades::lights(&self.town.walls.units, hour, self.town.city.year)));
        }
    }
    // the light of the city: what every surface of it asks for (city.wgsl)
    fn light(&self) -> Vec<wgpu::BindGroupEntry<'_>> {
        let tv = wgpu::BindingResource::TextureView;
        let mut l = vec![entry(300, self.uniform.as_entire_binding()), entry(301, self.lamps.as_entire_binding()), entry(302, self.cells.as_entire_binding()), entry(307, tv(&self.sky))];
        l.extend(self.surfaces.entries());
        l
    }
}
impl Town {
    // the things in the order they lie on the card, and which of them are in one square
    fn by_squares(&self) -> (Vec<(Vec3, f32, Range<u32>)>, Vec<(Kind, Vec3, f32)>, Vec<Thing>) {
        let mut l: Vec<(u32, u32)> = self.stands.all.iter().enumerate().map(|(k, t)| (curve(((t.1.at[0] / SQUARE).floor() as i32, (t.1.at[2] / SQUARE).floor() as i32)), k as u32)).collect();
        l.sort_by_key(|t| t.0);
        let mut o = vec![];
        let mut at = 0;
        for g in l.chunk_by(|a, b| a.0 == b.0) {
            let (lo, hi) = g.iter().map(|t| Vec3::from(self.stands.all[t.1 as usize].1.at)).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p)));
            o.push(((lo + hi) * 0.5, (hi - lo).length() * 0.5 + 11.0, at..at + g.len() as u32));
            at += g.len() as u32;
        }
        let all = l.iter().map(|t| self.stands.all[t.1 as usize]);
        (o, all.clone().map(|(k, t)| (k, t.at.into(), t.size)).collect(), all.map(|t| t.1).collect())
    }
}
type Blocks = Vec<(Vec3, f32, [Range<u32>; 3])>;
impl Town {
    // the buildings in the order they lie on the card: which pieces are in one square, all buildings, all pieces, which walls and roofs are those of a building
    fn blocks(&self) -> (Blocks, Vec<House>, [Vec<Part>; 3], Vec<Range<u32>>) {
        let w = &self.walls;
        let from = [&w.main, &w.near, &w.holes];
        let mut l: Vec<(u32, usize)> = w.houses.iter().enumerate().map(|(k, h)| (curve(((h.at[0] / SQUARE).floor() as i32, (h.at[2] / SQUARE).floor() as i32)), k)).collect();
        l.sort_by_key(|t| t.0);
        let mut to: [Vec<Part>; 3] = Default::default();
        let mut o = vec![];
        let mut of = vec![0..0; w.houses.len()];
        for g in l.chunk_by(|a, b| a.0 == b.0) {
            let begin = [0, 1, 2].map(|k| to[k].len() as u32);
            let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
            for (_, h) in g {
                let at = Vec3::from_slice(&w.houses[*h].at);
                of[*h] = to[0].len() as u32..(to[0].len() + w.of[*h][0].len()) as u32;
                for k in 0..3 {
                    let r = &w.of[*h][k];
                    let l = &from[k][r.start as usize..r.end as usize];
                    to[k].extend(l);
                    for p in l {
                        // (however it is turned)
                        let wide = p.lo[0].abs().max(p.hi[0].abs()).hypot(p.lo[2].abs().max(p.hi[2].abs()));
                        lo = lo.min(at + Vec3::new(-wide, p.lo[1], -wide));
                        hi = hi.max(at + Vec3::new(wide, p.hi[1], wide));
                    }
                }
            }
            o.push(((lo + hi) * 0.5, (hi - lo).length() * 0.5, [0, 1, 2].map(|k| begin[k]..to[k].len() as u32)));
        }
        (o, w.houses.clone(), to, of)
    }
}
// squares that lie side by side get numbers side by side (Hilbert's curve), so that what is seen is few long stretches
fn curve(c: (i32, i32)) -> u32 {
    let (mut x, mut y) = ((c.0 + 512).clamp(0, 1023) as u32, (c.1 + 512).clamp(0, 1023) as u32);
    let mut d = 0;
    let mut s = 512;
    while s > 0 {
        let (rx, ry) = ((x & s > 0) as u32, (y & s > 0) as u32);
        d += s * s * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                (x, y) = (1023 - x, 1023 - y);
            }
            (x, y) = (y, x);
        }
        s /= 2;
    }
    d
}

// ---- a camera
// which shape, from which place of the list, how many
type Lot = (usize, u32, u32);
#[derive(Default)]
struct Seen {
    ground: Vec<Range<u32>>,
    things: Vec<Lot>,
    casc: [Vec<Lot>; 3],
    parts: [Vec<Range<u32>>; 3],
    dark: [[Vec<Range<u32>>; 2]; 3], // what throws a shadow into each map: walls, and what is on them
}
fn join(l: &mut Vec<Range<u32>>, r: &Range<u32>) {
    match l.last_mut() {
        _ if r.is_empty() => {}
        Some(l) if l.end == r.start => l.end = r.end,
        _ => l.push(r.clone()),
    }
}
pub struct Eye {
    ground: crate::view::Bound,
    kit: crate::view::Bound,
    kit_casc: Vec<crate::view::Bound>,
    kit_sun: Vec<crate::view::Bound>,
    part: crate::view::Bound,
    rail: crate::view::Bound,
    glass: crate::view::Bound,
    cut: [crate::view::Bound; 2],
    part_casc: Vec<crate::view::Bound>,
    part_sun: Vec<crate::view::Bound>,
    suns: [wgpu::Buffer; 2],
    which: wgpu::Buffer, // the things it sees, shape by shape
    queue: wgpu::Queue,
    seen: RefCell<Seen>,
    cars: cardraw::Eye,
}
// the four sides of what a camera sees; places are counted from it
pub fn sides(vp: Mat4) -> [Vec4; 4] {
    let r = vp.transpose();
    [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis].map(|p| p / p.truncate().length())
}
impl Eye {
    pub fn new(gpu: &Gpu, c: &Drawn, l: &Look3) -> Eye {
        let d = &gpu.device;
        let ub = |label, data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("city"), layout: &p.get_bind_group_layout(0), entries: e });
        let g0 = entry(0, l.g.as_entire_binding());
        let g1 = g0.clone();
        let light = c.light();
        let ground = group(&c.pipe_ground, &[&[g0.clone(), entry(320, c.ways.as_entire_binding()), entry(321, c.first.as_entire_binding())][..], &light, l.scene].concat());
        let things = [&[g0.clone(), entry(308, wgpu::BindingResource::TextureView(&c.names)), entry(330, c.things.as_entire_binding())][..], &light.iter().filter(|e| e.binding != 304).cloned().collect::<Vec<_>>(), l.scene].concat();
        let kit = group(&c.pipe_kit, &things);
        // (leaves have holes in their shadow as well)
        let dark: Vec<_> = light.iter().filter(|e| [300, 303, 305, 306].contains(&e.binding)).cloned().chain([g0, entry(330, c.things.as_entire_binding())]).collect();
        let which: Vec<wgpu::Buffer> = (0..3u32).map(|k| ub("city cascade", bytemuck::cast_slice(&[k, 0, 0, 0]))).collect();
        let kit_casc = which.iter().map(|w| group(&c.pipe_kit_casc, &[&dark[..], &[entry(309, w.as_entire_binding())]].concat())).collect();
        let suns = [0, 1].map(|_| ub("city sun", &[0u8; 64]));
        let kit_sun = suns.iter().map(|s| group(&c.pipe_kit_sun, &[&dark[..], &[entry(310, s.as_entire_binding())]].concat())).collect();
        let wall = [&[g1.clone(), entry(308, wgpu::BindingResource::TextureView(&c.names)), entry(340, c.houses.as_entire_binding()), entry(341, c.floors.as_entire_binding()), entry(342, c.lights.as_entire_binding())][..], &light, l.scene].concat();
        let cut = [group(&c.pipe_cut[0], &wall), group(&c.pipe_cut[1], &things)];
        let (part, rail, glass) = (group(&c.pipe_part, &wall), group(&c.pipe_rail, &wall), group(&c.pipe_glass, &wall.iter().filter(|e| e.binding != 308).cloned().collect::<Vec<_>>()));
        let dim = [g1, entry(300, c.uniform.as_entire_binding()), entry(340, c.houses.as_entire_binding())];
        let part_casc = which.iter().map(|w| group(&c.pipe_part_casc, &[&dim[..], &[entry(309, w.as_entire_binding())]].concat())).collect();
        let part_sun = suns.iter().map(|s| group(&c.pipe_part_sun, &[&dim[1..], &[entry(0, l.g.as_entire_binding()), entry(310, s.as_entire_binding())]].concat())).collect();
        let which = d.create_buffer(&wgpu::BufferDescriptor { label: Some("city things seen"), size: (c.town.stands.all.len().max(16) * 4 * 4) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let cars = cardraw::Eye::new(gpu, &c.cars, l, &light, &c.uniform);
        Eye { cars, ground, kit, cut, kit_casc, kit_sun, part, rail, glass, part_casc, part_sun, suns, which, queue: gpu.queue.clone(), seen: Default::default() }
    }
    // what this camera sees. eye from the middle of the world, vp for places counted from it
    pub fn pick(&self, c: &Drawn, eye: glam::DVec3, vp: Mat4, far: f32) {
        let me = towns::off(c.town.org, DVec2::new(eye.x, eye.z));
        let me = Vec3::new(me.x, eye.y as f32, me.y);
        let sides = sides(vp);
        let sees = |mid: Vec3, wide: f32| sides.iter().all(|s| s.dot((mid - me).extend(1.0)) > -wide);
        crate::fleet::with(|f| self.cars.pick(&c.cars, f.seen(), me, &sides, far));
        let mut o = self.seen.borrow_mut();
        o.ground.clear();
        for p in c.pieces.iter().filter(|p| p.mid.distance(me) - p.wide < far && sees(p.mid, p.wide)) {
            join(&mut o.ground, &p.i);
        }
        c.tell(&self.queue, lamps::hour());
        self.queue.write_buffer(&c.uniform, 60, bytemuck::bytes_of(&lamps::round()));
        o.parts = Default::default();
        o.dark = Default::default();
        for (mid, wide, r) in &c.blocks {
            let gap = mid.distance(me) - wide;
            if gap < far && sees(*mid, *wide) {
                (0..3).filter(|k| gap < [f32::MAX, 380.0, 200.0][*k]).for_each(|k| join(&mut o.parts[k], &r[k]));
            }
            for k in (0..3).filter(|k| gap < [130.0, 330.0, 1100.0][*k]) {
                join(&mut o.dark[k][0], &r[0]);
                if k < 2 {
                    join(&mut o.dark[k][1], &r[1]);
                }
            }
        }
        // the things: near and far shapes, for the picture and for each map of the sun
        let kinds = Kind::ALL.len();
        let mut lists: Vec<Vec<u32>> = vec![vec![]; kinds * kit::LODS * 4];
        for (mid, wide, r) in &c.squares {
            let gap = mid.distance(me) - wide;
            if gap > 2300.0f32.min(far) {
                continue;
            }
            let seen = sees(*mid, *wide);
            if !seen && gap > 450.0 {
                continue;
            }
            for k in r.clone() {
                let (kind, p, size) = c.list[k as usize];
                let m = &c.kit.models[kind as usize];
                let away = p.distance(me);
                let lod = m.swap.iter().filter(|s| away > **s * size.max(0.5)).count();
                if seen && away < m.reach * size.max(0.4) && sees(p, m.wide * size) {
                    lists[kind as usize * kit::LODS + lod].push(k);
                }
                // small things have no shadow worth the work farther off
                let long = [130.0f32, 260.0, 700.0];
                let high = m.wide * size;
                for (n, reach) in long.iter().enumerate() {
                    if away < *reach && high > [0.0, 1.3, 5.0][n] {
                        lists[(kinds * (n + 1) + kind as usize) * kit::LODS + lod.max(n)].push(k);
                    }
                }
            }
        }
        let mut at = 0u32;
        let mut put = |l: &[Vec<u32>], o: &mut Vec<Lot>| {
            o.clear();
            for (k, l) in l.iter().enumerate().filter(|l| !l.1.is_empty()) {
                o.push((k, at, l.len() as u32));
                at += l.len() as u32;
            }
        };
        let n = kinds * kit::LODS;
        put(&lists[..n], &mut o.things);
        (0..3).for_each(|c| put(&lists[n * (c + 1)..n * (c + 2)], &mut o.casc[c]));
        let flat: Vec<u32> = lists.concat();
        if !flat.is_empty() {
            self.queue.write_buffer(&self.which, 0, bytemuck::cast_slice(&flat));
        }
    }
    fn things(&self, c: &Drawn, p: &mut wgpu::RenderPass, l: &[Lot]) {
        p.set_vertex_buffer(0, c.shapes.0.slice(..));
        p.set_vertex_buffer(1, self.which.slice(..));
        p.set_index_buffer(c.shapes.1.slice(..), wgpu::IndexFormat::Uint32);
        for (k, at, n) in l {
            let (a, b) = c.kit.models[k / kit::LODS].lods[k % kit::LODS];
            p.draw_indexed(a..a + b, 0, *at..at + n);
        }
    }
    // pieces of buildings: each is one box
    fn parts(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize, l: &[Range<u32>]) {
        p.set_vertex_buffer(0, c.parts[k].slice(..));
        p.set_index_buffer(c.corners.slice(..), wgpu::IndexFormat::Uint16);
        l.iter().for_each(|r| p.draw_indexed(0..36, 0, r.clone()));
    }
    pub fn draw(&self, c: &Drawn, p: &mut wgpu::RenderPass) {
        let o = self.seen.borrow();
        if !o.parts[0].is_empty() {
            p.set_pipeline(if c.cut.get() { &c.pipe_cut[0] } else { &c.pipe_part });
            p.set_bind_group(0, if c.cut.get() { &self.cut[0] } else { &self.part }, &[]);
            self.parts(c, p, 0, &o.parts[0]);
            self.parts(c, p, 1, &o.parts[1]);
        }
        if !o.parts[2].is_empty() {
            p.set_pipeline(&c.pipe_rail);
            p.set_bind_group(0, &self.rail, &[]);
            self.parts(c, p, 2, &o.parts[2]);
        }
        if !o.things.is_empty() {
            p.set_pipeline(if c.cut.get() { &c.pipe_cut[1] } else { &c.pipe_kit });
            p.set_bind_group(0, if c.cut.get() { &self.cut[1] } else { &self.kit }, &[]);
            self.things(c, p, &o.things);
        }
        if !o.ground.is_empty() {
            p.set_pipeline(&c.pipe_ground);
            p.set_bind_group(0, &self.ground, &[]);
            p.set_vertex_buffer(0, c.ground.0.slice(..));
            p.set_index_buffer(c.ground.1.slice(..), wgpu::IndexFormat::Uint32);
            o.ground.iter().for_each(|r| p.draw_indexed(r.clone(), 0, 0..1));
        }
        self.cars.draw(&c.cars, p);
    }
    // the glass of the vehicles and the light of their lamps, after everything that can be seen through them; and how far they moved
    pub fn clear(&self, c: &Drawn, p: &mut wgpu::RenderPass) {
        self.cars.clear(&c.cars, p);
    }
    pub fn trail(&self, d: &wgpu::Device, c: &Drawn, e: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, to: &wgpu::TextureView) {
        self.cars.trail(d, &c.cars, e, depth, to);
    }
    // the glass before the rooms, when those are drawn
    pub fn glass(&self, c: &Drawn, p: &mut wgpu::RenderPass) {
        let mut l: Vec<u32> = c.rooms.borrow().iter().map(|r| r.0).collect();
        l.sort_unstable();
        l.dedup();
        if !l.is_empty() {
            p.set_pipeline(&c.pipe_glass);
            p.set_bind_group(0, &self.glass, &[]);
            self.parts(c, p, 0, &l.iter().map(|h| c.of[*h as usize].clone()).collect::<Vec<_>>());
        }
    }
    // into a cascade of the shadow maps
    pub fn shade(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize) {
        self.cars.shade(&c.cars, p, k);
        let o = self.seen.borrow();
        if !o.casc[k].is_empty() {
            p.set_pipeline(&c.pipe_kit_casc);
            p.set_bind_group(0, &self.kit_casc[k], &[]);
            self.things(c, p, &o.casc[k]);
        }
        p.set_pipeline(&c.pipe_part_casc);
        p.set_bind_group(0, &self.part_casc[k], &[]);
        (0..2).for_each(|n| self.parts(c, p, n, &o.dark[k][n]));
    }
    // into a map of the sun at close range (see towns::Homes::cast)
    pub fn sun(&self, q: &wgpu::Queue, k: usize, m: Mat4) {
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        self.cars.sun(q, k, m);
    }
    // what stands in the streets, whose trees move in the wind
    pub fn cast(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize) {
        self.cars.cast(&c.cars, p, k);
        let o = self.seen.borrow();
        if !o.casc[0].is_empty() {
            p.set_pipeline(&c.pipe_kit_sun);
            p.set_bind_group(0, &self.kit_sun[k], &[]);
            self.things(c, p, &o.casc[0]);
        }
    }
    // the houses: they stand still, and what they throw is kept (near.rs)
    pub fn cast_houses(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize) {
        let o = self.seen.borrow();
        p.set_pipeline(&c.pipe_part_sun);
        p.set_bind_group(0, &self.part_sun[k], &[]);
        (0..2).for_each(|n| self.parts(c, p, n, &o.dark[0][n]));
    }
    // what the last picture took: how many draws, how many triangles
    pub fn counted(&self, c: &Drawn) -> (u32, u64) {
        let o = self.seen.borrow();
        let things = |l: &[Lot]| l.iter().map(|(k, _, n)| c.kit.models[k / kit::LODS].lods[k % kit::LODS].1 as u64 / 3 * *n as u64).sum::<u64>();
        let parts = o.parts.iter().map(|l| l.iter().map(|r| r.len() as u64 * 12).sum::<u64>()).sum::<u64>();
        ((o.ground.len() + o.things.len() + o.parts.iter().map(Vec::len).sum::<usize>()) as u32, o.ground.iter().map(|r| (r.len() / 3) as u64).sum::<u64>() + things(&o.things) + parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // across a street and along it there is ground everywhere, with a step at the kerb that anybody can take
    #[test]
    fn feet_and_things() {
        if !look::by_hand("downtown::tests::feet_and_things") { return; }
        let t = Town::new(City::sample(), DVec2::new(1000.0, 1000.0), &|_| None);
        let at = |p: Vec2| t.floor(p).unwrap_or_else(|| panic!("no ground at {p:?}"));
        let steps = |from: Vec2, to: Vec2| {
            let n = (from.distance(to) / 0.05) as usize;
            (0..n).map(|k| at(from.lerp(to, k as f32 / n as f32))).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
        };
        // over a street away from its crossings, over all the stripes there are, and through the middle of a crossing
        let (kerb, open) = (steps(Vec2::new(60.0, -60.0), Vec2::new(60.0, -28.0)), steps(Vec2::new(-20.0, -44.0), Vec2::new(20.0, -44.0)));
        let stripes: Vec<f32> = t.city.streets.iter().zip(&t.plan.laid).flat_map(|(s, l)| (0..2).filter_map(|e| l.stripes(e)).map(move |(a, b)| { let u = s.half + s.pave - 0.1; (streets::place(s, -u, (a + b) * 0.5), streets::place(s, u, (a + b) * 0.5)) })).map(|(a, b)| steps(a, b)).collect();
        let let_down = stripes.iter().copied().fold(0.0, f32::max);
        println!("the kerb {kerb:.3} m, let down {let_down:.3} m at {} places, on the crossing {open:.3} m", stripes.len());
        assert!((0.11..0.16).contains(&kerb) && stripes.len() > 20 && let_down < 0.05 && open < 0.02);
        // what stands there is in the way of people, of rays from above and from far beside it, and of falling things
        let one = t.stands.all.iter().find(|c| c.0 == Kind::Cabinet).expect("a cabinet");
        let p = Vec2::new(one.1.at[0], one.1.at[2]);
        let body = t.bodies.iter().find(|b| b.mid == p).expect("its body");
        let y = at(p);
        assert!(t.out(p + Vec2::new(0.1, 0.0), y, 0.25, 1.8, 0.35).length() > 0.3, "somebody stands in a cabinet");
        let high = kit::tall(Kind::Cabinet) * one.1.size;
        assert!(t.hit(Vec3::new(p.x, y + 5.0, p.y), Vec3::NEG_Y, 20.0).is_some_and(|d| (d - 5.0 + high).abs() < 0.1));
        let mut boxes = vec![];
        t.boxes(world::to_local2(t.org + p.as_dvec2()), 3.0, &mut boxes);
        assert!(boxes.iter().any(|b| (b.0.y + b.1.y - body.top).abs() < 0.01));
        // a ray along the pavement, from three squares away
        let way = Vec2::from_angle(one.1.turn);
        let far = [way, -way].map(|w| { let a = p + w * 25.0; t.hit(Vec3::new(a.x, y + 0.5, a.y), Vec3::new(-w.x, 0.0, -w.y), 40.0) });
        assert!(far.iter().all(|d| d.is_some_and(|d| d < 25.0)), "{far:?}");
        assert!((t.top(p, y + 3.0).unwrap() - body.top).abs() < 0.01 && (t.top(p, y + 0.3).unwrap() - y).abs() < 0.01);
    }
    // Whoever is set down in the city stands on it, not on the land under it, and it is what it looks like
    #[test]
    fn set_down_on_a_pavement() {
        if !look::by_hand("downtown::tests::set_down_on_a_pavement") { return; }
        let t = Town::new(City::sample(), DVec2::new(1000.0, 1000.0), &|_| None);
        let (mut n, mut high) = (0, 0);
        for (s, l) in t.city.streets.iter().zip(&t.plan.laid).filter(|s| s.0.pave > 1.0 && s.1.to - s.1.from > 12.0) {
            for (k, x) in (0..4).flat_map(|k| [-1.0f32, 1.0].map(|x| (k, x))) {
                let v = l.from + (l.to - l.from) * (0.3 + 0.13 * k as f32);
                let put = |u: f32| { let q = world::to_local2(t.org + streets::place(s, u, v).as_dvec2()); Vec3::new(q.x, t.stood(q), q.y) };
                let (p, r) = (put(x * (s.half + s.pave * 0.5)), put(x * s.half * 0.3));
                let land = world::terrain_h(p.x, p.z);
                let up = t.level.at(t.mine(world::to_abs2(Vec2::new(p.x, p.z))));
                assert!(p.y >= land && (p.y - up - streets::STEP).abs() < 0.06, "set down at {} where the pavement is at {up} and the land at {land}", p.y);
                assert_eq!(t.under(p), Some(Under::Flags));
                assert!(matches!(t.under(r), Some(Under::Asphalt | Under::Setts)) && t.under(r + Vec3::Y).is_none());
                (n, high) = (n + 1, high + (p.y > land + 0.5) as usize);
            }
        }
        println!("{n} places on pavements, {high} of them more than half a metre over the land");
        assert!(n >= 100);
    }
}
