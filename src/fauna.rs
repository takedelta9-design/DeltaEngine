// The animals. Who lives where comes from animals.bin, the 300 years the world has been through (worldsim/src/beasts.rs); a world without that
// file gets animals by climate instead. Everybody within 1.4 km of the player is about: grazes, wanders with the herd, flees, hunts. The models
// (library/animals, FORMAT.md there) know two movements, standing and walking; trotting, galloping and hopping are the legs of the walk, each leg
// moved to another moment of its step and swung further. Near ones are meshes in three sizes, far ones pictures (beastfar.wgsl).
use super::*;
use glam::Vec2;
use std::collections::{HashMap, HashSet};

const LIB: &str = "library/animals";
const MOST: usize = 160; // meshes at once
const MOST_FAR: usize = 1024; // pictures at once
const HOLD: usize = 48; // bones of an animal, at most
const ABOUT: f32 = 1400.0; // how far from the player animals are about
const PATCH: f64 = 256.0;
const LONG: f64 = 262144.0;
const N: i32 = 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Eats { Grass, Leaves, Roots, Meat, Fish }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way { Four, Hop, Crawl }
struct Manner {
    file: &'static str,
    sim: &'static str, // what the 300 years call it
    run: f32,          // metres a second
    shy: f32,          // how close somebody may come; below 0: does not flee, and charges from that near
    herd: [u32; 2],
    eats: Eats,
    way: Way,
    warm: [f32; 2], // where it lives when nothing is written down: mean warmth, rain, height
    rain: [f32; 2],
    high: [f32; 2],
    many: f32, // a square kilometre
    water: bool, // stays at the water, and swims
    farm: bool,
    hunts: &'static [&'static str],
}
macro_rules! m {
    ($file:literal, $sim:literal, $run:expr, $shy:expr, $herd:expr, $eats:ident, $way:ident, $warm:expr, $rain:expr, $high:expr, $many:expr, $water:expr, $farm:expr, $hunts:expr) => {
        Manner { file: $file, sim: $sim, run: $run, shy: $shy, herd: $herd, eats: Eats::$eats, way: Way::$way, warm: $warm, rain: $rain, high: $high, many: $many, water: $water, farm: $farm, hunts: &$hunts }
    };
}
const ANY: [f32; 2] = [0.0, 9000.0];
const MANNERS: [Manner; 40] = [
    m!("red_deer", "red deer", 14.0, 46.0, [3, 9], Grass, Four, [2.0, 13.0], [500.0, 2600.0], ANY, 0.9, false, false, []),
    m!("roe_deer", "roe deer", 13.0, 34.0, [1, 3], Leaves, Four, [3.0, 15.0], [450.0, 2400.0], [0.0, 1200.0], 2.2, false, false, []),
    m!("moose", "moose", 10.0, 26.0, [1, 2], Leaves, Four, [-9.0, 5.0], [350.0, 2600.0], [0.0, 1200.0], 0.35, false, false, []),
    m!("reindeer", "reindeer", 12.0, 40.0, [6, 18], Grass, Four, [-18.0, 0.5], ANY, ANY, 1.0, false, false, []),
    m!("wild_boar", "wild boar", 10.0, 20.0, [2, 8], Roots, Four, [4.0, 18.0], [450.0, 2600.0], [0.0, 1000.0], 1.0, false, false, []),
    m!("ibex", "ibex", 9.0, 34.0, [3, 9], Grass, Four, [-9.0, 9.0], ANY, [700.0, 9000.0], 1.6, false, false, []),
    m!("beaver", "beaver", 1.6, 13.0, [1, 3], Leaves, Crawl, [-5.0, 13.0], [400.0, 3000.0], [0.0, 900.0], 1.2, true, false, []),
    m!("badger", "badger", 5.0, 13.0, [1, 2], Roots, Four, [3.0, 15.0], [450.0, 2600.0], [0.0, 1000.0], 0.9, false, false, []),
    m!("otter", "otter", 3.4, 15.0, [1, 2], Fish, Four, [0.0, 20.0], ANY, [0.0, 700.0], 0.5, true, false, []),
    m!("red_fox", "fox", 12.5, 26.0, [1, 1], Meat, Four, [-9.0, 20.0], [120.0, 3000.0], ANY, 0.7, false, false, ["hare", "rabbit", "mouse", "rat", "chicken", "goose"]),
    m!("wolf", "wolf", 13.5, 38.0, [3, 7], Meat, Four, [-12.0, 11.0], [250.0, 2600.0], ANY, 0.10, false, false, ["red deer", "roe deer", "moose", "reindeer", "wild boar", "sheep", "goat", "hare"]),
    m!("lynx", "lynx", 14.0, 40.0, [1, 1], Meat, Four, [-8.0, 11.0], [350.0, 2600.0], ANY, 0.05, false, false, ["roe deer", "hare", "rabbit"]),
    m!("brown_bear", "brown bear", 11.0, -9.0, [1, 2], Roots, Four, [-7.0, 11.0], [400.0, 3000.0], ANY, 0.08, false, false, []),
    m!("seal", "seal", 1.1, 22.0, [3, 12], Fish, Crawl, [-12.0, 12.0], ANY, [0.0, 6.0], 3.0, true, false, []),
    m!("camel", "camel", 9.0, 18.0, [3, 8], Leaves, Four, [15.0, 40.0], [0.0, 260.0], ANY, 0.35, false, false, []),
    m!("gazelle", "gazelle", 17.0, 50.0, [5, 20], Grass, Four, [18.0, 40.0], [180.0, 1100.0], ANY, 3.0, false, false, []),
    m!("zebra", "zebra", 14.0, 44.0, [5, 14], Grass, Four, [18.0, 40.0], [350.0, 1300.0], ANY, 1.8, false, false, []),
    m!("elephant", "elephant", 6.0, -12.0, [3, 8], Leaves, Four, [19.0, 40.0], [450.0, 2600.0], ANY, 0.4, false, false, []),
    m!("lion", "lion", 14.5, -11.0, [2, 6], Meat, Four, [18.0, 40.0], [250.0, 1300.0], ANY, 0.10, false, false, ["gazelle", "zebra", "cattle"]),
    m!("monkey", "monkey", 7.0, 15.0, [4, 11], Leaves, Four, [19.0, 40.0], [1100.0, 6000.0], ANY, 4.0, false, false, []),
    m!("crocodile", "crocodile", 3.4, -5.0, [1, 3], Meat, Crawl, [20.0, 40.0], [350.0, 6000.0], [0.0, 400.0], 1.6, true, false, []),
    m!("cattle", "cattle", 5.0, 5.0, [3, 9], Grass, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("sheep", "sheep", 5.5, 9.0, [5, 14], Grass, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("goat", "goat", 6.0, 6.0, [2, 7], Leaves, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("pig", "pig", 4.0, 4.0, [2, 5], Roots, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("horse", "horse", 13.0, 7.0, [1, 3], Grass, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("dog", "dog", 10.0, 0.0, [1, 1], Meat, Four, ANY, ANY, ANY, 0.0, false, true, []),
    m!("cat", "cat", 9.0, 5.0, [1, 1], Meat, Four, ANY, ANY, ANY, 0.0, false, true, ["mouse", "rat"]),
    // from here on: only counted in the 300 years, a few of them are about close to the player
    m!("hare", "hare", 13.0, 18.0, [1, 2], Grass, Hop, [-14.0, 20.0], [180.0, 2600.0], ANY, 24.0, false, false, []),
    m!("rabbit", "rabbit", 9.0, 13.0, [2, 6], Grass, Hop, [4.0, 20.0], [250.0, 1800.0], [0.0, 700.0], 55.0, false, false, []),
    m!("squirrel", "squirrel", 4.6, 8.0, [1, 2], Leaves, Hop, [-7.0, 17.0], [450.0, 3000.0], [0.0, 1500.0], 60.0, false, false, []),
    m!("mouse", "mouse", 2.0, 3.0, [1, 2], Roots, Crawl, [0.0, 30.0], ANY, ANY, 24.0, false, false, []),
    m!("rat", "rat", 2.8, 4.0, [1, 3], Roots, Crawl, ANY, ANY, ANY, 0.0, false, true, []),
    m!("hedgehog", "hedgehog", 0.6, 2.0, [1, 1], Roots, Crawl, [4.0, 18.0], [350.0, 2000.0], [0.0, 700.0], 10.0, false, false, []),
    m!("snake", "snake", 1.0, 3.5, [1, 1], Meat, Crawl, [12.0, 40.0], ANY, [0.0, 1200.0], 8.0, false, false, []),
    m!("frog", "frogs", 1.4, 2.5, [1, 4], Meat, Hop, [3.0, 40.0], [350.0, 9000.0], [0.0, 1200.0], 60.0, true, false, []),
    m!("chicken", "chicken", 2.6, 2.2, [3, 9], Roots, Crawl, ANY, ANY, ANY, 0.0, false, true, []),
    m!("goose", "goose", 2.2, 2.0, [2, 6], Grass, Crawl, ANY, ANY, ANY, 0.0, false, true, []),
    m!("fish", "fish", 1.5, 3.0, [2, 6], Fish, Crawl, ANY, ANY, ANY, 0.0, true, false, []),
    m!("shellfish", "shellfish", 0.0, 0.0, [1, 1], Fish, Crawl, ANY, ANY, ANY, 0.0, true, false, []),
];
const SMALL: usize = 28; // the first that is only counted
const LAST: usize = 38; // fish and shellfish stay in the sea for now

fn hash(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / 16777216.0
}

// ---------------------------------------------------------------- how a kind moves
const STAND: usize = 0;
const WALK: usize = 1;
const TROT: usize = 2;
const GALLOP: usize = 3;
const HOP: usize = 4;
// when each foot comes forward: front left, front right, back left, back right; how far the legs swing against a walk; how far a step goes against a walk
const STEPS: [([f32; 4], f32, f32); 5] = [([0.0; 4], 1.0, 1.0), ([0.0; 4], 1.0, 1.0), ([0.5, 0.0, 0.0, 0.5], 1.25, 1.55), ([0.5, 0.62, 0.0, 0.12], 1.6, 2.7), ([0.46, 0.54, 0.0, 0.0], 1.7, 2.9)];
struct Rig {
    leg: Vec<u8>, // of every bone: 0 none, else 1 + which leg
    peak: [f32; 4],
    neck: Vec<usize>,
    head: Option<usize>,
    spine: Vec<usize>,
    eat: f32, // how far the neck bends until the mouth is at the ground
    mean: Vec<Quat>,
    body: Vec3,
    clips: [usize; 2],
    stride: f32,
    walk: f32,
    long: f32,
    tall: f32,
    wide: f32,
    card: (f32, f32), // height of the middle, half the width of its pictures
}
fn chain(m: &Moves, q: &[Quat], turn: Quat, root: Vec3, body: Vec3, size: f32) -> (Vec<Quat>, Vec<Vec3>) {
    let nb = m.parent.len();
    let (mut qs, mut ps) = (vec![turn; nb], vec![root; nb]);
    for j in 1..nb {
        let a = m.parent[j].min(j - 1);
        qs[j] = (qs[a] * q[j]).normalize();
        ps[j] = ps[a] + qs[a] * (if j == 1 { body } else { m.rest[j] - m.rest[a] }) * size;
    }
    (qs, ps)
}
fn more(mean: Quat, q: Quat, k: f32) -> Quat {
    let mut d = (mean.inverse() * q).normalize();
    if d.w < 0.0 {
        d = -d;
    }
    let (a, w) = d.to_axis_angle();
    (mean * Quat::from_axis_angle(a, w * k)).normalize()
}
impl Rig {
    fn of(m: &Moves, js: &grove::Species, mesh: &[u8]) -> Option<Rig> {
        let clips = [m.clip("stand_idle")?, m.clip("walk")?];
        let nb = m.parent.len();
        let side = |s: &str| s.contains(".L") || s.contains(".R");
        // a leg is whatever has a side and hangs from the trunk; ears and eyes hang from the head
        let mut leg = vec![0u8; nb];
        for j in 1..nb {
            let mut top = j;
            while m.parent[top] != usize::MAX && (side(&m.names[m.parent[top]]) || m.names[m.parent[top]].contains("flipper")) {
                top = m.parent[top];
            }
            if !side(&m.names[top]) && !m.names[top].contains("flipper") || m.parent[top] == usize::MAX {
                continue;
            }
            let from = m.names[m.parent[top]].as_str();
            let front = from == "chest";
            if front || from == "pelvis" || from == "peduncle" {
                leg[j] = 1 + 2 * !front as u8 + (m.rest[top].x < 0.0) as u8;
            }
        }
        let find = |p: &str| (0..nb).filter(|j| m.names[*j].starts_with(p)).collect::<Vec<_>>();
        let (neck, spine, head) = (find("neck"), find("spine"), m.names.iter().position(|n| n == "head"));
        let c = &m.clips[clips[1]];
        const K: usize = 24;
        let at: Vec<Pose> = (0..K).map(|i| m.pose(c, c.secs() * i as f32 / K as f32)).collect();
        let mean: Vec<Quat> = (0..nb)
            .map(|j| at.iter().fold(glam::Vec4::ZERO, |s, p| { let v = glam::Vec4::from(p.q[j]); s + if v.dot(glam::Vec4::from(at[0].q[j])) < 0.0 { -v } else { v } }))
            .map(|v| Quat::from_vec4(v).normalize())
            .collect();
        let body = at.iter().map(|p| p.body).sum::<Vec3>() / K as f32;
        // when each foot is furthest forward
        let mut peak = [0.0f32; 4];
        for (l, k) in peak.iter_mut().enumerate() {
            let Some(end) = (0..nb).rev().find(|j| leg[*j] == l as u8 + 1) else { continue };
            let (mut a, mut b) = (0.0f32, 0.0f32);
            for (i, p) in at.iter().enumerate() {
                let z = chain(m, &p.q, Quat::IDENTITY, Vec3::ZERO, p.body, 1.0).1[end].z;
                let w = i as f32 / K as f32 * std::f32::consts::TAU;
                a += z * w.cos();
                b += z * w.sin();
            }
            *k = b.atan2(a) / std::f32::consts::TAU;
        }
        // the mouth: the foremost point of the mesh
        let u = |o: usize| u32::from_le_bytes(mesh[o..o + 4].try_into().unwrap()) as usize;
        let from = 16 + u(12) * 32;
        let f = |o: usize| f32::from_le_bytes(mesh[o..o + 4].try_into().unwrap());
        let (mut nose, mut wide) = (Vec3::splat(-9.0), 0.0f32);
        for i in 0..u(4) {
            let p = Vec3::new(f(from + i * 40), f(from + i * 40 + 4), f(from + i * 40 + 8));
            if p.z > nose.z {
                nose = p;
            }
            wide = wide.max(p.x.abs());
        }
        let one = |k: &str, d: f32| js.list(k).first().copied().unwrap_or(d);
        let tall = one("height", 1.0);
        let still = m.pose(&m.clips[clips[0]], 0.0);
        let mut eat = (0.0, f32::MAX);
        if let Some(h) = head {
            for i in 0..=44 {
                let a = i as f32 * 0.05;
                let mut q = still.q.clone();
                Rig::bow(&mut q, &neck, h, a);
                let (qs, ps) = chain(m, &q, Quat::IDENTITY, Vec3::ZERO, still.body, 1.0);
                let y = (ps[h] + qs[h] * (nose - m.rest[h])).y;
                if y < eat.1 - 1e-3 {
                    eat = (a, y);
                }
                if y < 0.03 * tall + 0.01 {
                    break;
                }
            }
        }
        let far = grove::Species { text: js.text.split_once("\"far\":").map_or(String::new(), |x| x.1.to_string()) };
        let get = |k: &str, d: f32| far.list(k).first().copied().unwrap_or(d);
        Some(Rig {
            leg, peak, neck, head, spine, eat: eat.0, mean, body, clips, stride: c.go.z.abs().max(0.05), walk: (c.go.z.abs() / c.secs()).max(0.05), long: one("length", 1.0), tall, wide,
            card: (get("center_y", tall * 0.5), get("half_size", tall * 0.6)),
        })
    }
    fn bow(q: &mut [Quat], neck: &[usize], head: usize, a: f32) {
        let each = a * 0.72 / neck.len().max(1) as f32;
        for n in neck {
            q[*n] = Quat::from_rotation_x(each) * q[*n];
        }
        q[head] = Quat::from_rotation_x(if neck.is_empty() { a } else { a * 0.28 }) * q[head];
    }
    // the bones at a moment of a gait, how far the trunk leans forward and how high it is off the ground
    fn step(&self, m: &Moves, gait: usize, phase: f32, clock: f32) -> (Vec<Quat>, Vec3, f32, f32) {
        let c = &m.clips[self.clips[(gait != STAND) as usize]];
        if gait == STAND {
            let p = m.pose(c, clock.rem_euclid(c.secs()));
            return (p.q, p.body, 0.0, 0.0);
        }
        if gait == WALK {
            let p = m.pose(c, phase.rem_euclid(1.0) * c.secs());
            return (p.q, p.body, 0.0, 0.0);
        }
        let (when, far, _) = STEPS[gait];
        let mut q = self.mean.clone();
        for l in 0..4 {
            let p = m.pose(c, (phase - when[l] + self.peak[l]).rem_euclid(1.0) * c.secs());
            for j in (0..q.len()).filter(|j| self.leg[*j] == l as u8 + 1) {
                q[j] = more(self.mean[j], p.q[j], far);
            }
        }
        let w = phase * std::f32::consts::TAU;
        let (lean, lift) = match gait {
            TROT => (0.0, 0.018 * self.tall * (2.0 * w).cos()),
            GALLOP => (0.085 * w.sin(), 0.055 * self.tall * (1.0 - (w + 0.8).cos()) * 0.5),
            _ => (0.16 * w.sin(), 0.42 * self.tall * (w * 0.5).sin().abs().powi(2)),
        };
        if gait >= GALLOP {
            let k = if gait == HOP { 0.20 } else { 0.10 };
            for s in &self.spine {
                q[*s] = Quat::from_rotation_x(k * (w + 0.5).cos()) * q[*s];
            }
            for n in &self.neck {
                q[*n] = Quat::from_rotation_x(-lean * 0.6 / self.neck.len() as f32 + 0.06) * q[*n];
            }
        }
        (q, self.body, lean, lift)
    }
}

// ---------------------------------------------------------------- one animal
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Stand,
    Eat,
    Go,
    Flee,
    Stalk(u64),
    Chase(u64),
    Feed,
    Warn, // faces somebody who came too close
    Charge,
    Dead,
}
pub struct Beast {
    pub id: u64,
    pub kind: usize, // of MANNERS
    herd: u64,
    yard: u64, // those that keep together: all of a herd, on a farm only one kind of one yard
    size: f32,
    pub at: Vec3,
    pub yaw: f32,
    speed: f32,
    want: f32,
    goal: Vec2,
    does: Does,
    until: f32,
    look: f32, // until it looks round again
    food: f32,
    phase: f32,
    clock: f32,
    gait: usize,
    old: (usize, f32), // the gait it comes from, how much of that is left
    bow: f32,
    fall: f32,
    tilt: f32,
    rage: f32, // seconds until it may charge again
    seed: u64,
    hunts: u32, // how many it has begun
    young: bool,
    late: f32, // time it has not lived yet: far ones are looked after every few frames only
    was: [(Vec<[f32; 8]>, Vec3); 2], // its bones in the frame before of each eye (view.rs), and where they count from
}
impl Beast {
    fn dice(&mut self) -> f32 {
        self.seed = hash(self.seed, 77);
        unit(self.seed)
    }
    fn xz(&self) -> Vec2 {
        Vec2::new(self.at.x, self.at.z)
    }
    fn ahead(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
    fn dead(&self) -> bool {
        self.does == Does::Dead
    }
    // how well it runs, of what its kind can do
    fn fit(&self) -> f32 {
        (0.86 + 0.16 * unit(hash(self.id, 12)).sqrt()) * if self.young { 0.92 } else { 1.0 }
    }
}
// what is kept to bind a kind that is loaded later
#[derive(Clone)]
enum Own {
    Buf(wgpu::Buffer, u64, Option<std::num::NonZeroU64>),
    View(wgpu::TextureView),
    Samp(wgpu::Sampler),
    Tlas(wgpu::Tlas),
}
fn own(l: &[wgpu::BindGroupEntry]) -> Vec<(u32, Own)> {
    l.iter()
        .filter_map(|e| {
            Some((e.binding, match &e.resource {
                wgpu::BindingResource::Buffer(b) => Own::Buf(b.buffer.clone(), b.offset, b.size),
                wgpu::BindingResource::TextureView(v) => Own::View((*v).clone()),
                wgpu::BindingResource::Sampler(s) => Own::Samp((*s).clone()),
                wgpu::BindingResource::AccelerationStructure(t) => Own::Tlas((*t).clone()),
                _ => return None,
            }))
        })
        .collect()
}
fn lend(l: &[(u32, Own)]) -> Vec<wgpu::BindGroupEntry<'_>> {
    l.iter()
        .map(|(b, o)| wgpu::BindGroupEntry {
            binding: *b,
            resource: match o {
                Own::Buf(b, offset, size) => wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: b, offset: *offset, size: *size }),
                Own::View(v) => wgpu::BindingResource::TextureView(v),
                Own::Samp(s) => wgpu::BindingResource::Sampler(s),
                Own::Tlas(t) => wgpu::BindingResource::AccelerationStructure(t),
            },
        })
        .collect()
}
struct Model {
    kind: Kind,
    rig: Rig,
    far: crate::view::Bound,
    used: f32, // when somebody of this kind was last about
}
// read on a thread of its own, so that nothing waits for the disk
struct Read {
    files: Files,
    rig: Rig,
    far: [Vec<Vec<u8>>; 2],
}
fn read(file: &str) -> Option<Read> {
    let files = Files::read(LIB, "animal.json", file)?;
    let rig = Rig::of(&files.moves, &files.js, &files.mesh[2])?;
    let get = |f: &str| std::fs::read(format!("{LIB}/{file}/{f}")).ok().filter(|d| d.len() == 1024 * 1024 * 4);
    // colour times cover, halved four times: a cell is 64 wide and must not run into the next one
    let small = |mut d: Vec<u8>, times: bool| {
        if times {
            d.chunks_exact_mut(4).for_each(|p| (0..3).for_each(|k| p[k] = (p[k] as u32 * p[3] as u32 / 255) as u8));
        }
        let mut l = crate::tex::box_mips(d, 1024, 4);
        l.truncate(5);
        l
    };
    Some(Read { far: [small(get("far.rgba")?, true), small(get("far_normal.rgba")?, true)], files, rig })
}

struct Ties {
    pipes: Pipes,
    card: wgpu::RenderPipeline,
    shared: Vec<(u32, Own)>,
    sea: Vec<(u32, Own)>,
    scene: wgpu::TextureView,
    g: wgpu::Buffer,
    bones: wgpu::Buffer,
    insts: wgpu::Buffer,
    cards: wgpu::Buffer,
    suns: [wgpu::Buffer; 2],
    samp: wgpu::Sampler,
}
pub struct Fauna {
    ties: std::sync::Arc<Ties>,
    models: Vec<Option<Model>>, // of MANNERS
    asked: HashMap<usize, std::sync::mpsc::Receiver<Option<Model>>>, // read, and given to the card, by a thread of their own
    bad: HashSet<usize>,
    lives: Option<Lives>,
    pub all: Vec<Beast>,
    pub gone: HashSet<u64>, // those that died while somebody played
    here: Option<(i32, i32)>, // the patch the player was in when it was last looked who is about
    trunks: Vec<(Vec2, f32)>,
    trunks_at: Vec2,
    trunks_asked: Option<crate::Asked>,
    herds: HashMap<u64, (Vec2, f32)>, // where a herd is heading, until when
    lists: Vec<(usize, usize, std::ops::Range<u32>)>,
    fars: Vec<(usize, std::ops::Range<u32>)>,
    pub low: bool,
    pub hits: Vec<(Vec3, f32)>, // who has run into the player: which way, how hard
    clock: f32,
    turn: usize,
    was: Vec3, // the player a frame ago
    pub on: bool,
}
// where everybody of the 300 years lives, by patch
struct Lives {
    beasts: Vec<Life>,
    first: Vec<u32>, // of each patch, and one more
    small: Vec<(usize, Vec<u16>)>, // counted kinds: which of MANNERS, how many in each patch
}
struct Life {
    id: u64,
    herd: u64,
    kind: u8,
    male: bool,
    grown: f32,
    size: f32,
}
fn wrap(v: i32) -> i32 {
    v.rem_euclid(N)
}
impl Manner {
    // as cats do: close up, then a short rush
    fn creeps(&self) -> bool {
        matches!(self.sim, "lynx" | "lion" | "cat" | "crocodile" | "fox")
    }
}
impl Lives {
    fn load() -> Option<Lives> {
        let f = worldsim::beasts::io::read(std::path::Path::new(&landmap::dir()))?;
        let of = |sim: &str| MANNERS.iter().position(|m| m.sim == sim);
        let kinds: Vec<Option<usize>> = worldsim::beasts::kinds::KINDS.iter().map(|k| of(k.name)).collect();
        let today = f.years * 365;
        let mut l: Vec<(u32, Life)> = f
            .beasts
            .iter()
            .filter_map(|b| {
                let k = kinds[b.kind as usize]?;
                let first = worldsim::beasts::kinds::KINDS[b.kind as usize].first.max(1) as f32;
                let grown = ((today - b.born) as f32 / first).clamp(0.0, 1.0);
                Some((b.y as u32 * N as u32 + b.x as u32, Life { id: b.id, herd: b.herd, kind: k as u8, male: b.male, grown, size: 0.92 + 0.16 * b.traits[0] as f32 / 255.0 }))
            })
            .collect();
        l.sort_by_key(|b| (b.0, b.1.id));
        let mut first = vec![0u32; (N * N) as usize + 1];
        l.iter().for_each(|b| first[b.0 as usize + 1] += 1);
        (0..(N * N) as usize).for_each(|i| first[i + 1] += first[i]);
        let small = worldsim::beasts::kinds::SMALL_KINDS.iter().enumerate().filter_map(|(i, k)| Some((of(k.name)?, f.small.iter().map(|p| p[i]).collect()))).collect();
        println!("animals: {} in this world, {} kinds died out", l.len(), f.died_out.iter().filter(|y| **y > 0).count());
        Some(Lives { beasts: l.into_iter().map(|b| b.1).collect(), first, small })
    }
}

impl Fauna {
    pub(super) fn new(gpu: &Gpu, fmt: wgpu::TextureFormat, depth: Option<wgpu::DepthStencilState>, ms: wgpu::MultisampleState, scene: &wgpu::TextureView, g_buf: &wgpu::Buffer, sea: &[wgpu::BindGroupEntry], shared: &[wgpu::BindGroupEntry], pipes: &Pipes) -> Fauna {
        let d = &gpu.device;
        let buf = |label, size: usize, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let st = wgpu::BufferUsages::STORAGE;
        let module = shader(gpu, "beast pictures", include_str!("beastfar.wgsl"));
        let card = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("beast pictures"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_beast_far"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: depth,
            multisample: ms,
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_beast_far"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let ties = Ties {
            pipes: pipes.clone(),
            card,
            shared: own(shared),
            sea: own(sea),
            scene: scene.clone(),
            g: g_buf.clone(),
            bones: buf("beast bones", 2 * MOST * HOLD * 32, st),
            insts: buf("beasts", MOST * 64, st),
            cards: buf("beast pictures", MOST_FAR * 48, st),
            suns: [0, 1].map(|_| buf("beast sun", 64, wgpu::BufferUsages::UNIFORM)),
            samp: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() }),
        };
        Fauna {
            ties: std::sync::Arc::new(ties), models: MANNERS.iter().map(|_| None).collect(), asked: HashMap::new(), bad: HashSet::new(), lives: Lives::load(), all: vec![], gone: HashSet::new(), here: None, trunks: vec![], trunks_at: Vec2::splat(1.0e9), trunks_asked: None, herds: HashMap::new(),
            lists: vec![], fars: vec![], low: false, hits: vec![], clock: 0.0, turn: 0, was: Vec3::ZERO, on: std::env::var("ANIMALS").map_or(true, |v| v != "0"),
        }
    }
    // the living ones that are about, for what is heard of them: nobody while the animals are switched off
    pub fn about(&self) -> impl Iterator<Item = (&'static str, Vec3)> + '_ {
        self.all.iter().filter(|b| self.on && !b.dead()).map(|b| (MANNERS[b.kind].sim, b.at))
    }
    pub fn name(&self, i: usize) -> &'static str {
        MANNERS[self.all[i].kind].sim
    }
    // for the Debug page
    pub fn kinds() -> impl Iterator<Item = &'static str> {
        MANNERS[..LAST].iter().map(|m| m.sim)
    }
    // a herd of this kind there: 0 = as many as they usually are. How many came
    pub fn put(&mut self, k: usize, many: usize, at: Vec2) -> usize {
        let (m, c) = (&MANNERS[k % LAST], hash(self.turn as u64 + 1, self.all.len() as u64 + 31));
        let n = if many > 0 { many } else { (m.herd[0] + (unit(c) * (m.herd[1] - m.herd[0] + 1) as f32) as u32) as usize };
        let was = self.all.len();
        let long = self.models[k % LAST].as_ref().map_or(1.4, |m| m.rig.long);
        for i in 0..n {
            let id = hash(c, 50 + i as u64);
            for t in 0..6 {
                let h = hash(id, 20 + t);
                let (a, d) = (unit(h) * 6.283, (unit(hash(h, 1)) * n as f32).sqrt() * (0.7 + 1.0 * long));
                let before = self.all.len();
                self.come(k % LAST, id, c, if i % 5 == 4 { 0.35 } else { 1.0 }, i % 2 == 0, 0.94 + 0.12 * unit(hash(id, 3)), at + Vec2::new(a.sin(), a.cos()) * d);
                if self.all.len() > before {
                    break;
                }
            }
        }
        self.all.len() - was
    }
    pub fn clear(&mut self) {
        self.all.clear();
        self.herds.clear();
    }
    // a bang, a car, a shout: everybody within r runs
    pub fn scare(&mut self, at: Vec3, r: f32) {
        for i in 0..self.all.len() {
            let d = self.all[i].at.distance(at);
            if d < r && MANNERS[self.all[i].kind].shy > 0.0 {
                self.flee(i, at, d);
            }
        }
    }
    // every hunter is hungry
    pub fn starve(&mut self) {
        for b in self.all.iter_mut().filter(|b| !MANNERS[b.kind].hunts.is_empty() && !b.dead()) {
            (b.food, b.until) = (0.1, 0.0);
        }
    }
    pub fn told(&self, i: usize) -> String {
        let b = &self.all[i];
        format!("{} {:?} {:.1} m/s gait {} at {:.1} {:.1} {:.1} yaw {:.2} size {:.2} food {:.2} bow {:.2}", MANNERS[b.kind].sim, b.does, b.speed, b.gait, b.at.x, b.at.y, b.at.z, b.yaw, b.size, b.food, b.bow)
    }
    pub fn many(&self) -> usize {
        self.all.iter().filter(|b| !b.dead()).count()
    }
    // the models of those who are about: read on a thread, sent to the card one a frame, let go when nobody needs them
    fn models(&mut self, gpu: &Gpu) {
        for b in &self.all {
            if let Some(m) = &mut self.models[b.kind] {
                m.used = self.clock;
            } else if self.asked.len() < 3 && !self.asked.contains_key(&b.kind) && !self.bad.contains(&b.kind) {
                let (tx, rx) = std::sync::mpsc::channel();
                let (file, gpu, ties) = (MANNERS[b.kind].file, gpu.clone(), self.ties.clone());
                std::thread::spawn(move || tx.send(read(file).and_then(|r| ties.model(&gpu, r))));
                self.asked.insert(b.kind, rx);
            }
        }
        // (a reader that stopped on a broken file sends nothing: its place is free again, and that kind is left out)
        let done = self.asked.iter().find_map(|(k, rx)| match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            r => Some((*k, r.unwrap_or(None))),
        });
        if let Some((k, r)) = done {
            self.asked.remove(&k);
            match r {
                Some(m) => self.models[k] = Some(Model { used: self.clock, ..m }),
                None => {
                    println!("animal {}: files incomplete, left out", MANNERS[k].file);
                    self.bad.insert(k);
                }
            }
        }
        if self.models.iter().flatten().count() > 18 {
            let clock = self.clock;
            if let Some(m) = self.models.iter_mut().find(|m| m.as_ref().is_some_and(|m| clock - m.used > 90.0)) {
                *m = None;
            }
        }
    }
}
impl Ties {
    fn model(&self, gpu: &Gpu, r: Read) -> Option<Model> {
        let (d, t) = (&gpu.device, self);
        let sheet = |lv: &[Vec<u8>]| {
            let x = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("beast pictures"),
                size: wgpu::Extent3d { width: 1024, height: 1024, depth_or_array_layers: 1 },
                mip_level_count: lv.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (m, data) in lv.iter().enumerate() {
                let s = 1024u32 >> m;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &x, mip_level: m as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                    wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
                );
            }
            x.create_view(&Default::default())
        };
        let (pic, nor) = (sheet(&r.far[0]), sheet(&r.far[1]));
        let (sea, shared) = (lend(&t.sea), lend(&t.shared));
        let e = |b: u32, r| wgpu::BindGroupEntry { binding: b, resource: r };
        let far = landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("beast pictures"),
            layout: &t.card.get_bind_group_layout(0),
            entries: &[&shared[..], &[e(240, t.cards.as_entire_binding()), e(241, wgpu::BindingResource::TextureView(&pic)), e(242, wgpu::BindingResource::TextureView(&nor)), e(243, wgpu::BindingResource::Sampler(&t.samp))]].concat(),
        });
        let long = r.rig.long.max(r.rig.tall);
        let reach = [6.0 * long + 4.0, 36.0 * long + 6.0, 150.0 * long + 10.0];
        let kind = Kind::make(gpu, r.files, reach, &t.pipes, &sea, &t.scene, &t.g, &shared, &[&t.suns[0], &t.suns[1]], &t.bones, &t.insts)?;
        Some(Model { kind, rig: r.rig, far, used: 0.0 })
    }
}
impl Fauna {

