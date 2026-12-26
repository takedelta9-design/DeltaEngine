// What the people of the world built, in the world itself: the houses and businesses that stand today, the streets between them, the paths to the
// next place and their bridges. All of it comes from people.bin, the same as on the map (atlas.rs), so what the map shows is there.
//   - homes.wgsl draws the buildings and the bridges
//   - the programs that choose places for trees, plants, stones and grass look up what is built (`built` in common.wgsl, from `pack`)
//   - nobody walks through a wall: `top`, `out` and `hit` are asked by stage.rs, and `near` gives the same walls to the physics and to the rays
// Far away a house is a box with a roof, a door and windows painted on. Near by it has rooms: inside.rs makes them from houses.rs, rooms.rs draws them.
use super::*;
use crate::build::{self, Mass, Opening, OVER};
use crate::pipes::Keeps;
use glam::{DVec2, Vec2};
use std::collections::HashMap;
use worldsim::people::book::Book;
use worldsim::people::{roads, trades};

const LONG: f64 = 262144.0;
const SQ: f64 = 32.0; // squares in which is written down what stands near
const PART: f64 = 1024.0; // what is drawn together
const SMALL: f64 = 128.0; // the same, of the pieces seen near by only
const FINE: f32 = 140.0; // how far those are drawn
const DECK: f32 = 1.9; // half as wide as a bridge
pub const DUE: u32 = 1 << 30; // from here on count the buildings that do not stand yet
pub const FIRM: u32 = 0x5a5a_0000; // the number of a business is mixed with this

// Something that stands still and can be bumped into
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub at: DVec2,   // from the middle of the world
    pub along: Vec2, // the way of its long side; its front looks to the right of that
    pub half: Vec2,
    pub foot: f32,
    pub eave: f32,
    pub ridge: f32,
    pub hip: f32,  // how much of the roof's ends slopes: 0 a gable, 1 sloped all round
    pub rise: f32, // a bridge: how much higher its far end is
    pub deck: bool,
    pub paint: [f32; 3], // the wall, and the roof
    pub cover: [f32; 3],
    pub k: u32,                              // its place in the list
    pub inner: Option<crate::houses::Inside>, // a house: what it tells its plan
    pub shop: u32, // a shop on the ground floor of a building of the city: which of Facades::shops, else NO_SHOP. What one sees from outside is the building
}
pub const NO_SHOP: u32 = u32::MAX;
pub const A_FLAT: u32 = u32::MAX - 1; // of `Solid::shop`: a home, an office or the stairs of a house of the city (Towns::flat)
impl Solid {
    // a house that stands by itself, with a yard and a way to its door
    pub fn alone(&self) -> bool {
        !self.deck && self.inner.is_some() && self.shop == NO_SHOP
    }
    pub fn floor(&self) -> f32 {
        self.foot + self.inner.map_or(0.0, |i| i.deep)
    }
    // a place of its own (along, towards its back) as the simulation counts it, and a way
    pub fn place(&self, q: Vec2) -> Vec2 {
        world::to_local2(self.at) + self.turn(q)
    }
    pub fn turn(&self, q: Vec2) -> Vec2 {
        self.along * q.x + self.back() * q.y
    }
    // a place as this one sees it: along, and towards its back
    pub fn mine(&self, p: DVec2) -> Vec2 {
        let d = p - self.at;
        let w = |v: f64| ((v + LONG * 0.5).rem_euclid(LONG) - LONG * 0.5) as f32;
        let d = Vec2::new(w(d.x), w(d.y));
        Vec2::new(d.dot(self.along), d.dot(self.back()))
    }
    pub fn back(&self) -> Vec2 {
        Vec2::new(-self.along.y, self.along.x)
    }
    fn lift(&self, u: f32) -> f32 {
        self.rise * 0.5 * u / self.half.x
    }
    // how high its top is there
    pub fn roof(&self, q: Vec2) -> f32 {
        if self.deck {
            return self.eave + self.lift(q.x);
        }
        let side = self.ridge - (self.ridge - self.eave) * (q.y.abs() / self.half.y).min(1.0);
        let (end, slope) = self.ends();
        side.min(self.ridge - (q.x.abs() - end).max(0.0) * slope)
    }
    // where along it the ridge ends, from the middle, and how steeply the roof falls from there (build.wgsl: roof_point)
    fn ends(&self) -> (f32, f32) {
        let deep = self.half.y.min(self.half.x * 0.85);
        if self.hip > 0.0 { (self.half.x - deep * self.hip, (self.ridge - self.eave) / deep) } else { (self.half.x, 0.0) }
    }
    // its corners, counted from a simulated place: for the physics
    pub fn corners(&self) -> Vec<Vec3> {
        let o = world::to_local2(self.at);
        let at = |u: f32, v: f32, y: f32| { let p = o + self.along * (u * self.half.x) + self.back() * (v * self.half.y); Vec3::new(p.x, y + if self.deck { self.lift(u * self.half.x) } else { 0.0 }, p.y) };
        let mut l: Vec<Vec3> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].iter().flat_map(|c| [at(c.0, c.1, self.foot), at(c.0, c.1, self.eave)]).collect();
        if self.ridge > self.eave + 0.05 {
            let end = self.ends().0 / self.half.x;
            l.extend([at(-end, 0.0, self.ridge), at(end, 0.0, self.ridge)]);
            // (where the slope over an end begins, between the eaves and the ridge)
            if self.hip > 0.0 && self.hip < 1.0 {
                let y = self.ridge - (self.ridge - self.eave) * self.hip;
                l.extend([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|c| at(c.0, c.1 * self.hip, y)));
            }
        }
        l
    }
}
// a building as homes.wgsl reads it (its Building)
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Inst {
    at: [f32; 3],
    way: f32,
    size: [f32; 4], // half as long, half as deep, height of the walls, height of the roof
    paint: [u8; 4], // square roots; a: how far the ground at the door lies under the floor, in 32nds of a metre
    cover: [u8; 4],
    open: u32,      // where its openings begin, and how many are on each of its four walls
    faces: u32,
    more: [f32; 4], // height of the floor over the foot, rise of a bridge, height of a storey, what it is + a number of its own
    facts: u32,     // build::Facts, packed
    soot: u32,      // 1: a smithy or works, black from its own smoke
    spare: [u32; 2],
}
#[cfg(test)]
pub const BUILDING: usize = std::mem::size_of::<Inst>(); // as large as homes.wgsl's Building
pub struct Towns {
    pub solids: Vec<Solid>,
    first: Vec<u32>, // where in `inst` each of them begins
    of: Vec<u32>,    // where in `masses` the pieces of each of `inst` begin, and one more: the end
    masses: Vec<Mass>, // of all buildings those seen from far, then those seen near by only
    fine: Vec<(DVec2, f32, f32, std::ops::Range<u32>)>, // like `parts`, in smaller squares
    openings: Vec<[u32; 4]>,
    near: HashMap<(i32, i32), Vec<u32>>,
    blocks: Vec<build::Block>,   // what is solid outside the walls, building by building
    block_of: Vec<u32>,          // where those of each begin, and one more: the end
    inst: Vec<Inst>,
    parts: Vec<(DVec2, f32, f32, std::ops::Range<u32>)>, // middle, how far it reaches, the middle of its height; which of `masses`
    items: Vec<Item>,
    pub places: Vec<(DVec2, f32)>, // where people live today, and how wide
    pub due: Vec<Solid>, // what will be built this year: nothing else is put there (works.rs draws it)
    pub graves: Vec<Option<Plot>>, // of every place of the book: where its dead lie
    flats: Vec<(crate::houses::Flat, [u32; 2])>, // the homes and businesses in the houses of a city: the last ones of `solids`, and where their windows are
    stories: HashMap<(i32, i32), Vec<u32>>,      // and which of them lie in a square
}
// a piece of ground: its front looks to the right of `along`, as that of a house does
#[derive(Clone, Copy, Debug)]
pub struct Plot {
    pub at: DVec2,
    pub along: Vec2,
    pub half: Vec2,
}
// a building told by hand (look.rs), where there is no book
pub struct Made1 {
    pub at: Vec2,             // from the middle of the world
    pub way: f32,             // as Spot has it: which way its long side runs
    pub half: Vec2,
    pub trade: Option<usize>, // none: a home
    pub most: u32,            // a business: how many work there
    pub seed: u32,
}
// the town of a scene made by hand instead of the one of a world. Once, before anything asks for it
#[cfg(test)]
pub fn set_made(buildings: &[Made1], streets: &[(Vec2, Vec2)]) {
    set_made_over(buildings, streets, &[]);
}
// the same with bridges, each from bank to bank
pub fn set_made_over(buildings: &[Made1], streets: &[(Vec2, Vec2)], bridges: &[(Vec2, Vec2)]) {
    TOWNS.get_or_init(|| {
        let all = buildings.iter().map(|b| {
            let spot = worldsim::people::book::Spot { place: 0, at: b.at.into(), way: b.way, half: b.half.into(), from: 0, to: i32::MAX };
            match b.trade {
                None => (spot, home_look(b.seed), b.seed, crate::houses::HOME),
                Some(k) => (spot, firm_look(k, b.most, b.seed), b.seed ^ FIRM, k as u8),
            }
        });
        let facts = |i: usize, ground: f32| { let b = &buildings[i]; build::made_facts(b.seed, b.trade, b.most, b.at.into(), ground) };
        let ways = streets.iter().map(|s| Item::Way(s.0.as_dvec2(), s.1.as_dvec2(), worldsim::people::town::STREET)).collect();
        let road: Vec<_> = bridges.iter().map(|b| roads::Road { a: b.0.into(), b: b.1.into(), from: 0, load: 0.0, kind: roads::BRIDGE }).collect();
        let shops = downtown::get().map_or(vec![], |c| shops(&c, &|f, ground| (made_trade(f), build::made_facts(f, Some(made_trade(f)), 4, (0.0, 0.0), ground))));
        let mut t = Towns::raise(all.collect(), &facts, ways, &road, vec![], shops);
        if let Some(c) = downtown::get() {
            t.made_up(&c);
        }
        Some(t)
    });
}
// for the programs on the card: a piece of street or path, or a house
#[derive(Clone, Copy)]
enum Item {
    Way(DVec2, DVec2, f32),
    House(DVec2, Vec2, Vec2),
    Field(DVec2, Vec2, Vec2, u32), // country.rs: middle, way, half, what grows and what goes round it
}
static TOWNS: std::sync::OnceLock<Option<Towns>> = std::sync::OnceLock::new();
static PEOPLE: std::sync::RwLock<Option<std::sync::Arc<Book>>> = std::sync::RwLock::new(None);
// the year it is, as people say it: of the city, else of the book of the world, else what a scene made by hand (look.rs) says of itself
pub fn year() -> u16 {
    downtown::get().map(|c| c.city.year).or_else(|| people().map(|b| (worldsim::people::book::year(b.today) + 1726) as u16)).unwrap_or_else(|| TOLD.load(std::sync::atomic::Ordering::Relaxed))
}
static TOLD: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(crate::times::ANY);
pub fn told(year: u16) {
    TOLD.store(year, std::sync::atomic::Ordering::Relaxed);
}
// everybody who lives there, as of this morning (today.rs)
pub fn people() -> Option<std::sync::Arc<Book>> {
    PEOPLE.read().unwrap_or_else(|e| e.into_inner()).clone()
}
pub fn now(b: std::sync::Arc<Book>) {
    *PEOPLE.write().unwrap_or_else(|e| e.into_inner()) = Some(b);
}
pub fn get() -> Option<&'static Towns> {
    TOWNS.get()?.as_ref()
}
fn square(p: DVec2) -> (i32, i32) {
    let c = |v: f64| (v.rem_euclid(LONG) / SQ) as i32 & 8191;
    (c(p.x), c(p.y))
}
const WALLS: [[f32; 3]; 9] = [[0.60, 0.56, 0.48], [0.50, 0.39, 0.24], [0.30, 0.135, 0.09], [0.20, 0.125, 0.07], [0.28, 0.26, 0.23], [0.24, 0.050, 0.034], [0.46, 0.50, 0.52], [0.36, 0.40, 0.30], [0.56, 0.50, 0.40]];
const ROOFS: [[f32; 3]; 6] = [[0.26, 0.095, 0.055], [0.075, 0.080, 0.090], [0.11, 0.075, 0.048], [0.28, 0.215, 0.115], [0.20, 0.075, 0.050], [0.15, 0.145, 0.135]];
pub const SORTS: [[f32; 3]; 4] = [[0.22, 0.42, 0.10], [0.75, 0.28, 0.05], [0.10, 0.34, 0.62], [0.52, 0.18, 0.48]]; // the colours of the map: land, made, sold, for everybody

