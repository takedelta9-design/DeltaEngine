// What somebody at work has in their right hand. Small low-poly things made here (no files), each rigid on the wrist bone:
// inhand.rs draws it for who is drawn in full, npc_lod.rs for the crowd; the fingers of that hand close round it (curl).
use crate::creator::Scene;
use crate::folk::{Do, Sort};
use crate::human::{Data, Pose, Rest};
use glam::{Mat3, Quat, Vec3};
use worldsim::people::trades::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item { Hammer, Trowel, Ladle, Hatchet, Brush, Rag, Basket, Book, Mug }
pub const ALL: [Item; 9] = [Item::Hammer, Item::Trowel, Item::Ladle, Item::Hatchet, Item::Brush, Item::Rag, Item::Basket, Item::Book, Item::Mug];

// What goes with what somebody does on their feet. trade: of worldsim::people::trades. sort: what stands there; none: under the sky
pub fn choose(trade: Option<u8>, what: Do, sort: Option<Sort>) -> Option<Item> {
    use Item::*;
    match what {
        Do::Sleep | Do::Eat | Do::Rest | Do::Visit | Do::Stroll | Do::Wed | Do::Mourn | Do::Away => None,
        Do::Haul => Some(Basket),
        Do::Cook => Some(Ladle),
        Do::Wash => Some(Rag),
        Do::Buy => Some(Basket),
        Do::Drink => Some(Mug),
        Do::Garden => Some(Trowel),
        Do::Work => Some(match trade.map(|t| t as usize) {
            _ if sort == Some(Sort::Wash) => Rag,
            Some(SMITH | JOINER | ENGINES | GARAGE | PLANT | QUARRY | MINE | COLLIERY) => Hammer,
            Some(BUILDER) => Trowel,
            Some(WOODS) => Hatchet,
            Some(FARM) => if sort.is_none() { Trowel } else { Basket },
            Some(HERDS | BOATS | CARTER) => Basket,
            Some(INN) => match sort { Some(Sort::Cook) => Ladle, Some(Sort::Goods) => Mug, _ => Rag },
            Some(BAKER) => match sort { Some(Sort::Goods) => Basket, _ => Ladle },
            Some(BREWER | CHEMIST) => Ladle,
            Some(SHOP) => if sort == Some(Sort::Goods) { Book } else { Rag },
            Some(WEAVER | HOSPITAL) => Rag,
            Some(DOCTOR | TEACHER | OFFICE | HALL) => Book,
            // (no trade: work about their own house)
            _ => if sort.is_none() { Trowel } else { Brush },
        }),
    }
}

// ---------------------------------------------------------------- the things
// In the hand's own measure, from the middle of the fist: x along the handle to the thumb's side (ahead, when the arm hangs),
// y along the fingers (down, when the arm hangs), z out of the palm (towards the thigh, when the arm hangs)
pub struct Mesh {
    pub points: Vec<(Vec3, Vec3, [f32; 3])>, // place, way out, colour (linear)
    pub idx: Vec<u32>,
    pub cloth: usize, // what it shines like (the materials of inhand.wgsl)
}
const WOOD: [f32; 3] = [0.23, 0.12, 0.05];
const IRON: [f32; 3] = [0.09, 0.095, 0.10];
const STEEL: [f32; 3] = [0.30, 0.31, 0.33];
const LINEN: [f32; 3] = [0.55, 0.50, 0.40];
const WICKER: [f32; 3] = [0.34, 0.22, 0.08];
const DARK: [f32; 3] = [0.05, 0.03, 0.015];
const COVER: [f32; 3] = [0.16, 0.025, 0.02];
const PAPER: [f32; 3] = [0.65, 0.60, 0.46];
const CLAY: [f32; 3] = [0.40, 0.16, 0.07];

