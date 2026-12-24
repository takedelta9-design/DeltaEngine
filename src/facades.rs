// What the buildings of a city look like from outside, by kind and by year. Each is a few boxes, some drawn together towards the top; bays, windows and what
// one sees in them are worked out by the pixel in facade.wgsl. `bays` and `hole` are the same rules here: balconies hang where a window is, and
// the rooms one walks into have their windows where the street sees them.
//   metres from the middle of the building; x along the front, z out of it to the street; 0 is the floor behind the front door
use crate::kit::Kind;
use crate::stands::{colour, Dice, Lamp, Thing};
use crate::streets::{Level, UP};
use glam::{Vec2, Vec3};
use worldsim::city::{Build, City, Lot, NONE};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct House {
    pub at: [f32; 4],
    pub half: [f32; 4], // half as long, half as deep, how high a storey is, how many there are
    pub win: [f32; 4],  // how wide a bay is, how much of it is window, sill, head
    pub more: [f32; 4], // wall beside the first bay, how deep a window lies, how many bays a room has, how brightly a shop is lit
    pub col: [u32; 4],  // wall, trim, frames, roof
    pub id: [u32; 4],   // key; where its storeys begin; kinds; what it is for << 16 | year
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Piece {
    pub lo: [f32; 3],
    pub tag: u32, // building | what it is << 20 | sides without windows << 28
    pub hi: [f32; 3],
    pub inset: [u16; 4], // by how much of its size each side comes in at the top: -x, +x, -z, +z
    pub what: [u32; 2],
}
// window, ground floor, surround, glass, balconies, pattern of the wall: facade.wgsl has the same numbers
const PUNCHED: u32 = 0;
const RIBBON: u32 = 1;
const CURTAIN: u32 = 2;
const GRID: u32 = 3;
const ARCHED: u32 = 4;
const DECK: u32 = 5;
const BLANK: u32 = 6;
const SAME: u32 = 0;
const SHOPS: u32 = 1;
const LOBBY: u32 = 2;
const DOOR: u32 = 3;
const GATES: u32 = 4;
const WALLS: u32 = 0;
const PLAIN: u32 = 1;
const ROOF: u32 = 2;
const SIGN: u32 = 3;
const RAIL: u32 = 4;
const CLOTH: u32 = 5;
const BAY: u32 = 6;
const SAW: u32 = 7;
const CLOCK: u32 = 8;
const PANE: u32 = 9;
// what it is made of: surfaces.rs
const CONCRETE: u32 = 3;
const BRICK: u32 = 4;
const RENDER: u32 = 5;
const ASHLAR: u32 = 6;
const METAL: u32 = 7;
const GRAVEL: u32 = 8;
const TILES: u32 = 9;
const SLATE: u32 = 10;
const WOOD: u32 = 13;
const FELT: u32 = 14;
const SHEET: u32 = 19;

// names on signs. They follow the names of the city and the posters in the picture of the names; the first are of shops
pub const SIGNS: [&str; 62] = [
    "Corner Bakery", "Blue Door Café", "Paper & Ink", "Golden Comb", "Pharmacy", "Flowers", "Noodle House", "Bike Works", "Optician", "Laundry", "Second Spin Records", "Tailor", "Hardware", "Toy Chest", "Fishmonger",
    "Green Grocer", "Butcher", "Wine & Cheese", "Books", "Shoe Repair", "Barber", "Nail Bar", "Pizza", "Tea Room", "Kebab", "Sushi", "Phone Repair", "Fabrics", "Antiques", "Pet Shop", "Travel", "Bank", "Estate Agent", "Jeweller",
    "Kitchens", "Lamps & Co", "Frames", "Yoga", "Late Shop", "News & Tobacco",
    "Hotel Meridian", "Grand Hotel", "Park Hotel", "City Hospital", "Primary School", "High School", "Town Hall", "Library", "Police", "Central Station", "Fresh Market", "Day & Night Foods", "Arcade", "The Galleries",
    "Parking", "Rialto Cinema", "Sports Hall", "Theatre", "Self Storage", "Freight", "Tool Works", "Fabrication",
];
const OF_SHOPS: u32 = 40;

// ---- the rules both sides have
fn hash_u(x: u32) -> u32 {
    let h = x.wrapping_mul(747796405).wrapping_add(2891336453);
    let h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
    (h >> 22) ^ h
}
pub fn mix32(a: u32, b: u32) -> u32 {
    hash_u(a ^ b.wrapping_mul(0x9e3779b9))
}
pub fn share(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What { None, Window, Shop, Door, Gate, Deck, Small, Balcony, Lobby }
#[derive(Clone, Copy, Debug)]
pub struct Hole {
    pub half: f32, // half as wide as it is
    pub lo: f32,   // over the floor
    pub hi: f32,
    pub what: What,
}
impl House {
    fn kind(&self, k: u32) -> u32 {
        (self.id[2] >> (4 * k)) & 15
    }
    // how many bays a wall has and how wide they are. The front and the back have one in the middle: there is the door
    pub fn bays(&self, face: usize, wide: f32) -> (u32, f32) {
        let room = wide - 2.0 * self.more[0];
        let n = room / self.win[0];
        let n = if face < 2 { ((n - 1.0) * 0.5 + 0.5).floor() * 2.0 + 1.0 } else { (n + 0.5).floor() }.max(1.0);
        (n as u32, room / n)
    }
    // what is in bay i of n of a wall, in storey j
    pub fn hole(&self, face: usize, i: u32, n: u32, j: u32, wide: f32) -> Hole {
        let (w, low, high, key) = (self.kind(0), self.kind(1), self.half[2], self.id[0]);
        let o = |half: f32, lo: f32, hi: f32, what| Hole { half, lo, hi, what };
        if j == 0 && low != SAME {
            let door = face == 0 && i == n / 2;
            match low {
                SHOPS if face == 0 => return if door { o((wide * 0.5 - 0.35).min(0.75), 0.0, 2.35, What::Door) } else { o(wide * 0.5 - 0.16, 0.38, high - 0.62, What::Shop) },
                LOBBY if face == 0 => return o(wide * 0.5 - 0.05, if door { 0.0 } else { 0.12 }, high - 0.5, What::Lobby),
                GATES if face == 0 => return if door { o(0.55, 0.0, 2.15, What::Door) } else { o((wide * 0.5 - 0.5).min(2.1), 0.0, (high - 0.8).min(4.4), What::Gate) },
                _ if door => return o((wide * 0.5 - 0.2).min(0.62), 0.0, 2.25, What::Door),
                SHOPS | GATES => return o(0.45, 1.7, 2.35, if share(mix32(key, 77 + i + face as u32 * 31)) < 0.4 { What::Small } else { What::None }),
                _ => {}
            }
        }
        match w {
            BLANK => return o(0.0, 0.0, 0.0, What::None),
            DECK => return o(wide * 0.5 - 0.14, 1.05, high - 0.36, What::Deck),
            CURTAIN | RIBBON => return o(wide * 0.5, self.win[2], self.win[3], What::Window),
            _ => {}
        }
        let bal = self.kind(4);
        if bal != 0 && face < 2 && j > 0 && has_balcony(bal, i, n) {
            return o((wide * 0.5 - 0.25).min((wide * self.win[1] * 0.5).max(0.95)), 0.06, self.win[3], What::Balcony);
        }
        if w == PUNCHED && face != 0 && self.win[2] > 0.3 && share(mix32(key, 131 + i + face as u32 * 57)) < 0.22 {
            return o(0.32, 1.35, self.win[3], What::Small);
        }
        o(wide * self.win[1] * 0.5, self.win[2], self.win[3], What::Window)
    }
}
fn has_balcony(kind: u32, i: u32, _n: u32) -> bool {
    match kind { 1 => i % 2 == 1, 2 => i % 4 == 1 || i % 4 == 2, 3 => true, _ => false }
}

// ---- colours, as light comes back from them
type Rgb = [f32; 3];
fn of(c: Rgb, m: u32) -> u32 {
    colour(c) | m << 24
}
const BRICKS: [Rgb; 6] = [[0.26, 0.105, 0.068], [0.175, 0.068, 0.050], [0.40, 0.30, 0.175], [0.215, 0.130, 0.088], [0.31, 0.155, 0.095], [0.47, 0.44, 0.395]];
const STONES: [Rgb; 5] = [[0.47, 0.42, 0.335], [0.36, 0.225, 0.155], [0.30, 0.295, 0.28], [0.53, 0.50, 0.43], [0.40, 0.37, 0.31]];
const RENDERS: [Rgb; 11] = [[0.58, 0.51, 0.39], [0.59, 0.48, 0.27], [0.52, 0.355, 0.285], [0.40, 0.45, 0.365], [0.385, 0.445, 0.50], [0.65, 0.64, 0.60], [0.41, 0.405, 0.39], [0.48, 0.32, 0.155], [0.385, 0.165, 0.105], [0.60, 0.56, 0.48], [0.50, 0.46, 0.39]];
const CONCRETES: [Rgb; 4] = [[0.36, 0.35, 0.33], [0.30, 0.29, 0.27], [0.43, 0.41, 0.37], [0.39, 0.355, 0.30]];
const METALS: [Rgb; 5] = [[0.56, 0.565, 0.56], [0.055, 0.060, 0.065], [0.36, 0.37, 0.38], [0.065, 0.115, 0.20], [0.17, 0.125, 0.085]];
const FRAMES: [Rgb; 5] = [[0.60, 0.60, 0.58], [0.030, 0.032, 0.034], [0.15, 0.085, 0.045], [0.30, 0.31, 0.31], [0.045, 0.085, 0.065]];
const GAY: [Rgb; 8] = [[0.10, 0.19, 0.32], [0.46, 0.16, 0.055], [0.50, 0.34, 0.07], [0.10, 0.24, 0.17], [0.31, 0.085, 0.075], [0.38, 0.39, 0.38], [0.17, 0.25, 0.27], [0.55, 0.53, 0.48]];
const WHITE: Rgb = [0.62, 0.61, 0.575];
const IRON: Rgb = [0.022, 0.023, 0.025];
const PALE: Rgb = [0.52, 0.49, 0.425];
const COPPER: Rgb = [0.165, 0.30, 0.235];
fn one<T: Copy>(d: &mut Dice, l: &[T]) -> T {
    l[((d.next() * l.len() as f32) as usize).min(l.len() - 1)]
}

// ---- one building
#[derive(Clone, Copy)]
struct Style {
    wall: u32,
    trim: u32,
    frame: u32,
    roof: u32,
    win: u32,
    low: u32,
    round: u32,
    glass: u32,
    bal: u32,
    pat: u32,
    bay: f32,
    part: f32,
    sill: f32,
    head: f32,
    deep: f32,
    room: f32,
}
pub struct Made {
    pub house: House,
    pub main: Vec<Piece>,   // what is drawn as far as one can see
    pub near: Vec<Piece>,   // what is not worth it farther off
    pub holes: Vec<Piece>,  // railings: one sees through them
    pub things: Vec<(Kind, Thing)>,
    pub lamps: Vec<Lamp>,
}
struct Maker<'a> {
    l: &'a Lot,
    n: u32,
    d: Dice,
    o: Made,
    by: [f32; 4], // how high a neighbour stands against each side
    names: u32,   // where the names on signs begin
}
fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn era(y: u16) -> usize {
    [1850, 1918, 1945, 1965, 1985, 2005].iter().filter(|e| y > **e).count()
}
impl Maker<'_> {
    fn add(&mut self, list: u32, kind: u32, lo: Vec3, hi: Vec3, inset: [f32; 4], what: [u32; 2]) {
        if (hi - lo).min_element() < 0.01 {
            return; // (low houses have no room for every part)
        }
        let mut tag = self.n | kind << 20;
        if kind == WALLS {
            // no window looks at a wall that stands against it
            let out = [hi.z - self.l.half.1, -lo.z - self.l.half.1, hi.x - self.l.half.0, -lo.x - self.l.half.0];
            for f in 0..4 {
                if out[f] > -1.2 && self.by[f] > lo.y.max(0.0) + (hi.y - lo.y.max(0.0)) * 0.25 {
                    tag |= 1 << (28 + f);
                }
            }
        }
        let p = Piece { lo: lo.into(), tag, hi: hi.into(), inset: inset.map(|v| (v.clamp(0.0, 1.0) * 65535.0) as u16), what };
        match list { 0 => self.o.main.push(p), 1 => self.o.near.push(p), _ => self.o.holes.push(p) }
    }
    // the walls round lo..hi from height y0 to y1
    fn walls(&mut self, lo: Vec2, hi: Vec2, y0: f32, y1: f32) {
        self.add(0, WALLS, v3(lo.x, y0, lo.y), v3(hi.x, y1, hi.y), [0.0; 4], [0, 0]);
    }
    fn block(&mut self, list: u32, lo: Vec3, hi: Vec3, c: u32) {
        self.add(list, PLAIN, lo, hi, [0.0; 4], [c, 0]);
    }
    fn free(&self, f: usize, y: f32) -> bool {
        self.by[f] <= y
    }
    // the edge of a flat roof: a low wall with a coping
    fn parapet(&mut self, lo: Vec2, hi: Vec2, y: f32, high: f32, c: u32) {
        let t = 0.24;
        let far = (high < 0.8) as u32;
        self.block(far, v3(lo.x, y, hi.y - t), v3(hi.x, y + high, hi.y), c);
        self.block(far, v3(lo.x, y, lo.y), v3(hi.x, y + high, lo.y + t), c);
        self.block(far, v3(lo.x, y, lo.y + t), v3(lo.x + t, y + high, hi.y - t), c);
        self.block(far, v3(hi.x - t, y, lo.y + t), v3(hi.x, y + high, hi.y - t), c);
        let trim = self.o.house.col[1];
        let e = 0.03;
        self.block(1, v3(lo.x, y + high, hi.y - t - e), v3(hi.x, y + high + 0.06, hi.y + e), trim);
        self.block(1, v3(lo.x, y + high, lo.y - e), v3(hi.x, y + high + 0.06, lo.y + t + e), trim);
        self.block(1, v3(lo.x, y + high, lo.y + t + e), v3(lo.x + t + e, y + high + 0.06, hi.y - t - e), trim);
        self.block(1, v3(hi.x - t - e, y + high, lo.y + t + e), v3(hi.x, y + high + 0.06, hi.y - t - e), trim);
    }
    // a ledge round the top of old walls, only where nobody stands against it
    fn cornice(&mut self, lo: Vec2, hi: Vec2, y: f32, high: f32, by: f32, list: u32) {
        let out = |f| if self.free(f, y - 1.0) { by } else { 0.0 };
        let (a, b) = (v3(lo.x - out(3), y, lo.y - out(1)), v3(hi.x + out(2), y + high, hi.y + out(0)));
        let trim = self.o.house.col[1];
        self.block(list, a, b, trim);
    }
    fn thing(&mut self, k: Kind, p: Vec2, y: f32, turn: f32, size: f32, col: u32, own: u32) {
        let (s, c) = self.l.way.sin_cos();
        let h = self.o.house.at;
        self.o.things.push((k, Thing { at: [h[0] + c * p.x - s * p.y, h[1] + y, h[2] + s * p.x + c * p.y], turn: self.l.way + turn, size, col, own, more: 0 }));
    }
    fn lamp(&mut self, p: Vec3, far: f32, strong: f32, col: Rgb) {
        let (s, c) = self.l.way.sin_cos();
        let h = self.o.house.at;
        self.o.lamps.push(Lamp { at: [h[0] + c * p.x - s * p.z, h[1] + p.y, h[2] + s * p.x + c * p.z, far], col: [col[0], col[1], col[2], strong], way: [-s * 0.5, -0.86, c * 0.5, -0.35] });
    }
    // what stands on a flat roof: the head of the stairs, the machine of the lift, coolers, vents, a tank, aerials
    fn on_roof(&mut self, lo: Vec2, hi: Vec2, y: f32) {
        let (e, size) = (era(self.l.year), hi - lo);
        if size.min_element() < 6.0 {
            return;
        }
        let wall = self.o.house.col[0];
        let roof = of([0.17, 0.17, 0.165], FELT);
        let lift = self.l.storeys > 4;
        // the head of the stairs, off the edge
        let s = Vec2::new(3.0, 5.2).min(size * 0.4);
        let at = lo + (size - s) * Vec2::new(self.d.of(0.25, 0.75), self.d.of(0.15, 0.55));
        let high = if lift { 3.3 } else { 2.5 };
        self.block(0, v3(at.x, y, at.y), v3(at.x + s.x, y + high, at.y + s.y), wall);
        self.block(1, v3(at.x - 0.12, y + high, at.y - 0.12), v3(at.x + s.x + 0.12, y + high + 0.14, at.y + s.y + 0.12), roof);
        self.block(1, v3(at.x + 0.4, y + 0.05, at.y + s.y), v3(at.x + 1.35, y + 2.1, at.y + s.y + 0.04), of([0.16, 0.17, 0.17], METAL));
        // the others stand in rows, clear of it
        let clear = |p: Vec2, r: f32| p.cmpge(lo + 1.0 + r).all() && p.cmple(hi - 1.0 - r).all() && (p.x + r < at.x - 0.6 || p.x - r > at.x + s.x + 0.6 || p.y + r < at.y - 0.6 || p.y - r > at.y + s.y + 1.4);
        let work = matches!(self.l.build, Build::Tower | Build::Office | Build::Hotel | Build::Hospital | Build::Mall | Build::Market | Build::Leisure);
        let grey = colour([0.42, 0.43, 0.43]);
        if work || e > 3 && self.d.next() < 0.5 {
            let (nx, nz) = if work { (((size.x / 7.0) as u32).clamp(1, 5), 2) } else { (2, 1) };
            let from = lo + size * Vec2::new(0.16, self.d.of(0.2, 0.7));
            for i in 0..nx * nz {
                let p = from + Vec2::new((i % nx) as f32 * 3.4, (i / nx) as f32 * 2.6);
                if clear(p, 1.2) {
                    self.thing(Kind::Cooler, p, y, 0.0, 1.0, grey, i);
                }
            }
        }
        for i in 0..2 + (size.x * size.y / 90.0) as u32 {
            let p = lo + size * Vec2::new(self.d.next(), self.d.next());
            if clear(p, 0.4) {
                let k = if self.d.next() < 0.7 { Kind::Vent } else { Kind::Dish };
                let t = self.d.of(-0.7, 0.7);
                self.thing(k, p, y, t, 1.0, grey, i);
            }
        }
        if e < 3 && self.l.storeys > 4 && self.d.next() < 0.7 {
            let p = lo + size * Vec2::new(self.d.of(0.2, 0.8), self.d.of(0.2, 0.8));
            if clear(p, 1.9) {
                self.thing(Kind::Tank, p, y, 0.3, 1.0, colour([0.18, 0.115, 0.07]), 0);
            }
        }
        if self.d.next() < 0.6 {
            let p = at + s * 0.5;
            self.thing(Kind::Mast, p, y + high, 0.0, if lift { 1.3 } else { 0.8 }, grey, 0);
        }
    }
    // a roof with two slopes (hip 0) or four, its ridge along x or along z
    fn ridge(&mut self, lo: Vec2, hi: Vec2, y: f32, high: f32, over: f32, hip: f32, along: bool) {
        let c = self.o.house.col[3];
        // it comes out over the eaves, and there it lies lower
        let size = hi - lo;
        let half = if along { size.y } else { size.x } * 0.5;
        let k = high / half;
        let ends = |f: usize, s: &Self| if s.free(f, y + 0.5) { over } else { 0.0 };
        let (l, r, b, f) = (ends(3, self), ends(2, self), ends(1, self), ends(0, self));
        let (lo, hi) = if along { (lo - Vec2::new(l * 0.6, over), hi + Vec2::new(r * 0.6, over)) } else { (lo - Vec2::new(over, b * 0.6), hi + Vec2::new(over, f * 0.6)) };
        let size = hi - lo;
        let e = if along { (half + over) / size.x * hip } else { (half + over) / size.y * hip };
        let e = e.min(0.49);
        let inset = if along { [if l > 0.0 { e } else { 0.0 }, if r > 0.0 { e } else { 0.0 }, 0.5, 0.5] } else { [0.5, 0.5, if b > 0.0 { e } else { 0.0 }, if f > 0.0 { e } else { 0.0 }] };
        self.add(0, ROOF, v3(lo.x, y - k * over, lo.y), v3(hi.x, y + high, hi.y), inset, [c, 0]);
        if over > 0.0 {
            // gutters
            let g = of([0.30, 0.31, 0.31], METAL);
            let (y0, y1) = (y - k * over - 0.06, y - k * over + 0.07);
            if along {
                self.block(1, v3(lo.x, y0, hi.y - 0.02), v3(hi.x, y1, hi.y + 0.11), g);
                self.block(1, v3(lo.x, y0, lo.y - 0.11), v3(hi.x, y1, lo.y + 0.02), g);
            } else {
                self.block(1, v3(hi.x - 0.02, y0, lo.y), v3(hi.x + 0.11, y1, hi.y), g);
                self.block(1, v3(lo.x - 0.11, y0, lo.y), v3(lo.x + 0.02, y1, hi.y), g);
            }
        }
    }
    fn chimney(&mut self, p: Vec2, y0: f32, y1: f32, wide: Vec2) {
        let c = of(one(&mut self.d, &BRICKS[..4]), BRICK);
        self.block(0, v3(p.x - wide.x, y0, p.y - wide.y), v3(p.x + wide.x, y1, p.y + wide.y), c);
        self.block(1, v3(p.x - wide.x - 0.06, y1 - 0.22, p.y - wide.y - 0.06), v3(p.x + wide.x + 0.06, y1 - 0.06, p.y + wide.y + 0.06), c);
        let pots = ((wide.max_element() * 2.0 / 0.36) as i32).max(1);
        for i in 0..pots {
            let t = (i as f32 + 0.5) / pots as f32 * 2.0 - 1.0;
            let q = p + if wide.x > wide.y { Vec2::new(t * wide.x, 0.0) } else { Vec2::new(0.0, t * wide.y) };
            self.block(1, v3(q.x - 0.10, y1, q.y - 0.10), v3(q.x + 0.10, y1 + 0.34, q.y + 0.10), of([0.34, 0.15, 0.085], RENDER));
        }
    }
    // a sign with writing on a wall that looks to the street
    fn sign(&mut self, lo: Vec3, hi: Vec3, c: Rgb, name: u32, list: u32) {
        self.add(list, SIGN, lo, hi, [0.0; 4], [of(c, METAL), self.names + name]);
    }
    // balconies in front of every bay that has one, for the storeys from..to of the walls lo..hi
    fn balconies(&mut self, lo: Vec2, hi: Vec2, from: u32, to: u32, look: u32) {
        let h = self.o.house;
        let kind = h.kind(4);
        let (n, bay) = h.bays(0, hi.x - lo.x);
        let high = h.half[2];
        let deep = if look == 0 { 0.95 } else { 1.45 };
        for face in 0..2 {
            if !self.free(face, high * (to as f32 - 0.5)) {
                continue;
            }
            // those side by side are one
            let mut i = 0;
            while i < n {
                let on = |i: u32| i < n && has_balcony(kind, i, n);
                if !on(i) {
                    i += 1;
                    continue;
                }
                let a = i;
                while on(i) && i - a < if kind == 3 { 1 } else { 2 } {
                    i += 1;
                }
                let side = |k: u32| lo.x + h.more[0] + k as f32 * bay;
                let (x0, x1) = if face == 0 { (side(a) + 0.12, side(i) - 0.12) } else { (-(side(i) - 0.12) + lo.x + hi.x, -(side(a) + 0.12) + lo.x + hi.x) };
                for j in from..to {
                    let y = j as f32 * high;
                    let (z0, z1) = if face == 0 { (hi.y, hi.y + deep) } else { (lo.y - deep, lo.y) };
                    self.block(1, v3(x0, y - 0.17, z0), v3(x1, y + 0.02, z1), if look == 1 { of([0.36, 0.35, 0.33], CONCRETE) } else { h.col[1] });
                    let z = if face == 0 { (z1 - 0.07, z1) } else { (z0, z0 + 0.07) };
                    match look {
                        // a slab of concrete or a coloured panel in front, open at the sides
                        1 => {
                            self.block(1, v3(x0, y - 0.05, z.0), v3(x1, y + 1.0, z.1), h.col[1]);
                            for x in [x0, x1 - 0.07] {
                                self.block(1, v3(x, y, z0), v3(x + 0.07, y + 1.0, z1), of([0.36, 0.35, 0.33], CONCRETE));
                            }
                        }
                        _ => self.add(2, RAIL, v3(x0 + 0.03, y + 0.02, z0 + if face == 1 { 0.04 } else { 0.0 }), v3(x1 - 0.03, y + 1.07, z1 - if face == 0 { 0.04 } else { 0.0 }), [0.0; 4], [of(IRON, 0), face as u32]),
                    }
                }
            }
        }
    }
    // awnings, boards with names and hanging signs over the shops of a ground floor. Their light lies on the pavement
    fn shops(&mut self, lo: Vec2, hi: Vec2, of_names: Option<u32>) {
        let h = self.o.house;
        let (n, bay) = h.bays(0, hi.x - lo.x);
        let high = h.half[2];
        let side = |k: u32| lo.x + h.more[0] + k as f32 * bay;
        // the door in the middle is of the house; left and right of it is one shop each
        for (a, b) in [(0, n / 2), (n / 2 + 1, n)] {
            if a >= b {
                continue;
            }
            let (x0, x1) = (side(a) + 0.12, side(b) - 0.12);
            let name = of_names.unwrap_or_else(|| (self.d.next() * OF_SHOPS as f32) as u32);
            let c = one(&mut self.d, &[[0.02, 0.05, 0.045], [0.12, 0.015, 0.015], [0.018, 0.028, 0.07], [0.025, 0.025, 0.027], [0.50, 0.46, 0.38], [0.20, 0.10, 0.02], [0.03, 0.085, 0.05], [0.42, 0.24, 0.05]]);
            let wide = (x1 - x0).min(5.2);
            let mid = (x0 + x1) * 0.5;
            self.block(1, v3(x0, high - 0.56, hi.y), v3(x1, high - 0.04, hi.y + 0.09), of(c, WOOD));
            self.sign(v3(mid - wide * 0.5, high - 0.54, hi.y + 0.09), v3(mid + wide * 0.5, high - 0.06, hi.y + 0.12), c, name, 1);
            if self.d.next() < 0.55 {
                let cloth = one(&mut self.d, &GAY);
                let stripe = (self.d.next() < 0.45) as u32 * 2;
                self.add(1, CLOTH, v3(x0, high - 1.05, hi.y + 0.02), v3(x1, high - 0.60, hi.y + 1.35), [0.0, 0.0, 0.0, 0.97], [of(cloth, RENDER), stripe]);
            }
            if self.d.next() < 0.4 {
                let x = if self.d.next() < 0.5 { x0 + 0.1 } else { x1 - 0.18 };
                self.sign(v3(x, high - 0.02, hi.y + 0.12), v3(x + 0.08, high + 0.62, hi.y + 0.95), c, name, 1);
                self.block(1, v3(x + 0.02, high + 0.62, hi.y), v3(x + 0.06, high + 0.66, hi.y + 0.95), of(IRON, 0));
            }
            self.lamp(v3(mid, high * 0.62, hi.y + 0.4), 8.5, 1.5, [1.0, 0.86, 0.66]);
        }
    }
    // a light over the front door, and steps up to it
    fn door(&mut self, z: f32, light: bool) {
        let up = self.o.house.at[3];
        let _ = up;
        if light {
            self.block(1, v3(-0.10, 2.62, z), v3(0.10, 2.86, z + 0.16), of([0.5, 0.48, 0.42], METAL));
            self.lamp(v3(0.0, 2.6, z + 0.35), 6.0, 1.1, [1.0, 0.78, 0.52]);
        }
    }
    fn canopy(&mut self, wide: f32, deep: f32, y: f32, z: f32, c: u32) {
        self.block(0, v3(-wide, y, z), v3(wide, y + 0.26, z + deep), c);
        for x in [-wide + 0.25, wide - 0.25] {
            self.block(1, v3(x - 0.06, 0.0, z + deep - 0.4), v3(x + 0.06, y, z + deep - 0.28), of([0.28, 0.28, 0.28], METAL));
        }
        self.lamp(v3(0.0, y - 0.1, z + deep * 0.5), 9.0, 2.2, [1.0, 0.86, 0.68]);
    }
    // machines against the wall, one here and there
    fn coolers(&mut self, lo: Vec2, hi: Vec2, share_: f32) {
        let h = self.o.house;
        for face in 0..2usize {
            let (n, bay) = h.bays(face, hi.x - lo.x);
            for j in 1..self.l.storeys as u32 {
                for i in 0..n {
                    let o = h.hole(face, i, n, j, bay);
                    if o.what != What::Window || !self.free(face, j as f32 * h.half[2]) || self.d.next() > share_ {
                        continue;
                    }
                    let x = lo.x + h.more[0] + (i as f32 + 0.5) * bay + self.d.of(-0.2, 0.2);
                    let x = if face == 0 { x } else { lo.x + hi.x - x };
                    let y = j as f32 * h.half[2] + o.lo - 0.68;
                    let z = if face == 0 { (hi.y, hi.y + 0.32) } else { (lo.y - 0.32, lo.y) };
                    self.block(1, v3(x - 0.40, y, z.0), v3(x + 0.40, y + 0.56, z.1), of([0.50, 0.50, 0.48], METAL));
                }
            }
        }
    }
}

