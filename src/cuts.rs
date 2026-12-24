// Garments cut and sewn from real patterns, by the workshop of Humanoit (tools/humanoit/garments.mjs writes them: assets/clothes/*.cut, *.tile).
// Seams, hems, pockets, folds and thickness are really there; the clothes this engine makes by itself (cloth.rs) are not seen when one of these
// is worn, but go on moving underneath and carry it along. What happens to a garment:
//   fitted   once for a body: the same garment is there for six bodies, point by point the same. It is mixed for this one from those, and what
//            this body has of its own beyond that moves the cloth over it (`Fitted::new`). Whatever is worn over something else is let out
//   worn     every picture: it goes with the bones and the flesh of the skin round it, and with the swing of the cloth underneath (`Fitted::place`)
use super::{Garment, Piece, Wardrobe, WEARS};
use crate::creator::human::{Data, Person, Pose, Rest};
use glam::{Mat3, Quat, Vec3};
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

const DIR: &str = "assets/clothes/";
const BODIES: usize = 6; // woman, man: thin, average, heavy
const TILE: u32 = 512;
// name, what moves it (cloth.rs, WEARS) and how that is cut, file
pub const CUTS: [(&str, &str, [f32; 4], f32, &str); 15] = [
    ("flannel shirt", "shirt", [0.92, 1.00, 0.45, 0.22], 0.0, "checkShirt"),
    ("long tee", "long sleeve", [0.80, 1.00, 0.68, 0.25], 0.0, "longTee"),
    ("band tee", "t-shirt", [0.80, 0.27, 0.62, 0.30], 0.0, "tourTee"),
    ("hoodie", "sweater", [0.88, 1.00, 0.28, 0.12], 0.8, "hoodie"),
    ("slouch knit", "sweater", [0.70, 1.00, 0.28, 0.60], 0.8, "knitCrew"),
    ("fitted knit", "sweater", [0.75, 1.00, 0.60, 0.12], 0.8, "sweater"),
    ("biker jacket", "jacket", [0.70, 1.00, 0.35, 0.55], 1.0, "motoJacket"),
    ("lace blouse", "blouse", [0.75, 0.95, 0.40, 0.50], 0.4, "laceTie"),
    ("slip dress", "dress", [0.30, 0.00, 0.60, 0.70], 0.4, "slipDress"),
    ("plaid dress", "dress", [0.25, 0.12, 0.60, 0.60], 0.2, "plaidDress"),
    ("plaid mini", "mini skirt", [0.10, 0.60, 0.75, 0.40], 0.2, "plaidMini"),
    ("cargo jeans", "wide trousers", [1.00, 0.50, 0.40, 0.45], 0.6, "cargo"),
    ("cut-offs", "shorts", [0.05, 0.45, 0.55, 0.45], 0.6, "cutoff"),
    ("lace-up boots", "", [0.0; 4], 0.0, "boots"),
    ("high tops", "", [0.0; 4], 0.0, "highTops"),
];
// what a piece of a garment is made of
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Region {
    relief: u32, // which tile, from 1; 0: none
    colour: u32,
    dye: [f32; 3],
    rough: f32,
    metal: f32,
    rx: f32, // how often a tile lies in a metre
    ry: f32,
    cx: f32,
    cy: f32,
    kind: f32, // woven, jersey, denim, leather, satin, wool, rib, lace, silk, hosiery, brushedKnit, washedTwill
}
struct Cut {
    n: usize,
    uv: Vec<[f32; 2]>, // in the pattern, metres
    deep: Vec<f32>,    // how much light folds and seams keep off
    region: Vec<f32>,
    regions: Vec<Region>,
    on: Vec<(Vec<Vec3>, Vec<Vec3>)>, // where its points are on each body, and which way they face
    tri: Vec<Vec<u32>>,              // close by, across the street
    near: Vec<Vec<(u32, f32)>>,      // the skin round each point
    over: Vec<bool>,                 // skin it lies over at all, however far off
    hide: Vec<bool>,                 // skin nobody sees, right under it
}
struct Lib {
    bodies: Vec<Vec<Vec3>>,
    tiles: Vec<u32>, // their names
    cuts: [OnceLock<Option<Cut>>; CUTS.len()],
}
fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        let f = std::fs::read(format!("{DIR}bodies.bin")).ok()?;
        let mut r = Read(f.strip_prefix(b"BOD1")?);
        let (many, n) = (r.word()? as usize, r.word()? as usize);
        let bodies: Vec<Vec<Vec3>> = (0..many).map(|_| r.points(n)).collect::<Option<_>>()?;
        let mut tiles: Vec<u32> = std::fs::read_dir(DIR).ok()?.flatten().filter_map(|e| u32::from_str_radix(e.file_name().to_str()?.strip_suffix(".tile")?, 16).ok()).collect();
        tiles.sort_unstable();
        (many == BODIES).then_some(Lib { bodies, tiles, cuts: [const { OnceLock::new() }; CUTS.len()] })
    }).as_ref()
}
struct Read<'a>(&'a [u8]);
impl Read<'_> {
    fn floats(&mut self, n: usize) -> Option<Vec<f32>> {
        let (a, b) = self.0.split_at_checked(n * 4)?;
        self.0 = b;
        Some(a.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
    }
    fn words(&mut self, n: usize) -> Option<Vec<u32>> {
        self.floats(n).map(|v| v.into_iter().map(f32::to_bits).collect())
    }
    fn word(&mut self) -> Option<u32> {
        Some(self.words(1)?[0])
    }
    fn points(&mut self, n: usize) -> Option<Vec<Vec3>> {
        Some(self.floats(n * 3)?.as_chunks::<3>().0.iter().map(|p| Vec3::from(*p)).collect())
    }
}
impl Lib {
    fn cut(&self, i: usize, d: &Data) -> Option<&Cut> {
        self.cuts[i].get_or_init(|| self.load(CUTS[i].4, CUTS[i].1, d)).as_ref()
    }
    fn load(&self, file: &str, by: &str, d: &Data) -> Option<Cut> {
        let f = std::fs::read(format!("{DIR}{file}.cut")).ok()?;
        let mut r = Read(f.strip_prefix(b"CUT1")?);
        let [n, bodies, regions, lods] = [r.word()?, r.word()?, r.word()?, r.word()?].map(|x| x as usize);
        let long = r.words(lods)?;
        let from = r.words(bodies)?;
        let tile = |id: u32| if id == 0 { 0 } else { self.tiles.binary_search(&id).map_or(0, |i| i as u32 + 1) };
        let regions = (0..regions).map(|_| {
            let w = r.words(12)?;
            let mut q: Region = bytemuck::cast(<[u32; 12]>::try_from(w).ok()?);
            (q.relief, q.colour) = (tile(q.relief), tile(q.colour));
            Some(q)
        }).collect::<Option<Vec<_>>>()?;
        let uv = r.floats(n * 2)?.as_chunks::<2>().0.to_vec();
        let (deep, region) = (r.floats(n)?, r.floats(n)?);
        let mut on = (0..bodies).map(|_| Some((r.points(n)?, r.points(n)?))).collect::<Option<Vec<_>>>()?;
        let tri = long.iter().map(|l| r.words(*l as usize)).collect::<Option<Vec<_>>>()?;
        if bodies != self.bodies.len() || tri.iter().flatten().any(|i| *i as usize >= n) {
            return None;
        }
        let near = around(&self.bodies[1], &on[1].0, 0.035, 1.5, 20);
        // where the pattern did not go together, what was cut for another body is moved onto this one
        for b in 0..bodies {
            let a = from[b] as usize;
            if a == b || a >= bodies {
                continue;
            }
            let (na, nb) = (facing(d, &self.bodies[a]), facing(d, &self.bodies[b]));
            for v in 0..n {
                let (p, q) = (on[a].0[v], on[a].1[v]);
                let (mut x, mut y) = (Vec3::ZERO, Vec3::ZERO);
                for &(s, w) in &near[v] {
                    let s = s as usize;
                    let t = Quat::from_rotation_arc(na[s], nb[s]);
                    x += (self.bodies[b][s] + t * (p - self.bodies[a][s])) * w;
                    y += t * q * w;
                }
                (on[b].0[v], on[b].1[v]) = (x, y.normalize_or(q));
            }
        }
        let body = &self.bodies[1];
        let off = outward(body, &facing(d, body), &on[1].0, &tri[0]);
        let mut over: Vec<bool> = off.iter().map(|o| *o < 0.25).collect();
        // legs show under a skirt when it swings, the neck in the opening of a hood
        let swings = by.contains("dress") || by.contains("skirt");
        let legs = by.contains("trousers") || by == "shorts";
        let shy = if swings { 0.035 } else if legs { 0.15 } else { 0.06 };
        let neck: Vec<bool> = (0..d.nb).map(|v| { let (b, w) = d.hung(v); let k = (0..4).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap(); let n = &d.bones[b[k] as usize].name; n.starts_with("neck") || n.starts_with("head") }).collect();
        let mut hide: Vec<bool> = off.iter().zip(&neck).map(|(o, n)| *o < shy && !n).collect();
        // (a fold of the skin looks at itself, not at the cloth)
        for k in 0..4 {
            over = spread(d, &over, k < 2);
        }
        let folds = if swings { 1 } else if legs { 5 } else { 2 }; // (legs are closed all round, up between them too)
        for k in 0..2 * folds + 2 {
            hide = spread(d, &hide, k < folds);
        }
        Some(Cut { n, uv, deep, region, regions, on, tri, near, over, hide })
    }
}
// which way the skin faces
fn facing(d: &Data, p: &[Vec3]) -> Vec<Vec3> {
    let mut n = vec![Vec3::ZERO; p.len()];
    for f in d.face.iter().map(|f| f.map(|i| i as usize)).filter(|f| f.iter().all(|i| *i < p.len())) {
        let q = (p[f[2]] - p[f[0]]).cross(p[f[3]] - p[f[1]]);
        f.iter().for_each(|i| n[*i] += q);
    }
    n.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}
