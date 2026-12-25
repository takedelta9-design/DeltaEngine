// What lies between the houses: fences, hedges and walls with a gap at every door, vegetable beds, fruit trees, sheds, wells, woodpiles, washing,
// benches, carts, barrels, crates, signs and lamp posts, chosen by who lives or works there, and a centre with a tower for every larger place.
// Nothing of it is kept in a world: it all follows from the buildings, the streets and the numbers of the homes and businesses, so old worlds have
// it at once and every PC shows the same.
//   - a building's yard is worked out when somebody comes near it (`Yards::pick`, `out`), a square of CELL metres at a time
//   - yards.wgsl makes every thing out of a few simple shapes, one instance each
//   - nothing is put on a street or a path, in front of a door, or in water; what one cannot walk through is told to towns.rs (`out`) and to
//     paths.rs (`blocks`)
use super::*;
use crate::build;
use crate::pipes::Keeps;
use crate::towns::{self, off, Solid, Towns};
use glam::{DVec2, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use worldsim::people::book::Book;
use worldsim::people::trades::*;
#[path = "works.rs"]
pub mod works;

// ---- the shapes (yards.wgsl has the same numbers, and as many corners)
pub const BOX: u32 = 0;
pub const GABLE: u32 = 1; // a roof: two slopes and two ends, the ridge along x
pub const ROUND: u32 = 2; // eight sides and a top: barrels, trunks, wells
pub const BLOB: u32 = 3; // a rough ball: leaves, bushes, heaps of vegetables
pub const CONE: u32 = 4; // eight sides to a point: hay, coal, spires
pub const WHEEL: u32 = 5; // a round disc that stands, its axis along z
pub const LEAN: u32 = 6; // a beam or a board that rises along z: rafters, ladders, rows of tiles
const SHAPES: usize = 7;
const CORNERS: [u32; SHAPES] = [36, 18, 72, 60, 24, 96, 36];
// ---- what a surface looks like
pub const PLAIN: u32 = 0;
pub const BOARDS: u32 = 1;
pub const STONE: u32 = 2;
pub const LEAVES: u32 = 3;
pub const SOIL: u32 = 4;
pub const CLOTH: u32 = 5;
pub const STRAW: u32 = 6;
pub const LOGS: u32 = 7;
pub const DARK: u32 = 8; // coal, iron, the water in a well
pub const GLASS: u32 = 9; // of a lantern: it glows once the sun is down
pub const PAVE: u32 = 10; // the cobbles of a square

// one thing as yards.wgsl reads it
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Item {
    pub at: [f32; 3], // the middle of its underside: x and z from the middle of the world
    pub way: f32,     // which way its x runs
    pub half: [f32; 3], // half as long, how high, half as wide
    pub shape: u32,
    pub colour: [u8; 4], // square roots; a: what its surface looks like
    pub seed: u32,
}

const CELL: f64 = 128.0;
const GRID: f64 = 8.0; // squares of a cell in which is written down what one bumps into
const NEAR: f32 = 90.0; // so far everything is drawn
const FAR: f32 = 260.0; // so far fences, trees and sheds
const CLEAR: f32 = 1.15; // round every house nothing is put: porches and steps come there
const SQUARE: usize = 40; // a place of so many buildings has a centre
const TOWER_ROOM: f32 = 5.0; // yards keep so far off the tower

#[derive(Default)]
struct Cell {
    items: Vec<Item>, // the big ones first
    big: usize,
    trees: Vec<grove::Planted>,
    stand_in: Vec<Item>, // the same trees made of balls: for pictures without the forest (look.rs)
    solid: Vec<Block>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    lamps: Vec<Vec3>,
}
// what one cannot walk through: a turned rectangle, from the middle of the world
#[derive(Clone, Copy)]
struct Block {
    at: DVec2,
    along: Vec2,
    half: Vec2,
    foot: f32,
    top: f32,
}

// the streets and buildings, sorted by cell once
struct Index {
    houses: HashMap<(i32, i32), Vec<u32>>,
    ways: HashMap<(i32, i32), Vec<(DVec2, Vec2, f32)>>, // from, to counted from there, half as wide
    centres: HashMap<(i32, i32), Vec<Centre>>,
    towers: Vec<Item>,
}
#[derive(Clone, Copy)]
struct Centre {
    at: DVec2,
    seed: u32,
    tower: bool, // the tower, or the market at the middle
}
static INDEX: OnceLock<Index> = OnceLock::new();
static CELLS: OnceLock<Mutex<HashMap<(i32, i32), Arc<Cell>>>> = OnceLock::new();
static ASKED: Mutex<Vec<DVec2>> = Mutex::new(vec![]); // centres asked for by hand (look.rs: its town has no places)
// before anything else asks for the yards: a centre here
pub fn centre_at(p: DVec2) {
    ASKED.lock().unwrap().push(p);
}

fn cell_of(p: DVec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}
fn index(t: &Towns) -> &'static Index {
    INDEX.get_or_init(|| {
        let mut houses: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for s in t.solids.iter().filter(|s| s.alone()) {
            houses.entry(cell_of(s.at)).or_default().push(s.k);
        }
        let mut ways: HashMap<(i32, i32), Vec<(DVec2, Vec2, f32)>> = HashMap::new();
        for (a, b, wide) in t.ways() {
            let d = off(a, b);
            let e = a + d.as_dvec2();
            // every cell it comes within 24 m of
            let (lo, hi) = (cell_of(a.min(e) - DVec2::splat(24.0)), cell_of(a.max(e) + DVec2::splat(24.0)));
            for j in lo.1..=hi.1 {
                for i in lo.0..=hi.0 {
                    ways.entry((i, j)).or_default().push((a, d, wide * 0.5));
                }
            }
        }
        // ---- centres
        let mut centres: HashMap<(i32, i32), Vec<Centre>> = HashMap::new();
        let mut towers = vec![];
        let asked = ASKED.lock().unwrap().clone();
        let places = t.places.iter().filter(|p| towns::near(p.0, p.1.min(220.0)).len() >= SQUARE).map(|p| p.0);
        for p in places.chain(asked) {
            let seed = worldsim::grid::hash((p.x as i32 as u32).wrapping_mul(73856093) ^ (p.y as i32 as u32).wrapping_mul(19349663) ^ 0x7043);
            let near = towns::near(p, 90.0);
            let w = ways.get(&cell_of(p)).map_or(&[][..], |w| w);
            // the tower stands in the square: the free ground nearest its middle that it fits on
            let mut best: Option<(f32, DVec2)> = None;
            for j in -40..=40 {
                for i in -40..=40 {
                    let q = p + DVec2::new(i as f64, j as f64) * 1.5;
                    let score = -off(p, q).length();
                    if best.is_none_or(|b| score > b.0) && clearance(q, &near, w) >= 2.2 && dry(q) {
                        best = Some((score, q));
                    }
                }
            }
            if let Some((_, at)) = best {
                centres.entry(cell_of(at)).or_default().push(Centre { at, seed, tower: true });
                tower(&mut towers, at, seed);
            }
            // the market: round the middle of the place, where its streets meet
            centres.entry(cell_of(p)).or_default().push(Centre { at: p, seed, tower: false });
        }
        Index { houses, ways, centres, towers }
    })
}
// how far the next wall or edge of a street is
fn clearance(q: DVec2, houses: &[Solid], ways: &[(DVec2, Vec2, f32)]) -> f32 {
    let house = houses.iter().map(|s| (s.mine(q).abs() - s.half).max(Vec2::ZERO).length()).fold(f32::MAX, f32::min);
    let way = ways.iter().map(|w| from_way(q, w)).fold(f32::MAX, f32::min);
    house.min(way)
}
// metres from the edge of a street or path
fn from_way(q: DVec2, w: &(DVec2, Vec2, f32)) -> f32 {
    let m = off(w.0, q);
    let k = (m.dot(w.1) / w.1.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (m - w.1 * k).length() - w.2
}
fn dry(p: DVec2) -> bool {
    let (ground, water) = land_abs(p.x, p.y);
    water < ground - 0.05
}

// ---------------------------------------------------------------- putting things down
struct Dice(u32);
impl Dice {
    fn f(&mut self) -> f32 {
        self.0 = worldsim::grid::hash(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn in_(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn of<T: Copy>(&mut self, l: &[T]) -> T {
        l[(self.f() * l.len() as f32) as usize % l.len()]
    }
}
fn paint(c: [f32; 3], sort: u32) -> [u8; 4] {
    let q = |v: f32| (v.clamp(0.0, 1.0).sqrt() * 255.0).round() as u8;
    [q(c[0]), q(c[1]), q(c[2]), sort as u8]
}
const WOOD: [f32; 3] = [0.17, 0.11, 0.065];
const OLD_WOOD: [f32; 3] = [0.14, 0.125, 0.105];
const WHITE: [f32; 3] = [0.55, 0.53, 0.47];
const ROCK: [f32; 3] = [0.23, 0.215, 0.19];
const EARTH: [f32; 3] = [0.075, 0.048, 0.028];
const HAY: [f32; 3] = [0.40, 0.28, 0.09];
const IRON: [f32; 3] = [0.035, 0.035, 0.04];
const LEAF: [[f32; 3]; 4] = [[0.045, 0.11, 0.022], [0.075, 0.14, 0.025], [0.03, 0.085, 0.030], [0.11, 0.15, 0.030]];
const CLOTHES: [[f32; 3]; 6] = [[0.60, 0.58, 0.52], [0.10, 0.16, 0.28], [0.32, 0.06, 0.04], [0.40, 0.33, 0.20], [0.55, 0.53, 0.47], [0.07, 0.09, 0.07]];
const FLOWER: [[f32; 3]; 4] = [[0.55, 0.05, 0.04], [0.65, 0.45, 0.03], [0.55, 0.53, 0.50], [0.22, 0.08, 0.40]];

// the yard of one building as it is being filled
struct Yard<'a> {
    own: &'a Solid,
    houses: Vec<Solid>, // all that stand near, the own one among them
    ways: &'a [(DVec2, Vec2, f32)],
    centres: Vec<(DVec2, f32)>, // where the yards leave room, and how far round
    door: f32, // where along the front it is
    facts: build::Facts,
    seed: u32,
    year: u16, // what people keep out there is of this year (times.rs)
    dice: Dice,
    taken: Vec<Block>, // what stands in this yard already
    big: Vec<Item>,
    small: Vec<Item>,
    solid: Vec<Block>,
    lamps: Vec<Vec3>,
    trees: Vec<grove::Planted>,
    stand_in: Vec<Item>,
}
impl Yard<'_> {
    // whether these people have such a thing. (Asked for what came or went. A fence, a shed, a bed of cabbages and a bench are as old as houses)
    fn has(&self, id: &str) -> bool {
        (worldsim::grid::hash(self.seed ^ 0x7e_a25 ^ id.len() as u32 * 0x9e3) >> 8) as f32 / 16_777_216.0 < crate::times::share(id, self.year)
    }
    // a place of the building's own (along, towards its back) from the middle of the world
    fn at(&self, u: f32, v: f32) -> DVec2 {
        self.own.at + self.own.turn(Vec2::new(u, v)).as_dvec2()
    }
    fn ground(&self, u: f32, v: f32) -> f32 {
        let p = self.at(u, v);
        land_abs(p.x, p.y).0
    }
    // may something with this footprint stand there? turn: against the building. loose: fences, which run along the borders
    fn fits(&self, u: f32, v: f32, half: Vec2, turn: f32, loose: bool) -> bool {
        let r = Vec2::from_angle(turn);
        let points = [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0f32)].map(|(a, b)| Vec2::new(u, v) + r.rotate(Vec2::new(a * half.x, b * half.y)));
        let clear = if loose { CLEAR - 0.1 } else { CLEAR };
        for q in points {
            // the way from the street to the door stays free
            if q.y < -self.own.half.y + 0.2 && (q.x - self.door).abs() < 0.85 {
                return false;
            }
            let p = self.at(q.x, q.y);
            let gap = |s: &Solid| (s.mine(p).abs() - s.half).max(Vec2::ZERO).length();
            let mine = gap(self.own);
            for s in &self.houses {
                let d = gap(s);
                // (nothing close to any house, and every bit of ground belongs to the nearest one)
                if d < clear || s.k != self.own.k && d + if loose { 0.25 } else { 0.0 } < mine {
                    return false;
                }
            }
            if self.ways.iter().any(|w| from_way(p, w) < 0.3) || self.centres.iter().any(|c| off(c.0, p).length() < c.1) || !dry(p) {
                return false;
            }
        }
        true
    }
    // whether nothing of this yard is there already, and remember that it is now
    fn take(&mut self, u: f32, v: f32, half: Vec2, turn: f32) -> bool {
        let at = self.at(u, v);
        let along = self.own.turn(Vec2::from_angle(turn));
        let r = half.length();
        if self.taken.iter().any(|b| off(b.at, at).length() < r.min(half.min_element() + 0.3) + b.half.length().min(b.half.min_element() + 0.3)) {
            return false;
        }
        self.taken.push(Block { at, along, half, foot: 0.0, top: 0.0 });
        true
    }
    fn room(&mut self, u: f32, v: f32, half: Vec2, turn: f32) -> bool {
        self.fits(u, v, half, turn, false) && self.take(u, v, half, turn)
    }
    // one shape: at (u, v), its underside `up` over the ground there
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, big: bool, shape: u32, u: f32, up: f32, v: f32, half: [f32; 3], turn: f32, col: [f32; 3], sort: u32) {
        let p = self.at(u, v);
        let along = self.own.turn(Vec2::from_angle(turn));
        let y = land_abs(p.x, p.y).0 + up;
        let seed = (self.dice.f() * 16_000_000.0) as u32;
        let tone = 0.85 + 0.3 * self.dice.f();
        let i = Item { at: [p.x as f32, y, p.y as f32], way: along.y.atan2(along.x), half, shape, colour: paint(col.map(|c| c * tone), sort), seed };
        if big { self.big.push(i) } else { self.small.push(i) }
    }
    fn block(&mut self, u: f32, v: f32, half: Vec2, turn: f32, high: f32) {
        let at = self.at(u, v);
        let foot = self.ground(u, v);
        self.solid.push(Block { at, along: self.own.turn(Vec2::from_angle(turn)), half, foot: foot - 0.3, top: foot + high });
    }

    // ---- fences, hedges and walls, panel by panel from a to b
    fn fence(&mut self, a: Vec2, b: Vec2, kind: Fence) {
        let d = b - a;
        let long = d.length();
        if long < 0.3 {
            return;
        }
        let turn = d.y.atan2(d.x);
        let n = (long / 1.8).ceil() as i32;
        let w = long / n as f32 * 0.5;
        for k in 0..n {
            let m = a + d * ((k as f32 + 0.5) / n as f32);
            if !self.fits(m.x, m.y, Vec2::new(w, 0.12), turn, true) {
                continue;
            }
            let (u, v) = (m.x, m.y);
            let step = d / long;
            match kind {
                Fence::Rails => {
                    for y in [0.45, 0.85] {
                        self.put(true, BOX, u, y, v, [w, 0.09, 0.03], turn, OLD_WOOD, BOARDS);
                    }
                    for s in [-1.0f32, 1.0] {
                        self.put(true, BOX, u + step.x * w * s, -0.1, v + step.y * w * s, [0.07, 1.15, 0.07], turn, OLD_WOOD, BOARDS);
                    }
                }
                Fence::Pickets(col) => {
                    self.put(true, BOX, u, 0.25, v, [w, 0.08, 0.02], turn, col, BOARDS);
                    self.put(true, BOX, u, 0.70, v, [w, 0.08, 0.02], turn, col, BOARDS);
                    let np = (w * 2.0 / 0.22).floor().max(1.0) as i32;
                    for i in 0..np {
                        let t = ((i as f32 + 0.5) / np as f32 * 2.0 - 1.0) * w;
                        self.put(false, BOX, u + step.x * t, 0.0, v + step.y * t, [0.04, 0.98, 0.015], turn, col, PLAIN);
                    }
                    for s in [-1.0f32, 1.0] {
                        self.put(true, BOX, u + step.x * w * s, -0.1, v + step.y * w * s, [0.06, 1.2, 0.06], turn, col, BOARDS);
                    }
                }
                Fence::Wall => {
                    // (weathered: duller and darker than the stone fresh from the quarry)
                    let rock = stone(self.facts.land.rock).map(|c| c * 0.55 + 0.03);
                    self.put(true, BOX, u, -0.25, v, [w, 0.85, 0.14], turn, rock, STONE);
                    self.put(true, BOX, u, 0.60, v, [w + 0.01, 0.07, 0.17], turn, rock.map(|c| c * 1.15), STONE);
                }
                Fence::Hedge => {
                    let col = LEAF[2];
                    self.put(true, BOX, u, -0.1, v, [w, 0.85, 0.26], turn, col, LEAVES);
                    for i in 0..(w * 4.0) as i32 {
                        let t = -w + (i as f32 + 0.5) * 0.5;
                        let (r, h) = (self.dice.in_(0.30, 0.40), self.dice.in_(0.55, 0.72));
                        self.put(true, BLOB, u + step.x * t, h, v + step.y * t, [r, r * 1.3, r], turn, col, LEAVES);
                    }
                }
            }
            self.block(u, v, Vec2::new(w, if matches!(kind, Fence::Hedge) { 0.3 } else { 0.12 }), turn, 1.0);
        }
    }
    // one half of the gate at a front door: its post at (u, v), `s` to which side of the way in it hangs, made to go with the fence.
    // It stands open into the yard: nobody has to open it to come home
    fn gate(&mut self, u: f32, v: f32, s: f32, kind: Fence) {
        if !self.fits(u, v, Vec2::splat(0.07), 0.0, true) {
            return;
        }
        let (col, iron) = match kind {
            Fence::Pickets(col) => (col, false),
            // (by a wall, those who can afford it hang iron)
            Fence::Wall if self.facts.wealth > 0.45 => (IRON, true),
            _ => (OLD_WOOD, false),
        };
        let sort = if iron { DARK } else { BOARDS };
        self.put(true, BOX, u, -0.1, v, [0.075, 1.4, 0.075], 0.0, col, sort);
        self.put(true, BOX, u, 1.3, v, [0.095, 0.08, 0.095], 0.0, col, sort);
        // a little past square, so that the way in stays as wide as the posts stand
        let out = self.dice.in_(0.02, 0.28);
        let dir = Vec2::new(s * out.sin(), out.cos());
        let turn = dir.y.atan2(dir.x);
        let hinge = Vec2::new(u - s * 0.06, v);
        let end = hinge + dir * 0.84;
        if !self.fits(end.x, end.y, Vec2::splat(0.02), 0.0, true) {
            return;
        }
        let mid = hinge + dir * 0.45;
        for up in [0.28, 0.92] {
            self.put(true, BOX, mid.x, up, mid.y, [0.39, 0.09, 0.028], turn, col, sort);
        }
        // bars of iron stand close and thin, boards wider apart
        let (n, wide, high) = if iron { (6, 0.016, 1.1) } else { (4, 0.05, 0.98) };
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let q = hinge + dir * (0.06 + 0.78 * t);
            // (the tops rise to the middle of the two halves)
            self.put(false, BOX, q.x, 0.08, q.y, [wide, high + 0.18 * t, 0.018], turn, col, if iron { DARK } else { PLAIN });
        }
        self.block(mid.x, mid.y, Vec2::new(0.42, 0.05), turn, 1.0);
    }
    // ---- single things. Each looks for room itself and says nothing if there is none
    fn tree(&mut self, u: f32, v: f32) {
        if !self.room(u, v, Vec2::splat(0.9), 0.0) {
            return;
        }
        // (planted when the house was built: the older, the larger)
        let age = ((300 - self.facts.year) as f32 / 120.0).clamp(0.0, 1.0);
        let high = self.dice.in_(3.5, 4.5) + 2.5 * age;
        self.trees.push(grove::Planted { at: self.at(u, v), high, seed: (self.dice.f() * 16_000_000.0) as u32 });
        // the same from a few balls, where there is no forest to take it from
        let from = self.big.len();
        let crown = high * 0.3;
        self.put(true, ROUND, u, -0.2, v, [0.13, high * 0.5, 0.13], 0.0, WOOD, BOARDS);
        let col = self.dice.of(&LEAF);
        for k in 0..9 {
            let a = k as f32 * 2.4 + self.dice.f();
            let (far, r) = (crown * self.dice.in_(0.2, 0.75), crown * self.dice.in_(0.34, 0.55));
            let up = high * 0.4 + crown * self.dice.in_(0.0, 1.2);
            self.put(true, BLOB, u + a.cos() * far, up, v + a.sin() * far, [r, r * 1.4, r], a, col, LEAVES);
        }
        let balls = self.big.split_off(from);
        self.stand_in.extend(balls);
        self.block(u, v, Vec2::splat(0.2), 0.0, 2.0);
    }
    fn beds(&mut self, u: f32, v: f32, half: Vec2) {
        if !self.room(u, v, half, 0.0) {
            return;
        }
        let rows = (half.y * 2.0 / 0.55).floor().max(1.0) as i32;
        let crop = self.dice.f();
        for r in 0..rows {
            let z = v - half.y + (r as f32 + 0.5) * half.y * 2.0 / rows as f32;
            self.put(true, BOX, u, -0.1, z, [half.x, 0.2, 0.2], 0.0, EARTH, SOIL);
            let col = self.dice.of(&LEAF);
            let size = self.dice.in_(0.09, 0.17);
            let n = (half.x * 2.0 / (size * 2.3)).floor() as i32;
            for i in 0..n {
                let x = u - half.x + (i as f32 + 0.5) * half.x * 2.0 / n as f32;
                // bean poles in one row of some gardens
                if crop < 0.3 && r == rows - 1 {
                    if i % 3 == 0 {
                        self.put(false, BOX, x, 0.0, z, [0.02, 1.5, 0.02], 0.0, OLD_WOOD, PLAIN);
                        self.put(false, BLOB, x, 0.25, z, [0.16, 1.0, 0.16], 0.0, col, LEAVES);
                    }
                    continue;
                }
                self.put(false, BLOB, x, 0.04, z, [size, size * 1.2, size], x, col, LEAVES);
            }
        }
    }
    fn flowers(&mut self, u: f32, v: f32, half_long: f32) {
        let half = Vec2::new(half_long, 0.25);
        if !self.room(u, v, half, 0.0) {
            return;
        }
        self.put(true, BOX, u, -0.1, v, [half.x, 0.18, half.y], 0.0, EARTH, SOIL);
        let col = self.dice.of(&FLOWER);
        for _ in 0..(half_long * 14.0) as i32 {
            let (du, dv) = (self.dice.in_(-half.x, half.x), self.dice.in_(-0.18, 0.18));
            self.put(false, BLOB, u + du, 0.05, v + dv, [0.09, 0.2, 0.09], du, LEAF[1], LEAVES);
            self.put(false, BLOB, u + du, 0.22, v + dv, [0.055, 0.09, 0.055], du, col, PLAIN);
        }
    }
    fn shed(&mut self, u: f32, v: f32, turn: f32) -> bool {
        let half = Vec2::new(self.dice.in_(1.0, 1.5), self.dice.in_(0.8, 1.1));
        if !self.room(u, v, half + 0.15, turn) {
            return false;
        }
        let high = self.dice.in_(1.8, 2.2);
        let col = self.dice.of(&[OLD_WOOD, WOOD, [0.20, 0.07, 0.04], [0.10, 0.12, 0.09]]);
        self.put(true, BOX, u, -0.3, v, [half.x, high + 0.3, half.y], turn, col, BOARDS);
        let roof = self.dice.of(&[[0.07, 0.07, 0.075], [0.16, 0.06, 0.04], [0.22, 0.17, 0.09]]);
        let rise = self.dice.in_(0.5, 0.8);
        self.put(true, GABLE, u, high, v, [half.x + 0.18, rise, half.y + 0.18], turn, roof, BOARDS);
        let r = Vec2::from_angle(turn);
        let door = Vec2::new(u, v) + r.rotate(Vec2::new(half.x * 0.3, -half.y - 0.02));
        self.put(false, BOX, door.x, 0.0, door.y, [0.42, 1.65, 0.02], turn, IRON.map(|c| c * 2.0), BOARDS);
        self.block(u, v, half, turn, high);
        true
    }
    fn woodpile(&mut self, u: f32, v: f32, turn: f32, long: f32) {
        if !self.has("woodpile") {
            return;
        }
        let half = Vec2::new(long, 0.32);
        if !self.room(u, v, half, turn) {
            return;
        }
        let high = self.dice.in_(0.7, 1.25);
        self.put(true, BOX, u, -0.1, v, [long, high, 0.3], turn, [0.26, 0.17, 0.085], LOGS);
        self.put(false, BOX, u, high - 0.1, v, [long + 0.08, 0.06, 0.38], turn, OLD_WOOD, BOARDS);
        self.block(u, v, half, turn, high);
    }
    fn barrel(&mut self, u: f32, v: f32) {
        if !self.has("rain_barrel") {
            return;
        }
        if !self.room(u, v, Vec2::splat(0.34), 0.0) {
            return;
        }
        let col = self.dice.of(&[WOOD, OLD_WOOD, [0.09, 0.05, 0.03]]);
        self.put(false, ROUND, u, -0.02, v, [0.32, 0.86, 0.32], 0.0, col, BOARDS);
        for y in [0.16, 0.66] {
            self.put(false, ROUND, u, y, v, [0.335, 0.05, 0.335], 0.0, IRON, DARK);
        }
        self.block(u, v, Vec2::splat(0.3), 0.0, 0.85);
    }
    fn crates(&mut self, u: f32, v: f32, turn: f32) {
        if !self.room(u, v, Vec2::new(0.8, 0.45), turn) {
            return;
        }
        let r = Vec2::from_angle(turn);
        for (x, y, h) in [(-0.4, 0.0, 0.32), (0.38, 0.0, 0.26), (-0.3, 0.64, 0.24)] {
            let q = Vec2::new(u, v) + r.rotate(Vec2::new(x, 0.0));
            let skew = turn + self.dice.in_(-0.2, 0.2);
            self.put(false, BOX, q.x, y - if y == 0.0 { 0.02 } else { 0.0 }, q.y, [h, h * 2.0, h], skew, [0.30, 0.20, 0.10], BOARDS);
        }
        self.block(u, v, Vec2::new(0.75, 0.35), turn, 0.8);
    }
    fn bench(&mut self, u: f32, v: f32, turn: f32) {
        if !self.room(u, v, Vec2::new(0.8, 0.25), turn) {
            return;
        }
        let r = Vec2::from_angle(turn);
        self.put(false, BOX, u, 0.42, v, [0.8, 0.07, 0.2], turn, WOOD, BOARDS);
        let back = Vec2::new(u, v) + r.rotate(Vec2::new(0.0, 0.19));
        self.put(false, BOX, back.x, 0.68, back.y, [0.8, 0.22, 0.025], turn, WOOD, BOARDS);
        for x in [-0.68, 0.68] {
            let q = Vec2::new(u, v) + r.rotate(Vec2::new(x, 0.0));
            self.put(false, BOX, q.x, -0.05, q.y, [0.05, 0.47, 0.18], turn, OLD_WOOD, BOARDS);
        }
        self.block(u, v, Vec2::new(0.8, 0.22), turn, 0.5);
    }
    fn washing(&mut self, u: f32, v: f32, turn: f32, small: bool) {
        if !self.has("washing_line") {
            return;
        }
        let half = Vec2::new(1.9, 0.3);
        if !self.room(u, v, half, turn) {
            return;
        }
        let r = Vec2::from_angle(turn);
        for x in [-1.85, 1.85] {
            let q = Vec2::new(u, v) + r.rotate(Vec2::new(x, 0.0));
            self.put(true, BOX, q.x, -0.1, q.y, [0.05, 1.95, 0.05], turn, OLD_WOOD, BOARDS);
            self.block(q.x, q.y, Vec2::splat(0.07), turn, 1.8);
        }
        self.put(false, BOX, u, 1.76, v, [1.85, 0.015, 0.008], turn, IRON, DARK);
        let mut x = -1.65;
        while x < 1.4 {
            let w = if small && self.dice.f() < 0.5 { self.dice.in_(0.1, 0.17) } else { self.dice.in_(0.18, 0.42) };
            let hang = self.dice.in_(w * 1.2, (w * 2.8).min(1.1));
            let q = Vec2::new(u, v) + r.rotate(Vec2::new(x + w, 0.0));
            let col = self.dice.of(&CLOTHES);
            self.put(false, BOX, q.x, 1.76 - hang, q.y, [w, hang, 0.012], turn, col, CLOTH);
            x += w * 2.0 + self.dice.in_(0.06, 0.2);
        }
    }
    fn well(&mut self, u: f32, v: f32) -> bool {
        if !self.has("well") {
            return false;
        }
        if !self.room(u, v, Vec2::splat(0.85), 0.0) {
            return false;
        }
        well(&mut |shape, x, y, z, half, col, sort| self.put(true, shape, u + x, y, v + z, half, 0.0, col, sort));
        self.block(u, v, Vec2::splat(0.75), 0.0, 1.0);
        true
    }
    fn hay(&mut self, u: f32, v: f32) {
        if !self.has("haystack") {
            return;
        }
        let r = self.dice.in_(0.9, 1.4);
        if !self.room(u, v, Vec2::splat(r), 0.0) {
            return;
        }
        self.put(true, ROUND, u, -0.2, v, [r, r * 1.1, r], 0.0, HAY, STRAW);
        self.put(true, CONE, u, r * 0.9 - 0.05, v, [r * 1.08, r * 1.2, r * 1.08], 0.0, HAY.map(|c| c * 0.85), STRAW);
        self.block(u, v, Vec2::splat(r * 0.85), 0.0, r);
    }
    fn heap(&mut self, u: f32, v: f32, col: [f32; 3], sort: u32) {
        let r = self.dice.in_(0.9, 1.6);
        if !self.room(u, v, Vec2::splat(r), 0.0) {
            return;
        }
        self.put(true, CONE, u, -0.15, v, [r, r * 0.85, r], 0.0, col, sort);
        for _ in 0..4 {
            let (du, dv, s) = (self.dice.in_(-r, r) * 0.8, self.dice.in_(-r, r) * 0.8, self.dice.in_(0.12, 0.3));
            self.put(false, BLOB, u + du, -0.05, v + dv, [s, s, s], du, col, sort);
        }
        self.block(u, v, Vec2::splat(r * 0.7), 0.0, r * 0.7);
    }
    fn cart(&mut self, u: f32, v: f32, turn: f32, load: Option<([f32; 3], u32)>) {
        if !self.has("cart") {
            return;
        }
        if !self.room(u, v, Vec2::new(1.6, 0.85), turn) {
            return;
        }
        let r = Vec2::from_angle(turn);
        let at = |x: f32, z: f32| Vec2::new(u, v) + r.rotate(Vec2::new(x, z));
        let col = self.dice.of(&[WOOD, OLD_WOOD, [0.07, 0.11, 0.10], [0.20, 0.07, 0.04]]);
        self.put(true, BOX, u, 0.55, v, [1.05, 0.08, 0.62], turn, col, BOARDS);
        for s in [-1.0f32, 1.0] {
            let q = at(0.0, s * 0.62);
            self.put(true, BOX, q.x, 0.63, q.y, [1.05, 0.34, 0.035], turn, col, BOARDS);
            let w = at(-0.15, s * 0.74);
            self.put(true, WHEEL, w.x, 0.0, w.y, [0.55, 1.1, 0.05], turn, WOOD, BOARDS);
            self.put(false, WHEEL, w.x, 0.43, w.y, [0.12, 0.24, 0.08], turn, IRON, DARK);
            let shaft = at(1.6, s * 0.4);
            self.put(false, BOX, shaft.x, 0.52, shaft.y, [0.6, 0.07, 0.035], turn, col, BOARDS);
        }
        let e = at(-1.05, 0.0);
        self.put(true, BOX, e.x, 0.63, e.y, [0.035, 0.34, 0.6], turn, col, BOARDS);
        if let Some((c, sort)) = load {
            for x in [-0.55, 0.15, 0.65] {
                let q = at(x, self.dice.in_(-0.2, 0.2));
                self.put(true, BLOB, q.x, 0.55, q.y, [0.45, 0.62, 0.45], turn + x, c, sort);
            }
        }
        self.block(u, v, Vec2::new(1.2, 0.75), turn, 1.0);
    }
    // planks or blocks of stone, stacked
    fn stack(&mut self, u: f32, v: f32, turn: f32, stone: bool) {
        let half = Vec2::new(1.3, 0.6);
        if !self.room(u, v, half, turn) {
            return;
        }
        let (col, sort, high) = if stone { (ROCK, STONE, 0.34) } else { ([0.34, 0.23, 0.11], BOARDS, 0.14) };
        let n = self.dice.in_(2.0, 5.0) as i32;
        for k in 0..n {
            let x = self.dice.in_(-0.12, 0.12);
            let q = Vec2::new(u, v) + Vec2::from_angle(turn).rotate(Vec2::new(x, 0.0));
            self.put(k == 0, BOX, q.x, k as f32 * (high + 0.02) - 0.02, q.y, [1.2 - k as f32 * 0.06, high, 0.55 - k as f32 * 0.04], turn, col, sort);
        }
        self.block(u, v, half, turn, n as f32 * high);
    }
    // a post with a board on an arm, in front of a business
    fn sign(&mut self, u: f32, v: f32, col: [f32; 3]) {
        if !self.room(u, v, Vec2::splat(0.2), 0.0) {
            return;
        }
        self.put(true, BOX, u, -0.2, v, [0.07, 2.9, 0.07], 0.0, WOOD, BOARDS);
        self.put(true, BOX, u + 0.45, 2.5, v, [0.45, 0.07, 0.04], 0.0, IRON, DARK);
        self.put(true, BOX, u + 0.52, 1.75, v, [0.42, 0.66, 0.035], 0.0, col, BOARDS);
        self.put(false, BOX, u + 0.52, 1.93, v, [0.24, 0.3, 0.042], 0.0, WHITE, PLAIN);
        self.block(u, v, Vec2::splat(0.1), 0.0, 2.4);
    }
    // a low board on a post, in front of a house nobody lives in
    fn notice(&mut self, u: f32, v: f32, col: [f32; 3]) -> bool {
        if !self.room(u, v, Vec2::splat(0.2), 0.0) {
            return false;
        }
        self.put(true, BOX, u, -0.2, v, [0.045, 1.75, 0.045], 0.0, WOOD, BOARDS);
        self.put(true, BOX, u, 0.95, v - 0.06, [0.36, 0.5, 0.022], 0.0, WHITE, PLAIN);
        self.put(false, BOX, u, 1.27, v - 0.085, [0.36, 0.18, 0.012], 0.0, col, PLAIN);
        self.block(u, v, Vec2::splat(0.1), 0.0, 1.5);
        true
    }
    fn lamp(&mut self, u: f32, v: f32) {
        if !self.has("yard_lamp") {
            return;
        }
        if !self.room(u, v, Vec2::splat(0.2), 0.0) {
            return;
        }
        let y = self.ground(u, v);
        let p = self.at(u, v);
        self.lamps.push(Vec3::new(p.x as f32, y + 2.86, p.y as f32));
        lamp(&mut |shape, _, up, _, half, col, sort| self.put(true, shape, u, up, v, half, 0.0, col, sort));
        self.block(u, v, Vec2::splat(0.1), 0.0, 2.8);
    }
}
#[derive(Clone, Copy)]
enum Fence {
    Rails,
    Pickets([f32; 3]),
    Wall,
    Hedge,
}
// the pieces of a well and of a lamp post, round a place: (shape, x, up, z, half, colour, surface)
fn well(put: &mut dyn FnMut(u32, f32, f32, f32, [f32; 3], [f32; 3], u32)) {
    put(ROUND, 0.0, -0.3, 0.0, [0.75, 1.15, 0.75], ROCK, STONE);
    put(ROUND, 0.0, 0.83, 0.0, [0.55, 0.035, 0.55], [0.012, 0.02, 0.028], DARK);
    for x in [-0.7, 0.7] {
        put(BOX, x, 0.0, 0.0, [0.07, 2.1, 0.07], WOOD, BOARDS);
    }
    put(BOX, 0.0, 1.55, 0.0, [0.66, 0.1, 0.05], WOOD, BOARDS);
    put(GABLE, 0.0, 2.05, 0.0, [0.95, 0.5, 0.75], [0.16, 0.06, 0.04], BOARDS);
    put(ROUND, 0.15, 1.15, 0.0, [0.14, 0.22, 0.14], OLD_WOOD, BOARDS);
}
fn lamp(put: &mut dyn FnMut(u32, f32, f32, f32, [f32; 3], [f32; 3], u32)) {
    put(ROUND, 0.0, -0.2, 0.0, [0.11, 0.55, 0.11], IRON, DARK);
    put(ROUND, 0.0, 0.3, 0.0, [0.045, 2.4, 0.045], IRON, DARK);
    put(BOX, 0.0, 2.68, 0.0, [0.13, 0.36, 0.13], [0.45, 0.42, 0.30], GLASS);
    put(CONE, 0.0, 3.02, 0.0, [0.22, 0.2, 0.22], IRON, DARK);
}

