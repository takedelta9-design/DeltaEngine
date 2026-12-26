// What is inside the houses and businesses of towns.rs: rooms, doors, stairs, windows and where the furniture stands. Every building has a plan of
// its own, made from its size and its number alone, the first time somebody comes near it; so it is the same every time and nothing is stored.
//   - the walls, floors and steps are boxes (`Part`), counted from the middle of the house: x along its front, y over its floor, z towards its back
//   - towns.rs asks them for what is solid, rooms.rs draws them, stage.rs takes the doors from here
// The windows and the front door come from the building kit (build.rs), which also gives them to the houses far away.
use crate::build::{self, window, Opening};
use glam::{Vec2, Vec3};

pub const THICK: f32 = 0.22; // the walls outside
const THIN: f32 = 0.12;
const SLAB: f32 = 0.14;
pub const GAP: (f32, f32) = (0.93, 2.07); // the hole for a door
const RISE: f32 = 0.19;

// what a part is made of. rooms.wgsl has the same numbers
pub const OUTER: u8 = 0;
pub const INNER: u8 = 1;
pub const BOARDS: u8 = 2;
pub const STAIR: u8 = 3;
pub const TRIM: u8 = 4;
pub const STONE: u8 = 5;
pub const LEAF: u8 = 6; // a door that does not move, beside the one that does
pub const POST: u8 = 7;
// (8 is the handle of a door: rooms.rs)
pub const CLOTH: u8 = 9; // curtains, rugs, pictures and small things (homely.rs): looked at, never bumped into
pub const RAIL: u8 = 10; // a hand rail beside stairs, from one end of its box to the other; tone 1: it climbs to z less. Nobody bumps into it: its bars are enough
const RAIL_THICK: f32 = 0.05;
#[path = "homely.rs"]
mod homely;
pub use homely::now;
#[path = "shops.rs"]
pub mod shops;
#[path = "indoors.rs"]
mod indoors;
pub use indoors::{corner, flat_plan, flats, Flat, ROOMS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use { Living, Kitchen, Bed, Bath, Store, Landing, Shop, Bar, Office, School, Ward, Work, Barn, Passage, Study }

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub lo: Vec3,
    pub hi: Vec3,
    pub stuff: u8,
    pub storey: u8,
    pub room: u8, // which use, for what covers the floor
    pub tone: u8, // CLOTH: its colour (homely.rs)
}
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub lo: Vec2,
    pub hi: Vec2,
    pub storey: u8,
    pub what: Use,
}
// a doorway with a leaf in it, which turns about `hinge` and runs from there along `along` when it is shut
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    pub hinge: Vec2,
    pub along: Vec2,
    pub away: Vec2,
    pub storey: u8,
    pub outer: bool,
    pub ajar: f32, // how far open it stands when nobody has touched it
    pub style: u8, // build::door_style, for the front door
}
impl Gate {
    pub fn mid(&self) -> Vec2 {
        self.hinge + self.along * (GAP.0 * 0.5)
    }
}
// a piece of furniture: which one, the middle of its foot, which way its front looks (0: to the front of the house, then a quarter turn each)
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub what: u16, // a place in things::all()
    pub at: Vec3,
    pub turn: u8,
    pub storey: u8,
    pub room: u8, // a place in Plan::rooms
}
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub foot: Vec2, // the middle of the edge of its lowest step
    pub up: Vec2,   // the way it climbs
    pub run: f32,
    pub storey: u8,
    pub back: f32, // half way up it turns round and comes back beside itself: how far beside. 0: it goes straight on
}
impl Flight {
    // where one stands before its lowest step, and after its last one
    pub fn begin(&self) -> Vec2 {
        self.foot - self.up * 0.42
    }
    pub fn end(&self) -> Vec2 {
        if self.back > 0.0 { self.foot - self.up.perp() * self.back - self.up * 0.42 } else { self.foot + self.up * (self.run + 0.45) }
    }
}
#[derive(Default, Debug)]
pub struct Plan {
    pub parts: Vec<Part>,
    pub rooms: Vec<Room>,
    pub gates: Vec<Gate>,
    pub hearths: Vec<(u8, u8, Vec2, u8)>, // where one cooks on an open fire: storey, room, its middle, turned as a Put
    pub puts: Vec<Put>,
    pub flights: Vec<Flight>,
    pub solid: Vec<(Vec3, Vec3)>, // the furniture, as boxes
    // what is there only at some hours (homely.rs: now), each with when. Only looked at
    pub timed: Vec<(u8, Part)>,
    pub lift: Option<(Vec2, Vec2)>, // the shaft of one (inside::Car), as large as its car
    pub who: (u32, u8), // the seed and the trade, for asking what hour it is for them
    pub wares: Option<crate::facades::Wares>, // a shop in a city: what it sells
    pub year: u16, // what stands and lies in it is of this year (times.rs)
}
// What a building tells about itself
#[derive(Clone, Copy, Debug)]
pub struct Inside {
    pub half: Vec2,
    pub storeys: u8,
    pub high: f32,
    pub deep: f32,  // its foot under the floor
    pub key: u32,   // the bits of the number homes.wgsl has for it
    pub trade: u8,  // HOME, or the trade of a business
    pub seed: u32,
    pub facts: crate::build::Facts,
}
pub const HOME: u8 = 255;
// the furniture a room may ask for (`furnish`, homely.rs), so that a test can see whether each has its years
#[cfg(test)]
pub const NAMED: [&str; 40] = [
    "anvil", "armchair", "barrel", "bath_tub", "bed_double", "bed_single", "bench", "bookcase", "broom", "bucket", "chair", "chest", "clock_wall", "counter", "cradle",
    "crate_box", "cupboard", "desk", "drawers", "fridge", "hay_bale", "hearth", "hospital_bed", "kitchen_counter", "lamp_table", "medicine_cabinet", "photograph",
    "picture_wall", "rug", "school_desk", "shelf", "shop_shelf", "sink", "sofa", "stove", "table", "toilet", "wardrobe", "washstand", "workbench",
];

struct Dice(u32);
impl Dice {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(0x915f_77f5).wrapping_add(0x6b43_a9b5);
        let h = (self.0 ^ self.0 >> 15).wrapping_mul(0x2c1b_3c6d);
        ((h ^ h >> 13) >> 8) as f32 / 16777216.0
    }
    fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
    fn one<T: Copy>(&mut self, l: &[T]) -> T {
        l[(self.next() * l.len() as f32) as usize % l.len()]
    }
}
#[derive(Clone, Copy)]
struct Hole { at: f32, half: f32, y0: f32, y1: f32 }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape { Usual, Across, Passage }

struct Maker<'a> {
    i: &'a Inside,
    p: Plan,
    d: Dice,
    dirty: Vec<(u8, Vec2, Vec2)>, // where nothing may stand: before doors, on stairs
    spots: Vec<(usize, Vec2)>, // places in a room, besides its doors, one has to get to: both sides of a counter
    ways: usize, // so many of these are doors and stairs, the rest is furniture
    panes: Option<Vec<Opening>>, // the windows, where they do not follow from `i`
    year: u16, // what there is to be had (times.rs)
    ones: Vec<usize>, // rooms in which one does everything
}
// a wall runs along x (true) at z = at, or along z at x = at
#[derive(Clone, Copy)]
struct Line { x: bool, at: f32, from: f32, to: f32 }