// how far it is from every point of the skin straight out to the cloth
fn outward(p: &[Vec3], n: &[Vec3], x: &[Vec3], tri: &[u32]) -> Vec<f32> {
    const CELL: f32 = 0.04;
    let key = |v: Vec3| (v / CELL).floor().as_ivec3();
    let mut grid: std::collections::HashMap<glam::IVec3, Vec<[u32; 3]>> = Default::default();
    for t in tri.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| x[i as usize]);
        let (lo, hi) = (key(a.min(b).min(c)), key(a.max(b).max(c)));
        for i in lo.x..=hi.x {
            for j in lo.y..=hi.y {
                for k in lo.z..=hi.z {
                    grid.entry(glam::IVec3::new(i, j, k)).or_default().push(*t);
                }
            }
        }
    }
    p.iter().zip(n).map(|(p, n)| {
        let (from, mut best, mut last) = (*p - *n * 0.006, f32::MAX, glam::IVec3::MAX);
        for step in 0..52 {
            let s = step as f32 * 0.005;
            if s > best {
                break;
            }
            let c = key(from + *n * s);
            if c == last {
                continue;
            }
            last = c;
            for t in grid.get(&c).into_iter().flatten() {
                let [a, b, c] = t.map(|i| x[i as usize]);
                let (e, f) = (b - a, c - a);
                let h = n.cross(f);
                let k = e.dot(h);
                if k.abs() < 1e-12 {
                    continue;
                }
                let u = (from - a).dot(h) / k;
                let q = (from - a).cross(e);
                let (v, t) = (n.dot(q) / k, f.dot(q) / k);
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t >= 0.0 {
                    best = best.min(t);
                }
            }
        }
        best
    }).collect()
}
// how thick the soles are: the floor is that far below the feet
pub fn sole(shoes: usize, d: &Data) -> f32 {
    let low = |p: &[Vec3]| p.iter().fold(f32::MAX, |l, p| l.min(p.y));
    lib().and_then(|l| Some(low(&l.bodies[1]) - low(&l.cut(shoes, d)?.on[1].0))).unwrap_or(0.0).max(0.0)
}
// For every point q: the points p round it, nearer ones more, as far as `far` beyond `wide` times the way to the nearest
fn around(p: &[Vec3], q: &[Vec3], far: f32, wide: f32, most: usize) -> Vec<Vec<(u32, f32)>> {
    const CELL: f32 = 0.03;
    let key = |v: Vec3| (v / CELL).floor().as_ivec3();
    let mut grid: std::collections::HashMap<glam::IVec3, Vec<u32>> = Default::default();
    for (i, v) in p.iter().enumerate() {
        grid.entry(key(*v)).or_default().push(i as u32);
    }
    let mut found: Vec<(f32, u32)> = vec![];
    q.iter().map(|q| {
        let c = key(*q);
        found.clear();
        let mut least = f32::MAX;
        for r in 0i32..14 {
            if (r - 1) as f32 * CELL > least * wide + far {
                break;
            }
            for x in -r..=r {
                for y in -r..=r {
                    let step = if x.abs() == r || y.abs() == r { 1 } else { (2 * r).max(1) };
                    for z in (-r..=r).step_by(step as usize) {
                        for &i in grid.get(&(c + glam::IVec3::new(x, y, z))).into_iter().flatten() {
                            let d = p[i as usize].distance(*q);
                            least = least.min(d);
                            found.push((d, i));
                        }
                    }
                }
            }
        }
        let reach = least * wide + far;
        found.retain(|f| f.0 < reach);
        found.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        found.truncate(most);
        let mut o: Vec<(u32, f32)> = found.iter().map(|f| (f.1, (1.0 - (f.0 / reach).powi(2)).powi(2))).collect();
        let all: f32 = o.iter().map(|o| o.1).sum::<f32>().max(1e-9);
        o.iter_mut().for_each(|o| o.1 /= all);
        o
    }).collect()
}
// how the points a are turned to lie like b (both seen from their middles)
fn turned(pairs: &[(Vec3, Vec3)]) -> Quat {
    let k = 1.0 / pairs.len().max(1) as f32;
    let (a, b) = pairs.iter().fold((Vec3::ZERO, Vec3::ZERO), |s, p| (s.0 + p.0 * k, s.1 + p.1 * k));
    let mut q = Quat::IDENTITY;
    for _ in 0..40 {
        let (mut w, mut s) = (Vec3::ZERO, 0.0);
        for (x, y) in pairs {
            let x = q * (*x - a);
            w += x.cross(*y - b);
            s += x.dot(*y - b);
        }
        let w = w / s.abs().max(1e-9);
        if w.length() < 1e-5 {
            break;
        }
        q = (Quat::from_scaled_axis(w) * q).normalize();
    }
    q
}

