// Every vehicle there is, from the hand cart to the bus: what kinds, how large and how fast, in which years they were sold, what they are painted, and
// one of them as it stands or drives in this picture (`Shown`). Whoever moves vehicles (drive.rs for whom a player steers, traffic.rs for all others)
// hands over a list of `Shown`; cardraw.rs draws it. Nothing in this file needs a graphics card or the rest of the game.
//   Places count from the middle of the city in metres, as in downtown.rs: x to the east, y up, z to the south. A vehicle goes along its +z.
use glam::{Quat, Vec2, Vec3};
use worldsim::grid::hash;

macro_rules! makes {
    ($($k:ident),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Make { $($k),+ }
        impl Make { pub const ALL: &'static [Make] = &[$(Make::$k),+]; }
    };
}
makes!(
    // drawn by hand or by horses, and what one sits astride
    Handcart, Cart, Wagon, Carriage, Cab, Bicycle,
    // with an engine, as they came
    First, Tourer, Early, OldLorry, OldVan, Round, Square, Estate80, Hatch, Saloon, Estate, Offroad, Van, Taxi, Police, Ambulance, Lorry, Bus,
);
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pull { Hand, Horses(u8), Pedals, Engine }
// what is the same for all of one kind
#[derive(Clone, Copy, Debug)]
pub struct Sort {
    pub name: &'static str,
    pub years: (i16, i16), // in which it was sold; they are driven for a good while after
    pub kg: f32,           // empty
    pub load: f32,         // what it carries at the most, kg
    pub size: Vec3,        // wide, high, long, with its horses
    pub usual: f32,        // m/s on a good road
    pub most: f32,
    pub pull: Pull,
    pub seats: u8,         // the driver's is number 0
}
const fn sort(name: &'static str, years: (i16, i16), kg: f32, load: f32, size: [f32; 3], usual: f32, most: f32, pull: Pull, seats: u8) -> Sort {
    Sort { name, years, kg, load, size: Vec3::new(size[0], size[1], size[2]), usual, most, pull, seats }
}
const EVER: i16 = 9999;
static SORTS: [Sort; 24] = [
    sort("hand cart", (1000, 1950), 30.0, 150.0, [1.0, 1.05, 2.4], 1.2, 1.8, Pull::Hand, 0),
    sort("cart", (1000, 1935), 250.0, 700.0, [1.6, 1.9, 4.6], 1.7, 3.6, Pull::Horses(1), 1),
    sort("wagon", (1000, 1940), 600.0, 2000.0, [1.9, 2.2, 7.8], 1.5, 3.0, Pull::Horses(2), 2),
    sort("carriage", (1760, 1920), 450.0, 350.0, [1.7, 2.3, 5.8], 3.6, 5.5, Pull::Horses(2), 5),
    sort("cab", (1830, 1925), 380.0, 250.0, [1.6, 2.3, 4.7], 3.4, 5.5, Pull::Horses(1), 3),
    sort("bicycle", (1890, EVER), 15.0, 90.0, [0.6, 1.05, 1.8], 4.5, 8.0, Pull::Pedals, 1),
    sort("motor car", (1899, 1912), 750.0, 300.0, [1.55, 1.75, 3.15], 7.0, 12.0, Pull::Engine, 4),
    sort("tourer", (1908, 1929), 980.0, 400.0, [1.66, 1.90, 3.95], 10.0, 19.0, Pull::Engine, 5),
    sort("saloon car", (1926, 1949), 1150.0, 400.0, [1.68, 1.72, 4.15], 11.0, 26.0, Pull::Engine, 5),
    sort("lorry", (1908, 1968), 2600.0, 3000.0, [2.10, 2.45, 6.10], 9.0, 17.0, Pull::Engine, 2),
    sort("delivery van", (1910, 1975), 1200.0, 700.0, [1.72, 2.05, 4.10], 10.0, 20.0, Pull::Engine, 2),
    sort("saloon car", (1949, 1973), 1050.0, 400.0, [1.64, 1.48, 4.18], 14.0, 34.0, Pull::Engine, 5),
    sort("saloon car", (1971, 1999), 1120.0, 450.0, [1.69, 1.40, 4.38], 14.0, 45.0, Pull::Engine, 5),
    sort("estate car", (1968, 2000), 1200.0, 550.0, [1.70, 1.45, 4.52], 14.0, 44.0, Pull::Engine, 5),
    sort("small car", (1996, EVER), 1150.0, 450.0, [1.76, 1.47, 4.02], 14.0, 48.0, Pull::Engine, 5),
    sort("saloon car", (1998, EVER), 1450.0, 500.0, [1.83, 1.45, 4.72], 14.0, 58.0, Pull::Engine, 5),
    sort("estate car", (1998, EVER), 1480.0, 600.0, [1.81, 1.48, 4.66], 14.0, 56.0, Pull::Engine, 5),
    sort("offroad car", (1997, EVER), 1650.0, 600.0, [1.88, 1.67, 4.52], 14.0, 52.0, Pull::Engine, 5),
    sort("van", (1972, EVER), 1950.0, 1300.0, [1.98, 2.08, 5.35], 14.0, 44.0, Pull::Engine, 3),
    sort("taxi", (1998, EVER), 1480.0, 500.0, [1.83, 1.58, 4.72], 14.0, 54.0, Pull::Engine, 5),
    sort("police car", (1998, EVER), 1560.0, 450.0, [1.83, 1.60, 4.72], 14.0, 62.0, Pull::Engine, 5),
    sort("ambulance", (1994, EVER), 2900.0, 900.0, [2.05, 2.62, 5.90], 14.0, 42.0, Pull::Engine, 4),
    sort("lorry", (1965, EVER), 5200.0, 6500.0, [2.42, 3.30, 7.90], 13.0, 27.0, Pull::Engine, 3),
    sort("bus", (1955, EVER), 10500.0, 6000.0, [2.52, 3.05, 11.20], 12.0, 24.0, Pull::Engine, 40),
];
impl Make {
    pub fn sort(self) -> &'static Sort {
        &SORTS[self as usize]
    }
    pub fn drawn_by_horses(self) -> bool {
        matches!(self.sort().pull, Pull::Horses(_))
    }
    pub fn engine(self) -> bool {
        self.sort().pull == Pull::Engine
    }
}

