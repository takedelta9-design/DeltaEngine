// The vehicles of the city that is loaded: which stand beside the kerb and in the yards, which somebody drives. Everybody who asks what is in the way
// asks here (feet, cameras, other vehicles), and cardraw.rs draws what is in this list.
//   Those that stand there follow from the city and its year alone. Once one has been driven it is where it was left.
use crate::cars::{self, Hit, Make, Shown, Use};
use crate::stands::Dice;
use crate::streets::{self, along, right, Level, Plan};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Mutex;
use worldsim::city::{City, Lot};
use worldsim::grid::hash;

const CELL: f32 = 16.0;
#[derive(Default)]
pub struct Fleet {
    pub all: Vec<Shown>,
    place: HashMap<u32, usize>,         // of a vehicle in `all`
    cells: HashMap<(i32, i32), Vec<u32>>, // which stand in a square
    pub moving: Vec<Shown>,             // of the traffic, new in every picture
    pub hits: Vec<Hit>,                 // what was run into since somebody last took them out
}
static FLEET: Mutex<Option<Fleet>> = Mutex::new(None);
pub fn with<R>(f: impl FnOnce(&mut Fleet) -> R) -> R {
    f(FLEET.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
fn cell(p: Vec3) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)
}
impl Fleet {
    pub fn new(all: Vec<Shown>) -> Fleet {
        let mut o = Fleet::default();
        all.into_iter().for_each(|s| o.put(s));
        o
    }
    // it stands there from now on (or a little farther on than before)
    pub fn put(&mut self, s: Shown) {
        let to = cell(s.at);
        match self.place.get(&s.id) {
            Some(k) => {
                let from = cell(self.all[*k].at);
                self.all[*k] = s;
                if from != to {
                    self.cells.entry(from).or_default().retain(|i| *i != s.id);
                    self.cells.entry(to).or_default().push(s.id);
                }
            }
            None => {
                self.place.insert(s.id, self.all.len());
                self.all.push(s);
                self.cells.entry(to).or_default().push(s.id);
            }
        }
    }
    pub fn take(&mut self, id: u32) -> Option<Shown> {
        let k = self.place.remove(&id)?;
        let s = self.all.swap_remove(k);
        if let Some(m) = self.all.get(k) {
            self.place.insert(m.id, k);
        }
        self.cells.entry(cell(s.at)).or_default().retain(|i| *i != id);
        Some(s)
    }
    pub fn get(&self, id: u32) -> Option<&Shown> {
        self.place.get(&id).map(|k| &self.all[*k])
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Shown> {
        self.place.get(&id).map(|k| &mut self.all[*k])
    }
    // all whose middle is within r of a place
    pub fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = &Shown> {
        let (a, b) = (((p - r) / CELL).floor(), ((p + r) / CELL).floor());
        let cells = (a.x as i32..=b.x as i32).flat_map(move |i| (a.y as i32..=b.y as i32).map(move |j| (i, j)));
        cells.filter_map(|c| self.cells.get(&c)).flatten().map(|id| &self.all[self.place[id]]).chain(&self.moving).filter(move |s| Vec2::new(s.at.x, s.at.z).distance(p) <= r)
    }
    pub fn seen(&self) -> impl Iterator<Item = &Shown> {
        self.all.iter().chain(&self.moving)
    }
    // ---- for feet and cameras: as Town::out, top, hit of downtown.rs
    pub fn out(&self, p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
        let mut by = Vec2::ZERO;
        for b in self.near(p, 9.0).flat_map(boxes) {
            if b.high > y + step && b.low < y + tall {
                let q = p + by - b.at;
                let push = crate::towns::push_out(Vec2::new(q.dot(b.way), q.dot(b.way.perp())), b.half, r);
                by += b.way * push.x + b.way.perp() * push.y;
            }
        }
        by
    }
    pub fn top(&self, p: Vec2, most: f32) -> Option<f32> {
        self.near(p, 9.0).flat_map(boxes).filter(|b| { let q = p - b.at; q.dot(b.way).abs() <= b.half.x && q.dot(b.way.perp()).abs() <= b.half.y }).map(|b| b.high).filter(|h| *h <= most).max_by(f32::total_cmp)
    }
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> Option<f32> {
        let mut best = None;
        for b in self.near(Vec2::new(o.x, o.z), 9.0 + far.min(12.0)).flat_map(boxes) {
            let turn = |v: Vec2| Vec2::new(v.dot(b.way), v.dot(b.way.perp()));
            let (q, w) = (turn(Vec2::new(o.x, o.z) - b.at), turn(Vec2::new(d.x, d.z)));
            best = crate::towns::into_box(Vec3::new(q.x, o.y, q.y), Vec3::new(w.x, d.y, w.y), Vec3::new(-b.half.x, b.low, -b.half.y), Vec3::new(b.half.x, b.high, b.half.y), best.unwrap_or(far)).or(best);
        }
        best
    }
}
// What of a vehicle is in the way: the body up to the waist, the cabin on it. way: to its left
#[derive(Clone, Copy, Debug)]
pub struct Bulk {
    pub at: Vec2,
    pub way: Vec2,
    pub half: Vec2,
    pub low: f32,
    pub high: f32,
}
pub fn boxes(s: &Shown) -> impl Iterator<Item = Bulk> {
    let size = s.make.sort().size;
    let ahead = s.way();
    let way = Vec2::new(ahead.y, -ahead.x);
    let one = |z0: f32, z1: f32, half: f32, low: f32, high: f32| Bulk { at: Vec2::new(s.at.x, s.at.z) + ahead * ((z0 + z1) * 0.5), way, half: Vec2::new(half, (z1 - z0).abs() * 0.5), low: s.at.y + low, high: s.at.y + high };
    let (w, h, l) = (size.x * 0.5, size.y, size.z * 0.5);
    let two = match s.make {
        // the horses are lower and narrower than what they pull
        Make::Cart => [one(-2.3, -0.1, 0.80, 0.0, 1.40), one(-0.1, 2.3, 0.50, 0.0, 1.55)],
        Make::Wagon => [one(-3.9, 0.7, 0.95, 0.0, 1.70), one(0.9, 3.9, 0.80, 0.0, 1.55)],
        Make::Carriage => [one(-2.9, 0.4, 0.80, 0.0, 2.15), one(0.4, 2.9, 0.75, 0.0, 1.55)],
        Make::Cab => [one(-2.35, 0.0, 0.80, 0.0, 2.10), one(0.0, 2.35, 0.40, 0.0, 1.55)],
        Make::Handcart | Make::Bicycle => [one(-l, l, w * 0.8, 0.0, h * 0.8); 2],
        Make::Van | Make::Ambulance | Make::Bus | Make::OldVan => [one(-l, l, w, 0.0, h); 2],
        Make::Lorry => [one(-l, l * 0.42, w, 0.0, h), one(l * 0.42, l, w, 0.0, 2.55)],
        Make::OldLorry => [one(-l, l * 0.12, w, 0.0, 1.45), one(l * 0.12, l * 0.42, w * 0.85, 0.0, h)],
        Make::First | Make::Tourer => [one(-l, l, w, 0.0, 1.15), one(-l * 0.8, l * 0.15, w * 0.8, 0.0, 1.30)],
        Make::Early => [one(-l, l, w, 0.0, 1.10), one(-l * 0.86, l * 0.20, w * 0.84, 0.0, h)],
        _ => [one(-l, l, w, 0.0, h * 0.68), one(-l * 0.72, l * 0.28, w * 0.84, 0.0, h)],
    };
    let n = if matches!(s.make, Make::Handcart | Make::Bicycle | Make::Van | Make::Ambulance | Make::Bus | Make::OldVan) { 1 } else { 2 };
    two.into_iter().take(n)
}

// ---- what stands there of itself
// how many of the places at the kerb are taken in that year
fn full(year: i16) -> f32 {
    match year { ..1900 => 0.05, ..1920 => 0.07, ..1935 => 0.14, ..1950 => 0.22, ..1965 => 0.45, ..1985 => 0.70, _ => 0.80 }
}
pub fn parked(c: &City, p: &Plan, level: &Level) -> Vec<Shown> {
    let year = c.year as i16;
    let mut o: Vec<Shown> = vec![];
    let put = |o: &mut Vec<Shown>, d: &mut Dice, key: u32, what: Use, q: Vec2, y: f32, way: Vec2, room: Vec2| {
        let Some(k) = cars::some(year, what, hash(key ^ 0x3c7)) else { return };
        let size = k.make.sort().size;
        // (long ones find no place at the kerb)
        if size.z > room.y || size.x > room.x {
            return;
        }
        let turn = cars::towards(way) * glam::Quat::from_rotation_y(d.of(-0.018, 0.018));
        let mut s = Shown::new(key | 1, k.make, k.paint, Vec3::new(q.x, y, q.y), turn);
        s.worn = k.worn;
        s.steer = if d.next() < 0.2 && !k.make.drawn_by_horses() { d.of(-0.35, 0.35) } else { 0.0 };
        s.rolled = d.of(0.0, 3.0);
        o.push(s);
    };
    for (n, (s, l)) in c.streets.iter().zip(&p.laid).enumerate() {
        for x in [1.0f32, -1.0] {
            let mut d = Dice(hash(n as u32 * 2 + (x > 0.0) as u32) ^ 0x1ca5);
            if !s.parks {
                continue;
            }
            for i in 1..((l.to - l.from) / 5.9) as usize {
                let v = l.from + i as f32 * 5.9;
                let key = hash(hash((n * 2 + (x > 0.0) as usize) as u32 ^ 0x77) ^ i as u32);
                if v < l.stop(0) + 4.0 + 2.9 || v > l.stop(1) - 4.0 - 2.9 || d.next() > full(year) {
                    continue;
                }
                let (p, way, _) = along(s, v + d.of(-0.32, 0.32));
                let what = match d.next() { t if t < 0.06 => Use::Hire, t if t < if year < 1960 { 0.65 } else { 0.18 } => Use::Trade, _ => Use::Home };
                // the wheels stand a hand's breadth from the kerb
                let half = cars::some(year, what, hash(key ^ 0x3c7)).map_or(0.9, |k| k.make.sort().size.x * 0.5);
                let u = s.half - 0.16 - half - d.of(0.0, 0.16);
                let q = p + right(way) * (u * x);
                let crown = streets::crown(s.half) * (1.0 - (u / s.half) * (u / s.half));
                put(&mut o, &mut d, key, what, q, crown + level.at(q), way * x, Vec2::new(2.3, 5.8));
            }
        }
    }
    for l in &c.lots {
        yard(l, year, level, &mut |d, k, what, q, way| put(&mut o, d, k, what, q, level.at(q) + streets::UP, way, Vec2::new(2.2, 6.2)));
    }
    o
}
// the places that are painted on a yard (as stands.rs had it)
fn yard(l: &Lot, year: i16, _: &Level, put: &mut dyn FnMut(&mut Dice, u32, Use, Vec2, Vec2)) {
    let t = streets::told_yard(l);
    let (s, c) = l.way.sin_cos();
    let back = |q: Vec2| Vec2::new(l.at.0, l.at.1) + Vec2::new(c * q.x - s * q.y, s * q.x + c * q.y);
    let room = l.yard.1 - l.half.1;
    if t.c[0] != streets::G_TAR || room <= 5.5 {
        return;
    }
    let mut d = Dice(l.key ^ 0x51f1);
    let n = ((l.yard.0 - 1.4) / 2.6) as i32;
    for i in -n..=n {
        if d.next() < full(year) * 0.78 {
            let q = Vec2::new(i as f32 * 2.6 + d.of(-0.12, 0.12), l.half.1 + room - 2.75 + d.of(-0.25, 0.15));
            let way = Vec2::new(-s, c) * if d.next() < 0.75 { 1.0 } else { -1.0 };
            let what = if d.next() < if year < 1960 { 0.7 } else { 0.25 } { Use::Trade } else { Use::Home };
            put(&mut d, hash(l.key ^ (i + 64) as u32 * 7919), what, back(q), way);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn those_that_stand_there_have_room() {
        let p = |c: &City| { let l = Level::flat(); parked(c, &streets::plan(c, &l), &l) };
        let mut c = City::sample();
        for year in [1890u16, 1905, 1930, 1960, 1985, 2026] {
            c.year = year;
            let l = p(&c);
            let mut kinds: std::collections::BTreeMap<Make, usize> = Default::default();
            l.iter().for_each(|s| *kinds.entry(s.make).or_default() += 1);
            println!("{year}: {} stand there: {kinds:?}", l.len());
            let f = Fleet::new(l.clone());
            assert_eq!(f.all.len(), l.len(), "two with one number");
            for s in &l {
                for b in boxes(s) {
                    for o in f.near(b.at, 8.0).filter(|o| o.id != s.id) {
                        for a in boxes(o) {
                            let turn = |v: Vec2| Vec2::new(v.dot(b.way), v.dot(b.way.perp()));
                            assert!(crate::drive::overlap(turn(a.at - b.at), Vec2::X, b.half - 0.03, turn(a.way), a.half - 0.03).is_none(), "{:?} and {:?} stand in one another at {}", s.make, o.make, s.at);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn feet_go_round_them() {
        let s = Shown::new(5, Make::Saloon, 0, Vec3::new(10.0, 40.0, 5.0), cars::towards(Vec2::new(1.0, 0.0)));
        let mut f = Fleet::new(vec![s]);
        // beside the door, a step inside
        let by = f.out(Vec2::new(10.0, 5.8), 40.0, 0.3, 1.8, 0.4);
        assert!(by.y > 0.25 && by.x.abs() < 1e-3, "{by}");
        assert_eq!(f.top(Vec2::new(11.8, 5.0), 100.0).map(|h| h > 40.8 && h < 41.2), Some(true));
        let d = f.hit(Vec3::new(10.0, 40.6, 9.0), Vec3::NEG_Z, 20.0).unwrap();
        assert!((d - (4.0 - 0.915)).abs() < 0.02, "{d}");
        let mut t = f.take(5).unwrap();
        assert!(f.near(Vec2::new(10.0, 5.0), 9.0).next().is_none());
        t.at.x += 60.0;
        f.put(t);
        t.at.x += 60.0;
        f.put(t);
        assert_eq!(f.near(Vec2::new(130.0, 5.0), 9.0).count(), 1);
        assert_eq!(f.near(Vec2::new(70.0, 5.0), 9.0).count(), 0);
    }
}
