// What water and soil leave on a person: how wet the skin, the clothes and the hair are, and how much mud sticks, in sixteen bands from
// the soles to the crown. Whoever wades comes out wet up to the line of the water; it runs off skin soon, stays in cloth and hair for
// minutes. Wet feet and banks of streams make mud, running throws it up the shins, water washes it off. daylight.wgsl reads the bands.
use crate::creator::Scene;
use glam::Vec3;

pub const N: usize = 16;
const TOP: f32 = 1.70; // metres, for turning bands into heights

#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Marks {
    reach: [f32; 4],     // height of the soles and one over the height: of the body as it was modelled, then of the clothes as they were cut
    soil: [f32; 4],      // its colour; w: how wet it still is
    band: [[f32; 4]; N], // wet skin, wet clothes, mud, wet hair
}
#[derive(Default)]
pub struct Soak {
    pub marks: Marks,
    sand: f32,             // 1: what sticks is sand from a beach
    last: Option<(f32, Vec3)>,
    bones: Option<[usize; 7]>, // foot.L/R, lowerleg01.L/R, root, neck01, head
    pub held: bool,        // the bands were set by hand (pictures to check by)
}
fn towards(x: &mut f32, to: f32, by: f32) {
    *x += (to - *x).clamp(-by, by);
}
impl Soak {
    // body: lowest and highest point of the body as modelled
    pub fn step(&mut self, s: &Scene, time: f32, body: [f32; 2]) {
        let r = &s.rest;
        self.marks.reach = [body[0], 1.0 / (body[1] - body[0]).max(0.1), r.floor, 1.0 / r.height.max(0.1)];
        let hips = s.world_hips();
        let (dt, v) = match self.last.replace((time, hips)) {
            Some((t, p)) if time > t && time - t < 0.5 => {
                let d = time - t;
                (d, (hips - p).length() / d)
            }
            _ => (0.0, 0.0),
        };
        if self.held {
            return;
        }
        let (ground, level) = crate::world::land(hips.x, hips.z);
        let deep = level - ground; // of the water here; less than 0 on land
        let wet_ground = deep > 0.02;
        let ragdoll = deep < 0.12 && s.world_ragdoll_state() != "anim";
        let heights = if wet_ground || ragdoll {
            let [fl, fr, kl, kr, root_b, neck_b, head_b] = *self.bones.get_or_insert_with(|| [
                s.d.bone("foot.L"),
                s.d.bone("foot.R"),
                s.d.bone("lowerleg01.L"),
                s.d.bone("lowerleg01.R"),
                s.d.bone("root"),
                s.d.bone("neck01"),
                s.d.bone("head"),
            ]);
            let foot = (r.j[fl].y, s.pose.t[fl].y.min(s.pose.t[fr].y));
            let knee = (r.j[kl].y, s.pose.t[kl].y.min(s.pose.t[kr].y));
            let root = (r.j[root_b].y, s.pose.t[root_b].y);
            let neck = (r.j[neck_b].y, s.pose.t[neck_b].y);
            let head = (r.j[head_b].y, s.pose.t[head_b].y);
            let crown = r.floor + r.height;
            let up = (s.pose.r[head_b] * Vec3::Y).y;
            let at = [(r.floor, foot.1 - (foot.0 - r.floor)), foot, knee, root, neck, head, (crown, head.1 + (crown - head.0) * up)];
            let mut hs = [0.0f32; N];
            let mut k = 1usize;
            let step_h = r.height * (1.0 / N as f32);
            for (i, out) in hs.iter_mut().enumerate() {
                let y = r.floor + step_h * (i as f32 + 0.5);
                while k < at.len() - 1 && y >= at[k].0 {
                    k += 1;
                }
                let (lo, hi) = (at[k - 1], at[k]);
                *out = lo.1 + (hi.1 - lo.1) * ((y - lo.0) / (hi.0 - lo.0).max(1.0e-3)).clamp(0.0, 1.0);
            }
            hs
        } else {
            [0.0f32; N]
        };
        let fast = (v * 0.25).clamp(0.0, 1.0);
        let mud_wash = if wet_ground { (-dt * (0.5 + 2.0 * fast)).exp() } else { 1.0 };
        let (dry0, dry1, dry3, mud_dry) = (dt * (1.0 / 55.0), dt * (1.0 / 190.0), dt * (1.0 / 260.0), dt * (1.0 / 500.0));
        let splash = fast * fast * dt * 0.9;
        let m = &mut self.marks;
        for i in 0..N {
            let q = &mut m.band[i];
            if wet_ground && heights[i] < level {
                for k in [0, 1, 3] {
                    towards(&mut q[k], 1.0, dt * 6.0);
                }
                q[2] *= mud_wash;
            } else {
                towards(&mut q[0], 0.0, dry0);
                towards(&mut q[1], 0.0, dry1);
                towards(&mut q[3], 0.0, dry3);
                q[2] -= q[2] * mud_dry;
                // running through it throws it up
                if wet_ground {
                    let near = (1.0 - (heights[i] - level) * (1.0 / 0.75)).clamp(0.0, 1.0);
                    let add = splash * near;
                    for k in [0, 1] {
                        q[k] = (q[k] + add).min(q[k].max(0.75));
                    }
                }
            }
        }
        // cloth and hair hold water and let it down slowly
        let seep = (dt * 0.03).min(1.0);
        for i in 0..N - 1 {
            let more = (m.band[i + 1][1] - m.band[i][1]).max(0.0);
            m.band[i][1] += more * seep;
        }
        // long wet hair wets the shoulders
        let hair = m.band[N - 1][3];
        for i in N - 5..N - 2 {
            m.band[i][1] = m.band[i][1].max((m.band[i][1] + dt * 0.02 * hair).min(0.7 * hair));
        }
        // what she treads on. Land near the line of water is mud; wet feet make some of any soil; dry soil only dusts
        let beach = level < 0.01 && ground < 4.0;
        let bank = if level > 0.0 || beach { 1.0 - ((ground - level - 0.15) * (1.0 / 0.9)).clamp(0.0, 1.0) } else { 0.0 };
        let damp = bank.max(m.band[0][0] * 0.7);
        if deep < 0.12 {
            let treads = (v * (1.0 / 1.5)).clamp(0.0, 1.0);
            let throws = ((v - 2.2) * (1.0 / 3.0)).clamp(0.0, 1.0);
            let more = [0.35 * treads, 0.16 * treads + 0.10 * throws, 0.10 * throws, 0.045 * throws, 0.015 * throws];
            let most = [1.0, 0.85, 0.55, 0.38, 0.22];
            let dust = [0.30, 0.16, 0.05, 0.0, 0.0];
            for i in 0..more.len() {
                let q = &mut m.band[i][2];
                *q = q.max((*q + dt * more[i] * damp).min(most[i]));
                *q = q.max((*q + dt * 0.006 * treads).min(dust[i]));
            }
            towards(&mut self.sand, beach as u32 as f32, dt * 0.2 * treads);
            // whoever lies on the ground gets it everywhere
            if ragdoll {
                let gain = dt * (0.05 + 0.35 * damp) * (0.4 + fast);
                for i in 0..N {
                    if heights[i] - ground < 0.22 {
                        let q = &mut m.band[i][2];
                        *q = q.max((*q + gain).min(0.65));
                    }
                }
            }
        }
        let (mud, sand) = (Vec3::new(0.105, 0.068, 0.040), Vec3::new(0.46, 0.37, 0.25));
        let c = mud.lerp(sand, self.sand);
        m.soil = [c.x, c.y, c.z, m.soil[3]];
        towards(&mut m.soil[3], (m.band[0][0] * 1.2).min(1.0).max(bank), dt * (1.0 / 25.0));
    }
    // for pictures: wet up to here and mud up to here (0 soles, 1 crown)
    pub fn set(&mut self, wet: f32, mud: f32) {
        self.held = wet > 0.0 || mud > 0.0;
        for (i, q) in self.marks.band.iter_mut().enumerate() {
            let h = (i as f32 + 0.5) / N as f32;
            let w = (((wet - h) * TOP) / 0.10 + 0.5).clamp(0.0, 1.0);
            *q = [w, w, ((mud - h) / mud.max(0.01) * 1.5).clamp(0.0, 0.95), w];
        }
        self.marks.soil = [0.105, 0.068, 0.040, if wet > 0.0 { 1.0 } else { 0.2 }];
    }
    // the bands in words, to check by
    pub fn tell(&self) -> String {
        ["skin", "cloth", "mud", "hair"].iter().enumerate().map(|(k, n)| format!("{n} {}", self.marks.band.iter().map(|b| format!("{:.1}", b[k])).collect::<Vec<_>>().join(" "))).collect::<Vec<_>>().join("\n")
    }
}
