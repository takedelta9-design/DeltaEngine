// The vehicles of the city as they are in this picture. Everybody who asks what is in the way asks here (feet, cameras, other vehicles), and cardraw.rs
// draws what is in this list. Nothing in here decides anything:
//   `ours` are the few that somebody plays with: driven by a player, or left by one where no vehicle of the town would stand;
//   `moving` is what of the traffic is on its way, as traffic.rs tells it anew in every picture (`says`), `still` what is parked, by the hundred: told
//   again when one comes or goes (`rests`). The number of a vehicle is its number there.
use crate::cars::{Hit, Make, Shown};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Mutex;

const CELL: f32 = 16.0;
type Cell = (i32, i32);
#[derive(Default)]
pub struct Fleet {
    ours: Vec<Shown>,
    moving: Vec<Shown>,       // of the traffic
    cells: Vec<(Cell, u32)>,  // in which square each of `moving` stands, in the order of the squares
    lies: HashMap<u32, Lies>, // how it lay when the ground was last asked
    turn: u32,
    still: Vec<Shown>,        // what is parked
    rows: Vec<(Cell, u32)>,   // as `cells`, for those
    pub hits: Vec<Hit>,       // what was run into since somebody last took them out
}
static FLEET: Mutex<Option<Fleet>> = Mutex::new(None);
pub fn with<R>(f: impl FnOnce(&mut Fleet) -> R) -> R {
    f(FLEET.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
fn cell(p: Vec2) -> Cell {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}
fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
// The ground under a vehicle as a flat piece, and what is left of the last jump of it: at a kerb the body comes after its wheels
#[derive(Clone, Copy)]
struct Lies {
    at: Vec2,
    way: Vec2,
    y: f32,
    up: Vec3,
    off: f32,
    tip: Vec3,
    turn: u32, // the last round of `says` it was in
}
impl Lies {
    fn high(&self, p: Vec2) -> f32 {
        self.y - self.up.dot(Vec3::new(p.x - self.at.x, 0.0, p.y - self.at.y)) / self.up.y
    }
}
impl Fleet {
    #[allow(dead_code)] // (single pictures and tests)
    pub fn new(all: Vec<Shown>) -> Fleet {
        let mut o = Fleet { moving: all, ..Default::default() };
        o.sorts();
        o
    }
    // another city, another year: nobody is on the streets until the traffic says so. What the players had is gone as well: whoever drives puts it back
    pub fn empty(&mut self) {
        *self = Fleet::default();
    }
    // What the traffic says is on the streets now, dt seconds after the last time. It knows places as on a map; `floor` says how high the ground lies there,
    // for any place, or a vehicle would drop to the height of the sea. What a player has is not the traffic's to move, and each number is there once.
    // True: one has set out or parked, and `rests` has to be told now
    pub fn says(&mut self, l: impl IntoIterator<Item = Shown>, eye: Vec2, dt: f32, floor: &dyn Fn(Vec2) -> f32) -> bool {
        let (mut new, had) = (false, self.lies.len());
        self.moving.clear();
        self.turn = self.turn.wrapping_add(1);
        let less = (-dt / 0.09).exp();
        for mut s in l {
            if self.lies.get(&s.id).is_some_and(|l| l.turn == self.turn) || self.get(s.id).is_some() {
                continue;
            }
            let (p, way) = (flat(s.at), s.way());
            let was = self.lies.get(&s.id).copied();
            new |= was.is_none();
            // the ground is only asked again when it has moved; far away the eye does not see so well
            let far = 0.03f32.max((p.distance(eye) - 40.0) * 0.02);
            let l = match was {
                Some(l) if p.distance(l.at) < far && way.dot(l.way) > 0.9998 => Lies { off: l.off * less, tip: l.tip * less, turn: self.turn, ..l },
                _ => {
                    let (y, up) = lay(p, way, s.make, floor);
                    let (mut off, mut tip) = (0.0, Vec3::ZERO);
                    if let Some(l) = was {
                        off = l.high(p) + l.off - y;
                        tip = l.up + l.tip - up;
                        // (it is somewhere else altogether)
                        if p.distance(l.at) > 20.0 || off.abs() > 1.0 {
                            (off, tip) = (0.0, Vec3::ZERO);
                        }
                    }
                    Lies { at: p, way, y, up, off: off * less, tip: tip * less, turn: self.turn }
                }
            };
            self.lies.insert(s.id, l);
            s.at.y = l.high(p) + l.off;
            s.turn = tilted(way, (l.up + l.tip).normalize());
            self.moving.push(s);
        }
        let turn = self.turn;
        self.lies.retain(|_, l| l.turn == turn);
        self.sorts();
        new || self.lies.len() != had
    }
    // what is parked. (Where one stood before the ground is known)
    pub fn rests(&mut self, l: &[Shown], floor: &dyn Fn(Vec2) -> f32) {
        let was: HashMap<u32, Shown> = self.still.drain(..).map(|s| (s.id, s)).collect();
        let mut there: std::collections::HashSet<u32> = self.ours.iter().map(|s| s.id).chain(self.lies.keys().copied()).collect();
        for s in l {
            if !there.insert(s.id) {
                continue;
            }
            let mut s = *s;
            match was.get(&s.id).filter(|o| flat(o.at) == flat(s.at)) {
                Some(o) => (s.at, s.turn) = (o.at, o.turn),
                None => lie(&mut s, floor),
            }
            self.still.push(s);
        }
        self.sorts_still();
    }
    fn sorts(&mut self) {
        self.cells.clear();
        self.cells.extend(self.moving.iter().enumerate().map(|(i, s)| (cell(flat(s.at)), i as u32)));
        self.cells.sort_unstable();
    }
    fn sorts_still(&mut self) {
        self.rows.clear();
        self.rows.extend(self.still.iter().enumerate().map(|(i, s)| (cell(flat(s.at)), i as u32)));
        self.rows.sort_unstable();
    }
    // a player has it from now on, and it is here (or a little farther on than before)
    pub fn put(&mut self, s: Shown) {
        if let Some(o) = self.ours.iter_mut().find(|o| o.id == s.id) {
            *o = s;
            return;
        }
        self.ours.push(s);
        if self.lies.remove(&s.id).is_some() {
            self.moving.retain(|m| m.id != s.id);
            self.sorts();
        }
        if let Some(k) = self.still.iter().position(|m| m.id == s.id) {
            self.still.remove(k);
            self.sorts_still();
        }
    }
    pub fn take(&mut self, id: u32) -> Option<Shown> {
        let k = self.ours.iter().position(|s| s.id == id)?;
        Some(self.ours.swap_remove(k))
    }
    // one that a player has
    pub fn get(&self, id: u32) -> Option<&Shown> {
        self.ours.iter().find(|s| s.id == id)
    }
    // all whose middle is within r of a place
    pub fn near(&self, p: Vec2, r: f32) -> impl Iterator<Item = &Shown> {
        let (a, b) = (cell(p - r), cell(p + r));
        let row = move |x: i32| {
            [(&self.cells, &self.moving), (&self.rows, &self.still)].into_iter().flat_map(move |(cells, of)| {
                let from = cells.partition_point(|c| c.0 < (x, a.1));
                cells[from..].iter().take_while(move |c| c.0 <= (x, b.1)).map(move |c| &of[c.1 as usize])
            })
        };
        self.ours.iter().chain((a.0..=b.0).flat_map(row)).filter(move |s| flat(s.at).distance(p) <= r)
    }
    // those the players have, or have left
    pub fn ours(&self) -> impl Iterator<Item = &Shown> {
        self.ours.iter()
    }
    pub fn seen(&self) -> impl Iterator<Item = &Shown> {
        self.ours.iter().chain(&self.moving).chain(&self.still)
    }
    // ---- for feet and cameras: as Town::out, top, hit of downtown.rs
    // those that reach there, their length and `r` taken together
    fn by(&self, p: Vec2, r: f32) -> impl Iterator<Item = &Shown> {
        self.near(p, 9.0).filter(move |s| { let k = s.make.sort().size; flat(s.at).distance_squared(p) < (Vec2::new(k.x, k.z).length() * 0.5 + r + 0.6).powi(2) })
    }
    pub fn out(&self, p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
        let mut by = Vec2::ZERO;
        for b in self.by(p, r).flat_map(boxes) {
            if b.high > y + step && b.low < y + tall {
                let q = p + by - b.at;
                let push = crate::towns::push_out(Vec2::new(q.dot(b.way), q.dot(b.way.perp())), b.half, r);
                by += b.way * push.x + b.way.perp() * push.y;
            }
        }
        by
    }
    pub fn top(&self, p: Vec2, most: f32) -> Option<f32> {
        self.by(p, 0.0).flat_map(boxes).filter(|b| { let q = p - b.at; q.dot(b.way).abs() <= b.half.x && q.dot(b.way.perp()).abs() <= b.half.y }).map(|b| b.high).filter(|h| *h <= most).max_by(f32::total_cmp)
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
// How high the ground lies under a vehicle and which way is up there
fn lay(at: Vec2, ahead: Vec2, make: Make, floor: &dyn Fn(Vec2) -> f32) -> (f32, Vec3) {
    let size = make.sort().size;
    let left = Vec2::new(ahead.y, -ahead.x);
    let (l, w) = (size.z * 0.3, size.x * 0.4);
    let [f, b, x, y] = [at + ahead * l, at - ahead * l, at + left * w, at - left * w].map(floor);
    let (nose, side) = (Vec3::new(ahead.x * 2.0 * l, f - b, ahead.y * 2.0 * l), Vec3::new(left.x * 2.0 * w, x - y, left.y * 2.0 * w));
    ((f + b + x + y) * 0.25, nose.cross(side).normalize())
}
fn tilted(ahead: Vec2, up: Vec3) -> glam::Quat {
    let nose = Vec3::new(ahead.x, -(up.x * ahead.x + up.z * ahead.y) / up.y, ahead.y).normalize();
    glam::Quat::from_mat3(&glam::Mat3::from_cols(up.cross(nose), up, nose))
}
// onto the ground, and as steep as it
pub fn lie(s: &mut Shown, floor: &dyn Fn(Vec2) -> f32) {
    let (y, up) = lay(flat(s.at), s.way(), s.make, floor);
    s.at.y = y;
    s.turn = tilted(s.way(), up);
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
        Make::Wagon => [one(-3.9, 0.7, 0.95, 0.0, 1.70), one(0.7, 3.9, 0.80, 0.0, 1.55)],
        Make::Carriage => [one(-2.9, 0.4, 0.80, 0.0, 2.15), one(0.4, 2.9, 0.75, 0.0, 1.55)],
        Make::Cab => [one(-2.35, 0.0, 0.80, 0.0, 2.10), one(0.0, 2.35, 0.40, 0.0, 1.55)],
        Make::Handcart | Make::Bicycle => [one(-l, l, w * 0.8, 0.0, h * 0.8); 2],
        Make::Van | Make::Ambulance | Make::Bus | Make::OldVan => [one(-l, l, w, 0.0, h); 2],
        Make::Lorry => [one(-l, l * 0.42, w, 0.0, h), one(l * 0.42, l, w, 0.0, 2.55)],
        Make::OldLorry => [one(-l, l, w, 0.0, 1.45), one(l * 0.12, l * 0.42, w * 0.85, 0.0, h)],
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
    // what is parked is in the way like the others, once, and gone from there when it drives or somebody gets in
    #[test]
    fn the_parked_ones() {
        let s = |id: u32, x: f32| Shown::new(id, Make::Saloon, 0, Vec3::new(x, 0.0, 0.0), cars::towards(Vec2::X));
        let flat = |_: Vec2| 1.0;
        let ids = |f: &Fleet| { let mut l: Vec<u32> = f.seen().map(|s| s.id).collect(); l.sort(); l };
        let mut f = Fleet::default();
        assert!(f.says([s(1, 0.0)], Vec2::ZERO, 0.02, &flat), "one is new");
        f.rests(&[s(2, 20.0), s(3, 40.0), s(1, 0.0)], &flat);
        assert_eq!(ids(&f), [1, 2, 3]);
        assert!(f.near(Vec2::new(20.0, 0.0), 3.0).all(|s| s.id == 2 && s.at.y == 1.0) && f.out(Vec2::new(20.0, 0.9), 1.0, 0.3, 1.8, 0.4).length() > 0.05);
        assert!(!f.says([s(1, 0.1)], Vec2::ZERO, 0.02, &flat), "nothing has changed");
        // the second sets out, the first has parked
        assert!(f.says([s(2, 20.1)], Vec2::ZERO, 0.02, &flat));
        f.rests(&[s(3, 40.0), s(1, 0.2)], &flat);
        assert_eq!(ids(&f), [1, 2, 3]);
        // a player gets into the third
        f.put(s(3, 40.0));
        assert_eq!(ids(&f), [1, 2, 3]);
        f.rests(&[s(3, 40.0), s(1, 0.2)], &flat);
        assert_eq!(ids(&f), [1, 2, 3]);
        assert!(f.near(Vec2::new(40.0, 0.0), 3.0).count() == 1);
    }
    #[test]
    fn it_is_there_as_the_traffic_says() {
        let s = |id: u32, x: f32| Shown::new(id, Make::Cart, 0, Vec3::new(x, 0.0, 5.0), cars::towards(Vec2::new(0.6, 0.8)));
        // a hill that rises one in ten to the east
        let hill = |p: Vec2| p.x * 0.1;
        let (o, dt) = (Vec2::ZERO, 1.0 / 60.0);
        let mut f = Fleet::default();
        f.says([s(1, 10.0), s(2, 30.0)], o, dt, &hill);
        assert_eq!(f.seen().count(), 2);
        let one = f.near(Vec2::new(10.0, 5.0), 3.0).next().unwrap();
        assert!((one.at.y - 1.0).abs() < 1e-3);
        let (up, nose) = (one.turn * Vec3::Y, one.turn * Vec3::Z);
        assert!((up - Vec3::new(-0.0995, 0.995, 0.0)).length() < 2e-3, "{up}");
        assert!((nose.x / nose.z - 0.75).abs() < 1e-3 && nose.y > 0.05, "{nose}");
        // the player takes the first: the traffic may go on about it, it is where he drives it
        f.put(s(1, 100.0));
        f.says([s(1, 10.0), s(2, 31.0)], o, dt, &hill);
        assert_eq!(f.seen().map(|s| s.at.x).collect::<Vec<_>>(), [100.0, 31.0]);
        assert_eq!(f.near(Vec2::new(10.0, 5.0), 3.0).count(), 0);
        // given back
        f.take(1);
        f.says([s(1, 101.0), s(2, 32.0)], o, dt, &hill);
        assert_eq!(f.seen().map(|s| s.at.x).collect::<Vec<_>>(), [101.0, 32.0]);
        f.empty();
        assert_eq!(f.seen().count(), 0);
    }
    // two players stand side by side, and somebody has just got in: each is there once
    #[test]
    fn nobody_is_there_twice() {
        let s = |id: u32, x: f32| Shown::new(id, Make::Hatch, 0, Vec3::new(x, 0.0, 5.0), cars::towards(Vec2::X));
        let mut f = Fleet::default();
        f.says([s(1, 10.0), s(2, 30.0), s(1, 10.0)], Vec2::ZERO, 0.02, &|_| 0.0);
        assert_eq!(f.seen().count(), 2);
        f.put(s(1, 10.5));
        assert_eq!(f.near(Vec2::new(10.0, 5.0), 5.0).map(|s| s.at.x).collect::<Vec<_>>(), [10.5]);
        assert_eq!(f.near(Vec2::new(30.0, 5.0), 5.0).count(), 1);
    }
    // where no street is the land lies: a vehicle that turns beyond the end of the pavement stays on it. And a kerb is no jump
    #[test]
    fn the_ground_carries_them() {
        let land = |p: Vec2| if p.x < 20.0 { 40.13 } else { 40.0 };
        let mut f = Fleet::default();
        let (mut was, mut most) = (None::<(f32, Vec3)>, (0.0f32, 0.0f32));
        for i in 0..400 {
            f.says([Shown::new(1, Make::Saloon, 0, Vec3::new(10.0 + i as f32 * 0.05, 0.0, 5.0), cars::towards(Vec2::X))], Vec2::ZERO, 1.0 / 60.0, &land);
            let s = *f.seen().next().unwrap();
            if let Some((y, up)) = was {
                most = (most.0.max((s.at.y - y).abs()), most.1.max(up.angle_between(s.turn * Vec3::Y).to_degrees()));
            }
            was = Some((s.at.y, s.turn * Vec3::Y));
            assert!(s.at.y > 39.98 && s.at.y < 40.15, "{}", s.at);
        }
        println!("down a kerb at 3 m/s: at most {:.3} m and {:.1} degrees in one picture", most.0, most.1);
        assert!(most.0 < 0.012 && most.1 < 0.9 && (was.unwrap().0 - 40.0).abs() < 1e-3);
        // up a street of one in eight at 14 m/s it stays on the street
        for i in 0..200 {
            f.says([Shown::new(1, Make::Saloon, 0, Vec3::new(i as f32 * 0.233, 0.0, 5.0), cars::towards(Vec2::X))], Vec2::ZERO, 1.0 / 60.0, &|p| p.x / 8.0);
            let s = f.seen().next().unwrap();
            assert!(i < 30 || (s.at.y - s.at.x / 8.0).abs() < 0.002, "{}", s.at);
        }
    }
    // the ground is asked only for those that move
    #[test]
    fn who_stands_costs_nothing() {
        let asked = std::cell::Cell::new(0);
        let floor = |p: Vec2| { asked.set(asked.get() + 1); p.x * 0.02 };
        let all = |t: f32| (0..400u32).map(move |i| Shown::new(i, Make::Hatch, 0, Vec3::new((i % 40) as f32 * 9.0 + if i % 5 == 0 { t * 10.0 } else { 0.0 }, 0.0, (i / 40) as f32 * 30.0), cars::towards(Vec2::X)));
        let mut f = Fleet::default();
        f.says(all(0.0), Vec2::ZERO, 0.02, &floor);
        assert_eq!(asked.replace(0), 1600);
        let t0 = std::time::Instant::now();
        for i in 1..=100 { f.says(all(i as f32 / 60.0), Vec2::ZERO, 0.02, &floor); }
        let each = t0.elapsed().as_secs_f32() * 10.0;
        println!("400 vehicles, 80 of them on the way: {} questions a picture, {each:.3} ms without the ground", asked.get() / 100);
        assert!(asked.get() < 100 * 80 * 4 + 1);
        let t0 = std::time::Instant::now();
        let mut n = 0;
        for i in 0..10000 { n += f.near(Vec2::new((i % 360) as f32, (i % 270) as f32), 9.0).count() }
        println!("who is near: {:.2} thousandths of a ms, {:.1} on average", t0.elapsed().as_secs_f32() * 100.0, n as f32 / 10000.0);
        for p in [Vec2::new(100.0, 60.0), Vec2::new(0.0, 0.0), Vec2::new(333.0, 200.0)] {
            assert_eq!(f.near(p, 40.0).count(), f.seen().filter(|s| flat(s.at).distance(p) <= 40.0).count());
        }
    }
    // nobody walks through a bonnet
    #[test]
    fn they_are_solid_from_end_to_end() {
        for m in Make::ALL {
            let mut b: Vec<_> = boxes(&Shown::new(1, *m, 0, Vec3::ZERO, cars::towards(Vec2::Y))).map(|b| (b.at.y - b.half.y, b.at.y + b.half.y)).collect();
            b.sort_by(|a, b| a.0.total_cmp(&b.0));
            let l = m.sort().size.z * 0.5;
            let end = b.iter().fold(-l, |end, b| { assert!(b.0 - end < 0.3, "{m:?} has a hole at {end}"); end.max(b.1) });
            assert!((b[0].0 + l).abs() < 0.3 && (end - l).abs() < 0.3, "{m:?}: {b:?} of {l}");
        }
    }
    #[test]
    fn feet_go_round_them() {
        let s = Shown::new(5, Make::Saloon, 0, Vec3::new(10.0, 40.0, 5.0), cars::towards(Vec2::new(1.0, 0.0)));
        let mut f = Fleet::default();
        f.put(s);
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