// the colour of the stone at hand (build.rs); clay and gravel: brick
fn stone(rock: u8) -> [f32; 3] {
    match rock {
        build::GRANITE => [0.27, 0.20, 0.17],
        build::GNEISS => ROCK,
        build::SLATE => [0.085, 0.095, 0.11],
        build::SANDSTONE => [0.34, 0.21, 0.10],
        build::LIMESTONE => [0.45, 0.42, 0.33],
        build::BASALT => [0.055, 0.052, 0.05],
        _ => [0.27, 0.09, 0.05],
    }
}
// ---------------------------------------------------------------- who has what
// what is known of who lives in a home
#[derive(Default)]
struct Who {
    trades: Vec<usize>,
    child: bool,
    old: bool,
    people: usize,
    empty: Option<Empty>, // nobody lives there
}
// what the board in front of an empty house says: red, it is for sale; blue, it is to let. None: it is nobody's
#[derive(Clone, Copy, PartialEq, Debug)]
struct Empty {
    years: f32,
    board: Option<[f32; 3]>,
}
const FOR_SALE: [f32; 3] = [0.42, 0.045, 0.03];
const TO_LET: [f32; 3] = [0.04, 0.12, 0.34];
fn who(book: Option<&Book>, home: u32) -> Who {
    let mut w = Who::default();
    let Some(b) = book.filter(|b| (home as usize) < b.homes) else { return w };
    for &p in b.lives(home) {
        w.people += 1;
        let age = b.age(p, b.today);
        w.child |= age < 13;
        w.old |= age >= 62;
        if let Some(f) = b.works_at(p, b.today) {
            w.trades.push(b.trade(f));
        }
    }
    let h = b.held(home);
    w.empty = h.empty.map(|since| Empty {
        years: (b.today - since) as f32 / 365.0,
        board: b.to_let(home).map(|let_| if let_ { TO_LET } else { FOR_SALE }),
    });
    w
}
fn home_yard(y: &mut Yard, w: &Who) {
    let h = y.own.half;
    let (big, poor) = (y.facts.wealth > 0.6, y.facts.wealth < 0.28);
    let wooded = y.facts.land.wood > 0.45;
    let gentle = w.trades.iter().any(|t| [DOCTOR, TEACHER, OFFICE, CHEMIST, HOSPITAL, HALL].contains(t));
    let side = if y.dice.f() < 0.5 { 1.0 } else { -1.0 };
    let (front, back, edge) = (-h.y - 2.45, h.y + y.dice.in_(5.0, 6.8), h.x + y.dice.in_(1.5, 2.4));
    // ---- the fence round it
    let fence = match () {
        _ if gentle => y.dice.of(&[Fence::Hedge, Fence::Pickets(WHITE), Fence::Wall]),
        _ if big => y.dice.of(&[Fence::Wall, Fence::Hedge, Fence::Pickets(WHITE), Fence::Pickets(WOOD)]),
        _ if poor => Fence::Rails,
        _ if y.facts.land.rain > 1100.0 && y.dice.f() < 0.5 => Fence::Hedge,
        _ if y.facts.land.rock != build::GRAVEL && y.facts.land.wood < 0.2 && y.dice.f() < 0.6 => Fence::Wall,
        _ => y.dice.of(&[Fence::Pickets(OLD_WOOD), Fence::Rails, Fence::Hedge, Fence::Pickets(WHITE), Fence::Pickets([0.08, 0.14, 0.10])]),
    };
    // (some stand open to the street, some at the back or at one side)
    let open = y.dice.f();
    let shut_front = y.dice.f() < if poor { 0.35 } else { 0.72 };
    if shut_front {
        let gate = y.door;
        y.fence(Vec2::new(-edge, front), Vec2::new(gate - 0.9, front), fence);
        y.fence(Vec2::new(gate + 0.9, front), Vec2::new(edge, front), fence);
        for s in [-1.0f32, 1.0] {
            y.gate(gate + s * 0.95, front, s, fence);
        }
    }
    let round = if y.dice.f() < 0.5 { fence } else { Fence::Rails };
    for s in [-1.0f32, 1.0] {
        if !(open < 0.3 && s == side) {
            let from = if shut_front { front } else { h.y * 0.4 };
            y.fence(Vec2::new(s * edge, from), Vec2::new(s * edge, back), round);
        }
    }
    if !(0.3..0.55).contains(&open) {
        y.fence(Vec2::new(-edge, back), Vec2::new(edge, back), round);
    }
    let door = y.door;
    // ---- nobody lives here: a board, and what was left standing behind
    if let Some(e) = w.empty {
        if let Some(col) = e.board {
            // where there is room for it between the house and the street
            let _ = [1.7f32, -1.7, 2.6, -2.6, 3.6, -3.6].iter().any(|u| [1.9f32, 1.2, 0.7].iter().any(|v| y.notice(door + side * u, -h.y - v, col)));
        }
        for _ in 0..if e.years < 2.0 { 5 } else { 3 } {
            let (u, v) = (y.dice.in_(-edge + 1.0, edge - 1.0), y.dice.in_(h.y + 1.6, back - 0.8));
            if y.dice.f() < 0.6 { y.tree(u, v) } else { y.shed(u, back - 1.4, 0.0); }
        }
        if e.years < 1.0 {
            y.barrel(side * (h.x - 0.3), h.y + 1.55);
        }
        return;
    }
    // ---- by the front door
    if w.old || y.dice.f() < 0.25 {
        let u = door + side * 1.9;
        y.bench(u, -h.y - 1.45, 0.0);
    }
    if gentle || y.dice.f() < 0.45 {
        for s in [-1.0f32, 1.0] {
            y.flowers(door + s * 2.6, -h.y - 1.5, 1.1);
        }
    }
    if y.dice.f() < 0.35 {
        y.barrel(side * (h.x - 0.2), -h.y - 1.55);
    }
    // ---- what the work brings home
    for &t in &w.trades {
        let u = side * y.dice.in_(-h.x, h.x);
        let v = h.y + y.dice.in_(2.0, 4.5);
        match t {
            FARM | HERDS => { y.hay(u, v); y.cart(-u, v, 0.0, Some((HAY, STRAW))); }
            MINE | COLLIERY => { y.heap(u, v, [0.012, 0.012, 0.014], DARK); y.barrel(-side * (h.x + 1.35), h.y * 0.4); }
            WOODS | JOINER => { y.woodpile(u, v, 0.0, 1.8); y.stack(-u, v + 1.0, 0.0, false); }
            QUARRY | BUILDER => y.stack(u, v, 0.3, y.own.k % 2 == 0),
            CARTER => y.cart(u, v, 0.2, None),
            BOATS => {
                y.crates(u, v, 0.0);
                if y.room(-u, v, Vec2::new(1.4, 0.3), 0.0) {
                    // nets hung up to dry
                    for x in [-1.3, 1.3] {
                        y.put(true, BOX, -u + x, -0.1, v, [0.05, 1.9, 0.05], 0.0, OLD_WOOD, BOARDS);
                    }
                    y.put(true, BOX, -u, 0.55, v, [1.3, 1.1, 0.015], 0.0, [0.10, 0.09, 0.06], STRAW);
                }
            }
            SMITH | ENGINES | GARAGE => { y.barrel(u, v); y.barrel(u + 0.75, v + 0.2); y.stack(-u, v, 0.0, false); }
            BREWER | INN => { y.barrel(u, v); y.barrel(u + 0.72, v); y.barrel(u + 0.36, v + 0.66); }
            BAKER => y.woodpile(u, v, 0.0, 1.2),
            WEAVER => y.washing(u, v, 0.0, false),
            SHOP => y.crates(u, v, 0.4),
            _ => {}
        }
    }
    // ---- the rest of the ground behind
    let mut things: Vec<u8> = vec![0, 1, 2, 3, 4, 5, 6, 1];
    if wooded {
        things.push(3);
    }
    for i in (1..things.len()).rev() {
        things.swap(i, (y.dice.f() * (i + 1) as f32) as usize % (i + 1));
    }
    let many = if poor { 6 } else { 8 };
    for &what in things.iter().take(many) {
        // (a few tries: the ground behind is not the same everywhere)
        for _ in 0..6 {
            let u = y.dice.in_(-edge + 1.0, edge - 1.0);
            let v = y.dice.in_(h.y + 1.6, back - 0.8);
            let before = y.taken.len();
            match what {
                0 => { let half = Vec2::new(y.dice.in_(1.2, 2.4), y.dice.in_(0.7, 1.5)); y.beds(u, v, half) }
                1 => y.tree(u, v),
                2 => { let turn = y.dice.of(&[0.0, 1.5708, -1.5708]); y.shed(u, back - 1.4, turn); }
                3 => { let long = y.dice.in_(0.8, 1.6); y.woodpile(u, v, 0.0, long) }
                4 => y.washing(u, v, 0.0, w.child),
                5 => if !gentle && y.dice.f() < 0.45 { y.well(u, v); } else { y.tree(u, v) },
                _ => { let half = Vec2::new(y.dice.in_(1.0, 1.8), 0.8); y.beds(u, v, half) }
            }
            if y.taken.len() > before {
                break;
            }
        }
    }
    // ---- along the front (what leans on a wall is the building's own: build.rs)
    y.barrel(side * (h.x - 0.3), h.y + 1.55);
    if !poor {
        for s in [-1.0f32, 1.0] {
            if y.dice.f() < 0.6 {
                let u = door + s * y.dice.in_(3.6, 4.4);
                y.flowers(u, -h.y - 1.5, 0.5);
            }
        }
    }
    // ---- the strips at the ends of the house
    for s in [-1.0f32, 1.0] {
        let u = s * (h.x + 1.55);
        match (y.dice.f() * 5.0) as u32 {
            0 => y.flowers(u, h.y * 0.5, 0.4),
            1 => y.barrel(u, h.y - 0.6),
            2 => y.tree(s * (h.x + 2.0), h.y + 1.0),
            3 => y.beds(s * (h.x + 1.8), 0.0, Vec2::new(0.6, 1.6)),
            _ => {}
        }
    }
}
fn firm_yard(y: &mut Yard, trade: usize, staff: usize) {
    let h = y.own.half;
    let side = if y.dice.f() < 0.5 { 1.0 } else { -1.0 };
    // the colour of its sign, as on the map
    let col = towns::SORTS[match trade { FARM | HERDS | BOATS | WOODS => 0, SHOP | INN | CARTER | OFFICE | GARAGE => 2, DOCTOR | HOSPITAL | TEACHER | HALL => 3, _ => 1 }];
    let front = -h.y - 1.6;
    y.sign(y.door + side * 1.7, -h.y - 1.9, col);
    let back = h.y + 6.8; // (fields begin 7 m from a house)
    let edge = h.x + 2.2;
    // what stands out in front
    match trade {
        INN => {
            for s in [-1.0f32, 1.0] {
                y.bench(y.door + s * 3.2, front, 0.0);
                y.barrel(y.door + s * 4.6, front);
            }
            y.lamp(y.door - side * 1.6, -h.y - 1.9);
        }
        SHOP | BAKER | CHEMIST => {
            y.crates(y.door - side * 2.7, front, 0.0);
            y.barrel(y.door + side * 3.0, front);
            y.bench(y.door - side * 4.4, front, 0.0);
        }
        HOSPITAL | HALL | OFFICE | TEACHER | DOCTOR => {
            for s in [-1.0f32, 1.0] {
                y.lamp(y.door + s * 2.3, -h.y - 2.1);
                y.flowers(y.door + s * 4.2, front, 1.2);
                y.fence(Vec2::new(y.door + s * 0.9, -h.y - 2.5), Vec2::new(y.door + s * edge.max(3.0), -h.y - 2.5), if trade == TEACHER { Fence::Pickets(WHITE) } else { Fence::Wall });
                y.bench(y.door + s * 6.2, front, 0.0);
            }
        }
        _ => {
            // what it works with stands out at the front too, so that the street tells the trade
            let front = -h.y - 2.0;
            for (k, s) in [side, -side, side, -side].into_iter().enumerate() {
                let u = y.door + s * (2.6 + 1.5 * (k / 2) as f32 + y.dice.in_(0.0, 0.6));
                if u.abs() > h.x + 1.0 {
                    continue;
                }
                match trade {
                    FARM | HERDS => if k % 2 == 0 { y.cart(u, front, 0.0, Some((HAY, STRAW))) } else { y.barrel(u, front) },
                    BOATS => if k % 2 == 0 { y.crates(u, front, 0.0) } else { y.barrel(u, front) },
                    WOODS => y.woodpile(u, front, 0.0, 1.1),
                    QUARRY => y.stack(u, front, 0.0, true),
                    BUILDER => y.stack(u, front, 0.0, k % 2 == 0),
                    JOINER => y.stack(u, front, 0.0, false),
                    MINE | COLLIERY | PLANT => if k < 2 { y.cart(u, front, 0.0, Some(([0.012, 0.012, 0.014], DARK))) } else { y.barrel(u, front) },
                    CARTER => y.cart(u, front, 0.0, None),
                    WEAVER => y.crates(u, front, 0.0),
                    _ => y.barrel(u, front),
                }
            }
        }
    }
    match trade {
        FARM | HERDS => {
            for s in [-1.0f32, 1.0] {
                y.fence(Vec2::new(s * edge, -h.y), Vec2::new(s * edge, back), Fence::Rails);
            }
            y.fence(Vec2::new(-edge, back), Vec2::new(edge, back), Fence::Rails);
        }
        HOSPITAL | TEACHER | HALL | OFFICE | DOCTOR => {
            for s in [-1.0f32, 1.0] {
                y.fence(Vec2::new(s * edge, -h.y - 2.5), Vec2::new(s * edge, back), Fence::Hedge);
            }
        }
        _ => {
            for s in [-1.0f32, 1.0] {
                y.fence(Vec2::new(s * edge, 0.0), Vec2::new(s * edge, back), Fence::Rails);
            }
        }
    }
    // the yard behind: as much as there are people at work, within what fits
    let n = 8 + staff.min(30) / 2;
    for _ in 0..n * 3 {
        // (behind, and at the ends of the house)
        let (u, v) = if y.dice.f() < 0.35 { (y.dice.of(&[-1.0f32, 1.0]) * (h.x + y.dice.in_(1.7, 3.6)), y.dice.in_(-h.y, h.y)) } else { (y.dice.in_(-edge - 1.0, edge + 1.0), h.y + y.dice.in_(1.8, 5.6)) };
        let turn = y.dice.of(&[0.0, 1.5708, 0.35, -0.35]);
        let one = y.dice.f();
        match trade {
            FARM => if one < 0.4 { y.hay(u, v) } else if one < 0.65 { y.cart(u, v, turn, Some((HAY, STRAW))) } else if one < 0.8 { y.shed(u, v, turn); } else { y.beds(u, v, Vec2::new(2.0, 1.2)) },
            HERDS => if one < 0.5 { y.hay(u, v) } else if one < 0.7 { y.fence(Vec2::new(u - 2.0, v), Vec2::new(u + 2.0, v), Fence::Rails) } else if one < 0.85 { y.barrel(u, v) } else { y.shed(u, v, turn); },
            BOATS => if one < 0.5 { y.crates(u, v, turn) } else if one < 0.8 { y.barrel(u, v) } else { y.shed(u, v, turn); },
            WOODS => if one < 0.6 { y.woodpile(u, v, turn, 2.0) } else if one < 0.8 { y.stack(u, v, turn, false) } else { y.cart(u, v, turn, Some((WOOD, BOARDS))) },
            QUARRY => if one < 0.55 { y.stack(u, v, turn, true) } else if one < 0.8 { y.heap(u, v, ROCK, STONE) } else { y.cart(u, v, turn, Some((ROCK, STONE))) },
            BUILDER => if one < 0.35 { y.stack(u, v, turn, true) } else if one < 0.7 { y.stack(u, v, turn, false) } else if one < 0.85 { y.heap(u, v, [0.42, 0.30, 0.14], STRAW) } else { y.cart(u, v, turn, None) },
            MINE | COLLIERY | PLANT => if one < 0.55 { y.heap(u, v, if trade == MINE { [0.10, 0.055, 0.035] } else { [0.012, 0.012, 0.014] }, DARK) } else if one < 0.75 { y.cart(u, v, turn, Some(([0.012, 0.012, 0.014], DARK))) } else if one < 0.9 { y.stack(u, v, turn, false) } else { y.barrel(u, v) },
            JOINER => if one < 0.6 { y.stack(u, v, turn, false) } else if one < 0.8 { y.woodpile(u, v, turn, 1.2) } else { y.shed(u, v, turn); },
            SMITH | ENGINES | GARAGE => if one < 0.35 { y.barrel(u, v) } else if one < 0.55 { y.crates(u, v, turn) } else if one < 0.7 { y.heap(u, v, [0.03, 0.025, 0.022], DARK) } else if one < 0.85 { y.cart(u, v, turn, None) } else { y.shed(u, v, turn); },
            BREWER | INN => if one < 0.65 { y.barrel(u, v) } else if one < 0.8 { y.tree(u, v) } else if one < 0.9 { y.crates(u, v, turn) } else { y.cart(u, v, turn, None) },
            BAKER => if one < 0.45 { y.woodpile(u, v, turn, 1.3) } else if one < 0.65 { y.crates(u, v, turn) } else if one < 0.8 { y.barrel(u, v) } else { y.shed(u, v, turn); },
            WEAVER => if one < 0.6 { y.washing(u, v, 0.0, false) } else if one < 0.8 { y.barrel(u, v) } else { y.crates(u, v, turn) },
            CARTER => if one < 0.55 { y.cart(u, v, turn, None) } else if one < 0.7 { y.hay(u, v) } else if one < 0.85 { y.shed(u, v, turn); } else { y.crates(u, v, turn) },
            SHOP | CHEMIST => if one < 0.5 { y.crates(u, v, turn) } else if one < 0.75 { y.barrel(u, v) } else { y.shed(u, v, turn); },
            _ => if one < 0.45 { y.tree(u, v) } else if one < 0.7 { y.flowers(u, v, 1.2) } else { y.bench(u, v, turn) },
        }
    }
}

