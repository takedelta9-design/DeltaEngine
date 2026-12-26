// The houses somebody is near to: their plans (houses.rs), made when the first person comes, what is solid in them, and their doors.
//   - towns.rs asks here for floors, walls and furniture, so everybody who walks, climbs or looks finds them
//   - every door has an angle of its own. Hands move the one the player is at (stage.rs, act.rs); all of them are pushed by whoever walks into them,
//     and fall shut again when nobody is there, if they were shut before
use crate::houses::{self, Plan};
use crate::towns::{self, Solid};
use crate::world;
use glam::{DVec2, Quat, Vec2, Vec3};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

pub struct Made {
    pub plan: Plan,
    pub solid: Vec<(Vec3, Vec3)>, // walls, floors, steps, furniture
    lo: Vec3,
    hi: Vec3,
}
impl Made {
    pub fn new(plan: Plan) -> Made {
        let solid: Vec<(Vec3, Vec3)> = plan.parts.iter().filter(|p| p.stuff != houses::CLOTH && p.stuff != houses::RAIL).map(|p| (p.lo, p.hi)).chain(plan.solid.iter().copied()).collect();
        let (lo, hi) = solid.iter().fold((Vec3::MAX, Vec3::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        Made { plan, solid, lo, hi }
    }
    // Places as the house counts them, heights over its floor. The highest floor there that is not above `most`
    pub fn top(&self, p: Vec2, most: f32) -> Option<f32> {
        if p.x < self.lo.x || p.x > self.hi.x || p.y < self.lo.z || p.y > self.hi.z {
            return None;
        }
        // (the floors of two rooms meet under the door between them, but for the last digit)
        const SEAM: f32 = 0.002;
        self.solid.iter().filter(|b| b.1.y <= most && p.x >= b.0.x - SEAM && p.x <= b.1.x + SEAM && p.y >= b.0.z - SEAM && p.y <= b.1.z + SEAM).map(|b| b.1.y).max_by(f32::total_cmp)
    }
    pub fn out(&self, p: Vec2, y: f32, r: f32, tall: f32, step: f32) -> Vec2 {
        if p.x < self.lo.x - r || p.x > self.hi.x + r || p.y < self.lo.z - r || p.y > self.hi.z + r {
            return Vec2::ZERO;
        }
        let mut q = p;
        // out of the one they are deepest in first: taken as listed, the corners of boxes side by side (stairs) handed them on sideways.
        // (who has the middle in something goes as listed: that gets them out of walls made of several boxes)
        let walls = || self.solid.iter().enumerate().filter(|(_, b)| b.1.y > y + step && b.0.y < y + tall).map(|(i, (lo, hi))| (i, Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z)));
        let within = walls().any(|(_, a, b)| p.cmpge(a).all() && p.cmple(b).all());
        let mut done = [usize::MAX; 16];
        for n in 0..done.len() {
            let deepest = walls().filter(|s| !done.contains(&s.0)).map(|(i, a, b)| (i, q.distance(q.clamp(a, b)), a, b)).filter(|s| s.1 < r)
                .min_by(|a, b| if within { std::cmp::Ordering::Equal } else { a.1.total_cmp(&b.1) });
            let Some((i, l, a, b)) = deepest else { break };
            done[n] = i;
            if l > 1e-5 {
                q += (q - q.clamp(a, b)) * (r / l - 1.0);
            } else if p.clamp(a, b) != p {
                // handed into it by a push: back to the side where they stood, not through it
                let was = p - p.clamp(a, b);
                if was.x.abs() > was.y.abs() { q.x = if was.x < 0.0 { a.x - r } else { b.x + r }; } else { q.y = if was.y < 0.0 { a.y - r } else { b.y + r }; }
            } else {
                let s = [(q.x - a.x, Vec2::new(a.x - r, q.y)), (b.x - q.x, Vec2::new(b.x + r, q.y)), (q.y - a.y, Vec2::new(q.x, a.y - r)), (b.y - q.y, Vec2::new(q.x, b.y + r))];
                q = s.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
            }
        }
        q - p
    }
    pub fn hit(&self, o: Vec3, d: Vec3, far: f32) -> Option<f32> {
        let i = d.recip();
        let through = |lo: Vec3, hi: Vec3, far: f32| {
            let (x, y) = ((lo - o) * i, (hi - o) * i);
            let (a, e) = (x.min(y).max_element(), x.max(y).min_element());
            (a < e && a < far && e > 0.0).then_some(a)
        };
        through(self.lo, self.hi, far)?;
        let mut best = None;
        for (lo, hi) in &self.solid {
            if let Some(t) = through(*lo, *hi, best.unwrap_or(far)).filter(|t| *t > 0.0) {
                best = Some(t);
            }
        }
        best
    }
}
type Plans = Vec<OnceLock<Box<Made>>>;
fn plans() -> Option<&'static Plans> {
    static ALL: OnceLock<Plans> = OnceLock::new();
    let t = towns::get()?;
    Some(ALL.get_or_init(|| t.solids.iter().map(|_| OnceLock::new()).collect()))
}
// the houses of the saved game in which something was moved, by their seeds: their furniture stays that of the year in which it was, with what lies in it
static STAY: Mutex<Vec<(u32, u16)>> = Mutex::new(vec![]);
pub fn stay(l: &[(u32, u16)]) {
    *STAY.lock().unwrap() = l.to_vec();
}
static NEWS: AtomicU32 = AtomicU32::new(0);
// grows whenever a house gets its rooms: then the walls of the physics are out of date
pub fn news() -> u32 {
    NEWS.load(Relaxed)
}
// the plan of a house, if it was needed before
pub fn plan_of(k: u32) -> Option<&'static Made> {
    plans()?.get(k as usize)?.get().map(|b| &**b)
}
pub fn make(k: u32) -> Option<&'static Made> {
    let m = raise(k)?;
    // (in the city the whole storey: nobody can stand in a room whose neighbours are still of stone)
    if let Some(f) = towns::get()?.flat(k).filter(|f| f.whole || f.of != crate::within::ALL) {
        (f.from..f.to).for_each(|j| { open(f.lot, j, usize::MAX); });
    }
    Some(m)
}
fn raise(k: u32) -> Option<&'static Made> {
    let s = &towns::get()?.solids[k as usize];
    let i = s.inner?;
    let c = &plans()?[k as usize];
    if c.get().is_none() {
        let floor = s.floor();
        let at = |x: f32, z: f32| s.at + s.turn(Vec2::new(x, z)).as_dvec2();
        let ground = |x: f32, z: f32| { let p = at(x, z); world::land_abs(p.x, p.y).0 - floor };
        let year = STAY.lock().unwrap().iter().find(|h| h.0 == i.seed).map_or_else(towns::year, |h| h.1);
        let t = towns::get()?;
        let plan = match crate::downtown::get().filter(|_| s.shop != towns::NO_SHOP) {
            // (a house of the city stands on the city's ground)
            Some(c) => {
                let paved = |x: f32, z: f32| c.floor(c.mine(at(x, z))).map_or_else(|| ground(x, z), |y| y - floor);
                match t.flat(k) {
                    Some(f) => houses::flat_plan(&c, f, &i, t.panes(k), year, &paved),
                    None => houses::shops::shop(&i, &c.walls.shops[s.shop as usize], year, &paved),
                }
            }
            None => houses::plan_for(&i, &ground, towns::people().map_or(1, |b| b.rooms), year),
        };
        let _ = c.set(Box::new(Made::new(plan)));
        NEWS.fetch_add(1, Relaxed);
    }
    c.get().map(|b| &**b)
}
// The storeys of the city's houses that somebody at `p`, whose eyes are at `y`, may look or walk into: those round them where they are in a house, and
// the ground floors along the street. The nearest first
pub fn around(p: DVec2, y: f32) -> Vec<(u32, u8)> {
    let Some(c) = crate::downtown::get() else { return vec![] };
    let mut l: Vec<(f32, u32, u8)> = vec![];
    for (gap, n) in c.houses_near(p, OPEN) {
        let h = &c.walls.houses[n as usize];
        let (j, top) = (((y - h.at[1]) / h.half[2]).floor(), h.half[3] - 1.0);
        for k in 0..h.half[3] as u8 {
            let off = (k as f32 - j.clamp(0.0, top)).abs();
            if k == 0 && j < 2.0 || gap < 4.0 && off < 1.5 {
                l.push((gap + off * 2.0, n, k));
            }
        }
    }
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    l.into_iter().map(|a| (a.1, a.2)).take(12).collect()
}
const OPEN: f32 = 20.0;
// Gives a storey of the city its rooms, `most` homes or businesses at a time, and opens the house there when all are made (downtown.rs): true then
pub fn open(lot: u32, j: u8, most: usize) -> bool {
    let (Some(t), Some(c)) = (towns::get(), crate::downtown::get()) else { return false };
    if c.hollow(lot, j) {
        return true;
    }
    let l = t.storey(lot, j);
    l.iter().filter(|k| plan_of(**k).is_none()).take(most).for_each(|k| { raise(*k); });
    let all = !l.is_empty() && l.iter().all(|k| plan_of(*k).is_some());
    if all {
        c.open(lot, j);
        NEWS.fetch_add(1, Relaxed);
    }
    all
}
// how far a place is from the walls of a house, 0 in it
pub fn gap(s: &Solid, p: DVec2) -> f32 {
    let q = s.mine(p).abs() - s.half;
    q.max(Vec2::ZERO).length()
}
// the houses closer than r, the nearest first. Bridges are none
pub fn near(p: DVec2, r: f32) -> Vec<(f32, u32)> {
    let mut l: Vec<(f32, u32)> = towns::near(p, r).iter().filter(|s| s.inner.is_some()).map(|s| (gap(s, p), s.k)).filter(|s| s.0 < r).collect();
    // (in the city those that have rooms)
    l.extend(towns::get().map_or(vec![], |t| t.flats_near(p, r)).into_iter().filter(|k| plan_of(*k).is_some()).map(|k| (gap(&towns::get().unwrap().solids[k as usize], p), k)).filter(|s| s.0 < r));
    l.sort_by(|a, b| a.0.total_cmp(&b.0));
    l
}
// where somebody is whose feet are there (as the simulation counts): which house, which storey, which of its rooms
pub fn at(p: Vec2, y: f32) -> Option<(u32, usize, Option<usize>)> {
    let a = world::to_abs2(p);
    let t = towns::get()?;
    let found = |s: &Solid| {
        let (m, i, q) = (plan_of(s.k)?, s.inner?, s.mine(a));
        let h = y - s.floor();
        (q.x.abs() < s.half.x - 0.05 && q.y.abs() < s.half.y - 0.05 && h > -0.4 && y < s.eave).then(|| {
            let st = m.plan.storey(h, i.high).min(i.storeys as usize - 1);
            (s.k, st, m.plan.room_at(q, st))
        })
    };
    // (homes of the city lie wall to wall: it is the one with a room there)
    t.flats_at(a).filter_map(found).find(|f| f.2.is_some()).or_else(|| t.at(a).find_map(found))
}
// What the view from above opens for somebody on storey `st` of k: in the city the whole house round their home, told by the first place in it
pub fn opened(k: u32, st: usize) -> (u32, usize) {
    towns::get().and_then(|t| {
        let (lot, from) = match t.flat(k) { Some(f) => (f.lot, f.from), None => (t.shop_in(k)?, 0) };
        // (a shop with nothing over it or beside it is a house by itself)
        t.flat(t.first_of(lot)).filter(|f| f.lot == lot).map(|_| (t.first_of(lot), st + from as usize))
    }).unwrap_or((k, st))
}
// for the physics: the walls of the houses with rooms near a place, as boxes: middle, half its size, turned
pub fn boxes(p: Vec2, r: f32) -> Vec<(Vec3, Vec3, Quat)> {
    let a = world::to_abs2(p);
    let mut o = vec![];
    if let Some(c) = crate::downtown::get() {
        c.boxes(p, r, &mut o);
    }
    for (_, k) in near(a, r) {
        let (Some(m), Some(t)) = (plan_of(k), towns::get()) else { continue };
        let s = &t.solids[k as usize];
        let (q, rot) = (s.mine(a), Quat::from_rotation_y(-s.along.y.atan2(s.along.x)));
        for (lo, hi) in &m.solid {
            let d = q - q.clamp(Vec2::new(lo.x, lo.z), Vec2::new(hi.x, hi.z));
            if d.length_squared() < r * r {
                let (c, h) = ((*lo + *hi) * 0.5, (*hi - *lo) * 0.5);
                let w = s.place(Vec2::new(c.x, c.z));
                o.push((Vec3::new(w.x, c.y + s.floor(), w.y), h, rot));
            }
        }
    }
    o
}

