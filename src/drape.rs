//! Lightweight secondary motion. Like the groom guides, each run of fabric
//! has an animated target, inertia, gravity, and a limited segment length.
//! The cut supplies the links. No global solver or cloth self-contact.
use super::{Bind, Garment, CLOTHS};
use glam::Vec3;

#[derive(Default)]
pub(super) struct Chains {
    links: Vec<(u32, u32)>,
    rest_len: Vec<f32>,
    posed_delta: Vec<Vec3>,
    previous: Vec<Vec3>,
    ride: Vec<Vec3>,
    offset: Vec<Vec3>,
    old: Vec<Vec3>,
    forces: Vec<Vec3>,
    mobility: Vec<f32>,
    limits: Vec<f32>,
    lengths: Vec<f32>,
    target2: Vec<f32>,
    flex_arr: Vec<f32>,
    k_arr: Vec<f32>,
    inv_denom: Vec<f32>,
    slack: Vec<f32>,
    y_lim: Vec<f32>,
    scale2: Vec<f32>,
    crest: Vec<f32>,
    compression: Vec<f32>,
    load: Vec<f32>,
}

impl Chains {
    pub fn fit(&mut self, rest: &[Vec3], faces: &[[u32; 4]]) {
        self.links.clear();
        self.rest_len.clear();
        // A shallow bias in material space sets the direction of buckling.
        // The amplitude comes from measured shortening of the moving edges.
        self.crest = rest
            .iter()
            .map(|p| {
                let bias = 0.33 * p.x.abs() + 0.14 * p.z + 0.012 * (p.y * 19.0 + p.x * 11.0).sin();
                let v = 0.5 + 0.5 * ((p.y + bias) * 96.0).sin();
                v * v
            })
            .collect();
        self.load.resize(rest.len(), 0.0);
        self.compression.resize(rest.len(), 0.0);
        let mut raw: Vec<(u32, u32, f32)> = Vec::with_capacity(faces.len() * 4);
        for f in faces {
            for k in 0..4 {
                let (a, b) = (f[k], f[(k + 1) % 4]);
                let length = rest[a as usize].distance(rest[b as usize]);
                if length > 0.0001 {
                    raw.push((a.min(b), a.max(b), length));
                }
            }
        }
        raw.sort_unstable_by_key(|l| (l.0, l.1));
        raw.dedup_by_key(|l| (l.0, l.1));
        self.links.reserve(raw.len());
        self.rest_len.reserve(raw.len());
        self.scale2.clear();
        self.scale2.reserve(raw.len());
        for (a, b, l) in raw {
            self.links.push((a, b));
            self.rest_len.push(l);
            let s = (0.025 / l).min(1.2);
            self.scale2.push(s * s);
        }
        let nl = self.links.len();
        self.lengths.resize(nl, 0.0);
        self.target2.resize(nl, 0.0);
        self.flex_arr.resize(nl, 0.0);
        self.posed_delta.resize(nl, Vec3::ZERO);
    }

