// Active ragdoll character physics (docs/RAGDOLL_PLAN.md):
// 20 anatomical rigid bodies on framed joints with velocity-feedforward PD muscles, capture-point balance (ankle + hip + arm counterbalance +
// plane-aligned catch steps), localized partial ragdoll (arms & upper-body flinch), anatomical fall bracing (2-bone pole-aligned arm IK +
// forearm-vs-torso self-collision + impact relaxation), and smooth get-up/blend-back into animation.
use super::super::Scene;
use super::phys::{Id, Solid, Tie, World};
use crate::human::Pose;
use glam::{Mat3, Quat, Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Up,   // upright: quiet animation, partial arm/upper-body reaction, or full active balance
    Fall, // lost balance: anatomical bracing, head protection, impact absorption
    Down, // lying relaxed on the floor
    Rise, // getting up (recorded clip or procedural IK)
}

const NO: usize = usize::MAX;
const PELVIS: usize = 0;
const CHEST: usize = 3;
const NECK: usize = 4;
const HEAD: usize = 5;
pub const PART_PELVIS: usize = PELVIS;
pub const PART_CHEST: usize = CHEST;
// standing with the feet further apart than this, they step in again
const WIDE: f32 = 0.45;
// how much more those on the move do to straighten up again
const CRASH: f32 = 5.0; // m/s straight against a wall: from here on nobody stays on their feet
const REEL: f32 = 1.15;
const ARM: [usize; 2] = [6, 10]; // clavicle, upperarm, forearm, wrist
const LEG: [usize; 2] = [14, 17]; // thigh, shin, foot
const G: f32 = 9.81;

struct Part {
    bone: usize,       // primary orientation bone (upperarm02 / upperleg02 for humerus & femur)
    anchor: usize,     // proximal joint bone (upperarm01 / upperleg01 for humerus & femur; else == bone)
    twist_sub: usize,  // forearm twist bone (lowerarm02) driven from wrist pronation, or NO
    id: Id,
    mid: Vec3,         // rest-pose centre of this body
    up: usize,         // parent part index, or NO for pelvis
    muscle: Option<Tie>,
    most: f32,         // max muscle torque, N m
    axis: Option<Vec3>, // anatomical hinge axis (elbows & knees)
    rest_bend: f32,    // natural bend angle in rest pose (rad)
    reach: Vec3,       // unit vector along limb in rest pose
    len: f32,          // segment length in rest pose
    gain: f32,         // well-conditioned inertia multiplier for AccelerationBased motor
}

pub struct Body {
    parts: Vec<Part>,
    of: Vec<usize>,                      // bone index -> owning part index
    interp: Vec<(usize, usize, usize, f32)>, // intermediate spine/neck bones: (bone, part_a, part_b, alpha)
    kg: f32,                             // exact sum of physics part masses
    pub state: State,
    t: f32,                              // seconds in current state
    calm: f32,                           // seconds lying still
    cool: f32,                           // cooldown after standing up or landing a step
    struck: f32,                         // seconds since last external shove/impact
    fresh: f32,                          // grace window after act.rs hands control back
    // Frame-level animation pose snapshots (updated in begin_frame, interpolated across fixed physics substeps)
    wish: Vec<(Vec3, Quat)>,
    was: Vec<(Vec3, Quat)>,
    wish_v: Vec<Vec3>,                   // linear velocity of each part in the animation
    wish_w: Vec<Vec3>,                   // world angular velocity of each part in the animation
    frame_dt: f32,
    frame_jumped: bool,
    puppet: bool,                        // true when legs/pelvis follow animation directly
    self_col: bool,                      // forearm/hand vs torso self-collision active (Fall/Down)
    planted: [bool; 2],                  // per foot: planted (high friction) or swinging (low friction)
    step: Option<Step>,                  // active balance catch step
    pop: bool,
    // Graduated activation: untouched = crisp animation; arm bump = single arm physics; torso bump = upper-body flinch; hard shove = full balance
    acted: f32,
    awake: f32,                          // full-body active ragdoll timer
    upper: f32,                          // upper-body-only (spine + head + arms) active flinch timer
    upperback: f32,                      // blend-back timer for upper body
    arm: [f32; 2],                       // per-arm active timer
    back: f32,                           // blend-back timer for full body
    armback: [f32; 2],                   // per-arm blend-back timer
    armrest: [f32; 2],                   // cooldown since arm returned to animation
    spot: Option<Vec3>,
    clip: Option<(f32, Vec3, f32)>,
    clip_done: bool,
    busy: bool,
    plan: (Vec3, Vec3, bool),
    own: bool,
    squat: f32,
    rise: f32,
    ran: f32,
    idle: f32,
    tread: bool,
    pace: f32,
    caught: bool,
    easy: f32,
    reel: f32,                           // stumbling on at a jog or a run: for how long already, 0 when not
    lead: [Vec2; 2],                     // and how far ahead of its recorded place each foot comes down
    stood: [Option<Vec3>; 2],            // where each foot came down while they catch themselves: the leg holds it there
    halted: bool,                        // ran into something: until they stand steady again the legs go nowhere
    brace: f32,                          // for so long the hands are held out against it
    stuck: f32,                          // how long the legs have gone on without the body getting anywhere
    settle: f32,
    fall_ground: f32,                    // seconds torso/hips have contacted floor during Fall (for smooth impact relaxation)
    tip: Vec2,
    floor: f32,
    stand: f32,
    hit: Option<(Vec3, f32)>,
    chest_v: Vec3,
    head_down: bool,
    age: f32,
    pushes: Vec<(f32, usize, Vec3, f32)>,
    pub carried: Vec<(f32, Vec3)>,
    hands: [[(Vec3, Quat); 2]; 2],
    guides: [(Id, Tie); 2],
    whole: [f32; 2],
    pub strength: f32,
}

#[derive(Clone, Copy)]
struct Step {
    leg: usize,
    t: f32,
    long: f32,
    from: Vec3,
    to: Vec3,
}

struct Def {
    bone: String,
    anchor: String,
    twist_sub: String,
    end: String,
    up: usize,
    r: f32,
    frac: f32, // Dempster anthropometric mass fraction
    lim: [[f32; 2]; 3],
    most: f32,
    kind: u8,  // 0 = limb, 1 = torso/head/thigh, 2 = forearm/hand
}

fn defs() -> Vec<Def> {
    let d = |bone: &str, anchor: &str, twist_sub: &str, end: &str, up: usize, r: f32, frac: f32, lim: [[f32; 2]; 3], most: f32, kind: u8| Def {
        bone: bone.into(),
        anchor: anchor.into(),
        twist_sub: twist_sub.into(),
        end: end.into(),
        up,
        r,
        frac,
        lim,
        most,
        kind,
    };
    let back = [[-0.38, 0.52], [-0.36, 0.36], [-0.32, 0.32]];
    let mut v = vec![
        d("root", "root", "", "", NO, 0.11, 0.142, back, 0.0, 1),
        d("spine05", "spine05", "", "spine03", 0, 0.105, 0.110, back, 340.0, 1),
        d("spine03", "spine03", "", "spine01", 1, 0.115, 0.115, back, 320.0, 1),
        d("spine01", "spine01", "", "neck01", 2, 0.125, 0.125, back, 300.0, 1),
        d("neck01", "neck01", "", "head", 3, 0.052, 0.020, [[-0.48, 0.58], [-0.55, 0.55], [-0.38, 0.38]], 65.0, 1),
        d("head", "head", "", "", 4, 0.095, 0.068, [[-0.48, 0.58], [-0.65, 0.65], [-0.38, 0.38]], 60.0, 1),
    ];
    for e in [".L", ".R"] {
        let n = v.len();
        v.push(d(&format!("clavicle{e}"), &format!("clavicle{e}"), "", &format!("upperarm01{e}"), 3, 0.048, 0.014, [[-0.35, 0.35], [-0.35, 0.35], [-0.35, 0.35]], 120.0, 0));
        // upperarm02 carries the true humeral rotation (upperarm01 is untwisted for deltoid skinning)
        v.push(d(&format!("upperarm02{e}"), &format!("upperarm01{e}"), "", &format!("lowerarm01{e}"), n, 0.044, 0.028, [[-1.20, 1.20], [-1.05, 1.40], [-1.45, 1.45]], 120.0, 0));
        v.push(d(&format!("lowerarm01{e}"), &format!("lowerarm01{e}"), &format!("lowerarm02{e}"), &format!("wrist{e}"), n + 1, 0.036, 0.017, [[0.0, 2.55]; 3], 80.0, 2));
        v.push(d(&format!("wrist{e}"), &format!("wrist{e}"), "", &format!("finger3-1{e}"), n + 2, 0.028, 0.007, [[-0.95, 0.95], [-1.25, 1.25], [-0.65, 0.65]], 28.0, 2));
    }
    for (s, e) in [".L", ".R"].into_iter().enumerate() {
        let n = v.len();
        // asymmetric abduction/adduction: leg swings outward freely, does not scissor impossibly inward
        let zlim = if s == 0 { [-0.28, 0.95] } else { [-0.95, 0.28] };
        v.push(d(&format!("upperleg02{e}"), &format!("upperleg01{e}"), "", &format!("lowerleg01{e}"), 0, 0.072, 0.100, [[-2.15, 0.65], [-0.55, 0.55], zlim], 340.0, 1));
        v.push(d(&format!("lowerleg01{e}"), &format!("lowerleg01{e}"), "", &format!("foot{e}"), n, 0.048, 0.046, [[0.0, 2.55]; 3], 320.0, 0));
        v.push(d(&format!("foot{e}"), &format!("foot{e}"), "", &format!("toe3-1{e}"), n + 1, 0.038, 0.015, [[-0.85, 0.68], [-0.32, 0.32], [-0.42, 0.42]], 210.0, 0));
    }
    v
}

// ---- quaternion & IK helpers (same conventions as motion.rs / limbs.rs)
fn rotvec(q: Quat) -> Vec3 {
    let q = if q.w < 0.0 { -q } else { q };
    let (a, t) = q.to_axis_angle();
    a * t
}
fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a.normalize_or(Vec3::Y), b.normalize_or(Vec3::Y))
}
fn basis(a: Vec3, b: Vec3) -> Mat3 {
    let a = a.normalize_or(Vec3::X);
    let b = b.reject_from(a).normalize_or(a.any_orthonormal_vector());
    Mat3::from_cols(a, b, a.cross(b))
}
fn fit(a: Vec3, b: Vec3, to_a: Vec3, to_b: Vec3) -> Quat {
    Quat::from_mat3(&(basis(to_a, to_b) * basis(a, b).transpose())).normalize()
}
fn twist(r: Quat, axis: Vec3) -> Quat {
    let a = axis.normalize_or(Vec3::Y);
    let t = a * Vec3::new(r.x, r.y, r.z).dot(a);
    let t = Quat::from_xyzw(t.x, t.y, t.z, r.w);
    let t = if t.length_squared() < 1e-8 { Quat::IDENTITY } else { t.normalize() };
    if t.w < 0.0 { -t } else { t }
}
fn untwist(up: Quat, full: Quat, axis: Vec3, share: f32) -> Quat {
    let r = up.inverse() * full;
    let t = twist(r, axis);
    (up * r * t.inverse() * Quat::IDENTITY.slerp(t, share)).normalize()
}

// how far apart the feet are for somebody who stands: one before the other is half as bad as side by side
fn apart(gap: Vec3, hips: Quat) -> f32 {
    let ahead = flat(hips * Vec3::Z).normalize_or(Vec2::Y);
    let gap = flat(gap);
    gap.perp_dot(ahead).abs().hypot(gap.dot(ahead) * 0.5)
}

// Plane-aligned 2-bone leg IK in pelvis local space: knee hinge axis (+X) stays strictly perpendicular to the stepping plane
// so forward, backward, AND sideways catch steps land accurately without twisting the knee sideways.
fn reach_leg(d: Vec3, l1: f32, l2: f32, thigh: Vec3, shin: Vec3, knee_axis: Vec3, side: f32) -> (Quat, Quat) {
    let g = d.length().clamp((l1 - l2).abs() + 0.05, (l1 + l2) * 0.985);
    let line = d.normalize_or(Vec3::NEG_Y);
    let pole_want = Vec3::new(0.10 * side, 0.0, 1.0);
    let pole = pole_want.reject_from(line).normalize_or(Vec3::Z);
    let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
    let knee_vec = line * along + pole * (l1 * l1 - along * along).max(0.0).sqrt();
    let shin_vec = line * g - knee_vec;
    let normal = pole.cross(line);
    let upper = fit(thigh, knee_axis, knee_vec, normal);
    let lower = fit(shin, knee_axis, shin_vec, normal);
    (upper, (upper.inverse() * lower).normalize())
}

// Plane-aligned 2-bone arm IK in chest local space: guarantees anatomical elbow flexion and humeral roll (never backward-twisted or tucked strangely).
fn reach_arm(
    sho_in_chest: Vec3,
    clav_dir: Vec3,
    v1: Vec3,
    v2: Vec3,
    l1: f32,
    l2: f32,
    hinge: Vec3,
    hand_in_chest: Vec3,
    pole_in_chest: Vec3,
    clav_share: f32,
) -> (Quat, Quat, Quat) {
    let gap = hand_in_chest - sho_in_chest;
    let g = gap.length().clamp((l1 - l2).abs() + 0.04, (l1 + l2) * 0.97);
    let line = gap.normalize_or(Vec3::NEG_Y);
    let pole = pole_in_chest.reject_from(line).normalize_or(Vec3::NEG_Z);
    let along = (l1 * l1 - l2 * l2 + g * g) / (2.0 * g);
    let elbow_vec = line * along + pole * (l1 * l1 - along * along).max(0.0).sqrt();
    let fore_vec = line * g - elbow_vec;
    let normal = pole.cross(line);
    let clav_full = arc(clav_dir, elbow_vec);
    let (_, ca) = clav_full.to_axis_angle();
    let clav = Quat::IDENTITY.slerp(clav_full, (clav_share * 0.45 / ca.abs().max(1e-3)).min(clav_share));
    let upper = fit(v1, hinge, elbow_vec, normal);
    let lower = fit(v2, hinge, fore_vec, normal);
    (clav, (clav.inverse() * upper).normalize(), (upper.inverse() * lower).normalize())
}

