// What somebody looks like who has been thrown off balance: out of the plan in balance.rs one whole pose is made, every limb of it, in every
// moment. No physics in here either: nerves.rs has the real body follow this pose. Without a disturbance it is the recorded pose, untouched.
use super::balance::{ahead_of, left_of, seen, smooth, unseen, wrap, Balance, Foot, Ground, Wall};
use glam::{Mat3, Quat, Vec2, Vec3};

pub const NO: usize = usize::MAX;
pub const PELVIS: usize = 0;
pub const CHEST: usize = 3;
pub const NECK: usize = 4;
pub const HEAD: usize = 5;
pub const ARM: [usize; 2] = [6, 10]; // clavicle, upper arm, forearm, hand
pub const LEG: [usize; 2] = [14, 17]; // thigh, shin, foot
pub const SIDE: [f32; 2] = [1.0, -1.0];

// a part of the body as it is when all of it is at rest: every turn there is none at all
#[derive(Clone, Copy, Debug)]
pub struct Bone {
    pub up: usize,
    pub at: Vec3, // the joint that carries it
    pub mid: Vec3,
    pub kg: f32,
    pub turn: Mat3, // how hard it is to turn about its own middle, kg m2
}
#[derive(Clone, Debug)]
pub struct Rig {
    pub bones: Vec<Bone>,
    pub kg: f32,
    pub ball: [Vec3; 2], // of the feet, on the ground
    pub wrist: [Vec3; 2],
    pub elbow: [Vec3; 2], // the axis it bends about
}
// where the middle of every part is, and how it is turned
pub type Pose = Vec<(Vec3, Quat)>;

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
pub fn up(v: Vec2, y: f32) -> Vec3 {
    Vec3::new(v.x, y, v.y)
}
pub fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a.normalize_or(Vec3::Y), b.normalize_or(Vec3::Y))
}
pub fn basis(a: Vec3, b: Vec3) -> Mat3 {
    let a = a.normalize_or(Vec3::X);
    let b = b.reject_from(a).normalize_or(a.any_orthonormal_vector());
    Mat3::from_cols(a, b, a.cross(b))
}
// turns `a` into the way of `to_a`, and `b` as near to `to_b` as that leaves it
pub fn fit(a: Vec3, b: Vec3, to_a: Vec3, to_b: Vec3) -> Quat {
    Quat::from_mat3(&(basis(to_a, to_b) * basis(a, b).transpose())).normalize()
}
pub fn yaw_of(q: Quat) -> f32 {
    let z = q * Vec3::Z;
    z.x.atan2(z.z)
}
pub fn yawed(yaw: f32) -> Quat {
    Quat::from_rotation_y(yaw)
}
// tipped by so many radians the way `l` points over the ground
pub fn leant(l: Vec2) -> Quat {
    Quat::from_scaled_axis(Vec3::new(l.y, 0.0, -l.x))
}