impl Mesh {
    // a flat face of three or four corners, its way out away from `from`
    fn face(&mut self, p: &[Vec3], from: Vec3, c: [f32; 3]) {
        let mid = p.iter().copied().sum::<Vec3>() / p.len() as f32;
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Z);
        if n.dot(mid - from) < 0.0 {
            n = -n;
        }
        let first = self.points.len() as u32;
        self.points.extend(p.iter().map(|p| (*p, n, c)));
        for i in 1..p.len() as u32 - 1 {
            self.idx.extend_from_slice(&[first, first + i, first + i + 1]);
        }
    }
    // from one ring of corners to the next, both with so many
    fn band(&mut self, a: &[Vec3], b: &[Vec3], c: [f32; 3]) {
        let mid = a.iter().chain(b).copied().sum::<Vec3>() / (a.len() + b.len()) as f32;
        for i in 0..a.len() {
            let j = (i + 1) % a.len();
            self.face(&[a[i], a[j], b[j], b[i]], mid, c);
        }
    }
    fn cap(&mut self, a: &[Vec3], behind: Vec3, c: [f32; 3]) {
        let mid = a.iter().copied().sum::<Vec3>() / a.len() as f32;
        for i in 0..a.len() {
            self.face(&[mid, a[i], a[(i + 1) % a.len()]], behind, c);
        }
    }
    // a round rod of six sides
    fn rod(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, c: [f32; 3]) {
        let along = (b - a).normalize_or(Vec3::X);
        let u = along.any_orthonormal_vector();
        let v = along.cross(u);
        let ring = |at: Vec3, r: f32| -> Vec<Vec3> { (0..6).map(|i| { let (s, k) = (i as f32 / 6.0 * std::f32::consts::TAU).sin_cos(); at + (u * k + v * s) * r }).collect() };
        let (p, q) = (ring(a, ra), ring(b, rb));
        self.band(&p, &q, c);
        self.cap(&p, b, c);
        self.cap(&q, a, c);
    }
    // a block: half its size each way; far: its far end along x against the near one, in height and depth
    fn block(&mut self, at: Vec3, half: Vec3, far: (f32, f32), c: [f32; 3]) {
        let end = |x: f32, k: (f32, f32)| [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(y, z)| at + Vec3::new(x * half.x, y * half.y * k.0, z * half.z * k.1));
        let (a, b) = (end(-1.0, (1.0, 1.0)), end(1.0, far));
        self.band(&a, &b, c);
        self.face(&a, at, c);
        self.face(&b, at, c);
    }
}

