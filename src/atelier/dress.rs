//! What is drawn of a garment. The solver knows points and triangles; this is the cloth as somebody sees it: both its faces a thickness apart
//! with a rim round the hem, every piece in its own fabric, colours and print, and what is sewn on it: stitches, piping, zips, buttons.
//! Every point drawn hangs on a triangle of the cloth (its share of each corner, and how far off it), so all of it goes where the cloth goes:
//! on the card (`dress` in cloth.wgsl), or here for those nobody simulates (`Mesh::pose`).
use super::pattern::{Cut, Look, Pattern, Trim, PRINTS};
use super::{Cloth, Fabric, FABRICS};
use crate::creator::inhand::Vertex;
use glam::{Vec2, Vec3};

// a point that is drawn: the points of the cloth it hangs on and its share of the second and third; how far off, and which way it faces: along
// the threads, across them, outwards; colour and shine; how the triangle's edges make up the way along the threads
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Spot {
    pub v: [u32; 3],
    pub w1: f32,
    pub off: [f32; 3],
    pub w2: f32,
    pub out: [f32; 3],
    pub m0: f32,
    pub colour: [f32; 3],
    pub made: f32,
    pub m1: f32,
    pub flat: f32, // 1: it faces as its triangle does, not as the cloth round it (beside a sharp crease)
    pub free: [f32; 2],
}
// what does not change while it moves
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Debug)]
pub struct Paint {
    pub uv: [f32; 2], // on the flat piece, metres
    pub size: f32,    // of the print
    pub turn: f32,
    pub second: [u8; 4], // its other colour, and which print
    pub how: [u8; 4],    // the weave, how far the nearest seam is (255: 12 mm and more), how high up the piece, -
}
pub fn paint_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![4 => Float32x4, 5 => Unorm8x4, 6 => Unorm8x4];
    wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Paint>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &A }
}
#[derive(Default, Clone)]
pub struct Mesh {
    pub spots: Vec<Spot>,
    pub paint: Vec<Paint>,
    pub ix: Vec<u32>,
}

const NEAR_SEAM: f32 = 0.012;
fn line_colour(c: [u8; 3]) -> [f32; 3] {
    c.map(|c| (c as f32 / 255.0).powf(2.2))
}

