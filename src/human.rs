// A person: one mesh whose shape comes from morph targets, parts that can be swapped between people, a skeleton, and soft tissue.
// Data: assets/humans/body.bin, made from Humanoit's people by tools/humanoit/bake.mjs. Everything here works on the cage (13,575 body points); the
// GPU refines it (refine.wgsl).
use crate::creator::groom;
use glam::{Mat3, Quat, Vec3};
use std::collections::HashMap;
#[path = "mobility.rs"]
pub mod mobility;
#[path = "motion.rs"]
pub mod motion;
#[path = "limbs.rs"]
pub mod limbs;
#[path = "touch.rs"]
pub mod touch;

pub const PARTS: [&str; 6] = ["head", "torso", "arms", "hands", "legs", "feet"];
// name, smallest, largest, start
pub const MACROS: [(&str, f32, f32, f32); 11] = [
    ("sex", 0.0, 1.0, 0.0), // 0 female, 1 male
    ("age", 25.0, 85.0, 27.0),
    ("muscle", 0.0, 1.3, 0.5),
    ("weight", 0.0, 1.7, 0.5), // past 1 the step from average to heavy simply goes on
    ("height", 0.0, 1.0, 0.5),
    ("proportions", 0.0, 1.0, 0.65),
    ("african", 0.0, 1.0, 0.0),
    ("asian", 0.0, 1.0, 0.0),
    ("caucasian", 0.0, 1.0, 1.0),
    ("chest size", 0.0, 1.0, 0.5),
    ("chest firmness", 0.0, 1.0, 0.6),
];
pub const SOFT: [&str; 6] = ["stomach", "glutes", "chest", "thighs", "upper arms", "calves"];

pub struct Slider {
    pub group: String,
    pub name: String,
    pub neg: Vec<usize>,
    pub pos: Vec<usize>,
    pub unit: String,       // what it is measured in, and its smallest, middle and largest value in that
    pub ends: [f32; 3],
}
impl Slider {
    // its name in a saved person
    pub fn key(&self) -> String {
        format!("{}/{}", self.group, self.name).replace(' ', "_")
    }
    // -1..1 as the slider's own number
    pub fn says(&self, v: f32) -> f32 {
        let [lo, mid, hi] = self.ends;
        mid + if v < 0.0 { v * (mid - lo) } else { v * (hi - mid) }
    }
}
// what part of the body a group of sliders is about (PARTS); none: all of it
pub fn belongs(group: &str) -> Option<usize> {
    let first = group.split(" · ").next().unwrap_or(group);
    Some(match first {
        "Face" | "Teeth" | "expression" | "scan_face" => 0,
        "Upper Torso" | "Lower Torso" | "Neck" | "Chest shape" | "Glutes" | "Back & shoulders" | "Torso" => 1,
        "Arms" | "Arm" => 2,
        "Hands" => 3,
        "Legs" | "Leg" => 4,
        "Feet" => 5,
        _ => return None,
    })
}
// a face of the cage has four corners, or three: then the last is there twice
pub fn around(f: &[u32; 4]) -> &[u32] {
    if f[3] == f[2] { &f[..3] } else { f }
}
pub struct Bone {
    pub name: String,
    pub parent: usize, // usize::MAX at the root
    pub part: usize,
    verts: Vec<usize>,
}
pub struct Fit {
    pub kind: String,
    pub name: String,
    pub tex: String,
    pub v0: usize,
    pub nv: usize,
    pub i0: usize,
    pub ni: usize,
    scale: [(usize, usize, f32); 3],
}
pub struct Data {
    // The place of every point on the measuring body. Whatever is looked up at a fixed place (hairline, marks, seams, muscles) is looked up here and
    // so does not depend on how our people are built; their shape is `base`
    pub pos: Vec<Vec3>,
    base: Vec<Vec3>,
    pub nb: usize,
    pub face: Vec<[u32; 4]>,
    pub face_uv: Vec<[u32; 4]>,
    pub uv: Vec<[f32; 2]>,
    tab: Vec<[u32; 3]>,
    idx: Vec<u16>,
    d: Vec<[i16; 3]>,
    pub names: HashMap<String, usize>,
    pub sliders: Vec<Slider>,
    pub bones: Vec<Bone>,
    bone_map: HashMap<String, usize>,
    bi: Vec<[u8; 4]>,
    bw: Vec<[f32; 4]>,
    part_w: Vec<[f32; 6]>,
    follow: Vec<(u32, u32)>, // points beside the skin that hair, brows and lashes are fixed to, and the skin nearest to each
    patches: std::sync::Mutex<HashMap<(usize, u32), std::sync::Arc<Vec<(u32, f32)>>>>,
    soft: Vec<[f32; 6]>,
    ring: Vec<Vec<u32>>,
    pub fits: Vec<Fit>,
    fref: Vec<[u32; 3]>,
    fw: Vec<[f32; 3]>,
    foff: Vec<[f32; 3]>,
    fbi: Vec<[u8; 4]>,
    fbw: Vec<[f32; 4]>,
    pub fuv: Vec<[f32; 2]>,
    pub ftri: Vec<u32>,
    pub fweld: Vec<u32>, // points cut apart by the picture share a normal
}

pub const SPREAD: f32 = 2.5;
// The plain layer everybody has painted on the skin: briefs, and for women a band round the chest. Said on the measuring body (`Data::pos`):
// briefs from, to, half width, how steeply the legs are cut; band from, to, half width. human.wgsl paints the same on who is drawn in full
pub const BASE_LAYER: [f32; 7] = [-0.07, 0.12, 0.23, 0.6, 0.29, 0.43, 0.165];
pub const BASE_COLOUR: [f32; 3] = [0.10, 0.10, 0.11];
pub fn base_layer(p: Vec3, woman: bool) -> bool {
    let (b, x) = (BASE_LAYER, p.x.abs());
    p.y >= b[0] + b[3] * (x - 0.02).max(0.0) && p.y <= b[1] && x < b[2] || woman && p.y >= b[4] && p.y <= b[5] && x < b[6]
}
// one full set of sliders
#[derive(Clone, PartialEq)]
pub struct Recipe {
    pub m: [f32; 11],
    pub s: Vec<f32>,
    pub dents: Vec<Dent>,
}
// skin moved by hand: one point, how far, and how many metres of skin around it come along. Nothing outside that changes
#[derive(Clone, Copy, PartialEq)]
pub struct Dent {
    pub v: usize,
    pub by: Vec3,
    pub reach: f32,
    pub even: bool, // the other side of the body too
}
#[derive(Clone)]
pub struct Person {
    pub base: Recipe,
    pub own: [Option<Recipe>; 6], // a part taken from somebody else
    pub skin: usize,
    pub tone: f32,
    pub detail: [f32; 12],
    pub fiber: [f32; 4],
    pub hair_gravity: f32,
    pub eyes: usize,
    pub brows: usize,
    pub lashes: usize,
    pub hair: usize, // 0 none
    pub hair_dark: f32,
    pub hair_red: f32,
    pub hair_grey: f32,
    pub soft: [f32; 6],
    pub smile: f32,
    pub hold: f32,   // how firmly the hair keeps its style
    pub breeze: f32, // and how much wind there is in the room
    pub style: groom::Style, // the haircut: begins as one of the list, then goes its own way
    pub dabs: Vec<groom::Dab>, // what was brushed into it
    pub dye: [f32; 3], // hue, how strong, how much lighter the tips are
    pub traits: crate::creator::goods::Traits, // strength, which hand is the strong one
}
impl Person {
    // a haircut from the list, as it comes; 0 none
    pub fn wear(&mut self, i: usize) {
        self.hair = i;
        self.dabs.clear();
        if i > 0 {
            self.style = groom::STYLES[(i - 1) % groom::STYLES.len()];
        }
    }
}
// the finished shape, standing as it was modelled
#[derive(Clone)]
pub struct Rest {
    pub p: Vec<Vec3>,
    pub n: Vec<Vec3>,
    pub j: Vec<Vec3>,
    pub floor: f32,
    pub height: f32,
    fat: Vec<f32>, // metres of soft tissue under each point
    pub fit: Vec<Vec3>,
    shut: Vec<(u32, Vec3)>,     // what closing the eyes moves, and the same for what is fitted on the lids
    shut_fit: Vec<(u32, Vec3)>,
    head: usize,
    pub lap: f32, // how thick the front of a thigh is, from the line between hip and knee: what hands lie on when they sit
}
impl Rest {
    pub fn empty() -> Rest {
        Rest { lap: 0.075, p: vec![], n: vec![], j: vec![], floor: 0.0, height: 0.0, fat: vec![], fit: vec![], shut: vec![], shut_fit: vec![], head: 0 }
    }
}