// how a building of that kind and year is made. What is left to chance hangs on its key
fn style(l: &Lot, d: &mut Dice) -> Style {
    use Build::*;
    let (e, h) = (era(l.year), l.high);
    let brick = of(one(d, &BRICKS), BRICK);
    let stone = of(one(d, &STONES), ASHLAR);
    let render = of(one(d, &RENDERS), RENDER);
    let concrete = of(one(d, &CONCRETES), CONCRETE);
    let metal = of(one(d, &METALS), METAL);
    let pale = of(PALE, ASHLAR);
    let white = of(WHITE, RENDER);
    let felt = if d.next() < 0.5 { of([0.115, 0.115, 0.115], FELT) } else { of([0.27, 0.262, 0.245], GRAVEL) };
    let tiles = if d.next() < 0.6 { of(one(d, &[[0.31, 0.125, 0.072], [0.24, 0.092, 0.058], [0.20, 0.13, 0.095]]), TILES) } else { of([0.095, 0.10, 0.112], SLATE) };
    let frame = |d: &mut Dice| of(if e < 3 { one(d, &[FRAMES[0], FRAMES[0], FRAMES[2], FRAMES[4]]) } else if e < 5 { one(d, &[FRAMES[0], FRAMES[3], FRAMES[2]]) } else { one(d, &[FRAMES[1], FRAMES[1], FRAMES[3], FRAMES[0]]) }, 0);
    let fr = frame(d);
    let r = d.next();
    let old = Style { wall: if r < 0.45 { brick } else if r < 0.85 { render } else { stone }, trim: pale, frame: fr, roof: tiles, win: PUNCHED, low: DOOR, round: 1, glass: 0, bal: 0, pat: 3, bay: 2.7, part: 0.42, sill: 0.75, head: h - 0.50, deep: 0.24, room: 1.6 };
    let mid = Style { wall: if r < 0.5 { render } else { brick }, trim: white, round: 2, pat: 0, bay: 3.0, part: 0.50, sill: 0.85, head: h - 0.45, deep: 0.18, ..old };
    let slab = Style { wall: concrete, trim: of(one(d, &GAY), RENDER), frame: fr, roof: felt, win: PUNCHED, low: DOOR, round: 0, glass: 0, bal: 0, pat: 1, bay: 3.3, part: 0.56, sill: 0.90, head: h - 0.42, deep: 0.14, room: 1.0 };
    let new = Style { wall: if r < 0.5 { white } else if r < 0.75 { brick } else { render }, trim: metal, pat: 0, part: 0.52, sill: 0.35, head: h - 0.34, deep: 0.26, ..slab };
    let glass = Style { wall: of(one(d, &METALS[1..]), METAL), trim: of([0.30, 0.31, 0.32], METAL), frame: of(one(d, &[FRAMES[1], FRAMES[3], [0.10, 0.11, 0.115]]), 0), roof: felt, win: CURTAIN, low: LOBBY, round: 0, glass: 1 + (d.next() * 3.99) as u32, bal: 0, pat: 2, bay: 1.5, part: 1.0, sill: 0.0, head: h, deep: 0.05, room: 4.0 };
    let bands = Style { wall: if r < 0.5 { concrete } else if r < 0.8 { stone } else { brick }, win: RIBBON, low: LOBBY, glass: if d.next() < 0.4 { 3 } else { 0 }, pat: 2, bay: 1.6, part: 1.0, sill: 0.85, head: h - 0.55, deep: 0.20, room: 3.0, ..slab };
    match l.build {
        Tower | Office if e < 3 => Style { wall: if r < 0.6 { stone } else { brick }, roof: felt, low: LOBBY, pat: 3, round: 2, bay: 2.4, part: 0.50, sill: 0.80, room: 2.0, ..old },
        Tower | Office if e < 5 => if r < 0.45 { bands } else if r < 0.75 { Style { win: PUNCHED, bay: 2.4, part: 0.68, sill: 0.75, head: h - 0.5, deep: 0.42, pat: 1, low: LOBBY, room: 2.0, ..slab } } else { Style { glass: 3, wall: of(METALS[4], METAL), ..glass } },
        Tower => glass,
        Office => if r < 0.45 { glass } else if r < 0.75 { bands } else { Style { wall: if r < 0.87 { brick } else { stone }, win: PUNCHED, low: LOBBY, bay: 2.7, part: 0.62, sill: 0.25, head: h - 0.45, deep: 0.38, pat: 0, room: 2.0, ..new } },
        Hotel if e < 3 => Style { low: LOBBY, roof: tiles, bay: 2.9, ..old },
        Hotel => Style { win: PUNCHED, low: LOBBY, bay: 3.5, part: 0.60, sill: 0.45, head: h - 0.4, deep: 0.22, pat: if r < 0.5 { 1 } else { 0 }, wall: if r < 0.5 { concrete } else { render }, trim: metal, glass: 4, ..new },
        Flats if e < 2 => Style { bal: 2, ..old },
        Flats if e == 2 => mid,
        Flats if e < 5 => Style { bal: if r < 0.6 { 1 } else { 2 }, pat: if d.next() < 0.6 { 1 } else { 4 }, ..slab },
        Flats => Style { bal: if r < 0.5 { 2 } else { 1 }, pat: if d.next() < 0.3 { 4 } else { 0 }, ..new },
        Mixed if e < 2 => Style { low: SHOPS, bal: if d.next() < 0.3 { 2 } else { 0 }, bay: 2.8, ..old },
        Mixed if e == 2 => Style { low: SHOPS, ..mid },
        Mixed if e < 5 => Style { low: SHOPS, pat: if d.next() < 0.5 { 4 } else { 1 }, ..slab },
        Mixed => Style { low: SHOPS, bal: 2, ..new },
        Terrace => {
            let s = if e < 2 { old } else if e < 5 { mid } else { new };
            Style { wall: if d.next() < 0.7 { brick } else { s.wall }, trim: if d.next() < 0.6 { white } else { pale }, roof: tiles, low: DOOR, pat: 0, round: 2, bay: (l.half.0 * 2.0 / 3.0).clamp(1.7, 3.0), part: 0.45, sill: 0.80, bal: 0, deep: 0.16, room: 1.0, ..s }
        }
        Villa if e < 5 => Style { wall: if r < 0.55 { render } else if r < 0.8 { brick } else { of([0.33, 0.21, 0.125], WOOD) }, trim: white, roof: tiles, low: DOOR, round: if e < 3 { 1 } else { 0 }, pat: 0, bay: 2.9, part: 0.48, sill: 0.85, ..mid },
        Villa => Style { wall: if r < 0.6 { white } else { of(one(d, &[[0.17, 0.10, 0.06], [0.30, 0.19, 0.11], [0.07, 0.07, 0.07]]), WOOD) }, bay: 3.0, part: 0.66, sill: 0.20, low: DOOR, frame: of(FRAMES[1], 0), pat: 0, ..new },
        Shop => Style { wall: if e < 3 { brick } else { render }, trim: if e < 3 { pale } else { white }, low: SHOPS, win: BLANK, pat: 0, bay: 3.0, ..slab },
        Market => Style { wall: if r < 0.5 { metal } else if r < 0.75 { brick } else { render }, trim: of(one(d, &GAY), METAL), low: LOBBY, win: BLANK, pat: 2, bay: 2.6, ..slab },
        Mall => Style { wall: if r < 0.5 { of([0.50, 0.485, 0.45], ASHLAR) } else { of(METALS[2], METAL) }, trim: of(one(d, &GAY), METAL), low: LOBBY, win: BLANK, pat: 2, bay: 3.2, glass: 0, ..slab },
        School if e < 3 => Style { win: GRID, low: DOOR, bay: 3.2, part: 0.66, sill: 0.95, head: h - 0.5, wall: brick, round: 2, room: 2.0, ..old },
        School => Style { win: RIBBON, low: DOOR, wall: if r < 0.6 { brick } else { white }, bay: 1.7, room: 4.0, sill: 0.85, head: h - 0.5, deep: 0.2, pat: 0, ..slab },
        Hospital if e < 3 => Style { low: LOBBY, wall: brick, ..old },
        Hospital => Style { win: RIBBON, low: LOBBY, wall: white, bay: 1.7, room: 2.0, sill: 0.95, head: h - 0.75, deep: 0.16, pat: 1, trim: of([0.10, 0.24, 0.36], METAL), ..slab },
        Civic if e < 4 => Style { wall: stone, trim: of([0.50, 0.465, 0.39], ASHLAR), win: if r < 0.5 { ARCHED } else { PUNCHED }, bay: 3.0, part: 0.46, sill: 0.85, head: h - 0.6, deep: 0.34, roof: if r < 0.7 { of(COPPER, SHEET) } else { tiles }, room: 2.0, ..old },
        Civic => Style { low: LOBBY, wall: concrete, bay: 2.4, part: 0.6, deep: 0.5, sill: 0.3, ..slab },
        Station if e < 4 => Style { wall: if r < 0.6 { brick } else { stone }, win: ARCHED, low: LOBBY, bay: 3.8, part: 0.60, sill: 0.9, head: h - 0.35, deep: 0.36, roof: of([0.095, 0.10, 0.112], SLATE), room: 6.0, ..old },
        Station => Style { low: LOBBY, ..glass },
        Works => Style { wall: if e < 5 { brick } else { metal }, win: GRID, low: GATES, bay: 5.4, part: 0.72, sill: 1.5, head: (h - 1.0).min(5.2), deep: 0.2, pat: 0, round: if e < 4 { 2 } else { 0 }, frame: of(FRAMES[4], 0), roof: of([0.21, 0.21, 0.205], SHEET), room: 8.0, ..slab },
        Storage => Style { wall: metal, trim: of(one(d, &GAY), METAL), win: BLANK, low: GATES, bay: 6.2, pat: 2, roof: of([0.33, 0.335, 0.335], SHEET), ..slab },
        CarPark => Style { win: DECK, low: SAME, bay: 5.2, deep: 0.3, pat: 0, ..slab },
        Worship => Style { wall: if r < 0.6 { stone } else { brick }, win: ARCHED, low: DOOR, bay: 4.2, part: 0.34, sill: 2.0, head: h - 0.7, deep: 0.45, pat: 0, round: 1, trim: pale, glass: 3, roof: if r < 0.5 { of([0.095, 0.10, 0.112], SLATE) } else { of(COPPER, SHEET) }, room: 9.0, ..old },
        Leisure => Style { wall: if r < 0.5 { of(METALS[1], METAL) } else { brick }, trim: of(one(d, &GAY), METAL), win: BLANK, low: LOBBY, bay: 2.4, pat: 2, ..slab },
    }
}
pub fn build(l: &Lot, n: u32, level: &Level, by: [f32; 4], names: u32) -> Made {
    use Build::*;
    let mut d = Dice(l.key ^ 0x5eed);
    let s = style(l, &mut d);
    let e = era(l.year);
    // it stands on the highest place of its ground: the land nowhere comes up through a floor
    let corners = l.corners().map(|p| level.at(Vec2::new(p.0, p.1)));
    let base = corners.iter().copied().fold(level.at(Vec2::new(l.front().0, l.front().1)), f32::max) + UP + 0.03;
    let foot = corners.iter().copied().fold(f32::MAX, f32::min) - base - 0.4;
    // what it is for: work, a shop or open to all, flats, a house
    let what = match l.build { Tower | Office | Works | Storage | CarPark => 0, Flats | Mixed | Hotel | Hospital => 2, Terrace | Villa => 3, _ => 1 };
    let curtain = s.win == CURTAIN || s.win == RIBBON;
    let house = House {
        at: [l.at.0, base, l.at.1, l.way],
        half: [l.half.0, l.half.1, l.high, l.storeys as f32],
        win: [s.bay, s.part, s.sill, s.head],
        more: [if s.win == CURTAIN { 0.08 } else if curtain { 0.35 } else if matches!(l.build, Terrace | CarPark) { 0.12 } else { 0.45 }, s.deep, s.room, match l.build { Works | Storage | CarPark => 0.4, _ => 1.0 }],
        col: [s.wall, s.trim, s.frame, s.roof],
        id: [l.key, 0, s.win | s.low << 4 | s.round << 8 | s.glass << 12 | s.bal << 16 | s.pat << 20, what << 16 | l.year as u32],
    };
    let mut m = Maker { l, n, d, o: Made { house, main: vec![], near: vec![], holes: vec![], things: vec![], lamps: vec![] }, by, names };
    let (hw, hd, high, num) = (l.half.0, l.half.1, l.high, l.storeys as f32);
    let (lo, hi, top) = (Vec2::new(-hw, -hd), Vec2::new(hw, hd), high * num);
    let sign_c = |m: &mut Maker| one(&mut m.d, &[[0.02, 0.05, 0.12], [0.12, 0.015, 0.015], [0.03, 0.03, 0.033], [0.02, 0.085, 0.05]]);
    // (a board in the middle of the front, as wide as it may be)
    let board = |m: &mut Maker, wide: f32, high: f32, y: f32, z: f32, name: u32| { let c = sign_c(m); let w = wide.min(high * 4.4) * 0.5; m.sign(v3(-w, y, z), v3(w, y + high, z + 0.16), c, name, 0) };
    let pick = |m: &mut Maker, a: u32, n: u32| a + ((m.d.next() * n as f32) as u32).min(n - 1);
    match l.build {
        Tower => {
            // a foot as wide as the ground, a shaft, perhaps a narrower head
            let low = (num / 7.0).floor().clamp(1.0, 4.0) * high;
            let kind = m.d.next();
            let off = if e < 3 { 0.10 } else { 0.07 + 0.09 * m.d.next() };
            let a = Vec2::new((hw * off).max(1.2), (hd * off).max(1.2));
            let up = (num * m.d.of(0.55, if e < 3 { 0.70 } else { 0.85 })).floor().max(low / high + 1.0) * high;
            m.walls(lo, hi, foot, low);
            m.parapet(lo, hi, low, 0.9, s.wall);
            if e < 3 {
                // steps towards the top, as the light of the street asked for
                let up2 = ((num * 0.86).floor() * high).max(up);
                m.walls(lo + a, hi - a, low, up);
                m.walls(lo + a * 2.2, hi - a * 2.2, up, up2);
                m.walls(lo + a * 3.6, hi - a * 3.6, up2, top);
                m.cornice(lo + a, hi - a, up - 0.1, 0.5, 0.2, 0);
                m.cornice(lo + a * 2.2, hi - a * 2.2, up2 - 0.1, 0.5, 0.2, 0);
                m.add(0, ROOF, v3(lo.x + a.x * 3.6, top, lo.y + a.y * 3.6), v3(hi.x - a.x * 3.6, top + hw * 0.7, hi.y - a.y * 3.6), [0.42, 0.42, 0.42, 0.42], [of(COPPER, SHEET), 0]);
                m.thing(Kind::Mast, Vec2::ZERO, top + hw * 0.7, 0.0, 1.8, colour([0.3; 3]), 0);
            } else if kind < 0.4 {
                // two halves, one higher than the other
                let x = hw * m.d.of(-0.25, 0.25);
                m.walls(lo + a, Vec2::new(x, hi.y - a.y), low, up);
                m.walls(Vec2::new(x, lo.y + a.y * 1.5), hi - a, low, top);
                m.parapet(lo + a, Vec2::new(x, hi.y - a.y), up, 1.1, s.wall);
                m.parapet(Vec2::new(x, lo.y + a.y * 1.5), hi - a, top, 1.6, s.wall);
                m.on_roof(lo + a, Vec2::new(x, hi.y - a.y), up);
                m.on_roof(Vec2::new(x, lo.y + a.y * 1.5), hi - a, top);
            } else {
                let b = if kind < 0.7 { a * 2.0 } else { a };
                m.walls(lo + a, hi - a, low, up);
                m.walls(lo + b, hi - b, up, top);
                if kind < 0.7 {
                    m.parapet(lo + a, hi - a, up, 1.1, s.wall);
                }
                // the machines stand behind blinds
                let c = b + Vec2::splat(0.5);
                m.block(0, v3(lo.x + c.x, top, lo.y + c.y), v3(hi.x - c.x, top + 4.2, hi.y - c.y), s.trim);
                m.on_roof(lo + c, hi - c, top + 4.2);
            }
            m.canopy(3.2, 2.6, high - 0.42, hd, s.trim);
        }
        Office | Hospital | Hotel => {
            let narrow = l.build != Office && hd > 9.0 && num > 3.0;
            let low = if narrow { (2.0f32).min(num - 1.0) * high } else { 0.0 };
            // over two storeys as deep as the ground stands a slab with a corridor in the middle
            let deep = if narrow { 8.2f32.min(hd) } else { hd };
            let (a, b) = (Vec2::new(-hw, -deep), Vec2::new(hw, deep));
            if narrow {
                m.walls(lo, hi, foot, low);
                m.parapet(lo, hi, low, 0.9, s.wall);
                m.on_roof(Vec2::new(lo.x, deep), hi, low);
            }
            // the last storey of a newer one stands back from the edge
            let back = l.build == Office && e > 4 && num > 4.0;
            let end = if back { top - high } else { top };
            m.walls(a, b, if narrow { low } else { foot }, end);
            m.parapet(a, b, end, 0.95, s.wall);
            if back {
                let c = Vec2::splat(2.4);
                m.walls(a + c, b - c, end, top);
                m.on_roof(a + c, b - c, top);
            } else if e < 3 {
                m.cornice(a, b, end - 0.15, 0.6, 0.55, 0);
                m.on_roof(a, b, end);
            } else {
                m.on_roof(a, b, end);
            }
            match l.build {
                Hotel => {
                    let name = pick(&mut m, 40, 3);
                    let c = sign_c(&mut m);
                    m.canopy(hw.min(4.5), 3.4, high - 0.42, hd, s.trim);
                    m.sign(v3(hw * 0.72, (top * 0.45).max(high * 1.5), deep.max(0.0) + 0.1), v3(hw * 0.72 + 0.35, (top * 0.45).max(high * 1.5) + (top * 0.4).min(12.0), deep + 1.55), c, name, 0);
                }
                Hospital => {
                    m.canopy(hw.min(6.0), 5.0, high - 0.42, hd, s.trim);
                    m.sign(v3(-5.0, top + 1.0, deep - 0.4), v3(5.0, top + 3.1, deep - 0.2), [0.02, 0.09, 0.20], 43, 0);
                }
                _ => m.canopy(2.6, 2.0, high - 0.42, hd, s.trim),
            }
        }
        Flats | Mixed => {
            let set = e > 5 && num > 3.0;
            let end = if set { top - high } else { top };
            m.walls(lo, hi, foot, end);
            let look = if e < 3 { 0 } else if e < 5 { 1 } else { 2 };
            if e < 3 {
                m.cornice(lo, hi, end - 0.12, 0.45, if e < 2 { 0.5 } else { 0.25 }, 0);
                if m.d.next() < 0.62 {
                    // a steep roof with a flat one on it, and windows in the steep part
                    let (y, up) = (end + 0.33, 2.5);
                    let e4 = [0, 1, 2, 3].map(|f| m.free(f, end));
                    let c = s.roof;
                    let i = [if e4[3] { 0.7 / (2.0 * hw) } else { 0.0 }, if e4[2] { 0.7 / (2.0 * hw) } else { 0.0 }, 0.9 / (2.0 * hd), 0.9 / (2.0 * hd)];
                    m.add(0, ROOF, v3(lo.x, y, lo.y), v3(hi.x, y + up, hi.y), i, [c, 0]);
                    m.add(0, ROOF, v3(lo.x + if e4[3] { 0.7 } else { 0.0 }, y + up, lo.y + 0.9), v3(hi.x - if e4[2] { 0.7 } else { 0.0 }, y + up + 0.9, hi.y - 0.9), [0.0, 0.0, 0.5, 0.5], [of([0.17, 0.175, 0.18], SHEET), 0]);
                    let (n, bay) = house.bays(0, hw * 2.0);
                    for i in (0..n).filter(|i| n < 4 || i % 2 == 0) {
                        let x = lo.x + house.more[0] + (i as f32 + 0.5) * bay;
                        for (z0, z1) in [(hi.y - 1.6, hi.y - 0.14), (lo.y + 0.14, lo.y + 1.6)] {
                            m.add(0, BAY, v3(x - 0.68, y + 0.1, z0), v3(x + 0.68, y + 1.95, z1), [0.0; 4], [c, 1]);
                            m.block(1, v3(x - 0.82, y + 1.95, z0), v3(x + 0.82, y + 2.08, z1 + if z1 > 0.0 { 0.14 } else { 0.0 }), of([0.17, 0.175, 0.18], SHEET));
                        }
                    }
                    for x in [-hw + 0.5, hw - 0.5] {
                        m.chimney(Vec2::new(x, hd * 0.3), y + 1.0, y + up + 2.4, Vec2::new(0.32, 0.75));
                    }
                } else {
                    m.parapet(lo, hi, end + 0.33, 0.6, s.wall);
                    m.on_roof(lo, hi, end + 0.33);
                    m.chimney(Vec2::new(hw * 0.4, -hd * 0.5), end, end + 2.2, Vec2::new(0.7, 0.32));
                }
            } else {
                m.parapet(lo, hi, end, if set { 1.05 } else { 0.6 }, s.wall);
                if set {
                    let c = Vec2::splat(1.9);
                    m.walls(lo + c, hi - c, end, top);
                    m.parapet(lo + c, hi - c, top, 0.35, s.wall);
                    m.on_roof(lo + c, hi - c, top);
                } else {
                    m.on_roof(lo, hi, end);
                }
            }
            if s.bal != 0 {
                m.balconies(lo, hi, 1, (end / high + 0.01) as u32, look);
            }
            if (3..5).contains(&e) {
                m.coolers(lo, hi, 0.10);
            }
            if l.build == Mixed {
                m.shops(lo, hi, None);
            } else {
                m.door(hd, true);
                if e > 2 {
                    m.block(1, v3(-1.5, 2.55, hd), v3(1.5, 2.72, hd + 1.3), s.trim);
                }
            }
        }
        Terrace => {
            m.walls(lo, hi, foot, top);
            let up = hd * m.d.of(0.62, 0.85);
            m.ridge(lo, hi, top, up, 0.32, 0.0, true);
            m.chimney(Vec2::new(hw - 0.42, 0.0), top + up * 0.55, top + up + 1.1, Vec2::new(0.42, 0.62));
            let (n, bay) = house.bays(0, hw * 2.0);
            if n > 2 && num > 1.0 && m.d.next() < 0.6 {
                // a bay window over one or two storeys
                let x = lo.x + house.more[0] + if m.d.next() < 0.5 { 0.5 } else { n as f32 - 0.5 } * bay;
                let h2 = high * if num > 2.0 { 2.0 } else { 1.0 };
                m.add(0, BAY, v3(x - bay * 0.44, foot, hd - 0.05), v3(x + bay * 0.44, h2, hd + 0.72), [0.0; 4], [s.wall, 0]);
                m.add(0, ROOF, v3(x - bay * 0.44 - 0.1, h2, hd - 0.05), v3(x + bay * 0.44 + 0.1, h2 + 0.45, hd + 0.84), [0.2, 0.2, 0.0, 0.9], [s.roof, 0]);
            }
            if m.d.next() < 0.5 {
                let k = up / hd;
                let w = 0.75;
                let z1 = hd * 0.62;
                let y = top + (hd - z1) * k;
                m.add(0, BAY, v3(-w, y - 0.15, 0.3), v3(w, y + 1.35, z1), [0.0; 4], [s.roof, 1]);
                m.add(0, ROOF, v3(-w - 0.15, y + 1.35, 0.0), v3(w + 0.15, y + 1.35 + 0.6, z1 + 0.15), [0.5, 0.5, 0.0, 0.0], [s.roof, 0]);
            }
            m.door(hd, true);
            m.block(1, v3(-0.95, 2.36, hd), v3(0.95, 2.48, hd + 0.62), s.trim);
        }
        Villa => {
            if e > 4 {
                // two boxes, the upper one pushed out over the lower one
                let k = m.d.of(0.55, 0.75);
                m.walls(lo, hi, foot, high);
                let b = Vec2::new(lo.x + 2.0 * hw * k, hi.y);
                if num > 1.0 {
                    m.walls(lo, b, high, top);
                    m.parapet(lo, b, top, 0.35, s.wall);
                    m.add(2, RAIL, v3(b.x, high + 0.05, lo.y + 0.1), v3(hi.x - 0.08, high + 1.05, hi.y - 0.08), [0.0; 4], [of(IRON, 0), 0]);
                }
                m.block(0, v3(-2.2, 2.62, hd), v3(2.2, 2.84, hd + 1.9), s.trim);
                m.door(hd, true);
            } else {
                m.walls(lo, hi, foot, top);
                let along = hw >= hd || m.d.next() < 0.5;
                let half = if along { hd } else { hw };
                let k = m.d.of(0.62, 0.95);
                let hip = if m.d.next() < 0.5 { 1.0 } else { 0.0 };
                m.ridge(lo, hi, top, half * k, 0.55, hip, along);
                m.chimney(Vec2::new(hw * 0.45, -hd * 0.2), top + half * k * 0.4, top + half * k + 0.9, Vec2::new(0.42, 0.34));
                // a porch over the door
                m.block(1, v3(-1.3, 0.0, hd), v3(1.3, 0.02, hd + 1.5), of([0.36, 0.35, 0.33], CONCRETE));
                for x in [-1.15, 1.05] {
                    m.block(1, v3(x, 0.0, hd + 1.32), v3(x + 0.1, 2.5, hd + 1.42), s.trim);
                }
                m.add(0, ROOF, v3(-1.5, 2.5, hd), v3(1.5, 3.2, hd + 1.65), [0.5, 0.5, 0.0, 0.0], [s.roof, 0]);
                m.door(hd, true);
            }
        }
        Shop => {
            m.walls(lo, hi, foot, top);
            m.parapet(lo, hi, top, 0.5, s.wall);
            m.on_roof(lo, hi, top);
            m.shops(lo, hi, None);
        }
        Market | Mall | Leisure => {
            m.walls(lo, hi, foot, top);
            m.parapet(lo, hi, top, 1.1, s.wall);
            m.on_roof(lo, hi, top);
            let name = match l.build { Market => pick(&mut m, 50, 2), Mall => pick(&mut m, 52, 2), _ => pick(&mut m, 55, 3) };
            let door = high.min(4.6);
            // over the doors a band in the colour of the firm; then a high field with its name
            let w = (hw * 0.45).clamp(4.0, 11.0);
            m.block(0, v3(-w, high.min(top) - 0.45, hd), v3(w, (top + 1.6).min(high + 4.6), hd + 0.35), s.trim);
            let y = high - 0.1;
            board(&mut m, w * 1.7, (top + 1.4 - y).clamp(1.2, 3.0), y + 0.1, hd + 0.35, name);
            m.canopy(w * 0.8, 3.0, door - 0.75, hd, s.trim);
            if l.build == Mall {
                // the hall in the middle has a roof of glass
                let q = Vec2::new(hw * 0.62, hd * 0.16);
                m.add(0, PANE, v3(-q.x, top, -q.y), v3(q.x, top + q.y * 0.9, q.y), [0.12, 0.12, 0.5, 0.5], [s.trim, 0]);
            }
            for x in [-hw * 0.8, hw * 0.8] {
                m.lamp(v3(x, 3.6, hd + 0.5), 9.0, 1.3, [1.0, 0.86, 0.68]);
            }
        }
        School | Civic => {
            m.walls(lo, hi, foot, top);
            let old = e < 4;
            let half = hd.min(9.0);
            if old {
                m.cornice(lo, hi, top - 0.1, 0.5, 0.5, 0);
                m.ridge(lo, hi, top + 0.4, half * 0.5, 0.0, 1.0, true);
            } else {
                m.parapet(lo, hi, top, 0.7, s.wall);
                m.on_roof(lo, hi, top);
            }
            if l.build == Civic && old && hw > 8.0 {
                // steps, columns and a gable before the door
                let (w, z) = (hw.min(9.0) * 0.72, hd + 2.6);
                for i in 0..4 {
                    let out = 0.34 * (3 - i) as f32;
                    m.block(0, v3(-w - out, -0.9, hd), v3(w + out, -0.02 - 0.0 * i as f32 - 0.14 * (3 - i) as f32, z + 0.3 + out), of([0.42, 0.40, 0.36], ASHLAR));
                }
                let up = (top - 0.4).min(high * 2.0);
                let c = colour([0.50, 0.465, 0.39]);
                for i in 0..6 {
                    let x = -w + 0.6 + (2.0 * w - 1.2) * i as f32 / 5.0;
                    m.thing(Kind::Column, Vec2::new(x, z - 0.35), 0.0, 0.0, up / 8.0, c, 0);
                }
                m.block(0, v3(-w, up, hd), v3(w, up + 0.95, z), s.trim);
                m.add(0, ROOF, v3(-w - 0.25, up + 0.95, hd - 1.5), v3(w + 0.25, up + 0.95 + w * 0.42, z + 0.25), [0.5, 0.5, 0.0, 0.0], [s.roof, 0]);
                m.sign(v3(-2.6, up + 0.2, z), v3(2.6, up + 0.75, z + 0.05), [0.36, 0.33, 0.27], if m.l.key & 1 == 0 { 46 } else { 47 }, 1);
                if num > 2.0 {
                    let t = 2.3;
                    let y = top + 0.4;
                    m.block(0, v3(-t, y, -t), v3(t, y + 8.0, t), s.wall);
                    m.cornice(Vec2::splat(-t), Vec2::splat(t), y + 8.0, 0.4, 0.3, 0);
                    for (a, b) in [(v3(-1.3, y + 4.4, t), v3(1.3, y + 7.0, t + 0.08)), (v3(-1.3, y + 4.4, -t - 0.08), v3(1.3, y + 7.0, -t)), (v3(t, y + 4.4, -1.3), v3(t + 0.08, y + 7.0, 1.3)), (v3(-t - 0.08, y + 4.4, -1.3), v3(-t, y + 7.0, 1.3))] {
                        m.add(0, CLOCK, a, b, [0.0; 4], [s.trim, 0]);
                    }
                    m.add(0, ROOF, v3(-t, y + 8.4, -t), v3(t, y + 13.4, t), [0.5; 4], [s.roof, 0]);
                }
            } else {
                let name = if l.build == School { pick(&mut m, 44, 2) } else { pick(&mut m, 46, 3) };
                m.canopy(2.4, 2.2, 2.75, hd, s.trim);
                board(&mut m, 7.0, 0.95, high + 0.05, hd, name);
                if l.build == School {
                    m.add(0, CLOCK, v3(-0.75, high * 1.0 + 1.35, hd), v3(0.75, high + 2.85, hd + 0.1), [0.0; 4], [s.trim, 0]);
                }
            }
            m.door(hd, false);
        }
        Station => {
            // a high hall in the middle with a glass roof, lower wings
            let (w, t) = (hw * 0.44, top + high * 0.9);
            m.walls(lo, Vec2::new(-w, hi.y), foot, top);
            m.walls(Vec2::new(w, lo.y), hi, foot, top);
            m.walls(Vec2::new(-w, lo.y), Vec2::new(w, hi.y), foot, t);
            for (a, b) in [(lo, Vec2::new(-w, hi.y)), (Vec2::new(w, lo.y), hi)] {
                if e < 4 {
                    m.cornice(a, b, top - 0.1, 0.45, 0.0, 0);
                    m.ridge(a, b, top + 0.35, 2.6, 0.0, 1.0, false);
                } else {
                    m.parapet(a, b, top, 0.9, s.wall);
                    m.on_roof(a, b, top);
                }
            }
            m.cornice(Vec2::new(-w, lo.y), Vec2::new(w, hi.y), t - 0.1, 0.5, 0.35, 0);
            m.add(0, PANE, v3(-w + 0.3, t + 0.4, lo.y + 0.3), v3(w - 0.3, t + 0.4 + w * 0.55, hi.y - 0.3), [0.5, 0.5, 0.0, 0.0], [s.trim, 0]);
            m.add(0, CLOCK, v3(-1.7, top - 0.2, hd), v3(1.7, top + 3.2, hd + 0.2), [0.0; 4], [s.trim, 0]);
            board(&mut m, w * 1.8, 1.2, high - 0.1, hd + 0.02, 49);
            m.canopy(w, 3.6, high - 0.75, hd, s.trim);
        }
        Works => {
            m.walls(lo, hi, foot, top);
            // teeth with a steep side of glass
            let n = (hd * 2.0 / 7.5).round().max(1.0);
            let deep = hd * 2.0 / n;
            for i in 0..n as u32 {
                let z = lo.y + deep * i as f32;
                m.add(0, SAW, v3(lo.x, top, z), v3(hi.x, top + 2.6, z + deep), [0.0, 0.0, 0.03, 0.97], [s.roof, 0]);
            }
            if e < 5 {
                let c = colour(one(&mut m.d, &BRICKS[..4]));
                m.thing(Kind::Stack, Vec2::new(hw * 0.6, -hd * 0.72), top - 1.0, 0.0, 1.0, c, 0);
            }
            let name = pick(&mut m, 60, 2);
            board(&mut m, 9.0, 1.1, (top - 1.35).min(5.4), hd, name);
            m.door(hd, true);
        }
        Storage => {
            m.walls(lo, hi, foot, top);
            m.ridge(lo, hi, top, hd * 0.16, 0.0, 0.0, true);
            let name = pick(&mut m, 58, 2);
            let c = sign_c(&mut m);
            let w = (hw * 0.3).min(4.6);
            m.sign(v3(-hw + 1.0, top - 1.9, hd), v3(-hw + 1.0 + 2.0 * w, top - 0.6, hd + 0.12), c, name, 0);
            m.block(1, v3(-hw, 0.0, hd), v3(-hw + 0.12, top, hd + 0.05), s.trim);
            for x in [-hw * 0.6, 0.0, hw * 0.6] {
                m.lamp(v3(x, 5.0, hd + 0.4), 10.0, 1.6, [1.0, 0.80, 0.56]);
            }
            // a ledge for lorries
            m.block(1, v3(-hw + 0.6, 4.62, hd), v3(hw - 0.6, 4.78, hd + 1.6), s.trim);
        }
        CarPark => {
            m.walls(lo, hi, foot, top);
            m.parapet(lo, hi, top, 1.05, s.wall);
            // the stairs in a tower at a corner, and cars on the top deck
            let t = Vec2::new(hw - 3.6, hd - 5.4);
            m.block(0, v3(t.x, top, t.y), v3(hw - 0.26, top + 3.4, hd - 0.26), s.trim);
            let c = sign_c(&mut m);
            m.sign(v3(hw - 3.4, top - 0.6, hd), v3(hw - 0.4, top + 2.9, hd + 0.2), c, 54, 0);
            for row in [-0.62f32, 0.62] {
                for i in 0..((hw * 2.0 - 2.0) / 2.6) as u32 {
                    let p = Vec2::new(-hw + 2.2 + i as f32 * 2.6, row * hd);
                    if m.d.next() < 0.55 && (p.x < t.x - 1.5 || p.y < t.y - 3.0) {
                        let k = (m.d.next() * 4.99) as usize;
                        let own = (m.d.next() * 65535.0) as u32;
                        let c = colour(one(&mut m.d, &[[0.62, 0.62, 0.61], [0.012, 0.012, 0.014], [0.10, 0.105, 0.11], [0.32, 0.33, 0.34], [0.018, 0.045, 0.13], [0.28, 0.015, 0.014]]));
                        let turn = if m.d.next() < 0.7 { 0.0 } else { std::f32::consts::PI };
                        m.thing(crate::kit::CARS[k], p, top, turn, 1.0, c, own);
                    }
                }
            }
        }
        Worship => {
            // a nave with a steep roof whose gable looks to the street, and a tower before it
            let w = hw.min(8.5);
            let t = (w * 0.34).clamp(1.8, 3.0);
            let (a, b) = (Vec2::new(-w, lo.y), Vec2::new(w, hi.y - t));
            m.walls(a, b, foot, top);
            m.ridge(a, b, top, w * 1.15, 0.3, 0.0, false);
            let y = top + w * 1.15 + 4.0;
            let (p, q) = (Vec2::new(-t, hi.y - 2.0 * t), Vec2::new(t, hi.y));
            m.walls(p, q, foot, high);
            m.block(0, v3(p.x, high, p.y), v3(q.x, y, q.y), s.wall);
            m.cornice(p, q, y, 0.4, 0.25, 0);
            m.add(0, ROOF, v3(p.x, y + 0.4, p.y), v3(q.x, y + 0.4 + t * 5.0, q.y), [0.5; 4], [s.roof, 0]);
            m.add(0, CLOCK, v3(-1.2, y - 3.4, q.y), v3(1.2, y - 1.0, q.y + 0.08), [0.0; 4], [s.trim, 0]);
            let n = ((b.y - a.y) / 4.2).round().max(1.0);
            for i in 0..=n as u32 {
                let z = a.y + (b.y - a.y) * i as f32 / n;
                for x in [-w - 0.55, w] {
                    m.add(0, ROOF, v3(x, foot, (z - 0.32).max(lo.y)), v3(x + 0.55, top - 0.6, (z + 0.32).min(b.y)), if x < 0.0 { [0.6, 0.0, 0.0, 0.0] } else { [0.0, 0.6, 0.0, 0.0] }, [s.wall, 1]);
                }
            }
            m.door(hd, true);
        }
    }
    m.o
}