pub struct Fitted {
    i: usize, // of CUTS
    pub piece: Option<usize>, // what moves it
    rest: Vec<Vec3>,
    nrm: Vec<Vec3>,
    out: Vec<Vec3>, // away from the skin
    gap: Vec<f32>,  // and how far off it
    bones: Vec<[(u8, f32); 6]>,
    flesh: Vec<[(u32, f32); 6]>,
    carry: Vec<[(u32, f32); 4]>, // points of what moves it
    pub hide: Vec<bool>,         // skin that nobody sees
    over: Vec<bool>,             // skin it lies over at all
    keep: Vec<bool>,             // points that are not deep under something else
    now: Vec<[f32; 6]>,
}
fn few<const N: usize, T: Copy + Default>(l: &mut [(T, f32)]) -> [(T, f32); N] {
    l.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    let mut o = [(T::default(), 0.0); N];
    o.iter_mut().zip(l.iter()).for_each(|(o, l)| *o = *l);
    let all: f32 = o.iter().map(|o| o.1).sum::<f32>().max(1e-9);
    o.iter_mut().for_each(|o| o.1 /= all);
    o
}
// one ring of skin more or less round what is marked
fn spread(d: &Data, m: &[bool], more: bool) -> Vec<bool> {
    (0..m.len()).map(|v| if m[v] == more { more } else { d.beside(v).iter().any(|i| (*i as usize) < m.len() && m[*i as usize] == more) == more }).collect()
}
// this body, and how it lies against the six the garments are cut for
struct Bodies {
    w: [f32; BODIES],
    of: Vec<Vec3>,
    turn: Vec<Quat>, // of every point of the skin
}
impl Bodies {
    fn new(l: &Lib, d: &Data, c: &Person, r: &Rest) -> Bodies {
        let (man, fat) = (c.base.m[0], c.base.m[3]);
        let k = [(1.0 - 2.0 * fat).max(0.0), 1.0 - (2.0 * fat - 1.0).abs(), (2.0 * fat - 1.0).max(0.0)];
        let w: [f32; BODIES] = std::array::from_fn(|i| if i < 3 { 1.0 - man } else { man } * k[i % 3]);
        let of: Vec<Vec3> = (0..d.nb).map(|v| (0..BODIES).map(|b| l.bodies[b][v] * w[b]).sum()).collect();
        let mut on = vec![vec![]; d.bones.len()];
        for v in 0..d.nb {
            let (b, w) = d.hung(v);
            let k = (0..4).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap();
            on[b[k] as usize].push((of[v], r.p[v]));
        }
        let mut bone: Vec<Option<Quat>> = on.iter().map(|p| (p.len() >= 12).then(|| turned(p))).collect();
        for b in 0..bone.len() {
            let mut a = b;
            while bone[a].is_none() && d.bones[a].parent != usize::MAX {
                a = d.bones[a].parent;
            }
            bone[b] = bone[a];
        }
        let turn = (0..d.nb).map(|v| {
            let (b, w) = d.hung(v);
            let first = bone[b[0] as usize].unwrap_or(Quat::IDENTITY);
            (0..4).fold(Quat::from_xyzw(0.0, 0.0, 0.0, 0.0), |s, k| { let q = bone[b[k] as usize].unwrap_or(Quat::IDENTITY); s + q * (w[k] * if q.dot(first) < 0.0 { -1.0 } else { 1.0 }) }).normalize()
        }).collect();
        Bodies { w, of, turn }
    }
}
// the faces of the skin round each of its points
fn round(d: &Data) -> &'static [Vec<u32>] {
    static OF: OnceLock<Vec<Vec<u32>>> = OnceLock::new();
    OF.get_or_init(|| {
        let mut of = vec![vec![]; d.nb];
        for (k, f) in d.face.iter().enumerate().filter(|(_, f)| f.iter().all(|i| (*i as usize) < d.nb)) {
            f.iter().for_each(|i| of[*i as usize].push(k as u32));
        }
        of
    })
}
// how far a point is off the skin, less than nothing inside it, and which way is out: from the nearest place on the faces round the points `near` it
fn off_skin(d: &Data, skin: &[Vec3], near: &[(u32, f32)], x: Vec3) -> (f32, Vec3) {
    let of = round(d);
    let mut at: Vec<u32> = near.iter().take(4).flat_map(|n| d.beside(n.0 as usize).iter().copied().chain([n.0])).filter(|i| (*i as usize) < d.nb).collect();
    at.sort_unstable();
    at.dedup();
    let mut faces: Vec<u32> = at.iter().flat_map(|i| of[*i as usize].iter().copied()).collect();
    faces.sort_unstable();
    faces.dedup();
    let (mut far, mut best) = (f32::MAX, (0.0, Vec3::Y));
    for f in faces {
        let q = d.face[f as usize].map(|i| skin[i as usize]);
        for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            let n = (t[1] - t[0]).cross(t[2] - t[0]);
            if n.length_squared() < 1e-16 {
                continue;
            }
            let n = n.normalize();
            let flat = x - n * (x - t[0]).dot(n);
            let edge = |k: usize| {
                let (a, e) = (t[k], t[(k + 1) % 3] - t[k]);
                a + e * ((x - a).dot(e) / e.length_squared().max(1e-12)).clamp(0.0, 1.0)
            };
            let on = if (0..3).all(|k| (t[(k + 1) % 3] - t[k]).cross(flat - t[k]).dot(n) >= 0.0) { flat } else { (0..3).map(edge).min_by(|a, b| a.distance_squared(x).total_cmp(&b.distance_squared(x))).unwrap() };
            let way = on.distance(x);
            if way < far - 1e-6 {
                far = way;
                best = if (x - on).dot(n) < 0.0 { (-way, (on - x).normalize_or(n)) } else { (way, (x - on).normalize_or(n)) };
            }
        }
    }
    best
}

