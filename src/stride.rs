// Somebody who is struck on the run, or comes down hard on the run, and does not stop for it. The recorded run goes on underneath, and what is
// laid over it is made here: they are carried off the way of the blow for a while, over feet that stay where they stand; the ones that come
// down next come down farther out on that side; the trunk tips over and is back within two or three strides, the hips are lower, the arms go
// out. And whoever is about to run into a wall has their hands up before they are there. No physics in here, and nothing of the game either
// (docs/RAGDOLL_PLAN.md)
use super::balance::{seen, smooth, unseen, Wall};
use super::stagger::{against, flat, leant, spread, up, wrist, yaw_of, Pose, Rig, Swung, ARM, CHEST, HEAD, LEG, NECK, PELVIS, SIDE};
use glam::{Vec2, Vec3};

const REACT: f32 = 0.10; // seconds until anything is done about it
const HOLDS: f32 = 6.0; // m/s2: so hard the legs push them back into their own run
const OUT: f32 = 0.30; // no foot comes down farther than this from where the recording sets it down

#[derive(Clone, Debug, Default)]
pub struct Stride {
    pub u: Vec2,    // so much faster than the recorded run they go, over the ground, m/s
    pub over: Vec2, // what has come over them, and fades: trunk, arms and the next feet go by it
    pub since: f32, // the last of it
    went: Vec2,     // metres since the last picture
    lean: Swung<Vec2>, // of the trunk, over the ground, radians
    low: Swung<f32>,
    hands: Option<[Swung<Vec3>; 2]>,
    pub step: [Vec2; 2], // so far from where the recording has it each foot is
    ball: Option<[Vec2; 2]>, // where the recording had the balls of the feet
    alarm: f32,
    trips: f32,     // how much of it is the trunk alone that goes on
    wall: Option<(Wall, f32)>, // what they are about to run into, and in how many seconds
    pub up: f32,    // how far the hands are up against it
    odd: f32,
}
impl Stride {
    pub fn new(odd: f32) -> Stride {
        Stride { odd, ..Default::default() }
    }
    // something gives them this much speed
    pub fn struck(&mut self, by: Vec2) {
        self.u += by;
        self.over += by;
        self.since = 0.0;
        self.lean.v += by * 1.6;
    }
    // the feet stay behind, the trunk goes on so much faster than they do
    pub fn trip(&mut self, by: Vec2) {
        self.u += by * 0.3;
        self.over += by;
        self.trips = 1.0;
        self.since = 0.0;
        self.lean.v += by * 2.2;
    }
    pub fn sees(&mut self, wall: Option<(Wall, f32)>) {
        self.wall = wall.or(self.wall.map(|w| (w.0, 9.0)));
    }
    pub fn over(&self) -> bool {
        self.u.length() < 0.02 && self.lean.at.length() < 0.02 && self.alarm < 0.04 && self.low.at < 0.004 && self.up < 0.02 && self.step.iter().all(|s| s.length() < 0.012)
    }
    // one moment
    pub fn go(&mut self, dt: f32) {
        self.since += dt;
        self.went += self.u * dt;
        if self.since > REACT {
            let v = self.u.length();
            self.u -= self.u.normalize_or_zero() * (9.0 * v).min(HOLDS).min(v / dt) * dt;
            self.over *= (-dt / 0.42).exp();
            self.trips *= (-dt / 0.8).exp();
        }
    }
    // One picture: laid over the recorded pose `p`. Says how far they have been carried off, and the recorded run is to go along with that
    pub fn lay(&mut self, rig: &Rig, p: &mut Pose, dt: f32) -> Vec2 {
        let by = std::mem::take(&mut self.went);
        let yaw = yaw_of(p[PELVIS].1);
        let ball = |p: &Pose, i: usize| rig.on(p, LEG[i] + 2, rig.ball[i]);
        // ---- which feet stand in the recording: low, and slow over the ground
        let now = [0, 1].map(|i| ball(p, i));
        let was = self.ball.unwrap_or(now.map(flat));
        let heel = |p: &Pose, i: usize| rig.on(p, LEG[i] + 2, Vec3::new(rig.bones[LEG[i] + 2].at.x, rig.ball[i].y, rig.bones[LEG[i] + 2].at.z - 0.05));
        let sole = [0, 1].map(|i| now[i].y.min(heel(p, i).y));
        let ground = sole[0].min(sole[1]);
        let stands = [0, 1].map(|i| sole[i] - ground < 0.026 && (flat(now[i]) - was[i]).length() / dt.max(1e-3) < 1.7);
        p.iter_mut().for_each(|q| q.0 += up(by, 0.0));
        self.ball = Some([0, 1].map(|i| flat(ball(p, i))));
        // ---- the feet: one that stands stays where it is, the next one goes farther out
        let out = self.over * 0.36;
        for i in 0..2 {
            if stands[i] {
                self.step[i] -= by;
                // (never so far that the leg would have to be pulled off the ground)
                self.step[i] = self.step[i].clamp_length_max(0.42);
            } else {
                let mut to = seen(out.clamp_length_max(OUT), yaw);
                // (it does not step across the other one)
                let beside = seen(flat(rig.joint(p, LEG[i] + 2)) - flat(rig.joint(p, LEG[1 - i] + 2)) - self.step[1 - i], yaw).x * SIDE[i];
                to.x = SIDE[i] * (to.x * SIDE[i]).max(0.05 - beside.max(0.05));
                self.step[i] += ((unseen(to, yaw) - self.step[i]) * (1.0 - (-dt * 13.0).exp())).clamp_length_max(2.6 * dt);
            }
        }
        // ---- how far over they go
        let much = self.over.length();
        self.alarm = smooth(much, 0.10, 0.95).max(self.alarm * (-dt / 0.28).exp());
        let tilt = 0.30 * much.sqrt() * (1.0 + 0.45 * self.trips);
        let lean = seen(self.over.normalize_or_zero() * tilt, yaw);
        // (to the side a trunk does not go over as far)
        self.lean.go(unseen(Vec2::new(lean.x * 0.70, lean.y), yaw), if self.since < 0.35 { 11.0 } else { 7.0 }, 0.85, dt);
        self.low.go((0.075 * smooth(much, 0.10, 1.2) + 0.03 * self.trips * smooth(much, 0.2, 1.4)).min(0.11), 10.0, 1.0, dt);
        // ---- the hands up against a wall
        let near = self.wall.map_or(0.0, |w| smooth(w.1, 0.55, 0.28));
        self.up += (near - self.up).clamp(-dt / 0.30, dt / 0.16);

        // ================ the pose
        let base = p.clone();
        let l = seen(self.lean.at, yaw);
        for (k, side, fore) in [(0, 0.30, 0.40), (1, 0.60, 0.65), (2, 0.80, 0.82), (3, 1.0, 1.0), (NECK, 0.65, 0.55), (HEAD, 0.35, 0.20)] {
            p[k].1 = (leant(unseen(Vec2::new(l.x * side, l.y * fore), yaw)) * p[k].1).normalize();
        }
        for a in ARM {
            for k in a..a + 4 {
                p[k].1 = (p[CHEST].1 * base[CHEST].1.inverse() * base[k].1).normalize();
            }
        }
        // (the hips stay back a little under a trunk that goes over; and no higher than the legs reach)
        let feet = [0, 1].map(|i| rig.joint(&base, LEG[i] + 2) + up(self.step[i], 0.0));
        p[PELVIS].0 += up(self.lean.at * -0.06, -self.low.at);
        let mut down = 0.0f32;
        for i in 0..2 {
            let hip = rig.on(p, PELVIS, rig.bones[LEG[i]].at);
            let (l1, l2) = rig.leg(i);
            let most = (l1 + l2) * 0.988;
            let flat2 = flat(feet[i]).distance_squared(flat(hip));
            let own = rig.joint(&base, LEG[i]).distance(rig.joint(&base, LEG[i] + 2));
            // (a leg that was recorded straight may stay so)
            let most = most.max(own);
            down = down.max(hip.y - feet[i].y - (most * most - flat2).max(0.1).sqrt());
        }
        p[PELVIS].0.y -= down.min(0.12);
        rig.hang(p, 1);
        for i in 0..2 {
            let foot = base[LEG[i] + 2].1;
            rig.step(p, i, feet[i], foot, None);
        }
        rig.hang(p, 1);
        self.arms(rig, &base, p, yaw, dt);
        by
    }
    fn arms(&mut self, rig: &Rig, base: &Pose, p: &mut Pose, yaw: f32, dt: f32) {
        let calm = [0, 1].map(|i| wrist(rig, base, i, yaw));
        let hands = self.hands.get_or_insert_with(|| calm.map(|at| Swung { at, v: Vec3::ZERO }));
        let h = seen(self.over, yaw);
        let ahead = seen(flat(rig.joint(p, LEG[0] + 2) - rig.joint(p, LEG[1] + 2)), yaw).y;
        let much = self.alarm * 0.80;
        for i in 0..2 {
            // (they go on swinging with the run, only farther out)
            let to = calm[i].lerp(spread(h, (-SIDE[i] * ahead / 0.6).clamp(-1.0, 1.0), i, self.odd), much);
            if much < 0.01 && self.since > 0.5 {
                // (nothing of their own any more: the difference fades)
                let off = (hands[i].at - calm[i]) * (-dt / 0.09).exp();
                hands[i] = Swung { at: calm[i] + off, v: Vec3::ZERO };
            } else {
                hands[i].go(to, 15.0, 0.80, dt);
            }
            let share = smooth(hands[i].at.distance(wrist(rig, p, i, yaw)), 0.004, 0.05);
            if share > 0.0 {
                let h = hands[i].at.clamp_length_max(0.50);
                let to = rig.joint(p, ARM[i] + 1) + up(unseen(Vec2::new(h.x * SIDE[i], h.z), yaw), h.y);
                let pole = up(unseen(Vec2::new(0.35 * SIDE[i], -0.6), yaw), -0.7);
                rig.grasp(p, i, to, pole, share);
            }
        }
        rig.hang(p, CHEST);
        if let Some((w, _)) = self.wall {
            against(rig, p, &w, [self.up; 2]);
        }
    }
}
