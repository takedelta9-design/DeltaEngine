// Branches that break. From every scanned branch (kind 1 of props.bin) come the two halves at three places along it, cut through with a
// splintered face and closed with bare wood. They are meshes like the others and follow after them, so whatever draws, shades, saves and picks up
// a thing from the forest knows them already; nothing grows out of them (Props::new counts the kinds before they are added).
use super::Grown;
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::OnceLock;

const AT: [f32; 3] = [0.34, 0.50, 0.66]; // where along it
const BARE: (u8, Vec2) = (3, Vec2::new(0.432, 0.480)); // the second log's scan shows wood without bark there, its grain upright
const ROW: usize = 48; // bytes of a mesh in the table: tools/props_mesh.py
const VERT: usize = 28;

// what has to be known of a mesh to carry it
#[derive(Clone, Copy, Debug, Default)]
pub struct Form {
    pub lo: Vec3,
    pub hi: Vec3,
    pub r: f32,     // around the middle of that box
    pub solid: f32, // how much of it there is
    pub grip: Vec3, // where a hand gets round it, from its middle, and how thick it is there
    pub thick: f32,
}
// the corners of its triangles, three by three
pub fn form(pts: &[Vec3]) -> Form {
    let (lo, hi) = pts.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let c = (lo + hi) * 0.5;
    let r = pts.iter().map(|p| (*p - c).length()).fold(0.0, f32::max);
    // the sum over its triangles, as if it were closed
    let solid = pts.chunks(3).filter(|t| t.len() == 3).map(|t| (t[0] - c).dot((t[1] - c).cross(t[2] - c))).sum::<f32>().abs() / 6.0;
    // a hand goes round the middle of it: of the points there, the one that has most others around it
    let (size, along) = (hi - lo, if hi.x - lo.x > hi.z - lo.z { Vec3::X } else { Vec3::Z });
    let long = size.dot(along);
    let there: Vec<Vec3> = pts.iter().map(|p| *p - c).filter(|p| p.dot(along).abs() < long * 0.04).map(|p| p - along * p.dot(along)).collect();
    let near = |q: Vec3| there.iter().filter(move |p| p.distance(q) < long * 0.035).copied();
    let best = there.iter().step_by((there.len() / 60).max(1)).copied().max_by_key(|q| near(*q).count()).unwrap_or_default();
    let k = near(best).count().max(1) as f32;
    let grip = near(best).sum::<Vec3>() / k;
    let thick = near(grip).map(|p| p.distance(grip)).sum::<f32>() / near(grip).count().max(1) as f32;
    Form { lo, hi, r, solid, grip, thick }
}

// One half of a branch: of which mesh, and which half of which cut
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    of: u32,
    part: u32, // twice the cut, and one more for the half farther along
    pub form: Form,
}
impl Piece {
    // how far along the branch the cut is, 0..1
    pub fn end(&self) -> f32 {
        AT[self.part as usize / 2]
    }
    // the same piece of a branch that grew like this, and half its size
    pub fn grown(&self, mesh: u32, whole: &Grown) -> (Grown, Vec3) {
        let (f, s) = (&self.form, whole.scale);
        let g = Grown { mesh, mid: (f.lo + f.hi) * 0.5 * s, solid: f.solid * s * s * s, grip: (f.grip * s, (f.thick * s).clamp(0.010, 0.035)), ..*whole };
        (g, ((f.hi - f.lo) * 0.5 * s).max(Vec3::splat(0.03)))
    }
}
static KNOWN: OnceLock<(u32, Vec<Piece>)> = OnceLock::new(); // the number of the first of them, and all in order
fn known() -> &'static (u32, Vec<Piece>) {
    KNOWN.get_or_init(|| {
        let dir = std::env::var("PROPS_DIR").unwrap_or("assets/props".into());
        std::fs::read(format!("{dir}/props.bin")).map(|raw| { let (_, first, all) = grow(&raw); (first, all) }).unwrap_or_default()
    })
}
// props.bin with the halves added
pub fn load(raw: &[u8]) -> (Vec<u8>, u32) {
    let (more, first, all) = grow(raw);
    let _ = KNOWN.set((first, all));
    (more, first)
}
// does this one break, and into what, so far along it (0..1)
pub fn breaks(mesh: u32) -> bool {
    known().1.iter().any(|p| p.of == mesh)
}
pub fn pair(mesh: u32, along: f32) -> Option<[(u32, Piece); 2]> {
    let (first, all) = known();
    let i = all.iter().position(|p| p.of == mesh)?;
    let cut = (0..AT.len()).min_by(|a, b| (AT[*a] - along).abs().total_cmp(&(AT[*b] - along).abs()))?;
    Some([0, 1].map(|s| { let k = i + cut * 2 + s; (first + k as u32, all[k]) }))
}
pub fn is_piece(mesh: u32) -> bool {
    let (first, all) = known();
    !all.is_empty() && mesh >= *first
}
// What a saved world calls a mesh: the pieces after the branch they came from. Their own numbers change when other scans are added
pub fn name(mesh: u32) -> u32 {
    let (first, all) = known();
    mesh.checked_sub(*first).and_then(|k| all.get(k as usize)).map_or(mesh, |p| p.of + 1000 * (1 + p.part))
}
pub fn named(name: u32) -> u32 {
    let (first, all) = known();
    all.iter().position(|p| name == p.of + 1000 * (1 + p.part)).map_or(name % 1000, |k| first + k as u32)
}

