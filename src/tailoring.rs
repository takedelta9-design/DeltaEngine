//! Pattern parameters, rest-space tailoring, library exchange and mesh delivery.
use crate::pipes::Keeps;
use super::{Garment, Piece, Wardrobe, KNOBS, SLOTS, WEARS};
use glam::Vec3;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub type Outfit = [Option<Garment>; 3];
pub const LIBRARY: &str = "characters/wardrobe";
pub const PRINTS: [&str; 6] = ["plain", "stripe", "check", "tartan", "dot", "argyle"];
pub const CLOSURES: [&str; 3] = ["none", "buttons", "zip"];
pub const DESIGN: [&str; 16] = [
    "curved hem",
    "pleat depth",
    "V neck",
    "extra ease",
    "creases",
    "swing",
    "print",
    "repeat size",
    "print strength",
    "accent hue",
    "accent value",
    "accent saturation",
    "binding width",
    "topstitch",
    "closure",
    "patch pockets",
];
pub type ClothVertex = [f32; 40];
pub const VERTEX_BYTES: u64 = std::mem::size_of::<ClothVertex>() as u64;

pub fn dye(k: &[f32]) -> Vec3 {
    let hue = (Vec3::new(0.0, 0.6667, 0.3333) + k[0]).fract() * 6.0 - 3.0;
    let c = (hue.abs() - 1.0).clamp(Vec3::ZERO, Vec3::ONE);
    let v = 0.02 + 0.75 * k[1] * k[1];
    Vec3::splat(v)
        .lerp(c * c * v * 1.6, k[2])
        .min(Vec3::splat(0.92))
}

fn g_shrink(g: &Garment) -> f32 {
    g.shrink()
}
// How far cloth is squeezed (less than 0) or pulled at each of its points, in every direction that lies in it: the strain tensor as it was
// cut, xx yy zz xy xz yz. Folds stand across the way it is squeezed (cloth.wgsl).
pub fn strain(rest: &[Vec3], now: &[Vec3], tri: &[[u32; 3]], shrink: f32) -> Vec<[f32; 6]> {
    let mut sum = Vec::new();
    let mut out = Vec::new();
    strain_into(rest, now, tri, shrink, &mut sum, &mut out);
    out
}

pub fn strain_into(rest: &[Vec3], now: &[Vec3], tri: &[[u32; 3]], shrink: f32, sum: &mut Vec<([f32; 6], f32)>, out: &mut Vec<[f32; 6]>) {
    sum.clear();
    sum.resize(rest.len(), ([0.0f32; 6], 0.0f32));
    for t in tri {
        let [a, b, c] = t.map(|i| i as usize);
        let (r1, r2) = ((rest[b] - rest[a]) * shrink, (rest[c] - rest[a]) * shrink);
        let (p1, p2) = (now[b] - now[a], now[c] - now[a]);
        let n = r1.cross(r2);
        let area = n.length();
        if area < 1.0e-9 {
            continue;
        }
        // the triangle laid flat as it was cut, and how that maps onto what it is now
        let x1 = r1.length();
        let inv_x1 = 1.0 / x1;
        let inv_area = 1.0 / area;
        let e1 = r1 * inv_x1;
        let e2 = (n * inv_area).cross(e1);
        let x2 = r2.dot(e1);
        let fu = p1 * inv_x1;
        let fv = (p2 - fu * x2) * (x1 * inv_area);
        let uu = ((fu.dot(fu) - 1.0) * 0.5).clamp(-0.4, 0.4) * area;
        let vv = ((fv.dot(fv) - 1.0) * 0.5).clamp(-0.4, 0.4) * area;
        let uv = (fu.dot(fv) * 0.5).clamp(-0.4, 0.4) * area;
        let m = |i: usize, j: usize| uu * e1[i] * e1[j] + vv * e2[i] * e2[j] + uv * (e1[i] * e2[j] + e1[j] * e2[i]);
        let ea = [m(0, 0), m(1, 1), m(2, 2), m(0, 1), m(0, 2), m(1, 2)];
        for i in [a, b, c] {
            for k in 0..6 {
                sum[i].0[k] += ea[k];
            }
            sum[i].1 += area;
        }
    }
    out.clear();
    out.reserve(sum.len());
    for &(e, w) in sum.iter() {
        let inv_w = 1.0 / w.max(1.0e-9);
        out.push(e.map(|x| x * inv_w));
    }
}