impl Maker<'_> {
    fn part(&mut self, lo: Vec3, hi: Vec3, stuff: u8, storey: usize, room: Use) {
        if (hi - lo).min_element() > 0.004 {
            self.p.parts.push(Part { lo, hi, stuff, storey: storey as u8, room: room as u8, tone: 0 });
        }
    }
    fn wall(&mut self, l: Line, thick: f32, y: (f32, f32), holes: &[Hole], stuff: u8, st: usize) {
        let mut h = holes.to_vec();
        h.sort_by(|a, b| a.at.total_cmp(&b.at));
        let put = |m: &mut Self, a: f32, b: f32, y0: f32, y1: f32| {
            let (lo, hi) = if l.x { (Vec3::new(a, y0, l.at - thick * 0.5), Vec3::new(b, y1, l.at + thick * 0.5)) } else { (Vec3::new(l.at - thick * 0.5, y0, a), Vec3::new(l.at + thick * 0.5, y1, b)) };
            m.part(lo, hi, stuff, st, Use::Living);
        };
        let mut a = l.from;
        for h in &h {
            put(self, a, h.at - h.half, y.0, y.1);
            put(self, h.at - h.half, h.at + h.half, y.0, h.y0);
            put(self, h.at - h.half, h.at + h.half, h.y1, y.1);
            a = h.at + h.half;
        }
        put(self, a, l.to, y.0, y.1);
    }
    // where the fields of an outer wall are: how many, how wide
    fn fields(&self, side: bool) -> (usize, f32) {
        build::fields(if side { self.i.half.y } else { self.i.half.x })
    }
    // a wall inside that would end in a window goes beside it
    fn beside(&self, v: f32, side: bool) -> f32 {
        let (n, w) = self.fields(side);
        let half = if side { self.i.half.y } else { self.i.half.x };
        let c = (((v + half) / w).floor().clamp(0.0, n as f32 - 1.0) + 0.5) * w - half;
        if (v - c).abs() < 0.66 { c + 0.66 * if v < c { -1.0 } else { 1.0 } } else { v }
    }
    // the same, for a wall that may only stand between `lo` and `hi`: it moves no farther than it has to, and stays where there is no such place
    fn off_window(&self, v: f32, lo: f32, hi: f32) -> f32 {
        let (n, w) = self.fields(false);
        let c = (((v + self.i.half.x) / w).floor().clamp(0.0, n as f32 - 1.0) + 0.5) * w - self.i.half.x;
        if (v - c).abs() >= 0.54 {
            return v;
        }
        [c - 0.54, c + 0.54].into_iter().filter(|p| (lo..=hi).contains(p)).min_by(|a, b| (a - v).abs().total_cmp(&(b - v).abs())).unwrap_or(v)
    }
    fn door_x(&self) -> f32 {
        build::front_door(&build::openings(self.i)).at
    }
    // the hole of a door and its leaf. to: the side it opens to
    fn gate(&mut self, l: Line, at: f32, st: usize, outer: bool, to: f32) -> Hole {
        let left = self.d.next() < 0.5;
        let (along, away) = if l.x { (Vec2::X, Vec2::Y * to) } else { (Vec2::Y, Vec2::X * to) };
        let along = if left { along } else { -along };
        let mid = if l.x { Vec2::new(at, l.at) } else { Vec2::new(l.at, at) };
        let ajar = if outer || self.d.next() < 0.45 { 0.0 } else { self.d.of(0.5, 1.5) };
        self.p.gates.push(Gate { hinge: mid - along * (GAP.0 * 0.5 - 0.02), along, away, storey: st as u8, outer, ajar, style: 0 });
        for s in [-1.0f32, 1.0] {
            let c = mid + away * s * 0.62;
            let h = if l.x { Vec2::new(0.52, 0.62) } else { Vec2::new(0.62, 0.52) };
            self.dirty.push((st as u8, c - h, c + h));
        }
        Hole { at, half: GAP.0 * 0.5, y0: 0.0, y1: GAP.1 }
    }
    fn lintel(h: Hole, y: f32) -> Hole {
        Hole { y0: h.y0 + y, y1: h.y1 + y, ..h }
    }
    // the walls outside with their windows, the front door, the steps to it
    fn shell(&mut self, ground: &dyn Fn(f32, f32) -> f32) {
        let i = *self.i;
        let (hx, hz) = (i.half.x, i.half.y);
        let open = build::openings(&i);
        let xd = build::front_door(&open).at;
        let t = THICK * 0.5;
        for st in 0..i.storeys as usize {
            let y = st as f32 * i.high;
            let span = (if st == 0 { -i.deep } else { y }, y + i.high + if st + 1 == i.storeys as usize { 0.15 } else { 0.0 });
            for f in 0..4u32 {
                let l = match f {
                    0 => Line { x: true, at: -hz + t, from: -hx, to: hx },
                    1 => Line { x: true, at: hz - t, from: -hx, to: hx },
                    2 => Line { x: false, at: hx - t, from: -hz + THICK, to: hz - THICK },
                    _ => Line { x: false, at: -hx + t, from: -hz + THICK, to: hz - THICK },
                };
                let mut holes = vec![];
                for o in open.iter().filter(|o| o.face as u32 == f && o.storey as usize == st && o.kind != build::SIGN) {
                    let at = o.at;
                    if o.kind == build::DOUBLE {
                        // two leaves: one stands still. The hole is as wide as the door on the picture
                        let (half, top) = (o.half.x, o.y + o.half.y);
                        holes.push(Hole { at, half, y0: 0.0, y1: top });
                        self.p.gates.push(Gate { hinge: Vec2::new(at + 0.93, l.at), along: -Vec2::X, away: Vec2::Y, storey: 0, outer: true, ajar: 0.0, style: o.style });
                        self.part(Vec3::new(at - half, 0.0, l.at - 0.025), Vec3::new(at + 0.03, GAP.1, l.at + 0.025), LEAF, 0, Use::Living);
                        self.part(Vec3::new(at - half, GAP.1, l.at - 0.03), Vec3::new(at + half, top, l.at + 0.03), TRIM, 0, Use::Living);
                        // (the leaf that stands still is of the same make: a part's tone says so, as for the one that moves)
                        if let Some(p) = self.p.parts.iter_mut().rev().find(|p| p.stuff == LEAF) {
                            p.tone = 1 | o.style << 1;
                        }
                        for s in [-1.0f32, 1.0] {
                            let c = Vec2::new(at, l.at + s * 0.75);
                            self.dirty.push((0, c - Vec2::new(1.0, 0.75), c + Vec2::new(1.0, 0.75)));
                        }
                    } else if o.kind == build::DOOR {
                        let h = self.gate(l, at, 0, true, 1.0);
                        self.p.gates.last_mut().unwrap().style = o.style;
                        holes.push(h);
                    } else {
                        let (mid, half) = (o.y, o.half.x);
                        let h = Hole { at, half, y0: mid - o.half.y, y1: mid + o.half.y };
                        holes.push(h);
                        // the bars in it (build::window_style), and a sill
                        let bar = |m: &mut Self, a0: f32, a1: f32, y0: f32, y1: f32, deep: (f32, f32)| {
                            let (lo, hi) = if l.x { (Vec3::new(a0, y0, l.at + deep.0), Vec3::new(a1, y1, l.at + deep.1)) } else { (Vec3::new(l.at + deep.0, y0, a0), Vec3::new(l.at + deep.1, y1, a1)) };
                            m.part(lo, hi, TRIM, st, Use::Living);
                            if let Some(p) = m.p.parts.last_mut().filter(|p| p.stuff == TRIM) {
                                p.tone = 1;
                            }
                        };
                        let (cols, rows) = (o.style & 7, o.style >> 3 & 7);
                        let top = o.style & build::TOP_LIGHT != 0;
                        // (under a light at the top the casements part only as high as its bar)
                        let cross = mid + o.half.y * 0.4;
                        for c in 1..cols {
                            let x = at - half + 2.0 * half * c as f32 / cols as f32;
                            bar(self, x - 0.02, x + 0.02, h.y0, if top { cross } else { h.y1 }, (-0.02, 0.02));
                        }
                        let levels: Vec<f32> = if top { vec![cross] } else { (1..rows).map(|r| h.y0 + (h.y1 - h.y0) * r as f32 / rows as f32).collect() };
                        for y in levels {
                            bar(self, at - half, at + half, y - 0.02, y + 0.02, (-0.021, 0.021));
                        }
                        bar(self, at - half - 0.06, at + half + 0.06, h.y0 - 0.03, h.y0 + 0.005, (-t - 0.04, t + 0.04));
                    }
                }
                self.wall(l, THICK, span, &holes, OUTER, st);
            }
        }
        self.steps_down(xd, -hz, i.deep, ground);
    }
    // steps down to the ground before the front door
    fn steps_down(&mut self, xd: f32, front: f32, deep: f32, ground: &dyn Fn(f32, f32) -> f32) {
        let wide = if self.i.trade != HOME { 1.2 } else { 0.75 };
        let mut z = front;
        self.part(Vec3::new(xd - wide, -deep, z - 0.55), Vec3::new(xd + wide, -0.03, z), STONE, 0, Use::Living);
        z -= 0.55;
        for k in 1..24 {
            let y = -0.03 - RISE * k as f32;
            if ground(xd, z - 0.14) > y || y < -deep {
                break;
            }
            self.part(Vec3::new(xd - wide, -deep, z - 0.30), Vec3::new(xd + wide, y, z), STONE, 0, Use::Living);
            // a rail at either side of a flight of more than two
            if ground(xd, z - 0.9) < y - RISE {
                for s in [-1.0f32, 1.0] {
                    let x = xd + s * (wide + 0.04);
                    self.part(Vec3::new(x - 0.025, -deep, z - 0.175), Vec3::new(x + 0.025, y + 0.9, z - 0.125), TRIM, 0, Use::Living);
                    self.part(Vec3::new(x - 0.03, y + 0.86, z - 0.30), Vec3::new(x + 0.03, y + 0.92, z), TRIM, 0, Use::Living);
                }
            }
            z -= 0.30;
        }
    }
    // a flight of stairs from (x, z) along +x or +z, `wide` to the side of it, with the hole over it and a rail round the hole
    fn stairs(&mut self, foot: Vec2, up: Vec2, side: Vec2, wide: f32, st: usize) -> (Vec2, Vec2) {
        let n = (self.i.high / RISE).ceil();
        let (rise, tread) = (self.i.high / n, 0.215);
        let y = st as f32 * self.i.high;
        let n = n as usize;
        for k in 0..n - 1 {
            let a = foot + up * (tread * k as f32);
            let b = foot + up * (tread * (n - 1) as f32) + side * wide;
            // every step goes down to the floor and on to the end, so nobody sees or falls through it
            let (lo, hi) = (a.min(foot + up * (tread * (k + 1) as f32) + side * wide), a.max(foot + up * (tread * (k + 1) as f32) + side * wide));
            let _ = b;
            self.part(Vec3::new(lo.x, y, lo.y), Vec3::new(hi.x, y + rise * (k + 1) as f32, hi.y), STAIR, st, Use::Living);
        }
        let run = tread * (n - 1) as f32;
        self.p.flights.push(Flight { foot: foot + side * wide * 0.5, up, run, storey: st as u8, back: 0.0 });
        let (a, b) = (foot, foot + up * run + side * wide);
        let (lo, hi) = (a.min(b), a.max(b));
        // nothing on it, before it or where it arrives
        let before = (foot - up * 0.85, foot + side * wide);
        self.dirty.push((st as u8, lo, hi));
        self.dirty.push((st as u8, before.0.min(before.1), before.0.max(before.1)));
        let after = (foot + up * run, foot + up * (run + 0.95) + side * wide);
        self.dirty.push((st as u8 + 1, lo, hi));
        self.dirty.push((st as u8 + 1, after.0.min(after.1), after.0.max(after.1)));
        // the rail upstairs: along the open side, and over the lowest step
        let top = y + self.i.high;
        for (a, b) in [(foot, foot + up * run), (foot, foot + side * wide)] {
            let (lo, hi) = (a.min(b) - 0.025, a.max(b) + 0.025);
            self.part(Vec3::new(lo.x, top + 0.86, lo.y), Vec3::new(hi.x, top + 0.92, hi.y), TRIM, st + 1, Use::Living);
            let k = ((a.distance(b)) / 0.32).ceil();
            for j in 0..=k as usize {
                let p = a.lerp(b, j as f32 / k);
                self.part(Vec3::new(p.x - 0.018, top, p.y - 0.018), Vec3::new(p.x + 0.018, top + 0.86, p.y + 0.018), TRIM, st + 1, Use::Living);
            }
        }
        (lo, hi)
    }
    // the floor of a storey, room by room, with a hole where stairs come up; over the last one lies the ceiling
    fn floors(&mut self, holes: &[(usize, Vec2, Vec2)]) {
        let i = *self.i;
        let (x, z) = (i.half.x - THICK, i.half.y - THICK);
        for st in 0..=i.storeys as usize {
            let y = st as f32 * i.high;
            let (lo, hi) = if st == 0 { (-i.deep, 0.0) } else if st == i.storeys as usize { (y, y + 0.10) } else { (y - SLAB, y) };
            let hole = holes.iter().find(|h| h.0 == st).map(|h| (h.1, h.2));
            let rooms: Vec<Room> = self.p.rooms.iter().filter(|r| r.storey as usize == st.min(i.storeys as usize - 1)).copied().collect();
            // rooms meet in the middle of the walls between them
            for r in &rooms {
                let grow = |v: f32, o: f32, out: f32| if (v - out).abs() < 0.02 { v } else { v + o };
                let (a, b) = (Vec2::new(grow(r.lo.x, -THIN * 0.5, -x), grow(r.lo.y, -THIN * 0.5, -z)), Vec2::new(grow(r.hi.x, THIN * 0.5, x), grow(r.hi.y, THIN * 0.5, z)));
                let mut l = vec![(a, b)];
                if let Some((h0, h1)) = hole {
                    let (h0, h1) = (h0.max(a), h1.min(b));
                    if h0.x < h1.x - 0.01 && h0.y < h1.y - 0.01 {
                        l = vec![(a, Vec2::new(b.x, h0.y)), (Vec2::new(a.x, h1.y), b), (Vec2::new(a.x, h0.y), Vec2::new(h0.x, h1.y)), (Vec2::new(h1.x, h0.y), Vec2::new(b.x, h1.y))];
                    }
                }
                for (a, b) in l {
                    self.part(Vec3::new(a.x, lo, a.y), Vec3::new(b.x, hi, b.y), BOARDS, st, r.what);
                }
            }
        }
    }

    // which plan a home of a new world has: the poorer often live in a kitchen as wide as the house, the better off where it is wide and deep
    // enough have a passage through from the front door
    fn which(&self) -> Shape {
        let i = self.i;
        let die = Dice(i.seed ^ 0x9e1d_3a57).next();
        let t = homely::tier(i.facts.wealth);
        if t >= homely::COMFORTABLE && self.fields(false).0 == 3 && i.half.y >= 2.95 && die < 0.75 {
            Shape::Passage
        } else if t <= homely::PLAIN && die < 0.75 {
            Shape::Across
        } else {
            Shape::Usual
        }
    }
    // ---- A passage from the front door to the back: two rooms on one side of it. On the other one deep room beside the stairs, or two more
    fn passage(&mut self) {
        let i = *self.i;
        let (x, z) = (i.half.x - THICK, i.half.y - THICK);
        let h = THIN * 0.5;
        let xd = self.door_x();
        let (xa, xb) = (xd - 0.95, xd + 0.95);
        let two = i.storeys > 1;
        // the side of the stairs and the deep room
        let s = if self.d.next() < 0.5 { 1.0f32 } else { -1.0 };
        let zs = self.beside(0.0, true);
        let mut holes = vec![];
        for st in 0..i.storeys as usize {
            let y = st as f32 * i.high;
            let up = (y, y + i.high - if st + 1 < i.storeys as usize { SLAB } else { 0.0 });
            let ground = st == 0;
            self.p.rooms.push(Room { lo: Vec2::new(xa + h, -z), hi: Vec2::new(xb - h, z), storey: st as u8, what: Use::Passage });
            for side in [-1.0f32, 1.0] {
                let wall = if side < 0.0 { xa } else { xb };
                let (x0, x1) = if side < 0.0 { (-x, xa - h) } else { (xb + h, x) };
                let l = Line { x: false, at: wall, from: -z, to: z };
                if two && side == s {
                    let what = if ground { Use::Living } else { Use::Bed };
                    self.p.rooms.push(Room { lo: Vec2::new(x0, -z), hi: Vec2::new(x1, z), storey: st as u8, what });
                    // (its door is before the lowest step)
                    let door = Self::lintel(self.gate(l, -z + 0.65, st, false, side), y);
                    self.wall(l, THIN, up, &[door], INNER, st);
                } else {
                    let (front, back) = match (ground, two, side == s) {
                        (true, true, false) => (Use::Study, Use::Kitchen),
                        (true, false, false) => (Use::Living, Use::Kitchen),
                        (false, _, _) => (Use::Bed, if side == s { Use::Bed } else { Use::Bath }),
                        _ => (Use::Bed, Use::Bed),
                    };
                    self.p.rooms.push(Room { lo: Vec2::new(x0, -z), hi: Vec2::new(x1, zs - h), storey: st as u8, what: front });
                    self.p.rooms.push(Room { lo: Vec2::new(x0, zs + h), hi: Vec2::new(x1, z), storey: st as u8, what: back });
                    let a = Self::lintel(self.gate(l, ((-z + zs) * 0.5).clamp(-z + 0.62, zs - 0.62), st, false, side), y);
                    let b = Self::lintel(self.gate(l, ((zs + z) * 0.5).clamp(zs + 0.62, z - 0.62), st, false, side), y);
                    self.wall(l, THIN, up, &[a, b], INNER, st);
                    self.wall(Line { x: true, at: zs, from: x0, to: x1 }, THIN, up, &[], INNER, st);
                }
            }
            if st + 1 < i.storeys as usize {
                let foot = if s > 0.0 { xb - h - 0.85 } else { xa + h + 0.85 };
                let (a, b) = self.stairs(Vec2::new(foot, -z + 1.35), Vec2::Y, Vec2::X * s, 0.85, st);
                holes.push((st + 1, a, b));
            }
        }
        self.floors(&holes);
    }
    // ---- Homes, inns, shops: a large room and a kitchen to the front, two or three rooms to the back. Upstairs stand the same walls.
    // across: a kitchen as wide as the house, to live in, and nothing beside it
    fn home(&mut self, across: bool) {
        let i = *self.i;
        let (x, z) = (i.half.x - THICK, i.half.y - THICK);
        let xd = self.door_x();
        let two = i.storeys > 1;
        // the kitchen lies on the side where the door leaves more room
        let left = if xd.abs() < 0.3 { self.d.next() < 0.5 } else { xd > 0.0 };
        let s = if left { 1.0 } else { -1.0 }; // everything is laid out with the kitchen to the left, and turned round if it is not
        let wide = self.d.of(2.5, 3.1).min(2.0 * x - 5.7).max(2.2);
        // (across: as if the wall beside the kitchen stood in the wall of the house)
        let xs = if across { -x - THIN * 0.5 } else { self.beside(s * (-x + wide), false) * s };
        let part = self.d.of(0.54, 0.60);
        let zs = self.beside(-z + 2.0 * z * part, true);
        let run = ((i.high / RISE).ceil() - 1.0) * 0.215;
        // where the rooms at the back are parted, and where one goes into them
        let foot = xs + 1.45;
        let (cuts, doors): (Vec<f32>, Vec<f32>) = if two {
            let b = self.beside(s * (foot + run * 0.5), false) * s;
            (vec![b], vec![xs + 0.66, (foot + run + 0.62).min(x - 0.6)])
        } else {
            let a = self.beside(s * (xs + if across { 2.3 } else { 1.35 }), false) * s;
            // (a window may have pushed it before the door)
            let a = if a < xs + 1.22 { (self.beside(s * (xs + 1.9), false) * s).max(xs + 1.22) } else { a };
            let b = self.beside(s * (a + 2.0), false) * s;
            let b = if b - a < 1.6 { a + 1.6 } else { b };
            if x - b < 2.1 { (vec![a.max(xs + 1.25)], vec![xs + 0.66, (a.max(xs + 1.25) + 0.75).min(x - 0.6)]) } else { (vec![a, b], vec![xs + 0.66, (a + b) * 0.5, b + 0.8]) }
        };
        let (front, kitchen, back, above, bath) = match i.trade as usize {
            t if i.trade == HOME => { let _ = t; (Use::Living, Use::Kitchen, [Use::Bed, Use::Bath, Use::Bed], Use::Landing, Use::Bath) }
            t => {
                use worldsim::people::trades::*;
                match t {
                    INN => (Use::Bar, Use::Kitchen, [Use::Store, Use::Store, Use::Store], Use::Landing, Use::Bed),
                    SHOP | BAKER | CHEMIST => (Use::Shop, if t == BAKER { Use::Kitchen } else { Use::Store }, [Use::Store, Use::Store, Use::Office], Use::Landing, Use::Kitchen),
                    DOCTOR | HOSPITAL => (Use::Living, Use::Office, [Use::Ward, Use::Store, Use::Ward], Use::Landing, Use::Bath),
                    TEACHER => (Use::School, Use::Store, [Use::Office, Use::Store, Use::School], Use::Landing, Use::Study),
                    HALL | OFFICE => (Use::Office, Use::Store, [Use::Office, Use::Store, Use::Office], Use::Office, Use::Office),
                    _ => (Use::Work, Use::Store, [Use::Store, Use::Store, Use::Office], Use::Work, Use::Store),
                }
            }
        };
        let (front, above) = if across { (Use::Kitchen, Use::Landing) } else { (front, above) };
        // (keeping clear of the doors may have pushed one back into a window: then it goes just past the frame, on either side)
        let cuts: Vec<f32> = cuts.iter().map(|c| self.off_window(*c, xs + 1.19, x - 1.4)).collect();
        let mut holes = vec![];
        for st in 0..i.storeys as usize {
            let flip = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
            let mut room = |a: (f32, f32), z0: f32, z1: f32, what: Use| self.p.rooms.push(Room { lo: Vec2::new(a.0, z0), hi: Vec2::new(a.1, z1), storey: st as u8, what });
            let h = THIN * 0.5;
            room(flip(xs + h, x), -z, zs - h, if st == 0 { front } else { above });
            if !across {
                room(flip(-x, xs - h), -z, zs - h, if st == 0 { kitchen } else { bath });
            }
            let mut at = -x;
            let n = cuts.len();
            for k in 0..=n {
                let end = if k < n { cuts[k] - h } else { x };
                let what = if st == 0 && (two || i.trade != HOME) { back[if n == 1 { k * 2 } else { k }] } else if i.trade == HOME && n == 2 { back[k] } else { Use::Bed };
                room(flip(at, end), zs + h, z, what);
                at = end + THIN;
            }
            let y = st as f32 * i.high;
            let up = (y, y + i.high - if st + 1 < i.storeys as usize { SLAB } else { 0.0 });
            // the wall across the house
            let l = Line { x: true, at: zs, from: -x, to: x };
            let hl: Vec<Hole> = doors.iter().map(|d| Self::lintel(self.gate(l, s * d, st, false, 1.0), y)).collect();
            self.wall(l, THIN, up, &hl, INNER, st);
            // the one beside the kitchen
            if !across {
                let l = Line { x: false, at: s * xs, from: -z, to: zs - h };
                let at = (-z + 1.0 + (zs - 1.0)) * 0.5 - 0.25;
                let h1 = Self::lintel(self.gate(l, at.clamp(-z + 0.62, zs - 0.75), st, false, -s), y);
                self.wall(l, THIN, up, &[h1], INNER, st);
            }
            for c in &cuts {
                self.wall(Line { x: false, at: s * c, from: zs + h, to: z }, THIN, up, &[], INNER, st);
            }
            if st + 1 < i.storeys as usize {
                let (a, b) = self.stairs(Vec2::new(s * foot, zs - h - 0.95), Vec2::X * s, Vec2::Y, 0.95, st);
                holes.push((st + 1, a, b));
            }
        }
        self.floors(&holes);
    }
    // ---- One large room: barns, workshops, garages. In the larger ones an office in a corner
    fn hall(&mut self) {
        let i = *self.i;
        let (x, z) = (i.half.x - THICK, i.half.y - THICK);
        use worldsim::people::trades::*;
        let what = match i.trade as usize { FARM | HERDS | BOATS | WOODS => Use::Barn, _ => Use::Work };
        let h = THIN * 0.5;
        let mut holes = vec![];
        for st in 0..i.storeys as usize {
            let y = st as f32 * i.high;
            let up = (y, y + i.high - if st + 1 < i.storeys as usize { SLAB } else { 0.0 });
            let s = if i.key & 1 == 0 { 1.0 } else { -1.0 };
            if x > 6.0 && z > 4.2 {
                let xs = self.beside(s * (x - 3.4), false) * s;
                let zs = self.beside(z - 3.2, true).max(-z + 2.6);
                let flip = |a: f32, b: f32| if s > 0.0 { (a, b) } else { (-b, -a) };
                let mut room = |a: (f32, f32), z0: f32, z1: f32, w: Use| self.p.rooms.push(Room { lo: Vec2::new(a.0, z0), hi: Vec2::new(a.1, z1), storey: st as u8, what: w });
                room(flip(-x, xs - h), -z, z, what);
                room(flip(xs + h, x), zs + h, z, Use::Office);
                room(flip(xs + h, x), -z, zs - h, Use::Store);
                let l = Line { x: false, at: s * xs, from: -z, to: z };
                let g = [Self::lintel(self.gate(l, (zs + z) * 0.5, st, false, s), y), Self::lintel(self.gate(l, (zs - z) * 0.5, st, false, s), y)];
                self.wall(l, THIN, up, &g, INNER, st);
                let (a, b) = flip(xs + h, x);
                self.wall(Line { x: true, at: zs, from: a, to: b }, THIN, up, &[], INNER, st);
            } else {
                self.p.rooms.push(Room { lo: Vec2::new(-x, -z), hi: Vec2::new(x, z), storey: st as u8, what });
            }
            if st + 1 < i.storeys as usize {
                let run = ((i.high / RISE).ceil() - 1.0) * 0.215;
                let (a, b) = self.stairs(Vec2::new(s * (-x + 1.2), z - 1.1), Vec2::X * s, Vec2::Y, 1.1, st);
                holes.push((st + 1, a, b));
                let _ = run;
            }
            // posts that carry what is above
            let n = (x / 2.8).floor() as i32;
            if z > 4.8 {
                for k in -n..=n {
                    let px = k as f32 * 2.0 * x / (2 * n + 1) as f32;
                    if px * s < x - 3.9 && (px - self.door_x()).abs() > 1.3 {
                        self.part(Vec3::new(px - 0.11, y, -0.11), Vec3::new(px + 0.11, up.1, 0.11), POST, st, what);
                        self.p.solid.push((Vec3::new(px - 0.11, y, -0.11), Vec3::new(px + 0.11, up.1, 0.11)));
                        // (no furniture through it)
                        self.dirty.push((st as u8, Vec2::new(px - 0.11, -0.11), Vec2::new(px + 0.11, 0.11)));
                    }
                }
            }
        }
        self.floors(&holes);
    }
    // ---- A passage through the middle with rooms on both sides: hospitals, schools, offices, town halls
    fn rows(&mut self) {
        let i = *self.i;
        let (x, z) = (i.half.x - THICK, i.half.y - THICK);
        use worldsim::people::trades::*;
        let (n, w) = self.fields(false);
        let mid = n / 2; // the field of the door
        let h = THIN * 0.5;
        // the windows at its two ends lie beside its middle when a side has an even number of them: then it is narrow enough to pass between them
        let (ns, ws) = self.fields(true);
        let half = if ns % 2 == 0 { (ws * 0.5 - 0.50 - THIN).min(0.95) } else { 0.95 };
        let zc = 0.0;
        let kinds: &[Use] = match i.trade as usize {
            HOSPITAL | DOCTOR => &[Use::Ward, Use::Ward, Use::Ward, Use::Office, Use::Store, Use::Bath],
            TEACHER => &[Use::School, Use::School, Use::School, Use::Office, Use::Store],
            HALL => &[Use::Office, Use::Office, Use::School, Use::Store, Use::Bath],
            _ => &[Use::Office, Use::Office, Use::Office, Use::Store, Use::Bath],
        };
        let edge = |k: usize| k as f32 * w - i.half.x;
        let mut holes = vec![];
        for st in 0..i.storeys as usize {
            let y = st as f32 * i.high;
            let up = (y, y + i.high - if st + 1 < i.storeys as usize { SLAB } else { 0.0 });
            self.p.rooms.push(Room { lo: Vec2::new(-x, zc - half), hi: Vec2::new(x, zc + half), storey: st as u8, what: Use::Passage });
            for f in [-1.0f32, 1.0] {
                // the field of the door is open to the passage below, and so is that of the stairs everywhere
                let open = if f < 0.0 && st == 0 || f > 0.0 && i.storeys > 1 { Some(mid) } else { None };
                let (z0, z1) = if f < 0.0 { (-z, zc - half) } else { (zc + half, z) };
                // rooms of one or two fields
                let mut spans: Vec<(usize, usize)> = vec![];
                for (a, b) in if let Some(o) = open { vec![(0, o), (o + 1, n)] } else { vec![(0, n)] } {
                    let mut k = a;
                    while k < b {
                        let long = if b - k == 1 || b - k == 3 && self.d.next() < 0.5 || self.d.next() < 0.25 { 1 } else { 2 };
                        spans.push((k, k + long));
                        k += long;
                    }
                }
                let line = zc + f * (half + h);
                let mut doors = vec![];
                let l = Line { x: true, at: line, from: -x, to: x };
                for (a, b) in &spans {
                    let (x0, x1) = ((edge(*a) + h).max(-x), (edge(*b) - h).min(x));
                    let what = self.d.one(kinds);
                    self.p.rooms.push(Room { lo: Vec2::new(x0, if f < 0.0 { z0 } else { z0 + THIN }), hi: Vec2::new(x1, if f < 0.0 { z1 - THIN } else { z1 }), storey: st as u8, what });
                    let at = if self.d.next() < 0.5 { x0 + 0.75 } else { x1 - 0.75 };
                    doors.push(Self::lintel(self.gate(l, at, st, false, f), y));
                    // the wall to the next one
                    if *b < n {
                        self.wall(Line { x: false, at: edge(*b), from: if f < 0.0 { z0 } else { z0 + THIN }, to: if f < 0.0 { z1 - THIN } else { z1 } }, THIN, up, &[], INNER, st);
                    }
                }
                if let Some(o) = open {
                    if o > 0 && !spans.iter().any(|s| s.1 == o) {
                        self.wall(Line { x: false, at: edge(o), from: z0, to: z1 }, THIN, up, &[], INNER, st);
                    }
                    let (x0, x1) = (edge(o) + h, edge(o + 1) - h);
                    self.p.rooms.push(Room { lo: Vec2::new(x0, z0), hi: Vec2::new(x1, z1), storey: st as u8, what: Use::Passage });
                    if o + 1 < n {
                        self.wall(Line { x: false, at: edge(o + 1), from: z0, to: z1 }, THIN, up, &[], INNER, st);
                    }
                    // no wall towards the passage there, and nothing in the way
                    self.dirty.push((st as u8, Vec2::new(x0, zc - half), Vec2::new(x1, zc + half)));
                    doors.push(Hole { at: (x0 + x1) * 0.5, half: (x1 - x0) * 0.5, y0: y, y1: up.1 });
                }
                self.wall(l, THIN, up, &doors, INNER, st);
            }
            if st + 1 < i.storeys as usize {
                let x0 = edge(mid) + h;
                let (a, b) = self.stairs(Vec2::new(x0 + 1.1, zc + half + 0.35), Vec2::Y, -Vec2::X, 1.1, st);
                holes.push((st + 1, a, b));
            }
        }
        self.floors(&holes);
    }

    // ---------------------------------------------------------------- furniture
    // What this house has where another would have that: the same, or what one had before it or has now. The rich get what is new sooner
    fn has<'n>(&self, name: &'n str) -> Option<&'n str> {
        let one = worldsim::grid::hash(self.i.seed ^ name.bytes().fold(0x7143, |h, b| worldsim::grid::hash(h ^ b as u32)));
        crate::times::of(name, self.year, ((one >> 8) as f32 / 16777216.0 * (1.3 - 0.6 * self.i.facts.wealth)).min(0.999))
    }
    fn free(&self, st: u8, lo: Vec2, hi: Vec2) -> bool {
        !self.dirty.iter().any(|d| d.0 == st && lo.x < d.2.x - 0.005 && hi.x > d.1.x + 0.005 && lo.y < d.2.y - 0.005 && hi.y > d.1.y + 0.005)
    }
    // whether somebody still gets from every door and staircase of a room to the others, past what stands there
    fn passable(&self, room: usize) -> bool {
        const S: f32 = 0.13;
        const FAT: f32 = 0.25;
        let r = self.p.rooms[room];
        let y = r.storey as f32 * self.i.high;
        let mid = (r.lo + r.hi) * 0.5;
        let near = |p: Vec2| p.cmpge(r.lo - 0.3).all() && p.cmple(r.hi + 0.3).all();
        let mut ends: Vec<Vec2> = self.p.gates.iter().filter(|g| g.storey == r.storey && near(g.mid())).map(|g| { let m = g.mid(); m + g.away * 0.45 * (mid - m).dot(g.away).signum() }).collect();
        ends.extend(self.spots.iter().filter(|s| s.0 == room).map(|s| s.1));
        for f in &self.p.flights {
            let (a, b) = (f.foot - f.up * 0.4, if f.back > 0.0 { f.end() } else { f.foot + f.up * (f.run + 0.4) });
            ends.extend([(f.storey, a), (f.storey + 1, b)].iter().filter(|e| e.0 == r.storey && near(e.1)).map(|e| e.1));
        }
        // (behind the one door of a store room of the city there is to be floor to stand on as well)
        if ends.is_empty() || ends.len() < 2 && self.panes.is_none() {
            return true;
        }
        let (w, h) = (((r.hi.x - r.lo.x) / S) as usize + 1, ((r.hi.y - r.lo.y) / S) as usize + 1);
        let mut open = vec![true; w * h];
        // (nobody walks with a shoulder in the wall. In the houses of the villages this was never asked, and those stay as people know them)
        if self.panes.is_some() {
            for (k, o) in open.iter_mut().enumerate() {
                let q = r.lo + Vec2::new((k % w) as f32, (k / w) as f32) * S;
                *o = (q - r.lo).min(r.hi - q).min_element() > FAT - S * 0.5;
            }
        }
        let steps = self.p.parts.iter().filter(|p| p.stuff == STAIR || p.stuff == POST || p.stuff == TRIM && p.storey == r.storey).map(|p| (p.lo, p.hi));
        for (lo, hi) in steps.chain(self.p.solid.iter().copied()).filter(|b| b.1.y > y + 0.35 && b.0.y < y + 1.7) {
            let c = |v: f32, o: f32, n: usize| (((v - o) / S).max(0.0) as usize).min(n);
            for j in c(lo.z - FAT, r.lo.y, h)..c(hi.z + FAT + S, r.lo.y, h) {
                for i in c(lo.x - FAT, r.lo.x, w)..c(hi.x + FAT + S, r.lo.x, w) {
                    let q = r.lo + Vec2::new(i as f32, j as f32) * S;
                    if q.distance_squared(q.clamp(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z))) < FAT * FAT {
                        open[j * w + i] = false;
                    }
                }
            }
        }
        let cell = |p: Vec2| { let q = ((p - r.lo) / S).round(); (q.x.clamp(0.0, w as f32 - 1.0) as usize, q.y.clamp(0.0, h as f32 - 1.0) as usize) };
        let mut todo = vec![cell(ends[0])];
        let mut got = 0;
        while let Some((i, j)) = todo.pop() {
            if std::mem::take(&mut open[j * w + i]) {
                got += 1;
                if i > 0 { todo.push((i - 1, j)) }
                if i + 1 < w { todo.push((i + 1, j)) }
                if j > 0 { todo.push((i, j - 1)) }
                if j + 1 < h { todo.push((i, j + 1)) }
            }
        }
        // (what was reached is closed now)
        (ends.len() > 1 || got * 3 > w * h) && !ends.iter().any(|e| { let c = cell(*e); open[c.1 * w + c.0] })
    }
    // takes back everything that was put up since there were `n` pieces, when it closes a way
    fn or_not(&mut self, was: (usize, usize, usize), room: usize) -> bool {
        let good = self.passable(room);
        if !good {
            self.p.puts.truncate(was.0);
            self.p.solid.truncate(was.1);
            self.dirty.truncate(was.2);
        }
        good
    }
    fn marks(&self) -> (usize, usize, usize) {
        (self.p.puts.len(), self.p.solid.len(), self.dirty.len())
    }
    fn stand(&mut self, what: usize, at: Vec2, turn: u8, room: usize) {
        let t = &crate::things::all()[what];
        let r = self.p.rooms[room];
        let y = r.storey as f32 * self.i.high;
        let h = half_of(t.size, turn);
        self.p.puts.push(Put { what: what as u16, at: Vec3::new(at.x, y, at.y), turn, storey: r.storey, room: room as u8 });
        self.dirty.push((r.storey, at - h, at + h));
        if t.solid {
            self.p.solid.push((Vec3::new(at.x - h.x, y, at.y - h.y), Vec3::new(at.x + h.x, y + t.size.y.min(2.0), at.y + h.y)));
        }
    }
    // with its back to a wall, where there is room for it. before: how much floor it needs in front
    fn against(&mut self, name: &str, room: usize, before: f32) -> Option<(Vec2, u8)> {
        let name = self.has(name)?;
        if name == "hearth" {
            let at = self.hearth(room)?;
            self.p.hearths.push((self.p.rooms[room].storey, room as u8, at.0, at.1));
            return Some(at);
        }
        let what = crate::things::find(name)?;
        let size = crate::things::all()[what].size;
        let r = self.p.rooms[room];
        let mut best: Option<(f32, Vec2, u8)> = None;
        for turn in 0..4u8 {
            let h = half_of(size, turn);
            let look = way_of(turn);
            let side = Vec2::new(look.y.abs(), look.x.abs());
            // the middle, with the back 2 cm off the wall behind it
            let base = if look.x + look.y > 0.0 { r.lo } else { r.hi } + look * (h.dot(look.abs()) + 0.02);
            let (a, b) = ((r.lo + h + 0.03).dot(side), (r.hi - h - 0.03).dot(side));
            if a > b {
                continue;
            }
            let n = ((b - a) / 0.12).ceil().max(1.0) as i32;
            for k in 0..=n {
                let s = a + (b - a) * k as f32 / n as f32;
                let at = base * look.abs() + side * s;
                let (lo, hi) = (at - h, at + h);
                let front = (at + look * (h.dot(look.abs()) + before * 0.5), look.abs() * before * 0.5 + side * h.dot(side));
                if !self.free(r.storey, lo, hi) || before > 0.0 && !self.free(r.storey, front.0 - front.1, front.0 + front.1) || self.shades(&r, lo, hi, size.y, turn) {
                    continue;
                }
                // corners first, else anywhere
                let near = (s - a).min(b - s);
                let score = near * 0.5 + self.d.next() * 1.6 + if near < 0.05 { -0.5 } else { 0.0 };
                if best.is_none_or(|b| score < b.0) {
                    best = Some((score, at, turn));
                }
            }
        }
        let (_, at, turn) = best?;
        let was = self.marks();
        self.stand(what, at, turn, room);
        if !self.or_not(was, room) {
            return None;
        }
        if before > 0.0 {
            let look = way_of(turn);
            let h = half_of(size, turn);
            let c = at + look * (h.dot(look.abs()) + before * 0.5);
            let e = look.abs() * before * 0.5 + Vec2::new(look.y.abs(), look.x.abs()) * h;
            self.dirty.push((r.storey, c - e, c + e));
        }
        Some((at, turn))
    }
    // on a wall, over what stands there and not over a door or a window
    fn hang(&mut self, name: &str, room: usize) {
        let Some(what) = self.has(name).and_then(crate::things::find) else { return };
        let t = &crate::things::all()[what];
        let r = self.p.rooms[room];
        let floor = r.storey as f32 * self.i.high;
        for _ in 0..24 {
            let turn = (self.d.next() * 4.0) as u8 & 3;
            let h = half_of(t.size, turn);
            let look = way_of(turn);
            let side = Vec2::new(look.y.abs(), look.x.abs());
            let base = if look.x + look.y > 0.0 { r.lo } else { r.hi } + look * (h.dot(look.abs()) + 0.005);
            let (a, b) = ((r.lo + h + 0.15).dot(side), (r.hi - h - 0.15).dot(side));
            if a > b {
                continue;
            }
            let at = base * look.abs() + side * self.d.of(a, b);
            let (lo, hi) = (at - h, at + h);
            let over = |d: &(u8, Vec2, Vec2)| d.0 == r.storey && lo.x < d.2.x && hi.x > d.1.x && lo.y < d.2.y && hi.y > d.1.y;
            let tall = |p: &Put| { let m = &crate::things::all()[p.what as usize]; let k = half_of(m.size, p.turn); let c = Vec2::new(p.at.x, p.at.z); p.at.y - floor + m.size.y > t.high - 0.04 && over(&(p.storey, c - k, c + k)) };
            if self.dirty[..self.ways].iter().any(over) || self.p.puts.iter().any(tall) || self.shades(&r, lo, hi, 9.0, turn) {
                continue;
            }
            self.p.puts.push(Put { what: what as u16, at: Vec3::new(at.x, floor + t.high, at.y), turn, storey: r.storey, room: room as u8 });
            return;
        }
    }
    // the desks of a class, one behind the other, all to the same side
    fn class(&mut self, name: &str, room: usize) -> usize {
        let Some(what) = self.has(name).filter(|n| *n == name).and_then(crate::things::find) else { return 0 };
        let r = self.p.rooms[room];
        let turn = if r.hi.x - r.lo.x > r.hi.y - r.lo.y { 1 } else { 0 };
        let h = half_of(crate::things::all()[what].size, turn);
        let step = h * 2.0 + if turn == 1 { Vec2::new(0.25, 0.55) } else { Vec2::new(0.55, 0.25) };
        let (a, b) = (r.lo + h + 0.5, r.hi - h - 0.5);
        let n = ((b - a) / step).floor();
        if n.min_element() < 0.0 {
            return 0;
        }
        let from = (a + b - n * step) * 0.5;
        let mut l = 0;
        for j in 0..=n.y as i32 {
            for i in 0..=n.x as i32 {
                let at = from + step * Vec2::new(i as f32, j as f32);
                if self.free(r.storey, at - h, at + h) {
                    let was = self.marks();
                    self.stand(what, at, turn, room);
                    l += self.or_not(was, room) as usize;
                }
            }
        }
        l
    }
    // something tall before a window
    fn shades(&self, r: &Room, lo: Vec2, hi: Vec2, tall: f32, turn: u8) -> bool {
        if tall < self.i.high * 0.355 {
            return false;
        }
        let look = way_of(turn);
        // the wall behind it, as homes.wgsl counts the sides
        let (f, side, wall) = if look.y > 0.5 { (0, false, r.lo.y) } else if look.y < -0.5 { (1, false, r.hi.y) } else if look.x < -0.5 { (2, true, r.hi.x) } else { (3, true, r.lo.x) };
        let out = if side { self.i.half.x } else { self.i.half.y } - THICK;
        if wall.abs() < out - 0.05 {
            return false;
        }
        let (n, w) = self.fields(side);
        let half = if side { self.i.half.y } else { self.i.half.x };
        let (a, b) = if side { (lo.y, hi.y) } else { (lo.x, hi.x) };
        if let Some(l) = &self.panes {
            let floor = r.storey as f32 * self.i.high;
            return l.iter().any(|o| (o.face as u32, o.storey) == (f, r.storey) && a < o.at + o.half.x + 0.03 && b > o.at - o.half.x - 0.03 && floor + tall > o.y - o.half.y + 0.05);
        }
        (0..n).any(|k| { let c = (k as f32 + 0.5) * w - half; a < c + 0.50 && b > c - 0.50 && window(self.i.key, f, k as u32, r.storey as u32) })
    }
    // a table somewhere in the open with chairs round it
    fn table(&mut self, name: &str, seat: &str, seats: usize, room: usize) -> bool {
        let (Some(what), chair) = (self.has(name).and_then(crate::things::find), crate::things::find(seat)) else { return false };
        let size = crate::things::all()[what].size;
        let r = self.p.rooms[room];
        let deep = chair.map_or(0.0, |c| crate::things::all()[c].size.z);
        let mut best: Option<(f32, Vec2, u8)> = None;
        let mid = (r.lo + r.hi) * 0.5;
        for turn in 0..2u8 {
            let h = half_of(size, turn);
            // room for the chairs and to walk round it
            let need = h + if seats == 0 { Vec2::splat(0.3) } else if turn == 0 { Vec2::new(0.35, deep * 0.6 + 0.35) } else { Vec2::new(deep * 0.6 + 0.35, 0.35) };
            for _ in 0..60 {
                let at = Vec2::new(self.d.of(r.lo.x + need.x, r.hi.x - need.x), self.d.of(r.lo.y + need.y, r.hi.y - need.y));
                if r.lo.x + need.x > r.hi.x - need.x || r.lo.y + need.y > r.hi.y - need.y {
                    break;
                }
                if self.free(r.storey, at - need, at + need) {
                    let score = at.distance(mid);
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, at, turn));
                    }
                }
            }
        }
        let Some((_, at, turn)) = best else { return false };
        let was = self.marks();
        self.stand(what, at, turn, room);
        let h = half_of(size, turn);
        if let Some(c) = chair {
            let (long, out) = if turn == 0 { (Vec2::X, Vec2::Y) } else { (Vec2::Y, Vec2::X) };
            let l = h.dot(long);
            let places: &[(f32, f32)] = match seats { 0 => &[], 1 => &[(0.0, 1.0)], 2 => &[(0.0, 1.0), (0.0, -1.0)], 3 => &[(-0.5, 1.0), (0.5, 1.0), (0.0, -1.0)], _ => &[(-0.5, 1.0), (0.5, 1.0), (-0.5, -1.0), (0.5, -1.0)] };
            for (u, s) in places {
                let p = at + long * (u * l) + out * (s * (h.dot(out) + deep * 0.22));
                // looks at the table
                let look = -out * *s;
                let t = (0..4u8).find(|t| way_of(*t).dot(look) > 0.9).unwrap();
                self.stand(c, p, t, room);
            }
        }
        self.or_not(was, room)
    }
    // Where somebody sells: a counter as long as there is room for, shelves on the wall behind it, as much floor between as one needs to stand there, and a way in at one end.
    // Best with its back to the wall across from the door, so that customers come in on its other side
    fn selling(&mut self, room: usize) -> bool {
        const STAND: f32 = 0.85; // for whoever sells
        const BEFORE: f32 = 1.2; // for customers
        const WAY: f32 = 0.75; // in, beside it
        let of = |m: &Self, name: &str| m.has(name).and_then(crate::things::find);
        let (Some(counter), Some(shelf)) = (of(self, "counter"), of(self, "shelf")) else { return false };
        let (c, s) = (crate::things::all()[counter].size, crate::things::all()[shelf].size);
        let r = self.p.rooms[room];
        let mid = (r.lo + r.hi) * 0.5;
        let door = self.p.gates.iter().find(|g| g.outer && g.storey == r.storey).map_or(Vec2::ZERO, |g| (g.mid() - mid).normalize_or_zero());
        let mut places: Vec<(f32, usize, u8, f32, bool)> = vec![];
        // (a place `u` from that wall and `v` along it)
        let at = |turn: u8, u: f32, v: f32| {
            let look = way_of(turn);
            let (from, sign) = if look.x + look.y > 0.0 { (r.lo, 1.0) } else { (r.hi, -1.0) };
            look.abs() * (from.dot(look.abs()) + sign * u) + Vec2::new(look.y.abs(), look.x.abs()) * v
        };
        for turn in 0..4u8 {
            let side = Vec2::new(way_of(turn).y.abs(), way_of(turn).x.abs());
            let (a, b) = (r.lo.dot(side) + 0.03, r.hi.dot(side) - 0.03);
            for n in 1..=4usize {
                let long = n as f32 * c.x + WAY;
                for k in 0..=8 {
                    let v = a + (b - a - long) * k as f32 / 8.0;
                    let (p, q, w) = (at(turn, 0.02, v), at(turn, s.z + STAND + c.z + BEFORE, v + long), at(turn, s.z, v + long));
                    if long > b - a || !self.free(r.storey, p.min(q), p.max(q)) || self.shades(&r, p.min(w), p.max(w), s.y, turn) {
                        continue;
                    }
                    let score = n as f32 * 0.5 + way_of(turn).dot(door) * 1.2 + self.d.next() * 0.3;
                    places.push((score, n, turn, v, k < 4));
                }
            }
        }
        places.sort_by(|a, b| b.0.total_cmp(&a.0));
        // (the way in is on the side where the room goes on)
        for (_, n, turn, v, high) in places.into_iter().take(12) {
            let was = self.marks();
            let (long, deep) = (n as f32 * c.x + WAY, s.z + STAND + c.z * 0.5);
            let first = v + if high { 0.0 } else { WAY };
            for k in 0..n {
                self.stand(counter, at(turn, deep, first + (k as f32 + 0.5) * c.x), turn + 2 & 3, room);
            }
            let many = (long / s.x) as usize;
            for k in 0..many {
                self.stand(shelf, at(turn, s.z * 0.5 + 0.02, v + long * 0.5 + (k as f32 + 0.5 - many as f32 * 0.5) * s.x), turn, room);
            }
            // from now on one gets to both sides of it, whatever else comes into the room
            let spots = self.spots.len();
            let mid = first + n as f32 * c.x * 0.5;
            self.spots.extend([deep + c.z * 0.5 + 0.35, s.z + STAND * 0.5 + 0.02].map(|u| (room, at(turn, u, mid))));
            if self.or_not(was, room) {
                let (p, q) = (at(turn, 0.0, v), at(turn, deep + c.z * 0.5 + BEFORE, v + long));
                self.dirty.push((r.storey, p.min(q), p.max(q)));
                return true;
            }
            self.spots.truncate(spots);
        }
        false
    }
    // racks in rows, two and two back to back, that customers go round
    fn racks(&mut self, room: usize, many: usize) {
        const AISLE: f32 = 1.1;
        let Some(what) = self.has("shop_shelf").and_then(crate::things::find) else { return };
        let size = crate::things::all()[what].size;
        let r = self.p.rooms[room];
        // (across the longer side)
        let turn = if r.hi.x - r.lo.x > r.hi.y - r.lo.y { 1u8 } else { 0 };
        let (look, h) = (way_of(turn), half_of(size, turn));
        let (over, side) = (look.abs(), Vec2::new(look.y.abs(), look.x.abs()));
        let pair = h * side + h * over * 2.0;
        let step = pair * 2.0 + over * AISLE;
        let mid = (r.lo + r.hi) * 0.5;
        let n = ((r.hi - r.lo) / step).ceil() * 0.5 + 1.0;
        let mut places: Vec<Vec2> = (-n.x as i32..=n.x as i32).flat_map(|i| (-n.y as i32..=n.y as i32).map(move |j| Vec2::new(i as f32, j as f32))).map(|k| mid + k * step).collect();
        places.sort_by(|a, b| (*a - mid).length().total_cmp(&(*b - mid).length()));
        let mut left = many;
        for at in places {
            let room_for = pair + over * AISLE * 0.5 + side * 0.02;
            let inside = (at - pair - AISLE).cmpge(r.lo).all() && (at + pair + AISLE).cmple(r.hi).all();
            if left == 0 || !inside || !self.free(r.storey, at - room_for, at + room_for) {
                continue;
            }
            let was = self.marks();
            for (t, s) in [(turn, 1.0), (turn + 2 & 3, -1.0)] {
                self.stand(what, at + look * (s * h.dot(over)), t, room);
            }
            if self.or_not(was, room) {
                left -= 1;
            }
        }
    }
    // on the bare floor, under whatever stands there
    fn rug(&mut self, room: usize) {
        let Some(what) = self.has("rug").and_then(crate::things::find) else { return };
        let r = self.p.rooms[room];
        let size = r.hi - r.lo;
        let turn = (size.y > size.x) as u8;
        let h = half_of(crate::things::all()[what].size, turn);
        let at = (r.lo + r.hi) * 0.5 + (size * 0.5 - h - 0.3).max(Vec2::ZERO) * Vec2::new(self.d.of(-0.6, 0.6), self.d.of(-0.6, 0.6));
        let stairs = self.p.parts.iter().any(|p| p.stuff == STAIR && p.storey == r.storey && at.x - h.x < p.hi.x && at.x + h.x > p.lo.x && at.y - h.y < p.hi.z && at.y + h.y > p.lo.z);
        let hole = r.storey > 0 && self.p.flights.iter().any(|f| f.storey + 1 == r.storey);
        if h.cmplt(size * 0.5 - 0.1).all() && !stairs && !hole {
            self.p.puts.push(Put { what: what as u16, at: Vec3::new(at.x, r.storey as f32 * self.i.high, at.y), turn, storey: r.storey, room: room as u8 });
        }
    }
    fn furnish(&mut self) {
        use worldsim::people::trades::{FARM, HERDS, SMITH};
        self.ways = self.dirty.len();
        for room in 0..self.p.rooms.len() {
            let r = self.p.rooms[room];
            let size = r.hi - r.lo;
            let area = size.x * size.y;
            let more = |a: f32| (area / a) as usize;
            match r.what {
                // one room for everything: the stove, the bed, the table, what one has in a chest
                Use::Kitchen if self.ones.contains(&room) => {
                    self.against("stove", room, 0.6);
                    if self.i.facts.home.heads < 2 || area < 11.0 || self.against("bed_double", room, 0.3).is_none() {
                        self.against("bed_single", room, 0.3);
                    }
                    self.table("table", "chair", 2, room);
                    self.against("chest", room, 0.3);
                    self.against(if area > 13.0 { "cupboard" } else { "shelf" }, room, 0.4);
                    self.against("washstand", room, 0.4);
                    self.against("bucket", room, 0.0);
                    self.against("broom", room, 0.0);
                }
                Use::Kitchen => {
                    self.against("stove", room, 0.6);
                    self.against("sink", room, 0.5);
                    self.against("kitchen_counter", room, 0.5);
                    self.against("cupboard", room, 0.5);
                    // (how many have one follows from the year, where there is one)
                    if self.d.next() < 0.55 || self.year != crate::times::ANY {
                        self.against("fridge", room, 0.6);
                    }
                    // (a kitchen one lives in, with a table for all: only a plan of a new world has one so large)
                    let lived_in = area > 18.0;
                    if area > 9.0 {
                        self.table("table", "chair", if lived_in { 4 } else { 2 }, room);
                    }
                    self.against("shelf", room, 0.4);
                    if lived_in {
                        self.against("bench", room, 0.4);
                        self.against("armchair", room, 0.4);
                    }
                    if self.d.next() < 0.35 {
                        self.against("bucket", room, 0.0);
                    }
                    if self.d.next() < 0.5 {
                        self.against("broom", room, 0.0);
                    }
                }
                Use::Living => {
                    self.rug(room);
                    self.table("table", "chair", if area > 18.0 { 4 } else { 2 }, room);
                    self.against("sofa", room, 0.5);
                    self.against(if self.i.key & 2 == 0 { "bookcase" } else { "cupboard" }, room, 0.5);
                    self.against("armchair", room, 0.4);
                    if self.d.next() < 0.5 {
                        self.against("lamp_table", room, 0.2);
                    }
                    if self.d.next() < 0.6 {
                        self.against("drawers", room, 0.5);
                    }
                    if self.d.next() < 0.5 {
                        self.against("shelf", room, 0.4);
                    }
                    if self.d.next() < 0.5 {
                        self.hang("clock_wall", room);
                    }
                    if self.d.next() < 0.7 {
                        self.hang("picture_wall", room);
                    }
                }
                Use::Bed => {
                    let big = area > 9.0 && self.d.next() < 0.65;
                    if !big || self.against("bed_double", room, 0.3).is_none() {
                        let mut there = self.against("bed_single", room, 0.3).is_some();
                        // (the rooms of a flat are small: where it was in the way it is tried elsewhere, with less room before it)
                        for _ in 0..if self.panes.is_some() { 5 } else { 0 } {
                            there = there || self.against("bed_single", room, 0.0).is_some();
                        }
                        if area > 10.0 && self.d.next() < 0.6 {
                            self.against("bed_single", room, 0.3);
                        }
                    }
                    self.against("wardrobe", room, 0.5);
                    if self.d.next() < 0.3 {
                        self.rug(room);
                    }
                    let k = self.d.one(&["drawers", "chest", "washstand"]);
                    self.against(k, room, 0.4);
                    if self.d.next() < 0.4 {
                        self.against("chair", room, 0.2);
                    }
                    if big && self.d.next() < 0.16 {
                        self.against("cradle", room, 0.2);
                    }
                    if self.d.next() < 0.25 {
                        self.hang("picture_wall", room);
                    }
                }
                Use::Bath => {
                    self.against("bath_tub", room, 0.5);
                    self.against("washstand", room, 0.5);
                    self.against("toilet", room, 0.4);
                    if self.d.next() < 0.7 {
                        self.hang("medicine_cabinet", room);
                    }
                    if area > 6.0 {
                        self.against("shelf", room, 0.4);
                    }
                }
                Use::Store => {
                    for _ in 0..more(5.0).clamp(1, 4) {
                        self.against("shelf", room, 0.5);
                    }
                    for _ in 0..more(6.0).clamp(1, 3) {
                        let k = self.d.one(&["crate_box", "barrel", "chest"]);
                        self.against(k, room, 0.2);
                    }
                    for k in ["broom", "bucket"] {
                        if self.d.next() < 0.5 {
                            self.against(k, room, 0.0);
                        }
                    }
                }
                Use::Landing | Use::Study => {
                    // (a home has a study only in a new world's passage plan, and dines in it)
                    if r.what == Use::Study && self.i.trade == HOME {
                        self.table("table", "chair", 4, room);
                    }
                    self.against("bookcase", room, 0.5);
                    self.against("desk", room, 0.6);
                    if self.d.next() < 0.6 {
                        self.against("armchair", room, 0.4);
                    }
                    if self.d.next() < 0.5 {
                        self.against("chest", room, 0.4);
                    }
                    if self.d.next() < 0.6 {
                        self.hang("picture_wall", room);
                    }
                }
                Use::Shop => {
                    // (a hall of the city is larger than any shop of a village)
                    let hall = if self.panes.is_some() { more(60.0) } else { 0 };
                    if !self.selling(room) {
                        self.against("counter", room, 0.9);
                    }
                    // customers take things from the racks themselves since the 1920s; before, everything was asked for at a counter
                    if self.year == crate::times::ANY || self.year >= 1925 {
                        self.racks(room, more(24.0).clamp(0, 3 + 2 * hall));
                    } else if area > 30.0 {
                        self.selling(room);
                    }
                    for _ in 0..more(4.5).clamp(2, 8 + 2 * hall) {
                        self.against("shelf", room, 0.6);
                    }
                    self.hang("clock_wall", room);
                    self.against("crate_box", room, 0.2);
                }
                Use::Bar => {
                    if !self.selling(room) {
                        self.against("counter", room, 0.9);
                    }
                    for _ in 0..more(8.0).clamp(1, 6) {
                        self.table("table", "chair", 4, room);
                    }
                    self.against("shelf", room, 0.4);
                    self.against("barrel", room, 0.2);
                    self.hang("clock_wall", room);
                    self.hang("picture_wall", room);
                }
                Use::Office => {
                    for _ in 0..more(11.0).clamp(1, 4) {
                        if !self.table("desk", "chair", 1, room) {
                            self.against("desk", room, 0.6);
                        }
                    }
                    self.against("bookcase", room, 0.5);
                    self.against("drawers", room, 0.5);
                    if self.d.next() < 0.5 {
                        self.against("shelf", room, 0.4);
                    }
                    self.hang("clock_wall", room);
                }
                Use::School => {
                    self.against("desk", room, 0.6);
                    self.against("bookcase", room, 0.5);
                    if self.class("school_desk", room) == 0 {
                        self.table("table", "chair", 2, room);
                    }
                    self.hang("clock_wall", room);
                }
                Use::Ward => {
                    for _ in 0..more(6.0).clamp(1, 6) {
                        if self.against("hospital_bed", room, 0.5).is_none() {
                            self.against("bed_single", room, 0.5);
                        }
                    }
                    self.against("washstand", room, 0.4);
                    self.hang("medicine_cabinet", room);
                    self.against("cupboard", room, 0.5);
                }
                Use::Work => {
                    if self.i.trade as usize == SMITH {
                        self.table("anvil", "", 0, room);
                    }
                    for _ in 0..more(16.0).clamp(1, 6) {
                        self.against("workbench", room, 0.8);
                    }
                    for _ in 0..more(22.0).clamp(1, 5) {
                        self.table("workbench", "", 0, room);
                    }
                    for _ in 0..more(14.0).clamp(1, 8) {
                        let k = self.d.one(&["shelf", "crate_box", "barrel", "shelf"]);
                        self.against(k, room, 0.4);
                    }
                }
                Use::Barn => {
                    if matches!(self.i.trade as usize, FARM | HERDS) {
                        for _ in 0..more(12.0).clamp(1, 7) {
                            self.against("hay_bale", room, 0.2);
                        }
                    }
                    for _ in 0..more(10.0).clamp(2, 10) {
                        let k = self.d.one(&["crate_box", "barrel", "crate_box", "shelf", "workbench"]);
                        self.against(k, room, 0.3);
                    }
                    for _ in 0..more(30.0).clamp(0, 4) {
                        self.table("crate_box", "", 0, room);
                    }
                }
                Use::Passage => {
                    if size.x > size.y * 3.0 && self.d.next() < 0.6 {
                        self.against("bench", room, 0.55);
                    }
                }
            }
        }
    }
}
// the way the front of something looks. 0: to the front of the house (-z), then to the right of that and round
pub fn way_of(turn: u8) -> Vec2 {
    [-Vec2::Y, Vec2::X, Vec2::Y, -Vec2::X][turn as usize & 3]
}
pub fn half_of(size: Vec3, turn: u8) -> Vec2 {
    if turn & 1 == 0 { Vec2::new(size.x, size.z) * 0.5 } else { Vec2::new(size.z, size.x) * 0.5 }
}