impl Rig {
    pub fn joint(&self, p: &Pose, k: usize) -> Vec3 {
        let b = &self.bones[k];
        p[k].0 + p[k].1 * (b.at - b.mid)
    }
    // any place that is fast to a part
    pub fn on(&self, p: &Pose, k: usize, rest: Vec3) -> Vec3 {
        p[k].0 + p[k].1 * (rest - self.bones[k].mid)
    }
    pub fn weight(&self, p: &Pose) -> Vec3 {
        self.bones.iter().zip(p).map(|(b, q)| q.0 * b.kg).sum::<Vec3>() / self.kg
    }
    // every part hung on the one above it
    pub fn hang(&self, p: &mut Pose, from: usize) {
        for k in from.max(1)..p.len() {
            let b = self.bones[k];
            let j = self.on(p, b.up, b.at);
            p[k].0 = j + p[k].1 * (b.mid - b.at);
        }
    }
    pub fn leg(&self, i: usize) -> (f32, f32) {
        let l = LEG[i];
        (self.bones[l].at.distance(self.bones[l + 1].at), self.bones[l + 1].at.distance(self.bones[l + 2].at))
    }
    pub fn ankle(&self, i: usize) -> f32 {
        self.bones[LEG[i] + 2].at.y - self.ball[i].y
    }
    // The leg from the hips as they are to an ankle: the knee keeps the side it had, and a leg that has nothing to change stays as it is
    pub fn step(&self, p: &mut Pose, i: usize, to: Vec3, foot: Quat, knee_to: Option<(Vec3, f32)>) {
        let l = LEG[i];
        let (hip, kne, ank) = (self.bones[l].at, self.bones[l + 1].at, self.bones[l + 2].at);
        let (l1, l2) = self.leg(i);
        let (th, sh) = (p[l].1, p[l + 1].1);
        let (u, v) = (th * (kne - hip), sh * (ank - kne));
        let from = self.on(p, PELVIS, hip);
        let gap = to - from;
        let g = gap.length().clamp((l1 - l2).abs() + 0.12, (l1 + l2) * 0.9995);
        let line = gap.normalize_or(Vec3::NEG_Y);
        let uv = u + v;
        let old = (u.reject_from(uv) + (th * Vec3::Z).reject_from(uv) * 0.03).normalize_or(Vec3::Z);
        let mut front = (arc(uv, line) * old).reject_from(line).normalize_or(Vec3::Z);
        if let Some((way, much)) = knee_to {
            front = front.lerp(way.reject_from(line).normalize_or(front), much).reject_from(line).normalize_or(front);
        }
        let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
        let knee = line * along + front * (l1 * l1 - along * along).max(0.0).sqrt();
        let (n0, n1) = (old.cross(uv), front.cross(line));
        p[l].1 = (fit(u, n0, knee, n1) * th).normalize();
        p[l + 1].1 = (fit(v, n0, line * g - knee, n1) * sh).normalize();
        p[l + 2].1 = foot;
    }
    // The arm to a place for the wrist, as the chest sees it (from its middle), the elbow towards `pole`: clavicle, upper arm and forearm,
    // each against the one before it
    pub fn arm(&self, i: usize, to: Vec3, pole: Vec3) -> [Quat; 3] {
        let a = ARM[i];
        let (cla, sho, elb, wri) = (self.bones[a].at, self.bones[a + 1].at, self.bones[a + 2].at, self.wrist[i]);
        let to = to - (cla - self.bones[CHEST].mid);
        let (v0, v1, v2) = (sho - cla, elb - sho, wri - elb);
        let (l1, l2) = (v1.length(), v2.length());
        // (the shoulder goes a little way with the arm: up when it is raised, forward when it reaches)
        let far = to - v0;
        let lift = arc(v0, v0 + Vec3::new(0.0, (far.y + 0.10).max(0.0) * 0.16, (far.z - 0.15).max(0.0) * 0.14));
        let gap = to - lift * v0;
        let g = gap.length().clamp((l1 - l2).abs() + 0.06, (l1 + l2) * 0.985);
        let line = gap.normalize_or(Vec3::NEG_Y);
        let pole = pole.reject_from(line).normalize_or(Vec3::NEG_Z);
        let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
        let elbow = line * along + pole * (l1 * l1 - along * along).max(0.0).sqrt();
        let n = pole.cross(line);
        let (upper, fore) = (fit(v1, self.elbow[i], elbow, n), fit(v2, self.elbow[i], line * g - elbow, n));
        [lift, (lift.inverse() * upper).normalize(), (upper.inverse() * fore).normalize()]
    }
    // The same in a pose, with a place in the room. `share`: how much of it is an arm that reaches; the rest stays as it was
    pub fn grasp(&self, p: &mut Pose, i: usize, to: Vec3, pole: Vec3, share: f32) {
        let a = ARM[i];
        let c = p[CHEST].1;
        let q = self.arm(i, c.inverse() * (to - p[CHEST].0), c.inverse() * pole);
        let hand = p[a + 2].1.inverse() * p[a + 3].1;
        let mut on = c;
        for j in 0..3 {
            on *= q[j];
            p[a + j].1 = p[a + j].1.slerp(on, share).normalize();
        }
        p[a + 3].1 = (p[a + 2].1 * hand.slerp(Quat::IDENTITY, share * 0.7)).normalize();
    }
}