    pub fn reset(&mut self, home: &[Vec3]) {
        let n = home.len();
        self.compression.fill(0.0);
        self.previous.clear();
        self.previous.extend_from_slice(home);
        self.ride.resize(n, Vec3::ZERO);
        self.ride.fill(Vec3::ZERO);
        self.offset.resize(n, Vec3::ZERO);
        self.old.resize(n, Vec3::ZERO);
        self.forces.resize(n, Vec3::ZERO);
        self.mobility.resize(n, 0.0);
        self.limits.resize(n, 0.0);
        self.k_arr.resize(n, 0.0);
        self.inv_denom.resize(n, 0.0);
        self.slack.resize(n, 0.0);
        self.y_lim.resize(n, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn swing(
        &mut self,
        x: &mut [Vec3],
        v: &mut [Vec3],
        home: &[Vec3],
        normal: &[Vec3],
        free: &[f32],
        bind: &[Bind],
        chart: &[[f32; 4]],
        g: &Garment,
        wind: Vec3,
        dt: f32,
        frozen: bool,
    ) {
        if frozen {
            x.copy_from_slice(home);
            v.fill(Vec3::ZERO);
            self.reset(home);
            return;
        }
        let [pull, calm, flow] = CLOTHS[g.cloth()].2;
        let [gravity, bend, damping] = g.motion;
        let strength = 2.0 * g.design[5];
        let skirt = g.kind() == 2;
        let is_top = g.kind() == 0;
        let steps = (dt * 90.0).ceil().max(1.0) as usize;
        let h = dt / steps as f32;
        let inv_dt = 1.0 / dt;
        let inv_h = 1.0 / h;
        let follow = 1.0 - (-dt * 21.0).exp();
        let inv_n = 1.0 / home.len().max(1) as f32;
        let travel = (home.iter().copied().sum::<Vec3>()
            - self.previous.iter().copied().sum::<Vec3>())
            * (inv_dt * inv_n);
        let air = (0.16 / g.stuff().density).sqrt();
        let stiffness = pull * (0.48 + 1.15 * bend) * (if skirt { 0.85 } else { 1.66 });
        let drag = calm * (0.57 + 1.35 * damping) + 2.4;
        let lim_cap = if skirt { 0.20 } else { 0.067 };
        let fall = Vec3::NEG_Y * (9.81 * 2.0 * gravity * if skirt { 1.0 } else { 0.42 });
        let flow_s = flow * strength;
        let damp_base = 1.0 + drag * h;
        let h2 = h * h;
        let flex_k = (210.0 + 810.0 * bend) * h2;
        let y_cap = if skirt { 0.032 } else { 0.013 };
        let n = x.len();
        for i in 0..n {
            let down = chart[i][1];
            let sleeve = is_top && chart[i][2] < -1.5;
            let anchor = if sleeve {
                (-chart[i][2] - 2.0).clamp(0.0, 1.0).sqrt()
            } else {
                (down * 7.0).clamp(0.0, 1.0)
            };
            let movable = if bind[i].hold > 0.3 {
                0.0
            } else {
                anchor * (free[i] * 27.0).min(1.0)
            };
            let weight = movable * strength;
            let lim = (free[i] * flow_s * anchor).min(lim_cap);
            self.mobility[i] = movable;
            self.limits[i] = lim;
            let k = stiffness * (1.0 + 1.7 * (1.0 - movable) - 0.36 * down * down);
            self.k_arr[i] = k;
            self.inv_denom[i] = 1.0 / (damp_base + k * h2);
            self.slack[i] = if skirt { 0.009 + 0.014 * down * down } else { 0.36 * bind[i].ease };
            self.y_lim[i] = -lim.min(y_cap);
            // In the moving frame, change of guide velocity is the inertial load.
            // Filter just that input, keeping the anchors exactly on the skeleton.
            let speed = (home[i] - self.previous[i]) * inv_dt;
            let last = self.ride[i];
            self.ride[i] = last.lerp(speed.clamp_length_max(9.0), follow);
            let inertia = ((last - self.ride[i]) * inv_dt).clamp_length_max(26.0);
            // Travel already contributes to wind. Relative velocity adds only
            // the sweep of a turning hip or arm, including turns on the spot.
            let sweep = (speed - travel).clamp_length_max(4.0);
            let relative = wind - sweep * 0.82;
            let across = relative.dot(normal[i]);
            let pressure = normal[i] * across * across.abs() * 0.29
                + relative * (0.40 + 0.10 * relative.length());
            // A long hem has more leverage. The skirt swings across the
            // hips as well as down, while the waistband stays attached.
            let leverage = if skirt {
                0.56 + down * 1.13
            } else {
                0.58 + 0.44 * down
            };
            self.forces[i] = (fall + (inertia - 2.5 * sweep + pressure * air) * leverage) * weight;
            self.offset[i] = if lim > 0.0 {
                (x[i] - self.previous[i]).clamp_length_max(lim)
            } else {
                Vec3::ZERO
            };
        }
        self.previous.copy_from_slice(home);
        // Joint bending changes the posed length. Limit additional stretch,
        // retaining a small allowance for compression and gathered folds.
        self.load.fill(0.0);
        let stretch_k = 0.028 + 0.055 * (1.0 - bend);
        let n_links = self.links.len();
        for j in 0..n_links {
            let (a, b) = self.links[j];
            let (au, bu) = (a as usize, b as usize);
            let rest = self.rest_len[j];
            let pd = home[bu] - home[au];
            self.posed_delta[j] = pd;
            let posed = pd.length();
            let short = ((rest - posed) / rest.max(0.01)).clamp(0.0, 0.28);
            self.load[au] += short;
            self.load[bu] += short;
            let target = posed + stretch_k * rest.min(posed);
            self.lengths[j] = target;
            self.target2[j] = (target * target).max(1e-12);
            self.flex_arr[j] = flex_k * self.scale2[j];
        }
        let buckle_k = g.design[4] * 0.066 * stiffness * strength;
        for i in 0..n {
            self.compression[i] += (self.load[i].min(0.6) - self.compression[i]) * follow;
            let buckle = self.crest[i] * self.compression[i] * self.mobility[i];
            self.forces[i] += normal[i] * (buckle * buckle_k);
        }
        let solve_link = |j: usize,
                          links: &[(u32, u32)],
                          posed_delta: &[Vec3],
                          lengths: &[f32],
                          target2: &[f32],
                          flex_arr: &[f32],
                          mobility: &[f32],
                          offset: &mut [Vec3]| {
            let (a, b) = links[j];
            let (au, bu) = (a as usize, b as usize);
            let (wa, wb) = (mobility[au], mobility[bu]);
            let wsum = wa + wb;
            if wsum < 0.0001 {
                return;
            }
            let diff = offset[bu] - offset[au];
            let delta = posed_delta[j] + diff;
            let len2 = delta.length_squared();
            let stretch = if len2 > target2[j] {
                1.0 - lengths[j] * len2.sqrt().recip()
            } else {
                0.0
            };
            let correction = (delta * (stretch * 0.86) + diff * flex_arr[j]) * (1.0 / wsum);
            offset[au] += correction * wa;
            offset[bu] -= correction * wb;
        };
        let clamp_verts = |offset: &mut [Vec3], normal: &[Vec3], limits: &[f32], slack: &[f32], y_lim: &[f32]| {
            for i in 0..n {
                let lim = limits[i];
                if lim <= 0.0 {
                    offset[i] = Vec3::ZERO;
                    continue;
                }
                let mut o = offset[i].clamp_length_max(lim);
                let ni = normal[i];
                o -= ni * (o.dot(ni) + slack[i]).min(0.0);
                o.y = o.y.max(y_lim[i]);
                offset[i] = o;
            }
        };
        for _ in 0..steps {
            self.old.copy_from_slice(&self.offset);
            for i in 0..n {
                v[i] = (v[i] + (self.forces[i] - self.offset[i] * self.k_arr[i]) * h) * self.inv_denom[i];
                self.offset[i] += v[i] * h;
            }
            // Run down each chain then back up, sharing corrections between
            // free ends. Relax adjacent offsets to resist sharp kinks.
            for j in 0..n_links {
                solve_link(j, &self.links, &self.posed_delta, &self.lengths, &self.target2, &self.flex_arr, &self.mobility, &mut self.offset);
            }
            clamp_verts(&mut self.offset, normal, &self.limits, &self.slack, &self.y_lim);
            for j in (0..n_links).rev() {
                solve_link(j, &self.links, &self.posed_delta, &self.lengths, &self.target2, &self.flex_arr, &self.mobility, &mut self.offset);
            }
            clamp_verts(&mut self.offset, normal, &self.limits, &self.slack, &self.y_lim);
            for i in 0..n {
                v[i] = ((self.offset[i] - self.old[i]) * inv_h).clamp_length_max(2.5);
            }
        }
        for i in 0..n {
            x[i] = home[i] + self.offset[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchored_segment_falls_and_settles_at_multiple_rates() {
        let home = [
            Vec3::ZERO,
            Vec3::X * 0.1,
            Vec3::new(0.1, -0.1, 0.0),
            Vec3::NEG_Y * 0.1,
        ];
        let mut bind = [Bind {
            w: [(0, 0.0); 8],
            ease: 0.01,
            hold: 0.0,
            rigid: false,
            off: Vec3::ZERO,
        }; 4];
        bind[0].hold = 1.0;
        bind[1].hold = 1.0;
        let mut g = Garment::template(2, 0);
        let mut c = Chains::default();
        c.fit(&home, &[[0, 1, 2, 3]]);
        for rate in [30, 60, 120] {
            let (mut x, mut v) = (home, [Vec3::ZERO; 4]);
            c.reset(&home);
            let dt = 1.0 / rate as f32;
            g.motion[0] = 0.5;
            for frame in 0..rate * 3 {
                let wind = if frame < rate {
                    Vec3::Z * 3.0
                } else {
                    Vec3::ZERO
                };
                c.swing(
                    &mut x,
                    &mut v,
                    &home,
                    &[Vec3::Z; 4],
                    &[0.05; 4],
                    &bind,
                    &[[1.0; 4]; 4],
                    &g,
                    wind,
                    dt,
                    false,
                );
                assert_eq!(x[..2], home[..2]);
                assert!(x.iter().all(|p| p.is_finite()));
                assert!(x[2].distance(home[2]) <= 0.051);
                if frame == rate / 2 {
                    assert!(x[2].z > 0.001);
                }
            }
            assert!(x[2].y < home[2].y);
            assert!(x[2].z.abs() < 0.0003);
            c.swing(
                &mut x,
                &mut v,
                &home,
                &[Vec3::Z; 4],
                &[0.05; 4],
                &bind,
                &[[1.0; 4]; 4],
                &g,
                Vec3::ZERO,
                dt,
                true,
            );
            assert_eq!(x, home);
            assert_eq!(v, [Vec3::ZERO; 4]);
            g.motion[0] = 0.0;
            c.swing(
                &mut x,
                &mut v,
                &home,
                &[Vec3::Z; 4],
                &[0.05; 4],
                &bind,
                &[[1.0; 4]; 4],
                &g,
                Vec3::ZERO,
                dt,
                false,
            );
            assert_eq!(x, home);
        }
    }

    #[test]
    fn free_edge_lags_a_turn_then_recovers() {
        let home = [
            Vec3::new(-0.1, 0.0, 0.0),
            Vec3::new(0.1, 0.0, 0.0),
            Vec3::new(0.1, -0.2, 0.0),
            Vec3::new(-0.1, -0.2, 0.0),
        ];
        let mut bind = [Bind {
            w: [(0, 0.0); 8],
            ease: 0.04,
            hold: 0.0,
            rigid: false,
            off: Vec3::ZERO,
        }; 4];
        bind[0].hold = 1.0;
        bind[1].hold = 1.0;
        let mut g = Garment::template(2, 0);
        g.motion[0] = 0.0;
        let mut c = Chains::default();
        c.fit(&home, &[[0, 1, 2, 3]]);
        for rate in [30, 60, 120] {
            c.reset(&home);
            let (mut x, mut v) = (home, [Vec3::ZERO; 4]);
            for frame in 1..=rate * 3 {
                let angle = (frame as f32 / rate as f32).min(0.25) * 2.0;
                let rotation = glam::Quat::from_rotation_y(angle);
                let posed = home.map(|p| rotation * p);
                let n = rotation * Vec3::Z;
                c.swing(
                    &mut x,
                    &mut v,
                    &posed,
                    &[n; 4],
                    &[0.04; 4],
                    &bind,
                    &[[1.0; 4]; 4],
                    &g,
                    Vec3::ZERO,
                    1.0 / rate as f32,
                    false,
                );
                assert_eq!(x[..2], posed[..2]);
                if frame == rate / 5 {
                    assert!((x[2] - posed[2]).dot(n) > 0.0005, "{rate} fps: {:?}", x[2]-posed[2]);
                    assert!((x[3] - posed[3]).dot(n) < -0.0005);
                }
                if frame == rate * 3 {
                    assert!(x[2].distance(posed[2]) < 0.0002);
                }
            }
        }
    }
}
