// The building kit: what a building is made of, worked out in this one place from what is known about it.
//   - `openings`: its windows, its front door and the board of a business, wall by wall. homes.wgsl paints them on the house far away,
//     houses.rs cuts the holes of the house near by from the same list
//   - `masses`: its solid pieces (walls, roof, chimney; the planks of a bridge). build.wgsl makes the triangles of each for the picture and
//     the shadows, towns.rs gives each its shape for the rays. Walls and roof are also what one bumps into (`towns::Solid`)
// A building is told in its own coordinates: x along its front, y up, z towards its back, the middle of its floor plan at 0.
// A new kind of piece gets a number here, its triangles in build.wgsl (`mass_point`) and its shape for the rays in towns::rayed.
use crate::houses::{Inside, HOME};
use crate::landmap;
use glam::Vec2;
use worldsim::people::book::{year, Book, TODAY};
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
    let who = b.lives(h);
    let jobs: Vec<(usize, bool)> = who.iter().filter_map(|p| b.work(*p, TODAY)).map(|(f, boss)| (b.trade(f), boss)).collect();
    let home = household(&who.iter().map(|p| b.age(*p, TODAY)).collect::<Vec<_>>(), &jobs);
    Facts { wealth: wealth(&jobs, who.len(), 4.0 * s.half.0 * s.half.1), year: year(s.from).clamp(1, 300), land: land_at(s.at, ground), home }
}
// of the business f: what its trade brings, and how many it employed
pub fn of_firm(b: &Book, f: u32, ground: f32) -> Facts {
    let s = b.shop(f);
    Facts { wealth: firm_wealth(b.trade(f), b.most(f)), year: year(s.from).clamp(1, 300), land: land_at(s.at, ground), home: Household { work: b.trade(f) as u8, ..Default::default() } }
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
                let mut put = |kind, y, hw, hh| o.push(Opening { face, kind, storey: st, at, y, half: Vec2::new(hw, hh) });
                if face == 0 && st == 0 && k == n / 2 {
                    let high = if firm { (i.high - 0.5).min(2.5) } else { 2.05 };
                    put(if firm { DOUBLE } else { DOOR }, high * 0.5, if firm { 0.95 } else { 0.50 }, high * 0.5);
                    if firm {
                        put(SIGN, high + 0.45, (w * 0.46).min(1.6), 0.24);
                    }
                } else if w > 1.5 && window(i.key, face as u32, k as u32, st as u32) {
                    put(WINDOW, st as f32 * i.high + i.high * 0.56, 0.48, i.high * 0.205);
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
// as build.wgsl reads one: its middle along and up, half its height, and what it is | storey << 2 | half its width in millimetres << 16
pub fn packed(o: &Opening) -> [u32; 4] {
    [o.at.to_bits(), o.y.to_bits(), o.half.y.to_bits(), o.kind | (o.storey as u32) << 2 | ((o.half.x * 1000.0).round() as u32) << 16]
}
// how many there are on each of the four walls, a byte each
pub fn per_face(l: &[Opening]) -> u32 {
    (0..4).fold(0, |n, f| n | (l.iter().filter(|o| o.face == f).count().min(255) as u32) << (8 * f))
}

// ---- masses
pub const WALLS: u32 = 0; // the four walls of a box, without top or bottom
pub const ROOF: u32 = 1; // two slopes from the eaves (lo.y) to the ridge (hi.y), and the two gables under them
pub const CHIMNEY: u32 = 2; // a box without a bottom
pub const PLANK: u32 = 3; // a box closed all round (the pieces of a bridge)
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mass {
    pub lo: [f32; 3],
    pub shape: u32,
    pub hi: [f32; 3],
    pub of: u32, // which drawn building it belongs to
}
// size: half as long, half as deep, height of the walls, height of the roof. own: the number of its own that homes.wgsl has
pub fn house(size: [f32; 4], own: f32, of: u32) -> Vec<Mass> {
    let [x, z, wall, roof] = size;
    let mut o = vec![Mass { lo: [-x, 0.0, -z], shape: WALLS, hi: [x, wall, z], of }, Mass { lo: [-x, wall, -z], shape: ROOF, hi: [x, wall + roof, z], of }];
    if roof > 1.4 {
        let side = if (own.fract() * 7.0).fract() > 0.5 { 1.0 } else { -1.0 };
        let (cx, cz) = (side * x * 0.55, z * 0.30);
        o.push(Mass { lo: [cx - 0.36, wall + roof * 0.35, cz - 0.30], shape: CHIMNEY, hi: [cx + 0.36, wall + roof + 0.7, cz + 0.30], of });
    }
    o
}
pub fn plank(size: [f32; 4], of: u32) -> Mass {
    Mass { lo: [-size[0], 0.0, -size[1]], shape: PLANK, hi: [size[0], size[2], size[1]], of }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the numbers both sides go by are the same in build.wgsl
    #[test]
    fn the_card_has_the_same_numbers() {
        let text = include_str!("build.wgsl");
        for (name, is) in [("DOOR", DOOR), ("DOUBLE", DOUBLE), ("SIGN", SIGN), ("WALLS", WALLS), ("ROOF", ROOF), ("CHIMNEY", CHIMNEY), ("PLANK", PLANK)] {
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
    #[test]
    fn a_house_has_walls_a_roof_and_a_chimney_where_there_is_room() {
        let low = house([4.0, 3.0, 3.0, 1.2], 0.3, 0);
        let high = house([4.0, 3.0, 3.0, 2.4], 0.3, 0);
        assert_eq!(low.iter().map(|m| m.shape).collect::<Vec<_>>(), [WALLS, ROOF]);
        assert_eq!(high.iter().map(|m| m.shape).collect::<Vec<_>>(), [WALLS, ROOF, CHIMNEY]);
    }
}