impl Garment {
    pub fn template(wear: usize, layer: usize) -> Self {
        let (name, slot, kind, k) = WEARS[wear];
        assert!(slot == usize::from(layer == 1));
        let mut d = [
            0.0, 0.0, 0.0, 0.0, 0.36, 0.50, 0.0, 0.48, 0.62, 0.09, 0.78, 0.17, 0.22, 0.6, 0.0, 0.0,
        ];
        if kind == 2 {
            d[1] = 0.36;
        }
        match name {
            "shirt" => {
                d[0] = 0.55;
                d[2] = 0.68;
                d[6] = 0.6;
                d[8] = 0.58;
                d[9] = 0.60;
                d[10] = 0.21;
                d[11] = 0.48;
                d[14] = 0.5;
                d[15] = 0.64;
            }
            "jacket" => {
                d[2] = 0.67;
                d[9] = 0.075;
                d[10] = 0.50;
                d[11] = 0.61;
                d[12] = 0.52;
                d[14] = 1.0;
                d[15] = 0.94;
            }
            "sweater" => {
                d[6] = 1.0;
                d[12] = 0.72;
                d[7] = 0.75;
            }
            "long coat" | "blouse" => {
                d[14] = 0.5;
                d[2] = 0.73;
            }
            "tunic" | "dress" => {
                d[1] = 0.46;
                d[2] = 0.8;
                d[12] = 0.38;
            }
            "trousers" | "shorts" | "bermudas" => {
                d[14] = 1.0;
                d[15] = 0.75;
                d[13] = 0.9;
            }
            _ => {}
        }
        Self {
            cut: 0,
            wear,
            layer,
            k,
            design: d,
            profile: [0.0; 8],
            motion: [0.5, 0.5, 0.5],
        }
    }
    pub fn has_skirt(&self) -> bool {
        self.below().is_some()
    }
    fn profile_at(&self, t: f32) -> f32 {
        let at = t.clamp(0.0, 1.0) * 4.0;
        let i = (at as usize).min(3);
        let f = at - i as f32;
        let k = f * f * (3.0 - 2.0 * f);
        (self.profile[i] * (1.0 - k) + self.profile[i + 1] * k) * 0.065
    }
    pub fn name(&self) -> &'static str {
        if self.cut > 0 { super::cuts::CUTS[self.cut as usize - 1].0 } else { WEARS[self.wear].0 }
    }
    pub fn label(&self, i: usize) -> &'static str {
        match i {
            0..=7 => KNOBS[self.kind()][i],
            10 if self.kind() != 0 => "hem flare",
            32..=34 => ["gravity", "bend stiffness", "damping"][i - 32],
            24..=31 => [
                "upper width",
                "upper-middle",
                "middle width",
                "lower-middle",
                "hem width",
                "sleeve puff",
                "cuff width",
                "skirt spread",
            ][i - 24],
            _ => DESIGN[i - 8],
        }
    }
    pub fn get(&self, i: usize) -> f32 {
        if i < 8 {
            self.k[i]
        } else if i < 24 {
            self.design[i - 8]
        } else if i < 32 {
            self.profile[i - 24]
        } else {
            self.motion[i - 32]
        }
    }
    pub fn set(&mut self, i: usize, v: f32) {
        if !v.is_finite() {
            return;
        }
        let v = v.clamp(0.0, 1.0);
        if i < 8 {
            self.k[i] = v;
        } else if i < 24 {
            self.design[i - 8] = v;
        } else if i < 32 {
            self.profile[i - 24] = v;
        } else {
            self.motion[i - 32] = v;
        }
    }
    pub fn reset(&mut self, i: usize) {
        self.set(i, Self::template(self.wear, self.layer).get(i));
    }
    pub fn accent(&self) -> Vec3 {
        dye(&self.design[9..12])
    }
    pub fn swatch(&self, accent: bool) -> [u8; 3] {
        let c = if accent { self.accent() } else { self.colour() };
        c.to_array().map(|v| (255.0 * v.powf(1.0 / 2.2)) as u8)
    }
    fn line(&self) -> String {
        let values = self
            .k
            .iter()
            .chain(&self.design)
            .chain(&self.profile)
            .chain(&self.motion)
            .map(f32::to_string)
            .collect::<Vec<_>>()
            .join(";");
        format!(
            "cloth.{} {};{}\n",
            SLOTS[self.layer],
            self.name().replace(' ', "_"),
            values
        )
    }
    pub(super) fn parse(layer: usize, data: &str) -> Option<Self> {
        let mut fields = data.trim().split(';');
        let name = fields.next()?.replace('_', " ");
        let mut g = match super::cuts::cage(&name, layer) {
            Some(g) => g,
            None => Self::template(WEARS.iter().position(|w| w.0 == name && w.1 == usize::from(layer == 1))?, layer),
        };
        for (i, value) in fields.enumerate() {
            let v = value.trim().parse::<f32>().ok()?;
            if i >= 35 || !v.is_finite() {
                return None;
            }
            g.set(i, v);
        }
        Some(g)
    }
}