// ---------------------------------------------------------------- lifts
// The car of a house of the city that has one (within::has_lift). It comes to whoever stands before its door, and those in it send it on
#[derive(Clone, Copy, Debug)]
pub struct Car {
    pub y: f32, // of its floor over that of the house
    pub to: u8, // to this storey
    speed: f32,
}
const FAST: f32 = 1.5; // metres in a second, and how much faster in each
const STARTS: f32 = 0.9;
const SILL: f32 = 0.30; // so far from a storey one still steps out
static CARS: OnceLock<Mutex<HashMap<u32, Car>>> = OnceLock::new();
fn cars() -> std::sync::MutexGuard<'static, HashMap<u32, Car>> {
    CARS.get_or_init(Default::default).lock().unwrap()
}
pub fn car(k: u32) -> Option<Car> {
    cars().get(&k).copied()
}
// the shaft at a place: whose, its middle, half of it, and where the place is from there
fn shaft(p: Vec2, r: f32) -> Option<(&'static Solid, Vec2, Vec2)> {
    let (t, a) = (towns::get()?, world::to_abs2(p));
    let l = cars();
    if l.is_empty() {
        return None;
    }
    t.flats_at(a).filter(|s| l.contains_key(&s.k)).find_map(|s| {
        let (lo, hi) = plan_of(s.k)?.plan.lift?;
        let (half, q) = ((hi - lo) * 0.5, s.mine(a) - (lo + hi) * 0.5);
        (q.abs() - half).max_element().lt(&r).then_some((s, half, q))
    })
}
// its floor under somebody whose feet are not above `most`
pub fn car_floor(p: Vec2, most: f32) -> Option<f32> {
    let s = shaft(p, 0.0)?.0;
    Some(car(s.k)?.y + s.floor()).filter(|y| *y <= most)
}
// Out of a shaft whose car is elsewhere, and not out of a car that is between two storeys
pub fn shaft_out(p: Vec2, y: f32, r: f32) -> Vec2 {
    let Some((s, half, q)) = shaft(p, r) else { return Vec2::ZERO };
    let (Some(c), high) = (car(s.k), s.inner.map_or(3.0, |i| i.high)) else { return Vec2::ZERO };
    let off = c.y - (y - s.floor());
    if off.abs() > SILL + 0.1 {
        return s.turn(towns::push_out(q, half, r));
    }
    let between = (c.y - (c.y / high).round() * high).abs() > SILL;
    if between { s.turn(q.clamp(-(half - r), half - r) - q) } else { Vec2::ZERO }
}
// Somebody in it wants to go a storey up or down, or more if they ask again: where it goes now
pub fn send(p: Vec2, y: f32, by: i32) -> Option<u8> {
    let s = shaft(p, 0.0)?.0;
    let mut l = cars();
    let c = l.get_mut(&s.k).filter(|c| (c.y + s.floor() - y).abs() < 0.5)?;
    c.to = (c.to as i32 + by).clamp(0, s.inner?.storeys as i32 - 1) as u8;
    Some(c.to)
}
fn ride(dt: f32, who: &[Vec3]) {
    let Some(t) = towns::get() else { return };
    for p in who {
        let a = world::to_abs2(Vec2::new(p.x, p.z));
        for (s, (lo, hi)) in t.flats_at(a).filter_map(|s| Some((s, plan_of(s.k)?.plan.lift?))) {
            let (q, high) = (s.mine(a), s.inner.unwrap().high);
            let d = q - q.clamp(lo, hi);
            let st = ((p.y - s.floor()) / high + 0.1).floor().max(0.0) as u8;
            let mut l = cars();
            let c = l.entry(s.k).or_insert(Car { y: 0.0, to: 0, speed: 0.0 });
            // (who has just let it go does not call it back: it leaves with somebody in it)
            let taken = who.iter().any(|p| { let q = s.mine(world::to_abs2(Vec2::new(p.x, p.z))); q.cmpgt(lo).all() && q.cmplt(hi).all() && (p.y - s.floor() - c.y).abs() < 0.5 });
            if d.length() > 0.01 && d.length() < 1.3 && !taken && c.speed == 0.0 {
                c.to = st;
            }
        }
    }
    for (k, c) in cars().iter_mut() {
        let left = c.to as f32 * t.solids[*k as usize].inner.map_or(3.0, |i| i.high) - c.y;
        c.speed = (c.speed + STARTS * dt).min(FAST).min((2.0 * STARTS * left.abs()).sqrt().max(0.05));
        if left.abs() <= c.speed * dt {
            (c.y, c.speed) = (c.y + left, 0.0);
        } else {
            c.y += left.signum() * c.speed * dt;
        }
    }
}