impl Fitted {
    // `high`: how far off the skin the uppermost thing worn so far is, point by point of the skin. It goes on top of that, and is then the uppermost
    fn new(l: &Lib, i: usize, d: &Data, r: &Rest, b: &Bodies, high: &mut [f32], piece: Option<(usize, &Piece)>) -> Option<Fitted> {
        let cut = l.cut(i, d)?;
        let mix = |v: usize, n: bool| (0..BODIES).map(|k| if n { cut.on[k].1[v] } else { cut.on[k].0[v] } * b.w[k]).sum::<Vec3>();
        let n = cut.n;
        let (mut rest, mut nrm, mut out) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
        let (mut bones, mut flesh) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for v in 0..n {
            let (p, q) = (mix(v, false), mix(v, true));
            let (mut x, mut y, mut o) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
            let mut hung: Vec<(u8, f32)> = Vec::with_capacity(8);
            for &(s, w) in &cut.near[v] {
                let s = s as usize;
                x += (r.p[s] + b.turn[s] * (p - b.of[s])) * w;
                y += b.turn[s] * q * w;
                o += r.n[s] * w;
                let (bi, bw) = d.hung(s);
                for k in 0..4 {
                    if bw[k] > 0.0 {
                        match hung.iter_mut().find(|h| h.0 == bi[k]) {
                            Some(h) => h.1 += bw[k] * w,
                            None => hung.push((bi[k], bw[k] * w)),
                        }
                    }
                }
            }
            rest.push(x);
            nrm.push(y.normalize_or(Vec3::Y));
            out.push(o.normalize_or(y.normalize_or(Vec3::Y)));
            bones.push(few(&mut hung));
            flesh.push(few(&mut cut.near[v].clone()));
        }
        // over what is worn below: let out as far as that is thick, all of its own layers alike
        let off = |x: Vec3, v: usize| -> f32 { cut.near[v].iter().map(|&(s, w)| (x - r.p[s as usize]).dot(r.n[s as usize]) * w).sum() };
        // out of the skin, where this person's body bulges further than the six do: the cloth round it goes along, then point by point
        let mut deep = vec![0.0f32; d.nb];
        for v in (0..n).filter(|v| off(rest[*v], *v) < 0.006) { // (further in would be the other side of a fold)
            let g = off_skin(d, &r.p, &cut.near[v], rest[v]).0;
            for &(s, _) in cut.near[v].iter().take(3).filter(|_| g < 0.001) {
                deep[s as usize] = deep[s as usize].max((0.002 - g).min(0.03));
            }
        }
        if deep.iter().any(|x| *x > 0.0) {
            for _ in 0..2 {
                let was = deep.clone();
                for v in 0..d.nb {
                    let l = d.beside(v);
                    let mean = l.iter().filter(|i| (**i as usize) < d.nb).map(|i| was[*i as usize]).sum::<f32>() / l.len().max(1) as f32;
                    deep[v] = was[v].max(mean);
                }
            }
            for v in 0..n {
                let push: f32 = cut.near[v].iter().map(|&(s, w)| deep[s as usize] * w).sum();
                if push > 0.0 {
                    rest[v] += out[v] * push;
                    for _ in 0..3 {
                        let (g, way) = off_skin(d, &r.p, &cut.near[v], rest[v]);
                        if g >= 0.0005 {
                            break;
                        }
                        rest[v] += way * (0.0005 - g).min(0.03);
                    }
                }
            }
        }
        let mut least = vec![f32::MAX; d.nb];
        let mut most = vec![0.0f32; d.nb];
        for v in 0..n {
            for &(s, _) in cut.near[v].iter().take(3) {
                least[s as usize] = least[s as usize].min(off(rest[v], v));
            }
        }
        let mut need: Vec<f32> = (0..d.nb).map(|v| if least[v] < 1.0 && high[v] > 0.0 { (high[v] + 0.003 - least[v]).max(0.0) } else { 0.0 }).collect();
        for _ in 0..3 {
            let was = need.clone();
            for v in 0..d.nb {
                let l = d.beside(v);
                let mean = l.iter().filter(|i| (**i as usize) < d.nb).map(|i| was[*i as usize]).sum::<f32>() / l.len().max(1) as f32;
                need[v] = was[v].max(mean);
            }
        }
        let mut gap = Vec::with_capacity(n);
        for v in 0..n {
            let push: f32 = cut.near[v].iter().map(|&(s, w)| need[s as usize] * w).sum();
            rest[v] += out[v] * push;
            let g = off(rest[v], v);
            gap.push(g);
            for &(s, _) in cut.near[v].iter().take(3) {
                most[s as usize] = most[s as usize].max(g);
            }
        }
        for v in 0..d.nb {
            high[v] = high[v].max(most[v]);
        }
        // (small places it is not nearest to, in folds of the skin, are covered all the same)
        let carry = match piece {
            Some((_, p)) => {
                let near = around(&p.rest, &rest, 0.03, 1.4, 12);
                near.into_iter().map(|mut l| few(&mut l)).collect()
            }
            None => vec![],
        };
        Some(Fitted { i, piece: piece.map(|p| p.0), rest, nrm, out, gap, bones, flesh, carry, hide: cut.hide.clone(), over: cut.over.clone(), keep: vec![true; n], now: vec![[0.0; 6]; n] })
    }
    // where it is now. `off`: how far flesh and everything else have moved each point of the skin from where the bones alone would have it
    fn place(&mut self, pose: &Pose, r: &Rest, off: &[Vec3], sway: &[Vec3], n: usize) {
        let m: Vec<(Mat3, Vec3)> = (0..pose.r.len()).map(|b| { let q = Mat3::from_quat(pose.r[b]); (q, pose.t[b] - q * r.j[b]) }).collect();
        for v in 0..n {
            let (mut a, mut t) = (Mat3::ZERO, Vec3::ZERO);
            for &(b, w) in self.bones[v].iter().filter(|b| b.1 > 0.0) {
                let (q, s) = &m[b as usize];
                a += *q * w;
                t += *s * w;
            }
            let mut p = a * self.rest[v] + t;
            for &(s, w) in &self.flesh[v] {
                p += off[s as usize] * w;
            }
            if !sway.is_empty() && !self.carry.is_empty() {
                let mut s: Vec3 = self.carry[v].iter().map(|&(i, w)| sway[i as usize] * w).sum();
                // it swings away from the skin, never into it
                let o = a * self.out[v];
                s -= o * (s.dot(o) + (self.gap[v] - 0.002).max(0.0)).min(0.0);
                p += s;
            }
            let q = (a * self.nrm[v]).normalize_or(self.nrm[v]);
            self.now[v] = [p.x, p.y, p.z, q.x, q.y, q.z];
        }
    }
}

