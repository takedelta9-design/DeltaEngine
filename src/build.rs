// The building kit: what a building is made of, worked out in this one place from what is known about it.
//   - `openings`: its windows, its front door and the board of a business, wall by wall. homes.wgsl paints them on the house far away,
//     houses.rs cuts the holes of the house near by from the same list
//   - `masses`: its solid pieces (walls, roof, chimney; the planks of a bridge). build.wgsl makes the triangles of each for the picture and
//     the shadows, towns.rs gives each its shape for the rays. Walls and roof are also what one bumps into (`towns::Solid`)
// A building is told in its own coordinates: x along its front, y up, z towards its back, the middle of its floor plan at 0.
// A new kind of piece gets a number here, its triangles in build.wgsl (`mass_point`) and its shape for the rays in towns::rayed.
use crate::houses::{Inside, HOME};
use glam::Vec2;

pub const OVER: f32 = 0.35; // how far a roof stands out (build.wgsl has the same)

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
        Inside { half, storeys, high: 2.9, deep: 1.0, key: 0x4123_4567, trade, seed: 7 }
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
    #[test]
    fn a_house_has_walls_a_roof_and_a_chimney_where_there_is_room() {
        let low = house([4.0, 3.0, 3.0, 1.2], 0.3, 0);
        let high = house([4.0, 3.0, 3.0, 2.4], 0.3, 0);
        assert_eq!(low.iter().map(|m| m.shape).collect::<Vec<_>>(), [WALLS, ROOF]);
        assert_eq!(high.iter().map(|m| m.shape).collect::<Vec<_>>(), [WALLS, ROOF, CHIMNEY]);
    }
}
