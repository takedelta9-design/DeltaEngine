// What every joint of a body has to give so that all of it moves as it should: it carries what hangs on it, speeds it up and turns it, and
// the ground pushes back at the feet. Worked out from the pose alone, before anything goes wrong; the muscles in flesh.rs give this much
// anyway and need little strength for the rest. No physics library in here
use super::balance::{seen, unseen};
use super::stagger::{flat, up, yaw_of, Pose, Rig, LEG, NO, PELVIS};
use glam::{Mat3, Vec2, Vec3};

pub const G: f32 = 9.81;

// how every part goes and turns, in the room, and how fast that changes
#[derive(Clone, Debug, Default)]
pub struct Moves {
    pub v: Vec<Vec3>,
    pub w: Vec<Vec3>,
    pub a: Vec<Vec3>,
    pub b: Vec<Vec3>,
}
impl Moves {
    pub fn still(n: usize) -> Moves {
        Moves { v: vec![Vec3::ZERO; n], w: vec![Vec3::ZERO; n], a: vec![Vec3::ZERO; n], b: vec![Vec3::ZERO; n] }
    }
    // They were like that a moment ago and are like this now
    pub fn go(&mut self, was: &Pose, now: &Pose, dt: f32) {
        for k in 0..now.len() {
            let v = ((now[k].0 - was[k].0) / dt).clamp_length_max(12.0);
            let w = (turned(now[k].1 * was[k].1.inverse()) / dt).clamp_length_max(25.0);
            // (over two steps, or a corner in the way of a hand would be a blow)
            self.a[k] = (self.a[k] + ((v - self.v[k]) / dt).clamp_length_max(70.0)) * 0.5;
            self.b[k] = (self.b[k] + ((w - self.w[k]) / dt).clamp_length_max(250.0)) * 0.5;
            (self.v[k], self.w[k]) = (v, w);
        }
    }
}
// a turn as an axis, as long as the angle
pub fn turned(q: glam::Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let v = Vec3::new(q.x, q.y, q.z);
    let s = v.length();
    if s < 1e-7 { v * 2.0 } else { v * (2.0 * s.atan2(q.w) / s) }
}

#[derive(Clone, Debug, Default)]
pub struct Effort {
    pub turn: Vec<Vec3>,  // of the muscle at the joint that carries a part, on that part, N m in the room
    pub far: Vec<f32>,    // how hard the two sides of that joint are to turn against each other, kg m2
    pub press: [Vec3; 2], // what the ground gives to each foot, N
    pub at: [Vec3; 2],    // and where
    pub left: (Vec3, Vec3), // what nobody gives: a push at the hips, and a turning
}

// where a foot can be pressed from, the way it stands in this pose: nearest to `x`
fn sole(rig: &Rig, p: &Pose, i: usize, x: Vec2) -> Vec3 {
    let k = LEG[i] + 2;
    let ank = rig.bones[k].at;
    let low = rig.ball[i].y;
    let (heel, toe) = (rig.on(p, k, Vec3::new(ank.x, low, ank.z - 0.055)), rig.on(p, k, Vec3::new(rig.ball[i].x, low, rig.ball[i].z + 0.045)));
    let ball = rig.on(p, k, rig.ball[i]);
    // (on its ball, or on its heel, only that end of it carries)
    let tip = heel.y - ball.y;
    let (a, b) = if tip > 0.012 { (flat(ball) - (flat(toe) - flat(ball)) * 0.3, flat(toe)) } else if tip < -0.018 { (flat(heel), flat(heel).lerp(flat(ball), 0.25)) } else { (flat(heel), flat(toe)) };
    let yaw = yaw_of(p[k].1);
    let mid = (a + b) * 0.5;
    let half = (b - a).length() * 0.5;
    let d = seen(x - mid, yaw);
    up(mid + unseen(Vec2::new(d.x.clamp(-0.035, 0.035), d.y.clamp(-half, half)), yaw), heel.y.min(toe.y).min(ball.y))
}