// where the wrist is as seen from the shoulder: out, up, ahead
pub fn wrist(rig: &Rig, p: &Pose, i: usize, yaw: f32) -> Vec3 {
    let d = rig.on(p, ARM[i] + 2, rig.wrist[i]) - rig.joint(p, ARM[i] + 1);
    let s = seen(flat(d), yaw);
    Vec3::new(s.x * SIDE[i], d.y, s.y)
}
// The arms say which way it goes (`h`, as they see it: to the left, ahead): ahead, out and low and against the legs; back, both ahead and up, one
// of them higher; aside, the near one low and out and the far one high. From the shoulder: out, up, ahead. `step`: how far the foot of
// this side is behind the other one, -1 to 1; `odd`: which arm does more, -1 to 1
pub fn spread(h: Vec2, step: f32, i: usize, odd: f32) -> Vec3 {
    let all = h.length_squared().max(1e-6);
    let (fore, back, side) = (h.y.max(0.0).powi(2) / all, (-h.y).max(0.0).powi(2) / all, h.x * h.x / all);
    let (low, high) = if h.x * SIDE[i] > 0.0 { (side, 0.0) } else { (0.0, side) };
    let more = (odd * SIDE[i] * 1.6).clamp(-1.0, 1.0);
    let back = Vec3::new(0.21 - 0.07 * more, -0.10 + 0.10 * more, 0.35 + 0.06 * more + 0.05 * step) * back;
    let fore = Vec3::new(0.32 + 0.04 * more, -0.22 + 0.08 * more, 0.12 + 0.22 * step) * fore;
    fore + back + Vec3::new(0.35, -0.28, 0.12) * low + Vec3::new(0.38, -0.02, 0.08) * high
}
// the hands up against a wall: on it, or held out towards it as long as it is out of reach; `much` of each, 0 to 1
pub fn against(rig: &Rig, p: &mut Pose, w: &Wall, much: [f32; 2]) {
    let c = p[CHEST].1;
    for i in 0..2 {
        let sho = rig.joint(p, ARM[i] + 1);
        let far = w.far(flat(sho));
        let share = much[i];
        if share < 0.01 {
            continue;
        }
        let out = flat(c * Vec3::X * SIDE[i]);
        let out = (out - w.n * out.dot(w.n)).normalize_or_zero();
        // (a little lower than the shoulder, one hand a little higher than the other; and on the edge of what is not that high)
        let y = (sho.y - 0.07 - 0.05 * i as f32).min(w.top - 0.02);
        let to = up(flat(sho) - w.n * (far - 0.045) + out * 0.05, y);
        let gap = to - sho;
        let to = sho + gap.clamp_length_max(0.43);
        rig.grasp(p, i, to, up(out * 0.7, -0.75), share);
        // the palm on it, the fingers up
        let k = ARM[i] + 3;
        let along = p[k].1 * (rig.bones[k].mid - rig.bones[k].at);
        let flatter = arc(along, up(-w.n * 0.35 + out * 0.15, 1.0)) * p[k].1;
        p[k].1 = p[k].1.slerp(flatter, share).normalize();
    }
    rig.hang(p, CHEST);
}

// something that is off, and comes back softly from however fast it goes
#[derive(Clone, Copy, Debug, Default)]
pub struct Fade {
    pub x: Vec3,
    pub v: Vec3,
}
impl Fade {
    pub fn go(&mut self, half: f32, dt: f32) -> Vec3 {
        let y = 2.0 * std::f32::consts::LN_2 / half;
        let j = self.v + self.x * y;
        let e = (-y * dt).exp();
        (self.x, self.v) = ((self.x + j * dt) * e, (self.v - j * (y * dt)) * e);
        self.x
    }
}
// something that is drawn to a place like by a spring, and swings a little
#[derive(Clone, Copy, Debug, Default)]
pub struct Swung<T> {
    pub at: T,
    pub v: T,
}
macro_rules! swung {
    ($t:ty, $l:expr) => {
        impl Swung<$t> {
            // `most`: no more speeding up than this
            #[allow(dead_code)] // (not all three need it)
            pub fn led(&mut self, to: $t, quick: f32, calm: f32, most: f32, dt: f32) {
                let was = self.v;
                let old = *self;
                self.go(to, quick, calm, dt);
                let by = (self.v - was) / dt;
                let l: f32 = $l(by);
                if l > most {
                    *self = old;
                    self.v = was + by * (most / l * dt);
                    self.at += self.v * dt;
                }
            }
            pub fn go(&mut self, to: $t, quick: f32, calm: f32, dt: f32) {
                // (half a step at a time, it stays calm however quick it is)
                for _ in 0..2 {
                    let h = dt * 0.5;
                    self.v = (self.v + (to - self.at) * (quick * quick * h)) / (1.0 + 2.0 * calm * quick * h + quick * quick * h * h);
                    self.at += self.v * h;
                }
            }
        }
    };
}
swung!(f32, f32::abs);
swung!(Vec2, Vec2::length);
swung!(Vec3, Vec3::length);