// ground: the height of the land over the floor of the house, at a place of it
#[cfg(test)]
pub fn plan(i: &Inside, ground: &dyn Fn(f32, f32) -> f32) -> Plan {
    plan_for(i, ground, 1, crate::times::ANY)
}
// rooms: what the world says of its rooms (Book::rooms). 2 and up: homes have more plans than one. year: whose things stand in it, or times::ANY
pub fn plan_for(i: &Inside, ground: &dyn Fn(f32, f32) -> f32, rooms: u32, year: u16) -> Plan {
    let mut m = furnished(i, ground, rooms, year);
    m.homely();
    m.by_the_hour();
    m.p
}
// the rooms and their furniture, before anything makes them the household's own
fn furnished<'a>(i: &'a Inside, ground: &dyn Fn(f32, f32) -> f32, rooms: u32, year: u16) -> Maker<'a> {
    use worldsim::people::trades::*;
    let mut m = Maker { i, p: Plan { year, ..Default::default() }, d: Dice(i.seed ^ 0x51_7e55), dirty: vec![], spots: vec![], ways: 0, panes: None, year, ones: vec![] };
    m.shell(ground);
    let hall = matches!(i.trade as usize, FARM | HERDS | BOATS | WOODS | QUARRY | MINE | COLLIERY | WEAVER | SMITH | JOINER | BREWER | ENGINES | BUILDER | CARTER | GARAGE | PLANT);
    if i.trade != HOME && hall {
        m.hall();
    } else if i.trade != HOME && i.half.x > 8.4 && i.half.y > 6.0 {
        m.rows();
    } else {
        match if rooms >= 2 && i.trade == HOME { m.which() } else { Shape::Usual } {
            Shape::Usual => m.home(false),
            Shape::Across => m.home(true),
            Shape::Passage => m.passage(),
        }
    }
    m.furnish();
    m
}
impl Plan {
    // the storey somebody is on whose feet are at `y` over the floor
    pub fn storey(&self, y: f32, high: f32) -> usize {
        ((y + 0.6) / high).floor().max(0.0) as usize
    }
    // whether a wall lies between a place and the doorway of a gate, on its storey
    pub fn walled_off(&self, from: Vec2, gate: &Gate, high: f32) -> bool {
        let n = Vec2::new(-gate.along.y, gate.along.x);
        // (to the doorway's face on their side, so that the wall the door is in is never in the way)
        let to = gate.mid() + n * 0.15 * (from - gate.mid()).dot(n).signum();
        let y = gate.storey as f32 * high + 1.0;
        let d = to - from;
        self.parts.iter().filter(|p| (p.stuff == OUTER || p.stuff == INNER) && p.lo.y < y && p.hi.y > y).any(|p| {
            let (lo, hi) = (Vec2::new(p.lo.x, p.lo.z), Vec2::new(p.hi.x, p.hi.z));
            let (a, b) = ((lo - from) / d, (hi - from) / d);
            let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
            near < far && near < 1.0 && far > 0.0
        })
    }
    pub fn room_at(&self, p: Vec2, storey: usize) -> Option<usize> {
        self.rooms.iter().position(|r| r.storey as usize == storey && p.cmpge(r.lo - 0.1).all() && p.cmple(r.hi + 0.1).all())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::VecDeque;
    // from beside a doorway it is in reach, from behind a wall it is not
    #[test]
    fn no_door_through_a_wall() {
        for (k, rooms) in (0..300).flat_map(|k| [(k, 1), (k, 2)]) {
            let i = some(k);
            let p = plan_for(&i, &|_, _| -0.6, rooms, crate::times::ANY);
            for g in &p.gates {
                let n = Vec2::new(-g.along.y, g.along.x);
                for side in [-1.0f32, 1.0] {
                    assert!(!p.walled_off(g.mid() + n * side * 0.5, g, i.high), "house {k}: {g:?} cannot be reached from before it");
                    // behind the wall it sits in, a metre and more along from it
                    let past = g.mid() + g.along * 1.0 + n * side * 0.5;
                    let y = g.storey as f32 * i.high + 1.0;
                    let q = g.mid() + g.along * 1.0;
                    let wall = p.parts.iter().any(|w| w.stuff <= INNER && w.lo.y < y && w.hi.y > y && q.x > w.lo.x && q.x < w.hi.x && q.y > w.lo.z && q.y < w.hi.z);
                    if wall {
                        let other = g.mid() + g.along * 1.0 - n * side * 0.5;
                        let across = Gate { hinge: other - g.along * (GAP.0 * 0.5), ..*g };
                        assert!(p.walled_off(past, &across, i.high), "house {k}: {g:?} a wall is seen through");
                    }
                }
            }
        }
    }
    pub fn some(k: u32) -> Inside {
        use worldsim::people::trades::*;
        let g = |n: u32| (worldsim::grid::hash(k.wrapping_mul(31) ^ n.wrapping_mul(0x9e37_79b9)) >> 8) as f32 / 16777216.0;
        let key = (1.0 + 0.999 * g(11)).to_bits();
        let heads = 2 + (g(13) * 6.0) as u8;
        let work = if g(17) < 0.1 { crate::build::NO_WORK } else { (g(18) * (K as f32 - 0.01)) as u8 };
        let lives = crate::build::Household { heads, babies: (g(14) * 1.6) as u8, children: (g(15) * heads as f32 * 0.5) as u8, old: (g(16) * 1.6) as u8, work };
        let facts = crate::build::Facts { wealth: g(12), home: lives, ..Default::default() };
        if k % 3 != 0 {
            let r = g(1);
            Inside { half: Vec2::new(4.6 + 1.8 * r, 3.5 + (r * 7.0).fract()), storeys: if g(2) < 0.6 { 1 } else { 2 }, high: 2.65, deep: 1.2, key, trade: HOME, seed: k, facts }
        } else {
            let most = [1.0, 3.0, 8.0, 20.0, 45.0, 90.0][(g(3) * 5.99) as usize] as f32;
            let trade = (g(4) * (K as f32 - 0.01)) as usize;
            let n = most.sqrt();
            let half = Vec2::new((4.5 + n * 1.5).min(17.0), (3.8 + n * 0.9).min(11.0));
            let (s, h) = match trade { FARM | HERDS => (1, 4.2), BOATS | WOODS | QUARRY | CARTER | BUILDER => (1, 3.6), MINE | COLLIERY | PLANT => (1, 4.5), WEAVER | SMITH | JOINER | BREWER | ENGINES => (if most > 60.0 { 2 } else { 1 }, 4.4), HOSPITAL | TEACHER | HALL | OFFICE => (if most > 60.0 { 4 } else if most > 16.0 { 3 } else { 2 }, 3.1), GARAGE => (1, 4.0), INN => (2, 2.8), _ => (if most > 5.0 { 2 } else { 1 }, 2.9) };
            Inside { half, storeys: s, high: h, deep: 1.2, key, trade: trade as u8, seed: k, facts }
        }
    }
    // no furniture stands through a post of a hall. (Without library/things there is no furniture and nothing to look at)
    #[test]
    fn posts_go_through_nothing() {
        let mut bad = 0;
        for (k, rooms) in (0..1500).flat_map(|k| [(k, 1), (k, 2)]) {
            let p = plan_for(&some(k), &|_, _| -0.6, rooms, crate::times::ANY);
            for post in p.parts.iter().filter(|q| q.stuff == POST) {
                for f in &p.puts {
                    let t = &crate::things::all()[f.what as usize];
                    let h = half_of(t.size, f.turn);
                    let (lo, hi) = (Vec3::new(f.at.x - h.x, f.at.y, f.at.z - h.y), Vec3::new(f.at.x + h.x, f.at.y + t.size.y, f.at.z + h.y));
                    // (a rug lies round its foot)
                    if t.solid && (hi.min(post.hi) - lo.max(post.lo)).min_element() > 0.02 {
                        println!("house {k}: a post goes through the {}", t.id);
                        bad += 1;
                    }
                }
            }
        }
        assert!(bad == 0, "{bad} posts go through furniture");
    }
    // every room of every kind of building can be walked to from the front door, by somebody 46 cm wide, and no two pieces of furniture stand in each
    // other. PLANS=n draws the first n of them to out/plans/
    #[test]
    fn houses_can_be_walked() {
        let n: u32 = 1500;
        let mut bad = 0;
        let (mut parts, mut puts, mut most) = (0, 0, 0);
        for (k, rooms) in (0..n).flat_map(|k| [(k, 1), (k, 2)]) {
            let i = some(k);
            let p = plan_for(&i, &|_, _| -0.6, rooms, crate::times::ANY);
            parts += p.parts.len();
            puts += p.puts.len();
            most = most.max(p.parts.len());
            for (a, s) in p.solid.iter().enumerate() {
                for t in &p.solid[..a] {
                    let over = (s.1.min(t.1) - s.0.max(t.0)).min_element();
                    // (a chair stands half under its table)
                    if over > 0.25 {
                        println!("house {k}: {:?} and {:?} stand in each other by {over:.2} m", s, t);
                        bad += 1;
                    }
                }
            }
            const S: f32 = 0.10;
            let (w, h) = ((i.half.x * 2.0 / S) as usize + 12, (i.half.y * 2.0 / S) as usize + 12);
            let at = |c: usize, r: usize| Vec2::new((c as f32 - 5.5) * S - i.half.x, (r as f32 - 5.5) * S - i.half.y);
            let cell = |q: Vec2| (((q.x + i.half.x) / S + 5.5).round() as usize, ((q.y + i.half.y) / S + 5.5).round() as usize);
            let floors = i.storeys as usize;
            let mut open = vec![true; w * h * floors];
            for st in 0..floors {
                let y = st as f32 * i.high;
                let mut block = |lo: Vec3, hi: Vec3| {
                    if hi.y < y + 0.35 || lo.y > y + 1.7 {
                        return;
                    }
                    for r in 0..h {
                        for c in 0..w {
                            let q = at(c, r);
                            if (q - q.clamp(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z))).length() < 0.23 {
                                open[(st * h + r) * w + c] = false;
                            }
                        }
                    }
                };
                p.parts.iter().filter(|b| b.stuff != STAIR).for_each(|b| block(b.lo, b.hi));
                p.solid.iter().for_each(|b| block(b.0, b.1));
            }
            let g = p.gates.iter().find(|g| g.outer).unwrap();
            let start = cell(g.mid() - Vec2::Y * 0.4);
            let mut seen = vec![false; open.len()];
            let mut q = VecDeque::from([(0usize, start.0, start.1)]);
            seen[start.1 * w + start.0] = true;
            while let Some((st, c, r)) = q.pop_front() {
                let mut go = |st: usize, c: usize, r: usize| {
                    let k = (st * h + r) * w + c;
                    if open[k] && !seen[k] {
                        seen[k] = true;
                        q.push_back((st, c, r));
                    }
                };
                if c > 0 { go(st, c - 1, r) }
                if c + 1 < w { go(st, c + 1, r) }
                if r > 0 { go(st, c, r - 1) }
                if r + 1 < h { go(st, c, r + 1) }
                // up the stairs
                for f in p.flights.iter().filter(|f| f.storey as usize == st) {
                    if at(c, r).distance(f.foot - f.up * 0.3) < 0.15 {
                        let e = cell(f.foot + f.up * (f.run + 0.35));
                        go(st + 1, e.0, e.1);
                    }
                }
            }
            for (j, r) in p.rooms.iter().enumerate() {
                let any = (0..h).any(|y| (0..w).any(|x| { let q = at(x, y); q.cmpgt(r.lo + 0.2).all() && q.cmplt(r.hi - 0.2).all() && seen[(r.storey as usize * h + y) * w + x] }));
                if !any {
                    println!("house {k} ({:?}, trade {}, {} storeys): room {j} {:?} on {} cannot be reached", i.half, i.trade, i.storeys, r.what, r.storey);
                    bad += 1;
                }
            }
            if k < std::env::var("PLANS").ok().and_then(|v| v.parse().ok()).unwrap_or(0) {
                draw(k, &i, &p);
            }
        }
        println!("{n} houses: {:.0} parts each, at most {most}, {:.1} pieces of furniture, {bad} faults", parts as f32 / n as f32, puts as f32 / n as f32);
        assert!(bad == 0);
    }
    // what a household adds or does without moves nothing that holds things: what a saved game keeps in a cupboard is still in it
    #[test]
    fn cupboards_stay_where_they_were() {
        let all = crate::things::all();
        for (k, rooms) in (0..600).flat_map(|k| [(k, 1), (k, 2)]) {
            let i = some(k);
            let holds = |p: &Plan| {
                let mut l: Vec<String> = p.puts.iter().filter(|q| all[q.what as usize].opens || !all[q.what as usize].slots.is_empty()).map(|q| format!("{} {:?} {} {}", q.what, q.at, q.turn, q.storey)).collect();
                l.sort();
                l
            };
            let before = holds(&furnished(&i, &|_, _| -0.6, rooms, crate::times::ANY).p);
            let after = holds(&plan_for(&i, &|_, _| -0.6, rooms, crate::times::ANY));
            assert!(before.iter().all(|b| after.contains(b)), "house {k}: something that holds things was moved");
        }
    }
    // a new world has all three plans among its homes, an old one only the first
    #[test]
    fn new_worlds_have_more_plans() {
        let shapes = |rooms: u32| {
            let mut n = [0; 3];
            for k in (0..1500).filter(|k| k % 3 != 0) {
                let p = plan_for(&some(k), &|_, _| -0.6, rooms, crate::times::ANY);
                let passage = p.rooms.iter().any(|r| r.what == Use::Passage);
                let across = !passage && !p.rooms.iter().any(|r| r.what == Use::Living);
                n[if passage { 2 } else if across { 1 } else { 0 }] += 1;
            }
            n
        };
        assert_eq!(shapes(1), [1000, 0, 0]);
        let new = shapes(2);
        assert!(new.iter().all(|n| *n > 80), "{new:?}");
    }
    // poor and rich rooms are not the same, and nothing made of cloth is in the way of anybody
    #[test]
    fn households_differ() {
        let of = |wealth: f32| {
            let i = Inside { facts: crate::build::Facts { wealth, ..Default::default() }, ..some(1) };
            plan(&i, &|_, _| -0.6)
        };
        let (poor, rich) = (of(0.1), of(0.9));
        let cloth = |p: &Plan| p.parts.iter().filter(|q| q.stuff == CLOTH).count();
        assert!(cloth(&rich) > cloth(&poor) + 10, "{} and {}", cloth(&rich), cloth(&poor));
    }
    // beds are unmade in the morning and tables laid at meals, and all of it is inside the house
    #[test]
    fn the_hour_shows_indoors() {
        // (rising is between five and twenty past seven, a bed is made two and a half hours and more later)
        let homes: Vec<u32> = (0..600).filter(|k| some(*k).trade == HOME).collect();
        let bit = |b: u8| 1u8 << b;
        for &k in &homes {
            // (a building nobody has told anything about: lamps::tell)
            let at = |h| now(u32::MAX - k, (k, HOME), h);
            assert!(at(7.4) & bit(homely::UNMADE) != 0 && at(14.0) & bit(homely::UNMADE) == 0, "bed of {k}");
            assert!(at(7.4) & bit(homely::LAID) != 0 && at(12.0) & bit(homely::LAID) != 0 && at(18.0) & bit(homely::LAID) != 0, "meals of {k}");
            assert!(at(14.0) == bit(homely::LEFT) && at(3.0) == 0, "between and at night, {k}");
        }
        let all = crate::things::all();
        for k in 0..600 {
            let i = some(k);
            let p = plan(&i, &|_, _| -0.6);
            for (_, q) in &p.timed {
                assert!(q.stuff == CLOTH && (q.hi - q.lo).min_element() > 0.0, "{k}: {q:?}");
                assert!(q.lo.x > -i.half.x && q.hi.x < i.half.x && q.lo.z > -i.half.y && q.hi.z < i.half.y, "{k}: {q:?} is outside");
            }
            let has = |id: &str| (i.trade == HOME) && p.puts.iter().any(|q| all[q.what as usize].id == id);
            assert!(!has("table") || p.timed.iter().any(|t| t.0 == homely::LAID), "{k}: a table and no meal");
        }
    }
    // the rooms of a world made before there were other plans: the same walls, doors and stairs as ever, for things lie on those floors
    fn layout(rooms: u32) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut put = |v: f32| h = (h ^ v.to_bits() as u64).wrapping_mul(0x100_0000_01b3);
        for k in 0..1500 {
            let p = plan_for(&some(k), &|_, _| -0.6, rooms, crate::times::ANY);
            for r in &p.rooms {
                [r.lo.x, r.lo.y, r.hi.x, r.hi.y, r.storey as f32, r.what as u8 as f32].map(&mut put);
            }
            for g in &p.gates {
                [g.hinge.x, g.hinge.y, g.along.x, g.along.y, g.storey as f32, g.ajar].map(&mut put);
            }
            for f in &p.flights {
                [f.foot.x, f.foot.y, f.up.x, f.up.y, f.run].map(&mut put);
            }
            for q in p.parts.iter().filter(|q| q.stuff == INNER || q.stuff == STAIR) {
                [q.lo.x, q.lo.y, q.lo.z, q.hi.x, q.hi.y, q.hi.z].map(&mut put);
            }
        }
        h
    }
    #[test]
    fn old_worlds_keep_their_rooms() {
        assert_eq!(layout(1), 0x35cb_318f_4b21_7e8b, "the rooms of old worlds have changed");
        assert_eq!(layout(0), layout(1));
    }
    // no wall inside ends in a window
    #[test]
    fn walls_leave_windows_clear() {
        let mut bad = 0;
        for (k, rooms) in (0..1500).flat_map(|k| [(k, 1), (k, 2)]) {
            let i = some(k);
            let p = plan_for(&i, &|_, _| -0.6, rooms, crate::times::ANY);
            let (x, z) = (i.half.x - THICK, i.half.y - THICK);
            for q in p.parts.iter().filter(|q| q.stuff == INNER) {
                for f in 0..4u32 {
                    let side = f > 1;
                    let half = if side { i.half.y } else { i.half.x };
                    let n = (half * 2.0 / 2.7).floor().max(1.0);
                    let w = half * 2.0 / n;
                    let ends_there = match f { 0 => q.lo.z < -z + 0.01, 1 => q.hi.z > z - 0.01, 2 => q.hi.x > x - 0.01, _ => q.lo.x < -x + 0.01 };
                    let (a, b) = if side { (q.lo.z, q.hi.z) } else { (q.lo.x, q.hi.x) };
                    // (a longer piece runs along this side, it does not end there)
                    if !ends_there || w <= 1.5 || b - a > 0.2 {
                        continue;
                    }
                    for st in 0..i.storeys as u32 {
                        let y = st as f32 * i.high + i.high * 0.56;
                        for j in 0..n as u32 {
                            let at = (j as f32 + 0.5) * w - half;
                            let front_door = f == 0 && st == 0 && j == n as u32 / 2;
                            if !front_door && q.lo.y < y && q.hi.y > y && window(i.key, f, j, st) && a < at + 0.47 && b > at - 0.47 {
                                println!("house {k} (trade {}): a wall {a:.2}..{b:.2} in the window at {at:.2} of side {f}, storey {st}", i.trade);
                                bad += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(bad == 0, "{bad} walls end in a window");
    }
    // seen from above, one storey beside the other, 40 pixels to the metre
    fn draw(k: u32, i: &Inside, p: &Plan) {
        const S: f32 = 40.0;
        let (w, h) = ((i.half.x * 2.0 * S) as usize + 80, (i.half.y * 2.0 * S) as usize + 160);
        let mut o = vec![255u8; w * i.storeys as usize * h * 3];
        let full = w * i.storeys as usize;
        for st in 0..i.storeys as usize {
            let y = st as f32 * i.high;
            let mut fill = |lo: Vec2, hi: Vec2, c: [u8; 3]| {
                let q = |v: f32, half: f32, e: usize, m: usize| (((v + half) * S) as i32 + e as i32).clamp(0, m as i32 - 1) as usize;
                for r in q(lo.y, i.half.y, 120, h)..=q(hi.y, i.half.y, 120, h) {
                    for c2 in q(lo.x, i.half.x, 40, w)..=q(hi.x, i.half.x, 40, w) {
                        let a = (r * full + st * w + c2) * 3;
                        o[a..a + 3].copy_from_slice(&c);
                    }
                }
            };
            for r in p.rooms.iter().filter(|r| r.storey as usize == st) {
                let u = r.what as usize as u32;
                fill(r.lo, r.hi, [200 + (u * 37 % 50) as u8, 200 + (u * 73 % 50) as u8, 200 + (u * 11 % 50) as u8]);
            }
            for b in p.parts.iter().filter(|b| b.storey as usize == st && b.stuff != BOARDS) {
                let cut = b.lo.y < y + 1.3 && b.hi.y > y + 1.3;
                let c = match b.stuff { OUTER | INNER | POST if cut => [40, 40, 40], OUTER | INNER => [150, 170, 220], STAIR => [170, 120 + (b.hi.y * 20.0) as u8 % 80, 80], STONE => [150, 150, 150], _ => [120, 90, 60] };
                fill(Vec2::new(b.lo.x, b.lo.z), Vec2::new(b.hi.x, b.hi.z), c);
            }
            for f in p.puts.iter().filter(|f| f.storey as usize == st) {
                let t = &crate::things::all()[f.what as usize];
                let hs = half_of(t.size, f.turn);
                let at = Vec2::new(f.at.x, f.at.z);
                let u = f.what as u32;
                let c = [60 + (u * 67 % 150) as u8, 60 + (u * 41 % 150) as u8, 60 + (u * 97 % 150) as u8];
                fill(at - hs, at + hs, c);
                // its front
                let l = way_of(f.turn);
                let e = at + l * hs.dot(l.abs());
                fill(e - 0.04 - Vec2::new(l.y.abs(), l.x.abs()) * 0.2, e + 0.04 + Vec2::new(l.y.abs(), l.x.abs()) * 0.2, [230, 40, 40]);
            }
            for g in p.gates.iter().filter(|g| g.storey as usize == st) {
                let (s, c) = g.ajar.sin_cos();
                for t in 0..=20 {
                    let q = g.hinge + (g.along * c + g.away * s) * (0.88 * t as f32 / 20.0);
                    fill(q - 0.03, q + 0.03, [0, 140, 60]);
                }
            }
        }
        std::fs::create_dir_all("out/plans").unwrap();
        let mut e = png::Encoder::new(std::fs::File::create(format!("out/plans/{k}.png")).unwrap(), full as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&o).unwrap();
    }
}
