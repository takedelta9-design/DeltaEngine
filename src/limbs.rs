// Whole-body IK: changes a finished pose (recorded or not) so that hands, feet and eyes go where they have to, and the rest of the body helps
// as it does in people: the pelvis sinks, the back bends and turns, heels come up, the shoulder blade follows the arm, eyes go before the head.
// Nothing in here knows what the hands are for; that is act.rs.
use super::motion::{arc, fit, twist, untwist, wrap};
use super::{eyes, Data, Pose, Rest, Rig};
use glam::{Quat, Vec2, Vec3};

// how the trunk is held against the pose below: sinks, goes to the side (left), goes ahead (m); pelvis tips forward, back bends, back turns
// to the left, back leans to the left (rad); heels off the floor (m)
pub type Bend = [f32; 8];
pub const LEAST: Bend = [0.0, -0.20, -0.34, -0.15, -0.30, -0.70, -0.42, 0.0];
pub const MOST: Bend = [0.60, 0.20, 0.26, 1.15, 0.80, 0.70, 0.42, 0.095];
const SPINE: [(&str, f32); 5] = [("spine05", 0.12), ("spine04", 0.30), ("spine03", 0.52), ("spine02", 0.76), ("spine01", 1.0)];

// how far each joint of each finger is closed, and how far the thumb stands against them
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub c: [[f32; 3]; 5],
    pub thumb: f32,
}
pub const OPEN: Hand = Hand { c: [[0.05, 0.10, 0.10], [0.12, 0.22, 0.14], [0.14, 0.24, 0.16], [0.16, 0.26, 0.18], [0.20, 0.30, 0.20]], thumb: 0.55 };
pub const FLAT: Hand = Hand { c: [[0.0, 0.05, 0.05], [0.02, 0.06, 0.04], [0.02, 0.05, 0.04], [0.02, 0.06, 0.04], [0.04, 0.08, 0.05]], thumb: 0.0 };
impl Hand {
    pub fn mix(&self, o: &Hand, k: f32) -> Hand {
        Hand { c: std::array::from_fn(|f| std::array::from_fn(|j| self.c[f][j] + (o.c[f][j] - self.c[f][j]) * k)), thumb: self.thumb + (o.thumb - self.thumb) * k }
    }
}
// a body's own measures
#[derive(Clone, Copy, Default)]
pub struct Size {
    pub leg: f32,      // hip joint to ankle
    pub arm: f32,      // shoulder joint to wrist
    pub ankle: f32,    // ankle above the floor
    pub hip: f32,      // hip joints above the floor, standing straight
    pub trunk: f32,    // shoulder joints above the hip joints
    pub wide: f32,     // half the width between the shoulder joints
    pub palm: f32,     // wrist to the base of the middle finger
    pub ball: f32,     // ankle to the ball of the foot, along the floor
}
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0) // the way a hand speeds up and slows down
}
// a turn as a bend (about which axis and how far) after a turn about `a` itself (how far)
fn apart(q: Quat, a: Vec3) -> (Vec3, f32) {
    let t = twist(q, a);
    let b = q * t.inverse();
    let b = if b.w < 0.0 { -b } else { b };
    (b.to_scaled_axis(), wrap(2.0 * Vec3::new(t.x, t.y, t.z).dot(a).atan2(t.w)))
}
// the same turn, no farther than a joint goes. u, v: the axes it bends about, most: how far (back and on about u, about v, turned)
fn within(q: Quat, a: Vec3, u: Vec3, v: Vec3, most: [f32; 4]) -> Quat {
    let (b, t) = apart(q, a);
    let (x, y) = (b.dot(u), b.dot(v));
    let k = (x / if x < 0.0 { most[0] } else { most[1] }).hypot(y / most[2]);
    // (what is asked beyond the end still shows a little: it does not come to a dead stop there)
    let soft = |k: f32| if k > 0.8 { 0.8 + 0.2 * (1.0 - (-(k - 0.8) / 0.2).exp()) } else { k };
    let b = b * if k > 0.8 { soft(k) / k } else { 1.0 };
    let r = t.abs() / most[3];
    (Quat::from_scaled_axis(b) * Quat::from_axis_angle(a, if r > 0.8 { t * soft(r) / r } else { t })).normalize()
}
const NECK: [f32; 4] = [0.95, 0.80, 0.55, 1.15];
const WRIST: [f32; 4] = [1.15, 1.20, 0.50, 1.45];
pub fn yaw_of(v: Vec3) -> f32 {
    v.x.atan2(v.z)
}
// where a part of the body faces, also when it is bent over so far that it looks at the ground: then its upper end points that way
pub fn heading(q: Quat) -> f32 {
    let z = q * Vec3::Z;
    yaw_of(z + q * Vec3::Y * (-z.y).clamp(0.0, 1.0))
}
pub fn down_of(v: Vec3) -> f32 {
    (-v.y).atan2(Vec2::new(v.x, v.z).length())
}