// Somebody off balance. The rules are in docs/RAGDOLL_PLAN.md: what goes first, how far, and how slowly it comes back
#[derive(Clone, Debug)]
pub struct Stagger {
    pub b: Balance,
    pub lean: Swung<Vec2>, // of the trunk, as seen by the hips: to the left, ahead; radians
    pub hips: Swung<f32>,  // how far the hips are turned with the step
    pub chest: Swung<f32>, // and the shoulders against them
    pub list: Swung<f32>,  // the hip of the leg in the air hangs lower
    pub low: Swung<f32>,   // how much lower than recorded the hips are, metres
    pub hands: [Swung<Vec3>; 2], // the wrists as seen from the shoulder: out, up, ahead
    pub head: Swung<Vec2>, // turned to the left, tipped ahead
    pub alarm: f32,        // 0 to 1
    held: Vec2,            // how far over they were at the worst, let go slowly: 1 is the edge of the feet
    kicked: f32,           // how much of the blow has gone into the trunk
    blow: Vec2,
    came: Vec2,            // all of what has struck them, over the ground: it came from the other side
    late: [[Fade; 2]; 2], // how far each foot still is from its place in the plan, and how it is turned against that
    heel: [f32; 2], // how the foot is tipped: on its ball above 0
    down: [f32; 2], // for so long the foot has stood
    free: f32, // how long it takes until the foot that goes next is free
    pub gives: Vec2, // how much faster the trunk goes over than they want it to, rad/s2 over the ground: nothing is there to hold it
    dt: f32,
    pub odd: f32,  // which arm does more, -1 to 1
    pub front: Option<Wall>, // what stands in front of them
    pub touch: f32, // how far the hands are up against it
}
const DEG: f32 = std::f32::consts::PI / 180.0;
const CALM: Vec3 = Vec3::new(0.07, -0.49, 0.10);
const LATE: f32 = 0.055; // seconds until half of it is gone by which a foot was off its place at the beginning

impl Stagger {
    pub fn new(b: Balance, rig: &Rig, base: &Pose) -> Stagger {
        let hands = [0, 1].map(|i| Swung { at: wrist(rig, base, i, yaw_of(base[CHEST].1)), v: Vec3::ZERO });
        Stagger { b, lean: Default::default(), hips: Default::default(), chest: Default::default(), list: Default::default(), low: Default::default(), hands, head: Default::default(), alarm: 0.0, held: Vec2::ZERO, kicked: 0.0, blow: Vec2::ZERO, came: Vec2::ZERO, late: Default::default(), heel: [0.0; 2], down: [9.0; 2], free: 0.08, gives: Vec2::ZERO, dt: 0.0, odd: 0.5, front: None, touch: 0.0 }
    }
    // The feet are where they are in this pose, and go so fast: from there they get to where the plan has them
    pub fn starts(&mut self, rig: &Rig, now: &Pose, fast: [Vec3; 2]) {
        const DT: f32 = 1.0 / 60.0;
        for i in 0..2 {
            let hip = rig.on(now, PELVIS, rig.bones[LEG[i]].at);
            let mut then = self.clone();
            if let Some(s) = &mut then.b.swing {
                s.t += DT;
            }
            let ((a, q), (b, _)) = (self.foot(rig, i, hip, false), then.foot(rig, i, hip, false));
            let k = LEG[i] + 2;
            self.late[i] = [Fade { x: rig.joint(now, k) - a, v: fast[i] - (b - a) / DT }, Fade { x: super::effort::turned(now[k].1 * q.inverse()), v: Vec3::ZERO }];
        }
    }
    // for so long this foot has stood
    pub fn stood(&self, i: usize) -> f32 {
        self.down[i]
    }
    // trunk and hips are back where they belong
    pub fn calm(&self) -> bool {
        self.lean.at.length() < 0.06 && self.lean.v.length() < 0.25 && self.low.at < 0.03 && self.alarm < 0.12
    }
    // Something gives all of them this much speed at once, struck so far above the hips (metres)
    pub fn struck(&mut self, by: Vec2, over: f32) {
        self.b.v += by;
        let left = (0.9 - self.kicked).max(0.0);
        let much = by.length().min(left);
        self.kicked += much;
        // the part that is struck goes first, the feet stay
        self.lean.v += seen(by, self.b.yaw).normalize_or_zero() * much * 5.0 * (over / 0.30).clamp(-1.0, 1.3);
        self.blow += by;
        self.came += by;
    }

    // What it would have taken to turn as the last pose did and nobody gave (N m in the room; effort.rs reckons it). A blow against the chest
    // tips the trunk. Whoever holds it upright all the same pushes themselves on with the foot they stand on, and runs into the fall: so it
    // goes over with a part of that, the less the farther over it is, and comes back when a foot is down ahead
    pub fn gave(&mut self, left: Vec3) {
        const HEAVY: f32 = 6.5; // kg m2, of all above the hips
        let l = Vec2::new(-left.z, left.x);
        let l = (l - l.clamp_length_max(80.0)) / HEAVY;
        let on = unseen(self.lean.at, self.b.yaw).dot(l) < 0.0;
        let much = if on { 0.55 * (1.0 - smooth(self.lean.at.length(), 0.25, 0.75)) } else { 0.55 };
        self.gives = (self.gives * 0.75 - l * much).clamp_length_max(30.0);
    }