// what of these somebody wears
#[derive(Default)]
pub struct Rack {
    pub shoes: Option<usize>, // of CUTS
    pub on: Vec<Fitted>,
    want: Vec<(usize, Option<usize>)>,
    made: u32,
    off: Vec<Vec3>,
    bones: Vec<Vec3>,
    pub changed: Cell<u32>,
}
// worn open: only ever over a top, as what goes over everything
const OPEN: [&str; 2] = ["flannel shirt", "biker jacket"];
pub fn by_name(name: &str) -> Option<usize> {
    CUTS.iter().position(|c| c.0 == name)
}
// has humanoit.bat made it?
fn there(i: usize) -> bool {
    lib().is_some() && std::path::Path::new(&format!("{DIR}{}.cut", CUTS[i].4)).exists()
}
// those that can be worn on a layer, and shoes: number and name
pub fn choice(layer: Option<usize>) -> Vec<(usize, &'static str)> {
    CUTS.iter().enumerate().filter(|(i, c)| match layer {
        Some(l) => there(*i) && cage(c.0, l).is_some(),
        None => c.1.is_empty() && there(*i),
    }).map(|(i, c)| (i, c.0)).collect()
}
// what moves a garment that is worn on this layer
pub fn cage(name: &str, layer: usize) -> Option<Garment> {
    let i = by_name(name)?;
    let (_, base, k, cloth, _) = CUTS[i];
    if OPEN.contains(&name) != (layer == 2) {
        return None;
    }
    let wear = WEARS.iter().position(|w| w.0 == base && w.1 == usize::from(layer == 1))?;
    let mut g = Garment::template(wear, layer);
    g.k[..4].copy_from_slice(&k);
    (g.k[7], g.cut) = (cloth, if there(i) { i as u8 + 1 } else { 0 });
    Some(g)
}
impl Rack {
    // is this garment seen, and not what moves it?
    pub fn shows(&self, cut: u8) -> bool {
        cut > 0 && self.on.iter().any(|f| f.i + 1 == cut as usize)
    }
}
impl Wardrobe {
    // What is worn open needs something under it
    pub(super) fn under_open(&mut self) {
        if self.worn[0].is_none() && self.worn[2].is_some_and(|g| g.cut > 0 && OPEN.contains(&g.name())) {
            self.worn[0] = cage("long tee", 0).or_else(|| Garment::parse(0, "t-shirt"));
        }
    }
    // How much of the chest and of the hips no garment lies over, 0 to 1. What cannot be told (nothing real is worn there) counts as bare,
    // unless one of the clothes the engine makes by itself is worn there
    pub fn bare(&self, d: &Data) -> [f32; 2] {
        // (0 to 5: SOFT of human.rs)
        let part = |soft: &[usize]| -> Vec<usize> { (0..d.nb).filter(|v| soft.iter().any(|k| d.softness(*v)[*k] > 0.4)).collect() };
        let bones = [d.bone("root") as u8, d.bone("pelvis.L") as u8, d.bone("pelvis.R") as u8];
        let hips = || -> Vec<usize> { (0..d.nb).filter(|v| { let (i, w) = d.hung(*v); (0..4).filter(|k| bones.contains(&i[*k])).map(|k| w[k]).sum::<f32>() > 0.35 }).collect() };
        let made = |top: bool| self.pieces.iter().any(|p| p.g.cut == 0 && if top { p.g.kind() == 0 } else { p.g.kind() != 0 });
        let share = |l: Vec<usize>| if l.is_empty() { 1.0 } else { l.iter().filter(|v| !self.rack.on.iter().any(|f| f.over[**v])).count() as f32 / l.len() as f32 };
        [if made(true) { 0.0 } else { share(part(&[2])) }, if made(false) { 0.0 } else { share(part(&[1])).max(share(hips())) }]
    }
    // after everything else has found its place (cloth.rs, step)
    pub(super) fn wear_cuts(&mut self, s: &crate::creator::Scene) {
        let mut want: Vec<(usize, Option<usize>)> = self.rack.shoes.map(|i| (i, None)).into_iter().collect();
        // (a dress has two pieces under it: bodice and skirt)
        want.extend(self.pieces.iter().enumerate().filter(|(_, p)| p.g.cut > 0 && p.g.wear != WEARS.len() - 1).map(|(k, p)| (p.g.cut as usize - 1, Some(k))));
        if want.is_empty() && self.rack.on.is_empty() {
            return;
        }
        let Some(l) = lib() else { return };
        let d = &s.d;
        let mut rack = std::mem::take(&mut self.rack);
        if rack.want != want || rack.made != s.made {
            let b = Bodies::new(l, d, &s.c, &s.rest);
            let mut high = vec![0.0; d.nb];
            rack.on = want.iter().filter_map(|&(i, p)| Fitted::new(l, i, d, &s.rest, &b, &mut high, p.map(|k| (k, &self.pieces[k])))).collect();
            // what lies deep under something else is not drawn: it could only come through
            for k in 0..rack.on.len() {
                let (a, over) = rack.on.split_at_mut(k + 1);
                let mut deep = vec![false; d.nb];
                over.iter().for_each(|o| deep.iter_mut().zip(&o.hide).for_each(|(a, b)| *a |= *b));
                let near = &l.cut(a[k].i, d).unwrap().near;
                a[k].keep.iter_mut().zip(near).for_each(|(o, n)| *o = !deep[n[0].0 as usize]);
            }
            (rack.want, rack.made) = (want, s.made);
            rack.changed.set(super::next_change());
            self.hide_new.set(true);
        }
        d.skin(&s.rest, &s.pose, &mut rack.bones);
        rack.off.clear();
        rack.off.extend(s.body[..d.nb].iter().zip(&rack.bones).map(|(a, b)| *a - *b));
        for f in &mut rack.on {
            let sway: &[Vec3] = f.piece.map_or(&[], |k| &self.pieces[k].sway);
            let n = f.rest.len();
            f.place(&s.pose, &s.rest, &rack.off, sway, n);
        }
        self.rack = rack;
    }
}

