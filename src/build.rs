// The building kit: what a building is made of, worked out in this one place from what is known about it.
//   - `openings`: its windows, its front door and the board of a business, wall by wall. homes.wgsl paints them on the house far away,
//     houses.rs cuts the holes of the house near by from the same list
//   - `masses`: its solid pieces (walls, roof, chimney; the planks of a bridge). build.wgsl makes the triangles of each for the picture and
//     the shadows, towns.rs gives each its shape for the rays. Walls and roof are also what one bumps into (`towns::Solid`)
// A building is told in its own coordinates: x along its front, y up, z towards its back, the middle of its floor plan at 0.
// A new kind of piece gets a number here, its triangles in build.wgsl (`mass_point`) and its shape for the rays in towns::rayed.
use crate::houses::{Inside, HOME};
use crate::landmap;
use glam::{Vec2, Vec3};
use worldsim::people::book::{year, Book, Spot};
use worldsim::people::trades;

pub const OVER: f32 = 0.35; // how far a roof stands out (build.wgsl has the same)

// ---- what is known about a building: who lives there, since when, and in what land. Everybody who needs one of these asks here: the shapes,
// the surfaces, the yards, the rooms and the clothes. All of it comes from what is stored in the world, so old worlds have it too
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Facts {
    pub wealth: f32, // 0 poor .. 1 rich
    pub year: i32,   // of the world, in which it was built: 1..=300
    pub land: Land,
    pub home: Household,
}
// who lives there (a business: nobody, and its own trade)
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Household {
    pub heads: u8,    // how many
    pub babies: u8,   // of them under 3
    pub children: u8, // 3 to 14
    pub old: u8,      // 65 and over
    pub work: u8,     // the trade of the best paid of them; NO_WORK: nobody works
}
pub const NO_WORK: u8 = 255;
// of the ages of those who live there, and the jobs as `wealth` takes them
fn household(ages: &[i32], jobs: &[(usize, bool)]) -> Household {
    let count = |a: std::ops::Range<i32>| ages.iter().filter(|y| a.contains(y)).count().min(255) as u8;
    let best = jobs.iter().max_by(|a, b| (pay(a.0) + if a.1 { 0.2 } else { 0.0 }).total_cmp(&(pay(b.0) + if b.1 { 0.2 } else { 0.0 })));
    Household { heads: ages.len().min(255) as u8, babies: count(0..3), children: count(3..15), old: count(65..200), work: best.map_or(NO_WORK, |j| j.0 as u8) }
}
// the climate and the ground where it stands
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Land {
    pub warm: f32, // mean of the year at its own height, degrees
    pub rain: f32, // millimetres a year
    pub wood: f32, // how much of the land round it carries trees, 0..1
    pub rock: u8,  // the stone at hand: GRANITE .. GRAVEL
    pub habit: u8, // the way of building of that stretch of country (squares of 16 km)
}
pub const GRANITE: u8 = 0;
pub const GNEISS: u8 = 1;
pub const SLATE: u8 = 2;
pub const SANDSTONE: u8 = 3;
pub const LIMESTONE: u8 = 4;
pub const BASALT: u8 = 5;
pub const GRAVEL: u8 = 6; // clay and gravel: no building stone, so brick
impl Facts {
    // as the card has it (build.wgsl: wealth_of and so on): wealth 8 bits, year 9, rock 3, warmth 6 (from -20 degrees), rain 6 (by 50 mm)
    pub fn packed(&self) -> u32 {
        let l = &self.land;
        (self.wealth.clamp(0.0, 1.0) * 255.0).round() as u32
            | (self.year.clamp(0, 511) as u32) << 8
            | (l.rock.min(7) as u32) << 17
            | ((l.warm + 20.0).round().clamp(0.0, 63.0) as u32) << 20
            | ((l.rain / 50.0).round().clamp(0.0, 63.0) as u32) << 26
    }
}
fn habit(at: (f32, f32)) -> u8 {
    let c = |v: f32| (v as f64 / 16384.0).floor() as i32 as u32;
    (worldsim::grid::hash(c(at.0).wrapping_mul(73856093) ^ c(at.1).wrapping_mul(19349663)) >> 24) as u8
}
// the land at a place counted from the middle of the world, `high` metres over the sea
pub fn land_at(at: (f32, f32), high: f32) -> Land {
    let maps = landmap::maps();
    let m = landmap::M as usize;
    let cell = |v: f32| ((v as f64 / 512.0).floor() as i64).rem_euclid(m as i64) as usize;
    let k = cell(at.1) * m + cell(at.0);
    let [air, rock, ..] = maps.m[2 * m * m + k];
    let air = air.to_le_bytes().map(|b| b as f32 / 255.0);
    let trees: u32 = maps.m[k].iter().flat_map(|w| w.to_le_bytes()).map(|b| (b & 15) as u32 + (b >> 4) as u32).sum();
    Land { warm: air[0] * 80.0 - 40.0 - 0.0065 * high.max(0.0), rain: air[2] * air[2] * 5000.0, wood: (trees as f32 / 15.0).min(1.0), rock: (rock & 255) as u8, habit: habit(at) }
}
// what a household earns by one of its trades
fn pay(trade: usize) -> f32 {
    use trades::*;
    match trade {
        DOCTOR => 0.85,
        HALL => 0.80,
        CHEMIST | OFFICE => 0.70,
        ENGINES => 0.65,
        INN => 0.60,
        TEACHER | HOSPITAL | SHOP | BREWER => 0.55,
        SMITH | JOINER | GARAGE => 0.50,
        BAKER | BUILDER | PLANT => 0.45,
        FARM | CARTER => 0.35,
        WOODS => 0.25,
        _ => 0.30,
    }
}
// How rich a household is, 0..1. jobs: of everybody there who works, the trade and whether they lead the business. heads: how many live there.
// floor: square metres of its floor plan
pub fn wealth(jobs: &[(usize, bool)], heads: usize, floor: f32) -> f32 {
    let best = jobs.iter().map(|(t, boss)| pay(*t) + if *boss { 0.2 } else { 0.0 }).fold(0.2, f32::max);
    let earn = best + 0.06 * jobs.len().saturating_sub(1) as f32;
    let room = ((floor / heads.max(1) as f32 - 6.0) / 30.0).clamp(0.0, 1.0);
    (earn * 0.72 + room * 0.28).clamp(0.0, 1.0)
}
// the facts of the home h of a world. ground: metres over the sea where it stands
pub fn of_home(b: &Book, h: u32, ground: f32) -> Facts {
    let s = b.house(h);
    let mut f = home_of(b, h, &s, b.lives(h), ground);
    // where nobody has lived for years, it shows
    if let Some(since) = b.held(h).empty {
        f.wealth = (0.36 - 0.05 * (b.today - since) as f32 / 365.0).max(0.04);
    }
    f
}
fn home_of(b: &Book, h: u32, s: &Spot, who: &[u32], ground: f32) -> Facts {
    let jobs: Vec<(usize, bool)> = who.iter().filter_map(|p| b.work(*p, b.today)).map(|(f, boss)| (b.trade(f), boss)).collect();
    let home = household(&who.iter().map(|p| b.age(*p, b.today)).collect::<Vec<_>>(), &jobs);
    let wealth = wealth(&jobs, who.len(), 4.0 * s.half.0 * s.half.1);
    // whoever has houses to let lives better than by their work alone
    let more: usize = who.iter().map(|p| b.owns(*p).filter(|x| *x != h).count()).sum();
    Facts { wealth: (wealth + 0.05 * more.min(6) as f32).min(1.0), year: year(s.from).clamp(1, 300), land: land_at(s.at, ground), home }
}
// of a building that does not stand yet: for whom it is, is known
pub fn of_site(b: &Book, s: &worldsim::people::ahead::Site, ground: f32) -> Facts {
    if s.firm == u32::MAX {
        return home_of(b, s.home, &s.spot, &s.who, ground);
    }
    Facts { wealth: firm_wealth(s.trade, s.size), year: year(s.spot.from).clamp(1, 300), land: land_at(s.spot.at, ground), home: Household { work: s.trade as u8, ..Default::default() } }
}
// of the business f: what its trade brings, and how many it employed
pub fn of_firm(b: &Book, f: u32, ground: f32) -> Facts {
    let s = b.shop(f);
    Facts { wealth: firm_wealth(b.trade(f), b.size(f)), year: year(s.from).clamp(1, 300), land: land_at(s.at, ground), home: Household { work: b.trade(f) as u8, ..Default::default() } }
}
fn firm_wealth(trade: usize, most: u32) -> f32 {
    (pay(trade) + (most as f32 / 60.0).min(1.0) * 0.2).min(1.0)
}
// of a building told by hand (look.rs), where there is no book: all from its number, so that a scene has poor and rich, old and new
pub fn made_facts(seed: u32, trade: Option<usize>, most: u32, at: (f32, f32), ground: f32) -> Facts {
    let die = |n: u32| (worldsim::grid::hash(seed ^ n.wrapping_mul(0x9e37_79b9)) >> 8) as f32 / 16777216.0;
    let wealth = trade.map_or_else(|| 0.1 + 0.85 * die(21), |t| firm_wealth(t, most));
    // a young family, a full house, a couple, an old couple, somebody old alone
    let ages: &[i32] = match (die(23) * 5.0) as u32 {
        0 => &[29, 27, 5, 1],
        1 => &[44, 41, 16, 12, 9, 70],
        2 => &[36, 33],
        3 => &[72, 69],
        _ => &[78],
    };
    let home = match trade {
        Some(t) => Household { work: t as u8, ..Default::default() },
        None if ages[0] >= 65 => household(ages, &[]),
        None => household(ages, &[((die(24) * 24.0) as usize, die(25) < 0.2)]),
    };
    Facts { wealth, year: 1 + (die(22) * 299.0) as i32, land: land_at(at, ground), home }
}