fn grain(k: u32, n: u32) -> f32 {
    (worldsim::grid::hash(k ^ n.wrapping_mul(0x9e37_79b9)) >> 8) as f32 / 16777216.0
}
// how many storeys and how high each, how steep the roof, which wall and roof
struct Look { storeys: f32, high: f32, pitch: f32, wall: usize, roof: usize, class: u32 }
fn home_look(h: u32) -> Look {
    let w = (grain(h, 1) * 8.99) as usize;
    Look { storeys: if grain(h, 2) < 0.62 { 1.0 } else { 2.0 }, high: 2.65, pitch: 0.62 + 0.3 * grain(h, 3), wall: w, roof: (grain(h, 4) * 5.99) as usize, class: 0 }
}
fn firm_look(kind: usize, most: u32, f: u32) -> Look {
    use trades::*;
    let n = most as f32;
    let (storeys, high, pitch, walls, roof): (f32, f32, f32, &[usize], usize) = match kind {
        FARM => (1.0, 4.2, 0.85, &[5, 3, 4], 3), // under thatch
        HERDS => (1.0, 4.2, 0.85, &[5, 3, 4], 2),
        BOATS => (1.0, 3.6, 0.6, &[3, 4, 5], 1), // tarred
        WOODS => (1.0, 3.6, 0.6, &[3, 4], 2),    // shingles
        QUARRY => (1.0, 3.6, 0.6, &[4, 2], 4),   // dark tiles on stone
        CARTER => (1.0, 3.6, 0.6, &[3, 4, 5], 5), // tin
        BUILDER => (1.0, 3.6, 0.6, &[3, 4, 5], 0), // tiles
        MINE | COLLIERY | PLANT => (1.0, if n > 20.0 { 8.0 } else { 4.5 }, 0.35, &[2, 4], 1),
        JOINER => (1.0, 3.2, 0.4, &[8, 3], 5),
        WEAVER | SMITH | BREWER | ENGINES => (if n > 60.0 { 2.0 } else { 1.0 }, if n > 14.0 { 4.4 } else { 3.2 }, 0.4, &[2, 2, 8], 1),
        HOSPITAL | TEACHER | HALL | OFFICE => (if n > 60.0 { 4.0 } else if n > 16.0 { 3.0 } else { 2.0 }, 3.1, 0.5, &[0, 2, 6, 8], 1),
        GARAGE => (1.0, 4.0, 0.22, &[6, 4], 5),
        INN => (2.0, 2.8, 0.85, &[0, 1, 8], 0),
        _ => (if n > 5.0 { 2.0 } else { 1.0 }, 2.9, 0.65, &[0, 1, 6, 7, 8], 0),
    };
    let class = 1 + match kind { FARM | HERDS | BOATS | WOODS => 0, SHOP | INN | CARTER | OFFICE | GARAGE => 2, DOCTOR | HOSPITAL | TEACHER | HALL => 3, _ => 1 };
    Look { storeys, high, pitch, wall: walls[(grain(f, 7) * walls.len() as f32) as usize % walls.len()], roof, class }
}
// one building on the ground it stands on. facts: what is known of it, for the height of its floor
fn stand(s: &worldsim::people::book::Spot, l: &Look, seed: u32, trade: u8, facts: &dyn Fn(f32) -> build::Facts) -> (Solid, Inst, Vec<Opening>) {
    let (at, along, half) = (DVec2::new(s.at.0 as f64, s.at.1 as f64), Vec2::from_angle(s.way), Vec2::new(s.half.0, s.half.1));
    let back = Vec2::new(-along.y, along.x);
    let ground = |u: f32, v: f32| { let p = at + (along * (u * half.x) + back * (v * half.y)).as_dvec2(); land_abs(p.x, p.y).0 };
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    // every metre and a half: no hummock may come up through the floor
    let (nu, nv) = ((half.x * 1.33).ceil() as i32, (half.y * 1.33).ceil() as i32);
    for (i, j) in (0..=nu).flat_map(|i| (0..=nv).map(move |j| (i, j))) {
        let h = ground(2.0 * i as f32 / nu as f32 - 1.0, 2.0 * j as f32 / nv as f32 - 1.0);
        (lo, hi) = (lo.min(h), hi.max(h));
    }
    let (foot, floor) = (lo - 0.8, hi + 0.14);
    let facts = facts(floor);
    let (mut paint, mut cover, mut pitch) = (WALLS[l.wall], ROOFS[l.roof], l.pitch);
    if trade == crate::houses::HOME {
        (paint, cover) = build::home_colours(&facts, seed);
        pitch = build::home_pitch(&facts, seed);
    } else {
        paint = build::firm_wall(&facts, seed, paint);
    }
    let eave = floor + l.storeys * l.high + 0.15;
    let high = (half.y * pitch).min(6.0);
    let drop = (floor - ground(0.0, -1.0 - 0.6 / half.y)).clamp(0.0, 7.9);
    let own = l.class as f32 + 0.999 * grain(seed, 11);
    let inner = crate::houses::Inside { half, storeys: l.storeys as u8, high: l.high, deep: floor - foot, key: own.to_bits(), trade: trade, seed: seed, facts };
    let openings = build::openings(&inner);
    let inner = Some(inner);
    let solid = Solid { at, along, half, foot, eave, ridge: eave + high, hip: 0.0, rise: 0.0, deck: false, paint, cover, k: 0, inner, shop: NO_SHOP };
    let tone = 0.82 + 0.36 * grain(seed, 9);
    let inst = Inst {
        at: [at.x as f32, foot, at.y as f32],
        way: s.way,
        size: [half.x, half.y, eave - foot, high],
        paint: eight(solid.paint.map(|c| c * tone), drop / 8.0),
        cover: eight(solid.cover.map(|c| c * (0.8 + 0.4 * grain(seed, 10))), 1.0),
        open: 0,
        faces: build::per_face(&openings),
        more: [floor - foot, 0.0, l.high, own],
        facts: inner.map_or(0, |i| i.facts.packed()),
        soot: build::smoky(trade) as u32,
        spare: [0; 2],
    };
    (solid, inst, openings)
}
// A building that does not stand yet (works.rs), as it will: its walls, and where its windows and doors come
pub fn planned(b: &Book, s: &worldsim::people::ahead::Site, k: u32) -> (Solid, Vec<Opening>) {
    let home = s.firm == u32::MAX;
    let (look, seed, trade) = if home { (home_look(s.home), s.home, crate::houses::HOME) } else { (firm_look(s.trade, s.size, s.firm), s.firm ^ FIRM, s.trade as u8) };
    let (solid, _, o) = stand(&s.spot, &look, seed, trade, &|ground| build::of_site(b, s, ground));
    (Solid { k, ..solid }, o)
}
// the same of one told by hand
pub fn planned_by_hand(m: &Made1, k: u32) -> (Solid, Vec<Opening>) {
    let spot = worldsim::people::book::Spot { place: 0, at: m.at.into(), way: m.way, half: m.half.into(), from: 0, to: i32::MAX };
    let (look, seed, trade) = match m.trade { None => (home_look(m.seed), m.seed, crate::houses::HOME), Some(k) => (firm_look(k, m.most, m.seed), m.seed ^ FIRM, k as u8) };
    let (solid, _, o) = stand(&spot, &look, seed, trade, &|ground| build::made_facts(m.seed, m.trade, m.most, m.at.into(), ground));
    (Solid { k, ..solid }, o)
}
type Stood = (Solid, Vec<Inst>, Vec<Opening>); // what stands there, as the card has it, its windows and doors
// The shops of the city (houses::shops), as houses of their own in the list: whoever works or buys there finds them there like any other. firm: the trade of a firm and
// what it is like, for a floor at such a height
fn shops(c: &downtown::Town, firm: &dyn Fn(u32, f32) -> (usize, build::Facts)) -> Vec<Stood> {
    use crate::houses::shops::{panes, trade, IN, SLAB};
    let firms: HashMap<(u32, u8), u32> = c.city.units.iter().filter(|u| u.storey == 0 && u.firm != u32::MAX).map(|u| ((u.lot, u.slot), u.firm)).collect();
    let mut had = std::collections::HashSet::new();
    c.walls.shops.iter().enumerate().map(|(n, f)| {
        let h = &c.walls.houses[f.lot as usize];
        let way = Vec2::from_angle(h.at[3]);
        let at = c.org + (Vec2::new(h.at[0], h.at[2]) + way.rotate((f.lo + f.hi) * 0.5)).as_dvec2();
        let (floor, high, half) = (h.at[1], h.half[2], (f.hi - f.lo) * 0.5 - IN);
        // (a firm with more rooms than one is found in the first. Numbers from half the range up belong to nobody in the book)
        let (seed, (trade, facts)) = match firms.get(&(f.lot, f.slot)).filter(|k| had.insert(**k)) {
            Some(k) => (k ^ FIRM, firm(*k, floor)),
            None => {
                let (seed, t) = (0x8000_0000 | crate::facades::mix32(h.id[0], 501 + f.slot as u32) >> 1, trade(f.wares()));
                (seed, (t, build::made_facts(seed, Some(t), 4, (at.x as f32, at.y as f32), floor)))
            }
        };
        let own = firm_look(trade, 1, seed).class as f32 + 0.999 * grain(seed, 11);
        let inner = crate::houses::Inside { half, storeys: 1, high, deep: SLAB, key: own.to_bits(), trade: trade as u8, seed, facts };
        let (foot, eave, o) = (floor - SLAB, floor + high, panes(f));
        let solid = Solid { at, along: -way, half, foot, eave, ridge: eave, hip: 0.0, rise: 0.0, deck: false, paint: [0.5; 3], cover: [0.2; 3], k: 0, inner: Some(inner), shop: n as u32 };
        let inst = Inst { at: [at.x as f32, foot, at.y as f32], way: (-way).to_angle(), size: [half.x, half.y, eave - foot, 0.0], paint: eight(solid.paint, 0.0), cover: eight(solid.cover, 1.0), open: 0, faces: build::per_face(&o), more: [SLAB, 0.0, high, own], facts: facts.packed(), soot: 0, spare: [0; 2] };
        (solid, vec![inst], o)
    }).collect()
}
#[cfg(test)]
pub fn shops_alone(c: &downtown::Town, firm: &dyn Fn(u32, f32) -> (usize, build::Facts)) -> Vec<Solid> {
    shops(c, firm).into_iter().map(|s| s.0).collect()
}
// (a world told by hand has no book: a firm of its city is one of any trade)
pub fn made_trade(f: u32) -> usize {
    [trades::SHOP, trades::BAKER, trades::WEAVER, trades::CHEMIST, trades::SMITH, trades::OFFICE, trades::INN][f as usize % 7]
}
fn eight(c: [f32; 3], a: f32) -> [u8; 4] {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    [q(c[0].sqrt()), q(c[1].sqrt()), q(c[2].sqrt()), q(a)]
}

