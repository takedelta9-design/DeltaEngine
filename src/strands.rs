// Brows and lashes as single strands (hair: groom.rs). What came with the body is a shell with a picture on it; every strand here runs along that
// shell the way the picture does, and remembers on which triangle each of its points lies. So it follows the head, the shape and the blink.
use crate::human::Data;
use glam::Vec3;

// where a point of a strand is: triangle of the shell, place in it, height above it (metres), how far along (0 root .. 1 tip), a number for the strand
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    pub tri: u32,
    pub bary: u32,
    pub lift: f32,
    pub along: u32,
}
pub struct Strands {
    pub p: Vec<Point>,
    pub per: usize, // points on each
    pub width: f32,
    pub kind: u32, // 1 lashes, 2 brows
}

struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16777216.0
    }
}
struct Shell<'a> {
    p: &'a [Vec3],
    t: Vec<[usize; 3]>,
    dir: Vec<Vec3>,         // the way strands run, per welded point
    next: Vec<[usize; 3]>,  // the triangle across the edge opposite to each corner
    weld: &'a [u32],
    uv: &'a [[f32; 2]],
}
type Bit = (usize, Vec3, Vec3, f32); // triangle, place where the strand comes in, where it leaves, length

impl Shell<'_> {
    fn at(&self, t: usize, b: Vec3) -> Vec3 {
        let q = self.t[t];
        self.p[q[0]] * b.x + self.p[q[1]] * b.y + self.p[q[2]] * b.z
    }
    fn uv(&self, t: usize, b: Vec3) -> [f32; 2] {
        let q = self.t[t];
        [0, 1].map(|k| self.uv[q[0]][k] * b.x + self.uv[q[1]][k] * b.y + self.uv[q[2]][k] * b.z)
    }
    // follow the shell from here; `way` says which way to go at a place, given the way so far
    fn walk(&self, mut t: usize, mut b: Vec3, first: Vec3, max: f32, way: &dyn Fn(usize, Vec3, Vec3) -> Vec3, go: &dyn Fn([f32; 2]) -> bool, out: &mut Vec<Bit>) {
        out.clear();
        let (mut far, mut d) = (0.0, first);
        for _ in 0..500 {
            let q = self.t[t].map(|i| self.p[i]);
            let (e1, e2) = (q[1] - q[0], q[2] - q[0]);
            let n = e1.cross(e2);
            let nn = n.length_squared();
            if nn < 1e-20 {
                break;
            }
            let inv_nn = 1.0 / nn;
            d = way(t, b, d);
            d = (d - n * (d.dot(n) * inv_nn)).normalize_or_zero();
            if d == Vec3::ZERO {
                break;
            }
            // how the place in the triangle changes per metre
            let v = d.cross(e2).dot(n) * inv_nn;
            let w = e1.cross(d).dot(n) * inv_nn;
            let r = Vec3::new(-v - w, v, w);
            let (mut s, mut edge) = (0.004f32.min(max - far), 3);
            for k in 0..3 {
                if r[k] < -1e-6 {
                    let hit = b[k] / -r[k];
                    if hit < s {
                        s = hit.max(0.0);
                        edge = k;
                    }
                }
            }
            let e = (b + r * s).clamp(Vec3::ZERO, Vec3::ONE);
            let e = e / (e.x + e.y + e.z);
            out.push((t, b, e, s));
            far += s;
            if far >= max - 1e-6 || !go(self.uv(t, e)) {
                break;
            }
            b = e;
            if edge < 3 {
                let m = self.next[t][edge];
                if m == usize::MAX {
                    break;
                }
                // the same place, said in the corners of the next triangle
                let mut c = Vec3::ZERO;
                for k in 0..3 {
                    for x in 0..3 {
                        if k != edge && self.weld[self.t[m][x]] == self.weld[self.t[t][k]] {
                            c[x] = e[k];
                        }
                    }
                }
                let sum = c.x + c.y + c.z;
                if sum < 1e-6 {
                    break;
                }
                // a hair inside, or it would fall back over the edge
                b = c / sum * 0.9994 + Vec3::splat(0.0002);
                t = m;
            }
        }
    }
}