// ---- openings. The walls: 0 the front, 1 the back, 2 the end at +x, 3 the end at -x
pub const WINDOW: u32 = 0;
pub const DOOR: u32 = 1; // the door of a home
pub const DOUBLE: u32 = 2; // the two leaves of a business
pub const SIGN: u32 = 3; // its board over them
#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub face: u8,
    pub kind: u32,
    pub storey: u8,
    pub at: f32,    // its middle along the wall
    pub y: f32,     // its middle over the floor
    pub half: Vec2, // half as wide, half as high
    pub style: u8,  // how it is made: window_style, door_style
}
// an outer wall of half this length is cut into fields side by side: how many, how wide
pub fn fields(half: f32) -> (usize, f32) {
    let n = (half * 2.0 / 2.7).floor().max(1.0);
    (n as usize, half * 2.0 / n)
}
// whether there is a window in the i-th field of a wall
pub fn window(key: u32, f: u32, i: u32, st: u32) -> bool {
    let mut h = key ^ (f.wrapping_mul(0x9e37_79b1) ^ i.wrapping_mul(0x85eb_ca77) ^ st.wrapping_mul(0xc2b2_ae3d));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    h % 100 < 84
}
// half as wide, and half as high as a part of the storey: small in old houses, wide in new ones, tall where there is money
pub fn window_size(i: &Inside) -> (f32, f32) {
    let f = &i.facts;
    if i.trade != HOME {
        if matches!(i.trade as usize, trades::HALL | trades::TEACHER | trades::HOSPITAL) { (0.45, 0.24) } else { (0.50, 0.20) }
    } else if f.wealth > 0.62 {
        (0.44, 0.245)
    } else if f.year < 110 {
        (0.34, 0.165)
    } else if f.year > 215 {
        (0.52, 0.18)
    } else {
        (0.46, 0.205)
    }
}
// how the bars of a window lie: panes side by side | one above another << 3 | TOP_LIGHT: one bar high up, over two casements.
// Year and money decide a home's (one house has one kind), the trade a business's. (homes.wgsl and houses.rs read it)
pub const TOP_LIGHT: u8 = 64;
pub fn window_style(i: &Inside, front: bool) -> u8 {
    use trades::*;
    let f = &i.facts;
    let by = |cols: u8, rows: u8| cols | rows << 3;
    let h = die(i.seed, 50);
    if i.trade != HOME {
        return match i.trade as usize {
            SHOP | INN | BAKER | CHEMIST if front => by(3, 1) | TOP_LIGHT,
            SMITH | WEAVER | BREWER | ENGINES | JOINER => by(4, 3),
            HALL | TEACHER | HOSPITAL | DOCTOR => by(2, 1) | TOP_LIGHT,
            _ => by(2, 2),
        };
    }
    if f.year < 110 {
        if f.wealth > 0.62 { by(3, 3) } else if h < 0.5 { by(2, 3) } else { by(3, 2) }
    } else if f.year > 215 {
        if f.wealth < 0.3 { by(2, 1) } else if h < 0.5 { by(1, 1) } else { by(1, 1) | TOP_LIGHT }
    } else if f.wealth > 0.62 {
        by(3, 2)
    } else {
        [by(2, 2), by(2, 1) | TOP_LIGHT, by(3, 1), by(2, 3)][(h * 4.0) as usize % 4]
    }
}
// doors: 0 two panels, 1 planks, 2 four panels, 3 glass in the upper half, 4 planks on ledges and a brace
pub fn door_style(i: &Inside) -> u8 {
    use trades::*;
    let f = &i.facts;
    let h = die(i.seed, 51);
    if i.trade != HOME {
        return match i.trade as usize {
            FARM | HERDS | BOATS | WOODS | QUARRY | MINE | COLLIERY | SMITH | CARTER | BUILDER => 4,
            SHOP | INN | BAKER | CHEMIST | DOCTOR | TEACHER | HALL | HOSPITAL => 3,
            _ => 1,
        };
    }
    if f.year < 110 {
        if f.wealth < 0.35 { 4 } else if h < 0.5 { 1 } else { 2 }
    } else if f.year > 215 {
        if h < 0.5 { 3 } else { 0 }
    } else if f.wealth > 0.62 {
        if h < 0.5 { 2 } else { 3 }
    } else {
        [0, 1, 0, 2][(h * 4.0) as usize % 4]
    }
}
// wall by wall, storey by storey, along each
pub fn openings(i: &Inside) -> Vec<Opening> {
    let firm = i.trade != HOME;
    let mut o = vec![];
    for face in 0..4u8 {
        let half = if face > 1 { i.half.y } else { i.half.x };
        let (n, w) = fields(half);
        for st in 0..i.storeys {
            for k in 0..n {
                let at = (k as f32 + 0.5) * w - half;
                let mut put = |kind, y, hw, hh| {
                    let style = match kind {
                        WINDOW => window_style(i, face == 0 && st == 0),
                        SIGN => 0,
                        _ => door_style(i),
                    };
                    o.push(Opening { face, kind, storey: st, at, y, half: Vec2::new(hw, hh), style })
                };
                if face == 0 && st == 0 && k == n / 2 {
                    let high = if firm { (i.high - 0.5).min(2.5) } else { 2.05 };
                    put(if firm { DOUBLE } else { DOOR }, high * 0.5, if firm { 0.95 } else { 0.50 }, high * 0.5);
                    if firm {
                        put(SIGN, high + 0.45, (w * 0.46).min(1.6), 0.24);
                    }
                } else if w > 1.5 && window(i.key, face as u32, k as u32, st as u32) {
                    let (hw, hh) = window_size(i);
                    let mid = if hh > 0.22 { 0.56 } else { 0.355 + hh };
                    put(WINDOW, st as f32 * i.high + i.high * mid, hw, i.high * hh);
                }
            }
        }
    }
    o
}
// the front door of those
pub fn front_door(l: &[Opening]) -> &Opening {
    l.iter().find(|o| o.kind == DOOR || o.kind == DOUBLE).expect("every building has a front door")
}
// as build.wgsl reads one: its middle along and up, half its height, and what it is | storey << 2 | style << 8 | half its width in millimetres << 16
pub fn packed(o: &Opening) -> [u32; 4] {
    [o.at.to_bits(), o.y.to_bits(), o.half.y.to_bits(), o.kind | (o.storey as u32) << 2 | (o.style as u32) << 8 | ((o.half.x * 1000.0).round() as u32) << 16]
}
pub fn unpacked(o: &[u32; 4], face: u8) -> Opening {
    let half = Vec2::new((o[3] >> 16) as f32 * 0.001, f32::from_bits(o[2]));
    Opening { face, kind: o[3] & 3, storey: (o[3] >> 2 & 63) as u8, at: f32::from_bits(o[0]), y: f32::from_bits(o[1]), half, style: (o[3] >> 8 & 255) as u8 }
}
// how many there are on each of the four walls, a byte each
pub fn per_face(l: &[Opening]) -> u32 {
    (0..4).fold(0, |n, f| n | (l.iter().filter(|o| o.face == f).count().min(255) as u32) << (8 * f))
}

// ---- masses
pub const WALLS: u32 = 0; // the four walls of a box, without top or bottom
pub const ROOF: u32 = 1; // two slopes from the eaves (lo.y) to the ridge (hi.y), the walls at the ends and, by its `hip`, slopes over them
pub const CHIMNEY: u32 = 2; // a box without a bottom
pub const PLANK: u32 = 3; // a box closed all round (the pieces of a bridge)
pub const BOX: u32 = 4; // the same, of a material
pub const FRAME: u32 = 5; // the surround of an opening: a ring standing out from the wall, with its depth at the sides
pub const DORMER: u32 = 6; // a window of its own standing out of a slope, under a small roof
pub const SKIRT: u32 = 7; // the steep lower part of a mansard, and the walls at its ends
pub const CROSS: u32 = 8; // a gable turned to the front (or back), running into the roof
pub const EAVES: u32 = 9; // the boards round the edge of a roof
pub const SHED: u32 = 10; // a single slope out from a wall: porch, awning, lean-to
pub const WHEEL: u32 = 11; // the wheel of a pit head
pub const SAW: u32 = 12; // one tooth of a saw roof: a slope up along the front, glass where it drops
pub const STOP: u32 = 13; // nothing is drawn of it: what stands there is solid all the same (under an open stair)
// what a piece is of
// trades whose fires and furnaces blacken their own walls and roof
pub fn smoky(trade: u8) -> bool {
    use worldsim::people::trades::*;
    [SMITH, BREWER, PLANT, ENGINES].contains(&(trade as usize))
}
pub const PAINT: u32 = 0;
pub const COVER: u32 = 1;
pub const BRICK: u32 = 2;
pub const TRIM: u32 = 3;
pub const DARK: u32 = 4;
pub const STONE: u32 = 5;
pub const JOINERY: u32 = 6; // painted woodwork of windows: its colour follows age, money and trade (homes.wgsl: joinery_tone)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mass {
    pub lo: [f32; 3],
    pub shape: u32, // the shape | its material << 8 | for a ROOF how much of its ends slopes (0..255) << 16
    pub hi: [f32; 3],
    pub of: u32, // which drawn building it belongs to
}
impl Mass {
    pub fn kind(&self) -> u32 {
        self.shape & 255
    }
}