// ---- one of them, as it is in this picture
pub const HEAD: u8 = 1; // lamps, in `Shown::lamps`
pub const BRAKE: u8 = 2;
pub const LEFT: u8 = 4; // blinks: on or off is worked out by whoever draws it
pub const RIGHT: u8 = 8;
pub const BACK: u8 = 16;
pub const BLUE: u8 = 32; // police and ambulance on their way to somebody
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub id: u32, // The vehicle: the same from picture to picture and from year to year. It follows from who owns it (`number`), never from a place in a list
    pub make: Make,
    pub paint: u8, // one of its make's PAINTS
    pub at: Vec3,  // the middle of it on the ground
    pub turn: Quat,
    pub speed: f32,  // m/s along +z, backwards below 0
    pub steer: f32,  // of its front wheels, or of the horses against the cart: radians, to the right above 0
    pub rolled: f32, // how many metres its wheels have turned (any beginning)
    pub sunk: [f32; 4],  // how far each wheel is pressed into its spring against standing still, metres: front right, front left, back right, back left
    pub doors: [f32; 4], // how far they are open, 0 to 1, in the same order
    pub lamps: u8,
    pub worn: f32, // 0 new and clean, 1 rusty and dirty
    pub hurt: Hurt,
}
// where it was hit, 0 to 1
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hurt {
    pub sides: [f32; 4], // front, back, right, left
    pub lamps: u8,       // which are broken: 1 front right, 2 front left, 4 back right, 8 back left
    pub dead: bool,      // the engine does not start any more
}
impl Hurt {
    pub fn all(&self) -> f32 {
        self.sides.iter().sum::<f32>().min(1.0)
    }
}
impl Shown {
    // one that stands there, clean, with everything shut
    pub fn new(id: u32, make: Make, paint: u8, at: Vec3, turn: Quat) -> Shown {
        Shown { id, make, paint, at, turn, speed: 0.0, steer: 0.0, rolled: 0.0, sunk: [0.0; 4], doors: [0.0; 4], lamps: 0, worn: 0.1, hurt: Hurt::default() }
    }
    // the way it goes, seen from above
    pub fn way(&self) -> Vec2 {
        let d = self.turn * Vec3::Z;
        Vec2::new(d.x, d.z).normalize_or(Vec2::Y)
    }
}
// how something is turned that goes that way (x to the east, z to the south)
pub fn towards(way: Vec2) -> Quat {
    Quat::from_rotation_y(way.x.atan2(way.y))
}