// ---------------------------------------------------------------- drawing (cuts.wgsl, after cloth.wgsl)
#[derive(Clone)]
struct Shared {
    pipe: wgpu::RenderPipeline,
    sun: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    tiles: wgpu::TextureView,
    sampler: wgpu::Sampler,
}
#[derive(Default)]
pub struct Draw {
    shared: Option<Shared>,
    now: RefCell<Option<wgpu::Buffer>>,
    before: RefCell<(Vec<[f32; 3]>, Option<wgpu::Buffer>)>, // where the points were in the last picture (trail.rs)
    fixed: RefCell<Option<(wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup)>>,
    n: Cell<u32>,
    seen: Cell<u32>,
    all: RefCell<Vec<[f32; 6]>>,
}
// the tiles, each with its smaller copies
fn tiles(dv: &wgpu::Device, q: &wgpu::Queue, names: &[u32]) -> wgpu::TextureView {
    let levels = TILE.ilog2() + 1;
    let t = dv.create_texture(&wgpu::TextureDescriptor {
        label: Some("fabrics"),
        size: wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: names.len().max(1) as u32 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (z, id) in names.iter().enumerate() {
        let Ok(mut px) = std::fs::read(format!("{DIR}{id:08x}.tile")) else { continue };
        if px.len() != (TILE * TILE * 4) as usize {
            continue;
        }
        let mut size = TILE;
        for level in 0..levels {
            q.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 4), rows_per_image: Some(size) },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            );
            let half = (size / 2).max(1);
            let w = size as usize;
            px = (0..half * half).flat_map(|i| {
                let (x, y) = ((i % half) as usize * 2, (i / half) as usize * 2);
                let px = &px;
                (0..4).map(move |c| ([(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| px[4 * (((y + b) % w) * w + (x + a) % w) + c] as u32).sum::<u32>() / 4) as u8)
            }).collect();
            size = half;
        }
    }
    t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}