// ---- what a building looks like, from what is known about it: the trade, then the land, the year, the wealth, then dice
fn die(seed: u32, n: u32) -> f32 {
    (worldsim::grid::hash(seed ^ n.wrapping_mul(0x9e37_79b9) ^ 0x517c_c1b7) >> 8) as f32 / 16777216.0
}
fn one<T: Copy>(seed: u32, n: u32, l: &[T]) -> T {
    l[(die(seed, n) * l.len() as f32) as usize % l.len()]
}
// how high the roof of a home stands over half its depth: steep where it rains and snows and in old houses
pub fn home_pitch(f: &Facts, seed: u32) -> f32 {
    let wet = ((f.land.rain - 500.0) / 1200.0).clamp(0.0, 1.0);
    let cold = ((12.0 - f.land.warm) / 14.0).clamp(0.0, 1.0);
    let old = 1.0 - (f.year as f32 / 300.0).clamp(0.0, 1.0);
    0.38 + 0.22 * wet + 0.16 * cold + 0.2 * old + 0.46 * die(seed, 3)
}
const PLASTER: [[f32; 3]; 6] = [[0.62, 0.60, 0.53], [0.58, 0.49, 0.29], [0.50, 0.35, 0.16], [0.42, 0.49, 0.53], [0.36, 0.42, 0.29], [0.52, 0.33, 0.27]];
const BOARD: [[f32; 3]; 3] = [[0.20, 0.125, 0.07], [0.095, 0.072, 0.055], [0.24, 0.050, 0.034]];
const BRICKS: [[f32; 3]; 2] = [[0.30, 0.135, 0.09], [0.37, 0.165, 0.095]];
const TILE: [f32; 3] = [0.26, 0.095, 0.055];
const SLATES: [f32; 3] = [0.075, 0.080, 0.092];
const SHINGLE: [f32; 3] = [0.11, 0.075, 0.048];
const THATCH: [f32; 3] = [0.28, 0.215, 0.115];
const TIN: [f32; 3] = [0.15, 0.145, 0.135];
// what most walls round here are of
fn local_wall(l: &Land) -> [f32; 3] {
    let stone = match l.rock {
        GRANITE | GNEISS => [0.33, 0.31, 0.26],
        SLATE => [0.20, 0.215, 0.22],
        SANDSTONE => [0.45, 0.30, 0.17],
        LIMESTONE => [0.52, 0.48, 0.38],
        _ => [0.13, 0.128, 0.135],
    };
    if l.wood > 0.45 { one(l.habit as u32, 1, &BOARD) } else if l.rock == GRAVEL { one(l.habit as u32, 2, &BRICKS) } else { stone }
}
// a business takes after the land too: one in four is built of what the homes are. Its roof is left to its trade, which is told by it
pub fn firm_wall(f: &Facts, seed: u32, wall: [f32; 3]) -> [f32; 3] {
    if die(seed, 45) < 0.25 { local_wall(&f.land) } else { wall }
}
// the walls and the roof of a home: what the land gives, and paint where there is money for it
pub fn home_colours(f: &Facts, seed: u32) -> ([f32; 3], [f32; 3]) {
    let l = &f.land;
    let local = local_wall(l);
    let paint = die(seed, 30);
    let wall = if paint < 0.22 + 0.45 * f.wealth {
        one(seed, 31, &PLASTER)
    } else if paint > 0.86 {
        one(seed, 32, &BOARD)
    } else if paint > 0.74 {
        one(seed, 36, &BRICKS)
    } else {
        local
    };
    let roofed = match l.rock {
        SLATE | GRANITE => SLATES,
        _ if l.wood > 0.45 => SHINGLE,
        _ => TILE,
    };
    let roof = if f.wealth < 0.3 && f.year < 170 && die(seed, 33) < 0.7 {
        THATCH
    } else if f.wealth < 0.35 && f.year > 220 {
        TIN
    } else if die(seed, 34) < 0.4 {
        roofed
    } else if f.wealth > 0.6 {
        one(seed, 35, &[TILE, SLATES])
    } else if f.year < 120 {
        one(seed, 35, &[SHINGLE, TILE, THATCH])
    } else {
        one(seed, 35, &[TILE, TILE, SHINGLE])
    };
    (wall, roof)
}