pub fn grow(d: &Data, fit: usize, at: &[Vec3], alpha: &(Vec<u8>, u32, u32)) -> Strands {
    let f = &d.fits[fit];
    let p = &at[f.v0..f.v0 + f.nv];
    let (weld, uv) = (&d.fweld[f.v0..f.v0 + f.nv], &d.fuv[f.v0..f.v0 + f.nv]);
    let t: Vec<[usize; 3]> = d.ftri[f.i0..f.i0 + f.ni].chunks(3).map(|c| [c[0] as usize, c[1] as usize, c[2] as usize]).collect();
    let mut dir = vec![Vec3::ZERO; f.nv];
    let mut edges: std::collections::HashMap<(u32, u32), (usize, usize)> = std::collections::HashMap::with_capacity(t.len() * 3 / 2);
    let mut next = vec![[usize::MAX; 3]; t.len()];
    let mut area = Vec::with_capacity(t.len());
    let mut sum = 0.0;
    for (i, q) in t.iter().enumerate() {
        let (e1, e2) = (p[q[1]] - p[q[0]], p[q[2]] - p[q[0]]);
        let u = |k: usize| uv[q[k]];
        let (u1, u2) = ([u(1)[0] - u(0)[0], u(1)[1] - u(0)[1]], [u(2)[0] - u(0)[0], u(2)[1] - u(0)[1]]);
        let det = u1[0] * u2[1] - u2[0] * u1[1];
        let c = e1.cross(e2).length();
        let run = ((e2 * u1[0] - e1 * u2[0]) * det.signum()).normalize_or_zero() * c;
        for k in 0..3 {
            let g = &mut dir[weld[q[k]] as usize];
            *g += if g.dot(run) < 0.0 { -run } else { run };
            let (a, b) = (weld[q[(k + 1) % 3]], weld[q[(k + 2) % 3]]);
            let e = (a.min(b), a.max(b));
            if let Some((j, x)) = edges.remove(&e) {
                next[i][k] = j;
                next[j][x] = i;
            } else {
                edges.insert(e, (i, k));
            }
        }
        sum += c * 0.5;
        area.push(sum);
    }
    for g in &mut dir {
        *g = g.normalize_or_zero();
    }
    let s = Shell { p, t, dir, next, weld, uv };
    let (kind, want, per, width) = match f.kind.as_str() {
        "eyelashes" => (1, 420, 9, 0.000085),
        _ => (2, 1500, 5, 0.000075),
    };
    let solid = |q: [f32; 2]| {
        let (w, h) = (alpha.1 as f32, alpha.2 as f32);
        let (x, y) = ((q[0].rem_euclid(1.0) * w) as u32, (q[1].rem_euclid(1.0) * h) as u32);
        alpha.0[((y.min(alpha.2 - 1) * alpha.1 + x.min(alpha.1 - 1)) * 4 + 3) as usize] as f32 * (1.0 / 255.0)
    };
    let eye = [-1.0f32, 1.0].map(|s| Vec3::new(s * 0.031, 0.0, 0.0));
    let mid = p.iter().copied().sum::<Vec3>() / p.len() as f32;
    let along = |t: usize, b: Vec3, d: Vec3| {
        let q = s.t[t].map(|i| s.dir[s.weld[i] as usize]);
        let g = q.iter().zip([b.x, b.y, b.z]).fold(Vec3::ZERO, |a, (v, w)| a + if v.dot(d) < 0.0 { -*v } else { *v } * w);
        if g.length_squared() < 1e-6 { d } else { g }
    };
    let mut r = Rng(0x9e3779b9 ^ (fit as u32 * 7919));
    let mut out = Vec::with_capacity(want * per);
    let mut bits = Vec::new();
    let mut on = Vec::new();
    let mut back = Vec::new();
    let (mut made, mut tries) = (0, 0);
    while made < want && tries < want * 12 {
        tries += 1;
        let x = r.f() * sum;
        let i = area.partition_point(|a| *a < x).min(s.t.len() - 1);
        let (mut u, mut v) = (r.f(), r.f());
        if u + v > 1.0 {
            (u, v) = (1.0 - u, 1.0 - v);
        }
        let b = Vec3::new(1.0 - u - v, u, v);
        let here = s.at(i, b);
        bits.clear();
        let mut lift0 = 0.0f32;
        let lift1;
        let len: f32;
        match kind {
            1 => {
                // roots lie on the lid, nearest to the eye; the lower ones are short
                let e = eye[(here.x > 0.0) as usize] + Vec3::new(0.0, mid.y, mid.z - 0.012);
                let up = here.y > mid.y;
                if !up && r.f() < 0.45 {
                    continue;
                }
                let yes = |_: [f32; 2]| true;
                let d0 = along(i, b, here - e);
                let d0 = if d0.dot(here - e) < 0.0 { -d0 } else { d0 };
                s.walk(i, b, d0, 0.02, &along, &yes, &mut on);
                s.walk(i, b, -d0, 0.02, &along, &yes, &mut back);
                bits.extend(back.iter().rev().map(|q| (q.0, q.2, q.1, q.3)));
                bits.extend_from_slice(&on);
                let full_len: f32 = bits.iter().map(|q| q.3).sum();
                if full_len < 0.002 {
                    continue;
                }
                let mut left = if up { (full_len * 0.85).min(0.0095) * (0.65 + 0.35 * r.f()) } else { (full_len * 0.6).min(0.0050) * (0.55 + 0.45 * r.f()) };
                let mut kept = 0.0f32;
                bits.retain(|q| {
                    let keep = left > 0.0;
                    if keep {
                        kept += q.3;
                    }
                    left -= q.3;
                    keep
                });
                len = kept;
                lift1 = (r.f() - 0.5) * 0.0012;
            }
            _ => {
                if r.f() > solid(s.uv(i, b)) {
                    continue;
                }
                let side = here.x.signum();
                let w = ((here.x.abs() - 0.012) / 0.040).clamp(0.0, 1.0);
                let bend = (r.f() - 0.5) * 0.5;
                let way = move |_: usize, _: Vec3, _: Vec3| Vec3::new(side * (0.30 + 0.9 * w), 0.95 - 1.15 * w + bend, 0.0);
                let first = way(0, b, Vec3::X);
                s.walk(i, b, first, 0.0045 + 0.0035 * r.f(), &way, &|_| true, &mut bits);
                len = bits.iter().map(|q| q.3).sum();
                lift1 = 0.0006 + 0.0007 * r.f();
                lift0 = -0.0003;
            }
        }
        if len < 0.0015 {
            continue;
        }
        let id = (r.f() * 65535.0) as u32;
        let (mut k, mut past) = (0, 0.0);
        for n in 0..per {
            let f = n as f32 / (per - 1) as f32;
            let to = f * len;
            while k + 1 < bits.len() && past + bits[k].3 < to {
                past += bits[k].3;
                k += 1;
            }
            let q = bits[k];
            let b = q.1.lerp(q.2, ((to - past) / q.3.max(1e-9)).clamp(0.0, 1.0));
            out.push(Point {
                tri: (f_tri(d, fit) + q.0) as u32,
                bary: (b.x.clamp(0.0, 1.0) * 65535.0) as u32 | ((b.y.clamp(0.0, 1.0) * 65535.0) as u32) << 16,
                lift: lift0 + (lift1 - lift0) * f,
                along: (f * 65535.0) as u32 | id << 16,
            });
        }
        made += 1;
    }
    Strands { p: out, per, width, kind }
}
fn f_tri(d: &Data, fit: usize) -> usize {
    d.fits[fit].i0 / 3
}