impl Piece {
    // Work on the actual rest mesh, before skin offsets and stretch lengths
    // are captured. Ring indices are periodic, including the back seam.
    pub(super) fn finish_cut(&mut self, p: &mut [Vec3], normals: &[Vec3], tailor: &super::Tailor) {
        let d = self.g.design;
        let kind = self.g.kind();
        let body = if kind == 0 { &p[self.tube..] } else { &p[..] };
        let (lo, hi) = body
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v.y), h.max(v.y)));
        let span = (hi - lo).max(0.04);
        let inv_span = 1.0 / span;
        let mut chart = Vec::with_capacity(p.len());
        let extra = 0.032 * d[3] + if self.g.layer == 2 { 0.014 } else { 0.0 };
        let bodice = self.g.below().is_some();
        let hem = 0.04 + 1.88 * self.g.k[1];
        let inv_hem = 1.0 / hem;
        let flare_k = if kind == 0 { 0.0 } else { 0.067 * d[2] };
        let fullness_k = (if kind == 2 { 0.043 } else { 0.018 }) * d[1];
        let gather_k = 0.017 + 0.028 * self.g.k[1];
        let softness = [1.0, 1.12, 1.28, 0.78, 0.87, 0.63][self.g.cloth()];
        let wrinkle_base = d[4] * softness * (if kind == 0 { 1.48 } else { 0.94 } + 0.96 * self.g.loose());
        let is_last_wear = self.g.wear == WEARS.len() - 1;
        let profile_top = self.g.profile_at(1.0);
        let bodice_drop = d[0] * span.min(0.44) * 0.115;
        let (ring_start, ring_count) = if kind == 2 { (0, self.around) } else { (self.tube, super::TUBE) };
        let inv_ring = std::f32::consts::TAU / ring_count as f32;
        for (i, q) in p.iter_mut().enumerate() {
            let ring = kind == 2 || i >= self.tube;
            let down = ((hi - q.y) * inv_span).clamp(0.0, 1.0);
            let theta = if ring {
                ((i - ring_start) % ring_count) as f32 * inv_ring
            } else {
                normals[i].x.atan2(normals[i].z)
            };
            let (side, z) = theta.sin_cos();
            let outward = if ring {
                Vec3::new(side, 0.0, z)
            } else {
                normals[i]
            };
            let wave = (theta * 12.0 + 0.45 * (q.y * 9.0).sin()).cos();
            let pleat = 0.5 + 0.5 * wave;
            let f = down * down;
            let flare = flare_k * f;
            let fullness = fullness_k * pleat * f;
            // Lines of tension run from the armhole to the side seam and
            // fan out from the waist. Use metres so a longer cut does not
            // stretch every fold. Crests add volume without cutting into skin.
            let ridge = |x: f32, inv_w: f32| { let u = x * inv_w; (-(u * u)).exp() };
            let h = hi - q.y;
            let up = q.y - lo;
            let side2 = side * side;
            let gathers = if kind == 2 {
                let trail = theta + 0.095 * (3.0 * theta + down * 2.0).sin() + 0.07 * down;
                let flutes = (trail * 8.0).cos() + 0.46 * (5.0 * theta + down).cos();
                gather_k * (0.75 + 0.62 * flutes) * down.powf(1.35)
            } else if kind == 0 && ring {
                let arc = up - 0.080 * side2 + 0.022 * side + 0.013 * (theta * 3.0).sin();
                let drag = h - 0.145 - 0.135 * z.abs() + 0.018 * side;
                let waist = 0.012 * ridge(arc - 0.026, 1.0 / 0.014)
                    + 0.009 * ridge(arc - 0.072 + 0.034 * z, 1.0 / 0.012)
                    + 0.007 * ridge(arc - 0.137 - 0.038 * side, 1.0 / 0.021);
                let blade = ridge(h - 0.118 - 0.072 * side2 + 0.032 * side, 1.0 / 0.016)
                    + 0.67 * ridge(h - 0.165 - 0.088 * side2 - 0.026 * side, 1.0 / 0.013);
                0.011 * blade * (-z).max(0.0) * side.abs()
                    + waist * (0.36 + 0.74 * side2) * (up * 42.0).clamp(0.0, 1.0)
                    + (side2 * side2)
                        * (0.010 * ridge(drag, 1.0 / 0.017)
                            + 0.007 * ridge(drag + 0.043 - 0.018 * z, 1.0 / 0.012))
            } else {
                let run = q.y + 0.32 * q.x.abs() + 0.020 * z + 0.009 * (q.y * 32.0 + side).sin();
                let bunch = if kind == 0 {
                    0.56
                } else {
                    0.22 + 0.70 * ridge(down - 0.58, 1.0 / 0.12) + 0.52 * ridge(up - 0.06, 1.0 / 0.08)
                };
                let s = 0.5 + 0.5 * (run * 86.0).sin();
                0.010 * bunch * s * s
            };
            let wrinkle = wrinkle_base * gathers * (down * 7.0).min(1.0);
            let seed = self.bind[i].w[0].0 as usize;
            let lining = kind == 0 && !ring && tailor.class[seed] == 1;
            let profile = if kind == 0 && !ring {
                let along = (tailor.along[seed] * inv_hem).clamp(0.0, 1.0);
                let ps = (std::f32::consts::PI * along).sin();
                let puff = ps * ps * self.g.profile[5];
                (puff + along * along * along * self.g.profile[6]) * 0.05
            } else if is_last_wear {
                profile_top * (1.0 - down) + self.g.profile[7] * f * 0.12
            } else {
                self.g.profile_at(down)
            };
            let gap = if lining {
                -0.004
            } else {
                extra + fullness + flare + wrinkle + profile
            };
            *q += outward * gap;
            if !bodice {
                q.y += bodice_drop * side2 * f * f;
            }
            // Only the cuff is a finished edge. Shoulder cap edges are hidden
            // seams and must not receive a band around the armhole.
            let finished = kind != 0 || ring || (!lining && tailor.along[seed] > (hem - 0.16).max(hem * 0.88));
            // x = distance from a cut edge, y = vertical position,
            // z = front-facing panel, w = distance down the garment.
            chart.push([
                if self.edge[i] && finished { 0.0 } else { 0.10 },
                down,
                if kind == 0 && !ring {
                    -2.0 - (tailor.along[seed] * inv_hem).clamp(0.0, 1.0)
                } else {
                    z
                },
                hi - q.y,
            ]);
        }
        // Propagate only as far as the widest possible binding.
        for _ in 0..6 {
            let mut changed = false;
            for (i, near) in self.near.iter().enumerate() {
                let pi = p[i];
                let mut best = chart[i][0];
                for &j in near {
                    let j = j as usize;
                    let d = chart[j][0] + pi.distance(p[j]);
                    if d < best {
                        best = d;
                    }
                }
                if best < chart[i][0] {
                    chart[i][0] = best;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.chart = chart;
    }

    // Which way the cloth was laid when it was cut: across and along, metres. The trunk and what hangs from it are cut upright, a sleeve
    // along the arm (third: 1 there), so that a check does not run askew round it. It is laid on the shoulder's own place, and round the
    // arm the front and the back mirror each other: no seam shows in the print
    pub(super) fn lay(&mut self, tailor: &super::Tailor, r: &crate::human::Rest, arms: [(usize, usize); 2]) {
        let flat = |p: Vec3| {
            let x = p.x.abs();
            let k = ((x - 0.055) / 0.165).clamp(0.0, 1.0);
            [p.x + 0.58 * p.z * p.x.signum() * k * k * (3.0 - 2.0 * k), p.y, 0.0]
        };
        let sleeves = arms.map(|(a, b)| {
            let (from, to) = (r.j[a], r.j[b]);
            let axis = (to - from).normalize_or(Vec3::NEG_Y);
            let out = (Vec3::X * from.x.signum()).reject_from(axis).normalize_or(Vec3::Y);
            (from, axis, out, axis.cross(out), from.distance(to).max(0.1), flat(from + out * 0.05))
        });
        // without sleeves the third says how far it is to the edge of the armhole: -10 at the edge, -11 a metre inside
        let holes = self.g.sleeveless().then(|| tailor.armholes(r));
        if let Some(holes) = holes {
            let cut = |p: &Vec3| -10.0 - super::armhole(&holes, *p).clamp(-1.0, 1.0);
            self.grain = self.rest.iter().map(|p| [flat(*p)[0], p.y, cut(p)]).collect();
            return;
        }
        self.grain = self
            .rest
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let seed = self.bind[i].w[0].0 as usize;
                let class = tailor.class[seed];
                if self.g.kind() != 0 || i >= self.tube || !matches!(class, 2 | 3) {
                    return flat(*p);
                }
                let (from, axis, out, across, len, at) = sleeves[(p.x * sleeves[0].0.x < 0.0) as usize];
                let q = *p - from;
                let s = q.dot(axis);
                let thick = 0.054 - 0.020 * (s / len).clamp(0.0, 1.0);
                let round = q.dot(across).abs().atan2(q.dot(out)) * thick;
                [at[0] - from.x.signum() * round, at[1] - s, 1.0]
            })
            .collect();
    }
    pub(super) fn points(&self, out: &mut Vec<ClothVertex>, inspect: bool) {
        let mut sum = Vec::new();
        let mut squeeze = Vec::new();
        let mut normals = Vec::new();
        self.points_with(out, inspect, &mut sum, &mut squeeze, &mut normals);
    }

    pub(super) fn points_with(
        &self,
        out: &mut Vec<ClothVertex>,
        inspect: bool,
        sum: &mut Vec<([f32; 6], f32)>,
        squeeze: &mut Vec<[f32; 6]>,
        normals: &mut Vec<Vec3>,
    ) {
        strain_into(&self.rest, &self.sim.x, &self.sim.tri, g_shrink(&self.g), sum, squeeze);
        self.shell.normals_into(&self.sim.x, normals);
        let (g, c, t) = (self.g, self.g.colour(), self.g.accent());
        let d = g.design;
        let shrink = g.shrink();
        let pocket = if g.wear == WEARS.len() - 1 { 0.0 } else { d[15] };
        let cloth_f = g.cloth() as f32;
        let pat_f = (d[6] * 5.0).round();
        let rep_f = 0.014 + d[7] * 0.12;
        let clos_f = (d[14] * 2.0).round();
        let kind_f = if inspect { -1.0 } else { g.kind() as f32 };
        out.reserve(normals.len());
        for (i, &q) in normals.iter().enumerate() {
            let (p, b, n) = (self.sim.x[i], self.rest[i], self.rest_n[i]);
            let [edge, _, front, drop] = self.chart[i];
            let mut shade = c;
            if inspect {
                let mut strain = 0.0f32;
                for &j in &self.near[i] {
                    let j = j as usize;
                    let len = b.distance(self.rest[j]) * shrink;
                    if len > 0.001 {
                        strain = strain.max(p.distance(self.sim.x[j]) / len - 1.0);
                    }
                }
                shade = Vec3::new(0.028, 0.36, 0.39)
                    .lerp(Vec3::new(1.0, 0.07, 0.01), (strain * 5.0).clamp(0.0, 1.0));
            }
            out.push([
                p.x,
                p.y,
                p.z,
                q.x,
                q.y,
                q.z,
                b.x,
                b.y,
                b.z,
                n.x,
                n.y,
                n.z,
                shade.x,
                shade.y,
                shade.z,
                edge,
                d[4],
                front,
                drop,
                t.x,
                t.y,
                t.z,
                cloth_f,
                pat_f,
                rep_f,
                d[8],
                d[12],
                d[13],
                clos_f,
                pocket,
                kind_f,
                squeeze[i][0],
                squeeze[i][1],
                squeeze[i][2],
                squeeze[i][3],
                squeeze[i][4],
                squeeze[i][5],
                self.grain[i][0],
                self.grain[i][1],
                self.grain[i][2],
            ]);
        }
    }
}

