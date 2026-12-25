// How a vehicle with an engine drives: weight on four springs, tyres that hold up to a point and then slide, an engine with gears, brakes of its time,
// and what happens when it runs into something. Pure rules: it knows the ground only through a question (`Around`), no card, no window, no clock.
//   Whoever steers says what they ask for (`Asks`), `Rig::step` moves it on. Old ones are the same rules with other numbers (`Build`): narrow tyres,
//   brakes behind only, springs that swing.
// Places in metres from the middle of the city, x to the east, y up, z to the south; a vehicle goes along its +z and its right is -x.
use crate::cars::{self, ran, Hit, Hurt, Make, Pull, Shown, Struck};
use glam::{DVec2, DVec3, Quat, Vec2, Vec3};

pub const G: f32 = 9.81;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asks {
    pub gas: f32,   // 1: all of it; below 0 the brake, and once it stands, backwards
    pub steer: f32, // to the right above 0
    pub hand: bool, // the handbrake
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Road { Asphalt, Slabs, Setts, Earth, Gravel, Grass, Mud, Snow, Water }
impl Road {
    // how well rubber holds on it, dry and wet
    pub fn grip(self, wet: f32, frost: bool) -> f32 {
        let (dry, soaked) = match self {
            Road::Asphalt => (1.0, 0.72),
            Road::Slabs => (0.92, 0.62),
            Road::Setts => (0.75, 0.50),
            Road::Earth => (0.62, 0.38),
            Road::Gravel => (0.58, 0.50),
            Road::Grass => (0.55, 0.33),
            Road::Mud => (0.38, 0.32),
            Road::Snow => (0.28, 0.24),
            Road::Water => (0.30, 0.30),
        };
        let g = dry + (soaked - dry) * wet.clamp(0.0, 1.0);
        if frost && wet > 0.1 { g.min(0.35) } else { g }
    }
    // what it costs to roll over it, as a part of the weight
    pub fn drag(self, wet: f32) -> f32 {
        match self {
            Road::Asphalt | Road::Slabs => 0.012,
            Road::Setts => 0.025,
            Road::Gravel => 0.035,
            Road::Earth => 0.045 + 0.055 * wet.clamp(0.0, 1.0),
            Road::Grass => 0.06 + 0.03 * wet.clamp(0.0, 1.0),
            Road::Mud => 0.12,
            Road::Snow => 0.035,
            Road::Water => 0.35,
        }
    }
    // how uneven it is, metres
    pub fn rough(self) -> f32 {
        match self { Road::Asphalt => 0.0, Road::Slabs => 0.001, Road::Setts => 0.006, Road::Earth => 0.012, Road::Gravel => 0.007, Road::Grass => 0.02, Road::Mud => 0.02, Road::Snow => 0.004, Road::Water => 0.0 }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Under {
    pub y: f32,
    pub what: Road,
}
pub struct Around<'a> {
    pub ground: &'a dyn Fn(DVec2) -> Under,
    pub wet: f32, // 0 dry, 1 soaked
    pub frost: bool,
}
impl Around<'_> {
    // the ground with its little bumps: always the same ones in the same place
    fn at(&self, p: DVec2) -> Under {
        let mut u = (self.ground)(p);
        let r = u.what.rough();
        if r > 0.0 {
            let (x, z) = ((p.x * 1.7).rem_euclid(4096.0) as f32, (p.y * 1.7).rem_euclid(4096.0) as f32);
            u.y += r * ((x * 3.1).sin() * (z * 2.7).cos() + 0.6 * (x * 7.3 + z * 1.1).sin() * (z * 6.1).sin());
        }
        u
    }
}

// ---- what a make is made of
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Drives { Front, Back, All }
#[derive(Clone, Copy, Debug)]
pub struct Build {
    pub kg: f32,
    pub size: Vec3,      // wide, high, long
    pub heart: Vec3,     // its middle of weight, over the ground in the middle of it
    pub axles: [f32; 2], // z of the front and the back one
    pub track: f32,      // from the middle to the wheels
    pub wheel: f32,
    pub swing: f32,      // how often the body swings on its springs in a second
    pub damp: [f32; 2],  // of what would stop that at once: pressed in, let out
    pub bar: f32,        // stiffness against leaning, as a part of the springs
    pub travel: f32,
    pub lock: f32,       // how far the front wheels turn
    pub kw: f32,
    pub turns: [f32; 3], // of the engine a minute: idling, where it pulls best, the most
    pub gears: &'static [f32],
    pub back: f32,       // the gear for going backwards
    pub last: f32,
    pub shift: f32,      // seconds a change of gear takes
    pub drives: Drives,
    pub brakes: [f32; 2], // of its weight, front and back
    pub tyre: f32,       // against a good one of today
    pub peak: [f32; 2],  // slip at which it holds best: along, across (tangent)
    pub air: f32,        // how large it is to the wind, m2
    pub helps: bool,     // brakes and gas do not let the wheels slide
}
pub fn build(m: Make) -> Option<Build> {
    let s = m.sort();
    if s.pull != Pull::Engine {
        return None;
    }
    let base = Build {
        kg: s.kg, size: s.size, heart: Vec3::new(0.0, 0.53, 0.10), axles: [1.41, -1.41], track: 0.78, wheel: 0.33, swing: 1.45, damp: [0.24, 0.42], bar: 0.55, travel: 0.11, lock: 0.64, kw: 90.0, turns: [850.0, 4000.0, 6400.0],
        gears: &[3.6, 2.1, 1.4, 1.03, 0.82], back: 3.5, last: 3.9, shift: 0.22, drives: Drives::Front, brakes: [0.80, 0.34], tyre: 1.0, peak: [0.10, 0.14], air: 0.66, helps: true,
    };
    Some(match m {
        Make::First => Build { heart: Vec3::new(0.0, 0.72, -0.10), axles: [0.98, -0.98], track: 0.60, wheel: 0.40, swing: 2.0, damp: [0.10, 0.12], bar: 0.0, travel: 0.09, lock: 0.55, kw: 9.0, turns: [400.0, 900.0, 1500.0], gears: &[3.4, 1.8, 1.0], back: 3.8, last: 5.2, shift: 0.9, drives: Drives::Back, brakes: [0.0, 0.34], tyre: 0.58, peak: [0.14, 0.20], air: 1.5, helps: false, ..base },
        Make::Tourer => Build { heart: Vec3::new(0.0, 0.70, -0.05), axles: [1.38, -1.32], track: 0.68, wheel: 0.385, swing: 1.8, damp: [0.12, 0.16], bar: 0.1, travel: 0.10, lock: 0.58, kw: 19.0, turns: [450.0, 1300.0, 2300.0], gears: &[3.3, 1.75, 1.0], back: 4.0, last: 4.3, shift: 0.75, drives: Drives::Back, brakes: [0.0, 0.42], tyre: 0.64, peak: [0.13, 0.19], air: 1.45, helps: false, ..base },
        Make::Early => Build { heart: Vec3::new(0.0, 0.66, -0.03), axles: [1.42, -1.33], track: 0.69, wheel: 0.355, swing: 1.65, damp: [0.16, 0.24], bar: 0.2, travel: 0.11, lock: 0.60, kw: 32.0, turns: [550.0, 1900.0, 3500.0], gears: &[3.2, 1.7, 1.0], back: 3.9, last: 4.6, shift: 0.55, drives: Drives::Back, brakes: [0.38, 0.30], tyre: 0.76, peak: [0.12, 0.17], air: 1.15, helps: false, ..base },
        Make::OldVan => Build { heart: Vec3::new(0.0, 0.76, -0.15), axles: [1.38, -1.32], track: 0.75, wheel: 0.365, swing: 1.8, damp: [0.14, 0.2], bar: 0.15, travel: 0.11, lock: 0.60, kw: 22.0, turns: [500.0, 1600.0, 2900.0], gears: &[3.6, 1.8, 1.0], back: 4.0, last: 5.0, shift: 0.65, drives: Drives::Back, brakes: [0.30, 0.30], tyre: 0.70, peak: [0.13, 0.18], air: 1.75, helps: false, ..base },
        Make::OldLorry => Build { heart: Vec3::new(0.0, 0.92, -0.45), axles: [2.05, -1.75], track: 0.82, wheel: 0.45, swing: 1.9, damp: [0.15, 0.2], bar: 0.2, travel: 0.12, lock: 0.58, kw: 38.0, turns: [450.0, 1200.0, 2300.0], gears: &[5.2, 2.9, 1.65, 1.0], back: 5.5, last: 6.2, shift: 0.9, drives: Drives::Back, brakes: [0.18, 0.32], tyre: 0.68, peak: [0.13, 0.18], air: 2.9, helps: false, ..base },
        Make::Round => Build { heart: Vec3::new(0.0, 0.55, 0.02), axles: [1.30, -1.24], track: 0.66, wheel: 0.33, swing: 1.35, damp: [0.2, 0.3], bar: 0.3, kw: 36.0, turns: [650.0, 2400.0, 4600.0], gears: &[3.7, 2.2, 1.45, 1.0], back: 3.8, last: 4.2, shift: 0.4, drives: Drives::Back, brakes: [0.50, 0.34], tyre: 0.84, peak: [0.11, 0.155], air: 0.95, helps: false, ..base },
        Make::Square => Build { heart: Vec3::new(0.0, 0.53, 0.12), axles: [1.32, -1.24], track: 0.70, wheel: 0.305, kw: 58.0, turns: [800.0, 3300.0, 5900.0], shift: 0.3, brakes: [0.68, 0.34], tyre: 0.92, peak: [0.105, 0.148], air: 0.78, helps: false, ..base },
        Make::Estate80 => Build { heart: Vec3::new(0.0, 0.55, 0.05), axles: [1.38, -1.30], track: 0.70, wheel: 0.31, kw: 66.0, turns: [800.0, 3300.0, 5800.0], shift: 0.3, brakes: [0.66, 0.36], tyre: 0.92, peak: [0.105, 0.148], air: 0.82, helps: false, drives: Drives::Back, ..base },
        Make::Hatch => Build { heart: Vec3::new(0.0, 0.53, 0.14), axles: [1.21, -1.35], track: 0.76, wheel: 0.315, kw: 78.0, ..base },
        Make::Estate => Build { axles: [1.48, -1.27], track: 0.79, wheel: 0.325, kw: 110.0, last: 3.6, ..base },
        Make::Offroad => Build { heart: Vec3::new(0.0, 0.64, 0.06), axles: [1.40, -1.26], track: 0.81, wheel: 0.365, kw: 125.0, swing: 1.55, bar: 0.7, travel: 0.15, drives: Drives::All, air: 0.92, last: 4.1, ..base },
        Make::Van => Build { heart: Vec3::new(0.0, 0.78, 0.15), axles: [1.755, -1.465], track: 0.86, wheel: 0.345, kw: 100.0, turns: [750.0, 2400.0, 4300.0], gears: &[4.1, 2.3, 1.4, 1.0, 0.78], last: 4.0, brakes: [0.68, 0.38], drives: Drives::Back, air: 1.55, tyre: 0.92, ..base },
        Make::Taxi => Build { axles: [1.48, -1.34], kw: 105.0, last: 3.6, ..base },
        Make::Police => Build { axles: [1.48, -1.34], kw: 170.0, last: 3.4, drives: Drives::Back, bar: 0.8, tyre: 1.06, brakes: [0.86, 0.36], ..base },
        Make::Ambulance => Build { heart: Vec3::new(0.0, 0.95, 0.05), axles: [1.95, -1.70], track: 0.86, wheel: 0.35, kw: 125.0, turns: [750.0, 2300.0, 4200.0], gears: &[4.4, 2.5, 1.5, 1.0, 0.76], last: 4.1, brakes: [0.66, 0.40], drives: Drives::Back, air: 2.6, tyre: 0.92, bar: 0.9, ..base },
        Make::Lorry => Build { heart: Vec3::new(0.0, 1.05, -0.2), axles: [2.65, -1.95], track: 0.98, wheel: 0.47, swing: 1.6, bar: 0.9, travel: 0.13, lock: 0.75, kw: 150.0, turns: [600.0, 1400.0, 2500.0], gears: &[7.0, 4.1, 2.5, 1.6, 1.0, 0.76], back: 7.0, last: 5.4, shift: 0.45, brakes: [0.32, 0.32], drives: Drives::Back, air: 4.4, tyre: 0.80, ..base },
        Make::Bus => Build { heart: Vec3::new(0.0, 1.05, -0.4), axles: [2.95, -2.85], track: 1.03, wheel: 0.48, swing: 1.3, bar: 0.9, travel: 0.13, lock: 0.85, kw: 200.0, turns: [600.0, 1300.0, 2300.0], gears: &[6.0, 3.4, 2.0, 1.35, 1.0, 0.8], back: 6.0, last: 6.0, shift: 0.35, brakes: [0.33, 0.33], drives: Drives::Back, air: 5.0, tyre: 0.80, ..base },
        _ => Build { axles: [1.48, -1.34], kw: 120.0, last: 3.5, drives: Drives::Back, ..base }, // the saloon of today
    })
}
impl Build {
    // of the engine at so many turns a minute, Nm
    pub fn torque(&self, rpm: f32) -> f32 {
        let [idle, best, most] = self.turns;
        // what is told is its power near the most turns
        let t = self.kw * 1000.0 / (most * 0.90 * std::f32::consts::TAU / 60.0) * 1.18;
        if rpm < best {
            t * (0.62 + 0.38 * ((rpm - idle * 0.5) / (best - idle * 0.5)).clamp(0.0, 1.0).sqrt())
        } else if rpm < most {
            let u = (rpm - best) / (most - best);
            t * (1.0 - 0.20 * u * u - 0.06 * u)
        } else {
            t * (0.74 - (rpm - most) / (most * 0.05)).clamp(0.0, 0.74)
        }
    }
    fn long(&self) -> f32 {
        self.axles[0] - self.axles[1]
    }
    // where a wheel is when it stands still, from the middle of the vehicle on the ground
    pub fn wheel_at(&self, k: usize) -> Vec3 {
        Vec3::new(if k % 2 == 0 { -self.track } else { self.track }, self.wheel, self.axles[k / 2])
    }
    // what one wheel carries at rest, kg
    fn share(&self, k: usize) -> f32 {
        let f = (self.heart.z - self.axles[1]) / self.long();
        self.kg * 0.5 * if k < 2 { f } else { 1.0 - f }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel {
    pub sunk: f32,  // higher in the body than at rest, m
    pub spin: f32,  // rad/s
    pub turned: f32,
    pub bent: Vec2, // the tyre against the road, along and across: it is a spring as well
    pub load: f32,  // N
    pub slides: f32, // 1: at its best; more: it slides
    pub on: bool,
    pub road: Option<Road>,
}
#[derive(Clone, Debug)]
pub struct Rig {
    pub make: Make,
    pub build: Build,
    pub at: DVec3, // its middle of weight
    pub turn: Quat,
    pub vel: Vec3,
    pub spin: Vec3, // rad/s, in the world
    pub wheels: [Wheel; 4],
    pub gear: i8,   // -1 backwards, 1 the first
    pub rpm: f32,
    pub gas: f32,   // as the engine gets it
    pub brake: f32,
    pub steer: f32, // of the front wheels, radians, to the right above 0
    pub shifting: f32,
    pub running: bool,
    pub hurt: Hurt,
    pub leak: f32,  // seconds since the radiator was broken
    pub carries: f32, // kg on board
    pub jolt: f32,  // of the last step: how hard it was shaken, m/s2
    pub ground: Option<Hit>, // the ground itself stopped it in the last step: a wall that holds up the land, the bank of a pond
    held: bool,     // no foot on any pedal, and it stands
    wet: f32,       // seconds it has stood in water
}
const EDGE: f32 = 0.35; // a step in the ground as high as that is a wall
// something that stands in the way: a box, upright
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub at: DVec2,
    pub way: Vec2,  // along its own x
    pub half: Vec2,
    pub low: f32,
    pub high: f32,
    pub what: Struck,
    pub holds: f32, // the push (kg m/s) at which it breaks off; a wall: f32::MAX
    pub kg: f32,    // of what is free to move, as other vehicles are; f32::MAX: it stands fast
    pub vel: Vec2,
}
fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
impl Rig {
    pub fn new(make: Make, at: DVec3, way: Vec2) -> Option<Rig> {
        let build = build(make)?;
        let turn = cars::towards(way);
        Some(Rig {
            make, build, at: at + (turn * build.heart).as_dvec3(), turn, vel: Vec3::ZERO, spin: Vec3::ZERO, wheels: Default::default(), gear: 1, rpm: build.turns[0], gas: 0.0, brake: 0.0, steer: 0.0,
            shifting: 0.0, running: true, hurt: Hurt::default(), leak: 0.0, carries: 0.0, jolt: 0.0, ground: None, held: false, wet: 0.0,
        })
    }
    // out of the traffic or from beside the kerb: it goes on as it went
    pub fn from(s: &Shown) -> Option<Rig> {
        let mut r = Rig::new(s.make, s.at.as_dvec3(), s.way())?;
        r.turn = s.turn;
        r.at = s.at.as_dvec3() + (s.turn * r.build.heart).as_dvec3();
        r.vel = s.turn * Vec3::Z * s.speed;
        r.hurt = s.hurt;
        r.running = !s.hurt.dead;
        for w in &mut r.wheels {
            w.spin = s.speed / r.build.wheel;
            w.turned = s.rolled / r.build.wheel;
        }
        if let Some(k) = r.build.gears.iter().position(|g| s.speed / r.build.wheel * g * r.build.last * 9.55 < r.build.turns[2] * 0.6) {
            r.gear = k as i8 + 1;
        }
        Some(r)
    }
    // the middle of it on the ground
    pub fn foot(&self) -> DVec3 {
        self.at - (self.turn * self.build.heart).as_dvec3()
    }
    pub fn ahead(&self) -> Vec3 {
        self.turn * Vec3::Z
    }
    pub fn speed(&self) -> f32 {
        self.vel.dot(self.ahead())
    }
    pub fn shown(&self, id: u32, paint: u8, lamps: u8) -> Shown {
        let mut s = Shown::new(id, self.make, paint, self.foot().as_vec3(), self.turn);
        (s.speed, s.steer, s.hurt) = (self.speed(), self.steer, self.hurt);
        s.rolled = self.wheels[2].turned * self.build.wheel;
        s.sunk = self.wheels.map(|w| w.sunk);
        s.lamps = lamps | if self.brake > 0.05 { cars::BRAKE } else { 0 } | if self.gear < 0 { cars::BACK } else { 0 };
        s
    }
    fn point(&self, local: Vec3) -> Vec3 {
        self.turn * (local - self.build.heart)
    }
    fn mass(&self) -> f32 {
        self.build.kg + self.carries
    }
    // how hard it is to turn, about its three axes, as 1 / that
    fn inertia(&self) -> Vec3 {
        let (s, m) = (self.build.size, self.mass());
        let i = Vec3::new(s.y * s.y * 0.7 + s.z * s.z * 0.84, s.x * s.x + s.z * s.z * 0.90, s.x * s.x * 0.9 + s.y * s.y * 0.7) * m / 12.0;
        1.0 / i
    }
    // a push at a place, counted from the middle of weight
    pub fn kick(&mut self, at: Vec3, push: Vec3) {
        self.vel += push / self.mass();
        let t = self.turn.inverse() * at.cross(push);
        self.spin += self.turn * (t * self.inertia());
    }
    pub fn vel_at(&self, at: Vec3) -> Vec3 {
        self.vel + self.spin.cross(at)
    }

    pub fn step(&mut self, a: &Asks, w: &Around, dt: f32) {
        let was = self.vel;
        let n = (dt * 240.0).ceil().max(1.0) as usize;
        self.steers(a, w, dt);
        self.pedals(a, dt);
        self.ground = None;
        let h = dt / n as f32;
        let mut far = 0.0;
        for i in 1..=n {
            self.part(a, w, h);
            // (fast ones would be deep in a bank before the picture ends)
            far += self.vel.length() * h;
            if far > 0.25 || i == n {
                let hit = self.bank(w, far);
                self.ground = self.ground.or(hit);
                far = 0.0;
            }
        }
        self.jolt = (self.vel - was).length() / dt.max(1e-4);
        // an engine that stands in water drowns
        let deep = self.wheels[..2].iter().all(|w| w.road == Some(Road::Water));
        self.wet = if deep { self.wet + dt } else { 0.0 };
        if self.wet > 2.0 {
            self.hurt.dead = true;
        }
        if self.hurt.sides[0] > 0.6 && self.running {
            self.leak += dt * (0.4 + self.gas);
            if self.leak > 120.0 {
                self.hurt.dead = true;
            }
        }
        if self.hurt.dead {
            self.running = false;
        }
    }
    // The wheel turns as fast as hands do. The front tyres are never turned farther across their way than they can hold, and as soon as the back
    // comes round they go with it: that is what catches a slide
    fn steers(&mut self, a: &Asks, w: &Around, dt: f32) {
        let b = &self.build;
        let v = self.speed();
        let grip = self.wheels.iter().filter_map(|w| w.road).map(|r| r.grip(w.wet, w.frost)).fold(1.0f32, f32::min) * b.tyre;
        let mut to = a.steer.clamp(-1.0, 1.0);
        to *= to.abs().powf(0.3);
        if v > 3.0 {
            // the bend that uses three quarters of the grip at this speed, and what the tyres need to hold it
            let bend = (b.long() * G * grip * 0.86 / (v * v)).atan() + b.peak[1] * 0.80;
            let front = self.turn.inverse() * self.vel_at(self.point(Vec3::new(0.0, 0.3, b.axles[0])));
            // (to the right is -x)
            let slide = (-front.x).atan2(front.z.max(0.5));
            let most = b.peak[1].atan() * 1.15;
            let k = ((v - 3.0) / 5.0).min(1.0);
            let want = to * bend.min(b.lock) + slide * 0.30 * k * (1.0 - to.abs());
            let (lo, hi) = (slide - most, slide + most);
            let held = want.clamp(lo.min(hi), hi);
            to = want + (held - want) * k;
        } else {
            to *= b.lock;
        }
        let to = to.clamp(-b.lock, b.lock) + (self.hurt.sides[2] - self.hurt.sides[3]) * 0.03;
        // back to the middle hands are faster, and the fastest when they catch a slide
        let slip = { let l = self.turn.inverse() * self.vel; (-l.x).atan2(l.z.abs().max(1.0)) };
        let catches = v > 3.0 && slip.abs() > 0.10 && (to - self.steer) * slip > 0.0;
        let fast = if catches { 5.0 } else if to.abs() < self.steer.abs() { 2.6 } else { 1.5 } * b.lock / 0.64 / (1.0 + v.abs() * 0.012);
        self.steer += (to - self.steer).clamp(-fast * dt, fast * dt);
        // forgiving: once the handbrake is off, turning faster than the front wheels ask for dies away by itself
        if !a.hand && v > 3.0 && self.wheels.iter().filter(|w| w.on).count() > 2 {
            let asks = -v * self.steer.tan() / b.long();
            let most = G * grip / v.max(4.0);
            let more = self.spin.y - asks.clamp(-most, most);
            if more * self.spin.y > 0.0 {
                self.spin.y -= more * (1.0 - (-dt * 1.6 * grip).exp());
            }
        }
    }
    fn pedals(&mut self, a: &Asks, dt: f32) {
        let v = self.speed();
        let want = a.gas.clamp(-1.0, 1.0);
        let (mut gas, mut brake) = (0.0, 0.0);
        // (Slowly rolling the wrong way it gets brake and gas together: with the brake alone it would never get away on a hill)
        let both = |v: f32| (((v - 0.6) / 2.0).clamp(0.0, 1.0), 1.0 - ((v - 2.0) / 1.0).clamp(0.0, 1.0));
        if want < 0.0 {
            if v > 2.5 { brake = -want } else {
                let (b, g) = both(v);
                (self.gear, gas, brake) = (-1, -want * g, -want * b);
            }
        } else if want > 0.0 {
            let (b, g) = both(-v);
            (gas, brake) = (want * g, want * b);
            if self.gear < 0 { self.gear = 1 }
        }
        // nobody rolls away without having asked for it: what the brakes of the old ones cannot hold the handbrake does
        self.held = want == 0.0 && v.abs() < if self.held { 0.8 } else { 0.4 };
        if self.held {
            brake = 0.3;
        }
        // a foot is not a switch
        let to = |x: &mut f32, y: f32, up: f32, down: f32| *x += (y - *x).clamp(-dt / down, dt / up);
        to(&mut self.gas, gas, 0.18, 0.10);
        to(&mut self.brake, brake, 0.14, 0.08);
        // gears change by themselves
        let b = self.build;
        self.shifting = (self.shifting - dt).max(0.0);
        if self.gear > 0 && self.shifting <= 0.0 {
            let g = self.gear as usize - 1;
            let on = |g: usize| v.max(0.0) / b.wheel * b.gears[g] * b.last * 9.55;
            let slides = self.driven().iter().any(|k| self.wheels[*k].slides > 1.6);
            let up = b.turns[1] * 0.75 + (b.turns[2] * 0.95 - b.turns[1] * 0.75) * self.gas;
            if g + 1 < b.gears.len() && on(g) > up && !slides {
                (self.gear, self.shifting) = (self.gear + 1, b.shift);
            } else if g > 0 && on(g - 1) < (b.turns[1] * 0.60 + (b.turns[2] * 0.62 - b.turns[1] * 0.60) * self.gas) {
                (self.gear, self.shifting) = (self.gear - 1, b.shift * 0.7);
            }
        }
    }
    fn driven(&self) -> &'static [usize] {
        match self.build.drives { Drives::Front => &[0, 1], Drives::Back => &[2, 3], Drives::All => &[0, 1, 2, 3] }
    }
    // the turning force the engine sends to all driven wheels together
    fn pulls(&mut self, dt: f32) -> f32 {
        let b = self.build;
        let d = self.driven();
        let ratio = if self.gear < 0 { -b.back } else { b.gears[self.gear as usize - 1] } * b.last;
        let turns = d.iter().map(|k| self.wheels[*k].spin).sum::<f32>() / d.len() as f32 * ratio * 9.55;
        // below that the clutch slips and the engine runs freer than the wheels
        let free = b.turns[0] + self.gas * (b.turns[1] * 0.75 - b.turns[0]).max(0.0);
        let to = if !self.running { 0.0 } else if self.shifting > 0.0 { b.turns[0].max(turns * 0.85) } else { turns.max(free) };
        self.rpm += (to - self.rpm) * (1.0 - (-dt * 14.0).exp());
        if !self.running || self.shifting > 0.0 {
            return 0.0;
        }
        let push = b.torque(self.rpm) * self.gas;
        // the engine holds back without gas
        let hold = if turns > b.turns[0] * 1.1 { b.torque(b.turns[1]) * 0.16 * (turns / b.turns[2]).min(1.2) * (1.0 - self.gas) } else { 0.0 };
        (push - hold) * ratio * 0.88
    }
    fn part(&mut self, a: &Asks, w: &Around, dt: f32) {
        let b = self.build;
        let m = self.mass();
        let up = self.turn * Vec3::Y;
        let mut force = Vec3::new(0.0, -m * G, 0.0);
        let mut twist = Vec3::ZERO;
        // the wind, and what it costs to push it aside
        force -= self.vel * self.vel.length() * (0.6 * b.air);
        let drive = self.pulls(dt);
        let d = self.driven();
        let stiff = |k: usize| b.share(k) * (std::f32::consts::TAU * b.swing).powi(2);
        // ---- how far each wheel is pushed into the body: a round wheel feels the ground at nine points
        let mut feel = [(0.0f32, 0.0f32, None); 4];
        for k in 0..4 {
            let mid = self.point(b.wheel_at(k));
            let steer = if k < 2 { self.steer } else { 0.0 };
            let way = self.turn * (Quat::from_rotation_y(-steer) * Vec3::Z);
            let flat = Vec2::new(way.x, way.z).normalize_or(Vec2::Y);
            let c = self.at + mid.as_dvec3();
            let rest = b.share(k) * G / stiff(k);
            let (mut most, mut lean) = (f32::MIN, 0.0);
            let mut road = None;
            let mut each = [0.0f32; 9];
            let under = w.at(DVec2::new(c.x, c.z)).y;
            for (i, e) in each.iter_mut().enumerate() {
                let (s, co) = ((i as f32 - 4.0) * 0.262f32).sin_cos();
                let p = DVec2::new(c.x, c.z) + (flat * (b.wheel * s)).as_dvec2();
                let g = w.at(p);
                // (what rises beside it like a wall does not lift it: see `bank`)
                let y = if g.y - under > EDGE { under } else { g.y };
                *e = y - (c.y as f32 - b.wheel * co);
                if *e > most {
                    (most, lean) = (*e, (i as f32 - 4.0) * 0.262);
                    road = Some(g.what);
                }
            }
            // between two points: where a curve through them would be highest
            let i = ((lean / 0.262).round() + 4.0) as usize;
            if (1..8).contains(&i) {
                let (l, m, r) = (each[i - 1], each[i], each[i + 1]);
                let c = l - 2.0 * m + r;
                if c < -1e-6 {
                    let o = (0.5 * (l - r) / c).clamp(-0.5, 0.5);
                    lean += o * 0.262;
                    most = m - 0.25 * (l - r) * o;
                }
            }
            let sunk = (most / up.y.max(0.3)).max(-rest.min(b.travel * 1.2));
            feel[k] = (sunk, lean, road.filter(|_| most / up.y.max(0.3) > -rest.min(b.travel * 1.2)));
        }
        for k in 0..4 {
            let (sunk, lean, road) = feel[k];
            let other = feel[k ^ 1].0;
            let mut o = self.wheels[k];
            let fast = ((sunk - o.sunk) / dt).clamp(-6.0, 6.0);
            (o.sunk, o.road, o.on) = (sunk, road, road.is_some());
            let ks = stiff(k);
            let crit = 2.0 * (ks * b.share(k)).sqrt();
            // spring, damper (softer when it is hit hard), the bar between both sides, and the end of the way
            let felt = sunk.min(b.travel + 0.07); // (past that it is the body that hits the ground)
            let hit = fast.signum() * fast.abs().min(0.6 + (fast.abs() - 0.6).max(0.0) * 0.35);
            let mut f = b.share(k) * G + ks * felt + crit * hit * b.damp[(fast < 0.0) as usize] + ks * b.bar * (felt - other.min(b.travel + 0.07)) * 0.5;
            if felt > b.travel {
                f += ks * 9.0 * (felt - b.travel) + crit * fast.max(0.0) * 0.6;
            }
            // (lying on its side it does not stand on its wheels)
            let load = if o.on { f.max(0.0).min(b.share(k) * G * 9.0) * ((up.y - 0.4) / 0.2).clamp(0.0, 1.0) } else { 0.0 };
            o.load = load;
            let steer = if k < 2 { self.steer } else { 0.0 };
            let ahead = self.turn * (Quat::from_rotation_y(-steer) * Vec3::Z);
            // the road pushes from where it touches: a kerb pushes back as well
            let push = (up - ahead * lean.tan().clamp(-1.4, 1.4)).normalize_or(up);
            let at = self.point(b.wheel_at(k)) - up * (b.wheel - sunk);
            let along = (ahead - push * ahead.dot(push)).normalize_or(ahead);
            let across = push.cross(along); // to its left
            let v = self.vel_at(at);
            let (va, vl) = (v.dot(along), v.dot(across));
            // ---- the tyre
            let what = o.road.unwrap_or(Road::Asphalt);
            let flat_tyre = if self.hurt.sides[2 + (k & 1)] > 0.7 { 0.6 } else { 1.0 };
            let mut mu = what.grip(w.wet, w.frost) * b.tyre * flat_tyre;
            // (a tyre that carries more holds a little less for each kilo)
            mu *= (1.06 - 0.06 * load / (b.share(k) * G).max(1.0)).clamp(0.75, 1.06);
            const SOFT: f32 = 0.28; // metres it rolls until it has bent
            let slip = o.spin * b.wheel - va;
            let roll = va.abs().max(o.spin.abs() * b.wheel * 0.5);
            o.bent.x += (slip - roll / SOFT * o.bent.x) * dt;
            o.bent.y += (-vl - roll / SOFT * o.bent.y) * dt;
            let mut s = Vec2::new(o.bent.x / SOFT / b.peak[0], o.bent.y / SOFT / b.peak[1]);
            let long = s.length();
            // no tyre bends without end: past that it slides over the road, and the slower it slides the better it holds again
            let full = 1.2 + 4.3 * (Vec2::new(slip, vl).length() * 0.5).min(1.0);
            if long > full {
                o.bent *= full / long;
                s *= full / long;
            }
            let r = s.length();
            o.slides = r;
            let hold = if r < 1.0 { 1.5 * r - 0.5 * r * r * r } else { 0.72 + 0.28 * (-(r - 1.0) * 0.75).exp() };
            let mut f = if r > 1e-4 { s / r * (hold * mu * load) } else { Vec2::ZERO };
            // (a little of its own softness swallows the trembling)
            if r < 1.0 {
                f += Vec2::new(slip, -vl) * (load * 0.10).min(420.0) * (1.0 - r);
            }
            // ---- what turns the wheel
            let heavy = 1.1 * (b.wheel / 0.33).powi(4) * if d.contains(&k) { 1.6 + 5.0 / (self.gear.max(1) as f32).powi(2) * 0.4 } else { 1.0 };
            let mut t = if d.contains(&k) { drive / d.len() as f32 } else { 0.0 };
            // help: no more gas than the tyres can use
            if t != 0.0 && slip * t > 0.0 {
                let most = if b.helps { 1.3 } else { 2.6 };
                let along = (o.bent.x / SOFT / b.peak[0]).abs();
                if along > most * 0.6 { t *= (1.0 - (along - most * 0.6) / (most * 0.8)).clamp(if b.helps { 0.0 } else { 0.25 }, 1.0) }
            }
            o.spin += (t - f.x * b.wheel) / heavy * dt;
            // brakes and what it costs to roll only ever slow it down
            let mut stop = self.brake * b.brakes[k / 2] * self.build.kg * G * 0.5 * b.wheel;
            if b.helps && self.brake > 0.0 && va.abs() > 2.0 && -o.bent.x * va.signum() / SOFT / b.peak[0] > 1.1 {
                stop *= 0.35;
            }
            if (a.hand || self.held) && k > 1 {
                stop += b.share(k) * G * b.wheel * 1.5;
            }
            if !self.running && a.gas == 0.0 {
                stop += b.share(k) * G * b.wheel * 0.08;
            }
            let by = stop * dt / heavy;
            o.spin -= o.spin.clamp(-by, by);
            if roll > 0.05 {
                f.x -= load * what.drag(w.wet) * va.signum() * (va.abs() * 2.0).min(1.0);
            }
            o.turned = (o.turned + o.spin * dt).rem_euclid(std::f32::consts::TAU * 1000.0);
            let f3 = push * load + along * f.x + across * f.y;
            force += f3;
            twist += at.cross(f3);
            self.wheels[k] = o;
        }
        // ---- on its side or its roof: the corners of the body scrape over the ground
        if up.y < 0.75 || self.wheels.iter().all(|w| w.sunk > self.build.travel * 1.6) {
            let h = b.size * 0.5;
            for i in 0..8 {
                let c = Vec3::new(if i & 1 > 0 { h.x } else { -h.x } * 0.92, if i & 2 > 0 { b.size.y } else { 0.22 }, if i & 4 > 0 { h.z } else { -h.z } * 0.9);
                let at = self.point(c);
                let p = self.at + at.as_dvec3();
                let deep = w.at(DVec2::new(p.x, p.z)).y - p.y as f32;
                if deep > 0.0 {
                    let v = self.vel_at(at);
                    let n = (m * 260.0 * deep - m * 9.0 * v.y).max(0.0);
                    let side = Vec3::new(v.x, 0.0, v.z);
                    let f = Vec3::Y * n - side * (n * 0.55 / side.length().max(0.3));
                    force += f;
                    twist += at.cross(f);
                }
            }
        }
        self.vel += force / m * dt;
        let t = self.turn.inverse() * twist;
        self.spin += self.turn * (t * self.inertia()) * dt;
        self.spin *= 1.0 - 0.05 * dt;
        self.at += (self.vel * dt).as_dvec3();
        let q = Quat::from_scaled_axis(self.spin * dt);
        self.turn = (q * self.turn).normalize();
    }

    // ---- running into things
    // as seen from above: its middle, along its own x, half of it; and from what height to what height it reaches
    fn frame(&self) -> (DVec2, Vec2, Vec2, [f32; 2]) {
        let f = self.foot();
        let size = self.build.size;
        let up = (self.turn * Vec3::Y).y;
        if up > 0.7 {
            let r = self.turn * Vec3::X;
            return (DVec2::new(f.x, f.z), Vec2::new(r.x, r.z).normalize_or(Vec2::X), Vec2::new(size.x, size.z) * 0.5, [f.y as f32, f.y as f32 + size.y]);
        }
        // on its side or its roof: whatever its corners reach
        let d = self.ahead();
        let ahead = Vec2::new(d.x, d.z).normalize_or(Vec2::Y);
        let way = Vec2::new(ahead.y, -ahead.x);
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for i in 0..8 {
            let c = self.turn * (Vec3::new(if i & 1 > 0 { 0.5 } else { -0.5 }, if i & 2 > 0 { 1.0 } else { 0.0 }, if i & 4 > 0 { 0.5 } else { -0.5 }) * size);
            let p = Vec3::new(Vec2::new(c.x, c.z).dot(way), c.y, Vec2::new(c.x, c.z).dot(ahead));
            (lo, hi) = (lo.min(p), hi.max(p));
        }
        let m = way * (lo.x + hi.x) * 0.5 + ahead * (lo.z + hi.z) * 0.5;
        (DVec2::new(f.x, f.z) + m.as_dvec2(), way, Vec2::new(hi.x - lo.x, hi.z - lo.z) * 0.5, [f.y as f32 + lo.y, f.y as f32 + hi.y])
    }
    // Where the ground rises under one of its edges like a wall, it is one: wheels do not climb that. Looked at where it goes to
    fn bank(&mut self, w: &Around, far: f32) -> Option<Hit> {
        const IN: f32 = 0.6; // so far towards its middle the ground is looked at as well
        let up = self.turn * Vec3::Y;
        if up.y < 0.7 || self.vel.length() < 0.02 {
            return None;
        }
        let h = Vec3::new(self.build.size.x, 0.0, self.build.size.z) * 0.5;
        let mut worst: Option<(f32, f32, Vec2, Vec3)> = None;
        for (x, z, side) in [(0.0f32, 1.0f32, Vec3::Z), (-0.9, 1.0, Vec3::Z), (0.9, 1.0, Vec3::Z), (1.0, 0.8, Vec3::X), (1.0, 0.0, Vec3::X), (1.0, -0.8, Vec3::X)] {
            for s in [1.0f32, -1.0] {
                let out = self.turn * (side * s);
                let n = Vec2::new(out.x, out.z).normalize_or(Vec2::Y);
                let c = self.point(Vec3::new(x * h.x, 0.25, z * h.z) * if side == Vec3::Z { Vec3::new(1.0, 1.0, s) } else { Vec3::new(s, 1.0, 1.0) });
                let v = self.vel_at(c);
                if Vec2::new(v.x, v.z).dot(n) <= 0.0 {
                    continue;
                }
                let p = self.at + c.as_dvec3();
                let high = |back: f32| (w.ground)(DVec2::new(p.x, p.z) - (n * back).as_dvec2()).y;
                let (top, foot) = (high(0.0), high(IN));
                if top - foot < EDGE || top < p.y as f32 {
                    continue;
                }
                // where the step is between the two
                let (mut a, mut b) = (0.0, IN);
                for _ in 0..5 {
                    let m = (a + b) * 0.5;
                    if high(m) - foot > (top - foot) * 0.5 { a = m } else { b = m }
                }
                if worst.is_none_or(|w| b > w.0) {
                    worst = Some((b, (top - foot).min(0.52), n, c));
                }
            }
        }
        let (deep, high, n, mut c) = worst?;
        c.y += high - 0.25;
        // (not at one blow where it was already in it)
        let out = n * deep.min(0.05 + far);
        self.at -= DVec3::new(out.x as f64, 0.0, out.y as f64);
        self.strikes(c, n, Vec2::ZERO, f32::MAX, f32::MAX, Struck::Wall)
    }
    // what a push does that stops it at a place along n. holds: how much the other takes before it gives way, kg: how heavy it is
    fn strikes(&mut self, c: Vec3, n: Vec2, ovel: Vec2, holds: f32, kg: f32, what: Struck) -> Option<Hit> {
        let v = self.vel_at(c);
        let rel = Vec2::new(v.x, v.z) - ovel;
        let fast = rel.dot(n);
        if fast <= 0.0 {
            return None;
        }
        let n3 = Vec3::new(n.x, 0.0, n.y);
        let spring = if fast > 3.0 { 0.12 } else { 0.0 };
        let push = fast * (1.0 + spring) / (self.easy(c, n3) + 1.0 / kg);
        let broke = push > holds;
        let push = push.min(holds);
        let t = rel - n * fast;
        let side = t.normalize_or_zero();
        let rub = (t.length() / self.easy(c, Vec3::new(side.x, 0.0, side.y))).min(push * 0.35);
        let all = n * push + side * rub;
        let before = self.vel;
        self.kick(c, -Vec3::new(all.x, 0.0, all.y));
        self.harm(c, n, (self.vel - before).length().max(if holds == f32::MAX && kg == f32::MAX { fast * 0.6 } else { 0.0 }));
        let p = self.at.as_vec3() + c;
        Some(Hit { vehicle: 0, what, speed: fast, broke, at: p, way: n })
    }
    // how easily a push along d moves it at c: 1 / kg
    fn easy(&self, c: Vec3, d: Vec3) -> f32 {
        let t = self.turn.inverse() * c.cross(d);
        1.0 / self.mass() + (self.turn * (t * self.inertia())).cross(c).dot(d)
    }
    // Pushed out of it unless it breaks, and what the push did. dt: since the two were last looked at. Nothing: they do not touch, or go apart
    pub fn meet(&mut self, o: &Block, dt: f32) -> Option<Hit> {
        let (at, way, half, [low, high]) = self.frame();
        if o.high < low + 0.22 || o.low > high {
            return None;
        }
        let rel = Vec2::new(self.vel.x, self.vel.z) - o.vel;
        let (n, deep, touch) = ran((o.at - at).as_vec2(), way, half, o.way, o.half, rel, dt)?;
        // n: from it to the other
        let c = Vec3::new(touch.x, low + (0.52f32).min(o.high - low) - self.at.y as f32, touch.y) + Vec3::new((at.x - self.at.x) as f32, 0.0, (at.y - self.at.z) as f32);
        let hit = self.strikes(c, n, o.vel, o.holds, o.kg, o.what);
        if !hit.is_some_and(|h| h.broke) {
            let out = n * (deep + 0.002);
            self.at -= DVec3::new(out.x as f64, 0.0, out.y as f64);
        }
        hit
    }
    // Something of so many kilos ran into it, so much faster than it goes itself: at which place of the city, and along which way
    pub fn struck(&mut self, at: Vec3, way: Vec2, speed: f32, kg: f32) {
        let (c, n) = (at - self.at.as_vec3(), Vec3::new(way.x, 0.0, way.y));
        let push = speed * if speed > 3.0 { 1.12 } else { 1.0 } / (self.easy(c, n) + 1.0 / kg);
        let before = self.vel;
        self.kick(c, n * push);
        self.harm(c, -way, (self.vel - before).length());
    }
    // Two that are both free to move
    pub fn crash(&mut self, o: &mut Rig, dt: f32) -> Option<Hit> {
        let ((at, way, half, a), (bt, bway, bhalf, b)) = (self.frame(), o.frame());
        if b[0] > a[1] || a[0] > b[1] {
            return None;
        }
        let rel = self.vel - o.vel;
        let (n, deep, touch) = ran((bt - at).as_vec2(), way, half, bway, bhalf, Vec2::new(rel.x, rel.z), dt)?;
        let y = (a[0].max(b[0]) + 0.50) as f64;
        let p = DVec3::new(at.x + touch.x as f64, y, at.y + touch.y as f64);
        let (ca, cb) = ((p - self.at).as_vec3(), (p - o.at).as_vec3());
        let (ma, mb) = (self.mass(), o.mass());
        // apart from one another, the lighter one more
        let out = (n * (deep + 0.002)).as_dvec2();
        let k = (ma / (ma + mb)) as f64;
        self.at -= DVec3::new(out.x, 0.0, out.y) * (1.0 - k);
        o.at += DVec3::new(out.x, 0.0, out.y) * k;
        let v = self.vel_at(ca) - o.vel_at(cb);
        let rel = Vec2::new(v.x, v.z);
        let fast = rel.dot(n);
        if fast <= 0.0 {
            return None;
        }
        let n3 = Vec3::new(n.x, 0.0, n.y);
        let push = fast * if fast > 3.0 { 1.12 } else { 1.0 } / (self.easy(ca, n3) + o.easy(cb, n3));
        let t = rel - n * fast;
        let side = t.normalize_or_zero();
        let s3 = Vec3::new(side.x, 0.0, side.y);
        let rub = (t.length() / (self.easy(ca, s3) + o.easy(cb, s3))).min(push * 0.35);
        let all = n3 * push + s3 * rub;
        let (va, vb) = (self.vel, o.vel);
        self.kick(ca, -all);
        o.kick(cb, all);
        self.harm(ca, n, (self.vel - va).length());
        o.harm(cb, -n, (o.vel - vb).length());
        Some(Hit { vehicle: 0, what: Struck::Vehicle(0), speed: fast, broke: false, at: p.as_vec3(), way: n })
    }
    // what a jolt does to it. at: where, from the middle of weight; n: towards what it ran into; by: how much faster or slower it went at one blow
    fn harm(&mut self, at: Vec3, n: Vec2, by: f32) {
        let by = by - 2.4;
        if by <= 0.0 {
            return;
        }
        let p = self.turn.inverse() * at / (self.build.size * 0.5);
        let d = self.turn.inverse() * Vec3::new(n.x, 0.0, n.y);
        let k = if d.z.abs() > d.x.abs() { (d.z < 0.0) as usize } else { 2 + (d.x > 0.0) as usize };
        let h = &mut self.hurt;
        h.sides[k] = (h.sides[k] + by / 17.0).min(1.0);
        // the lamps on that corner go first
        if k < 2 && h.sides[k] > 0.12 {
            let right = p.x < 0.25;
            let left = p.x > -0.25;
            h.lamps |= ((right as u8) | (left as u8) << 1) << (k * 2);
        }
        if h.sides[0] >= 1.0 || h.all() >= 1.0 && by > 11.0 {
            h.dead = true;
        }
    }
    // somebody of so many kilos was hit: the vehicle hardly notices
    pub fn bumped(&mut self, kg: f32, way: Vec2, speed: f32) {
        let by = way * (speed * kg / (kg + self.mass()));
        self.vel -= Vec3::new(by.x, 0.0, by.y);
        if speed > 7.0 {
            self.hurt.sides[0] = (self.hurt.sides[0] + (speed - 7.0) * 0.012).min(1.0);
        }
    }
    // lies on its side or its roof, and nothing moves any more
    pub fn over(&self) -> bool {
        (self.turn * Vec3::Y).y < 0.45 && self.vel.length() < 0.5
    }
    // back on its wheels, where it lies
    pub fn right(&mut self) {
        let foot = self.foot();
        let d = self.ahead();
        self.turn = cars::towards(Vec2::new(d.x, d.z));
        self.at = DVec3::new(foot.x, self.at.y + 0.6, foot.z);
        (self.vel, self.spin) = (Vec3::ZERO, Vec3::ZERO);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;
    fn flat(what: Road) -> impl Fn(DVec2) -> Under {
        move |_| Under { y: 0.0, what }
    }
    fn on<'a>(g: &'a dyn Fn(DVec2) -> Under, wet: f32) -> Around<'a> {
        Around { ground: g, wet, frost: false }
    }
    fn new(m: Make) -> Rig {
        Rig::new(m, DVec3::ZERO, Vec2::Y).unwrap()
    }
    fn go(r: &mut Rig, a: Asks, w: &Around, s: f32) {
        (0..(s / DT) as usize).for_each(|_| r.step(&a, w, DT));
    }
    // brought to a speed as if it had driven there
    fn at_speed(m: Make, v: f32, w: &Around) -> Rig {
        let mut r = new(m);
        go(&mut r, Asks::default(), w, 0.5);
        r.vel = Vec3::Z * v;
        r.wheels.iter_mut().for_each(|w| w.spin = v / r.build.wheel);
        go(&mut r, Asks { gas: 0.05, ..Default::default() }, w, 0.2);
        r
    }
    fn stops(m: Make, v: f32, w: &Around) -> f32 {
        let mut r = at_speed(m, v, w);
        let from = r.at.z;
        let k = v * v / (r.speed() * r.speed());
        for _ in 0..1200 {
            r.step(&Asks { gas: -1.0, ..Default::default() }, w, DT);
            if r.speed() < 0.3 {
                break;
            }
        }
        (r.at.z - from) as f32 * k
    }
    #[test]
    fn they_drive_like_their_time() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        println!("make: 0-50 s, 0-100 s, most km/h, stop from 50 m (wet), in a corner g");
        let mut wrong = vec![];
        for m in Make::ALL.iter().filter(|m| m.engine()) {
            let mut r = new(*m);
            let (mut t50, mut t100, mut most) = (0.0, 0.0, 0.0f32);
            for i in 0..60 * 150 {
                r.step(&Asks { gas: 1.0, ..Default::default() }, &w, DT);
                let v = r.speed() * 3.6;
                if v > 50.0 && t50 == 0.0 { t50 = i as f32 * DT }
                if v > 100.0 && t100 == 0.0 { t100 = i as f32 * DT }
                most = most.max(v);
            }
            assert!(r.at.x.abs() < 1.0, "{m:?} does not go straight: {}", r.at.x);
            let stop = stops(*m, 13.9, &w);
            let wet = stops(*m, 13.9, &on(&g, 1.0));
            // the tightest bend it holds at 14 m/s, or at what it reaches
            let v = 14.0f32.min(most / 3.6 * 0.8);
            let mut c = at_speed(*m, v, &w);
            let (mut side, mut slip) = (0.0f32, 0.0f32);
            for i in 0..60 * 5 {
                let hold = if c.speed() < v { 0.5 } else { 0.0 };
                c.step(&Asks { gas: hold, steer: 1.0, hand: false }, &w, DT);
                if i > 60 { side = side.max(c.spin.y.abs() * c.speed() / G); let l = c.turn.inverse() * c.vel; slip = slip.max((l.x / l.z).atan().abs().to_degrees()) }
            }
            println!("{m:?}: {t50:.1}, {t100:.1}, {most:.0}, {stop:.1} ({wet:.1}), {side:.2}, sliding by {slip:.0} degrees");
            assert!(slip < 25.0, "{m:?} comes round in a bend by itself");
            let s = m.sort();
            if (most / 3.6 / s.most - 1.0).abs() > 0.15 { wrong.push(format!("{m:?} reaches {most:.0} km/h, its book says {:.0}", s.most * 3.6)) }
            assert!((c.turn * Vec3::Y).y > 0.9, "{m:?} falls over in a bend");
            assert!(wet > stop * 1.02);
            match m {
                Make::First => assert!(stop > 24.0 && t50 == 0.0),
                Make::Saloon => assert!((8.0..14.0).contains(&t100) && (9.0..13.5).contains(&stop) && side > 0.75, "{t100} {stop} {side}"),
                Make::Square => assert!((11.0..19.0).contains(&t100)),
                _ => {}
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
    #[test]
    fn ground_and_rain_count() {
        let mut was = 0.0;
        for (what, wet) in [(Road::Asphalt, 0.0), (Road::Asphalt, 1.0), (Road::Setts, 0.0), (Road::Earth, 0.0), (Road::Setts, 1.0), (Road::Mud, 0.0), (Road::Snow, 0.0)] {
            let g = flat(what);
            let s = stops(Make::Saloon, 13.9, &on(&g, wet));
            println!("{what:?} {}: {s:.1} m from 50 km/h", if wet > 0.0 { "wet" } else { "dry" });
            assert!(s > was * 0.93, "{what:?} holds too well");
            was = s;
        }
        assert!(was > 30.0);
    }
    // left alone it stays where it is, on the level and on a hill with the brake on
    #[test]
    fn it_stands_still() {
        for (tilt, a) in [(0.0, Asks::default()), (0.12, Asks { hand: true, ..Default::default() })] {
            let g = move |p: DVec2| Under { y: p.y as f32 * tilt, what: Road::Asphalt };
            let w = on(&g, 0.0);
            let mut r = new(Make::Hatch);
            r.at.y += 0.1;
            go(&mut r, a, &w, 5.0);
            let from = r.at;
            go(&mut r, a, &w, 60.0);
            println!("on a slope of {tilt}: {:.4} m in a minute", r.at.distance(from));
            assert!(r.at.distance(from) < 0.01, "{:?}", r.at - from);
            assert!(r.wheels.iter().all(|w| w.sunk.abs() < 0.04));
        }
    }
    #[test]
    fn the_same_way_at_any_pace_of_pictures() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        let mut ends = vec![];
        for rate in [30.0f32, 60.0, 144.0] {
            let mut r = new(Make::Saloon);
            for i in 0..(rate * 12.0) as usize {
                let t = i as f32 / rate;
                r.step(&Asks { gas: if t < 6.0 { 1.0 } else { 0.3 }, steer: if (6.0..8.0).contains(&t) { 0.5 } else { 0.0 }, hand: false }, &w, 1.0 / rate);
            }
            ends.push(r.at);
            println!("{rate} a second: {:.1?}", r.at);
        }
        let way = ends[1].length();
        assert!(ends.iter().all(|e| e.distance(ends[1]) < way * 0.03), "{ends:?}");
    }
    // a kerb: slowly it climbs it, fast it is thrown up, and it never goes through the ground
    #[test]
    fn a_kerb_is_felt() {
        let g = |p: DVec2| Under { y: if p.y > 10.0 { 0.13 } else { 0.0 }, what: Road::Asphalt };
        let w = on(&g, 0.0);
        let mut was = 0.0;
        for v in [1.5f32, 5.0, 14.0] {
            let mut r = at_speed(Make::Saloon, v, &w);
            let (mut most, mut low) = (0.0f32, f32::MAX);
            for _ in 0..60 * 8 {
                let hold = if r.speed() < v { 0.6 } else { 0.0 };
                let was = r.vel.y;
                r.step(&Asks { gas: hold, ..Default::default() }, &w, DT);
                most = most.max((r.vel.y - was).abs() / DT / G);
                low = low.min((r.foot().y - if r.at.z > 12.5 { 0.13 } else { 0.0 }) as f32);
            }
            println!("a kerb at {v} m/s: {most:.1} g, lowest {low:.2} m, ends at {:.1} m, {:.2} m high", r.at.z, r.foot().y);
            assert!(r.at.z > 12.0 && (r.foot().y - 0.13).abs() < 0.03, "it does not get up at {v}");
            assert!(low > -0.12 && most < 6.0 && most > was);
            was = most;
        }
    }
    // the handbrake brings the back round; let go, steered against it and with a little gas it is caught again
    #[test]
    fn a_slide_can_be_caught() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        let mut r = at_speed(Make::Saloon, 14.0, &w);
        let angle = |r: &Rig| { let v = r.turn.inverse() * r.vel; (-v.x).atan2(v.z).to_degrees() };
        let mut most = 0.0f32;
        while most < 24.0 && r.vel.length() > 5.0 {
            r.step(&Asks { gas: 0.0, steer: 1.0, hand: true }, &w, DT);
            most = most.max(angle(&r).abs());
        }
        let turned = most;
        for _ in 0..150 {
            let s = (angle(&r) / 25.0).clamp(-1.0, 1.0);
            r.step(&Asks { gas: 0.25, steer: s, hand: false }, &w, DT);
        }
        println!("slides at {turned:.0} degrees, then {:.1} at {:.1} m/s", angle(&r), r.vel.length());
        assert!(turned > 18.0, "it does not slide: {turned}");
        assert!(angle(&r).abs() < 6.0 && r.vel.length() > 3.0, "not caught: {}", angle(&r));
        // and simply steering as hard as one can at 90 km/h does not throw it round
        let mut r = at_speed(Make::Saloon, 25.0, &w);
        let mut most = 0.0f32;
        for i in 0..240 {
            r.step(&Asks { gas: 0.3, steer: if i / 45 % 2 == 0 { 1.0 } else { -1.0 }, hand: false }, &w, DT);
            most = most.max(angle(&r).abs());
        }
        println!("left and right at 90 km/h: {most:.0} degrees at the most");
        assert!(most < 22.0, "{most}");
    }
    #[test]
    fn a_wall_and_another_car() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        for (v, what) in [(8.0f32, "nothing dead"), (20.0, "dead")] {
            let mut r = at_speed(Make::Saloon, v, &w);
            let wall = Block { at: DVec2::new(0.0, r.at.z + 8.0), way: Vec2::X, half: Vec2::new(10.0, 0.5), low: 0.0, high: 5.0, what: Struck::Wall, holds: f32::MAX, kg: f32::MAX, vel: Vec2::ZERO };
            let (mut hit, mut end) = (None, f64::MIN);
            for _ in 0..180 {
                r.step(&Asks::default(), &w, DT);
                hit = hit.or(r.meet(&wall, DT));
                end = end.max(r.foot().z + r.build.size.z as f64 * 0.5);
            }
            println!("into a wall at {v} m/s: {:?} {:?}", hit.map(|h| h.speed), r.hurt);
            assert!(hit.is_some_and(|h| (h.speed - v).abs() < 1.0));
            assert!(end < wall.at.y - 0.45, "it went into the wall");
            assert!(r.hurt.sides[0] > 0.05 && r.hurt.lamps & 3 == 3 && r.hurt.dead == (what == "dead"), "{:?}", r.hurt);
        }
        // from the side into one that stands: both move on together, nothing is won
        let mut a = at_speed(Make::Saloon, 12.0, &w);
        let mut b = Rig::new(Make::Hatch, a.foot() + DVec3::new(0.4, 0.0, 9.0), Vec2::X).unwrap();
        let before = a.vel * a.build.kg;
        let mut hit = None;
        for _ in 0..90 {
            a.step(&Asks::default(), &w, DT);
            b.step(&Asks::default(), &w, DT);
            if let Some(h) = a.crash(&mut b, DT) {
                if hit.is_none() {
                    let after = a.vel * a.build.kg + b.vel * b.build.kg;
                    assert!((after - before).length() < before.length() * 0.12, "{before} {after}");
                }
                hit = hit.or(Some(h));
            }
        }
        println!("into another one: {:?}, hurt {:?} and {:?}", hit.map(|h| h.speed), a.hurt.sides, b.hurt.sides);
        assert!(hit.is_some() && b.at.z > 9.3 && a.hurt.sides[0] > 0.0 && b.hurt.sides[2] + b.hurt.sides[3] > 0.0);
        // a thin post breaks off and slows it a little
        let mut r = at_speed(Make::Saloon, 12.0, &w);
        let post = Block { at: DVec2::new(0.3, r.at.z + 6.0), way: Vec2::X, half: Vec2::splat(0.08), low: 0.0, high: 3.0, what: Struck::Thing(7), holds: 2500.0, kg: f32::MAX, vel: Vec2::ZERO };
        let mut broke = false;
        for _ in 0..60 {
            r.step(&Asks::default(), &w, DT);
            broke = broke || r.meet(&post, DT).is_some_and(|h| h.broke);
        }
        println!("through a post: {:.1} m/s left", r.speed());
        assert!(broke && r.speed() > 7.0 && r.speed() < 11.5);
    }
    fn engines() -> impl Iterator<Item = Make> {
        Make::ALL.iter().copied().filter(|m| m.engine())
    }
    fn wall(at: DVec2, holds: f32, half: Vec2) -> Block {
        Block { at, way: Vec2::X, half, low: 0.0, high: 4.0, what: Struck::Thing(7), holds, kg: f32::MAX, vel: Vec2::ZERO }
    }
    // full gas while it rolls backwards down a hill takes it up the hill, and without a key it stays, empty and full
    #[test]
    fn on_a_hill() {
        let g = |p: DVec2| Under { y: p.y as f32 * 0.10, what: Road::Asphalt };
        let w = on(&g, 0.0);
        for m in engines() {
            let mut r = new(m);
            go(&mut r, Asks { hand: true, ..Default::default() }, &w, 1.0);
            r.vel = r.ahead() * -1.5;
            r.wheels.iter_mut().for_each(|w| w.spin = -1.5 / r.build.wheel);
            let from = r.at.z;
            go(&mut r, Asks { gas: 1.0, ..Default::default() }, &w, 10.0);
            let up = r.at.z - from;
            let mut ways = [0.0; 2];
            for (i, full) in [0.0, m.sort().load].into_iter().enumerate() {
                let mut r = new(m);
                r.carries = 75.0 + full;
                go(&mut r, Asks { hand: true, ..Default::default() }, &w, 2.0);
                let from = r.at;
                go(&mut r, Asks::default(), &w, 20.0);
                ways[i] = r.at.distance(from);
            }
            println!("{m:?}: {up:.1} m up in 10 s after rolling back; left alone it goes {:.3} m, full {:.3} m", ways[0], ways[1]);
            assert!(up > 4.0, "{m:?} does not get away");
            assert!(ways[0] < 0.1 && ways[1] < 0.1, "{m:?} rolls away");
        }
    }
    // a step in the ground higher than a kerb is a wall and throws nobody into the air; a steep ramp stays a ramp
    #[test]
    fn a_step_is_a_wall_and_a_ramp_is_none() {
        for m in [Make::Saloon, Make::First, Make::Bus] {
            for step in [0.4f32, 0.77, 1.5, 4.0] {
                for (v, rate) in [(3.0f32, 60.0f32), (14.0, 60.0), (14.0, 30.0), (14.0, 10.0)] {
                    let g = move |p: DVec2| Under { y: if p.y > 20.0 { step } else { 0.0 }, what: Road::Grass };
                    let w = on(&g, 0.0);
                    let mut r = at_speed(m, v, &w);
                    let (mut most, mut hit) = (0.0f64, None);
                    let from = r.foot().y;
                    for _ in 0..(rate * 10.0) as usize {
                        r.step(&Asks { gas: 0.4, ..Default::default() }, &w, 1.0 / rate);
                        most = most.max(r.foot().y - from);
                        hit = hit.or(r.ground);
                    }
                    let front = r.foot().z + r.build.size.z as f64 * 0.5;
                    if step == 0.77 { println!("{m:?} at {v} m/s and {rate} pictures against {step} m: lifted {most:.2} m, front at {front:.1}, hit at {:?}, hurt {:.2}", hit.map(|h| h.speed), r.hurt.sides[0]) }
                    assert!(most < 1.1 && front < 20.8 && hit.is_some(), "{m:?} at {v} m/s and {rate} against {step} m: lifted {most:.2} m, front at {front:.1}");
                }
            }
            for ramp in [0.24f32, 0.40] {
                let g = move |p: DVec2| Under { y: (p.y as f32 - 15.0).clamp(0.0, 6.0) * ramp, what: Road::Asphalt };
                let w = on(&g, 0.0);
                let mut r = at_speed(m, 10.0, &w);
                let (mut hit, mut most) = (false, 0.0f64);
                for _ in 0..60 * 4 {
                    r.step(&Asks { gas: 1.0, ..Default::default() }, &w, DT);
                    hit |= r.ground.is_some();
                    most = most.max(r.at.z);
                }
                println!("{m:?} gets to {most:.1} m on a ramp of {ramp} from 15 to 21 m");
                // (the engine of 1899 is too weak for the steep one: it rolls back)
                assert!(!hit && most > if m == Make::First && ramp > 0.3 { 17.0 } else { 21.0 }, "{m:?}: a ramp of {ramp} is a wall, it gets to {most:.1}");
            }
        }
    }
    #[test]
    fn water_stops_it_and_drowns_the_engine() {
        let g = |p: DVec2| Under { y: if p.y > 15.0 { -0.3 } else { 0.0 }, what: if p.y > 15.0 { Road::Water } else { Road::Grass } };
        let w = on(&g, 0.0);
        let mut r = at_speed(Make::Saloon, 12.0, &w);
        go(&mut r, Asks { gas: 1.0, ..Default::default() }, &w, 12.0);
        println!("into a pond at 12 m/s: stands at {:.1} m", r.at.z);
        assert!(r.hurt.dead && r.speed().abs() < 0.3 && r.at.z < 70.0);
    }
    // whoever has fallen over lies there and is told so, whatever he does with the pedals
    #[test]
    fn on_its_side_it_stays() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        for m in engines() {
            for (angle, gas) in [(1.57f32, 0.0f32), (1.57, 1.0), (-1.75, 0.0), (3.1, 1.0)] {
                let mut r = new(m);
                r.turn = Quat::from_rotation_z(angle);
                r.at.y -= r.frame().3[0] as f64;
                let from = r.at;
                go(&mut r, Asks { gas, ..Default::default() }, &w, 10.0);
                let gone = (r.at - from).length();
                assert!(r.over() && gone < 2.5 && r.spin.length() < 0.3, "{m:?} laid at {angle} with gas {gas}: over {}, {gone:.1} m away, spins {:.2}", r.over(), r.spin.length());
            }
        }
    }
    // what stands in the way is met at any speed, any pace of pictures and with any part of the front
    #[test]
    fn nothing_is_driven_through() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        for rate in [10.0f32, 30.0, 60.0] {
            for v in [8.0f32, 20.0, 30.0] {
                for (x, away) in [0.0f32, 0.5, 0.7, 0.85].into_iter().flat_map(|x| (0..10).map(move |i| (x, 12.0 + i as f64 * 0.31))) {
                    let mut r = at_speed(Make::Saloon, v, &w);
                    let post = wall(DVec2::new(x as f64, r.at.z + away), f32::MAX, Vec2::splat(0.12));
                    let mut hit: Option<Hit> = None;
                    for _ in 0..(rate * 2.0) as usize {
                        r.step(&Asks::default(), &w, 1.0 / rate);
                        let h = r.meet(&post, 1.0 / rate);
                        hit = hit.or(h);
                    }
                    let speed = hit.map_or(0.0, |h| h.speed);
                    assert!(speed > v * 0.8 && hit.unwrap().way.y > 0.9, "{rate} pictures, {v} m/s, a post {away} m away and {x} m from the middle: {hit:?}");
                    assert!(r.hurt.sides[0] > 0.1, "{rate} {v} {x}: {:?}", r.hurt);
                }
                // two that come towards one another, a little beside each other
                for (x, away) in [0.0f64, 0.8, 1.4].into_iter().flat_map(|x| (0..10).map(move |i| (x, 30.0 + i as f64 * 0.31))) {
                    let mut a = at_speed(Make::Saloon, v, &w);
                    let mut b = Rig::new(Make::Hatch, a.foot() + DVec3::new(x, 0.0, away), Vec2::NEG_Y).unwrap();
                    b.vel = -Vec3::Z * v;
                    b.wheels.iter_mut().for_each(|w| w.spin = v / b.build.wheel);
                    let mut hit = None;
                    for _ in 0..(rate * 3.0) as usize {
                        a.step(&Asks::default(), &w, 1.0 / rate);
                        b.step(&Asks::default(), &w, 1.0 / rate);
                        hit = hit.or(a.crash(&mut b, 1.0 / rate));
                    }
                    let speed = hit.map_or(0.0, |h| h.speed);
                    assert!(speed > v * 1.6 && a.hurt.sides[0] > 0.1 && b.hurt.sides[0] > 0.1, "{rate} pictures, {v} m/s, {away} m away and {x} m beside: {hit:?} {:?} {:?}", a.hurt.sides, b.hurt.sides);
                }
            }
            // along a wall it rubs, it does not stop dead
            let mut r = at_speed(Make::Saloon, 20.0, &w);
            r.vel.x = 1.0;
            let long = wall(DVec2::new(1.5, 60.0), f32::MAX, Vec2::new(0.5, 80.0));
            for _ in 0..rate as usize {
                r.step(&Asks::default(), &w, 1.0 / rate);
                r.meet(&long, 1.0 / rate);
            }
            println!("{rate} pictures: along a wall {:.1} m/s left of 20", r.vel.length());
            assert!(r.vel.length() > 14.0);
        }
    }
    // What holds does not let it creep through, and it is told whether the thing broke
    #[test]
    fn a_post_holds_or_breaks() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        for rate in [10.0f32, 30.0, 60.0] {
            let mut r = at_speed(Make::Saloon, 0.5, &w);
            let post = wall(DVec2::new(0.2, 4.0), 6000.0, Vec2::splat(0.1));
            let mut broke = false;
            for _ in 0..(rate * 12.0) as usize {
                r.step(&Asks { gas: 0.15, ..Default::default() }, &w, 1.0 / rate);
                broke |= r.meet(&post, 1.0 / rate).is_some_and(|h| h.broke);
            }
            let front = r.foot().z as f32 + r.build.size.z * 0.5;
            println!("{rate} pictures: pushes against a post at 3.9 m, its front is at {front:.2} m");
            assert!(!broke && front < 3.96, "broke {broke}, {front}");
            let mut r = at_speed(Make::Saloon, 14.0, &w);
            let post = wall(DVec2::new(0.2, r.at.z + 9.0), 6000.0, Vec2::splat(0.1));
            let hit = (0..rate as usize).find_map(|_| { r.step(&Asks::default(), &w, 1.0 / rate); r.meet(&post, 1.0 / rate) });
            assert!(hit.is_some_and(|h| h.broke) && r.speed() > 5.0, "{hit:?} {}", r.speed());
        }
    }
    // one that lies on its roof is in the way as high as it lies
    #[test]
    fn on_its_roof_it_is_still_there() {
        let g = flat(Road::Asphalt);
        let w = on(&g, 0.0);
        let mut a = at_speed(Make::Saloon, 10.0, &w);
        let mut b = Rig::new(Make::Hatch, a.foot() + DVec3::new(0.0, 0.0, 10.0), Vec2::X).unwrap();
        b.turn = Quat::from_rotation_z(std::f32::consts::PI);
        b.at.y = b.build.size.y as f64;
        go(&mut b, Asks::default(), &w, 2.0);
        let hit = (0..90).find_map(|_| { a.step(&Asks::default(), &w, DT); b.step(&Asks::default(), &w, DT); a.crash(&mut b, DT) });
        assert!(hit.is_some_and(|h| h.speed > 7.0), "{hit:?}");
        let mut a = at_speed(Make::Saloon, 0.0, &w);
        a.turn = Quat::from_rotation_z(std::f32::consts::PI);
        a.at.y = a.build.size.y as f64;
        a.vel = Vec3::Z * 5.0;
        let post = wall(DVec2::new(a.at.x, a.at.z + a.build.size.z as f64 * 0.5 + 0.4), f32::MAX, Vec2::splat(0.2));
        assert!((0..40).any(|_| { a.step(&Asks::default(), &w, DT); a.meet(&post, DT).is_some() }));
    }
}