// the pieces of one building as they are put together
struct Kit {
    of: u32,
    big: Vec<Mass>,  // seen from far
    fine: Vec<Mass>, // seen near by only, and thrown into no traced shadow
}
impl Kit {
    fn big(&mut self, shape: u32, mat: u32, lo: [f32; 3], hi: [f32; 3]) {
        self.big.push(Mass { lo, shape: shape | mat << 8, hi, of: self.of });
    }
    fn fine(&mut self, shape: u32, mat: u32, lo: [f32; 3], hi: [f32; 3]) {
        self.fine.push(Mass { lo, shape: shape | mat << 8, hi, of: self.of });
    }
    // a roof over x0..x1, z -d..d, from the eaves y to y + high. hip: 0 a gable, 1 slopes all round
    fn roof(&mut self, x: (f32, f32), z: (f32, f32), y: f32, high: f32, hip: f32) {
        self.big.push(Mass { lo: [x.0, y, z.0], shape: ROOF | ((hip.clamp(0.0, 1.0) * 255.0).round() as u32) << 16, hi: [x.1, y + high, z.1], of: self.of });
    }
    fn chimney(&mut self, x: f32, z: f32, half: (f32, f32), y: (f32, f32)) {
        self.big(CHIMNEY, BRICK, [x - half.0, y.0, z - half.1], [x + half.0, y.1, z + half.1]);
        self.fine(BOX, STONE, [x - half.0 - 0.07, y.1 - 0.02, z - half.1 - 0.07], [x + half.0 + 0.07, y.1 + 0.09, z + half.1 + 0.07]);
    }
    fn post(&mut self, x: f32, z: f32, y: (f32, f32), thick: f32) {
        self.fine(BOX, TRIM, [x - thick, y.0, z - thick], [x + thick, y.1, z + thick]);
    }
}
// a box before a wall of the house (half as long x, half as deep z): along it from a to b, from y0 to y1 high, from n0 to n1 out of it
fn on_wall(face: u8, x: f32, z: f32, a: f32, b: f32, y: (f32, f32), n: (f32, f32)) -> ([f32; 3], [f32; 3]) {
    match face {
        0 => ([a, y.0, -z - n.1], [b, y.1, -z - n.0]),
        1 => ([a, y.0, z + n.0], [b, y.1, z + n.1]),
        2 => ([x + n.0, y.0, a], [x + n.1, y.1, b]),
        _ => ([-x - n.1, y.0, a], [-x - n.0, y.1, b]),
    }
}
// windows and doors stand out of their walls: surrounds with depth, sills, lintels, shutters
fn joinery(k: &mut Kit, i: &Inside, x: f32, z: f32, open: &[Opening]) {
    let f = &i.facts;
    let stony = f.land.wood <= 0.45;
    let head = if f.wealth > 0.55 || (stony && die(i.seed, 40) < 0.5) { Some(if stony { STONE } else { TRIM }) } else { None };
    let shut = i.trade == HOME && die(i.seed, 41) < 0.30 + 0.4 * ((14.0 - f.land.warm) / 20.0).clamp(0.0, 1.0);
    let shut_mat = JOINERY;
    for o in open.iter().filter(|o| o.kind != SIGN) {
        let y = (i.deep + o.y - o.half.y, i.deep + o.y + o.half.y);
        let (a, b) = (o.at - o.half.x, o.at + o.half.x);
        let (lo, hi) = on_wall(o.face, x, z, a - 0.10, b + 0.10, (y.0 - if o.kind == WINDOW { 0.10 } else { 0.0 }, y.1 + 0.10), (0.0, 0.11));
        k.fine(FRAME, JOINERY, lo, hi);
        if let Some(m) = head {
            let (lo, hi) = on_wall(o.face, x, z, a - 0.18, b + 0.18, (y.1 + 0.08, y.1 + 0.22), (0.0, 0.15));
            k.fine(BOX, m, lo, hi);
        }
        if o.kind == WINDOW {
            let (lo, hi) = on_wall(o.face, x, z, a - 0.16, b + 0.16, (y.0 - 0.13, y.0 - 0.05), (0.0, 0.19));
            k.fine(BOX, if stony { STONE } else { TRIM }, lo, hi);
            if shut {
                for (p, q) in [(a - 0.12 - o.half.x, a - 0.12), (b + 0.12, b + 0.12 + o.half.x)] {
                    let (lo, hi) = on_wall(o.face, x, z, p, q, y, (0.02, 0.07));
                    k.fine(BOX, shut_mat, lo, hi);
                }
            }
        }
    }
}
// boards at the eaves, gutters under them, a pipe down one corner
fn eaves(k: &mut Kit, i: &Inside, x: f32, z: f32, wall: f32, high: f32) {
    let drop = OVER * high / z;
    let y = wall - drop;
    k.fine(EAVES, TRIM, [-x - OVER, y - 0.11, -z - OVER], [x + OVER, y + 0.05, z + OVER]);
    // the ends of the rafters show under the eaves of old houses
    if i.facts.year < 170 {
        let n = ((2.0 * x - 0.3) / 0.8).max(1.0) as i32;
        for j in 0..=n {
            let p = -x + 0.15 + (2.0 * x - 0.3) * j as f32 / n as f32;
            for (a, b) in [(-z - OVER + 0.05, -z), (z, z + OVER - 0.05)] {
                k.fine(BOX, DARK, [p - 0.05, y - 0.21, a], [p + 0.05, y - 0.11, b]);
            }
        }
    }
    if i.facts.wealth > 0.35 && i.facts.year > 90 {
        for s in [-1.0f32, 1.0] {
            let at = s * (z + OVER + 0.06);
            k.fine(BOX, DARK, [-x - OVER, y - 0.10, at - 0.06], [x + OVER, y - 0.01, at + 0.06]);
        }
        let c = if die(i.seed, 43) < 0.5 { -1.0 } else { 1.0 };
        k.fine(BOX, DARK, [c * (x - 0.09) - 0.045, i.deep, -z - 0.09], [c * (x - 0.09) + 0.045, y - 0.05, -z]);
    }
}
// a porch over the front door: a hood, a little gable, or a roof on posts
fn porch(k: &mut Kit, i: &Inside, x: f32, z: f32, at: f32, sort: u32) {
    let top = i.deep + 2.2;
    let w = 0.95;
    let (a, b) = ((at - w).max(-x), (at + w).min(x));
    match sort {
        1 => k.big(SHED, COVER, [a, top, -z - 0.55], [b, top + 0.32, -z]),
        2 => {
            k.big(BOX, TRIM, [at - 0.8, top - 0.14, -z - 0.85], [at + 0.8, top, -z]);
            k.big(CROSS, COVER, [at - 0.8, top, -z - 0.85], [at + 0.8, top + 0.62, -z]);
            for s in [-1.0, 1.0f32] {
                k.post(at + s * 0.72, -z - 0.74, (0.0, top + 0.05), 0.06);
            }
        }
        3 => {
            k.big(SHED, COVER, [a - 0.3, top, -z - 1.15], [b + 0.3, top + 0.42, -z]);
            for p in [a - 0.2, b + 0.2] {
                k.post(p, -z - 1.05, (0.0, top + 0.06), 0.065);
            }
        }
        _ => {}
    }
}
fn dormer(k: &mut Kit, x: f32, z: f32, wall: f32, high: f32, side: f32) {
    let zf = z * 0.74;
    let y = wall + high * 0.26;
    let top = (y + 1.15).min(wall + high - 0.05);
    let ym = y + (top - y) * 0.66;
    let back = z * (1.0 - (ym - wall) / high);
    let (a, b) = if side < 0.0 { (-zf, -back.max(0.05)) } else { (back.max(0.05), zf) };
    k.big(DORMER, PAINT, [x - 0.55, y, a], [x + 0.55, top, b]);
}
fn home(k: &mut Kit, i: &Inside, x: f32, z: f32, wall: f32, high: f32) {
    let f = &i.facts;
    let s = i.seed;
    let rich = f.wealth;
    // the roof: the way of the country more often than not
    let way = if die(s, 1) < 0.45 { (f.land.habit % 4) as u32 } else { (die(s, 2) * 4.0) as u32 };
    let hip = match way {
        1 => 0.45,
        2 => if die(s, 18) < 0.6 { 1.0 } else { 0.65 },
        _ => 0.0,
    };
    // a house of two storeys is told far off by its roof: sloped all round, or two tall gables
    let hip = if i.storeys > 1 { if die(s, 25) < 0.5 { 1.0 } else { 0.0 } } else { hip };
    let mansard = way == 3 && rich > 0.45 && high > 1.6 && !(i.storeys > 1 && hip > 0.9);
    if mansard {
        k.big(SKIRT, COVER, [-x, wall, -z], [x, wall + high * 0.62, z]);
        k.roof((-x, x), (-z * 0.62, z * 0.62), wall + high * 0.62, high * 0.38, 0.0);
    } else {
        k.roof((-x, x), (-z, z), wall, high, hip);
    }
    eaves(k, i, x, z, wall, high);
    // a gable to the front
    let cross = !mansard && high > 1.5 && hip < 0.9 && die(s, 4) < 0.14 + 0.3 * rich;
    let door = front_door(&openings(i)).at;
    if cross {
        // a small gable, or half the front turned to the street
        let w = if die(s, 19) < 0.45 { x * 0.55 } else { (x * 0.36).clamp(1.0, 1.6) };
        let at = if die(s, 5) < 0.5 { door } else { (x - w - 0.2) * if die(s, 6) < 0.5 { -1.0 } else { 1.0 } };
        let at = at.clamp(-x + w, x - w);
        k.big(CROSS, COVER, [at - w, wall, -z - 0.02], [at + w, wall + high * if w > x * 0.5 { 1.0 } else { 0.75 }, 0.0]);
    } else if !mansard && high > 1.85 && die(s, 7) < 0.12 + 0.55 * rich {
        let n = 1 + (die(s, 8) * if x > 4.8 { 2.6 } else { 1.7 }) as i32;
        let room = x * 2.0 - 2.0 - if hip > 0.6 { z } else { 0.0 };
        for d in 0..n.min(3) {
            dormer(k, ((d as f32 + 0.5) / n as f32 - 0.5) * room.max(1.0), z, wall, high, -1.0);
        }
    } else if mansard {
        for d in [-0.45, 0.45f32] {
            k.big(DORMER, PAINT, [d * x - 0.5, wall + 0.15, -z - 0.05], [d * x + 0.5, wall + 0.15 + high * 0.55, -z * 0.66]);
        }
    }
    // the chimneys
    let tall = wall + high + 0.35 + 0.6 * die(s, 9);
    let fat = (0.24 + 0.14 * die(s, 10) + 0.1 * rich, 0.26);
    let place = if die(s, 44) < 0.3 { ((f.land.habit / 4) % 4) as u32 } else { (die(s, 11) * 4.0) as u32 };
    let side = if die(s, 12) < 0.5 { -1.0 } else { 1.0 };
    match place {
        // a stack up the outside of an end wall
        0 if hip < 0.5 => {
            let at = side * (x + 0.22);
            k.chimney(at, 0.0, (0.22, 0.5), (0.0, tall));
        }
        1 => k.chimney(0.0, 0.0, fat, (wall + high * 0.6, tall + 0.2)),
        2 => k.chimney(side * (x - 0.5) * if hip > 0.6 { 0.6 } else { 1.0 }, 0.0, fat, (wall + high * 0.3, tall)),
        _ => k.chimney(side * x * 0.5, z * 0.32, fat, (wall + high * 0.3, tall)),
    }
    if rich > 0.6 && die(s, 13) < 0.7 {
        k.chimney(-side * x * 0.55, z * 0.22, (0.26, 0.24), (wall + high * 0.4, tall - 0.15));
    }
    // the porch
    let sort = if die(s, 14) < 0.25 - 0.2 * rich { 0 } else if cross { 1 } else { 1 + (die(s, 15) * 3.0) as u32 };
    if die(s, 20) < 0.16 && !cross {
        let top = i.deep + 2.25;
        k.big(SHED, COVER, [-x, top, -z - 1.15], [x, top + 0.45, -z]);
        for j in 0..4 {
            k.post(-x + 0.08 + j as f32 * (2.0 * x - 0.16) / 3.0, -z - 1.06, (0.0, top + 0.05), 0.065);
        }
    } else {
        porch(k, i, x, z, door, sort);
    }
    // a balcony before an upper window
    if i.storeys > 1 && rich > 0.5 && die(s, 16) < 0.6 {
        let y = i.deep + i.high + 0.12;
        let w = (x * 0.62).min(2.4);
        k.big(BOX, TRIM, [-w, y, -z - 0.75], [w, y + 0.12, -z]);
        k.fine(BOX, DARK, [-w, y + 0.98, -z - 0.75], [w, y + 1.05, -z - 0.68]);
        let n = (w * 2.0 / 0.3) as i32;
        for j in 0..=n {
            let p = -w + 2.0 * w * j as f32 / n as f32;
            k.fine(BOX, DARK, [p - 0.02, y + 0.1, -z - 0.73], [p + 0.02, y + 0.98, -z - 0.70]);
        }
    }
    // a bay before a front window, where there is money for one: the window stays where it is, inside it
    let veranda = die(s, 20) < 0.16 && !cross;
    if rich > 0.35 && f.year > 90 && !veranda && die(s, 52) < 0.65 {
        bay(k, i, z);
    }
    // an open stair up one end to a door of its own, where somebody lives upstairs
    let stair = i.storeys > 1 && rich < 0.6 && die(s, 53) < 0.5 && outside_stair(k, i, x, z, -side);
    // wood stacked dry against one end, under a roof of its own (what leans on a wall is the house's; what stands free is the yard's)
    if die(s, 17) < 0.3 && !stair {
        let e = -side;
        let (a, b) = if e < 0.0 { (-x - 0.78, -x) } else { (x, x + 0.78) };
        let top = i.deep + 2.05;
        k.big(SHED, COVER, [a, top, -z * 0.1], [b, top + 0.45, z * 0.92]);
        for p in [-z * 0.1 + 0.08, z * 0.92 - 0.08] {
            k.post(e * (x + 0.7), p, (0.0, top + 0.05), 0.055);
        }
        k.fine(BOX, DARK, [a + 0.06, 0.0, z * 0.25], [b - 0.06, i.deep + 0.85, z * 0.85]);
    }
}
// a glazed bay round the first window of the front that is clear of the door: a stone apron under it, a frame before it, a roof over it
fn bay(k: &mut Kit, i: &Inside, z: f32) {
    let open = openings(i);
    let door = front_door(&open).at;
    let Some(o) = open.iter().find(|o| o.kind == WINDOW && o.face == 0 && o.storey == 0 && (o.at - door).abs() > o.half.x + 1.9) else { return };
    let (a, b) = (o.at - o.half.x - 0.22, o.at + o.half.x + 0.22);
    let (sill, head) = (i.deep + o.y - o.half.y - 0.10, i.deep + o.y + o.half.y + 0.10);
    let out = -z - 0.55;
    k.big(BOX, STONE, [a, 0.0, out], [b, sill - 0.08, -z]);
    k.big(BOX, JOINERY, [a - 0.05, sill - 0.08, out - 0.05], [b + 0.05, sill, -z]);
    k.big(BOX, JOINERY, [a - 0.05, head, out - 0.05], [b + 0.05, head + 0.09, -z]);
    k.big(SHED, COVER, [a - 0.12, head + 0.09, out - 0.14], [b + 0.12, head + 0.42, -z]);
    // at the wall, and along the sides
    for p in [a, b - 0.07] {
        k.big(BOX, JOINERY, [p, sill, -z - 0.07], [p + 0.07, head, -z]);
        k.fine(BOX, JOINERY, [p, head - 0.24, out], [p + 0.05, head - 0.19, -z]);
    }
    // the corner posts and the bars of the front
    for p in [a, a + 0.24, b - 0.31, b - 0.07] {
        k.big(BOX, JOINERY, [p, sill, out], [p + 0.07, head, out + 0.07]);
    }
    k.fine(BOX, JOINERY, [a, head - 0.24, out], [b, head - 0.19, out + 0.05]);
}
// a stair up the end wall `e` (-1 or 1) from the front to a door on the upper floor, which lies between two windows. False: no room for it
fn outside_stair(k: &mut Kit, i: &Inside, x: f32, z: f32, e: f32) -> bool {
    let up = i.deep + i.high;
    let n = (up / 0.23).ceil() as i32;
    let (rise, tread) = (up / n as f32, 0.21);
    // the door stands where two fields of the wall meet, as far back as that allows
    let (fields, w) = fields(z);
    // (its foot may come out a little before the front)
    let Some(at) = (1..fields).rev().map(|j| j as f32 * w - z).find(|at| *at - 0.4 - tread * n as f32 >= -z - 0.8 && at + 0.45 <= z) else { return false };
    let (a, b) = beyond(e, x, 0.78);
    let foot = at - 0.4 - tread * n as f32;
    for j in 0..n {
        let (p, y) = (foot + tread * j as f32, rise * (j + 1) as f32);
        k.big(BOX, TRIM, [a, y - 0.07, p], [b, y, p + tread + 0.03]);
        if j % 3 == 2 {
            let edge = e * (x + 0.74);
            k.fine(BOX, DARK, [edge - 0.03, y, p], [edge + 0.03, y + 0.92, p + 0.06]);
        }
    }
    // the landing on two posts, its rail, and the door
    k.big(BOX, TRIM, [a, up - 0.09, at - 0.4], [b, up, at + 0.45]);
    let edge = e * (x + 0.73);
    for p in [at - 0.34, at + 0.39] {
        k.big(BOX, DARK, [edge - 0.05, 0.0, p - 0.05], [edge + 0.05, up - 0.09, p + 0.05]);
        k.fine(BOX, DARK, [edge - 0.03, up, p - 0.03], [edge + 0.03, up + 0.95, p + 0.03]);
    }
    k.fine(BOX, DARK, [edge - 0.04, up + 0.9, at - 0.36], [edge + 0.04, up + 0.97, at + 0.42]);
    let wall = |out: f32| if e < 0.0 { (-x - out, -x) } else { (x, x + out) };
    let (p, q) = wall(0.05);
    k.big(BOX, TRIM, [p, up, at - 0.46], [q, up + 2.0, at + 0.46]);
    let (p, q) = wall(0.08);
    k.big(BOX, DARK, [p, up, at - 0.38], [q, up + 1.92, at + 0.38]);
    // nobody walks through the stair or in under it
    k.big(STOP, DARK, [a, 0.0, foot + tread * 2.0], [b, i.deep + 1.9, at + 0.45]);
    true
}
// which end of the house is which: from 5 cm to `out` metres beyond the wall at the end `e` (-1 or 1)
fn beyond(e: f32, x: f32, out: f32) -> (f32, f32) {
    if e < 0.0 { (-x - out, -x - 0.05) } else { (x + 0.05, x + out) }
}
// logs or sawn timber piled along the front from a to b: long ones in tiers, pale where they were cut
fn pile(k: &mut Kit, a: f32, b: f32, z: f32, tiers: u32, mat: u32) {
    for t in 0..tiers {
        let inset = t as f32 * 0.16;
        let y = t as f32 * 0.34;
        for row in 0..(3 - t.min(2)) {
            let n = -z - 1.14 + inset + row as f32 * 0.34;
            k.big(BOX, mat, [a + inset * 0.6, y, n], [b - inset * 0.6, y + 0.28, n + 0.27]);
        }
    }
}
// a turret on the ridge with a pointed roof
fn turret(k: &mut Kit, at: f32, half: f32, y: f32, body: f32, cap: f32, mat: u32) {
    k.big(BOX, mat, [at - half, y, -half], [at + half, y + body, half]);
    k.roof((at - half, at + half), (-half, half), y + body, cap, 1.0);
}
// the frame and wheel over a shaft, on top of the building
fn pit_head(k: &mut Kit, at: f32, z: f32, wall: f32, high: f32) {
    let top = wall + high + 4.2;
    for (dx, dz) in [(-1.1, -0.7), (1.1, -0.7), (-1.1, 0.7), (1.1, 0.7f32)] {
        let dz = dz * (z / 3.0).min(1.0);
        k.big(BOX, DARK, [at + dx - 0.13, wall, dz - 0.13], [at + dx + 0.13, top, dz + 0.13]);
    }
    for y in [wall + high + 1.6, top] {
        k.big(BOX, DARK, [at - 1.3, y, -0.14], [at + 1.3, y + 0.2, 0.14]);
    }
    k.big(WHEEL, DARK, [at - 1.25, top + 0.15, -0.09], [at + 1.25, top + 2.65, 0.09]);
}
// a business is told by its outline
fn firm(k: &mut Kit, i: &Inside, x: f32, z: f32, wall: f32, high: f32) {
    use trades::*;
    let t = i.trade as usize;
    let s = i.seed;
    let top = wall + high;
    let side = if die(s, 12) < 0.5 { -1.0 } else { 1.0 };
    let door = i.deep + (i.high - 0.5).min(2.5);
    let at = front_door(&openings(i)).at;
    let ridge_chimney = |k: &mut Kit, at: f32, fat: f32, up: f32| k.chimney(at, 0.0, (fat, fat), (wall + high * 0.5, top + up));
    match t {
        FARM => {
            k.big(SKIRT, COVER, [-x, wall, -z], [x, wall + high * 0.66, z]);
            k.roof((-x, x), (-z * 0.62, z * 0.62), wall + high * 0.66, high * 0.34, 0.3);
            // the loft door, and the beam over it
            k.big(BOX, DARK, [-0.9, wall - 1.0, -z - 0.08], [0.9, wall + 0.5, -z]);
            k.big(BOX, DARK, [-0.09, wall + 0.75, -z - 1.1], [0.09, wall + 0.93, -z]);
            k.big(SHED, COVER, [-1.2, wall + 0.95, -z - 1.15], [1.2, wall + 1.35, -z * 0.8]);
            // hay, stacked under a little roof of thatch at one end
            let (a, b) = beyond(side, x, 0.8);
            k.big(BOX, COVER, [a, 0.0, -z * 0.85], [b, i.deep + 2.5, z * 0.1]);
            k.roof((a, b), (-z * 0.85, z * 0.1), i.deep + 2.5, 0.9, 1.0);
        }
        HERDS => {
            k.roof((-x, x), (-z, z), wall, high, 1.0);
            turret(k, -side * x * 0.25, 0.4, top - 0.5, 0.7, 0.45, TRIM);
            // the tower the fodder is kept in
            turret(k, side * (x - 1.3), 1.2, 0.0, top + 2.4, 1.2, DARK);
        }
        BOATS => {
            // a boat house: one great gable to the front, its doors, and the hoist
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            k.big(CROSS, COVER, [-x, wall, -z - 0.3], [x, wall + high * 1.6, 0.0]);
            k.big(BOX, DARK, [-x * 0.62, i.deep, -z - 0.09], [x * 0.62, wall - 0.25, -z]);
            k.big(BOX, DARK, [-0.1, wall + high * 1.0, -z - 1.15], [0.1, wall + high * 1.0 + 0.2, -z]);
            // a boat on trestles, keel up
            let (a, b) = (1.15, x - 0.05);
            for p in [a + 0.5, b - 0.5] {
                k.big(BOX, DARK, [p - 0.07, 0.0, -z - 1.05], [p + 0.07, i.deep + 0.6, -z - 0.25]);
            }
            for (n, (end, side_in)) in [(0.0, 0.0), (0.22, 0.14), (0.5, 0.28f32)].into_iter().enumerate() {
                let y = i.deep + 0.6 + n as f32 * 0.22;
                k.big(BOX, TRIM, [a + end, y, -z - 1.16 + side_in], [b - end, y + 0.22, -z - 0.14 - side_in]);
            }
            k.big(BOX, DARK, [a + 0.6, i.deep + 1.26, -z - 0.7], [b - 0.6, i.deep + 1.36, -z - 0.6]);
        }
        WOODS | JOINER => {
            k.roof((-x, x), (-z, z), wall, high * 1.35, 0.0);
            if t == JOINER {
                k.big(SHED, COVER, [-x, door + 0.15, -z - 1.15], [x, door + 0.75, -z]);
                for j in 0..4 {
                    k.post(-x + 0.1 + j as f32 * (2.0 * x - 0.2) / 3.0, -z - 1.05, (0.0, door + 0.2), 0.07);
                }
            }
            if t == WOODS {
                // trunks at both sides of the door, and cut wood at an end
                for (a, b) in [(-x, -1.25), (1.25, x)] {
                    pile(k, a, b, z, 3, TRIM);
                }
                let (a, b) = beyond(side, x, 0.75);
                k.big(BOX, DARK, [a, 0.0, -z * 0.7], [b, i.deep + 1.7, z * 0.7]);
            } else {
                // sawn planks, drying in layers
                for n in 0..5 {
                    let y = n as f32 * 0.22;
                    let (a, b) = beyond(side, x, 0.78);
                    k.big(BOX, TRIM, [a, y + 0.12, -z * 0.8], [b, y + 0.22, z * 0.8]);
                }
                pile(k, 1.25, x, z, 1, TRIM);
            }
            if t == JOINER {
                ridge_chimney(k, side * x * 0.6, 0.24, 0.6);
            }
        }
        QUARRY | BUILDER => {
            k.roof((-x, x), (-z, z), wall, high, if t == QUARRY { 1.0 } else { 0.0 });
            // a mast with a jib, or a scaffold
            let at = side * (x + 0.3);
            k.big(BOX, DARK, [at - 0.16, 0.0, -0.16], [at + 0.16, top + 4.2, 0.16]);
            let (a, b) = if side < 0.0 { (at, at + x) } else { (at - x, at) };
            k.big(BOX, DARK, [a, top + 4.0, -0.12], [b, top + 4.24, 0.12]);
            let load = if side < 0.0 { b - 0.6 } else { a + 0.1 };
            k.big(BOX, crate::build::STONE, [load, top + 1.7, -0.35], [load + 0.5, top + 2.3, 0.35]);
            if t == QUARRY {
                // cut blocks, waiting to be carted off
                for (n, (a, b)) in [(-x, -x * 0.62), (-x * 0.55, -x * 0.25), (x * 0.25, x * 0.55), (x * 0.62, x)].into_iter().enumerate() {
                    k.big(BOX, crate::build::STONE, [a, 0.0, -z - 1.1], [b, i.deep + 0.55, -z - 0.25]);
                    if n % 3 == 0 {
                        k.big(BOX, crate::build::STONE, [a + 0.2, i.deep + 0.58, -z - 0.98], [b - 0.2, i.deep + 1.1, -z - 0.35]);
                    }
                }
                let (a, b) = beyond(-side, x, 0.8);
                for (n, h) in [1.5f32, 1.0, 0.55].into_iter().enumerate() {
                    let at = -z * 0.8 + n as f32 * z * 0.55;
                    k.big(BOX, crate::build::STONE, [a, 0.0, at], [b, i.deep + h, at + z * 0.5]);
                }
            }
            if t == BUILDER {
                for y in [i.deep + 1.6, wall - 0.2] {
                    k.big(BOX, TRIM, [-x, y, -z - 0.85], [x * 0.2, y + 0.08, -z - 0.05]);
                }
                for j in 0..3 {
                    k.post(-x + j as f32 * x * 0.6, -z - 0.8, (0.0, wall + 0.6), 0.05);
                }
            }
        }
        MINE => {
            // the ore house: a tall boarded tower at one end, a chute down from it
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            let at = -side * (x - 1.8);
            turret(k, at, 1.7, 0.0, top + 3.6, 1.1, DARK);
            k.big(SHED, DARK, [at - 0.6, i.deep + 1.6, -z - 1.15], [at + 0.6, wall + 0.6, -z]);
        }
        COLLIERY => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            pit_head(k, -side * x * 0.35, z, wall, high);
            k.chimney(side * (x - 0.9), z * 0.3, (0.6, 0.6), (wall, top + 7.5));
        }
        BAKER => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            k.chimney(side * (x + 0.3), z * 0.2, (0.3, 0.75), (0.0, top + 1.2));
            k.chimney(-side * x * 0.5, 0.0, (0.26, 0.26), (wall + high * 0.5, top + 0.5));
            k.big(SHED, TRIM, [-x * 0.8, door + 0.1, -z - 0.95], [x * 0.8, door + 0.55, -z]);
            // an old one is a mill: sails on a cap at one end of the roof
            if i.facts.year < 170 {
                let at = -side * (x - 1.5).max(0.0);
                turret(k, at, 0.9, wall + high * 0.3, high * 0.7 + 1.2, 1.0, TRIM);
                let (hub, out) = (top + 0.7, -0.98);
                k.big(BOX, DARK, [at - 0.09, hub - 2.2, out - 0.08], [at + 0.09, hub + 2.2, out]);
                k.big(BOX, DARK, [at - 2.2, hub - 0.09, out - 0.08], [at + 2.2, hub + 0.09, out]);
                // the cloth of each sail lies to one side of its arm
                for (a, b, c, d) in [(0.09, 0.55, 0.6, 2.2), (-0.55, -0.09, -2.2, -0.6), (-2.2, -0.6, 0.09, 0.55), (0.6, 2.2, -0.55, -0.09)] {
                    k.big(BOX, PAINT, [at + a, hub + c, out - 0.05], [at + b, hub + d, out - 0.02]);
                }
            }
            // the oven stands out at the end with the stack, domed
            let (a, b) = beyond(side, x, 0.78);
            k.big(BOX, BRICK, [a, 0.0, -z * 0.75], [b, i.deep + 1.5, z * 0.75]);
            k.roof((a, b), (-z * 0.75, z * 0.75), i.deep + 1.5, 0.8, 1.0);
        }
        WEAVER => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            // the long light along the ridge
            k.big(BOX, DARK, [-x * 0.72, top - 0.55, -z * 0.22], [x * 0.72, top + 0.45, z * 0.22]);
            k.roof((-x * 0.75, x * 0.75), (-z * 0.3, z * 0.3), top + 0.45, 0.45, 0.0);
            ridge_chimney(k, side * x * 0.88, 0.3, 1.4);
        }
        SMITH => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            k.chimney(side * x * 0.5, 0.0, (0.75, 0.6), (wall + high * 0.3, top + 1.5));
            k.big(SHED, DARK, [-x, door + 0.1, -z - 1.15], [x * 0.35, door + 0.6, -z]);
            for p in [-x + 0.1, x * 0.25] {
                k.post(p, -z - 1.05, (0.0, door + 0.15), 0.08);
            }
            // the coal heap, black at the end of the forge
            let (a, b) = beyond(-side, x, 0.8);
            for (h, w) in [(0.45, 0.8), (0.85, 0.55), (1.2, 0.28f32)] {
                k.big(BOX, DARK, [a, 0.0, -z * w], [b, i.deep + h, z * w]);
            }
        }
        BREWER => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            turret(k, side * x * 0.5, 1.1, wall + high * 0.4, high * 0.6 + 1.2, 1.9, PAINT);
            turret(k, side * x * 0.5, 0.3, top + 2.9, 0.5, 0.5, TRIM);
        }
        ENGINES => {
            let n = (x / 1.8).round().max(2.0) as i32;
            let w = 2.0 * x / n as f32;
            for j in 0..n {
                let a = -x + j as f32 * w;
                k.big(SAW, COVER, [a, wall, -z], [a + w, wall + 1.7, z]);
            }
            ridge_chimney(k, -x * 0.9, 0.4, 3.0);
        }
        CHEMIST => {
            k.roof((-x, x), (-z, z), wall, high, 0.4);
            k.big(CROSS, COVER, [-x * 0.5, wall, -z - 0.02], [x * 0.5, wall + high, 0.0]);
            ridge_chimney(k, side * x * 0.75, 0.25, 0.9);
        }
        OFFICE => {
            // columns up two storeys under their own gable
            k.roof((-x, x), (-z, z), wall, high, 1.0);
            k.big(CROSS, COVER, [-x * 0.45, wall - 0.1, -z - 1.0], [x * 0.45, wall + high, 0.0]);
            k.big(BOX, TRIM, [-x * 0.45, wall - 0.4, -z - 1.0], [x * 0.45, wall - 0.1, -z]);
            for at in [-0.4, -0.14, 0.14, 0.4f32] {
                k.big(BOX, TRIM, [at * x - 0.14, 0.0, -z - 0.98], [at * x + 0.14, wall - 0.35, -z - 0.7]);
            }
            ridge_chimney(k, side * x * 0.7, 0.28, 0.8);
        }
        SHOP => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            // a front that stands higher than the eaves, stepped, and an awning
            let y = wall + high * 0.55;
            k.big(BOX, PAINT, [-x, wall - 0.3, -z - 0.45], [x, y + 0.35, -z - 0.25]);
            k.big(BOX, PAINT, [-x * 0.45, y + 0.35, -z - 0.45], [x * 0.45, y + 1.15, -z - 0.25]);
            for (a, b, h) in [(-x, x, y + 0.35), (-x * 0.45, x * 0.45, y + 1.15)] {
                k.big(BOX, TRIM, [a - 0.1, h, -z - 0.52], [b + 0.1, h + 0.14, -z - 0.2]);
            }
            k.big(SHED, DARK, [-x * 0.85, door + 0.05, -z - 1.15], [x * 0.85, door + 0.55, -z]);
        }
        INN => {
            k.roof((-x, x), (-z, z), wall, high, 0.38);
            for at in [-0.55, 0.0, 0.55f32] {
                dormer(k, at * x, z, wall, high, -1.0);
            }
            k.big(SHED, COVER, [-x, door + 0.1, -z - 1.15], [x, door + 0.5, -z]);
            for j in 0..5 {
                k.post(-x + 0.1 + j as f32 * (2.0 * x - 0.2) / 4.0, -z - 1.05, (0.0, door + 0.15), 0.07);
            }
            // the sign that hangs out
            let at = side * (x + 0.05);
            k.fine(BOX, DARK, [at - 0.04, door + 1.35, -z - 1.15], [at + 0.04, door + 1.42, -z]);
            k.big(BOX, TRIM, [at - 0.05, door + 0.6, -z - 1.1], [at + 0.05, door + 1.3, -z - 0.45]);
            k.chimney(-x * 0.75, 0.0, (0.35, 0.3), (wall, top + 0.8));
            k.chimney(x * 0.75, 0.0, (0.35, 0.3), (wall, top + 0.8));
        }
        DOCTOR => {
            k.roof((-x, x), (-z, z), wall, high, 1.0);
            porch(k, i, x, z, at, 2);
            dormer(k, 0.0, z, wall, high.max(1.8), -1.0);
            k.chimney(-x * 0.45, z * 0.2, (0.28, 0.26), (wall, top + 0.6));
            k.chimney(x * 0.45, z * 0.2, (0.28, 0.26), (wall, top + 0.6));
        }
        HOSPITAL => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            for at in [-0.66, 0.66f32] {
                k.big(CROSS, COVER, [at * x - x * 0.3, wall, -z - 0.4], [at * x + x * 0.3, top + 0.35, 0.0]);
            }
            turret(k, 0.0, 0.8, top - 0.6, 1.5, 1.0, TRIM);
            for st in 1..i.storeys as usize {
                let y = i.deep + st as f32 * i.high;
                k.big(BOX, TRIM, [-x, y, -z - 1.1], [x, y + 0.14, -z]);
                k.big(BOX, TRIM, [-x, y + 0.95, -z - 1.1], [x, y + 1.05, -z - 1.0]);
            }
            for j in 0..6 {
                k.big(BOX, TRIM, [-x + j as f32 * (2.0 * x - 0.14) / 5.0, 0.0, -z - 1.1], [-x + j as f32 * (2.0 * x - 0.14) / 5.0 + 0.14, wall, -z - 0.98]);
            }
        }
        TEACHER => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            // the bell: four posts under a little pointed roof
            let at = -side * x * 0.6;
            for (dx, dz) in [(-0.55, -0.55), (0.55, -0.55), (-0.55, 0.55), (0.55, 0.55f32)] {
                k.big(BOX, TRIM, [at + dx - 0.08, top - 0.6, dz - 0.08], [at + dx + 0.08, top + 1.3, dz + 0.08]);
            }
            k.big(BOX, DARK, [at - 0.25, top + 0.55, -0.25], [at + 0.25, top + 1.05, 0.25]);
            k.roof((at - 0.7, at + 0.7), (-0.7, 0.7), top + 1.3, 1.1, 1.0);
            porch(k, i, x, z, at, 2);
            ridge_chimney(k, side * x * 0.8, 0.25, 0.7);
        }
        CARTER => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            k.big(SHED, COVER, [-x - 0.3, wall - 0.5, -z - 1.15], [x + 0.3, wall + 0.1, -z]);
            for p in [-x, x] {
                k.post(p, -z - 1.05, (0.0, wall - 0.45), 0.11);
            }
            // wheels, one hung in the gable over the roof
            k.big(WHEEL, DARK, [side * x * 0.5 - 1.1, top - 0.4, -0.09], [side * x * 0.5 + 1.1, top + 1.8, 0.09]);
            for at in [-0.55, 0.55f32] {
                k.big(WHEEL, DARK, [at * x - 0.75, i.deep + 0.2, -z - 0.14], [at * x + 0.75, i.deep + 1.7, -z - 0.04]);
            }
        }
        GARAGE => {
            // a low roof behind a square front
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            k.big(BOX, PAINT, [-x, wall - 0.2, -z - 0.45], [x, wall + high + 0.5, -z - 0.25]);
            k.big(BOX, DARK, [-x * 0.6, wall + 0.2, -z - 0.52], [x * 0.6, wall + high + 0.15, -z - 0.45]);
            k.big(SHED, DARK, [-x, door + 0.15, -z - 1.15], [x, door + 0.35, -z]);
        }
        PLANT => {
            k.roof((-x, x), (-z, z), wall, high, 0.0);
            for (at, up) in [(-0.6, 8.0), (-0.2, 6.5f32)] {
                k.chimney(at * x, z * 0.35, (0.55, 0.55), (wall, top + up));
            }
            k.big(BOX, PAINT, [x * 0.3, wall, -z * 0.55], [x * 0.85, top + 2.2, z * 0.55]);
        }
        HALL => {
            k.roof((-x, x), (-z, z), wall, high, 0.38);
            // the clock tower
            turret(k, 0.0, 1.25, wall, high + 2.6, 2.6, PAINT);
            for sz in [-1.0f32, 1.0] {
                k.big(BOX, TRIM, [-0.6, top + 1.1, sz * 1.25 - 0.04], [0.6, top + 2.3, sz * 1.25 + 0.04]);
                k.fine(BOX, DARK, [-0.05, top + 1.65, sz * 1.31 - 0.02], [0.05, top + 2.15, sz * 1.31 + 0.02]);
            }
            porch(k, i, x, z, at, 3);
        }
        _ => k.roof((-x, x), (-z, z), wall, high, 0.0),
    }
    if t != ENGINES {
        eaves(k, i, x, z, wall, high);
    }
}
// Nothing that reaches down to where one walks stands before the front door: a post moves to the side of it, anything longer is cut short there
fn clear_door(l: &mut Vec<Mass>, i: &Inside, z: f32) {
    let open = openings(i);
    let door = front_door(&open);
    let (a, b) = (door.at - door.half.x - 0.1, door.at + door.half.x + 0.1);
    let head = i.deep + 2.0; // what begins above this is walked under
    l.retain_mut(|m| {
        if m.lo[2] > -z - 0.2 || m.lo[1] >= head || m.hi[1] <= i.deep + 0.2 || m.hi[0] <= a || m.lo[0] >= b || m.kind() == WALLS {
            return true;
        }
        let w = m.hi[0] - m.lo[0];
        if w < 0.4 {
            let to = if (m.lo[0] + m.hi[0]) * 0.5 < door.at { a - w } else { b };
            (m.lo[0], m.hi[0]) = (to, to + w);
        } else if a - m.lo[0] > m.hi[0] - b {
            m.hi[0] = a;
        } else {
            m.lo[0] = b;
        }
        m.hi[0] - m.lo[0] > 0.05
    });
}
// What of a building stands on the ground outside its walls and cannot be walked through: posts, stacks, piles, sheds, a boat.
// In the building's own coordinates: from and to (x, z), and how high over its foot
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub lo: Vec2,
    pub hi: Vec2,
    pub top: f32,
    pub bare: bool, // nothing drawn fills it (under a stair): one cannot walk in, but shots go through and nobody stands on it
}
pub fn blocks<'a>(masses: impl Iterator<Item = &'a Mass>, deep: f32, half: Vec2) -> Vec<Block> {
    masses
        .filter(|m| matches!(m.kind(), BOX | CHIMNEY | STOP))
        // it begins near the ground and is more than a ledge
        .filter(|m| m.lo[1] <= deep + 0.65 && m.hi[1] >= deep + 0.35 && m.hi[1] - m.lo[1] >= 0.15)
        // and stands out from the walls further than a pipe or a shutter does
        .filter(|m| (-half.x - m.lo[0]).max(m.hi[0] - half.x).max(-half.y - m.lo[2]).max(m.hi[2] - half.y) > 0.12)
        .map(|m| Block { lo: Vec2::new(m.lo[0], m.lo[2]), hi: Vec2::new(m.hi[0], m.hi[2]), top: m.hi[1], bare: m.kind() == STOP })
        .collect()
}
// What of a building, besides its walls and first roof, throws a sun shadow with rays on (rays::cast): boxes and gable prisms kept a little
// inside what is drawn, so that nothing lies in its own shadow. In the building's own coordinates
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    pub lo: Vec3,
    pub hi: Vec3,
    pub gable: bool,
    pub turned: bool, // the ridge runs from front to back
    pub mat: u32,
}
pub fn shades(big: &[Mass]) -> Vec<Shade> {
    const IN: f32 = 0.05;
    let roof = big.iter().position(|m| m.kind() == ROOF);
    let mut o = vec![];
    for (n, m) in big.iter().enumerate() {
        let (mut lo, mut hi) = (Vec3::from(m.lo), Vec3::from(m.hi));
        let (mut gable, mut turned) = (false, false);
        match m.kind() {
            BOX | CHIMNEY => {
                lo += Vec3::splat(IN);
                hi -= Vec3::splat(IN);
            }
            // a sheet under the slope, at the height of its lower edge
            SHED => {
                (lo.x, lo.z, hi.x, hi.z) = (lo.x + IN, lo.z + IN, hi.x - IN, hi.z - IN);
                (lo.y, hi.y) = (lo.y - 0.08, lo.y - 0.02);
            }
            // as high as the foot of its little roof
            DORMER => {
                (lo, hi.y) = (lo + Vec3::splat(IN), lo.y + (hi.y - lo.y) * 0.66);
                (hi.x, hi.z) = (hi.x - IN, hi.z - IN);
            }
            // within the steep part, which narrows to 0.62 of the depth
            SKIRT => {
                (lo.x, hi.x) = (lo.x + IN, hi.x - IN);
                (lo.z, hi.z) = (lo.z * 0.6, hi.z * 0.6);
            }
            // a tooth of a saw roof: as high as half of it
            SAW => {
                (lo.x, lo.z, hi.x, hi.z) = (lo.x + IN, lo.z + IN, hi.x - IN, hi.z - IN);
                hi.y = lo.y + (hi.y - lo.y) * 0.5;
            }
            // a wheel: the square inside it
            WHEEL => {
                let cut = (hi - lo) * 0.15;
                (lo.x, lo.y, hi.x, hi.y) = (lo.x + cut.x, lo.y + cut.y, hi.x - cut.x, hi.y - cut.y);
            }
            CROSS | ROOF if Some(n) != roof => {
                (gable, turned) = (true, m.kind() == CROSS);
                (lo.x, lo.z, hi.x, hi.z, hi.y) = (lo.x + IN, lo.z + IN, hi.x - IN, hi.z - IN, hi.y - IN);
            }
            _ => continue,
        }
        // (too small to be seen as a shadow)
        let size = hi - lo;
        if size.x > 0.1 && size.z > if m.kind() == WHEEL { 0.01 } else { 0.1 } && size.y > 0.03 {
            o.push(Shade { lo, hi, gable, turned, mat: (m.shape >> 8) & 255 });
        }
    }
    o
}
// how much of the ends of a building's own roof slopes (0 for a gable, and for a roof that does not span the house)
pub fn roof_hip(big: &[Mass], size: [f32; 4]) -> f32 {
    let [x, z, wall, _] = size;
    let whole = |m: &&Mass| m.kind() == ROOF && (m.lo[1] - wall).abs() < 0.05 && m.hi[0] > x - 0.05 && m.hi[2] > z - 0.05;
    big.iter().find(whole).map_or(0.0, |m| ((m.shape >> 16) & 255) as f32 / 255.0)
}
// size: half as long, half as deep, height of the walls, height of the roof. The pieces seen from far, and those seen near by only
pub fn house(i: &Inside, size: [f32; 4], of: u32) -> (Vec<Mass>, Vec<Mass>) {
    let [x, z, wall, high] = size;
    let mut k = Kit { of, big: vec![], fine: vec![] };
    k.big(WALLS, PAINT, [-x, 0.0, -z], [x, wall, z]);
    if i.trade == HOME {
        home(&mut k, i, x, z, wall, high);
    } else {
        firm(&mut k, i, x, z, wall, high);
    }
    joinery(&mut k, i, x, z, &openings(i));
    clear_door(&mut k.big, i, z);
    clear_door(&mut k.fine, i, z);
    (k.big, k.fine)
}
pub fn plank(size: [f32; 4], of: u32) -> Mass {
    Mass { lo: [-size[0], 0.0, -size[1]], shape: PLANK, hi: [size[0], size[2], size[1]], of }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the numbers both sides go by are the same in build.wgsl
    // windows differ with who built the house and when, doors with the trade; where they are does not change
    // bays and outside stairs: solid, within their limits, clear of every door, and no window is covered by the upper door
    #[test]
    fn bays_and_stairs_are_solid_and_leave_openings_alone() {
        let (mut bays, mut stairs) = (0, 0);
        for seed in 0..400 {
            let mut i = some(Vec2::new(5.5, 4.0), 1 + (seed % 2) as u8, HOME);
            (i.seed, i.facts.year, i.facts.wealth, i.deep) = (seed, 160, if seed % 4 < 2 { 0.3 } else { 0.8 }, 0.3);
            let (big, fine) = house(&i, [5.5, 4.0, i.high * i.storeys as f32 + i.deep, 2.0], 0);
            let solid = blocks(big.iter().chain(&fine), i.deep, i.half);
            let door = front_door(&openings(&i)).at;
            for m in big.iter().filter(|m| m.kind() == BOX && m.shape >> 8 == STONE && m.hi[2] <= -4.0 + 0.01) {
                bays += 1;
                assert!(m.lo[2] >= -4.0 - 0.8 && (m.hi[0] < door - 0.5 || m.lo[0] > door + 0.5));
                assert!(solid.iter().any(|s| s.lo.x == m.lo[0] && s.lo.y == m.lo[2]));
            }
            for m in big.iter().filter(|m| m.kind() == STOP) {
                stairs += 1;
                assert!(m.lo[0].abs().max(m.hi[0].abs()) <= 5.5 + 0.8 && solid.iter().any(|s| s.lo.x == m.lo[0]));
                // the upper door, against the windows of that end
                let face = if m.lo[0] > 0.0 { 2 } else { 3 };
                let leaf = big.iter().find(|d| d.kind() == BOX && d.shape >> 8 == DARK && (d.hi[0] - d.lo[0]) < 0.1 && d.lo[1] > i.deep + 1.0).unwrap();
                assert!(openings(&i).iter().filter(|o| o.face == face && o.storey == 1).all(|o| o.at + o.half.x < leaf.lo[2] || o.at - o.half.x > leaf.hi[2]));
            }
        }
        assert!(bays > 20 && stairs > 20, "{bays} bays, {stairs} stairs");
    }
    #[test]
    fn openings_differ_in_make_not_in_place() {
        let mut i = some(Vec2::new(5.0, 3.5), 2, HOME);
        let (mut windows, mut doors, mut places) = (std::collections::HashSet::new(), std::collections::HashSet::new(), vec![]);
        for (year, wealth, seed) in [(40, 0.2, 1), (40, 0.9, 2), (160, 0.4, 3), (160, 0.4, 4), (160, 0.9, 5), (260, 0.6, 6), (260, 0.2, 7)] {
            (i.facts.year, i.facts.wealth, i.seed) = (year, wealth, seed);
            let l = openings(&i);
            windows.extend(l.iter().filter(|o| o.kind == WINDOW).map(|o| o.style));
            doors.insert(front_door(&l).style);
            places.push(l.iter().filter(|o| o.kind != WINDOW).map(|o| (o.at, o.face)).collect::<Vec<_>>());
            assert!(l.iter().all(|o| packed(o)[3] >> 8 & 255 == o.style as u32 && packed(o)[3] >> 2 & 63 == o.storey as u32));
        }
        assert!(windows.len() >= 4 && doors.len() >= 3, "{windows:?} {doors:?}");
        assert!(places.windows(2).all(|p| p[0] == p[1]));
    }
    // every piece under its own shadow: inside what is drawn, and none for the walls and the first roof, which towns::rayed gives
    #[test]
    fn what_sticks_out_throws_a_shadow() {
        let m = |shape, lo, hi| Mass { lo, shape, hi, of: 0 };
        let big = [m(WALLS, [-4.0, 0.0, -3.0], [4.0, 3.0, 3.0]), m(ROOF, [-4.0, 3.0, -3.0], [4.0, 5.0, 3.0]), m(SHED, [-1.0, 2.2, -4.0], [1.0, 2.6, -3.0]), m(CROSS, [-1.0, 3.0, -3.2], [1.0, 4.5, 0.0])];
        let l = shades(&big);
        assert_eq!(l.len(), 2);
        assert!(l[0].hi.y < 2.2 && !l[0].gable);
        assert!(l[1].gable && l[1].turned && l[1].hi.y < 4.5);
    }
    #[test]
    fn the_card_has_the_same_numbers() {
        let text = include_str!("build.wgsl");
        for (name, is) in [("DOOR", DOOR), ("DOUBLE", DOUBLE), ("SIGN", SIGN), ("WALLS", WALLS), ("ROOF", ROOF), ("CHIMNEY", CHIMNEY), ("PLANK", PLANK), ("BOX", BOX), ("FRAME", FRAME), ("DORMER", DORMER), ("SKIRT", SKIRT), ("CROSS", CROSS), ("EAVES", EAVES), ("SHED", SHED), ("WHEEL", WHEEL), ("SAW", SAW), ("PAINT", PAINT), ("COVER", COVER), ("BRICK", BRICK), ("TRIM", TRIM), ("DARK", DARK), ("STONE", STONE), ("JOINERY", JOINERY)] {
            assert!(text.contains(&format!("const {name}: u32 = {is}u;")), "{name} is {is} here");
        }
        assert!(text.contains(&format!("const OVER: f32 = {OVER};")));
    }
    fn some(half: Vec2, storeys: u8, trade: u8) -> Inside {
        Inside { half, storeys, high: 2.9, deep: 1.0, key: 0x4123_4567, trade, seed: 7, facts: Facts::default() }
    }
    // one door, in front, on the ground; every opening inside its wall; the counts per wall add up
    #[test]
    fn openings_lie_in_their_walls() {
        for (hx, hz, storeys, trade) in [(3.0, 2.5, 1, HOME), (5.2, 3.6, 2, HOME), (9.0, 7.0, 4, 3), (1.3, 1.2, 1, HOME)] {
            let i = some(Vec2::new(hx, hz), storeys, trade);
            let l = openings(&i);
            assert_eq!(l.iter().filter(|o| o.kind == DOOR || o.kind == DOUBLE).count(), 1);
            assert_eq!(l.iter().filter(|o| o.kind == SIGN).count(), (trade != HOME) as usize);
            assert_eq!((front_door(&l).face, front_door(&l).storey), (0, 0));
            for o in &l {
                let half = if o.face > 1 { hz } else { hx };
                assert!(o.at.abs() < half && o.storey < storeys && o.y > 0.0 && o.y < storeys as f32 * i.high, "{o:?}");
            }
            assert_eq!(per_face(&l).to_le_bytes().iter().map(|n| *n as usize).sum::<usize>(), l.len());
            assert!(l.windows(2).all(|p| p[0].face <= p[1].face), "build.wgsl counts on them lying wall by wall");
        }
    }
    // more earners, a business of one's own, a better trade and more room make a household richer, never poorer
    #[test]
    fn who_earns_more_is_richer() {
        use worldsim::people::trades::{DOCTOR, MINE};
        let w = |j: &[(usize, bool)], heads| wealth(j, heads, 40.0);
        assert!(w(&[], 4) < w(&[(MINE, false)], 4));
        assert!(w(&[(MINE, false)], 4) < w(&[(MINE, false), (MINE, false)], 4));
        assert!(w(&[(MINE, false)], 4) < w(&[(MINE, true)], 4));
        assert!(w(&[(MINE, false)], 4) < w(&[(DOCTOR, false)], 4));
        assert!(w(&[(MINE, false)], 6) < w(&[(MINE, false)], 2));
        assert!((0.0..=1.0).contains(&wealth(&[(DOCTOR, true); 9], 1, 400.0)));
    }
    #[test]
    fn a_household_is_counted() {
        use worldsim::people::trades::{DOCTOR, MINE};
        let h = household(&[40, 38, 14, 2, 65], &[(MINE, false), (DOCTOR, false)]);
        assert_eq!(h, Household { heads: 5, babies: 1, children: 1, old: 1, work: DOCTOR as u8 });
        assert_eq!(household(&[80], &[]).work, NO_WORK);
    }
    #[test]
    fn the_card_reads_the_facts_as_they_are_packed() {
        let f = Facts { wealth: 1.0, year: 300, land: Land { warm: 11.0, rain: 800.0, wood: 0.5, rock: GRAVEL, habit: 0 }, home: Default::default() };
        let v = f.packed();
        assert_eq!((v & 255, v >> 8 & 511, v >> 17 & 7, (v >> 20 & 63) as f32 - 20.0, (v >> 26) * 50), (255, 300, 6, 11.0, 800));
        let text = include_str!("build.wgsl");
        for line in ["fn wealth_of(f: u32) -> f32 { return f32(f & 255u) / 255.0; }", "fn year_of(f: u32) -> u32 { return (f >> 8u) & 511u; }", "fn rock_of(f: u32) -> u32 { return (f >> 17u) & 7u; }", "fn warm_of(f: u32) -> f32 { return f32((f >> 20u) & 63u) - 20.0; }", "fn rain_of(f: u32) -> f32 { return f32(f >> 26u) * 50.0; }"] {
            assert!(text.contains(line), "{line}");
        }
    }
    fn of(seed: u32, trade: u8) -> Inside {
        let die = |n| die(seed, n);
        let facts = Facts { wealth: die(1), year: 1 + (die(2) * 299.0) as i32, land: Land { warm: 9.0, rain: 800.0, wood: die(3), rock: (die(4) * 7.0) as u8, habit: (die(5) * 256.0) as u8 }, home: Default::default() };
        let half = if trade == HOME { Vec2::new(4.6 + 1.8 * die(6), 3.5 + die(7)) } else { Vec2::new(7.0, 5.0) };
        Inside { half, storeys: 1 + (die(8) * 2.0) as u8, high: 2.65, deep: 1.0, key: 0x4123_4567, trade, seed, facts }
    }
    // nothing stands further out than 1.2 m towards the street, or than 0.8 m elsewhere (bar the eaves' gutters), and nothing is inside out
    #[test]
    fn buildings_keep_to_their_yards() {
        for seed in 0..600u32 {
            let trade = if seed % 2 == 0 { HOME } else { (seed / 2 % 25) as u8 };
            let i = of(seed, trade);
            let (x, z) = (i.half.x, i.half.y);
            let wall = i.storeys as f32 * i.high + 1.15;
            let (big, fine) = house(&i, [x, z, wall, z * 0.7], 0);
            assert_eq!(big[0].kind(), WALLS);
            assert!(big.iter().any(|m| m.kind() == ROOF || m.kind() == SAW), "{trade}");
            for m in big.iter().chain(&fine) {
                assert!((0..3).all(|a| m.lo[a] <= m.hi[a] + 1e-4), "{trade} {m:?}");
                assert!(m.lo[2] >= -z - 1.2 && m.hi[2] <= z + 0.8 && m.lo[0] >= -x - 0.81 && m.hi[0] <= x + 0.81, "{trade} {m:?} {x} {z}");
            }
        }
    }
    #[test]
    fn doors_stay_free() {
        for seed in 0..900u32 {
            let trade = if seed % 3 == 0 { HOME } else { (seed % 24) as u8 };
            let i = of(seed, trade);
            let (x, z) = (i.half.x, i.half.y);
            let wall = i.storeys as f32 * i.high + 1.15;
            let (big, fine) = house(&i, [x, z, wall, z * 0.7], 0);
            let open = openings(&i);
            let door = front_door(&open);
            for m in big.iter().chain(&fine) {
                let before = m.lo[2] < -z - 0.2 && m.lo[1] < i.deep + 2.0 && m.hi[1] > i.deep + 0.2 && m.kind() != WALLS;
                assert!(!before || m.hi[0] <= door.at - door.half.x || m.lo[0] >= door.at + door.half.x, "{trade} {m:?} door {}", door.at);
            }
            // nor is anything solid there: whoever is as wide as a person gets to the door
            for b in blocks(big.iter().chain(&fine), i.deep, i.half) {
                assert!(b.lo.y > -z - 0.2 || b.hi.x <= door.at - door.half.x || b.lo.x >= door.at + door.half.x, "{trade} {b:?}");
            }
        }
    }
    // a porch post and a pile are solid, a window sill and a pipe are not
    #[test]
    fn what_stands_on_the_ground_is_solid() {
        let m = |lo: [f32; 3], hi: [f32; 3]| Mass { lo, shape: BOX, hi, of: 0 };
        let l = [
            m([1.0, 0.0, -4.05], [1.13, 3.0, -3.92]),  // a post before the front
            m([4.05, 0.0, -2.0], [4.75, 2.7, 2.0]),    // a stack at the end
            m([0.0, 1.7, -3.19], [1.0, 1.78, -3.0]),   // a sill
            m([3.9, 1.0, -3.09], [3.99, 3.8, -3.0]),   // a pipe
            m([-1.0, 3.4, -3.75], [1.0, 3.52, -3.0]),  // a balcony
        ];
        assert_eq!(blocks(l.iter(), 1.0, Vec2::new(4.0, 3.0)).len(), 2);
    }
    // twelve houses of a street: no two of the same outline
    #[test]
    fn no_two_of_a_street_are_alike() {
        let outline = |n: u32| {
            let i = of(101 + n * 37, HOME);
            let (big, _) = house(&i, [4.0, 3.0, 3.8, (3.0 * home_pitch(&i.facts, i.seed)).min(6.0)], 0);
            big.iter().flat_map(|m| [m.shape as i64, (m.lo[0] * 4.0) as i64, (m.hi[1] * 4.0) as i64, (m.lo[2] * 4.0) as i64]).collect::<Vec<_>>()
        };
        let l: Vec<_> = (0..12).map(outline).collect();
        for a in 0..12 {
            assert!(l[a + 1..].iter().all(|b| *b != l[a]), "{a}");
        }
    }
}