impl Wardrobe {
    pub fn text(&self) -> String {
        let shoes = self.rack.shoes.map(|i| format!("cloth.shoes {}\n", super::cuts::CUTS[i].0));
        self.worn.iter().flatten().map(Garment::line).chain(shoes).collect()
    }
    pub fn read(&mut self, name: &str, data: &str) {
        if name == "shoes" {
            self.rack.shoes = super::cuts::by_name(data);
        }
        if name == "none" {
            self.worn.fill(None);
        }
        if let Some(i) = SLOTS.iter().position(|s| *s == name) {
            self.worn[i] = Garment::parse(i, data);
        }
    }
    pub fn load_design(&mut self, path: &Path) -> io::Result<()> {
        let data = std::fs::read_to_string(path)?;
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "Invalid wardrobe file");
        let single = path.extension().is_some_and(|e| e == "garment");
        let mut next = if single { self.worn } else { [None; 3] };
        let mut shoes = self.rack.shoes.filter(|_| single);
        let mut seen = [false; 3];
        for line in data
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (name, values) = line
                .strip_prefix("cloth.")
                .and_then(|l| l.split_once(' '))
                .ok_or_else(bad)?;
            if name == "shoes" {
                shoes = super::cuts::by_name(values);
                continue;
            }
            let i = SLOTS.iter().position(|s| *s == name).ok_or_else(bad)?;
            if seen[i] || (single && seen.contains(&true)) {
                return Err(bad());
            }
            seen[i] = true;
            next[i] = Some(Garment::parse(i, values).ok_or_else(bad)?);
        }
        if !seen.contains(&true) {
            return Err(bad());
        }
        self.worn = next;
        self.rack.shoes = shoes;
        Ok(())
    }
    pub fn save_design(&self, layer: Option<usize>) -> io::Result<String> {
        let (name, ext, data) = if let Some(i) = layer {
            let g = self.worn[i].ok_or_else(|| io::Error::other("Choose a garment first"))?;
            (g.name().replace(' ', "_"), "garment", g.line())
        } else {
            ("look".into(), "outfit", self.text())
        };
        if data.is_empty() {
            return Err(io::Error::other("Empty outfit"));
        }
        std::fs::create_dir_all(LIBRARY)?;
        for i in 1.. {
            let file = format!("{name}-{i:03}.{ext}");
            match std::fs::File::create_new(Path::new(LIBRARY).join(&file)) {
                Ok(mut f) => {
                    writeln!(f, "# treeworld wardrobe 1\n{data}")?;
                    return Ok(file);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
    pub fn export(&self, gpu: &crate::Gpu, dir: &Path) -> io::Result<()> {
        if self.pieces.is_empty() {
            return Err(io::Error::other("Empty outfit"));
        }
        if dir.exists() && dir.read_dir()?.next().is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Choose an empty export folder",
            ));
        }
        std::fs::create_dir_all(dir)?;
        let mut obj = io::BufWriter::new(std::fs::File::create_new(dir.join("fitted.obj"))?);
        let mut mtl = std::fs::File::create_new(dir.join("fabric.mtl"))?;
        let mut recipe = std::fs::File::create_new(dir.join("design.outfit"))?;
        write!(recipe, "{}", self.text())?;
        writeln!(obj, "# Fitted rest mesh, metres, Y up\nmtllib fabric.mtl")?;
        let bake = Baker::new(gpu);
        let mut start = 1;
        let mut uv_start = 1;
        for (k, p) in self.pieces.iter().enumerate() {
            let name = format!(
                "{}_{}_{}",
                SLOTS[p.g.layer],
                p.g.name().replace(' ', "_"),
                k
            );
            let atlas = bake.write(gpu, p, &dir.join(format!("{name}.png")))?;
            writeln!(
                mtl,
                "newmtl {name}\nKd 1 1 1\nmap_Kd {name}.png\nNs {}\n",
                [8, 12, 78, 10, 6, 48][p.g.cloth()]
            )?;
            writeln!(obj, "o {name}\nusemtl {name}")?;
            let mut rest = p.rest.clone();
            // Export the joined waist, matching the constraint used in motion.
            if p.g.wear == WEARS.len() - 1 {
                if let Some(upper) = self.pieces.get(k + 1).filter(|u| {
                    u.g.layer == p.g.layer && u.g.kind() == 0 && p.around == super::TUBE
                }) {
                    rest[..p.around].copy_from_slice(&upper.rest[upper.rest.len() - p.around..]);
                }
            }
            for v in &rest {
                writeln!(obj, "v {} {} {}", v.x, v.y, v.z)?;
            }
            for n in p.shell.normals(&rest) {
                writeln!(obj, "vn {} {} {}", n.x, n.y, n.z)?;
            }
            for (i, f) in p.quads.iter().enumerate() {
                for [u, v] in atlas.uv(i) {
                    writeln!(obj, "vt {u} {v}")?;
                }
                write!(obj, "f")?;
                for &v in f {
                    let v = v + start;
                    write!(obj, " {v}/{uv_start}/{v}")?;
                    uv_start += 1;
                }
                writeln!(obj)?;
            }
            start += p.rest.len() as u32;
        }
        obj.flush()
    }
    pub fn export_next(&self, gpu: &crate::Gpu) -> io::Result<String> {
        let root = Path::new(LIBRARY).join("exports");
        let dir = (1..)
            .map(|i| root.join(format!("look-{i:03}")))
            .find(|p| !p.exists())
            .unwrap();
        self.export(gpu, &dir)?;
        Ok(format!(
            "exports/{}",
            dir.file_name().unwrap().to_string_lossy()
        ))
    }
}

