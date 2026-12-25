// The body of somebody in the world of phys.rs: twenty parts on joints that bend as far as those of people do, a muscle at every one of them,
// and the few unseen hands that may have hold of them. It can do two things: be put into a pose exactly, or follow one by its own strength.
// What pose that is, others decide (stagger.rs, fall.rs); how hard each muscle has to work for it, effort.rs works out beforehand.
//
// Three kinds of force, and they are never mixed up: muscles and struts pull between two parts of the body, they cannot move all of it; the
// ground gives what soles that stand can give; and what is missing then comes from outside, no more of it than `How::help` allows, and
// `helped` tells how much it was.
use super::effort::{effort, turned, Effort, Moves};
use super::phys::{Id, Met, Solid, Tie, World};
use super::stagger::{basis, fit, Bone, Pose, Rig, ARM, CHEST, HEAD, LEG, NO, PELVIS};
use glam::{Quat, Vec2, Vec3};

// one part of a body as it is made: between which joints it lies, how thick and heavy it is, how far its joint turns, and how strong
pub struct Limb {
    pub bone: String,   // that turns as it does (of upper arm and thigh the second one)
    pub anchor: String, // the joint that carries it
    pub twist: String,  // the bone of the forearm that turns half way with the hand
    pub end: String,
    pub up: usize,
    pub thick: f32,
    pub share: f32, // of the weight
    pub lim: [[f32; 2]; 3],
    pub most: f32, // N m
    pub kind: u8,  // for phys.rs: 0 limb, 1 trunk, head and thighs, 2 forearm and hand
}
#[rustfmt::skip]
pub fn limbs() -> Vec<Limb> {
    let d = |bone: &str, anchor: &str, twist: &str, end: &str, up: usize, thick: f32, share: f32, lim: [[f32; 2]; 3], most: f32, kind: u8| Limb {
        bone: bone.into(), anchor: anchor.into(), twist: twist.into(), end: end.into(), up, thick, share, lim, most, kind,
    };
    let back = [[-0.45, 0.62], [-0.42, 0.42], [-0.40, 0.40]];
    let mut v = vec![
        d("root", "root", "", "", NO, 0.11, 0.142, back, 0.0, 1),
        d("spine05", "spine05", "", "spine03", 0, 0.105, 0.110, back, 520.0, 1),
        d("spine03", "spine03", "", "spine01", 1, 0.115, 0.115, back, 480.0, 1),
        d("spine01", "spine01", "", "neck01", 2, 0.125, 0.125, back, 420.0, 1),
        d("neck01", "neck01", "", "head", 3, 0.052, 0.020, [[-0.62, 0.70], [-0.70, 0.70], [-0.46, 0.46]], 80.0, 1),
        d("head", "head", "", "", 4, 0.095, 0.068, [[-0.62, 0.72], [-0.80, 0.80], [-0.46, 0.46]], 70.0, 1),
    ];
    for e in [".L", ".R"] {
        let n = v.len();
        let j = |s: &str| format!("{s}{e}");
        v.push(d(&j("clavicle"), &j("clavicle"), "", &j("upperarm01"), 3, 0.048, 0.014, [[-0.35, 0.35], [-0.35, 0.35], [-0.35, 0.35]], 150.0, 0));
        // (upperarm02 has the true turn of the upper arm: upperarm01 is untwisted for the skin of the shoulder)
        v.push(d(&j("upperarm02"), &j("upperarm01"), "", &j("lowerarm01"), n, 0.044, 0.028, [[-1.20, 1.20], [-1.50, 1.40], [-1.45, 1.45]], 150.0, 0));
        v.push(d(&j("lowerarm01"), &j("lowerarm01"), &j("lowerarm02"), &j("wrist"), n + 1, 0.036, 0.017, [[0.0, 2.55]; 3], 95.0, 2));
        v.push(d(&j("wrist"), &j("wrist"), "", &j("finger3-1"), n + 2, 0.028, 0.007, [[-1.30, 1.30], [-1.25, 1.25], [-0.75, 0.75]], 32.0, 2));
    }
    for (s, e) in [".L", ".R"].into_iter().enumerate() {
        let n = v.len();
        let j = |s: &str| format!("{s}{e}");
        // outward the leg swings freely, inward it does not scissor
        let side = if s == 0 { [-0.42, 1.00] } else { [-1.00, 0.42] };
        v.push(d(&j("upperleg02"), &j("upperleg01"), "", &j("lowerleg01"), 0, 0.072, 0.100, [[-2.30, 0.80], [-0.70, 0.70], side], 600.0, 1));
        v.push(d(&j("lowerleg01"), &j("lowerleg01"), "", &j("foot"), n, 0.048, 0.046, [[0.0, 2.55]; 3], 520.0, 0));
        v.push(d(&j("foot"), &j("foot"), "", &j("toe3-1"), n + 1, 0.038, 0.015, [[-1.00, 0.82], [-0.45, 0.45], [-0.50, 0.50]], 420.0, 0));
    }
    v
}
// how a joint can turn
#[derive(Clone, Copy)]
enum Joint {
    None,
    Hinge(Vec3, f32, f32), // about this, from here to there
    Ball(Quat, Quat, [[f32; 2]; 3]), // as seen from the first part, from the second one; so far each way
}
impl Joint {
    // the nearest turn that the joint can do, a little short of its end
    fn within(&self, q: Quat) -> Quat {
        const SHORT: f32 = 0.05;
        match self {
            Joint::None => q,
            Joint::Hinge(x, a, b) => Quat::from_axis_angle(*x, about(q, *x).clamp(a + SHORT * 0.4, b - SHORT)),
            Joint::Ball(f, g, lim) => {
                let r = f.inverse() * q * *g;
                let r = if r.w < 0.0 { -r } else { r };
                let v: [f32; 3] = std::array::from_fn(|i| [r.x, r.y, r.z][i].clamp(((lim[i][0] + SHORT) * 0.5).sin(), ((lim[i][1] - SHORT) * 0.5).sin()));
                let l = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
                (*f * Quat::from_xyzw(v[0], v[1], v[2], (1.0 - l).max(0.0).sqrt()).normalize() * g.inverse()).normalize()
            }
        }
    }
}
// how far a turn goes about this axis
pub fn about(q: Quat, x: Vec3) -> f32 {
    let q = if q.w < 0.0 { -q } else { q };
    2.0 * Vec3::new(q.x, q.y, q.z).dot(x).atan2(q.w)
}