// ---------------------------------------------------------------- the centres
// The tower of the square, seen from outside the town: a clock tower or a chapel's spire, by the place's own number. Slender, so that it
// stands in the square without filling it, and more than twice as high as the houses
fn tower(o: &mut Vec<Item>, at: DVec2, seed: u32) {
    let mut d = Dice(seed);
    let y = land_abs(at.x, at.y).0;
    let way = d.f() * std::f32::consts::TAU;
    let r = Vec2::from_angle(way);
    let mut put = |shape, x: f32, up: f32, z: f32, half: [f32; 3], col: [f32; 3], sort: u32| {
        let q = r.rotate(Vec2::new(x, z));
        o.push(Item { at: [at.x as f32 + q.x, y + up, at.y as f32 + q.y], way, half, shape, colour: paint(col, sort), seed: seed >> 8 });
    };
    // pale against the roofs: it is to be picked out at once
    let wall = d.of(&[[0.55, 0.50, 0.40], [0.66, 0.63, 0.55], [0.46, 0.43, 0.36]]);
    let roof = d.of(&[[0.07, 0.22, 0.17], [0.30, 0.09, 0.05], [0.055, 0.075, 0.11]]);
    let clock = seed % 3 != 0;
    let h = d.in_(14.0, 17.0);
    let trim = ROCK.map(|c| c * 1.3);
    put(BOX, 0.0, -0.6, 0.0, [1.6, 1.6, 1.6], ROCK, STONE);
    put(BOX, 0.0, 1.0, 0.0, [1.3, h - 1.0, 1.3], wall, STONE);
    for up in [h * 0.45, h - 4.0, h] {
        put(BOX, 0.0, up, 0.0, [1.5, 0.3, 1.5], trim, STONE);
    }
    put(BOX, 0.0, 0.0, -1.62, [0.55, 2.3, 0.04], WOOD, BOARDS);
    // the open stage under the roof, with its bell
    for (x, z) in [(-1.1, -1.1), (1.1, -1.1), (1.1, 1.1), (-1.1, 1.1)] {
        put(BOX, x, h + 0.3, z, [0.2, 2.2, 0.2], wall, STONE);
    }
    put(ROUND, 0.0, h + 0.9, 0.0, [0.5, 0.9, 0.5], [0.20, 0.13, 0.04], DARK);
    put(BOX, 0.0, h + 2.5, 0.0, [1.55, 0.3, 1.55], trim, STONE);
    for k in 0..4 {
        let (dx, dz) = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0f32)][k];
        let face = |w: f32, t: f32| if dx == 0.0 { [w, 0.0, t] } else { [t, 0.0, w] };
        // slit windows, and a clock near the top of a clock tower
        for up in [3.6, 7.8] {
            let f = face(0.16, 0.03);
            put(BOX, dx * 1.32, up, dz * 1.32, [f[0], 1.1, f[2]], IRON, DARK);
        }
        if clock {
            let f = face(1.05, 0.05);
            put(BOX, dx * 1.33, h - 2.9, dz * 1.33, [f[0], 2.1, f[2]], WHITE, PLAIN);
            let f = face(0.07, 0.05);
            put(BOX, dx * 1.38, h - 1.95, dz * 1.38, [f[0], 0.9, f[2]], IRON, DARK);
            let f = face(0.36, 0.05);
            put(BOX, dx * 1.38 + dz * 0.3, h - 1.98, dz * 1.38 - dx * 0.3, [f[0], 0.11, f[2]], IRON, DARK);
        }
    }
    let spire = if clock { d.in_(4.5, 5.5) } else { d.in_(8.0, 10.0) };
    put(CONE, 0.0, h + 2.8, 0.0, [1.9, spire, 1.9], roof, BOARDS);
    put(BOX, 0.0, h + 2.6 + spire, 0.0, [0.05, 1.5, 0.05], IRON, DARK);
    put(BOX, 0.35, h + 3.7 + spire, 0.0, [0.4, 0.25, 0.02], [0.5, 0.33, 0.05], PLAIN);
}
// the market: a well, stalls with their awnings, benches, lamps and a tree, along the streets where they meet
fn square(y: &mut Yard, at: DVec2, seed: u32) {
    let mut d = Dice(seed ^ 0x51ab);
    let mine = |q: DVec2, y: &Yard| y.own.mine(q);
    // a free spot of this size near the tower: the closest ones first
    let spot = |y: &mut Yard, r: f32, from: f32, far: f32, d: &mut Dice| -> Option<Vec2> {
        for k in 0..60 {
            let a = d.f() * std::f32::consts::TAU;
            let far = from + (far - from) * k as f32 / 60.0;
            let p = at + (Vec2::from_angle(a) * far).as_dvec2();
            if clearance(p, &y.houses, y.ways) < r.max(CLEAR) || !dry(p) {
                continue;
            }
            let q = mine(p, y);
            if y.take(q.x, q.y, Vec2::splat(r), 0.0) {
                return Some(q);
            }
        }
        None
    };
    let c = mine(at, y);
    // the paving: a rectangle along the street with its corners off, so that it ends in a straight line across the road
    let axis = y.own.along;
    let side = Vec2::new(-axis.y, axis.x);
    for j in -8..=8i32 {
        for i in -8..=8i32 {
            let p = at + (axis * (i as f32 * 1.6) + side * (j as f32 * 1.6)).as_dvec2();
            if i.abs() + j.abs() > 13 || y.houses.iter().any(|h| (h.mine(p).abs() - h.half).max(Vec2::ZERO).length() < 1.9) || !dry(p) {
                continue;
            }
            // flat on the ground: how far each corner lies above or below the middle, in centimetres, a byte each (yards.wgsl)
            let h = land_abs(p.x, p.y).0;
            let corners = [(-0.8, -0.8), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)].map(|(x, z): (f32, f32)| {
                let c = p + (axis * x + side * z).as_dvec2();
                ((land_abs(c.x, c.y).0 - h) * 100.0).round().clamp(-127.0, 127.0) as i8 as u8
            });
            y.big.push(Item { at: [p.x as f32, h + 0.02, p.y as f32], way: axis.y.atan2(axis.x), half: [0.8, 0.0, 0.8], shape: BOX, colour: paint([0.23, 0.21, 0.18], PAVE), seed: u32::from_le_bytes(corners) });
        }
    }
    // (the old well stays on the market when nobody draws water from it any more)
    if let Some(q) = spot(y, 0.95, 4.0, 12.0, &mut d) {
        well(&mut |shape, x, up, z, half, col, sort| y.put(true, shape, q.x + x, up, q.y + z, half, 0.0, col, sort));
        y.block(q.x, q.y, Vec2::splat(0.75), 0.0, 1.0);
    }
    for _ in 0..5 {
        let Some(q) = spot(y, 1.3, 4.5, 18.0, &mut d) else { continue };
        let turn = d.of(&[0.0, 1.5708, 3.1416, -1.5708]);
        let r = Vec2::from_angle(turn);
        let place = |x: f32, z: f32| q + r.rotate(Vec2::new(x, z));
        let awning = d.of(&[[0.40, 0.05, 0.03], [0.05, 0.16, 0.30], [0.55, 0.50, 0.38], [0.06, 0.22, 0.10]]);
        for (x, z, h) in [(-1.05, -0.55, 1.95), (1.05, -0.55, 1.95), (1.05, 0.55, 2.3), (-1.05, 0.55, 2.3)] {
            let p = place(x, z);
            y.put(true, BOX, p.x, -0.1, p.y, [0.045, h + 0.1, 0.045], turn, WOOD, BOARDS);
        }
        for k in 0..6 {
            // a striped cloth, sloping down to the front
            let z = -0.6 + 0.24 * k as f32;
            let p = place(0.0, z);
            y.put(true, BOX, p.x, 1.95 + 0.35 * (z + 0.55) / 1.1, p.y, [1.2, 0.05, 0.13], turn, if k % 2 == 0 { awning } else { WHITE }, CLOTH);
        }
        y.put(true, BOX, q.x, 0.0, q.y, [1.0, 0.85, 0.42], turn, OLD_WOOD, BOARDS);
        let goods = d.of(&[[0.5, 0.06, 0.02], [0.10, 0.20, 0.03], [0.55, 0.33, 0.06], [0.30, 0.20, 0.10]]);
        for i in 0..14 {
            let p = place(-0.85 + 0.13 * i as f32, d.in_(-0.25, 0.25));
            y.put(false, BLOB, p.x, 0.83, p.y, [0.11, 0.18, 0.11], i as f32, goods, PLAIN);
        }
        y.block(q.x, q.y, Vec2::new(1.1, 0.6), turn, 1.0);
    }
    for k in 0..if y.has("yard_lamp") { 5 } else { 0 } {
        let Some(q) = spot(y, 0.3, 4.0, 22.0, &mut d) else { continue };
        let p = y.at(q.x, q.y);
        y.lamps.push(Vec3::new(p.x as f32, land_abs(p.x, p.y).0 + 2.86, p.y as f32));
        lamp(&mut |shape, _, up, _, half, col, sort| y.put(true, shape, q.x, up, q.y, half, 0.0, col, sort));
        y.block(q.x, q.y, Vec2::splat(0.1), 0.0, 2.8);
        if k < 3 {
            // (a bench beside it, turned towards the middle)
            if let Some(b) = spot(y, 0.85, 4.0, 16.0, &mut d) {
                y.taken.pop();
                let turn = (c - b).to_angle() + 1.5708;
                y.bench(b.x, b.y, turn);
            }
        }
    }
    if let Some(q) = spot(y, 1.4, 6.0, 20.0, &mut d) {
        y.taken.pop();
        let centres = std::mem::take(&mut y.centres);
        let door = std::mem::replace(&mut y.door, f32::MAX);
        y.tree(q.x, q.y);
        (y.centres, y.door) = (centres, door);
    }
}