// The people of a world that has none yet, or from before they were written down the way they are now: they are made again, which takes some
// minutes. told: how far it is, 0..1
struct Told<'a>(&'a (dyn Fn(f32) + Sync));
impl worldsim::look::Watch for Told<'_> {
    fn part(&self, p: f32) {
        (self.0)(p)
    }
}
pub fn book(dir: &std::path::Path, told: &(dyn Fn(f32) + Sync)) -> Result<Book, String> {
    if dir.join("map.bin").exists() {
        if let Some(b) = Book::read(dir) {
            return Ok(b);
        }
    }
    let n = std::thread::available_parallelism().map_or(6, |n| n.get() * 3 / 4).clamp(2, 12);
    worldsim::threads(n).install(|| worldsim::people::run(dir, "library".as_ref(), &Told(told))).map_err(|e| format!("{e:?}"))?;
    Book::read(dir).ok_or("people.bin cannot be read".into())
}
// The people of this world are there and in the form of today. For a game that goes on: what it knows of them is worth nothing if they had to be made anew
pub fn ready(told: &(dyn Fn(f32) + Sync)) {
    *READY.lock().unwrap_or_else(|e| e.into_inner()) = book(landmap::dir().as_ref(), told).ok();
}
static READY: std::sync::Mutex<Option<Book>> = std::sync::Mutex::new(None); // until `load` takes it
// once, when a world is loaded, before the maps go to the card
pub fn load(told: &(dyn Fn(f32) + Sync)) {
    TOWNS.get_or_init(|| {
        let t0 = Instant::now();
        let kept = READY.lock().unwrap_or_else(|e| e.into_inner()).take();
        let b = kept.map_or_else(|| book(landmap::dir().as_ref(), told), Ok);
        // (after the people: a world from before the city gets it together with them)
        downtown::load(&|firm| b.as_ref().ok().map(|b| crate::facades::wares_of(b.trade(firm))));
        match b {
            Ok(b) => {
                let n = std::thread::available_parallelism().map_or(6, |n| n.get() * 3 / 4).clamp(2, 12);
                let b = crate::today::first(landmap::dir().as_ref(), n).unwrap_or(b);
                let t = Towns::of(&b);
                now(std::sync::Arc::new(b));
                println!("towns: {} houses and bridges in {} places, after {:.1} s", t.solids.len(), t.places.len(), t0.elapsed().as_secs_f32());
                Some(t)
            }
            Err(e) => {
                eprintln!("no towns in this world: {e}");
                None
            }
        }
    });
}
// Whether what is at a place of the book gets a house of its own: in the city it is a part of a building
pub fn alone() -> impl Fn((f32, f32)) -> bool {
    let city = downtown::get();
    move |p| city.as_ref().is_none_or(|c| !c.holds(DVec2::new(p.0 as f64, p.1 as f64)))
}
impl Towns {
    // Whoever lives or works in the city does so in its buildings, storey over storey (downtown.rs): no house of their own is stood up for them here
    fn of(b: &Book) -> Towns {
        let xy = |p: (f32, f32)| DVec2::new(p.0 as f64, p.1 as f64);
        let ours = alone();
        let homes = (0..b.homes as u32).filter(|h| b.house(*h).to > b.today && ours(b.house(*h).at)).map(|h| (b.house(h), home_look(h), h, crate::houses::HOME));
        let firms = (0..b.firms as u32).filter(|f| b.shop(*f).to > b.today && ours(b.shop(*f).at)).map(|f| (b.shop(f), firm_look(b.trade(f), b.size(f), f), f ^ FIRM, b.trade(f) as u8));
        let all: Vec<_> = homes.chain(firms).collect();
        // (in the order of `all`)
        let who: Vec<(bool, u32)> = (0..b.homes as u32).filter(|h| b.house(*h).to > b.today && ours(b.house(*h).at)).map(|h| (false, h)).chain((0..b.firms as u32).filter(|f| b.shop(*f).to > b.today && ours(b.shop(*f).at)).map(|f| (true, f))).collect();
        let facts = |i: usize, ground: f32| match who[i] { (false, h) => build::of_home(b, h, ground), (true, f) => build::of_firm(b, f, ground) };
        // ---- streets
        let streets = (0..b.streets).map(|k| b.street(k)).filter(|s| ours(((s.0.0 + s.1.0) * 0.5, (s.0.1 + s.1.1) * 0.5))).map(|(p, q, _)| { Item::Way(xy(p), xy(q), worldsim::people::town::STREET) }).collect();
        let places = b.places.iter().filter(|p| p.to > b.today).map(|p| (xy(p.at), p.wide)).collect();
        let shops = downtown::get().map_or(vec![], |c| shops(&c, &|f, ground| (b.trade(f), build::of_firm(b, f, ground))));
        let mut t = Towns::raise(all, &facts, streets, &b.roads, places, shops);
        t.due = b.ahead.sites.iter().enumerate().filter(|s| ours(s.1.spot.at)).map(|(k, s)| planned(b, s, DUE + k as u32).0).collect();
        t.graves = t.graveyards(b);
        // the way there
        let paths: Vec<Item> = t.graves.iter().flatten().filter_map(|g| t.path_to(g)).collect();
        t.items.extend(paths);
        if let Some(c) = downtown::get() {
            t.move_in(&c, &|f, ground| if f.home != u32::MAX { build::of_home(b, f.home, ground) } else { build::of_firm(b, f.firm, ground) });
        }
        t
    }
    // The homes and businesses in the houses of the city (houses::Flat), and what of a house belongs to all. Each is a place in the list, so that who lives or works
    // there is found by it as anywhere else. They stand in `solids` and nowhere else: what one sees and bumps into from outside is the house (downtown.rs)
    fn move_in(&mut self, c: &downtown::Town, facts: &(dyn Fn(&crate::houses::Flat, f32) -> build::Facts + Sync)) {
        let mut here: Vec<Vec<&worldsim::city::Unit>> = vec![vec![]; c.city.lots.len()];
        c.city.units.iter().for_each(|u| here[u.lot as usize].push(u));
        let lots: Vec<u32> = (0..here.len() as u32).collect();
        let threads = std::thread::available_parallelism().map_or(6, |n| n.get());
        let made: Vec<_> = std::thread::scope(|s| {
            let here = &here;
            let l: Vec<_> = lots.chunks(lots.len().div_ceil(threads).max(1)).map(|l| s.spawn(move || l.iter().flat_map(|n| {
                let (h, lot) = (&c.walls.houses[*n as usize], &c.city.lots[*n as usize]);
                let mut l: Vec<_> = crate::houses::flats(c, *n, &here[*n as usize]).into_iter().map(|(f, o)| {
                    let own = f.home != u32::MAX || f.firm != u32::MAX;
                    (f, o, if own { Some(facts(&f, h.at[1])) } else { None })
                }).collect();
                // (stairs and empty rooms are kept a little worse than what is let)
                let (sum, many) = l.iter().filter_map(|x| x.2).fold((0.0, 0.0), |a, f| (a.0 + f.wealth, a.1 + 1.0));
                let year = lot.year as i32 - 1726;
                let common = build::Facts { wealth: if many > 0.0 { sum / many * 0.9 } else { 0.36 }, year: year.clamp(1, 300), land: l.iter().find_map(|x| x.2).unwrap_or_default().land, ..Default::default() };
                l.iter_mut().for_each(|x| x.2 = x.2.or(Some(common)));
                l
            }).collect::<Vec<_>>())).collect();
            l.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        // (who has a shop to the street is found there)
        let mut firms: std::collections::HashSet<u32> = c.city.units.iter().filter(|u| u.storey == 0 && u.firm != u32::MAX && c.walls.fronts(u.lot).iter().any(|f| f.slot == u.slot)).map(|u| u.firm).collect();
        for (f, o, facts) in made {
            let (h, k) = (&c.walls.houses[f.lot as usize], self.solids.len() as u32);
            let way = Vec2::from_angle(h.at[3]);
            let at = c.org + (Vec2::new(h.at[0], h.at[2]) + way.rotate(f.mid)).as_dvec2();
            let floor = h.at[1] + f.from as f32 * h.half[2];
            // (numbers from half the range up belong to nobody. A business on several storeys is found by the lowest)
            let nobody = 0x8000_0000 | crate::facades::mix32(f.lot, (f.from as u32) << 8 | f.of as u32) >> 1;
            let (trade, seed) = if f.home != u32::MAX { (crate::houses::HOME, f.home) } else if f.firm != u32::MAX { (facts.map_or(0, |x| x.home.work), if firms.insert(f.firm) { f.firm ^ FIRM } else { nobody }) } else { (crate::houses::HOME, nobody) };
            let own = if trade == crate::houses::HOME { 0.0 } else { firm_look(trade as usize, 1, seed).class as f32 } + 0.999 * grain(seed, 11);
            let inner = crate::houses::Inside { half: f.half, storeys: f.to - f.from, high: h.half[2], deep: crate::within::SLAB, key: own.to_bits(), trade, seed, facts: facts.unwrap() };
            let eave = floor + inner.storeys as f32 * h.half[2];
            self.solids.push(Solid { at, along: -way, half: f.half, foot: floor - inner.deep, eave, ridge: eave, hip: 0.0, rise: 0.0, deck: false, paint: [0.5; 3], cover: [0.2; 3], k, inner: Some(inner), shop: A_FLAT });
            self.flats.push((f, [self.openings.len() as u32, build::per_face(&o)]));
            self.openings.extend(o.iter().map(build::packed));
            let (r, q) = (f.half.length() as f64 + 1.0, square(at));
            let n = (r / SQ).ceil() as i32;
            for (i, j) in (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))) {
                let (x, y) = (at.x.rem_euclid(LONG) - q.0 as f64 * SQ, at.y.rem_euclid(LONG) - q.1 as f64 * SQ);
                let d = |v: f64, i: i32| (i as f64 * SQ - v).max(v - (i + 1) as f64 * SQ).max(0.0);
                if d(x, i).hypot(d(y, j)) < r {
                    self.stories.entry(((q.0 + i) & 8191, (q.1 + j) & 8191)).or_default().push(k);
                }
            }
        }
    }
    // the same without anybody who really lives there
    fn made_up(&mut self, c: &downtown::Town) {
        self.move_in(c, &|f, ground| { let home = f.home != u32::MAX; build::made_facts(if home { f.home } else { f.firm }, (!home).then_some(made_trade(f.firm)), 4, (0.0, 0.0), ground) });
    }
    #[cfg(test)]
    pub fn only_city(c: &downtown::Town) -> Towns {
        let mut t = Towns::raise(vec![], &|_, _| Default::default(), vec![], &[], vec![], vec![]);
        t.made_up(c);
        t
    }
    // what stands on ground of its own
    pub fn houses(&self) -> &[Solid] {
        &self.solids[..self.solids.len() - self.flats.len()]
    }
    // where in the city the place k of the list is, if it is there
    pub fn flat(&self, k: u32) -> Option<&crate::houses::Flat> {
        Some(&self.flats.get((k as usize).checked_sub(self.solids.len() - self.flats.len())?)?.0)
    }
    // the house a shop of the city is in
    pub fn shop_in(&self, k: u32) -> Option<u32> {
        let n = self.solids.get(k as usize)?.shop;
        if n >= A_FLAT { None } else { Some(downtown::get()?.walls.shops.get(n as usize)?.lot) }
    }
    // the first of those in one house
    pub fn first_of(&self, lot: u32) -> u32 {
        (self.solids.len() - self.flats.len() + self.flats.partition_point(|f| f.0.lot < lot)) as u32
    }
    // the homes, businesses and stairs of the city that reach into the square of a place, one over the other
    pub fn flats_at(&self, p: DVec2) -> impl Iterator<Item = &Solid> {
        self.stories.get(&square(p)).into_iter().flatten().map(|k| &self.solids[*k as usize])
    }
    // the same within `r` of it
    pub fn flats_near(&self, p: DVec2, r: f32) -> Vec<u32> {
        let n = (r as f64 / SQ).ceil() as i32;
        let mut l: Vec<u32> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).filter_map(|(i, j)| self.stories.get(&square(p + DVec2::new(i as f64, j as f64) * SQ))).flatten().copied().collect();
        l.sort_unstable();
        l.dedup();
        l
    }
    // the windows of one of them
    pub fn panes(&self, k: u32) -> Vec<Opening> {
        let [from, faces, ..] = self.open(k);
        let n: u32 = (0..4).map(|f| faces >> (8 * f) & 255).sum();
        let mut l = (0..4u8).flat_map(|f| (0..faces >> (8 * f) & 255).map(move |_| f));
        self.openings[from as usize..(from + n) as usize].iter().map(|o| build::unpacked(o, l.next().unwrap())).collect()
    }
    // the homes and businesses on a storey of a house of the city, and its stairs
    pub fn storey(&self, lot: u32, j: u8) -> Vec<u32> {
        let first = (self.solids.len() - self.flats.len()) as u32;
        // (they lie in the order of the houses)
        let a = self.flats.partition_point(|f| f.0.lot < lot);
        self.flats[a..].iter().enumerate().take_while(|f| f.1 .0.lot == lot).filter(|f| f.1 .0.from <= j && f.1 .0.to > j).map(|f| first + (a + f.0) as u32).collect()
    }
    // Every place has a piece of ground for its dead: free, dry and level, as near to its middle as there is one behind the houses. It follows from
    // what stands there, so it stays where it is as long as nobody builds beside it
    fn graveyards(&self, b: &Book) -> Vec<Option<Plot>> {
        let ways: Vec<(DVec2, DVec2, f32)> = self.ways().collect();
        let ours = alone();
        let one = |p: usize| -> Option<Plot> {
            let q = &b.places[p];
            if q.to <= b.today {
                return None;
            }
            let mid = DVec2::new(q.at.0 as f64, q.at.1 as f64);
            let half = if q.peak >= 300 { Vec2::new(9.4, 7.6) } else { Vec2::new(6.2, 5.4) };
            let far = q.wide + 120.0;
            let ways: Vec<_> = ways.iter().filter(|w| { let d = off(w.0, w.1); off(mid, w.0 + (d * 0.5).as_dvec2()).length() < far + d.length() * 0.5 + 40.0 }).collect();
            let due: Vec<&Solid> = self.due.iter().filter(|s| off(mid, s.at).length() < far + 40.0).collect();
            let turn = grain(p as u32, 77);
            (3..(far / 6.0) as i32).find_map(|ring| {
                let r = ring as f32 * 6.0;
                let n = (r * std::f32::consts::TAU / 9.0).clamp(12.0, 64.0) as i32;
                (0..n).filter_map(|k| {
                    let back = Vec2::from_angle((k as f32 / n as f32 + turn) * std::f32::consts::TAU);
                    let g = Plot { at: mid + (back * r).as_dvec2(), along: Vec2::new(back.y, -back.x), half };
                    let place = |u: f32, v: f32| g.at + (g.along * (u * (half.x + 1.5)) + back * (v * (half.y + 1.5))).as_dvec2();
                    let round = half.length() + 6.0;
                    if self.close(g.at, round).iter().chain(due.iter().copied()).any(|s| off(g.at, s.at).length() < half.min_element() + s.half.min_element() + 4.0) {
                        return None;
                    }
                    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                    for (u, v) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i as f32 * 0.5, j as f32 * 0.5))) {
                        let p = place(u, v);
                        let (h, water) = land_abs(p.x, p.y);
                        if water > h - 0.4 || !ours((p.x as f32, p.y as f32)) {
                            return None;
                        }
                        (lo, hi) = (lo.min(h), hi.max(h));
                        // (along the streets there is to be room for houses)
                        if ways.iter().any(|w| from_line(p, w.0, w.1) < w.2 * 0.5 + if w.2 > 4.0 { 13.0 } else { 1.5 }) || self.close(p, 5.0).iter().chain(due.iter().copied()).any(|s| (s.mine(p).abs() - s.half).max(Vec2::ZERO).length() < 5.0) {
                            return None;
                        }
                    }
                    (hi - lo < half.y * 0.32).then_some((hi - lo, g))
                }).min_by(|a, b| a.0.total_cmp(&b.0)).map(|g| g.1)
            })
        };
        let (n, threads) = (b.places.len(), std::thread::available_parallelism().map_or(4, |n| n.get()));
        std::thread::scope(|s| {
            let size = n.div_ceil(threads).max(1);
            let l: Vec<_> = (0..n).step_by(size).map(|from| { let one = &one; s.spawn(move || (from..(from + size).min(n)).map(one).collect::<Vec<_>>()) }).collect();
            l.into_iter().flat_map(|h| h.join().unwrap()).collect()
        })
    }
    fn path_to(&self, g: &Plot) -> Option<Item> {
        let back = Vec2::new(-g.along.y, g.along.x);
        let gate = g.at - (back * (g.half.y - 0.5)).as_dvec2();
        let on = |w: &(DVec2, DVec2, f32)| { let (d, m) = (off(w.0, w.1), off(w.0, gate)); w.0 + (d * (m.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).as_dvec2() };
        let to = self.ways().map(|w| on(&w)).filter(|q| off(gate, *q).length() < 90.0 && off(gate, *q).dot(back) < 0.0).filter(|q| {
            let d = off(gate, *q);
            let n = d.length().ceil().max(1.0);
            (0..=n as i32).all(|i| {
                let p = gate + (d * (i as f32 / n)).as_dvec2();
                self.close(p, 2.0).iter().chain(self.due.iter().filter(|s| off(p, s.at).length() < 20.0)).all(|s| s.deck || (s.mine(p).abs() - s.half).max(Vec2::ZERO).length() > 1.2)
            })
        }).min_by(|a, b| off(gate, *a).length().total_cmp(&off(gate, *b).length()))?;
        Some(Item::Way(gate, to, worldsim::people::town::PATH))
    }
    // everything that stands closer than `r` to a place, in the order of the list
    fn close(&self, p: DVec2, r: f32) -> Vec<Solid> {
        let n = (r as f64 / SQ).ceil() as i32;
        let mut l: Vec<u32> = (-n..=n).flat_map(|j| (-n..=n).map(move |i| (i, j))).filter_map(|(i, j)| self.near.get(&square(p + DVec2::new(i as f64, j as f64) * SQ))).flatten().copied()
            .filter(|k| { let s = &self.solids[*k as usize]; off(p, s.at).length() - s.half.length() < r }).collect();
        l.sort_unstable();
        l.dedup();
        l.into_iter().map(|k| self.solids[k as usize]).collect()
    }
    // Stands up what is told: buildings, streets (`ways`), roads with their bridges, places. Heights are looked up on the ground they stand on
    fn raise(all: Vec<(worldsim::people::book::Spot, Look, u32, u8)>, facts: &(dyn Fn(usize, f32) -> build::Facts + Sync), ways: Vec<Item>, road: &[roads::Road], places: Vec<(DVec2, f32)>, shops: Vec<Stood>) -> Towns {
        let xy = |p: (f32, f32)| DVec2::new(p.0 as f64, p.1 as f64);
        let stand = |n: usize, (s, l, seed, trade): &(worldsim::people::book::Spot, Look, u32, u8)| stand(s, l, *seed, *trade, &|ground| facts(n, ground));
        let threads = std::thread::available_parallelism().map_or(6, |n| n.get());
        let mut made: Vec<(Solid, Vec<Inst>, Vec<Opening>)> = std::thread::scope(|s| {
            let size = all.len().div_ceil(threads).max(1);
            let l: Vec<_> = all.chunks(size).enumerate().map(|(k, c)| { let stand = &stand; s.spawn(move || c.iter().enumerate().map(|(j, a)| { let (s, i, o) = stand(k * size + j, a); (s, vec![i], o) }).collect::<Vec<_>>()) }).collect();
            l.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let mut items: Vec<Item> = made.iter().map(|(s, ..)| Item::House(s.at, s.along, s.half)).collect();
        // ---- streets and paths
        items.extend(ways);
        // ---- bridges: the pieces that belong to one go from bank to bank, all on one slope. (a road goes as far as the city does, whose streets go on)
        let ours = alone();
        let mut k = 0;
        while k < road.len() {
            let r = &road[k];
            if r.kind & (roads::BRIDGE | roads::FERRY) == 0 {
                if ours(r.a) || ours(r.b) {
                    items.push(Item::Way(xy(r.a), xy(r.b), worldsim::people::town::PATH));
                }
                k += 1;
                continue;
            }
            let mut pts = vec![xy(r.a), xy(r.b)];
            let wide = r.kind & roads::FERRY != 0;
            k += 1;
            while k < road.len() && road[k].kind & roads::BRIDGE != 0 && off(pts[pts.len() - 1], xy(road[k].a)).length() < 0.2 {
                pts.push(xy(road[k].b));
                k += 1;
            }
            let out = [pts[0], pts[pts.len() - 1]].iter().any(|p| ours((p.x as f32, p.y as f32)));
            if !wide && out {
                made.extend(bridge(&pts).into_iter().map(|(s, i)| (s, i, vec![])));
            }
        }
        made.extend(shops);
        // ---- what is drawn together lies together
        let part = |p: DVec2| ((p.y.rem_euclid(LONG) / PART) as i32, (p.x.rem_euclid(LONG) / PART) as i32);
        let small = |p: DVec2| ((p.y.rem_euclid(LONG) / SMALL) as i32, (p.x.rem_euclid(LONG) / SMALL) as i32);
        made.sort_by_key(|m| (part(m.0.at), small(m.0.at)));
        let (mut inst, mut parts) = (vec![], vec![]);
        let (mut of, mut masses, mut openings) = (vec![], vec![], vec![]);
        let (mut fine, mut fines) = (vec![], vec![]);
        let (mut blocks, mut block_of) = (vec![], vec![]);
        let mut hips = vec![];
        for c in made.chunk_by(|a, b| part(a.0.at) == part(b.0.at)) {
            let first = masses.len() as u32;
            for c in c.chunk_by(|a, b| small(a.0.at) == small(b.0.at)) {
            let few = fine.len() as u32;
            for m in c {
                block_of.push(blocks.len() as u32);
                hips.push(0.0);
                for (j, i) in m.1.iter().enumerate() {
                    let n = inst.len() as u32;
                    of.push(masses.len() as u32);
                    // (homes.wgsl has the same sign for a plank of a bridge)
                    match m.0.inner {
                        Some(_) if m.0.shop != NO_SHOP => {}
                        Some(inner) => {
                            let (big, more) = build::house(&inner, i.size, n);
                            blocks.extend(build::blocks(big.iter().chain(&more), inner.deep, inner.half));
                            *hips.last_mut().unwrap() = build::roof_hip(&big, i.size);
                            masses.extend(big);
                            fine.extend(more);
                        }
                        None => masses.push(build::plank(i.size, n)),
                    }
                    inst.push(Inst { open: openings.len() as u32, ..*i });
                    if j == 0 {
                        openings.extend(m.2.iter().map(build::packed));
                    }
                }
            }
            if fine.len() as u32 > few {
                fines.push(bound(c, few..fine.len() as u32));
            }
            }
            if masses.len() as u32 > first {
                parts.push(bound(c, first..masses.len() as u32));
            }
        }
        of.push(masses.len() as u32);
        block_of.push(blocks.len() as u32);
        let shift = masses.len() as u32;
        masses.extend(fine);
        let fine = fines.into_iter().map(|(a, b, c, r)| (a, b, c, r.start + shift..r.end + shift)).collect();
        let first = made.iter().scan(0, |n, m| { let f = *n; *n += m.1.len() as u32; Some(f) }).collect();
        let solids: Vec<Solid> = made.into_iter().enumerate().map(|(k, m)| Solid { k: k as u32, hip: hips[k], ..m.0 }).collect();
        // every square knows what stands closer to it than 14 m
        let mut near: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (k, s) in solids.iter().enumerate() {
            let r = s.half.length() as f64 + 14.0;
            let (n, c) = ((r / SQ).ceil() as i32, square(s.at));
            for j in -n..=n {
                for i in -n..=n {
                    // the nearest place of that square to its middle
                    let (x, y) = (s.at.x.rem_euclid(LONG) - c.0 as f64 * SQ, s.at.y.rem_euclid(LONG) - c.1 as f64 * SQ);
                    let d = |v: f64, i: i32| (i as f64 * SQ - v).max(v - (i + 1) as f64 * SQ).max(0.0);
                    if d(x, i).hypot(d(y, j)) < r {
                        near.entry(((c.0 + i) & 8191, (c.1 + j) & 8191)).or_default().push(k as u32);
                    }
                }
            }
        }
        let towns = Towns { solids, first, of, masses, fine, openings, near, blocks, block_of, inst, parts, items, places, due: vec![], graves: vec![], flats: vec![], stories: HashMap::new() };
        // what sticks out of them shades with rays on too (the nearest are chosen there)
        crate::rays::cast(crate::rays::From::Shapes, towns.casters());
        towns
    }
    fn casters(&self) -> Vec<crate::rays::Caster> {
        let mut o = vec![];
        for (k, s) in self.solids.iter().enumerate().filter(|(_, s)| !s.deck) {
            for h in build::shades(self.masses(k as u32)) {
                let (mid, half) = ((h.lo + h.hi) * 0.5, (h.hi - h.lo) * 0.5);
                let (a, b) = (s.along, s.back());
                let colour = match h.mat {
                    build::PAINT => s.paint,
                    build::COVER => s.cover,
                    build::BRICK => [0.3, 0.135, 0.09],
                    build::STONE => [0.33, 0.31, 0.26],
                    _ => [0.1, 0.075, 0.05],
                };
                let (along, half) = if h.turned { (b, Vec2::new(half.z, half.x)) } else { (a, Vec2::new(half.x, half.z)) };
                let at = s.at + (a * mid.x + b * mid.z).as_dvec2();
                o.push(crate::rays::Caster { at, foot: s.foot + h.lo.y, high: h.hi.y - h.lo.y, along, half, gable: h.gable, colour });
            }
        }
        o
    }
    // what is solid of it outside its walls (build::Block)
    pub fn blocks(&self, k: u32) -> &[build::Block] {
        if self.flat(k).is_some() {
            return &[];
        }
        &self.blocks[self.block_of[k as usize] as usize..self.block_of[k as usize + 1] as usize]
    }
    // the pieces the building k is made of (for a bridge, those of all its planks)
    pub fn masses(&self, k: u32) -> &[Mass] {
        if self.flat(k).is_some() {
            return &[];
        }
        let end = self.first.get(k as usize + 1).map_or(self.inst.len(), |f| *f as usize);
        &self.masses[self.of[self.first[k as usize] as usize] as usize..self.of[end] as usize]
    }
    // what rooms.wgsl is told of its openings
    pub fn open(&self, k: u32) -> [u32; 4] {
        if let Some(n) = (k as usize).checked_sub(self.solids.len() - self.flats.len()) {
            let (_, o) = self.flats[n];
            return [o[0], o[1], 0, 0];
        }
        let i = &self.inst[self.first[k as usize] as usize];
        [i.open, i.faces, 0, 0]
    }
    // the streets and paths: from, to, how wide
    pub fn ways(&self) -> impl Iterator<Item = (DVec2, DVec2, f32)> + '_ {
        self.items.iter().filter_map(|i| match i { Item::Way(a, b, w) => Some((*a, *b, *w * 2.0)), _ => None })
    }
    // the colours of a building as the card has them: walls (and how far the ground lies under the door), roof
    pub fn look(&self, k: u32) -> ([f32; 4], [f32; 4]) {
        if self.flat(k).is_some() {
            return ([0.5, 0.5, 0.5, 0.05], [0.2, 0.2, 0.2, 0.2]);
        }
        let i = &self.inst[self.first[k as usize] as usize];
        let c = |v: [u8; 4], a: f32| { let f = |n: usize| (v[n] as f32 / 255.0).powi(2); [f(0), f(1), f(2), v[3] as f32 / 255.0 * a] };
        (c(i.paint, 8.0), c(i.cover, 1.0))
    }
    pub fn at(&self, p: DVec2) -> impl Iterator<Item = &Solid> {
        self.near.get(&square(p)).into_iter().flatten().map(|k| &self.solids[*k as usize])
    }
}
// the middle of some buildings, how far they reach, and the middle of their height
fn bound(c: &[(Solid, Vec<Inst>, Vec<Opening>)], r: std::ops::Range<u32>) -> (DVec2, f32, f32, std::ops::Range<u32>) {
    let mid = c[0].0.at + c.iter().map(|m| off(c[0].0.at, m.0.at).as_dvec2()).sum::<DVec2>() / c.len() as f64;
    let wide = c.iter().map(|m| off(mid, m.0.at).length() + m.0.half.length() + 1.5).fold(0.0, f32::max);
    // (a pit head or a stack stands over the ridge)
    let (lo, hi) = c.iter().fold((f32::MAX, f32::MIN), |h, m| (h.0.min(m.0.foot), h.1.max(m.0.ridge + 8.5)));
    (mid, wide.hypot((hi - lo) * 0.5), (lo + hi) * 0.5, r)
}
// from a to b, the short way round the world
// how far something is from a line
pub fn from_line(p: DVec2, a: DVec2, b: DVec2) -> f32 {
    let (d, m) = (off(a, b), off(a, p));
    (m - d * (m.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).length()
}
pub fn off(a: DVec2, b: DVec2) -> Vec2 {
    let w = |v: f64| ((v + LONG * 0.5).rem_euclid(LONG) - LONG * 0.5) as f32;
    Vec2::new(w(b.x - a.x), w(b.y - a.y))
}
// planks from bank to bank, with a rail on both sides and posts in the water
fn bridge(pts: &[DVec2]) -> Vec<(Solid, Vec<Inst>)> {
    let mut at = vec![0.0f32]; // how far along each of them is
    for w in pts.windows(2) {
        at.push(at[at.len() - 1] + off(w[0], w[1]).length());
    }
    let long = at[at.len() - 1];
    let place = |s: f32| {
        let k = at[1..at.len() - 1].iter().take_while(|a| **a <= s).count();
        pts[k] + (off(pts[k], pts[k + 1]) * ((s - at[k]) / (at[k + 1] - at[k]).max(1e-3))).as_dvec2()
    };
    // (where two paths meet over the water it goes on at the other one)
    let end = |p: DVec2| { let l = land_abs(p.x, p.y); if l.1 > l.0 { l.1 + 0.45 } else { l.0 + 0.06 } };
    let (a, b) = (end(pts[0]), end(pts[pts.len() - 1]));
    let line = |s: f32| a + (b - a) * s / long;
    // where the water runs higher than the banks, or a hump lies between them, it climbs at its ends as far as it has to
    let n = long.ceil().max(2.0);
    let mut need: Vec<(f32, f32)> = vec![]; // how far from its nearer end, how much
    for k in 1..n as i32 {
        let s = long * k as f32 / n;
        for v in [-DECK, 0.0, DECK] {
            let d = off(place((s - 0.5).max(0.0)), place((s + 0.5).min(long))).normalize_or(Vec2::X);
            let p = place(s) + (Vec2::new(-d.y, d.x) * v).as_dvec2();
            let (ground, water) = land_abs(p.x, p.y);
            let e = s.min(long - s);
            let up = if water > ground { water + 0.10 + 0.35 * (e / 4.0).min(1.0) } else { ground + 0.05 } - line(s);
            if up > 0.02 {
                need.push((e, up));
            }
        }
    }
    let lift = need.iter().map(|n| n.1).fold(0.0, f32::max);
    if cfg!(test) && lift > 1.2 {
        println!("  lifted {lift:.2} m, {long:.1} m long in {} pieces, ends at {a:.1} and {b:.1}: {:.0} {:.0}", pts.len() - 1, pts[0].x, pts[0].y);
    }
    let ramp = need.iter().map(|n| lift * n.0 / n.1).fold((lift * 6.0).min(long * 0.45), f32::min).max(0.1);
    let high = |s: f32| line(s) + lift * (s / ramp).min((long - s) / ramp).clamp(0.0, 1.0);
    let mut cuts = at.clone();
    if lift > 0.0 {
        cuts.extend([ramp, long - ramp]);
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| *a - *b < 0.3);
        *cuts.last_mut().unwrap() = long;
    }
    let mut o = vec![];
    let col = [0.20, 0.145, 0.095];
    for c in cuts.windows(2) {
        let w = [place(c[0] + 0.001), place(c[1] - 0.001)];
        let d = off(w[0], w[1]);
        let l = d.length();
        if l < 0.2 {
            continue;
        }
        let (y0, y1) = (high(c[0]), high(c[1]));
        let (mid, way, along) = (w[0] + d.as_dvec2() * 0.5, d.y.atan2(d.x), d / l);
        let side = Vec2::new(-along.y, along.x);
        let y = (y0 + y1) * 0.5;
        let half = Vec2::new(l * 0.5 + 0.25, DECK);
        let rise = (y1 - y0) * (2.0 * half.x / l);
        let solid = Solid { at: mid, along, half, foot: y - 0.28, eave: y, ridge: y, hip: 0.0, rise, deck: true, paint: col, cover: col, k: 0, inner: None, shop: NO_SHOP };
        let bx = |at: DVec2, foot: f32, hx: f32, hz: f32, high: f32, rise: f32, k: u32| Inst { at: [at.x as f32, foot, at.y as f32], way, size: [hx, hz, high, 0.0], paint: eight(col.map(|c| c * (0.8 + 0.4 * grain(k, 3))), 0.0), cover: eight(col, 1.0), open: 0, faces: 0, more: [0.0, rise, 0.0, 9.0 + 0.5 * grain(k, 4)], facts: 0, soot: 0, spare: [0; 2] };
        let mut l2 = vec![bx(mid, y - 0.28, half.x, half.y, 0.28, rise, 1)];
        for s in [-1.0f32, 1.0] {
            let rail = mid + (side * (s * (DECK - 0.08))).as_dvec2();
            l2.push(bx(rail, y + 0.92, half.x, 0.05, 0.10, rise, 2));
            l2.push(bx(rail, y + 0.46, half.x, 0.035, 0.08, rise, 3));
            let n = (l / 2.2).ceil() as i32;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                let p = w[0] + (d * t + side * (s * (DECK - 0.08))).as_dvec2();
                let yt = y0 + (y1 - y0) * t;
                // every third one goes down to the bed
                let deep = if i % 3 == 1 { (yt - land_abs(p.x, p.y).0 + 0.6).clamp(0.3, 14.0) } else { 0.3 };
                l2.push(bx(p, yt - deep, 0.065, 0.065, deep + 1.0, 0.0, i as u32 + 5));
            }
        }
        o.push((solid, l2));
    }
    o
}