// Convex hull distance: how far `p` lies outside the support polygon spanned by `pts` (ZERO if inside)
fn outside(p: Vec2, pts: &[Vec2]) -> Vec2 {
    if pts.len() < 3 {
        return Vec2::ZERO;
    }
    let mut v = pts.to_vec();
    v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = vec![];
    for pass in 0..2 {
        let start = hull.len();
        let it: Box<dyn Iterator<Item = &Vec2>> = if pass == 0 { Box::new(v.iter()) } else { Box::new(v.iter().rev()) };
        for &q in it {
            while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], q) <= 0.0 {
                hull.pop();
            }
            hull.push(q);
        }
        hull.pop();
    }
    if hull.len() < 3 {
        return Vec2::ZERO;
    }
    let (mut inside, mut best) = (true, Vec2::splat(f32::MAX));
    for i in 0..hull.len() {
        let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
        if cross(a, b, p) < 0.0 {
            inside = false;
        }
        let near = a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        if (p - near).length_squared() < best.length_squared() {
            best = p - near;
        }
    }
    if inside { Vec2::ZERO } else { best }
}

fn smooth(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

impl Body {
    pub fn new(s: &Scene, w: &mut World) -> Body {
        Self::new_for(s, w, 1)
    }
    pub fn new_for(s: &Scene, w: &mut World, person_id: u32) -> Body {
        let (d, rest, pose) = (&s.d, &s.rest, &s.pose);
        let defs = defs();
        let bones: Vec<usize> = defs.iter().map(|f| d.bone(&f.bone)).collect();
        let anchors: Vec<usize> = defs.iter().map(|f| d.bone(&f.anchor)).collect();
        let mut of = vec![NO; d.bones.len()];
        for (i, b) in d.bones.iter().enumerate() {
            of[i] = bones
                .iter()
                .position(|&x| x == i)
                .or_else(|| anchors.iter().position(|&x| x == i))
                .unwrap_or(if b.parent == NO { NO } else { of[b.parent] });
        }
        let j = |n: &str| rest.j[d.bone(n)];
        // Rest-pose segment endpoints for each rigid body
        let line: Vec<(Vec3, Vec3)> = defs
            .iter()
            .map(|f| match f.anchor.as_str() {
                "root" => (j("upperleg01.L") + Vec3::Y * 0.05, j("upperleg01.R") + Vec3::Y * 0.05),
                "head" => {
                    let c = j("head") + Vec3::new(0.0, 0.09, 0.02);
                    (c, c)
                }
                n if n.starts_with("wrist") => (j(n), j(n) + (j(&f.end) - j(n)) * 2.1),
                n if n.starts_with("foot") => (j(n), j(&f.end)),
                // shin capsule ends above the ankle so its round cap never reaches under the flat sole
                n if n.starts_with("lowerleg") => (j(n), j(&f.end) + (j(n) - j(&f.end)).normalize_or(Vec3::Y) * 0.10),
                n => (j(n), j(&f.end)),
            })
            .collect();

        // Fit capsule radii from the character's actual skin mesh
        let mut wide = vec![(0.0f32, 0u32); defs.len()];
        for v in 0..d.nb.min(s.hang.len()).min(rest.p.len()) {
            let k = of[s.hang[v]];
            if k == NO {
                continue;
            }
            let (a, b) = line[k];
            let t = if a == b { 0.0 } else { ((rest.p[v] - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0) };
            wide[k] = (wide[k].0 + rest.p[v].distance(a + (b - a) * t), wide[k].1 + 1);
        }

        // Estimate realistic total body mass (compensating for overlapping capsule volumes so a slim build is ~60-65 kg, not 100+ kg!)
        let mut raw_vol = 0.0f32;
        let radii: Vec<f32> = defs
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let r = if wide[k].1 > 8 { (wide[k].0 / wide[k].1 as f32).clamp(f.r * 0.72, f.r * 1.55) } else { f.r };
                let (a, b) = line[k];
                raw_vol += if a == b { 4.19 * r * r * r } else { std::f32::consts::PI * r * r * (a.distance(b) + r * 1.33) };
                r
            })
            .collect();
        let total_kg = (raw_vol * 1000.0 * 0.62).clamp(48.0, 115.0);
        let frac_sum: f32 = defs.iter().map(|f| f.frac).sum();

        // Precompute exact anatomical elbow hinges from the rest skeleton (matching motion.rs / limbs.rs)
        let elbow_hinge = |side_idx: usize| -> (Vec3, f32) {
            let e = [".L", ".R"][side_idx];
            let (sho, elb, wri) = (j(&format!("upperarm01{e}")), j(&format!("lowerarm01{e}")), j(&format!("wrist{e}")));
            let (v1, v2) = (elb - sho, wri - elb);
            let h = v1.cross(v2);
            let axis = if h.length() > 1e-4 {
                h.normalize()
            } else {
                v1.cross(Vec3::Z).normalize_or(if side_idx == 0 { Vec3::NEG_Y } else { Vec3::Y })
            };
            (axis, v1.angle_between(v2))
        };
        let elbows = [elbow_hinge(0), elbow_hinge(1)];

        let mut parts: Vec<Part> = Vec::new();
        for (k, f) in defs.iter().enumerate() {
            let (a, b) = line[k];
            let r = radii[k];
            let foot = f.anchor.starts_with("foot");
            let m = total_kg * (f.frac / frac_sum);
            let (mid, form) = if foot {
                // Sole sits only 4 mm above rest.floor so standing on feet never causes an immediate 1.8 cm drop/sag
                let (lo, hi) = (Vec3::new(a.x.min(b.x) - 0.044, rest.floor + 0.004, a.z - 0.062), Vec3::new(a.x.max(b.x) + 0.044, a.y - 0.012, b.z + 0.046));
                let h = ((hi - lo) * 0.5).max(Vec3::splat(0.012));
                if std::env::var("BODY_LOG").is_ok() {
                    eprintln!("foot slab lo {lo:.3?} hi {hi:.3?} ankle {a:.3?} toe {b:.3?} floor {:.3}", rest.floor);
                }
                ((lo + hi) * 0.5, Solid::Slab(Vec3::ZERO, h))
            } else if a == b {
                (a, Solid::Ball(Vec3::ZERO, r))
            } else {
                let mid = (a + b) * 0.5;
                (mid, Solid::Rod(a - mid, b - mid, r))
            };
            let q = pose.r[bones[k]];
            let pos = pose.t[anchors[k]] + q * (mid - rest.j[anchors[k]]);
            let id = w.part_of(form, m, pos, q, if foot { 1.05 } else { 0.65 }, f.kind, person_id);
            let (mut muscle, mut axis, mut rest_bend) = (None, None, 0.0);
            let seg = b - a;
            let len = seg.length().max(0.05);
            let reach = seg.normalize_or(Vec3::Y);
            if f.up != NO {
                let (up, at) = (&parts[f.up], rest.j[anchors[k]]);
                if f.anchor.starts_with("lowerleg") {
                    let kne_axis = Vec3::X;
                    let rb = (rest.j[anchors[k]] - rest.j[up.anchor]).angle_between(j(&f.end) - rest.j[anchors[k]]);
                    let sign = if ((rest.j[anchors[k]] - rest.j[up.anchor]).cross(j(&f.end) - rest.j[anchors[k]])).dot(kne_axis) >= 0.0 { 1.0 } else { -1.0 };
                    rest_bend = rb * sign;
                    axis = Some(kne_axis);
                    w.hinge(up.id, id, at - up.mid, at - mid, kne_axis, -rest_bend - 0.02, 2.55 - rest_bend);
                } else if f.anchor.starts_with("lowerarm") {
                    let side_idx = if f.anchor.ends_with(".L") { 0 } else { 1 };
                    let (ax, rb) = elbows[side_idx];
                    axis = Some(ax);
                    rest_bend = rb;
                    w.hinge(up.id, id, at - up.mid, at - mid, ax, -rb - 0.02, 2.55 - rb);
                } else if f.anchor.starts_with("upperarm") {
                    // Frame shoulder limits around a natural forward-downward anatomical center so arms can reach forward/overhead
                    // easily but NEVER hyperextend backwards behind the torso!
                    let side_idx = if f.anchor.ends_with(".L") { 0 } else { 1 };
                    let side = if side_idx == 0 { 1.0 } else { -1.0 };
                    let (ax, _) = elbows[side_idx];
                    let center_dir = Vec3::new(side * 0.42, -0.52, 0.74).normalize();
                    let center_pole = Vec3::new(side * 0.55, -0.50, -0.65).reject_from(center_dir).normalize();
                    let q_center = fit(reach, ax, center_dir, center_pole.cross(center_dir));
                    let f2 = Quat::from_mat3(&basis(reach, ax)).normalize();
                    let f1 = (q_center * f2).normalize();
                    w.ball_joint_framed(up.id, id, at - up.mid, at - mid, f1, f2, f.lim);
                } else {
                    w.ball_joint(up.id, id, at - up.mid, at - mid, f.lim);
                }
                muscle = Some(w.muscle(up.id, id));
            }
            let twist_sub = if f.twist_sub.is_empty() { NO } else { d.bone(&f.twist_sub) };
            parts.push(Part { bone: bones[k], anchor: anchors[k], twist_sub, id, mid, up: f.up, muscle, most: f.most, axis, rest_bend, reach, len, gain: 1.0 });
        }

        // Exact physics total mass (includes per-part minimum floor)
        let kg: f32 = parts.iter().map(|p| w.kg(p.id)).sum();

        // Intermediate spine & neck bones that slerp smoothly between bounding physics parts
        let interp = vec![
            (d.bone("spine04"), 1, 2, 0.5),
            (d.bone("spine02"), 2, 3, 0.5),
            (d.bone("neck02"), 4, 5, 0.33),
            (d.bone("neck03"), 4, 5, 0.67),
        ];

        // Well-conditioned muscle inertia gains (never 600x overdamped explosions, still strong enough for legs & spine)
        let n = parts.len();
        for k in 1..n {
            let at = rest.j[parts[k].anchor];
            let below = |c: usize| {
                let mut c = c;
                while c != NO && c != k {
                    c = parts[c].up;
                }
                c == k
            };
            let leg = LEG.iter().any(|l| k >= *l && k <= *l + 2);
            let turned: f32 = (0..n)
                .filter(|&c| below(c) != leg)
                .map(|c| w.kg(parts[c].id) * parts[c].mid.distance_squared(at) + w.inertia(parts[c].id))
                .sum();
            let ratio = (turned / w.inertia(parts[k].id)).max(1.0);
            parts[k].gain = ratio.powf(0.68).clamp(1.0, 38.0);
        }

        let guides = [w.guide(parts[PELVIS].id), w.guide(parts[CHEST].id)];
        let whole = [PELVIS, CHEST].map(|k| {
            let turned: f32 = (0..n).map(|c| w.kg(parts[c].id) * parts[c].mid.distance_squared(parts[k].mid) + w.inertia(parts[c].id)).sum();
            (turned / w.inertia(parts[k].id)).powf(0.86).clamp(4.0, 140.0)
        });

        let pushes = std::env::var("BODY_PUSH")
            .unwrap_or_default()
            .split(';')
            .filter_map(|l| {
                let q: Vec<&str> = l.split_whitespace().collect();
                let part = match *q.get(1)? {
                    "head" => HEAD,
                    "chest" => CHEST,
                    "pelvis" => PELVIS,
                    "knee" => LEG[0] + 1,
                    "foot" => LEG[0] + 2,
                    "arm" => ARM[0] + 2,
                    _ => return None,
                };
                let (n, yaw) = (q.get(2)?.parse::<f32>().ok()?, q.get(3)?.parse::<f32>().ok()?.to_radians());
                Some((q[0].parse().ok()?, part, Vec3::new(yaw.sin(), 0.0, yaw.cos()) * n, q.get(4).and_then(|x| x.parse().ok()).unwrap_or(0.25)))
            })
            .collect();
        let stand = pose.t[anchors[PELVIS]].y - s.act.ground();

        if std::env::var("BODY_LOG").is_ok() {
            eprintln!("gains: {}", parts.iter().map(|p| format!("{:.1}", p.gain)).collect::<Vec<_>>().join(" "));
            eprintln!("body: {:.1} kg in {} parts, hips {:.2} m up", kg, parts.len(), stand);
        }

        let mut b = Body {
            parts,
            of,
            interp,
            kg,
            state: State::Up,
            t: 0.0,
            calm: 0.0,
            cool: 0.0,
            struck: 0.0,
            fresh: 0.0,
            wish: vec![],
            was: vec![],
            wish_v: vec![Vec3::ZERO; n],
            wish_w: vec![Vec3::ZERO; n],
            frame_dt: 1.0 / 60.0,
            frame_jumped: false,
            puppet: true,
            self_col: false,
            planted: [true; 2],
            step: None,
            pop: false,
            acted: 9.0,
            awake: 0.0,
            upper: 0.0,
            upperback: 0.0,
            arm: [0.0; 2],
            back: 0.0,
            armback: [0.0; 2],
            armrest: [9.0; 2],
            spot: None,
            clip: None,
            clip_done: false,
            busy: false,
            plan: (Vec3::ZERO, Vec3::Z, true),
            own: false,
            squat: 0.0,
            rise: 0.0,
            ran: 9.0,
            idle: 0.0,
            tread: false,
            pace: 0.0,
            caught: false,
            easy: 0.0,
            stood: [None; 2],
            halted: false,
            brace: 0.0,
            stuck: 0.0,
            reel: 0.0,
            lead: [Vec2::ZERO; 2],
            settle: 0.0,
            fall_ground: 0.0,
            tip: Vec2::ZERO,
            floor: 0.0,
            stand,
            hit: None,
            chest_v: Vec3::ZERO,
            head_down: false,
            age: 0.0,
            pushes,
            carried: vec![],
            hands: [[(Vec3::ZERO, Quat::IDENTITY); 2]; 2],
            guides,
            whole,
            strength: 1.0,
        };
        // Start legs non-treading while quiet animation plays
        for l in LEG {
            w.treads(b.parts[l + 1].id, false);
            w.treads(b.parts[l + 2].id, false);
        }
        b.wish = b.wished(s);
        b.was = b.wish.clone();
        b
    }

    pub fn gone(&self, w: &mut World) {
        for p in &self.parts {
            w.remove(p.id);
        }
        for g in self.guides {
            w.remove(g.0);
        }
    }

    fn wished(&self, s: &Scene) -> Vec<(Vec3, Quat)> {
        self.parts
            .iter()
            .map(|p| {
                let q = s.pose.r[p.bone];
                (s.pose.t[p.anchor] + q * (p.mid - s.rest.j[p.anchor]), q)
            })
            .collect()
    }

    pub fn carried_at(&self, at: Vec3, rot: Quat) -> (Vec3, Quat) {
        let h = if self.hands[0][0].0.distance(at) < self.hands[1][0].0.distance(at) { self.hands[0] } else { self.hands[1] };
        let d = (h[1].1 * h[0].1.inverse()).normalize();
        (h[1].0 + d * (at - h[0].0), (d * rot).normalize())
    }

    // External shove (N key in window: 480 N balance test, Shift+N: 1150 N hard knockdown)
    pub fn poke(&mut self, newtons: f32) {
        let a = self.pushes.len() as f32 * 2.4;
        self.pushes.push((self.age, CHEST, Vec3::new(a.sin(), 0.0, a.cos()) * newtons, 0.25));
    }

    // Directional physical shove on a specific body part (e.g. player/NPC bump, shoulder check, tackle)
    pub fn shove(&mut self, part: usize, force: Vec3, duration: f32) {
        let idx = part.min(self.parts.len().saturating_sub(1));
        self.pushes.push((self.age, idx, force, duration.max(0.05)));
        self.awake = self.awake.max(1.4);
        self.struck = self.struck.max(1.3);
        self.cool = 0.0;
        self.fresh = 0.0;
        if force.length_squared() > 1.0 {
            self.hit = Some((force.normalize(), 0.0));
        }
    }

    // Light localized upper-body flinch (gentle shoulder brush while walking past)
    pub fn flinch(&mut self, dir: Vec3) {
        if self.state == State::Up && self.awake <= 0.0 {
            self.upper = self.upper.max(0.55);
            if dir.length_squared() > 1e-4 {
                self.hit = Some((dir.normalize(), 0.0));
            }
        }
    }

    pub fn is_puppet(&self) -> bool {
        self.puppet
    }

    pub fn mass(&self) -> f32 {
        self.kg
    }

    pub fn pelvis_vel(&self, w: &World) -> Vec3 {
        w.now(self.parts[PELVIS].id).2
    }

    // who tumbles: the ground-side of their hips and how fast, if that is fast enough to break something
    pub fn falling(&self, w: &World) -> Option<(Vec3, Vec3)> {
        let (at, _, v, _) = w.now(self.parts[PELVIS].id);
        (self.state == State::Fall && v.length() > 2.5).then_some((at - Vec3::Y * 0.2, v))
    }
    pub fn halted(&self) -> bool {
        self.halted && self.state == State::Up
    }
    pub fn state(&self) -> &'static str {
        match self.state {
            State::Up => if self.puppet { "anim" } else { "balance" },
            State::Fall => "fall",
            State::Down => "down",
            State::Rise => "rise",
        }
    }

    fn set(&mut self, to: State, why: &str, s: &mut Scene) {
        if self.state != to {
            s.act.log.push(format!(
                "body: {} ({})",
                match to {
                    State::Up => "stands again",
                    State::Fall => "falls",
                    State::Down => "lies still",
                    State::Rise => "gets up",
                },
                why
            ));
            (self.state, self.t, self.calm, self.fall_ground) = (to, 0.0, 0.0, 0.0);
            if to == State::Fall {
                s.act.limp();
                if let Some(m) = &mut s.mover {
                    m.set_airborne(false);
                }
                for i in s.act.fell(&mut s.stage, self.chest_v) {
                    s.act.log.push(format!("body: lets go of the {}", s.stage.items[i].kind.name));
                }
            }
            if to == State::Up {
                self.cool = 0.85;
                self.acted = 0.0;
            }
        }
    }

    fn set_self_collision(&mut self, w: &mut World, on: bool) {
        if on != self.self_col {
            for a in ARM {
                w.self_hit(self.parts[a + 2].id, on);
                w.self_hit(self.parts[a + 3].id, on);
            }
            // who falls holds on to the ground with arms, legs and clothes, or a steep hillside would never let them go
            for p in &self.parts {
                w.swift(p.id, on);
                w.drags(p.id, if on { 1.5 } else { 0.65 });
                w.brakes(p.id, 0.04);
            }
            for (i, l) in LEG.into_iter().enumerate().filter(|_| !on) {
                w.grip(self.parts[l + 2].id, if self.planted[i] { 1.1 } else { 0.05 });
            }
            self.self_col = on;
        }
    }

    // ---- once per render frame, before the fixed 60 Hz physics ticks: snapshot animation pose & velocities
    pub fn begin_frame(&mut self, s: &Scene, dt: f32) {
        let wish = self.wished(s);
        self.was = std::mem::replace(&mut self.wish, wish);
        if std::mem::take(&mut self.pop) {
            self.was = self.wish.clone();
        }
        let dt_safe = dt.max(1e-4);
        self.frame_dt = dt_safe;
        self.frame_jumped = self.was[PELVIS].0.distance(self.wish[PELVIS].0) > 0.85;
        let n = self.parts.len();
        if self.frame_jumped {
            self.wish_v.fill(Vec3::ZERO);
            self.wish_w.fill(Vec3::ZERO);
        } else {
            for k in 0..n {
                let (pa, qa) = self.was[k];
                let (pb, qb) = self.wish[k];
                self.wish_v[k] = ((pb - pa) / dt_safe).clamp_length_max(if s.act.airborne() { 25.0 } else { 7.5 });
                self.wish_w[k] = (rotvec(qb * qa.inverse()) / dt_safe).clamp_length_max(15.0);
            }
        }
    }

    // ---- before each fixed 60 Hz physics tick
    pub fn step_before(&mut self, s: &mut Scene, w: &mut World, dt: f32, step_i: usize, steps: usize) {
        self.age += dt;
        self.t += dt;
        self.cool = (self.cool - dt).max(0.0);
        self.struck = (self.struck - dt).max(0.0);
        self.fresh = (self.fresh - dt).max(0.0);
        self.settle = (self.settle - dt).max(0.0);
        self.pushes.retain(|&(from, _, _, long)| self.age < from + long + 0.15);

        // Interpolate animation pose cleanly across substeps when render frame > 1/60 s
        let frac = (step_i + 1) as f32 / steps.max(1) as f32;
        let sub_wish: Vec<(Vec3, Quat)> = if steps <= 1 || self.frame_jumped {
            self.wish.clone()
        } else {
            (0..self.parts.len())
                .map(|k| (self.was[k].0.lerp(self.wish[k].0, frac), self.was[k].1.slerp(self.wish[k].1, frac)))
                .collect()
        };

        // (lying there after a collapse the floor is no knock against the arms)
        // (nor is the ground or the bag against hands that search it: bags.rs)
        let plain = matches!(s.act.name(), "-" | "walk") && !s.mover.as_ref().is_some_and(|m| m.down()) && !s.bags.digging() && !s.bags.handling();
        let acting = self.frame_jumped || !plain || self.fresh > 0.45 - dt * 1.5;

        let pelv_v = flat(self.wish_v[PELVIS]).length();
        self.pace += (pelv_v - self.pace) * (dt * 6.0).min(1.0);
        self.rise += (self.wish_v[PELVIS].y - self.rise) * (dt * 3.0).min(1.0);
        self.ran = if self.pace > 2.05 || self.rise.abs() > 0.14 { 0.0 } else { self.ran + dt };
        self.idle = if self.pace < 0.32 { self.idle + dt } else { 0.0 };
        self.acted = if s.act.name() == "-" { self.acted + dt } else { 0.0 };

        // ---- A fall too deep to land on their feet (act.rs): the body goes on as fast as they fall, and turns over forward a little
        if let (Some(v), State::Up) = (s.stage.tumble.take(), self.state) {
            let way = Vec3::new(v.x, 0.0, v.z);
            let spin = Vec3::Y.cross(way.normalize_or(Vec3::ZERO)) * (0.35 * way.length()).min(1.5);
            let (hips, hips_v) = (w.now(self.parts[PELVIS].id).0, self.wish_v[PELVIS]);
            for k in 0..self.parts.len() {
                let (p, q, ..) = w.now(self.parts[k].id);
                let own = (self.wish_v[k] - hips_v).clamp_length_max(3.0);
                w.put(self.parts[k].id, p, q, v + own + spin.cross(p - hips), self.wish_w[k].clamp_length_max(5.0) * 0.5 + spin);
            }
            (self.struck, self.fresh, self.cool, self.awake) = (1.4, 0.0, 0.0, 1.5);
            self.set(State::Fall, &format!("too deep to land on their feet, {:.1} m/s", v.length()), s);
        }

        // ---- Trigger evaluation (graduated: arm brush -> upper-body flinch -> full active balance -> true fall)
        if self.state == State::Up && plain && !self.frame_jumped {
            let pushed = self.pushes.iter().any(|&(from, _, _, long)| self.age >= from && self.age < from + long);

            // External loose-object & other-person impacts (walls do NOT register here)
            let mut max_hit = 0.0f32;
            let mut hit_dir = Vec3::ZERO;
            let mut upper_hit = 0.0f32;
            if self.acted > 0.85 && self.carried.is_empty() && s.stage.bump.length() < 0.05 {
                for k in 0..=HEAD {
                    let (imp, dir) = w.struck_dir(self.parts[k].id);
                    let (p_imp, p_dir, _) = w.struck_person(self.parts[k].id);
                    let f = (imp / dt).max((p_imp / dt) * 0.85);
                    let d = if p_imp * 0.85 > imp { p_dir } else { dir };
                    if f > upper_hit {
                        upper_hit = f;
                    }
                    if f > max_hit {
                        max_hit = f;
                        hit_dir = d;
                    }
                }
                for &l in &LEG {
                    for k in [l, l + 1] {
                        let (imp, dir) = w.struck_dir(self.parts[k].id);
                        let (p_imp, p_dir, _) = w.struck_person(self.parts[k].id);
                        let f = ((imp / dt) * 0.65).max((p_imp / dt) * 0.60);
                        let d = if p_imp * 0.60 > imp * 0.65 { p_dir } else { dir };
                        if f > max_hit {
                            max_hit = f;
                            hit_dir = d;
                        }
                    }
                }
            }

            // Run into something that stands fast (act.rs has stopped the legs, or turned them along it)
            if let (Some(k), true) = (s.stage.knock.take(), self.acted > 0.85) {
                let (into, way) = (k.into.length(), Vec3::new(k.into.x, 0.0, k.into.y).normalize_or(Vec3::Z));
                let along = Vec3::new(k.along.x, 0.0, k.along.y);
                let low = w.now(self.parts[LEG[0] + 2].id).0.y;
                let up = |p: Vec3| ((p.y - low) / 1.5).clamp(0.0, 1.0);
                if k.stops && (into > CRASH || k.low && into > 2.4) {
                    // the feet are stopped, the trunk goes on
                    for p in &self.parts {
                        let (at, q, _, spin) = w.now(p.id);
                        w.put(p.id, at, q, along + way * into * (0.35 + 0.65 * up(at)), spin);
                    }
                    (self.struck, self.fresh, self.cool, self.awake) = (1.4, 0.0, 0.0, 1.5);
                    let what = if k.low { "over something low" } else { "into a wall" };
                    self.set(State::Fall, &format!("ran {what} at {into:.1} m/s"), s);
                } else if into > 1.6 && (k.stops || self.struck <= 0.0) {
                    // thrown back, on the feet: the hands take part of it. Or only a shoulder struck, and on they go
                    let back = -way * if k.stops { (0.32 * into).min(1.5) } else { (0.22 * into).min(0.9) };
                    for (i, p) in self.parts.iter().enumerate() {
                        let (at, q, ..) = w.now(p.id);
                        let (v, spin) = if k.stops { (along * 0.5, Vec3::ZERO) } else { { let v = self.wish_v[i]; (v - way * v.dot(way).max(0.0), self.wish_w[i]) } };
                        w.put(p.id, at, q, v + back * (0.4 + 0.6 * up(at)), spin);
                    }
                    self.hit = Some((-way, 0.0));
                    (self.fresh, self.cool) = (0.0, 0.0);
                    if k.stops {
                        self.pace = 0.0; // (they stagger where they are, and do not stumble on)
                    }
                    (self.halted, self.brace) = (k.stops, if k.stops { 0.45 } else { 0.0 });
                    (self.struck, self.awake) = if k.stops { (0.25 + 0.06 * into, 0.8) } else { (0.6, 0.7) };
                    s.act.log.push(format!("body: {} at {into:.1} m/s", if k.stops { "thrown back by a wall" } else { "strikes a wall with the shoulder" }));
                }
            }
            // ...and a heavy crate that they push ahead of them too fast
            let ran_in = if self.acted > 0.85 { s.stage.shoved.length() } else { 0.0 };
            if self.state == State::Up && ran_in > 0.50 * self.pace && self.pace > 3.2 {
                let way = Vec3::new(s.stage.shoved.x, 0.0, s.stage.shoved.y);
                let low = w.now(self.parts[LEG[0] + 2].id).0.y;
                for p in &self.parts {
                    let (at, q, v, spin) = w.now(p.id);
                    w.put(p.id, at, q, v + way * (0.35 + 0.65 * ((at.y - low) / 1.5).clamp(0.0, 1.0)), spin);
                }
                (self.struck, self.fresh, self.cool, self.awake) = (1.4, 0.0, 0.0, 1.5);
                self.set(State::Fall, &format!("ran into a crate at {:.1} m/s", self.pace), s);
            }

            if self.state == State::Up && self.pace > 3.0 && max_hit > 850.0 {
                (self.struck, self.fresh, self.cool, self.awake) = (1.4, 0.0, 0.0, 1.5);
                self.set(State::Fall, &format!("ran into heavy object at {:.1} m/s ({:.0} N)", self.pace, max_hit), s);
            }

            // Full-body wake on shove or heavy loose strike
            if self.state == State::Up && (pushed || max_hit > 280.0) {
                if self.awake <= 0.0 {
                    s.act.log.push(if pushed {
                        "body: wakes, shoved".into()
                    } else {
                        format!("body: wakes, struck with {:.0} N", max_hit)
                    });
                    (self.struck, self.fresh, self.cool) = (1.3, 0.0, 0.0);
                    if !pushed && hit_dir.length_squared() > 0.1 {
                        self.hit = Some((hit_dir, 0.0));
                    }
                }
                self.awake = self.awake.max(1.3);
            } else if self.state == State::Up && self.awake <= 0.0 && upper_hit > 85.0 {
                // Localized upper-body physical flinch (torso + head + arms react while legs keep walking!)
                if self.upper <= 0.0 {
                    s.act.log.push(format!("body: upper body flinches ({:.0} N)", upper_hit));
                }
                self.upper = 0.65;
                if hit_dir.length_squared() > 0.1 {
                    self.hit = Some((hit_dir, 0.0));
                }
            }
        }

        if self.state != State::Up || self.caught || self.step.is_some() || self.struck > 0.0 {
            self.awake = self.awake.max(0.75);
        }
        self.awake = (self.awake - dt).max(0.0);
        self.brace = (self.brace - dt).max(0.0);
        // (steady on their feet they may go again at once)
        if self.halted && self.struck <= 0.0 && !self.caught && self.step.is_none() {
            (self.halted, self.awake) = (false, 0.0);
        }
        s.stage.knock = None;

        // Returning from act.rs (ledge, reach, door) starts calm in animation
        if self.state == State::Up && std::mem::replace(&mut self.busy, acting) && !acting && !self.caught && self.step.is_none() {
            (self.awake, self.struck, self.upper) = (0.0, 0.0, 0.0);
        }

        // They came down hard while on the move (act.rs): the trunk goes on over the feet, and the legs have to run after it
        if let (Some(v), State::Up, true) = (s.stage.trip.take(), self.state, plain) {
            let low = s.act.ground();
            for k in 0..self.parts.len() {
                let (p, q, ..) = w.now(self.parts[k].id);
                let up = ((p.y - low) / (self.stand * 1.6)).clamp(0.0, 1.0);
                w.put(self.parts[k].id, p, q, self.wish_v[k] + v * up, self.wish_w[k]);
            }
            (self.struck, self.fresh, self.cool, self.awake) = (0.9, 0.0, 0.0, 1.0);
            s.act.log.push(format!("body: stumbles out of a hard landing at {:.1} m/s", self.pace));
        }

        let quiet = self.state == State::Up && !acting && self.awake <= 0.0;
        if quiet && !self.puppet {
            self.back = 0.35;
            s.act.log.push("body: follows the animation again".into());
        }
        self.puppet = self.state == State::Up && (acting || quiet);

        // Hard shove while act.rs owns the body breaks the action and initiates a fall
        if self.puppet && !plain && self.pushes.iter().any(|&(from, _, by, long)| self.age >= from && self.age < from + long && by.length() * (1.0 - 0.6 * s.stage.steady) >= 550.0) {
            self.puppet = false;
            self.awake = 1.5;
            self.struck = 1.5;
            self.set(State::Fall, "shoved out of what they were doing", s);
        }

        // Enable forearm/hand vs torso self-collision ONLY during Fall & Down
        self.set_self_collision(w, matches!(self.state, State::Fall | State::Down));

        // Recorded get-up playback in State::Rise
        if self.state == State::Rise && !self.own && self.getup(s, w, dt) {
            return;
        }

        // ---- Quiet / Acting / Partial Ragdoll mode (legs & pelvis follow animation; bumped arms or upper body simulate cleanly!)
        if self.puppet {
            // Update upper-body flinch timer
            if self.upper > 0.0 {
                self.upper = (self.upper - dt).max(0.0);
                if self.upper <= 0.0 || !quiet {
                    self.upper = 0.0;
                    self.upperback = 0.25;
                }
            }
            // Per-arm obstacle compliance
            for h in 0..2 {
                let fast = (self.wish_v[ARM[h] + 3].length() - self.pace) > 2.2;
                self.armrest[h] = if self.arm[h] > 0.0 { 0.0 } else { self.armrest[h] + dt };
                let may = self.arm[h] > 0.0 || (!fast && self.armrest[h] > 1.0);
                let touched = quiet && may && self.carried.is_empty() && self.acted > 0.85 && (1..4).any(|d| w.pressed(self.parts[ARM[h] + d].id) / dt > 24.0);
                if touched {
                    if self.arm[h] <= 0.0 {
                        s.act.log.push(format!("body: {} arm gives way to what it touches", ["left", "right"][h]));
                    }
                    self.arm[h] = 0.45;
                } else if self.arm[h] > 0.0 {
                    self.arm[h] = (self.arm[h] - dt).max(0.0);
                    if self.arm[h] <= 0.0 || !quiet {
                        (self.arm[h], self.armback[h]) = (0.0, 0.28);
                    }
                }
            }
            if quiet && self.tread {
                for l in LEG {
                    w.treads(self.parts[l + 1].id, false);
                    w.treads(self.parts[l + 2].id, false);
                }
                self.tread = false;
            }
            let n = self.parts.len();
            let mut loose = vec![false; n];
            let upper_active = quiet && self.upper > 0.0;
            for (k, p) in self.parts.iter().enumerate() {
                let h = (0..2).find(|&h| k > ARM[h] && k <= ARM[h] + 3);
                let is_upper = k >= 1 && k <= ARM[1] + 3;
                let sim_part = (upper_active && is_upper) || h.map_or(false, |h| self.arm[h] > 0.0);
                if sim_part {
                    loose[k] = true;
                    let mut aim_q = sub_wish[p.up].1.inverse() * sub_wish[k].1;
                    // Apply flinch bend on spine during upper-body bump
                    if upper_active && k >= 1 && k <= CHEST {
                        if let Some((dir, t)) = self.hit {
                            let f = (t / 0.45 * std::f32::consts::PI).sin().max(0.0) * 0.20;
                            let l = sub_wish[CHEST].1.inverse() * dir;
                            aim_q = aim_q * arc(Vec3::Y, Vec3::Y + Vec3::new(l.x, 0.0, l.z) * f);
                        }
                    }
                    let rel_w = sub_wish[p.up].1.inverse() * (self.wish_w[k] - self.wish_w[p.up]);
                    let to = match p.axis {
                        Some(x) => {
                            let d = Vec3::new(aim_q.x, aim_q.y, aim_q.z).dot(x);
                            Quat::from_xyzw(x.x * d, x.y * d, x.z * d, aim_q.w).normalize()
                        }
                        None => aim_q,
                    };
                    let vel = match p.axis {
                        Some(x) => x * rel_w.dot(x),
                        None => rel_w,
                    };
                    w.flex(p.muscle.unwrap(), to, vel.clamp_length_max(12.0), 24.0, 0.95, p.most * 0.78 * self.strength, p.gain);
                    continue;
                }
                let (b, qb) = sub_wish[k];
                let left = h.map_or(0.0, |h| self.armback[h]).max(if is_upper { self.upperback } else { 0.0 }).max(self.back);
                if left > 0.0 {
                    let (at, rot, ..) = w.now(p.id);
                    let u = (dt / left).min(1.0);
                    let (to, tq) = (at.lerp(b, u), rot.slerp(qb, u));
                    w.put(p.id, to, tq, ((to - at) / dt).clamp_length_max(7.0), (rotvec(tq * rot.inverse()) / dt).clamp_length_max(14.0));
                    continue;
                }
                let (v, o) = if self.frame_jumped { (Vec3::ZERO, Vec3::ZERO) } else { (self.wish_v[k], self.wish_w[k]) };
                w.put(p.id, b, qb, v, o);
            }
            if let Some((_, t)) = &mut self.hit {
                *t += dt;
                if *t > 0.45 {
                    self.hit = None;
                }
            }
            self.back = (self.back - dt).max(0.0);
            self.upperback = (self.upperback - dt).max(0.0);
            self.armback = self.armback.map(|t| (t - dt).max(0.0));
            for (g, k) in self.guides.into_iter().zip([PELVIS, CHEST]) {
                w.lead(g, sub_wish[k].0, sub_wish[k].1, Vec3::ZERO, [0.0; 4], [0.0; 3], true);
            }
            for k in (1..n).filter(|&k| !loose[k]) {
                w.flex(self.parts[k].muscle.unwrap(), Quat::IDENTITY, Vec3::ZERO, 1.0, 1.0, 0.0, 1.0);
            }
            w.force(self.parts[PELVIS].id, Vec3::ZERO, Vec3::ZERO);
            (self.state, self.fresh, self.struck) = (State::Up, if quiet { 0.0 } else if plain { 0.45 - dt } else { 0.45 }, 0.0);
            return;
        }

        // ---- Full-Body Active Physics (State::Up awake, State::Fall, State::Down, State::Rise procedural)
        // a hand on a tree takes a good part of a shove
        let firm = 1.0 - 0.6 * s.stage.steady;
        for &(from, part, by, long) in &self.pushes {
            let by = by * firm;
            if self.age >= from && self.age < from + long {
                let p = &self.parts[part];
                w.blow(p.id, by * dt, w.middle(p.id));
                self.struck = self.struck.max(1.3);
                if self.age - dt < from {
                    self.hit = Some((by.normalize_or(Vec3::Z), 0.0));
                    s.act.log.push(format!("body: pushed with {:.0} N for {long:.2} s", by.length()));
                }
            }
        }

        // Legs stand on floor when balancing/falling/rising; during high-speed sprint/stairs keep them from snagging
        let tread = self.state != State::Up || self.ran > 0.8;
        if tread != self.tread {
            for l in LEG {
                w.treads(self.parts[l + 1].id, tread);
                w.treads(self.parts[l + 2].id, tread);
            }
            self.tread = tread;
        }
        // (a body that is shoved takes the animation along with it: that is no walk, and the feet of it stand)
        let goes = self.pace > 0.45 && s.mover.as_ref().map_or(true, |m| m.speed() > 0.45);
        for i in 0..2 {
            let f = LEG[i] + 2;
            let speed = if self.caught && !goes { 0.0 } else { flat(self.wish_v[f]).length() };
            let held = s.mover.as_ref().map_or(false, |m| m.foot_held(i));
            let plant = self.state != State::Up
                || (self.step.map_or(true, |st| st.leg != i)
                    && ((held && speed < 1.2) || speed < if self.planted[i] { 0.55 } else { 0.28 }));
            if plant != self.planted[i] || self.age <= dt * 1.5 {
                w.grip(self.parts[f].id, if plant { 1.1 } else { 0.05 });
                self.planted[i] = plant;
            }
        }

        let now: Vec<(Vec3, Quat, Vec3, Vec3)> = self.parts.iter().map(|p| w.now(p.id)).collect();
        let n = self.parts.len();

        // Carried item weight applied to hands
        let mut load = [0.0f32; 2];
        for &(kg, at) in self.carried.iter().filter(|_| self.state == State::Up) {
            let d = ARM.map(|a| sub_wish[a + 3].0.distance(at));
            let both = (d[0] - d[1]).abs() < 0.25;
            for h in 0..2 {
                load[h] += if both { kg * 0.5 } else if d[h] < d[1 - h] { kg } else { 0.0 };
            }
        }
        for h in 0..2 {
            w.force(self.parts[ARM[h] + 3].id, Vec3::NEG_Y * load[h] * G, Vec3::ZERO);
        }

        // Default joint targets & velocity feedforward from animation
        let mut aim: Vec<Quat> = (0..n)
            .map(|k| if self.parts[k].up == NO { Quat::IDENTITY } else { (sub_wish[self.parts[k].up].1.inverse() * sub_wish[k].1).normalize() })
            .collect();
        let mut aim_w: Vec<Vec3> = (0..n)
            .map(|k| {
                if self.parts[k].up == NO || self.state != State::Up {
                    Vec3::ZERO
                } else {
                    (sub_wish[self.parts[k].up].1.inverse() * (self.wish_w[k] - self.wish_w[self.parts[k].up])).clamp_length_max(12.0)
                }
            })
            .collect();
        let mut quick = vec![24.0f32; n];
        let mut calm_r = vec![0.95f32; n];
        let mut strong = vec![1.0f32; n];

        // ---- Balance controller (State::Up)
        self.tip = Vec2::ZERO;
        let mut bal = 1.0f32; // balance integrity [0..1]
        let mut support_mid = flat(now[PELVIS].0);
        let mut any_foot_down = false;

        if self.state != State::Up {
            (self.caught, self.step, self.squat, self.stood) = (false, None, 0.0, [None; 2]);
        }
        // Struck at a jog or a run nobody stops to take one step: they stumble on, and the legs try to stay under them
        let reeling = self.state == State::Up && self.struck > 0.0 && self.pace > if self.reel > 0.0 { 1.4 } else { 1.9 } && !self.caught;
        if !reeling {
            (self.reel, self.lead) = (0.0, [Vec2::ZERO; 2]);
        } else {
            self.reel += dt;
        }

        if self.state == State::Up {
            let kgs: Vec<f32> = self.parts.iter().map(|p| w.kg(p.id)).collect();
            let all: f32 = kgs.iter().sum();
            let com = (0..n).map(|k| now[k].0 * kgs[k]).sum::<Vec3>() / all;
            let vel = (0..n).map(|k| now[k].2 * kgs[k]).sum::<Vec3>() / all;
            let com_w = (0..n).map(|k| sub_wish[k].0 * kgs[k]).sum::<Vec3>() / all;
            let vel_w = (0..n).map(|k| self.wish_v[k] * kgs[k]).sum::<Vec3>() / all;

            let ankle_at = |k: usize, at: (Vec3, Quat)| at.0 + at.1 * (s.rest.j[self.parts[k].anchor] - self.parts[k].mid);
            let here = [0, 1].map(|i| ankle_at(LEG[i] + 2, (now[LEG[i] + 2].0, now[LEG[i] + 2].1)));
            let home = [0, 1].map(|i| ankle_at(LEG[i] + 2, sub_wish[LEG[i] + 2]));

            let ground = s.act.ground();
            any_foot_down = [0, 1].iter().any(|&i| w.touches(self.parts[LEG[i] + 2].id) || here[i].y < ground + 0.16);
            let feet: Vec<usize> = (0..2).filter(|&i| self.planted[i]).map(|i| LEG[i] + 2).collect();

            if !feet.is_empty() {
                let base = feet.iter().map(|&f| now[f].0).sum::<Vec3>() / feet.len() as f32;
                let base_w = feet.iter().map(|&f| sub_wish[f].0).sum::<Vec3>() / feet.len() as f32;
                let fall_t = ((com.y - base.y).max(0.35) / G).sqrt();
                let cp = flat(com) + flat(vel) * fall_t;

                // Support polygon from planted soles
                let mut soles = Vec::with_capacity(8);
                for i in 0..2 {
                    if !self.planted[i] && self.step.map_or(false, |st| st.leg == i) {
                        continue;
                    }
                    let f = flat(now[LEG[i] + 2].1 * Vec3::Z).normalize_or(Vec2::Y);
                    let side = Vec2::new(f.y, -f.x) * 0.048;
                    soles.extend([-0.065, 0.165].iter().flat_map(|&z| [flat(here[i]) + f * z + side, flat(here[i]) + f * z - side]));
                }
                let out = outside(cp, &soles);
                let walking = goes;
                self.tip = if walking {
                    (flat(com - base) + flat(vel) * fall_t) - (flat(com_w - base_w) + flat(vel_w) * fall_t)
                } else {
                    out
                };
                support_mid = (flat(here[0]) + flat(here[1])) * 0.5 + flat(now[PELVIS].1 * Vec3::Z) * 0.035;

                // Balance integrity stays solid up to ~38 deg lean and tapers smoothly toward true fall threshold
                let trunk_lean = (now[CHEST].0 - now[PELVIS].0).angle_between(sub_wish[CHEST].0 - sub_wish[PELVIS].0);
                let lean_ok = 1.0 - smooth(trunk_lean, 0.62, 1.05);
                let out_ok = 1.0 - smooth(out.length().max(self.tip.length()), 0.30, 0.78);
                bal = (lean_ok * (0.50 + 0.50 * out_ok)) * if any_foot_down { 1.0 } else { 0.0 };

                // ---- 1. Catch-step trigger (works BOTH standing AND when shoved mid-walk!)
                let step_thresh = if self.caught {
                    if self.settle > 0.0 { 0.095 } else { 0.05 }
                } else if walking {
                    0.16
                } else {
                    0.075
                };
                // where the feet of somebody belong who stands, and how far off they are
                let ahead = flat(now[PELVIS].1 * Vec3::Z).normalize_or(Vec2::Y);
                let under = [0.13, -0.13].map(|x| flat(now[PELVIS].0) + Vec2::new(ahead.y, -ahead.x) * x);
                let far = [0, 1].map(|i| under[i].distance(flat(here[i])));
                let need_step = self.step.is_none()
                    && !reeling
                    && self.fresh <= 0.0
                    && self.cool <= 0.0
                    && any_foot_down
                    && (self.caught || self.struck > 0.0)
                    && if walking && !self.caught { self.tip.length() > step_thresh } else { out.length() > step_thresh || self.tip.length() > step_thresh };

                if need_step {
                    let err_dir = if out.length() > 0.01 { out } else { self.tip };
                    let dir = err_dir.normalize_or(Vec2::Y);
                    let pelv_yaw = Quat::from_rotation_y((now[PELVIS].1 * Vec3::Z).x.atan2((now[PELVIS].1 * Vec3::Z).z));
                    let d_loc = pelv_yaw.inverse() * Vec3::new(dir.x, 0.0, dir.y);
                    let along = |i: usize| flat(here[i]).dot(dir);
                    // Choose the natural catching leg: sideways -> leg on that side (unless stance is already wide); fore/aft -> trailing leg
                    let mut leg = if d_loc.x.abs() > d_loc.z.abs() * 1.15 {
                        if d_loc.x > 0.0 { 0 } else { 1 }
                    } else if along(0) < along(1) {
                        0
                    } else {
                        1
                    };
                    if flat(here[0] - here[1]).length() > 0.48 {
                        leg = if (cp - flat(here[0])).length() > (cp - flat(here[1])).length() { 0 } else { 1 };
                    }
                    let speed = flat(vel).length();
                    let long = (0.23 - speed * 0.032).clamp(0.15, 0.24);
                    let stand_ft = flat(here[1 - leg]);
                    let f = flat(now[LEG[1 - leg] + 2].1 * Vec3::Z).normalize_or(Vec2::Y);
                    let side = Vec2::new(f.y, -f.x);
                    let edge = stand_ft + f * (cp - stand_ft).dot(f).clamp(-0.06, 0.16) + side * (cp - stand_ft).dot(side).clamp(-0.045, 0.045);
                    // Extrapolate capture point over step flight + lead margin
                    let rest_pt = edge + (cp - edge) * (long / fall_t).min(0.85).exp() + dir * (0.05 + 0.10 * d_loc.x.abs() / d_loc.length().max(1e-3));
                    // Enforce healthy stance width so feet never cross/trip
                    let mut r = pelv_yaw.inverse() * Vec3::new(rest_pt.x - stand_ft.x, 0.0, rest_pt.y - stand_ft.y);
                    let wide = (pelv_yaw.inverse() * (home[0] - home[1])).x.abs().max(0.20) * 0.65;
                    r.x = if leg == 0 { r.x.max(wide) } else { r.x.min(-wide) };
                    let target_2d = stand_ft + flat(pelv_yaw * r);
                    let max_stride = if d_loc.z < -0.35 { 0.50 } else { 0.68 - 0.16 * smooth(d_loc.x.abs(), 0.5, 0.9) };
                    // (pushed sideways the leg left behind has the whole way to come after the other one)
                    let max_stride = if d_loc.x.abs() > d_loc.z.abs() && (d_loc.x > 0.0) == (leg == 1) { 1.05 } else { max_stride };
                    let delta = (target_2d - flat(here[leg])).clamp_length(0.10, max_stride);
                    let to_xz = Vec2::new(here[leg].x + delta.x, here[leg].z + delta.y);
                    let land_g = s.stage.ground(to_xz, ground, 0.55);
                    let to = Vec3::new(to_xz.x, land_g + (s.rest.j[self.parts[LEG[leg] + 2].anchor].y - s.rest.floor), to_xz.y);
                    self.step = Some(Step { leg, t: 0.0, long, from: here[leg], to });
                    if !self.caught {
                        self.stood = [None; 2];
                    }
                    (self.caught, self.easy) = (true, 0.0);
                    s.act.log.push(format!(
                        "body: steps to catch itself, {} foot {:.2} m (cp {:.2} m out, {:.1} m/s)",
                        ["left", "right"][leg],
                        delta.length(),
                        err_dir.length(),
                        speed
                    ));
                } else if self.caught && self.step.is_none() && self.cool <= 0.0 && self.settle < 0.2 && apart(here[0] - here[1], now[PELVIS].1) > WIDE && flat(vel).length() < 0.7 && trunk_lean < 0.45 && far[0].max(far[1]) > 0.24 {
                    // Nobody stays standing with the feet that far apart: first the one that is further out comes in under the hips
                    let leg = if far[0] > far[1] { 0 } else { 1 };
                    let at = under[leg];
                    let to = Vec3::new(at.x, s.stage.ground(at, ground, 0.55) + (s.rest.j[self.parts[LEG[leg] + 2].anchor].y - s.rest.floor), at.y);
                    self.step = Some(Step { leg, t: 0.0, long: 0.30, from: here[leg], to });
                    self.easy = 0.0;
                    s.act.log.push(format!("body: brings the {} foot in again, {:.2} m", ["left", "right"][leg], flat(to - here[leg]).length()));
                } else if self.caught && self.step.is_none() {
                    // Recover smoothly once slow & balanced, OR seamlessly rejoin walking if user steers!
                    let steady = out.length() < 0.065 && flat(vel - vel_w).length() < 0.32 && trunk_lean < 0.28;
                    self.easy = if steady { self.easy + dt } else { (self.easy - dt * 0.5).max(0.0) };
                    if (self.easy > 0.42 && self.squat <= 0.0) || (walking && self.struck <= 0.0 && trunk_lean < 0.26) {
                        (self.caught, self.struck, self.awake) = (false, 0.0, 0.0);
                        self.acted = 0.0;
                        s.act.log.push("body: stands steady again".into());
                    }
                }

                // ---- 2. Execute active catch step with plane-aligned 2-bone leg IK
                if let Some(mut st) = self.step {
                    st.t += dt;
                    let u = (st.t / st.long).min(1.0);
                    let lift = 0.095 * (u * std::f32::consts::PI).sin();
                    let at = st.from.lerp(st.to, smooth(u, 0.0, 1.0)) + Vec3::Y * lift;
                    let l = LEG[st.leg];
                    let side = if st.leg == 0 { 1.0 } else { -1.0 };
                    let hip = now[PELVIS].0 + now[PELVIS].1 * (s.rest.j[self.parts[l].anchor] - self.parts[PELVIS].mid);
                    let d = now[PELVIS].1.inverse() * (at - hip);
                    (aim[l], aim[l + 1]) = reach_leg(d, self.parts[l].len, self.parts[l + 1].len, self.parts[l].reach, self.parts[l + 1].reach, Vec3::X, side);
                    let ahead = now[PELVIS].1 * Vec3::Z;
                    let flat_foot = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
                    aim[l + 2] = (now[l + 1].1.inverse() * flat_foot).normalize();
                    for k in l..l + 3 {
                        aim_w[k] = Vec3::ZERO;
                        (quick[k], strong[k]) = if u < 0.72 { (30.0, 1.0) } else { (19.0, 0.7) };
                    }
                    self.stood[st.leg] = Some(st.to);
                    if u >= 1.0 {
                        (self.cool, self.settle) = (0.05, 0.32);
                        self.step = None;
                    } else {
                        self.step = Some(st);
                    }
                }

                // ---- 3. Standing legs carry the hips smoothly over the real planted feet during recovery (both standing AND mid-walk shoves!)
                let mut want_shin_w = [sub_wish[LEG[0] + 1].1, sub_wish[LEG[1] + 1].1];
                if self.caught {
                    if let Some(m) = &mut s.mover {
                        let shift = flat(now[PELVIS].0 - sub_wish[PELVIS].0);
                        if shift.length() > 0.005 {
                            m.shove(shift * (1.0 - (-dt * 12.0).exp()));
                        }
                    }
                    let standing: Vec<usize> = (0..2).filter(|&i| (self.planted[i] || !walking) && self.step.map_or(true, |st| st.leg != i)).collect();
                    // a foot stays where it came down. Aimed at wherever it is by now it would slide away from under them, further and further
                    let hold: [Vec3; 2] = std::array::from_fn(|i| {
                        let at = self.stood[i].unwrap_or(here[i]);
                        let at = here[i] + (at - here[i]).clamp_length_max(0.14);
                        self.stood[i] = Some(at);
                        at
                    });
                    let hip_at = |i: usize, at: (Vec3, Quat)| at.0 + at.1 * (s.rest.j[self.parts[LEG[i]].anchor] - self.parts[PELVIS].mid);
                    let goal = match self.step {
                        Some(st) => (flat(here[1 - st.leg]) + flat(st.to)) * 0.5,
                        None => support_mid,
                    };
                    let push = ((goal - cp) * 0.16).clamp_length_max(0.03);
                    let up_q = Quat::from_rotation_y((sub_wish[PELVIS].1 * Vec3::Z).x.atan2((sub_wish[PELVIS].1 * Vec3::Z).z));
                    let up = (now[PELVIS].0 + Vec3::new(push.x, 0.0, push.y), up_q);
                    let mut high = f32::MAX;
                    for &i in &standing {
                        let (l1, l2) = (self.parts[LEG[i]].len, self.parts[LEG[i] + 1].len);
                        let wished_h = hip_at(i, sub_wish[PELVIS]).y - home[i].y;
                        let out_d = flat(hip_at(i, up) - hold[i]).length();
                        let reach_h = (((l1 + l2) * 0.975).powi(2) - out_d * out_d).max(0.04).sqrt();
                        high = high.min(here[i].y + wished_h.min(reach_h) - (hip_at(i, up).y - up.0.y));
                    }
                    high = high.max(ground + self.stand * 0.72) - self.squat;
                    self.squat = (self.squat - 0.50 * dt).max(0.0);
                    for &i in &standing {
                        let l = LEG[i];
                        let side = if i == 0 { 1.0 } else { -1.0 };
                        let boost = ((high - up.0.y) * 1.4).clamp(-0.04, 0.12);
                        let from = hip_at(i, (Vec3::new(up.0.x, high + boost, up.0.z), up.1));
                        (aim[l], aim[l + 1]) = reach_leg(up.1.inverse() * (hold[i] - from), self.parts[l].len, self.parts[l + 1].len, self.parts[l].reach, self.parts[l + 1].reach, Vec3::X, side);
                        want_shin_w[i] = (up.1 * aim[l] * aim[l + 1]).normalize();
                        aim_w[l] = Vec3::ZERO;
                        aim_w[l + 1] = Vec3::ZERO;
                        quick[l] = 28.0;
                        quick[l + 1] = 28.0;
                    }
                } else if !walking && self.step.is_none() {
                    self.stood = [None; 2];
                    // In-air swing leg during walk gets slight capture-point bias
                    let reach_cp = sub_wish[PELVIS].1.inverse() * Vec3::new(self.tip.x, 0.0, self.tip.y) / self.stand.max(0.5);
                    let reach_cp = Vec2::new(reach_cp.x, reach_cp.z).clamp_length_max(0.32);
                    for i in 0..2 {
                        if !self.planted[i] {
                            let l = LEG[i];
                            aim[l] = Quat::from_rotation_x(-reach_cp.y) * Quat::from_rotation_z(reach_cp.x) * aim[l];
                        }
                    }
                }

                // ---- 4. FIXED Ankle Strategy: brake ON TOP OF the diagonal IK shin (never straighten a braking leg forward!)
                for i in 0..2 {
                    if self.planted[i] && self.step.map_or(true, |st| st.leg != i) {
                        let (shin, foot) = (LEG[i] + 1, LEG[i] + 2);
                        let err = if self.caught { cp - support_mid } else { self.tip };
                        // World restoring tilt against err (up to +-14 deg on top of the IK shin angle)
                        let tilt_x = (-err.y * 0.95).clamp(-0.24, 0.24);
                        let tilt_z = (err.x * 0.95).clamp(-0.24, 0.24);
                        let corr = Quat::from_rotation_x(tilt_x) * Quat::from_rotation_z(tilt_z);
                        if walking && !self.caught {
                            // Preserve walking ankle roll-off while blending restoring lean
                            let target_foot = (corr.inverse() * sub_wish[foot].1).normalize();
                            aim[foot] = (sub_wish[shin].1.inverse() * target_foot).normalize();
                        } else {
                            // Keep sole flat on ground relative to the IK braking shin, plus extra restoring braking tilt!
                            let ahead = now[foot].1 * Vec3::Z;
                            let level = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
                            let want_shin = (corr * want_shin_w[i]).normalize();
                            aim[foot] = (want_shin.inverse() * level).normalize();
                            aim_w[foot] = Vec3::ZERO;
                        }
                        quick[foot] = 28.0;
                    }
                }

                // ---- 5. Hip/Spine Strategy + Natural Arm Counterbalance when off-balance!
                let off_mag = (out.length().max(self.tip.length()) - 0.05).max(0.0);
                if off_mag > 0.01 && (self.caught || self.struck > 0.0) {
                    let w_bal = smooth(off_mag, 0.01, 0.22);
                    // Spine counter-tilts slightly to keep head/chest upright
                    let dir_loc = now[PELVIS].1.inverse() * Vec3::new(self.tip.x, 0.0, self.tip.y);
                    let lean_c = Vec2::new(dir_loc.x, dir_loc.z).clamp_length_max(0.28);
                    let counter = Quat::from_rotation_x(-lean_c.y * 0.35 * w_bal) * Quat::from_rotation_z(lean_c.x * 0.35 * w_bal);
                    for k in 1..=CHEST {
                        aim[k] = (aim[k] * counter).normalize();
                    }
                    // Arms reach out naturally for counterbalance using pole-aligned 2-bone IK (blended smoothly over animation!)
                    if self.carried.is_empty() && w_bal > 0.12 && !reeling {
                        let sway = now[CHEST].1.inverse() * Vec3::new(-self.tip.x, 0.0, -self.tip.y);
                        let sway = Vec3::new(sway.x, 0.0, sway.z).clamp_length_max(0.22);
                        let hand = Vec3::new(0.34 + 0.14 * w_bal, -0.24 + 0.18 * w_bal, 0.22);
                        self.arms_out(s, &mut aim, &mut aim_w, [hand + sway * 0.7, hand * Vec3::new(-1.0, 1.0, 1.0) + sway * 0.7], w_bal * 0.68);
                    }
                }
            }
        }

        // ---- Hands out against what they ran into
        if self.brace > 0.0 && self.carried.is_empty() && self.state == State::Up {
            let mix = smooth(self.brace, 0.0, 0.2) * 0.8;
            self.arms_out(s, &mut aim, &mut aim_w, [Vec3::new(0.20, 0.02, 0.42), Vec3::new(-0.20, 0.02, 0.42)], mix);
        }

        // ---- Stumbling on: the stride is the recorded one, but the feet come down under the body as it is, not as it was meant to be
        if reeling {
            let head = |k: usize| flat(now[k].0 - now[PELVIS].0) - flat(sub_wish[k].0 - sub_wish[PELVIS].0);
            let over = (head(CHEST) * 1.1 + flat(now[CHEST].2 - self.wish_v[CHEST]) * 0.10).clamp_length_max(0.42);
            let shift = flat(now[PELVIS].0 - sub_wish[PELVIS].0);
            for i in 0..2 {
                let l = LEG[i];
                let at = |k: usize, p: (Vec3, Quat)| p.0 + p.1 * (s.rest.j[self.parts[k].anchor] - self.parts[k].mid);
                // a foot in the air goes further ahead, one on the ground stays where it is
                if !self.planted[i] {
                    self.lead[i] += (over - self.lead[i]) * (dt * 14.0).min(1.0);
                }
                let goal = at(l + 2, sub_wish[l + 2]) + Vec3::new(shift.x + self.lead[i].x, 0.0, shift.y + self.lead[i].y);
                let hip = now[PELVIS].0 + now[PELVIS].1 * (s.rest.j[self.parts[l].anchor] - self.parts[PELVIS].mid);
                let d = now[PELVIS].1.inverse() * (goal - hip);
                (aim[l], aim[l + 1]) = reach_leg(d, self.parts[l].len, self.parts[l + 1].len, self.parts[l].reach, self.parts[l + 1].reach, Vec3::X, if i == 0 { 1.0 } else { -1.0 });
                aim[l + 2] = (now[l + 1].1.inverse() * sub_wish[l + 2].1).normalize();
                for k in l..l + 3 {
                    (aim_w[k], quick[k]) = (Vec3::ZERO, 30.0);
                }
            }
            // the arms fly out and forward, in turn, as the feet do
            let much = smooth(over.length(), 0.04, 0.20);
            if self.carried.is_empty() && much > 0.05 {
                let beat = (self.reel * 11.0).sin() * 0.14;
                self.arms_out(s, &mut aim, &mut aim_w, [Vec3::new(0.42, -0.10 + beat, 0.30 + beat), Vec3::new(-0.42, -0.10 - beat, 0.30 - beat)], much * 0.75);
            }
            // straight again they run on; still bent over they go on stumbling
            if over.length() > 0.16 && self.reel < 2.0 {
                self.struck = self.struck.max(0.25);
            } else if over.length() < 0.07 && self.reel > 0.45 {
                (self.struck, self.awake) = (0.0, 0.0);
                s.act.log.push(format!("body: has its feet under it again after {:.1} s, {:.1} m/s", self.reel, flat(now[PELVIS].2).length()));
            }
        }

        // ---- State-specific posture, flinch, fall, down, and rise
        let help;
        let (mut lift, mut to, mut to_w, mut right) = (1.0f32, sub_wish[PELVIS], self.wish_w[PELVIS], 1.0f32);
        let (mut to2, mut to2_w, mut pull2, mut side_f) = (sub_wish[CHEST], self.wish_w[CHEST], [0.0f32; 4], 1.0f32);
        let firm = 1.0 + 1.8 * (1.0 - smooth(self.struck, 0.0, 0.4));

        match self.state {
            State::Up => {
                if reeling {
                    // who runs is upright again sooner than who stands: the legs bring the hips under the trunk with every step
                    let lean = (now[CHEST].0 - now[PELVIS].0).angle_between(sub_wish[CHEST].0 - sub_wish[PELVIS].0);
                    bal = bal.max(1.0 - smooth(lean, 0.80, 1.05));
                }
                // Do NOT square bal (help = bal, right = firm so rotational torque scales cleanly with bal, not bal^2!)
                right = if reeling { firm * REEL } else { firm };
                help = bal;
                // When catching/stumbling, stabilizer targets the real support centre horizontally instead of dragging her off her own feet!
                if self.caught || self.struck > 0.0 {
                    let target_h = s.act.ground() + self.stand - self.squat;
                    let horiz = if goes && !self.caught {
                        flat(sub_wish[PELVIS].0)
                    } else {
                        support_mid.lerp(flat(now[PELVIS].0), 0.30)
                    };
                    to.0 = Vec3::new(horiz.x, target_h, horiz.y);
                }
                // Flinch response on impact
                if let Some((dir, t)) = &mut self.hit {
                    *t += dt;
                    let k = (*t / 0.45 * std::f32::consts::PI).sin().max(0.0) * 0.24;
                    let l = now[CHEST].1.inverse() * *dir;
                    for b in 1..=CHEST {
                        aim[b] = (aim[b] * arc(Vec3::Y, Vec3::Y + Vec3::new(l.x, 0.0, l.z) * k)).normalize();
                    }
                    if *t > 0.45 {
                        self.hit = None;
                    }
                }
            }
            State::Fall => {
                help = 0.0;
                to_w = Vec3::ZERO;
                to2_w = Vec3::ZERO;
                self.fall(s, &now, &mut aim, &mut quick, &mut calm_r, &mut strong, w, dt);
            }
            State::Down => {
                help = 0.0;
                to_w = Vec3::ZERO;
                to2_w = Vec3::ZERO;
                quick.fill(6.0);
                calm_r.fill(1.1);
                strong.fill(0.045);
            }
            State::Rise if self.own => {
                help = 0.0;
                to_w = Vec3::ZERO;
                to2_w = Vec3::ZERO;
                let j: Vec<Vec3> = self.parts.iter().map(|p| s.rest.j[p.anchor]).collect();
                self.rise(&j, &mut aim, &mut quick, &mut strong);
            }
            State::Rise => {
                // Procedural get-up with anatomical pole-aligned arm IK (never twisted elbows!)
                if self.t <= dt * 1.5 {
                    self.floor = now.iter().map(|p| p.0.y).fold(f32::MAX, f32::min) - 0.05;
                    let head_dir = ((now[CHEST].0 - now[PELVIS].0) * Vec3::new(1.0, 0.0, 1.0)).normalize_or(Vec3::Z);
                    let prone = (now[CHEST].1 * Vec3::Z).y < 0.0;
                    self.plan = (now[PELVIS].0, if prone { head_dir } else { -head_dir }, prone);
                    self.spot = None;
                }
                // on a slope the ground is another one with every step they make while they get up
                if s.stage.world_mode {
                    self.floor = s.stage.ground(flat(now[PELVIS].0), now[PELVIS].0.y, 0.0);
                }
                let (lay, f, prone) = self.plan;
                let pose_aim = aim.clone();
                let t = self.t;
                let (a, b, c, straight) = (smooth(t, 0.0, 0.55), smooth(t, 0.55, 1.45), smooth(t, 1.45, 2.35), smooth(t, 2.55, 3.35));
                let mixf = |x: f32, y: f32, u: f32| x + (y - x) * u;
                let feet_mid = (now[LEG[0] + 2].0 + now[LEG[1] + 2].0) * 0.5;
                if self.spot.is_none() && t >= 1.45 {
                    self.spot = Some(feet_mid);
                }
                let feet_mid = self.spot.unwrap_or(feet_mid);
                let squat = Vec3::new(feet_mid.x, self.floor + self.stand * 0.52, feet_mid.z) + f * 0.04;
                let span = (self.parts[CHEST].mid - self.parts[PELVIS].mid).length().max(0.3);
                let (tip_a, hips, hip, knee, ankle, bend, hand_l, pole_l);
                if prone {
                    let fours = Vec3::new(lay.x, self.floor + self.stand * 0.50, lay.z) - f * 0.25;
                    tip_a = mixf(mixf(1.57, 1.38, b), 0.30, c);
                    hips = lay.lerp(fours, b).lerp(squat, c);
                    (hip, knee, ankle) = (mixf(mixf(0.0, -1.45, b), -1.75, c), mixf(mixf(0.1, 1.55, b), 2.35, c), mixf(mixf(-0.3, -0.6, b), -0.8, c));
                    bend = mixf(0.0, 0.22, c);
                    hand_l = Vec3::new(0.24, 0.06, 0.14).lerp(Vec3::new(0.22, 0.05, 0.50), b).lerp(Vec3::new(0.22, -0.35, 0.25), c);
                    pole_l = Vec3::new(0.55, -0.35, -0.80);
                } else {
                    tip_a = mixf(mixf(-1.57, -0.20, smooth(t, 0.15, 1.35)), 0.30, c);
                    hips = lay.lerp(squat, c);
                    let in_ = smooth(t, 0.0, 1.15);
                    (hip, knee, ankle) = (mixf(mixf(0.0, -1.9, in_), -1.75, c), mixf(mixf(0.1, 2.2, in_), 2.35, c), mixf(mixf(0.0, -0.3, in_), -0.8, c));
                    bend = mixf(0.35 * smooth(t, 0.1, 0.85), 0.22, c);
                    hand_l = Vec3::new(0.30, -0.25, -0.20).lerp(Vec3::new(0.22, -0.20, 0.38), c);
                    pole_l = Vec3::new(0.50, -0.45, -0.75);
                }
                let turn = Quat::from_rotation_arc(Vec3::Z, f) * Quat::from_rotation_x(tip_a);
                for k in 1..=CHEST {
                    aim[k] = Quat::from_rotation_x(bend);
                }
                (aim[NECK], aim[HEAD]) = (Quat::from_rotation_x(-0.2 * (1.0 - c)), Quat::from_rotation_x(-0.25 * (1.0 - c)));
                for (h, at) in ARM.into_iter().enumerate() {
                    let side = if h == 0 { 1.0 } else { -1.0 };
                    let sho = s.rest.j[self.parts[at + 1].anchor] - self.parts[CHEST].mid;
                    let (cq, uq, lq) = reach_arm(
                        sho,
                        self.parts[at].reach,
                        self.parts[at + 1].reach,
                        self.parts[at + 2].reach,
                        self.parts[at + 1].len,
                        self.parts[at + 2].len,
                        self.parts[at + 2].axis.unwrap(),
                        hand_l * Vec3::new(side, 1.0, 1.0),
                        pole_l * Vec3::new(side, 1.0, 1.0),
                        0.30,
                    );
                    (aim[at], aim[at + 1], aim[at + 2], aim[at + 3]) = (cq, uq, lq, Quat::IDENTITY);
                }
                for l in LEG {
                    (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(hip), Quat::from_rotation_x(knee), Quat::from_rotation_x(ankle));
                }
                for k in 1..n {
                    aim[k] = aim[k].slerp(pose_aim[k], straight);
                    quick[k] = 14.0 + 11.0 * b;
                    strong[k] = 0.45 + 0.55 * a;
                }
                (help, lift, right, side_f) = (smooth(t, 0.25, 0.85), 1.6, 5.0, 5.0);
                let up = hips.lerp(Vec3::new(squat.x, self.floor + self.stand, squat.z), straight);
                to = (up, turn.slerp(sub_wish[PELVIS].1, straight));
                to2 = (up + turn * Vec3::Y * span, turn.slerp(sub_wish[CHEST].1, straight));
                to_w = Vec3::ZERO;
                to2_w = Vec3::ZERO;
                pull2 = [60.0 * self.kg, 14.0 * self.kg, 0.25 * G * self.kg * help, 0.45 * G * self.kg * help];
            }
        }

        // ---- Apply muscles with velocity feedforward
        for k in 1..n {
            let p = &self.parts[k];
            let (to_q, vel) = match p.axis {
                Some(x) => {
                    let d = Vec3::new(aim[k].x, aim[k].y, aim[k].z).dot(x);
                    let hq = Quat::from_xyzw(x.x * d, x.y * d, x.z * d, aim[k].w);
                    (if hq.length_squared() > 1e-8 { hq.normalize() } else { Quat::IDENTITY }, x * aim_w[k].dot(x))
                }
                None => (aim[k], aim_w[k]),
            };
            w.flex(p.muscle.unwrap(), to_q, vel, quick[k], calm_r[k], p.most * strong[k] * self.strength, p.gain);
        }

        // ---- Capped balance stabilizer on pelvis & chest
        let (m, h) = (self.kg, help);
        let kn = |n: &str, d: f32| std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        // Legs carry most of the weight standing/balancing, with smooth capped vertical assistance (0 when airborne or fallen)
        // so one-legged catch steps never collapse the hips instantly while heavy shoves genuinely overpower it.
        let (a_up, a_side, a_turn) = if self.state == State::Up {
            let base_up = if any_foot_down { 0.55 } else { 0.0 };
            let sprint_up = smooth(self.pace, 1.7, 2.4).max(smooth(self.ran, 1.4, 0.8));
            (kn("A_UP", base_up).max(sprint_up), kn("A_SIDE", 1.0), kn("A_TURN", 1.0))
        } else {
            (1.0, 1.0, 1.0)
        };
        let anti_g = if self.state == State::Up { m * G * h * (smooth(self.pace, 1.7, 2.4).max(smooth(self.ran, 1.4, 0.8))) } else { m * G * h };
        w.force(self.parts[PELVIS].id, Vec3::Y * anti_g, Vec3::ZERO);

        let horiz_cap = if self.state == State::Up {
            (if self.caught || self.struck > 0.0 { 0.16 } else { 0.45 }) * G * m * h * a_side * side_f
        } else {
            0.18 * G * m * h * a_side * side_f
        };
        let vert_cap = G * m * h * lift * a_up;
        w.lead(self.guides[0], to.0, to.1, to_w, [90.0 * m, 19.0 * m, horiz_cap, vert_cap], [12.0, self.whole[0], 145.0 * h * right * a_turn], false);
        w.lead(self.guides[1], to2.0, to2.1, to2_w, pull2, [12.0, self.whole[1], 110.0 * h * right * a_turn], false);
    }

    // Procedural muscle-only rise (behind RISE_OWN)
    fn rise(&mut self, j: &[Vec3], aim: &mut [Quat], quick: &mut [f32], strong: &mut [f32]) {
        struct Key(f32, Vec3, f32, f32, f32);
        let keys = [
            (0.0, Key(-0.10, Vec3::new(0.24, -0.05, 0.12), 0.0, 0.1, -0.5)),
            (0.8, Key(-0.10, Vec3::new(0.24, -0.05, 0.12), 0.0, 0.1, -0.5)),
            (1.7, Key(0.00, Vec3::new(0.22, 0.10, 0.52), -1.5, 1.5, -0.6)),
            (2.6, Key(0.10, Vec3::new(0.22, -0.10, 0.52), -2.2, 2.5, -0.85)),
            (3.3, Key(0.22, Vec3::new(0.22, -0.25, 0.42), -1.9, 2.3, -0.75)),
        ];
        let i = keys.iter().rposition(|k| k.0 <= self.t).unwrap_or(0);
        let (a, b) = (&keys[i], &keys[(i + 1).min(keys.len() - 1)]);
        let u = if b.0 > a.0 { smooth(self.t, a.0, b.0) } else { 1.0 };
        let mix = |x: f32, y: f32| x + (y - x) * u;
        let (ka, kb) = (&a.1, &b.1);
        for k in 1..=CHEST {
            aim[k] = Quat::from_rotation_x(mix(ka.0, kb.0));
        }
        (aim[NECK], aim[HEAD]) = (Quat::from_rotation_x(-0.25), Quat::from_rotation_x(-0.25));
        for (h, arm) in ARM.into_iter().enumerate() {
            let side = if h == 0 { 1.0 } else { -1.0 };
            let sho = j[arm + 1] - self.parts[CHEST].mid;
            let hand_t = ka.1.lerp(kb.1, u) * Vec3::new(side, 1.0, 1.0);
            let pole = Vec3::new(0.45 * side, -0.55, -0.85);
            let (cq, uq, lq) = reach_arm(
                sho,
                self.parts[arm].reach,
                self.parts[arm + 1].reach,
                self.parts[arm + 2].reach,
                self.parts[arm + 1].len,
                self.parts[arm + 2].len,
                self.parts[arm + 2].axis.unwrap(),
                hand_t,
                pole,
                0.25,
            );
            (aim[arm], aim[arm + 1], aim[arm + 2], aim[arm + 3]) = (cq, uq, lq, Quat::IDENTITY);
        }
        for l in LEG {
            (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(mix(ka.2, kb.2)), Quat::from_rotation_x(mix(ka.3, kb.3)), Quat::from_rotation_x(mix(ka.4, kb.4)));
        }
        quick.fill(16.0);
        strong.fill(1.0);
    }

    // Recorded get-up clip playback (if move_getup_hands / move_getup_sit exist in motion bank)
    fn getup(&mut self, s: &mut Scene, w: &mut World, dt: f32) -> bool {
        if self.t <= dt * 1.5 {
            (self.clip, self.clip_done) = (None, false);
            return false;
        }
        let (_, f, prone) = self.plan;
        let (name, first, last, rate, from, blend) = if prone { ("move_getup_hands", 21.0, 50.0, 1.0, 1.3, 0.35) } else { ("move_getup_sit", 0.0, 112.0, 1.5, 0.0, 0.7) };
        let Some(b) = &s.bank else { return false };
        let Some((a, _)) = b.named(name) else { return false };
        if self.t < from {
            return false;
        }
        let frame = (first + (self.t - from) * 30.0 * rate).min(last);
        let mid = |p: &Pose, part: &Part| p.t[part.anchor] + p.r[part.bone] * (part.mid - s.rest.j[part.anchor]);
        let (way, by, left) = match self.clip {
            Some(c) => c,
            None => {
                let p = s.rig.still(&s.d, &s.rest, b, a as f32 + frame, 0.0, s.clock, s.wide);
                let ahead = p.r[self.parts[PELVIS].bone] * Vec3::Z;
                let way = f.x.atan2(f.z) - ahead.x.atan2(ahead.z);
                let p = s.rig.still(&s.d, &s.rest, b, a as f32 + frame, way, s.clock, s.wide);
                let hips = w.now(self.parts[PELVIS].id).0;
                let at = mid(&p, &self.parts[PELVIS]);
                (way, Vec3::new(hips.x - at.x, self.floor + 0.02, hips.z - at.z), blend)
            }
        };
        let mut p = s.rig.still(&s.d, &s.rest, b, a as f32 + frame, way, s.clock, s.wide);
        let mut by = by;
        if s.stage.world_mode {
            let at = mid(&p, &self.parts[PELVIS]) + by;
            by.y = s.stage.ground(flat(at), w.now(self.parts[PELVIS].id).0.y, 0.0) + 0.02;
        }
        p.t.iter_mut().for_each(|t| *t += by);
        let up = super::super::moves::sunk(&s.d, &p, by.y);
        p.t.iter_mut().for_each(|t| t.y += up);
        // on a slope they lie as steep as that is, and are upright in the end
        if s.stage.world_mode {
            let at = Vec3::new(p.t[self.parts[PELVIS].bone].x, by.y, p.t[self.parts[PELVIS].bone].z);
            let h = |x: f32, z: f32| s.stage.ground(Vec2::new(at.x + x, at.z + z), at.y + 0.4, 0.3);
            let n = Vec3::new(h(-0.7, 0.0) - h(0.7, 0.0), 1.4, h(0.0, -0.7) - h(0.0, 0.7)).normalize_or(Vec3::Y);
            let lean = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, n), 1.0 - smooth((frame - first) / (last - first), 0.15, 0.80));
            p.t.iter_mut().for_each(|t| *t = at + lean * (*t - at));
            p.r.iter_mut().for_each(|r| *r = (lean * *r).normalize());
        }
        if self.tread {
            for l in LEG {
                w.treads(self.parts[l + 1].id, false);
                w.treads(self.parts[l + 2].id, false);
            }
            self.tread = false;
        }
        for part in &self.parts {
            let (to, tq) = (mid(&p, part), p.r[part.bone]);
            let (at, rot, ..) = w.now(part.id);
            let u = if left > 0.0 { (dt / left).min(1.0) } else { 1.0 };
            let (to, tq) = (at.lerp(to, u), rot.slerp(tq, u));
            w.put(part.id, to, tq, ((to - at) / dt.max(1e-4)).clamp_length_max(7.0), (rotvec(tq * rot.inverse()) / dt.max(1e-4)).clamp_length_max(14.0));
        }
        s.pose = p;
        self.wish = self.wished(s);
        for (g, k) in self.guides.into_iter().zip([PELVIS, CHEST]) {
            w.lead(g, self.wish[k].0, self.wish[k].1, Vec3::ZERO, [0.0; 4], [0.0; 3], true);
        }
        for k in 1..self.parts.len() {
            w.flex(self.parts[k].muscle.unwrap(), Quat::IDENTITY, Vec3::ZERO, 1.0, 1.0, 0.0, 1.0);
        }
        w.force(self.parts[PELVIS].id, Vec3::ZERO, Vec3::ZERO);
        self.clip = Some((way, by, (left - dt).max(0.0)));
        self.clip_done = frame >= last;
        true
    }

    // ---- Overhauled anatomical fall behaviour:
    // Uses plane-aligned 2-bone arm IK (`reach_arm`) with proper elbow poles for forward, backward, sideways, airborne, and rolling falls,
    // plus smooth post-impact relaxation so limbs settle naturally onto the floor instead of locking stiffly or twisting behind the back!
    // both hands to where they help to keep the balance (seen from the chest), as much as `mix`
    fn arms_out(&self, s: &Scene, aim: &mut [Quat], aim_w: &mut [Vec3], hands: [Vec3; 2], mix: f32) {
        for h in 0..2 {
            let a = ARM[h];
            let (c, u, l) = reach_arm(
                s.rest.j[self.parts[a + 1].anchor] - self.parts[CHEST].mid,
                self.parts[a].reach,
                self.parts[a + 1].reach,
                self.parts[a + 2].reach,
                self.parts[a + 1].len,
                self.parts[a + 2].len,
                self.parts[a + 2].axis.unwrap(),
                hands[h],
                Vec3::new([0.65, -0.65][h], -0.55, -0.55),
                0.35,
            );
            for (k, q) in [(a, c), (a + 1, u), (a + 2, l)] {
                aim[k] = aim[k].slerp(q, mix);
            }
            aim_w[a + 1] *= 1.0 - mix;
            aim_w[a + 2] *= 1.0 - mix;
        }
    }

    fn fall(&mut self, s: &Scene, now: &[(Vec3, Quat, Vec3, Vec3)], aim: &mut [Quat], quick: &mut [f32], calm_r: &mut [f32], strong: &mut [f32], w: &World, dt: f32) {
        let (hips, chest) = (now[PELVIS], now[CHEST]);
        let ground = s.act.ground();
        let trunk_touch = [PELVIS, 1, 2, CHEST].iter().any(|&k| w.touches(self.parts[k].id));
        let any_touch = self.parts.iter().any(|p| w.touches(p.id));
        if trunk_touch {
            self.fall_ground += dt;
        } else {
            self.fall_ground = (self.fall_ground - dt * 2.0).max(0.0);
        }
        // Impact relaxation: brisk active bracing while falling, smoothly softening once trunk hits the ground so she settles heavily & naturally
        let relax = 1.0 - 0.78 * smooth(self.fall_ground, 0.08, 0.55);

        let floor = (chest.1.inverse() * Vec3::NEG_Y).normalize_or(Vec3::NEG_Y); // world down in chest frame
        let vel_loc = chest.1.inverse() * chest.2;

        quick.fill(18.0);
        calm_r.fill(0.95);
        strong.fill(0.42 * relax);

        let airborne = !any_touch && hips.2.y < -2.2 && hips.0.y - ground > self.stand * 0.75;
        let rolling = any_touch && chest.3.length() > 5.2 && self.fall_ground < 0.8;

        for (h, a) in ARM.into_iter().enumerate() {
            let side = if h == 0 { 1.0 } else { -1.0 };
            let sho = s.rest.j[self.parts[a + 1].anchor] - self.parts[CHEST].mid;
            let (hand_t, pole_t, arm_s, elbow_s) = if airborne {
                // High fall: natural counter-phase reaching forward/outward (NEVER behind back)
                let ph = self.t * 7.5 + h as f32 * std::f32::consts::PI;
                let hand = Vec3::new(side * (0.34 + 0.08 * ph.cos()), 0.02 + 0.16 * ph.sin(), 0.36 + 0.10 * ph.cos());
                let pole = Vec3::new(side * 0.70, -0.45, -0.55);
                (hand, pole, 0.65, 0.45)
            } else if rolling {
                // Tumbling roll: forearms guard the face/head cleanly IN FRONT (never jammed inside chest)
                let hand = Vec3::new(side * 0.16, 0.24, 0.28);
                let pole = Vec3::new(side * 0.65, -0.45, 0.20);
                (hand, pole, 0.65, 0.55)
            } else if floor.z > 0.20 {
                // FORWARD fall (face-down): hands reach forward & toward the approaching floor with shock-absorbing bent elbows!
                let reach_dir = (floor * 0.70 + Vec3::new(side * 0.28, -0.10, 0.45) + vel_loc.clamp_length_max(1.5) * 0.08).normalize();
                let dist = 0.44 - 0.10 * smooth(self.fall_ground, 0.0, 0.35);
                let hand = sho + reach_dir * dist;
                let pole = Vec3::new(side * 0.80, -0.25, -0.55);
                (hand, pole, 0.72, 0.40)
            } else if floor.z < -0.20 {
                // BACKWARD fall (onto back): NEVER wrench arms behind head! Keep arms naturally out-sideways / slightly forward to cushion hips & ribs
                let settle = smooth(self.fall_ground, 0.05, 0.45);
                let hand = Vec3::new(side * (0.36 + 0.06 * settle), -0.22 - 0.06 * settle, 0.14 - 0.12 * settle);
                let pole = Vec3::new(side * 0.65, -0.55, -0.50);
                (hand, pole, 0.48, 0.32)
            } else {
                // SIDEWAYS fall: downside arm braces smoothly out-downward with bent elbow; upside arm balances naturally across/out
                let downside = floor.x * side > 0.0;
                if downside {
                    let reach_dir = (floor * 0.72 + Vec3::new(0.0, -0.15, 0.45)).normalize();
                    let hand = sho + reach_dir * 0.42;
                    let pole = Vec3::new(side * 0.50, -0.35, -0.75);
                    (hand, pole, 0.68, 0.38)
                } else {
                    let hand = Vec3::new(side * 0.28, -0.14, 0.30);
                    let pole = Vec3::new(side * 0.65, -0.55, -0.45);
                    (hand, pole, 0.42, 0.30)
                }
            };
            let (cq, uq, lq) = reach_arm(
                sho,
                self.parts[a].reach,
                self.parts[a + 1].reach,
                self.parts[a + 2].reach,
                self.parts[a + 1].len,
                self.parts[a + 2].len,
                self.parts[a + 2].axis.unwrap(),
                hand_t,
                pole_t,
                0.35,
            );
            (aim[a], aim[a + 1], aim[a + 2], aim[a + 3]) = (cq, uq, lq, Quat::IDENTITY);
            strong[a] = 0.55 * relax;
            strong[a + 1] = arm_s * relax;
            strong[a + 2] = elbow_s * relax;
            strong[a + 3] = 0.25 * relax;
        }

        // Spine & Legs
        if airborne {
            for b in 1..=CHEST {
                aim[b] = Quat::from_rotation_x(0.14);
            }
            for (i, l) in LEG.into_iter().enumerate() {
                let p = (self.t * 6.5 + i as f32 * std::f32::consts::PI).sin();
                (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(-0.45 - 0.35 * p), Quat::from_rotation_x(0.75 + 0.40 * p), Quat::from_rotation_x(0.15));
            }
        } else if rolling {
            for b in 1..=CHEST {
                aim[b] = Quat::from_rotation_x(0.32);
            }
            for l in LEG {
                (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(-1.45), Quat::from_rotation_x(1.90), Quat::from_rotation_x(-0.2));
            }
            strong[1..=CHEST].fill(0.55 * relax);
        } else if floor.z < -0.20 {
            // Backward fall: natural forward curl of spine & knees (protects tailbone & skull)
            for b in 1..=CHEST {
                aim[b] = Quat::from_rotation_x(0.24 * relax);
            }
            for l in LEG {
                (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(-0.68 * relax), Quat::from_rotation_x(1.05 * relax), Quat::from_rotation_x(-0.15));
            }
        } else {
            // Forward / sideways fall: soft knee bend to absorb ground contact
            for b in 1..=CHEST {
                aim[b] = Quat::from_rotation_x(0.08 * relax);
            }
            for l in LEG {
                (aim[l], aim[l + 1], aim[l + 2]) = (Quat::from_rotation_x(-0.38 * relax), Quat::from_rotation_x(0.68 * relax), Quat::from_rotation_x(-0.1));
            }
        }

        // Head protection: strong chin-tuck on backward fall (stays active slightly longer past trunk bounce), lift/turn aside on forward/side fall
        let head_relax = 1.0 - 0.72 * smooth(self.fall_ground, 0.30, 0.80);
        let head_away = if floor.z < -0.20 {
            Quat::from_rotation_x(0.50 * head_relax) // chin tucked firmly to chest so occiput does not slam the floor
        } else {
            let side_turn = if floor.z > 0.25 { Quat::from_rotation_y(0.35 * head_relax) } else { Quat::IDENTITY };
            (arc(Vec3::Y, Vec3::Y - Vec3::new(floor.x, 0.0, floor.z) * 0.58) * side_turn).normalize()
        };
        (aim[NECK], aim[HEAD]) = (head_away, head_away);
        let head_s = (0.45 + 0.55 * head_relax).min(1.0);
        (strong[NECK], strong[HEAD], quick[NECK], quick[HEAD]) = (head_s, head_s, 34.0, 34.0);
    }

    // ---- after each fixed 60 Hz physics tick: judge balance, state transitions, and sync Mover
    pub fn step_after(&mut self, s: &mut Scene, w: &mut World, dt: f32) {
        if self.puppet {
            return;
        }
        let (hips, chest, head) = (w.now(self.parts[PELVIS].id), w.now(self.parts[CHEST].id), w.now(self.parts[HEAD].id));
        let off = hips.0 - self.wish[PELVIS].0;

        let down = w.touches(self.parts[HEAD].id);
        if down && !self.head_down {
            s.act.log.push(format!("body: head strikes at {:.1} m/s", head.2.length()));
        }
        self.head_down = down;
        let facing = s.mover.as_ref().map_or(0.0, |m| m.facing());

        match self.state {
            State::Up => {
                // Only genuinely large unexpected chest jolts count as blows (never normal footsteps or turning!)
                let jolt = chest.2 - self.chest_v;
                if jolt.length() > 1.5 && self.hit.is_none() && self.t > 0.25 && self.fresh <= 0.0 {
                    self.hit = Some((jolt.normalize(), 0.0));
                }
                let lean = (chest.0 - hips.0).angle_between(self.wish[CHEST].0 - self.wish[PELVIS].0);
                let ground = if s.stage.world_mode { s.stage.ground(flat(hips.0), s.act.ground(), 0.6) } else { s.act.ground() };
                let hip_h = hips.0.y - ground;
                let collapsed = hip_h + self.squat < self.stand * 0.43;
                let high_drop = hip_h > self.stand + 0.55 && hips.2.y < -1.8;
                let tipped = lean > if self.struck > 0.0 { 0.96 } else { 1.18 };

                if self.fresh <= 0.0 && (tipped || collapsed || high_drop) {
                    self.set(
                        State::Fall,
                        &format!("leaning {:.0} deg, hips {:.2} m above ground", lean.to_degrees(), hip_h),
                        s,
                    );
                } else if let Some(m) = &mut s.mover {
                    // Keep Mover synced with the body's real horizontal position so animation never drifts away and triggers fake falls!
                    let o = flat(off);
                    // (caught on something while the legs run on: they stop, or they would tread the air on the spot)
                    let v = m.velocity();
                    let idle = v.length() > 1.0 && flat(hips.2).dot(v.normalize()) < 0.40 * v.length();
                    self.stuck = if idle { self.stuck + dt } else { 0.0 };
                    if let (true, Some(b)) = (self.stuck > 0.07, &s.bank) {
                        m.blocked(b);
                        (self.halted, self.stuck) = (true, 0.0);
                        (self.struck, self.awake) = (self.struck.max(0.35), self.awake.max(0.6));
                        s.act.log.push("body: gets no further, the legs stop".into());
                    }
                    // And never farther from it than a short step, whatever holds the body up (caught on something, wedged, mid-catch):
                    // an animation that walks on alone would have the body shot after it the moment it comes free
                    const LEASH: f32 = 0.28;
                    let soft = if o.length() > 0.015 && !self.caught { o * (1.0 - (-dt * 10.0).exp()) } else { Vec2::ZERO };
                    let rest = o - soft;
                    let hard = if rest.length() > LEASH { rest * (1.0 - LEASH / rest.length()) } else { Vec2::ZERO };
                    if (soft + hard).length() > 0.0 {
                        m.shove(soft + hard);
                    }
                }
            }
            State::Fall | State::Down => {
                if let Some(m) = &mut s.mover {
                    m.put(flat(hips.0), facing, Vec2::ZERO);
                }
                let still = hips.2.length() < 0.28 && chest.2.length() < 0.28 && chest.3.length() < 0.9;
                self.calm = if still { self.calm + dt } else { 0.0 };
                // down a steep hillside: after the first second hands and heels find a hold, more and more of it
                if self.state == State::Fall && s.stage.world_mode {
                    let over = hips.0.y - crate::world::terrain_h(hips.0.x, hips.0.z);
                    let hold = if over < 0.75 { 2.6 * smooth(self.t, 1.0, 3.2) + 4.0 * smooth(self.t, 3.2, 6.0) } else { 0.0 };
                    for p in &self.parts {
                        w.brakes(p.id, 0.04 + hold);
                    }
                }
                let slow = hips.2.length() < if self.t > 8.0 { 2.0 } else if self.t > 4.0 { 0.8 } else { 0.0 }; // creeping on, hanging over something
                if self.state == State::Fall && (slow || self.calm > 0.35 || (self.t > 2.2 && hips.2.length() < 0.55 && hips.0.y - s.act.ground() < self.stand * 0.52)) {
                    self.set(State::Down, &format!("after {:.1} s", self.t), s);
                } else if self.state == State::Down && self.t > 0.65 && (still || self.t > 1.8) && !s.hunger.dead() {
                    let face = (chest.1 * Vec3::Z).y;
                    self.own = std::env::var("RISE_OWN").is_ok() && face < -0.3;
                    self.set(State::Rise, if self.own { "by its own arms and legs" } else { "helped up" }, s);
                } else if self.state == State::Fall && self.t > 0.5 && hips.0.y - s.act.ground() > self.stand * 0.85 && (chest.0 - hips.0).normalize_or(Vec3::Y).y > 0.85 && hips.2.length() < 1.3 {
                    self.set(State::Up, "caught on the feet", s);
                    self.halted = true;
                }
            }
            State::Rise => {
                if let Some(m) = &mut s.mover {
                    m.put(flat(hips.0), facing, Vec2::ZERO);
                }
                let feet = LEG.map(|l| w.now(self.parts[l + 2].id).0);
                let over = flat(hips.0 - (feet[0] + feet[1]) * 0.5).length();
                if self.clip_done {
                    self.set(State::Up, "as recorded", s);
                    (self.struck, self.awake, self.caught, self.clip, self.clip_done) = (0.0, 0.0, false, None, false);
                } else if self.clip.is_some() {
                } else if self.own && self.t > 5.0 {
                    (self.own, self.t) = (false, 0.0);
                    s.act.log.push("body: does not get onto its feet alone, is helped up".into());
                } else if self.t > if self.own { 2.7 } else { 2.25 }
                    && (self.own || self.t < 2.6)
                    && LEG.iter().all(|&l| w.touches(self.parts[l + 2].id))
                    && over < 0.22
                    && (chest.0 - hips.0).angle_between(Vec3::Y) < 0.52
                    && hips.2.length() < 0.85
                {
                    let low = (self.wish[PELVIS].0.y - hips.0.y).max(0.0);
                    self.set(State::Up, &format!("pushes up on its own legs from {:.2} m down", low), s);
                    (self.caught, self.easy, self.squat, self.step) = (true, 0.0, low, None);
                } else if !self.own && self.t > 3.35 && flat(off).length() < 0.38 && off.y.abs() < 0.28 && hips.2.length() < 0.75 {
                    self.set(State::Up, &format!("{:.2} m from the pose", off.length()), s);
                    (self.struck, self.awake, self.caught) = (0.0, 0.0, false);
                }
            }
        }
        self.chest_v = chest.2;
    }

    // ---- once per render frame, after stepping: write interpolated physics pose into s.pose with clean twist-bone reconstruction
    pub fn apply_pose(&mut self, s: &mut Scene, w: &World) {
        let partial = self.upper > 0.0 || self.upperback > 0.0 || self.arm[0] > 0.0 || self.arm[1] > 0.0 || self.armback[0] > 0.0 || self.armback[1] > 0.0 || self.back > 0.0;
        if self.puppet && !partial {
            // Pure animation: zero physics latency/stutter at any render FPS
            for h in 0..2 {
                self.hands[h] = [self.wish[ARM[h] + 3], self.wish[ARM[h] + 3]];
            }
            return;
        }

        let upper_on = self.upper > 0.0 || self.upperback > 0.0;
        let seen: Vec<(Vec3, Quat)> = self
            .parts
            .iter()
            .enumerate()
            .map(|(k, p)| {
                if !self.puppet || self.back > 0.0 {
                    w.seen(p.id)
                } else {
                    let h = (0..2).find(|&h| k > ARM[h] && k <= ARM[h] + 3);
                    let is_upper = k >= 1 && k <= ARM[1] + 3;
                    if (upper_on && is_upper) || h.map_or(false, |h| self.arm[h] > 0.0 || self.armback[h] > 0.0) {
                        w.seen(p.id)
                    } else {
                        self.wish[k]
                    }
                }
            })
            .collect();

        let wish = Pose { r: s.pose.r.clone(), t: s.pose.t.clone(), blink: s.pose.blink };
        for h in 0..2 {
            self.hands[h] = [self.wish[ARM[h] + 3], seen[ARM[h] + 3]];
        }

        for (i, b) in s.d.bones.iter().enumerate() {
            let k = self.of[i];
            if k == NO {
                continue;
            }
            let p = &self.parts[k];
            if p.anchor == i && p.bone == i {
                // Direct part bone
                s.pose.r[i] = seen[k].1;
                s.pose.t[i] = seen[k].0 + seen[k].1 * (s.rest.j[i] - p.mid);
            } else if p.anchor == i && p.bone != i {
                // Proximal untwisted bone (upperarm01 / upperleg01): 40% twist share for clean shoulder/hip skinning
                let par_r = if b.parent == NO { Quat::IDENTITY } else { s.pose.r[b.parent] };
                s.pose.r[i] = untwist(par_r, seen[k].1, p.reach, 0.4);
                s.pose.t[i] = seen[k].0 + seen[k].1 * (s.rest.j[i] - p.mid);
            } else if p.bone == i && p.anchor != i {
                // Distal full-rotation humerus/femur bone (upperarm02 / upperleg02)
                s.pose.r[i] = seen[k].1;
                s.pose.t[i] = s.pose.t[b.parent] + s.pose.r[b.parent] * (s.rest.j[i] - s.rest.j[b.parent]);
            } else if p.twist_sub == i {
                // Forearm pronation/supination twist bone (lowerarm02): 55% of wrist twist about forearm axis
                let wrist_k = k + 1;
                let fore_r = seen[k].1;
                let palm_r = seen[wrist_k].1;
                s.pose.r[i] = (fore_r * Quat::IDENTITY.slerp(twist(fore_r.inverse() * palm_r, p.reach), 0.55)).normalize();
                s.pose.t[i] = s.pose.t[b.parent] + s.pose.r[b.parent] * (s.rest.j[i] - s.rest.j[b.parent]);
            } else if let Some(&(_, pa, pb, alpha)) = self.interp.iter().find(|x| x.0 == i) {
                // Intermediate spine & neck bones slerp smoothly between bounding physics parts
                s.pose.r[i] = seen[pa].1.slerp(seen[pb].1, alpha);
                s.pose.t[i] = s.pose.t[b.parent] + s.pose.r[b.parent] * (s.rest.j[i] - s.rest.j[b.parent]);
            } else {
                // Fingers, toes, face, jaw, soft-tissue helpers: keep animation pose relative to owning part
                s.pose.r[i] = (seen[k].1 * wish.r[p.bone].inverse() * wish.r[i]).normalize();
                s.pose.t[i] = s.pose.t[b.parent] + s.pose.r[b.parent] * (s.rest.j[i] - s.rest.j[b.parent]);
            }
        }
    }
}