impl Draw {
    pub fn new(dv: &wgpu::Device, q: &wgpu::Queue, m: &wgpu::ShaderModule, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool) -> Draw {
        use crate::pipes::Keeps;
        let Some(l) = lib() else { return Draw::default() };
        let vis = wgpu::ShaderStages::FRAGMENT;
        let layout = dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cuts"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("cuts"), bind_group_layouts: &[Some(g0), None, None, Some(&layout)], immediate_size: 0 });
        let now = wgpu::VertexBufferLayout { array_stride: 24, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3] };
        let fixed = wgpu::VertexBufferLayout { array_stride: 28, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![2 => Float32x3, 3 => Float32x4] };
        let pipe = |vs: &str, fs: Option<&str>, shadow: bool| {
            let t = Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL });
            let targets = [t.clone(), t.clone(), t];
            let cmp = if reverse_z && !shadow { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual };
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(now.clone()), Some(fixed.clone())] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { 4 }, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module: m, entry_point: Some(f), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = dv.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fabrics"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Draw { shared: Some(Shared { pipe: pipe("vs_ready", Some("fs_ready"), false), sun: pipe("vs_ready_sun", None, true), layout, tiles: tiles(dv, q, &l.tiles), sampler }), seen: Cell::new(u32::MAX), ..Default::default() }
    }
    pub fn clone_shared(&self) -> Draw {
        Draw { shared: self.shared.clone(), seen: Cell::new(u32::MAX), ..Default::default() }
    }
    pub fn ready(&self, dv: &wgpu::Device, q: &wgpu::Queue, w: &Wardrobe) {
        use wgpu::util::DeviceExt;
        let (Some(s), Some(l)) = (&self.shared, lib()) else { return };
        if w.rack.on.is_empty() {
            self.n.set(0);
            return;
        }
        let new = self.seen.replace(w.rack.changed.get()) != w.rack.changed.get();
        if new {
            let (mut v, mut ix, mut regions): (Vec<[f32; 7]>, Vec<u32>, Vec<Region>) = Default::default();
            for f in &w.rack.on {
                let (c, from, first) = (l.cuts[f.i].get().unwrap().as_ref().unwrap(), v.len() as u32, regions.len() as f32);
                v.extend((0..c.n).map(|i| [f.rest[i].x, f.rest[i].y, f.rest[i].z, c.uv[i][0], c.uv[i][1], c.deep[i], c.region[i] + first]));
                ix.extend(c.tri[0].as_chunks::<3>().0.iter().filter(|t| t.iter().any(|i| f.keep[*i as usize])).flatten().map(|i| i + from));
                regions.extend(&c.regions);
            }
            let buf = |b: &[u8], usage| dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cuts"), contents: b, usage });
            let table = buf(bytemuck::cast_slice(&regions), wgpu::BufferUsages::STORAGE);
            let bg = dv.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cuts"),
                layout: &s.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 2, resource: table.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&s.tiles) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&s.sampler) },
                ],
            });
            self.n.set(ix.len() as u32);
            *self.fixed.borrow_mut() = Some((buf(bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX), buf(bytemuck::cast_slice(&ix), wgpu::BufferUsages::INDEX), bg));
        }
        let mut all = self.all.borrow_mut();
        all.clear();
        w.rack.on.iter().for_each(|f| all.extend_from_slice(&f.now));
        let size = all.len() as u64 * 24;
        let mut now = self.now.borrow_mut();
        if now.as_ref().is_none_or(|b| b.size() < size) {
            *now = Some(dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cuts now"), size, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        q.write_buffer(now.as_ref().unwrap(), 0, bytemuck::cast_slice(&all));
        // put on afresh or put somewhere else: no place before this one
        let at: Vec<[f32; 3]> = all.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let mut was = self.before.borrow_mut();
        let same = !new && was.0.len() == at.len() && Vec3::from(was.0[0]).distance_squared(at[0].into()) < 2.25;
        if was.1.as_ref().is_none_or(|b| b.size() < size / 2) {
            was.1 = Some(dv.create_buffer(&wgpu::BufferDescriptor { label: Some("cuts before"), size: size / 2, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        q.write_buffer(was.1.as_ref().unwrap(), 0, bytemuck::cast_slice(if same { &was.0 } else { &at }));
        was.0 = at;
    }
    pub fn show_trail(&self, p: &mut wgpu::RenderPass) {
        let (now, was, fixed) = (self.now.borrow(), self.before.borrow(), self.fixed.borrow());
        let (Some(now), Some(was), Some(f), n @ 1..) = (now.as_ref(), was.1.as_ref(), fixed.as_ref(), self.n.get()) else { return };
        p.set_vertex_buffer(0, now.slice(..));
        p.set_vertex_buffer(1, was.slice(..));
        p.set_index_buffer(f.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
    pub fn show(&self, p: &mut wgpu::RenderPass, shadow: bool) {
        let (now, fixed) = (self.now.borrow(), self.fixed.borrow());
        let (Some(s), Some(now), Some(f), n @ 1..) = (&self.shared, now.as_ref(), fixed.as_ref(), self.n.get()) else { return };
        p.set_pipeline(if shadow { &s.sun } else { &s.pipe });
        p.set_bind_group(3, &f.2, &[]);
        p.set_vertex_buffer(0, now.slice(..));
        p.set_vertex_buffer(1, f.0.slice(..));
        p.set_index_buffer(f.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys_test::Try;

    // Every garment on six builds: none of it lies in the skin, each sits over the one below, and nobody is left half dressed
    #[test]
    fn cut_garments_fit_thin_women() {
        fits(0.0, 0.1, 0.4)
    }
    #[test]
    fn cut_garments_fit_women() {
        fits(0.0, 0.5, 0.5)
    }
    #[test]
    fn cut_garments_fit_heavy_women() {
        fits(0.0, 1.25, 0.3)
    }
    #[test]
    fn cut_garments_fit_thin_men() {
        fits(1.0, 0.1, 0.4)
    }
    #[test]
    fn cut_garments_fit_men() {
        fits(1.0, 0.5, 0.9)
    }
    #[test]
    fn cut_garments_fit_heavy_men() {
        fits(1.0, 1.25, 0.5)
    }
    fn fits(sex: f32, weight: f32, muscle: f32) {
        needs!(Assets);
        if lib().is_none() {
            return println!("SKIPPED: no {DIR} (humanoit.bat makes it)");
        }
        let mut t = Try::new();
        t.begin("cut garments");
        let mut bad = vec![];
        (t.sc.c.base.m[0], t.sc.c.base.m[3], t.sc.c.base.m[2]) = (sex, weight, muscle);
        t.sc.cloth.read("shoes", "lace-up boots");
        t.sc.reshape();
        for (top, bottom, outer) in [("long tee", "cargo jeans", "flannel shirt"), ("band tee", "cut-offs", "biker jacket"), ("hoodie", "cargo jeans", ""), ("slouch knit", "cargo jeans", ""), ("fitted knit", "cut-offs", ""), ("lace blouse", "cargo jeans", ""), ("slip dress", "cut-offs", ""), ("plaid dress", "cut-offs", "")] {
            t.sc.cloth.read("top", top);
            t.sc.cloth.read("bottom", bottom);
            t.sc.cloth.read("outer", outer);
            (0..3).for_each(|_| t.go(glam::Vec2::ZERO, None, 1, 1.0 / 60.0));
            let s = &t.sc;
            let who = format!("{top}, {bottom}, {outer}; sex {sex}, weight {weight}");
            assert_eq!(s.cloth.rack.on.len(), 3 + !outer.is_empty() as usize, "{who}");
            for f in &s.cloth.rack.on {
                let near = &lib().unwrap().cut(f.i, &s.d).unwrap().near;
                let off: Vec<f32> = (0..f.rest.len()).map(|v| off_skin(&s.d, &s.rest.p, &near[v], f.rest[v]).0).collect();
                // where the skin is drawn it would be seen; in folds of the skin that nobody sees a little may stay
                let drawn = |v: usize| near[v].iter().take(3).any(|n| !s.cloth.rack.on.iter().any(|f| f.hide[n.0 as usize]));
                let share = |seen: bool| (0..off.len()).filter(|v| off[*v] < -0.003 && f.keep[*v] && (!seen || drawn(*v))).count() as f32 / off.len() as f32 * 100.0;
                let (all, seen) = (share(false), share(true));
                println!("{who}: {}: {all:.2} % in the skin, {seen:.2} % where it is drawn", CUTS[f.i].0);
                if all > 1.0 || seen > 0.1 {
                    let deepest = (0..off.len()).filter(|v| f.keep[*v] && (all > 1.0 || drawn(*v))).min_by(|a, b| off[*a].total_cmp(&off[*b])).unwrap();
                    bad.push(format!("{who}: {}: {all:.2} % lies in the skin, {seen:.2} % where it is drawn; {:.0} mm at {:.2}", CUTS[f.i].0, off[deepest] * -1000.0, f.rest[deepest]));
                }
                assert!(f.now.iter().flatten().all(|x| x.is_finite()), "{who}: {}", CUTS[f.i].0);
            }
            // skin is left out only where one of them lies over it: a bare waist or shoulder has no holes
            let holes = (0..s.d.nb).filter(|v| s.cloth.hide.get(*v).copied().unwrap_or(false) && !s.cloth.rack.on.iter().any(|f| f.hide[*v])).count();
            assert_eq!(holes, 0, "{who}: points of skin left out that nothing covers");
            let [chest, hips] = s.cloth.bare(&s.d);
            assert!(chest < 0.25 && hips < 0.05, "{who}: chest {chest:.2} and hips {hips:.2} bare");
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        if weight != 0.5 {
            return;
        }
        // open at the front: a top goes under it by itself
        t.sc.cloth.read("top", "none");
        t.sc.cloth.read("outer", "flannel shirt");
        (0..3).for_each(|_| t.go(glam::Vec2::ZERO, None, 1, 1.0 / 60.0));
        assert!(t.sc.cloth.bare(&t.sc.d)[0] < 0.05, "an open shirt over nothing");
        t.sc.cloth.read("outer", "none");
        t.sc.cloth.read("top", "none");
        (0..3).for_each(|_| t.go(glam::Vec2::ZERO, None, 1, 1.0 / 60.0));
        assert!(t.sc.cloth.bare(&t.sc.d)[0] > 0.9, "the count sees who wears no top");
        // loaded where humanoit.bat has not made them: the drawn garment under it, never nothing
        for (k, c) in CUTS.iter().enumerate().filter(|(_, c)| !c.1.is_empty()) {
            let layer = if OPEN.contains(&c.0) { 2 } else { usize::from(WEARS.iter().any(|w| w.0 == c.1 && w.1 == 1)) };
            let g = cage(c.0, layer).unwrap();
            assert!(g.cut as usize == k + 1 && WEARS[g.wear].0 == c.1, "{}", c.0);
        }
        // and it is kept
        t.sc.cloth.read("top", "hoodie");
        let kept = t.sc.cloth.text();
        assert!(kept.contains("cloth.top hoodie;") && kept.contains("cloth.shoes lace-up boots"), "{kept}");
    }
}
