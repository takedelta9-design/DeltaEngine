// What stands along the streets of a city, in its parks and on its squares: lamps, traffic lights, names, trees, benches. Each place follows from the plan
// and its number, so it is the same one every time. kit.rs has the shapes, times.rs the years, downtown.rs draws them. Where a vehicle stands, the traffic says.
use crate::facades::Front;
use crate::kit::Kind;
use crate::times::share;
use crate::streets::{self, along, frame, inside, place, right, strip, walk, Laid, Level, Plan, STEP, UP};
use glam::Vec2;
use worldsim::city::{Build, City, Class, Ground, Street};
use worldsim::grid::hash;

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Thing {
    pub at: [f32; 3],
    pub turn: f32,
    pub size: f32,
    pub col: u32, // as a square root
    pub own: u32,
    pub more: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Lamp {
    pub at: [f32; 4],  // how far it reaches
    pub col: [f32; 4], // how strong it is
    pub way: [f32; 4], // the cosine of the angle where its light ends
}
#[derive(Default)]
pub struct Stands {
    pub all: Vec<(Kind, Thing)>,
    pub lamps: Vec<Lamp>,
    doors: Vec<Vec2>, // of the shops: nothing gets into the way before them
}
pub struct Dice(pub u32);
impl Dice {
    pub fn next(&mut self) -> f32 {
        self.0 = hash(self.0.wrapping_add(0x9e37_79b9));
        (self.0 >> 8) as f32 / 16777216.0
    }
    pub fn of(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}
fn v2(p: (f32, f32)) -> Vec2 {
    Vec2::new(p.0, p.1)
}
// how a thing is turned that looks that way
pub fn facing(d: Vec2) -> f32 {
    (-d.x).atan2(d.y)
}
pub fn colour(c: [f32; 3]) -> u32 {
    c.iter().enumerate().fold(0, |t, (k, v)| t | ((v.clamp(0.0, 1.0).sqrt() * 255.0) as u32) << (8 * k))
}
// what the posters at the stops say; in the picture of the names they follow those of the city
pub const ADS: [&str; 8] = ["Summer Sale", "New Album", "Fly Away", "City Run", "Fresh Daily", "Open Late", "Jazz Night", "Read More"];
// the light of lamps: most have been changed for new ones, some streets still have the old
const NEW: [f32; 3] = [1.0, 0.80, 0.56];
const OLD: [f32; 3] = [1.0, 0.56, 0.20];
const BULB: [f32; 3] = [1.0, 0.70, 0.40];
const GAS: [f32; 3] = [1.0, 0.68, 0.34];
const OIL: [f32; 3] = [1.0, 0.58, 0.24];
// what lights a street of that sort in that year, and how many metres lie between two: first where most people go (so many years later in the streets, and in
// the lanes). Those burn gas until after the second war
pub fn lit_by(class: Class, year: u16, name: u32) -> Option<(Kind, f32, [f32; 3])> {
    let turn = (hash(name ^ 0x11a7) % 24) as u16;
    let rank = match class { Class::Motorway | Class::Avenue => 0, Class::Street => 1, _ => 2 };
    let from = |id: &str, later: [u16; 3]| year >= crate::times::find(id).unwrap().from + later[rank] + turn;
    if from("street_lamp", [0, 12, 22]) {
        let light = if year < 1995 && turn > 8 || hash(name ^ 0x1a3b) % 4 == 0 { OLD } else { NEW };
        return Some(if rank == 0 { (Kind::LampTall, 30.0, light) } else { (Kind::LampLow, 23.0, light) });
    }
    if from("arc_lamp", [0, 18, 40]) {
        return Some((Kind::LampSwan, 26.0, BULB));
    }
    if from("gas_lamp", [0, 10, 26]) {
        return Some((Kind::LampGas, if rank == 0 { 24.0 } else { 27.0 }, GAS));
    }
    (rank < 2 && from("oil_lamp", [0, 32, 0])).then_some((Kind::LampOil, 44.0, OIL))
}

impl Stands {
    fn put(&mut self, k: Kind, p: Vec2, y: f32, turn: f32, size: f32, col: u32, own: u32, more: u32) {
        self.all.push((k, Thing { at: [p.x, y, p.y], turn, size, col, own, more }));
    }
    fn lamp(&mut self, k: Kind, p: Vec2, y: f32, to: Vec2, light: [f32; 3]) {
        // (a flame shines all round, the others down)
        let (high, arm, strong, far, narrow) = match k {
            Kind::LampTall => (8.9, 2.2, 15.0, 46.0, 0.05),
            Kind::LampSwan => (4.7, 1.04, 7.0, 32.0, 0.0),
            Kind::LampGas => (2.95, 0.0, 2.6, 20.0, -0.75),
            Kind::LampOil => (2.35, 0.52, 1.1, 14.0, -0.75),
            _ => (6.45, 1.4, 8.0, 36.0, 0.05),
        };
        self.put(k, p, y, facing(to), 1.0, colour(light), hash(p.x.to_bits() ^ p.y.to_bits()) & 0xffff, 0);
        let q = p + to * arm;
        self.lamps.push(Lamp { at: [q.x, y + high, q.y, far], col: [light[0], light[1], light[2], strong], way: [0.0, -1.0, 0.0, narrow] });
    }
}
// Where streets meet at a narrow angle the corner of one lies on the roadway of the other, and what stands at one corner may stand in the way of the next.
// Nor does it before the door of a shop. of: the place that many metres farther from the crossing
fn clear(o: &Stands, c: &City, of: impl Fn(f32) -> Vec2) -> Vec2 {
    let road = |q: Vec2| c.streets.iter().any(|s| s.class != Class::Footway && s.line.windows(2).any(|w| { let (a, d) = (v2(w[0]), v2(w[1]) - v2(w[0])); (a + d * ((q - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0)).distance(q) < s.half + 0.2 }));
    let free = |q: Vec2| !road(q) && o.doors.iter().all(|d| d.distance(q) > 1.7) && o.all.iter().all(|t| t.0 == Kind::Grate || Vec2::new(t.1.at[0], t.1.at[2]).distance(q) > 0.75);
    (0..12).map(|k| of(k as f32 * 0.6)).find(|q| free(*q)).unwrap_or_else(|| of(0.0))
}
// one pavement of a street, and what of it is taken
struct Side<'a> {
    s: &'a Street,
    x: f32, // 1: the right one
    free: (f32, f32),
    taken: Vec<(f32, f32)>,
}
impl Side<'_> {
    fn take(&mut self, v: f32, half: f32) -> bool {
        let ok = v - half > self.free.0 && v + half < self.free.1 && self.taken.iter().all(|t| v + half < t.0 || v - half > t.1);
        if ok {
            self.taken.push((v - half, v + half));
        }
        ok
    }
    // `off` metres from the kerb; and the way to the road
    fn at(&self, v: f32, off: f32) -> (Vec2, Vec2) {
        (place(self.s, self.x * (self.s.half + off), v), right(along(self.s, v).1) * -self.x)
    }
}
// how far along a street a place is, and on which side
fn beside(s: &Street, p: Vec2) -> (f32, f32) {
    let (mut best, mut at) = ((f32::MAX, 0.0, 1.0), 0.0);
    for w in s.line.windows(2) {
        let (a, b) = (v2(w[0]), v2(w[1]));
        let l = a.distance(b).max(1e-4);
        let d = (b - a) / l;
        let t = (p - a).dot(d).clamp(0.0, l);
        let gap = p.distance(a + d * t);
        if gap < best.0 {
            best = (gap, at + t, right(d).dot(p - a).signum());
        }
        at += l;
    }
    (best.1, best.2)
}
// shops: whose doors are not all in the middle of a house
pub fn stands(c: &City, p: &Plan, shops: &[Front], level: &Level) -> Stands {
    let mut o = Stands::default();
    // where the doors are, and whether goods go in and out there
    let mut doors: Vec<Vec<(f32, f32, bool)>> = vec![vec![]; c.streets.len()];
    for l in &c.lots {
        let (v, x) = beside(&c.streets[l.street as usize], v2(l.front()));
        doors[l.street as usize].push((v, x, matches!(l.build, Build::Shop | Build::Mixed | Build::Market | Build::Works | Build::Storage | Build::Hotel)));
    }
    for f in shops {
        let l = &c.lots[f.lot as usize];
        let door = v2(l.at) + Vec2::from_angle(l.way).rotate(Vec2::new(f.holes[f.door()].0, l.half.1));
        let (v, x) = beside(&c.streets[l.street as usize], door);
        o.doors.push(door);
        doors[l.street as usize].push((v, x, true));
    }
    for (k, s) in c.streets.iter().enumerate() {
        match s.class {
            Class::Motorway => motorway(&mut o, s, &p.laid[k], level),
            Class::Footway => {
                let n = ((p.laid[k].to - p.laid[k].from) / 28.0) as usize;
                let Some((kind, _, light)) = lit_by(s.class, c.year, s.name) else { continue };
                for i in 0..n {
                    let v = p.laid[k].from + (i as f32 + 0.5) * (p.laid[k].to - p.laid[k].from) / n as f32;
                    let q = place(s, s.half + 0.4, v);
                    o.lamp(kind, q, level.at(q) + UP - 0.02, -right(along(s, v).1), light);
                }
            }
            _ => street(&mut o, c, k, &p.laid[k], &doors[k], level),
        }
    }
    rails(&mut o, c, p, level);
    signals(&mut o, c, p, level);
    names(&mut o, c, p, level);
    for (k, a) in c.areas.iter().enumerate() {
        area(&mut o, a, k as u32, level, c.year);
    }
    for l in &c.lots {
        yard(&mut o, l, level, c.year);
    }
    p.blocks.iter().enumerate().for_each(|(k, b)| behind(&mut o, c, b, k as u32, level));
    o
}
fn motorway(o: &mut Stands, s: &Street, l: &Laid, level: &Level) {
    let n = ((l.to - l.from) / 38.0).max(1.0) as usize;
    for i in 0..n {
        let v = l.from + (i as f32 + 0.5) * (l.to - l.from) / n as f32;
        for x in [-1.0f32, 1.0] {
            let q = place(s, x * (s.half + 0.8), v);
            o.lamp(Kind::LampTall, q, level.at(q) + UP - 0.05, right(along(s, v).1) * -x, NEW);
        }
    }
}
fn street(o: &mut Stands, c: &City, k: usize, l: &Laid, doors: &[(f32, f32, bool)], level: &Level) {
    let (s, year) = (&c.streets[k], c.year);
    let key = hash(k as u32 ^ 0x57ee7);
    let mut d = Dice(key);
    let (wide, avenue) = (s.pave, s.class == Class::Avenue);
    let light = lit_by(s.class, year, s.name);
    let end = |e: usize| if l.zebra[e] > 0.0 { l.stop(e) } else if e == 0 { l.from + 1.0 } else { l.to - 1.0 };
    let (a, b) = (end(0), end(1));
    let run = b - a;
    // (one sort of tree in the whole street; not every street has any)
    let name = hash(s.name ^ 0x7e33);
    let tree = [Kind::Tree0, Kind::Tree1, Kind::Tree0, Kind::Tree2][name as usize % 4];
    // (what a street has all along it, it gets at once: this number of its own says in which year)
    let one = (name >> 8 & 1023) as f32 / 1024.0;
    let here = |id: &str| one < share(id, year);
    let trees = wide > 2.7 && if avenue { here("street_tree") } else { one < share("street_tree", year - 30) && name % 5 < 3 };
    for x in [1.0f32, -1.0] {
        let mut side = Side { s, x, free: (a + 1.0, b - 1.0), taken: doors.iter().filter(|q| q.1 == x).map(|q| (q.0 - 1.3, q.0 + 1.3)).collect() };
        let up = |off: f32| if off < 0.4 { STEP } else { STEP + 0.012 + (UP - STEP - 0.012) * ((off - 1.35) / (wide - 1.35).max(0.1)).clamp(0.0, 1.0) };
        let put = |o: &mut Stands, side: &mut Side, kind: Kind, v: f32, off: f32, half: f32, turn: f32, size: f32, col: u32, own: u32| -> bool {
            let ok = side.take(v, half);
            if ok {
                let (q, to) = side.at(v, off);
                o.put(kind, q, level.at(q) + up(off), facing(to) + turn, size, col, own, 0);
            }
            ok
        };
        // ---- light first: on both sides of a wide street, else by turns
        let n = light.map_or(0.0, |l| (run / l.1).round().max(1.0));
        let mut lit = vec![];
        for i in 0..n as usize {
            let Some((kind, _, light)) = light else { break };
            if (!avenue || kind == Kind::LampOil) && (i % 2 == 0) != (x > 0.0) {
                continue;
            }
            let v = a + (i as f32 + 0.5) * run / n;
            let v = [0.0, 1.6, -1.6, 3.0].iter().map(|m| v + m).find(|v| side.take(*v, 0.35)).unwrap_or(v);
            let (q, to) = side.at(v, 0.5);
            o.lamp(kind, q, level.at(q) + STEP + 0.01, to, light);
            lit.push(v);
        }
        // ---- what a street needs that lives with horses and carries its water home
        if here("hitching_post") {
            let goods = share("goods_at_the_door", year);
            for q in doors.iter().filter(|q| q.1 == x && q.2) {
                let (one, e) = (d.next(), if d.next() < 0.5 { -1.0 } else { 1.0 });
                if one < 0.62 * goods && wide > 1.9 {
                    put(o, &mut side, if one < 0.30 * goods { Kind::Barrels } else { Kind::Crates }, q.0 + e * 2.7, wide - 0.42, 1.3, 0.0, d.of(0.9, 1.06), 0, (d.next() * 65535.0) as u32);
                }
                if d.next() < 0.45 {
                    put(o, &mut side, Kind::Hitch, q.0 - e * 2.0, 0.42, 0.2, 0.0, 1.0, 0, 0);
                }
            }
            if run > 40.0 && wide > 1.9 && x > 0.0 && name % 3 == k as u32 % 3 {
                let v = a + run * d.of(0.3, 0.7);
                if d.next() < share("horse_trough", year) {
                    put(o, &mut side, Kind::Trough, v, 0.60, 1.2, 0.0, 1.0, 0, 0);
                }
                if d.next() < share("street_pump", year) {
                    put(o, &mut side, Kind::Pump, v + 4.0, 0.95, 0.7, 0.0, 1.0, 0, 0);
                }
            }
        }
        if avenue && run > 60.0 && wide > 3.0 && d.next() < 0.55 * share("bus_shelter", year) {
            let v = if x > 0.0 { a + run * d.of(0.22, 0.34) } else { b - run * d.of(0.22, 0.34) };
            let own = (d.next() * 64.0) as u32;
            if put(o, &mut side, Kind::Shelter, v, 1.55, 2.4, 0.0, 1.0, 0, own) {
                o.all.last_mut().unwrap().1.more = c.names.len() as u32 + own % ADS.len() as u32;
                put(o, &mut side, Kind::Bin, v + 2.85, 0.75, 0.3, 0.0, 1.0, 0, 0);
            }
        }
        // ---- trees between the lamps
        if trees {
            let step = if avenue { 9.0 } else { 10.5 };
            for i in 0..(run / step) as usize {
                let v = a + (i as f32 + 0.5) * step + d.of(-0.4, 0.4);
                let size = d.of(0.80, 1.06) * if wide < 3.5 { 0.86 } else { 1.0 };
                let (r, own) = (d.next(), (d.next() * 65535.0) as u32);
                if d.next() < 0.92 && put(o, &mut side, tree, v, 0.95, 0.8, r * 6.28, size, colour([r, 0.0, 0.0]), own) && here("tree_grate") {
                    let (q, to) = side.at(v, 0.95);
                    o.put(Kind::Grate, q, level.at(q) + up(0.95) - 0.002, facing(to), 1.0, 0, 0, 0);
                }
            }
        }
        // ---- the small things
        for v in lit.iter().step_by(2).filter(|_| here("litter_bin")) {
            put(o, &mut side, Kind::Bin, v + 1.1, 0.6, 0.3, 0.0, 1.0, 0, 0);
        }
        if wide > 3.4 && here("street_bench") {
            for _ in 0..(run / 38.0) as usize {
                let v = d.of(a, b);
                let round = if d.next() < 0.5 { 0.0 } else { std::f32::consts::PI };
                put(o, &mut side, Kind::Bench, v, 1.0, 1.0, round, 1.0, 0, 0);
            }
            if d.next() < 0.55 * share("bicycle_stand", year) {
                let v = d.of(a, b);
                put(o, &mut side, Kind::Bikes, v, 1.05, 1.1, 0.0, 1.0, 0, 0);
            }
        }
        if strip(s) > 0.0 && here("parking_meter") {
            for i in 0..(run / 42.0) as usize {
                put(o, &mut side, Kind::Meter, a + (i as f32 + d.of(0.3, 0.7)) * 42.0, 0.5, 0.25, std::f32::consts::PI, 1.0, 0, 0);
            }
        }
        if d.next() < 0.45 * share("hydrant", year) {
            let v = d.of(a, b);
            put(o, &mut side, Kind::Hydrant, v, 0.5, 0.3, 0.0, 1.0, 0, 0);
        }
        if d.next() < 0.4 * share("cabinet", year) && wide > 2.4 {
            let v = d.of(a, b);
            put(o, &mut side, Kind::Cabinet, v, wide - 0.28, 0.8, 0.0, 1.0, 0, 0);
        }
        if s.class == Class::Lane && x > 0.0 && here("bollard") {
            for i in 0..(run / 3.2) as usize {
                put(o, &mut side, Kind::Bollard, a + (i as f32 + 0.5) * 3.2, 0.3, 0.15, 0.0, 1.0, 0, 0);
            }
        }
    }
}
// where the ground of the city ends over water: bridges, quays, gardens at the river. (Nobody gets out of a river between two quays)
fn rails(o: &mut Stands, c: &City, p: &Plan, level: &Level) {
    let mut runs: Vec<Vec<Vec2>> = vec![];
    for w in &p.walls {
        match runs.last_mut() {
            Some(r) if r[r.len() - 1].distance(w.a) < 0.05 => r.push(w.b),
            _ => runs.push(vec![w.a, w.b]),
        }
    }
    for r in runs {
        let long: f32 = r.windows(2).map(|w| w[0].distance(w[1])).sum();
        let at = |mut v: f32| r.windows(2).find_map(|w| { let l = w[0].distance(w[1]); if v <= l { Some(w[0].lerp(w[1], v / l.max(1e-4))) } else { v -= l; None } }).unwrap_or(r[r.len() - 1]);
        let n = (long * 0.5).ceil(); // (one over the other rather than a gap)
        for i in 0..n as usize {
            let (a, b) = (at(i as f32 * long / n), at((i + 1) as f32 * long / n));
            let (mid, side) = ((a + b) * 0.5, right((b - a).normalize_or(Vec2::X)));
            let out = if p.cover.has(mid + side * 0.6) { -side } else { side };
            let q = mid - out * 0.16;
            // (a house at the water is a wall itself)
            if !c.lots.iter().any(|l| (Vec2::from_angle(-l.way).rotate(q - v2(l.at)).abs() - v2(l.half)).max_element() < 0.1) {
                o.put(Kind::Rail, q, level.at(q) + UP - 0.02, facing(-out), 1.0, 0, 0, 0);
            }
        }
    }
}
fn signals(o: &mut Stands, c: &City, p: &Plan, level: &Level) {
    for g in &p.signals {
        let (s, l) = (&c.streets[g.street as usize], &p.laid[g.street as usize]);
        // whoever comes to the crossing keeps to the right
        let x = if g.end == 0 { -1.0 } else { 1.0 };
        let v = l.stop(g.end as usize) - 0.6 * x;
        let (_, d, _) = along(s, v);
        let comes = s.lanes[if g.end == 0 { 1 } else { 0 }];
        let own = (hash(g.node) & 63) | g.phase << 8;
        let up = STEP + 0.01;
        if comes > 0 {
            let q = clear(o, c, |t| place(s, x * (s.half + 0.45), v - x * t));
            o.put(if comes > 1 { Kind::SignalArm } else { Kind::SignalPost }, q, level.at(q) + up, facing(d * -x), 1.0, 0, own, 0);
        }
        if l.zebra[g.end as usize] > 0.0 {
            let q = clear(o, c, |t| place(s, -x * (s.half + 0.45), v - x * t));
            o.put(Kind::WalkPost, q, level.at(q) + up, facing(right(d) * x), 1.0, 0, own, 0);
        }
    }
}
// the name of a street on a corner of each of its crossings
fn names(o: &mut Stands, c: &City, p: &Plan, level: &Level) {
    let mut at: Vec<Vec<(u32, usize, usize)>> = vec![vec![]; c.nodes.len()];
    // (before, the baker on the corner was what one went by)
    for (k, s) in c.streets.iter().enumerate().filter(|s| c.year >= crate::times::find("street_name").unwrap().from && !matches!(s.1.class, Class::Footway | Class::Motorway) && s.1.pave > 1.2 && p.laid[s.0].to > p.laid[s.0].from + 0.1) {
        at[s.from as usize].push((s.name, k, 0));
        at[s.to as usize].push((s.name, k, 1));
    }
    for l in at.iter().filter(|l| l.iter().any(|a| a.0 != l[0].0)) {
        let mut done = vec![];
        for (name, k, end) in l {
            if done.contains(name) || *name == worldsim::city::NONE {
                continue;
            }
            done.push(*name);
            let s = &c.streets[*k];
            let v = if *end == 0 { p.laid[*k].from + 0.25 } else { p.laid[*k].to - 0.25 };
            let x = if *end == 0 { 1.0 } else { -1.0 };
            let q = clear(o, c, |t| place(s, x * (s.half + s.pave - 0.35), v + x * t));
            o.put(Kind::NamePost, q, level.at(q) + UP - 0.01, facing(right(along(s, v).1)), 1.0, 0, 0, *name);
        }
    }
    // a crossing is lit from two of its corners
    for (n, l) in at.iter().enumerate().filter(|l| l.1.len() > 2) {
        let way = |a: &(u32, usize, usize)| { let s = &c.streets[a.1]; if a.2 == 0 { v2(s.line[1]) - v2(s.line[0]) } else { v2(s.line[s.line.len() - 2]) - v2(s.line[s.line.len() - 1]) }.normalize_or(Vec2::X) };
        let first = way(&l[0]);
        let other = l[1..].iter().min_by(|a, b| way(a).dot(first).total_cmp(&way(b).dot(first))).unwrap();
        for (_, k, end) in [&l[0], other] {
            let (s, x) = (&c.streets[*k], if *end == 0 { 1.0 } else { -1.0 });
            let q = clear(o, c, |t| place(s, x * (s.half + 0.55), if *end == 0 { p.laid[*k].from + 0.2 + t } else { p.laid[*k].to - 0.2 - t }));
            let Some((kind, _, light)) = lit_by(s.class, c.year, s.name) else { continue };
            o.lamp(if kind == Kind::LampLow { Kind::LampTall } else { kind }, q, level.at(q) + STEP + 0.01, (v2(c.nodes[n].at) - q).normalize_or(Vec2::X), light);
        }
    }
}
fn area(o: &mut Stands, a: &worldsim::city::Area, k: u32, level: &Level, year: u16) {
    if a.edge.len() < 3 {
        return;
    }
    let light = lit_by(Class::Street, year, k);
    let (mid, way, half) = frame(a);
    let key = hash(k ^ 0xa3ea);
    let mut d = Dice(key ^ 0x77);
    let share = (key & 1023) as f32 / 1023.0;
    let back = |q: Vec2| mid + way * q.x + right(way) * q.y;
    let ok = |q: Vec2, r: f32| [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|n| inside(&a.edge, back(q + *n * r)));
    let up = |p: Vec2| level.at(p) + UP;
    let turn = |t: Vec2| facing(way * t.x + right(way) * t.y);
    match a.ground {
        Ground::Park => {
            // trees in clumps and alone, with open lawn between
            let step = 7.5;
            let n = (half / step).ceil();
            for j in -(n.y as i32)..=n.y as i32 {
                for i in -(n.x as i32)..=n.x as i32 {
                    let q = Vec2::new(i as f32 + d.of(-0.36, 0.36), j as f32 + d.of(-0.36, 0.36)) * step;
                    let edge = ((half - q.abs()).min_element() / 14.0).min(1.0);
                    let thick = 0.5 + 0.5 * ((q.x * 0.07 + share * 9.0).sin() * (q.y * 0.08 + share * 4.0).cos());
                    let (one, r, own) = (d.next(), d.next(), (d.next() * 65535.0) as u32);
                    if one > 0.12 + 0.62 * thick * thick + 0.5 * (1.0 - edge) || walk(q, half, share) < 1.3 || !ok(q, 2.0) {
                        continue;
                    }
                    let p = back(q);
                    let kind = crate::kit::TREES[(d.next() * 3.999) as usize];
                    o.put(kind, p, up(p) - 0.03, r * 6.28, d.of(0.75, 1.25), colour([r, 0.0, 0.0]), own, 0);
                }
            }
            // along the walk that goes round: lamps, and benches that look inwards
            let r = half.min_element() * 0.45;
            let inner = half - 5.0 - r;
            let round = |t: f32| { let (s, c) = (t * std::f32::consts::TAU).sin_cos(); (Vec2::new(c.signum() * inner.x, s.signum() * inner.y) + Vec2::new(c, s) * r, Vec2::new(c, s)) };
            let long = (half.x + half.y) * 3.4;
            let n = (long / 26.0) as usize;
            for i in 0..n {
                let (q, out) = round((i as f32 + 0.3) / n as f32);
                if ok(q + out * 2.0, 0.6) && walk(q + out * 2.1, half, share) > 0.2 {
                    let p = back(q + out * 2.1);
                    light.iter().for_each(|l| o.lamp(l.0, p, up(p), way * -out.x + right(way) * -out.y, l.2));
                }
                let (q, out) = round((i as f32 + 0.8) / n as f32);
                if ok(q + out * 2.0, 0.6) && walk(q + out * 2.0, half, share) > 0.2 {
                    let p = back(q + out * 2.0);
                    o.put(Kind::Bench, p, up(p), turn(-out), 1.0, 0, 0, 0);
                    if i % 2 == 0 && share < crate::times::share("litter_bin", year) {
                        let p = back(q + out * 2.0 + Vec2::new(-out.y, out.x) * 1.7);
                        o.put(Kind::Bin, p, up(p), 0.0, 1.0, 0, 0, 0);
                    }
                }
            }
        }
        Ground::Square => {
            // the market stands here: a pump in its middle as long as people need one
            if share < crate::times::share("street_pump", year) && ok(Vec2::ZERO, 2.0) {
                let p = back(Vec2::new(0.0, 1.5));
                o.put(Kind::Pump, p, up(p), turn(Vec2::Y), 1.15, 0, 0, 0);
                let p = back(Vec2::new(0.0, -2.0));
                o.put(Kind::Trough, p, up(p), turn(Vec2::Y), 1.1, 0, 0, 0);
            }
            if year < 1850 {
                return;
            }
            let step = 8.0;
            let n = ((half - 3.2) * 2.0 / step).floor().max(Vec2::ONE);
            for (e, count) in [(0, n.x as i32), (1, n.y as i32)] {
                for i in 0..=count {
                    for s in [-1.0f32, 1.0] {
                        let t = (i as f32 / count as f32 * 2.0 - 1.0) * (half[e] - 3.2);
                        let q = if e == 0 { Vec2::new(t, s * (half.y - 3.2)) } else { Vec2::new(s * (half.x - 3.2), t) };
                        // (the way in stays open, and each corner is counted once)
                        if t.abs() < 4.5 || e == 1 && (i == 0 || i == count) || !ok(q, 1.0) {
                            continue;
                        }
                        let (p, r) = (back(q), d.next());
                        o.put(Kind::Tree0, p, up(p), r * 6.28, d.of(0.75, 0.95), colour([r, 0.0, 0.0]), (d.next() * 65535.0) as u32, 0);
                        if share < crate::times::share("tree_grate", year) {
                            o.put(Kind::Grate, p, up(p), facing(way), 1.0, 0, 0, 0);
                        }
                    }
                }
            }
            for i in 0..8 {
                let out = Vec2::from_angle((i as f32 + 0.5) * std::f32::consts::FRAC_PI_4);
                if half.min_element() > 13.0 {
                    let p = back(out * 7.4);
                    o.put(Kind::Bench, p, up(p), turn(out), 1.0, 0, 0, 0);
                }
                if i % 2 == 0 && half.min_element() > 11.0 {
                    let q = out * 10.4;
                    let p = back(q);
                    light.iter().for_each(|l| o.lamp(l.0, p, up(p), way * -out.x + right(way) * -out.y, l.2));
                }
            }
        }
        Ground::Sport => {
            for s in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0)].into_iter().filter(|_| share < crate::times::share("floodlight", year)) {
                let q = s * (half * 0.9);
                if ok(q, 0.5) {
                    let p = back(q);
                    let to = (-s).normalize();
                    o.lamp(Kind::LampTall, p, up(p), way * to.x + right(way) * to.y, NEW);
                }
            }
        }
        Ground::Empty => {
            for _ in 0..(half.x * half.y / 180.0) as usize {
                let q = half * Vec2::new(d.of(-1.0, 1.0), d.of(-1.0, 1.0));
                if ok(q, 1.5) {
                    let (p, r) = (back(q), d.next());
                    o.put(Kind::Tree2, p, up(p) - 0.05, r * 6.28, d.of(0.35, 0.8), colour([r, 0.0, 0.0]), (d.next() * 65535.0) as u32, 0);
                }
            }
        }
        Ground::Water | Ground::Rail => {}
    }
}
// inside a block: fruit trees between the beds, washing, a pump for all houses round it; nothing where a house or a park is
fn behind(o: &mut Stands, c: &City, edge: &[Vec2], k: u32, level: &Level) {
    let (lo, hi) = edge.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let round: Vec<(f32, f32)> = edge.iter().map(|p| (*p).into()).collect();
    let near = |p: (f32, f32), by: f32| p.0 > lo.x - by && p.1 > lo.y - by && p.0 < hi.x + by && p.1 < hi.y + by;
    let lots: Vec<&worldsim::city::Lot> = c.lots.iter().filter(|l| near(l.at, 40.0)).collect();
    let areas: Vec<&worldsim::city::Area> = c.areas.iter().filter(|a| a.edge.iter().any(|p| near(*p, 1.0))).collect();
    let mut d = Dice(hash(k ^ 0xb10c));
    let free = |p: Vec2, by: f32| {
        [Vec2::ZERO, Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().all(|n| inside(&round, p + *n * by)) && !areas.iter().any(|a| inside(&a.edge, p))
            && lots.iter().all(|l| { let q = Vec2::from_angle(-l.way).rotate(p - v2(l.at)).abs() - v2(l.yard); q.max_element() > by })
    };
    // (`here`: this yard has that)
    let own_one = (hash(k ^ 0x9d13) >> 8) as f32 / 16777216.0;
    let here = |id: &str| own_one < share(id, c.year);
    let mut pump = !here("street_pump");
    let n = ((hi - lo) / 6.5).ceil();
    for i in 0..(n.x * n.y) as usize {
        let p = lo + (Vec2::new((i % n.x as usize) as f32, (i / n.x as usize) as f32) + Vec2::new(d.of(0.2, 0.8), d.of(0.2, 0.8))) * 6.5;
        let (one, r, own) = (d.next(), d.next(), (d.next() * 65535.0) as u32);
        if one > 0.42 || !free(p, 2.6) {
            continue;
        }
        let y = level.at(p) + UP - 0.07;
        let leafy = colour([r, 0.0, 0.0]);
        if !pump && one < 0.2 {
            pump = true;
            o.put(Kind::Pump, p, y, r * 6.28, 1.0, 0, own, 0);
        } else if one < 0.09 * share("washing_line", c.year) {
            o.put(Kind::Line, p, y, r * 6.28, 1.0, 0, own, 0);
        } else if here("rain_barrel") && one < 0.14 {
            o.put(if r < 0.5 { Kind::Barrels } else { Kind::Crates }, p, y, r * 12.0, 1.0, 0, own, 0);
        } else if one < 0.14 + 0.10 * share("shed", c.year) && free(p, 5.0) && lots.iter().any(|l| v2(l.at).distance(p) < 17.0 && v2(l.yard).min_element() < 12.0) {
            // a shed, square to the nearest house
            let way = lots.iter().min_by(|a, b| v2(a.at).distance(p).total_cmp(&v2(b.at).distance(p))).map_or(0.0, |l| l.way);
            o.put(Kind::Shed, p, y - 0.4, (r * 3.99).floor() * std::f32::consts::FRAC_PI_2 - way, 1.0, 0, own, 0);
        } else {
            let old = c.year < 1940;
            o.put(if old { Kind::Tree2 } else { crate::kit::TREES[(r * 3.0) as usize] }, p, y, r * 6.28, if old { 0.42 + 0.3 * d.next() } else { 0.6 + 0.4 * d.next() }, leafy, own, 0);
        }
    }
}
// the ground of a building: trees on a lawn
fn yard(o: &mut Stands, l: &worldsim::city::Lot, level: &Level, year: u16) {
    let t = streets::told_yard(l, year);
    let (s, c) = l.way.sin_cos();
    let back = |q: Vec2| v2(l.at) + Vec2::new(c * q.x - s * q.y, s * q.x + c * q.y);
    let (yard, build) = (v2(l.yard), v2(l.half));
    let mut d = Dice(l.key ^ 0x9a2d);
    let share = (l.key & 1023) as f32 / 1023.0;
    let garden = t.c[0] == streets::G_GARDEN;
    if garden || t.c[0] == streets::G_LAWN {
        let mut have: Vec<Vec2> = vec![];
        for _ in 0..((yard.x * yard.y - build.x * build.y) / 28.0).clamp(0.0, 40.0) as usize {
            let q = yard * Vec2::new(d.of(-1.0, 1.0), d.of(-1.0, 1.0));
            let out = (q.abs() - build).max_element();
            let way = q.y > build.y && (q.x - (share - 0.5) * 0.6).abs() < 2.4;
            let drive = garden && q.x * if share > 0.5 { -1.0 } else { 1.0 } > build.x && q.y > -build.y;
            let small = out < 4.0;
            if out < 2.2 || (yard - q.abs()).min_element() < if small { 1.2 } else { 2.0 } || way || drive || have.iter().any(|h| h.distance(q) < 4.0) {
                continue;
            }
            have.push(q);
            let (p, r) = (back(q), d.next());
            let kind = if small { Kind::Tree2 } else { crate::kit::TREES[(d.next() * 3.0) as usize] };
            o.put(kind, p, level.at(p) + UP - 0.03, r * 6.28, if small { d.of(0.42, 0.66) } else { d.of(0.65, 1.0) }, colour([r, 0.0, 0.0]), (d.next() * 65535.0) as u32, 0);
        }
    }
    // behind a house of old days hangs the washing
    let deep = yard.y - build.y;
    if matches!(t.c[0], streets::G_EARTH | streets::G_SETTS) && matches!(l.build, Build::Terrace | Build::Mixed) && deep > 2.2 && yard.x > 2.6 && d.next() < 0.4 * crate::times::share("washing_line", year) {
        let p = back(Vec2::new(0.0, -build.y - deep * 0.55));
        o.put(Kind::Line, p, level.at(p) + UP, facing(Vec2::new(-s, c)), (yard.x / 2.3).min(1.0), 0, (d.next() * 65535.0) as u32, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // nothing stands on the roadway, no two things in one another, and every crossing with lights has them
    // an area without a shape has nothing on it, and does not end the game
    #[test]
    fn nothing_stands_nowhere() {
        use worldsim::city::{Area, Ground, NONE};
        let mut c = City::sample();
        let count = |c: &City| stands(c, &streets::plan(c, &Level::flat()), &[], &Level::flat()).all.len();
        let was = count(&c);
        c.areas.extend([Ground::Empty, Ground::Park, Ground::Square].map(|ground| Area { ground, name: NONE, edge: vec![] }));
        assert_eq!(count(&c), was);
    }
    #[test]
    fn things_stand_where_they_may() {
        let c = City::sample();
        let level = Level::flat();
        let p = streets::plan(&c, &level);
        let o = stands(&c, &p, &[], &level);
        let count = |k: Kind| o.all.iter().filter(|a| a.0 == k).count();
        println!("{} things, {} lamps: {:?}", o.all.len(), o.lamps.len(), Kind::ALL.iter().map(|k| (*k, count(*k))).collect::<Vec<_>>());
        for (k, t) in &o.all {
            let q = Vec2::new(t.at[0], t.at[2]);
            for (n, s) in c.streets.iter().enumerate() {
                let l = &p.laid[n];
                for i in 0..60 {
                    let (m, d, _) = along(s, l.from + (l.to - l.from) * i as f32 / 59.0);
                    let e = q - m;
                    assert!(e.dot(d).abs() > 1.0 || e.dot(right(d)).abs() > s.half + 0.15, "{k:?} stands on street {n} at {q:?}");
                }
            }
        }
        let solid: Vec<_> = o.all.iter().filter(|a| a.0 != Kind::Grate).collect();
        for (i, a) in solid.iter().enumerate() {
            for b in &solid[i + 1..] {
                let gap = Vec2::new(a.1.at[0] - b.1.at[0], a.1.at[2] - b.1.at[2]).length();
                assert!(gap > crate::kit::footprint(a.0).min_element() + crate::kit::footprint(b.0).min_element(), "{:?} and {:?} stand in one another at {:?}", a.0, b.0, a.1.at);
            }
        }
        assert_eq!(count(Kind::SignalArm) + count(Kind::SignalPost), p.signals.len());
        assert!(count(Kind::NamePost) > 20);
    }
    // what a street has follows from its year: nothing stands there before its time, and none is without what its time had
    #[test]
    fn streets_have_what_their_year_has() {
        use crate::streets::{paving, Paving};
        for year in [1727, 1780, 1800, 1840, 1890, 1912, 1935, 1960, 2026] {
            let c = crate::plans::town_of(year);
            let level = Level::flat();
            let p = streets::plan(&c, &level);
            let o = stands(&c, &p, &[], &level);
            let mut n = std::collections::BTreeMap::new();
            o.all.iter().for_each(|t| *n.entry(t.0).or_insert(0) += 1);
            let mut paved = std::collections::BTreeMap::new();
            c.streets.iter().for_each(|s| *paved.entry(paving(s, year)).or_insert(0) += 1);
            println!("{year}: {paved:?}, {} lamps, {n:?}", o.lamps.len());
            for k in n.keys() {
                let t = crate::times::find(crate::kit::called(*k)).unwrap_or_else(|| panic!("{k:?} has no years in times.rs"));
                assert!(t.share(year) > 0.0, "{k:?} stands in the streets of {year}");
            }
            assert!((year < 1950) == p.laid.iter().all(|l| l.zebra == [0.0; 2]) && (year < 1890 || !paved.contains_key(&Paving::Earth)) && (year > 1890 || !paved.contains_key(&Paving::Asphalt)));
            assert!((year < 1790 || o.lamps.len() > 4) && (year > 1800 || paved.contains_key(&Paving::Earth)) && (year >= 1905 || n.contains_key(&Kind::Pump)));
            // and whoever drives comes through: nothing stands on the roadway
            for (k, t) in &o.all {
                let q = Vec2::new(t.at[0], t.at[2]);
                for (n, s) in c.streets.iter().enumerate() {
                    let l = &p.laid[n];
                    for i in 0..30 {
                        let (m, d, _) = along(s, l.from + (l.to - l.from) * i as f32 / 29.0);
                        let e = q - m;
                        assert!(e.dot(d).abs() > 1.0 || e.dot(right(d)).abs() > s.half + 0.15, "{year}: {k:?} stands on street {n} at {q:?}");
                    }
                }
            }
        }
    }
}