// `carry`: how much each foot may bear, 0 to 1. `pushed`: what somebody else gives to this part of them, N
pub fn effort(rig: &Rig, p: &Pose, m: &Moves, carry: [f32; 2], pushed: &[(usize, Vec3)]) -> Effort {
    let n = p.len();
    let mut e = Effort { turn: vec![Vec3::ZERO; n], far: vec![0.0; n], ..Default::default() };
    // what each of them needs by itself
    let mut f = vec![Vec3::ZERO; n];
    let mut t = vec![Vec3::ZERO; n]; // (about the middle of the hips)
    let o = p[PELVIS].0;
    for k in 0..n {
        let b = &rig.bones[k];
        let q = Mat3::from_quat(p[k].1);
        let i = q * b.turn * q.transpose();
        f[k] = (m.a[k] + Vec3::Y * G) * b.kg;
        t[k] = (p[k].0 - o).cross(f[k]) + i * m.b[k] + m.w[k].cross(i * m.w[k]);
    }
    for &(k, by) in pushed {
        f[k] -= by;
        t[k] -= (p[k].0 - o).cross(by);
    }
    let (all, turn) = f.iter().zip(&t).fold((Vec3::ZERO, Vec3::ZERO), |s, x| (s.0 + *x.0, s.1 + *x.1));

    // ---- the ground gives it, from where it can
    let on = carry[0] + carry[1];
    if on > 0.01 && all.y > 30.0 {
        let much = on.min(1.0);
        let mut push = all * much;
        let side = flat(push).clamp_length_max(0.72 * push.y);
        push = up(side, push.y);
        let low = [0, 1].map(|i| rig.on(p, LEG[i] + 2, rig.ball[i]).y);
        let y = (low[0] * carry[0] + low[1] * carry[1]) / on - o.y;
        // the place from which this push turns them as they are to turn
        let x = Vec2::new((y * push.x + turn.z * much) / push.y, (y * push.z - turn.x * much) / push.y) + flat(o);
        let feet = [0, 1].map(|i| sole(rig, p, i, x));
        let gap = flat(feet[1]) - flat(feet[0]);
        let u = ((x - flat(feet[0])).dot(gap) / gap.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let share = [(1.0 - u) * carry[0], u * carry[1]];
        let share = if share[0] + share[1] > 1e-3 { share.map(|s| s / (share[0] + share[1])) } else { carry.map(|c| c / on) };
        for i in 0..2 {
            (e.press[i], e.at[i]) = (push * share[i], feet[i]);
            let k = LEG[i] + 2;
            f[k] -= e.press[i];
            t[k] -= (feet[i] - o).cross(e.press[i]);
        }
    }
    // ---- up from hands, head and feet: every joint gives what all beyond it needs
    let mut kg: Vec<(f32, Vec3, f32, f32)> = (0..n)
        .map(|k| {
            let b = &rig.bones[k];
            let x = p[k].0 - o;
            (b.kg, x * b.kg, x.length_squared() * b.kg, (b.turn.x_axis.x + b.turn.y_axis.y + b.turn.z_axis.z) / 3.0)
        })
        .collect();
    let total = kg.iter().fold((0.0, Vec3::ZERO, 0.0, 0.0), |s, x| (s.0 + x.0, s.1 + x.1, s.2 + x.2, s.3 + x.3));
    let about = |s: &(f32, Vec3, f32, f32), j: Vec3| (s.2 - 2.0 * j.dot(s.1) + s.0 * j.length_squared()).max(0.0) * (2.0 / 3.0) + s.3;
    for k in (1..n).rev() {
        let j = rig.joint(p, k) - o;
        e.turn[k] = t[k] - j.cross(f[k]);
        let beyond = kg[k];
        let (a, b) = (about(&beyond, j), about(&(total.0 - beyond.0, total.1 - beyond.1, total.2 - beyond.2, total.3 - beyond.3), j));
        e.far[k] = a * b / (a + b);
        let on = rig.bones[k].up;
        if on != NO {
            (f[on], t[on]) = (f[on] + f[k], t[on] + t[k]);
            kg[on] = (kg[on].0 + beyond.0, kg[on].1 + beyond.1, kg[on].2 + beyond.2, kg[on].3 + beyond.3);
        }
    }
    e.left = (f[PELVIS], t[PELVIS]);
    e
}
