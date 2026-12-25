// The vehicles of the city as they are in this picture. Everybody who asks what is in the way asks here (feet, cameras, other vehicles), and cardraw.rs
// draws what is in this list. Nothing in here decides anything:
//   `all` are the ones somebody plays with: driven by a player, or left by one where no vehicle of the town would stand;
//   `moving` is everything else, driving and standing, as traffic.rs tells it anew in every picture (`says`). The number of a vehicle is its number there.
use crate::cars::{Hit, Make, Shown};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Mutex;

const CELL: f32 = 16.0;
#[derive(Default)]
pub struct Fleet {
    pub all: Vec<Shown>,
    place: HashMap<u32, usize>,         // of a vehicle in `all`
    cells: HashMap<(i32, i32), Vec<u32>>, // which stand in a square
    pub moving: Vec<Shown>,             // of the traffic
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
    // another city, another year: nobody is on the streets until the traffic says so
    pub fn empty(&mut self) {
        *self = Fleet::default();
    }
    // What the traffic says is on the streets now. It knows places as on a map; `floor` says how high the ground lies there. What a player has is not the
    // traffic's to move, and each number is there once.
    pub fn says(&mut self, l: impl IntoIterator<Item = Shown>, floor: &dyn Fn(Vec2) -> Option<f32>) {
        self.moving.clear();
        for mut s in l {
            if !self.place.contains_key(&s.id) {
                lie(&mut s, floor);
                self.moving.push(s);
            }
        }
    }
    // it is there from now on (or a little farther on than before)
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
// onto the ground, and as steep as it
pub fn lie(s: &mut Shown, floor: &dyn Fn(Vec2) -> Option<f32>) {
    let at = Vec2::new(s.at.x, s.at.z);
    let ahead = s.way();
    let size = s.make.sort().size;
    let left = Vec2::new(ahead.y, -ahead.x);
    let (l, w) = (size.z * 0.3, size.x * 0.4);
    let Some(mid) = floor(at) else { return };
    let high = |p: Vec2| floor(p).unwrap_or(mid);
    let [f, b, x, y] = [at + ahead * l, at - ahead * l, at + left * w, at - left * w].map(high);
    let (nose, side) = (Vec3::new(ahead.x * 2.0 * l, f - b, ahead.y * 2.0 * l).normalize(), Vec3::new(left.x * 2.0 * w, x - y, left.y * 2.0 * w));
    let up = nose.cross(side).normalize();
    s.at.y = (f + b + x + y) * 0.25;
    s.turn = glam::Quat::from_mat3(&glam::Mat3::from_cols(up.cross(nose), up, nose));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars;
    #[test]
    fn it_is_there_as_the_traffic_says() {
        let s = |id: u32, x: f32| Shown::new(id, Make::Cart, 0, Vec3::new(x, 0.0, 5.0), cars::towards(Vec2::new(0.6, 0.8)));
        // a hill that rises one in ten to the east
        let hill = |p: Vec2| Some(p.x * 0.1);
        let mut f = Fleet::default();
        f.says([s(1, 10.0), s(2, 30.0)], &hill);
        assert_eq!(f.seen().count(), 2);
        let one = f.near(Vec2::new(10.0, 5.0), 3.0).next().unwrap();
        assert!((one.at.y - 1.0).abs() < 1e-3);
        let (up, nose) = (one.turn * Vec3::Y, one.turn * Vec3::Z);
        assert!((up - Vec3::new(-0.0995, 0.995, 0.0)).length() < 2e-3, "{up}");
        assert!((nose.x / nose.z - 0.75).abs() < 1e-3 && nose.y > 0.05, "{nose}");
        // the player takes the first: the traffic may go on about it, it is where he drives it
        f.put(s(1, 100.0));
        f.says([s(1, 10.0), s(2, 31.0)], &hill);
        assert_eq!(f.seen().map(|s| s.at.x).collect::<Vec<_>>(), [100.0, 31.0]);
        assert_eq!(f.near(Vec2::new(10.0, 5.0), 3.0).count(), 0);
        // given back
        f.take(1);
        f.says([s(1, 101.0), s(2, 32.0)], &hill);
        assert_eq!(f.seen().map(|s| s.at.x).collect::<Vec<_>>(), [101.0, 32.0]);
        f.empty();
        assert_eq!(f.seen().count(), 0);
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
