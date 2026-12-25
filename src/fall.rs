// Somebody who falls: the hands go to where the ground will be, the knees give way, the elbows take the rest, and nobody goes limp but the
// dead. Three ways down that look different (ahead, back, to the side) and everything between them; how they come to lie, and how they
// get up again. What comes out is how every joint is to bend; flesh.rs does it by its own strength. (The poses, and where all of the
// numbers come from: docs/RAGDOLL_PLAN.md)
use super::balance::{seen, smooth, unseen};
use super::flesh::Flesh;
use super::phys::World;
use super::stagger::{arc, flat, up, yaw_of, yawed, Pose, Rig, ARM, CHEST, HEAD, LEG, NECK, PELVIS, SIDE};
use glam::{Quat, Vec2, Vec3};

const N: usize = 20;
const G: f32 = 9.81;

// how somebody holds themselves, whichever way up they are. Degrees; metres from the middle of the chest, as the chest sees it
#[derive(Clone, Copy, Debug)]
pub struct Look {
    spine: [f32; 3], // ahead, to the left, turned to the left: in each of its three parts
    neck: [f32; 3],
    head: [f32; 3],
    wrist: [[f32; 3]; 2],
    pole: [[f32; 3]; 2], // which way the elbow points
    leg: [[f32; 5]; 2],  // the thigh lifted, out to its side, turned out; the knee; the toes down
}
type V = [f32; 3];
#[rustfmt::skip]
const fn look(spine: V, neck: V, head: V, wrist: [V; 2], pole: [V; 2], leg: [[f32; 5]; 2]) -> Look {
    Look { spine, neck, head, wrist, pole, leg }
}
// (the same on both sides)
const fn two(a: V) -> [V; 2] {
    [a, [-a[0], a[1], a[2]]]
}
// Ahead: on the way, the hands down, the elbows have given way, at rest. The left leg is the one that is farther on the way (here and back): its
// knee gives at once and they go down on that, or the leg would stand in the way like a prop
#[rustfmt::skip]
const AHEAD: [Look; 4] = [
    look([3.0, 0.0, 0.0], [-18.0, 0.0, 0.0], [-18.0, 0.0, 0.0], two([0.24, 0.14, 0.44]), two([0.80, -0.25, -0.55]), [[34.0, 6.0, 0.0, 112.0, 30.0], [6.0, 5.0, 0.0, 50.0, 20.0]]),
    look([0.0, 0.0, 0.0], [-20.0, 0.0, 10.0], [-20.0, 0.0, 12.0], two([0.27, 0.14, 0.38]), two([0.80, -0.25, -0.55]), [[36.0, 18.0, 10.0, 104.0, 32.0], [4.0, 8.0, 0.0, 42.0, 25.0]]),
    look([-4.0, 0.0, 0.0], [-20.0, 0.0, 20.0], [-14.0, 0.0, 28.0], two([0.33, 0.12, 0.17]), two([0.90, -0.50, -0.25]), [[34.0, 40.0, 30.0, 84.0, 35.0], [2.0, 8.0, 5.0, 18.0, 35.0]]),
    look([-2.0, 0.0, 0.0], [-6.0, 0.0, 30.0], [-4.0, 0.0, 35.0], [[0.36, 0.22, 0.10], [-0.38, 0.06, 0.10]], two([0.90, -0.35, -0.10]), [[22.0, 34.0, 28.0, 58.0, 30.0], [-2.0, 8.0, 5.0, 4.0, 35.0]]),
];
// back: they sit down, the hips are there, the back rolls down, at rest
#[rustfmt::skip]
const BACK: [Look; 4] = [
    look([14.0, 0.0, 0.0], [22.0, 0.0, 0.0], [18.0, 0.0, 0.0], two([0.24, -0.08, 0.46]), two([0.60, -0.60, -0.40]), [[86.0, 8.0, 0.0, 92.0, -8.0], [74.0, 8.0, 0.0, 78.0, -8.0]]),
    look([16.0, 0.0, 0.0], [25.0, 0.0, 0.0], [22.0, 0.0, 0.0], two([0.38, -0.34, 0.13]), two([0.80, -0.10, -0.60]), [[74.0, 10.0, 0.0, 64.0, -5.0], [58.0, 10.0, 0.0, 46.0, -5.0]]),
    look([18.0, 0.0, 0.0], [28.0, 0.0, 0.0], [26.0, 0.0, 0.0], two([0.46, -0.22, 0.16]), two([0.60, -0.30, -0.70]), [[58.0, 12.0, 5.0, 50.0, 0.0], [40.0, 12.0, 5.0, 34.0, 0.0]]),
    look([4.0, 0.0, 0.0], [12.0, 0.0, 6.0], [8.0, 0.0, 8.0], [[0.44, -0.26, 0.16], [-0.14, -0.22, 0.20]], two([0.80, -0.40, -0.30]), [[50.0, 10.0, 5.0, 88.0, 12.0], [12.0, 10.0, 10.0, 18.0, 20.0]]),
];
// to the left: on the way, the hip is there, rolled on, at rest
#[rustfmt::skip]
const ASIDE: [Look; 4] = [
    look([5.0, -7.0, 6.0], [0.0, -18.0, 0.0], [0.0, -18.0, 0.0], [[0.56, -0.12, 0.18], [-0.18, -0.02, 0.38]], [[0.10, 0.40, -0.90], [-0.70, -0.50, -0.40]], [[24.0, 4.0, 0.0, 46.0, 0.0], [22.0, -4.0, 0.0, 26.0, 0.0]]),
    look([6.0, -7.0, 8.0], [0.0, -19.0, 0.0], [0.0, -19.0, 0.0], [[0.40, 0.16, 0.26], [-0.12, -0.02, 0.36]], [[0.30, -0.60, -0.70], [-0.70, -0.50, -0.40]], [[48.0, -8.0, 0.0, 75.0, 10.0], [30.0, 8.0, 0.0, 42.0, 10.0]]),
    look([8.0, -3.0, 6.0], [6.0, -8.0, 0.0], [4.0, -8.0, 0.0], [[0.30, 0.16, 0.30], [-0.10, -0.04, 0.36]], [[0.30, -0.70, -0.60], [-0.75, -0.45, -0.40]], [[52.0, -8.0, 0.0, 78.0, 12.0], [34.0, 2.0, 0.0, 50.0, 12.0]]),
    look([9.0, 3.0, 0.0], [10.0, 6.0, 0.0], [8.0, 6.0, 0.0], [[0.20, 0.16, 0.34], [-0.10, -0.06, 0.34]], [[0.30, -0.80, -0.50], [-0.80, -0.40, -0.40]], [[55.0, -8.0, 0.0, 80.0, 15.0], [38.0, -6.0, 0.0, 60.0, 15.0]]),
];
// how firm trunk, arms, legs and neck are on each of those ways, from step to step
const FIRM: [[[f32; 4]; 4]; 3] = [
    [[0.70, 0.90, 0.60, 1.0], [0.70, 1.00, 0.35, 1.0], [0.60, 0.60, 0.35, 1.0], [0.36, 0.34, 0.28, 0.7]],
    [[0.80, 0.75, 0.62, 1.0], [0.80, 0.80, 0.52, 1.0], [0.75, 0.50, 0.46, 1.0], [0.40, 0.32, 0.30, 0.7]],
    [[0.70, 0.90, 0.45, 1.0], [0.70, 0.80, 0.40, 1.0], [0.50, 0.50, 0.36, 1.0], [0.34, 0.32, 0.28, 0.7]],
];