impl Data {
    pub fn load(path: &str) -> Data {
        let b = std::fs::read(path).unwrap_or_else(|_| panic!("The people are missing ({}). Run humanoit.bat once, it makes them.", path));
        assert!(b.len() > 8 && &b[..4] == b"HUMN", "{} is no file of people. Run humanoit.bat once, it makes them.", path);
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let mut sec: HashMap<String, &[u8]> = HashMap::new();
        for i in 0..u(4) {
            let o = 8 + i * 32;
            let n = String::from_utf8_lossy(&b[o..o + 24]).trim_end_matches('\0').to_string();
            sec.insert(n, &b[u(o + 24)..u(o + 24) + u(o + 28)]);
        }
        assert!(sec.contains_key("base"), "The people in {} are from before version 0.12.9. Run humanoit.bat once, it makes the new ones and keeps the old in backup.", path);
        fn get<T: bytemuck::Pod>(s: &HashMap<String, &[u8]>, n: &str) -> Vec<T> {
            bytemuck::pod_collect_to_vec(s[n])
        }
        let text = |n: &str| String::from_utf8_lossy(sec[n]).to_string();
        let list = |s: &str| s.split(',').filter_map(|x| x.parse().ok()).collect::<Vec<usize>>();
        let pos: Vec<[f32; 3]> = get(&sec, "pos");
        let face: Vec<[u32; 4]> = get(&sec, "face");
        let nb = face.iter().flatten().max().unwrap() + 1;
        let mut ring = vec![Vec::new(); nb as usize];
        for f in face.iter().map(around) {
            for k in 0..f.len() {
                let (a, c) = (f[k], f[(k + 1) % f.len()]);
                if !ring[a as usize].contains(&c) {
                    ring[a as usize].push(c);
                }
                if !ring[c as usize].contains(&a) {
                    ring[c as usize].push(a);
                }
            }
        }
        let mut data = Data {
            pos: pos.iter().map(|p| Vec3::from(*p)).collect(),
            base: get::<[f32; 3]>(&sec, "base").iter().map(|p| Vec3::from(*p)).collect(),
            nb: nb as usize,
            face,
            face_uv: get(&sec, "face_uv"),
            uv: get(&sec, "uv"),
            tab: get(&sec, "tgt_tab"),
            idx: get(&sec, "tgt_idx"),
            d: get(&sec, "tgt_d"),
            names: text("tgt_names").lines().enumerate().map(|(i, n)| (n.to_string(), i)).collect(),
            sliders: text("sliders")
                .lines()
                .map(|l| {
                    let q: Vec<&str> = l.split('|').collect();
                    let n = |i: usize| q.get(i).and_then(|x| x.parse().ok()).unwrap_or(0.0);
                    Slider { group: q[0].into(), name: q[1].into(), neg: list(q[2]), pos: list(q[3]), unit: q.get(4).unwrap_or(&"").to_string(), ends: [n(5), n(6), n(7)] }
                })
                .collect(),
            bones: text("bones")
                .lines()
                .map(|l| {
                    let q: Vec<&str> = l.split('|').collect();
                    Bone { name: q[0].into(), parent: q[1].parse().unwrap_or(usize::MAX), part: q[2].parse().unwrap(), verts: list(q[3]) }
                })
                .collect(),
            bone_map: HashMap::new(),
            bi: get(&sec, "bone_i"),
            bw: get(&sec, "bone_w"),
            part_w: get(&sec, "part_w"),
            follow: Vec::new(),
            patches: Default::default(),
            soft: get(&sec, "soft"),
            ring,
            fits: text("fit")
                .lines()
                .map(|l| {
                    let q: Vec<&str> = l.split('|').collect();
                    let n = |i: usize| q[i].parse::<usize>().unwrap();
                    let s: Vec<(usize, usize, f32)> = q[7]
                        .split(';')
                        .map(|t| {
                            let t: Vec<&str> = t.split(',').collect();
                            (t[0].parse().unwrap(), t[1].parse().unwrap(), t[2].parse().unwrap())
                        })
                        .collect();
                    Fit { kind: q[0].into(), name: q[1].into(), tex: q[2].into(), v0: n(3), nv: n(4), i0: n(5), ni: n(6), scale: [s[0], s[1], s[2]] }
                })
                .collect(),
            fref: get(&sec, "fit_ref"),
            fw: get(&sec, "fit_w"),
            foff: get(&sec, "fit_off"),
            fbi: get(&sec, "fit_bi"),
            fbw: get(&sec, "fit_bw"),
            fuv: get(&sec, "fit_uv"),
            ftri: get(&sec, "fit_tri"),
            fweld: get(&sec, "fit_weld"),
        };
        data.bone_map = data.bones.iter().enumerate().map(|(i, b)| (b.name.clone(), i)).collect();
        let joint: std::collections::HashSet<usize> = data.bones.iter().flat_map(|b| b.verts.iter().copied()).collect();
        let mut beside: Vec<u32> = data.fits.iter().filter(|f| !matches!(f.kind.as_str(), "eyes" | "teeth")).flat_map(|f| data.fref[f.v0..f.v0 + f.nv].iter().flatten().copied()).filter(|i| *i as usize >= data.nb && !joint.contains(&(*i as usize))).collect();
        beside.sort();
        beside.dedup();
        data.follow = beside.into_iter().map(|i| (i, data.nearest(data.pos[i as usize]) as u32)).collect();
        data
    }
    pub fn bone(&self, n: &str) -> usize {
        *self.bone_map.get(n).unwrap_or_else(|| panic!("no bone {}", n))
    }
    pub fn recipe(&self) -> Recipe {
        Recipe { m: MACROS.map(|m| m.3), s: vec![0.0; self.sliders.len()], dents: Vec::new() }
    }
    // what a target moves, and how far
    pub fn moves(&self, name: &str) -> Vec<(u32, f32)> {
        let Some(&t) = self.names.get(name) else { return vec![] };
        let [a, n, s] = self.tab[t];
        (a as usize..(a + n) as usize).map(|i| (self.idx[i] as u32, Vec3::from(self.d[i].map(|x| x as f32)).length() * f32::from_bits(s))).collect()
    }
    pub fn nearest(&self, at: Vec3) -> usize {
        (0..self.nb).min_by(|a, b| self.pos[*a].distance_squared(at).total_cmp(&self.pos[*b].distance_squared(at))).unwrap()
    }
    // the same place on the other side of the body; a point in the middle is its own twin
    pub fn twin(&self, v: usize) -> usize {
        let p = self.pos[v];
        if p.x.abs() < 0.002 { v } else { self.nearest(p * Vec3::new(-1.0, 1.0, 1.0)) }
    }
    pub fn middle(&self, v: usize) -> usize {
        self.nearest(self.pos[v] * Vec3::new(0.0, 1.0, 1.0))
    }
    pub fn part_of(&self, v: usize) -> usize {
        (0..6).max_by(|a, b| self.part_w[v][*a].total_cmp(&self.part_w[v][*b])).unwrap()
    }
    // how much each point near v comes along when v is moved. Distance is taken over the skin, so a lip does not take the other with it, nor an
    // arm the ribs beside it
    fn patch(&self, v: usize, reach: f32) -> std::sync::Arc<Vec<(u32, f32)>> {
        let key = (v, (reach * 1e5) as u32);
        let mut all = self.patches.lock().unwrap();
        if let Some(p) = all.get(&key) {
            return p.clone();
        }
        let mut far: HashMap<u32, f32> = HashMap::from([(v as u32, 0.0)]);
        let mut edge = vec![v as u32];
        while !edge.is_empty() {
            let mut next = Vec::new();
            for a in edge {
                let d = far[&a];
                for &b in &self.ring[a as usize] {
                    let e = d + self.pos[a as usize].distance(self.pos[b as usize]);
                    if e < reach * 1.3 && far.get(&b).is_none_or(|o| e < *o - 1e-7) {
                        far.insert(b, e);
                        next.push(b);
                    }
                }
            }
            edge = next;
        }
        // steps along the edges are longer than the straight way
        let weight = |i: u32| far.get(&i).map_or(0.0, |d| { let q = (d / 1.2).max(self.pos[i as usize].distance(self.pos[v])) / reach; let s = (1.0 - q * q).max(0.0); s * s });
        let mut o: Vec<(u32, f32)> = far.keys().map(|i| (*i, weight(*i))).chain(self.follow.iter().map(|f| (f.0, weight(f.1)))).filter(|q| q.1 > 0.0).collect();
        o.sort_by_key(|q| q.0);
        if all.len() > 400 {
            all.clear();
        }
        let o = std::sync::Arc::new(o);
        all.insert(key, o.clone());
        o
    }
    fn press(&self, p: &mut [Vec3], d: &Dent) {
        let a = self.patch(d.v, d.reach);
        let twin = if d.even { self.twin(d.v) } else { d.v };
        if twin == d.v {
            // in the middle of the body, an even pull cannot go sideways
            let by = if d.even && self.pos[d.v].x.abs() < 0.002 { d.by * Vec3::new(0.0, 1.0, 1.0) } else { d.by };
            a.iter().for_each(|q| p[q.0 as usize] += by * q.1);
            return;
        }
        let mut w: HashMap<u32, [f32; 2]> = a.iter().map(|q| (q.0, [q.1, 0.0])).collect();
        self.patch(twin, d.reach).iter().for_each(|q| w.entry(q.0).or_default()[1] = q.1);
        for (i, w) in w {
            // where both sides meet they share, or the middle would move twice as far
            p[i as usize] += (d.by * w[0] + d.by * Vec3::new(-1.0, 1.0, 1.0) * w[1]) / (w[0] + w[1]).max(1.0);
        }
    }
    // moves the held point on towards its goal
    pub fn mold(&self, d: &mut Dent, left: Vec3, gain: f32) {
        d.by = (d.by + left * gain).clamp_length_max(d.reach * 0.5); // steeper would fold the skin
    }
    fn add(&self, p: &mut [Vec3], t: usize, w: f32) {
        self.add_scaled(p, t, Vec3::splat(w));
    }
    fn add_scaled(&self, p: &mut [Vec3], t: usize, w: Vec3) {
        let [a, n, s] = self.tab[t];
        let k = f32::from_bits(s) * w;
        for i in a as usize..(a + n) as usize {
            let d = self.d[i];
            p[self.idx[i] as usize] += Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32) * k;
        }
    }
    // the large targets are corners of a space (sex, age, muscle, weight, ...): every one is weighted by how near the person is to it
    pub fn shape(&self, r: &Recipe) -> Vec<Vec3> {
        let mut p = self.base.clone();
        let m = &r.m;
        // how much a value between 0 and 1 has of the smallest, the middle and the largest; past the end the last step simply goes on
        let three = |v: f32| [("min", (1.0 - 2.0 * v).max(0.0)), ("average", 1.0 - (2.0 * v - 1.0).abs()), ("max", (2.0 * v - 1.0).max(0.0))];
        let old = ((m[1] - 25.0) / 65.0).clamp(0.0, 1.0);
        let mut put = |n: String, w: f32| {
            if w.abs() > 1e-4 {
                self.add(&mut p, *self.names.get(&n).unwrap_or_else(|| panic!("no shape {n} in body.bin")), w);
            }
        };
        let kin = (m[6] + m[7] + m[8]).max(1e-4);
        for (n, k) in [("african", 6), ("asian", 7), ("caucasian", 8)] {
            put(format!("kin-{n}"), m[k] / kin);
        }
        for (g, gw) in [("female", 1.0 - m[0]), ("male", m[0])] {
            for (n, w) in [("ideal", (2.0 * m[5] - 1.0).max(0.0)), ("uncommon", (1.0 - 2.0 * m[5]).max(0.0))] {
                put(format!("{g}-{n}proportions"), gw * w);
            }
            for (a, aw) in [("young", 1.0 - old), ("old", old)] {
                for (we, ww) in three(m[3]) {
                    let w = gw * aw * ww;
                    for (mu, mw) in three(m[2]) {
                        put(format!("{g}-{a}-{mu}muscle-{we}weight"), w * mw);
                    }
                    for (h, hw) in three(m[4]).into_iter().filter(|h| h.0 != "average") {
                        put(format!("{g}-{a}-{we}weight-{h}height"), w * hw);
                    }
                    if g == "female" {
                        for (c, cw) in three(m[9]) {
                            for (f, fw) in three(m[10]).into_iter().filter(|f| c != "average" || f.0 != "average") {
                                put(format!("female-{a}-{we}weight-{c}cup-{f}firmness"), w * cw * fw);
                            }
                        }
                    }
                }
            }
        }
        for (s, v) in self.sliders.iter().zip(&r.s) {
            for &t in if *v < 0.0 { &s.neg } else { &s.pos } {
                if v.abs() > 1e-4 {
                    self.add(&mut p, t, v.abs());
                }
            }
        }
        r.dents.iter().for_each(|d| self.press(&mut p, d));
        p
    }
    fn joints(&self, p: &[Vec3]) -> Vec<Vec3> {
        self.bones.iter().map(|b| b.verts.iter().map(|&i| p[i]).sum::<Vec3>() / b.verts.len() as f32).collect()
    }
    // Parts from different people on one skeleton. Each bone takes its length from the person its part comes from; every point moves
    // with the bones it hangs on, and the six shares of a point add up to one, so the seams close by themselves.
    fn compose(&self, src: &[Vec<Vec3>; 6], which: &[usize; 6]) -> (Vec<Vec3>, Vec<Vec3>) {
        let js: Vec<Vec<Vec3>> = src.iter().map(|p| if p.is_empty() { Vec::new() } else { self.joints(p) }).collect();
        if which.iter().all(|&w| w == which[0]) {
            return (src[which[0]].clone(), js[which[0]].clone());
        }
        let mut j = vec![Vec3::ZERO; self.bones.len()];
        for (i, b) in self.bones.iter().enumerate() {
            j[i] = if b.parent == usize::MAX {
                js[which[b.part]][i]
            } else {
                let s = &js[which[self.bones[b.parent].part]];
                j[b.parent] + s[i] - s[b.parent]
            };
        }
        let p = (0..self.pos.len())
            .map(|v| {
                let mut o = Vec3::ZERO;
                for s in 0..6 {
                    let w = self.part_w[v][s];
                    if w > 0.0 {
                        let k = which[s];
                        let mut q = src[k][v];
                        for x in 0..4 {
                            let b = self.bi[v][x] as usize;
                            q += (j[b] - js[k][b]) * self.bw[v][x];
                        }
                        o += q * w;
                    }
                }
                o
            })
            .collect();
        (p, j)
    }
    fn built(&self, c: &Person, f: impl Fn(&Recipe) -> Recipe) -> (Vec<Vec3>, Vec<Vec3>) {
        let mut src: [Vec<Vec3>; 6] = Default::default();
        let mut which = [0usize; 6];
        let mut seen: Vec<(&Recipe, usize)> = Vec::new();
        for s in 0..6 {
            let r = c.own[s].as_ref().unwrap_or(&c.base);
            which[s] = match seen.iter().find(|q| q.0 == r) {
                Some(q) => q.1,
                None => {
                    src[s] = self.shape(&f(r));
                    seen.push((r, s));
                    s
                }
            };
        }
        self.compose(&src, &which)
    }
    // Millimetre relief in reference coordinates. Moving the cage before the
    // rest normals are built lets the details follow morphs, skinning and fit.
    fn landmarks(&self, c: &Person, p: &mut [Vec3]) {
        let normal = self.normals(p);
        let [bone, core, arms, legs]: [f32; 4] = c.detail[8..].try_into().unwrap();
        for (i, n) in normal.into_iter().enumerate() {
            let q = self.pos[i];
            let (x, y, z) = (q.x.abs(), q.y, q.z);
            if y > 0.61 || y < -0.73 { continue; }
            let bell = |d: f32, r: f32| { let q = d / r; (-(q * q)).exp() };
            let front = n.z.max(0.0);
            let back = (-n.z).max(0.0);
            let collar = bell(y - 0.514 - 0.20*x, 0.012) * bell(x-0.082, 0.067);
            let shoulder = bell(y - 0.452 + 0.35*x, 0.056) * bell(x-0.087, 0.038);
            let spine = bell(x, 0.017) * bell(y-0.29, 0.19);
            let mid = bell(x, 0.010) * bell(y-0.26, 0.112);
            let rectus = bell(x-0.038, 0.029) * bell(y-0.258, 0.112)
                * (0.62 + 0.38 * (92.0*y + x*9.0).cos());
            let oblique = bell(x - 0.103 - (y-0.25)*0.23, 0.019) * bell(y-0.247, 0.079);
            let delt = bell(x-0.207, 0.045) * bell(y-0.50, 0.047);
            let biceps = bell(x-0.259, 0.053) * bell(y-0.418, 0.066) * bell(z-0.078, 0.052);
            let elbow = bell(x-0.317, 0.030) * bell(y-0.343, 0.035);
            let knee = bell(x-0.158, 0.04) * bell(y+0.367, 0.035);
            let quad = bell(x-0.119+0.18*(y+0.23), 0.046) * bell(y+0.208, 0.112);
            let calf = bell(x-0.17, 0.046) * bell(y+0.49, 0.083);
            let shin = bell(x-0.18+0.16*(y+0.54), 0.014)*bell(y+0.54, 0.121);
            let mm = bone * (front*6.0*collar + back*(6.0*shoulder-4.0*spine))
                + core * front * (6.0*rectus + 4.0*oblique - 3.0*mid)
                + arms * (6.0*delt + 7.0*biceps + back*5.0*elbow)
                + legs * (front*(5.0*knee + 7.0*quad + 3.0*shin) + back*8.0*calf);
            p[i] += n * (0.001 * mm);
        }
    }
    pub fn rest(&self, c: &Person) -> Rest {
        let (mut p, j) = self.built(c, |r| r.clone());
        // the same person without fat: what is left over is how thick the soft layer is
        let (lean, lj) = self.built(c, |r| {
            let mut q = r.clone();
            q.m[3] = (q.m[3] - 0.5).clamp(0.0, 0.12);
            q.m[9] = 0.0;
            for (s, v) in self.sliders.iter().zip(q.s.iter_mut()) {
                if ["Abdomen", "Love handles", "Size", "Projection", "Width"].contains(&s.name.as_str()) && ["Sculpt", "Glutes", "Chest shape"].contains(&s.group.as_str()) {
                    *v = v.min(0.0);
                }
            }
            q
        });
        let fat = (0..self.nb)
            .map(|v| {
                let mut d = p[v] - lean[v];
                for x in 0..4 {
                    let b = self.bi[v][x] as usize;
                    d -= (j[b] - lj[b]) * self.bw[v][x];
                }
                d.length()
            })
            .collect();
        self.landmarks(c, &mut p);
        if c.smile != 0.0 {
            for (n, w) in [("expr-smile", c.smile * 0.6), ("expr-cheekRaise", c.smile * 0.3)] {
                if let Some(&t) = self.names.get(n) {
                    self.add(&mut p, t, w);
                }
            }
        }
        // a face at rest is not quite still or level: brows a little up, or it looks angry
        let mut shut = vec![Vec3::ZERO; p.len()];
        for (eyebrow, closure) in [
            ([("expr-frontalMedialL", 0.12), ("expr-frontalLateralL", 0.05)], "expr-blinkL"),
            ([("expr-frontalMedialR", 0.12), ("expr-frontalLateralR", 0.05)], "expr-blinkR"),
        ] {
            for (n, w) in eyebrow {
                if let Some(&t) = self.names.get(n) {
                    self.add(&mut p, t, w);
                }
            }
            if let Some(&t) = self.names.get(closure) {
                self.add(&mut shut, t, 1.0);
            }
        }
        let (lo, hi) = p[..self.nb].iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q.y), a.1.max(q.y)));
        let mut fit = vec![Vec3::ZERO; self.fref.len()];
        for f in &self.fits {
            let s = |k: usize| {
                let (a, b, r) = f.scale[k];
                if r > 0.0 { (p[a][k] - p[b][k]).abs() / r } else { 1.0 }
            };
            let s = Vec3::new(s(0), s(1), s(2));
            for v in f.v0..f.v0 + f.nv {
                let (r, w) = (self.fref[v], self.fw[v]);
                fit[v] = p[r[0] as usize] * w[0] + p[r[1] as usize] * w[1] + p[r[2] as usize] * w[2] + Vec3::from(self.foff[v]) * s;
            }
        }
        let moved = |v: Vec<Vec3>| v.into_iter().enumerate().filter(|q| q.1.length_squared() > 1e-10).map(|q| (q.0 as u32, q.1)).collect::<Vec<_>>();
        let mut lid = vec![Vec3::ZERO; self.fref.len()];
        for f in self.fits.iter().filter(|f| f.kind == "eyelashes") {
            for v in f.v0..f.v0 + f.nv {
                lid[v] = (0..3).map(|k| shut[self.fref[v][k] as usize] * self.fw[v][k]).sum();
            }
        }
        shut.truncate(self.nb);
        let (shut, shut_fit, head) = (moved(shut), moved(lid), self.bone("head"));
        let n = self.normals(&p);
        let (hip, knee) = (j[self.bone("upperleg01.L")], j[self.bone("lowerleg01.L")]);
        let lap = (0..self.nb).filter(|v| self.bones[self.bone_of(*v)].name.starts_with("upperleg")).filter_map(|v| {
            let k = (p[v] - hip).dot(knee - hip) / hip.distance_squared(knee);
            let off = p[v] - hip.lerp(knee, k);
            ((0.5..0.7).contains(&k) && off.x.abs() < 0.05).then_some(off.z)
        }).fold(0.04, f32::max);
        Rest { lap, shut, shut_fit, head, p, n, j, floor: lo, height: hi - lo, fat, fit }
    }
    pub fn normals(&self, p: &[Vec3]) -> Vec<Vec3> {
        let mut n = vec![Vec3::ZERO; self.nb];
        for f in &self.face {
            let q = f.map(|i| p[i as usize]);
            let c = (q[2] - q[0]).cross(q[3] - q[1]);
            for i in around(f) {
                n[*i as usize] += c;
            }
        }
        n.iter().map(|v| v.normalize_or(Vec3::Y)).collect()
    }
    // the bone a point hangs on most
    pub fn bone_of(&self, v: usize) -> usize {
        let k = (0..4).max_by(|a, b| self.bw[v][*a].total_cmp(&self.bw[v][*b])).unwrap();
        self.bi[v][k] as usize
    }
    // the bones a point of the body hangs on, and how much on each
    pub fn hung(&self, v: usize) -> ([u8; 4], [f32; 4]) {
        (self.bi[v], self.bw[v])
    }
    // how much soft tissue of each kind (SOFT) a point of the body has under it, 0 to 1
    pub fn softness(&self, v: usize) -> [f32; 6] {
        self.soft[v]
    }
    // the points of the body next to one of them
    pub fn beside(&self, v: usize) -> &[u32] {
        &self.ring[v]
    }
    pub fn skin(&self, r: &Rest, pose: &Pose, body: &mut Vec<Vec3>) {
        thread_local! {
            static SKIN_MATS: std::cell::RefCell<Vec<(Mat3, Vec3)>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        let nb_bones = self.bones.len();
        SKIN_MATS.with(|cell| {
            let mut m = cell.borrow_mut();
            m.clear();
            m.reserve(nb_bones);
            for b in 0..nb_bones {
                let q = Mat3::from_quat(pose.r[b]);
                m.push((q, pose.t[b] - q * r.j[b]));
            }
            body.clear();
            body.reserve(self.nb);
            let (bi_all, bw_all, rp) = (&self.bi[..self.nb], &self.bw[..self.nb], &r.p[..self.nb]);
            for v in 0..self.nb {
                let pv = rp[v];
                let bi = bi_all[v];
                let bw = bw_all[v];
                let o = if bw[0] == 1.0 && bw[1] == 0.0 && bw[2] == 0.0 && bw[3] == 0.0 {
                    let (q, t) = m[bi[0] as usize];
                    q * pv + t
                } else {
                    let mut sum = Vec3::ZERO;
                    for x in 0..4 {
                        let w = bw[x];
                        if w > 0.0 {
                            let (q, t) = m[bi[x] as usize];
                            sum += (q * pv + t) * w;
                        }
                    }
                    sum
                };
                body.push(o);
            }
        });
        if pose.blink > 0.0 {
            let bm = Mat3::from_quat(pose.r[r.head]);
            let bk = pose.blink;
            for &(v, d) in &r.shut {
                body[v as usize] += bm * (d * bk);
            }
        }
    }
    pub fn skin_fit(&self, r: &Rest, pose: &Pose, f: &Fit, out: &mut Vec<Vec3>) {
        let base = out.len();
        out.reserve(f.nv);
        let range = f.v0..f.v0 + f.nv;
        for v in range.clone() {
            let rv = r.fit[v];
            let fbi = self.fbi[v];
            let fbw = self.fbw[v];
            let mut o = Vec3::ZERO;
            for x in 0..4 {
                let w = fbw[x];
                if w > 0.0 {
                    let b = fbi[x] as usize;
                    o += (pose.t[b] + pose.r[b] * (rv - r.j[b])) * w;
                }
            }
            out.push(o);
        }
        if pose.blink > 0.0 {
            let bm = Mat3::from_quat(pose.r[r.head]);
            let bk = pose.blink;
            for &(v, d) in &r.shut_fit {
                let vi = v as usize;
                if range.contains(&vi) {
                    out[base + vi - f.v0] += bm * (d * bk);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- pulling the body into shape
// Every slider moves a point of the body some way. Grab a point, and the sliders that move it most, for how much else they change, are
// solved together so that the point follows the hand. The body stays inside what the sliders allow.
pub struct Grip {
    pub v: usize,
    pub part: usize,
    pub goal: Vec3, // where the point should be, on the body as modelled
    pulls: Vec<(usize, Vec3, Vec3, f32)>, // slider, what its plus and its minus do here, how much it is about this place
}
impl Data {
    // the point of the posed body under a ray
    pub fn hit(&self, body: &[Vec3], eye: Vec3, dir: Vec3) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for f in &self.face {
            for t in [[f[0], f[1], f[2]], [f[0], f[2], f[3]]] {
                let [a, b, c] = t.map(|i| body[i as usize]);
                let (e1, e2) = (b - a, c - a);
                let h = dir.cross(e2);
                let det = e1.dot(h);
                if det.abs() < 1e-12 {
                    continue;
                }
                let s = (eye - a) * (1.0 / det);
                let u = s.dot(h);
                let q = s.cross(e1);
                let w = dir.dot(q);
                let at = e2.dot(q);
                if u >= 0.0 && w >= 0.0 && u + w <= 1.0 && at > 0.0 && best.is_none_or(|x| at < x.1) {
                    let p = eye + dir * at;
                    best = t.iter().map(|&i| i as usize).min_by(|x, y| body[*x].distance_squared(p).total_cmp(&body[*y].distance_squared(p))).map(|v| (v, at));
                }
            }
        }
        best
    }
    pub fn grip(&self, r: &Rest, v: usize) -> Grip {
        // what a target does to this point, and how much it does in all
        let near = |t: usize| {
            let [a, n, s] = self.tab[t];
            let k = f32::from_bits(s);
            let (mut here, mut all) = (Vec3::ZERO, 0.0f32);
            for i in a as usize..(a + n) as usize {
                let d = Vec3::new(self.d[i][0] as f32, self.d[i][1] as f32, self.d[i][2] as f32);
                all += d.length_squared();
                if self.idx[i] as usize == v {
                    here = d;
                }
            }
            (here * k, all * (k * k))
        };
        let side = |l: &[usize]| l.iter().map(|&t| near(t)).fold((Vec3::ZERO, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let mut pulls: Vec<(usize, Vec3, Vec3, f32)> = Vec::new();
        for (i, s) in self.sliders.iter().enumerate().filter(|s| !["expression", "Teeth"].contains(&s.1.group.as_str()) && !s.1.group.starts_with("scan_")) {
            let (p, m) = (side(&s.pos), side(&s.neg));
            let here = p.0.length_squared().max(m.0.length_squared());
            if here > 1e-7 {
                pulls.push((i, p.0, m.0, here / (p.1 + m.1).max(1e-9)));
            }
        }
        pulls.sort_unstable_by(|a, b| b.3.total_cmp(&a.3));
        pulls.truncate(14);
        let top = pulls.first().map_or(1.0, |p| p.3);
        pulls.iter_mut().for_each(|p| p.3 /= top);
        let part = (0..6).max_by(|a, b| self.part_w[v][*a].total_cmp(&self.part_w[v][*b])).unwrap();
        Grip { v, part, goal: r.p[v], pulls }
    }
    // one step of the point towards its goal; what is left to go, metres
    pub fn pull(&self, g: &Grip, now: Vec3, rec: &mut Recipe, gain: f32) -> f32 {
        let want = (g.goal - now) * gain;
        let n = g.pulls.len().min(14);
        let mut held = [false; 14];
        let mut way = [Vec3::ZERO; 14];
        let mut left = want;
        // a slider at its end drops out and the others take over
        for _ in 0..3 {
            let mut m = Mat3::from_diagonal(Vec3::splat(3e-6));
            for (k, p) in g.pulls[..n].iter().enumerate() {
                let x = rec.s[p.0];
                let plus = x > 1e-4 || (x > -1e-4 && (self.sliders[p.0].neg.is_empty() || left.dot(p.1) >= left.dot(-p.2)));
                let w = if held[k] { Vec3::ZERO } else if plus { p.1 } else { -p.2 };
                way[k] = w;
                m += Mat3::from_cols(w * w.x, w * w.y, w * w.z) * p.3;
            }
            let f = m.inverse() * left;
            let mut full = false;
            for (k, (w, p)) in way[..n].iter().zip(&g.pulls[..n]).enumerate() {
                let lo = if self.sliders[p.0].neg.is_empty() { 0.0 } else { -1.0 };
                let x = rec.s[p.0];
                let y = x + (w.dot(f) * p.3).clamp(-0.25, 0.25);
                let z = y.clamp(lo, 1.0);
                if (y - z).abs() > 1e-5 {
                    held[k] = true;
                    full = true;
                }
                rec.s[p.0] = z;
                left -= *w * (z - x);
            }
            if !full {
                break;
            }
        }
        (g.goal - now).length()
    }
    pub fn grip_names(&self, g: &Grip) -> String {
        g.pulls.iter().take(3).map(|p| format!("{} {}", self.sliders[p.0].group, self.sliders[p.0].name)).collect::<Vec<_>>().join(", ")
    }
}
impl Recipe {
    pub fn mix(&self, o: &Recipe, k: f32) -> Recipe {
        Recipe { m: std::array::from_fn(|i| self.m[i] + (o.m[i] - self.m[i]) * k), s: self.s.iter().zip(&o.s).map(|(a, b)| a + (b - a) * k).collect(), dents: {
            let same = |a: &Dent, b: &Dent| a.v == b.v && a.reach == b.reach && a.even == b.even;
            let mut l: Vec<Dent> = self.dents.iter().map(|d| Dent { by: d.by.lerp(o.dents.iter().find(|e| same(d, e)).map_or(Vec3::ZERO, |e| e.by), k), ..*d }).collect();
            l.extend(o.dents.iter().filter(|e| !self.dents.iter().any(|d| same(d, e))).map(|e| Dent { by: e.by * k, ..*e }));
            l.retain(|d| d.by.length_squared() > 1e-12);
            l
        } }
    }
}

impl Rest {
    pub fn lids(&self) -> String {
        let far = |v: &[(u32, Vec3)]| v.iter().fold(0.0f32, |a, q| a.max(q.1.length())) * 1000.0;
        format!("{} points up to {:.1} mm, {} lash points up to {:.1} mm", self.shut.len(), far(&self.shut), self.shut_fit.len(), far(&self.shut_fit))
    }
}

// ---------------------------------------------------------------- movement
pub const MOVES: [&str; 7] = ["stand", "walk", "run", "hop", "twist", "a-pose", "sprint"];
// these are recorded (motion.rs); `Rig::pose` has drawn ones in case the recordings are missing
pub fn recorded(kind: usize) -> bool {
    matches!(kind, 0 | 1 | 2 | 6)
}
#[derive(Clone)]
pub struct Pose {
    pub r: Vec<Quat>, // turn of each bone against the modelled pose, in world axes
    pub t: Vec<Vec3>, // where its joint is
    pub blink: f32,   // 0 open, 1 shut
}
// One stride of one leg from heel strike to heel strike, in degrees, every tenth: hip forward, knee bend, toes up. Drawn after the usual
// shape of measured gait, not taken from a recording.
const WALK: [[f32; 10]; 3] = [[27.0, 24.0, 16.0, 6.0, -4.0, -11.0, -5.0, 13.0, 26.0, 30.0], [5.0, 16.0, 15.0, 8.0, 6.0, 13.0, 37.0, 61.0, 50.0, 17.0], [-2.0, -6.0, 0.0, 3.0, 8.0, 5.0, -15.0, -7.0, 0.0, 1.0]];
const JOG: [[f32; 10]; 3] = [[32.0, 31.0, 21.0, 7.0, -7.0, -9.0, 8.0, 28.0, 40.0, 39.0], [18.0, 37.0, 36.0, 22.0, 20.0, 44.0, 80.0, 90.0, 64.0, 28.0], [-2.0, 7.0, 16.0, 12.0, -10.0, -14.0, -6.0, 0.0, 3.0, 2.0]];
fn curve(c: &[f32; 10], at: f32) -> f32 {
    let q = at.rem_euclid(1.0) * 10.0;
    let (i, f) = (q as usize, q.fract());
    let p = |k: usize| c[(i + k) % 10];
    let (a, b, d, e) = (p(9), p(0), p(1), p(2));
    (b + 0.5 * f * (d - a + f * (2.0 * a - 5.0 * b + 4.0 * d - e + f * (3.0 * (b - d) + e - a)))).to_radians()
}
fn chance(n: f32, k: f32) -> f32 {
    ((n * 12.9898 + k * 78.233).sin() * 43758.547).rem_euclid(1.0)
}
// where the eyes look (radians: to the left, down) and how far they are shut
fn eyes(t: f32) -> (f32, f32, f32) {
    let w = (t / 1.45).floor();
    let aim = |w: f32| if chance(w, 1.0) < 0.45 { (0.0, 0.0) } else { ((chance(w, 2.0) - 0.5) * 0.24, (chance(w, 3.0) - 0.5) * 0.10) };
    let (a, b) = (aim(w - 1.0), aim(w));
    let f = ((t - w * 1.45) / 0.05).clamp(0.0, 1.0);
    let k = (t / 3.6).floor();
    let s = t - k * 3.6 - 0.3 - chance(k, 4.0) * 2.8;
    let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, ease(s / 0.075) - ease((s - 0.10) / 0.16))
}
pub(crate) struct RigIds {
    pub root: usize,
    pub spine: [usize; 6], // spine05..spine01, neck01
    pub neck2: usize,
    pub neck3: usize,
    pub head: usize,
    pub eye: [usize; 2],
    pub side: [[usize; 10]; 2], // upperleg01, lowerleg01, foot, toe3-1, upperleg02, clavicle, upperarm01, lowerarm01, wrist, upperarm02
}
pub struct Rig {
    b: HashMap<&'static str, usize>,
    pub(crate) ids: RigIds,
    toes: [[usize; 5]; 2],
    hand: [[usize; 16]; 2], // per side: forearm, then thumb to little finger, three bones each
}
const USED: [&str; 40] = [
    "upperarm02.L", "upperarm02.R", "upperleg02.L", "upperleg02.R",
    "eye.L", "eye.R",
    "root", "spine05", "spine04", "spine03", "spine02", "spine01", "neck01", "neck02", "neck03", "head", "clavicle.L", "clavicle.R", "upperarm01.L", "upperarm01.R", "lowerarm01.L", "lowerarm01.R", "wrist.L", "wrist.R", "upperleg01.L", "upperleg01.R", "lowerleg01.L",
    "lowerleg01.R", "foot.L", "foot.R", "breast.L", "breast.R", "jaw", "finger1-1.L", "finger1-1.R", "toe1-1.L", "toe1-1.R", "toe3-1.L", "toe3-1.R", "finger3-1.L",
];
impl Rig {
    pub fn new(d: &Data) -> Rig {
        let hand = [".L", ".R"].map(|e| std::array::from_fn(|i| if i == 0 { d.bone(&format!("lowerarm02{}", e)) } else { d.bone(&format!("finger{}-{}{}", (i - 1) / 3 + 1, (i - 1) % 3 + 1, e)) }));
        let b: HashMap<&'static str, usize> = USED.iter().map(|n| (*n, d.bone(n))).collect();
        let ids = RigIds {
            root: b["root"],
            spine: ["spine05", "spine04", "spine03", "spine02", "spine01", "neck01"].map(|n| b[n]),
            neck2: b["neck02"],
            neck3: b["neck03"],
            head: b["head"],
            eye: [b["eye.L"], b["eye.R"]],
            side: [
                ["upperleg01.L", "lowerleg01.L", "foot.L", "toe3-1.L", "upperleg02.L", "clavicle.L", "upperarm01.L", "lowerarm01.L", "wrist.L", "upperarm02.L"],
                ["upperleg01.R", "lowerleg01.R", "foot.R", "toe3-1.R", "upperleg02.R", "clavicle.R", "upperarm01.R", "lowerarm01.R", "wrist.R", "upperarm02.R"],
            ].map(|arr| arr.map(|n| b[n])),
        };
        Rig { b, ids, hand, toes: [".L", ".R"].map(|e| std::array::from_fn(|i| d.bone(&format!("toe{}-1{}", i + 1, e)))) }
    }
    // seconds into a movement -> every bone. `wide` moves arms and legs apart (0 thin .. 1 very heavy)
    pub fn pose(&self, d: &Data, r: &Rest, kind: usize, t: f32, wide: f32) -> Pose {
        let (p, mut up) = self.pose_at(d, r, kind, t, wide, true);
        let mut p = p.unwrap();
        // a body has weight: its height is the average over a moment, so a landing is taken up instead of hitting like a board
        if matches!(kind, 1..=3 | 6) {
            let (mut sum, mut all) = (up * 4.0, 4.0);
            for i in 1..4 {
                let w = (4 - i) as f32;
                let dt = i as f32 * 0.014;
                sum += self.pose_at(d, r, kind, t - dt, wide, false).1 * w;
                sum += self.pose_at(d, r, kind, t + dt, wide, false).1 * w;
                all += 2.0 * w;
            }
            up = sum / all;
        }
        for q in p.t.iter_mut() {
            q.y += up;
        }
        p
    }
    // a relaxed hand (0 left, 1 right), closed to a fist or nearly
    fn fingers(&self, r: &Rest, s: usize, fist: f32, l: &mut [Quat]) {
        let hb = &self.hand[s];
        let side = [1.0f32, -1.0][s];
        let knuckles = (r.j[hb[4]] - r.j[hb[13]]).normalize(); // little finger to first finger
        for f in 0..5 {
            let o = 1 + f * 3;
            let dir = (r.j[hb[o + 2]] - r.j[hb[o]]).normalize();
            // closing turns the fingers towards the palm, which faces down in the modelled pose
            let mut k = knuckles.reject_from(dir).normalize();
            if k.cross(dir).y > 0.0 {
                k = -k;
            }
            let spread = [0.0, -0.05, 0.0, 0.05, 0.10][f] * side;
            let c = if f == 0 { 0.12 + 0.3 * fist } else { 0.20 + 0.045 * f as f32 + fist };
            for j in 0..3 {
                l[hb[o + j]] = Quat::from_axis_angle(k, c * [1.0, 1.25, 0.8][j]);
            }
            if f > 0 {
                l[hb[o]] = Quat::from_axis_angle(k.cross(dir).normalize(), spread) * l[hb[o]];
            }
        }
    }
    // the pose, and how far it has to be lifted to stand on the floor
    fn pose_at(&self, d: &Data, r: &Rest, kind: usize, t: f32, wide: f32, want_pose: bool) -> (Option<Pose>, f32) {
        let n = d.bones.len();
        if kind == 5 {
            let p = want_pose.then(|| Pose { blink: 0.0, r: vec![Quat::IDENTITY; n], t: r.j.clone() });
            return (p, -r.floor);
        }
        let ids = &self.ids;
        let tau = std::f32::consts::TAU;
        let breath = (t * tau * (1.0 / 4.2)).sin();
        let mut hop = 0.0;
        let mut shift = Vec3::ZERO; // the pelvis over the feet
        let mut dip = 0.0f32; // and how far it sinks, feet staying where they are
        // legs: swing forward, knee bend, foot pitch; arms: swing, elbow bend; trunk: lean, twist, sway
        let (mut leg, mut knee, mut toe, mut arm, mut elbow) = ([0.0f32; 2], [0.04f32; 2], [0.0f32; 2], [0.0f32; 2], [0.16f32; 2]);
        let (mut lean, mut twist, mut sway, mut out) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        match kind {
            1 | 2 | 6 => {
                let (rate, c, jog) = if kind == 1 { (0.93, &WALK, 0.0) } else { (1.36, &JOG, 1.0) };
                let at = t * rate; // the left heel strikes at every whole number
                for s in 0..2 {
                    let q = at + s as f32 * 0.5;
                    let back = (q * tau).cos(); // the arm is back when the leg of its side is forward
                    leg[s] = curve(&c[0], q);
                    knee[s] = curve(&c[1], q);
                    toe[s] = -(leg[s] - knee[s] + curve(&c[2], q));
                    if want_pose {
                        arm[s] = if kind == 1 { 0.03 - 0.30 * back } else { -0.16 - 0.48 * back };
                        elbow[s] = if kind == 1 { 0.30 - 0.14 * (q * tau - 0.5).cos() } else { 1.50 - 0.18 * back };
                    }
                }
                let ph = at * tau;
                lean = 0.03 + 0.09 * jog;
                twist = -(0.085 + 0.02 * jog) * ph.cos();
                sway = 0.045 * (ph - 0.15 * tau).cos();
                shift.x = (0.018 - 0.008 * jog) * (ph - 0.30 * tau).cos();
                // a jogger is off the ground between one foot and the next
                let f = (((2.0 * at).rem_euclid(1.0) - 0.74) * (1.0 / 0.26)).clamp(0.0, 1.0);
                hop = jog * 0.14 * f * (1.0 - f);
                out = 0.03 * jog - 0.02;
            }
            3 => {
                // crouch, push off, fly, land, settle
                let c = t.rem_euclid(1.5);
                let sm = |a: f32, b: f32| { let x = ((c - a) / (b - a)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
                let crouch = sm(0.0, 0.32) - sm(0.34, 0.48) + 0.75 * (sm(0.95, 1.04) - sm(1.08, 1.42));
                let air = ((c - 0.48) * (1.0 / 0.48)).clamp(0.0, 1.0);
                hop = 4.0 * air * (1.0 - air) * 0.5 * 9.81 * 0.24 * 0.24;
                for s in 0..2 {
                    leg[s] = 0.62 * crouch;
                    knee[s] = 0.05 + 1.15 * crouch;
                    toe[s] = -(knee[s] - leg[s]) * 0.95 + 0.6 * (sm(0.40, 0.50) - sm(0.80, 0.96));
                    if want_pose {
                        arm[s] = -0.75 * (sm(0.0, 0.3) - sm(0.32, 0.5)) + 0.80 * (sm(0.34, 0.55) - sm(0.9, 1.15));
                        elbow[s] = 0.45 + 0.45 * crouch + 0.5 * (sm(0.34, 0.6) - sm(0.95, 1.2));
                    }
                }
                lean = 0.45 * crouch;
            }
            4 => {
                twist = 0.75 * (t * tau * 0.55).sin().clamp(-0.8, 0.8) * 1.2;
                elbow = [0.5; 2];
                out = 0.22;
                dip = 0.018;
            }
            _ => {
                // the weight rests on one leg, now and then on the other
                let side = (t * 0.31 + 1.1).sin();
                let side = side * (1.5 - 0.5 * side * side);
                shift = Vec3::new(0.024 * side, 0.0, 0.004 * (t * 0.83).sin());
                dip = 0.006;
                sway = 0.034 * side;
                twist = 0.03 * (t * 0.43).sin() + 0.03 * side;
                arm = [0.05 + 0.02 * (t * 0.5).sin(), 0.01 + 0.02 * (t * 0.57).sin()];
                elbow = [0.24 + 0.05 * side, 0.22 - 0.05 * side];
            }
        }
        thread_local! {
            static POSE_L: std::cell::RefCell<Vec<Quat>> = const { std::cell::RefCell::new(Vec::new()) };
        }
        POSE_L.with(|cell| {
            let mut l_guard = cell.borrow_mut();
            if l_guard.len() == n {
                l_guard.fill(Quat::IDENTITY);
            } else {
                l_guard.clear();
                l_guard.resize(n, Quat::IDENTITY);
            }
            let l = &mut *l_guard;
            let x = Quat::from_rotation_x;
            let (y, z) = (Quat::from_rotation_y, Quat::from_rotation_z);
            let root_q = y(twist * 0.35) * z(sway);
            l[ids.root] = root_q;
            let mut blink = 0.0f32;
            if want_pose {
                let spine_q = y(-twist * if kind == 4 { -0.40 } else { 0.42 }) * z(-sway * 0.35) * x(lean * 0.30);
                for &si in &ids.spine[0..4] {
                    l[si] = spine_q;
                }
                l[ids.spine[4]] = x(-0.012 * breath);
                let neck_q = y(twist * if kind == 4 { -0.2 } else { 0.40 }) * x(-lean * 0.30);
                l[ids.spine[5]] = neck_q;
                l[ids.neck2] = neck_q;
                let (gx, gy, bl) = eyes(t);
                blink = bl;
                l[ids.head] = neck_q * y(gx * 0.3 + 0.03 * (t * 0.37).sin()) * x(0.02 * (t * 0.53).sin());
                let eye_q = y(gx) * x(gy);
                l[ids.eye[0]] = eye_q;
                l[ids.eye[1]] = eye_q;
            }
            // standing and twisting, the feet stay where they are and the knees give
            let planted = matches!(kind, 0 | 4);
            let j0 = r.j[ids.root];
            shift.y = -dip;
            for s in 0..2 {
                let side = [1.0f32, -1.0][s];
                let si = &ids.side[s];
                let turn = |from: Vec3, to: Vec3| Quat::from_rotation_arc(from.normalize(), to.normalize());
                // legs: from however they were modelled to straight down, then the swing
                let (hip, kne, ank) = (r.j[si[0]], r.j[si[1]], r.j[si[2]]);
                let apart = side * (if matches!(kind, 1 | 2) { -0.015 } else { 0.045 } + 0.11 * wide + 0.2 * out);
                let (mut to_knee, mut to_foot) = (Vec3::new(apart, -1.0, 0.02), Vec3::new(apart * 0.35, -1.0, -0.03));
                if planted {
                    let (l1, l2) = ((kne - hip).length(), (ank - kne).length());
                    let foot = hip + (to_knee.normalize() * l1 + to_foot.normalize() * l2);
                    let at = j0 + shift + root_q * (hip - j0);
                    let d = (foot - at).clamp_length_max((l1 + l2) * 0.9995);
                    let dl = d.length();
                    let along = (l1 * l1 - l2 * l2 + dl * dl) * (0.5 / dl);
                    let bow = (l1 * l1 - along * along).max(0.0).sqrt();
                    let dn = d * (1.0 / dl);
                    let front = Vec3::new(side * 0.12, 0.0, 1.0).reject_from(dn).normalize();
                    let k = dn * along + front * bow;
                    (to_knee, to_foot) = (k, d - k);
                    (leg[s], knee[s], toe[s]) = (0.0, 0.0, 0.0);
                }
                let th = x(-leg[s]) * turn(kne - hip, to_knee);
                let shin = x(knee[s] - leg[s]) * turn(ank - kne, to_foot);
                l[si[0]] = root_q.inverse() * th;
                l[si[1]] = th.inverse() * shin;
                let foot = x(toe[s]) * y(side * 0.10);
                l[si[2]] = shin.inverse() * foot;
                if !want_pose {
                    continue;
                }
                // when the heel comes up the toes stay flat on the floor
                let toe_q = x(-toe[s].clamp(0.0, 0.85));
                for &q in &self.toes[s] {
                    l[q] = toe_q;
                }
                // arms
                let (sh, el, wr) = (r.j[si[6]], r.j[si[7]], r.j[si[8]]);
                let open = side * (0.17 + 0.42 * wide + out + 0.01 * breath);
                let ua = x(-arm[s]) * turn(el - sh, Vec3::new(open, -1.0, -0.04));
                let la = x(-arm[s] - elbow[s]) * turn(wr - el, Vec3::new(open * 0.45, -1.0, 0.03));
                l[si[6]] = ua;
                l[si[7]] = ua.inverse() * la;
                // the hand hangs with the thumb forward, the fingers a little closed, more towards the little finger
                let hb = &self.hand[s];
                let along = (wr - el).normalize();
                let knuckles = (r.j[hb[4]] - r.j[hb[13]]).normalize(); // little finger to first finger
                let hang = turn(wr - el, Vec3::new(open * 0.45, -1.0, 0.03));
                let (ax, now) = (hang * along, hang * knuckles);
                let want = Vec3::new(-side * 0.30, 0.0, 1.0);
                let (now, want) = (now.reject_from(ax).normalize(), want.reject_from(ax).normalize());
                let roll = now.cross(want).dot(ax).atan2(now.dot(want));
                l[hb[0]] = Quat::from_axis_angle(along, roll * 0.55);
                l[si[8]] = Quat::from_axis_angle(along, roll * 0.45);
                self.fingers(r, s, if matches!(kind, 2 | 3 | 6) { 0.62 } else { 0.0 }, l);
                l[si[5]] = z(-side * (0.05 + 0.008 * breath));
            }
            if !want_pose {
                let mut under_foot = [0.0f32; 2];
                for (s, o) in under_foot.iter_mut().enumerate() {
                    let f = ids.side[s][2];
                    let mut chain = [0usize; 16];
                    let mut cn = 0usize;
                    let mut cur = f;
                    while cur != usize::MAX {
                        chain[cn] = cur;
                        cn += 1;
                        cur = d.bones[cur].parent;
                    }
                    let mut pr = Quat::IDENTITY;
                    let mut pt = Vec3::ZERO;
                    let mut parent_j = Vec3::ZERO;
                    for idx in (0..cn).rev() {
                        let bi = chain[idx];
                        if idx + 1 == cn {
                            pr = l[bi];
                            pt = r.j[bi] + shift;
                        } else {
                            pt = pt + pr * (r.j[bi] - parent_j);
                            pr = (pr * l[bi]).normalize();
                        }
                        parent_j = r.j[bi];
                    }
                    let under = |v: Vec3| pt.y + (pr * (v - r.j[f])).y;
                    let ball = r.j[ids.side[s][3]];
                    *o = under(Vec3::new(r.j[f].x, r.floor, r.j[f].z - 0.03)).min(under(Vec3::new(ball.x, r.floor, ball.z + 0.02)));
                }
                let [a, c] = under_foot;
                let h = (0.5 + 0.5 * (c - a) * (1.0 / 0.012)).clamp(0.0, 1.0);
                let low = c + (a - c) * h - 0.012 * h * (1.0 - h);
                return (None, hop - low);
            }
            let mut p = Pose { r: vec![Quat::IDENTITY; n], t: vec![Vec3::ZERO; n], blink };
            for (i, q) in d.bones.iter().enumerate() {
                if q.parent == usize::MAX {
                    p.r[i] = l[i];
                    p.t[i] = r.j[i] + shift;
                } else {
                    p.r[i] = (p.r[q.parent] * l[i]).normalize();
                    p.t[i] = p.t[q.parent] + p.r[q.parent] * (r.j[i] - r.j[q.parent]);
                }
            }
            // the lower foot stands on the floor: heel and ball of both feet are tried
            let mut under_foot = [0.0f32; 2];
            for (s, o) in under_foot.iter_mut().enumerate() {
                let f = ids.side[s][2];
                let under = |v: Vec3| p.t[f].y + (p.r[f] * (v - r.j[f])).y;
                let ball = r.j[ids.side[s][3]];
                *o = under(Vec3::new(r.j[f].x, r.floor, r.j[f].z - 0.03)).min(under(Vec3::new(ball.x, r.floor, ball.z + 0.02)));
            }
            // the weight goes over from one foot to the other without a jolt
            let [a, c] = under_foot;
            let h = (0.5 + 0.5 * (c - a) * (1.0 / 0.012)).clamp(0.0, 1.0);
            let low = c + (a - c) * h - 0.012 * h * (1.0 - h);
            (Some(p), hop - low)
        })
    }
}

// ---------------------------------------------------------------- soft tissue
// Every point of the soft regions is a weight on a spring around the place the skeleton wants it to be. Neighbours pull on each other, so a
// knock travels through the tissue as a wave; every region keeps its volume, so what is pushed in on one side comes out on the other.
// How far a point can go, and how slowly it swings, comes from how much fat lies under it.
const CALM: f32 = 0.20; // how soon it comes to rest: 1 would be without a single swing
pub struct Soft {
    v: Vec<u32>,         // which points
    amp: Vec<f32>,       // how much of the motion shows
    w2: Vec<f32>,        // spring
    damp: Vec<f32>,      // 2.0 * CALM * sqrt(w2)
    reach: Vec<f32>,     // metres
    inv_reach: Vec<f32>, // 1.0 / reach
    region: Vec<u8>,
    link: Vec<[u32; 6]>, // neighbours within the list
    x: Vec<Vec3>,
    vel: Vec<Vec3>,
    before: Vec<Vec3>,
    aim: Vec<Vec3>,
    turn: Vec<Quat>,
    nrm: Vec<Vec3>,
    off: Vec<Vec3>,
    shown: Vec<Vec3>,    // how far each point is from where the skeleton alone puts it
    ready: bool,
    touch: touch::Touch, // what presses on it
}
impl Soft {
    pub fn new(d: &Data, r: &Rest, c: &Person) -> Soft {
        let mut most: Vec<f32> = vec![];
        let mut s = Soft { v: vec![], amp: vec![], w2: vec![], damp: vec![], reach: vec![], inv_reach: vec![], region: vec![], link: vec![], x: vec![], vel: vec![], before: vec![], aim: vec![], turn: vec![], nrm: vec![], off: vec![], shown: vec![], ready: false, touch: touch::Touch::new(d, r, &[], &[], vec![]) };
        let mut at = vec![u32::MAX; d.nb]; // u32::MAX: firm flesh, it does not move; u32::MAX - 1: no neighbour
        for v in 0..d.nb {
            let m = &d.soft[v];
            let mut best = (0, 0.0f32);
            let mut sum = 0.0;
            for k in 0..6 {
                let a = m[k] * c.soft[k];
                sum += a;
                if a > best.1 {
                    best = (k, a);
                }
            }
            if sum < 0.02 {
                continue;
            }
            // the layer every body has, plus what this body carries
            let own = [0.007, 0.017, 0.007, 0.013, 0.006, 0.004][best.0];
            let depth = own + r.fat[v].min(0.12);
            let rec = c.own[if best.0 == 4 { 2 } else if best.0 == 3 || best.0 == 5 { 4 } else { 1 }].as_ref().unwrap_or(&c.base);
            let firm = 1.0 - 0.45 * rec.m[2].min(1.0) * (1.0 - rec.m[3]).clamp(0.2, 1.0);
            let thick = (depth / 0.05).min(1.6);
            at[v] = s.v.len() as u32;
            s.v.push(v as u32);
            s.amp.push((sum.min(1.5) * firm * (0.40 + 0.60 * thick.min(1.0))).min(1.3));
            let hz = [4.7, 4.6, 4.1, 4.9, 5.4, 5.7][best.0] - [2.0, 1.8, 1.6, 1.8, 1.9, 1.6][best.0] * (thick / 1.6).sqrt();
            let w = hz * std::f32::consts::TAU;
            s.w2.push(w * w);
            s.reach.push(0.007 + depth * [0.72, 0.66, 0.80, 0.62, 0.50, 0.34][best.0]);
            s.region.push(best.0 as u8 * 2 + (d.pos[v].x < 0.0) as u8);
            // how far it can be pressed: muscle and skin give as well, towards the edge of the tissue nothing does
            most.push(([0.020, 0.030, 0.012, 0.026, 0.010, 0.012][best.0] + 0.55 * r.fat[v].min(0.12)) * (sum * 1.6).min(1.0));
        }
        for &v in &s.v {
            let mut l = [u32::MAX - 1; 6];
            for (k, n) in d.ring[v as usize].iter().take(6).enumerate() {
                l[k] = at[*n as usize];
            }
            s.link.push(l);
        }
        // nothing changes from one point to the next in a jump, or the skin would crease there
        for _ in 0..8 {
            let around = |a: &[f32]| -> Vec<f32> {
                s.link.iter().enumerate().map(|(i, l)| {
                    let (mut q, mut n) = (a[i] * 2.0, 2.0);
                    for &k in l {
                        if k < u32::MAX - 1 {
                            q += a[k as usize];
                            n += 1.0;
                        }
                    }
                    q / n
                }).collect()
            };
            let (a, b, c) = (around(&s.amp), around(&s.reach), around(&s.w2));
            (s.amp, s.reach, s.w2) = (a, b, c);
            most = around(&most);
        }
        s.damp = s.w2.iter().map(|&w2| 2.0 * CALM * w2.sqrt()).collect();
        s.inv_reach = s.reach.iter().map(|&r| 1.0 / r).collect();
        let n = s.v.len();
        s.x = vec![Vec3::ZERO; n];
        s.vel = s.x.clone();
        s.before = s.x.clone();
        s.aim = s.x.clone();
        s.turn = vec![Quat::IDENTITY; n];
        s.nrm = s.x.clone();
        s.off = s.x.clone();
        s.shown = s.x.clone();
        s.touch = touch::Touch::new(d, r, &s.v, &s.region, most);
        s
    }
    // body: where the skeleton puts every point; moved to where the tissue is. n: normals as modelled
    pub fn step(&mut self, d: &Data, r: &Rest, pose: &Pose, round: &touch::Around, body: &mut [Vec3], dt: f32) {
        let n = self.v.len();
        if n == 0 {
            return;
        }
        for (dst, &v) in self.aim.iter_mut().zip(&self.v) {
            *dst = body[v as usize];
        }
        self.shown.copy_from_slice(&self.aim);
        for i in 0..n {
            let v = self.v[i] as usize;
            let q = pose.r[d.bi[v][0] as usize];
            self.turn[i] = q;
            self.nrm[i] = q * r.n[v];
        }
        self.touch.press(&self.region, &self.link, &mut self.aim, &self.nrm, &self.turn, pose, round, if self.ready { dt } else { 0.0 });
        if !self.ready || dt > 0.2 {
            self.x.copy_from_slice(&self.aim);
            self.before.copy_from_slice(&self.aim);
            self.vel.fill(Vec3::ZERO);
            self.ready = true;
        }
        if dt > 0.0 {
            let g = Vec3::new(0.0, -9.81, 0.0);
            let steps = (dt * 240.0).ceil().max(1.0) as usize;
            let inv_steps = 1.0 / steps as f32;
            let h = dt * inv_steps;
            let inv_dt = 1.0 / dt;
            for k in 0..steps {
                let f = (k + 1) as f32 * inv_steps;
                let mut vol = [(0.0f32, 0.0f32); 12];
                for i in 0..n {
                    let o = self.x[i] - self.before[i].lerp(self.aim[i], f);
                    self.off[i] = o;
                    let q = &mut vol[self.region[i] as usize];
                    let a = self.amp[i];
                    q.0 += o.dot(self.nrm[i]) * a;
                    q.1 += a;
                }
                for i in 0..n {
                    let o = self.off[i];
                    let mut near = Vec3::ZERO;
                    let mut c = 0.0f32;
                    for &l in &self.link[i] {
                        if l < u32::MAX - 1 {
                            near += self.off[l as usize];
                            c += 1.0;
                        }
                    }
                    let want = (self.aim[i] - self.before[i]) * inv_dt;
                    let w2 = self.w2[i];
                    let far = (o.length() * self.inv_reach[i]).min(2.4);
                    let q = vol[self.region[i] as usize];
                    // c is 0 for a soft point alone among firm ones
                    let a = -o * (w2 * (0.6 + 1.5 * far * far)) + (near / c.max(1.0) - o) * (w2 * 4.0) - (self.vel[i] - want) * self.damp[i] - self.nrm[i] * (q.0 / q.1.max(1e-6) * w2 * 0.8)
                        + (g - self.turn[i] * g);
                    self.vel[i] += a * h;
                }
                for i in 0..n {
                    self.x[i] += self.vel[i] * h;
                }
            }
            self.before.copy_from_slice(&self.aim);
        }
        for i in 0..n {
            let mut o = (self.x[i] - self.aim[i]) * self.amp[i];
            let l = o.length();
            let top = self.reach[i];
            if l > 1e-6 {
                o *= top * (l * self.inv_reach[i]).tanh() / l; // never past what the tissue allows
            }
            body[self.v[i] as usize] = self.aim[i] + o;
            self.shown[i] = self.aim[i] + o - self.shown[i];
        }
    }
    // the same for every point of the body: what lies on the flesh goes along with it
    pub fn moved(&self, nb: usize, out: &mut Vec<Vec3>) {
        out.clear();
        out.resize(nb, Vec3::ZERO);
        for (o, &v) in self.shown.iter().zip(&self.v) {
            out[v as usize] = *o;
        }
    }
    // a slider moved: the new tissue goes on swinging where the old one was
    pub fn carry_on(&mut self, old: Soft) {
        if old.ready && old.v == self.v {
            self.touch.carry_on(&old.touch);
            (self.x, self.vel, self.before, self.ready) = (old.x, old.vel, old.before, true);
        }
    }
    // how far each region is from where the skeleton alone would put it, at its farthest point, metres
    pub fn off(&self, with: &[Vec3], without: &[Vec3]) -> [f32; 6] {
        let mut o = [0.0f32; 6];
        for (i, &v) in self.v.iter().enumerate() {
            let k = self.region[i] as usize / 2;
            o[k] = o[k].max(with[v as usize].distance(without[v as usize]));
        }
        o
    }
    // the same for the swinging alone, and what `Touch::left` says of the dents
    pub fn swing(&self, body: &[Vec3]) -> [f32; 6] {
        let mut o = [0.0f32; 6];
        for (i, &v) in self.v.iter().enumerate() {
            let k = self.region[i] as usize / 2;
            o[k] = o[k].max(body[v as usize].distance(self.aim[i]));
        }
        o
    }
    pub fn pressed_by(&self, pose: &Pose, round: &touch::Around) -> String {
        self.touch.who(&self.region, &self.aim, &self.nrm, &self.turn, pose, round)
    }
    pub fn pressed(&self, pose: &Pose, round: &touch::Around) -> [(f32, f32, f32, usize); 6] {
        self.touch.left(&self.region, &self.aim, &self.nrm, &self.turn, pose, round)
    }
    // how much each point of the body gives, 0 to 1
    pub fn give(&self, nb: usize) -> Vec<f32> {
        let mut o = vec![0.0; nb];
        self.v.iter().zip(&self.reach).zip(&self.amp).for_each(|((v, r), a)| o[*v as usize] = (a * r / 0.035).min(1.0));
        o
    }
    pub fn count(&self) -> usize {
        self.v.len()
    }
}

// ---------------------------------------------------------------- refining (Catmull-Clark): tables for the GPU
pub struct Level {
    pub n: usize,
    pub start: Vec<u32>,       // n + 1
    pub ent: Vec<[u32; 2]>,    // point of the level before, weight as bits
    pub face: Vec<[u32; 4]>,
}
pub fn refine(face: &[[u32; 4]], nv: usize) -> Level {
    let mut edge: HashMap<(u32, u32), (u32, [u32; 2], u32)> = HashMap::with_capacity(face.len() * 2);
    let mut ends: Vec<(u32, u32)> = Vec::new();
    let ne0 = (nv + face.len()) as u32;
    for (fi, f) in face.iter().enumerate() {
        let f = around(f);
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            let key = (a.min(b), a.max(b));
            let e = edge.entry(key).or_insert_with(|| {
                ends.push(key);
                (ne0 + ends.len() as u32 - 1, [u32::MAX; 2], 0)
            });
            if e.2 < 2 {
                e.1[e.2 as usize] = fi as u32;
            }
            e.2 += 1;
        }
    }
    let n = nv + face.len() + ends.len();
    let mut rows: Vec<Vec<(u32, f32)>> = vec![Vec::new(); n];
    let add = |r: &mut Vec<(u32, f32)>, i: u32, w: f32| match r.iter_mut().find(|q| q.0 == i) {
        Some(q) => q.1 += w,
        None => r.push((i, w)),
    };
    let mut val = vec![0u32; nv]; // edges at a point
    let mut rim: Vec<Vec<u32>> = vec![Vec::new(); nv];
    for k in &ends {
        let e = &edge[k];
        val[k.0 as usize] += 1;
        val[k.1 as usize] += 1;
        if e.2 == 1 {
            rim[k.0 as usize].push(k.1);
            rim[k.1 as usize].push(k.0);
        }
        let r = &mut rows[e.0 as usize];
        if e.2 == 1 {
            add(r, k.0, 0.5);
            add(r, k.1, 0.5);
        } else {
            add(r, k.0, 0.25);
            add(r, k.1, 0.25);
            for f in e.1 {
                let f = around(&face[f as usize]);
                for c in f {
                    add(r, *c, 0.25 / f.len() as f32);
                }
            }
        }
    }
    for (fi, f) in face.iter().enumerate() {
        let f = around(f);
        for c in f {
            add(&mut rows[nv + fi], *c, 1.0 / f.len() as f32);
        }
    }
    for v in 0..nv {
        let m = val[v] as f32;
        if !rim[v].is_empty() {
            if rim[v].len() == 2 && val[v] > 2 {
                add(&mut rows[v], v as u32, 0.75);
                for q in rim[v].clone() {
                    add(&mut rows[v], q, 0.125);
                }
            } else {
                add(&mut rows[v], v as u32, 1.0);
            }
        } else {
            add(&mut rows[v], v as u32, (m - 3.0) / m + if m == 0.0 { 1.0 } else { 0.0 });
        }
    }
    // inside points: (F + 2R + (m - 3)P) / m
    for k in &ends {
        for (v, o) in [(k.0, k.1), (k.1, k.0)] {
            if rim[v as usize].is_empty() {
                let m = val[v as usize] as f32;
                add(&mut rows[v as usize], v, 1.0 / (m * m));
                add(&mut rows[v as usize], o, 1.0 / (m * m));
            }
        }
    }
    for f in face.iter().map(around) {
        for v in f {
            if rim[*v as usize].is_empty() {
                let m = val[*v as usize] as f32;
                for c in f {
                    add(&mut rows[*v as usize], *c, 1.0 / (f.len() as f32 * m * m));
                }
            }
        }
    }
    let mut out = Vec::with_capacity(face.len() * 4);
    for (fi, f) in face.iter().enumerate() {
        let f = around(f);
        let e = |k: usize| {
            let (a, b) = (f[k % f.len()], f[(k + 1) % f.len()]);
            edge[&(a.min(b), a.max(b))].0
        };
        for k in 0..f.len() {
            out.push([f[k], e(k), (nv + fi) as u32, e(k + f.len() - 1)]);
        }
    }
    let mut start = vec![0u32];
    let mut ent = Vec::new();
    for r in &rows {
        ent.extend(r.iter().map(|q| [q.0, q.1.to_bits()]));
        start.push(ent.len() as u32);
    }
    Level { n, start, ent, face: out }
}
impl Level {
    pub fn apply<const N: usize>(&self, p: &[[f32; N]]) -> Vec<[f32; N]> {
        (0..self.n)
            .map(|i| {
                let mut o = [0.0; N];
                for e in &self.ent[self.start[i] as usize..self.start[i + 1] as usize] {
                    for k in 0..N {
                        o[k] += p[e[0] as usize][k] * f32::from_bits(e[1]);
                    }
                }
                o
            })
            .collect()
    }
    // around each point: the pairs of neighbours whose cross products add up to its normal
    pub fn around(&self) -> (Vec<u32>, Vec<[u32; 2]>) {
        let mut c = vec![0u32; self.n + 1];
        for f in &self.face {
            for v in f {
                c[*v as usize + 1] += 1;
            }
        }
        for i in 0..self.n {
            c[i + 1] += c[i];
        }
        let mut at = c.clone();
        let mut ent = vec![[0u32; 2]; c[self.n] as usize];
        for f in &self.face {
            for k in 0..4 {
                let a = &mut at[f[k] as usize];
                ent[*a as usize] = [f[(k + 1) % 4], f[(k + 3) % 4]];
                *a += 1;
            }
        }
        (c, ent)
    }
}

#[cfg(test)]
mod fit_tests {
    use super::*;

    #[test]
    fn size_changes_projection_and_height_remains_adjustable() {
        needs!(Assets);
        let d = Data::load("assets/humans/body.bin");
        let mut r = d.recipe();
        let lift = d.sliders.iter().position(|s| s.group=="Chest shape" && s.name=="Lift").unwrap();
        let region = {
            let size = d.sliders.iter().find(|s| s.group=="Chest shape" && s.name=="Size").unwrap().pos[0];
            d.moves(d.names.iter().find(|n| *n.1 == size).unwrap().0)
        };
        assert!(!region.is_empty());
        let centre = |r: &Recipe| {
            let mesh = d.shape(r);
            let sum: f32 = region.iter().map(|(_,w)| w).sum();
            region.iter().map(|&(i,w)| mesh[i as usize]*w).sum::<Vec3>()/sum
        };
        for firmness in [0.1, 0.5, 0.9] {
            r.m[10] = firmness;
            r.s[lift] = 0.0;
            r.m[9] = 0.5;
            let base = centre(&r);
            r.m[9] = 1.0;
            let full = centre(&r);
            assert!(full.z > base.z && full.y > base.y-0.055, "{base:?} to {full:?}");
            r.s[lift] = 1.0;
            assert!(centre(&r).y > full.y+0.003);
            r.s[lift] = -1.0;
            assert!(centre(&r).y < full.y-0.003);
        }
    }
}

#[cfg(test)]
mod base_layer_tests {
    // near and far paint the same layer
    #[test]
    fn the_shader_has_the_same_numbers() {
        let w = include_str!("human.wgsl");
        let numbers = |name: &str| {
            let l = w.lines().find(|l| l.starts_with(&format!("const {name}:"))).unwrap();
            l[l.rfind('(').unwrap() + 1..l.rfind(')').unwrap()].split(',').map(|x| x.trim().parse::<f32>().unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(numbers("BASE_LAYER"), super::BASE_LAYER);
        assert_eq!(numbers("BASE_COLOUR"), super::BASE_COLOUR);
    }
}
