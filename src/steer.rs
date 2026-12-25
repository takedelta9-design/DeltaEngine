// A player at the wheel or at the reins: from beside the door to the seat, what hands and feet ask for, and down again. How it goes is in drive.rs and
// horses.rs, who says what else is on the streets is the traffic (traffic.rs), the camera is in ride.rs. Places count from the middle of the city.
use crate::cars::{self, Hit, Make, Pull, Shown, Struck};
use crate::drive::{Around, Asks, Block, Rig};
use crate::fleet::Bulk;
use crate::horses::{Gait, Reins, Team, HORN, PASSES};
use glam::{Vec2, Vec3};

// what hands and feet do in this picture
#[derive(Clone, Copy, Default, Debug)]
pub struct Hands {
    pub wheel: f32, // to the right above 0
    pub gas: f32,   // forwards 1; the brake, and backwards, -1
    pub hand: bool, // the handbrake; on a box: whoa
}
#[derive(Clone)]
pub enum Drive {
    Engine(Box<Rig>),
    Horses(Box<Team>),
}
// somebody on a vehicle: which seat, and how far on the way to it
#[derive(Clone, Copy, Debug)]
pub struct Rider {
    pub car: u32,
    pub seat: u8,    // 0 has the wheel
    pub left: bool,  // the side they get on from, and off to
    pub on: f32,     // 0 beside it, 1 they sit
    pub leaves: bool,
}
// the one who has the wheel or the reins, and the vehicle as it goes
pub struct AtWheel {
    pub by: Rider,
    pub drive: Drive,
    pub lamps: u8,
    pub paint: u8,
    pub worn: f32,
    pub horn: f32,   // so many seconds it still sounds
    gas: f32,        // a picture ago
    held: f32,       // so long the brake has been held
    back: bool,      // it was pressed while the horses stood: they step backwards as long as it is held
    passed: Vec<(u32, f32)>, // motor cars its horses have just seen go by, and for how long they do not count again
}
const GETS_ON: f32 = 0.9; // seconds
// ---- where one sits, and where one gets on. (carform.rs has the same seats: a test there holds them together)
pub fn seats(m: Make) -> &'static [[f32; 3]] {
    match m {
        Make::Handcart => &[],
        Make::Cart => &[[0.0, 1.42, -0.36]],
        Make::Wagon => &[[0.32, 1.78, 0.06], [-0.32, 1.78, 0.06]],
        Make::Carriage => &[[0.0, 1.62, 0.05], [-0.25, 1.04, -1.27], [0.25, 1.04, -1.27]],
        Make::Cab => &[[0.0, 1.62, -0.11], [-0.25, 1.04, -1.11], [0.25, 1.04, -1.11]],
        Make::Bicycle => &[[0.0, 0.99, -0.27]],
        Make::First => &[[0.29, 0.99, -0.34], [-0.29, 0.99, -0.34], [-0.29, 0.99, -1.05], [0.29, 0.99, -1.05]],
        Make::Tourer => &[[0.31, 0.95, -0.30], [-0.31, 0.95, -0.30], [-0.31, 0.95, -1.18], [0.31, 0.95, -1.18]],
        Make::Early => &[[0.32, 0.84, -0.24], [-0.32, 0.84, -0.24], [-0.32, 0.84, -1.10], [0.32, 0.84, -1.10]],
        Make::OldLorry => &[[0.40, 1.30, 0.55], [-0.40, 1.30, 0.55]],
        Make::OldVan => &[[0.35, 0.92, -0.18], [-0.35, 0.92, -0.18]],
        Make::Round => &[[0.33, 0.59, -0.30], [-0.33, 0.59, -0.30], [-0.33, 0.62, -1.01], [0.33, 0.62, -1.01]],
        Make::Square => &[[0.35, 0.56, -0.24], [-0.35, 0.56, -0.24], [-0.35, 0.59, -0.95], [0.35, 0.59, -0.95]],
        Make::Estate80 => &[[0.35, 0.56, -0.17], [-0.35, 0.56, -0.17], [-0.35, 0.59, -0.88], [0.35, 0.59, -0.88]],
        Make::Hatch => &[[0.37, 0.50, -0.51], [-0.37, 0.50, -0.51], [-0.37, 0.53, -1.25], [0.37, 0.53, -1.25]],
        Make::Estate => &[[0.38, 0.50, -0.39], [-0.38, 0.50, -0.39], [-0.38, 0.53, -1.13], [0.38, 0.53, -1.13]],
        Make::Offroad => &[[0.39, 0.59, -0.37], [-0.39, 0.59, -0.37], [-0.39, 0.62, -1.11], [0.39, 0.62, -1.11]],
        Make::Van => &[[0.41, 0.58, 0.25], [-0.41, 0.58, 0.25]],
        Make::Ambulance => &[[0.42, 0.59, 0.53], [-0.42, 0.59, 0.53]],
        Make::Lorry => &[[0.62, 1.57, 2.72], [-0.62, 1.57, 2.72]],
        Make::Bus => &[[0.62, 1.14, 4.05]],
        _ => &[[0.38, 0.50, -0.36], [-0.38, 0.50, -0.36], [-0.38, 0.53, -1.10], [0.38, 0.53, -1.10]],
    }
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
// beside a seat, on the ground
pub fn door(s: &Shown, seat: u8, left: bool) -> Option<Vec2> {
    let p = seats(s.make).get(seat as usize)?;
    let ahead = s.way();
    let left_of = Vec2::new(ahead.y, -ahead.x);
    Some(flat(s.at) + ahead * p[2] + left_of * ((s.make.sort().size.x * 0.5 + 0.42) * if left { 1.0 } else { -1.0 }))
}
// Which seat of these somebody who stands there would get on, and from which side. free: whether nobody has it. The wheel goes before the places beside it
pub fn reach<'a>(at: Vec2, l: impl Iterator<Item = &'a Shown>, free: &dyn Fn(u32, u8) -> bool) -> Option<(u32, u8, bool)> {
    let far = |s: &Shown, seat: u8, left: bool| door(s, seat, left).map(|d| d.distance(at));
    let each = |s: &'a Shown| (0..seats(s.make).len() as u8).flat_map(move |k| [(k, true), (k, false)].map(|(k, l)| (far(s, k, l).unwrap_or(9.0) + if k > 0 { 0.5 } else { 0.0 }, s.id, k, l)));
    l.filter(|s| s.speed.abs() < 0.5).flat_map(each).filter(|o| o.0 < 1.5 && free(o.1, o.2)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|o| (o.1, o.2, o.3))
}
impl Rider {
    pub fn new(car: u32, seat: u8, left: bool) -> Rider {
        Rider { car, seat, left, on: 0.0, leaves: false }
    }
    pub fn step(&mut self, dt: f32) {
        self.on = (self.on + if self.leaves { -dt } else { dt } / GETS_ON).clamp(0.0, 1.0);
    }
    // the door opens and shuts behind them
    pub fn doors(&self, s: &mut Shown) {
        let k = [[1, 0], [0, 1], [2, 3], [3, 2]][(self.seat as usize).min(3)][!self.left as usize];
        s.doors[k] = s.doors[k].max((std::f32::consts::PI * self.on).sin().max(0.0));
    }
    // their seat, and the ground beside it
    pub fn sits(&self, s: &Shown) -> (Vec3, Vec3) {
        let p = Vec3::from(seats(s.make)[self.seat as usize]);
        let d = door(s, self.seat, self.left).unwrap_or(flat(s.at));
        (s.at + s.turn * p, Vec3::new(d.x, s.at.y, d.y))
    }
    // They want to get off: once it stands. free: whether somebody can stand there. False: it goes, or there is no room on any side
    pub fn off(&mut self, s: &Shown, free: &dyn Fn(Vec2) -> bool) -> bool {
        if s.speed.abs() > 1.0 {
            return false;
        }
        let there = [self.left, !self.left].into_iter().find(|l| door(s, self.seat, *l).is_some_and(free));
        if let Some(l) = there {
            (self.left, self.leaves) = (l, true);
        }
        there.is_some()
    }
    pub fn gone(&self) -> bool {
        self.leaves && self.on <= 0.0
    }
}
impl AtWheel {
    // year: how used the horses are to motor cars
    pub fn new(s: &Shown, left: bool, year: i16) -> Option<AtWheel> {
        let drive = match s.make.sort().pull {
            Pull::Engine => Drive::Engine(Box::new(Rig::from(s)?)),
            Pull::Horses(_) => {
                let mut t = Team::new(s.make, s.at.as_dvec3(), s.way(), year)?;
                (t.rolled, t.hurt) = (s.rolled, s.hurt);
                Drive::Horses(Box::new(t))
            }
            _ => return None,
        };
        Some(AtWheel { by: Rider::new(s.id, 0, left), drive, lamps: s.lamps & cars::HEAD, paint: s.paint, worn: s.worn, horn: 0.0, gas: 0.0, held: 0.0, back: false, passed: vec![] })
    }
    pub fn make(&self) -> Make {
        match &self.drive { Drive::Engine(r) => r.make, Drive::Horses(t) => t.make }
    }
    pub fn shown(&self) -> Shown {
        let mut s = match &self.drive { Drive::Engine(r) => r.shown(self.by.car, self.paint, self.lamps), Drive::Horses(t) => t.shown(self.by.car, self.paint, self.lamps) };
        s.worn = self.worn;
        self.by.doors(&mut s);
        s
    }
    pub fn vel(&self) -> Vec3 {
        match &self.drive { Drive::Engine(r) => r.vel, Drive::Horses(t) => t.vel() }
    }
    pub fn speed(&self) -> f32 {
        match &self.drive { Drive::Engine(r) => r.speed(), Drive::Horses(t) => t.speed }
    }
    // A step. blocks: what stands within that far of a place. Gives what it ran into
    pub fn step(&mut self, h: &Hands, w: &Around, blocks: &dyn Fn(Vec2, f32) -> Vec<Block>, dt: f32) -> Vec<Hit> {
        self.by.step(dt);
        self.horn = (self.horn - dt).max(0.0);
        // (whoever does not sit has no hand on it, and it does not roll away)
        let h = if self.by.on < 1.0 { Hands { hand: true, ..Default::default() } } else { *h };
        self.held = if h.gas < -0.5 { self.held + dt } else { 0.0 };
        let mut hits = vec![];
        match &mut self.drive {
            Drive::Engine(r) => {
                r.step(&Asks { gas: h.gas, steer: h.wheel, hand: h.hand }, w, dt);
                let f = r.foot();
                let near = r.make.sort().size.z * 0.5 + 1.5 + r.vel.length() * dt;
                hits.extend(blocks(Vec2::new(f.x as f32, f.z as f32), near).iter().filter_map(|b| r.meet(b, dt)));
                hits.extend(r.ground);
            }
            Drive::Horses(t) => {
                // a press is one gait; the brake held is whoa
                let (up, down) = (h.gas > 0.5 && self.gas <= 0.5, h.gas < -0.5 && self.gas >= -0.5);
                self.back = h.gas < -0.5 && (self.back || down && t.speed.abs() < 0.05);
                t.step(&Reins { faster: up, slower: down, stop: h.hand || self.held > 0.5, back: self.back, steer: h.wheel }, w, dt);
                hits.extend(blocks(Vec2::new(t.at.x as f32, t.at.z as f32), t.make.sort().size.z * 0.5 + 2.0).iter().filter_map(|b| t.meet(b, dt)));
            }
        }
        self.gas = h.gas;
        hits.iter_mut().for_each(|x| x.vehicle = self.by.car);
        hits
    }
    // It is free to move: a motor car, or something that a motor car can push
    pub fn rig(&mut self) -> Option<&mut Rig> {
        match &mut self.drive { Drive::Engine(r) => Some(r), _ => None }
    }
    // into another motor car that is free to move as well, number `id`
    pub fn crash(&mut self, id: u32, o: &mut Rig, dt: f32) -> Option<Hit> {
        let h = self.rig()?.crash(o, dt)?;
        Some(Hit { vehicle: self.by.car, what: Struck::Vehicle(id), ..h })
    }
    // something of so many kilos ran into it
    pub fn struck(&mut self, h: &Hit, kg: f32) {
        match &mut self.drive {
            Drive::Engine(r) => r.struck(h.at, h.way, h.speed, kg),
            Drive::Horses(t) => {
                let (ahead, right) = (h.way.dot(t.way()), h.way.dot(t.way().perp()));
                let side = if ahead.abs() > right.abs() { (ahead > 0.0) as usize } else { 2 + (right > 0.0) as usize };
                t.struck(h.speed * kg.min(t.weight()), side);
            }
        }
    }
    pub fn bolts(&self) -> bool {
        matches!(&self.drive, Drive::Horses(t) if t.bolting())
    }
    // Horses see and hear what goes by: each motor car once, and every horn
    pub fn hears<'a>(&mut self, near: impl Iterator<Item = &'a Shown>, horns: &[Vec2], dt: f32) {
        let Drive::Horses(t) = &mut self.drive else { return };
        let at = Vec2::new(t.at.x as f32, t.at.z as f32);
        self.passed.iter_mut().for_each(|p| p.1 -= dt);
        self.passed.retain(|p| p.1 > 0.0);
        for s in near.filter(|s| s.make.engine() && s.speed.abs() > 3.0) {
            let far = flat(s.at).distance(at);
            if far < 9.0 && self.passed.iter().all(|p| p.0 != s.id) {
                t.frighten(PASSES, far);
                self.passed.push((s.id, 8.0));
            }
        }
        horns.iter().for_each(|h| t.frighten(HORN, h.distance(at)));
    }
    pub fn off(&mut self, free: &dyn Fn(Vec2) -> bool) -> bool {
        let gets = self.by.off(&self.shown(), free);
        if let (true, Drive::Horses(t)) = (gets, &mut self.drive) {
            t.wants = Gait::Stand;
        }
        gets
    }
    pub fn light(&mut self) {
        self.lamps ^= cars::HEAD;
    }
}
// another vehicle as something to run into
pub fn block(b: &Bulk, s: &Shown) -> Block {
    let v = s.way() * s.speed;
    Block { at: b.at.as_dvec2(), way: b.way, half: b.half, low: b.low, high: b.high, what: Struck::Vehicle(s.id), holds: f32::MAX, kg: s.make.sort().kg, vel: v }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::{Road, Under};
    use crate::fleet::{boxes, Fleet};
    use glam::{DVec2, Quat};
    // a street 14 m wide that turns to the right twice. Along it: a place every metre and the way it goes there
    fn course() -> Vec<(Vec2, Vec2)> {
        let (mut p, mut a, mut o) = (Vec2::ZERO, 0.0f32, vec![]);
        for m in 0..640 {
            // (corners of 9 m)
            if (200..214).contains(&m) || (420..434).contains(&m) { a += std::f32::consts::FRAC_PI_2 / 14.0 }
            let w = Vec2::new(-a.sin(), a.cos());
            p += w;
            o.push((p, w));
        }
        o
    }
    // They step up to it, drive 600 m among others, park and get down
    fn drives(m: Make, year: i16, dt: f32) -> (Vec2, f32, f32) {
        let l = course();
        let setts = |_: DVec2| Under { y: 0.0, what: if year < 1930 { Road::Setts } else { Road::Asphalt } };
        let w = Around { ground: &setts, wet: 0.0, frost: false };
        let mut f = Fleet::default();
        f.put(Shown::new(7, m, 0, Vec3::new(l[4].0.x, 0.0, l[4].0.y), cars::towards(l[4].1)));
        // others come towards them on the other side, and stand at the kerb
        let right = |w: Vec2| Vec2::new(-w.y, w.x);
        let others = |t: f32| -> Vec<Shown> {
            (0..12).map(|k| {
                let stands = k % 3 == 0;
                let at = if stands { 40.0 + k as f32 * 45.0 } else { 600.0 - (t * 2.6 + k as f32 * 70.0).rem_euclid(560.0) };
                let (p, w) = l[at as usize];
                let (p, w) = if stands { (p + right(w) * 2.9, w) } else { (p - right(w) * 3.4, -w) };
                let mut s = Shown::new(100 + k, if year < 1930 { Make::Cart } else { Make::Hatch }, 0, Vec3::new(p.x, 0.0, p.y), cars::towards(w));
                s.speed = if stands { 0.0 } else { 2.6 };
                s
            }).collect()
        };
        let me = door(f.get(7).unwrap(), 0, true).unwrap() + Vec2::new(0.3, 0.2);
        let (id, seat, left) = reach(me, f.near(me, 9.0), &|_, _| true).unwrap();
        assert_eq!((id, seat, left), (7, 0, true));
        let mut at = AtWheel::new(&f.take(7).unwrap(), left, year).unwrap();
        let (mut t, mut on, mut off, mut fastest, mut stops) = (0.0f32, 4usize, 0.0f32, 0.0f32, false);
        while !at.by.gone() {
            f.says(others(t), &[Vec2::ZERO], dt, &|_| 0.0);
            let s = at.shown();
            let p = flat(s.at);
            while on + 1 < l.len() && (l[on].0 - p).dot(l[on].1) < 0.0 { on += 1 }
            let v = at.speed();
            // they look ahead as far as they go in a second
            let to = l[(on + 3 + (v * 0.9) as usize).min(l.len() - 1)].0 - p;
            let ahead = s.way();
            let wheel = (ahead.perp_dot(to.normalize_or(ahead)) * 2.6).clamp(-1.0, 1.0);
            let corner = (0..70usize).step_by(2).any(|k| on + k < 434 && [(200..214), (420..434)].iter().any(|c| c.contains(&(on + k))) && (v * v / 2.6) > k as f32);
            let most = (2.4 * (606 - on.min(606)) as f32).sqrt().min(if corner { 4.0 } else { 12.0 });
            stops |= on > 604;
            let gas = if stops { if v > 0.1 { -1.0 } else { 0.0 } } else if v < most { if m.drawn_by_horses() && (t * 2.0) as i32 % 2 == 0 || v > most - 0.5 { 0.0 } else { 1.0 } } else if v > most + 0.5 { -0.8 } else { 0.0 };
            // (a trot is enough)
            let gas = if m.drawn_by_horses() && gas > 0.0 && matches!(&at.drive, Drive::Horses(t) if t.wants >= Gait::Trot) { 0.0 } else { gas };
            let hits = at.step(&Hands { wheel, gas, hand: stops && v < 0.5 }, &w, &|p, r| f.near(p, r + 4.0).flat_map(|s| boxes(s).map(|b| block(&b, s)).collect::<Vec<_>>()).collect(), dt);
            assert!(hits.is_empty(), "{m:?} after {t:.1} s at {p}: {hits:?}");
            if on < 600 { off = off.max((p - l[on].0).perp_dot(l[on].1).abs()) }
            fastest = fastest.max(v);
            if stops && v.abs() < 0.05 && !at.by.leaves { assert!(at.off(&|_| true)) }
            t += dt;
            assert!(t < 400.0, "{m:?} is not there: {p}, {on} m, {v} m/s, {gas}");
        }
        let s = at.shown();
        assert!((l[604].0 - flat(s.at)).dot(l[604].1).abs() < 14.0, "{}", s.at);
        println!("{m:?} of {year} at {:.0} a second: {t:.1} s for 600 m, {:.0} km/h at the most, {off:.2} m beside its line at the most", 1.0 / dt, fastest * 3.6);
        f.put(s);
        (flat(s.at), t, off)
    }
    #[test]
    fn from_the_door_through_the_streets() {
        for (m, year) in [(Make::Cart, 1890), (Make::Carriage, 1895), (Make::First, 1905), (Make::Early, 1932), (Make::Saloon, 2026)] {
            let (a, t, off) = drives(m, year, 1.0 / 30.0);
            let (b, u, _) = drives(m, year, 1.0 / 144.0);
            assert!(off < 1.9, "it leaves its half of the street: {off}");
            assert!((t - u).abs() < t * 0.02 && a.distance(b) < 6.0, "{a} after {t}, {b} after {u}");
        }
    }
    #[test]
    fn off_where_there_is_room() {
        let g = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let w = Around { ground: &g, wet: 0.0, frost: false };
        let s = Shown::new(3, Make::Cart, 0, Vec3::ZERO, Quat::IDENTITY);
        let mut a = AtWheel::new(&s, true, 1890).unwrap();
        let none = |_: Vec2, _: f32| vec![];
        (0..60).for_each(|_| { a.step(&Hands::default(), &w, &none, 1.0 / 60.0); });
        let (p, _) = a.by.sits(&a.shown());
        assert!(p.distance(Vec3::new(0.0, 1.42, -0.36)) < 0.03 && a.by.on == 1.0, "{p}");
        assert!(!a.off(&|_| false) && !a.by.leaves);
        // walls on the left
        assert!(a.off(&|p| p.x < 0.0));
        (0..60).for_each(|_| { a.step(&Hands { gas: 1.0, ..Default::default() }, &w, &none, 1.0 / 60.0); });
        let (_, d) = a.by.sits(&a.shown());
        assert!(a.by.gone() && d.x < -1.0 && a.speed() == 0.0, "{d}");
        // while it goes nobody gets off
        let mut a = AtWheel::new(&s, true, 1890).unwrap();
        (0..60).for_each(|_| { a.step(&Hands::default(), &w, &none, 1.0 / 60.0); });
        (0..240).for_each(|_| { a.step(&Hands { gas: 1.0, ..Default::default() }, &w, &none, 1.0 / 60.0); });
        assert!(a.speed() > 1.4 && !a.off(&|_| true), "{}", a.speed());
        // and the place beside the driver is free while somebody has the reins
        let g = Shown::new(4, Make::Wagon, 0, Vec3::ZERO, Quat::IDENTITY);
        let d = door(&g, 0, true).unwrap();
        assert_eq!(reach(d, [g].iter(), &|_, k| k != 0).map(|r| r.1), Some(1));
        assert_eq!(reach(d + Vec2::X * 3.0, [g].iter(), &|_, _| true), None);
    }
}