impl Look {
    fn flip(self) -> Look {
        let t = |a: V| [a[0], -a[1], -a[2]];
        let x = |a: V| [-a[0], a[1], a[2]];
        Look { spine: t(self.spine), neck: t(self.neck), head: t(self.head), wrist: [x(self.wrist[1]), x(self.wrist[0])], pole: [x(self.pole[1]), x(self.pole[0])], leg: [self.leg[1], self.leg[0]] }
    }
    // some of each (the shares add up to 1)
    fn some(of: &[(Look, f32)]) -> Look {
        let mut l = look([0.0; 3], [0.0; 3], [0.0; 3], [[0.0; 3]; 2], [[0.0; 3]; 2], [[0.0; 5]; 2]);
        for (a, s) in of {
            let add = |x: &mut [f32], y: &[f32]| x.iter_mut().zip(y).for_each(|(x, y)| *x += y * s);
            add(&mut l.spine, &a.spine);
            add(&mut l.neck, &a.neck);
            add(&mut l.head, &a.head);
            for i in 0..2 {
                add(&mut l.wrist[i], &a.wrist[i]);
                add(&mut l.pole[i], &a.pole[i]);
                add(&mut l.leg[i], &a.leg[i]);
            }
        }
        l
    }
    // how every part is turned against the one before it
    fn aims(&self, rig: &Rig) -> Vec<Quat> {
        let d = |x: f32| x.to_radians();
        let mut a = vec![Quat::IDENTITY; N];
        let bend = |s: &V| Quat::from_rotation_y(d(s[2])) * Quat::from_rotation_x(d(s[0])) * Quat::from_rotation_z(-d(s[1]));
        for k in PELVIS + 1..=CHEST {
            a[k] = bend(&self.spine);
        }
        (a[NECK], a[HEAD]) = (bend(&self.neck), bend(&self.head));
        for i in 0..2 {
            let (s, l) = (SIDE[i], &self.leg[i]);
            a[LEG[i]] = Quat::from_rotation_x(-d(l[0])) * Quat::from_rotation_z(s * d(l[1])) * Quat::from_rotation_y(s * d(l[2]));
            a[LEG[i] + 1] = Quat::from_rotation_x(d(l[3]));
            a[LEG[i] + 2] = Quat::from_rotation_x(d(l[4]));
            let q = rig.arm(i, self.wrist[i].into(), self.pole[i].into());
            a[ARM[i]..ARM[i] + 3].copy_from_slice(&q);
        }
        a
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Drop,   // nothing is there yet
    Meet,   // the first of them has touched the ground
    Settle, // the trunk is down
    Lie,
    Up, // on the way to their feet again
}
pub struct Fall {
    pub phase: Phase,
    pub t: f32,    // seconds in this phase
    pub all: f32,  // since it was lost
    pub way: Vec2, // over the ground
    share: [f32; 4], // how much of it goes ahead, back, to the left, to the right
    stage: f32,    // from 0 on the way to 3 at rest
    aim: Vec<Quat>,
    turn: Vec<Vec3>, // how fast each of them changes
    late: f32,     // the hands go for the ground after so long
    pub spot: [Option<Vec3>; 2], // there
    rests: f32,    // for so long nothing has moved
    pub hard: (f32, usize), // the hardest it struck, m/s, and with what
    fast: Vec<Vec3>, // every part, one step ago
    odd: f32,      // no two falls are alike: -1 to 1
    first: usize,  // the leg that is farther on the way
    pub rise: Option<Box<Rise>>,
}
// On the way up. Off the back it is a recording from the beginning on: they sit up, and stand up over one hand. Off the belly the recording begins
// with them on hands and knees, and how they get there is reckoned: the hands are set down beside the chest and stay there, the chest is pressed up
// first, then the hips, and the knees come along over the ground. So something always carries them
pub struct Rise {
    pub sits: bool, // over sitting; else over both hands
    flip: bool,     // left for right
    pub frame: f32, // the picture they are at
    lay: Option<(f32, Vec2)>, // how the recording is turned, and where it lies
    from: Pose,     // how they lay
    high: f32,
    hand: [Vec3; 2], // there the wrists are when the hands are set down
    pub off: f32,   // for so long they have been somewhere else than they should
    all: f32,
}
const PRESS: f32 = 0.85; // seconds until they are on hands and knees
const KNEES: f32 = 17.0; // the picture that shows them there
impl Rise {
    // the picture at which it is over, and the one from which on they can walk off
    pub fn ends(&self) -> (f32, f32) {
        if self.sits { (112.0, 95.0) } else { (50.0, 43.0) }
    }
    // The goal of the coming step. `clip`: the recorded pose, facing ahead over the middle of the room
    pub fn goal(&mut self, f: &Flesh, clip: &Pose, floor: &dyn Fn(Vec2, f32) -> f32, dt: f32) -> Pose {
        self.all += dt;
        let hips = f.now[PELVIS].0;
        let mut c = if self.flip { mirrored(clip) } else { clip.clone() };
        // (it is turned as they lie: sitting up they face where their feet are)
        let lies = |p: &Pose| flat(p[CHEST].0 - p[PELVIS].0);
        let (way, at) = *self.lay.get_or_insert_with(|| {
            let d = lies(&self.from);
            let way = if self.sits { yaw_to(-d) } else { yaw_to(d) - yaw_to(lies(&c)) };
            (way, flat(hips) - flat(yawed(way) * c[PELVIS].0))
        });
        // (as steep as the ground is, as long as they lie on it)
        let (from, to) = if self.sits { (30.0, 80.0) } else { (KNEES, 28.0) };
        let flatter = 1.0 - smooth(self.frame, from, to);
        let h = |x: f32, z: f32| floor(flat(hips) + Vec2::new(x, z), hips.y + 0.3);
        let steep = Vec3::new(h(-0.5, 0.0) - h(0.5, 0.0), 1.0, h(0.0, -0.5) - h(0.0, 0.5)).normalize_or(Vec3::Y);
        let q = Quat::IDENTITY.slerp(arc(Vec3::Y, steep), flatter) * yawed(way);
        let low = h(0.0, 0.0);
        c.iter_mut().for_each(|p| *p = (up(at, low) + q * p.0, (q * p.1).normalize()));
        let u = (self.all / if self.sits { 0.55 } else { PRESS }).min(1.0);
        let mut goal = if u >= 1.0 {
            c
        } else if self.sits {
            between(&f.rig, &self.from, &c, smooth(u, 0.0, 1.0))
        } else {
            self.press(f, &c, low, u)
        };
        if !self.sits {
            self.hands(f, &mut goal, low, u);
        }
        // (nothing of it in the ground, and never all of a sudden higher)
        let give = if self.sits { 0.12 * (1.0 - smooth(self.frame, from, to)) } else { 0.02 };
        let high = f.sunk(&goal, floor, give).clamp(-0.05, 0.25);
        self.high = if self.all <= dt { high } else { self.high + (high - self.high).clamp(-0.6 * dt, 0.6 * dt) };
        goal.iter_mut().for_each(|p| p.0.y += self.high);
        // ---- The recording goes along with them: with their hips as long as they lie and kneel (a knee stays where it is pressed on the ground,
        // and theirs is not quite where the recorded one is), and with the feet as soon as those bear them
        let on = self.stands();
        let feet = [0, 1].map(|i| flat(f.ball(i)) - flat(f.rig.on(&goal, LEG[i] + 2, f.rig.ball[i])));
        let much = on[0].max(on[1]);
        let by = (flat(hips) - flat(goal[PELVIS].0)) * (1.0 - much) + (feet[0] * on[0] + feet[1] * on[1]) * (much / (on[0] + on[1]).max(1e-3));
        self.lay = Some((way, at + (by * 6.0).clamp_length_max(1.0) * dt));
        // ---- its clock waits for them
        let e = goal[PELVIS].0.distance(hips);
        self.off = if e > 0.25 { self.off + dt } else { 0.0 };
        if u >= if self.sits { 0.57 } else { 1.0 } {
            self.frame += 30.0 * dt * if self.sits { 1.35 } else { 1.0 } * (1.0 - (e - 0.10) / 0.15).clamp(0.2, 1.0);
        }
        goal
    }
    // from the belly on to hands and knees, `u` from 0 to 1. `c`: there
    fn press(&self, f: &Flesh, c: &Pose, low: f32, u: f32) -> Pose {
        let (rig, a) = (&f.rig, &self.from);
        let rel = |p: &Pose, k: usize| (p[rig.bones[k].up].1.inverse() * p[k].1).normalize();
        let (first, then) = (smooth(u, 0.0, 0.7), smooth(u, 0.2, 1.0));
        // the chest is pressed up before the hips leave the ground: that bends the back the other way for a while
        let back = 0.10 * (std::f32::consts::PI * u).sin();
        let mut p = c.clone();
        p[PELVIS] = (up(flat(c[PELVIS].0), a[PELVIS].0.y + (c[PELVIS].0.y - a[PELVIS].0.y) * then), (a[PELVIS].1.slerp(c[PELVIS].1, then) * Quat::from_rotation_x(-back)).normalize());
        for k in 1..p.len() {
            let own = rel(a, k).slerp(rel(c, k), if k < LEG[0] { first } else { then });
            p[k].1 = (p[rig.bones[k].up].1 * if k <= CHEST { own * Quat::from_rotation_x(-back) } else { own }).normalize();
        }
        for i in 0..2 {
            // knee and ankle on the ground, or as high as they are to be in the end; the knee comes round the outside
            let l = LEG[i];
            let (l1, l2) = rig.leg(i);
            let out = flat(p[PELVIS].1 * Vec3::X * SIDE[i]).normalize_or_zero() * (std::f32::consts::PI * then).sin();
            let on = |q: &Pose, k: usize| rig.joint(q, k + 1) - rig.joint(q, k);
            let reach = |from: Vec3, long: f32, k: usize, thick: f32, out: Vec2| {
                let high = |q: &Pose| rig.joint(q, k + 1).y - low;
                let y = (high(a) + (high(c) - high(a)) * then).max(thick);
                let sink = ((from.y - low - y) / long).clamp(-0.6, 0.995);
                let way = (flat(on(a, k)).lerp(flat(on(c, k)), then) + out * 0.25 * long).normalize_or(Vec2::Y);
                from + (up(way * (1.0 - sink * sink).sqrt(), -sink)) * long
            };
            let hip = rig.on(&p, PELVIS, rig.bones[l].at);
            let knee = reach(hip, l1, l, f.parts[l + 1].thick, out);
            let ankle = reach(knee, l2, l + 1, 0.055, Vec2::ZERO);
            let foot = p[l + 2].1;
            rig.step(&mut p, i, ankle, foot, Some((knee - hip, 1.0)));
            p[l + 2].1 = (p[l + 1].1 * rel(a, l + 2).slerp(rel(c, l + 2), then)).normalize();
        }
        rig.hang(&mut p, 1);
        p
    }
    // the hands are set down beside the chest, and stay there until they stand
    fn hands(&mut self, f: &Flesh, p: &mut Pose, low: f32, u: f32) {
        let rig = &f.rig;
        let ahead = flat(p[CHEST].0 - p[PELVIS].0).normalize_or(Vec2::Y);
        for i in 0..2 {
            let share = smooth(u, 0.0, 0.12) * (1.0 - smooth(self.frame, 28.0, 34.0));
            if share <= 0.0 {
                continue;
            }
            let was = rig.on(&self.from, ARM[i] + 2, rig.wrist[i]);
            let shoulder = rig.joint(p, ARM[i] + 1);
            let side = Vec2::new(ahead.y, -ahead.x) * SIDE[i] * if self.under(p) { 1.0 } else { -1.0 };
            if u < 0.24 {
                self.hand[i] = up(flat(shoulder) + side * 0.06 + ahead * 0.02, low + 0.05);
            }
            let v = smooth(u, 0.0, 0.26);
            let to = was.lerp(self.hand[i], v) + Vec3::Y * 0.05 * (std::f32::consts::PI * v).sin();
            let share = share * (1.0 - smooth(to.distance(shoulder), 0.54, 0.62));
            rig.grasp(p, i, to, up(side * 0.8 - ahead * 0.6, 0.1), share);
            // the palm on the ground, the fingers ahead
            let k = ARM[i] + 3;
            let along = (p[k].1 * f.parts[k].along).normalize_or(Vec3::NEG_Y);
            let flatter = arc(along, up(ahead + side * 0.3, 0.05)) * p[k].1;
            p[k].1 = p[k].1.slerp(flatter, share * v).normalize();
        }
        rig.hang(p, 1);
    }
    // is their front below? (then left and right are where they are for somebody who walks the way the head points)
    fn under(&self, p: &Pose) -> bool {
        (p[CHEST].1 * Vec3::Z).y < 0.0
    }
    // how much each foot bears by now, 0 to 1
    pub fn stands(&self) -> [f32; 2] {
        let s = if self.sits { [smooth(self.frame, 45.0, 62.0), smooth(self.frame, 66.0, 74.0)] } else { [smooth(self.frame, 27.0, 32.0), smooth(self.frame, 36.0, 40.0)] };
        if self.flip { [s[1], s[0]] } else { s }
    }
}
fn yaw_to(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}
// left for right
fn mirrored(p: &Pose) -> Pose {
    let other = |k: usize| match k {
        6..=9 => k + 4,
        10..=13 => k - 4,
        14..=16 => k + 3,
        17..=19 => k - 3,
        _ => k,
    };
    (0..p.len()).map(|k| {
        let (at, q) = p[other(k)];
        (at * Vec3::new(-1.0, 1.0, 1.0), Quat::from_xyzw(q.x, -q.y, -q.z, q.w))
    }).collect()
}
// so much of the way from one pose to another, every joint for itself
pub fn between(rig: &Rig, a: &Pose, b: &Pose, u: f32) -> Pose {
    let rel = |p: &Pose, k: usize| (p[rig.bones[k].up].1.inverse() * p[k].1).normalize();
    let mut p = a.clone();
    p[PELVIS] = (a[PELVIS].0.lerp(b[PELVIS].0, u), a[PELVIS].1.slerp(b[PELVIS].1, u));
    for k in 1..p.len() {
        p[k].1 = (p[rig.bones[k].up].1 * rel(a, k).slerp(rel(b, k), u)).normalize();
    }
    rig.hang(&mut p, 1);
    p
}
impl Fall {
    // `goal`: the pose they were in; `way`: where it takes them. `late`: a blow out of the blue, the hands are not on their way yet
    pub fn new(rig: &Rig, goal: &Pose, way: Vec2, late: f32, odd: f32) -> Fall {
        let yaw = yaw_of(goal[PELVIS].1);
        let d = seen(way, yaw).normalize_or(Vec2::Y);
        // (nobody falls exactly straight ahead or straight back)
        let turn = odd * 0.20;
        let d = Vec2::new(d.x * turn.cos() + d.y * turn.sin(), d.y * turn.cos() - d.x * turn.sin());
        let off = d.x.abs().atan2(d.y).to_degrees(); // 0 ahead, 90 aside, 180 back
        let (a, b) = (1.0 - smooth(off, 35.0, 65.0), smooth(off, 115.0, 145.0));
        let s = (1.0 - a - b).max(0.0);
        let aim = (0..goal.len()).map(|k| if k == PELVIS { Quat::IDENTITY } else { (goal[rig.bones[k].up].1.inverse() * goal[k].1).normalize() }).collect();
        let on = (flat(goal[LEG[0] + 2].0) - flat(goal[LEG[1] + 2].0)).dot(way.normalize_or_zero());
        let first = if on.abs() > 0.06 { (on < 0.0) as usize } else { (odd < 0.0) as usize };
        Fall { phase: Phase::Drop, t: 0.0, all: 0.0, way, share: [a, b, if d.x > 0.0 { s } else { 0.0 }, if d.x > 0.0 { 0.0 } else { s }], stage: 0.0, aim, turn: vec![Vec3::ZERO; N], late, spot: [None; 2], rests: 0.0, hard: (0.0, CHEST), fast: vec![], odd, first, rise: None }
    }
    // which picture of a recording they follow
    pub fn picture(&self) -> Option<(&'static str, f32)> {
        self.rise.as_ref().map(|r| (if r.sits { "move_getup_sit" } else { "move_getup_hands" }, r.frame))
    }
    // how they lie: on the back or the belly (1 to -1), and which side is up (1 the left one)
    pub fn lies(f: &Flesh) -> (f32, f32) {
        let (c, h) = (f.now[CHEST].1, f.now[PELVIS].1);
        (((c * Vec3::Z).y + (h * Vec3::Z).y) * 0.5, ((c * Vec3::X).y + (h * Vec3::X).y) * 0.5)
    }
    // From here on they get up. Off the back they sit up first, everybody else rolls on to one hip and presses themselves up with both hands
    pub fn rises(&mut self, f: &Flesh) {
        let (back, left) = Self::lies(f);
        let sits = back > 0.35;
        // (rolling on to one hip the leg that is drawn up has to be the upper one, or it stands in the way like a post)
        let long = LEG.map(|l| f.now[l + 2].0.distance(f.now[PELVIS].0));
        let flip = if sits { self.odd < 0.0 } else if (long[0] - long[1]).abs() > 0.08 && left.abs() < 0.6 { long[1] < long[0] } else { left < 0.0 };
        self.rise = Some(Box::new(Rise { sits, flip, frame: if sits { 30.0 } else { KNEES }, lay: None, from: f.seen(), high: 0.0, hand: [Vec3::ZERO; 2], off: 0.0, all: 0.0 }));
        self.to(Phase::Up);
    }
    fn to(&mut self, p: Phase) {
        (self.phase, self.t) = (p, 0.0);
    }
    // the pose of all of this at a stage, and how firm it is
    fn now(&self) -> (Look, [f32; 4]) {
        let s = self.stage.clamp(0.0, 3.0);
        let i = (s as usize).min(2);
        let u = smooth(s - i as f32, 0.0, 1.0);
        let at = |l: &[Look; 4]| [(l[i], 1.0 - u), (l[i + 1], u)];
        let mut of = vec![];
        let mut firm = [0.0; 4];
        let swap = self.first == 1;
        for (j, seq) in [&AHEAD, &BACK, &ASIDE, &ASIDE].into_iter().enumerate() {
            if self.share[j] < 0.01 {
                continue;
            }
            for (l, x) in at(seq) {
                of.push((if j == 3 || j < 2 && swap { l.flip() } else { l }, x * self.share[j]));
            }
            let f = &FIRM[j.min(2)];
            for c in 0..4 {
                firm[c] += (f[i][c] * (1.0 - u) + f[i + 1][c] * u) * self.share[j];
            }
        }
        (Look::some(&of), firm)
    }