// ---- something was run into. Whoever moves vehicles says so here; hurt, death, witnesses and the bill are the work of others
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Struck {
    Person(u32),  // as whoever put them in the way calls them
    Vehicle(u32),
    Thing(u32),   // of the street: which one, from above
    Wall,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub vehicle: u32,
    pub what: Struck,
    pub speed: f32, // how fast the two ran into one another, m/s
    pub broke: bool, // it gave way: whoever put it there takes it away
    pub at: Vec3,
    pub way: Vec2,  // the way the vehicle pushed
}

// Two boxes seen from above, the second one `d` away from the first: along which way they are the least in one another (from the first to the second),
// by how much, and where they touch, from the middle of the first
pub fn overlap(d: Vec2, way: Vec2, half: Vec2, oway: Vec2, ohalf: Vec2) -> Option<(Vec2, f32, Vec2)> {
    ran(d, way, half, oway, ohalf, Vec2::ZERO, 0.0)
}
// The same of two that move, `rel` the first against the second, looked at every dt seconds: along the way on which they can have come into one another since
// they were last looked at, or else as above. (Something narrow that is met fast is deeper in it lengthwise than it lies in it from the side)
pub fn ran(d: Vec2, way: Vec2, half: Vec2, oway: Vec2, ohalf: Vec2, rel: Vec2, dt: f32) -> Option<(Vec2, f32, Vec2)> {
    let (a, b) = ([way, way.perp()], [oway, oway.perp()]);
    let mut best = (f32::MAX, Vec2::X);
    let mut soon = (dt * 1.5, None);
    for n in a.iter().chain(&b) {
        let ra = half.x * a[0].dot(*n).abs() + half.y * a[1].dot(*n).abs();
        let rb = ohalf.x * b[0].dot(*n).abs() + ohalf.y * b[1].dot(*n).abs();
        let deep = ra + rb - d.dot(*n).abs();
        if deep <= 0.0 {
            return None;
        }
        let n = if d.dot(*n) < 0.0 { -*n } else { *n };
        if deep < best.0 {
            best = (deep, n);
        }
        // (at a great pace it can be past the middle of the other already)
        let n = if rel.dot(n) < 0.0 { -n } else { n };
        let (deep, near) = (ra + rb - d.dot(n), rel.dot(n));
        if near > 0.5 && deep / near < soon.0 {
            soon = (deep / near, Some((deep, n)));
        }
    }
    let (deep, n) = soon.1.unwrap_or(best);
    // the corners of each that lie in the other, and where edges cross: the middle of them all
    let corners = |m: Vec2, w: [Vec2; 2], h: Vec2| [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(x, y): (f32, f32)| m + w[0] * (h.x * x) + w[1] * (h.y * y));
    let mut l: Vec<Vec2> = corners(d, b, ohalf).to_vec();
    for k in 0..4 {
        let (n, r) = (a[k / 2] * if k % 2 == 0 { 1.0 } else { -1.0 }, if k < 2 { half.x } else { half.y });
        let mut o = vec![];
        for i in 0..l.len() {
            let (p, q) = (l[i], l[(i + 1) % l.len()]);
            let (dp, dq) = (p.dot(n) - r, q.dot(n) - r);
            if dp <= 0.0 { o.push(p) }
            if dp * dq < 0.0 { o.push(p.lerp(q, dp / (dp - dq))) }
        }
        l = o;
    }
    let m = if l.is_empty() { d * 0.5 } else { l.iter().copied().sum::<Vec2>() / l.len() as f32 };
    Some((n, deep, m))
}