const SOLE: f32 = 0.007;

pub struct Part {
    pub id: Id,
    pub along: Vec3, // which way it lies at rest, and how long it is
    pub long: f32,
    pub thick: f32,
    pub hinge: Option<Vec3>,
    muscle: Option<Tie>,
    joint: Joint,
    most: f32,
}

impl Part {
    // the most its muscle can do. (The physics counts a hinge that is askew to its part about each way by itself: an elbow would get half as
    // much again)
    fn can(&self, heavy: f32) -> f32 {
        self.most * heavy / self.hinge.map_or(1.0, |x| x.abs().element_sum())
    }
}

// how a pose is to be followed
#[derive(Clone, Debug)]
pub struct How {
    pub stand: [f32; 2],  // how much each foot may bear, 0 to 1
    pub air: [bool; 2],   // this one is on its way: drawn along by the hips
    pub help: [f32; 3],   // the most that may come from outside: N over the ground, N up and down, N m
    pub gait: bool,       // it is the recorded walk that is followed: what no ground can give for it comes from outside
    pub quick: f32,       // of the muscles, 1/s
    pub pushed: Vec<(usize, Vec3)>, // what others push at which part, N: the muscles do not make up for that
}
impl Default for How {
    fn default() -> How {
        How { stand: [1.0; 2], air: [false; 2], help: [150.0, 150.0, 40.0], gait: false, quick: 30.0, pushed: vec![] }
    }
}

pub struct Flesh {
    pub parts: Vec<Part>,
    pub rig: Rig,
    pub tone: Vec<f32>, // of the muscle that carries each part: a blow makes it loose for a moment
    pub level: Vec<f32>, // and what it goes back to: 1 awake
    pub strength: f32,
    pub now: Vec<(Vec3, Quat, Vec3, Vec3)>, // place, turn, speed, spin: as of the last step
    pub met: Vec<Met>,
    pub goal: Pose,
    pub moves: Moves,
    pub loose: bool, // on its own, and not put into a pose
    pub spot: [Option<Vec2>; 2], // there the ball of a foot that stands is held
    pub last: Effort,
    pub helped: (Vec3, Vec3, f32), // what came from outside in the last step, N, N m; and how much of it drove them on, W
    hold: [Tie; 2],  // on the hips and on the chest
    strut: [Tie; 2], // from the hips to each foot
    pin: [Tie; 2],
    treads: Option<bool>,
    past: [bool; 2],
    free: Option<bool>, // others meet it as a real body
    grip: [Option<bool>; 2],
    lies: bool, // it slides over the ground as somebody does who fell
}