// ---------------------------------------------------------------- cutting
#[derive(Clone, Copy)]
struct V {
    p: Vec3,
    uv: Vec2,
    n: Vec3,
    lay: [u8; 4],
}
impl V {
    fn read(b: &[u8]) -> V {
        let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let s = |o: usize| b[o] as i8 as f32 / 127.0;
        V { p: Vec3::new(f(0), f(4), f(8)), uv: Vec2::new(f(12), f(16)), n: Vec3::new(s(20), s(21), s(22)), lay: [b[24], b[25], b[26], b[27]] }
    }
    fn bytes(&self) -> [u8; VERT] {
        let mut o = [0u8; VERT];
        for (k, x) in [self.p.x, self.p.y, self.p.z, self.uv.x, self.uv.y].into_iter().enumerate() {
            o[k * 4..k * 4 + 4].copy_from_slice(&x.to_le_bytes());
        }
        for (k, x) in self.n.normalize_or(Vec3::Y).to_array().into_iter().enumerate() {
            o[20 + k] = (x * 127.0).round() as i8 as u8;
        }
        o[24..].copy_from_slice(&self.lay);
        o
    }
}
// the same place is the same key, whatever the texture does there
fn key(p: Vec3) -> [u32; 3] {
    p.to_array().map(|x| (x + 0.0).to_bits())
}
fn dice(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    let h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    let h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
// -1..1, smooth, about one bump a unit
fn rough(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let (i, j) = (i as i32, j as i32);
    let a = dice(i, j) * (1.0 - u) + dice(i + 1, j) * u;
    let b = dice(i, j + 1) * (1.0 - u) + dice(i + 1, j + 1) * u;
    (a * (1.0 - v) + b * v) * 2.0 - 1.0
}
// who belongs together
struct Sets(Vec<usize>);
impl Sets {
    fn of(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a] = b;
    }
}
// What is left of it on one side (-1 below, 1 above) of a rough face across `ax` at `at`, as deep as `deep`, closed with bare wood
fn half(t: &[[V; 3]], ax: usize, at: f32, side: f32, deep: f32, bare: u8) -> Vec<[V; 3]> {
    let bx = 2 - ax;
    let far = |p: Vec3| (p[ax] - at - deep * rough(p.y / (deep * 0.8), p[bx] / (deep * 0.8))) * side;
    let (mut o, mut rim): (Vec<[V; 3]>, Vec<[Vec3; 2]>) = (Vec::new(), Vec::new());
    for t in t {
        let d = t.map(|v| far(v.p));
        let inn = d.map(|x| x >= 0.0);
        if inn == [true; 3] {
            o.push(*t);
            continue;
        }
        let (mut poly, mut ends) = (Vec::with_capacity(4), [Vec3::ZERO; 2]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if inn[i] {
                poly.push(t[i]);
            }
            if inn[i] != inn[j] {
                // an edge two triangles share is cut at the very same place, whichever way round they have it
                let (a, b, da, db) = if key(t[i].p) < key(t[j].p) { (&t[i], &t[j], d[i], d[j]) } else { (&t[j], &t[i], d[j], d[i]) };
                let k = da / (da - db);
                let c = V { p: a.p.lerp(b.p, k), uv: a.uv.lerp(b.uv, k), n: a.n.lerp(b.n, k), lay: a.lay };
                poly.push(c);
                ends[inn[i] as usize] = c.p;
            }
        }
        if poly.len() >= 3 {
            (1..poly.len() - 1).for_each(|k| o.push([poly[0], poly[k], poly[k + 1]]));
            rim.push(ends); // from where it comes in to where it goes out: the lid goes round the other way than the bark
        }
    }
    o.retain(|t| key(t[0].p) != key(t[1].p) && key(t[1].p) != key(t[2].p) && key(t[2].p) != key(t[0].p));
    rim.retain(|r| key(r[0]) != key(r[1]));
    // twigs whose stem is on the other side would hang in the air: only the largest part stays
    let mut ids: HashMap<[u32; 3], usize> = HashMap::new();
    let mut id = |p: Vec3| { let n = ids.len(); *ids.entry(key(p)).or_insert(n) };
    let corners: Vec<[usize; 3]> = o.iter().map(|t| t.map(|v| id(v.p))).collect();
    let ends: Vec<[usize; 2]> = rim.iter().map(|r| r.map(|p| id(p))).collect();
    let n = ids.len();
    let mut sets = Sets((0..n).collect());
    corners.iter().for_each(|c| { sets.join(c[0], c[1]); sets.join(c[1], c[2]); });
    let mut area = vec![0.0f32; n];
    for (t, c) in o.iter().zip(&corners) {
        area[sets.of(c[0])] += (t[1].p - t[0].p).cross(t[2].p - t[0].p).length();
    }
    let Some(main) = (0..n).max_by(|a, b| area[*a].total_cmp(&area[*b])) else { return o };
    let mut mine = corners.iter().map(|c| sets.of(c[0]) == main).collect::<Vec<_>>().into_iter();
    o.retain(|_| mine.next().unwrap());
    // every ring of the cut gets its own lid: splinters around, hollow or standing out in the middle
    let mut rings = Sets((0..n).collect());
    let there: Vec<usize> = (0..rim.len()).filter(|&i| sets.of(ends[i][0]) == main).collect();
    there.iter().for_each(|&i| rings.join(ends[i][0], ends[i][1]));
    let mut order: Vec<usize> = Vec::new();
    for &i in &there {
        let r = rings.of(ends[i][0]);
        if !order.contains(&r) {
            order.push(r);
        }
    }
    let out = { let mut v = Vec3::ZERO; v[ax] = -side; v };
    for r in order {
        let ring: Vec<[Vec3; 2]> = there.iter().filter(|&&i| rings.of(ends[i][0]) == r).map(|&i| rim[i]).collect();
        let long: f32 = ring.iter().map(|s| s[0].distance(s[1])).sum();
        let c = ring.iter().map(|s| (s[0] + s[1]) * 0.5 * s[0].distance(s[1])).sum::<Vec3>() / long.max(1e-9);
        let wide = ring.iter().map(|s| (s[0] - c).reject_from(out).length()).fold(0.0, f32::max);
        let h = deep.min(wide);
        let face = ring.iter().map(|s| (s[0] - c).cross(s[1] - c).dot(out)).sum::<f32>().signum();
        let inner = |p: Vec3| { let k = key(p); c + (p - c) * 0.5 + out * h * (1.3 * dice(k[1] as i32 ^ k[0] as i32, k[2] as i32) - 0.1) };
        let tip = c + out * h * 0.35;
        let uv = |p: Vec3| { let q = p - c; BARE.1 + Vec2::new((q[bx] * 0.30).clamp(-0.014, 0.014), ((q.y * 0.5 + q.dot(out)) * 0.6).clamp(-0.06, 0.06)) };
        for [p, q] in ring {
            let (a, b) = (inner(p), inner(q));
            for t in [[p, q, b], [p, b, a], [a, b, tip]] {
                let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or(out * face) * face;
                o.push(t.map(|p| V { p, uv: uv(p), n, lay: [bare, 0, 0, 0] }));
            }
        }
    }
    o
}
fn grow(raw: &[u8]) -> (Vec<u8>, u32, Vec<Piece>) {
    let u = |o: usize| u32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
    let (n, nv, ni) = (u(0) as usize, u(4) as usize, u(8) as usize);
    let (vo, io) = (12 + n * ROW, 12 + n * ROW + nv * VERT);
    let vert = |i: u32| V::read(&raw[vo + i as usize * VERT..]);
    let most = raw[vo..io].chunks(VERT).map(|v| v[24]).max().unwrap_or(0);
    let (mut rows, mut verts, mut index, mut all) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut nv_now = nv as u32;
    for m in 0..n {
        let o = 12 + m * ROW;
        if u(o + 4) != 1 {
            continue;
        }
        let lod = [0, 1].map(|l| { let (a, k) = (u(o + 16 + l * 8) as usize, u(o + 20 + l * 8) as usize); (0..k / 3).map(|i| [0, 1, 2].map(|c| vert(u(io + (a + i * 3 + c) * 4)))).collect::<Vec<[V; 3]>>() });
        let whole = form(&lod[0].iter().flatten().map(|v| v.p).collect::<Vec<_>>());
        let ax = if whole.hi.x - whole.lo.x > whole.hi.z - whole.lo.z { 0 } else { 2 };
        for part in 0..AT.len() as u32 * 2 {
            let at = whole.lo[ax] + (whole.hi[ax] - whole.lo[ax]) * AT[part as usize / 2];
            let side = [-1.0, 1.0][part as usize % 2];
            let (mut row, mut shape, mut low, mut reach) = (Vec::new(), Form::default(), 0.0, 0.0f32);
            for l in 0..2 {
                let t = half(&lod[l], ax, at, side, whole.thick, if BARE.0 <= most { BARE.0 } else { most });
                if l == 0 {
                    let pts: Vec<Vec3> = t.iter().flatten().map(|v| v.p).collect();
                    (shape, reach) = (form(&pts), pts.iter().map(|p| p.length()).fold(0.0, f32::max));
                    low = shape.lo.y;
                }
                let (from, mut seen) = (ni as u32 + index.len() as u32, HashMap::new());
                for v in t.iter().flatten() {
                    let b = v.bytes();
                    let k = *seen.entry(b).or_insert_with(|| { verts.extend_from_slice(&b); nv_now += 1; nv_now - 1 });
                    index.push(k);
                }
                row.extend([from, t.len() as u32 * 3]);
            }
            rows.extend([u(o), 1, reach.to_bits(), shape.hi.y.to_bits(), row[0], row[1], row[2], row[3], low.to_bits(), 0, 0, 0]);
            all.push(Piece { of: m as u32, part, form: shape });
        }
    }
    let mut out = Vec::with_capacity(raw.len() + rows.len() * 4 + verts.len() + index.len() * 4);
    let words = |o: &mut Vec<u8>, w: &[u32]| w.iter().for_each(|x| o.extend_from_slice(&x.to_le_bytes()));
    words(&mut out, &[(n + all.len()) as u32, nv_now, (ni + index.len()) as u32]);
    out.extend_from_slice(&raw[12..vo]);
    words(&mut out, &rows);
    out.extend_from_slice(&raw[vo..io]);
    out.extend_from_slice(&verts);
    out.extend_from_slice(&raw[io..io + ni * 4]);
    words(&mut out, &index);
    (out, n as u32, all)
}