// ---- what is sold, bought and driven. Until the books of the world have it (`Owned`), everybody asks here
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use { Home, Trade, Hire }
#[derive(Clone, Copy, Debug)]
pub struct Kept {
    pub make: Make,
    pub made: i16, // the year
    pub paint: u8,
    pub worn: f32,
    pub nth: u32,  // how many the same owner had before it, counted from 1700
}
// The number of a vehicle (`Shown::id`), its own as long as there is that owner, and nobody else's: owner below 2^29, people and businesses apart
#[allow(dead_code)] // (for the traffic)
pub fn number(owner: u32, nth: u32) -> u32 {
    owner << 3 | nth & 7
}
// how many of each are bought in a year, against one another
fn share(m: Make, what: Use, year: i16) -> f32 {
    let (a, b) = m.sort().years;
    if year < a || year > b {
        return 0.0;
    }
    // a new kind needs some years until everybody wants it, an old one is given up by and by
    let s = ((year - a) as f32 / 8.0).min(1.0).max(0.12) * ((b.min(3000) - year) as f32 / 10.0).clamp(0.10, 1.0);
    s * match (what, m) {
        (Use::Home, Make::Carriage) => 1.0,
        (Use::Home, Make::First) => 1.6,
        (Use::Home, Make::Tourer) => 4.0,
        (Use::Home, Make::Early) => 6.0,
        (Use::Home, Make::Round | Make::Square) => 9.0,
        (Use::Home, Make::Estate80) => 2.5,
        (Use::Home, Make::Hatch) => 9.0,
        (Use::Home, Make::Saloon) => 6.0,
        (Use::Home, Make::Estate) => 4.0,
        (Use::Home, Make::Offroad) => if year > 2010 { 9.0 } else { 3.0 },
        (Use::Trade, Make::Handcart) => if year < 1930 { 2.0 } else { 0.3 },
        (Use::Trade, Make::Cart) => 6.0,
        (Use::Trade, Make::Wagon) => 3.0,
        (Use::Trade, Make::OldVan) => 6.0,
        (Use::Trade, Make::OldLorry) => 3.0,
        (Use::Trade, Make::Van) => 8.0,
        (Use::Trade, Make::Lorry) => 0.7,
        (Use::Trade, Make::Estate80) => 2.0,
        (Use::Hire, Make::Cab) => 5.0,
        (Use::Hire, Make::Early | Make::Round | Make::Square) => 5.0,
        (Use::Hire, Make::Tourer) => 1.0,
        (Use::Hire, Make::Taxi) => 9.0,
        _ => 0.0,
    }
}
// What somebody has in that year. key: who they are. They buy one every so many years, new or used, and drive it until the next: it is the same vehicle all
// that time. None: they have none yet
pub fn some(year: i16, what: Use, key: u32) -> Option<Kept> {
    let die = |n: i32, k: u32| (hash(hash(key ^ k.wrapping_mul(0x9e37_79b9)) ^ n as u32) >> 8) as f32 / 16777216.0;
    // (nobody buys in the same years as all the others)
    let every = 7 + (die(0, 1) * 7.0) as i32;
    let off = (die(0, 2) * every as f32) as i32;
    let nth = (year as i32 - 1700 + off).max(0) / every;
    let bought = nth * every + 1700 - off;
    // most are new or almost, and what is sold used can be as old as what they had before
    (0..6u32).find_map(|t| {
        let made = (bought - (die(nth, 3 + t).powf(1.8) * every as f32) as i32) as i16;
        let all: f32 = Make::ALL.iter().map(|m| share(*m, what, made)).sum();
        let mut n = die(nth, 20) * all;
        let make = Make::ALL.iter().copied().filter(|_| all > 0.0).find(|m| { n -= share(*m, what, made); n < 0.0 })?;
        Some(Kept { make, made, paint: paint(make, made, key ^ nth as u32), worn: worn(year - made) * (0.6 + 0.8 * die(nth, 21)), nth: nth as u32 })
    })
}
// how worn a vehicle of that age is, with some care
pub fn worn(age: i16) -> f32 {
    (age as f32 / 24.0).clamp(0.03, 0.7)
}