// ---- all of them
#[derive(Default)]
pub struct Facades {
    pub houses: Vec<House>,
    pub main: Vec<Piece>,
    pub near: Vec<Piece>,
    pub holes: Vec<Piece>,
    pub of: Vec<[std::ops::Range<u32>; 3]>, // the pieces of each building
    pub floors: Vec<u32>,
    pub units: Vec<Home>, // in the order `floors` counts them
    pub things: Vec<(Kind, Thing)>,
    pub lamps: Vec<Lamp>,
}
// a home or a business, as its windows need to know it
#[derive(Clone, Copy, Debug)]
pub struct Home {
    pub key: u32,
    pub build: Build,
    pub shop: bool,
    pub empty: bool,
}
// how high a neighbour stands against each side of a building, closer than any window may look at
fn against(c: &City) -> Vec<[f32; 4]> {
    const Q: f32 = 32.0;
    let mut near = std::collections::HashMap::<(i32, i32), Vec<u32>>::new();
    let cell = |p: Vec2| ((p.x / Q).floor() as i32, (p.y / Q).floor() as i32);
    for (k, l) in c.lots.iter().enumerate() {
        let r = Vec2::splat(Vec2::new(l.half.0, l.half.1).length());
        let p = Vec2::new(l.at.0, l.at.1);
        let (a, b) = (cell(p - r), cell(p + r));
        (a.0..=b.0).for_each(|i| (a.1..=b.1).for_each(|j| near.entry((i, j)).or_default().push(k as u32)));
    }
    let high_at = |me: usize, p: Vec2| near.get(&cell(p)).into_iter().flatten().filter(|k| **k as usize != me).map(|k| &c.lots[*k as usize]).filter(|l| {
        let (s, co) = l.way.sin_cos();
        let q = p - Vec2::new(l.at.0, l.at.1);
        (co * q.x + s * q.y).abs() <= l.half.0 && (-s * q.x + co * q.y).abs() <= l.half.1
    }).map(|l| l.storeys as f32 * l.high).fold(0.0, f32::max);
    c.lots.iter().enumerate().map(|(k, l)| {
        let (s, co) = l.way.sin_cos();
        [0, 1, 2, 3].map(|f| {
            let mut h: Vec<f32> = [-0.8f32, -0.4, 0.0, 0.4, 0.8].iter().map(|t| {
                let q = match f { 0 => Vec2::new(t * l.half.0, l.half.1 + 2.4), 1 => Vec2::new(t * l.half.0, -l.half.1 - 2.4), 2 => Vec2::new(l.half.0 + 2.4, t * l.half.1), _ => Vec2::new(-l.half.0 - 2.4, t * l.half.1) };
                high_at(k, Vec2::new(l.at.0 + co * q.x - s * q.y, l.at.1 + s * q.x + co * q.y))
            }).collect();
            // (as two of five places have it)
            h.sort_by(f32::total_cmp);
            h[3]
        })
    }).collect()
}
pub fn facades(c: &City, level: &Level, names: u32) -> Facades {
    let by = against(c);
    let mut o = Facades::default();
    // the homes of a building, storey by storey
    let mut units: Vec<Vec<&worldsim::city::Unit>> = vec![vec![]; c.lots.len()];
    c.units.iter().for_each(|u| units[u.lot as usize].push(u));
    for (k, l) in c.lots.iter().enumerate() {
        let mut m = build(l, k as u32, level, by[k], names);
        m.house.id[1] = o.floors.len() as u32;
        let mut last = (o.units.len() as u32) << 8 | 1;
        if units[k].is_empty() {
            o.units.push(Home { key: l.key, build: l.build, shop: true, empty: false });
        }
        for j in 0..l.storeys {
            let here: Vec<_> = units[k].iter().filter(|u| u.storey == j).collect();
            if let Some(n) = here.iter().map(|u| u.of).max().filter(|n| *n > 0) {
                last = (o.units.len() as u32) << 8 | n as u32;
                for s in 0..n {
                    let u = here.iter().find(|u| u.slot == s);
                    let shop = u.map_or(false, |u| u.firm != NONE) || !matches!(l.build, Build::Flats | Build::Mixed | Build::Terrace | Build::Villa);
                    o.units.push(Home { key: mix32(l.key, (j as u32) << 8 | s as u32), build: l.build, shop, empty: u.is_none_or(|u| u.home == NONE && u.firm == NONE) });
                }
            }
            o.floors.push(last);
        }
        let put = |to: &mut Vec<Piece>, l: &mut Vec<Piece>| { let a = to.len() as u32; to.append(l); a..to.len() as u32 };
        o.of.push([put(&mut o.main, &mut m.main), put(&mut o.near, &mut m.near), put(&mut o.holes, &mut m.holes)]);
        o.houses.push(m.house);
        o.things.append(&mut m.things);
        o.lamps.append(&mut m.lamps);
    }
    o
}
// how much of each home and business is lit at that hour, 0 .. 127, + 128 where a screen runs. Four to a word
pub fn lights(l: &[Home], hour: f32) -> Vec<u32> {
    let one = |h: &Home| -> u32 {
        use Build::*;
        let d = |n: u32| share(mix32(h.key, n));
        if h.empty {
            return 0;
        }
        let t = if hour < 5.0 { hour + 24.0 } else { hour };
        let v = if !h.shop {
            let (up, bed, home) = (5.6 + 2.6 * d(1), 21.7 + 3.0 * d(2), 15.5 + 5.5 * d(4));
            if t >= home && t < bed || (up..up + 1.6).contains(&hour) { 0.28 + 0.5 * d(5) } else if d(6) < 0.05 { 0.15 } else { 0.0 }
        } else {
            match h.build {
                Tower | Office => { let end = 17.0 + 3.5 * d(1) * d(2) + 3.0 * (d(3) < 0.12) as u32 as f32; if (7.0 + d(4)..end).contains(&hour) { 0.95 } else if d(5) < 0.07 { 0.5 } else { 0.03 } }
                Hospital => 0.55 + 0.2 * d(1),
                Hotel => if t < 23.5 + 2.0 * d(1) && t > 17.0 { 0.45 } else { 0.08 },
                CarPark | Station => 0.8,
                Civic | School => if (7.0..17.5 + 2.0 * d(1)).contains(&hour) { 0.9 } else { 0.05 },
                Works | Storage => if (6.0..18.0).contains(&hour) { 0.9 } else if d(1) < 0.3 { 0.5 } else { 0.05 },
                Worship => if (17.0..20.5).contains(&hour) { 0.5 } else { 0.12 },
                Leisure => if (10.0..25.0).contains(&t) { 1.0 } else { 0.1 },
                Market | Mall => if (7.0..22.0).contains(&hour) { 1.0 } else { 0.22 },
                _ => if (8.0..18.5 + 5.0 * d(1) * d(2)).contains(&hour) { 1.0 } else if d(3) < 0.5 { 0.45 } else { 0.08 },
            }
        };
        let tv = !h.shop && t > 18.5 && v > 0.2 && d(7) < 0.5;
        (v * 127.0) as u32 | (tv as u32) << 7
    };
    l.chunks(4).map(|c| c.iter().enumerate().fold(0, |w, (k, h)| w | one(h) << (8 * k))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    // every kind of building in every age has walls on the ground, a door or a gate to go in by, windows where it should, and stays on its ground
    #[test]
    fn every_kind_of_every_age_has_an_outside() {
        let c = City::sample();
        let level = Level::flat();
        let mut most = (0, 0);
        for b in Build::ALL {
            let l = c.lots.iter().find(|l| l.build == *b).unwrap();
            let mut looks = std::collections::HashSet::new();
            for year in [1840, 1890, 1911, 1930, 1955, 1974, 1995, 2020] {
                for key in 0..12u32 {
                    let l = Lot { year, key: worldsim::grid::hash(key * 77 + year as u32), ..l.clone() };
                    let m = build(&l, 5, &level, [0.0; 4], 0);
                    let h = m.house;
                    looks.insert((h.id[2], h.col[0], m.main.len()));
                    most = (most.0.max(m.main.len()), most.1.max(m.near.len()));
                    let high = l.storeys as f32 * l.high;
                    let walls: Vec<&Piece> = m.main.iter().filter(|p| p.tag >> 20 & 255 == WALLS).collect();
                    assert!(walls.iter().any(|p| p.lo[1] < 0.0) && walls.iter().any(|p| (p.hi[1] - high).abs() < 0.01 || p.hi[1] > high), "{b:?} {year}: no walls from the ground to the roof");
                    // where one goes in: in the middle of the front, where the city says it is
                    let (n, wide) = h.bays(0, 2.0 * l.half.0);
                    assert!(n % 2 == 1);
                    if *b != Build::CarPark {
                        let o = h.hole(0, n / 2, n, 0, wide);
                        assert!(matches!(o.what, What::Door | What::Lobby) && o.half > 0.35 && o.lo == 0.0 && o.hi > 1.99, "{b:?} {year}: {o:?}");
                    }
                    for (j, face) in (0..l.storeys as u32).flat_map(|j| (0..4).map(move |f| (j, f))) {
                        let (n, wide) = h.bays(face, 2.0 * if face < 2 { l.half.0 } else { l.half.1 });
                        for i in 0..n {
                            let o = h.hole(face, i, n, j, wide);
                            assert!(o.what == What::None || o.half > 0.2 && o.half <= wide * 0.5 + 1e-4 && o.lo >= 0.0 && o.hi > o.lo + 0.3 && o.hi <= l.high + 1e-3, "{b:?} {year}, storey {j}, side {face}: {o:?} in a bay of {wide}");
                        }
                    }
                    for p in m.main.iter().chain(&m.near).chain(&m.holes) {
                        assert!((0..3).all(|k| p.lo[k] < p.hi[k] && p.lo[k].is_finite() && p.hi[k].is_finite()), "{b:?} {year}: {p:?}");
                        // nothing hangs over a neighbour; to the street and the yard no farther than a balcony or a canopy
                        assert!(p.lo[0] > -l.half.0 - 1.0 && p.hi[0] < l.half.0 + 1.0 && p.lo[2] > -l.half.1 - 2.0 && p.hi[2] < l.half.1 + 5.2, "{b:?} {year}: {p:?} on {:?}", l.half);
                    }
                }
            }
            println!("{b:?}: {} looks", looks.len());
            assert!(looks.len() > 6, "{b:?} always looks the same");
        }
        println!("at most {} pieces, and {} near by", most.0, most.1);
    }
    // where a house stands against another there is no window
    #[test]
    fn no_window_looks_at_a_wall() {
        let c = City::sample();
        let by = against(&c);
        let f = facades(&c, &Level::flat(), 0);
        let mut blind = 0;
        for (k, l) in c.lots.iter().enumerate() {
            for p in f.main[f.of[k][0].start as usize..f.of[k][0].end as usize].iter().filter(|p| p.tag >> 20 & 255 == WALLS) {
                for s in 0..4 {
                    let at_edge = [p.hi[2] > l.half.1 - 0.1, p.lo[2] < -l.half.1 + 0.1, p.hi[0] > l.half.0 - 0.1, p.lo[0] < -l.half.0 + 0.1][s];
                    if at_edge && by[k][s] >= p.hi[1] {
                        assert!(p.tag >> (28 + s) & 1 == 1, "building {k}, side {s}");
                        blind += 1;
                    }
                }
                assert!(p.tag >> 28 & 1 == 0, "building {k} has no windows to the street");
            }
        }
        assert!(blind > 6, "{blind}");
        println!("{blind} sides without windows; {} pieces, {} near by, {} railings, {} things, {} lamps for {} buildings", f.main.len(), f.near.len(), f.holes.len(), f.things.len(), f.lamps.len(), c.lots.len());
    }
    // in the evening most homes are lit, in the middle of the night few are, and no two storeys look the same all the way along
    #[test]
    fn people_go_to_bed() {
        let c = City::sample();
        let f = facades(&c, &Level::flat(), 0);
        let on = |hour: f32| {
            let l = lights(&f.units, hour);
            let v: Vec<bool> = f.units.iter().enumerate().filter(|(_, u)| !u.shop).map(|(k, _)| l[k / 4] >> (8 * (k % 4)) & 127 > 20).collect();
            v.iter().filter(|v| **v).count() as f32 / v.len() as f32
        };
        println!("lit at 20: {:.2}, at 23: {:.2}, at 3: {:.2}, at 7: {:.2}, at 12: {:.2}", on(20.0), on(23.0), on(3.0), on(7.0), on(12.0));
        assert!(on(20.0) > 0.6 && on(3.0) < 0.12 && on(23.0) < on(20.0) && on(12.0) < 0.12);
    }
}