// ---- For those who walk about. Places as the simulation counts them
// the highest roof or bridge over a place that is not above `most`
pub fn top(p: Vec2, most: f32) -> Option<f32> {
    let lift = crate::inside::car_floor(p, most);
    let p = world::to_abs2(p);
    let city = downtown::get().and_then(|c| c.top(c.mine(p), most));
    let old = get().into_iter().flat_map(|t| t.at(p)).filter_map(|s| {
        let q = s.mine(p);
        let roof = (q.x.abs() <= s.half.x && q.y.abs() <= s.half.y).then(|| s.roof(q)).filter(|h| *h <= most);
        // a house somebody is near to has floors, stairs and tables
        let own = match crate::inside::plan_of(s.k) { Some(m) if roof.is_none() => m.top(q, most - s.floor()).map(|h| h + s.floor()), _ => roof };
        // a stack of wood or a shed against it is stood on like anything else
        let t = get()?;
        let against = t.blocks(s.k).iter().filter(|b| !b.bare && q.cmpge(b.lo).all() && q.cmple(b.hi).all()).map(|b| s.foot + b.top).filter(|h| *h <= most);
        own.into_iter().chain(against).max_by(f32::total_cmp)
    });
    let rooms = get().into_iter().flat_map(|t| t.flats_at(p)).filter_map(|s| crate::inside::plan_of(s.k)?.top(s.mine(p), most - s.floor()).map(|h| h + s.floor()));
    old.chain(city).chain(rooms).chain(lift).max_by(f32::total_cmp)
}
// how far somebody who is round, `r` wide, whose feet are at `y` has to move to be out of every wall. What is not higher than `step` over the feet
// does not count, nor what begins above their head
pub fn out(p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
    let by = out_of(p, y, r, tall, step, true);
    // the walls, hedges and fences of fields stop people; animals get over them
    by + crate::country::out(world::to_abs2(p + by), y, r, tall, step)
}
// the same for animals: a house is one block to them, its doors are not for them
pub fn out_whole(p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
    out_of(p, y, r, tall, step, false)
}
fn out_of(p: Vec2, y: f32, r: f32, tall: f32, step: f32, rooms: bool) -> Vec2 {
    let mut by = Vec2::ZERO;
    if let Some(c) = downtown::get() {
        let q = c.mine(world::to_abs2(p));
        for _ in 0..4 {
            let m = c.out(q + by, y, r, tall, step);
            by += m;
            if m.length() < 0.005 {
                break;
            }
        }
    }
    let Some(t) = get() else { return by };
    // where a post, a wall and a fence meet, out of one can be into the next: go round again until clear of all
    for _ in 0..8 {
        let was = by;
        by += crate::yards::out(p + by, y, r, tall, step); // fences and what stands in the yards
        for s in t.at(world::to_abs2(p)).filter(|s| !s.deck && s.eave > y + step && s.foot < y + tall) {
            // porch posts, stacks and sheds against its walls
            for b in t.blocks(s.k).iter().filter(|b| s.foot + b.top > y + step) {
                let q = s.mine(world::to_abs2(p + by));
                let m = push_out(q - (b.lo + b.hi) * 0.5, (b.hi - b.lo) * 0.5, r);
                by += s.along * m.x + s.back() * m.y;
            }
            let q = s.mine(world::to_abs2(p + by));
            if let Some(m) = crate::inside::plan_of(s.k).filter(|_| rooms) {
                by += s.turn(m.out(q, y - s.floor(), r, tall, step));
                continue;
            }
            let m = push_out(q, s.half, r);
            by += s.along * m.x + s.back() * m.y;
        }
        for s in t.flats_at(world::to_abs2(p)).filter(|s| s.eave > y + step && s.foot < y + tall) {
            if let Some(m) = crate::inside::plan_of(s.k) {
                by += s.turn(m.out(s.mine(world::to_abs2(p + by)), y - s.floor(), r, tall, step));
            }
        }
        by += crate::inside::shaft_out(p + by, y, r);
        if (by - was).length() < 0.005 {
            break;
        }
    }
    by
}
// how far somebody round, `r` wide, at q has to move to be clear of a box of half `half` round 0
pub fn push_out(q: Vec2, half: Vec2, r: f32) -> Vec2 {
    let d = q - q.clamp(-half, half);
    let l = d.length();
    if l >= r {
        Vec2::ZERO
    } else if l > 1e-5 {
        d * (r / l - 1.0)
    } else {
        // inside: out through the nearest side
        let (a, b) = (half.x - q.x.abs(), half.y - q.y.abs());
        if a < b { Vec2::new((a + r) * q.x.signum(), 0.0) } else { Vec2::new(0.0, (b + r) * q.y.signum()) }
    }
}
// how far along a ray from o it enters the box lo..hi, if it does before `far`
pub fn into_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3, far: f32) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, far);
    for k in 0..3 {
        if d[k].abs() < 1e-7 {
            if o[k] < lo[k] || o[k] > hi[k] {
                return None;
            }
        } else {
            let (a, b) = ((lo[k] - o[k]) / d[k], (hi[k] - o[k]) / d[k]);
            (t0, t1) = (t0.max(a.min(b)), t1.min(a.max(b)));
        }
    }
    (t0 < t1 && t0 > 0.0).then_some(t0)
}
// how far along a ray the first wall, roof or bridge is. The ray is short: what stands closer to its begin than 14 m is looked at
pub fn hit(o: Vec3, d: Vec3, far: f32) -> Option<f32> {
    let p = world::to_abs2(Vec2::new(o.x, o.z));
    let mut best = downtown::get().and_then(|c| { let q = c.mine(p); c.hit(Vec3::new(q.x, o.y, q.y), d, far) });
    let Some(t) = get() else { return best };
    let f = Vec2::new(d.x, d.z);
    for (s, m) in t.flats_at(p).filter_map(|s| Some((s, crate::inside::plan_of(s.k)?))) {
        let q = s.mine(p);
        best = m.hit(Vec3::new(q.x, o.y - s.floor(), q.y), Vec3::new(f.dot(s.along), d.y, f.dot(s.back())), best.unwrap_or(far)).or(best);
    }
    for s in t.at(p) {
        let q = s.mine(p);
        let (u, v) = (f.dot(s.along), f.dot(s.back()));
        // posts, stacks and sheds against its walls
        for b in t.blocks(s.k).iter().filter(|b| !b.bare) {
            if let Some(far_) = into_box(Vec3::new(q.x, o.y, q.y), Vec3::new(u, d.y, v), Vec3::new(b.lo.x, s.foot, b.lo.y), Vec3::new(b.hi.x, s.foot + b.top, b.hi.y), best.unwrap_or(far)) {
                best = Some(far_);
            }
        }
        let made = crate::inside::plan_of(s.k);
        if let Some(t) = made.and_then(|m| m.hit(Vec3::new(q.x, o.y - s.floor(), q.y), Vec3::new(u, d.y, v), best.unwrap_or(far))) {
            best = Some(t);
        }
        // (then the roof is left)
        let foot = if made.is_some() { s.eave } else { s.foot };
        // a shape between planes: n * place <= w
        let k = if s.deck { 0.0 } else { (s.ridge - s.eave) / s.half.y };
        let l = if s.deck { s.rise * 0.5 / s.half.x } else { 0.0 };
        let planes = [([1.0, 0.0, 0.0], s.half.x), ([-1.0, 0.0, 0.0], s.half.x), ([0.0, 0.0, 1.0], s.half.y), ([0.0, 0.0, -1.0], s.half.y), ([l, -1.0, 0.0], -foot), ([-l, 1.0, k], s.ridge), ([-l, 1.0, -k], s.ridge)];
        // (over a sloped end; with no hip these two planes cut nothing off)
        let (end, fall) = if s.deck { (0.0, 0.0) } else { s.ends() };
        let top = if fall > 0.0 { s.ridge + end * fall } else { f32::MAX };
        let (mut t0, mut t1) = (0.0f32, best.unwrap_or(far));
        for (n, w) in planes.into_iter().chain([([fall, 1.0, 0.0], top), ([-fall, 1.0, 0.0], top)]) {
            let a = n[0] * q.x + n[1] * o.y + n[2] * q.y - w;
            let b = n[0] * u + n[1] * d.y + n[2] * v;
            if b.abs() < 1e-7 {
                if a > 0.0 {
                    t0 = f32::MAX;
                }
            } else if b < 0.0 {
                t0 = t0.max(-a / b);
            } else {
                t1 = t1.min(-a / b);
            }
        }
        if t0 < t1 && t0 > 0.0 {
            best = Some(t0);
        }
    }
    best
}
// everything that stands closer than `r` to a place, the nearest first
pub fn near(p: DVec2, r: f32) -> Vec<Solid> {
    let Some(t) = get() else { return vec![] };
    let mut l: Vec<(f32, u32)> = vec![];
    let n = (r as f64 / SQ).ceil() as i32;
    for j in -n..=n {
        for i in -n..=n {
            let q = p + DVec2::new(i as f64, j as f64) * SQ;
            l.extend(t.near.get(&square(q)).into_iter().flatten().map(|k| (off(p, t.solids[*k as usize].at).length() - t.solids[*k as usize].half.length(), *k)));
        }
    }
    l.retain(|k| k.0 < r);
    l.sort_by(|a, b| a.1.cmp(&b.1));
    l.dedup_by_key(|k| k.1);
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    l.into_iter().map(|k| t.solids[k.1 as usize]).collect()
}
// whether somebody can begin here: no house in the way
pub fn clear(p: Vec2, r: f32) -> bool {
    out_whole(p, f32::MIN * 0.5, r, f32::MAX, 0.0) == Vec2::ZERO
}
// whether a building stands on this place of the world, be it a house of a village or one of the city
pub fn built(p: DVec2) -> bool {
    let city = downtown::get().is_some_and(|c| {
        let q = c.mine(p);
        c.city.lots.iter().any(|l| { let d = Vec2::from_angle(-l.way).rotate(q - Vec2::from(l.at)).abs(); d.x < l.half.0 && d.y < l.half.1 })
    });
    city || get().is_some_and(|t| t.at(p).any(|s| !s.deck && s.mine(p).abs().cmplt(s.half).all()))
}
// The nearest place to p where somebody can stand in the open: dry, not steep, nothing in the way and nothing overhead. `free`: what else there is to ask
pub fn outdoors(p: Vec2, free: impl Fn(Vec2) -> bool) -> Option<Vec2> {
    (0..40_000).map(|k| p + Vec2::from_angle(k as f32 * 2.3999632) * (k as f32).sqrt() * 1.5).find(|q| {
        let (bed, water) = world::land(q.x, q.y);
        let y = downtown::ground(q.x, q.y);
        let steep = |d: Vec2| (downtown::ground(q.x + d.x, q.y + d.y) - y).abs() > 0.8;
        bed > 0.5 && water < bed && clear(*q, 0.8) && out(*q, y, 0.8, 2.2, 0.3) == Vec2::ZERO && top(*q, f32::MAX).is_none_or(|t| t < y + 0.3) && !steep(Vec2::X) && !steep(Vec2::Y) && free(*q)
    })
}
// the edge of a place, to arrive at: on a street or a path, outside every house, looking at its middle. `at` from the middle of the world
pub fn arrive(at: DVec2, wide: f32) -> Option<(DVec2, f32)> {
    let t = get()?;
    let want = (wide * 0.35).clamp(20.0, 160.0);
    let ways = t.items.iter().filter_map(|i| match i { Item::Way(a, b, _) => Some(*a + off(*a, *b).as_dvec2() * 0.5), _ => None });
    // the streets of the city are its own, not among what the towns are made of
    let city = downtown::get().map_or(vec![], |c| c.middles());
    let p = ways.chain(city).map(|m| (off(at, m), m)).filter(|m| m.0.length() < wide + 300.0).min_by(|a, b| (a.0.length() - want).abs().total_cmp(&(b.0.length() - want).abs()))?.1;
    let d = off(p, at);
    Some((p, d.x.atan2(d.y)))
}