// ---- paint, as the eye sees it in daylight (linear), and how often it is bought
type Paint = ([f32; 3], u8);
pub const LACQUER: [Paint; 14] = [ // of today
    ([0.62, 0.62, 0.61], 20), ([0.012, 0.012, 0.014], 19), ([0.10, 0.105, 0.11], 15), ([0.32, 0.33, 0.34], 12), ([0.045, 0.048, 0.052], 8), ([0.018, 0.045, 0.13], 7), ([0.05, 0.12, 0.24], 4),
    ([0.30, 0.015, 0.014], 5), ([0.15, 0.012, 0.018], 2), ([0.025, 0.060, 0.040], 2), ([0.24, 0.20, 0.15], 3), ([0.40, 0.13, 0.02], 1), ([0.10, 0.16, 0.17], 2), ([0.42, 0.40, 0.33], 1),
];
const SEVENTIES: [Paint; 13] = [
    ([0.56, 0.54, 0.47], 12), ([0.36, 0.022, 0.014], 12), ([0.020, 0.055, 0.17], 11), ([0.15, 0.075, 0.030], 8), ([0.42, 0.30, 0.11], 8), ([0.055, 0.10, 0.045], 8), ([0.50, 0.17, 0.018], 7),
    ([0.28, 0.29, 0.29], 9), ([0.12, 0.19, 0.32], 7), ([0.46, 0.40, 0.27], 7), ([0.55, 0.39, 0.035], 5), ([0.014, 0.014, 0.015], 5), ([0.13, 0.012, 0.016], 4),
];
const FIFTIES: [Paint; 11] = [
    ([0.50, 0.46, 0.35], 14), ([0.17, 0.30, 0.30], 12), ([0.028, 0.030, 0.034], 13), ([0.20, 0.25, 0.29], 11), ([0.16, 0.24, 0.16], 9), ([0.23, 0.030, 0.026], 9), ([0.045, 0.075, 0.13], 10),
    ([0.32, 0.30, 0.25], 9), ([0.42, 0.24, 0.17], 4), ([0.030, 0.075, 0.050], 6), ([0.55, 0.54, 0.50], 5),
];
const TWENTIES: [Paint; 8] = [ // black mostly: it dried the fastest
    ([0.010, 0.010, 0.011], 44), ([0.014, 0.024, 0.052], 14), ([0.075, 0.012, 0.012], 12), ([0.016, 0.040, 0.024], 12), ([0.085, 0.055, 0.030], 7), ([0.11, 0.105, 0.09], 6), ([0.21, 0.17, 0.10], 4), ([0.045, 0.050, 0.055], 5),
];
const COACH: [Paint; 7] = [
    ([0.012, 0.012, 0.013], 30), ([0.060, 0.010, 0.012], 16), ([0.014, 0.034, 0.022], 16), ([0.016, 0.022, 0.055], 14), ([0.19, 0.030, 0.016], 8), ([0.26, 0.17, 0.045], 6), ([0.055, 0.035, 0.022], 10),
];
const TIMBER: [Paint; 5] = [([0.20, 0.135, 0.080], 40), ([0.155, 0.125, 0.095], 26), ([0.075, 0.105, 0.115], 12), ([0.055, 0.085, 0.050], 12), ([0.15, 0.042, 0.026], 10)];
const WORK: [Paint; 7] = [([0.62, 0.62, 0.61], 60), ([0.32, 0.33, 0.34], 9), ([0.018, 0.045, 0.13], 9), ([0.44, 0.30, 0.03], 5), ([0.30, 0.015, 0.014], 7), ([0.10, 0.105, 0.11], 6), ([0.03, 0.09, 0.05], 4)];
const YELLOW: [Paint; 1] = [([0.70, 0.43, 0.02], 1)];
const WHITE: [Paint; 1] = [([0.62, 0.62, 0.61], 1)];
const BUSES: [Paint; 4] = [([0.33, 0.018, 0.014], 4), ([0.46, 0.42, 0.32], 2), ([0.03, 0.10, 0.18], 2), ([0.05, 0.13, 0.07], 2)];
// (all in one list, one kind of paint after the other: a number says which)
const BOOK: [&[Paint]; 10] = [&LACQUER, &SEVENTIES, &FIFTIES, &TWENTIES, &COACH, &TIMBER, &WORK, &YELLOW, &WHITE, &BUSES];
fn page(m: Make, made: i16) -> usize {
    match m {
        Make::Handcart | Make::Cart | Make::Wagon => 5,
        Make::Carriage | Make::Cab => 4,
        Make::First | Make::Tourer | Make::Early => 3,
        Make::OldLorry | Make::OldVan | Make::Bicycle if made < 1949 => 3,
        Make::Round | Make::OldLorry | Make::OldVan => if made < 1966 { 2 } else { 1 },
        Make::Square | Make::Estate80 => if made < 1988 { 1 } else { 0 },
        Make::Van | Make::Lorry => 6,
        Make::Taxi => 7,
        Make::Police | Make::Ambulance => 8,
        Make::Bus => 9,
        _ => 0,
    }
}
pub fn paint(m: Make, made: i16, key: u32) -> u8 {
    let p = page(m, made);
    let first: usize = BOOK[..p].iter().map(|l| l.len()).sum();
    let mut n = hash(key ^ 0x9a17) % BOOK[p].iter().map(|c| c.1 as u32).sum::<u32>();
    let k = BOOK[p].iter().position(|c| { let hit = n < c.1 as u32; n = n.wrapping_sub(c.1 as u32); hit }).unwrap_or(0);
    (first + k) as u8
}
// One vehicle as one number, for the books of a family (`what` of what somebody has): the kind 8 bits (0 to 63 are vehicles), the year it was made
// less 1700 in 10, which of its paints in 5, and a running number in 9, so that no two are the same
pub fn pack(make: Make, made: i16, paint: u8, nth: u32) -> u32 {
    let first: usize = BOOK[..page(make, made)].iter().map(|l| l.len()).sum();
    make as u32 | ((made - 1700).clamp(0, 1023) as u32) << 8 | (paint.saturating_sub(first as u8) as u32 & 31) << 18 | (nth & 511) << 23
}
// year: this one, for how worn it is
pub fn unpack(what: u32, year: i16) -> Option<(Kept, u32)> {
    let make = *Make::ALL.get((what & 255) as usize)?;
    let made = (what >> 8 & 1023) as i16 + 1700;
    let p = page(make, made);
    let first: usize = BOOK[..p].iter().map(|l| l.len()).sum();
    let paint = first + (what >> 18 & 31) as usize % BOOK[p].len();
    Some((Kept { make, made, paint: paint as u8, worn: worn(year - made), nth: 0 }, what >> 23))
}
pub fn colour(paint: u8) -> [f32; 3] {
    BOOK.iter().flat_map(|l| l.iter()).nth(paint as usize).map_or([0.3; 3], |c| c.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_vehicle_is_one_number_and_back() {
        for (i, m) in Make::ALL.iter().enumerate() {
            for made in (m.sort().years.0.max(1700)..=m.sort().years.1.min(2026)).step_by(7) {
                let p = paint(*m, made, i as u32 * 31 + made as u32);
                let n = (i as u32 * 97 + made as u32) & 511;
                let what = pack(*m, made, p, n);
                let (k, back) = unpack(what, made + 12).unwrap();
                assert_eq!((k.make, k.made, k.paint, back), (*m, made, p, n));
                assert!(what & 255 < 64 && k.worn > 0.4 && unpack(what, made).unwrap().0.worn < 0.05);
            }
        }
        assert!(unpack(200, 1900).is_none(), "a clock is not a vehicle");
    }
    // in every year from 1800 to 2026 nobody drives what was not sold yet, and trade always has something to carry with
    #[test]
    fn nothing_comes_before_its_time() {
        for year in 1800..=2026 {
            let mut have = std::collections::BTreeMap::new();
            for key in 0..600u32 {
                for what in [Use::Home, Use::Trade, Use::Hire] {
                    let k = some(year, what, hash(key ^ 0x51));
                    assert!(what != Use::Trade || k.is_some(), "nothing for trade in {year}");
                    if let Some(k) = k {
                        let (a, b) = k.make.sort().years;
                        assert!(k.made >= a && k.made <= b && k.made <= year, "{k:?} in {year}");
                        assert!(colour(k.paint).iter().all(|c| (0.0..=1.0).contains(c)));
                        *have.entry(k.make).or_insert(0) += 1;
                    }
                }
            }
            if [1800, 1890, 1900, 1905, 1932, 1959, 1975, 1986, 2026].contains(&year) {
                println!("{year}: {have:?}");
            }
        }
        assert_eq!(SORTS.len(), Make::ALL.len());
    }
    // a baker comes with a cart or a van in any year, not with a lorry
    #[test]
    fn trade_has_something_small() {
        for year in 1890..=2026 {
            let all: Vec<Make> = (0..600u32).filter_map(|k| some(year, Use::Trade, hash(k))).map(|k| k.make).collect();
            let part = |l: &[Make]| all.iter().filter(|m| l.contains(m)).count() as f32 / all.len() as f32;
            let (small, lorry) = (part(&[Make::Handcart, Make::Cart, Make::OldVan, Make::Van]), part(&[Make::OldLorry, Make::Lorry]));
            if year % 10 == 5 { println!("{year}: {:.0} % carts and vans, {:.0} % lorries", small * 100.0, lorry * 100.0) }
            assert!(small > 0.33 && lorry < 0.5, "{year}: {small} {lorry}");
        }
    }
    // It stays the same vehicle for years and gets older, and the next one is a younger one with another number
    #[test]
    fn it_is_kept_for_years() {
        let (mut changes, mut years) = (0, 0);
        for key in 0..400u32 {
            for what in [Use::Home, Use::Trade, Use::Hire] {
                let mut was: Option<Kept> = None;
                for year in 1890..=2026 {
                    let now = some(year, what, hash(key));
                    if let (Some(a), Some(b)) = (was, now) {
                        years += 1;
                        if a.nth == b.nth {
                            assert!(a.make == b.make && a.made == b.made && a.paint == b.paint && b.worn >= a.worn, "{a:?} {b:?} in {year}");
                        } else {
                            changes += 1;
                            assert!(b.made >= a.made, "{a:?} {b:?} in {year}");
                            assert_ne!(number(key, a.nth), number(key, b.nth));
                        }
                    }
                    was = now;
                }
            }
        }
        println!("somebody buys another one every {:.1} years", years as f32 / changes as f32);
    }
}