    // Goes on by one moment, and says what all of them should look like then. `base`: the recorded pose, standing
    pub fn tick(&mut self, rig: &Rig, base: &Pose, dt: f32, ground: Ground) -> Pose {
        self.dt = dt;
        let went = self.b.swing.is_some();
        self.b.tick(dt, ground);
        let b = self.b;
        if let Some(s) = b.swing.filter(|_| !went) {
            self.free = (dt - s.t).clamp(0.03, 0.10);
        }
        let calm = b.swing.is_some_and(|s| s.calm) || b.quiet > 0.10;
        // ---- how far over they are: 1 at the edge of the feet. Held at its worst, and let go slowly
        let x = seen(b.x() - b.middle(), b.yaw);
        let wide = seen(b.feet[0].at - b.feet[1].at, b.yaw).x.abs();
        let q = Vec2::new(x.x / (0.14 + (wide - 0.20).max(0.0) * 0.5), x.y / if x.y > 0.0 { 0.13 } else { 0.09 });
        let fade = (-dt / if calm { 0.20 } else { 0.30 }).exp();
        let hold = |q: f32, h: f32| if q.abs() > (h * fade).abs() { q } else { h * fade };
        self.held = if b.since < 0.10 || calm { self.held * fade } else { Vec2::new(hold(q.x, self.held.x), hold(q.y, self.held.y)) };
        let h = Vec2::new(if self.held.x.abs() < 0.35 { 0.0 } else { self.held.x }, if self.held.y.abs() < 0.35 { 0.0 } else { self.held.y });
        let (fore, back) = (h.y.max(0.0), (-h.y).max(0.0));
        // (a step in time keeps the weight between the feet, and still they are carried off faster than anybody likes)
        let off = if calm { 0.0 } else { 0.9 * smooth(b.v.length(), 0.30, 0.90) };
        self.alarm = smooth(h.x.abs().max(h.y.abs()), 0.5, 2.0).max(off).max(self.alarm * (-dt / if calm { 0.35 } else { 0.45 }).exp());
        self.kicked = (self.kicked - dt * 0.5).max(0.0);
        self.blow *= (-dt / 0.15).exp();
        let landed = b.steps > 0;

        // ---- the trunk goes over the way they are carried, and comes back once a foot is down. Going back it folds ahead over that foot
        let to = Vec2::new((5.0 * h.x).clamp(-14.0, 14.0), (8.0 * fore).min(34.0) + if landed { (7.0 * back).min(18.0) } else { -3.0 * back.min(1.0) }) * DEG;
        let hot = h.length() > 1.0;
        self.lean.led(to, if hot { 12.0 } else { 7.0 }, if hot { 0.8 } else { 1.0 }, 30.0, dt);
        let by = seen(self.gives, b.yaw) * dt;
        self.lean.v += by;
        self.lean.at = (self.lean.at + by * dt).clamp_length_max(0.95);
        // ---- the hips turn and tip with the legs, the shoulders stay square
        let now = [0, 1].map(|i| self.where_foot(i).0);
        let ahead = seen(now[0] - now[1], b.yaw).y;
        self.hips.led((-14.0 * DEG * ahead / 0.6).clamp(-14.0 * DEG, 14.0 * DEG), 11.0, 1.0, 40.0, dt);
        self.chest.go(-0.8 * self.hips.at, 9.0, 1.0, dt);
        let list = b.swing.filter(|s| s.t >= 0.0).map_or(0.0, |s| -SIDE[s.leg] * (std::f32::consts::PI * s.u()).sin() * if s.calm { 2.5 } else { 5.0 } * DEG);
        self.list.led(list, 16.0, 1.0, 30.0, dt);
        for i in 0..2 {
            let up = b.swing.is_some_and(|s| s.leg == i && s.t >= 0.0);
            self.down[i] = if up { 0.0 } else { self.down[i] + dt };
        }
        // ---- They look where it carries them, and once that is over, to where it came from. (Never right behind them: over a shoulder)
        let fast = b.v.length();
        let eyes = if b.since > 0.12 && fast > 0.40 && b.steps + b.swing.is_some_and(|s| !s.calm) as u32 > 0 {
            let d = seen(b.v, b.yaw);
            (0.4 * d.x.atan2(d.y.abs())).clamp(-0.70, 0.70) * smooth(fast, 0.40, 0.90)
        } else if b.since > 0.7 && fast < 0.30 && self.came.length() > 0.35 {
            let d = seen(-self.came, b.yaw);
            let a = d.x.atan2(d.y);
            if a.abs() > 2.6 { 0.80_f32.copysign(self.odd) } else { a.clamp(-0.80, 0.80) }
        } else {
            0.0
        };
        self.head.led(Vec2::new(eyes, 0.0), if fast > 0.40 { 11.0 } else { 7.0 }, 1.0, 60.0, dt);
        // ---- the hips sink with the alarm
        let crouch = 0.012 * h.length().min(4.0) + if landed { 0.02 * back.min(3.0) } else { 0.0 };

        // ================ the pose
        let to_yaw = yawed(wrap(b.yaw - yaw_of(base[PELVIS].1)));
        let mut p: Pose = base.iter().map(|q| (q.0, (to_yaw * q.1).normalize())).collect();
        let look = up(ahead_of(b.yaw), 0.0);
        // how much of the lean, sideways and ahead, and of the turn of the shoulders each part has
        for (k, side, fore, t) in [(0, 0.35, 0.45, 0.0), (1, 0.60, 0.65, 0.3), (2, 0.80, 0.82, 0.65), (3, 1.0, 1.0, 1.0), (NECK, 0.70, 0.65, 1.0), (HEAD, 0.40, 0.30, 1.0)] {
            let l = Vec2::new(self.lean.at.x * side, self.lean.at.y * fore);
            let mut own = yawed(self.hips.at + self.chest.at * t);
            own = Quat::from_axis_angle(look, self.list.at * (1.0 - t)) * own;
            if k >= NECK {
                let much = if k == NECK { 0.5 } else { 1.0 };
                own = yawed(self.head.at.x * much) * leant(unseen(Vec2::new(0.0, self.head.at.y * much), b.yaw)) * own;
            }
            p[k].1 = (leant(unseen(l, b.yaw)) * own * p[k].1).normalize();
        }
        for i in 0..2 {
            for k in ARM[i]..ARM[i] + 4 {
                p[k].1 = (p[CHEST].1 * base[CHEST].1.inverse() * base[k].1).normalize();
            }
        }
        rig.hang(&mut p, 1);
        self.arms(rig, base, &mut p, h, off, now, dt);

        // ---- the hips over the feet: the weight of this very pose has to be where the plan has it
        let base_c = rig.weight(base);
        let mut feet = [(Vec3::ZERO, Quat::IDENTITY); 2];
        let stand = base[PELVIS].0.y;
        p[PELVIS].0 = up(b.c + (flat(base[PELVIS].0) - flat(base_c)), stand - self.low.at);
        // No higher than the legs reach. Where a foot is about to come down they have to be low enough by then, and until then they fall,
        // as everything does; the leg takes that up once the foot is down
        let reach = |s: &mut Self, p: &Pose, i: usize, foot: Option<Foot>, by: Vec2| {
            let hip = rig.on(p, PELVIS, rig.bones[LEG[i]].at) + up(by, 0.0);
            let ank = match foot {
                Some(f) => up(f.at, f.high + rig.ankle(i) + 0.01),
                None => s.foot(rig, i, hip, true).0,
            };
            let (l1, l2) = rig.leg(i);
            let most = (l1 + l2) * 0.985;
            ank.y + (most * most - flat(ank).distance_squared(flat(hip))).max(0.12).sqrt() - (hip.y - p[PELVIS].0.y)
        };
        let mut want = crouch.max(b.low);
        let mut least = -1.0f32;
        for i in 0..2 {
            match &b.swing {
                Some(s) if s.leg == i && s.t >= 0.0 => {}
                _ => least = least.max(stand - reach(self, &p, i, None, Vec2::ZERO)),
            }
        }
        want = want.max(least);
        let was = self.low;
        match b.swing.filter(|s| s.t >= 0.0 || !s.calm) {
            Some(s) => {
                let t = (s.long - s.t).max(0.0);
                let (sh, ch) = ((super::balance::W * t).sinh(), (super::balance::W * t).cosh());
                let by = b.p + (b.c - b.p) * ch + b.v / super::balance::W * sh - b.c;
                let low = stand - reach(self, &p, s.leg, Some(s.to), by);
                self.low.go(want, 12.0, 0.9, dt);
                if low > want {
                    let t = t.max(dt);
                    let a = 2.0 * (low - was.at - was.v * t) / (t * t);
                    let v = was.v + a.clamp(-6.0, 5.5) * dt;
                    if v > self.low.v {
                        self.low = Swung { at: was.at + v * dt, v };
                    }
                }
            }
            None => self.low.led(want, 13.0, 0.75, 16.0, dt),
        }
        if self.low.at < least {
            self.low = Swung { at: least, v: ((least - was.at) / dt).clamp(-1.0, 1.5) };
        }
        self.low.at = self.low.at.min(0.45);
        self.b.press = Some((1.0 - (self.low.v - was.v) / dt / 9.81).clamp(0.05, 2.5));
        let late = self.late.each_mut().map(|l| (l[0].go(LATE, dt), Quat::from_scaled_axis(l[1].go(LATE, dt))));
        for _ in 0..3 {
            p[PELVIS].0.y = stand - self.low.at;
            for i in 0..2 {
                let hip = rig.on(&p, PELVIS, rig.bones[LEG[i]].at);
                feet[i] = self.foot(rig, i, hip, false);
                feet[i] = (feet[i].0 + late[i].0, (late[i].1 * feet[i].1).normalize());
                self.set_leg(rig, &mut p, base, to_yaw, i, feet[i]);
            }
            rig.hang(&mut p, 1);
            let miss = b.c - flat(rig.weight(&p));
            p[PELVIS].0 += up(miss, 0.0);
        }
        rig.hang(&mut p, 1);
        for i in 0..2 {
            self.set_leg(rig, &mut p, base, to_yaw, i, feet[i]);
        }
        rig.hang(&mut p, 1);
        p
    }
    fn set_leg(&self, rig: &Rig, p: &mut Pose, base: &Pose, to_yaw: Quat, i: usize, foot: (Vec3, Quat)) {
        let l = LEG[i];
        for k in l..l + 3 {
            p[k].1 = (to_yaw * base[k].1).normalize();
        }
        // the knee over the foot, the more so the farther the leg is from how it was recorded
        let old = rig.on(p, PELVIS, rig.bones[l].at) + to_yaw * (rig.joint(base, l + 2) - rig.joint(base, l));
        let much = smooth(old.distance(foot.0), 0.02, 0.25) * 0.75;
        rig.step(p, i, foot.0, foot.1, Some((foot.1 * Vec3::Z, much)));
    }
    // where a foot is over the ground, how high over it, and which way it points
    fn where_foot(&self, i: usize) -> (Vec2, f32, f32) {
        let b = &self.b;
        match &b.swing {
            Some(s) if s.leg == i && s.t >= 0.0 => {
                let u = s.u();
                // (still when it comes down)
                let go = if s.calm { u * u * u * (10.0 - 15.0 * u + 6.0 * u * u) } else { smooth(u, 0.0, 0.92) };
                let far = s.to.at - s.from.at;
                let d = far.length();
                let mut at = s.from.at + far * go;
                // round the leg that stands
                let o = b.feet[1 - i].at;
                let near = on_line(o, s.from.at, s.to.at);
                if near != s.from.at && near != s.to.at {
                    let side = left_of(b.yaw) * SIDE[i];
                    at += side * (0.12 - (near - o).dot(side)).clamp(0.0, 0.16) * (u * std::f32::consts::PI).sin();
                }
                let lift = if s.calm { 0.045 } else { (0.04 + 0.05 * d).min(0.09) } * smooth(u, 0.0, 0.45) * (1.0 - smooth(u, 0.55, 1.0));
                (at, s.from.high + (s.to.high - s.from.high) * smooth(u, 0.0, 0.7) + lift, s.from.yaw + wrap(s.to.yaw - s.from.yaw) * go)
            }
            _ => (b.feet[i].at, b.feet[i].high, b.feet[i].yaw),
        }
    }
    // The ankle, and how the foot is turned. `most`: as far as it helps the leg to reach
    fn foot(&mut self, rig: &Rig, i: usize, hip: Vec3, most: bool) -> (Vec3, Quat) {
        let (ank, ball) = (rig.bones[LEG[i] + 2].at, rig.ball[i]);
        let b = &self.b;
        let (at, y, yaw) = self.where_foot(i);
        let on = |tip: f32| {
            // stands on its ball when the heel is up, on the heel when the toes are
            let q = yawed(yaw) * Quat::from_rotation_x(tip);
            let hold = if tip > 0.0 { ball } else { Vec3::new(ank.x, ball.y, ank.z - 0.05) };
            let stand = up(at, y) + yawed(yaw) * (hold - Vec3::new(ank.x, ball.y, ank.z));
            (stand + q * (ank - hold), q)
        };
        if let Some(s) = b.swing.filter(|s| s.leg == i) {
            let far = s.to.at - s.from.at;
            let d = far.length();
            let way = seen(far, b.yaw).normalize_or_zero();
            // how it leaves the ground, and how it comes down: ahead off the ball and onto the heel, back off the heel and onto the ball
            let (off, on_to) = if s.calm {
                (22.0 * smooth(d, 0.05, 0.3), -4.0)
            } else {
                let much = (d / 0.5).clamp(0.3, 1.0);
                let ahead = way.y.max(0.0);
                let back = (-way.y).max(0.0);
                (38.0 * much * ahead - 12.0 * back + 10.0 * way.x.abs(), -(28.0 * (d - 0.35)).clamp(-6.0, 10.0) * ahead + 20.0 * back + 3.0 * way.x.abs())
            };
            let peel = if s.calm { 0.35 } else { 0.70 };
            let tip = if s.t < 0.0 {
                off * peel * smooth(s.t, if s.calm { -0.30 } else { -self.free }, 0.0)
            } else {
                let u = s.u();
                off * (peel + (1.0 - peel) * smooth(u, 0.0, 0.18)) * (1.0 - smooth(u, 0.16, 0.62)) + on_to * smooth(u, 0.55, 1.0)
            };
            if s.t >= 0.0 || !most {
                self.heel[i] = tip * DEG;
            }
            if s.t >= 0.0 {
                return on(self.heel[i]);
            }
        }
        let f = b.feet[i];
        let (l1, l2) = rig.leg(i);
        // a foot that is left behind stands on its ball, one that is left ahead on its heel
        let past = seen(flat(hip) - f.at, f.yaw).y;
        let (up, down) = (0.95 * smooth(past, 0.02, 0.24), 0.45 * smooth(-past, 0.10, 0.40));
        if most {
            return on(if up > 0.0 { up } else { -down });
        }
        let long = |tip: f32| on(tip).0.distance(hip) - (l1 + l2) * 0.982;
        let mut tip = 0.0;
        if long(0.0) > 0.0 {
            let (mut a, mut c) = (0.0, if up > 0.0 { up } else { -down });
            for _ in 0..12 {
                let m = (a + c) * 0.5;
                if long(m) > 0.0 { a = m } else { c = m }
            }
            tip = c;
        }
        // (it came down on its heel or on its ball, and lies flat a moment later)
        self.heel[i] += (tip - self.heel[i]) * (1.0 - (-self.dt / 3.0 * if tip.abs() > self.heel[i].abs() { 60.0 } else { 30.0 }).exp());
        on(self.heel[i])
    }