// ---- For the programs on the card
// What a way is, as `way_at` in common.wgsl reads it: its surface in bits 0-1, and what lies there
const EARTH: u32 = 0;
const GRAVEL: u32 = 1;
const COBBLES: u32 = 2;
const SETTS: u32 = 3;
const COAL: u32 = 4;
const STRAW: u32 = 8;
const PATCH: u32 = 16;
const PLAIN: u32 = 64; // the city has covered it: nothing grows there, and it is not drawn as a way
const YARD: u32 = 32; // a patch: the ground round one building; how well off they are in bits 8..15 (common.wgsl: yard_ground)
// the average wealth of the buildings along a street, below and above which it is paved worse or better
// (in a generated world a tenth of the streets average under 0.56, a tenth over 0.77)
const POOR: f32 = 0.56;
const RICH: f32 = 0.76;
// the streets laid with stone, by squares of 64 m, for what has to know it off the card (no mud prints on stone)
type Stone = HashMap<(i32, i32), Vec<(DVec2, Vec2, f32)>>;
static STONE: std::sync::OnceLock<Stone> = std::sync::OnceLock::new();
const STONE_SQ: f64 = 64.0;
fn stone_cell(p: DVec2) -> (i32, i32) {
    ((p.x.rem_euclid(LONG) / STONE_SQ) as i32, (p.y.rem_euclid(LONG) / STONE_SQ) as i32)
}
fn stone_of(ways: &[(DVec2, DVec2, f32, u32)]) -> Stone {
    let mut all = Stone::new();
    for (a, b, half, _) in ways.iter().filter(|w| w.3 & PATCH == 0 && w.3 & 3 >= COBBLES && w.2 >= 1.0) {
        let d = off(*a, *b);
        let n = (d.length() / 16.0).ceil().max(1.0) as i32;
        let mut cells: Vec<_> = (0..=n).map(|k| stone_cell(*a + (d * (k as f32 / n as f32)).as_dvec2())).collect();
        cells.dedup();
        cells.into_iter().for_each(|c| all.entry(c).or_default().push((*a, d, *half)));
    }
    all
}
fn on_stone(all: &Stone, p: DVec2) -> bool {
    let c = stone_cell(p);
    let n = (LONG / STONE_SQ) as i32;
    (-1..=1).any(|j| (-1..=1).any(|i| {
        all.get(&((c.0 + i).rem_euclid(n), (c.1 + j).rem_euclid(n))).is_some_and(|l| l.iter().any(|(a, d, half)| {
            let m = off(*a, p);
            (m - *d * (m.dot(*d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).length() < *half
        }))
    }))
}
// whether there is stone underfoot here (known once the streets have been laid out for the card)
pub fn paved(p: DVec2) -> bool {
    STONE.get().is_some_and(|s| on_stone(s, p))
}
struct Dressed {
    ways: Vec<(DVec2, DVec2, f32, u32)>, // from, to, half as wide, what it is
}
// What each street is paved with (by how many live round it, and whether it is a centre), the worn way from every front door to the street, and
// what lies before the barns and the mines. From the buildings alone: the same world, the same streets
fn dressing(t: &Towns) -> Dressed {
    use worldsim::people::trades;
    const WIDE: f64 = 64.0;
    let cell = |p: DVec2| ((p.x.rem_euclid(LONG) / WIDE) as i32, (p.y.rem_euclid(LONG) / WIDE) as i32);
    let round_world = |c: (i32, i32)| { let n = (LONG / WIDE) as i32; (c.0.rem_euclid(n), c.1.rem_euclid(n)) };
    let mut houses: HashMap<(i32, i32), Vec<&Solid>> = HashMap::new();
    for s in t.houses().iter().filter(|s| s.alone()) {
        houses.entry(cell(s.at)).or_default().push(s);
    }
    let houses = &houses;
    let round = move |p: DVec2, n: i32| {
        let c = cell(p);
        (-n..=n).flat_map(move |j| (-n..=n).filter_map(move |i| houses.get(&round_world((c.0 + i, c.1 + j))))).flatten().copied()
    };
    let is = |s: &Solid, l: &[usize]| s.inner.as_ref().is_some_and(|i| l.contains(&(i.trade as usize)));
    let mut ways = vec![];
    let mut streets: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for i in &t.items {
        let Item::Way(a, b, half) = i else { continue };
        let d = off(*a, *b);
        let mid = *a + d.as_dvec2() * 0.5;
        let mut what = EARTH;
        let mut kept = 168; // (neither: a country road) how well off those along it are (bits 8..15, as of a yard)
        if *half > 2.0 {
            let many = round(mid, 3).filter(|s| off(s.at, mid).length() < 130.0).count();
            let by = |s: &Solid| { let m = off(*a, s.at); (m - d * (m.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).length() };
            let centre = round(mid, 2).any(|s| is(s, &[trades::INN, trades::SHOP, trades::HALL, trades::OFFICE, trades::BAKER]) && by(s) < 25.0);
            what = match many {
                0..22 => EARTH,
                22..48 => GRAVEL,
                _ => COBBLES,
            };
            // (where people meet, the stones come first)
            if centre && many >= 10 {
                what = (what + 1).clamp(COBBLES, SETTS);
            }
            // those who live along it pay for it: a poor lane does without, a rich one gets better than its size would give
            let (sum, n) = round(mid, 2).filter(|s| by(s) < 30.0).filter_map(|s| s.inner.as_ref()).fold((0.0, 0), |a, i| (a.0 + i.facts.wealth, a.1 + 1));
            let money = if n == 0 { 0.66 } else { (sum / n as f32).clamp(0.0, 1.0) };
            if money < POOR {
                what = what.saturating_sub(1);
            } else if money > RICH && many >= 14 {
                what = (what + 1).min(COBBLES).max(what);       // (setts stay the centre's)
            }
            kept = (money * 255.0).round() as u32;
            let c = cell(mid);
            streets.entry(c).or_default().push(ways.len());
        }
        ways.push((*a, *a + d.as_dvec2(), *half, what | kept << 8));
    }
    for s in t.houses().iter().filter(|s| s.alone()) {
        let Some(inner) = &s.inner else { continue };
        let openings = crate::build::openings(inner);
        let door = s.at + (s.along * crate::build::front_door(&openings).at - s.back() * inner.half.y).as_dvec2();
        let front = -s.back();
        let c = cell(door);
        let about = (-1..=1).flat_map(|j| (-1..=1).map(move |i| round_world((c.0 + i, c.1 + j))));
        let nearest = about.filter_map(|at| streets.get(&at)).flatten().filter_map(|k| {
            let (a, b, half, what) = ways[*k];
            let d = off(a, b);
            let to = off(door, a);
            let on = to + d * ((-to).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (on.dot(front) > half).then(|| (on.length(), on, half, what))
        }).min_by(|a, b| a.0.total_cmp(&b.0));
        let mine = is(s, &[trades::MINE, trades::COLLIERY]);
        if let Some((far, on, half, what)) = nearest.filter(|x| x.0 < 14.0) {
            ways.push((door + (front * 0.5).as_dvec2(), door + (on * (1.0 - (half - 0.2) / far)).as_dvec2(), 0.45, what & 3));
            // what the carts drop where they turn in
            if mine {
                let at = door + on.as_dvec2();
                ways.push((at - (s.along * 5.0).as_dvec2(), at + (s.along * 5.0).as_dvec2(), half, PATCH | COAL));
            }
        }
        // the ground about the house, from before its door to behind it: worn by who lives there
        let level = if inner.trade == crate::houses::HOME { inner.facts.wealth.clamp(0.0, 1.0) } else { 0.3 };
        ways.push((door + (front * 0.6).as_dvec2(), s.at + (s.back() * (inner.half.y + 2.0)).as_dvec2(), inner.half.x + 2.5, PATCH | YARD | ((level * 255.0) as u32) << 8));
        let patch = |from: f32, to: f32| (door + (front * from).as_dvec2(), door + (front * to).as_dvec2());
        if is(s, &[trades::FARM, trades::HERDS]) {
            let (a, b) = patch(1.6, 3.0);
            ways.push((a, b, 2.2, PATCH | STRAW));
        }
        if mine {
            let (a, b) = patch(2.5, 5.0);
            ways.push((a, b, 3.5, PATCH | COAL));
        }
    }
    Dressed { ways }
}
// What is built, as texels for the layers 3 and on of the map of life (lw_m). For every cell of 512 m with something in it a list of its 16 x 16
// squares (where each one's own list begins, and how long it is), then the lists. Into `cells` goes where that of a cell begins
pub fn pack(cells: &mut [[u32; 4]]) -> Vec<[u32; 4]> {
    let mut o = vec![[0u32; 4]]; // 0 means nothing
    let t = get();
    const WAYS: f32 = 6.0; // so far from its edge a street is known
    const HOUSES: f32 = 17.0;
    let mut all: Vec<(u32, [u32; 4])> = vec![];
    let dressed = t.map_or(Dressed { ways: vec![] }, dressing);
    let _ = STONE.set(stone_of(&dressed.ways));
    let due = t.iter().flat_map(|t| &t.due).map(|s| Item::House(s.at, s.along, s.half));
    let houses = t.iter().flat_map(|t| &t.items).filter(|i| matches!(i, Item::House(..))).copied().chain(due).map(|i| (i, 0));
    let city = downtown::get().map_or(vec![], |c| c.paved());
    let ways = dressed.ways.iter().map(|w| (Item::Way(w.0, w.1, w.2), w.3)).chain(city.into_iter().map(|w| (Item::Way(w.0, w.1, w.2), PLAIN)));
    // (fields last: what reads the streets stops at the first that is none)
    let fields = crate::country::fields().iter().map(|f| (Item::Field(f.at, f.along, f.half, f.code()), 0));
    for (i, what) in ways.chain(houses).chain(fields) {
        let (a, d, reach) = match &i {
            Item::Way(a, b, half) => (*a, off(*a, *b), WAYS + half),
            Item::House(a, _, half) => (*a, Vec2::ZERO, HOUSES + half.length()),
            Item::Field(a, _, half, _) => (*a, Vec2::ZERO, 6.0 + half.length()),
        };
        let a = DVec2::new(a.x.rem_euclid(LONG), a.y.rem_euclid(LONG));
        let c = |v: f64| (v / SQ).floor() as i32;
        let r = reach as f64;
        for y in c(a.y + d.y.min(0.0) as f64 - r)..=c(a.y + d.y.max(0.0) as f64 + r) {
            for x in c(a.x + d.x.min(0.0) as f64 - r)..=c(a.x + d.x.max(0.0) as f64 + r) {
                let m = (DVec2::new(x as f64 + 0.5, y as f64 + 0.5) * SQ - a).as_vec2();
                let k = (m.dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                if (m - d * k).length() > reach + SQ as f32 * 0.7072 {
                    continue;
                }
                let (cx, cy) = (x.div_euclid(16), y.div_euclid(16));
                let from = DVec2::new(cx as f64, cy as f64) * 512.0;
                let two = |p: Vec2| { let q = |v: f32| ((v / 1024.0).clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32; q(p.x) | q(p.y) << 16 };
                let p = (a - from).as_vec2();
                let it = match &i {
                    Item::Way(_, _, half) => [two(p), two(p + d), (half * 256.0) as u32 | what << 16, 0],
                    Item::House(_, along, half) => [two(p), two(*along * 1024.0), (half.x * 256.0) as u32 | ((half.y * 256.0) as u32) << 16, 1],
                    Item::Field(_, along, half, code) => [two(p), two(*along * 1024.0), (half.x * 256.0) as u32 | ((half.y * 256.0) as u32) << 16, 2 + code],
                };
                let cell = (cy & 511) as u32 * 512 + (cx & 511) as u32;
                all.push((cell << 8 | (y.rem_euclid(16) * 16 + x.rem_euclid(16)) as u32, it));
            }
        }
    }
    // (in each square the ways first: way_at stops at the first house)
    all.sort_by_key(|a| (a.0, a.1[3]));
    for c in all.chunk_by(|a, b| a.0 >> 8 == b.0 >> 8) {
        let head = o.len();
        cells[(c[0].0 >> 8) as usize][2] = head as u32;
        o.resize(head + 64, [0; 4]);
        for s in c.chunk_by(|a, b| a.0 == b.0) {
            let (k, n) = ((s[0].0 & 255) as usize, s.len().min(255));
            o[head + k / 4][k % 4] = (o.len() as u32) << 8 | n as u32;
            o.extend(s[..n].iter().map(|s| s.1));
        }
    }
    o
}

// ---- Drawn
pub struct Homes {
    pub houses: wgpu::Buffer, // the ones with rooms, for rooms.wgsl
    pub walls: crate::walls::Walls,
    nears: wgpu::Buffer,      // for each building whether it is one of them
    pub openings: wgpu::Buffer,
    buf: wgpu::Buffer, // the pieces, one instance each
    draw: wgpu::RenderPipeline,
    bg: crate::view::Bound,
    casc: wgpu::RenderPipeline,
    bg_casc: Vec<crate::view::Bound>,
    sun: wgpu::RenderPipeline,
    suns: [wgpu::Buffer; 2],
    bg_sun: Vec<crate::view::Bound>,
    seen: std::cell::RefCell<Vec<std::ops::Range<u32>>>,
    close: std::cell::RefCell<Vec<(Vec4, std::ops::Range<u32>)>>, // with the middle from the eye, and how far it reaches
    pub city: Option<(downtown::Drawn, downtown::Eye)>, // where the world has one
}
const CORNERS: u32 = 42; // MASS_CORNERS in build.wgsl
pub struct Look3<'a> {
    pub g: &'a wgpu::Buffer,
    pub scene: &'a [wgpu::BindGroupEntry<'a>], // what its light needs: see fs_home
    pub fmt: wgpu::TextureFormat,
    pub depth: Option<wgpu::DepthStencilState>,
    pub ms: wgpu::MultisampleState,
}
// more into a map that has something in it
fn onto<'a>(e: &'a mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    e.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("homes near shadow"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
impl Homes {
    pub fn new(gpu: &Gpu, l: &Look3) -> Option<Homes> {
        let city = downtown::Drawn::new(gpu, l).map(|c| { let e = downtown::Eye::new(gpu, &c, l); (c, e) });
        let t = get().filter(|t| !t.inst.is_empty() || city.is_some())?;
        let d = &gpu.device;
        // (beside a city there may be no village at all)
        let init = |label, data: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: if data.is_empty() { &[0u8; 256] } else { data }, usage });
        let buf = init("homes", bytemuck::cast_slice(&t.masses), wgpu::BufferUsages::VERTEX);
        let buildings = init("buildings", bytemuck::cast_slice(&t.inst), wgpu::BufferUsages::STORAGE);
        let openings = init("openings", bytemuck::cast_slice(if t.openings.is_empty() { &[[0u32; 4]][..] } else { &t.openings }), wgpu::BufferUsages::STORAGE);
        let m = shader(gpu, "homes", &crate::rooms::source());
        let store = |label, size: usize| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let (houses, nears) = (store("houses", crate::rooms::MOST * crate::rooms::HOUSE), store("houses near by", t.inst.len().max(1) * 4));
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Uint32];
        let buffers = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Mass>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })];
        let draw = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("homes"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_home"), compilation_options: Default::default(), buffers: &buffers },
            primitive: Default::default(),
            depth_stencil: l.depth.clone(),
            multisample: l.ms,
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_home"), compilation_options: Default::default(), targets: &[Some(l.fmt.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let dark = |vs: &str, bias: wgpu::DepthBiasState| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: None,
            })
        };
        let (casc, sun) = (dark("vs_home_casc", wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), dark("vs_home_near", Default::default()));
        let ub = |label, data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("homes"), layout: &p.get_bind_group_layout(0), entries: e });
        let g0 = || wgpu::BindGroupEntry { binding: 0, resource: l.g.as_entire_binding() };
        let b253 = || wgpu::BindGroupEntry { binding: 253, resource: buildings.as_entire_binding() };
        let walls = crate::walls::Walls::new(gpu);
        let bg = group(&draw, &[&walls.entries()[..], &[g0(), wgpu::BindGroupEntry { binding: 249, resource: houses.as_entire_binding() }, wgpu::BindGroupEntry { binding: 250, resource: nears.as_entire_binding() }, b253(), wgpu::BindGroupEntry { binding: 254, resource: openings.as_entire_binding() }][..], l.scene].concat());
        let which: Vec<wgpu::Buffer> = (0..3u32).map(|k| ub("homes cascade", bytemuck::cast_slice(&[k, 0, 0, 0]))).collect();
        let bg_casc = which.iter().map(|w| group(&casc, &[g0(), b253(), wgpu::BindGroupEntry { binding: 252, resource: w.as_entire_binding() }])).collect();
        let suns = [0, 1].map(|_| ub("homes sun", &[0u8; 64]));
        let bg_sun = suns.iter().map(|s| group(&sun, &[g0(), b253(), wgpu::BindGroupEntry { binding: 251, resource: s.as_entire_binding() }])).collect();
        Some(Homes { walls, houses, nears, openings, buf, draw, bg, casc, bg_casc, sun, suns, bg_sun, seen: Default::default(), close: Default::default(), city })
    }
    // a house has rooms from now on (which of `houses` it is, + 1), or none any more (0)
    pub fn mark(&self, q: &wgpu::Queue, k: u32, v: u32) {
        if let Some(f) = get().and_then(|t| t.first.get(k as usize)) {
            q.write_buffer(&self.nears, *f as u64 * 4, bytemuck::bytes_of(&v));
        }
    }
    pub fn place(&self, q: &wgpu::Queue, houses: &[u8]) {
        q.write_buffer(&self.houses, 0, houses);
    }
    // which of them can be seen. eye from the middle of the world; vp for places counted from the eye
    pub fn pick(&self, eye: glam::DVec3, vp: Mat4, far: f32) {
        if let Some((c, e)) = &self.city {
            e.pick(c, eye, vp, far);
        }
        let Some(t) = get() else { return };
        let (mut seen, mut close) = (self.seen.borrow_mut(), self.close.borrow_mut());
        (seen.clear(), close.clear());
        // the four sides of what the camera sees
        let sides = downtown::sides(vp);
        for (small, (mid, wide, y, l)) in t.parts.iter().map(|p| (false, p)).chain(t.fine.iter().map(|p| (true, p))) {
            let d = off(DVec2::new(eye.x, eye.z), *mid);
            let gap = d.length() - wide;
            if gap > far.min(if small { FINE } else { far }) {
                continue;
            }
            let c = Vec3::new(d.x, y - eye.y as f32, d.y).extend(1.0);
            let put = |o: &mut Vec<std::ops::Range<u32>>| match o.last_mut() {
                Some(p) if p.end == l.start => p.end = l.end,
                _ => o.push(l.clone()),
            };
            if sides.iter().all(|s| s.dot(c) > -wide) {
                put(&mut seen);
            }
            if gap < 700.0 {
                close.push((c.truncate().extend(*wide), l.clone()));
            }
        }
    }
    // (those that follow on each other in one go)
    fn show(&self, p: &mut wgpu::RenderPass, l: impl Iterator<Item = std::ops::Range<u32>>) {
        p.set_vertex_buffer(0, self.buf.slice(..));
        let mut run = 0..0;
        for r in l {
            if r.start != run.end {
                p.draw(0..CORNERS, std::mem::replace(&mut run, r.start..r.start));
            }
            run.end = r.end;
        }
        p.draw(0..CORNERS, run);
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        if let Some((c, e)) = &self.city {
            e.draw(c, p);
        }
        let l = self.seen.borrow();
        if !l.is_empty() {
            p.set_pipeline(&self.draw);
            p.set_bind_group(0, &self.bg, &[]);
            self.show(p, l.iter().cloned());
        }
    }
    // The rooms of the city that are drawn, and the glass before them when they are (downtown.rs). rooms: the places in the list that are drawn; storeys: which of the city
    // may be. cut: as in `Globals`, with the house that is opened to be seen into from above
    pub fn open(&self, q: &wgpu::Queue, rooms: &[u32], storeys: &[(u32, u8)], cut: [[f32; 4]; 2]) {
        let (Some((c, _)), Some(t), Some(town)) = (&self.city, get(), downtown::get()) else { return };
        let mut l: Vec<u32> = rooms.iter().filter_map(|k| t.shop_in(*k)).collect();
        l.sort_unstable();
        // (all shops of a house or none, all of a storey or none: the front is one)
        let shops: Vec<u32> = l.chunk_by(|a, b| a == b).filter(|c| town.walls.fronts(c[0]).len() == c.len()).map(|c| c[0]).collect();
        let storeys: Vec<(u32, u8)> = storeys.iter().copied().filter(|(lot, j)| t.storey(*lot, *j).iter().all(|k| rooms.contains(k))).collect();
        let seen = (cut[1][3] > 0.0).then(|| { let k = (cut[1][1] - 0.5).max(0.0) as u32; t.flat(k).map(|f| f.lot).or_else(|| t.shop_in(k)) }).flatten().map_or(0.0, |lot| lot as f32 + 1.0);
        c.open(q, &shops, &storeys, cut[0][3] > 0.0, seen);
    }
    pub fn glass(&self, p: &mut wgpu::RenderPass) {
        self.city.iter().for_each(|(c, e)| e.glass(c, p));
    }
    // glass, after everything that can be seen through it, the sky as well; and how far what drives has moved since the picture before (trail.rs)
    pub fn clear(&self, p: &mut wgpu::RenderPass) {
        self.city.iter().for_each(|(c, e)| e.clear(c, p));
    }
    pub fn trail(&self, d: &wgpu::Device, e: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, to: &wgpu::TextureView) {
        self.city.iter().for_each(|(c, s)| s.trail(d, c, e, depth, to));
    }
    // into a cascade of the shadow maps (without rays)
    pub fn shade(&self, p: &mut wgpu::RenderPass, c: usize) {
        if let Some((t, e)) = &self.city {
            e.shade(t, p, c);
        }
        let l = self.close.borrow();
        if !l.is_empty() {
            p.set_pipeline(&self.casc);
            p.set_bind_group(0, &self.bg_casc[c], &[]);
            self.show(p, l.iter().map(|c| c.1.clone()));
        }
    }
    // into a map of the sun at close range, where the people get their shadows from. m: from places counted from the camera
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        if let Some((c, s)) = &self.city {
            s.sun(q, k, m);
            s.cast_houses(c, &mut onto(e, view), k);
        }
        let l = self.close.borrow();
        if l.is_empty() {
            return;
        }
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = onto(e, view);
        p.set_pipeline(&self.sun);
        p.set_bind_group(0, &self.bg_sun[k], &[]);
        // (only what lies on this map as the sun sees it)
        let wide = m.row(0).truncate().length();
        let on = |c: &Vec4| { let q = m.project_point3(c.truncate()); q.x.abs().max(q.y.abs()) < 1.0 + c.w * wide };
        self.show(&mut p, l.iter().filter(|c| on(&c.0)).map(|c| c.1.clone()));
    }
    // the same for what stands in the streets: its trees move in the wind
    pub fn cast_streets(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        if let Some((c, s)) = &self.city {
            s.sun(q, k, m);
            s.cast(c, &mut onto(e, view), k);
        }
    }
}