// ---------------------------------------------------------------- a cell
fn make(t: &Towns, book: Option<&Book>, c: (i32, i32)) -> Cell {
    let ix = index(t);
    let (none, year) = (vec![], towns::year());
    let ways = ix.ways.get(&c).unwrap_or(&none);
    let centres: Vec<(DVec2, f32)> = (-1..=1).flat_map(|j| (-1..=1).map(move |i| (c.0 + i, c.1 + j))).flat_map(|k| ix.centres.get(&k).into_iter().flatten().map(|c| (c.at, if c.tower { TOWER_ROOM } else { 11.0 }))).collect();
    let (mut big, mut small, mut solid, mut lamps) = (vec![], vec![], vec![], vec![]);
    let (mut trees, mut stand_in) = (vec![], vec![]);
    let mut finish = |y: Yard| {
        big.extend(y.big);
        small.extend(y.small);
        solid.extend(y.solid);
        lamps.extend(y.lamps);
        trees.extend(y.trees);
        stand_in.extend(y.stand_in);
    };
    for &k in ix.houses.get(&c).into_iter().flatten() {
        let own = &t.solids[k as usize];
        let Some(inner) = own.inner else { continue };
        let openings = build::openings(&inner);
        let door = build::front_door(&openings).at;
        // (what will be built this year has its ground already)
        let houses = towns::near(own.at, 22.0).into_iter().filter(|s| !s.deck).chain(t.due.iter().filter(|s| off(own.at, s.at).length() < 22.0 + s.half.length()).copied()).collect();
        let mut y = Yard { own, houses, ways, centres: centres.clone(), door, facts: inner.facts, seed: inner.seed, year, dice: Dice(inner.seed ^ 0x7a2d), taken: vec![], big: vec![], small: vec![], solid: vec![], lamps: vec![], trees: vec![], stand_in: vec![] };
        if inner.trade == crate::houses::HOME {
            let w = who(book, inner.seed);
            home_yard(&mut y, &w);
        } else {
            let f = inner.seed ^ towns::FIRM;
            let staff = book.filter(|b| (f as usize) < b.firms).map_or(6, |b| b.staff(f, b.today).len());
            firm_yard(&mut y, inner.trade as usize, staff);
        }
        finish(y);
    }
    for c in ix.centres.get(&c).into_iter().flatten() {
        // (counted from the nearest building, as a yard is)
        let near: Vec<Solid> = towns::near(c.at, 40.0).into_iter().filter(|s| !s.deck).collect();
        let Some(own) = near.first().copied() else { continue };
        let facts = own.inner.map_or_else(Default::default, |i| i.facts);
        let mut y = Yard { own: &own, houses: near, ways, centres: vec![], door: f32::MAX, facts, seed: c.seed, year, dice: Dice(c.seed), taken: vec![], big: vec![], small: vec![], solid: vec![], lamps: vec![], trees: vec![], stand_in: vec![] };
        if c.tower {
            let q = y.own.mine(c.at);
            y.block(q.x, q.y, Vec2::splat(1.6), 0.0, 9.0);
        } else {
            // nothing of the market where the tower stands
            for &(at, _) in centres.iter().filter(|c| c.1 == TOWER_ROOM) {
                let q = y.own.mine(at);
                y.take(q.x, q.y, Vec2::splat(2.6), 0.0);
            }
            square(&mut y, c.at, c.seed);
        }
        finish(y);
    }
    big.sort_by_key(|i| i.shape);
    small.sort_by_key(|i| i.shape);
    let n = big.len();
    big.extend(small);
    let mut grid: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for (i, b) in solid.iter().enumerate() {
        let r = DVec2::splat(b.half.length() as f64 + 1.5);
        let q = |p: DVec2| ((p.x / GRID).floor() as i32, (p.y / GRID).floor() as i32);
        let (lo, hi) = (q(b.at - r), q(b.at + r));
        for j in lo.1..=hi.1 {
            for i2 in lo.0..=hi.0 {
                grid.entry((i2, j)).or_default().push(i as u32);
            }
        }
    }
    stand_in.sort_by_key(|i: &Item| i.shape);
    Cell { items: big, big: n, trees, stand_in, solid, grid, lamps }
}
fn cell(c: (i32, i32)) -> Option<Arc<Cell>> {
    let t = towns::get()?;
    let cells = CELLS.get_or_init(Default::default);
    if let Some(a) = cells.lock().unwrap().get(&c) {
        return Some(a.clone());
    }
    // (worked out outside the lock: the same for whoever does it)
    let made = Arc::new(make(t, towns::people().as_deref(), c));
    Some(cells.lock().unwrap().entry(c).or_insert(made).clone())
}