fn make(item: Item) -> Mesh {
    let v = Vec3::new;
    let mut m = Mesh { points: vec![], idx: vec![], cloth: 5 };
    match item {
        Item::Hammer => {
            m.rod(v(-0.07, 0.0, 0.0), v(0.20, 0.0, 0.0), 0.016, 0.014, WOOD);
            m.block(v(0.215, 0.012, 0.0), v(0.022, 0.058, 0.022), (1.0, 1.0), IRON);
        }
        Item::Trowel => {
            m.rod(v(-0.06, 0.0, 0.0), v(0.065, 0.0, 0.0), 0.017, 0.015, WOOD);
            m.rod(v(0.065, 0.0, 0.0), v(0.11, 0.022, 0.0), 0.006, 0.006, IRON);
            m.block(v(0.18, 0.027, 0.0), v(0.075, 0.004, 0.045), (1.0, 0.15), STEEL);
        }
        Item::Ladle => {
            m.rod(v(-0.07, 0.0, 0.0), v(0.24, 0.0, 0.0), 0.011, 0.009, WOOD);
            m.rod(v(0.265, -0.012, 0.0), v(0.265, 0.03, 0.0), 0.040, 0.022, WOOD);
        }
        Item::Hatchet => {
            m.rod(v(-0.09, 0.0, 0.0), v(0.24, 0.0, 0.0), 0.018, 0.015, WOOD);
            m.block(v(0.22, -0.002, 0.0), v(0.030, 0.026, 0.017), (1.0, 1.0), IRON);
            m.block(v(0.22, 0.058, 0.0), v(0.042, 0.036, 0.006), (1.0, 1.0), STEEL);
        }
        Item::Brush => {
            m.rod(v(-0.07, 0.0, 0.0), v(0.09, 0.0, 0.0), 0.013, 0.015, WOOD);
            m.block(v(0.115, 0.0, 0.0), v(0.028, 0.016, 0.032), (1.0, 1.0), STEEL);
            m.block(v(0.175, 0.0, 0.0), v(0.034, 0.013, 0.032), (0.5, 1.0), DARK);
        }
        Item::Rag => {
            m.cloth = 1;
            // bunched in the fist, the rest hangs in folds
            m.block(v(0.0, 0.0, 0.0), v(0.045, 0.028, 0.022), (1.0, 1.0), LINEN);
            let at = |i: usize, j: usize| {
                let (u, w) = (i as f32 / 4.0, j as f32 / 3.0);
                v((u - 0.5) * (0.07 + 0.09 * w), 0.01 + 0.20 * w - 0.025 * w * (u - 0.5), if i % 2 == 0 { -0.014 } else { 0.010 } * (0.4 + w) - 0.01 * w)
            };
            for i in 0..4 {
                for j in 0..3 {
                    m.face(&[at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], at(i, j) - Vec3::Z, LINEN);
                }
            }
        }
        Item::Basket => {
            let z = -0.045; // (clear of the thigh)
            let ring = |y: f32, rx: f32, rz: f32| -> Vec<Vec3> { (0..10).map(|i| { let (s, c) = (i as f32 / 10.0 * std::f32::consts::TAU).sin_cos(); v(rx * c, y, z + rz * s) }).collect() };
            let (rim, foot) = (ring(0.13, 0.150, 0.095), ring(0.26, 0.110, 0.070));
            m.band(&rim, &foot, WICKER);
            m.cap(&foot, v(0.0, 0.1, z), WICKER);
            m.band(&ring(0.125, 0.162, 0.103), &ring(0.145, 0.158, 0.100), WICKER);
            m.cap(&ring(0.135, 0.145, 0.090), v(0.0, 0.3, z), DARK);
            for s in [-1.0, 1.0] {
                m.rod(v(s * 0.045, 0.0, 0.0), v(s * 0.115, 0.04, z * 0.6), 0.010, 0.010, WICKER);
                m.rod(v(s * 0.115, 0.04, z * 0.6), v(s * 0.148, 0.135, z), 0.010, 0.010, WICKER);
            }
            m.rod(v(-0.047, 0.0, 0.0), v(0.047, 0.0, 0.0), 0.012, 0.012, WICKER);
        }
        Item::Book => {
            // held from its upper edge, flat beside the leg
            for z in [-0.020, 0.020] {
                m.block(v(0.0, 0.085, z), v(0.085, 0.115, 0.004), (1.0, 1.0), COVER);
            }
            m.block(v(-0.082, 0.085, 0.0), v(0.004, 0.115, 0.016), (1.0, 1.0), COVER);
            m.block(v(0.001, 0.085, 0.0), v(0.079, 0.108, 0.016), (1.0, 1.0), PAPER);
        }
        Item::Mug => {
            // by its handle: upright when the arm hangs, before the fist
            m.rod(v(0.075, 0.065, 0.0), v(0.075, -0.055, 0.0), 0.040, 0.044, CLAY);
            m.rod(v(0.075, -0.0552, 0.0), v(0.075, -0.0562, 0.0), 0.036, 0.036, DARK);
            for (a, b) in [(v(0.038, -0.028, 0.0), v(0.0, -0.024, 0.0)), (v(0.0, -0.024, 0.0), v(0.0, 0.034, 0.0)), (v(0.0, 0.034, 0.0), v(0.038, 0.038, 0.0))] {
                m.rod(a, b, 0.010, 0.010, CLAY);
            }
        }
    }
    m
}
pub fn mesh(item: Item) -> &'static Mesh {
    static MADE: std::sync::OnceLock<Vec<Mesh>> = std::sync::OnceLock::new();
    &MADE.get_or_init(|| ALL.map(make).into_iter().collect())[item as usize]
}

