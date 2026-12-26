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
    pub id: [u32; 4],   // key; where its storeys begin; kinds; what it is for << 28 | when the ground floor was last done up << 14 | year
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
const TIMBER: u32 = 6; // (a pattern of the wall)
const SAME: u32 = 0;
const SHOPS: u32 = 1;
const LOBBY: u32 = 2;
const DOOR: u32 = 3;
const GATES: u32 = 4;
const PAIR: u32 = 5; // two shops, each with a door of its own beside that of the house
pub const WALLS: u32 = 0;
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
const RUBBLE: u32 = 20;
const THATCH: u32 = 21;
const TILES: u32 = 9;
const SLATE: u32 = 10;
const WOOD: u32 = 13;
const FELT: u32 = 14;
const SHEET: u32 = 19;

// What a shop has on its shelves (stores.rs: taste). Table: one sits down and is served; Desk: one sits down and signs. A sign for which there are no goods among the models is
// not in the list below: jeweller, clockmaker, saddler, fishmonger, flowers, toys, records, radios, pets, bicycles, antiques, lamps, kitchens, frames, barber, photographer, optician
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wares { Bread, Meat, Dairy, Food, Cloth, Cure, Tools, Light, Drink, Papers, News, Mixed, Table, Desk }
// what one gets from somebody of this trade in a shop in town
pub fn wares_of(trade: usize) -> Wares {
    use worldsim::people::trades::*;
    match trade {
        BAKER => Wares::Bread,
        HERDS => Wares::Dairy,
        FARM | BOATS => Wares::Food,
        WEAVER => Wares::Cloth,
        DOCTOR | CHEMIST | HOSPITAL => Wares::Cure,
        SMITH | JOINER | ENGINES | GARAGE | BUILDER | WOODS | QUARRY | MINE | COLLIERY | PLANT | CARTER => Wares::Tools,
        BREWER => Wares::Drink,
        INN => Wares::Table,
        OFFICE | HALL => Wares::Desk,
        TEACHER => Wares::Papers,
        _ => Wares::Mixed,
    }
}
// names on signs, of whom, the years in which one saw them, and what is sold there. They follow the names of the city and the posters in the picture of the names
pub const SHOP: u8 = 0;
const HOTEL: u8 = 1;
const SICK: u8 = 2;
const PUPILS: u8 = 3;
const TOWN: u8 = 4;
const TRAINS: u8 = 5;
const MARKET: u8 = 6;
const MALL: u8 = 7;
const CARS: u8 = 8;
const FUN: u8 = 9;
const STORE: u8 = 10;
const MAKERS: u8 = 11;
pub const SIGNS: &[(u8, &str, u16, u16, Option<Wares>)] = &[
    (SHOP, "Baker", 0, 1935, Some(Wares::Bread)), (SHOP, "Butcher", 0, 9999, Some(Wares::Meat)), (SHOP, "Chandler", 0, 1880, Some(Wares::Light)), (SHOP, "Cobbler", 0, 1935, Some(Wares::Cloth)),
    (SHOP, "Draper", 0, 1955, Some(Wares::Cloth)), (SHOP, "Ironmonger", 0, 1965, Some(Wares::Tools)), (SHOP, "Apothecary", 0, 1890, Some(Wares::Cure)), (SHOP, "Hatter", 0, 1945, Some(Wares::Cloth)),
    (SHOP, "Tallow & Soap", 0, 1870, Some(Wares::Light)), (SHOP, "Bookseller", 0, 1940, Some(Wares::Papers)), (SHOP, "Tailor", 0, 9999, Some(Wares::Cloth)), (SHOP, "Wine & Spirits", 0, 1972, Some(Wares::Drink)),
    (SHOP, "Coffee House", 0, 1890, Some(Wares::Table)), (SHOP, "Grocer", 0, 1975, Some(Wares::Food)), (SHOP, "General Store", 0, 1986, Some(Wares::Mixed)), (SHOP, "Haberdasher", 1780, 1960, Some(Wares::Cloth)),
    (SHOP, "Tobacconist", 1780, 1990, Some(Wares::News)), (SHOP, "Dairy", 0, 1965, Some(Wares::Dairy)), (SHOP, "Bank", 1830, 9999, Some(Wares::Desk)), (SHOP, "Corner Bakery", 1935, 9999, Some(Wares::Bread)),
    (SHOP, "Blue Door Café", 1925, 9999, Some(Wares::Table)), (SHOP, "Paper & Ink", 1900, 9999, Some(Wares::Papers)), (SHOP, "Pharmacy", 1890, 9999, Some(Wares::Cure)), (SHOP, "Hardware", 1950, 9999, Some(Wares::Tools)),
    (SHOP, "Milk Bar", 1936, 1975, Some(Wares::Table)), (SHOP, "Green Grocer", 1930, 9999, Some(Wares::Food)), (SHOP, "Wine & Cheese", 1965, 9999, Some(Wares::Drink)), (SHOP, "Books", 1935, 9999, Some(Wares::Papers)),
    (SHOP, "Tea Room", 1890, 9999, Some(Wares::Table)), (SHOP, "Fabrics", 1920, 9999, Some(Wares::Cloth)), (SHOP, "Travel", 1935, 2012, Some(Wares::Desk)), (SHOP, "Estate Agent", 1925, 9999, Some(Wares::Desk)),
    (SHOP, "News & Tobacco", 1910, 9999, Some(Wares::News)), (SHOP, "Pizza", 1962, 9999, Some(Wares::Table)), (SHOP, "Noodle House", 1975, 9999, Some(Wares::Table)), (SHOP, "Kebab", 1978, 9999, Some(Wares::Table)),
    (SHOP, "Cheese & Butter", 1960, 9999, Some(Wares::Dairy)), (SHOP, "Late Shop", 1980, 9999, Some(Wares::Mixed)), (HOTEL, "The Old Swan", 0, 1930, None), (HOTEL, "The Golden Lion", 0, 1930, None), (HOTEL, "The Plough Inn", 0, 1915, None), (HOTEL, "Grand Hotel", 1850, 9999, None),
    (HOTEL, "Hotel Meridian", 1925, 9999, None), (HOTEL, "Park Hotel", 1880, 9999, None), (SICK, "Infirmary", 0, 1925, None), (SICK, "City Hospital", 1880, 9999, None), (PUPILS, "Grammar School", 0, 1930, None),
    (PUPILS, "Primary School", 1900, 9999, None), (PUPILS, "High School", 1905, 9999, None), (TOWN, "Guildhall", 0, 1850, None), (TOWN, "Town Hall", 1800, 9999, None), (TOWN, "Library", 1850, 9999, None),
    (TOWN, "Police", 1845, 9999, None), (TRAINS, "Central Station", 0, 9999, None), (MARKET, "Market Hall", 0, 1970, Some(Wares::Mixed)), (MARKET, "Fresh Market", 1950, 9999, Some(Wares::Mixed)),
    (MARKET, "Day & Night Foods", 1972, 9999, Some(Wares::Mixed)), (MALL, "Arcade", 0, 9999, Some(Wares::Mixed)), (MALL, "The Galleries", 1960, 9999, Some(Wares::Mixed)), (CARS, "Parking", 0, 9999, None),
    (FUN, "Theatre", 0, 9999, None), (FUN, "Music Hall", 1850, 1930, None), (FUN, "Rialto Cinema", 1915, 9999, None), (FUN, "Sports Hall", 1935, 9999, None), (STORE, "Warehouse", 0, 1990, None),
    (STORE, "Freight", 1900, 9999, None), (STORE, "Self Storage", 1986, 9999, None), (MAKERS, "Smithy", 0, 1912, None), (MAKERS, "Cooperage", 0, 1900, None), (MAKERS, "Brewery", 0, 9999, None),
    (MAKERS, "Weaving Mill", 0, 1935, None), (MAKERS, "Joinery", 0, 9999, None), (MAKERS, "Foundry", 1800, 1970, None), (MAKERS, "Tool Works", 1875, 9999, None), (MAKERS, "Fabrication", 1955, 9999, None),
];
// one that fits
fn name_of(d: &mut Dice, whose: u8, year: u16) -> u32 {
    named(d, whose, year, None).unwrap_or(0)
}
// (of a shop: one that has these goods)
fn named(d: &mut Dice, whose: u8, year: u16, has: Option<Wares>) -> Option<u32> {
    let fits = |s: &(u8, &str, u16, u16, Option<Wares>)| s.0 == whose && (s.2..s.3).contains(&year) && (has.is_none() || s.4 == has);
    let n = SIGNS.iter().filter(|s| fits(s)).count();
    let k = ((d.next() * n as f32) as usize).min(n.max(1) - 1);
    SIGNS.iter().enumerate().filter(|s| fits(s.1)).nth(k).map(|s| s.0 as u32)
}
// how signs were made then: painted, enamelled, neon, a box with light in it, letters with light in them. facade.wgsl
fn sign_of(year: u16) -> u32 {
    [1888, 1932, 1968, 2004].iter().filter(|y| year >= **y).count() as u32
}
// what burned over doors and in shop windows: how strong, which colour
fn glow(now: u16) -> (f32, Rgb) {
    match now { 0..=1829 => (0.30, [1.0, 0.52, 0.20]), 1830..=1904 => (0.62, [1.0, 0.70, 0.36]), 1905..=1949 => (0.85, [1.0, 0.74, 0.45]), _ => (1.0, [1.0, 0.82, 0.60]) }
}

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
    pub fn built(&self) -> u32 {
        self.id[3] & 0x3fff
    }
    pub fn done_up(&self) -> u32 {
        (self.id[3] >> 14) & 0x3fff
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
            let mine = low == PAIR && face == 0 && (i == n / 4 || i == n - 1 - n / 4);
            let door = face == 0 && i == n / 2 || mine;
            let (old, aged) = (self.done_up() < 1850, self.built() < 1850);
            match low {
                // (glass came in small panes, and doors were as high as people)
                SHOPS | PAIR if face == 0 && old => return if door { o((wide * 0.5 - 0.3).min(0.55), 0.0, 2.05, What::Door) } else { o((wide * 0.5 - 0.32).min(1.05), 0.72, (high - 0.62).min(2.3), What::Shop) },
                SHOPS | PAIR if face == 0 => return if door { o((wide * 0.5 - 0.35).min(0.75), 0.0, 2.35, What::Door) } else { o(wide * 0.5 - 0.16, 0.38, high - 0.62, What::Shop) },
                LOBBY if face == 0 => return o(wide * 0.5 - 0.05, if door { 0.0 } else { 0.12 }, high - 0.5, What::Lobby),
                GATES if face == 0 && aged => return if door { o(0.52, 0.0, 2.05, What::Door) } else { o((wide * 0.5 - 0.4).min(1.35), 0.0, (high - 0.9).min(2.8), What::Gate) },
                GATES if face == 0 => return if door { o(0.55, 0.0, 2.15, What::Door) } else { o((wide * 0.5 - 0.5).min(2.1), 0.0, (high - 0.8).min(4.4), What::Gate) },
                _ if door => return o((wide * 0.5 - 0.2).min(if aged { 0.52 } else { 0.62 }), 0.0, if aged { 2.05 } else { 2.25 }, What::Door),
                SHOPS | PAIR | GATES => return o(0.45, 1.7, 2.35, if share(mix32(key, 77 + i + face as u32 * 31)) < 0.4 { What::Small } else { What::None }),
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
const BRICKS: [Rgb; 6] = [[0.26, 0.105, 0.068], [0.175, 0.068, 0.050], [0.36, 0.30, 0.215], [0.215, 0.130, 0.088], [0.29, 0.155, 0.105], [0.47, 0.44, 0.395]];
const STONES: [Rgb; 5] = [[0.47, 0.42, 0.335], [0.36, 0.225, 0.155], [0.30, 0.295, 0.28], [0.53, 0.50, 0.43], [0.40, 0.37, 0.31]];
const RENDERS: [Rgb; 11] = [[0.56, 0.51, 0.42], [0.54, 0.475, 0.345], [0.49, 0.40, 0.345], [0.41, 0.435, 0.375], [0.41, 0.445, 0.475], [0.62, 0.61, 0.575], [0.41, 0.405, 0.39], [0.44, 0.355, 0.24], [0.33, 0.205, 0.155], [0.58, 0.55, 0.485], [0.49, 0.46, 0.40]];
const CONCRETES: [Rgb; 4] = [[0.36, 0.35, 0.33], [0.30, 0.29, 0.27], [0.43, 0.41, 0.37], [0.39, 0.355, 0.30]];
const METALS: [Rgb; 5] = [[0.56, 0.565, 0.56], [0.055, 0.060, 0.065], [0.36, 0.37, 0.38], [0.065, 0.115, 0.20], [0.17, 0.125, 0.085]];
const FRAMES: [Rgb; 5] = [[0.60, 0.60, 0.58], [0.030, 0.032, 0.034], [0.15, 0.085, 0.045], [0.30, 0.31, 0.31], [0.045, 0.085, 0.065]];
const LIMES: [Rgb; 12] = [[0.56, 0.43, 0.355], [0.42, 0.465, 0.49], [0.585, 0.485, 0.29], [0.37, 0.28, 0.205], [0.62, 0.60, 0.54], [0.57, 0.54, 0.46], [0.55, 0.485, 0.36], [0.53, 0.45, 0.385], [0.47, 0.49, 0.44], [0.60, 0.575, 0.50], [0.44, 0.415, 0.36], [0.51, 0.42, 0.30]];
const OAKS: [Rgb; 4] = [[0.045, 0.031, 0.021], [0.080, 0.056, 0.037], [0.028, 0.024, 0.021], [0.135, 0.108, 0.082]];
const RUBBLES: [Rgb; 4] = [[0.36, 0.33, 0.275], [0.30, 0.285, 0.26], [0.385, 0.345, 0.27], [0.275, 0.245, 0.215]];
const GAY: [Rgb; 8] = [[0.13, 0.18, 0.24], [0.34, 0.17, 0.10], [0.40, 0.31, 0.16], [0.13, 0.22, 0.17], [0.27, 0.10, 0.085], [0.38, 0.39, 0.38], [0.17, 0.25, 0.27], [0.55, 0.53, 0.48]];
const WHITE: Rgb = [0.62, 0.61, 0.575];
const IRON: Rgb = [0.022, 0.023, 0.025];
const PALE: Rgb = [0.52, 0.49, 0.425];
const COPPER: Rgb = [0.165, 0.30, 0.235];
// the same colour a little lighter or darker, warmer or colder
fn weathered(key: u32, c: u32, by: f32) -> u32 {
    let mut d = Dice(key);
    let (light, warm) = (1.0 + d.of(-by, by), 1.0 + d.of(-0.4, 0.4) * by);
    let v = [0, 8, 16].map(|s| { let v = (c >> s & 255) as f32 / 255.0; v * v * light });
    of([(v[0] * warm).min(0.9), v[1].min(0.9), (v[2] / warm).min(0.9)], c >> 24)
}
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
    pub shops: Vec<Front>,
}
// A shop on a ground floor, for the rooms behind it (shops.rs). Its places count from the middle of the building, y to the street
#[derive(Clone, Debug)]
pub struct Front {
    pub lot: u32,
    pub slot: u8,  // whose it is: that of `Unit::slot`
    pub name: u32, // in SIGNS
    pub lo: Vec2,  // all of it, outside
    pub hi: Vec2,
    pub holes: Vec<(f32, Hole)>, // its windows and its door to the street: where the middle of each is
    pub planks: bool, // the door is one of old planks, else of glass
    pub back: Vec<Vec2>, // the middle of its doors to what lies behind it (within::fronts)
}
impl Front {
    pub fn wares(&self) -> Wares {
        SIGNS[self.name as usize].4.unwrap_or(Wares::Mixed)
    }
    // which of its holes the door is in: the one that begins on the floor, or in a front all of glass the middle one
    pub fn door(&self) -> usize {
        self.holes.iter().position(|h| h.1.what == What::Door).unwrap_or(self.holes.len() / 2)
    }
}
struct Maker<'a> {
    l: &'a Lot,
    wares: &'a [Option<Wares>], // what the firms on its ground floor sell, slot by slot
    around: &'a [u32], // the names over the shops close by
    n: u32,
    d: Dice,
    o: Made,
    by: [f32; 4], // how high a neighbour stands against each side
    names: u32,   // where the names on signs begin
    now: u16,     // the year of the city: what is on a house, however old it is itself
    front: u16,   // when its ground floor was last done up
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
            // no window looks at a wall that stands against it. Over the roof of the neighbour there are some again
            let out = [hi.z - self.l.half.1, -lo.z - self.l.half.1, hi.x - self.l.half.0, -lo.x - self.l.half.0];
            let over = (0..4).filter(|f| out[*f] > -1.2 && self.by[*f] > 0.0).map(|f| (self.by[f] / self.l.high - 0.02).ceil() * self.l.high).filter(|y| *y > lo.y.max(0.0) + 0.1 && *y < hi.y - self.l.high * 0.9).fold(f32::MAX, f32::min);
            if over < f32::MAX {
                self.add(list, kind, lo, Vec3::new(hi.x, over, hi.z), inset, what);
                self.add(list, kind, Vec3::new(lo.x, over, lo.z), hi, inset, what);
                return;
            }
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
    // whether this building has such a thing on its roof by now (times.rs)
    fn has(&self, k: Kind) -> bool {
        (worldsim::grid::hash(self.l.key ^ k as u32 * 0x9e37) >> 8) as f32 / 16_777_216.0 < crate::times::share(crate::kit::called(k), self.now)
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
        let lift = self.l.storeys > 4 && self.l.year >= 1898;
        // the head of the stairs, off the edge; in an old house only a hatch with a skylight
        let hatch = e < 2 && !lift;
        let s = if hatch { Vec2::new(1.5, 2.3) } else { Vec2::new(3.0, 5.2) }.min(size * 0.4);
        let at = lo + (size - s) * Vec2::new(self.d.of(0.25, 0.75), self.d.of(0.15, 0.55));
        let high = if lift { 3.3 } else if hatch { 0.9 } else { 2.5 };
        self.block(0, v3(at.x, y, at.y), v3(at.x + s.x, y + high, at.y + s.y), wall);
        self.block(1, v3(at.x - 0.12, y + high, at.y - 0.12), v3(at.x + s.x + 0.12, y + high + 0.14, at.y + s.y + 0.12), roof);
        if !hatch {
            self.block(1, v3(at.x + 0.4, y + 0.05, at.y + s.y), v3(at.x + 1.35, y + 2.1, at.y + s.y + 0.04), of([0.16, 0.17, 0.17], METAL));
        }
        // the others stand in rows, clear of it
        let clear = |p: Vec2, r: f32| p.cmpge(lo + 1.0 + r).all() && p.cmple(hi - 1.0 - r).all() && (p.x + r < at.x - 0.6 || p.x - r > at.x + s.x + 0.6 || p.y + r < at.y - 0.6 || p.y - r > at.y + s.y + 1.4);
        let work = matches!(self.l.build, Build::Tower | Build::Office | Build::Hotel | Build::Hospital | Build::Mall | Build::Market | Build::Leisure);
        let grey = colour([0.42, 0.43, 0.43]);
        if self.has(Kind::Cooler) && (work || e > 3 && self.d.next() < 0.5) {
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
                if self.has(k) {
                    self.thing(k, p, y, t, 1.0, grey, i);
                }
            }
        }
        if e < 3 && self.l.storeys > 4 && self.has(Kind::Tank) && self.d.next() < 0.7 {
            let p = lo + size * Vec2::new(self.d.of(0.2, 0.8), self.d.of(0.2, 0.8));
            if clear(p, 1.9) {
                self.thing(Kind::Tank, p, y, 0.3, 1.0, colour([0.18, 0.115, 0.07]), 0);
            }
        }
        if self.d.next() < 0.6 && self.has(Kind::Mast) {
            let p = at + s * 0.5;
            self.thing(Kind::Mast, p, y + high, 0.0, if lift { 1.3 } else { 0.8 }, grey, 0);
        }
    }
    // a roof with two slopes (hip 0) or four, its ridge along x or along z. It comes out over the eaves where nobody stands against it, and there it lies lower
    fn ridge(&mut self, lo: Vec2, hi: Vec2, y: f32, high: f32, over: f32, hip: f32, along: bool) {
        let c = self.o.house.col[3];
        let size = hi - lo;
        let half = if along { size.y } else { size.x } * 0.5;
        let k = high / half;
        let clear = |f: usize| self.free(f, y + 0.5);
        // over the walls the slopes come down to, and over the gables
        let eaves = if along { [1, 0] } else { [3, 2] }.map(|f| if clear(f) { over } else { 0.0 });
        let ends = if along { [3, 2] } else { [1, 0] }.map(|f| if clear(f) { over * 0.6 } else { 0.0 });
        let (long, wide) = (ends[0] + ends[1] + if along { size.x } else { size.y }, eaves[0] + eaves[1] + 2.0 * half);
        let into = |e: f32| if e > 0.0 || over == 0.0 { ((half + over) / long * hip).min(0.49) } else { 0.0 };
        let (a, b) = ([into(ends[0]), into(ends[1])], (half + eaves[0]) / wide);
        let (lo, hi, inset) = if along {
            (lo - Vec2::new(ends[0], eaves[0]), hi + Vec2::new(ends[1], eaves[1]), [a[0], a[1], b, 1.0 - b])
        } else {
            (lo - Vec2::new(eaves[0], ends[0]), hi + Vec2::new(eaves[1], ends[1]), [b, 1.0 - b, a[0], a[1]])
        };
        let foot = y - k * over;
        // (a gable has windows, and lies back a little under the edge of the roof)
        self.add(0, ROOF, v3(lo.x, foot, lo.y), v3(hi.x, y + high, hi.y), inset, [c, (hip < 0.1 && high > 2.6) as u32 * 2 | ((over * 60.0) as u32) << 8 | (((y - foot) * 100.0) as u32) << 16]);
        let straw = c >> 24 == THATCH;
        let edge = if straw { c } else { of(if self.now < 1870 { [0.10, 0.075, 0.05] } else { [0.30, 0.31, 0.31] }, if self.now < 1870 { WOOD } else { METAL }) };
        let (y0, y1, z) = if straw { (foot - 0.24, foot + 0.12, 0.16) } else { (foot - 0.06, foot + 0.07, 0.11) };
        // gutters, or how thick the straw is
        for (_, side) in [-1.0f32, 1.0].iter().enumerate().filter(|n| eaves[n.0] > 0.0) {
            let at = if along { if *side < 0.0 { lo.y } else { hi.y } } else if *side < 0.0 { lo.x } else { hi.x };
            let (p, q) = if *side < 0.0 { (at - if straw { 0.02 } else { z }, at + if straw { z } else { 0.02 }) } else { (at - if straw { z } else { 0.02 }, at + if straw { 0.02 } else { z }) };
            if along { self.block(1, v3(lo.x, y0, p), v3(hi.x, y1, q), edge) } else { self.block(1, v3(p, y0, lo.y), v3(q, y1, hi.y), edge) }
        }
        // the boards under the eaves
        let (p, q) = (if along { eaves } else { ends }, if along { ends } else { eaves });
        for (l, h) in [(v3(lo.x, foot, lo.y), v3(hi.x, foot + 0.02, lo.y + p[0])), (v3(lo.x, foot, hi.y - p[1]), v3(hi.x, foot + 0.02, hi.y)), (v3(lo.x, foot, lo.y), v3(lo.x + q[0], foot + 0.02, hi.y)), (v3(hi.x - q[1], foot, lo.y), v3(hi.x, foot + 0.02, hi.y))] {
            if (h[0] - l[0]).min(h[2] - l[2]) > 0.01 {
                self.block(1, l, h, edge);
            }
        }
        // the ridge itself
        let (w, up) = if straw { (0.26, 0.12) } else { (0.10, 0.05) };
        let (p, q) = (a[0] * long, a[1] * long);
        let (top, m) = (y + high, if along { lo.y + b * wide } else { lo.x + b * wide });
        if long - p - q > 0.4 {
            if along { self.block(1, v3(lo.x + p, top - up * 2.0, m - w), v3(hi.x - q, top + up, m + w), c) } else { self.block(1, v3(m - w, top - up * 2.0, lo.y + p), v3(m + w, top + up, hi.y - q), c) }
        }
    }
    fn chimney(&mut self, p: Vec2, y0: f32, y1: f32, wide: Vec2) {
        let c = if self.l.year < 1800 && self.d.next() < 0.4 { of(one(&mut self.d, &RUBBLES), RUBBLE) } else { of(one(&mut self.d, &BRICKS[..4]), BRICK) };
        self.block(0, v3(p.x - wide.x, y0, p.y - wide.y), v3(p.x + wide.x, y1, p.y + wide.y), c);
        self.block(1, v3(p.x - wide.x - 0.06, y1 - 0.22, p.y - wide.y - 0.06), v3(p.x + wide.x + 0.06, y1 - 0.06, p.y + wide.y + 0.06), c);
        let pots = if self.now < 1790 { 0 } else { ((wide.max_element() * 2.0 / 0.36) as i32).max(1) };
        for i in 0..pots {
            let t = (i as f32 + 0.5) / pots as f32 * 2.0 - 1.0;
            let q = p + if wide.x > wide.y { Vec2::new(t * wide.x, 0.0) } else { Vec2::new(0.0, t * wide.y) };
            self.block(1, v3(q.x - 0.10, y1, q.y - 0.10), v3(q.x + 0.10, y1 + 0.34, q.y + 0.10), of([0.34, 0.15, 0.085], RENDER));
        }
    }
    // a sign with writing on a wall that looks to the street
    fn sign(&mut self, lo: Vec3, hi: Vec3, c: Rgb, name: u32, list: u32) {
        self.add(list, SIGN, lo, hi, [0.0; 4], [of(c, METAL), self.names + name | sign_of(self.front) << 16]);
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
    // a shop behind the bays a..b of the ground floor of lo..hi
    fn front(&mut self, lo: Vec2, hi: Vec2, slot: u8, (a, b): (u32, u32), name: u32) {
        let h = self.o.house;
        let (n, bay) = h.bays(0, hi.x - lo.x);
        let side = |k: u32| lo.x + h.more[0] + k as f32 * bay;
        let holes = (a..b).map(|i| (side(i) + bay * 0.5, h.hole(0, i, n, 0, bay))).filter(|o| o.1.what != What::None).collect();
        let (x0, x1) = (if a == 0 { lo.x } else { side(a) }, if b == n { hi.x } else { side(b) });
        self.o.shops.push(Front { lot: self.n, slot, name, lo: Vec2::new(x0, lo.y), hi: Vec2::new(x1, hi.y), holes, planks: h.built() < 1850 && h.done_up() < 1960, back: vec![] });
    }
    // The shops of a ground floor, with awnings, boards with names and hanging signs. Their light lies on the pavement
    fn shops(&mut self, lo: Vec2, hi: Vec2) {
        let high = self.o.house.half[2];
        let (n, bay) = self.o.house.bays(0, hi.x - lo.x);
        // two have a door each beside that of the house, where there is room for it; one has the door of the house. Two are never the same
        let two = self.wares.len() > 1 && n >= 5;
        if two {
            self.o.house.id[2] = self.o.house.id[2] & !0xf0 | PAIR << 4;
        }
        let h = self.o.house;
        let side = |k: u32| lo.x + h.more[0] + k as f32 * bay;
        let mut other = u32::MAX;
        for (slot, (a, b)) in if two { vec![(0, n / 2), (n / 2 + 1, n)] } else { vec![(0, n)] }.into_iter().enumerate() {
            let (x0, x1) = (side(a) + 0.12, side(b) - 0.12);
            let want = self.wares.get(slot).copied().flatten();
            let mut name = u32::MAX;
            // (not the same over two doors in a row, if another name will do. A firm keeps to what it sells)
            for _ in 0..9 {
                name = want.and_then(|w| named(&mut self.d, SHOP, self.now, Some(w))).unwrap_or_else(|| name_of(&mut self.d, SHOP, self.now));
                if name != other && !self.around.contains(&name) { break; }
            }
            other = name;
            self.front(lo, hi, slot as u8, (a, b), name);
            let old = self.front < 1850;
            let c = one(&mut self.d, &[[0.02, 0.05, 0.045], [0.12, 0.015, 0.015], [0.018, 0.028, 0.07], [0.025, 0.025, 0.027], [0.50, 0.46, 0.38], [0.20, 0.10, 0.02], [0.03, 0.085, 0.05], [0.42, 0.24, 0.05]]);
            let wide = (x1 - x0).min(5.2);
            let mid = (x0 + x1) * 0.5;
            if old {
                // a painted board, and a bracket with another over the heads of those who pass
                let w = wide.min(2.3) * 0.5;
                self.sign(v3(mid - w, high - 0.50, hi.y), v3(mid + w, high - 0.10, hi.y + 0.05), c, name, 1);
            } else {
                self.block(1, v3(x0, high - 0.56, hi.y), v3(x1, high - 0.04, hi.y + 0.09), of(c, WOOD));
                self.sign(v3(mid - wide * 0.5, high - 0.54, hi.y + 0.09), v3(mid + wide * 0.5, high - 0.06, hi.y + 0.12), c, name, 1);
            }
            if self.d.next() < 0.55 && self.now > 1855 && !old {
                let cloth = one(&mut self.d, &GAY);
                let stripe = (self.d.next() < 0.45) as u32 * 2;
                self.add(1, CLOTH, v3(x0, high - 1.05, hi.y + 0.02), v3(x1, high - 0.60, hi.y + 1.35), [0.0, 0.0, 0.0, 0.97], [of(cloth, RENDER), stripe]);
            }
            if self.d.next() < if old { 0.75 } else { 0.4 } {
                let x = if self.d.next() < 0.5 { x0 + 0.1 } else { x1 - 0.18 };
                self.sign(v3(x, high - 0.02, hi.y + 0.12), v3(x + 0.08, high + 0.62, hi.y + 0.95), c, name, 1);
                self.block(1, v3(x + 0.02, high + 0.62, hi.y), v3(x + 0.06, high + 0.66, hi.y + 0.95), of(IRON, 0));
            }
            let (strong, col) = glow(self.now);
            self.lamp(v3(mid, high * 0.62, hi.y + 0.4), 8.5, 1.5 * strong, col);
        }
    }
    // a light over the front door: once only the rich had one
    fn door(&mut self, z: f32, light: bool) {
        let rich = matches!(self.l.build, Build::Hotel | Build::Civic | Build::Villa | Build::Hospital);
        if light && (self.now > 1900 || rich || self.d.next() < if self.now > 1840 { 0.45 } else { 0.10 }) {
            let (strong, col) = glow(self.now);
            let y = if self.l.year < 1850 { 2.3 } else { 2.62 };
            self.block(1, v3(-0.10, y, z), v3(0.10, y + 0.24, z + 0.16), if self.now > 1920 { of([0.5, 0.48, 0.42], METAL) } else { of(IRON, 0) });
            self.lamp(v3(0.0, y, z + 0.35), 6.0, 1.1 * strong, col);
        }
    }
    // two pillars and a slab before the door
    fn porch(&mut self, z: f32) {
        let trim = self.o.house.col[1];
        self.block(1, v3(-1.55, 2.62, z), v3(1.55, 3.0, z + 1.25), trim);
        for x in [-1.38f32, 1.38] {
            self.block(1, v3(x - 0.16, 0.0, z + 0.9), v3(x + 0.16, 2.62, z + 1.2), trim);
        }
    }
    // a window in the slope of a roof that rises by k from the front at (y, z)
    fn dormer(&mut self, x: f32, w: f32, y: f32, z: f32, k: f32, back: f32) {
        let (c, z1) = (self.o.house.col[3], z * 0.62);
        let y = y + (z - z1) * k;
        self.add(0, BAY, v3(x - w, y - 0.15, back), v3(x + w, y + 1.25, z1), [0.0; 4], [c, 1]);
        self.add(0, ROOF, v3(x - w - 0.15, y + 1.25, back - 0.3), v3(x + w + 0.15, y + 1.25 + w * 0.8, z1 + 0.15), [0.5, 0.5, 0.0, 0.0], [c, 0]);
    }
    fn canopy(&mut self, wide: f32, deep: f32, y: f32, z: f32, c: u32) {
        self.block(0, v3(-wide, y, z), v3(wide, y + 0.26, z + deep), c);
        for x in [-wide + 0.25, wide - 0.25] {
            self.block(1, v3(x - 0.06, 0.0, z + deep - 0.4), v3(x + 0.06, y, z + deep - 0.28), of([0.28, 0.28, 0.28], METAL));
        }
        if self.now > 1880 {
            let (strong, col) = glow(self.now);
            self.lamp(v3(0.0, y - 0.1, z + deep * 0.5), 9.0, 2.2 * strong, col);
        }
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

// Before there were railways: what the land round about gave, put up by hand. Timber with loam and lime between, stones from the field, brick for who could pay
fn aged(l: &Lot, d: &mut Dice, now: u16) -> Style {
    use Build::*;
    let (h, early) = (l.high, l.year < 1785);
    let grand = matches!(l.build, School | Hospital | Civic | Hotel | Office | Villa | Station | Worship);
    let low = match l.build { Shop | Mixed => SHOPS, Works | Storage if l.storeys < 3 => GATES, _ => DOOR };
    let (r, t) = (d.next(), d.next());
    let timber = !grand && l.half.0 < 8.5 && r < if early { 0.52 } else { 0.10 };
    let (lime, rubble, brick) = (of(one(d, &LIMES), RENDER), of(one(d, &RUBBLES), RUBBLE), of(one(d, &BRICKS[..4]), BRICK));
    let oak = of(one(d, &OAKS), WOOD);
    let boards = low == GATES && !timber && t < 0.3;
    let wall = if timber { if t < 0.18 { brick } else { lime } } else if boards { of(one(d, &[[0.13, 0.105, 0.08], [0.17, 0.145, 0.115], [0.085, 0.066, 0.05]]), WOOD) } else if grand && t < 0.4 { of(one(d, &STONES), ASHLAR) } else if t < if early { 0.38 } else { 0.18 } { rubble } else if t < if early { 0.86 } else { 0.62 } { lime } else { brick };
    let clay = of(one(d, &[[0.235, 0.112, 0.074], [0.195, 0.098, 0.070], [0.27, 0.145, 0.095], [0.145, 0.083, 0.064], [0.235, 0.158, 0.110]]), SLATE);
    let wood = of(one(d, &[[0.175, 0.145, 0.115], [0.125, 0.105, 0.088], [0.205, 0.185, 0.160]]), SLATE);
    let slate = of(one(d, &[[0.105, 0.112, 0.125], [0.080, 0.080, 0.088], [0.128, 0.112, 0.118], [0.108, 0.122, 0.112]]), SLATE);
    let c = d.next();
    let straw = now < 1885 && early && l.storeys < 3 && matches!(l.build, Terrace | Works | Villa | Storage) && c < 0.34;
    let roof = if straw { of(one(d, &[[0.235, 0.20, 0.145], [0.185, 0.163, 0.13], [0.29, 0.245, 0.165]]), THATCH) } else if c < 0.55 && grand || c > 0.80 && now > 1860 { slate } else if c < 0.56 && !grand && now < 1900 { wood } else { clay };
    let paint = of(one(d, &[[0.050, 0.080, 0.060], [0.115, 0.045, 0.035], [0.065, 0.085, 0.105], [0.16, 0.115, 0.07], [0.36, 0.34, 0.29]]), WOOD);
    let trim = if timber || boards { oak } else if low == SHOPS && t < 0.6 { paint } else if grand { of(PALE, ASHLAR) } else { of(WHITE, RENDER) };
    let shutters = !timber && !boards && d.next() < 0.55;
    let high = h.min(3.6);
    Style {
        wall, trim, roof, low, win: PUNCHED, frame: of(if early { one(d, &[FRAMES[2], FRAMES[0], [0.11, 0.09, 0.07]]) } else { FRAMES[0] }, 0), glass: 0, bal: 0,
        round: if timber || boards { 0 } else if shutters { 3 } else if wall >> 24 == BRICK { 2 } else { 1 },
        pat: if timber { TIMBER } else if grand && !early { 3 } else { 0 },
        bay: if low == GATES { 3.6 } else if timber { d.of(1.95, 2.3) } else { 2.55 },
        part: if low == GATES { 0.26 } else { 0.36 }, sill: 0.88, head: high - 0.42, deep: if timber { 0.10 } else { 0.24 }, room: 1.0,
    }
}
// how a building of that kind and year is made. What is left to chance hangs on its key
fn style(l: &Lot, d: &mut Dice, now: u16) -> Style {
    use Build::*;
    let (e, h) = (era(l.year), l.high);
    if e == 0 && !matches!(l.build, Tower | Station | Market | Mall | CarPark | Leisure | Worship) {
        return aged(l, d, now);
    }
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
        Office if e < 2 => Style { pat: 3, round: if r < 0.5 { 1 } else { 2 }, bay: 2.6, room: 2.0, ..old },
        Tower | Office if e < 3 => Style { wall: if r < 0.6 { stone } else { brick }, roof: felt, low: LOBBY, pat: 3, round: 2, bay: 2.4, part: 0.50, sill: 0.80, room: 2.0, ..old },
        Tower | Office if e < 5 => if r < 0.45 { bands } else if r < 0.75 { Style { win: PUNCHED, bay: 2.4, part: 0.68, sill: 0.75, head: h - 0.5, deep: 0.42, pat: 1, low: LOBBY, room: 2.0, ..slab } } else { Style { glass: 3, wall: of(METALS[4], METAL), ..glass } },
        Tower => glass,
        Office => if r < 0.45 { glass } else if r < 0.75 { bands } else { Style { wall: if r < 0.87 { brick } else { stone }, win: PUNCHED, low: LOBBY, bay: 2.7, part: 0.62, sill: 0.25, head: h - 0.45, deep: 0.38, pat: 0, room: 2.0, ..new } },
        Hotel if e < 2 => Style { bay: 2.9, ..old },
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
        Shop if l.storeys > 1 => Style { low: SHOPS, ..if e < 2 { old } else if e < 5 { mid } else { new } },
        Shop => Style { wall: if e < 3 { brick } else { render }, trim: if e < 3 { pale } else { white }, low: SHOPS, win: BLANK, pat: 0, bay: 3.0, ..slab },
        Market => Style { wall: if r < 0.5 { metal } else if r < 0.75 { brick } else { render }, trim: of(one(d, &GAY), METAL), low: LOBBY, win: BLANK, pat: 2, bay: 2.6, ..slab },
        Mall => Style { wall: if r < 0.35 { stone } else if r < 0.6 { metal } else if r < 0.8 { white } else { brick }, trim: of(one(d, &GAY), METAL), low: LOBBY, win: BLANK, pat: 2, bay: 3.2, glass: 0, ..slab },
        School if e < 3 => Style { win: GRID, low: DOOR, bay: 3.2, part: 0.66, sill: 0.95, head: h - 0.5, wall: brick, round: 2, room: 2.0, ..old },
        School => Style { win: RIBBON, low: DOOR, wall: if r < 0.6 { brick } else { white }, bay: 1.7, room: 4.0, sill: 0.85, head: h - 0.5, deep: 0.2, pat: 0, ..slab },
        Hospital if e < 3 => Style { wall: brick, ..old },
        Hospital => Style { win: RIBBON, low: LOBBY, wall: white, bay: 1.7, room: 2.0, sill: 0.95, head: h - 0.75, deep: 0.16, pat: 1, trim: of([0.10, 0.24, 0.36], METAL), ..slab },
        Civic if e < 4 => Style { wall: stone, trim: of([0.50, 0.465, 0.39], ASHLAR), win: if r < 0.5 { ARCHED } else { PUNCHED }, bay: 3.0, part: 0.46, sill: 0.85, head: h - 0.6, deep: 0.34, roof: if r < 0.7 { of(COPPER, SHEET) } else { tiles }, room: 2.0, ..old },
        Civic => Style { low: LOBBY, wall: concrete, bay: 2.4, part: 0.6, deep: 0.5, sill: 0.3, ..slab },
        Station if e < 4 => Style { wall: if r < 0.6 { brick } else { stone }, win: ARCHED, low: LOBBY, bay: 3.8, part: 0.60, sill: 0.9, head: h - 0.35, deep: 0.36, roof: of([0.095, 0.10, 0.112], SLATE), room: 6.0, ..old },
        Station => Style { low: LOBBY, ..glass },
        Works => Style { wall: if e < 5 { brick } else { metal }, win: GRID, low: GATES, bay: 5.4, part: 0.72, sill: 1.5, head: (h - 1.0).min(5.2), deep: 0.2, pat: 0, round: if e < 4 { 2 } else { 0 }, frame: of(FRAMES[4], 0), roof: of([0.21, 0.21, 0.205], SHEET), room: 8.0, ..slab },
        Storage => Style { wall: metal, trim: of(one(d, &GAY), METAL), win: BLANK, low: GATES, bay: 6.2, pat: 2, roof: of([0.33, 0.335, 0.335], SHEET), ..slab },
        CarPark => Style { wall: if r < 0.6 { concrete } else if r < 0.8 { white } else { brick }, win: DECK, low: SAME, bay: 5.2, deep: 0.3, pat: 0, ..slab },
        Worship => Style { wall: if r < 0.6 { stone } else { brick }, win: ARCHED, low: DOOR, bay: 4.2, part: 0.34, sill: 2.0, head: h - 0.7, deep: 0.45, pat: 0, round: 1, trim: pale, glass: 3, roof: if r < 0.5 { of([0.095, 0.10, 0.112], SLATE) } else { of(COPPER, SHEET) }, room: 9.0, ..old },
        Leisure => Style { wall: if r < 0.5 { of(METALS[1], METAL) } else { brick }, trim: of(one(d, &GAY), METAL), win: BLANK, low: LOBBY, bay: 2.4, pat: 2, ..slab },
    }
}
// when the ground floor was last done up: shops go with the time, homes seldom
fn done_up(l: &Lot, now: u16) -> u16 {
    use Build::*;
    let (a, b) = (share(mix32(l.key, 7)), share(mix32(l.key, 8)));
    let back = if matches!(l.build, Mixed | Shop | Hotel | Leisure | Mall | Market) { if b < 0.15 { 30.0 + 90.0 * a } else { 2.0 + 26.0 * a } } else { 20.0 + 60.0 * a };
    l.year.max(now.saturating_sub(back as u16))
}
// `now`: the year of the city
// wares: what the firms on its ground floor sell
pub fn build(l: &Lot, n: u32, level: &Level, by: [f32; 4], names: u32, now: u16, wares: &[Option<Wares>], around: &[u32]) -> Made {
    use Build::*;
    let mut d = Dice(l.key ^ 0x5eed);
    let mut s = style(l, &mut d, now);
    // no two came out of one kiln, one pot or one quarry, and none has seen the same weather
    (s.wall, s.roof) = (weathered(l.key ^ 0xc01a, s.wall, 0.15), weathered(l.key ^ 0xc01b, s.roof, 0.24));
    let front = done_up(l, now);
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
        id: [l.key, 0, s.win | s.low << 4 | s.round << 8 | s.glass << 12 | s.bal << 16 | s.pat << 20, what << 28 | (front as u32) << 14 | l.year as u32],
    };
    let mut m = Maker { l, wares, around, n, d, o: Made { house, main: vec![], near: vec![], holes: vec![], things: vec![], lamps: vec![], shops: vec![] }, by, names, now, front };
    let (hw, hd, high, num) = (l.half.0, l.half.1, l.high, l.storeys as f32);
    let (lo, hi, top) = (Vec2::new(-hw, -hd), Vec2::new(hw, hd), high * num);
    let sign_c = |m: &mut Maker| one(&mut m.d, &[[0.02, 0.05, 0.12], [0.12, 0.015, 0.015], [0.03, 0.03, 0.033], [0.02, 0.085, 0.05]]);
    // (a board in the middle of the front, as wide as it may be)
    let board = |m: &mut Maker, wide: f32, high: f32, y: f32, z: f32, name: u32| { let c = sign_c(m); let w = wide.min(high * 4.4) * 0.5; m.sign(v3(-w, y, z), v3(w, y + high, z + 0.16), c, name, 0) };
    let pick = |m: &mut Maker, whose: u8| { let y = m.front; name_of(&mut m.d, whose, y) };
    if e == 0 && !matches!(l.build, Tower | Station | Market | Mall | CarPark | Leisure | Worship | Civic) {
        of_old(&mut m, &s, foot);
        return m.o;
    }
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
                if e < 2 {
                    let up = (deep * 0.55).min(4.6);
                    m.ridge(a, b, end + 0.45, up, 0.0, 1.0, true);
                    for x in [-hw * 0.5, hw * 0.5] {
                        m.chimney(Vec2::new(x, 0.0), end + up * 0.5, end + up + 1.6, Vec2::new(0.62, 0.36));
                    }
                } else {
                    m.on_roof(a, b, end);
                }
            } else {
                m.on_roof(a, b, end);
            }
            match l.build {
                Hotel => {
                    let name = pick(&mut m, HOTEL);
                    let c = sign_c(&mut m);
                    if e < 2 { m.porch(hd) } else { m.canopy(hw.min(4.5), 3.4, high - 0.42, hd, s.trim) }
                    m.sign(v3(hw * 0.72, (top * 0.45).max(high * 1.5), deep.max(0.0) + 0.1), v3(hw * 0.72 + 0.35, (top * 0.45).max(high * 1.5) + (top * 0.4).min(12.0), deep + 1.55), c, name, 0);
                }
                Hospital => {
                    let name = pick(&mut m, SICK);
                    if e < 3 {
                        m.porch(hd);
                        board(&mut m, 5.0, 0.7, high + 0.02, hd, name);
                    } else {
                        m.canopy(hw.min(6.0), 5.0, high - 0.42, hd, s.trim);
                        m.sign(v3(-5.0, top + 1.0, deep - 0.4), v3(5.0, top + 3.1, deep - 0.2), [0.02, 0.09, 0.20], name, 0);
                    }
                }
                _ if e < 2 => m.porch(hd),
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
                // (flat roofs that stay dry came late)
                if m.d.next() < if l.year < 1885 { 0.97 } else if l.year < 1905 { 0.80 } else { 0.60 } {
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
            if (3..5).contains(&e) && now > 1975 {
                m.coolers(lo, hi, 0.10);
            }
            if l.build == Mixed {
                m.shops(lo, hi);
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
            if now < 2010 && m.has(Kind::Mast) && m.d.next() < 0.6 {
                m.thing(Kind::Mast, Vec2::new(hw - 0.42, 0.0), top + up + 1.1, 0.0, 0.42, colour([0.4; 3]), 0);
            }
            let (n, bay) = house.bays(0, hw * 2.0);
            if n > 2 && num > 1.0 && m.d.next() < 0.6 {
                // a bay window over one or two storeys
                let x = lo.x + house.more[0] + if m.d.next() < 0.5 { 0.5 } else { n as f32 - 0.5 } * bay;
                let h2 = high * if num > 2.0 { 2.0 } else { 1.0 };
                m.add(0, BAY, v3(x - bay * 0.44, foot, hd - 0.05), v3(x + bay * 0.44, h2, hd + 0.72), [0.0; 4], [s.wall, 0]);
                m.add(0, ROOF, v3(x - bay * 0.44 - 0.1, h2, hd - 0.05), v3(x + bay * 0.44 + 0.1, h2 + 0.45, hd + 0.84), [0.2, 0.2, 0.0, 0.9], [s.roof, 0]);
            }
            if m.d.next() < 0.5 {
                m.dormer(0.0, 0.75, top, hd, up / hd, 0.3);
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
            m.shops(lo, hi);
        }
        Market | Mall | Leisure => {
            m.walls(lo, hi, foot, top);
            m.parapet(lo, hi, top, 1.1, s.wall);
            m.on_roof(lo, hi, top);
            let name = pick(&mut m, match l.build { Market => MARKET, Mall => MALL, _ => FUN });
            let door = high.min(4.6);
            // over the doors a band in the colour of the firm; then a high field with its name
            let w = (hw * 0.45).clamp(4.0, 11.0);
            m.block(0, v3(-w, high.min(top) - 0.45, hd), v3(w, (top + 1.6).min(high + 4.6), hd + 0.35), s.trim);
            let y = high - 0.1;
            board(&mut m, w * 1.7, (top + 1.4 - y).clamp(1.2, 3.0), y + 0.1, hd + 0.35, name);
            m.canopy(w * 0.8, 3.0, door - 0.75, hd, s.trim);
            if l.build != Leisure {
                let n = m.o.house.bays(0, hi.x - lo.x).0;
                m.front(lo, hi, 0, (0, n), name);
            }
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
                let name = pick(&mut m, TOWN);
                m.sign(v3(-2.6, up + 0.2, z), v3(2.6, up + 0.75, z + 0.05), [0.36, 0.33, 0.27], name, 1);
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
                let name = pick(&mut m, if l.build == School { PUPILS } else { TOWN });
                if e < 3 { m.porch(hd) } else { m.canopy(2.4, 2.2, 2.75, hd, s.trim) }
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
            let name = pick(&mut m, TRAINS);
            board(&mut m, w * 1.8, 1.2, high - 0.1, hd + 0.02, name);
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
            let name = pick(&mut m, MAKERS);
            board(&mut m, 9.0, 1.1, (top - 1.35).min(5.4), hd, name);
            m.door(hd, true);
        }
        Storage => {
            m.walls(lo, hi, foot, top);
            m.ridge(lo, hi, top, hd * 0.16, 0.0, 0.0, true);
            let name = pick(&mut m, STORE);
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
            // the stairs in a tower at a corner
            let t = Vec2::new(hw - 3.6, hd - 5.4);
            m.block(0, v3(t.x, top, t.y), v3(hw - 0.26, top + 3.4, hd - 0.26), s.trim);
            let c = sign_c(&mut m);
            let name = pick(&mut m, CARS);
            m.sign(v3(hw - 3.4, top - 0.6, hd), v3(hw - 0.4, top + 2.9, hd + 0.2), c, name, 0);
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

// a house of the days before machines: storeys that stand out over the street, a steep roof, often with its gable to it, a chimney as wide as a bed
fn of_old(m: &mut Maker, s: &Style, foot: f32) {
    use Build::*;
    let (l, high, num) = (m.l, m.l.high, m.l.storeys as f32);
    let (hw, hd, top) = (l.half.0, l.half.1, high * num);
    let (lo, hi) = (Vec2::new(-hw, -hd), Vec2::new(hw, hd));
    let (timber, early) = (s.pat == TIMBER, l.year < 1785);
    let grand = matches!(l.build, School | Hospital | Hotel | Office | Villa);
    let work = matches!(l.build, Works | Storage);
    // ---- walls. A timbered house often stands on a floor of stone
    let out = if timber && num > 1.0 && !work && m.free(0, high) { [0.0, 0.22, 0.32][(m.d.next() * 2.99) as usize] } else { 0.0 };
    let stone = if timber && num > 1.0 && m.d.next() < 0.45 { if m.d.next() < 0.6 { of(one(&mut m.d, &RUBBLES), RUBBLE) } else { s.wall } } else { 0 };
    let mut z = hd;
    if out > 0.0 || stone != 0 {
        m.add(0, WALLS, v3(lo.x, foot, lo.y), v3(hi.x, high, hd), [0.0; 4], [stone, 0]);
        for j in 1..l.storeys {
            let y = j as f32 * high;
            z += out;
            m.walls(lo, Vec2::new(hi.x, z), y, y + high);
            if out > 0.0 {
                m.block(0, v3(lo.x, y - 0.04, z - 0.14), v3(hi.x, y + 0.17, z + 0.05), s.trim);
                let n = (hw * 2.0 / 1.9).round().max(1.0);
                for i in 0..=n as u32 {
                    let x = (lo.x + 2.0 * hw * i as f32 / n).clamp(lo.x + 0.09, hi.x - 0.09);
                    m.block(1, v3(x - 0.07, y - 0.34, z - out), v3(x + 0.07, y - 0.04, z - 0.03), s.trim);
                }
            }
        }
    } else {
        m.walls(lo, hi, foot, top);
        if grand {
            m.cornice(lo, hi, top - 0.22, 0.22, 0.16, 1);
        }
    }
    let hi = Vec2::new(hw, z);
    // ---- the roof
    let straw = s.roof >> 24 == THATCH;
    let gable = !grand && hw < hd * 1.3 && hw < 6.2 && m.d.next() < if early { 0.55 } else { 0.18 };
    let half = if gable { hw } else { (hd + z) * 0.5 };
    let k = if straw { m.d.of(0.95, 1.12) } else if early { m.d.of(0.82, 1.10) } else { m.d.of(0.60, 0.85) };
    let up = (half * k).min(if grand { 5.4 } else { 7.5 });
    let alone = m.free(2, top) && m.free(3, top);
    let hip = if grand { 1.0 } else if alone && !gable && m.d.next() < 0.35 { 0.5 } else { 0.0 };
    m.ridge(lo, hi, top, up, if straw { 0.42 } else { 0.28 }, hip, !gable);
    let mid = (z - hd) * 0.5;
    if !gable {
        // it stands where two rooms meet, or against the neighbour
        let wide = if early { Vec2::new(0.52, 0.66) } else { Vec2::new(0.40, 0.55) };
        let at = if alone && !grand { m.d.of(-0.3, 0.3) * hw } else { hw - wide.x - 0.04 - hip * up / k };
        let over = m.d.of(0.7, 1.2);
        m.chimney(Vec2::new(at, mid), top + up * 0.5, top + up + over, wide);
        if hw > 6.0 && grand {
            m.chimney(Vec2::new(-at, mid), top + up * 0.5, top + up + 0.9, wide);
        }
        let n = (hw / if grand { 2.6 } else { 2.2 }) as u32;
        for i in 0..n {
            let x = (i as f32 + 0.5) / n as f32 * 2.0 * hw - hw;
            if !work && m.d.next() < if grand { 0.8 } else { 0.42 } && x.abs() < hw - hip * up / k - 0.8 && (x - at).abs() > 1.4 {
                m.dormer(x, 0.52, top, z, up / (half + 0.01), mid + 0.2);
            }
        }
    } else {
        let x = if m.d.next() < 0.5 { -1.0 } else { 1.0 } * hw * 0.42;
        let z = -hd * m.d.of(-0.1, 0.5);
        m.chimney(Vec2::new(x, z), top + up * 0.35, top + up + 0.45, Vec2::new(0.50, 0.42));
    }
    // ---- what the house is
    match l.build {
        Shop | Mixed => m.shops(lo, Vec2::new(hw, hd)),
        Hotel => {
            // a bracket with the sign of the inn
            let y = m.front;
            let name = name_of(&mut m.d, HOTEL, y);
            let x = 1.7;
            m.sign(v3(x, high + 0.1, hd + 0.35), v3(x + 0.07, high + 0.85, hd + 1.65), [0.03, 0.045, 0.035], name, 0);
            m.block(1, v3(x + 0.01, high + 0.92, hd), v3(x + 0.06, high + 0.98, hd + 1.75), of(IRON, 0));
            m.sign(v3(-3.4, high - 0.02, hd), v3(3.4, high + 0.62, hd + 0.05), [0.03, 0.045, 0.035], name, 0);
            m.porch(hd);
        }
        School | Hospital => {
            let y = m.front;
            let name = name_of(&mut m.d, if l.build == School { PUPILS } else { SICK }, y);
            m.sign(v3(-1.9, 2.5, hd), v3(1.9, 2.98, hd + 0.05), [0.05, 0.045, 0.04], name, 1);
            // a bell on the ridge
            let y = top + up - 0.3;
            m.block(0, v3(-0.75, y, mid - 0.75), v3(0.75, y + 1.5, mid + 0.75), s.trim);
            m.add(0, ROOF, v3(-0.95, y + 1.5, mid - 0.95), v3(0.95, y + 2.9, mid + 0.95), [0.5; 4], [s.roof, 1]);
        }
        Works | Storage => {
            let y = m.front;
            let name = name_of(&mut m.d, if l.build == Works { MAKERS } else { STORE }, y);
            let y = if num < 2.0 { 2.95 } else { high + 0.05 };
            let c = one(&mut m.d, &[[0.10, 0.075, 0.05], [0.035, 0.04, 0.035], [0.36, 0.33, 0.27]]);
            m.sign(v3(-1.5, y, z), v3(1.5, y + 0.45, z + 0.05), c, name, 1);
            if num > 2.0 {
                // a beam for the hoist
                m.block(1, v3(-0.10, top - 0.5, z), v3(0.10, top - 0.28, z + 1.2), of(OAKS[1], WOOD));
            }
        }
        _ => {}
    }
    m.door(hd, true);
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
    pub shops: Vec<Front>,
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
    // (an old house has a high roof on it)
    }).map(|l| l.storeys as f32 * l.high + if l.storeys < 6 && l.year < 1930 { l.half.0.min(l.half.1).min(5.0) * 0.6 } else { 0.0 }).fold(0.0, f32::max);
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
// sells: what a firm sells, if that is known
pub fn facades(c: &City, level: &Level, names: u32, sells: &dyn Fn(u32) -> Option<Wares>) -> Facades {
    let by = against(c);
    let mut o = Facades::default();
    // the homes of a building, storey by storey
    let mut units: Vec<Vec<&worldsim::city::Unit>> = vec![vec![]; c.lots.len()];
    c.units.iter().for_each(|u| units[u.lot as usize].push(u));
    for (k, l) in c.lots.iter().enumerate() {
        let ground = units[k].iter().filter(|u| u.storey == 0);
        let mut wares = vec![None; ground.clone().map(|u| u.slot as usize + 1).max().unwrap_or(0)];
        ground.filter(|u| u.firm != NONE).for_each(|u| wares[u.slot as usize] = sells(u.firm));
        let at = Vec2::new(l.at.0, l.at.1);
        let around: Vec<u32> = o.shops.iter().rev().take(60).filter(|f| { let p = c.lots[f.lot as usize].at; Vec2::new(p.0, p.1).distance(at) < 45.0 }).map(|f| f.name).collect();
        let mut m = build(l, k as u32, level, by[k], names, c.year, &wares, &around);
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
        // (behind them is the way to the storeys over them: within.rs)
        if !m.shops.is_empty() {
            let main = &o.main[o.of[k][0].start as usize..o.of[k][0].end as usize];
            crate::within::fronts(&crate::within::shape(l, &o.houses[k], main, o.floors[o.houses[k].id[1] as usize] & 255, m.shops.len() as u32, 0, c.year), &mut m.shops);
        }
        o.shops.append(&mut m.shops);
    }
    o
}
// A piece of a building as the rays know it: a box (shape 0) or the prism of a roof (1), whose ridge runs along x, or across
pub struct Form {
    pub shape: usize,
    pub lo: Vec3,
    pub hi: Vec3,
    pub across: bool,
    pub tone: [f32; 3],
}
impl Facades {
    // the shops of a building
    pub fn fronts(&self, lot: u32) -> &[Front] {
        &self.shops[self.shops.partition_point(|s| s.lot < lot)..self.shops.partition_point(|s| s.lot <= lot)]
    }
    pub fn forms(&self, k: usize) -> Vec<Form> {
        let tone = |c: u32| [0, 8, 16].map(|s| { let v = (c >> s & 255) as f32 / 255.0; v * v });
        self.main[self.of[k][0].start as usize..self.of[k][0].end as usize].iter().filter(|p| (0..3).all(|k| p.hi[k] - p.lo[k] > 0.5)).map(|p| {
            // (a hand inside of what is drawn, or a wall would lie in its own shadow)
            let (lo, hi) = (Vec3::from(p.lo) + Vec3::new(0.06, 0.0, 0.06), Vec3::from(p.hi) - Vec3::new(0.06, 0.05, 0.06));
            let i = p.inset.map(|v| v as f32 / 65535.0);
            let (x, z) = (i[0] + i[1], i[2] + i[3]);
            let wall = p.tag >> 20 & 255 == WALLS;
            let tone = tone(if wall { self.houses[k].col[0] } else { p.what[0] });
            // what leans in on all sides is taken half as high
            let shape = (z.max(x) > 0.9) as usize;
            let hi = if shape == 0 && z.max(x) > 0.02 { Vec3::new(hi.x, (lo.y + hi.y) * 0.5, hi.z) } else { hi };
            Form { shape, lo, hi, across: shape == 1 && x > z, tone }
        }).collect()
    }
}
// how much of each home and business is lit at that hour, 0 .. 127, + 128 where a screen runs. Four to a word
pub fn lights(l: &[Home], hour: f32, year: u16) -> Vec<u32> {
    // (light was dear once: people went to bed with the sun and got up with it, and shops were shut and dark at night)
    let dear = ((1930.0 - year as f32) / 100.0).clamp(0.0, 1.0);
    let one = |h: &Home| -> u32 {
        use Build::*;
        let d = |n: u32| share(mix32(h.key, n));
        if h.empty {
            return 0;
        }
        let t = if hour < 5.0 { hour + 24.0 } else { hour };
        let v = if !h.shop {
            let (up, bed, home) = (5.6 - dear + (2.6 - dear) * d(1), 21.7 - 1.3 * dear + (3.0 - 1.4 * dear) * d(2), 15.5 + (5.5 - 2.5 * dear) * d(4));
            if t >= home && t < bed || (up..up + 1.6).contains(&hour) { 0.28 + 0.5 * d(5) } else if d(6) < 0.05 { 0.15 } else { 0.0 }
        } else if dear > 0.5 && !(6.0..20.0 + 1.5 * d(1)).contains(&hour) && !matches!(h.build, Hotel | Hospital | Leisure | Works) {
            0.0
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
        let tv = !h.shop && t > 18.5 && v > 0.2 && d(7) < ((year as f32 - 1953.0) / 30.0).clamp(0.0, 0.5);
        (v * 127.0) as u32 | (tv as u32) << 7
    };
    l.chunks(4).map(|c| c.iter().enumerate().fold(0, |w, (k, h)| w | one(h) << (8 * k))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    // The windows and doors one sees are those one looks and walks through: for every wall of every kind of house the card is asked what it counts, and this file as well
    #[test]
    fn the_card_counts_the_same_windows() {
        #[repr(C)]
        #[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
        struct Ask { house: House, wide: f32, face: u32, i: u32, j: u32 }
        needs!(Card);
        let (c, level) = (City::sample(), Level::flat());
        let (mut ask, mut own, mut kinds) = (vec![], vec![], std::collections::BTreeMap::new());
        for b in Build::ALL {
            let l = c.lots.iter().find(|l| l.build == *b).unwrap();
            for (year, now) in [(1740, 1800), (1740, 2026), (1790, 1800), (1840, 1900), (1890, 1900), (1890, 2026), (1911, 1960), (1930, 1960), (1955, 1960), (1974, 2026), (1995, 2026), (2020, 2026)] {
                for key in 0..6u32 {
                    // (each a little wider than the last, so that all numbers of bays come up)
                    let l = Lot { year, key: worldsim::grid::hash(key * 77 + year as u32), half: (l.half.0 * (0.8 + 0.13 * key as f32), l.half.1 * (0.9 + 0.09 * key as f32)), storeys: if year < 1850 { l.storeys.min(4) } else { l.storeys }, ..l.clone() };
                    let h = build(&l, 5, &level, [0.0; 4], 0, now, &[Some(Wares::Bread), Some(Wares::Meat)][..1 + key as usize % 2], &[]).house;
                    for (face, j) in (0..4u32).flat_map(|f| [0, 1, l.storeys as u32 - 1].map(|j| (f, j))).filter(|a| a.1 < l.storeys as u32) {
                        let wide = 2.0 * if face < 2 { l.half.0 } else { l.half.1 };
                        let (n, bay) = h.bays(face as usize, wide);
                        for i in 0..n {
                            let o = h.hole(face as usize, i, n, j, bay);
                            *kinds.entry(format!("{:?}", o.what)).or_insert(0) += 1;
                            own.push([n as f32, bay, o.what as u32 as f32, 0.0, o.half, o.lo, o.hi, 0.0]);
                            ask.push(Ask { house: h, wide, face, i, j });
                        }
                    }
                }
            }
        }
        let gpu = &crate::init_gpu();
        let d = &gpu.device;
        let [_, _, (_, text)] = crate::downtown::sources();
        let m = crate::shader(gpu, "windows counted", &format!("{text}\n{}", "
            struct Ask { house: House, wide: f32, face: u32, i: u32, j: u32 }
            @group(0) @binding(380) var<storage, read> asks: array<Ask>;
            @group(0) @binding(381) var<storage, read_write> said: array<vec4<f32>>;
            @compute @workgroup_size(64) fn count_windows(@builtin(global_invocation_id) k: vec3<u32>) {
                if (k.x >= arrayLength(&asks)) { return; }
                let a = asks[k.x];
                let n = bays(a.house, a.face, a.wide);
                let o = hole(a.house, a.face, a.i, u32(n.x), a.j, n.y);
                said[k.x * 2u] = vec4<f32>(n, f32(o.kind), 0.0);
                said[k.x * 2u + 1u] = vec4<f32>(o.half, o.lo, o.hi, 0.0);
            }"));
        let pipe = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &m, entry_point: Some("count_windows"), compilation_options: Default::default(), cache: None });
        let size = (own.len() * 32) as u64;
        let asks = wgpu::util::DeviceExt::create_buffer_init(d, &wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&ask), usage: wgpu::BufferUsages::STORAGE });
        let [said, back] = [wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST].map(|usage| d.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false }));
        let bg = d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipe.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 380, resource: asks.as_entire_binding() }, wgpu::BindGroupEntry { binding: 381, resource: said.as_entire_binding() }] });
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            p.set_pipeline(&pipe);
            p.set_bind_group(0, &bg, &[]);
            p.dispatch_workgroups((own.len() as u32).div_ceil(64), 1, 1);
        }
        e.copy_buffer_to_buffer(&said, 0, &back, 0, size);
        gpu.queue.submit([e.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let got: Vec<[f32; 8]> = bytemuck::pod_collect_to_vec(&back.slice(..).get_mapped_range().unwrap());
        println!("RESULT {} windows and doors asked for: {kinds:?}", own.len());
        assert!(own.len() > 20_000 && kinds.len() == 9, "not all kinds are among them");
        for (k, (a, b)) in own.iter().zip(&got).enumerate() {
            let q = &ask[k];
            assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-3), "bay {} of side {}, storey {}, {:.2} m wide, kinds {:x}: here {a:?}, on the card {b:?}", q.i, q.face, q.j, q.wide, q.house.id[2]);
        }
    }
    // every kind of building in every age has walls on the ground, a door or a gate to go in by, windows where it should, and stays on its ground
    #[test]
    fn every_kind_of_every_age_has_an_outside() {
        let c = City::sample();
        let level = Level::flat();
        let mut most = (0, 0);
        for b in Build::ALL {
            let l = c.lots.iter().find(|l| l.build == *b).unwrap();
            let mut looks = std::collections::HashSet::new();
            for (year, now) in [(1740, 1800), (1740, 2026), (1790, 1800), (1840, 1900), (1890, 1900), (1890, 2026), (1911, 1960), (1930, 1960), (1955, 1960), (1974, 2026), (1995, 2026), (2020, 2026)] {
                for key in 0..12u32 {
                    let l = Lot { year, key: worldsim::grid::hash(key * 77 + year as u32), storeys: if year < 1850 { l.storeys.min(4) } else { l.storeys }, ..l.clone() };
                    let m = build(&l, 5, &level, [0.0; 4], 0, now, &[], &[]);
                    let h = m.house;
                    // nothing before its time
                    for (k, _) in &m.things {
                        assert!(*k == Kind::Mast && *b == Build::Tower || crate::times::find(crate::kit::called(*k)).unwrap().share(now) > 0.0, "{b:?} of {year} has a {k:?} in {now}");
                    }
                    for p in m.main.iter().chain(&m.near).filter(|p| p.tag >> 20 & 255 == SIGN) {
                        let s = SIGNS[(p.what[1] & 0xffff) as usize];
                        assert!(s.3 == 9999 || s.2 <= now && now < s.3 + 130, "{} in {now}", s.1);
                        assert!(p.what[1] >> 16 == sign_of(h.done_up() as u16) && (now > 1931 || p.what[1] >> 16 < 2), "neon in {now}");
                    }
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
        let f = facades(&c, &Level::flat(), 0, &|_| None);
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
            // (and over the neighbour's roof there are some)
            let up = &f.main[f.of[k][0].start as usize..f.of[k][0].end as usize];
            for s in (0..4).filter(|s| by[k][*s] < (l.storeys as f32 - 1.0) * l.high) {
                let edge = |p: &&Piece| [p.hi[2] > l.half.1 - 0.1, p.lo[2] < -l.half.1 + 0.1, p.hi[0] > l.half.0 - 0.1, p.lo[0] < -l.half.0 + 0.1][s];
                let top = up.iter().filter(|p| p.tag >> 20 & 255 == WALLS).filter(edge).max_by(|a, b| a.hi[1].total_cmp(&b.hi[1]));
                assert!(top.is_none_or(|p| p.hi[1] < by[k][s] + l.high || p.tag >> (28 + s) & 1 == 0), "building {k}, side {s}: no window over the roof beside it");
            }
        }
        assert!(blind > 6, "{blind}");
        println!("{blind} sides without windows; {} pieces, {} near by, {} railings, {} things, {} lamps for {} buildings", f.main.len(), f.near.len(), f.holes.len(), f.things.len(), f.lamps.len(), c.lots.len());
    }
    // in the evening most homes are lit, in the middle of the night few are, and no two storeys look the same all the way along
    #[test]
    fn people_go_to_bed() {
        let c = City::sample();
        let f = facades(&c, &Level::flat(), 0, &|_| None);
        let on = |hour: f32| {
            let l = lights(&f.units, hour, 2026);
            let v: Vec<bool> = f.units.iter().enumerate().filter(|(_, u)| !u.shop).map(|(k, _)| l[k / 4] >> (8 * (k % 4)) & 127 > 20).collect();
            v.iter().filter(|v| **v).count() as f32 / v.len() as f32
        };
        println!("lit at 20: {:.2}, at 23: {:.2}, at 3: {:.2}, at 7: {:.2}, at 12: {:.2}", on(20.0), on(23.0), on(3.0), on(7.0), on(12.0));
        assert!(on(20.0) > 0.6 && on(3.0) < 0.12 && on(23.0) < on(20.0) && on(12.0) < 0.12);
        // (in the old days they went earlier, and no screen flickered)
        let old = lights(&f.units, 22.6, 1800);
        assert!(f.units.iter().enumerate().filter(|u| !u.1.shop).filter(|(k, _)| old[k / 4] >> (8 * (k % 4)) & 127 > 20).count() * 3 < f.units.iter().filter(|u| !u.shop).count());
        assert!(old.iter().all(|w| w & 0x8080_8080 == 0));
    }
}