    // ---- who is about
    fn come(&mut self, k: usize, id: u64, herd: u64, grown: f32, male: bool, size: f32, at: Vec2) {
        let (y, wet) = floor(at.x, at.y);
        let m = &MANNERS[k];
        if self.gone.contains(&id) || (wet && !m.water) || crate::towns::out_whole(at, y, 0.8, 1.5, 0.3) != Vec2::ZERO {
            return;
        }
        let small = if male { 1.0 } else { 0.92 };
        let h = hash(id, 5);
        // (everything a place keeps has the number of the place as its herd)
        let a = world::to_abs2(at) / PATCH;
        let yard = if m.farm { hash(herd ^ k as u64, hash(wrap(a.x.floor() as i32) as u64, wrap(a.y.floor() as i32) as u64)) } else { herd };
        self.all.push(Beast {
            id, kind: k, herd, yard, size: size * small * (0.42 + 0.58 * grown.powf(0.8)), at: Vec3::new(at.x, y, at.y), yaw: unit(h) * 6.283, speed: 0.0, want: 0.0, goal: at, does: Does::Stand, until: unit(hash(h, 1)) * 5.0, look: unit(hash(h, 2)),
            food: 0.3 + 0.7 * unit(hash(h, 3)), phase: unit(hash(h, 4)), clock: unit(hash(h, 5)) * 20.0, gait: STAND, old: (STAND, 0.0), bow: 0.0, fall: 0.0, tilt: 0.0, rage: 0.0, seed: h, hunts: 0, young: grown < 0.7, late: 0.0, was: Default::default(),
        });
    }
    // a place in a patch for a herd, the same every time: dry, or at the water for those who live there
    fn spot(p: (i32, i32), herd: u64, k: usize) -> Option<Vec2> {
        let m = &MANNERS[k];
        let from = glam::DVec2::new(p.0 as f64, p.1 as f64) * PATCH;
        (0..if m.water { 40 } else { 8 }).find_map(|i| {
            let h = hash(herd, 100 + i);
            let mut at = from + glam::DVec2::new(20.0 + 216.0 * unit(h) as f64, 20.0 + 216.0 * unit(hash(h, 3)) as f64);
            // the copy of the world the player is in
            let o = world::org();
            at += ((o - at) / LONG).round() * LONG;
            let q = world::to_local2(at);
            let (_, wet) = floor(q.x, q.y);
            let shore = || (0..6).any(|a| { let w = a as f32 * 1.047; floor(q.x + w.sin() * 7.0, q.y + w.cos() * 7.0).1 != wet });
            (if m.water { shore() } else { !wet }).then_some(q)
        })
    }
    fn gather(&mut self, eye: Vec3, day: f32) {
        let me = world::to_abs2(Vec2::new(eye.x, eye.z));
        let here = ((me.x / PATCH).floor() as i32, (me.y / PATCH).floor() as i32);
        if self.here == Some(here) {
            return;
        }
        self.here = Some(here);
        let have: HashSet<u64> = self.all.iter().map(|b| b.id).collect();
        let r = (ABOUT as f64 / PATCH) as i32;
        let mut new: Vec<(usize, u64, u64, f32, bool, f32, Vec2)> = vec![];
        for j in -r..=r {
            for i in -r..=r {
                if i * i + j * j > r * r {
                    continue;
                }
                let p = (here.0 + i, here.1 + j);
                let q = (wrap(p.1) * N + wrap(p.0)) as usize;
                let near = i.abs().max(j.abs()) <= 1;
                // a herd stands together, the larger the further apart
                let round = |s: Vec2, n: usize, id: u64, long: f32| { let (a, d) = (unit(hash(id, 11)) * 6.283, (unit(hash(id, 12)) * n as f32).sqrt() * (1.0 + 1.4 * long)); s + Vec2::new(a.sin(), a.cos()) * d };
                if let Some(l) = &self.lives {
                    let mine = &l.beasts[l.first[q] as usize..l.first[q + 1] as usize];
                    for b in mine {
                        if have.contains(&b.id) {
                            continue;
                        }
                        let k = b.kind as usize;
                        let n = mine.iter().filter(|o| o.herd == b.herd).count();
                        if let Some(s) = Fauna::spot(p, b.herd ^ k as u64, k) {
                            new.push((k, b.id, b.herd, b.grown, b.male, b.size, round(s, n, b.id, 1.0)));
                        }
                    }
                    if near {
                        for (k, many) in &l.small {
                            if *k >= LAST {
                                continue;
                            }
                            // of the many that live here a few show themselves
                            let n = (many[q] as f32).sqrt() * 0.9 * unit(hash(q as u64, 400 + *k as u64 + (day / 3.0) as u64 * 64)).powi(2);
                            for c in 0..(n as usize).min(5) {
                                // (others some days later: those that were killed never come back, their kind does)
                                let id = hash(q as u64 * 64 + *k as u64, 9000 + c as u64 + (day / 3.0) as u64 * 8);
                                if let (false, Some(s)) = (have.contains(&id), Fauna::spot(p, id, *k)) {
                                    new.push((*k, id, id, 1.0, c % 2 == 0, 1.0, s));
                                }
                            }
                        }
                    }
                    continue;
                }
                // nothing is written down: by climate
                let mid = world::to_local2(glam::DVec2::new(p.0 as f64 + 0.5, p.1 as f64 + 0.5) * PATCH);
                let (t, _, rain) = crate::wild::air(mid.x, mid.y);
                let h = land(mid.x, mid.y).0;
                for (k, m) in MANNERS[..LAST].iter().enumerate() {
                    if m.many <= 0.0 || (k >= SMALL && !near) || t < m.warm[0] || t > m.warm[1] || rain < m.rain[0] || rain > m.rain[1] || h < m.high[0] || h > m.high[1] {
                        continue;
                    }
                    let mean = (m.herd[0] + m.herd[1]) as f32 * 0.5;
                    let c = hash(q as u64, 7000 + k as u64);
                    if unit(c) > m.many * 0.0655 / mean {
                        continue;
                    }
                    let n = m.herd[0] + (unit(hash(c, 1)) * (m.herd[1] - m.herd[0] + 1) as f32) as u32;
                    let Some(s) = Fauna::spot(p, c, k) else { continue };
                    for i in 0..n {
                        let id = hash(c, 50 + i as u64);
                        if !have.contains(&id) {
                            new.push((k, id, c, if unit(hash(id, 1)) < 0.2 { 0.4 } else { 1.0 }, unit(hash(id, 2)) < 0.5, 0.94 + 0.12 * unit(hash(id, 3)), round(s, n as usize, id, 1.0)));
                        }
                    }
                }
            }
        }
        // farm animals and hens stand round a farm: near the houses of the patch
        for (k, id, herd, grown, male, size, at) in new {
            let at = if MANNERS[k].farm { Fauna::by_houses(at, herd ^ id) } else { at };
            self.come(k, id, herd, grown, male, size, at);
        }
    }
    fn by_houses(at: Vec2, seed: u64) -> Vec2 {
        let l = crate::towns::near(world::to_abs2(at), 90.0);
        let Some(s) = l.iter().filter(|s| !s.deck).nth((seed % 3) as usize).or(l.first()) else { return at };
        let (a, d) = (unit(hash(seed, 1)) * 6.283, s.half.length() + 4.0 + 16.0 * unit(hash(seed, 2)));
        world::to_local2(s.at) + Vec2::new(a.sin(), a.cos()) * d
    }