    // One moment. `ground`: how high it is at a place; `dead`: then no muscle does anything any more
    pub fn tick(&mut self, f: &mut Flesh, w: &mut World, ground: &dyn Fn(Vec2, f32) -> f32, dead: bool, dt: f32) {
        self.t += dt;
        self.all += dt;
        let (at, v) = f.weight();
        let (chest, hips) = (f.now[CHEST], f.now[PELVIS]);
        let floor = ground(flat(at), at.y);
        let meets = |k: usize| f.met[k].still.length() > 15.0 || f.met[k].lies;
        // ---- what has touched, and how hard
        for k in [PELVIS, CHEST, HEAD, ARM[0], ARM[1], ARM[0] + 3, ARM[1] + 3, LEG[0], LEG[1]] {
            // (by how much the ground has slowed it down, all at once)
            let hit = (f.now[k].2 - self.fast.get(k).copied().unwrap_or(f.now[k].2)).dot(f.met[k].still.normalize_or_zero());
            if hit > self.hard.0 {
                self.hard = (hit, k);
            }
        }
        self.fast = f.now.iter().map(|n| n.2).collect();
        let trunk = (PELVIS..=CHEST).any(meets) || (0..2).any(|i| meets(LEG[i]) || meets(ARM[i]) || meets(ARM[i] + 1));
        let limbs = (0..2).any(|i| meets(ARM[i] + 3) || meets(ARM[i] + 2) || meets(LEG[i] + 1));
        // ---- until the ground: the hands when it goes ahead or aside, the hips when it goes back
        let until = |h: f32, v: f32, g: f32| (-v + (v * v + 2.0 * g * h.max(0.0)).sqrt()) / g; // (h = v t + g t2 / 2)
        let shoulder = [0, 1].map(|i| f.now[ARM[i] + 1].0 - f.now[ARM[i] + 1].1 * (f.rig.bones[ARM[i] + 1].mid - f.rig.bones[ARM[i] + 1].at));
        let hands_in = [0, 1].map(|i| until(shoulder[i].y - ground(flat(shoulder[i]), shoulder[i].y) - 0.42, (-chest.2.y).max(0.0), 0.7 * G));
        let hips_in = until(hips.0.y - floor - 0.12, (-hips.2.y).max(0.0), 0.8 * G);
        let back = self.share[1];
        let t = hands_in[0].min(hands_in[1]) * (1.0 - back) + hips_in * back;
        match self.phase {
            Phase::Drop => {
                self.stage = self.stage.max(1.0 - smooth(t, 0.08, 0.30));
                if trunk || limbs && self.all > 0.05 {
                    self.to(Phase::Meet);
                }
            }
            Phase::Meet => {
                // the elbows (or the back) give, about as fast as they are pressed
                self.stage = (self.stage.max(1.0) + dt * if trunk { 5.5 } else { 2.5 }).min(2.0);
                let slow = chest.2.length() < 0.8 && hips.2.length() < 0.8;
                if trunk && (self.t > 0.30 && slow || self.t > 0.55) || self.t > 1.2 {
                    self.to(Phase::Settle);
                }
            }
            Phase::Settle | Phase::Lie => {
                self.stage = (self.stage + dt * 2.4).min(3.0);
            }
            Phase::Up => {}
        }
        // how they lie by now decides how they come to rest, whichever way it began
        if matches!(self.phase, Phase::Settle | Phase::Lie) || self.phase == Phase::Meet && trunk && self.t > 0.12 {
            let (z, x) = ((chest.1 * Vec3::Z).y + (hips.1 * Vec3::Z).y, (chest.1 * Vec3::X).y + (hips.1 * Vec3::X).y);
            let flat = Vec2::new(z, x) * 0.5;
            let (z, x) = (flat.x, flat.y);
            let to = [smooth(-z, 0.25, 0.65), smooth(z, 0.25, 0.65), smooth(-x, 0.3, 0.7), smooth(x, 0.3, 0.7)];
            let all: f32 = to.iter().sum::<f32>().max(0.01);
            for j in 0..4 {
                self.share[j] += (to[j] / all - self.share[j]) * (dt / 0.12).min(1.0);
            }
        }
        // ---- is it over?
        let quiet = flat(chest.2).length().max(chest.2.y.abs()).max(hips.2.length()) < 0.30;
        self.rests = if quiet { self.rests + dt } else { 0.0 };
        if self.phase == Phase::Settle && (self.rests > 0.15 || self.t > 2.5) {
            self.to(Phase::Lie);
        }

        // ---- the pose
        let (mut look, mut firm) = self.now();
        if self.phase == Phase::Lie {
            // they breathe, and heavily at first
            let breath = (self.t * std::f32::consts::TAU * 0.5).sin() * if self.t < 4.0 { 2.5 } else { 1.5 };
            look.spine[0] += breath;
        }
        let mut to = look.aims(&f.rig);
        // ---- the hands go where the ground will be
        let q = chest.1.inverse();
        for i in 0..2 {
            // (falling to the side only the lower arm does)
            let much = (self.share[0] + self.share[2 + i]).min(1.0) * smooth(self.all, self.late, self.late + 0.12) * (1.0 - smooth(self.stage, 1.9, 2.4));
            let hand = ARM[i] + 3;
            if much < 0.02 {
                self.spot[i] = None;
                continue;
            }
            if !(self.spot[i].is_some() && meets(hand)) {
                let ahead = flat(v).normalize_or(self.way.normalize_or_zero());
                let out = flat(chest.1 * Vec3::X * SIDE[i]).normalize_or_zero();
                let p = flat(shoulder[i]) + flat(chest.2) * hands_in[i].min(0.5) + ahead * 0.10 + out * 0.08;
                self.spot[i] = Some(up(p, ground(p, shoulder[i].y) + 0.05));
            }
            let far = self.spot[i].unwrap() - shoulder[i];
            // (never quite straight: a straight arm breaks)
            let far = far.normalize_or(Vec3::NEG_Y) * far.length().min(0.47);
            let pole = up(unseen(Vec2::new(0.8 * SIDE[i], -0.45), yaw_of(chest.1)), 0.15);
            let arm = f.rig.arm(i, q * (shoulder[i] + far - chest.0), q * pole);
            for j in 0..3 {
                to[ARM[i] + j] = to[ARM[i] + j].slerp(arm[j], much).normalize();
            }
            // the palm on the ground, the fingers ahead and a little outward
            let fore = f.now[ARM[i] + 2].1;
            let along = (fore * f.parts[hand].along).normalize_or(Vec3::NEG_Y);
            let lie = (up(ahead_out(flat(v).normalize_or(self.way), i), 0.0) + Vec3::Y * 0.10).normalize();
            let near = smooth(hands_in[i], 0.35, 0.05).max(if meets(hand) { 1.0 } else { 0.0 });
            let turn = (fore.inverse() * arc(along, lie) * fore).normalize();
            to[hand] = Quat::IDENTITY.slerp(turn, near * much);
        }
        // ---- how firm: never all of a sudden, and never nothing at all
        if dead {
            firm = [0.02; 4];
        } else if self.phase == Phase::Lie {
            firm = [0.30, 0.28, 0.25, 0.45];
        }
        let quick = match self.phase {
            Phase::Drop => 17.0,
            Phase::Meet => 17.0 - 6.0 * smooth(self.stage, 1.0, 2.0),
            _ => 9.0,
        };
        for k in 1..N {
            let (j, more) = match k {
                1..=3 => (0, 1.0),
                4 | 5 => (3, 1.0),
                6..=13 => (1, if (k - 6) % 4 == 3 { 0.8 } else { 1.0 }),
                _ => (2, 1.0),
            };
            f.level[k] = (firm[j] * more).max(if dead { 0.02 } else { 0.15 });
        }
        self.goes(f, w, &to, quick, dt);
    }
    // stays as they are for one more step
    pub fn hold(&mut self, f: &mut Flesh, w: &mut World, dt: f32) {
        self.all += dt;
        let to = self.aim.clone();
        self.goes(f, w, &to, 9.0, dt);
    }
    // the joints follow, as fast as joints do
    fn goes(&mut self, f: &mut Flesh, w: &mut World, to: &[Quat], quick: f32, dt: f32) {
        for k in 1..N {
            let most = if (ARM[0]..ARM[1] + 4).contains(&k) { 18.0 } else { 13.0 };
            let by = super::effort::turned(to[k] * self.aim[k].inverse());
            let want = (by * 18.0).clamp_length_max(most);
            let more = (want - self.turn[k]).clamp_length_max(260.0 * dt);
            self.turn[k] += more;
            self.aim[k] = (Quat::from_scaled_axis(self.turn[k] * dt) * self.aim[k]).normalize();
        }
        f.bend(w, &self.aim, &self.turn, quick, dt);
    }
}
fn ahead_out(ahead: Vec2, i: usize) -> Vec2 {
    // (left of the way: (z, -x))
    ahead * 0.85 + Vec2::new(ahead.y, -ahead.x) * SIDE[i] * 0.5
}