    // ---------------- the arms
    fn arms(&mut self, rig: &Rig, base: &Pose, p: &mut Pose, h: Vec2, off: f32, feet: [Vec2; 2], dt: f32) {
        let b = self.b;
        let yaw = b.yaw + self.hips.at + self.chest.at;
        for i in 0..2 {
            let s = SIDE[i];
            // (they hang from the shoulder, however far the trunk leans)
            let calm = wrist(rig, base, i, yaw_of(base[CHEST].1));
            let step = if b.steps > 0 || b.swing.is_some() { (seen(feet[1 - i] - feet[i], b.yaw).y / 0.6).clamp(-1.0, 1.0) } else { 0.0 };
            let way = if h != Vec2::ZERO { h } else { seen(b.v, b.yaw) };
            let much = (self.alarm * [0.94, 1.08][i]).min(1.05);
            let mut to = if h != Vec2::ZERO || way.length() > 0.25 { calm + (spread(way, step, i, self.odd) - CALM) * much } else { calm };
            // (the right one a little before the left one, and neither before they have noticed)
            let late = [0.145, 0.12][i];
            let hot = b.since < 1.2 && self.alarm > 0.12 && (h.length() > 0.8 || off > 0.4);
            if b.since < late {
                let stay = seen(self.blow, yaw) * 0.10;
                to = calm - Vec3::new(stay.x * s, 0.0, stay.y);
            }
            self.hands[i].go(to, if hot { 13.0 } else { 5.5 }, if hot { 0.75 } else { 1.0 }, dt);
            let off = self.hands[i].at.distance(wrist(rig, p, i, yaw));
            let share = smooth(off, 0.005, 0.06);
            if share > 0.0 {
                let h = self.hands[i].at.clamp_length_max(0.50);
                let l = unseen(Vec2::new(h.x * s, h.z), yaw);
                let sho = rig.joint(p, ARM[i] + 1);
                let pole = up(unseen(Vec2::new(0.35 * s, -0.6), yaw), -0.7);
                rig.grasp(p, i, sho + up(l, h.y), pole, share);
            }
        }
        // ---- up against a wall that is near, as long as they go there or are pushing themselves off it
        let near = self.front.is_some_and(|w| w.far(flat(p[CHEST].0)) < 0.75 && b.v.dot(w.n) < 0.75 && w.n.dot(ahead_of(yaw)) < -0.35);
        self.touch += (near as u32 as f32 - self.touch).clamp(-dt / 0.25, dt / 0.12);
        if let (Some(w), true) = (self.front, self.touch > 0.0) {
            rig.hang(p, CHEST);
            against(rig, p, &w, [self.touch; 2]);
        }
    }
}
// the place on the line from `a` to `b` nearest to `x`
fn on_line(x: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let e = b - a;
    a + e * ((x - a).dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0)
}