// ---------------------------------------------------------------- doors
pub type Key = (u32, u16); // which house, which of its gates
#[derive(Clone, Copy, Default, Debug)]
pub struct Leaf {
    pub angle: f32, // open, towards `away` or the other way
    pub speed: f32,
    pub lever: f32,
    pub held: bool,
    rest: f32, // seconds nobody touched it
}
impl Leaf {
    pub fn touch(&mut self, held: bool) {
        self.held = held;
        if held {
            self.rest = 0.0;
        }
    }
}
static LEAVES: OnceLock<Mutex<HashMap<Key, Leaf>>> = OnceLock::new();
fn leaves() -> std::sync::MutexGuard<'static, HashMap<Key, Leaf>> {
    LEAVES.get_or_init(Default::default).lock().unwrap()
}
// how far open a door stands when nobody has touched it
pub fn ajar(k: Key) -> f32 {
    plan_of(k.0).and_then(|m| m.plan.gates.get(k.1 as usize)).map_or(0.0, |g| g.ajar)
}
pub fn leaf(k: Key) -> Leaf {
    let begin = || Leaf { angle: ajar(k), ..Default::default() };
    leaves().get(&k).copied().unwrap_or_else(begin)
}
pub fn set_leaf(k: Key, l: Leaf) {
    leaves().insert(k, l);
}
// all doors somebody has touched, and how far each stands open
pub fn angles() -> Vec<(Key, f32)> {
    leaves().iter().map(|(k, l)| (*k, l.angle)).collect()
}
// where a gate is as the simulation counts: its hinge, along, away, the height of its floor
pub fn gate(k: Key) -> Option<(Vec2, Vec2, Vec2, f32)> {
    let (m, s) = (plan_of(k.0)?, &towns::get()?.solids[k.0 as usize]);
    let g = m.plan.gates.get(k.1 as usize)?;
    Some((s.place(g.hinge), s.turn(g.along), s.turn(g.away), s.floor() + g.storey as f32 * s.inner?.high))
}
// the door somebody is at: the nearest one on their storey
pub fn door_at(p: Vec2, y: f32) -> Option<Key> {
    let a = world::to_abs2(p);
    let mut best = (2.6f32, None);
    for (_, k) in near(a, 2.6) {
        let (Some(m), Some(t)) = (plan_of(k), towns::get()) else { continue };
        let s = &t.solids[k as usize];
        let (q, h) = (s.mine(a), y - s.floor());
        for (n, g) in m.plan.gates.iter().enumerate() {
            let d = g.mid().distance(q);
            let high = s.inner.unwrap().high;
            if d < best.0 && (h - g.storey as f32 * high).abs() < 0.7 && !m.plan.walled_off(q, g, high) {
                best = (d, Some((k, n as u16)));
            }
        }
    }
    best.1
}
const FAT: f32 = 0.27; // half as wide as somebody who pushes a leaf
// all doors near the people for one picture. who: their feet
pub fn swing(dt: f32, who: &[Vec3]) {
    let Some(t) = towns::get() else { return };
    ride(dt, who);
    // whoever had the handle may be gone by now
    for l in leaves().values_mut().filter(|l| l.held) {
        l.rest += dt;
        l.held = l.rest < 0.4;
    }
    let mut all: Vec<Key> = leaves().iter().filter(|l| !l.1.held && (l.1.angle != 0.0 || l.1.speed != 0.0)).map(|l| *l.0).collect();
    for p in who {
        let a = world::to_abs2(Vec2::new(p.x, p.z));
        for (_, k) in near(a, 1.5) {
            let Some(m) = plan_of(k) else { continue };
            let q = t.solids[k as usize].mine(a);
            all.extend(m.plan.gates.iter().enumerate().filter(|g| g.1.mid().distance(q) < 1.8).map(|g| (k, g.0 as u16)));
        }
    }
    all.sort();
    all.dedup();
    for k in all {
        let (Some((hinge, along, away, y)), Some(m)) = (gate(k), plan_of(k.0)) else { continue };
        let ajar = m.plan.gates[k.1 as usize].ajar;
        let mut l = leaf(k);
        if l.held {
            continue;
        }
        let was = l;
        l.rest += dt;
        l.lever *= (-dt * 16.0).exp();
        let close = who.iter().any(|p| (p.y - y).abs() < 1.2 && Vec2::new(p.x, p.z).distance_squared(hinge) < 1.7);
        // left alone, it falls shut again
        let want = if ajar == 0.0 && l.rest > 2.5 && !close && l.angle != 0.0 { (-0.9 * (l.angle * 2.0).clamp(-1.0, 1.0) - l.speed) * 2.0 } else { -2.2 * l.speed };
        l.speed += want * dt;
        l.angle += l.speed * dt;
        if l.angle * was.angle < 0.0 || l.angle.abs() < 0.004 && l.speed.abs() < 0.05 {
            (l.angle, l.speed) = (0.0, 0.0);
        }
        // whoever walks into it pushes it ahead of them
        for p in who.iter().filter(|p| (p.y - y).abs() < 1.2) {
            for _ in 0..4 {
                let (s, c) = l.angle.sin_cos();
                let (way, face) = (along * c + away * s, along * s - away * c);
                let d = Vec2::new(p.x, p.z) - hinge;
                let (x, z) = (d.dot(way), d.dot(face));
                if x < 0.05 || x > crate::creator::stage::LEAF.0 + 0.1 || z.abs() > FAT {
                    break;
                }
                l.angle = (l.angle + ((FAT - z.abs()) / x.max(0.3)).min(8.0 * dt) * z.signum()).clamp(-1.75, 1.75);
                l.rest = 0.0;
            }
        }
        if l.angle.abs() >= 1.75 {
            (l.angle, l.speed) = (l.angle.clamp(-1.75, 1.75), 0.0);
        }
        // (an open one counts the time nobody touched it)
        if l.angle != 0.0 || l.angle != was.angle || l.speed != was.speed || l.lever.abs() > 0.001 {
            set_leaf(k, l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // a door somebody pushed open and left falls shut again
    #[test]
    fn doors_fall_shut() {
        needs!(Assets);
        let Some(t) = towns::get().or_else(|| { towns::load(&|_| ()); towns::get() }) else { return };
        let k = (0..t.solids.len() as u32).filter(|k| t.solids[*k as usize].inner.is_some()).find_map(|k| Some((k, make(k)?.plan.gates.iter().position(|g| g.ajar == 0.0)? as u16))).unwrap();
        for open in [1.2, -0.7] {
            set_leaf(k, Leaf { angle: open, ..Default::default() });
            let long = (0..1800).find(|_| { swing(1.0 / 60.0, &[]); leaf(k).angle == 0.0 });
            println!("RESULT from {open}: shut after {:.1} s", long.map_or(f32::NAN, |n| n as f32 / 60.0));
            assert!(long.is_some_and(|n| n > 120));
        }
    }
    fn made(boxes: &[([f32; 2], [f32; 2])]) -> Made {
        let solid = boxes.iter().map(|b| (Vec3::new(b.0[0], 0.0, b.1[0]), Vec3::new(b.0[1], 2.5, b.1[1]))).collect();
        Made::new(Plan { parts: vec![], rooms: vec![], gates: vec![], puts: vec![], flights: vec![], solid, ..Default::default() })
    }
    // as stage.out asks: twice
    fn put_out(m: &Made, p: Vec2, r: f32) -> Vec2 {
        let by = m.out(p, 0.0, r, 1.5, 0.48);
        by + m.out(p + by, 0.0, r, 1.5, 0.48)
    }
    // Somebody who brushes along the side of a staircase is only put out to it, not along it from one step to the next
    #[test]
    fn no_step_throws_them_along_the_stairs() {
        // nine steps side by side, their sides at z = 0
        let steps: Vec<_> = (0..9).map(|i| ([i as f32 * -0.22 - 0.22, i as f32 * -0.22], [0.0, 0.9])).collect();
        let m = made(&steps);
        for k in 0..200 {
            let p = Vec2::new(-0.01 * k as f32, -0.01);
            let by = put_out(&m, p, 0.24);
            assert!(by.length() < 0.25, "at {p}: put {by} away");
            assert!(m.out(p + by, 0.0, 0.239, 1.5, 0.48).length() < 1e-4, "at {p}: still in a step after {by}");
        }
    }
    // By a chimney, under the end of a shelf: out of the shelf is into the next wall. They are not thrown out at the far end of that
    #[test]
    fn no_wall_throws_them_through_the_chimney() {
        let m = made(&[([-6.39, -6.17], [-0.48, 0.48]), ([-6.43, -6.13], [-0.54, 0.54]), ([-6.39, -6.17], [0.48, 4.25]), ([-6.17, -3.02], [0.70, 0.82])]);
        let p = Vec2::new(-6.129, 0.55);
        let by = put_out(&m, p, 0.22);
        assert!(by.length() < 0.3, "put {by} away");
    }
}