// a whole branch as it would lie there, for tests
#[cfg(test)]
pub fn lying(mesh: u32, scale: f32) -> (Grown, Vec3) {
    let raw = std::fs::read("assets/props/props.bin").unwrap();
    let u = |o: usize| u32::from_le_bytes(raw[o..o + 4].try_into().unwrap()) as usize;
    let (vo, io) = (12 + u(0) * ROW, 12 + u(0) * ROW + u(4) * VERT);
    let o = 12 + mesh as usize * ROW + 16;
    let form = form(&(0..u(o + 4)).map(|i| V::read(&raw[vo + u(io + (u(o) + i) * 4) * VERT..]).p).collect::<Vec<_>>());
    let (g, half) = Piece { of: mesh, part: 0, form }.grown(mesh, &Grown { scale, look: [0, 90], ..Default::default() });
    (g, half.max(Vec3::splat(0.05)))
}
#[cfg(test)]
mod tests {
    use super::*;
    // the halves of every branch are closed, as much wood as the whole one, and come back from a saved world
    #[test]
    fn snap_halves_fit() {
        needs!(Assets);
        let raw = std::fs::read("assets/props/props.bin").unwrap();
        let t0 = std::time::Instant::now();
        let (more, first) = load(&raw);
        println!("{} meshes become {}, {} KB more, {:.0} ms", first, known().1.len() as u32 + first, (more.len() - raw.len()) / 1024, t0.elapsed().as_secs_f32() * 1000.0);
        let u = |o: usize| u32::from_le_bytes(more[o..o + 4].try_into().unwrap());
        let (n, nv) = (u(0) as usize, u(4) as usize);
        assert_eq!(n, first as usize + known().1.len());
        assert_eq!(more.len(), 12 + n * ROW + nv * VERT + u(8) as usize * 4);
        assert!(n < 256, "a mesh has 8 bits in the table");
        let tris = |m: usize, l: usize| -> Vec<[V; 3]> {
            let o = 12 + m * ROW + 16 + l * 8;
            let (vo, io) = (12 + n * ROW, 12 + n * ROW + nv * VERT);
            (0..u(o + 4) as usize / 3).map(|i| [0, 1, 2].map(|c| V::read(&more[vo + u(io + (u(o) as usize + i * 3 + c) * 4) as usize * VERT..]))).collect()
        };
        let open = |t: &[[V; 3]]| {
            let mut e: HashMap<[[u32; 3]; 2], i32> = HashMap::new();
            for t in t {
                for i in 0..3 {
                    let (a, b) = (key(t[i].p), key(t[(i + 1) % 3].p));
                    *e.entry(if a < b { [a, b] } else { [b, a] }).or_default() += if a < b { 1 } else { -1 };
                }
            }
            e.values().filter(|k| **k != 0).count()
        };
        for (k, p) in known().1.iter().enumerate() {
            let m = first as usize + k;
            assert_eq!((named(name(m as u32)), is_piece(m as u32), is_piece(p.of)), (m as u32, true, false));
            for l in 0..2 {
                let (t, w) = (tris(m, l), tris(p.of as usize, l));
                let f = |t: &[[V; 3]]| form(&t.iter().flatten().map(|v| v.p).collect::<Vec<_>>());
                let (a, b) = (f(&t), f(&w));
                let bare = t.iter().filter(|t| t[0].lay[0] == BARE.0).count();
                println!("branch {} part {} detail {l}: {} triangles, {bare} bare, {} of {} edges open ({} in the whole one), {:.2} of {:.2} m long, {:.0} of {:.0} cm3, {:.3} thick", p.of, p.part, t.len(), open(&t), t.len() * 3 / 2, open(&w), (a.hi - a.lo).max_element(), (b.hi - b.lo).max_element(), a.solid * 1e6, b.solid * 1e6, a.thick);
                assert!(open(&t) <= open(&w) + 2 && bare > 2 && a.solid > 0.0 && (l > 0 || a.thick > 0.003));
                assert!(t.iter().flatten().all(|v| v.p.is_finite() && v.uv.is_finite() && v.n.is_finite()));
            }
            if k % 2 == 1 {
                let (a, b) = (known().1[k - 1].form.solid, p.form.solid);
                let w = form(&tris(p.of as usize, 0).iter().flatten().map(|v| v.p).collect::<Vec<_>>()).solid;
                assert!(((a + b) / w - 1.0).abs() < 0.2, "{a} + {b} is not {w}");
            }
        }
    }
}
