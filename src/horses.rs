// What horses pull, and how that is driven: one tells them how fast and where to, and they do it when they can. They go at a gait and change it in a
// second or two, they get out of breath, they shy. The vehicle comes behind them on its own wheels, which never slide to the side.
//   Pure rules like drive.rs, and the same places, ways and questions about the ground.
use crate::cars::{Hit, Hurt, Make, Pull, Shown};
use crate::drive::{overlap, Around, Block, Road, G};
use glam::{DVec2, DVec3, Quat, Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Gait { Stand, Walk, Trot, Canter }
impl Gait {
    pub const ALL: [Gait; 4] = [Gait::Stand, Gait::Walk, Gait::Trot, Gait::Canter];
    // of a horse with nothing behind it, m/s
    pub fn pace(self) -> f32 {
        [0.0, 1.7, 3.6, 7.0][self as usize]
    }
    // the pull it can keep up for hours, N
    fn holds(self) -> f32 {
        [800.0, 650.0, 420.0, 230.0][self as usize]
    }
}
// what it costs to roll iron tyres over it, as a part of the weight
pub fn drag(what: Road, wet: f32) -> f32 {
    let wet = wet.clamp(0.0, 1.0);
    match what {
        Road::Asphalt | Road::Slabs => 0.015,
        Road::Setts => 0.022,
        Road::Gravel => 0.034,
        Road::Earth => 0.037 + 0.037 * wet,
        Road::Grass => 0.045 + 0.035 * wet,
        Road::Mud => 0.090,
        Road::Snow => 0.050,
    }
}
pub const MOST_BEND: f32 = std::f32::consts::FRAC_PI_4; // farther the shafts and the pole do not turn
const HORSE: f32 = 480.0; // kg

#[derive(Clone, Copy, Debug)]
pub struct Harness {
    pub horses: u8,
    pub two: bool,      // two wheels: the shafts carry a part of it
    pub axles: [f32; 2], // z of the front one (of the horses' feet with two wheels) and the back one
    pub track: f32,
    pub wheels: [f32; 2],
    pub half: Vec2,     // of the box: wide, long
    pub mid: f32,       // z of its middle
    pub ahead: f32,     // z of the middle of the horses
}
pub fn harness(m: Make) -> Option<Harness> {
    let Pull::Horses(n) = m.sort().pull else { return None };
    let base = Harness { horses: n, two: false, axles: [0.0, -1.7], track: 0.70, wheels: [0.42, 0.55], half: Vec2::new(0.8, 1.4), mid: -0.9, ahead: 1.6 };
    Some(match m {
        Make::Cart => Harness { two: true, axles: [1.15, -1.25], track: 0.74, wheels: [0.66, 0.66], half: Vec2::new(0.80, 1.05), mid: -1.25, ahead: 1.10, ..base },
        Make::Wagon => Harness { axles: [-0.15, -2.45], track: 0.82, wheels: [0.46, 0.60], half: Vec2::new(0.95, 1.95), mid: -1.75, ahead: 2.45, ..base },
        Make::Carriage => Harness { axles: [0.05, -1.75], track: 0.72, wheels: [0.44, 0.56], half: Vec2::new(0.85, 1.35), mid: -1.05, ahead: 1.65, ..base },
        _ => Harness { axles: [-0.10, -1.60], track: 0.70, wheels: [0.42, 0.55], half: Vec2::new(0.80, 1.15), mid: -1.10, ahead: 1.15, ..base }, // the cab
    })
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Reins {
    pub faster: bool, // once a press: one gait up
    pub slower: bool, // one down
    pub stop: bool,   // held: they are pulled up
    pub steer: f32,   // to the right above 0
}
#[derive(Clone, Debug)]
pub struct Team {
    pub make: Make,
    pub rig: Harness,
    pub at: DVec3,    // the middle of it all on the ground
    pub yaw: f32,     // of the vehicle: 0 along +z, to the left (+x) above 0
    pub lean: Vec2,   // over its length and to its side, radians
    pub bend: f32,    // the horses against it, to the right above 0
    pub speed: f32,
    pub wants: Gait,
    pub gait: Gait,
    pub breath: f32,  // 1 rested, 0 not a step more
    pub fear: f32,    // 0 calm; from 1 on it bolts
    pub used: f32,    // to motor cars and noise, 0 never saw one, 1 does not turn its head
    pub carries: f32, // kg on board
    pub rolled: f32,
    pub stuck: bool,  // the ground holds it faster than they can pull
    pub hurt: Hurt,
    bolts: f32,       // so long they still run
    shakes: f32,
}
impl Team {
    // year: how much motor cars frighten them
    pub fn new(make: Make, at: DVec3, way: Vec2, year: i16) -> Option<Team> {
        let rig = harness(make)?;
        Some(Team {
            make, rig, at, yaw: way.x.atan2(way.y), lean: Vec2::ZERO, bend: 0.0, speed: 0.0, wants: Gait::Stand, gait: Gait::Stand, breath: 1.0, fear: 0.0, used: ((year as f32 - 1898.0) / 17.0).clamp(0.0, 1.0),
            carries: 75.0, rolled: 0.0, stuck: false, hurt: Hurt::default(), bolts: 0.0, shakes: 0.0,
        })
    }
    pub fn way(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
    pub fn turn(&self) -> Quat {
        Quat::from_rotation_y(self.yaw) * Quat::from_euler(glam::EulerRot::XYZ, self.lean.x, 0.0, self.lean.y)
    }
    pub fn vel(&self) -> Vec3 {
        let w = self.way() * self.speed;
        Vec3::new(w.x, 0.0, w.y)
    }
    pub fn shown(&self, id: u32, paint: u8, lamps: u8) -> Shown {
        let mut s = Shown::new(id, self.make, paint, self.at.as_vec3(), self.turn());
        (s.speed, s.steer, s.rolled, s.lamps, s.hurt) = (self.speed, self.bend, self.rolled, lamps, self.hurt);
        s
    }
    // Something loud or sudden, so many metres away. loud: a motor car that goes by 1, a horn or a shot 2 and more
    pub fn frighten(&mut self, loud: f32, away: f32) {
        self.fear += loud * (1.0 - self.used * 0.9) * (1.0 - away / 25.0).max(0.0);
        if self.fear > 1.0 && self.bolts <= 0.0 {
            (self.bolts, self.fear) = (3.0 + 3.0 * (1.0 - self.used), 1.0);
        }
    }
    pub fn bolting(&self) -> bool {
        self.bolts > 0.0
    }
    pub fn weight(&self) -> f32 {
        self.make.sort().kg + self.carries
    }
    pub fn step(&mut self, a: &Reins, w: &Around, dt: f32) {
        // ---- what is asked of them
        let k = self.wants as usize;
        if a.faster {
            self.wants = Gait::ALL[(k + 1).min(3)];
        }
        if a.slower {
            self.wants = Gait::ALL[k.saturating_sub(1)];
        }
        if a.stop {
            self.wants = Gait::Stand;
        }
        self.bolts = (self.bolts - dt * if a.stop { 1.6 } else { 1.0 }).max(0.0);
        self.fear = (self.fear - dt * 0.12).max(if self.bolts > 0.0 { 0.6 } else { 0.0 });
        // ---- the ground under it
        let way = self.way();
        let on = |z: f32, x: f32| { let p = way * z - way.perp() * x; let u = (w.ground)(DVec2::new(self.at.x, self.at.z) + p.as_dvec2()); (u.y, u.what) };
        let [f, b] = self.rig.axles;
        let t = self.rig.track;
        let (fr, fl, br, bl) = (on(f, -t), on(f, t), on(b, -t), on(b, t));
        let (front, back) = ((fr.0 + fl.0) * 0.5, (br.0 + bl.0) * 0.5);
        let slope = (front - back) / (f - b);
        let side = ((fl.0 + bl.0) - (fr.0 + br.0)) / (4.0 * t);
        let what = br.1;
        // ---- what they pull, and what they can
        let kg = self.weight();
        let n = self.rig.horses as f32;
        let need = kg * G * (drag(what, w.wet) + slope) + n * HORSE * G * slope;
        // (over stones it shakes too much for more than a trot; loaded they do not run)
        let mut to = if self.bolts > 0.0 { Gait::Canter } else { self.wants };
        let able = |g: Gait, breath: f32| n * g.holds() * (1.0 + 1.1 * breath);
        while to > Gait::Walk && need > able(to, self.breath * if self.bolts > 0.0 { 2.0 } else { 1.0 }) {
            to = Gait::ALL[to as usize - 1];
        }
        self.stuck = to != Gait::Stand && need > able(Gait::Walk, self.breath);
        if self.stuck || self.breath <= 0.0 && self.bolts <= 0.0 {
            to = if self.stuck { Gait::Stand } else { Gait::Walk.min(to) };
        }
        // breath: what is more than they can keep up for hours, and comes back at rest
        let long = n * to.holds();
        let work = if self.speed > 0.2 { need / long } else { 0.0 };
        let run = [0.0, 0.0, 0.10, 1.0][self.gait as usize];
        let tires = ((work - 1.0).max(0.0) * 0.022 + run * 0.011) - if work < 1.0 { (1.0 - work) * [0.030, 0.008, 0.0015, 0.0][self.gait as usize] } else { 0.0 };
        self.breath = (self.breath - tires * dt).clamp(0.0, 1.0);
        // ---- faster and slower: a gait more takes them a second or two
        let sort = self.make.sort();
        let grip = what.grip(w.wet, w.frost).max(0.25);
        let most = to.pace().min(if self.bolts > 0.0 { 7.0 } else { sort.most }) * (1.0 - 0.35 * (self.bend.abs() / MOST_BEND).powi(2));
        let most = if to == Gait::Walk { most * (1.15 - 0.4 * (need / able(Gait::Walk, 0.0)).clamp(0.0, 1.0)).min(1.0) } else { most };
        let spare = ((able(to, 1.0) * 1.3 - need) / (kg + n * HORSE)).clamp(0.25, 1.6);
        let stops = if a.stop { 2.4 } else { 1.3 } * (grip * 1.3).min(1.0);
        self.speed += (most - self.speed).clamp(-stops * dt, spare * dt);
        if self.stuck {
            self.speed = (self.speed - 2.0 * dt).max(0.0);
        }
        self.gait = match self.speed { v if v < 0.08 => Gait::Stand, v if v < 2.3 => Gait::Walk, v if v < 4.9 => Gait::Trot, _ => Gait::Canter };
        // ---- round corners: the horses go where the reins say, the vehicle follows their hands
        let v = self.speed;
        let mut steer = a.steer.clamp(-1.0, 1.0);
        if self.bolts > 0.0 {
            // they hardly listen, and run from side to side
            self.shakes += dt;
            steer = steer * 0.4 + 0.25 * (self.shakes * 1.9).sin();
        }
        // (it would tip over: 0.3 g is all a high one takes)
        let long = f - b;
        let hold = (long * 3.0 / (v * v).max(0.1)).atan().min(MOST_BEND);
        let to = steer * hold;
        self.bend += (to - self.bend).clamp(-0.9 * dt, 0.9 * dt);
        // standing they can step round to the side a little, but the vehicle does not turn without going on
        let turns = v * self.bend.tan() / long;
        let rear = DVec2::new(self.at.x, self.at.z) + (way * b).as_dvec2();
        self.yaw = (self.yaw - turns * dt + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let rear = rear + (way * v * dt).as_dvec2();
        let at = rear - (self.way() * b).as_dvec2();
        self.rolled += v * dt;
        // it lies on what is under its wheels, and trembles on stones
        let soft = 1.0 - (-dt * 14.0).exp();
        let y = back + (front - back) * (0.0 - b) / (f - b);
        let shake = what.rough() * (v / 3.0).min(1.5) * ((self.rolled * 4.1).sin() + 0.7 * (self.rolled * 9.7).sin());
        self.at = DVec3::new(at.x, self.at.y + (y as f64 + shake as f64 * 0.5 - self.at.y) * soft as f64, at.y);
        self.lean += (Vec2::new(-slope.atan(), side.atan() + shake * 0.6) - self.lean) * soft;
    }
    // Its two boxes, the vehicle and the horses: middle, along its own x, half
    fn boxes(&self) -> [(DVec2, Vec2, Vec2); 2] {
        let at = DVec2::new(self.at.x, self.at.z);
        let w = self.way();
        let h = Vec2::new((self.yaw - self.bend).sin(), (self.yaw - self.bend).cos());
        let fore = at + (w * self.rig.axles[0].min(0.2)).as_dvec2();
        let ahead = fore + (h * (self.rig.ahead - self.rig.axles[0].min(0.2))).as_dvec2();
        let right = |w: Vec2| Vec2::new(w.y, -w.x);
        [(at + (w * self.rig.mid).as_dvec2(), right(w), self.rig.half), (ahead, right(h), Vec2::new(0.34 * self.rig.horses as f32 + 0.05 * (self.rig.horses as f32 - 1.0), 1.25))]
    }
    // Horses do not run into a wall: they stop before it. What does get in the way is told
    pub fn meet(&mut self, o: &Block) -> Option<Hit> {
        let f = self.at.y as f32;
        if o.high < f + 0.35 || o.low > f + 2.0 {
            return None;
        }
        for (i, (at, way, half)) in self.boxes().into_iter().enumerate() {
            let Some((n, deep, touch)) = overlap((o.at - at).as_vec2(), way, half, o.way, o.half) else { continue };
            let v = self.way() * self.speed - o.vel;
            let fast = v.dot(n);
            if o.holds < 1200.0 && i == 0 {
                self.speed *= 0.7;
            } else {
                let out = (n * (deep + 0.002)).as_dvec2();
                self.at -= DVec3::new(out.x, 0.0, out.y);
                self.speed = (self.speed - fast.max(0.0)).max(0.0);
                if n.dot(self.way()) > 0.5 {
                    self.wants = Gait::Stand;
                }
            }
            if fast > 0.0 {
                return Some(Hit { vehicle: 0, what: o.what, speed: fast, at: Vec3::new((at.x + touch.x as f64) as f32, f + 0.9, (at.y + touch.y as f64) as f32), way: n });
            }
        }
        None
    }
    // struck by something with so much push (kg m/s)
    pub fn struck(&mut self, push: f32, side: usize) {
        self.frighten(3.0, 0.0);
        self.hurt.sides[side] = (self.hurt.sides[side] + push / 9000.0).min(1.0);
        self.hurt.dead |= self.hurt.sides[side] >= 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::Struck;
    use crate::drive::Under;
    const DT: f32 = 1.0 / 60.0;
    fn go(t: &mut Team, w: &Around, s: f32, a: impl Fn(f32) -> Reins) {
        (0..(s / DT) as usize).for_each(|i| t.step(&a(i as f32 * DT), w, DT));
    }
    fn team(m: Make, year: i16) -> Team {
        Team::new(m, DVec3::ZERO, Vec2::Y, year).unwrap()
    }
    #[test]
    fn load_and_ground_make_the_pace() {
        println!("a cart with 700 kg, asked to trot for ten minutes: m/s after 5 s, at the end; breath");
        let mut was = f32::MAX;
        for (what, wet) in [(Road::Setts, 0.0), (Road::Earth, 0.0), (Road::Mud, 0.0)] {
            let g = move |_: DVec2| Under { y: 0.0, what };
            let w = Around { ground: &g, wet, frost: false };
            let mut t = team(Make::Cart, 1905);
            t.carries = 700.0;
            t.step(&Reins { faster: true, ..Default::default() }, &w, DT);
            t.step(&Reins { faster: true, ..Default::default() }, &w, DT);
            go(&mut t, &w, 5.0, |_| Reins::default());
            let first = t.speed;
            go(&mut t, &w, 600.0, |_| Reins::default());
            let pull = t.weight() * G * drag(what, wet);
            println!("{what:?}: {pull:.0} N, {first:.1}, {:.1}, {:.2}", t.speed, t.breath);
            assert!(t.at.z as f32 <= was, "worse ground is faster");
            was = t.at.z as f32;
        }
        // far too much on it, uphill in the mud: it stands
        let g = |p: DVec2| Under { y: p.y as f32 * 0.08, what: Road::Mud };
        let w = Around { ground: &g, wet: 1.0, frost: false };
        let mut t = team(Make::Cart, 1905);
        t.carries = 1200.0;
        t.step(&Reins { faster: true, ..Default::default() }, &w, DT);
        go(&mut t, &w, 20.0, |_| Reins::default());
        assert!(t.stuck && t.speed < 0.05, "{} {}", t.speed, t.stuck);
    }
    #[test]
    fn never_faster_than_the_gait_and_never_sideways() {
        let g = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let w = Around { ground: &g, wet: 0.0, frost: false };
        for m in [Make::Cart, Make::Wagon, Make::Carriage, Make::Cab] {
            let mut t = team(m, 1905);
            let mut reached = vec![];
            for up in 0..3 {
                t.step(&Reins { faster: true, ..Default::default() }, &w, DT);
                for i in 0..60 * 8 {
                    let rear = |t: &Team| DVec2::new(t.at.x, t.at.z) + (t.way() * t.rig.axles[1]).as_dvec2();
                    let (from, way) = (rear(&t), t.way());
                    t.step(&Reins { steer: if i > 200 { 1.0 } else { 0.0 }, ..Default::default() }, &w, DT);
                    let by = (rear(&t) - from).as_vec2();
                    assert!((by.perp_dot(way)).abs() < 0.001, "{m:?} slips to the side by {}", by.perp_dot(way));
                    assert!(t.speed <= t.wants.pace() + 0.01 && t.speed <= m.sort().most + 0.01 && t.bend.abs() <= MOST_BEND + 1e-3);
                    if i == 190 { reached.push(t.speed) }
                }
                assert_eq!(t.wants as usize, up + 1);
            }
            let from = t.at;
            let mut s = 0.0;
            while t.speed > 0.05 && s < 20.0 {
                t.step(&Reins { stop: true, ..Default::default() }, &w, DT);
                s += DT;
            }
            println!("{m:?}: {reached:.1?} m/s, stands after {s:.1} s and {:.1} m", t.at.distance(from));
            assert!(s < 4.0);
        }
    }
    #[test]
    fn it_shies_at_motor_cars_until_it_knows_them() {
        let g = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let w = Around { ground: &g, wet: 0.0, frost: false };
        let mut ran = vec![];
        for year in [1890, 1903, 1908, 1915] {
            let mut t = team(Make::Cab, year);
            t.step(&Reins { faster: true, ..Default::default() }, &w, DT);
            go(&mut t, &w, 3.0, |_| Reins::default());
            t.frighten(1.7, 3.0);
            let mut most = 0.0f32;
            for _ in 0..60 * 8 {
                t.step(&Reins { stop: true, ..Default::default() }, &w, DT);
                most = most.max(t.speed);
            }
            println!("{year}: a horn from 3 m away, {most:.1} m/s, {:.1} after 8 s", t.speed);
            ran.push(most > 3.0);
            assert!(t.speed < 0.5, "it never stops again");
        }
        assert_eq!(ran, [true, true, false, false]);
    }
    #[test]
    fn it_stops_before_a_wall() {
        let g = |_: DVec2| Under { y: 0.0, what: Road::Setts };
        let w = Around { ground: &g, wet: 0.0, frost: false };
        let mut t = team(Make::Wagon, 1905);
        let wall = Block { at: DVec2::new(0.0, 30.0), way: Vec2::X, half: Vec2::new(9.0, 0.5), low: 0.0, high: 6.0, what: Struck::Wall, holds: f32::MAX, vel: Vec2::ZERO };
        (0..2).for_each(|_| t.step(&Reins { faster: true, ..Default::default() }, &w, DT));
        let mut hit = false;
        for _ in 0..60 * 30 {
            t.step(&Reins::default(), &w, DT);
            hit |= t.meet(&wall).is_some();
            let nose = t.at.z as f32 + t.rig.ahead + 1.25;
            assert!(nose < 29.6, "through the wall: {nose}");
        }
        assert!(hit && t.speed == 0.0);
    }
}
