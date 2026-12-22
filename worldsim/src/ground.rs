// The shape of the land, to the centimetre: what height.bin and river.bin say for every 64 m, and between them the hills, cliffs, river beds
// and hummocks the shaders work out (common.wgsl in the game). The game stands on it (src/world.rs there), and whoever settles the land looks
// here where the water really runs. The words have to stay the same as in common.wgsl.
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xffffff) as f32 / 16777215.0
}
pub fn vnoise(px: impl Into<f64>, py: impl Into<f64>) -> f32 {
    let (px, py) = (px.into(), py.into());
    let (ix, iy) = (px.floor(), py.floor());
    let (fx, fy) = ((px - ix) as f32, (py - iy) as f32);
    let q = |f: f32| f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (ux, uy) = (q(fx), q(fy));
    let (x, y) = (ix as i32, iy as i32);
    let (a, b, c, d) = (hash2(x, y), hash2(x + 1, y), hash2(x, y + 1), hash2(x + 1, y + 1));
    let l0 = a + (b - a) * ux;
    let l1 = c + (d - c) * ux;
    l0 + (l1 - l0) * uy
}
pub fn fbm(px: impl Into<f64>, py: impl Into<f64>, oct: i32) -> f32 {
    let (mut px, mut py) = (px.into(), py.into());
    let (mut a, mut s, mut n) = (0.5f32, 0.0f32, 0.0f32);
    for _ in 0..oct {
        s += a * vnoise(px, py);
        n += a;
        a *= 0.5;
        px = px * 2.03 + 17.1;
        py = py * 2.03 + 9.7;
    }
    s / n
}
pub fn ridged(px: impl Into<f64>, py: impl Into<f64>, oct: i32) -> f32 {
    let (mut px, mut py) = (px.into(), py.into());
    let (mut a, mut s, mut n, mut w) = (0.5f32, 0.0f32, 0.0f32, 1.0f32);
    for _ in 0..oct {
        let v = 1.0 - (2.0 * vnoise(px, py) - 1.0).abs();
        let r = v * v * w;
        s += a * r;
        n += a;
        w = (r * 1.8).clamp(0.0, 1.0);
        a *= 0.5;
        px = px * 2.03 + 17.1;
        py = py * 2.03 + 9.7;
    }
    s / n
}
// value noise with its gradient, and the eroded fbm built on it: identical to vnoise_d / eroded in common.wgsl
pub fn vnoise_d(px: impl Into<f64>, py: impl Into<f64>) -> (f32, f32, f32) {
    let (px, py) = (px.into(), py.into());
    let (ix, iy) = (px.floor(), py.floor());
    let (fx, fy) = ((px - ix) as f32, (py - iy) as f32);
    let q = |f: f32| f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let dq = |f: f32| 30.0 * f * f * (f * (f - 2.0) + 1.0);
    let (ux, uy) = (q(fx), q(fy));
    let (x, y) = (ix as i32, iy as i32);
    let (a, b, c, d) = (hash2(x, y), hash2(x + 1, y), hash2(x, y + 1), hash2(x + 1, y + 1));
    let (k1, k2, k4) = (b - a, c - a, a - b - c + d);
    (a + k1 * ux + k2 * uy + k4 * ux * uy, dq(fx) * (k1 + k4 * uy), dq(fy) * (k2 + k4 * ux))
}
pub fn eroded(px: impl Into<f64>, py: impl Into<f64>, oct: i32) -> f32 {
    let (mut px, mut py) = (px.into(), py.into());
    let (mut a, mut s, mut n, mut dx, mut dy) = (0.5f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for _ in 0..oct {
        let (v, gx, gy) = vnoise_d(px, py);
        dx += gx;
        dy += gy;
        s += a * v / (1.0 + dx * dx + dy * dy);
        n += a;
        a *= 0.5;
        let (qx, qy) = (0.8 * px - 0.6 * py, 0.6 * px + 0.8 * py);
        px = qx * 2.03 + 17.1;
        py = qy * 2.03 + 9.7;
    }
    s / n
}
pub fn sstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub const BED: f32 = 26.0;
pub const LW_D: f32 = 64.0;
const LW_D8: f64 = 64.0;
pub const LAKE_C: f32 = 2400.0;
pub const LW_LOW: f32 = -1500.0;
pub const LW_STEP: f32 = 6500.0 / 65535.0;
pub const NO_LAKE: f32 = -1.0e9;
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn at(x: i32, z: i32) -> usize {
    ((z & 4095) * 4096 + (x & 4095)) as usize
}
// as the game has them if nobody moves a slider: sea level, mountains, hills, rivers, lakes, cliffs, bumps
pub const USUAL: [f32; 7] = [0.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
#[derive(Clone, Copy)]
pub struct Shape<'a> {
    pub h: &'a [[u16; 2]], // height, level of the lake
    pub r: &'a [u32],      // nodes of rivers
    pub k: [f32; 7],
    pub rise: f32, // how much higher than usual rivers and lakes stand
}
impl Shape<'_> {
    pub fn lw_cell(&self, x: i32, z: i32) -> f32 {
        LW_LOW + LW_STEP * self.h[at(x, z)][0] as f32
    }
    pub fn lw_lake(&self, x: i32, z: i32) -> f32 {
        let l = self.h[at(x, z)][1];
        if l == 0 { NO_LAKE } else { LW_LOW + LW_STEP * l as f32 }
    }
    // height and slope
    pub fn lw_base(&self, x: f64, z: f64) -> (f32, f32, f32) {
        let (qx, qz) = (x / LW_D8 - 0.5, z / LW_D8 - 0.5);
        let (ix, iz) = (qx.floor(), qz.floor());
        let w = |f: f32| [((-0.5 * f + 1.0) * f - 0.5) * f, (1.5 * f - 2.5) * f * f + 1.0, ((-1.5 * f + 2.0) * f + 0.5) * f, (0.5 * f - 0.5) * f * f];
        let dw = |f: f32| [(-1.5 * f + 2.0) * f - 0.5, (4.5 * f - 5.0) * f, (-4.5 * f + 4.0) * f + 0.5, (1.5 * f - 1.0) * f];
        let (fx, fz) = ((qx - ix) as f32, (qz - iz) as f32);
        let (wx, wz, dx, dz) = (w(fx), w(fz), dw(fx), dw(fz));
        let mut o = (0.0f32, 0.0f32, 0.0f32);
        for j in 0..4 {
            let (mut a, mut b) = (0.0, 0.0);
            for i in 0..4 {
                let h = self.lw_cell(ix as i32 + i as i32 - 1, iz as i32 + j as i32 - 1);
                a += h * wx[i];
                b += h * dx[i];
            }
            o.0 += a * wz[j];
            o.1 += b * wz[j];
            o.2 += a * dz[j];
        }
        (o.0, o.1 / LW_D, o.2 / LW_D)
    }
    pub fn raw(&self, x: f64, z: f64) -> f32 {
        let b = self.lw_base(x, z);
        let s = (b.1 * b.1 + b.2 * b.2).sqrt().min(1.0);
        let near = 0.22 + 0.78 * sstep(2.0, 26.0, b.0.abs());
        let mut h = b.0;
        h += near * self.k[2] * ((fbm(x * 0.0031 + 11.0, z * 0.0031 + 7.0, 3) - 0.47) * (8.0 + 26.0 * s) + (eroded(x * 0.0105 + 3.0, z * 0.0105 + 29.0, 5) - 0.30) * (3.0 + 60.0 * s));
        let mm = sstep(0.16, 0.55, s) * self.k[1].min(2.0);
        if mm > 0.001 {
            let qx = x + ((vnoise(x * 0.0042 + 13.0, z * 0.0042 + 71.0) - 0.5) * 130.0) as f64;
            let qz = z + ((vnoise(x * 0.0042 + 57.0, z * 0.0042 + 29.0) - 0.5) * 130.0) as f64;
            h += mm * (ridged(qx * 0.0058 + 5.0, qz * 0.0058 + 3.0, 5) - 0.36) * (26.0 + 62.0 * s);
            let k = self.k[5] * sstep(0.25, 0.60, s) * sstep(0.30, 0.60, vnoise(x * 0.0021 + 77.0, z * 0.0021 + 5.0)) * sstep(0.22, 0.62, vnoise(x * 0.0095 + 6.0, z * 0.0095 + 45.0));
            if k > 0.0 {
                let u = h / BED + vnoise(x * 0.0030 + 3.0, z * 0.0030 + 8.0) * 3.4 + vnoise(x * 0.031 + 19.0, z * 0.031 + 2.0) * 0.35;
                let f = u - u.floor();
                let hard = hash2(u.floor() as i32, 4127);
                h += k * BED * 0.92 * sstep(0.35, 0.80, hard) * (sstep(0.55, 0.95, f) - f);
            }
        }
        h - self.k[0]
    }
    pub fn lw_node(&self, x: i32, z: i32) -> u32 {
        self.r[at(x, z)]
    }
    // place (from the corner of the cell c0), level, half the width
    pub fn lw_spot(&self, x: i32, z: i32, k: u32, c0: (i32, i32)) -> [f32; 4] {
        let q = ((x - c0.0) as f32 * LW_D + (k & 63) as f32 + 0.5, (z - c0.1) as f32 * LW_D + (k >> 6 & 63) as f32 + 0.5);
        if k >> 12 & 15 == 0 {
            let l = self.lw_lake(x, z);
            return [q.0, q.1, if l < -1.0e8 { 0.0 } else { l }, -1.0];
        }
        [q.0, q.1, self.lw_cell(x, z) - (k >> 24 & 127) as f32 * 0.06, 0.6 * ((k >> 16 & 255) as f32 / 255.0 * 5.0106353).exp()]
    }
    // (`mid` comes back as the way from the place asked for)
    pub fn river(&self, x: f64, z: f64) -> Option<River> {
        let c0 = ((x / LW_D8).floor() as i32, (z / LW_D8).floor() as i32);
        if self.lw_node(c0.0, c0.1) >> 31 == 0 {
            return None;
        }
        let w = [
            (x - c0.0 as f64 * LW_D8) as f32 + (vnoise(x * 0.019 + 5.0, z * 0.019 + 88.0) - 0.5) * 17.0,
            (z - c0.1 as f64 * LW_D8) as f32 + (vnoise(x * 0.019 + 64.0, z * 0.019 + 12.0) - 0.5) * 17.0,
        ];
        let mut o = River { bank: 1.0e6, level: 0.0, half: 0.0, mid: [0.0; 2], way: [1.0, 0.0], fall: 0.0 };
        let (mut sw, mut sy, mut sh) = (0.0f32, 0.0f32, 0.0f32);
        for j in -2..=2 {
            for i in -2..=2 {
                let u = (c0.0 + i, c0.1 + j);
                let ku = self.lw_node(u.0, u.1);
                let du = (ku >> 12 & 15) as usize;
                if du == 0 {
                    continue;
                }
                let c = (u.0 + WAY[du].0, u.1 + WAY[du].1);
                let kc = self.lw_node(c.0, c.1);
                let dc = (kc >> 12 & 15) as usize;
                let a0 = self.lw_spot(u.0, u.1, ku, c0);
                let mut b = self.lw_spot(c.0, c.1, kc, c0);
                if b[3] < 0.0 {
                    b[3] = a0[3];
                }
                let mut e = b;
                if dc != 0 {
                    let d = (c.0 + WAY[dc].0, c.1 + WAY[dc].1);
                    e = self.lw_spot(d.0, d.1, self.lw_node(d.0, d.1), c0);
                    if e[3] < 0.0 {
                        e[3] = b[3];
                    }
                    e = std::array::from_fn(|i| (b[i] + e[i]) * 0.5);
                }
                let a: [f32; 4] = std::array::from_fn(|i| (a0[i] + b[i]) * 0.5);
                let out = |k: usize| (a[k].min(b[k]).min(e[k]) - w[k]).max(w[k] - a[k].max(b[k]).max(e[k])).max(0.0);
                if out(0) * out(0) + out(1) * out(1) > 14400.0 {
                    continue;
                }
                let v1 = [b[0] - a[0], b[1] - a[1]];
                let v2 = [a[0] - 2.0 * b[0] + e[0], a[1] - 2.0 * b[1] + e[1]];
                let q = |t: f32| [a[0] + (2.0 * v1[0] + v2[0] * t) * t - w[0], a[1] + (2.0 * v1[1] + v2[1] * t) * t - w[1]];
                let dot = |a: [f32; 2], b: [f32; 2]| a[0] * b[0] + a[1] * b[1];
                let (mut t, mut best) = (0.0f32, 1.0e12f32);
                for k in 0..=4 {
                    let p = q(k as f32 * 0.25);
                    if dot(p, p) < best {
                        (best, t) = (dot(p, p), k as f32 * 0.25);
                    }
                }
                for _ in 0..3 {
                    let p = q(t);
                    let g1 = [2.0 * (v1[0] + v2[0] * t), 2.0 * (v1[1] + v2[1] * t)];
                    t = (t - dot(p, g1) / (dot(g1, g1) + 2.0 * dot(p, v2)).max(0.25 * dot(g1, g1) + 1.0)).clamp(0.0, 1.0);
                }
                let m = q(t);
                let s = dot(m, m).sqrt();
                let y = mix(mix(a[2], b[2], t), mix(b[2], e[2], t), t);
                let hw = mix(mix(a[3], b[3], t), mix(b[3], e[3], t), t);
                let g = 1.0 / ((s - hw).max(0.0) + 0.6);
                let k = g * g * g;
                sw += k;
                sy += k * y;
                sh += k * hw;
                if s - hw < o.bank {
                    o.bank = s - hw;
                    o.mid = [m[0], m[1]];
                    let g1 = [v1[0] + v2[0] * t, v1[1] + v2[1] * t];
                    let l = dot(g1, g1).sqrt().max(1.0e-3);
                    o.way = [g1[0] / l, g1[1] / l];
                    o.fall = mix(a[2] - b[2], b[2] - e[2], t).max(0.0) / l;
                }
            }
        }
        if sw > 0.0 {
            o.level = sy / sw;
            o.half = sh / sw;
            return Some(o);
        }
        None
    }
    pub fn land(&self, x: f64, z: f64) -> (f32, f32) {
        let mut h = self.raw(x, z);
        let mut water = 0.0f32;
        let (mut above, mut fresh) = (h, 0.0f32);
        let mut lk = NO_LAKE;
        if h > -8.0 {
            let (cx, cz) = ((x / LW_D8 - 0.5).floor() as i32, (z / LW_D8 - 0.5).floor() as i32);
            lk = self.lw_lake(cx, cz).max(self.lw_lake(cx + 1, cz)).max(self.lw_lake(cx, cz + 1)).max(self.lw_lake(cx + 1, cz + 1));
            if lk > 0.5 {
                let a = h - lk;
                h = lk + a * mix(0.35, 1.0, sstep(0.0, 7.0, a.abs()));
                fresh = 1.0 - sstep(1.5, 14.0, h - lk);
                above = mix(h, (h - lk) * 3.0, fresh);
                if h < lk + 1.5 {
                    water = lk;
                }
            }
        }
        let rv = self.k[3].min(1.0);
        if rv > 0.001 && h > -8.0 {
            if let Some(r) = self.river(x, z) {
                let reach = 26.0 + 1.3 * r.half;
                if r.bank < reach {
                    let w = r.level;
                    let k = sstep(2.0, reach, r.bank);
                    let u = 1.0 + r.bank / r.half.max(0.3);
                    let y = if r.bank < 0.0 { w - (0.28 + 0.085 * r.half).min(4.2) * (1.0 - u * u) } else { w + r.bank * 0.09 };
                    let mut cut = (h - y) * (1.0 - k) * rv;
                    if cut > 60.0 {
                        cut = 60.0 + 40.0 * (1.0 - (-(cut - 60.0) / 40.0).exp());
                    }
                    if h < lk.max(0.0) {
                        cut = cut.max(0.0);
                    }
                    h -= cut;
                    let by = (1.0 - k) * rv * sstep(0.0, 3.0, w);
                    fresh = fresh.max(by);
                    above = mix(above, (h - w) * 3.0, by);
                    if w > 0.05 && r.bank < 5.0 && w > lk - 0.05 {
                        water = w;
                    }
                }
            }
        }
        if h.abs() < 12.0 {
            h = beach(h + (vnoise(x * 0.031 + 12.0, z * 0.031 + 50.0) - 0.5) * 2.6 * (1.0 - sstep(0.0, 8.0, h.abs())) * (1.0 - fresh));
            water = beach(water);
            above = mix(h, above, (fresh * 4.0).min(1.0));
        }
        (h + self.bumps(x, z, above, fresh), if water > 1.0 { water + self.rise * sstep(1.0, 3.0, water) } else { water })
    }
    // the land's small shapes: as bumps in common.wgsl
    pub fn bumps(&self, x: f64, z: f64, above: f32, by: f32) -> f32 {
        let sea = mix(0.30 * sstep(-7.0, -2.0, above), 1.0, sstep(1.0, 5.0, above));
        let k = self.k[6] * mix(sea, sstep(1.5, 7.0, above), (by * 4.0).min(1.0));
        if k <= 0.0 {
            return 0.0;
        }
        let m = 0.35 + 1.05 * vnoise(x * 0.017 + 31.0, z * 0.017 + 77.0);
        let a = vnoise((0.8 * x - 0.6 * z) * 0.113 + 9.0, (0.6 * x + 0.8 * z) * 0.113 + 4.0);
        let b = vnoise((0.96 * x + 0.28 * z) * 0.29 + 3.0, (0.96 * z - 0.28 * x) * 0.29 + 61.0);
        let c = vnoise((0.5 * x - 0.866 * z) * 0.81 + 47.0, (0.866 * x + 0.5 * z) * 0.81 + 8.0);
        k * m * ((a - 0.5) * 0.74 + (b - 0.5) * 0.40 + (c - 0.5) * 0.15)
    }
}
const WAY: [(i32, i32); 9] = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
pub struct River {
    pub bank: f32, // metres to the bank, negative: in the water
    pub level: f32,
    pub half: f32, // half its width
    pub mid: [f32; 2],
    pub way: [f32; 2],
    pub fall: f32,
}
// the beach: as beach in common.wgsl
pub fn beach(h: f32) -> f32 {
    h * mix(0.19, 1.0, sstep(0.0, 12.0, h.abs()))
}
#[cfg(test)]
mod tests {
    use super::*;
    // a river coming down to the sea after long rain: the higher water must run out without a step (as flood in common.wgsl)
    #[test]
    fn high_water_has_no_step() {
        let mut h = vec![[0u16; 2]; 4096 * 4096];
        let r = vec![0u32; 4096 * 4096];
        let code = |y: f32| ((y - LW_LOW) / LW_STEP).round() as u16;
        let mut last: Option<(f32, f32)> = None;
        for k in 0..=140 {
            // a lake over low ground, a little higher every time, until it is well over the 3 m from which it rises in full (the beach lowers it)
            let level = 0.6 + k as f32 * 0.05;
            for z in 0..4 {
                for x in 0..4 {
                    h[at(x, z)] = [code(level - 3.0), code(level)];
                }
            }
            let water = |rise: f32| Shape { h: &h, r: &r, k: USUAL, rise }.land(96.0, 96.0).1;
            let (usual, high) = (water(0.0), water(0.42));
            assert!(usual > 0.0 && high >= usual && high - usual <= 0.421, "{usual} {high}");
            if let Some((u, v)) = last {
                assert!(high - v <= (usual - u) * 1.4 + 1e-3, "a step at {usual}: {v} to {high}");
            }
            last = Some((usual, high));
        }
        assert!((last.unwrap().1 - last.unwrap().0 - 0.42).abs() < 1e-3);
    }
}