// ---------------------------------------------------------------- for those who walk about
// everything one bumps into near a place (from the middle of the world): what is found, at most twice when it lies in two cells
fn blocks_near(p: DVec2, mut f: impl FnMut(&Block)) {
    yard_blocks(p, &mut f);
    works::blocks(p, 3.0, f);
}
fn yard_blocks(p: DVec2, mut f: impl FnMut(&Block)) {
    // (a yard reaches at most 24 m beyond the cell of its building)
    let (lo, hi) = (cell_of(p - DVec2::splat(24.0)), cell_of(p + DVec2::splat(24.0)));
    for j in lo.1..=hi.1 {
        for i in lo.0..=hi.0 {
            let Some(c) = cell((i, j)) else { return };
            for k in c.grid.get(&((p.x / GRID).floor() as i32, (p.y / GRID).floor() as i32)).into_iter().flatten() {
                f(&c.solid[*k as usize]);
            }
        }
    }
}
// how far somebody who is round, `r` wide, whose feet are at `y` has to move to be out of every fence and thing. p: as the simulation counts it
const PASSES: usize = 8;
pub fn out(p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
    let mut by = Vec2::ZERO;
    // where two things meet, out of the one can be into the other: go round again until clear of all
    for _ in 0..PASSES {
        let was = by;
        blocks_near(world::to_abs2(p), |b| {
            if b.top <= y + step || b.foot >= y + tall {
                return;
            }
            let d = off(b.at, world::to_abs2(p + by));
            let back = Vec2::new(-b.along.y, b.along.x);
            let q = Vec2::new(d.dot(b.along), d.dot(back));
            let e = q - q.clamp(-b.half, b.half);
            let l = e.length();
            let m = if l >= r {
                return;
            } else if l > 1e-5 {
                e * (r / l - 1.0)
            } else {
                let (a, c) = (b.half.x - q.x.abs(), b.half.y - q.y.abs());
                if a < c { Vec2::new((a + r) * q.x.signum(), 0.0) } else { Vec2::new(0.0, (c + r) * q.y.signum()) }
            };
            by += b.along * m.x + back * m.y;
        });
        if by == was {
            return by;
        }
    }
    // shut between two things that stand closer than one is wide: to the nearest place that is free, first the way one was being pushed
    let free = |to: Vec2| {
        let mut free = true;
        blocks_near(world::to_abs2(p), |b| {
            if b.top <= y + step || b.foot >= y + tall {
                return;
            }
            let d = off(b.at, world::to_abs2(p + to));
            let q = Vec2::new(d.dot(b.along), d.dot(Vec2::new(-b.along.y, b.along.x)));
            free &= (q - q.clamp(-b.half, b.half)).length() >= r - 0.005 && !(q.x.abs() < b.half.x && q.y.abs() < b.half.y);
        });
        free
    };
    if free(by) {
        return by;
    }
    let first = by.to_angle();
    let turned = |k: i32| Vec2::from_angle(first + ((k + 1) / 2 * if k % 2 == 0 { -1 } else { 1 }) as f32 * std::f32::consts::TAU / 16.0);
    (1..=40).flat_map(|far| (0..16).map(move |k| turned(k) * far as f32 * 0.05)).find(|&to| free(to)).unwrap_or(by)
}
// everything that stands in the way of somebody walking within `far` of a place (paths.rs): where, the way of its x, half as long and wide
pub fn each_block(p: DVec2, far: f32, mut f: impl FnMut(DVec2, Vec2, Vec2)) {
    let (lo, hi) = (cell_of(p - DVec2::splat(far as f64 + 24.0)), cell_of(p + DVec2::splat(far as f64 + 24.0)));
    for j in lo.1..=hi.1 {
        for i in lo.0..=hi.0 {
            let Some(c) = cell((i, j)) else { return };
            for b in c.solid.iter().filter(|b| off(p, b.at).length() < far + b.half.length()) {
                f(b.at, b.along, b.half);
            }
        }
    }
    works::blocks(p, far, |b| f(b.at, b.along, b.half));
}
// how many things the yards have within `far` of a place, those that are drawn from far away and all
#[cfg(test)]
pub fn things_near(p: DVec2, far: f32) -> (usize, usize) {
    let (lo, hi) = (cell_of(p - DVec2::splat(far as f64)), cell_of(p + DVec2::splat(far as f64)));
    let l = (lo.1..=hi.1).flat_map(|j| (lo.0..=hi.0).map(move |i| (i, j))).filter_map(cell);
    l.fold((0, 0), |n, c| (n.0 + c.big, n.1 + c.items.len()))
}
// whether somebody can stand there: dry, in no house and clear of everything by so much
pub fn free(p: DVec2, r: f32) -> bool {
    let mut free = clear(p, r);
    if free {
        works::blocks(p, 3.0, |b| free &= beyond(b, p) > r);
    }
    free
}
fn beyond(b: &Block, p: DVec2) -> f32 {
    let d = off(b.at, p);
    let q = Vec2::new(d.dot(b.along), d.dot(Vec2::new(-b.along.y, b.along.x)));
    (q - q.clamp(-b.half, b.half)).length()
}
// the same without what is there only for some days (works.rs)
fn clear(p: DVec2, r: f32) -> bool {
    let city = crate::downtown::get().and_then(|c| c.free(p, r));
    let mut free = city.unwrap_or_else(|| dry(p)) && towns::near(p, r + 1.0).iter().all(|s| s.deck || (s.mine(p).abs() - s.half).max(Vec2::ZERO).length() > r);
    if free {
        yard_blocks(p, |b| free &= beyond(b, p) > r);
    }
    free
}
// the lamps of the squares and before the larger buildings near a place: where their flames are (x and z from the middle of the world)
pub fn lamp_posts(around: DVec2, far: f32) -> Vec<Vec3> {
    let (lo, hi) = (cell_of(around - DVec2::splat(far as f64)), cell_of(around + DVec2::splat(far as f64)));
    let mut o = vec![];
    for j in lo.1..=hi.1 {
        for i in lo.0..=hi.0 {
            let Some(c) = cell((i, j)) else { return o };
            o.extend(c.lamps.iter().filter(|l| Vec2::new(l.x - around.x as f32, l.z - around.y as f32).length() < far));
        }
    }
    o
}