// ---------------------------------------------------------------- in the hand
// The right hand as modelled: the middle of its fist from the wrist, and which way the thing's x, y and z are
pub fn grip(d: &Data, r: &Rest) -> (Vec3, Mat3) {
    let j = |n: &str| r.j[d.bone(n)];
    let (w, mid) = (j("wrist.R"), j("finger3-1.R"));
    let f = (mid - w).normalize();
    let k = (j("finger2-1.R") - j("finger5-1.R")).reject_from(f).normalize();
    let mut p = f.cross(k);
    if p.y > 0.0 {
        p = -p; // (the palm looks down as modelled: limbs.rs)
    }
    (f * w.distance(mid) * 0.85 + p * 0.024, Mat3::from_cols(k, f, p))
}
// the thing where it is on the body as modelled, from the wrist joint: place, way out, colour
pub fn on_wrist(d: &Data, r: &Rest, item: Item) -> impl Iterator<Item = (Vec3, Vec3, [f32; 3])> {
    let (at, turn) = grip(d, r);
    mesh(item).points.iter().map(move |&(p, n, c)| (at + turn * p, turn * n, c))
}

const FINGERS: [[&str; 3]; 5] = [
    ["finger1-1.R", "finger1-2.R", "finger1-3.R"],
    ["finger2-1.R", "finger2-2.R", "finger2-3.R"],
    ["finger3-1.R", "finger3-2.R", "finger3-3.R"],
    ["finger4-1.R", "finger4-2.R", "finger4-3.R"],
    ["finger5-1.R", "finger5-2.R", "finger5-3.R"],
];
// The fingers of the right hand close round what it holds, whatever the movement does with them
pub fn curl(d: &Data, r: &Rest, pose: &mut Pose) {
    let (_, turn) = grip(d, r);
    let (k, f, p) = (turn.x_axis, turn.y_axis, turn.z_axis);
    for (n, finger) in FINGERS.iter().enumerate() {
        let ids = finger.map(|b| d.bone(b));
        let dir = (r.j[ids[2]] - r.j[ids[0]]).normalize();
        let angle: [f32; 3] = if n == 0 { [0.45, 0.35, 0.45] } else { [0.85, 1.15, 0.80] };
        // (the thumb goes over towards the other fingers)
        let to = if n == 0 { (p * 0.85 - k * 0.35 + f * 0.55).normalize() } else { p };
        let axis = dir.cross(to).normalize_or(k);
        for (i, b) in ids.into_iter().enumerate() {
            let up = d.bones[b].parent;
            pose.t[b] = pose.t[up] + pose.r[up] * (r.j[b] - r.j[up]);
            pose.r[b] = pose.r[up] * Quat::from_axis_angle(axis, angle[i]);
        }
    }
}