impl Flesh {
    // `j`: where the joints are at rest, `floor` how high the ground is then; `thick`: of every part
    pub fn new(w: &mut World, limbs: &[Limb], j: &dyn Fn(&str) -> Vec3, floor: f32, thick: &[f32], kg: f32, pose: &dyn Fn(usize, Vec3) -> (Vec3, Quat), person: u32) -> Flesh {
        let all: f32 = limbs.iter().map(|l| l.share).sum();
        let mut parts: Vec<Part> = vec![];
        let mut bones: Vec<Bone> = vec![];
        let mut elbow = [Vec3::ZERO; 2];
        for (k, l) in limbs.iter().enumerate() {
            let (a, b) = l.line(j);
            let r = thick[k];
            let foot = l.anchor.starts_with("foot");
            let (mid, form) = if foot {
                // the sole: from behind the heel to a little beyond the ball, or it would dig in as soon as they stand on that. A little
                // thicker than it looks: with somebody on it it sinks in by so much
                let (lo, hi) = (Vec3::new(a.x.min(b.x) - 0.044, floor - SOLE, a.z - 0.055), Vec3::new(a.x.max(b.x) + 0.044, a.y - 0.012, b.z + 0.020));
                ((lo + hi) * 0.5, Solid::Slab(Vec3::ZERO, ((hi - lo) * 0.5).max(Vec3::splat(0.012))))
            } else if a == b {
                (a, Solid::Ball(Vec3::ZERO, r))
            } else {
                let mid = (a + b) * 0.5;
                (mid, Solid::Rod(a - mid, b - mid, r))
            };
            let (at, q) = pose(k, mid);
            let id = w.part_of(form, kg * l.share / all, at, q, if foot { 1.1 } else { 0.65 }, l.kind, person);
            let seg = b - a;
            let (long, along) = (seg.length().max(0.05), seg.normalize_or(Vec3::Y));
            let on = j(&l.anchor);
            let (mut muscle, mut hinge, mut joint) = (None, None, Joint::None);
            if l.up != NO {
                let (up, m) = (parts[l.up].id, bones[l.up].mid);
                let side = if l.anchor.ends_with(".L") { 0 } else { 1 };
                if l.anchor.starts_with("lowerleg") {
                    let (u, v) = (on - bones[l.up].at, j(&l.end) - on);
                    let bend = u.angle_between(v) * if u.cross(v).x >= 0.0 { 1.0 } else { -1.0 };
                    hinge = Some(Vec3::X);
                    joint = Joint::Hinge(Vec3::X, -bend - 0.02, 2.55 - bend);
                } else if l.anchor.starts_with("lowerarm") {
                    let (u, v) = (on - bones[l.up].at, j(&l.end) - on);
                    let h = u.cross(v);
                    let x = if h.length() > 1e-4 { h.normalize() } else { u.cross(Vec3::Z).normalize_or(Vec3::Y * [-1.0, 1.0][side]) };
                    let bend = u.angle_between(v);
                    elbow[side] = x;
                    hinge = Some(x);
                    joint = Joint::Hinge(x, -bend - 0.02, 2.55 - bend);
                } else if l.anchor.starts_with("upperarm") {
                    // The shoulder turns round a middle where the arm hangs ahead and out: ahead and up it reaches everything, behind the back
                    // it does not get
                    let s = [1.0, -1.0][side];
                    let (e, r) = (j(&l.end), j(&format!("wrist{}", [".L", ".R"][side])));
                    let x = (e - on).cross(r - e).normalize_or((e - on).cross(Vec3::Z).normalize_or(Vec3::Y));
                    let to = Vec3::new(s * 0.42, -0.52, 0.74).normalize();
                    let pole = Vec3::new(s * 0.55, -0.50, -0.65).reject_from(to).normalize();
                    let g = Quat::from_mat3(&basis(along, x)).normalize();
                    joint = Joint::Ball((fit(along, x, to, pole.cross(to)) * g).normalize(), g, l.lim);
                } else {
                    joint = Joint::Ball(Quat::IDENTITY, Quat::IDENTITY, l.lim);
                }
                match joint {
                    Joint::Hinge(x, a, b) => w.hinge(up, id, on - m, on - mid, x, a, b),
                    Joint::Ball(f, g, lim) => w.ball_joint_framed(up, id, on - m, on - mid, f, g, lim),
                    Joint::None => {}
                }
                muscle = Some(w.muscle(up, id));
            }
            let (kg, turn) = w.heft(id);
            bones.push(Bone { up: l.up, at: on, mid, kg, turn });
            parts.push(Part { id, along, long, thick: r, hinge, muscle, joint, most: l.most });
        }
        let ball = [".L", ".R"].map(|e| j(&format!("toe3-1{e}")).with_y(floor));
        let rig = Rig { kg: bones.iter().map(|b| b.kg).sum(), bones, ball, wrist: [".L", ".R"].map(|e| j(&format!("wrist{e}"))), elbow };
        let hold = [PELVIS, CHEST].map(|k| w.anchor(parts[k].id, Vec3::ZERO));
        let strut = LEG.map(|l| w.strut(parts[PELVIS].id, parts[l + 2].id));
        let pin = [0, 1].map(|i| w.anchor(parts[LEG[i] + 2].id, rig.ball[i] - rig.bones[LEG[i] + 2].mid));
        let n = parts.len();
        let mut f = Flesh {
            parts, rig, tone: vec![1.0; n], level: vec![1.0; n], strength: 1.0, now: vec![], met: vec![Met::default(); n], goal: vec![], moves: Moves::still(n), loose: true, spot: [None; 2],
            last: Effort::default(), helped: Default::default(), hold, strut, pin, treads: None, past: [false; 2], free: None, grip: [None; 2], lies: false,
        };
        f.rest(w);
        f.sense(w);
        f.goal = f.seen();
        f
    }
    pub fn gone(&self, w: &mut World) {
        self.parts.iter().for_each(|p| w.remove(p.id));
    }
    pub fn seen(&self) -> Pose {
        self.now.iter().map(|n| (n.0, n.1)).collect()
    }
    // how everything lies and goes by now, and what it met in the last step
    pub fn sense(&mut self, w: &World) {
        self.now = self.parts.iter().map(|p| w.now(p.id)).collect();
        if self.loose {
            self.met = self.parts.iter().map(|p| w.met(p.id)).collect();
        }
    }
    // the weight of all of it: where, and how fast
    pub fn weight(&self) -> (Vec3, Vec3) {
        let s = self.now.iter().zip(&self.rig.bones).fold((Vec3::ZERO, Vec3::ZERO), |s, (n, b)| (s.0 + n.0 * b.kg, s.1 + n.2 * b.kg));
        (s.0 / self.rig.kg, s.1 / self.rig.kg)
    }
    // the ball of a foot, on the ground
    pub fn ball(&self, i: usize) -> Vec3 {
        let (n, b) = (&self.now[LEG[i] + 2], &self.rig.bones[LEG[i] + 2]);
        n.0 + n.1 * (self.rig.ball[i] - b.mid)
    }
    // How much higher a pose would have to be so that nothing of it is in the ground: the legs may be `give` metres too low. (The arms aside:
    // who presses on the ground with a hand wants it to be lower than it gets)
    pub fn sunk(&self, p: &Pose, floor: &dyn Fn(Vec2, f32) -> f32, give: f32) -> f32 {
        let mut most = f32::MIN;
        let mut deep = |at: Vec3, r: f32| most = most.max(floor(super::stagger::flat(at), at.y + 0.3) + r - at.y);
        for (k, q) in p.iter().enumerate() {
            if let Some(i) = (0..2).find(|i| k == LEG[*i] + 2) {
                let (b, ank) = (self.rig.ball[i], self.rig.bones[k].at);
                deep(self.rig.on(p, k, b), -give);
                deep(self.rig.on(p, k, Vec3::new(ank.x, b.y, ank.z - 0.05)), -give);
            } else if !(ARM[0]..LEG[0]).contains(&k) {
                let half = q.1 * self.parts[k].along * (self.parts[k].long * 0.5);
                let r = self.parts[k].thick - if k >= LEG[0] { give } else { 0.0 };
                deep(q.0 + half, r);
                deep(q.0 - half, r);
            }
        }
        most
    }
    pub fn load(&self, i: usize) -> f32 {
        self.met[LEG[i] + 2].still.y.max(0.0)
    }