// ---- For the rays: two shapes, a box and the prism of a roof, as large as each house needs them
pub const RAYED: usize = 384; // houses and bridges the rays know, the nearest ones
pub const TAG: u32 = 0x40_0000; // says that a ray met one of them; below it the colour, 7 bits each
pub fn shapes() -> [(Vec<f32>, Vec<u32>); 2] {
    let quad = |i: u32| [i, i + 1, i + 2, i, i + 2, i + 3];
    // x and z from -1 to 1, y from 0 to 1
    let faces: [[[f32; 3]; 4]; 6] = [
        [[-1.0, 0.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 0.0, -1.0]],
        [[-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]],
        [[1.0, 0.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0], [1.0, 0.0, 1.0]],
        [[-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0]],
        [[-1.0, 1.0, -1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0]],
        [[-1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]],
    ];
    let b: Vec<f32> = faces.iter().flatten().flatten().copied().collect();
    let bi = (0..6).flat_map(|f| quad(f * 4)).collect();
    let slopes: [[[f32; 3]; 4]; 2] = [[[-1.0, 0.0, -1.0], [-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, -1.0]], [[-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]]];
    let ends: [[f32; 3]; 6] = [[1.0, 0.0, -1.0], [1.0, 1.0, 0.0], [1.0, 0.0, 1.0], [-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [-1.0, 1.0, 0.0]];
    let r: Vec<f32> = slopes.iter().flatten().flatten().copied().chain(ends.iter().flatten().copied()).collect();
    let ri = (0..2).flat_map(|f| quad(f * 4)).chain(8..14).collect();
    [(b, bi), (r, ri)]
}
// where each of them stands: which shape, how it is turned and stretched, its colour. eye from the middle of the world
pub fn rayed(eye: DVec2, half: f32, day: f32) -> Vec<(usize, [f32; 12], u32)> {
    let mut o = vec![];
    if let Some(t) = get() {
    for s in near(eye, half).iter().take(RAYED) {
        // seen from the side of the world the camera is on
        let d = off(eye, s.at);
        let at = Vec2::new((eye.x + d.x as f64) as f32, (eye.y + d.y as f64) as f32);
        ray_shapes(s, if s.deck { &[] } else { t.masses(s.k) }, at, &mut o);
    }
    }
    if let Some(c) = downtown::get() {
        c.rayed(eye, half, day, 2 * RAYED, &mut o);
    }
    o
}
// its colour, for the light that comes back from it
pub fn ray_tag(c: [f32; 3]) -> u32 {
    TAG | c.iter().enumerate().fold(0, |t, (i, v)| t | ((v.sqrt().min(1.0) * 127.0) as u32) << (7 * i))
}
// the shapes of one building, standing at `at`
fn ray_shapes(s: &Solid, masses: &[Mass], at: Vec2, o: &mut Vec<(usize, [f32; 12], u32)>) {
    let (x, z) = (at.x, at.y);
    let (a, b) = (s.along, s.back());
    let tag = ray_tag;
    let put = |hx: f32, hz: f32, y0: f32, high: f32, up: f32| [a.x * hx, 0.0, b.x * hz, x, up, high, 0.0, y0, a.y * hx, 0.0, b.y * hz, z];
    // (a bridge is one box from end to end, not plank by plank and post by post)
    if s.deck {
        o.push((0, put(s.half.x, s.half.y, s.foot, s.eave - s.foot, s.rise * 0.5), tag(s.paint)));
        return;
    }
    // the walls and the first roof, which spans the house
    let roof = masses.iter().position(|m| m.kind() == build::ROOF);
    for (n, m) in masses.iter().enumerate() {
        let (hx, hz, y0, high) = (m.hi[0], m.hi[2], s.foot + m.lo[1], m.hi[1] - m.lo[1]);
        if m.kind() == build::WALLS {
            o.push((0, put(hx, hz, y0, high, 0.0), tag(s.paint)));
        } else if Some(n) == roof && high > 0.05 {
            let k = high / hz;
            // (not over its ends: they close the gable, and the wall there would lie in its own shadow)
            // (a prism has no sloped end: it goes half way down one)
            let hx = if s.hip > 0.0 { hx - hz.min(hx * 0.85) * s.hip * 0.5 } else { hx };
            o.push((1, put(hx, hz + OVER, y0 - k * OVER, high + k * OVER, 0.0), tag(s.cover) | 0x20_0000));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the rays get a box as large as the walls and a prism as large as the roof; the chimney casts no traced shadow
    // over a sloped end there is air where a gable would have wall and roof: feet and shots go by what is drawn
    // a shot stops at what stands against a house, and goes by beside it
    #[test]
    fn a_ray_enters_a_box() {
        let (lo, hi) = (Vec3::new(1.0, 0.0, -1.0), Vec3::new(2.0, 1.0, 1.0));
        assert_eq!(into_box(Vec3::new(0.0, 0.5, 0.0), Vec3::X, lo, hi, 10.0), Some(1.0));
        assert_eq!(into_box(Vec3::new(0.0, 1.5, 0.0), Vec3::X, lo, hi, 10.0), None);
        assert_eq!(into_box(Vec3::new(0.0, 0.5, 0.0), Vec3::X, lo, hi, 0.5), None);
        assert_eq!(into_box(Vec3::new(3.0, 0.5, 0.0), Vec3::X, lo, hi, 10.0), None);
    }
    #[test]
    fn hip_roofs_are_solid_as_drawn() {
        let gable = Solid { at: DVec2::ZERO, along: Vec2::X, half: Vec2::new(5.0, 3.0), foot: 10.0, eave: 13.0, ridge: 15.0, hip: 0.0, rise: 0.0, deck: false, paint: [0.3; 3], cover: [0.1; 3], k: 0, inner: None, shop: NO_SHOP };
        let (hip, half) = (Solid { hip: 1.0, ..gable }, Solid { hip: 0.5, ..gable });
        let end = Vec2::new(4.9, 0.0);
        assert!(gable.roof(end) == 15.0 && hip.roof(end) < 13.1 && (half.roof(Vec2::new(5.0, 0.0)) - 14.0).abs() < 0.01);
        assert!(hip.roof(Vec2::new(1.9, 0.0)) == 15.0 && gable.roof(Vec2::ZERO) == hip.roof(Vec2::ZERO));
        // nothing of it lies over its own roof
        for s in [gable, hip, half] {
            let o = world::to_local2(s.at);
            for c in s.corners() {
                assert!(c.y <= s.roof(Vec2::new(c.x - o.x, c.z - o.y)) + 0.01, "{c:?}");
            }
        }
    }
    #[test]
    fn rays_get_walls_and_roof() {
        let s = Solid { at: DVec2::ZERO, along: Vec2::X, half: Vec2::new(4.0, 3.0), foot: 10.0, eave: 13.0, ridge: 15.0, hip: 0.0, rise: 0.0, deck: false, paint: [0.3; 3], cover: [0.1; 3], k: 0, inner: None, shop: NO_SHOP };
        let mut o = vec![];
        let i = crate::houses::Inside { half: Vec2::new(4.0, 3.0), storeys: 1, high: 2.6, deep: 0.3, key: 0, trade: crate::houses::HOME, seed: 2, facts: Default::default() };
        let masses = [build::Mass { lo: [-4.0, 0.0, -3.0], shape: build::WALLS, hi: [4.0, 3.0, 3.0], of: 0 }, build::Mass { lo: [-4.0, 3.0, -3.0], shape: build::ROOF, hi: [4.0, 5.0, 3.0], of: 0 }];
        assert!(build::house(&i, [4.0, 3.0, 3.0, 2.0], 0).0.len() >= 2);
        ray_shapes(&s, &masses, Vec2::new(100.0, 200.0), &mut o);
        assert_eq!(o.len(), 2);
        assert_eq!((o[0].0, o[0].1), (0, [4.0, 0.0, -0.0, 100.0, 0.0, 3.0, 0.0, 10.0, 0.0, 0.0, 3.0, 200.0]));
        // (out over the eaves at front and back, down along the slope)
        let (k, m) = (o[1].0, o[1].1);
        assert!(k == 1 && (m[10] - (3.0 + OVER)).abs() < 1e-5 && (m[7] - (13.0 - OVER * 2.0 / 3.0)).abs() < 1e-5 && (m[5] + m[7] - 15.0).abs() < 1e-5, "{m:?}");
    }
    // the walls, the roofs and what the card is told, held against the list of what stands; WORLD=worlds/<seed> another world
    // prints show on earth and not on stone, on both sides of where the world wraps
    #[test]
    fn stone_underfoot() {
        let w = |x: f64, z: f64, what: u32| (DVec2::new(x, z), DVec2::new(x + 40.0, z), 2.6, what);
        let s = stone_of(&[w(100.0, 100.0, COBBLES), w(100.0, 300.0, GRAVEL), w(LONG - 20.0, 500.0, SETTS)]);
        assert!(on_stone(&s, DVec2::new(120.0, 101.0)) && !on_stone(&s, DVec2::new(120.0, 104.0)));
        assert!(!on_stone(&s, DVec2::new(120.0, 300.0)));
        assert!(on_stone(&s, DVec2::new(10.0, 500.0)));
    }
    // A world with a city: who lives or works in it does so in its own houses. What stands elsewhere has a place of its own
    #[test]
    fn a_city_has_its_own_houses() {
        let dir = landmap::dir();
        if !std::path::Path::new(&dir).join("city.bin").exists() {
            return println!("SKIPPED: no city.bin in {dir}");
        }
        load(&|_| {});
        let (t, c, b) = (get().expect("people live here"), downtown::get().expect("a city"), people().unwrap());
        let ours = |p: (f32, f32)| c.holds(DVec2::new(p.0 as f64, p.1 as f64));
        let homes = (0..b.homes as u32).filter(|h| b.house(*h).to > b.today && ours(b.house(*h).at)).count();
        let at = t.solids.iter().filter(|s| !s.deck && s.shop == NO_SHOP).collect::<Vec<_>>();
        let in_it = at.iter().filter(|s| c.holds(s.at)).count();
        let mut spots: Vec<_> = at.iter().map(|s| ((s.at.x * 2.0) as i64, (s.at.y * 2.0) as i64)).collect();
        spots.sort_unstable();
        let twice = spots.windows(2).filter(|w| w[0] == w[1]).count();
        println!("{homes} homes in the {} houses of the city; {} houses elsewhere, {in_it} of them on its ground, {twice} on the spot of another", c.city.lots.len(), at.len());
        let same = |a: (f32, f32), p: DVec2| (a.0 as f64 - p.x).abs() < 0.6 && (a.1 as f64 - p.y).abs() < 0.6;
        for w in spots.windows(2).filter(|w| w[0] == w[1]).take(1) {
            let p = DVec2::new(w[0].0 as f64 * 0.5, w[0].1 as f64 * 0.5);
            let homes: Vec<_> = (0..b.homes as u32).map(|h| b.house(h)).filter(|h| h.to > b.today && same(h.at, p)).map(|h| (h.from, h.to)).collect();
            let firms: Vec<_> = (0..b.firms as u32).filter(|f| b.shop(*f).to > b.today && same(b.shop(*f).at, p)).map(|f| (b.trade(f), b.shop(f).from)).collect();
            println!("  twice at {p}: homes (from, to) {homes:?}, firms (trade, from) {firms:?}; today {}", b.today);
        }
        assert!(homes > c.city.lots.len() && in_it == 0 && twice == 0);
    }
    #[test]
    fn towns_stand() {
        needs!(Assets);
        landmap::choose(std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into()));
        set_world(&Params::default());
        let t0 = Instant::now();
        load(&|_| {});
        let t = get().expect("people live here");
        println!("{} solids, {} drawn pieces in {} parts, {} in the squares, {:.2} s", t.solids.len(), t.inst.len(), t.parts.len(), t.near.len(), t0.elapsed().as_secs_f32());
        assert_eq!(t.parts.iter().chain(&t.fine).map(|p| p.3.len()).sum::<usize>(), t.masses.len());
        assert_eq!((0..t.houses().len() as u32).map(|k| t.masses(k).len()).sum::<usize>(), t.parts.iter().map(|p| p.3.len()).sum::<usize>());
        let mut cells = vec![[0u32; 4]; 512 * 512];
        let t0 = Instant::now();
        let data = pack(&mut cells);
        println!("{} texels for the card, {} cells, {:.2} s", data.len(), cells.iter().filter(|c| c[2] > 0).count(), t0.elapsed().as_secs_f32());
        // as `built` in common.wgsl reads it
        let built = |p: DVec2| -> (f32, f32) {
            let c = (p / 512.0).floor();
            let first = cells[((c.y as i32 & 511) * 512 + (c.x as i32 & 511)) as usize][2];
            let (mut way, mut wall) = (1e3f32, 1e3f32);
            if first == 0 {
                return (way, wall);
            }
            let q = (p - c * 512.0).as_vec2();
            let k = (q.y / 32.0) as usize * 16 + (q.x / 32.0) as usize;
            let l = data[first as usize + k / 4][k % 4];
            for i in 0..l & 255 {
                let t = data[((l >> 8) + i) as usize];
                let two = |v: u32| Vec2::new((v & 65535) as u16 as i16 as f32, (v >> 16) as u16 as i16 as f32) / 32767.0;
                let (a, b) = (two(t[0]) * 1024.0, two(t[1]));
                if t[3] == 0 {
                    if t[2] >> 16 & PATCH != 0 {
                        continue;
                    }
                    let d = b * 1024.0 - a;
                    let u = ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
                    way = way.min((q - a - d * u).length() - (t[2] & 0xffff) as f32 / 256.0);
                } else {
                    let m = q - a;
                    let e = Vec2::new(m.dot(b).abs(), m.dot(Vec2::new(-b.y, b.x)).abs()) - Vec2::new((t[2] & 65535) as f32, (t[2] >> 16) as f32) / 256.0;
                    wall = wall.min(e.max(Vec2::ZERO).length() + e.max_element().min(0.0));
                }
            }
            (way, wall)
        };
        let (mut k, mut wrong, mut lowest, mut steepest) = (1u32, [0; 6], f32::MAX, 0.0f32);
        let mut rnd = || { k = worldsim::grid::hash(k.wrapping_add(0x9e37_79b9)); (k >> 8) as f32 / 16777216.0 };
        // (the shops of the city stand in its buildings, on its streets: shops.rs has a test for them)
        for s in t.houses().iter().filter(|s| !s.deck && s.shop == NO_SHOP) {
            lowest = lowest.min(land_abs(s.at.x, s.at.y).0 - land_abs(s.at.x, s.at.y).1);
            steepest = steepest.max(s.eave - s.foot);
            for _ in 0..4 {
                let (u, v) = (rnd() * 2.0 - 1.0, rnd() * 2.0 - 1.0);
                let (q, side) = (Vec2::new(u, v) * (s.half + 3.0), s.back());
                let p = s.at + (s.along * q.x + side * q.y).as_dvec2();
                let e = q.abs() - s.half;
                let d = e.max(Vec2::ZERO).length() + e.max_element().min(0.0);
                let (way, wall) = built(p);
                let local = world::to_local2(p);
                let y = land_abs(s.at.x, s.at.y).0;
                let push = out(local, y, 0.3, 1.7, 0.5);
                // the card, the walls for walking and the list have to say the same
                wrong[0] += (wall > d + 0.15) as i32;
                if d < 0.0 && way < 0.0 {
                    println!("  {:.2} m into a way: the house at {:.1} {:.1}, half {:?}, at {q}; {} m from the city", -way, s.at.x, s.at.y, s.half, downtown::get().map_or(f32::MAX, |c| c.middles().iter().map(|m| off(s.at, *m).length()).fold(f32::MAX, f32::min)));
                    wrong[1] += 1;
                }
                wrong[2] += (d < -0.1 && push == Vec2::ZERO) as i32;
                wrong[3] += (d < -0.02 && top(local, 1e9).is_none()) as i32;
                let again = out(local + push, y, 0.28, 1.7, 0.5);
                // (between two houses one step may lead to the next: it has to end there)
                let last = out(local + push + again, y, 0.28, 1.7, 0.5);
                if push != Vec2::ZERO && again.length() > 0.05 && last.length() > 0.05 {
                    println!("  at {:.1} {:.1} out of one, {:.2} into another, then {:.2}", s.at.x, s.at.y, again.length(), last.length());
                    wrong[4] += 1;
                }
                // looking at it from outside a ray ends at its wall
                if d > 0.5 {
                    let to = world::to_local2(s.at) - local;
                    let l = to.length();
                    if hit(Vec3::new(local.x, s.eave - 1.0, local.y), Vec3::new(to.x / l, 0.0, to.y / l), l).is_none_or(|h| h > l - 2.0) {
                        println!("  from {d:.2} m away, half {:?} at {q}, {l:.2} m: {:?}", s.half, hit(Vec3::new(local.x, s.eave - 1.0, local.y), Vec3::new(to.x / l, 0.0, to.y / l), l));
                        wrong[5] += 1;
                    }
                }
            }
        }
        let decks: Vec<&Solid> = t.solids.iter().filter(|s| s.deck).collect();
        // the planks lie over water and ground from one end to the other
        let (mut under, mut worst) = (0, 0.0f32);
        for s in &decks {
            let deep = (-8..=8).map(|i| { let u = i as f32 / 8.0 * (s.half.x - 0.3); let p = s.at + (s.along * u).as_dvec2(); let l = land_abs(p.x, p.y); l.0.max(l.1) - s.eave - s.lift(u) }).fold(f32::MIN, f32::max);
            under += (deep > 0.05) as i32;
            if deep > 0.05 || (s.rise / s.half.x * 0.5).abs() > 0.45 {
                println!("  bridge at {:.0} {:.0}: {deep:.2} m deep, piece {:.1} m long, climbs {:.2} per metre", s.at.x, s.at.y, s.half.x * 2.0, s.rise / s.half.x * 0.5);
            }
            worst = worst.max(deep);
        }
        println!("{wrong:?} of {} looks wrong; the lowest house stands {lowest:.2} m over the water, the highest wall is {steepest:.1} m; {} bridges, {under} of them under water or ground, at most {worst:.2} m; steepest {:.2}", (t.solids.len() - decks.len()) * 4, decks.len(), decks.iter().map(|s| (s.rise / s.half.x * 0.5).abs()).fold(0.0, f32::max));
        assert!(wrong == [0; 6] && lowest > 0.5);
        let (p, w) = t.places.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        // every place on the map can be gone to, the city as well
        for (p, w) in &t.places {
            let (a, _) = arrive(*p, *w).unwrap_or_else(|| panic!("no way leads to the place at {:.0} {:.0}, {w:.0} m wide", p.x, p.y));
            assert!(clear(world::to_local2(a), 0.5), "one is put down in a wall at {:.0} {:.0}", a.x, a.y);
        }
        let (a, _) = arrive(p, w).unwrap();
        println!("the widest place: {:.0} {:.0}, {w:.0} m; one arrives at {:.0} {:.0}, {:.0} m from the middle; {} things for the rays there", p.x, p.y, a.x, a.y, off(p, a).length(), rayed(p, 230.0, 180.0).len());
        assert!(clear(world::to_local2(a), 0.5));
    }
    // Houses, bridges and their shadows on a device that is the processor itself, never the card; the ground under them has the colours of what the
    // programs for trees and grass are told (`built`), and a dot where a tree would stand
    //   OUT=<folder> WORLD=<folder of a world> cargo test --release homes_by_hand -- --nocapture
    // the ground the graphics card works out, against the one the houses stand on and people walk on
    #[test]
    fn land_is_the_same_on_the_card() {
        needs!(Windows, Assets);
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() })).expect("the one of Windows");
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let gpu = Gpu { instance, adapter, device, queue, name: "the processor".into() };
        let (d, q) = (&gpu.device, &gpu.queue);
        landmap::choose(std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into()));
        let pr = Params::default();
        set_world(&pr);
        load(&|_| {});
        landmap::load(&gpu);
        let Some(t) = get() else { return };
        let homes: Vec<&Solid> = t.houses().iter().filter(|s| !s.deck).collect();
        let l: Vec<DVec2> = (0..60).flat_map(|k| { let s = homes[k * homes.len() / 60]; (0..16).map(move |i| { let p = s.at + s.turn(Vec2::new((i % 4) as f32 / 1.5 - 1.0, (i / 4) as f32 / 1.5 - 1.0) * s.half).as_dvec2(); DVec2::new(p.x as f32 as f64, p.y as f32 as f64) }) }).collect();
        let mut gl: Globals = bytemuck::Zeroable::zeroed();
        for i in 0..params::NP {
            gl.p[i / 4][i % 4] = pr.v[i];
        }
        gl.sun_rad = [0.0, 0.0, 0.0, landmap::maps().top];
        let st = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        let g = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&gl), usage: wgpu::BufferUsages::UNIFORM });
        let io = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&l.iter().map(|p| [p.x as f32, p.y as f32, 0.0, 0.0]).collect::<Vec<[f32; 4]>>()), usage: st });
        let src = "