// ---------------------------------------------------------------- drawn
// the things of one cell on the card
struct Held {
    buf: wgpu::Buffer,
    // for each shape where its big and its small ones are
    big: [std::ops::Range<u32>; SHAPES],
    small: [std::ops::Range<u32>; SHAPES],
    cast: Vec<rays::Caster>, // what of it throws a shadow one can see, when rays are traced
    trees: Vec<grove::Planted>,
}
fn ranges(l: &[Item], from: u32) -> [std::ops::Range<u32>; SHAPES] {
    std::array::from_fn(|s| {
        let a = l.partition_point(|i| (i.shape as usize) < s) as u32;
        let b = l.partition_point(|i| (i.shape as usize) <= s) as u32;
        from + a..from + b
    })
}
#[derive(Default)]
struct Seen {
    near: Vec<(i32, i32)>,          // drawn whole
    far: Vec<(i32, i32)>,           // the big things only
    shade: Vec<((i32, i32), bool)>, // cells that cast shadows; with the small ones
}
pub struct Yards {
    device: wgpu::Device,
    held: std::cell::RefCell<HashMap<(i32, i32), Option<Held>>>,
    seen: std::cell::RefCell<Seen>,
    towers: std::cell::OnceCell<Option<Held>>,
    works: std::cell::RefCell<Vec<(Arc<works::Group>, Option<Held>, f32)>>, // what comes and goes, and how far off it is
    carts: [std::cell::RefCell<(Vec<works::Cart>, Option<Held>)>; 2], // round each eye (view.rs)
    told: [std::cell::RefCell<Vec<(i32, i32)>>; 2], // the cells whose things the rays have now, the same
    planted: std::cell::RefCell<Vec<(i32, i32)>>, // the cells whose trees the forest has
    balls: bool, // trees of balls instead of the forest's
    draw: wgpu::RenderPipeline,
    bg: crate::view::Bound,
    casc: wgpu::RenderPipeline,
    bg_casc: Vec<crate::view::Bound>,
    sun: wgpu::RenderPipeline,
    suns: [wgpu::Buffer; 2],
    bg_sun: Vec<crate::view::Bound>,
}
pub fn source() -> String {
    format!("{}\n{}", crate::rooms::source(), include_str!("yards.wgsl"))
}
// A thing as the rays know it: a box or a roof a little inside what is drawn, so that it does not lie in its own shadow. None: too little to see
fn caster(i: &Item) -> Option<rays::Caster> {
    let [x, high, z] = i.half;
    // (single posts and pickets throw nothing one would see, nor do cobbles)
    if x < 0.1 && z < 0.1 && high < 1.5 || i.colour[3] as u32 == PAVE {
        return None;
    }
    // how much of its width and height is surely inside
    let (wide, tall) = match i.shape {
        BOX | GABLE => (1.0, 1.0),
        ROUND => (0.7, 1.0),
        BLOB if x > 0.35 => (0.55, 0.7),
        CONE => (0.45, 0.55),
        _ => return None,
    };
    let inset = |v: f32| (v * wide - 0.05).max(v * 0.6);
    let c = |n: usize| (i.colour[n] as f32 / 255.0).powi(2);
    Some(rays::Caster {
        at: DVec2::new(i.at[0] as f64, i.at[2] as f64),
        foot: i.at[1] + high * (1.0 - tall) * 0.5 + 0.01,
        high: (high * tall - 0.04).max(high * 0.5),
        along: Vec2::from_angle(i.way),
        half: Vec2::new(inset(x), inset(z)),
        gable: i.shape == GABLE,
        colour: [c(0), c(1), c(2)],
    })
}
fn hold(d: &wgpu::Device, items: &[Item], big: usize) -> Option<Held> {
    (!items.is_empty()).then(|| Held {
        buf: d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("yards"), contents: bytemuck::cast_slice(items), usage: wgpu::BufferUsages::VERTEX }),
        big: ranges(&items[..big], 0),
        small: ranges(&items[big..], big as u32),
        cast: items[..big].iter().filter_map(caster).collect(),
        trees: vec![],
    })
}
impl Yards {
    pub fn new(gpu: &Gpu, l: &towns::Look3) -> Option<Yards> {
        towns::get()?;
        let d = &gpu.device;
        let m = shader(gpu, "yards", &source());
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Uint32, 4 => Unorm8x4, 5 => Uint32];
        let buffers = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Item>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })];
        let draw = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("yards"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_yard"), compilation_options: Default::default(), buffers: &buffers },
            primitive: Default::default(),
            depth_stencil: l.depth.clone(),
            multisample: l.ms,
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_yard"), compilation_options: Default::default(), targets: &[Some(l.fmt.into())] }),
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
        let (casc, sun) = (dark("vs_yard_casc", wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), dark("vs_yard_near", Default::default()));
        let ub = |data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("yards"), contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("yards"), layout: &p.get_bind_group_layout(0), entries: e });
        let g0 = || wgpu::BindGroupEntry { binding: 0, resource: l.g.as_entire_binding() };
        let bg = group(&draw, &[&[g0()][..], l.scene].concat());
        let which: Vec<wgpu::Buffer> = (0..3u32).map(|k| ub(bytemuck::cast_slice(&[k, 0, 0, 0]))).collect();
        let bg_casc = which.iter().map(|w| group(&casc, &[g0(), wgpu::BindGroupEntry { binding: 252, resource: w.as_entire_binding() }])).collect();
        let suns = [0, 1].map(|_| ub(&[0u8; 64]));
        let bg_sun = suns.iter().map(|s| group(&sun, &[g0(), wgpu::BindGroupEntry { binding: 251, resource: s.as_entire_binding() }])).collect();
        Some(Yards { device: d.clone(), held: Default::default(), seen: Default::default(), towers: Default::default(), works: Default::default(), carts: Default::default(), told: Default::default(), planted: Default::default(), balls: false, draw, bg, casc, bg_casc, sun, suns, bg_sun })
    }
    // for pictures without a forest: its trees are made of balls
    pub fn without_forest(&mut self) {
        self.balls = true;
    }
    // which of them can be seen. eye from the middle of the world; vp for places counted from the eye. most: so many cells are worked out at once
    pub fn pick(&self, eye: glam::DVec3, vp: Mat4, most: usize) {
        let Some(t) = towns::get() else { return };
        let ix = index(t);
        let at = DVec2::new(eye.x, eye.z);
        self.towers.get_or_init(|| {
            let mut l = ix.towers.clone();
            l.sort_by_key(|i| i.shape);
            let n = l.len();
            hold(&self.device, &l, n)
        });
        // ---- what comes and goes: only what has changed is given to the card, a piece a picture
        let mut other = false;
        {
            let mut mine = self.works.borrow_mut();
            let now = works::laid();
            mine.retain(|w| now.iter().any(|g| g.key == w.0.key) || { other = true; false });
            let mut left = most.max(1);
            for g in now {
                let at = mine.iter().position(|w| w.0.key == g.key);
                if at.is_some_and(|k| Arc::ptr_eq(&mine[k].0, &g)) || left == 0 {
                    continue;
                }
                (left, other) = (left - 1, true);
                let h = g.held(&self.device);
                match at { Some(k) => mine[k] = (g, h, 0.0), None => mine.push((g, h, 0.0)) }
            }
            mine.iter_mut().for_each(|w| w.2 = off(at, w.0.at).length());
            let carts: Vec<works::Cart> = works::rolling().into_iter().filter(|c| off(at, c.at).length() < NEAR + 40.0).take(8).collect();
            let mut mine = self.carts[crate::view::place()].borrow_mut();
            if mine.0 != carts {
                let mut l: Vec<Item> = carts.iter().flat_map(works::cart).collect();
                l.sort_by_key(|i| i.shape);
                let n = l.len();
                *mine = (carts, hold(&self.device, &l, n));
            }
        }
        let mut held = self.held.borrow_mut();
        let mut seen = self.seen.borrow_mut();
        *seen = Default::default();
        let r = vp.transpose();
        let sides = [r.w_axis + r.x_axis, r.w_axis - r.x_axis, r.w_axis + r.y_axis, r.w_axis - r.y_axis].map(|p| p / p.truncate().length());
        let (lo, hi) = (cell_of(at - DVec2::splat(FAR as f64)), cell_of(at + DVec2::splat(FAR as f64)));
        let mut cells: Vec<((i32, i32), f32)> = (lo.1..=hi.1)
            .flat_map(|j| (lo.0..=hi.0).map(move |i| (i, j)))
            .filter(|c| ix.houses.contains_key(c) || ix.centres.contains_key(c))
            .map(|c| {
                // how far off the nearest of it is
                let q = |v: f64, i: i32| (i as f64 * CELL - v).max(v - (i + 1) as f64 * CELL).max(0.0);
                (c, q(at.x, c.0).hypot(q(at.y, c.1)) as f32)
            })
            .filter(|c| c.1 < FAR)
            .collect();
        cells.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut made = 0;
        for (c, gap) in cells {
            if !held.contains_key(&c) {
                if made >= most {
                    continue;
                }
                made += 1;
                let h = cell(c).and_then(|l| {
                    if !self.balls {
                        return hold(&self.device, &l.items, l.big).map(|h| Held { trees: l.trees.clone(), ..h });
                    }
                    let mut all = l.items[..l.big].to_vec();
                    all.extend(&l.stand_in);
                    all.sort_by_key(|i| i.shape);
                    let n = all.len();
                    all.extend(&l.items[l.big..]);
                    hold(&self.device, &all, n)
                });
                held.insert(c, h);
            }
            let mid = DVec2::new((c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL);
            let d = off(at, mid);
            let Some(ground) = held[&c].as_ref().map(|_| land_abs(mid.x, mid.y).0) else { continue };
            let p = Vec3::new(d.x, ground - eye.y as f32, d.y).extend(1.0);
            let wide = CELL as f32 * 0.71 + 30.0;
            if gap < NEAR {
                seen.shade.push((c, true));
            } else if gap < 180.0 {
                seen.shade.push((c, false));
            }
            if sides.iter().all(|s| s.dot(p) > -wide) {
                if gap < NEAR { seen.near.push(c) } else { seen.far.push(c) }
            }
        }
        // ---- the forest is told of the trees, when other cells have come close
        if !self.balls {
            let near = |c: &(i32, i32)| crate::view::eyes(at).any(|at| off(at, DVec2::new((c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL)).length() < FAR + 60.0);
            let mut close: Vec<(i32, i32)> = held.iter().filter(|(c, h)| h.is_some() && near(c)).map(|h| *h.0).collect();
            close.sort_unstable();
            let mut planted = self.planted.borrow_mut();
            if *planted != close {
                grove::plant(grove::From::Yards, close.iter().filter_map(|c| held[c].as_ref()).flat_map(|h| &h.trees).copied().collect());
                *planted = close;
            }
        }
        // ---- the rays are told when other cells have come close
        if rays::ON.load(std::sync::atomic::Ordering::Relaxed) {
            let mut close: Vec<(i32, i32)> = seen.shade.iter().map(|c| c.0).filter(|c| held[c].is_some()).collect();
            close.sort_unstable();
            if other { self.told.iter().for_each(|t| t.borrow_mut().clear()) }
            let mut told = self.told[crate::view::place()].borrow_mut();
            if *told != close || other {
                let towers = self.towers.get().into_iter().flatten().flat_map(|h| &h.cast);
                let works = self.works.borrow();
                let works = works.iter().filter_map(|w| w.1.as_ref()).flat_map(|h| &h.cast);
                let list = close.iter().filter_map(|c| held[c].as_ref()).flat_map(|h| &h.cast).chain(towers).chain(works).copied().collect();
                rays::cast(rays::From::Yards, list);
                *told = close;
            }
        }
        // what was left behind long ago is let go of
        if held.len() > 96 {
            held.retain(|c, _| crate::view::eyes(at).any(|at| off(at, DVec2::new((c.0 as f64 + 0.5) * CELL, (c.1 as f64 + 0.5) * CELL)).length() < FAR * 2.0));
        }
    }
    fn show(p: &mut wgpu::RenderPass, h: &Held, small: bool) {
        p.set_vertex_buffer(0, h.buf.slice(..));
        for s in 0..SHAPES {
            for r in std::iter::once(&h.big[s]).chain(small.then_some(&h.small[s])) {
                if !r.is_empty() {
                    p.draw(0..CORNERS[s], r.clone());
                }
            }
        }
    }
    fn show_all(&self, p: &mut wgpu::RenderPass, near: impl Iterator<Item = ((i32, i32), bool)>) {
        let held = self.held.borrow();
        for (c, small) in near {
            if let Some(Some(h)) = held.get(&c) {
                Self::show(p, h, small);
            }
        }
    }
    // what comes and goes, as far off as `far`; the small things of it only near by
    fn show_works(&self, p: &mut wgpu::RenderPass, far: f32) {
        for (_, h, gap) in self.works.borrow().iter().filter(|w| w.2 < far) {
            if let Some(h) = h {
                Self::show(p, h, *gap < NEAR);
            }
        }
        if let Some(h) = &self.carts[crate::view::place()].borrow().1 {
            Self::show(p, h, true);
        }
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        let s = self.seen.borrow();
        p.set_pipeline(&self.draw);
        p.set_bind_group(0, &self.bg, &[]);
        self.show_all(p, s.near.iter().map(|c| (*c, true)).chain(s.far.iter().map(|c| (*c, false))));
        if let Some(Some(t)) = self.towers.get() {
            // (towers are few: all of them, the card leaves out what it does not see)
            Self::show(p, t, false);
        }
        self.show_works(p, FAR + 40.0);
    }
    // into a cascade of the shadow maps (without rays)
    pub fn shade(&self, p: &mut wgpu::RenderPass, c: usize) {
        let s = self.seen.borrow();
        p.set_pipeline(&self.casc);
        p.set_bind_group(0, &self.bg_casc[c], &[]);
        self.show_all(p, s.shade.iter().map(|k| (k.0, k.1 && c == 0)));
        if let Some(Some(t)) = self.towers.get() {
            Self::show(p, t, false);
        }
        self.show_works(p, 180.0);
    }
    // into a map of the sun at close range, where the people get their shadows from
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        let s = self.seen.borrow();
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("yards near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.sun);
        p.set_bind_group(0, &self.bg_sun[k], &[]);
        self.show_all(&mut p, s.shade.iter().filter(|k| k.1).map(|k| (k.0, true)));
        self.show_works(&mut p, NEAR);
    }
    // instances and triangles asked of the card last frame, for the pictures and the pull request
    pub fn counted(&self) -> (usize, usize) {
        let s = self.seen.borrow();
        let held = self.held.borrow();
        let (mut n, mut tri) = (0, 0);
        for (c, small) in s.near.iter().map(|c| (*c, true)).chain(s.far.iter().map(|c| (*c, false))) {
            let Some(Some(h)) = held.get(&c) else { continue };
            for k in 0..SHAPES {
                let m = h.big[k].len() + if small { h.small[k].len() } else { 0 };
                n += m;
                tri += m * CORNERS[k] as usize / 3;
            }
        }
        (n, tri)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rays_get_boxes_inside_what_is_drawn() {
        let thing = |shape, half| Item { at: [10.0, 5.0, 20.0], way: 0.0, half, shape, colour: paint([0.25; 3], 0), seed: 0 };
        let c = caster(&thing(BOX, [1.0, 2.0, 0.5])).unwrap();
        assert!(c.half.x < 1.0 && c.half.y < 0.5 && c.foot > 5.0 && c.foot + c.high < 7.0 && !c.gable);
        assert!(caster(&thing(GABLE, [1.0, 0.6, 0.8])).unwrap().gable);
        // a picket, a flower and a wheel: nothing
        assert!(caster(&thing(BOX, [0.04, 0.98, 0.015])).is_none() && caster(&thing(BLOB, [0.09, 0.2, 0.09])).is_none() && caster(&thing(WHEEL, [0.55, 1.1, 0.05])).is_none());
    }
    // WORLD=worlds/<seed>: a board stands in front of the empty houses and in front of no other
    #[test]
    fn boards_before_empty_houses() {
        let dir = crate::landmap::dir();
        if !std::path::Path::new(&dir).join("people.bin").is_file() {
            return println!("SKIPPED: no people.bin in {dir}");
        }
        crate::world::set_world(&crate::params::Params::default());
        towns::load(&|_| {});
        let (t, b) = (towns::get().unwrap(), towns::people().unwrap());
        let (mut n, mut with, mut sale, mut without, mut boards) = (0, 0, 0, vec![], 0);
        let mut cells: Vec<(i32, i32)> = index(t).houses.keys().copied().collect();
        cells.sort();
        for c in cells.into_iter().step_by(9) {
            let all = make(t, Some(&b), c).items;
            boards += all.iter().filter(|i| i.half == [0.36, 0.18, 0.012]).count();
            for own in index(t).houses[&c].iter().map(|k| &t.solids[*k as usize]) {
                let Some(inner) = own.inner.filter(|i| i.trade == crate::houses::HOME) else { continue };
                // the strip of colour on top of the board
                let near = |i: &&Item| i.half == [0.36, 0.18, 0.012] && own.mine(DVec2::new(i.at[0] as f64, i.at[2] as f64)).abs().cmplt(own.half + 4.0).all();
                let board = all.iter().find(near);
                n += 1;
                if who(Some(&b), inner.seed).empty.is_some_and(|e| e.board.is_some()) {
                    with += 1;
                    sale += board.is_some_and(|i| i.colour[0] > i.colour[2]) as usize;
                    if board.is_none() { without.push(inner.seed) }
                }
            }
        }
        println!("RESULT {n} homes looked at, {with} of them empty; {boards} boards, {sale} for sale; no room for one: {without:?}");
        assert!(with > 20 && boards + without.len() == with && without.len() * 20 <= with);
    }
    // the numbers both sides go by are the same in yards.wgsl
    #[test]
    fn the_card_has_the_same_numbers() {
        let text = include_str!("yards.wgsl");
        for (name, is) in [("BOX", BOX), ("GABLE", GABLE), ("ROUND", ROUND), ("BLOB", BLOB), ("CONE", CONE), ("WHEEL", WHEEL), ("LEAN", LEAN), ("PLAIN", PLAIN), ("BOARDS", BOARDS), ("STONE", STONE), ("LEAVES", LEAVES), ("SOIL", SOIL), ("CLOTH", CLOTH), ("STRAW", STRAW), ("LOGS", LOGS), ("DARK", DARK), ("GLASS", GLASS), ("PAVE", PAVE)] {
            assert!(text.contains(&format!("const Y_{name}: u32 = {is}u;")), "{name} is {is} here");
        }
    }
    // a made street: every yard keeps off the street, out of every house and out of the way to the door, and is the same each time
    #[test]
    fn yards_keep_to_their_ground() {
        crate::world::set_world(&crate::params::Params::default());
        if !crate::look::by_hand("yards::tests::yards_keep_to_their_ground") {
            return;
        }
        let street = (Vec2::new(940.0, 1000.0), Vec2::new(1060.0, 1000.0));
        let mut made = vec![];
        for i in 0..12u32 {
            let north = i % 2 == 0;
            let z = if north { 1000.0 + 9.0 } else { 1000.0 - 9.0 };
            let kind = (i % 5 == 0).then_some((i as usize * 2) % 25);
            made.push(towns::Made1 { at: Vec2::new(968.0 + (i / 2) as f32 * 13.0, z), way: if north { 0.0 } else { std::f32::consts::PI }, half: Vec2::new(4.6, 3.2), trade: kind, most: 6, seed: 40 + i });
        }
        towns::set_made(&made, &[street]);
        let t = towns::get().unwrap();
        let all: Vec<(i32, i32)> = index(t).houses.keys().copied().collect();
        let mut count = 0;
        for c in all {
            let (a, b) = (make(t, None, c), make(t, None, c));
            assert_eq!(bytemuck::cast_slice::<Item, u8>(&a.items), bytemuck::cast_slice::<Item, u8>(&b.items));
            count += a.items.len();
            for s in &a.solid {
                for (u, v) in [(0.0, 0.0), (1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0f32)] {
                    let back = Vec2::new(-s.along.y, s.along.x);
                    let p = s.at + (s.along * (u * s.half.x) + back * (v * s.half.y)).as_dvec2();
                    assert!((p.y - 1000.0).abs() > worldsim::people::town::STREET as f64, "on the street: {p:?}");
                    for h in &t.solids {
                        let q = h.mine(p);
                        assert!(q.x.abs() > h.half.x + 0.5 || q.y.abs() > h.half.y + 0.5, "in a house: {p:?}");
                    }
                }
            }
            // from the street to every door the way is free
            for h in &t.solids {
                let door = build::front_door(&build::openings(&h.inner.unwrap())).at;
                for k in 0..10 {
                    let p = h.at + h.turn(Vec2::new(door, -h.half.y - 0.4 - k as f32 * 0.3)).as_dvec2();
                    assert!(!a.solid.iter().any(|b| { let d = off(b.at, p); let q = Vec2::new(d.dot(b.along), d.dot(Vec2::new(-b.along.y, b.along.x))); (q.abs() - b.half).max(Vec2::ZERO).length() < 0.35 }), "something stands before a door: {p:?}");
                }
            }
        }
        assert!(count > 1000, "only {count} things");
    }
}