    // ---------------- put into a pose
    pub fn put(&mut self, w: &mut World, p: &Pose, v: &[Vec3], spin: &[Vec3]) {
        self.rest(w);
        for (k, q) in p.iter().enumerate() {
            w.put(self.parts[k].id, q.0, q.1, v[k], spin[k]);
        }
    }
    // no muscle does anything
    fn rest(&mut self, w: &mut World) {
        if !std::mem::take(&mut self.loose) {
            return;
        }
        for p in &self.parts {
            if let Some(m) = p.muscle {
                w.pull(m, Quat::IDENTITY, Vec3::ZERO, 0.0, 0.0, 0.0, Vec3::ZERO);
            }
            w.force(p.id, Vec3::ZERO, Vec3::ZERO);
        }
        for t in self.hold.into_iter().chain(self.pin) {
            w.anchor_to(t, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, [0.0; 2], [0.0; 2], [0.0; 3]);
        }
        for t in self.strut {
            w.strut_to(t, Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
        }
        self.spot = [None; 2];
        self.falls(w, false);
        self.tone.fill(1.0);
        self.level.fill(1.0);
        self.met.fill(Met::default());
        self.helped = Default::default();
        self.passes(w, [false; 2]);
        self.mingles(w, false);
        self.stands(w, false);
    }
    // Whether other people feel all of them. As long as they stand and walk, only their trunk is there for whoever falls against it
    pub fn mingles(&mut self, w: &mut World, free: bool) {
        if self.free.replace(free) != Some(free) {
            self.parts.iter().enumerate().for_each(|(k, p)| w.mingles(p.id, free, !free && k >= ARM[0]));
        }
    }
    // whether arms, and head, thighs and shins, go through what stands fast. The trunk slides along it then
    pub fn passes(&mut self, w: &mut World, on: [bool; 2]) {
        if self.past[1] != on[1] {
            (PELVIS..ARM[0]).for_each(|k| w.grip(self.parts[k].id, if on[1] { 0.05 } else { 0.65 }));
        }
        let arms = ARM.into_iter().flat_map(|a| a + 1..a + 4).map(|k| (0, k));
        let legs = LEG.into_iter().flat_map(|l| l..l + 2).chain(CHEST + 1..HEAD + 1).map(|k| (1, k));
        for (n, k) in arms.chain(legs).filter(|(n, _)| self.past[*n] != on[*n]) {
            w.treads(self.parts[k].id, !on[n]);
        }
        self.past = on;
    }
    // whether shins and feet touch the floor: not as long as they are put where a pose has them, they would catch on every stair
    fn stands(&mut self, w: &mut World, on: bool) {
        if self.treads != Some(on) {
            self.treads = Some(on);
            for l in LEG {
                w.treads(self.parts[l + 1].id, on);
                w.treads(self.parts[l + 2].id, on);
            }
        }
    }
    // From now on it goes by itself. The last pose it was put into, and how it moved
    pub fn wake(&mut self, w: &mut World, p: &Pose, v: &[Vec3], spin: &[Vec3]) {
        if self.loose {
            return;
        }
        self.loose = true;
        self.stands(w, true);
        let mut goal = p.clone();
        self.square(&mut goal);
        self.goal = goal;
        self.moves = Moves::still(p.len());
        (self.moves.v, self.moves.w) = (v.to_vec(), spin.to_vec());
        self.grip = [None; 2];
        self.sense(w);
    }

    // The knee of a recorded leg gives a little sideways, that of this body does not: the thigh turns about itself until the knee can do
    // the rest. No joint moves by that
    fn square(&self, p: &mut Pose) {
        for l in LEG {
            let (hip, knee, ankle) = (self.rig.joint(p, l), self.rig.joint(p, l + 1), self.rig.joint(p, l + 2));
            let (u, v) = (knee - hip, ankle - knee);
            let x = p[l].1 * Vec3::X;
            let n = u.cross(v);
            // (which way a leg bends that is nearly straight nobody can tell: then it stays as it is)
            let bent = super::balance::smooth(n.length() / (u.length() * v.length()).max(1e-6), 0.03, 0.20);
            let n = x.lerp(n.normalize_or(x) * n.dot(x).signum(), bent);
            let b = &self.rig.bones;
            let (u0, v0) = (b[l + 1].at - b[l].at, b[l + 2].at - b[l + 1].at);
            // (the axis as it is at rest, seen by the thigh, is not quite square to it)
            let thigh = fit(u0, Vec3::X, u, n);
            let q = thigh.inverse() * v;
            let shin = thigh * Quat::from_axis_angle(Vec3::X, (-q.y * v0.z + q.z * v0.y).atan2(q.y * v0.y + q.z * v0.z));
            (p[l].1, p[l + 1].1) = (thigh, shin.normalize());
            for k in [l, l + 1] {
                p[k].0 = self.rig.on(p, b[k].up, b[k].at) + p[k].1 * (b[k].mid - b[k].at);
            }
        }
    }
    // The pose they follow is somewhere else than they thought, because the body is: that is not a movement, no muscle is to make one of it.
    // `on`: how much of it each leg goes along with, 0 for a foot that stands
    pub fn shift(&mut self, by: Vec3, faster: Vec3, on: [f32; 2]) {
        for k in 0..self.goal.len() {
            let much = match (0..2).find(|i| k >= LEG[*i] && k < LEG[*i] + 3) {
                Some(i) => on[i] + (1.0 - on[i]) * [0.78, 0.30, 0.0][k - LEG[i]],
                None => 1.0,
            };
            self.goal[k].0 += by * much;
            self.moves.v[k] += faster * much;
        }
    }
    // ---------------- follow a pose: it is to be reached at the end of the coming step
    pub fn follow(&mut self, w: &mut World, goal: &Pose, how: &How, dt: f32) {
        let n = self.parts.len();
        let mut goal = goal.clone();
        self.square(&mut goal);
        let was = std::mem::replace(&mut self.goal, goal.clone());
        self.moves.go(&was, &goal, dt);
        let e = effort(&self.rig, &self.seen(), &self.moves, how.stand, &how.pushed);
        let (v, spin) = (&self.moves.v, &self.moves.w);
        // (where it all has to be half way through the step: a spring that knew only the end of it would lead, one that knew only its
        // beginning would trail)
        let half: Pose = (0..n).map(|k| (goal[k].0 - v[k] * (0.5 * dt), (Quat::from_scaled_axis(spin[k] * (-0.5 * dt)) * goal[k].1).normalize())).collect();
        let heavy = self.rig.kg / 63.5;
        // ---- the muscles
        for k in 1..n {
            let p = &self.parts[k];
            let on = self.rig.bones[k].up;
            let mut aim = p.joint.within((half[on].1.inverse() * half[k].1).normalize());
            let mut vel = half[on].1.inverse() * (spin[k] - spin[on]);
            let mut give = self.now[on].1.inverse() * e.turn[k];
            if let Some(x) = p.hinge {
                aim = Quat::from_axis_angle(x, about(aim, x));
                (vel, give) = (x * vel.dot(x), x * give.dot(x));
            }
            let tone = self.tone[k].max(0.0);
            let (mut stiff, mut calm) = (e.far[k] * how.quick * how.quick * tone, 2.0 * e.far[k] * how.quick * tone.sqrt());
            if let Some(i) = (0..2).find(|i| k >= LEG[*i] && k < LEG[*i] + 3) {
                // a leg that carries is stiffer than it is heavy
                let j = k - LEG[i];
                let much = how.stand[i] * heavy;
                (stiff, calm) = if j == 2 && !how.gait && much > 0.0 {
                    // (the sole presses by tipping a little: an ankle that held it to its place would let nothing of that through)
                    (100.0 * much, 12.0 * much)
                } else {
                    (stiff.max([900.0, 900.0, 700.0][j] * much), calm.max([60.0, 40.0, 20.0][j] * much))
                };
            }
            w.pull(p.muscle.unwrap(), aim, vel.clamp_length_max(25.0), stiff, calm, p.can(heavy) * self.strength * tone.clamp(0.02, 1.0), give);
        }
        // ---- a foot on its way is drawn there by the hips, one that stands is held where it came down: as hard as it is pressed on the ground
        // rubs, and a little more
        let (hp, hq, hv, hw) = self.now[PELVIS];
        let (hp, hq) = (hp + hv * (0.5 * dt), (Quat::from_scaled_axis(hw * (0.5 * dt)) * hq).normalize());
        for i in 0..2 {
            let f = LEG[i] + 2;
            if how.air[i] {
                let vel = v[f] - hv - hw.cross(half[f].0 - hp);
                w.strut_to(self.strut[i], hq.inverse() * (half[f].0 - hp), hq.inverse() * vel, 3000.0 * heavy, 150.0 * heavy, 400.0 * heavy);
            } else {
                w.strut_to(self.strut[i], Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
            }
            let hold = how.stand[i] > 0.0 && !how.air[i];
            self.spot[i] = if hold { self.spot[i].or(Some(super::stagger::flat(self.ball(i)))) } else { None };
            let most = if hold { 0.75 * self.load(i) + 60.0 } else { 0.0 };
            let at = self.spot[i].unwrap_or_default();
            w.anchor_to(self.pin[i], Vec3::new(at.x, 0.0, at.y), Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, [60.0e3, 600.0], [0.0; 2], [most, 0.0, 0.0]);
            if self.grip[i] != Some(hold) {
                self.grip[i] = Some(hold);
                w.grip(self.parts[f].id, if hold { 1.1 } else { 0.05 });
            }
        }
        // ---- the help
        let m = self.rig.kg;
        let calm = 20.0 * m;
        let turn = [576.0 * heavy, 96.0 * heavy];
        let (go, round) = if how.gait { (e.left.0 / calm, e.left.1 / (2.0 * turn[1])) } else { (Vec3::ZERO, Vec3::ZERO) };
        // (nobody is pushed on by it but who stands almost still: it only holds back, and to the side)
        let (mut to, mut at) = (v[PELVIS] + go, half[PELVIS].0);
        let fast = super::stagger::flat(self.weight().1);
        if !how.gait && fast.length() > 0.30 {
            let way = super::stagger::up(fast.normalize(), 0.0);
            let much = ((at - hp) * (100.0 * m) + (to - self.now[PELVIS].2) * calm).dot(way);
            if much > 0.0 {
                at -= way * (at - hp).dot(way);
                to -= way * (to - self.now[PELVIS].2).dot(way);
            }
        }
        w.anchor_to(self.hold[0], at, to, half[PELVIS].1, spin[PELVIS] + round, [100.0 * m, calm], turn, how.help);
        w.anchor_to(self.hold[1], half[CHEST].0, v[CHEST], half[CHEST].1, spin[CHEST] + round, [0.0, 0.0], turn, [0.0, 0.0, how.help[2]]);
        self.last = e;
    }
    // Somebody who falls slides over the ground, their arms do not go through their own trunk, and nothing is fast enough to go through a wall
    pub fn falls(&mut self, w: &mut World, on: bool) {
        if std::mem::replace(&mut self.lies, on) == on {
            return;
        }
        for (k, p) in self.parts.iter().enumerate() {
            if on {
                w.drags(p.id, if k == ARM[0] + 3 || k == ARM[1] + 3 { 0.9 } else { 0.45 });
            } else if k != LEG[0] + 2 && k != LEG[1] + 2 {
                w.grip(p.id, 0.65);
            }
            w.swift(p.id, on);
        }
        for a in ARM {
            w.self_hit(self.parts[a + 2].id, on);
            w.self_hit(self.parts[a + 3].id, on);
        }
        self.grip = [None; 2];
    }
    // ---------------- or only bend: every part against the one before it, as fast as `spin` says, wherever all of it goes
    pub fn bend(&mut self, w: &mut World, aim: &[Quat], spin: &[Vec3], quick: f32, dt: f32) {
        self.falls(w, true);
        let n = self.parts.len();
        let heavy = self.rig.kg / 63.5;
        let e = effort(&self.rig, &self.seen(), &Moves::still(n), [0.0; 2], &[]);
        for k in 1..n {
            let p = &self.parts[k];
            let mut to = p.joint.within((Quat::from_scaled_axis(spin[k] * (-0.5 * dt)) * aim[k]).normalize());
            let mut vel = spin[k];
            if let Some(x) = p.hinge {
                (to, vel) = (Quat::from_axis_angle(x, about(to, x)), x * vel.dot(x));
            }
            let tone = self.tone[k].max(0.0);
            // (an elbow or a knee has more to hold than it is heavy)
            let far = e.far[k].max(if p.hinge.is_some() { 0.35 } else { 0.0 });
            w.pull(p.muscle.unwrap(), to, vel.clamp_length_max(20.0), far * quick * quick * tone, 2.0 * far * quick * tone.sqrt(), p.can(heavy) * self.strength * tone.clamp(0.01, 1.0), Vec3::ZERO);
        }
        for i in 0..2 {
            w.strut_to(self.strut[i], Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, 0.0);
            w.anchor_to(self.pin[i], Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, [0.0; 2], [0.0; 2], [0.0; 3]);
            self.spot[i] = None;
        }
        for h in self.hold {
            w.anchor_to(h, Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, Vec3::ZERO, [0.0; 2], [0.0; 2], [0.0; 3]);
        }
        self.goal = self.seen();
        self.moves = Moves::still(n);
        self.last = e;
    }
    // after the step: how much help there was
    pub fn tell(&mut self, w: &World) {
        let (a, b) = (w.gave(self.hold[0]), w.gave(self.hold[1]));
        let v = self.now[PELVIS].2;
        self.helped = (a.0, a.1 + b.1, a.0.dot(v));
    }
    // a blow: the muscles near where it struck give for a moment. Never those of the legs, they stand on them
    pub fn slack(&mut self, k: usize, much: f32) {
        let mut give = |k: usize, to: f32| {
            if k != NO && k > PELVIS && k < LEG[0] {
                self.tone[k] = self.tone[k].min(1.0 - (1.0 - to) * much);
            }
        };
        give(k, 0.25);
        give(self.rig.bones[k].up, 0.5);
        for a in ARM.into_iter().filter(|a| k > *a && k <= *a + 3) {
            (a + 1..=k).for_each(|c| give(c, 0.3));
        }
    }
    pub fn firm(&mut self, dt: f32) {
        self.tone.iter_mut().zip(&self.level).for_each(|(t, l)| *t += (l - *t).clamp(-5.0 * dt, 4.0 * dt));
    }
}

impl Limb {
    // from where to where it lies at rest
    pub fn line(&self, j: &dyn Fn(&str) -> Vec3) -> (Vec3, Vec3) {
        let n = self.anchor.as_str();
        match n {
            "root" => (j("upperleg01.L") + Vec3::Y * 0.05, j("upperleg01.R") + Vec3::Y * 0.05),
            "head" => (j(n) + Vec3::new(0.0, 0.09, 0.02), j(n) + Vec3::new(0.0, 0.09, 0.02)),
            _ if n.starts_with("wrist") => (j(n), j(n) + (j(&self.end) - j(n)) * 2.1),
            // (the shin ends above the ankle, or its round end would reach through the sole)
            _ if n.starts_with("lowerleg") => (j(n), j(&self.end) + (j(n) - j(&self.end)).normalize_or(Vec3::Y) * 0.10),
            _ => (j(n), j(&self.end)),
        }
    }
}
// Which feet carry somebody who goes as a pose goes: the lowest place of the sole is on the ground and stays where it is
pub fn treading(rig: &Rig, was: &Pose, now: &Pose, dt: f32, ground: [f32; 2]) -> [bool; 2] {
    let fast = super::stagger::flat(now[PELVIS].0 - was[PELVIS].0).length() / dt;
    [0, 1].map(|i| {
        let (k, b) = (LEG[i] + 2, rig.ball[i]);
        let heel = Vec3::new(rig.bones[k].at.x, b.y, rig.bones[k].at.z - 0.05);
        let q = [heel, b].map(|x| (rig.on(was, k, x), rig.on(now, k, x)));
        let low = if q[0].1.y < q[1].1.y { q[0] } else { q[1] };
        low.1.y - ground[i] < 0.026 && super::stagger::flat(low.1 - low.0).length() / dt < 0.4 + 0.3 * fast
    })
}
// speed and spin of every part, from two poses one after the other
pub fn speeds(was: &Pose, now: &Pose, dt: f32) -> (Vec<Vec3>, Vec<Vec3>) {
    was.iter().zip(now).map(|(a, b)| ((b.0 - a.0) / dt, turned(b.1 * a.1.inverse()) / dt)).unzip()
}