    // ---- what they do
    // eye: the player's place; people: everybody, the player first; low: the player sneaks
    pub fn step(&mut self, r: &Renderer, eye: Vec3, people: &[Vec3], day: f32, dt: f32) {
        if !self.on || dt <= 0.0 {
            return;
        }
        self.clock += dt;
        self.gather(eye, day);
        let away = ABOUT + 260.0;
        // (along the ground: height does not count, or those below somebody who climbs would be gone on the way back down on the same spot)
        self.all.retain(|b| { let d = Vec2::new(b.at.x - eye.x, b.at.z - eye.z).length(); d < away && (b.kind < SMALL || d < 420.0) });
        self.models(&r.gpu);
        let me = Vec2::new(eye.x, eye.z);
        if self.trunks_at.distance(me) > 9.0 && self.turn % 20 == 0 {
            self.trunks_at = me;
            self.trunks_asked = Some(r.ask_trunks(me, 46.0));
        }
        if let Some(a) = self.trunks_asked.take_if(|a| a.ready(&r.gpu)) {
            self.trunks = r.read_trunks(&a.take().unwrap_or_default(), me, 60.0).iter().map(|t| (Vec2::new(t.0.x, t.0.z), t.1)).collect();
        }
        self.turn += 1;
        let player = people.first().copied().unwrap_or(Vec3::splat(1.0e6));
        let pace = (player - self.was).length() / dt;
        self.was = player;
        let loud = if pace > 40.0 { 1.0 } else { (0.55 + pace * 0.17).clamp(0.5, 1.6) };
        for i in 0..self.all.len() {
            let d = self.all[i].at.distance(eye);
            let every = if d < 120.0 { 1 } else if d < 350.0 { 4 } else { 12 };
            self.all[i].late += dt;
            if (self.turn + i) % every == 0 {
                let t = std::mem::take(&mut self.all[i].late).min(0.5);
                self.one(i, people, loud, t);
            }
        }
    }
    fn find(&self, id: u64) -> Option<usize> {
        self.all.iter().position(|b| b.id == id)
    }
    // whether somebody `r` wide can stand there; from: the height it comes from
    fn free(&self, p: Vec2, from: f32, r: f32, tall: f32, swims: bool, step: f32) -> bool {
        let (y, wet) = floor(p.x, p.y);
        if wet && !swims && y - land(p.x, p.y).0 > 0.35 * tall {
            return false;
        }
        (y - from).abs() < step * 1.1 + 0.25 && crate::towns::out_whole(p, y, r, tall, 0.35) == Vec2::ZERO && !self.trunks.iter().any(|t| t.0.distance_squared(p) < (t.1 + r).powi(2))
    }
    fn one(&mut self, i: usize, people: &[Vec3], loud: f32, dt: f32) {
        let k = self.all[i].kind;
        let m = &MANNERS[k];
        let (long, tall, walk) = self.models[k].as_ref().map_or((1.0, 1.0, 1.0), |m| (m.rig.long, m.rig.tall, m.rig.walk));
        let at = self.all[i].at;
        {
            let b = &mut self.all[i];
            b.clock += dt;
            b.until -= dt;
            b.look -= dt;
            b.rage = (b.rage - dt).max(0.0);
            b.food = (b.food - dt / 900.0).max(0.0);
            if b.dead() {
                b.fall = (b.fall + dt * 2.2).min(1.0);
                b.speed = 0.0;
                b.gait = STAND;
                b.bow = 0.0;
                return;
            }
        }
        // ---- looks round
        if self.all[i].look < 0.0 {
            self.all[i].look = 0.2 + 0.25 * self.all[i].dice();
            let mut fear: Option<(Vec3, f32)> = None;
            if m.shy > 0.0 {
                for (n, p) in people.iter().enumerate() {
                    let d = p.distance(at);
                    // farm animals and town dwellers are used to those who live there
                    let near = m.shy * if n == 0 { loud } else if m.farm { 0.3 } else { 0.8 };
                    if d < near && fear.is_none_or(|f| d < f.1) {
                        fear = Some((*p, d));
                    }
                }
                let mine = self.all[i].id;
                for o in &self.all {
                    let hm = &MANNERS[o.kind];
                    if hm.hunts.contains(&m.sim) && !o.dead() {
                        let d = o.at.distance(at);
                        // who stalks may be noticed late, or at once: that is settled anew for every hunt
                        let near = match o.does {
                            Does::Chase(_) => 45.0,
                            Does::Stalk(_) => (if hm.creeps() { 2.0 } else { 6.0 }) + 13.0 * unit(hash(mine ^ o.id, o.hunts as u64)),
                            _ => 26.0,
                        };
                        if d < near && fear.is_none_or(|f| d < f.1) {
                            fear = Some((o.at, d));
                        }
                    }
                }
            } else if m.shy < 0.0 && people.first().is_some_and(|p| p.distance(at) < 2.6 * -m.shy) {
                let (p, b) = (people[0], &mut self.all[i]);
                let d = p.distance(at);
                if b.rage <= 0.0 && !matches!(b.does, Does::Charge) {
                    if d < -m.shy && b.does == Does::Warn {
                        (b.does, b.until) = (Does::Charge, 5.0);
                    } else if b.does != Does::Warn {
                        (b.does, b.until) = (Does::Warn, 3.5);
                    }
                    b.goal = Vec2::new(p.x, p.z);
                }
            }
            if let Some((p, d)) = fear {
                let (herd, me) = (self.all[i].herd, self.all[i].xz());
                let run = self.all[i].does == Does::Flee;
                self.flee(i, p, d);
                // one runs, all run
                if !run {
                    for o in 0..self.all.len() {
                        if o != i && self.all[o].herd == herd && self.all[o].xz().distance(me) < 45.0 && !matches!(self.all[o].does, Does::Flee | Does::Dead) {
                            self.flee(o, p, d + 6.0);
                        }
                    }
                }
            }
        }
        // ---- goes on with it, or thinks of something else
        let mut b = std::mem::replace(&mut self.all[i].does, Does::Stand);
        let (me, food) = (self.all[i].xz(), self.all[i].food);
        let mut want = 0.0f32;
        let mut bow = 0.0f32;
        match b {
            Does::Flee => {
                want = m.run * self.all[i].fit();
                if self.all[i].until < 0.0 {
                    (b, self.all[i].until) = (Does::Stand, 2.0 + 3.0 * unit(self.all[i].seed));
                }
            }
            Does::Stalk(id) | Does::Chase(id) => match self.find(id).filter(|o| !self.all[*o].dead()) {
                Some(o) if self.all[i].until > 0.0 => {
                    let (q, away) = (self.all[o].xz(), self.all[o].at.distance(at));
                    // a little ahead of it
                    self.all[i].goal = q + self.all[o].ahead() * self.all[o].speed * (away / m.run.max(1.0)).min(1.2) * 0.6;
                    let run = matches!(b, Does::Chase(_));
                    // (a hare is a little faster than a fox on the straight, a gazelle much faster than a lion: only the last leaps get them)
                    let leaps = m.sim == "fox" || m.sim == "lion" && MANNERS[self.all[o].kind].run > m.run;
                    let leap = if leaps && away < 7.0 { 1.25 } else { 1.0 };
                    want = if run { m.run * self.all[i].fit().max(0.94) * leap } else if away > 42.0 { walk * 2.7 } else { walk * 1.25 };
                    if !run && away > 12.0 {
                        // from both sides
                        let side = Vec2::new(-(q - me).y, (q - me).x).normalize_or(Vec2::X);
                        let b = &mut self.all[i];
                        b.goal += side * (unit(hash(b.id, 9)) - 0.5) * away.min(60.0) * 0.8;
                    }
                    if !run && (away < if m.sim == "fox" { 3.5 } else if m.creeps() { 7.0 } else { 17.0 } || self.all[o].does == Does::Flee) {
                        // cats give up soon, dogs do not
                        let u = unit(hash(self.all[i].seed, 8 + self.all[i].hunts as u64));
                        (b, self.all[i].until) = (Does::Chase(id), if m.creeps() { 4.0 + 4.0 * u } else { 11.0 + 13.0 * u });
                        // (a fox jumps out of the grass: the hare runs when it notices)
                        if m.sim != "fox" {
                            self.flee(o, at, away);
                        }
                    }
                    if away < 0.55 * long + 0.7 {
                        self.kill(o);
                        let (yard, spot) = (self.all[i].yard, self.all[o].xz());
                        for h in &mut self.all {
                            if h.yard == yard && h.xz().distance(spot) < 90.0 && !h.dead() {
                                (h.does, h.until, h.goal) = (Does::Feed, 45.0 + 40.0 * unit(h.seed), spot);
                            }
                        }
                        b = Does::Feed;
                    }
                }
                _ => {
                    // it got away: out of breath
                    (b, self.all[i].until) = (Does::Stand, 18.0 + 25.0 * unit(hash(self.all[i].seed, 40 + self.all[i].hunts as u64)));
                    self.all[i].food = food.max(0.25);
                }
            },
            Does::Feed => {
                if me.distance(self.all[i].goal) > 0.5 * long + 0.5 {
                    want = walk * 1.5;
                } else {
                    bow = 1.0;
                    self.all[i].food = (food + dt / 30.0).min(1.0);
                }
                if self.all[i].until < 0.0 {
                    (b, self.all[i].until) = (Does::Stand, 8.0);
                }
            }
            Does::Warn => {
                if let Some(p) = people.first() {
                    self.all[i].goal = Vec2::new(p.x, p.z);
                    if p.distance(at) > 3.0 * -m.shy || self.all[i].until < 0.0 {
                        b = Does::Stand;
                        self.all[i].rage = 4.0;
                    }
                }
            }
            Does::Charge => {
                want = m.run;
                if let Some(p) = people.first() {
                    let to = Vec2::new(p.x, p.z);
                    self.all[i].goal = to;
                    // (only somebody level with it: not who stands on a floor or a rock above, or is far below; and not through a wall)
                    let open = || (1..=4).all(|n| crate::towns::out_whole(me.lerp(to, n as f32 / 4.0), at.y, 0.05, tall, 0.35) == Vec2::ZERO);
                    if to.distance(me) < 0.5 * long + 0.55 && (-1.0..tall + 1.2).contains(&(p.y - at.y)) && open() {
                        let v = self.all[i].ahead();
                        let kg = tall * tall * long * 60.0;
                        self.hits.push((Vec3::new(v.x, 0.25, v.y).normalize(), (kg * 4.0).clamp(300.0, 900.0)));
                        self.all[i].rage = 25.0;
                        b = Does::Flee; // on, past them
                        self.all[i].goal = me + v * 40.0;
                        self.all[i].until = 3.5;
                    }
                }
                if self.all[i].until < 0.0 {
                    b = Does::Stand;
                    self.all[i].rage = 12.0;
                }
            }
            Does::Go => {
                want = walk;
                if me.distance(self.all[i].goal) < 0.6 * long + 0.4 || self.all[i].until < 0.0 {
                    (b, self.all[i].until) = (Does::Stand, 0.0);
                }
            }
            Does::Eat => {
                bow = 1.0;
                self.all[i].food = (food + dt / 60.0).min(1.0);
            }
            _ => {}
        }
        if matches!(b, Does::Stand | Does::Eat) && self.all[i].until < 0.0 {
            b = self.think(i, long);
        }
        self.all[i].does = b;
        // ---- moves
        let r = (0.18 * long).clamp(0.05, 1.0);
        let swims = m.water;
        let mut to = self.all[i].goal - me;
        if b == Does::Flee && to.length() < 6.0 {
            to = self.all[i].ahead() * 20.0;
        }
        let turn_only = b == Does::Warn;
        if want > 0.0 || turn_only {
            let straight = to.x.atan2(to.y);
            let ahead = (0.6 * long + self.all[i].speed * 0.45).clamp(0.4, 7.0);
            let mut go = None;
            for a in [0.0f32, 0.4, -0.4, 0.8, -0.8, 1.3, -1.3, 1.9, -1.9, 2.6, -2.6] {
                let a = if self.all[i].id & 1 == 1 { -a } else { a };
                let v = Vec2::new((straight + a).sin(), (straight + a).cos());
                if turn_only || (self.free(me + v * ahead, at.y, r, tall, swims, ahead) && self.free(me + v * ahead * 0.45, at.y, r, tall, swims, ahead)) {
                    go = Some(straight + a);
                    break;
                }
            }
            let Some(go) = go else {
                // shut in: another way in a moment
                self.all[i].goal = me - to.normalize_or(Vec2::X) * 8.0;
                self.all[i].want = 0.0;
                self.drift(i, 0.0, bow, tall, long, dt);
                return;
            };
            let b = &mut self.all[i];
            let quick = if want > walk * 2.0 { 4.4 } else { 2.2 } / (0.6 + 0.4 * long).max(0.5);
            let d = super::turn_to(b.yaw, go);
            b.yaw += d.clamp(-quick * dt, quick * dt);
            // slower in a sharp turn
            want *= (1.0 - (d.abs() - 0.5).max(0.0) * 0.7).clamp(0.12, 1.0);
        }
        self.drift(i, if turn_only { 0.0 } else { want }, bow, tall, long, dt);
    }
    // speed, place, height and slope
    fn drift(&mut self, i: usize, want: f32, bow: f32, tall: f32, long: f32, dt: f32) {
        let k = self.all[i].kind;
        let m = &MANNERS[k];
        let (walk, stride) = self.models[k].as_ref().map_or((1.0, 1.0), |m| (m.rig.walk, m.rig.stride));
        let r = (0.18 * long).clamp(0.05, 1.0);
        let b = &mut self.all[i];
        let quick = if want > b.speed { 0.9 + m.run * 0.55 } else { 2.0 + m.run * 0.7 };
        b.want = want;
        b.speed += (want - b.speed).clamp(-quick * dt, quick * dt);
        b.bow += (bow * (b.speed < 0.15) as u32 as f32 - b.bow).clamp(-1.4 * dt, 0.9 * dt);
        let v = b.ahead() * b.speed;
        let mut p = b.xz() + v * dt;
        p += crate::towns::out_whole(p, b.at.y, r, tall, 0.35);
        for t in &self.trunks {
            let d = p - t.0;
            let l = d.length();
            if l < t.1 + r && l > 1e-4 {
                p = t.0 + d * ((t.1 + r) / l);
            }
        }
        let (ground, _) = land(p.x, p.y);
        let (top, wet) = floor(p.x, p.y);
        let deep = if wet { top - ground } else { 0.0 };
        let y = if deep > 0.55 * tall { top - 0.55 * tall } else { ground };
        let b = &mut self.all[i];
        b.at = Vec3::new(p.x, y, p.y);
        let f = b.ahead() * long * 0.32;
        let slope = if deep > 0.55 * tall { 0.0 } else { (land(p.x - f.x, p.y - f.y).0 - land(p.x + f.x, p.y + f.y).0).atan2(long * 0.64) };
        b.tilt += (slope.clamp(-0.75, 0.75) - b.tilt) * (dt * 9.0).min(1.0);
        // ---- which gait, and how far on in it
        let s = b.speed / (walk * b.size.sqrt());
        let gait = match m.way {
            _ if s < 0.10 => STAND,
            Way::Crawl => WALK,
            Way::Hop => if s < 1.5 { WALK } else { HOP },
            Way::Four => if s < 1.75 { WALK } else if s < 3.4 { TROT } else { GALLOP },
        };
        if gait != b.gait {
            b.old = (b.gait, 1.0);
            b.gait = gait;
        }
        b.old.1 = (b.old.1 - dt * 4.0).max(0.0);
        let most = if gait == WALK { 3.6 } else { 3.4 - 0.8 * tall.min(1.8) };
        b.phase = (b.phase + (b.speed / (stride * b.size * STEPS[gait.max(WALK)].2)).min(most) * dt).rem_euclid(1.0);
    }
    fn flee(&mut self, i: usize, from: Vec3, near: f32) {
        let b = &mut self.all[i];
        if b.dead() || (b.does == Does::Charge) {
            return;
        }
        let d = (b.xz() - Vec2::new(from.x, from.z)).normalize_or(b.ahead());
        let a = (unit(hash(b.herd, b.clock as u64 / 6)) - 0.5) * 1.3;
        let v = Vec2::from_angle(a).rotate(d);
        let shy = MANNERS[b.kind].shy.abs().max(3.0);
        b.goal = b.xz() + v * (shy * 2.2 + 12.0);
        b.does = Does::Flee;
        b.until = b.until.max(((shy * 2.4 - near).max(4.0) / MANNERS[b.kind].run.max(0.5)).clamp(1.5, 9.0));
        if b.until > 12.0 {
            b.until = 6.0;
        }
    }
    pub fn kill(&mut self, i: usize) {
        let b = &mut self.all[i];
        (b.does, b.speed) = (Does::Dead, 0.0);
        self.gone.insert(b.id);
    }
    fn think(&mut self, i: usize, long: f32) -> Does {
        let k = self.all[i].kind;
        let m = &MANNERS[k];
        let me = self.all[i].xz();
        // hungry hunters look for somebody
        if !m.hunts.is_empty() && self.all[i].food < 0.45 {
            // the one that is near, and does not run well: young, old or ill
            let prey = self.all.iter().filter(|o| !o.dead() && m.hunts.contains(&MANNERS[o.kind].sim)).map(|o| (o.xz().distance(me), o.id, o.fit())).filter(|o| o.0 < 140.0).min_by(|a, b| (a.0 + a.2 * 200.0).total_cmp(&(b.0 + b.2 * 200.0)));
            if let Some((_, id, _)) = prey {
                let yard = self.all[i].yard;
                self.all[i].hunts += 1;
                for o in &mut self.all {
                    if o.yard == yard && o.xz().distance(me) < 60.0 && matches!(o.does, Does::Stand | Does::Go | Does::Eat) {
                        (o.does, o.until) = (Does::Stalk(id), 50.0);
                    }
                }
                self.all[i].until = 50.0;
                return Does::Stalk(id);
            }
        }
        let clock = self.clock;
        let herd = self.all[i].yard;
        let u = self.all[i].dice();
        let reach = if k >= SMALL { 14.0 } else if m.farm { 16.0 } else { 70.0 };
        let turn = unit(hash(herd, clock as u64));
        let g = self.herds.entry(herd).or_insert((me, clock + 25.0));
        if clock > g.1 || g.0.distance(me) > 4.0 * reach {
            // the herd moves on
            let a = turn * 6.283;
            let p = me + Vec2::new(a.sin(), a.cos()) * reach * (0.4 + 0.6 * unit(hash(herd, clock as u64 + 1)));
            let dry = !floor(p.x, p.y).1 || m.water;
            *g = (if dry { p } else { me }, clock + 30.0 + 60.0 * turn);
        }
        let mid = g.0;
        let b = &mut self.all[i];
        let spread = 2.0 + 2.2 * long + if m.herd[1] > 6 { 5.0 } else { 0.0 };
        let eats = !matches!(m.eats, Eats::Meat | Eats::Fish);
        if me.distance(mid) > spread * 1.6 || u < 0.3 {
            let (a, d) = (b.dice() * 6.283, b.dice().sqrt() * spread);
            b.goal = mid + Vec2::new(a.sin(), a.cos()) * d;
            b.until = 25.0;
            Does::Go
        } else if eats && u < 0.8 {
            b.until = 5.0 + 14.0 * b.dice();
            Does::Eat
        } else {
            b.until = 2.0 + 7.0 * b.dice();
            Does::Stand
        }
    }
    pub fn recentre(&mut self, by: Vec3) {
        let b2 = Vec2::new(by.x, by.z);
        for b in &mut self.all {
            b.at += by;
            b.goal += b2;
            b.was.iter_mut().for_each(|w| w.1 += by);
        }
        self.trunks.iter_mut().for_each(|t| t.0 += b2);
        self.trunks_at += b2;
        self.herds.values_mut().for_each(|h| h.0 += b2);
        self.was += by;
    }
    // everybody is somewhere else: after a journey
    pub fn forget(&mut self) {
        self.all.clear();
        self.herds.clear();
        self.here = None;
    }