// where the triangles of a cut are, to find the one a place is in
struct Find<'a> {
    c: &'a Cut,
    lo: Vec2,
    dim: [usize; 2],
    cells: Vec<Vec<u32>>,
}
const SIDE: f32 = 0.03;
impl<'a> Find<'a> {
    fn new(c: &'a Cut) -> Find<'a> {
        let (lo, hi) = c.flat.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
        let (lo, hi) = (lo - SIDE, hi + SIDE);
        let dim = ((hi - lo) / SIDE).ceil().to_array().map(|x| x as usize + 1);
        let mut cells = vec![vec![]; dim[0] * dim[1]];
        for (i, t) in c.tris.iter().enumerate() {
            let p = t.map(|v| c.flat[v as usize]);
            let (a, b) = ((p[0].min(p[1]).min(p[2]) - lo) / SIDE, (p[0].max(p[1]).max(p[2]) - lo) / SIDE);
            // (and the cells round it: what lies just beside the cloth is found too)
            for y in (a.y as usize).saturating_sub(1)..=(b.y as usize + 1).min(dim[1] - 1) {
                for x in (a.x as usize).saturating_sub(1)..=(b.x as usize + 1).min(dim[0] - 1) {
                    cells[y * dim[0] + x].push(i as u32);
                }
            }
        }
        Find { c, lo, dim, cells }
    }
    fn at(&self, q: Vec2) -> Option<(usize, [f32; 3])> {
        let k = (q - self.lo) / SIDE;
        if k.x < 0.0 || k.y < 0.0 || k.x as usize >= self.dim[0] || k.y as usize >= self.dim[1] {
            return None;
        }
        let mut best = (0, [0.0; 3], -1.5f32);
        for &i in &self.cells[k.y as usize * self.dim[0] + k.x as usize] {
            let [a, b, c] = self.c.tris[i as usize].map(|v| self.c.flat[v as usize]);
            let all = (b - a).perp_dot(c - a);
            let w = [(b - q).perp_dot(c - q) / all, (c - q).perp_dot(a - q) / all, (a - q).perp_dot(b - q) / all];
            let least = w[0].min(w[1]).min(w[2]);
            if least > best.2 {
                best = (i as usize, w, least);
                if least >= 0.0 {
                    break;
                }
            }
        }
        (best.2 > -1.5).then_some((best.0, best.1))
    }
}

impl Mesh {
    fn paint(&mut self, uv: Vec2, l: &Look, weave: u32, seam: f32, up: f32) {
        self.paint.push(Paint { uv: uv.into(), size: l.size, turn: l.turn.to_radians(), second: [l.second[0], l.second[1], l.second[2], l.print.min(PRINTS.len() - 1) as u8], how: [weave as u8, (seam / NEAR_SEAM * 255.0).clamp(0.0, 255.0) as u8, (up * 255.0).clamp(0.0, 255.0) as u8, 0] });
    }
    // cloth without a pattern (the sheet and the skirt)
    pub fn plain(c: &Cloth, f: &Fabric) -> Mesh {
        let mut o = Mesh::default();
        let look = Look { stuff: 1, colour: [0; 3], second: [0; 3], print: 0, size: 0.04, turn: 0.0 };
        let mut uv = vec![Vec2::ZERO; c.pos.len()];
        c.tris.iter().zip(&c.uv).for_each(|(t, u)| (0..3).for_each(|k| uv[t[k] as usize] = u[k]));
        for i in 0..c.pos.len() as u32 {
            o.spots.push(Spot { v: [i; 3], w1: 0.0, off: [0.0; 3], w2: 0.0, out: [0.0, 0.0, 1.0], m0: 0.0, colour: f.colour, made: f.made as f32, m1: 0.0, flat: 0.0, free: [0.0; 2] });
            o.paint(uv[i as usize], &look, f.weave, 1.0, 0.0);
        }
        o.ix = c.tris.iter().flatten().copied().collect();
        o
    }
    // name: which point of the cloth a point of a cut became
    pub fn new(p: &Pattern, cuts: &[Result<Cut, &'static str>], name: &dyn Fn(usize, u32) -> u32, sewn: bool) -> Mesh {
        let mut o = Mesh::default();
        let lift: Vec<f32> = (0..p.pieces.len()).map(|i| {
            let on = &p.pieces[i];
            let under = on.edges().enumerate().filter(|(e, _)| on.tacked(*e)).map(|(_, e)| e.at(0.5)).chain(on.all_buttons().iter().map(|b| b.at)).find_map(|q| p.beneath(i, q));
            match under { Some(j) if sewn => 0.5 * (FABRICS[p.look(j).stuff].thick + FABRICS[p.look(i).stuff].thick) + 0.0004, _ => 0.0 }
        }).collect();
        let creases = p.creases();
        for (i, c) in cuts.iter().enumerate() {
            let Ok(c) = c else { continue };
            let (piece, look) = (&p.pieces[i], p.look(i));
            let f = &FABRICS[look.stuff];
            let colour = line_colour(look.colour);
            let (up, half) = (lift[i], f.thick * 0.5);
            let (lo, hi) = piece.span();
            let eased = piece.eased();
            let high = |q: Vec2| (q.y - lo.y) / (hi.y - lo.y).max(1e-4);
            // the two ways of a triangle on the pattern, made of its edges
            let ways = |t: usize| {
                let [a, b, c_] = c.tris[t].map(|v| c.flat[v as usize]);
                let (e1, e2) = (b - a, c_ - a);
                let det = e1.perp_dot(e2);
                (e2.y / det, -e1.y / det)
            };
            // how far every point is from a seam
            let mut seams: Vec<usize> = vec![];
            for e in 0..piece.count() {
                if sewn && p.seam_at(i, e).is_some() { seams.push(e) }
            }
            let mut on_seam = vec![false; c.flat.len()];
            seams.iter().for_each(|e| c.along[*e].iter().for_each(|k| on_seam[*k as usize] = true));
            let lines: Vec<Vec<Vec2>> = seams.iter().map(|e| c.along[*e].iter().map(|k| c.flat[*k as usize]).collect()).collect();
            let beside: Vec<f32> = c.flat.iter().zip(&on_seam).map(|(q, on)| if *on { 0.0 } else { lines.iter().flat_map(|l| l.windows(2)).map(|w| { let d = w[1] - w[0]; q.distance(w[0] + d * ((*q - w[0]).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)) }).fold(1.0, f32::min) }).collect();
            // (beside a sharp crease it lies on itself: there is no room for a thickness there)
            let sharp: Vec<&super::pattern::Line> = if sewn { creases[i].iter().filter(|l| l.press.abs() > 90.0).collect() } else { vec![] };
            let near: Vec<f32> = c.flat.iter().map(|q| sharp.iter().map(|l| { let d = l.b - l.a; q.distance(l.a + d * ((*q - l.a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)) }).fold(1.0f32, f32::min)).collect();
            let room: Vec<f32> = near.iter().map(|d| (d / 0.025).clamp(0.06, 1.0)).collect();
            let folded: std::collections::HashSet<u32> = (0..c.flat.len() as u32).filter(|k| near[*k as usize] < 1e-4).map(|k| name(i, k)).collect();
            let creased = |v: &[u32; 3]| v[0] == v[1] && folded.contains(&v[0]);
            // both faces
            for (side, off) in [(1.0f32, half), (-1.0, -half)] {
                let first = o.spots.len() as u32;
                let mut put = |o: &mut Mesh, k: u32, seam: f32| {
                    o.spots.push(Spot { v: [name(i, k); 3], w1: 0.0, off: [0.0, 0.0, up + off * room[k as usize]], w2: 0.0, out: [0.0, 0.0, side], m0: 0.0, colour, made: f.made as f32, m1: 0.0, flat: 0.0, free: [0.0; 2] });
                    o.paint(eased(c.flat[k as usize]), &look, f.weave, seam, high(c.flat[k as usize]));
                };
                (0..c.flat.len() as u32).for_each(|k| put(&mut o, k, beside[k as usize]));
                for t in &c.tris {
                    let mut t = t.map(|k| {
                        // (a corner all of whose points lie on seams is not all seam)
                        k + first
                    });
                    if t.iter().all(|k| on_seam[(*k - first) as usize]) {
                        let at = o.spots.len() as u32;
                        t.iter().for_each(|k| put(&mut o, *k - first, 1.0));
                        t = [at, at + 1, at + 2];
                    }
                    let whole: [u32; 3] = std::array::from_fn(|k| o.spots[t[k] as usize].v[0]);
                    for k in 0..3 {
                        let c_ = t[k] as usize;
                        let v = o.spots[c_].v;
                        if creased(&v) {
                            let (spot, paint) = (o.spots[c_], o.paint[c_]);
                            let mark = o.spots.len() as u32;
                            o.spots.push(Spot { v: whole, w1: (k == 1) as u32 as f32, w2: (k == 2) as u32 as f32, flat: 1.0, ..spot });
                            o.paint.push(paint);
                            t[k] = mark;
                        }
                    }
                    o.ix.extend(if side > 0.0 { t } else { [t[0], t[2], t[1]] });
                }
            }
            // the rim, wherever the cloth ends
            let mut whose: std::collections::HashMap<(u32, u32), usize> = Default::default();
            for (t, v) in c.tris.iter().enumerate() {
                (0..3).for_each(|k| { whose.insert((v[k], v[(k + 1) % 3]), t); });
            }
            for e in (0..piece.count()).filter(|e| !sewn || !seams.contains(e)) {
                for w in c.along[e].windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let Some((t, a, b)) = whose.get(&(a, b)).map(|t| (*t, a, b)).or_else(|| whose.get(&(b, a)).map(|t| (*t, b, a))) else { continue };
                    let d = (c.flat[b as usize] - c.flat[a as usize]).normalize_or(Vec2::X);
                    let out = Vec2::new(d.y, -d.x);
                    let (m0, m1) = ways(t);
                    let first = o.spots.len() as u32;
                    for (k, z) in [(a, half), (b, half), (b, -half), (a, -half)] {
                        let at = c.tris[t].iter().position(|v| *v == k).unwrap();
                        o.spots.push(Spot { v: c.tris[t].map(|v| name(i, v)), w1: (at == 1) as u32 as f32, off: [0.0, 0.0, up + z * room[k as usize]], w2: (at == 2) as u32 as f32, out: [out.x, out.y, 0.0], m0, colour, made: f.made as f32, m1, flat: 0.0, free: [0.0; 2] });
                        o.paint(eased(c.flat[k as usize]), &look, f.weave, 1.0, high(c.flat[k as usize]));
                    }
                    o.ix.extend([0u32, 2, 1, 0, 3, 2].map(|k| k + first));
                }
            }
            // ---- what is sewn on
            let find = Find::new(c);
            let outline = piece.outline();
            let far_in = |q: Vec2| -> f32 { (0..outline.len()).map(|k| { let (a, d) = (outline[k], outline[(k + 1) % outline.len()] - outline[k]); q.distance(a + d * ((q - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)) }).fold(f32::MAX, f32::min) };
            let top = up + half;
            let thread = Look { second: [0; 3], print: 0, ..look };
            // a point at a place of the piece: off its face, facing some way; what is shaped keeps its shape: everything hangs at `at`
            let hang = |o: &mut Mesh, at: Vec2, off: Vec3, out: Vec3, colour: [f32; 3], made: f32| -> bool {
                let Some((t, w)) = find.at(at) else { return false };
                let (m0, m1) = ways(t);
                o.spots.push(Spot { v: c.tris[t].map(|v| name(i, v)), w1: w[1], off: off.into(), w2: w[2], out: out.into(), m0, colour, made, m1, flat: 0.0, free: [0.0; 2] });
                o.paint(at, &thread, 0, 1.0, 0.0);
                true
            };
            let stitch = |o: &mut Mesh, l: &[Vec2], colour: [f32; 3], inset: f32| {
                let long: f32 = l.windows(2).map(|w| w[0].distance(w[1])).sum();
                let n = (long / 0.0042).round().max(1.0) as usize;
                for k in 0..n {
                    let at = |t: f32| super::pattern::share(l, ((k as f32 + t) / n as f32).clamp(0.0, 1.0));
                    let (a, b) = (at(0.14), at(0.86));
                    if inset > 0.0 && far_in((a + b) * 0.5) < inset * 0.9 {
                        continue;
                    }
                    let side = (b - a).normalize_or(Vec2::X).perp();
                    let first = o.spots.len() as u32;
                    let mut whole = true;
                    for (q, s, z) in [(a, 1.0f32, 0.0001f32), (a, -1.0, 0.0001), (b, 1.0, 0.0001), (b, -1.0, 0.0001), ((a + b) * 0.5, 1.0, 0.0006), ((a + b) * 0.5, -1.0, 0.0006)] {
                        let d = side * s;
                        whole &= hang(o, q, (d * 0.00042).extend(top + z), (d * 0.7).extend(0.7), colour, 0.0);
                    }
                    if !whole {
                        o.spots.truncate(first as usize);
                        o.paint.truncate(first as usize);
                        continue;
                    }
                    o.ix.extend([0u32, 1, 4, 1, 5, 4, 4, 5, 2, 5, 3, 2].map(|k| k + first));
                }
            };
            let bit = |o: &mut Mesh, at: Vec2, mid: Vec3, x: Vec2, half: Vec3, colour: [f32; 3], made: f32| {
                // a little box: x: the way its first side goes
                let y = x.perp();
                for (n, a, b) in [(Vec3::Z, Vec3::X, Vec3::Y), (Vec3::X, Vec3::Y, Vec3::Z), (Vec3::NEG_X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::NEG_Y, Vec3::X, Vec3::Z)] {
                    let turn = |v: Vec3| (x * v.x + y * v.y).extend(v.z);
                    let first = o.spots.len() as u32;
                    let ok = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().all(|(s, t)| hang(o, at, mid + turn((n + a * *s + b * *t) * half), turn(n), colour, made));
                    if ok { o.ix.extend([0u32, 1, 2, 0, 2, 3].map(|k| k + first)) } else { o.spots.truncate(first as usize); o.paint.truncate(first as usize); return }
                }
            };
            let sewing = line_colour(look.second);
            for l in piece.all_lines().iter().filter(|l| l.press == 0.0) {
                stitch(&mut o, &[l.a, l.b], sewing, 0.0);
            }
            for (e, g) in piece.edges().enumerate().filter(|(e, _)| piece.trim(*e) != Trim::None) {
                let l: Vec<Vec2> = c.along[e].iter().map(|k| c.flat[*k as usize]).collect();
                let long: f32 = l.windows(2).map(|w| w[0].distance(w[1])).sum();
                let mid = g.at(0.5);
                let side = (g.at(0.52) - g.at(0.48)).normalize_or(Vec2::X).perp();
                let inward = if piece.holds(mid + side * 0.002) { 1.0 } else { -1.0 };
                let way = |t: f32| (super::pattern::share(&l, (t + 0.004).min(1.0)) - super::pattern::share(&l, (t - 0.004).max(0.0))).normalize_or(Vec2::X);
                let row = |d: f32| -> Vec<Vec2> { let n = (long / 0.008).ceil().max(1.0) as usize; (0..=n).map(|k| { let t = k as f32 / n as f32; super::pattern::share(&l, t) + way(t).perp() * inward * d }).collect() };
                match piece.trim(e) {
                    Trim::Stitch => stitch(&mut o, &row(0.006), sewing, 0.006),
                    Trim::Double => { stitch(&mut o, &row(0.0025), sewing, 0.0025); stitch(&mut o, &row(0.0085), sewing, 0.0085) }
                    Trim::Piping => {
                        const R: f32 = 0.0019;
                        let n = (long / 0.007).ceil().max(1.0) as usize;
                        let first = o.spots.len() as u32;
                        let mut whole = true;
                        for k in 0..=n {
                            let t = k as f32 / n as f32;
                            let (q, d) = (super::pattern::share(&l, t), way(t).perp() * inward);
                            for s in 0..8 {
                                let (x, z) = (s as f32 * std::f32::consts::TAU / 8.0).sin_cos();
                                let n = (d * x).extend(z);
                                whole &= hang(&mut o, q, n * R + Vec3::Z * up, n, sewing, f.made as f32);
                            }
                        }
                        if whole {
                            for k in 0..n as u32 {
                                for s in 0..8 {
                                    let at = |k: u32, s: u32| first + k * 8 + s % 8;
                                    o.ix.extend([at(k, s), at(k + 1, s), at(k, s + 1), at(k, s + 1), at(k + 1, s), at(k + 1, s + 1)]);
                                }
                            }
                        }
                    }
                    Trim::Zip => {
                        // the band, its teeth, and the slide at the upper end (of two edges that are zipped to each other only on one)
                        let other = p.seam_at(i, e).map(|(k, on)| { let s = p.seams[k]; (on.piece == s.b.piece && p.edges(&s.b).contains(&e) || p.twin(&s).is_some_and(|t| t.b.piece == i && p.edges(&t.b).contains(&e))) && p.edges(&s.a).iter().any(|x| p.pieces[s.a.piece].trim(*x) == Trim::Zip) }).unwrap_or(false);
                        let metal = [0.56, 0.55, 0.52];
                        let n = (long / 0.008).ceil().max(1.0) as usize;
                        let first = o.spots.len() as u32;
                        let band = look.colour.map(|c| (c as f32 / 255.0).powf(2.2) * 0.35 + 0.004);
                        let mut whole = true;
                        for k in 0..=n {
                            let t = k as f32 / n as f32;
                            let (q, d) = (super::pattern::share(&l, t), way(t).perp() * inward);
                            for (x, z) in [(0.0f32, 0.0007f32), (0.0105, 0.0007), (0.0110, 0.0)] {
                                whole &= hang(&mut o, q + d * x, Vec3::Z * (top + z), Vec3::Z, band, 1.0);
                            }
                        }
                        if whole {
                            for k in 0..n as u32 {
                                for s in 0..2 {
                                    let at = |k: u32, s: u32| first + k * 3 + s;
                                    o.ix.extend([at(k, s), at(k + 1, s), at(k, s + 1), at(k, s + 1), at(k + 1, s), at(k + 1, s + 1)]);
                                }
                            }
                        } else {
                            o.spots.truncate(first as usize);
                            o.paint.truncate(first as usize);
                        }
                        let teeth = (long / 0.0028).floor().max(1.0) as usize;
                        for k in 0..teeth {
                            let t = (k as f32 + if other { 0.75 } else { 0.25 }) / teeth as f32;
                            let q = super::pattern::share(&l, t);
                            bit(&mut o, q, (way(t).perp() * inward * 0.0009).extend(top + 0.0010), way(t), Vec3::new(0.0006, 0.0021, 0.0009), metal, 5.0);
                        }
                        if !other {
                            let t = if l[0].y > l[l.len() - 1].y { 0.012 } else { 0.988 };
                            let (q, d) = (super::pattern::share(&l, t), way(t));
                            let down = if d.y > 0.0 { -d } else { d };
                            bit(&mut o, q, (down * 0.004).extend(top + 0.0018), d, Vec3::new(0.0055, 0.0042, 0.0014), metal, 5.0);
                            bit(&mut o, q, (down * 0.018).extend(top + 0.0030), d, Vec3::new(0.0095, 0.0022, 0.0006), metal, 5.0);
                        }
                    }
                    Trim::Hem => {
                        // The cloth turned over, twice as thick there: up over the edge, a flat strip as wide as a thumb, and down again, sewn
                        // near its upper side. From the inside round to the outside: how far in, how high, and which way it faces
                        const WIDE: f32 = 0.018;
                        let (z, thick) = (up + half, (f.thick * 0.8).clamp(0.0005, 0.0016));
                        let rows: [(f32, f32, f32, f32); 7] = [(0.0003, up - half - 0.0002, -0.7, -0.7), (-0.0006, up, -1.0, 0.0), (-0.0003, z + thick * 0.7, -0.7, 0.7), (0.0012, z + thick, 0.0, 1.0), (WIDE - 0.0012, z + thick, 0.0, 1.0), (WIDE, z + thick * 0.5, 0.7, 0.7), (WIDE + 0.0004, z - 0.0001, 0.7, 0.7)];
                        let n = (long / 0.008).ceil().max(1.0) as usize;
                        let first = o.spots.len() as u32;
                        let mut whole = true;
                        for k in 0..=n {
                            let t = k as f32 / n as f32;
                            let (q, d) = (super::pattern::share(&l, t), way(t).perp() * inward);
                            for (x, z, nx, nz) in rows {
                                let at = q + d * x.max(0.0);
                                let Some((t, w)) = find.at(at) else { whole = false; continue };
                                let (m0, m1) = ways(t);
                                o.spots.push(Spot { v: c.tris[t].map(|v| name(i, v)), w1: w[1], off: (d * x.min(0.0)).extend(z).into(), w2: w[2], out: (d * nx).extend(nz).into(), m0, colour, made: f.made as f32, m1, flat: 0.0, free: [0.0; 2] });
                                o.paint(eased(at), &look, f.weave, 1.0, high(at));
                            }
                        }
                        if whole {
                            let r = rows.len() as u32;
                            for k in 0..n as u32 {
                                for s in 0..r - 1 {
                                    let at = |k: u32, s: u32| first + k * r + s;
                                    let l = [at(k, s), at(k + 1, s), at(k, s + 1), at(k, s + 1), at(k + 1, s), at(k + 1, s + 1)];
                                    // (faces outwards whichever way round the outline goes)
                                    if inward > 0.0 { o.ix.extend(l) } else { o.ix.extend([l[0], l[2], l[1], l[3], l[5], l[4]]) }
                                }
                            }
                            stitch(&mut o, &row(WIDE - 0.003), sewing, 0.0);
                        } else {
                            o.spots.truncate(first as usize);
                            o.paint.truncate(first as usize);
                        }
                    }
                    Trim::None => {}
                }
            }
            for b in piece.all_buttons() {
                let (r, high) = (b.wide * 0.5, 0.0016 + b.wide * 0.07);
                let col = line_colour(b.colour);
                const N: usize = 20;
                // how far out, how high, and which way it faces there
                let rings: [(f32, f32, f32, f32); 6] = [(0.0, 0.55, 0.0, 1.0), (0.55, 0.55, 0.0, 1.0), (0.70, 0.95, -0.5, 0.86), (0.86, 1.0, 0.3, 0.95), (1.0, 0.6, 0.95, 0.3), (1.0, 0.0, 1.0, 0.0)];
                let first = o.spots.len() as u32;
                let whole = rings.iter().all(|(x, z, nx, nz)| (0..N).all(|k| {
                    let d = Vec2::from_angle(k as f32 / N as f32 * std::f32::consts::TAU);
                    hang(&mut o, b.at, (d * *x * r).extend(top + z * high), (d * *nx).extend(*nz), col, 5.0)
                }));
                if !whole {
                    o.spots.truncate(first as usize);
                    o.paint.truncate(first as usize);
                    continue;
                }
                for j in 0..5u32 {
                    for k in 0..N as u32 {
                        let at = |j: u32, k: u32| first + j * N as u32 + k % N as u32;
                        o.ix.extend([at(j, k), at(j + 1, k), at(j, k + 1), at(j, k + 1), at(j + 1, k), at(j + 1, k + 1)]);
                    }
                }
                // four holes, and the thread through them crosswise
                for k in 0..4 {
                    let d = Vec2::from_angle((k as f32 + 0.5) * std::f32::consts::FRAC_PI_2) * r * 0.26;
                    bit(&mut o, b.at, d.extend(top + high * 0.55), Vec2::X, Vec3::new(r * 0.085, r * 0.085, 0.00012), [0.004; 3], 0.0);
                }
                for k in 0..2 {
                    let d = Vec2::from_angle((k as f32 + 0.5) * std::f32::consts::FRAC_PI_2);
                    bit(&mut o, b.at, Vec3::Z * (top + high * 0.55 + 0.0003), d, Vec3::new(r * 0.27, r * 0.05, 0.0002), sewing, 0.0);
                }
            }
        }
        o
    }
    // The same as `dress` on the card: at: the points of the cloth, ways: which way it faces there
    pub fn pose(&self, at: &[Vec3], ways: &[Vec3], o: &mut Vec<Vertex>) {
        o.clear();
        o.extend(self.spots.iter().map(|s| {
            let [a, b, c] = s.v.map(|v| at[v as usize]);
            let [na, nb, nc] = s.v.map(|v| ways[v as usize]);
            let w0 = 1.0 - s.w1 - s.w2;
            let p = a * w0 + b * s.w1 + c * s.w2;
            let n = if s.flat > 0.5 { (b - a).cross(c - a) } else { na * w0 + nb * s.w1 + nc * s.w2 }.normalize_or(Vec3::Y);
            let t = (b - a) * s.m0 + (c - a) * s.m1;
            let t = (t - n * t.dot(n)).normalize_or_zero();
            let x = n.cross(t);
            let p = p + t * s.off[0] + x * s.off[1] + n * s.off[2];
            let d = t * s.out[0] + x * s.out[1] + n * s.out[2];
            [p.x, p.y, p.z, d.x, d.y, d.z, s.colour[0], s.colour[1], s.colour[2], s.made]
        }));
    }
}