@group(0) @binding(250) var<storage, read_write> io: array<vec4<f32>>;
@compute @workgroup_size(64) fn cs(@builtin(global_invocation_id) i: vec3<u32>) {
    if (i.x >= arrayLength(&io)) { return; }
    let p = io[i.x].xy;
    io[i.x].z = terrain_h(p);
    land_px = 0.05;
    io[i.x].w = terrain_h(p);
}";
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(shader_text(src, false).into()) });
        let pipe = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &m, entry_point: Some("cs"), compilation_options: Default::default(), cache: None });
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: g.as_entire_binding() }, wgpu::BindGroupEntry { binding: 250, resource: io.as_entire_binding() }] });
        let rb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: io.size(), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &bg, &[]);
            p.dispatch_workgroups((l.len() as u32).div_ceil(64), 1, 1);
        }
        e.copy_buffer_to_buffer(&io, 0, &rb, 0, io.size());
        q.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let r: Vec<[f32; 4]> = bytemuck::cast_slice(&rb.slice(..).get_mapped_range().unwrap()).to_vec();
        let mut off: Vec<(f32, DVec2, f32, f32)> = r.iter().zip(&l).map(|(r, p)| { let h = land_abs(p.x, p.y).0; ((r[2] - h).abs(), *p, r[2], h) }).collect();
        off.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = off.len();
        println!("RESULT the card against the processor: median {:.3} m, one in ten {:.3}, most {:.3} (at {:.0} {:.0}: {:.2}, {:.2})", off[n / 2].0, off[n * 9 / 10].0, off[n - 1].0, off[n - 1].1.x, off[n - 1].1.y, off[n - 1].2, off[n - 1].3);
        assert!(off[n * 9 / 10].0 < 0.05, "the houses do not stand on the ground that is seen");
    }
    #[test]
    fn homes_by_hand() {
        let Ok(out) = std::env::var("OUT") else { return };
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() })).expect("the one of Windows");
        assert_eq!(adapter.get_info().device_type, wgpu::DeviceType::Cpu, "this would be a real card");
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let gpu = Gpu { instance, adapter, device, queue, name: "the processor".into() };
        let (d, q) = (&gpu.device, &gpu.queue);
        landmap::choose(std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into()));
        let mut pr = Params::default();
        pr.set("bounce", 0.0);
        set_world(&pr);
        load(&|_| {});
        landmap::load(&gpu);
        let t = get().expect("people live here");
        let (w, h) = (1280u32, 720u32);
        let hdr = wgpu::TextureFormat::Rgba16Float;
        let tex = |format, (w, h, n): (u32, u32, u32), samples, dimension, usage| d.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: n }, mip_level_count: 1, sample_count: samples, dimension, format, usage, view_formats: &[] });
        let (d2, d3) = (wgpu::TextureDimension::D2, wgpu::TextureDimension::D3);
        let draw = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let read = wgpu::TextureUsages::TEXTURE_BINDING;
        let (ms, depth) = (tex(hdr, (w, h, 1), 4, d2, draw), tex(wgpu::TextureFormat::Depth32Float, (w, h, 1), 4, d2, draw));
        let done = tex(hdr, (w, h, 1), 1, d2, draw | wgpu::TextureUsages::COPY_SRC);
        let shadow = tex(wgpu::TextureFormat::Depth32Float, (2048, 2048, 3), 1, d2, draw | read);
        let one = tex(hdr, (1, 1, 1), 1, d2, read | wgpu::TextureUsages::COPY_DST);
        q.write_texture(one.as_image_copy(), bytemuck::cast_slice(&[0x3c00u16; 4]), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(8), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        let box3 = tex(hdr, (1, 1, 1), 1, d3, read);
        let v = |t: &wgpu::Texture| t.create_view(&Default::default());
        let (msv, dv, done_v, one_v, box_v) = (v(&ms), v(&depth), v(&done), v(&one), v(&box3));
        let sh_all = shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let sh: Vec<_> = (0..3).map(|k| shadow.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: k, array_layer_count: Some(1), ..Default::default() })).collect();
        let lin = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let cmp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let g = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let hmap = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let tv = wgpu::BindingResource::TextureView;
        let scene = [
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 52, resource: tv(&box_v) },
            wgpu::BindGroupEntry { binding: 53, resource: tv(&box_v) },
            wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(&lin) },
            wgpu::BindGroupEntry { binding: 94, resource: tv(&one_v) },
            wgpu::BindGroupEntry { binding: 8, resource: tv(&sh_all) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&cmp) },
            wgpu::BindGroupEntry { binding: 192, resource: tv(&box_v) },
            wgpu::BindGroupEntry { binding: 194, resource: wgpu::BindingResource::Sampler(&lin) },
        ];
        let ds = wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() };
        let msaa = wgpu::MultisampleState { count: 4, ..Default::default() };
        let homes = Homes::new(&gpu, &Look3 { g: &g, scene: &scene, fmt: hdr, depth: Some(ds.clone()), ms: msaa }).unwrap();
        let src = "