    // ---- drawn
    pub fn prepare(&mut self, q: &wgpu::Queue, cam: &Cam, from: Vec3) {
        self.lists.clear();
        self.fars.clear();
        self.low = false;
        if !self.on {
            return;
        }
        let mut seen: Vec<(usize, usize, usize)> = vec![];
        let mut far: Vec<(usize, usize)> = vec![];
        for (i, b) in self.all.iter().enumerate() {
            let Some(m) = &self.models[b.kind] else { continue };
            let v = b.at + Vec3::Y * 0.5 * m.rig.tall - cam.pos;
            let d = v.length();
            if d > 14.0 && v.dot(cam.fwd) < d * 0.25 {
                continue;
            }
            match m.kind.meshes.iter().position(|x| d < x.3 * b.size) {
                Some(l) => seen.push((b.kind, l, i)),
                // (the pictures know no way of lying: a dead one keeps its smallest mesh)
                None if d < 420.0 * m.rig.tall.max(0.3) + 300.0 => if b.dead() { seen.push((b.kind, m.kind.meshes.len() - 1, i)) } else { far.push((b.kind, i)) },
                None => {}
            }
        }
        // the nearest ones, if there are more than fit
        if seen.len() > MOST {
            // (dead ones first: the pictures cannot lie down)
            seen.sort_by(|a, b| {
                let (a, b) = (&self.all[a.2], &self.all[b.2]);
                b.dead().cmp(&a.dead()).then_with(|| a.at.distance_squared(cam.pos).total_cmp(&b.at.distance_squared(cam.pos)))
            });
            // the rest are drawn as pictures, not left out
            far.extend(seen.split_off(MOST).into_iter().map(|s| (s.0, s.2)));
        }
        seen.sort();
        far.sort();
        far.truncate(MOST_FAR);
        let mut bones = vec![[0.0f32; 8]; seen.len() * HOLD];
        let mut before = bones.clone();
        let mut insts = vec![[0.0f32; 16]; seen.len()];
        for (n, (kind, _, i)) in seen.iter().enumerate() {
            let m = self.models[*kind].as_ref().unwrap();
            let (rig, mv) = (&m.rig, &m.kind.moves);
            let b = &mut self.all[*i];
            self.low |= b.at.distance(cam.pos) < 70.0;
            let (mut qs, mut body, mut lean, mut lift) = rig.step(mv, b.gait, b.phase, b.clock);
            if b.old.1 > 0.0 {
                let (q0, b0, l0, u0) = rig.step(mv, b.old.0, b.phase, b.clock);
                let w = { let u = b.old.1; u * u * (3.0 - 2.0 * u) };
                for (a, o) in qs.iter_mut().zip(&q0) {
                    *a = a.lerp(*o, w);
                }
                (body, lean, lift) = (body.lerp(b0, w), lean + (l0 - lean) * w, lift + (u0 - lift) * w);
            }
            if let (Some(h), true) = (rig.head, b.bow > 0.0) {
                let w = b.bow * b.bow * (3.0 - 2.0 * b.bow);
                // it plucks: the head goes a little up and down
                Rig::bow(&mut qs, &rig.neck, h, rig.eat * w * (1.0 - 0.05 * (0.5 + 0.5 * (b.clock * 2.3).sin())));
            }
            let mut turn = Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.tilt + lean);
            let mut root = b.at + Vec3::Y * lift * b.size;
            if b.fall > 0.0 {
                let f = b.fall * b.fall * (3.0 - 2.0 * b.fall);
                let side = if b.id & 1 == 0 { 1.0 } else { -1.0 };
                turn = Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.tilt) * Quat::from_rotation_z(1.5 * f * side);
                root = b.at + Vec3::Y * (rig.wide * 0.8 * f * b.size);
            }
            let (rot, ps) = chain(mv, &qs, turn, root - from, body, b.size);
            let nb = ps.len().min(HOLD);
            for j in 0..nb {
                let t = ps[j] - rot[j] * mv.rest[j] * b.size;
                bones[n * HOLD + j] = [rot[j].x, rot[j].y, rot[j].z, rot[j].w, t.x, t.y, t.z, 0.0];
            }
            let mine = n * HOLD..n * HOLD + nb;
            let now = bones[mine.clone()].to_vec();
            let was = &mut b.was[crate::view::place()];
            let step = was.1 - from;
            let same = was.0.len() == now.len() && (0..3).all(|k| (was.0[0][4 + k] + step[k] - now[0][4 + k]).abs() < 2.0);
            if same {
                for (o, w) in before[mine].iter_mut().zip(&was.0) {
                    *o = [w[0], w[1], w[2], w[3], w[4] + step.x, w[5] + step.y, w[6] + step.z, 0.0];
                }
            } else {
                before[mine].copy_from_slice(&now);
            }
            *was = (now, from);
            let o = world::org().as_vec2();
            insts[n] = std::array::from_fn(|i| if i < 8 { [(n * HOLD) as f32, b.size, 0.0, b.at.y, b.at.x + o.x, b.at.y, b.at.z + o.y, 0.0][i] } else { 0.0 });
        }
        if !seen.is_empty() {
            q.write_buffer(&self.ties.bones, 0, bytemuck::cast_slice(&bones));
            q.write_buffer(&self.ties.bones, (MOST * HOLD * 32) as u64, bytemuck::cast_slice(&before));
            q.write_buffer(&self.ties.insts, 0, bytemuck::cast_slice(&insts));
        }
        let mut i = 0;
        while i < seen.len() {
            let mut j = i;
            while j < seen.len() && (seen[j].0, seen[j].1) == (seen[i].0, seen[i].1) {
                j += 1;
            }
            self.lists.push((seen[i].0, seen[i].1, i as u32..j as u32));
            i = j;
        }
        // ---- pictures: from which of five sides and three heights, mirrored for the other side
        let cards: Vec<[f32; 12]> = far
            .iter()
            .map(|(kind, i)| {
                let (b, r) = (&self.all[*i], &self.models[*kind].as_ref().unwrap().rig);
                let mid = b.at + Vec3::Y * r.card.0 * b.size;
                let v = Quat::from_rotation_y(-b.yaw) * (cam.pos - mid).normalize_or(Vec3::Z);
                let side = v.x.atan2(v.z);
                let col = (side.abs() / 0.785398).round().min(4.0) + 5.0 * if v.y > 0.45 { 2.0 } else if v.y < -0.45 { 0.0 } else { 1.0 };
                let row = if b.gait == STAND { 8.0 } else { (b.phase * 8.0).floor().min(7.0) };
                let p = mid - from;
                [p.x, p.y, p.z, r.card.1 * b.size, b.yaw.sin(), b.yaw.cos(), b.at.y, row, col, if side < 0.0 { -1.0 } else { 1.0 }, 0.0, 0.0]
            })
            .collect();
        if !cards.is_empty() {
            q.write_buffer(&self.ties.cards, 0, bytemuck::cast_slice(&cards));
        }
        let mut i = 0;
        while i < far.len() {
            let mut j = i;
            while j < far.len() && far[j].0 == far[i].0 {
                j += 1;
            }
            self.fars.push((far[i].0, i as u32..j as u32));
            i = j;
        }
    }
    fn show(&self, p: &mut wgpu::RenderPass, which: usize) {
        for (k, l, r) in &self.lists {
            let Some(k) = &self.models[*k] else { continue };
            let m = &k.kind.meshes[if which == 1 || which == 2 { (*l).max(1) } else { *l }];
            p.set_bind_group(0, &k.kind.bind[which], &[]);
            p.set_vertex_buffer(0, m.0.slice(..));
            p.set_index_buffer(m.1.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..m.2, 0, r.clone());
        }
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        if !self.lists.is_empty() {
            p.set_pipeline(&self.ties.pipes.draw);
            self.show(p, 0);
        }
        if !self.fars.is_empty() {
            p.set_pipeline(&self.ties.card);
            for (k, r) in &self.fars {
                if let Some(k) = &self.models[*k] {
                    p.set_bind_group(0, &k.far, &[]);
                    p.draw(0..4, r.clone());
                }
            }
        }
    }
    pub fn trail(&self, p: &mut wgpu::RenderPass) {
        if !self.lists.is_empty() {
            p.set_pipeline(&self.ties.pipes.trail);
            self.show(p, 3);
        }
    }
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        if self.lists.is_empty() {
            return;
        }
        q.write_buffer(&self.ties.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("beast shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.ties.pipes.shade);
        self.show(&mut p, k + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Loads a world without a graphics card. Hungry hunters are put near their prey: how do the hunts end? Then who lives where, and what it costs.
    //   WORLD=worlds/<seed> cargo test --release beasts_live -- --nocapture
    #[test]
    fn beasts_live() {
        needs!(Assets, Library);
        crate::dry_run::ON.store(true, std::sync::atomic::Ordering::Relaxed);
        let gpu = crate::init_gpu();
        gpu.device.on_uncaptured_error(std::sync::Arc::new(|_| {}));
        let dir = std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into());
        landmap::choose(dir.clone());
        let r = crate::build_with(gpu.clone(), Some(crate::Early::new(&gpu)), 640, 360, &crate::trees_here(), crate::Params::default(), false, None);
        let mut birds = r.birds.borrow_mut().take().expect("birds and animals");
        let f = &mut birds.fauna;
        assert!(f.lives.is_some(), "no animals.bin");
        // ---- hunts, on open level ground
        let place = |n: u64| (0..4000u64).map(|i| hash(77 + n, i)).map(|h| Vec2::new(unit(h) - 0.5, unit(hash(h, 1)) - 0.5) * 3000.0).find(|p| (0..24).all(|a| { let a = a as f32 * 0.2618; let l = land(p.x + a.sin() * 70.0, p.y + a.cos() * 70.0); let m = land(p.x, p.y).0; !floor(p.x + a.sin() * 70.0, p.y + a.cos() * 70.0).1 && m > 1.0 && (l.0 - m).abs() < 14.0 })).expect("some level land");
        let of = |s: &str| MANNERS.iter().position(|m| m.sim == s).unwrap_or_else(|| panic!("{s}"));
        for (hunter, many, prey, n) in [("wolf", 5, "red deer", 9), ("lynx", 1, "roe deer", 4), ("lion", 4, "zebra", 10), ("lion", 4, "gazelle", 14), ("wolf", 5, "sheep", 12), ("fox", 1, "hare", 3)] {
            let (h, p) = (of(hunter), of(prey));
            let (mut won, mut dead, mut times, mut nearest) = (0, 0, vec![], vec![]);
            const TRIES: u64 = 12;
            for t in 0..TRIES {
                let at = place(t);
                f.forget();
                f.gone.clear();
                f.turn += 1;
                f.put(p, n, at);
                f.turn += 1;
                f.put(h, many, at + Vec2::from_angle(t as f32) * 75.0);
                f.all.iter_mut().filter(|b| b.kind == h).for_each(|b| b.food = 0.1);
                for _ in 0..600 {
                    f.models(&gpu);
                    if f.models[h].is_some() && f.models[p].is_some() { break }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                let eye = Vec3::new(at.x + 400.0, 0.0, at.y);
                let (mut end, mut near) = (None, f32::MAX);
                for s in 0..60 * 150 {
                    // (all of them at every step, as if somebody were near)
                    f.clock += 1.0 / 60.0;
                    f.turn += 1;
                    for i in 0..f.all.len() {
                        f.one(i, &[eye], 1.0, 1.0 / 60.0);
                    }
                    for a in f.all.iter().filter(|b| b.kind == h) {
                        near = f.all.iter().filter(|b| b.kind == p).map(|b| b.at.distance(a.at)).fold(near, f32::min);
                    }
                    if end.is_none() && f.all.iter().any(|b| b.dead()) {
                        end = Some(s as f32 / 60.0);
                    }
                }
                won += end.is_some() as u32;
                dead += f.all.iter().filter(|b| b.dead()).count();
                times.extend(end);
                nearest.push(near);
            }
            println!("RESULT {many} {hunter} and {n} {prey}: {won} of {TRIES} hunts end with a kill, {dead} dead in all; after {:.0?} s; nearest {:.1?} m", times, nearest);
        }
        // ---- who lives where, and what a step costs
        for n in 0..8u64 {
            let at = place(100 + n);
            f.forget();
            f.gone.clear();
            let eye = Vec3::new(at.x, land(at.x, at.y).0, at.y);
            let t = std::time::Instant::now();
            r.near_trunks(at, 46.0);
            println!("  trunks {:.1} ms", t.elapsed().as_secs_f32() * 1000.0);
            let mut most = 0.0f32;
            let mut sum = 0.0;
            for s in 0..240 {
                let t = std::time::Instant::now();
                f.step(&r, eye, &[eye], 160.0, 1.0 / 60.0);
                let ms = t.elapsed().as_secs_f32() * 1000.0;
                if s > 0 { most = most.max(ms); sum += ms }
            }
            let mut who = std::collections::BTreeMap::<&str, u32>::new();
            f.all.iter().for_each(|b| *who.entry(MANNERS[b.kind].sim).or_default() += 1);
            println!("RESULT at {:.0?}: {} animals, {:.2} ms a step, at most {most:.1}: {who:?}", world::to_abs2(at), f.all.len(), sum / 239.0);
        }
    }
}
