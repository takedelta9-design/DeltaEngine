// What the creator draws over its picture: grab points, skeleton, mesh, measuring tapes. Where the grab points sit, and how a tape is laid.
use crate::human::{Data, Rest};
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Mark {
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
}
pub const ROWS: usize = 16; // labels at most
pub const SHEET: (usize, usize) = (512, 24 * ROWS);
// what can be shown over the body
pub const SHOW: [&str; 6] = ["points", "parts", "soft", "wire", "bones", "sizes"];

pub fn dot(p: Vec3, size: f32, c: [f32; 4], behind: f32) -> Mark {
    Mark { a: p.extend(size).into(), b: [0.0; 4], c, d: [behind, 0.0, 0.0, 0.0] }
}
pub fn ring(p: Vec3, size: f32, c: [f32; 4]) -> Mark {
    Mark { a: p.extend(size).into(), b: [0.0, 0.0, 0.0, 1.0], c, d: [0.0; 4] }
}
pub fn line(p: Vec3, q: Vec3, size: f32, c: [f32; 4], behind: f32) -> Mark {
    Mark { a: p.extend(size).into(), b: q.extend(2.0).into(), c, d: [behind, 0.0, 0.0, 0.0] }
}

// ---------------------------------------------------------------- grab points
pub struct Handle {
    pub name: String,
    pub v: usize,
    pub part: usize,
    pub reach: f32, // metres of skin around it that come along
}
// name, place on the head as it was modelled, reach. Anything off the middle exists on both sides
const FACE: [(&str, [f32; 3], f32); 18] = [
    ("nose tip", [0.0, 0.692, 0.168], 0.016), ("chin", [0.0, 0.625, 0.147], 0.026), ("upper lip", [0.0, 0.666, 0.160], 0.012), ("lower lip", [0.0, 0.656, 0.157], 0.012),
    ("nose bridge", [0.0, 0.715, 0.156], 0.016), ("forehead", [0.0, 0.766, 0.153], 0.040), ("under the chin", [0.0, 0.600, 0.075], 0.028), ("jaw", [0.052, 0.643, 0.078], 0.034),
    ("cheekbone", [0.052, 0.702, 0.105], 0.026), ("cheek", [0.045, 0.672, 0.120], 0.026), ("mouth corner", [0.026, 0.661, 0.142], 0.014), ("nostril", [0.016, 0.690, 0.153], 0.010),
    ("brow", [0.034, 0.748, 0.142], 0.020), ("outer eye corner", [0.046, 0.729, 0.134], 0.011), ("inner eye corner", [0.016, 0.727, 0.139], 0.009), ("temple", [0.066, 0.745, 0.085], 0.030),
    ("ear", [0.085, 0.725, 0.020], 0.030), ("crown", [0.0, 0.870, 0.030], 0.070),
];
// name, two joints and how far between them, the way out to the skin, reach
const BODY: [(&str, &str, &str, f32, [f32; 3], f32); 20] = [
    ("neck", "neck01", "head", 0.4, [1.0, 0.0, 0.3], 0.045), ("throat", "neck01", "head", 0.5, [0.0, 0.0, 1.0], 0.040), ("shoulder", "upperarm01.L", "upperarm01.L", 0.0, [0.5, 1.0, 0.0], 0.070),
    ("upper chest", "spine01", "neck01", 0.4, [0.0, 0.0, 1.0], 0.090), ("ribs", "spine03", "spine02", 0.5, [1.0, 0.0, 0.2], 0.100), ("belly", "spine04", "spine03", 0.5, [0.0, 0.0, 1.0], 0.110),
    ("waist", "spine04", "spine03", 0.5, [1.0, 0.0, 0.0], 0.110), ("upper back", "spine02", "spine01", 0.5, [0.3, 0.0, -1.0], 0.110), ("lower back", "spine05", "spine04", 0.6, [0.0, 0.0, -1.0], 0.100),
    ("hip", "upperleg01.L", "upperleg01.L", 0.0, [1.0, 0.0, 0.0], 0.110), ("glutes", "upperleg01.L", "lowerleg01.L", 0.02, [0.0, 0.0, -1.0], 0.100), ("outer thigh", "upperleg01.L", "lowerleg01.L", 0.45, [1.0, 0.0, 0.0], 0.110),
    ("front of the thigh", "upperleg01.L", "lowerleg01.L", 0.55, [0.0, 0.0, 1.0], 0.110), ("knee", "lowerleg01.L", "lowerleg01.L", 0.0, [0.0, 0.0, 1.0], 0.060), ("calf", "lowerleg01.L", "foot.L", 0.28, [0.2, 0.0, -1.0], 0.090),
    ("ankle", "lowerleg01.L", "foot.L", 0.96, [1.0, 0.0, 0.0], 0.035), ("upper arm", "upperarm01.L", "lowerarm01.L", 0.55, [0.0, 0.0, 1.0], 0.070), ("elbow", "lowerarm01.L", "lowerarm01.L", 0.0, [0.0, 0.0, -1.0], 0.045),
    ("forearm", "lowerarm01.L", "wrist.L", 0.3, [0.0, 0.0, 1.0], 0.060), ("wrist", "lowerarm01.L", "wrist.L", 0.95, [0.0, 0.0, 1.0], 0.030),
];
pub fn handles(d: &Data, r: &Rest) -> Vec<Handle> {
    let mut o: Vec<Handle> = Vec::new();
    let mut put = |n: &str, v: usize, reach: f32| {
        let twin = d.twin(v);
        for (v, s) in if twin == v { vec![(v, "")] } else { vec![(v, if d.pos[v].x > 0.0 { "left " } else { "right " }), (twin, if d.pos[twin].x > 0.0 { "left " } else { "right " })] } {
            o.push(Handle { name: format!("{}{}", s, n), v, part: d.part_of(v), reach });
        }
    };
    for (n, at, reach) in FACE {
        put(n, d.nearest(Vec3::from(at)), reach);
    }
    for (n, a, b, t, way, reach) in BODY {
        let c = r.j[d.bone(a)].lerp(r.j[d.bone(b)], t);
        // from inside the limb outwards: the first skin on the way is its own
        if let Some((v, _)) = d.hit(&r.p[..d.nb], c, Vec3::from(way).normalize()) {
            put(n, if way[0] == 0.0 && c.x.abs() < 0.01 { d.middle(v) } else { v }, reach);
        }
    }
    o
}