pub struct Limbs<'a> {
    rig: &'a Rig,
    d: &'a Data,
    r: &'a Rest,
    loc: Vec<Quat>, // each bone against the one above it
    was: (Vec<Quat>, Vec<Vec3>), // the pose as it came
    few: Vec<usize>, // when only some bones matter: these, in order
    pub pose: Pose,
    pub way: f32,   // where the body faces
    pub wall: Option<(Vec3, Vec3, f32)>, // hands on their way stay before it: a place on it, its normal, how high it is
}
impl Rig {
    pub fn size(&self, r: &Rest) -> Size {
        let j = |s: &str| r.j[self.b[s]];
        Size {
            leg: (j("lowerleg01.L") - j("upperleg01.L")).length() + (j("foot.L") - j("lowerleg01.L")).length(),
            arm: (j("lowerarm01.L") - j("upperarm01.L")).length() + (j("wrist.L") - j("lowerarm01.L")).length(),
            ankle: j("foot.L").y - r.floor,
            hip: j("upperleg01.L").y - r.floor,
            trunk: j("upperarm01.L").y - j("upperleg01.L").y,
            wide: j("upperarm01.L").x,
            palm: (r.j[self.hand[0][7]] - j("wrist.L")).length(),
            ball: j("toe3-1.L").z - j("foot.L").z,
        }
    }
}
impl<'a> Limbs<'a> {
    pub fn new(rig: &'a Rig, d: &'a Data, r: &'a Rest, pose: Pose, way: f32) -> Limbs<'a> {
        let loc = d.bones.iter().enumerate().map(|(i, b)| if b.parent == usize::MAX { pose.r[i] } else { pose.r[b.parent].inverse() * pose.r[i] }).collect();
        let was = (pose.r.clone(), pose.t.clone());
        Limbs { rig, d, r, loc, was, few: vec![], pose, way, wall: None }
    }
    fn id(&self, s: &str) -> usize {
        self.rig.b[s]
    }
    fn side(&self, n: &str, s: usize) -> usize {
        let mut b = [0u8; 24];
        b[..n.len()].copy_from_slice(n.as_bytes());
        b[n.len()..n.len() + 2].copy_from_slice([b".L", b".R"][s]);
        self.rig.b[std::str::from_utf8(&b[..n.len() + 2]).unwrap()]
    }
    pub fn at(&self, n: &str) -> Vec3 {
        self.pose.t[self.id(n)]
    }
    pub fn turn(&self, n: &str) -> Quat {
        self.pose.r[self.id(n)]
    }
    pub fn joint(&self, n: &str, s: usize) -> Vec3 {
        self.pose.t[self.side(n, s)]
    }
    pub fn held(&self, n: &str, s: usize) -> Quat {
        self.pose.r[self.side(n, s)]
    }
    pub fn face(&self) -> Quat {
        Quat::from_rotation_y(self.way)
    }
    pub fn hips(&self) -> Vec3 {
        (self.joint("upperleg01", 0) + self.joint("upperleg01", 1)) * 0.5
    }
    // between the eyes
    pub fn eye(&self) -> Vec3 {
        (self.at("eye.L") + self.at("eye.R")) * 0.5
    }
    // everything from the root outwards again
    fn chain(&mut self) {
        let one = |i: usize, o: &mut Pose| {
            let p = self.d.bones[i].parent;
            if p == usize::MAX {
                o.r[i] = self.loc[i];
            } else {
                o.r[i] = (o.r[p] * self.loc[i]).normalize();
                o.t[i] = o.t[p] + o.r[p] * (self.r.j[i] - self.r.j[p]);
            }
        };
        if self.few.is_empty() {
            (0..self.d.bones.len()).for_each(|i| one(i, &mut self.pose));
        } else {
            self.few.iter().for_each(|i| one(*i, &mut self.pose));
        }
    }
    // bones turned to face these ways in the room; parents must come before their children
    fn set(&mut self, l: &[(usize, Quat)]) {
        // the ones above have turned by then: follow the chain with what is known so far
        for (i, q) in l {
            let p = self.d.bones[*i].parent;
            if p == usize::MAX {
                self.loc[*i] = *q;
                self.pose.r[*i] = *q;
                continue;
            }
            // Walk up to the root and left-multiply to match root-to-parent composition without allocating.
            let mut r = self.loc[p];
            let mut cur = self.d.bones[p].parent;
            while cur != usize::MAX {
                r = self.loc[cur] * r;
                cur = self.d.bones[cur].parent;
            }
            self.loc[*i] = (r.inverse() * *q).normalize();
        }
        self.chain();
    }
    pub fn lift(&mut self, by: Vec3) {
        self.pose.t.iter_mut().for_each(|t| *t += by);
    }
    // the pelvis put somewhere: the middle between the hip joints, and its turn
    pub fn seat(&mut self, hips: Vec3, turn: Quat) {
        let root = self.id("root");
        let mid = (self.r.j[self.side("upperleg01", 0)] + self.r.j[self.side("upperleg01", 1)]) * 0.5;
        self.loc[root] = turn;
        self.pose.t[root] = hips - turn * (mid - self.r.j[root]);
        self.chain();
    }
    // trunk and pelvis; feet have to be put back afterwards. Arms go on hanging
    pub fn lean(&mut self, b: &Bend) {
        let f = self.face();
        let f_inv = f.inverse();
        let q = |pitch: f32, turn: f32, tilt: f32| f * Quat::from_rotation_y(turn) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(-tilt) * f_inv;
        let hips = self.hips() + f * Vec3::new(b[1], b[7] - b[0], b[2]);
        let root = self.pose.r[self.id("root")];
        let back: [(usize, Quat); 5] = std::array::from_fn(|idx| {
            let (n, k) = SPINE[idx];
            let i = self.id(n);
            (i, q(b[3] + b[4] * k, b[5] * k, b[6] * k) * self.pose.r[i])
        });
        let yaw_b = Quat::from_rotation_y(b[5]);
        let arm_ids = [
            self.side("upperarm01", 0),
            self.side("upperarm02", 0),
            self.side("upperarm01", 1),
            self.side("upperarm02", 1),
        ];
        let arms: [(usize, Quat); 4] = arm_ids.map(|i| (i, yaw_b * self.pose.r[i]));
        self.seat(hips, q(b[3], b[5] * 0.15, 0.0) * root);
        self.set(&back);
        let l: [(usize, Quat); 4] = arms.map(|(i, r)| (i, self.pose.r[i].slerp(r, 0.72)));
        self.set(&l);
    }
    // where the knee points in this picture, for a foot that is to go there
    pub fn knee(&self, s: usize, to: Vec3) -> Vec3 {
        let [a, a2, b, c] = ["upperleg01", "upperleg02", "lowerleg01", "foot"].map(|n| self.side(n, s));
        let line = (to - self.pose.t[a]).normalize_or(-Vec3::Y);
        let bent = (self.was.1[b] - self.was.1[a]).reject_from((self.was.1[c] - self.was.1[a]).normalize_or(Vec3::Y)) + (self.was.0[a2] * Vec3::Z) * 0.03;
        bent.normalize_or(Vec3::Z).reject_from(line).normalize_or((self.face() * Vec3::Z).reject_from(line).normalize_or(Vec3::Z))
    }
    // a foot: where its ankle goes, how the foot and its toes lie. w: 0 the knee points where it did .. 1 it bends towards `front`
    pub fn leg(&mut self, s: usize, to: Vec3, foot: Quat, toes: Quat, front: Vec3, w: f32) {
        let n = |n: &str| self.side(n, s);
        let (a, a2, b, c) = (n("upperleg01"), n("upperleg02"), n("lowerleg01"), n("foot"));
        let j = &self.r.j;
        let (v1, v2) = (j[b] - j[a], j[c] - j[b]);
        let (l1, l2) = (v1.length(), v2.length());
        let sum_l = l1 + l2;
        let from = self.pose.t[a];
        let gap = to - from;
        let gap_l = gap.length();
        let full = gap_l / sum_l;
        let (line, g) = (gap.normalize_or(-Vec3::Y), sum_l * if full > 0.98 { 0.98 + 0.018 * (1.0 - ((0.98 - full) * (1.0 / 0.018)).exp()) } else { full.max(0.22) });
        let (o1, o2) = (self.was.0[a2], self.was.0[b]);
        // the knee points as it did, turned with the leg: held against the new line alone it would turn over where that comes to lie along it
        let old = (self.was.1[c] - self.was.1[a]).normalize_or(-Vec3::Y);
        let bent = arc(old, line) * ((self.was.1[b] - self.was.1[a]).reject_from(old) + (o1 * Vec3::Z) * 0.03);
        let front = (bent.normalize_or(Vec3::Z) * (1.0 - w) + front.normalize_or(Vec3::Z) * w).reject_from(line).normalize_or((self.face() * Vec3::Z).reject_from(line).normalize_or(Vec3::Z));
        let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
        let knee = line * along + front * (l1 * l1 - along * along).max(0.0).sqrt();
        // turned about their own length as before, then swung
        let up = self.pose.r[self.id("root")];
        let axis = |q: Quat, v: Vec3, to: Vec3| { let q = arc(q * v, to) * q; let z = (q * Vec3::Z).reject_from(to).normalize_or(front); let t = front.reject_from(to).normalize_or(z); Quat::IDENTITY.slerp(arc(z, t), 0.85 * w) * q };
        let (th, sh) = (axis(o1, v1, knee), axis(o2, v2, line * g - knee));
        let mut l = [(0usize, Quat::IDENTITY); 9];
        l[0] = (a, untwist(up, th, v1, 0.4));
        l[1] = (a2, th);
        l[2] = (b, sh);
        l[3] = (c, foot);
        for (idx, &t) in self.rig.toes[s].iter().enumerate() {
            l[4 + idx] = (t, toes);
        }
        self.set(&l);
    }
    // how far the shin leans over the foot
    pub fn ankle_bend(&self, s: usize) -> f32 {
        let shin = self.joint("lowerleg01", s) - self.joint("foot", s);
        let f = self.held("foot", s);
        shin.dot(f * Vec3::Z).atan2(shin.dot(f * Vec3::Y))
    }
    // what a hand is like as modelled: where its fingers point, where its palm looks
    fn palm(&self, s: usize) -> (Vec3, Vec3) {
        let (hb, w) = (&self.rig.hand[s], self.r.j[self.side("wrist", s)]);
        let f = (self.r.j[hb[7]] - w).normalize();
        let k = (self.r.j[hb[4]] - self.r.j[hb[13]]).reject_from(f).normalize();
        let p = f.cross(k);
        (f, if p.y > 0.0 { -p } else { p })
    }
    // How far neck and wrists are bent, against chest and forearm, in degrees. Neck: down, to the left, sideways. Wrist: towards the palm, sideways,
    // turned in the forearm
    pub fn bends(&self) -> [Vec3; 3] {
        let neck = apart(self.turn("spine01").inverse() * self.turn("head"), Vec3::Y);
        let wrist = |s: usize| {
            let (f, p) = self.palm(s);
            let a = (self.r.j[self.side("wrist", s)] - self.r.j[self.side("lowerarm01", s)]).normalize();
            let (b, t) = apart(self.held("lowerarm01", s).inverse() * self.held("wrist", s), a);
            Vec3::new(b.dot(f.cross(p)), b.dot(p), t)
        };
        [Vec3::new(neck.0.x, neck.1, neck.0.z), wrist(0), wrist(1)].map(|v| v * 57.2958)
    }
    // a head and a hand as they can be, against chest and forearm
    fn head_can(&self, h: Quat) -> Quat {
        let c = self.turn("spine01");
        c * within(c.inverse() * h, Vec3::Y, Vec3::X, Vec3::Z, NECK)
    }
    fn hand_can(&self, s: usize, fore: Quat, q: Quat) -> Quat {
        let (f, p) = self.palm(s);
        let a = (self.r.j[self.side("wrist", s)] - self.r.j[self.side("lowerarm01", s)]).normalize();
        let u = f.cross(p).reject_from(a).normalize();
        fore * within(fore.inverse() * q, a, u, a.cross(u), WRIST)
    }
    // how hard it is on the wrist to hold a hand like that there: 1 at the end of what it can
    pub fn strain(&self, s: usize) -> f32 {
        let b = self.bends()[1 + s] / 57.2958;
        (b.x / if b.x < 0.0 { WRIST[0] } else { WRIST[1] }).hypot(b.y / WRIST[2]).hypot(0.8 * b.z / WRIST[3])
    }
    // the turn of a hand whose fingers point along `f` and whose palm looks along `p`
    pub fn hand(&self, s: usize, f: Vec3, p: Vec3) -> Quat {
        let (a, b) = self.palm(s);
        fit(a, b, f, p)
    }
    // a place in the hand, from the wrist: so far along the fingers (1: their base), so far out of the palm
    pub fn in_hand(&self, s: usize, along: f32, out: f32) -> Vec3 {
        let (f, p) = self.palm(s);
        let l = (self.r.j[self.rig.hand[s][7]] - self.r.j[self.side("wrist", s)]).length();
        f * l * along + p * out
    }
    // where a wrist is that is on its way: w 0 as before .. 1 all the way
    pub fn on_way(&self, s: usize, to: Vec3, palm: Quat, w: f32) -> (Vec3, Quat) {
        (self.path(s, to, w), self.held("wrist", s).slerp(palm, w))
    }
    // a wrist put somewhere. w: 0 as before .. 1 all the way; the elbow points towards `pole`. Returns how much the arm was too short
    pub fn arm(&mut self, s: usize, to: Vec3, palm: Quat, pole: Vec3, w: f32) -> f32 {
        let (to, palm) = self.on_way(s, to, palm, w);
        self.arm_to(s, to, palm, pole, w)
    }
    // the same, for the very place it is to be at now
    pub fn arm_to(&mut self, s: usize, to: Vec3, palm: Quat, pole: Vec3, w: f32) -> f32 {
        if w <= 0.0 {
            return 0.0;
        }
        let was: Vec<(usize, Quat)> = ["clavicle", "upperarm01", "upperarm02", "lowerarm01", "wrist"].iter().map(|n| self.side(n, s)).chain([self.rig.hand[s][0]]).map(|i| (i, self.pose.r[i])).collect();
        let mut short = self.arm_as(s, to, palm, pole, w);
        // a wrist bends only so far: the hand turns with the forearm then, and its palm stays where it was to be
        let mid = self.in_hand(s, 0.9, 0.02);
        let (mut at, mut q) = (to, palm);
        for _ in 0..3 {
            let can = self.hand_can(s, self.held("lowerarm01", s), palm);
            if can.angle_between(q) < 0.01 {
                break;
            }
            (at, q) = (to + palm * mid - can * mid, can);
            self.set(&was);
            short = self.arm_as(s, at, q, pole, w);
        }
        let _ = at;
        short
    }
    // without a look at the wrist
    pub fn arm_as(&mut self, s: usize, to: Vec3, palm: Quat, pole: Vec3, w: f32) -> f32 {
        let n = |n: &str| self.side(n, s);
        let (cl, a, a2, b, c, b2) = (n("clavicle"), n("upperarm01"), n("upperarm02"), n("lowerarm01"), n("wrist"), self.rig.hand[s][0]);
        let j = &self.r.j;
        let (v1, v2) = (j[b] - j[a], j[c] - j[b]);
        let (l1, l2) = (v1.length(), v2.length());
        let sum_l = l1 + l2;
        let hinge = v1.cross(v2);
        let (u0, f0) = (self.pose.r[a2], self.pose.r[b]);
        let old = (self.pose.t[b] - self.pose.t[a]).reject_from((self.pose.t[c] - self.pose.t[a]).normalize()).normalize_or(pole);
        // the shoulder blade goes with the arm: up when it is raised, forward when it has to reach far
        let v = to - self.pose.t[a];
        let v_l = v.length();
        let high = ((if v_l > 0.0 { v.y / v_l } else { 0.0 } + 0.35) * (1.0 / 1.35)).clamp(0.0, 1.0);
        let far = ((v_l / sum_l - 0.80) * 4.0).clamp(0.0, 1.0);
        let dir = self.pose.t[a] - self.pose.t[cl];
        let most = (high * 0.50 + far * 0.30).min(0.62) * w;
        let full = arc(dir, v);
        let part = Quat::IDENTITY.slerp(full, (most / full.to_axis_angle().1.abs().max(1e-3)).min(1.0));
        let up = part * self.pose.r[cl];
        self.set(&[(cl, up)]);
        let from = self.pose.t[a];
        let gap = to - from;
        let gap_l = gap.length();
        let short = (gap_l - sum_l * 0.995).max(0.0);
        let full = gap_l / sum_l;
        let g = sum_l * if full > 0.97 { 0.97 + 0.027 * (1.0 - ((0.97 - full) * (1.0 / 0.027)).exp()) } else { full.max(0.28) };
        let line = gap.normalize_or(-Vec3::Y);
        let e = smooth(w * 1.5);
        let pole = old.lerp(pole.reject_from(line).normalize_or(old), e).reject_from(line).normalize_or(old);
        let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
        let elbow = line * along + pole * (l1 * l1 - along * along).max(0.0).sqrt();
        let normal = pole.cross(line);
        // a little weight changes a little: the first part fades from the turns as they were
        let k = smooth(w * 4.0);
        let upper = (arc(u0 * v1, elbow) * u0).slerp(fit(v1, hinge, elbow, normal), k);
        let lower = (arc(f0 * v2, line * g - elbow) * f0).slerp(fit(v2, hinge, line * g - elbow, normal), k);
        let fore = lower * Quat::IDENTITY.slerp(twist(lower.inverse() * palm, v2), 0.55);
        self.set(&[(a, untwist(up, upper, v1, 0.4)), (a2, upper), (b, lower), (b2, fore), (c, palm)]);
        short
    }
    // where a hand is on its way from where it is (w 0) to `to` (w 1): straight, but a wide swing goes around the shoulder in front of the
    // body, not through it
    pub fn path(&self, s: usize, to: Vec3, w: f32) -> Vec3 {
        let (a, c) = (self.joint("upperarm01", s), self.joint("wrist", s));
        let line = c.lerp(to, w);
        let f = Quat::from_rotation_y(heading(self.turn("spine01")));
        let (p, q) = (f.inverse() * (c - a), f.inverse() * (to - a));
        let k = smooth((p.angle_between(q) - 0.9) / 0.9);
        let before = |p: Vec3| match self.wall {
            Some((e, n, top)) => p + n * (0.02 + 0.07 * (1.0 - w) - (p - e).dot(n)).max(0.0) * smooth((top + 0.05 - p.y) / 0.28),
            None => p,
        };
        if k <= 0.0 {
            return before(line);
        }
        let swing = |v: Vec3| { let a = v.z.atan2(-v.y); if a < -1.9 { a + std::f32::consts::TAU } else { a } }; // 0 down, then ahead, then up
        let (a0, a1) = (swing(p), swing(q));
        let (r0, r1) = (p.y.hypot(p.z), q.y.hypot(q.z));
        let (t, r) = (a0 + (a1 - a0) * w, r0 + (r1 - r0) * w);
        let x = p.x + (q.x - p.x) * w + [0.10, -0.10][s] * (std::f32::consts::PI * w).sin();
        before(line.lerp(a + f * Vec3::new(x, -t.cos() * r, t.sin() * r), k))
    }
    // where the chest faces. Bent over it looks at the floor, which is no direction: then the shoulders tell
    pub fn faces(&self) -> f32 {
        let q = self.turn("spine01");
        let z = q * Vec3::Z;
        yaw_of(z + (q * Vec3::X).cross(Vec3::Y) * z.y * z.y)
    }
    // where an elbow likes to be when the hand is at `to`: behind a hanging arm, below one held out, before and beside a raised one
    pub fn elbow(&self, s: usize, to: Vec3) -> Vec3 {
        let side = [1.0f32, -1.0][s];
        let c = Quat::from_rotation_y(heading(self.turn("spine01")));
        let v = (c.inverse() * (to - self.joint("upperarm01", s))).normalize_or(Vec3::Z);
        let up = (v.y * 1.4).clamp(0.0, 1.0);
        c * Vec3::new(side * (0.42 + 0.45 * up), -0.25 - 0.85 * v.z, -0.12 + 0.55 * v.y)
    }
    // ---- fingers
    fn bones(&self, s: usize, f: usize, c: &[f32; 3], thumb: f32) -> [Quat; 3] {
        let hb = &self.rig.hand[s];
        let j = &self.r.j;
        let (fd, pd) = self.palm(s);
        let o = 1 + f * 3;
        let dir = (j[hb[o + 2]] - j[hb[o]]).normalize();
        let knuckles = (j[hb[4]] - j[hb[13]]).normalize();
        let mut k = knuckles.reject_from(dir).normalize();
        if f > 0 {
            if k.cross(dir).dot(pd) < 0.0 {
                k = -k;
            }
            return std::array::from_fn(|i| Quat::from_axis_angle(k, c[i]));
        }
        // the thumb first swings in front of the palm, then bends towards the fingers
        let to = (pd * 0.85 - knuckles.reject_from(fd).normalize() * 0.35 + fd * 0.55).normalize();
        let swing = Quat::IDENTITY.slerp(arc(dir, to), thumb);
        let bend = dir.cross((-knuckles).reject_from(dir).normalize()).normalize();
        [swing * Quat::from_axis_angle(bend, c[0]), Quat::from_axis_angle(bend, c[1]), Quat::from_axis_angle(bend, c[2])]
    }
    // points along a finger, from the wrist, for a hand as modelled: middle of each bone, ends of each bone
    fn finger(&self, s: usize, f: usize, c: &[f32; 3], thumb: f32) -> [Vec3; 6] {
        let hb = &self.rig.hand[s];
        let j = &self.r.j;
        let o = 1 + f * 3;
        let q = self.bones(s, f, c, thumb);
        let mut p = j[hb[o]] - j[self.side("wrist", s)];
        let mut r = Quat::IDENTITY;
        let mut out = [Vec3::ZERO; 6];
        for i in 0..3 {
            r *= q[i];
            let v = if i < 2 { j[hb[o + i + 1]] - j[hb[o + i]] } else { (j[hb[o + 2]] - j[hb[o + 1]]) * 0.82 };
            out[i * 2] = p + r * v * 0.55;
            p += r * v;
            out[i * 2 + 1] = p;
        }
        out
    }
    // closes a hand that is at `wrist`, turned `palm`, until every finger touches. far(p): how far p is from the surface of the thing
    pub fn close(&self, s: usize, wrist: Vec3, palm: Quat, far: &dyn Fn(Vec3) -> f32) -> Hand {
        const R: f32 = 0.0085;
        let mut h = OPEN;
        for f in 1..5 {
            let mut c = [0.0f32; 3];
            let free = |c: &[f32; 3], from: usize| self.finger(s, f, c, 0.0)[from..].iter().all(|p| far(wrist + palm * *p) > R);
            // all joints together, and once a bone lies on it the ones after it go on
            for joint in 0..3 {
                for _ in 0..44 {
                    let mut t = c;
                    for (k, q) in t.iter_mut().enumerate().skip(joint) {
                        *q += 0.036 * [1.0, 1.15, 0.75][k];
                    }
                    if t[joint] > [1.45, 1.75, 1.15][joint] || !free(&t, joint * 2) {
                        break;
                    }
                    c = t;
                }
            }
            h.c[f] = c;
        }
        // the thumb: the swing and bend that bring its tip nearest without going in
        let mut best = f32::MAX;
        for a in 0..9 {
            for b in 0..12 {
                let (t, c) = (a as f32 / 8.0, b as f32 * 0.09);
                let c = [c * 0.5, c, c * 0.9];
                let d = self.finger(s, 0, &c, t).map(|p| far(wrist + palm * p) - R);
                let e = d[5].abs() + d[4].max(0.0) * 0.4 + d.iter().map(|x| (-x).max(0.0) * 6.0).sum::<f32>() + 0.004 * (1.0 - t);
                if e < best {
                    best = e;
                    (h.c[0], h.thumb) = (c, t);
                }
            }
        }
        h
    }
    // only so much of what was changed stays
    pub fn blend(&mut self, o: &Pose, w: f32) {
        let root = self.id("root");
        for (i, b) in self.d.bones.iter().enumerate() {
            let a = if b.parent == usize::MAX { o.r[i] } else { o.r[b.parent].inverse() * o.r[i] };
            self.loc[i] = a.slerp(self.loc[i], w);
        }
        self.pose.t[root] = o.t[root].lerp(self.pose.t[root], w);
        self.chain();
    }
    // pelvis and back in the room, whatever they were: tips forward, bends, leans to the left
    pub fn trunk(&mut self, hips: Vec3, way: f32, pitch: f32, spine: f32, tilt: f32) {
        let q = |p: f32, t: f32| Quat::from_rotation_y(way) * Quat::from_rotation_x(p) * Quat::from_rotation_z(-t);
        let arm_ids = [
            self.side("upperarm01", 0),
            self.side("upperarm02", 0),
            self.side("upperarm01", 1),
            self.side("upperarm02", 1),
        ];
        let arms: [(usize, Quat); 4] = arm_ids.map(|i| (i, self.pose.r[i]));
        self.seat(hips, q(pitch, tilt));
        let l: [(usize, Quat); 5] = std::array::from_fn(|idx| {
            let (n, k) = SPINE[idx];
            (self.id(n), q(pitch + spine * k, tilt * (1.0 - 0.4 * k)))
        });
        self.set(&l);
        // arms hang down from a bent back, not along it
        let l: [(usize, Quat); 4] = arms.map(|(i, r)| (i, self.pose.r[i].slerp(r, 0.80)));
        self.set(&l);
    }
    pub fn fingers(&mut self, s: usize, h: &Hand, w: f32) {
        if w <= 0.0 {
            return;
        }
        for f in 0..5 {
            let q = self.bones(s, f, &h.c[f], h.thumb);
            for i in 0..3 {
                let b = self.rig.hand[s][1 + f * 3 + i];
                let loc = self.loc[b].slerp(q[i], w);
                self.loc[b] = loc;
                let p = self.d.bones[b].parent;
                let pr = self.pose.r[p];
                self.pose.r[b] = (pr * loc).normalize();
                self.pose.t[b] = self.pose.t[p] + pr * (self.r.j[b] - self.r.j[p]);
            }
        }
    }
    // ---- the trunk for a reach: which crouch, lean and turn brings the shoulders near enough with the least effort, still in balance?
    // to: hand, where its wrist goes. feet: where the ankles are
    pub fn reach(&self, to: &[(usize, Vec3)], feet: [Vec3; 2], z: &Size, guess: Option<&Bend>) -> Bend {
        let f = self.face();
        let f_inv = f.inverse();
        let mid = (feet[0] + feet[1]) * 0.5 + f * Vec3::Z * (z.ball * 0.42);
        // only what carries shoulders and hips is moved while trying
        let mut few: Vec<usize> = Vec::with_capacity(24);
        for s in 0..2 {
            for n in ["upperarm02", "upperleg01"] {
                let mut i = self.side(n, s);
                while i != usize::MAX && !few.contains(&i) {
                    few.push(i);
                    i = self.d.bones[i].parent;
                }
            }
        }
        few.sort_unstable();
        // overhead the back stays straight and the heels come up; two hands lift with the legs
        let high = to.iter().map(|(s, p)| (p.y - self.joint("upperarm01", *s).y) * (1.0 / 0.30)).fold(0.0f32, f32::max).clamp(0.0, 1.0);
        let k = |a: f32, b: f32| a + (b - a) * high;
        let w = [0.55, 0.16, 0.22, k(0.95, 0.30), k(0.70, 0.25), 0.65, k(0.34, 0.20), k(0.075, 0.14)];
        let inv_w: [f32; 8] = std::array::from_fn(|i| 1.0 / w[i]);
        let long = z.arm * 0.93 + 0.045 * high; // the shoulder blade gives some more
        let mut l = Limbs {
            rig: self.rig,
            d: self.d,
            r: self.r,
            loc: self.loc.clone(),
            was: (vec![], vec![]),
            few,
            pose: Pose { r: self.pose.r.clone(), t: self.pose.t.clone(), blink: 0.0 },
            way: self.way,
            wall: None,
        };
        let mut trial = |b: &Bend| {
            l.loc.copy_from_slice(&self.loc);
            l.pose.r.copy_from_slice(&self.pose.r);
            l.pose.t.copy_from_slice(&self.pose.t);
            l.lean(b);
            let mut e = 0.0;
            for (s, p) in to {
                let d = p.distance(l.joint("upperarm01", *s));
                let da = (d - long).max(0.0);
                let db = (z.arm * 0.55 - d).max(0.0);
                e += 900.0 * da * da + 60.0 * db * db;
            }
            for s in 0..2 {
                let d = feet[s].distance(l.joint("upperleg01", s));
                let dc = (d - z.leg * 0.985).max(0.0);
                let dd = (z.leg * 0.42 - d).max(0.0);
                e += 900.0 * (dc * dc + dd * dd);
            }
            let sh = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
            let over = f_inv * (l.hips() * 0.48 + sh * 0.52 - mid);
            let oz = (over.z.abs() - 0.07).max(0.0);
            let ox = (over.x.abs() - 0.07).max(0.0);
            e += 90.0 * (oz * oz + ox * ox);
            e + (0..8).map(|i| { let q = b[i] * inv_w[i]; q * q }).sum::<f32>() * 0.10
        };
        let mut b: Bend = guess.copied().unwrap_or([0.0; 8]);
        let mut e = trial(&b);
        let mut step = [0.16, 0.06, 0.08, 0.30, 0.24, 0.20, 0.12, 0.04].map(|s: f32| if guess.is_some() { s * 0.17 } else { s });
        for _ in 0..if guess.is_some() { 3 } else { 7 } {
            for _ in 0..3 {
                let mut any = false;
                for i in 0..8 {
                    for s in [1.0, -1.0] {
                        let mut t = b;
                        t[i] = (t[i] + s * step[i]).clamp(LEAST[i], MOST[i]);
                        let q = trial(&t);
                        if q < e - 1e-6 {
                            (b, e, any) = (t, q, true);
                            break;
                        }
                    }
                }
                if !any {
                    break;
                }
            }
            step.iter_mut().for_each(|s| *s *= 0.55);
        }
        b
    }
    // a whole arm turned in the shoulder
    pub fn raise(&mut self, s: usize, by: Quat) {
        let i = self.side("upperarm01", s);
        self.set(&[(i, by * self.pose.r[i])]);
    }
    // the upper back turns and bends a little more
    pub fn chest(&mut self, turn: f32, bend: f32) {
        let f = self.face();
        let f_inv = f.inverse();
        let l: [(usize, Quat); 3] = [("spine03", 0.35), ("spine02", 0.70), ("spine01", 1.0)].map(|(n, k)| {
            let i = self.id(n);
            (i, f * Quat::from_rotation_y(turn * k) * Quat::from_rotation_x(bend * k) * f_inv * self.pose.r[i])
        });
        self.set(&l);
    }
    // the head turned like this, half of it in the neck
    pub fn nod(&mut self, q: Quat) {
        let (n, h) = (self.id("neck03"), self.id("head"));
        let half = Quat::IDENTITY.slerp(q * self.pose.r[h].inverse(), 0.5) * self.pose.r[n];
        self.set(&[(n, half), (h, q)]);
    }
    // ---- head and eyes: the head faces (yaw, down), the eyes look (yaw, down), all in the room. w: 0 as before
    pub fn look(&mut self, head: (f32, f32), eye: (f32, f32), roll: f32, w: f32) {
        let chest = self.turn("spine01");
        // what is recorded of the head's own tilt stays
        let was = self.turn("head");
        let (y0, p0) = { let z = was * Vec3::Z; (yaw_of(z), down_of(z)) };
        let keep = (Quat::from_rotation_y(y0) * Quat::from_rotation_x(p0)).inverse() * was;
        let full = Quat::from_rotation_y(head.0) * Quat::from_rotation_x(head.1) * Quat::from_rotation_z(roll) * keep;
        // Bent over, left and right are no longer about the upright: the head turns on the neck it sits on
        let v = chest.inverse() * (Quat::from_rotation_y(head.0) * Quat::from_rotation_x(head.1) * Vec3::Z);
        let bent = chest * Quat::from_rotation_y(v.x.atan2(v.z.max(0.12)).clamp(-1.0, 1.0)) * Quat::from_rotation_x(down_of(v).clamp(-0.75, 0.65)) * keep;
        let low = smooth(((chest * Vec3::Y).y.clamp(-1.0, 1.0).acos() - 0.35) / 0.55);
        let h = was.slerp(self.head_can(full.slerp(bent, low)), w);
        let l: [(usize, Quat); 4] = [("neck01", 0.14), ("neck02", 0.30), ("neck03", 0.52), ("head", 1.0)].map(|(n, k)| {
            let i = self.id(n);
            (i, self.pose.r[i].slerp(chest.slerp(h, k), w))
        });
        self.set(&l);
        let h = self.turn("head");
        let to = h.inverse() * (Quat::from_rotation_y(eye.0) * Quat::from_rotation_x(eye.1) * Vec3::Z);
        let (y, p) = (yaw_of(to).clamp(-0.62, 0.62), down_of(to).clamp(-0.42, 0.50));
        let eye_q = Quat::from_rotation_y(y) * Quat::from_rotation_x(p);
        for e in ["eye.L", "eye.R"] {
            let i = self.id(e);
            let loc = self.loc[i].slerp(eye_q, w);
            self.loc[i] = loc;
            let par = self.d.bones[i].parent;
            let pr = self.pose.r[par];
            self.pose.r[i] = (pr * loc).normalize();
            self.pose.t[i] = self.pose.t[par] + pr * (self.r.j[i] - self.r.j[par]);
        }
        // lids go down with the eyes
        self.pose.blink = self.pose.blink.max((p - 0.10).clamp(0.0, 0.5) * 0.55 * w);
    }
}

// ---------------------------------------------------------------- where somebody looks
// Eyes jump to a new place after a moment, the head comes after them, and while it does the eyes stay on the place.
#[derive(Clone, Default)]
pub struct Gaze {
    pub eye: (f32, f32),  // in the room: yaw, down
    pub head: (f32, f32),
    v: (f32, f32),
    wait: f32,
    jump: bool,
    shut: f32,
    slow: (f32, f32), // how the head is recorded, without its bobbing
    on: bool,
    was: Option<Quat>, // how the head was in the last picture, against the way the body faces
    less: f32, // 1: the head is as recorded (whoever lies there looks at nothing), 0: it turns to what they look at
}
impl Gaze {
    // Away from it while they go down, back to it once they are up: to the side and down mean nothing to a head that lies there. Is any left?
    pub fn off(&mut self, off: bool, dt: f32) -> bool {
        self.less = if off { (self.less + dt / 0.35).min(1.0) } else { (self.less - dt / 0.5).max(0.0) };
        self.on &= self.less < 1.0;
        self.less < 1.0
    }
    // to: where to look (a direction), none: as recorded. body: where the chest faces, haste: 0 calm .. 1 quick
    pub fn step(&mut self, l: &mut Limbs, to: Option<Vec3>, haste: f32, t: f32, dt: f32) {
        let body = heading(l.turn("spine01"));
        let z = l.turn("head");
        let rec = (heading(z), down_of(z * Vec3::Z));
        if !self.on {
            *self = Gaze { eye: rec, head: rec, slow: rec, on: true, less: self.less, was: self.was, ..Default::default() };
        }
        let k = 1.0 - (-dt * 3.0).exp();
        self.slow = (self.slow.0 + wrap(rec.0 - self.slow.0) * k, self.slow.1 + (rec.1 - self.slow.1) * k);
        let bob = (wrap(rec.0 - self.slow.0), rec.1 - self.slow.1);
        let (y, p) = match to {
            Some(d) => (wrap(yaw_of(d) - body).clamp(-1.45, 1.45), down_of(d).clamp(-0.95, 1.15)),
            None => (wrap(self.slow.0 - body), self.slow.1 * 0.5),
        };
        // small changes are left to the eyes
        let share = |a: f32, few: f32, most: f32| { let k = ((a.abs() - 0.10) / 0.65).clamp(0.0, 1.0); few + (most - few) * k * (2.0 - k) };
        let goal = (body + y * share(y, 0.45, 0.92), p * share(p, 0.50, if p > 0.0 { 0.66 } else { 0.80 }));
        let half = 0.20 - 0.09 * haste;
        let r = 2.0 * std::f32::consts::LN_2 / half;
        let e = (-r * dt).exp();
        let spring = |x: f32, v: f32| { let j = v + x * r; ((x + j * dt) * e, (v - j * r * dt) * e) };
        let a = spring(wrap(self.head.0 - goal.0), self.v.0);
        let b = spring(self.head.1 - goal.1, self.v.1);
        (self.head, self.v) = ((goal.0 + a.0, goal.1 + b.0), (a.1, b.1));
        // the eyes
        let (gx, gy, _) = eyes(t);
        let aim = (body + y + gx * 0.5, p + gy * 0.5);
        let off = (wrap(aim.0 - self.eye.0), aim.1 - self.eye.1);
        let far = off.0.hypot(off.1);
        if far > 0.10 && !self.jump {
            self.wait += dt;
            if self.wait > 0.14 - 0.08 * haste {
                self.jump = true;
                if far > 0.45 && self.shut <= 0.0 {
                    self.shut = 0.22; // a blink hides a long jump
                }
            }
        } else if !self.jump {
            self.wait = 0.0;
        }
        let go = if self.jump { (dt * 9.0 / far.max(1e-4)).min(1.0) } else { 1.0 - (-dt * 14.0).exp() };
        self.eye = (self.eye.0 + off.0 * go, self.eye.1 + off.1 * go);
        if far * (1.0 - go) < 0.02 {
            (self.jump, self.wait) = (false, 0.0);
        }
        // eyes cannot look out of the side of the head
        let h = (self.head.0 + bob.0 * 0.35, self.head.1 + bob.1 * 0.35);
        self.eye = (h.0 + wrap(self.eye.0 - h.0).clamp(-0.60, 0.60), h.1 + (self.eye.1 - h.1).clamp(-0.40, 0.48));
        self.shut = (self.shut - dt).max(0.0);
        let lid = if self.shut > 0.0 { let q = self.shut / 0.22; (1.0 - (q * 2.0 - 1.0).abs()) * 1.6 } else { 0.0 };
        l.pose.blink = l.pose.blink.max(lid.min(1.0));
        let turned = wrap(self.head.0 - body);
        // the upper back goes a little of the way
        let w = smooth(1.0 - self.less);
        l.chest(turned * 0.16 * w, (self.head.1 - 0.25).max(0.0) * 0.22 * w);
        l.look(h, self.eye, -turned * 0.07, w);
        // whatever the back below it does, a head does not whip round
        let f = l.face();
        let q = l.turn("head");
        let now = f.inverse() * q;
        let now = self.was.map_or(now, |o| { let a = o.angle_between(now); if a > 9.0 * dt { o.slerp(now, 9.0 * dt / a) } else { now } });
        if self.was.is_some() && now.angle_between(f.inverse() * q) > 1e-3 {
            l.nod(f * now);
        }
        let q = l.turn("head");
        let can = q.slerp(l.head_can(q), w);
        if can.angle_between(q) > 1e-3 {
            l.nod(can);
        }
        self.was = Some(f.inverse() * can);
    }
    pub fn rest(&mut self) {
        self.on = false;
    }
}