impl Scene {
    // what they hold in their right hand from now on; asking for the same again costs nothing
    pub fn world_hold(&mut self, item: Option<Item>) {
        self.held.take(item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;

    #[test]
    fn what_is_taken_in_hand() {
        use Item::*;
        let t = |k: usize| Some(k as u8);
        assert_eq!(choose(t(SMITH), Do::Work, Some(Sort::Work)), Some(Hammer));
        assert_eq!(choose(t(BUILDER), Do::Work, None), Some(Trowel));
        assert_eq!(choose(t(WOODS), Do::Work, None), Some(Hatchet));
        assert_eq!(choose(t(INN), Do::Work, Some(Sort::Cook)), Some(Ladle));
        assert_eq!(choose(t(INN), Do::Work, Some(Sort::Stand)), Some(Rag));
        assert_eq!(choose(t(SHOP), Do::Work, Some(Sort::Goods)), Some(Book));
        assert_eq!(choose(None, Do::Cook, Some(Sort::Cook)), Some(Ladle));
        assert_eq!(choose(None, Do::Wash, Some(Sort::Wash)), Some(Rag));
        assert_eq!(choose(None, Do::Buy, Some(Sort::Goods)), Some(Basket));
        assert_eq!(choose(None, Do::Drink, Some(Sort::Stand)), Some(Mug));
        for what in [Do::Sleep, Do::Eat, Do::Rest, Do::Visit, Do::Stroll] {
            assert_eq!(choose(t(SMITH), what, None), None, "{what:?}");
        }
        // every trade has something at work, wherever it is done
        for trade in 0..K {
            for sort in [None, Some(Sort::Work), Some(Sort::Goods), Some(Sort::Cook), Some(Sort::Wash), Some(Sort::Stand)] {
                assert!(choose(t(trade), Do::Work, sort).is_some());
            }
        }
        for i in ALL {
            let m = mesh(i);
            assert!(m.idx.len() / 3 < 260 && m.idx.iter().all(|k| (*k as usize) < m.points.len()), "{i:?} {}", m.idx.len() / 3);
            // the fist is within its bounds
            let (lo, hi) = m.points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
            assert!(lo.max_element() < 0.02 && hi.min_element() > -0.02, "{i:?} {lo} {hi}");
        }
    }

    // how far a point is from the segment
    fn off(p: Vec3, a: Vec3, b: Vec3) -> f32 {
        let k = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, k))
    }
    // How deep the thing is in the body (without the right arm): metres, and how many of its points
    fn inside(s: &Scene, body: &[Vec3], points: &[Vec3]) -> (f32, usize) {
        let mut n = vec![Vec3::ZERO; s.d.nb];
        for f in &s.d.face {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let [a, b, c] = t.map(|i| body[i as usize]);
                t.iter().for_each(|i| n[*i as usize] += (b - a).cross(c - a));
            }
        }
        let arm = |v: usize| { let b = &s.d.bones[s.d.bone_of(v)].name; b.ends_with(".R") && ["finger", "metacarpal", "wrist", "lowerarm"].iter().any(|k| b.starts_with(k)) };
        let skin: Vec<usize> = (0..s.d.nb).filter(|v| !arm(*v)).collect();
        points.iter().fold((0.0, 0), |(deep, many), p| {
            let q = *skin.iter().min_by(|a, b| body[**a].distance_squared(*p).total_cmp(&body[**b].distance_squared(*p))).unwrap();
            let under = -(*p - body[q]).dot(n[q].normalize_or_zero());
            // (only near the skin can one say which side of it a point is on)
            if under > 0.004 && body[q].distance(*p) < 0.08 { (deep.max(under), many + 1) } else { (deep, many) }
        })
    }

    #[test]
    fn it_stays_in_the_hand() {
        needs!(Assets);
        let mut t = Try::new();
        let stock = t.sc.stock();
        for seed in [3u32, 11] {
            let mut s = Scene::from_stock(&stock, seed * 7919, None);
            let (wrist, knuckle) = (s.d.bone("wrist.R"), s.d.bone("finger3-1.R"));
            let (at, _) = grip(&s.d, &s.rest);
            // as modelled: in the palm, and clear of the body
            let palm = s.rest.j[wrist].lerp(s.rest.j[knuckle], 0.85);
            assert!((s.rest.j[wrist] + at).distance(palm) < 0.03 && at.length() > 0.05 && at.length() < 0.12, "{} m from the wrist", at.length());
            for item in ALL {
                let p: Vec<Vec3> = on_wrist(&s.d, &s.rest, item).map(|p| s.rest.j[wrist] + p.0).collect();
                let (deep, many) = inside(&s, &s.rest.p, &p);
                assert!(many == 0, "{item:?}: {many} points up to {deep} m inside, as modelled");
            }
            // standing, and through the movements of work
            s.place_world_crowd(t.spot, 0.0);
            s.world_hold(Some(Item::Hammer));
            let (mut near, mut far, mut tips) = (f32::MAX, 0.0f32, 0.0f32);
            let mut moved = 0.0f32;
            let mut first = None;
            for emote in [None, Some(8), Some(9), Some(12), Some(13)] {
                if let Some(e) = emote {
                    s.world_emote(e).unwrap();
                }
                for frame in 0..240 {
                    s.step_pre_phys(1.0 / 30.0);
                    s.step_post_phys_crowd();
                    let held = s.pose.t[wrist] + s.pose.r[wrist] * at;
                    let d = held.distance(s.pose.t[wrist]);
                    (near, far) = (near.min(d), far.max(d));
                    // the middle finger lies round it
                    let tip = s.d.bone("finger3-3.R");
                    tips = tips.max(off(held, s.pose.t[s.d.bone("finger3-2.R")], s.pose.t[tip]));
                    assert!(held.distance(s.pose.t[knuckle]) < 0.05, "emote {emote:?} frame {frame}: {} m from the knuckle", held.distance(s.pose.t[knuckle]));
                    let from_hips = held - s.world_hips();
                    moved = moved.max(from_hips.distance(*first.get_or_insert(from_hips)));
                    if emote.is_none() && frame == 60 {
                        for item in ALL {
                            let p: Vec<Vec3> = on_wrist(&s.d, &s.rest, item).map(|p| s.pose.t[wrist] + s.pose.r[wrist] * p.0).collect();
                            let (deep, many) = inside(&s, &s.body, &p);
                            println!("RESULT {item:?} standing: {many} of {} points inside the body, up to {:.1} cm", p.len(), deep * 100.0);
                            assert!(deep < 0.035 && many * 5 < p.len(), "{item:?} {deep} {many}");
                        }
                    }
                }
            }
            println!("RESULT held: {:.2} to {:.2} cm from the wrist; the middle finger at most {:.1} cm from it; recorded movements took the hand {:.0} cm", near * 100.0, far * 100.0, tips * 100.0, moved * 100.0);
            assert!(far - near < 0.001 && tips < 0.045);
            // (the stand-in recordings hardly stir: the arm is swung through wide work moves here)
            let arm = [s.d.bone("upperarm01.R"), s.d.bone("lowerarm01.R"), wrist];
            let under = |mut b: usize, top: usize| loop { if b == top { break true; } if s.d.bones[b].parent == usize::MAX { break false; } b = s.d.bones[b].parent; };
            let base = (s.pose.r.clone(), s.pose.t.clone());
            let start = base.1[wrist] + base.0[wrist] * at;
            let mut wide = 0.0f32;
            for step in 0..90 {
                let k = step as f32 * 0.21;
                let mut pose = Pose { r: base.0.clone(), t: base.1.clone(), blink: 0.0 };
                for (n, top) in arm.into_iter().enumerate() {
                    let turn = Quat::from_euler(glam::EulerRot::XYZ, -1.2 * (k + n as f32).sin().abs(), 0.5 * (k * 1.7).sin(), 0.4 * (k * 0.6).cos());
                    let pivot = pose.t[top];
                    for b in (0..s.d.bones.len()).filter(|b| under(*b, top)) {
                        pose.t[b] = pivot + turn * (pose.t[b] - pivot);
                        pose.r[b] = turn * pose.r[b];
                    }
                }
                curl(&s.d, &s.rest, &mut pose);
                let held = pose.t[wrist] + pose.r[wrist] * at;
                wide = wide.max(held.distance(start));
                assert!((held.distance(pose.t[wrist]) - at.length()).abs() < 0.001 && held.distance(pose.t[knuckle]) < 0.05);
                assert!(off(held, pose.t[s.d.bone("finger3-2.R")], pose.t[s.d.bone("finger3-3.R")]) < 0.045);
            }
            println!("RESULT swung: the hand moved {:.0} cm, the thing stayed in it", wide * 100.0);
            assert!(wide > 0.3);
        }
    }
}