// ---------------------------------------------------------------- measuring tapes
pub type On = (u32, u32, f32); // on the edge between two points, how far along: so a tape moves with the body
pub struct Tape {
    pub name: &'static str,
    pub cm: f32,
    pub line: Vec<[On; 2]>,
}
// where the plane through `at` cuts the skin that hangs on these bones. As long as a tape pulled tight round it
fn cut(d: &Data, r: &Rest, hang: &[bool], at: Vec3, dir: Vec3) -> (f32, Vec<[On; 2]>) {
    let mut o = Vec::new();
    let at_d = at.dot(dir);
    for f in d.face.iter().filter(|f| f.iter().all(|i| hang[*i as usize])) {
        let h = f.map(|i| r.p[i as usize].dot(dir) - at_d);
        let mut q = [(0u32, 0u32, 0.0f32); 4];
        let mut qn = 0usize;
        for k in 0..4 {
            let kn = (k + 1) & 3;
            let (a, b) = (h[k], h[kn]);
            if (a < 0.0) != (b < 0.0) {
                q[qn] = (f[k], f[kn], a / (a - b));
                qn += 1;
            }
        }
        if qn == 2 {
            o.push([q[0], q[1]]);
        }
    }
    let u = if dir.y.abs() > 0.8 { Vec3::X } else { Vec3::Z };
    let v = dir.cross(u).normalize();
    let u = v.cross(dir);
    let mut q: Vec<(f32, f32)> = o.iter().flatten().map(|e| r.p[e.0 as usize].lerp(r.p[e.1 as usize], e.2)).map(|p| (p.dot(u), p.dot(v))).collect();
    q.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut h: Vec<(f32, f32)> = Vec::with_capacity(q.len());
    let mut sum_half = |rev: bool| {
        h.clear();
        let n = q.len();
        for idx in 0..n {
            let p = q[if rev { n - 1 - idx } else { idx }];
            while h.len() > 1 && { let (a, b) = (h[h.len() - 2], h[h.len() - 1]); (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0 } {
                h.pop();
            }
            h.push(p);
        }
        h.windows(2).map(|w| { let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1); (dx * dx + dy * dy).sqrt() }).sum::<f32>()
    };
    ((sum_half(false) + sum_half(true)) * 100.0, o)
}
pub fn tapes(d: &Data, r: &Rest, hang: &[usize]) -> Vec<Tape> {
    let on = |l: &[&str]| -> Vec<bool> { hang.iter().map(|b| l.iter().any(|n| d.bones[*b].name.starts_with(n))).collect() };
    let j = |n: &str| r.j[d.bone(n)];
    let trunk = on(&["spine", "root", "pelvis", "breast", "clavicle", "shoulder", "upperleg"]);
    let best = |name, lo: f32, hi: f32, most: bool| {
        let all = (0..7).map(|i| cut(d, r, &trunk, Vec3::Y * (r.floor + r.height * (lo + (hi - lo) * i as f32 / 6.0)), Vec3::Y));
        let (cm, line) = all.reduce(|a, b| if (b.0 > a.0) == most { b } else { a }).unwrap();
        Tape { name, cm, line }
    };
    let limb = |name, a: &str, b: &str, t: f32, l: &[&str]| {
        let (p, q) = (j(a), j(b));
        let (cm, line) = cut(d, r, &on(l), p.lerp(q, t), (q - p).normalize());
        Tape { name, cm, line }
    };
    vec![
        best("chest", 0.70, 0.78, true),
        best("waist", 0.58, 0.68, false),
        best("hips", 0.47, 0.55, true),
        limb("neck", "neck01", "head", 0.45, &["neck", "head", "spine"]),
        limb("upper arm", "upperarm01.L", "lowerarm01.L", 0.5, &["upperarm01.L", "upperarm02.L", "shoulder01.L", "lowerarm01.L"]),
        limb("wrist", "lowerarm01.L", "wrist.L", 0.95, &["lowerarm01.L", "lowerarm02.L", "wrist.L"]),
        limb("thigh", "upperleg01.L", "lowerleg01.L", 0.30, &["upperleg01.L", "upperleg02.L"]),
        limb("calf", "lowerleg01.L", "foot.L", 0.28, &["lowerleg01.L", "lowerleg02.L"]),
    ]
}