struct GV { @builtin(position) pos: vec4<f32>, @location(0) rel: vec3<f32>, @location(1) n: vec4<f32> }
@vertex fn vs(@location(0) p: vec4<f32>, @location(1) n: vec4<f32>) -> GV { let r = p.xyz - g.cam_pos.xyz; return GV(to_clip(r), r, n); }
@fragment fn fs(in: GV) -> @location(0) vec4<f32> {
    let wp = world_of(in.rel);
    let n = normalize(in.n.xyz);
    let bu = built(wp.xz);
    var c = vec3<f32>(0.07, 0.12, 0.03) * (0.8 + 0.4 * vnoise(wp.xz * 0.3));
    c = mix(c, vec3<f32>(0.24, 0.19, 0.13), 0.7 * (1.0 - smoothstep(0.1, 1.7, bu.y)));
    c = mix(c, select(vec3<f32>(0.20, 0.15, 0.10), vec3<f32>(0.30, 0.24, 0.17), bu.z > 0.5), smoothstep(0.2, -0.2, bu.x));
    if (length(in.rel) < 260.0) {
        let c0 = vec2<i32>(floor(wp.xz / CELL));
        for (var i = 0; i < 9; i++) {
            let k = c0 + vec2<i32>(i % 3 - 1, i / 3 - 1);
            let key = cell_key(k.x, k.y);
            let tp = cell_tree_pos(k.x, k.y, key);
            if (length(tp - wp.xz) < 0.7 && cell_tree(tp, key).ok) { c = vec3<f32>(0.01, 0.0, 0.0); }
        }
    }
    if (in.n.w > 0.5) { c = vec3<f32>(0.02, 0.06, 0.08); }
    let l = sun_col() * max(dot(n, g.sun.xyz), 0.0) * shadow_k(sun_vis(wp + n * 0.1, in.pos.xy)) + amb(n);
    let dist = length(in.rel);
    return vec4<f32>(fogged(c * l, dist, in.rel / dist), 1.0);
}";
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(shader_text(src, false).into()) });
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let ground = d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None, layout: None, multiview_mask: None, cache: None, primitive: Default::default(), depth_stencil: Some(ds), multisample: msaa,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(hdr.into())] }),
        });
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor { label: None, layout: &ground.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: g.as_entire_binding() }, scene[5].clone(), scene[6].clone()] });
        // ---- where to look from
        let (p, wide) = t.places.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let (a, yaw) = arrive(p, wide).unwrap();
        let ground_at = |p: DVec2| { let l = land_abs(p.x, p.y); l.0.max(l.1) };
        let deck = t.solids.iter().filter(|s| s.deck && s.half.x > 5.0 && s.rise.abs() < 0.2).min_by(|x, y| off(p, x.at).length().total_cmp(&off(p, y.at).length())).unwrap();
        let by = deck.at + (deck.along * (deck.half.x + 9.0) + deck.back() * 11.0).as_dvec2();
        let views = [
            ("street", a, ground_at(a) as f64 + 1.7, Vec3::new(yaw.sin(), -0.03, yaw.cos())),
            ("town", a - glam::DVec2::new(yaw.sin() as f64, yaw.cos() as f64) * 60.0, ground_at(a) as f64 + 60.0, Vec3::new(yaw.sin(), -0.45, yaw.cos())),
            ("bridge", by, deck.eave as f64 + 2.6, { let d = off(by, deck.at); Vec3::new(d.x, -2.6, d.y) }),
            ("door", a, ground_at(a) as f64 + 1.7, {
                let s = t.at(a).filter(|s| !s.deck).min_by(|x, y| off(a, x.at).length().total_cmp(&off(a, y.at).length())).unwrap();
                let d = off(a, s.at);
                Vec3::new(d.x, 1.0, d.y)
            }),
        ];
        let mesh = |mid: DVec2, step: f64, n: i32, down: f32| -> (wgpu::Buffer, wgpu::Buffer, u32) {
            let mut l: Vec<[f32; 8]> = vec![];
            for j in -n..=n {
                for i in -n..=n {
                    let p = mid + DVec2::new(i as f64, j as f64) * step;
                    let (g, w) = land_abs(p.x, p.y);
                    let y = |p: DVec2| ground_at(p);
                    let (dx, dz) = ((y(p + DVec2::new(1.0, 0.0)) - y(p - DVec2::new(1.0, 0.0))) * 0.5, (y(p + DVec2::new(0.0, 1.0)) - y(p - DVec2::new(0.0, 1.0))) * 0.5);
                    l.push([p.x as f32, g.max(w) - down, p.y as f32, 1.0, -dx, 1.0, -dz, (w > g) as i32 as f32]);
                }
            }
            let s = (2 * n + 1) as u32;
            let ix: Vec<u32> = (0..s - 1).flat_map(|j| (0..s - 1).flat_map(move |i| { let k = j * s + i; [k, k + s, k + 1, k + 1, k + s, k + s + 1] })).collect();
            let b = |c: &[u8], u| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: c, usage: u });
            (b(bytemuck::cast_slice(&l), wgpu::BufferUsages::VERTEX), b(bytemuck::cast_slice(&ix), wgpu::BufferUsages::INDEX), ix.len() as u32)
        };
        let bpr = (w * 8).next_multiple_of(256);
        let rb = d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let sun = Vec3::new(0.62, 0.60, 0.50).normalize();
        for (name, at, y, fwd) in views {
            let fwd = fwd.normalize();
            let eye = Vec3::new(at.x as f32, y as f32, at.y as f32);
            let right = fwd.cross(Vec3::Y).normalize();
            let aspect = w as f32 / h as f32;
            let tan = 30f32.to_radians().tan();
            let vp = Mat4::from_cols((right / (tan * aspect)).extend(0.0), (right.cross(fwd) / tan).extend(0.0), Vec4::new(0.0, 0.0, 0.0, 0.1), fwd.extend(0.0)).transpose();
            let mut gl: Globals = bytemuck::Zeroable::zeroed();
            (gl.vp_rel, gl.vpt_rel, gl.prev_rel) = (vp.to_cols_array_2d(), vp.to_cols_array_2d(), vp.to_cols_array_2d());
            gl.cam_pos = eye.extend(0.0).to_array();
            gl.cam_right = right.extend(0.577 * aspect).to_array();
            gl.cam_up = right.cross(fwd).extend(0.577).to_array();
            gl.cam_fwd = fwd.extend(h as f32).to_array();
            gl.sun = sun.extend(1e6).to_array();
            let lt = params::light(&pr, sun, eye.y);
            gl.sun_rad = lt.sun_rad.extend(landmap::maps().top).to_array();
            gl.amb_sky = lt.amb_sky.extend(lt.exposure).to_array();
            gl.amb_gnd = lt.amb_gnd.extend(0.0).to_array();
            gl.ms = lt.ms.extend(0.0).to_array();
            (gl.atmo0, gl.atmo1, gl.atmo2, gl.cloud_st) = params::frame_atmo(&pr, sun.y);
            for i in 0..params::NP {
                gl.p[i / 4][i % 4] = pr.v[i];
            }
            let (rl, ul) = (Vec3::Y.cross(sun).normalize(), sun.cross(Vec3::Y.cross(sun).normalize()));
            for c in 0..3 {
                let (rr, zr) = (CASC_R[c], zr_of(CASC_R[c]));
                let cen = eye + Vec3::new(fwd.x, 0.0, fwd.z) * rr * 0.25;
                let row = |v: Vec3, k: f32, o: f32| (v * k).extend(o);
                let (r0, r1, r2) = (row(rl, 1.0 / rr, -rl.dot(cen) / rr), row(ul, 1.0 / rr, -ul.dot(cen) / rr), row(-sun, 0.5 / zr, (cen.dot(sun) + zr) * 0.5 / zr));
                gl.sm[c] = Mat4::from_cols(r0, r1, r2, Vec4::W).transpose().to_cols_array_2d();
                gl.sm_bias[c] = CASC_BIAS_M[c] / (2.0 * zr);
                gl.sm_r[c] = rr;
            }
            gl.sm_bias[3] = 1.0;
            q.write_buffer(&g, 0, bytemuck::bytes_of(&gl));
            homes.pick(eye.as_dvec3(), vp, 8000.0);
            let t0 = Instant::now();
            let near = mesh(at + glam::DVec2::new(fwd.x as f64, fwd.z as f64) * 130.0, 0.75, 260, 0.0);
            let far = mesh(at, 16.0, 190, 1.2);
            let mut e = d.create_command_encoder(&Default::default());
            let pass = |view| Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(if std::ptr::eq(view, &dv) { 0.0 } else { 1.0 }), store: wgpu::StoreOp::Store }), stencil_ops: None });
            for c in 0..3 {
                let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: pass(&sh[c]), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                homes.shade(&mut p, c);
            }
            {
                let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &msv, depth_slice: None, resolve_target: Some(&done_v), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.9, g: 1.3, b: 1.9, a: 1.0 }), store: wgpu::StoreOp::Store } })], depth_stencil_attachment: pass(&dv), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                homes.draw(&mut p);
                p.set_pipeline(&ground);
                p.set_bind_group(0, &bg, &[]);
                for (v, i, n) in [&near, &far] {
                    p.set_vertex_buffer(0, v.slice(..));
                    p.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
                    p.draw_indexed(0..*n, 0, 0..1);
                }
            }
            e.copy_texture_to_buffer(done.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            q.submit(Some(e.finish()));
            rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let m = rb.slice(..).get_mapped_range().unwrap();
            let half = |b: &[u8]| { let h = u16::from_le_bytes([b[0], b[1]]); let (e, f) = ((h >> 10 & 31) as i32, (h & 1023) as f32); if h >> 15 == 1 { 0.0 } else if e == 0 { f / 16777216.0 } else { (1.0 + f / 1024.0) * 2f32.powi(e - 15) } };
            let px: Vec<u8> = (0..h as usize).flat_map(|y| (0..w as usize).flat_map(|x| { let o = y * bpr as usize + x * 8; [0, 2, 4, 6].map(|k| if k == 6 { 255 } else { let c = half(&m[o + k..]) * lt.exposure; ((c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14)).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8 }) }).collect::<Vec<_>>()).collect();
            drop(m);
            rb.unmap();
            studio::write_png(&format!("{out}/homes_{name}.png"), &px, w, h);
            println!("{name}: {:.0} {:.0}, {} houses in view in {} pieces, exposure {:.2}, {:.1} s", at.x, at.y, homes.seen.borrow().iter().map(|r| r.len()).sum::<usize>(), homes.seen.borrow().len(), lt.exposure, t0.elapsed().as_secs_f32());
        }
    }
}