pub fn library() -> Vec<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(LIBRARY)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            matches!(
                p.extension().and_then(|s| s.to_str()),
                Some("garment" | "outfit")
            )
        })
        .collect();
    paths.sort();
    paths
}

const ATTRIBUTES: [wgpu::VertexAttribute; 12] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x3, 4 => Float32x3,
    5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x3, 10 => Float32x3, 11 => Float32x3];
pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: VERTEX_BYTES,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

// Each quad gets its own island, avoiding UV overlap for all cuts. A two-texel
// gutter around every island is filled with a copy of its boundary.
const TILE: usize = 32;
const PAD: usize = 2;
struct Atlas {
    size: usize,
}
impl Atlas {
    fn uv(&self, i: usize) -> [[f32; 2]; 4] {
        let cols = self.size / TILE;
        let (x, y) = ((i % cols) * TILE, (i / cols) * TILE);
        let span = TILE - PAD * 2;
        [(0, 0), (span, 0), (span, span), (0, span)].map(|(u, v)| {
            [
                (x + PAD + u) as f32 / self.size as f32,
                1.0 - (y + PAD + v) as f32 / self.size as f32,
            ]
        })
    }
}
struct Baker(wgpu::RenderPipeline);
impl Baker {
    const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
    fn new(gpu: &crate::Gpu) -> Self {
        let dv = &gpu.device;
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("wardrobe textures"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}",
                    include_str!("human.wgsl"),
                    include_str!("cloth.wgsl")
                )
                .into(),
            ),
        });
        Self(dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("wardrobe textures"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("vs_atlas"),
                compilation_options: Default::default(),
                buffers: &[Some(vertex_layout())],
            },
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("fs_atlas"),
                compilation_options: Default::default(),
                targets: &[Some(Self::FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        }))
    }
    fn write(&self, gpu: &crate::Gpu, p: &Piece, path: &Path) -> io::Result<Atlas> {
        use wgpu::util::DeviceExt;
        let atlas = Atlas {
            size: ((p.quads.len() as f64).sqrt().ceil() as usize * TILE).next_multiple_of(64),
        };
        let n = atlas.size as u32;
        let dv = &gpu.device;
        let mut data = Vec::new();
        p.points(&mut data, false);
        let mut vertices = Vec::with_capacity(p.quads.len() * 6);
        for (i, f) in p.quads.iter().enumerate() {
            let uv = atlas.uv(i);
            for k in [0, 1, 2, 0, 2, 3] {
                let mut v = data[f[k] as usize];
                v[..3].copy_from_slice(&[uv[k][0] * 2.0 - 1.0, uv[k][1] * 2.0 - 1.0, 0.0]);
                vertices.push(v);
            }
        }
        let vb = dv.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UV islands"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let size = wgpu::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        };
        let target = dv.create_texture(&wgpu::TextureDescriptor {
            label: Some("baked fabric"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let read = dv.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fabric readback"),
            size: (n * n * 4) as u64,
            mapped_at_creation: false,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        });
        let mut cmd = dv.create_command_encoder(&Default::default());
        {
            let mut pass = cmd.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bake base color"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.0);
            pass.set_vertex_buffer(0, vb.slice(..));
            pass.draw(0..vertices.len() as u32, 0..1);
        }
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * n),
            rows_per_image: Some(n),
        };
        cmd.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout,
            },
            size,
        );
        gpu.queue.submit(Some(cmd.finish()));
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        crate::wait(gpu);
        let mut bytes = read
            .slice(..)
            .get_mapped_range()
            .map_err(|_| io::Error::other("Atlas readback failed"))?
            .to_vec();
        let clamp = |x: usize| x / TILE * TILE + (x % TILE).clamp(PAD, TILE - PAD - 1);
        for y in 0..atlas.size {
            for x in 0..atlas.size {
                let src = (clamp(y) * atlas.size + clamp(x)) * 4;
                let dst = (y * atlas.size + x) * 4;
                if src != dst {
                    bytes.copy_within(src..src + 4, dst);
                }
            }
        }
        let mut png = png::Encoder::new(io::BufWriter::new(std::fs::File::create_new(path)?), n, n);
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        let mut writer = png.write_header()?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
        Ok(atlas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_patterns_round_trip_in_each_supported_layer() {
        for (i, item) in WEARS.iter().enumerate().filter(|(_, w)| w.1 < 2) {
            for layer in 0..3 {
                if item.1 != usize::from(layer == 1) {
                    continue;
                }
                let mut g = Garment::template(i, layer);
                for k in 0..35 {
                    g.set(k, k as f32 / 35.0);
                }
                let mut w = Wardrobe::default();
                let line = g.line();
                let (slot, data) = line
                    .strip_prefix("cloth.")
                    .unwrap()
                    .split_once(' ')
                    .unwrap();
                w.read(slot, data);
                assert_eq!(w.worn[layer], Some(g));
                assert_eq!(w.text(), line);
            }
        }
    }

    #[test]
    fn legacy_and_bad_input() {
        let g = Garment::parse(0, "t-shirt;0.7;0.2;0.3;0.4;0.5;0.6;0.7;0.8").unwrap();
        assert_eq!(g.k[0], 0.7);
        assert_eq!(g.motion, [0.5; 3]);
        assert!(Garment::parse(0, "trousers").is_none());
        assert!(Garment::parse(0, "dress;NaN").is_none());
        assert!(Garment::parse(2, "skirt_of_a_dress").is_none());
        assert_eq!(Garment::parse(0, "shirt;5;-2").unwrap().k[..2], [1.0, 0.0]);
    }

    #[test]
    fn starter_designs_load_and_single_garments_preserve_other_layers() {
        let mut w = Wardrobe::default();
        for file in [
            "Field jacket.outfit",
            "Argyle.outfit",
            "Mulberry.outfit",
            "Marina.outfit",
        ] {
            w.load_design(&Path::new(LIBRARY).join(file)).unwrap();
            assert!(w.worn[0].is_some() && w.worn[1].is_some());
        }
        let old = w.worn;
        w.load_design(&Path::new(LIBRARY).join("Indigo overshirt.garment"))
            .unwrap();
        assert_eq!(w.worn[..2], old[..2]);
        assert!(w.worn[2].is_some());
    }
}
