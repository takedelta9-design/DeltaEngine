// Recorded movement: the Mobility 27B Pro set, 286 clips of standing, walking, jogging, running, crouching, turning, stopping, jumping
// (assets/humans/motion.bin, tools/bake_mobility_pro.py; which clip is for what: mobility.rs), and a person who is steered through it. The clips carry
// the person over the ground. One follows another where the feet are alike, and the picture never jumps: what is different between two moments
// fades away in a tenth of a second. Then the pose is put on the body at hand, whatever its proportions, and feet that stand on the floor are held there.
use super::mobility::{AimGrid, MobilityIndex};
use super::{eyes, Data, Pose, Rest, Rig};
use glam::{Quat, Vec2, Vec3};

const N: usize = 25;
const FPS: f32 = 30.0;
// places in the list of bones: shoulder, arm, forearm, hand, upper leg, leg, foot, toes of the left side; then the right side
const SIDE: [usize; 2] = [9, 17];
const HEAD: usize = 8;
const FEATURES: usize = 17;
const ANKLE: f32 = 0.0895; // height of the recorded ankle when the foot stands
const TOE: Vec3 = Vec3::new(0.0054, -0.0895, 0.1524); // under the ball of the recorded foot, from the ankle (left: x turned round)
const HALF: f32 = 0.0997; // half the width between the recorded hip joints

fn saa(q: Quat) -> Vec3 {
    if q.w < 0.0 { -q } else { q }.to_scaled_axis()
}
fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
// turned about the upright axis: x to the left, y (z in the room) ahead
fn turn(v: Vec2, a: f32) -> Vec2 {
    let (s, c) = a.sin_cos();
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}
pub fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
fn rate(half: f32) -> f32 {
    2.0 * std::f32::consts::LN_2 / half
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LocoMode {
    #[default]
    Normal,
    Crouch,
}

// ---------------------------------------------------------------- what was recorded
pub struct Bank {
    pub names: Vec<String>,
    clips: Vec<(usize, usize)>, // first frame, how many
    clip_of: Vec<u16>,          // O(1) frame -> clip lookup
    about: Vec<About>,          // of every clip
    jumps: Vec<(f32, f32, f32)>,
    up: [usize; N],
    off: [Vec3; N],             // each joint against the one above it
    root: Vec<[f32; 3]>,        // x, z, where it faces
    hip: Vec<[f32; 3]>,
    q: Vec<[i16; 4]>,
    foot: Vec<u8>,
    feat: Vec<[f32; FEATURES]>,
    mean: [f32; FEATURES],
    scale: [f32; FEATURES],
    calm: [f32; N], // how far each bone leans forward when the person just stands
    idle: usize,    // the clip of somebody just standing
    mob: MobilityIndex,
    aim: Option<AimGrid>,
    fight: Option<[(usize, usize); 3]>, // hands up, bouncing, hands down: first frame, how many
}
// What there is to know of a clip. Frames count from its first one
#[derive(Clone, Copy, Default)]
pub struct About {
    pub turns: (f32, f32), // from when to when it turns, if it does
    pub yaw: f32,          // how far in all, to the left
    pub go: f32,           // the first frame that moves over the floor
    pub rest: f32,         // from here on it stands
    pub pace: f32,         // metres a second, all along
    pub dir: f32,          // which way it goes, against where it faces
    pub sinks: (f32, f32), // from when to when the hips go down, or up
}
// one moment
#[derive(Clone)]
struct Moment {
    q: [Quat; N],
    hip: Vec3,
}
impl Bank {
    pub fn load(path: &str) -> Option<Bank> {
        let mut b = std::fs::read(path).ok()?;
        // single moves and crouching lie beside it
        if let Ok(more) = std::fs::read(path.replace("motion.bin", "moves.bin")) {
            b = joined(&b, &more).unwrap_or(b);
        }
        if let Ok(more) = std::fs::read(path.replace("motion.bin", "fight.bin")) {
            b = joined(&b, &more).unwrap_or(b);
        }
        if let Ok(more) = std::fs::read(path.replace("humans/motion.bin", "moves/bags.bin")).or_else(|_| std::fs::read(path.replace("motion.bin", "bags.bin"))) {
            b = joined(&b, &more).unwrap_or(b);
        }
        if let Ok(more) = std::fs::read(path.replace("humans/motion.bin", "moves/takes.bin")) {
            b = joined(&b, &more).unwrap_or(b);
        }
        if b.len() < 20 || &b[..4] != b"MOTN" {
            return None;
        }
        let u = |i: usize| u32::from_le_bytes(b[4 + i * 4..8 + i * 4].try_into().unwrap()) as usize;
        let (nc, nf, nb, nt) = (u(0), u(1), u(2), u(3));
        // a file that was cut off (a copy or a download that stopped) is as good as none
        if nb != N || b.len() < 20 + nt + N * 16 + nf * (12 + 12 + N * 8 + 1) {
            return None;
        }
        let mut o = 20;
        let mut take = |n: usize| { o += n; &b[o - n..o] };
        let (mut names, mut clips, mut at) = (Vec::with_capacity(nc), Vec::with_capacity(nc), 0);
        let mut clip_of = Vec::with_capacity(nf);
        for l in String::from_utf8_lossy(take(nt)).trim_end().lines() {
            let (n, k) = l.split_once('|')?;
            let k: usize = k.parse().ok()?;
            let cid = names.len();
            names.push(n.to_string());
            clips.push((at, k));
            clip_of.resize(at + k, cid as u16);
            at += k;
        }
        fn get<T: bytemuck::Pod>(b: &[u8]) -> Vec<T> {
            bytemuck::pod_collect_to_vec(b)
        }
        let up: Vec<i32> = get(take(N * 4));
        let off: Vec<[f32; 3]> = get(take(N * 12));
        let mob = MobilityIndex::build(&names)?;
        let aim = AimGrid::load(&path.replace("motion.bin", "aim_offsets.bin"));
        let mut s = Bank {
            names,
            clips,
            clip_of,
            about: vec![],
            jumps: vec![],
            up: std::array::from_fn(|i| up[i].max(0) as usize),
            off: std::array::from_fn(|i| Vec3::from(off[i])),
            root: get(take(nf * 12)),
            hip: get(take(nf * 12)),
            q: get(take(nf * N * 8)),
            foot: take(nf).to_vec(),
            feat: vec![],
            mean: [0.0; FEATURES],
            scale: [1.0; FEATURES],
            calm: [0.0; N],
            idle: 0,
            mob,
            aim,
            fight: None,
        };
        if let (Some(a), Some(b), Some(c)) = (s.clip("move_fight_up"), s.clip("move_fight"), s.clip("move_fight_down")) {
            s.fight = Some([a, b, c]);
        }
        s.level();
        s.index();
        s.about = (0..s.clips.len()).map(|c| s.tell(c)).collect();
        s.jumps = (0..s.clips.len()).map(|c| s.jump_frames_raw(c)).collect();
        Some(s)
    }
    fn clip(&self, n: &str) -> Option<(usize, usize)> {
        self.names.iter().position(|x| x == n).map(|c| self.clips[c])
    }
    pub fn mob(&self) -> &MobilityIndex {
        &self.mob
    }
    pub fn aim(&self) -> Option<&AimGrid> {
        self.aim.as_ref()
    }
    pub fn mobility_coverage(&self) -> (usize, usize) {
        let m = self.mob.unique_indexed_count();
        let a = self.aim.as_ref().map_or(0, |x| x.clip_count());
        (m + a, 304)
    }
    pub fn clip_span(&self, cid: usize) -> (usize, usize) {
        self.clips[cid]
    }
    pub fn clip_name(&self, cid: usize) -> &str {
        &self.names[cid]
    }
    pub fn clip_foot(&self, f: usize) -> u8 {
        self.foot[f.min(self.foot.len() - 1)]
    }
    // of a jump: the frame in which the feet leave the floor, the one in which they are back, the last one. The longest stretch without a foot
    // on the floor is the flight (a run has short ones of its own); a clip that only goes up has none marked, there the toes tell
    pub fn jump_frames(&self, cid: usize) -> (f32, f32, f32) {
        self.jumps[cid]
    }
    fn jump_frames_raw(&self, cid: usize) -> (f32, f32, f32) {
        let (a, len) = self.clips[cid];
        let end = (len - 1) as f32;
        let (mut best, mut from) = ((0, 0), None);
        for i in 0..=len {
            match (i < len && self.foot[a + i] == 0, from) {
                (true, None) => from = Some(i),
                (false, Some(f)) => {
                    if i - f > best.1 - best.0 {
                        best = (f, i);
                    }
                    from = None;
                }
                _ => {}
            }
        }
        if best == (0, len) || best.1 - best.0 < 3 {
            let off = (1..len).find(|i| self.low((a + i) as f32) > 0.035).unwrap_or(1);
            return (off as f32, end, end);
        }
        (best.0 as f32, (best.1 as f32).min(end - 1.0), end)
    }
    // after a landing: the frame from which on they could walk off, the knees are nearly straight again
    pub fn caught(&self, cid: usize, land: f32) -> f32 {
        let (a, len) = self.clips[cid];
        let from = (land as usize).min(len - 1);
        let h = |i: usize| self.hip[a + i][1];
        let deep = (from..len).min_by(|x, y| h(*x).total_cmp(&h(*y))).unwrap_or(from);
        (deep..len).find(|i| h(*i) > h(deep) + (h(len - 1) - h(deep)) * 0.6).unwrap_or(len - 1) as f32
    }
    // from which frame on they get ready to jump: the hips begin to go down
    pub fn ready(&self, cid: usize, off: f32) -> f32 {
        let a = self.clips[cid].0;
        (0..off as usize).find(|i| self.hip[a + i][1] < self.hip[a][1] - 0.015).map_or(0.0, |i| (i as f32 - 2.0).max(0.0))
    }
    pub fn about(&self, cid: usize) -> &About {
        &self.about[cid]
    }
    // how far it still turns from this frame of the bank on
    fn yaw_left(&self, at: f32) -> f32 {
        let f = at as usize;
        self.root[self.last(f)][2] - self.sample_root(at).z
    }
    fn tell(&self, cid: usize) -> About {
        let (a, n) = self.clips[cid];
        if n < 4 {
            return About::default();
        }
        let (r, l) = (|i: usize| self.root[a + i], n - 1);
        let yaw = r(l)[2] - r(0)[2];
        let at = |i: usize| Vec2::new(r(i)[0], r(i)[1]);
        let v: Vec<f32> = (0..n).map(|i| { let (p, q) = (i.saturating_sub(1), (i + 1).min(l)); at(p).distance(at(q)) * FPS / (q - p) as f32 }).collect();
        let part = |x: f32| (0..n).find(|i| (r(*i)[2] - r(0)[2]) / yaw > x).unwrap_or(l) as f32;
        let h = |i: usize| self.hip[a + i][1];
        let d = turn(at(l) - at(0), -r(0)[2]);
        About {
            turns: if yaw.abs() > 0.26 { (part(0.05), part(0.95)) } else { (0.0, 0.0) },
            yaw,
            go: (0..n).find(|i| v[*i] > 0.2).unwrap_or(0) as f32,
            rest: (0..n).rev().find(|i| v[*i] > 0.25).map_or(0, |i| i + 1) as f32,
            pace: v.iter().sum::<f32>() / n as f32,
            dir: if yaw.abs() > 0.26 || d.length() < 0.3 { 0.0 } else { d.x.atan2(d.y) },
            sinks: ((0..n).find(|i| (h(*i) - h(0)).abs() > 0.02).unwrap_or(0) as f32, (0..n).rev().find(|i| (h(*i) - h(l)).abs() > 0.025).map_or(0, |i| i + 1) as f32),
        }
    }
    // a clip: its first frame, how many
    pub fn named(&self, n: &str) -> Option<(usize, usize)> {
        self.names.iter().position(|x| x == n).map(|i| self.clips[i])
    }
    pub fn frames(&self) -> usize {
        self.root.len()
    }
    // how far the person goes over the floor between two frames of one clip, if they face that way; metres of the recorded person
    pub fn travel(&self, from: f32, to: f32, way: f32) -> Vec2 {
        let (p, q) = (self.sample_root(from), self.sample_root(to));
        turn(Vec2::new(q.x - p.x, q.y - p.y), way - p.z)
    }
    // how far along its way a recorded move is at this frame (tools/moves.py lays them out straight ahead), metres of the recorded person
    pub fn along(&self, frame: f32) -> f32 {
        self.sample_root(frame).y
    }
    // the lowest point of both feet at this frame, as `dress` sets them down
    pub fn low(&self, frame: f32) -> f32 {
        let (g, p) = self.chain(&self.sample(frame).0, Quat::IDENTITY);
        (0..2).map(|s| {
            let (o, side) = (SIDE[s], [1.0f32, -1.0][s]);
            (g[o + 6] * Vec3::new(0.0, -ANKLE, -0.045)).y.min((g[o + 6] * (TOE * Vec3::new(-side, 1.0, 1.0))).y) + p[o + 6].y
        }).fold(f32::MAX, f32::min).max(0.0)
    }
    // how high a foot's ankle is at this frame, and a wrist (0 left, 1 right)
    pub fn heights(&self, frame: f32) -> ([f32; 2], [f32; 2]) {
        let (_, p) = self.chain(&self.sample(frame).0, Quat::IDENTITY);
        ([p[SIDE[0] + 6].y, p[SIDE[1] + 6].y], [p[SIDE[0] + 3].y, p[SIDE[1] + 3].y])
    }
    fn quat(&self, f: usize, i: usize) -> Quat {
        let q = self.q[f * N + i];
        Quat::from_xyzw(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32).normalize()
    }
    fn moment(&self, f: usize) -> Moment {
        Moment { q: std::array::from_fn(|i| self.quat(f, i)), hip: Vec3::from(self.hip[f]) }
    }
    fn sample_root(&self, t: f32) -> Vec3 {
        let (i, k) = (t as usize, t.fract());
        let (a, len) = self.clips[self.clip_of(i)];
        let f = [i.saturating_sub(1).max(a), i, (i + 1).min(a + len - 1), (i + 2).min(a + len - 1)];
        let w = [k * (k * (2.0 - k) - 1.0) * 0.5, (k * k * (3.0 * k - 5.0) + 2.0) * 0.5, k * (k * (4.0 - 3.0 * k) + 1.0) * 0.5, k * k * (k - 1.0) * 0.5];
        Vec3::from(self.root[f[0]]) * w[0]
            + Vec3::from(self.root[f[1]]) * w[1]
            + Vec3::from(self.root[f[2]]) * w[2]
            + Vec3::from(self.root[f[3]]) * w[3]
    }
    // between two frames, on a smooth curve through the four around it; with it the root: x, z, where it faces
    fn sample(&self, t: f32) -> (Moment, Vec3) {
        let (i, k) = (t as usize, t.fract());
        let (a, len) = self.clips[self.clip_of(i)];
        let f = [i.saturating_sub(1).max(a), i, (i + 1).min(a + len - 1), (i + 2).min(a + len - 1)];
        let w = [k * (k * (2.0 - k) - 1.0) * 0.5, (k * k * (3.0 * k - 5.0) + 2.0) * 0.5, k * (k * (4.0 - 3.0 * k) + 1.0) * 0.5, k * k * (k - 1.0) * 0.5];
        let mix = |l: &[[f32; 3]]| Vec3::from(l[f[0]]) * w[0] + Vec3::from(l[f[1]]) * w[1] + Vec3::from(l[f[2]]) * w[2] + Vec3::from(l[f[3]]) * w[3];
        let q = |j: usize| {
            let load = |n: usize| { let q = self.q[f[n] * N + j]; glam::Vec4::new(q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32) };
            let r0 = load(0);
            let o = load(1);
            let r2 = load(2);
            let r3 = load(3);
            let s = o * w[1]
                + r0 * if r0.dot(o) < 0.0 { -w[0] } else { w[0] }
                + r2 * if r2.dot(o) < 0.0 { -w[2] } else { w[2] }
                + r3 * if r3.dot(o) < 0.0 { -w[3] } else { w[3] };
            Quat::from_vec4(s.normalize())
        };
        (Moment { q: std::array::from_fn(q), hip: mix(&self.hip) }, mix(&self.root))
    }
    // turns in the room and places of all joints, from turns against the bone above
    fn chain(&self, m: &Moment, root: Quat) -> ([Quat; N], [Vec3; N]) {
        let (mut g, mut p) = ([Quat::IDENTITY; N], [Vec3::ZERO; N]);
        for i in 0..N {
            if i == 0 {
                (g[0], p[0]) = (root * m.q[0], root * m.hip);
            } else {
                let u = self.up[i];
                (g[i], p[i]) = (g[u] * m.q[i], p[u] + g[u] * self.off[i]);
            }
        }
        (g, p)
    }
    // Partial FK for both hips and one leg's ball joint, skipping spine/head/arms/opposite leg.
    fn chain_landing(&self, m: &Moment, root: Quat, s: usize) -> (Vec3, Vec3, Vec3) {
        let (mut g, mut p, mut done) = ([Quat::IDENTITY; N], [Vec3::ZERO; N], [false; N]);
        g[0] = root * m.q[0];
        p[0] = root * m.hip;
        done[0] = true;
        let eval = |mut i: usize, g: &mut [Quat; N], p: &mut [Vec3; N], done: &mut [bool; N]| {
            let mut stack = [0usize; N];
            let mut n = 0usize;
            while !done[i] {
                stack[n] = i;
                n += 1;
                i = self.up[i];
            }
            while n > 0 {
                n -= 1;
                let k = stack[n];
                let u = self.up[k];
                g[k] = g[u] * m.q[k];
                p[k] = p[u] + g[u] * self.off[k];
                done[k] = true;
            }
        };
        let (h0, h1, ball) = (SIDE[0] + 4, SIDE[1] + 4, SIDE[s] + 7);
        eval(h0, &mut g, &mut p, &mut done);
        eval(h1, &mut g, &mut p, &mut done);
        eval(ball, &mut g, &mut p, &mut done);
        (p[h0], p[h1], p[ball])
    }
    // In recorded turns, what counts as ahead swings with the hips at every step. Here it turns evenly, and who goes ahead faces where they go;
    // the hips keep the swing, so that the pictures stay what they are
    fn level(&mut self) {
        let end = |r: &[[f32; 3]], a: usize, b: usize| { let d = Vec2::new(r[b][0] - r[a][0], r[b][1] - r[a][1]); (d.length() * FPS / (b - a) as f32 > 0.7).then(|| d.x.atan2(d.y)) };
        for c in 0..self.clips.len() {
            let (a, n) = self.clips[c];
            let name = self.names[c].trim_start_matches("MOB1_");
            let r = self.root[a..a + n].to_vec();
            let gait = ["Walk_", "Jog_", "Run_", "CrouchWalk_"].iter().any(|g| name.starts_with(g));
            if !(name.ends_with("_Fwd") || gait && (name.ends_with("_90") || name.ends_with("_180"))) || n < 30 {
                continue;
            }
            let even: Vec<f32> = (0..n as i32).map(|i| {
                let (mut s, mut w) = (0.0, 0.0);
                for k in -18..=18i32 {
                    // past the ends it goes on the other way round: there it faces as it does at the end
                    let l = n as i32 - 1;
                    let j = i + k;
                    let y = if j < 0 { 2.0 * r[0][2] - r[(-j).min(l) as usize][2] } else if j > l { 2.0 * r[l as usize][2] - r[(2 * l - j).max(0) as usize][2] } else { r[j as usize][2] };
                    let g = (-(k * k) as f32 / 72.0).exp();
                    (s, w) = (s + y * g, w + g);
                }
                s / w
            }).collect();
            let (y0, y1) = (even[0], even[n - 1]);
            let off0 = if gait { end(&r, 0, 6).map_or(0.0, |d| wrap(d - y0)) } else { 0.0 };
            let off1 = end(&r, n - 13, n - 1).map_or(0.0, |d| wrap(d - y1));
            for i in 0..n {
                let u = ((even[i] - y0) / (y1 - y0)).clamp(0.0, 1.0);
                let y = even[i] + off0 * (1.0 - u) + off1 * u;
                let by = r[i][2] - y;
                self.root[a + i][2] = y;
                let h = self.hip[a + i];
                let p = turn(Vec2::new(h[0], h[2]), by);
                self.hip[a + i] = [p.x, h[1], p.y];
                let q = Quat::from_rotation_y(by) * self.quat(a + i, 0);
                self.q[(a + i) * N] = q.to_array().map(|x| (x * 32767.0).round() as i16);
            }
        }
    }
    // what moments are compared by: feet (place, speed), hips (speed), which foot stands; as seen from where the person faces
    fn index(&mut self) {
        let n = self.frames();
        let spots: Vec<[Vec3; 3]> = (0..n)
            .map(|f| {
                let mut o = [Vec3::from(self.hip[f]); 3];
                for (k, s) in SIDE.iter().enumerate() {
                    let (mut g, mut p) = (self.quat(f, 0), o[2]);
                    for i in s + 4..s + 7 {
                        p += g * self.off[i];
                        g *= self.quat(f, i);
                    }
                    o[k] = p;
                }
                o
            })
            .collect();
        self.feat = vec![[0.0; FEATURES]; n];
        for &(a, len) in &self.clips {
            if len < 2 {
                continue;
            }
            let l = a + len - 1;
            for f in a..=l {
                let (p, q) = (f.saturating_sub(1).max(a), (f + 1).min(l));
                let o = &mut self.feat[f];
                let in_room = |f: usize, k: usize| { let (p, r) = (spots[f][k], self.root[f]); (Vec2::new(r[0], r[1]) + turn(flat(p), r[2])).extend(p.y) };
                for k in 0..3 {
                    let v = (in_room(q, k) - in_room(p, k)) * FPS / (q - p) as f32;
                    let h = turn(v.truncate(), -self.root[f][2]);
                    if k < 2 {
                        o[k * 3..k * 3 + 3].copy_from_slice(&spots[f][k].to_array());
                        o[15 + k] = [p, f, f, q].iter().map(|f| (self.foot[*f] >> k & 1) as f32).sum::<f32>() * 0.25;
                    }
                    o[6 + k * 3..9 + k * 3].copy_from_slice(&[h.x, v.z, h.y]);
                }
            }
        }
        // each kind of number counts by how much it varies: from, to, weight, the least it is taken to vary
        let own: Vec<usize> = (0..self.clips.len()).filter(|c| self.names[*c].starts_with("MOB1_")).flat_map(|c| { let (a, n) = self.clips[c]; a..a + n }).collect();
        for (from, to, w, least) in [(0, 3, 0.75, 0.06), (3, 6, 0.75, 0.06), (6, 9, 1.0, 0.25), (9, 12, 1.0, 0.25), (12, 15, 1.0, 0.20), (15, 17, 0.35, 0.25f32)] {
            let spread: Vec<(f32, f32)> = (from..to)
                .map(|k| {
                    let m = own.iter().map(|f| self.feat[*f][k] as f64).sum::<f64>() / own.len() as f64;
                    let v = own.iter().map(|f| (self.feat[*f][k] as f64 - m).powi(2)).sum::<f64>() / own.len() as f64;
                    (m as f32, v.sqrt() as f32)
                })
                .collect();
            let all = spread.iter().map(|s| s.1).sum::<f32>() / spread.len() as f32;
            for (k, (m, s)) in (from..to).zip(spread) {
                (self.mean[k], self.scale[k]) = (m, (0.55 * all + 0.45 * s).max(least) / w);
            }
        }
        let (m, s) = (self.mean, self.scale);
        self.feat.iter_mut().for_each(|f| (0..FEATURES).for_each(|k| f[k] = (f[k] - m[k]) / s[k]));
        self.idle = self.mob.stand_idles[0];
        let (a, len) = self.clips[self.idle];
        for f in (a..a + len).step_by(5) {
            let (g, _) = self.chain(&self.moment(f), Quat::IDENTITY);
            for k in 0..N {
                let y = g[k] * Vec3::Y;
                self.calm[k] += y.z.atan2(y.y) / len.div_ceil(5) as f32;
            }
        }
    }
    fn clip_of(&self, f: usize) -> usize {
        self.clip_of[f.min(self.clip_of.len() - 1)] as usize
    }
    fn last(&self, f: usize) -> usize {
        let (a, len) = self.clips[self.clip_of(f)];
        a + len - 1
    }
}
// two files of recordings as one
fn joined(a: &[u8], b: &[u8]) -> Option<Vec<u8>> {
    let parts = |b: &[u8]| -> Option<([usize; 4], [usize; 8])> {
        if b.len() < 20 || &b[..4] != b"MOTN" {
            return None;
        }
        let u: [usize; 4] = std::array::from_fn(|i| u32::from_le_bytes(b[4 + i * 4..8 + i * 4].try_into().unwrap()) as usize);
        let (nf, nb, nt) = (u[1], u[2], u[3]);
        let mut at = 20;
        let ends = [0, nt, nb * 16, nf * 12, nf * 12, nf * nb * 8, nf, 0].map(|n| { at += n; at });
        (ends[7] <= b.len()).then_some((u, ends))
    };
    let ((ua, a0), (ub, b0)) = (parts(a)?, parts(b)?);
    if ua[2] != ub[2] {
        return None;
    }
    let text = |b: &[u8], e: &[usize; 8]| String::from_utf8_lossy(&b[e[0]..e[1]]).trim_end().to_string();
    let mut names = format!("{}\n{}", text(a, &a0), text(b, &b0)).into_bytes();
    names.resize(names.len().div_ceil(4) * 4, b' ');
    let mut o = b"MOTN".to_vec();
    for n in [ua[0] + ub[0], ua[1] + ub[1], ua[2], names.len()] {
        o.extend((n as u32).to_le_bytes());
    }
    o.extend(names);
    o.extend(&a[a0[1]..a0[2]]); // the same skeleton
    for i in 2..6 {
        o.extend(&a[a0[i]..a0[i + 1]]);
        o.extend(&b[b0[i]..b0[i + 1]]);
    }
    Some(o)
}
fn cost(q: &[f32; FEATURES], f: &[f32; FEATURES]) -> f32 {
    q.iter().zip(f).map(|(a, b)| (a - b) * (a - b)).sum()
}

// ---------------------------------------------------------------- a person who is steered
// The recordings carry the person: as far as a picture goes, they go, and they turn as recorded, bent so that they end up facing where the player
// wants. The ground says how high they are (act.rs) and how long their steps: uphill these get shorter. From one recording to the next they go
// where feet, hips and speed are alike, never at a fixed picture.
pub const GAITS: [&str; 3] = ["walk", "jog", "run"];
pub const ALIKE: f32 = 3.0; // moments nearer than this follow each other without anybody seeing it
const SHARP: f32 = 1.31; // a turn of 75 degrees and more is a recorded one
const STEER: f32 = 0.17; // seconds in which somebody on the move comes round to where they want to go
const FIDGET: f32 = 11.0; // seconds of quiet standing between two small movements
#[derive(Clone, Copy, Default)]
pub struct Want {
    pub go: Vec2,          // where to, in the room (x, z); length 1 is full speed
    pub face: Option<f32>, // where to look; none: where they go
    pub gait: usize,
    pub exact: bool,       // standing, they turn all the way
}
// the same, worked out for this step
#[derive(Clone, Copy)]
struct Ask {
    going: bool,
    strafe: bool,
    share: f32,
    dir: f32,
    gait: usize,
    crouch: bool,
    exact: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MobState {
    Idle { variant: usize },
    Emote,
    Death,
    Rise,
    CrouchTrans { to_crouch: bool },
    TurnInPlace { continuous: bool },
    Start { gait: usize },
    Cruise { cid: usize },
    Pivot,
    Stop,
}
// a spring without overshoot: place, speed, and what is left of it after t
#[derive(Clone, Copy, Default)]
struct Ease {
    x: Vec3,
    v: Vec3,
}
impl Ease {
    fn fade_cached(&mut self, y: f32, e: f32, t: f32) {
        if self.x == Vec3::ZERO && self.v == Vec3::ZERO {
            return;
        }
        let j = self.v + self.x * y;
        (self.x, self.v) = ((self.x + j * t) * e, (self.v - j * y * t) * e);
    }
    fn fade(&mut self, half: f32, t: f32) {
        if self.x == Vec3::ZERO && self.v == Vec3::ZERO {
            return;
        }
        let y = rate(half);
        self.fade_cached(y, (-y * t).exp(), t);
    }
}
#[derive(Clone, Copy, Default)]
struct Stand {
    held: bool,
    was: bool,   // it stood on the floor in the last frame
    at: Vec2,
    last: Vec2,
    left: Ease,  // from where the recording wants the foot to where it is shown
    pace: Vec2,
    far: f32,    // it was put down by a move, not by this recording: so much further from it may it stand
}
// How somebody holds themselves and goes, on top of what was recorded: the same recordings are another walk for another person. Feet that stand
// stay where they are through all of it (dress), so nothing here makes them slide
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carriage {
    pub tempo: f32, // how quick the steps follow each other (shorter ones come of going slower: Want::go)
    pub stoop: f32, // the back bent forward, radians
    pub nod: f32,   // the head hanging, radians
    pub swing: f32, // how far the arms swing, against the recorded ones
    pub shift: f32, // standing: the hips so far to the left, metres: the weight is on that leg
    pub load: f32,  // 0..1: something heavy in the right hand
}
impl Default for Carriage {
    fn default() -> Carriage {
        Carriage { tempo: 1.0, stoop: 0.0, nod: 0.0, swing: 1.0, shift: 0.0, load: 0.0 }
    }
}
impl Carriage {
    fn toward(&mut self, to: &Carriage, dt: f32) {
        let k = 1.0 - (-dt / 0.35).exp();
        let near = |a: &mut f32, b: f32| *a += (b - *a) * k;
        near(&mut self.tempo, to.tempo);
        near(&mut self.stoop, to.stoop);
        near(&mut self.nod, to.nod);
        near(&mut self.swing, to.swing);
        near(&mut self.shift, to.shift);
        near(&mut self.load, to.load);
    }
}
// The weight of a body: it goes into a start and holds back against a stop. From how fast they speed up (m/s2) to how far the trunk leans
// (radians, forward positive). A third of what standing against that push would take, never more than 7 degrees, and there in a tenth of a second
fn heave(was: f32, push: f32, dt: f32) -> f32 {
    let to = (push.clamp(-8.0, 8.0) / 9.81 * 0.35).clamp(-0.12, 0.12);
    was + (to - was) * (1.0 - (-dt / 0.12).exp())
}
// back, head and arms; not the hips and not the legs
fn upper(j: usize) -> bool {
    (1..=HEAD).contains(&j) || SIDE.iter().any(|s| (*s..*s + 4).contains(&j))
}
// ---- the fighting stance: from the waist up, over whatever the legs do (fight.bin, the user's three recordings)
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Hands {
    #[default]
    Down,
    Rising,
    Up,
    Sinking,
}
#[derive(Clone, Default)]
struct Guard {
    want: bool,
    lost: bool, // the hands are needed for something else, or they fall: no time to lower them nicely
    is: Hands,
    at: f32,        // the frame being played
    w: f32,         // how much of it is seen, and how fast that changes
    v: f32,
    off: [Ease; N], // what is left of the recording before
    soft: f32,      // and how long that takes: longer when the two are far apart
}
impl Guard {
    fn moment(&self, b: &Bank) -> Moment {
        let o = b.sample(self.at).0;
        Moment { q: std::array::from_fn(|j| Quat::from_scaled_axis(self.off[j].x) * o.q[j]), hip: o.hip }
    }
    // Over the rest. The back and the head by where they point as seen from where they face, more so the higher up: hips that swing with every
    // step do not shake the guard. The arms against the chest, which keeps a little of the step
    fn lay(&self, b: &Bank, now: &mut Moment) {
        const SHARE: [f32; HEAD] = [0.18, 0.36, 0.55, 0.74, 0.88, 0.94, 0.97, 1.0];
        if self.w < 1e-3 {
            return;
        }
        let f = self.moment(b);
        let ((old, _), (new, _)) = (b.chain(now, Quat::IDENTITY), b.chain(&f, Quat::IDENTITY));
        let mut g = old;
        for j in 1..=HEAD {
            g[j] = old[j].slerp(new[j], self.w * SHARE[j - 1]);
            now.q[j] = (g[b.up[j]].inverse() * g[j]).normalize();
        }
        for j in SIDE.iter().flat_map(|s| *s..*s + 4) {
            now.q[j] = now.q[j].slerp(f.q[j], self.w).normalize();
        }
    }
}
#[derive(Clone)]
pub struct Mover {
    pub carriage: Carriage, // as they are to hold themselves
    borne: Carriage,        // as they do at this moment: it takes them a little to change
    // metres of the recorded person, seconds
    root: Vec2,
    way: f32,
    v: Vec2,    // how fast they really go over the floor
    a: Vec2,    // and speed up, in the air
    spin: f32,  // how fast they turn
    steer: f32, // the part of it that is not recorded
    arc: f32,   // seconds they have been going round in a circle, to the left
    face: f32,  // where they want to face
    goal: Vec2, // how fast they want to go, and where
    at: f32,    // the frame being played
    since: f32, // seconds in this state
    off: [Ease; N],
    hip: Ease,
    slide: Ease, // what is left of the old speed: ahead, to the side, turning
    soft: f32,   // how much slower than usual the difference between two recordings fades
    coast: f32,  // and the old speed
    feet: [Stand; 2],
    sunk: f32,  // how much lower the hips are than recorded, so that both feet are in reach
    scale: f32,
    base: Vec2,
    air: bool,  // somebody else has them in the air: nothing is chosen, no foot is held
    mode: LocoMode,
    again: bool, // whatever was played is over: go on from here as the player wants
    clean: bool,
    rate: f32,   // how fast the pictures go
    stride: f32, // how long the steps are, against the recorded ones
    skew: f32,   // how much the way they go is turned against the recorded one, going sideways
    swing: f32,  // how much further the feet are still turned, from the recording before
    joined: bool, // this picture is of another recording than the last one
    bank: f32,   // how far they lean into a curve
    surge: f32,  // and forward when they push off, back when they hold in: the weight of them
    hold: bool,  // something else has the body: the recording waits
    sway: Vec2,  // how fast the hips go over the floor, and where they were
    hips: Vec2,
    idle: f32,   // meanwhile the upper part stands as people stand
    state: MobState,
    low: bool,   // what is played is crouching
    rouse: bool, // somebody who lies there is to get up
    lying: bool, // the player has been pressing to go since before they fell: that does not get them up
    fidget_t: f32,
    next_fidget: usize,
    pivot_cd: f32,
    room: f32,  // metres there are to come to a stand in, if they stop at this moment: whoever stops before somebody must not walk into them
    last_gait: usize,
    aim_want: [f32; 2], // where they look against where they face: to the left, up
    aim_now: [f32; 2],
    crouch_w: f32,
    guard: Guard,
    pub pin: Option<Vec2>, // the floor moves instead of the person
    pub jumps: u32,
    pub cost: f32,  // how unlike the last two moments were that were joined
    pub reach: f32, // how much too short a leg was, metres
}
impl Mover {
    pub fn new(b: &Bank) -> Mover {
        Mover {
            root: Vec2::ZERO, way: 0.0, v: Vec2::ZERO, a: Vec2::ZERO, spin: 0.0, steer: 0.0, arc: 0.0, face: 0.0, goal: Vec2::ZERO, at: b.clips[b.idle].0 as f32, since: 0.0,
            off: [Ease::default(); N], hip: Ease::default(), slide: Ease::default(), soft: 1.0, coast: 0.10, feet: [Stand::default(); 2], sunk: 0.0, scale: 1.0, base: Vec2::ZERO,
            air: false, mode: LocoMode::Normal, again: false, clean: false, rate: 1.0, stride: 1.0, skew: 0.0, swing: 0.0, joined: false, bank: 0.0, hold: false, sway: Vec2::ZERO, hips: Vec2::ZERO, idle: 0.0,
            carriage: Default::default(), borne: Default::default(), state: MobState::Idle { variant: 0 }, low: false, rouse: false, lying: false, fidget_t: FIDGET, next_fidget: 0, pivot_cd: 0.0, room: f32::MAX, last_gait: 1, surge: 0.0, aim_want: [0.0; 2], aim_now: [0.0; 2], crouch_w: 0.0, guard: Guard::default(),
            pin: None, jumps: 0, cost: 0.0, reach: 0.0,
        }
    }
    pub fn mode(&self) -> LocoMode {
        self.mode
    }
    pub fn set_mode(&mut self, mode: LocoMode) {
        self.mode = mode;
    }
    pub fn set_aim(&mut self, yaw_rad: f32, pitch_rad: f32) {
        const MOST: f32 = std::f32::consts::FRAC_PI_2;
        self.aim_want = [yaw_rad.clamp(-MOST, MOST), pitch_rad.clamp(-MOST, MOST)];
    }
    // hands up as long as `on`; free: nothing else needs them
    pub fn set_guard(&mut self, on: bool, free: bool) {
        (self.guard.want, self.guard.lost) = (on && free, !free);
    }
    // 0 hands down .. 1 in the fighting stance
    pub fn guarding(&self) -> f32 {
        self.guard.w
    }
    fn box_on(&mut self, b: &Bank, dt: f32) {
        let Some([up, round, down]) = b.fight else { return };
        let g = &self.guard;
        if dt <= 0.0 || (!g.want && g.is == Hands::Down) {
            return;
        }
        let next = match (g.is, g.want) {
            (Hands::Down | Hands::Sinking, true) => Some((Hands::Rising, up.0 + 12, 12)), // (before that they wind up, leaning far ahead)
            (Hands::Rising | Hands::Up, false) => Some((Hands::Sinking, down.0, 18)),
            (Hands::Rising, true) if g.at >= (up.0 + up.1 - 3) as f32 => Some((Hands::Up, round.0, round.1 - 2)),
            _ => None,
        };
        if let Some((is, first, many)) = next {
            // on from the picture most like what is seen; what still differs fades
            let fresh = g.w < 0.3;
            let old = if fresh { self.current_moment(b) } else { g.moment(b) };
            let far = |f: usize| (0..N).filter(|j| upper(*j)).map(|j| { let a = old.q[j].angle_between(b.quat(f, j)); a * a }).sum::<f32>();
            let to = (first..=first + many).min_by(|x, y| far(*x).total_cmp(&far(*y))).unwrap();
            let spin = |t: f32| -> [Vec3; N] {
                let (a, n) = b.clips[b.clip_of(t as usize)];
                let (t0, t1) = ((t - 0.5).max(a as f32), (t + 0.5).min((a + n - 1) as f32));
                let (x, y) = (b.sample(t0).0, b.sample(t1).0);
                std::array::from_fn(|j| saa(y.q[j] * x.q[j].inverse()) * FPS / (t1 - t0).max(0.1))
            };
            let off = if fresh {
                [Ease::default(); N]
            } else {
                let (ow, nw) = (spin(g.at), spin(to as f32));
                std::array::from_fn(|j| Ease { x: saa(old.q[j] * b.quat(to, j).inverse()), v: (g.off[j].v + ow[j] - nw[j]).clamp_length_max(14.0) })
            };
            let g = &mut self.guard;
            let far = off.iter().map(|o: &Ease| o.x.length()).fold(0.0, f32::max);
            (g.is, g.at, g.off, g.soft) = (is, to as f32, off, 0.10 + 0.09 * far.min(1.0));
        }
        let g = &mut self.guard;
        g.at += dt * FPS * match g.is { Hands::Rising => 1.25, Hands::Sinking => 1.2, _ => 1.0 };
        let (first, many) = match g.is { Hands::Rising => up, Hands::Up => round, _ => down };
        let end = (first + many - 1) as f32;
        g.at = if g.at < end { g.at } else if g.is == Hands::Up { g.at - (many - 1) as f32 } else { end };
        let soft = g.soft.max(0.10);
        g.off.iter_mut().for_each(|o| o.fade(soft, dt));
        let seen = !g.lost && (g.is != Hands::Sinking || g.at < first as f32 + 13.0);
        let (to, y) = (seen as u32 as f32, rate(if g.lost { 0.05 } else { 0.10 }));
        let (x, e) = (g.w - to, (-y * dt).exp());
        let j = g.v + x * y;
        (g.w, g.v) = ((to + (x + j * dt) * e).clamp(0.0, 1.0), (g.v - j * y * dt) * e);
        if !seen && !g.want && g.w < 0.004 {
            *g = Guard { lost: g.lost, ..Default::default() };
        }
    }
    pub fn last_gait(&self) -> usize {
        self.last_gait
    }
    pub fn state_label(&self) -> &'static str {
        match self.state {
            MobState::Idle { .. } => if self.low { "crouch idle" } else { "idle" },
            MobState::Emote => "emote",
            MobState::Death => "collapse",
            MobState::Rise => "get up",
            MobState::CrouchTrans { to_crouch } => if to_crouch { "to crouch" } else { "to stand" },
            MobState::TurnInPlace { .. } => "turn",
            MobState::Start { .. } => "start",
            MobState::Cruise { .. } => if self.low { "crouch walk" } else { GAITS[self.last_gait.min(2)] },
            MobState::Pivot => "pivot",
            MobState::Stop => "stop",
        }
    }
    // no small movements of their own for now
    pub fn calm(&mut self) {
        self.fidget_t = FIDGET;
    }
    // they stand there on both feet, upright, and nothing else is going on
    pub fn quiet(&self) -> bool {
        !self.low && self.mode == LocoMode::Normal && !self.air && self.v.length() < 0.35 && matches!(self.state, MobState::Idle { .. } | MobState::Emote | MobState::TurnInPlace { .. } | MobState::Stop)
    }
    // they collapsed, or are on their way up from it
    pub fn down(&self) -> bool {
        matches!(self.state, MobState::Death | MobState::Rise)
    }
    // up again
    pub fn get_up(&mut self) {
        self.rouse = self.state == MobState::Death;
    }
    // one of the small scenes: 0..4 fidgets, 4..8 conversations, from 8 on what hands do: at a table, on a shelf, in a drawer, on the ground
    pub fn play_emote(&mut self, b: &Bank, idx: usize) {
        let m = b.mob();
        const WORK: [&str; 7] = ["take_table", "take_shelf", "take_shelf_m", "take_seat", "take_table_m", "take_stoop", "take_bend_m"];
        let work = if idx >= 8 { b.named(WORK[(idx - 8) % WORK.len()]) } else { None };
        if let Some((first, _)) = work {
            self.turn_to(MobState::Emote);
            self.fidget_t = FIDGET;
            return self.jump(b, first);
        }
        let cid = if idx % 8 < 4 { m.fidgets[idx % 4] } else { m.convs[idx % 8 - 4] };
        self.turn_to(MobState::Emote);
        self.fidget_t = FIDGET;
        self.jump(b, b.clips[cid].0);
    }
    // They collapse: 0 ahead, 1 back, 2 to the left, 3 to the right. On the move it is ahead, with the speed they have; crouching they are
    // half way down already
    pub fn play_death(&mut self, b: &Bank, dir: usize) {
        let moving = self.v.length() > 0.6;
        let cid = b.mob().deaths[if moving { 0 } else { dir % 4 }];
        let (a, n) = b.clips[cid];
        let h = b.hip[self.at as usize][1];
        let f = if self.low { (0..n).find(|i| b.hip[a + i][1] <= h + 0.02).unwrap_or(0) } else { (b.about[cid].sinks.0 - if moving { 0.0 } else { 4.0 }).max(0.0) as usize };
        (self.low, self.mode, self.lying, self.rouse) = (false, LocoMode::Normal, true, false);
        self.turn_to(MobState::Death);
        self.jump(b, a + f);
        if moving {
            self.coast = 0.26;
        }
    }
    fn turn_to(&mut self, s: MobState) {
        (self.state, self.since) = (s, 0.0);
    }
    // where they stand in the room, and where they face
    pub fn place(&self) -> Vec2 {
        self.base + self.root * self.scale
    }
    pub fn facing(&self) -> f32 {
        self.way
    }
    // where they want to face
    pub fn wants_to_face(&self) -> f32 {
        self.face
    }
    // how much larger this body is than the recorded one
    pub fn scale(&self) -> f32 {
        self.scale
    }
    // metres a second over the floor
    pub fn velocity(&self) -> Vec2 {
        self.v * self.scale
    }
    pub fn speed(&self) -> f32 {
        self.v.length() * self.scale
    }
    pub fn recorded_feet(&self, b: &Bank) -> u8 {
        if self.air { 0 } else { b.foot[self.at as usize] }
    }
    pub fn foot_held(&self, s: usize) -> bool {
        self.feet[s].held
    }
    // in the air they go on as fast as they were, no foot is held and nothing is chosen
    pub fn set_airborne(&mut self, air: bool) {
        if self.air != air {
            (self.air, self.a) = (air, Vec2::ZERO);
            self.loose();
            if air {
                self.sunk = 0.0;
            } else {
                self.again = true;
            }
        }
    }
    // carried by a jump: so fast, metres a second
    pub fn carry(&mut self, v: Vec2) {
        (self.v, self.a) = (v / self.scale, Vec2::ZERO);
    }
    // A recorded move or jump was shown up to this frame of it, which ended `raised` metres (of the recorded person) above the floor it now
    // stands on. The walking goes on from that very pose: the next step looks for a moment with these feet and lets what differs fade
    // `clean`: what differs between the two pictures is not kept here, the one who gave the body blends it
    pub fn take_over(&mut self, frame: f32, raised: f32, clean: bool) {
        (self.at, self.clean, self.again) = (frame, clean, true);
        (self.off, self.slide) = ([Ease::default(); N], Ease::default());
        self.hip = Ease { x: -Vec3::Y * raised, v: Vec3::ZERO };
        // what was shown went straight ahead as recorded
        (self.skew, self.swing) = (0.0, 0.0);
        (self.sunk, self.bank, self.rate) = (0.0, 0.0, 1.0);
        self.loose();
    }
    // this foot stands there already (the ball of it, in the room), and stays until the walking lifts it
    pub fn hold_foot(&mut self, s: usize, at: Vec2) {
        let at = at - self.base;
        self.feet[s] = Stand { held: true, was: true, at, last: at, left: Ease::default(), pace: Vec2::ZERO, far: 0.30 };
    }
    // the foot that stands, or is the lower one (0 left, 1 right)
    pub fn plant_foot(&self, b: &Bank) -> usize {
        let f = self.at as usize;
        let on = |s: usize| b.foot[f] >> s & 1 == 1 || self.feet[s].held;
        if on(0) != on(1) {
            return on(1) as usize;
        }
        let (_, p) = b.chain(&b.moment(f), Quat::IDENTITY);
        (p[SIDE[1] + 6].y < p[SIDE[0] + 6].y) as usize
    }
    // Of these recordings, each from one frame of it to another, the moment most like this one; `more` counts against a moment for other
    // reasons. Which, the frame in the bank, and how unlike they are
    pub fn enter(&self, b: &Bank, from: &[(usize, f32, f32)], more: impl Fn(usize, f32) -> f32) -> (usize, usize, f32) {
        let mut q = b.feat[self.at as usize];
        let v = turn(self.v, -self.way);
        (q[12], q[14]) = ((v.x - b.mean[12]) / b.scale[12], (v.y - b.mean[14]) / b.scale[14]);
        let mut best = (from[0].0, b.clips[from[0].0].0, f32::MAX, f32::MAX);
        for &(cid, lo, hi) in from {
            let (a, n) = b.clips[cid];
            let lo = (lo.max(0.0) as usize).min(n - 1);
            for i in lo..=(hi.max(0.0) as usize).clamp(lo, n - 1) {
                let c = cost(&q, &b.feat[a + i]);
                let all = c + more(cid, i as f32);
                if all < best.3 {
                    best = (cid, a + i, c, all);
                }
            }
        }
        (best.0, best.1, best.2)
    }
    // something stands in the way: they stand from now on, blended over from the step they were in
    pub fn blocked(&mut self, b: &Bank) {
        (self.v, self.goal) = (Vec2::ZERO, Vec2::ZERO);
        self.rest(b);
        self.slide = Ease::default();
    }
    // so many metres are free before them; to be said each time as long as it matters
    pub fn room(&mut self, metres: f32) {
        self.room = metres.max(0.0);
    }
    // pushed aside, by a wall or because something else carries them
    pub fn shove(&mut self, by: Vec2) {
        self.base += by;
    }
    // a place on the floor against the hips, as these steps have it: shorter or longer, and turned when they go sideways
    fn bent(&self, hips: Vec2, p: Vec2, along: Vec2) -> Vec2 {
        let d = p - hips;
        hips + turn(d + along * d.dot(along) * (self.stride - 1.0), self.skew)
    }
    // which way the recording goes, in the room
    fn along(&self, b: &Bank) -> Vec2 {
        turn(Vec2::Y, self.way + b.about[b.clip_of(self.at as usize)].dir)
    }
    // where a foot in the air will come down, and in how many seconds
    pub fn landing(&self, b: &Bank, s: usize) -> Option<(Vec2, f32)> {
        let f = self.at as usize;
        let down = |f: usize| b.foot[f] >> s & 1 == 1;
        if down(f) {
            return None;
        }
        let to = (f + 1..=(f + 30).min(b.last(f))).find(|i| down(*i))?;
        let (r, z) = (b.sample_root(self.at), b.root[to]); // from this very moment, not from the last recorded picture
        let (h0, h1, ball) = b.chain_landing(&b.moment(to), Quat::from_rotation_y(self.way + z[2] - r.z), s);
        let go = turn(turn(Vec2::new(z[0] - r.x, z[1] - r.y), -r.z) * self.stride, self.way + self.skew);
        let hips = (flat(h0) + flat(h1)) * 0.5;
        Some((self.base + (self.root + go + self.bent(hips, flat(ball), self.along(b))) * self.scale, (to as f32 - self.at) / FPS / self.rate.max(0.5)))
    }
    // nudged to a place: feet that stand stay where they are, the body moves over them
    pub fn glide(&mut self, by: Vec2, turn: f32) {
        self.base += by;
        // (a foot that has no place yet does not get one by this)
        for f in self.feet.iter_mut().filter(|f| f.last != Vec2::ZERO) {
            (f.at, f.last) = (f.at - by, f.last - by);
        }
        self.way += turn;
    }
    // somewhere else, facing another way, already going at that speed
    pub fn put(&mut self, at: Vec2, way: f32, v: Vec2) {
        self.base = at - self.root * self.scale;
        (self.v, self.a) = (v / self.scale, Vec2::ZERO);
        (self.way, self.face, self.spin, self.steer, self.arc, self.skew) = (way, way, 0.0, 0.0, 0.0, 0.0);
        self.slide = Ease::default();
        self.loose();
    }
    // Something else takes the body, or gives it back. Legs and hips wait at this very moment and go on from it, nothing is chosen,
    // nothing steps; back, arms and head go over into quiet standing meanwhile
    pub fn pause(&mut self, b: &Bank, on: bool) {
        if on == self.hold {
            return;
        }
        self.hold = on;
        self.again |= !on;
        let (legs, rest) = (b.sample(self.at).0, b.sample(b.clips[b.idle].0 as f32 + self.idle).0);
        for j in (0..N).filter(|j| upper(*j)) {
            let (old, new) = if on { (legs.q[j], rest.q[j]) } else { (rest.q[j], legs.q[j]) };
            self.off[j].x = saa(Quat::from_scaled_axis(self.off[j].x) * old * new.inverse());
        }
        if on {
            // the hips sway out over the feet, they do not stop dead
            let v = turn(self.sway, -self.way).clamp_length_max(0.8);
            self.hip.v += Vec3::new(v.x, 0.0, v.y);
        }
        (self.v, self.a, self.goal, self.face, self.spin, self.steer, self.slide) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, self.way, 0.0, 0.0, Ease::default());
    }
    // standing quietly from now on, upright, whatever they did (while nobody sees it)
    pub fn stand(&mut self, b: &Bank) {
        self.at = b.clips[b.idle].0 as f32;
        (self.off, self.hip, self.slide) = ([Ease::default(); N], Ease::default(), Ease::default());
        (self.sunk, self.bank, self.surge, self.rate, self.stride, self.skew, self.soft, self.coast) = (0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 0.10);
        (self.v, self.a, self.goal, self.spin, self.steer, self.arc) = (Vec2::ZERO, Vec2::ZERO, Vec2::ZERO, 0.0, 0.0, 0.0);
        (self.mode, self.low, self.crouch_w, self.air, self.again, self.rouse, self.lying) = (LocoMode::Normal, false, 0.0, false, false, false, false);
        (self.fidget_t, self.pivot_cd, self.aim_want, self.aim_now) = (FIDGET, 0.0, [0.0; 2], [0.0; 2]);
        self.turn_to(MobState::Idle { variant: 0 });
        self.loose();
    }
    fn waiting(&mut self, b: &Bank, dt: f32) -> Moment {
        let (a, n) = b.clips[b.idle];
        self.idle = (self.idle + dt * FPS) % (n as f32 - 2.0).max(1.0);
        let (now, rest) = (b.sample(self.at).0, b.sample(a as f32 + self.idle).0);
        let y11 = rate(0.11);
        let e11 = (-y11 * dt).exp();
        for j in (0..N).filter(|j| upper(*j)) {
            self.off[j].fade_cached(y11, e11, dt);
        }
        self.hip.fade(0.095, dt);
        Moment {
            q: std::array::from_fn(|j| {
                let base = if upper(j) { rest.q[j] } else { now.q[j] };
                let ox = self.off[j].x;
                if ox.length_squared() < 1e-12 { base } else { Quat::from_scaled_axis(ox) * base }
            }),
            hip: now.hip + self.hip.x,
        }
    }
    // the body changed: feet find their places again
    pub fn loose(&mut self) {
        self.feet = [Stand::default(); 2];
    }
    pub fn playing<'a>(&self, b: &'a Bank) -> (&'a str, usize) {
        let c = b.clip_of(self.at as usize);
        (&b.names[c], self.at as usize - b.clips[c].0)
    }
    // the recording being played: the second of it, of how many, how fast, how long the steps are
    pub fn progress(&self, b: &Bank) -> [f32; 4] {
        let (a, n) = b.clips[b.clip_of(self.at as usize)];
        [(self.at - a as f32) / FPS, (n - 1) as f32 / FPS, self.rate, self.stride]
    }
    // in the air: their speed comes to what they want, slowly
    fn ahead(&self, t: f32) -> (Vec2, Vec2, Vec2) {
        let y = rate(if self.goal.length_squared() < 1e-4 { 0.22 } else { 0.36 });
        let j0 = self.v - self.goal;
        let j1 = self.a + j0 * y;
        let e = (-y * t).exp();
        let x = self.root + self.goal * t + j1 / (y * y) + j0 / y - (j1 / (y * y) + (j0 + j1 * t) / y) * e;
        (x, (j0 + j1 * t) * e + self.goal, (self.a - j1 * y * t) * e)
    }
    // the way ahead for the next second, in the room: where the player wants to go, and what is being played
    pub fn path(&self, b: &Bank) -> Vec<(Vec2, Vec2)> {
        let f = self.at as usize;
        let (r, l) = (b.root[f], b.last(f));
        let end = [b.root[l - 1], b.root[l]];
        (0..=10).map(|i| {
            let (z, e) = (b.root[(f + i * 3).min(l)], (f + i * 3).saturating_sub(l) as f32); // past the end they simply go on
            let z = [z[0] + (end[1][0] - end[0][0]) * e, z[1] + (end[1][1] - end[0][1]) * e];
            let p = self.root + turn(Vec2::new(z[0] - r[0], z[1] - r[1]), self.way - r[2]);
            (self.base + self.ahead(i as f32 * 0.1).0 * self.scale, self.base + p * self.scale)
        }).collect()
    }
    fn step_inner(&mut self, b: &Bank, w: &Want, dt: f32, want_moment: bool) -> Option<Moment> {
        if self.hold {
            if want_moment {
                return Some(self.waiting(b, dt));
            }
            let (_, n) = b.clips[b.idle];
            self.idle = (self.idle + dt * FPS) % (n as f32 - 2.0).max(1.0);
            let y11 = rate(0.11);
            let e11 = (-y11 * dt).exp();
            for j in (0..N).filter(|j| upper(*j)) {
                self.off[j].fade_cached(y11, e11, dt);
            }
            self.hip.fade(0.095, dt);
            return None;
        }
        // ---- the wish
        let go_len = w.go.length();
        let share = go_len.min(1.0);
        let going = share > 0.05;
        let dir = if going { w.go.x.atan2(w.go.y) } else { self.face };
        self.face = w.face.unwrap_or(dir);
        let a = Ask { going, strafe: w.face.is_some(), share, dir, gait: w.gait.min(2), crouch: self.mode == LocoMode::Crouch, exact: w.exact };
        self.goal = if going { (w.go / go_len) * share * b.about[self.round(b, &a)].pace } else { Vec2::ZERO };
        if dt > 0.0 {
            self.borne.toward(&self.carriage, dt);
            let k = 1.0 - (-dt * 11.0).exp();
            let aims = !self.down() as u32 as f32;
            self.aim_now = [0, 1].map(|i| self.aim_now[i] + (self.aim_want[i] * aims - self.aim_now[i]) * k);
            self.crouch_w += (a.crouch as u32 as f32 - self.crouch_w) * (1.0 - (-dt * 8.0).exp());
            (self.since, self.pivot_cd) = (self.since + dt, (self.pivot_cd - dt).max(0.0));
            if !self.air {
                self.choose(b, &a, dt);
            }
            self.room = f32::MAX;
        }
        self.play_inner(b, &a, dt, want_moment)
    }
    fn step(&mut self, b: &Bank, w: &Want, dt: f32) -> Moment {
        self.step_inner(b, w, dt, true).unwrap()
    }

    // ---------------- what is played next
    fn choose(&mut self, b: &Bank, a: &Ask, dt: f32) {
        let m = b.mob();
        let cid = b.clip_of(self.at as usize);
        let at = self.at - b.clips[cid].0 as f32;
        let t = b.about[cid];
        let over = at + dt * FPS * self.rate >= b.clips[cid].1 as f32 - 1.5;
        let v = self.v.length();
        let rel = wrap(a.dir - self.way); // the way they want to go, against the way they face
        let gap = wrap(self.face - self.way);
        self.lying &= a.going;
        if a.going && !self.down() {
            self.last_gait = a.gait;
        }
        if !self.down() {
            if std::mem::take(&mut self.again) {
                return self.resume(b, a, rel);
            }
            if a.crouch != self.low {
                return self.restance(b, a);
            }
        }
        self.again = false;
        let sharp = !a.strafe && !a.crouch && !a.exact && a.going && v > 0.9 && self.pivot_cd <= 0.0;
        match self.state {
            MobState::Death => {
                // down they stay, until they are called, or the player presses anew to go
                if at > t.sinks.1 && (std::mem::take(&mut self.rouse) || a.going && !self.lying) {
                    self.rise(b);
                }
            }
            MobState::Rise => {
                if over || a.going && at > b.clips[cid].1 as f32 * 0.86 {
                    if a.going { self.set_off(b, a, rel) } else { self.rest(b) }
                }
            }
            MobState::CrouchTrans { .. } => {
                if a.going && self.since > 0.15 {
                    self.set_off(b, a, rel);
                } else if over || at > t.sinks.1 + 6.0 {
                    self.rest(b);
                }
            }
            MobState::Idle { variant } => {
                if a.going {
                    self.set_off(b, a, rel);
                } else if gap.abs() > 0.45 {
                    self.turn_round(b, gap, false);
                } else {
                    let quiet = !a.crouch && !a.exact;
                    self.fidget_t -= if quiet { dt } else { 0.0 };
                    if quiet && self.fidget_t <= 0.0 {
                        // a small movement now and then; the conversations are for J alone
                        let i = self.next_fidget;
                        self.next_fidget += 1;
                        self.play_emote(b, i % 4);
                    } else if over {
                        let variant = 1 - variant;
                        self.turn_to(MobState::Idle { variant });
                        self.jump(b, b.clips[if a.crouch { m.crouch_idles } else { m.stand_idles }[variant]].0);
                    }
                }
            }
            MobState::Emote => {
                if a.going {
                    self.set_off(b, a, rel);
                } else if gap.abs() > 0.6 {
                    self.turn_round(b, gap, false);
                } else if over {
                    self.rest(b);
                }
            }
            MobState::TurnInPlace { continuous } => {
                if a.going {
                    self.set_off(b, a, rel);
                } else if continuous {
                    if gap.abs() < 0.2 || gap * t.yaw < 0.0 {
                        self.rest(b);
                    } else if over {
                        self.turn_round(b, gap, true);
                    }
                } else if at >= t.turns.1 && gap.abs() > 0.42 {
                    // the player has turned on meanwhile
                    self.turn_round(b, gap, true);
                } else if over || at >= t.turns.1 + 8.0 {
                    self.rest(b);
                }
            }
            MobState::Start { gait } => {
                let turned = at >= t.turns.1;
                if !a.going {
                    self.halt(b, a);
                } else if sharp && turned && rel.abs() > 1.75 {
                    self.pivot(b, a, rel);
                } else if gait != a.gait && !a.crouch && turned && at > t.go + 4.0 {
                    self.set_off(b, a, rel);
                } else {
                    let l = self.round(b, a);
                    let soon = turned && (a.strafe || rel.abs() < 0.3) && v > b.about[l].pace * self.stride * 0.86;
                    if over || soon {
                        self.go_round(b, l, over);
                    }
                }
            }
            MobState::Cruise { cid: now } => {
                if !a.going {
                    self.halt(b, a);
                } else if sharp && rel.abs() > SHARP {
                    self.pivot(b, a, rel);
                } else {
                    let l = self.round(b, a);
                    if l != now || over {
                        self.go_round(b, l, true);
                    }
                }
            }
            MobState::Pivot => {
                let left = wrap(self.face - self.way - b.yaw_left(self.at));
                if !a.going && self.since > 0.2 {
                    self.halt(b, a);
                } else if sharp && self.since > 0.35 && left.abs() > 1.75 {
                    self.pivot(b, a, rel);
                } else if over || at >= t.turns.1 && rel.abs() < 0.35 {
                    let l = self.round(b, a);
                    self.go_round(b, l, over);
                }
            }
            MobState::Stop => {
                if a.going {
                    self.set_off(b, a, rel);
                } else if v < 0.2 && gap.abs() > 0.45 {
                    self.turn_round(b, gap, false);
                } else if over {
                    self.rest(b);
                }
            }
        }
    }
    // the loop for the way they want to go now
    fn round(&self, b: &Bank, a: &Ask) -> usize {
        let m = b.mob();
        let now = if let MobState::Cruise { cid } = self.state { Some(cid) } else { None };
        let circling = self.arc.abs() > if now.is_some_and(|c| b.about[c].yaw.abs() > 1.0) { 0.06 } else { 0.45 };
        let spin = if circling { self.arc.signum() } else { 0.0 };
        let rel = wrap(a.dir - self.way);
        let pick = |x: f32| { let (sr, cr) = (rel + x).sin_cos(); m.pick_loop(a.crouch, a.gait, Vec2::new(sr, cr), spin, a.strafe) };
        // at the border between two directions it stays with the one it has
        match now {
            Some(c) if a.strafe && (pick(0.12) == c || pick(-0.12) == c) => c,
            _ => pick(0.0),
        }
    }
    // into that loop, where it is like this moment. `must`: also if it is not very like it
    fn go_round(&mut self, b: &Bank, cid: usize, must: bool) {
        let (_, to, c) = self.enter(b, &[(cid, 0.0, b.clips[cid].1 as f32 - 14.0)], |_, _| 0.0);
        if must || c < ALIKE {
            self.turn_to(MobState::Cruise { cid });
            self.jump(b, to);
            self.cost = c;
        }
    }
    // off they go: from a stand with the first step, turning at once if it is to the side; still rolling, from the moment that rolls like it
    fn set_off(&mut self, b: &Bank, a: &Ask, rel: f32) {
        let l = self.round(b, a);
        let (sr, cr) = rel.sin_cos();
        let along = turn(self.v, -self.way).dot(Vec2::new(sr, cr)).max(0.0);
        if along > b.about[l].pace * 0.6 {
            return self.go_round(b, l, true);
        }
        let cid = b.mob().pick_start(a.crouch, a.gait, rel, a.strafe);
        let t = b.about[cid];
        let to = if along > 0.4 { self.enter(b, &[(cid, t.go, b.clips[cid].1 as f32 * 0.7)], |_, _| 0.0).1 } else { b.clips[cid].0 + (t.go - 2.0).max(0.0) as usize };
        self.turn_to(MobState::Start { gait: a.gait });
        self.jump(b, to);
    }
    // a sharp turn: from just before the recorded one begins, where the feet are alike
    fn pivot(&mut self, b: &Bank, a: &Ask, rel: f32) {
        let v = self.v.length();
        let gait = if v < 2.1 { 0 } else if v < 4.6 { 1 } else { 2 };
        let Some(cid) = b.mob().pick_pivot(a.crouch, gait, rel) else { return };
        let t = b.about[cid].turns.0;
        let (_, to, c) = self.enter(b, &[(cid, t - 9.0, t + 2.0)], |_, _| 0.0);
        self.turn_to(MobState::Pivot);
        (self.pivot_cd, self.cost) = (0.5, c);
        self.jump(b, to);
    }
    // they come to a stand: of all ways to stop from this speed the moment most like this one, a short way rather than a long one
    fn halt(&mut self, b: &Bank, a: &Ask) {
        if !a.strafe {
            self.face = self.way;
        }
        let v = self.v.length();
        if v < 0.35 {
            return self.rest(b);
        }
        let gait = if v < 2.1 { 0 } else if v < 4.6 { 1 } else { 2 };
        let (cs, n) = b.mob().stops_for(self.low, gait, turn(self.v, -self.way));
        let mut l = [(0usize, 0.0f32, 0.0f32); 3];
        for i in 0..n {
            let c = cs[i];
            l[i] = (c, 0.0, b.about[c].rest - 3.0);
        }
        let left = |c: usize, f: f32| {
            let (a, z) = (b.clips[c].0, b.about[c].rest.max(f) as usize);
            let (p, q) = (b.root[a + f as usize], b.root[(a + z).min(a + b.clips[c].1 - 1)]);
            Vec2::new(q[0] - p[0], q[1] - p[1]).length() * self.scale
        };
        let (_, to, c) = self.enter(b, &l[..n], |c, f| 2.0 * (b.about[c].rest - f) / FPS + 40.0 * (left(c, f) - self.room).max(0.0));
        self.turn_to(MobState::Stop);
        self.cost = c;
        self.jump(b, to);
    }
    // quiet standing, or crouching
    fn rest(&mut self, b: &Bank) {
        self.turn_to(MobState::Idle { variant: 0 });
        self.jump(b, b.clips[if self.low { b.mob().crouch_idles[0] } else { b.mob().stand_idles[0] }].0);
    }
    fn turn_round(&mut self, b: &Bank, gap: f32, continuous: bool) {
        let cid = b.mob().pick_turn(self.low, gap, continuous);
        self.turn_to(MobState::TurnInPlace { continuous });
        self.jump(b, b.clips[cid].0 + (b.about[cid].turns.0 - 5.0).max(0.0) as usize);
    }
    // down into a crouch, or up from it. On the move it is the same step, lower; standing it is recorded, from as high as the hips are now
    fn restance(&mut self, b: &Bank, a: &Ask) {
        self.low = a.crouch;
        if a.going || self.v.length() > 0.6 {
            if a.going {
                let l = self.round(b, a);
                self.go_round(b, l, true);
            } else {
                self.halt(b, a);
            }
            self.soft = 1.7;
            return;
        }
        let cid = if a.crouch { b.mob().to_crouch } else { b.mob().to_stand };
        let (c, t, h) = (b.clips[cid].0, b.about[cid], b.hip[self.at as usize][1] + self.hip.x.y);
        let way = |f: usize| (b.hip[c + f][1] - h).abs();
        let f = ((t.sinks.0 - 2.0).max(0.0) as usize..=t.sinks.1 as usize).min_by(|x, y| way(*x).total_cmp(&way(*y))).unwrap_or(0);
        self.turn_to(MobState::CrouchTrans { to_crouch: a.crouch });
        self.jump(b, c + f);
    }
    // a jump, a slide or somebody else had the body: what now?
    fn resume(&mut self, b: &Bank, a: &Ask, rel: f32) {
        self.low = a.crouch;
        let ahead = turn(self.v, -self.way).y;
        if !a.going {
            self.halt(b, a);
        } else if a.strafe || a.crouch || a.exact || ahead < 0.9 {
            self.set_off(b, a, rel);
        } else if rel.abs() > SHARP {
            // on the move they turn as anybody on the move does: the first steps from a stand would stop them
            self.pivot(b, a, rel);
        } else {
            let l = self.round(b, a);
            if ahead > b.about[l].pace * 0.5 { self.go_round(b, l, true) } else { self.set_off(b, a, rel) }
        }
    }
    // From the floor back onto the feet: over hands and knees from the belly, over sitting from the back. The recordings lie another way round
    fn rise(&mut self, b: &Bank) {
        let (g, p) = b.chain(&b.moment(self.at as usize), Quat::IDENTITY);
        let belly = (g[5] * Vec3::Z).y < 0.0;
        let (name, from) = if belly { ("move_getup_hands", 0) } else { ("move_getup_sit", 10) };
        let Some((a, _)) = b.named(name) else { return self.rest(b) };
        // which way the legs point of who lies on the back, the head of who lies on the belly
        let heads = |p: &[Vec3; N]| { let d = flat(p[HEAD] - p[0]); if belly { d } else { -d } };
        let (_, q) = b.chain(&b.moment(a + from), Quat::IDENTITY);
        let legs = flat((q[SIDE[0] + 6] + q[SIDE[1] + 6]) * 0.5 - q[0]);
        let (d, e) = (heads(&p), if belly { heads(&q) } else { legs });
        self.turn_to(MobState::Rise);
        self.jump_to(b, a + from, wrap(d.x.atan2(d.y) - e.x.atan2(e.y)));
        self.soft = 2.4;
    }

    // ---------------- and how it is played
    // how fast they come round to where they want to face, besides what is recorded
    fn steering(&self, b: &Bank, a: &Ask, at: f32, t: &About) -> f32 {
        let v = self.v.length();
        let left = wrap(self.face - self.way - if matches!(self.state, MobState::Cruise { .. }) { 0.0 } else { b.yaw_left(self.at) });
        let time = ((t.turns.1 - at) / FPS / self.rate.max(0.5)).max(0.0);
        let most = (12.0 / v.max(0.1)).clamp(1.9, 3.4); // running, nobody turns on the spot
        match self.state {
            MobState::Cruise { .. } | MobState::Start { .. } | MobState::Pivot => (left / time.max(STEER)).clamp(-most, most),
            MobState::TurnInPlace { .. } => (left / time.max(0.25)).clamp(-1.6, 1.6),
            MobState::Stop if v > 0.6 => (left / 0.3).clamp(-0.8, 0.8),
            MobState::Idle { .. } if a.exact => (left / 0.22).clamp(-0.5, 0.5),
            _ => 0.0,
        }
    }
    fn play_inner(&mut self, b: &Bank, a: &Ask, dt: f32, want_moment: bool) -> Option<Moment> {
        let cid = b.clip_of(self.at as usize);
        let (first, last) = (b.clips[cid].0 as f32, b.last(self.at as usize) as f32);
        let t = b.about[cid];
        let near = |half: f32| 1.0 - (-dt * std::f32::consts::LN_2 / half).exp();
        let near_08 = near(0.08);
        let near_045 = near(0.045);
        // going slower than recorded they do it with shorter steps rather than slow ones; what only takes time is played a little faster
        let (rate_to, stride) = match self.state {
            MobState::Cruise { .. } => { let r = a.share.sqrt().clamp(0.8, 1.0); (r, (a.share / r).clamp(0.3, 1.0)) }
            MobState::Start { .. } | MobState::Pivot => (1.15, a.share.clamp(0.5, 1.0)),
            MobState::Stop => (1.1, self.stride),
            MobState::TurnInPlace { .. } | MobState::CrouchTrans { .. } => (1.2, 1.0),
            MobState::Rise => (if t.yaw == 0.0 && last - first > 80.0 { 1.45 } else { 1.1 }, 1.0),
            _ => (1.0, 1.0),
        };
        // (quick people and slow ones: only the steps, what is recorded once keeps its time)
        let rate_to = rate_to * if matches!(self.state, MobState::Cruise { .. } | MobState::Start { .. }) { self.borne.tempo } else { 1.0 };
        if dt > 0.0 {
            self.rate += (rate_to - self.rate) * near_08;
            self.stride += (stride - self.stride) * near_08;
        }
        let from = self.at;
        self.at = (from + dt * FPS * if self.air { 0.55 } else { self.rate }).min(last - 0.001).max(from);
        let p = b.sample_root(from);
        let (now_opt, q) = if want_moment {
            let (m, q) = b.sample(self.at);
            (Some(m), q)
        } else {
            (None, b.sample_root(self.at))
        };
        self.slide.fade(self.coast, dt);
        let was = self.root;
        let go = turn(Vec2::new(q.x - p.x, q.y - p.y), -p.z);
        let slid = Vec2::new(self.slide.x.x, self.slide.x.y) * dt;
        let mut push = 0.0; // how fast they speed up, ahead of them
        if self.air {
            self.root += self.v * dt;
            // running leaps can be steered a little
            let w = if a.going && !a.strafe && self.v.length_squared() > 1.0 { (wrap(self.face - self.way) / 0.25).clamp(-1.3, 1.3) } else { 0.0 };
            self.steer += (w - self.steer) * near(0.05);
            self.spin = self.steer;
            self.way += self.steer * dt;
        } else {
            let w = self.steering(b, a, from - first, &t);
            self.steer += (w - self.steer) * near_045;
            let turning = if matches!(self.state, MobState::Cruise { .. }) { 0.0 } else { q.z - p.z } + self.slide.x.z * dt;
            let skew = match self.state {
                MobState::Cruise { .. } | MobState::Start { .. } if a.strafe && a.going => wrap(a.dir - self.way - t.dir).clamp(-0.9, 0.9),
                MobState::Stop => self.skew,
                _ => 0.0,
            };
            self.skew += (skew - self.skew) * near(0.07);
            self.root += turn(turn(go, self.skew) * self.stride + slid, self.way);
            self.way += turning + self.steer * dt;
            if dt > 0.0 {
                let before = self.v;
                self.v += ((self.root - was) / dt - self.v) * near_045;
                push = (self.v - before).dot(Vec2::new(self.way.sin(), self.way.cos())) / dt;
                self.spin += (turning / dt + self.steer - self.spin) * near_045;
            }
            // round and round: seconds in a row
            let least = [0.8, 1.15, 1.05][a.gait] * if a.crouch { 0.6 } else { 1.0 };
            let on = matches!(self.state, MobState::Cruise { .. }) && !a.strafe && self.spin.abs() > least && self.spin * self.arc >= 0.0;
            self.arc = if on { (self.arc + dt * self.spin.signum()).clamp(-0.7, 0.7) } else { self.arc.signum() * (self.arc.abs() - dt * 1.6).max(0.0) };
        }
        // they lean into a curve
        let lean = if self.air { 0.0 } else { (self.v.length() * self.spin / 9.81 * 0.42).clamp(-0.20, 0.20) };
        if dt > 0.0 {
            self.bank += (lean - self.bank) * (1.0 - (-dt / 0.14).exp());
            self.surge = heave(self.surge, push, dt);
        }
        // far from the middle numbers get coarse
        if self.root.length_squared() > 90000.0 {
            let d = self.root;
            (self.root, self.base, self.hips) = (Vec2::ZERO, self.base + d * self.scale, self.hips - d);
            for f in &mut self.feet {
                (f.at, f.last) = (f.at - d * self.scale, f.last - d * self.scale);
            }
        }
        // what differs fades: legs soonest, the heavy back last
        self.swing *= 1.0 - near_08;
        self.hip.fade(0.095 * self.soft, dt);
        let y_leg = rate(self.soft * 0.085);
        let e_leg = (-y_leg * dt).exp();
        let y_spine = rate(self.soft * 0.125);
        let e_spine = (-y_spine * dt).exp();
        let y_arm = rate(self.soft * 0.11);
        let e_arm = (-y_arm * dt).exp();
        for (j, o) in self.off.iter_mut().enumerate() {
            let leg = SIDE.iter().any(|s| (s + 4..s + 8).contains(&j));
            if leg {
                o.fade_cached(y_leg, e_leg, dt);
            } else if j <= HEAD {
                o.fade_cached(y_spine, e_spine, dt);
            } else {
                o.fade_cached(y_arm, e_arm, dt);
            }
        }
        let now = now_opt?;
        let hip = now.hip + self.hip.x;
        let hips = self.root + turn(Vec2::new(hip.x, hip.z), self.way);
        if dt > 0.0 {
            self.sway = (hips - std::mem::replace(&mut self.hips, hips)) / dt;
        }
        Some(Moment {
            q: std::array::from_fn(|j| {
                let ox = self.off[j].x;
                if ox.length_squared() < 1e-12 { now.q[j] } else { Quat::from_scaled_axis(ox) * now.q[j] }
            }),
            hip,
        })
    }
    // go on from another moment; what differs is kept and fades
    fn jump(&mut self, b: &Bank, to: usize) {
        self.jump_to(b, to, 0.0);
    }
    // the same, while what counts as ahead turns by `by`
    fn jump_to(&mut self, b: &Bank, to: usize, by: f32) {
        let see = |t: f32| {
            let (a, len) = b.clips[b.clip_of(t as usize)];
            let (lo, hi) = (a as f32, (a + len - 1) as f32);
            let t0 = (t - 0.2).max(lo);
            let t1 = (t + 0.2).min(hi);
            let inv = if t1 - t0 > 1e-3 { FPS / (t1 - t0) } else { 0.0 };
            let o = b.sample(t).0;
            let (a0, p0) = b.sample(t0);
            let (a1, p1) = b.sample(t1);
            let w: [Vec3; N] = std::array::from_fn(|j| (saa(a1.q[j] * a0.q[j].inverse()) * inv).clamp_length_max(18.0));
            let (d, h) = (p1 - p0, ((a1.hip - a0.hip) * inv).clamp_length_max(8.0));
            (o, w, h, turn(d.truncate(), -p0.z).extend(d.z) * inv)
        };
        let (old, ow, ov, _) = see(self.at);
        let (new, nw, nv, nr) = see(to as f32);
        let back = Quat::from_rotation_y(-by);
        for j in 0..N {
            let e = &mut self.off[j];
            let v = (e.v + ow[j] - nw[j]).clamp_length_max(18.0);
            let was = if e.x.length_squared() < 1e-12 { old.q[j] } else { Quat::from_scaled_axis(e.x) * old.q[j] };
            let was = if j == 0 { back * was } else { was };
            *e = Ease { x: saa(was * new.q[j].inverse()), v: if j == 0 && by != 0.0 { Vec3::ZERO } else { v } };
        }
        self.hip = Ease { x: back * (self.hip.x + old.hip) - new.hip, v: (back * (self.hip.v + ov) - nv).clamp_length_max(8.0) };
        // what is left of the speed they really have, and of the turning. In a loop the turning is not the recording's
        let (c0, c1) = (b.about[b.clip_of(self.at as usize)], b.about[b.clip_of(to)]);
        self.way += by;
        let skew = wrap(self.skew + c0.dir - c1.dir).clamp(-0.9, 0.9) * (self.skew != 0.0) as u32 as f32;
        (self.swing, self.joined) = (self.swing + self.skew - skew, true);
        self.skew = skew;
        let v = turn(self.v, -self.way) - turn(nr.truncate(), self.skew) * self.stride;
        let w = if matches!(self.state, MobState::Cruise { .. }) { 0.0 } else { self.spin - self.steer - nr.z };
        self.slide = Ease { x: v.clamp_length_max(6.0).extend(w.clamp(-4.0, 4.0)), v: Vec3::ZERO };
        (self.soft, self.coast) = (1.0, 0.10);
        if std::mem::take(&mut self.clean) {
            (self.off, self.hip, self.slide) = ([Ease::default(); N], Ease::default(), Ease::default());
        }
        self.at = to as f32;
        self.jumps += 1;
    }
    // Lightweight locomotion tick for crowd impostors: advances Mobility Pro state machine, root motion,
    // and facing without running full 160-bone Rig::dress, 25-bone quat blending, or leg IK until baked.
    pub fn step_crowd(&mut self, b: &Bank, w: &Want, dt: f32) {
        let _ = self.step_inner(b, w, dt, false);
    }
    fn current_moment(&self, b: &Bank) -> Moment {
        let now = b.sample(self.at).0;
        Moment {
            q: std::array::from_fn(|j| {
                let ox = self.off[j].x;
                if ox.length_squared() < 1e-12 { now.q[j] } else { Quat::from_scaled_axis(ox) * now.q[j] }
            }),
            hip: now.hip + self.hip.x,
        }
    }
}

// ---------------------------------------------------------------- onto the body at hand
pub(crate) fn arc(a: Vec3, b: Vec3) -> Quat {
    Quat::from_rotation_arc(a.normalize(), b.normalize())
}
// the turn that brings one pair of directions onto another
pub(super) fn fit(a: Vec3, b: Vec3, to_a: Vec3, to_b: Vec3) -> Quat {
    let m = |a: Vec3, b: Vec3| { let a = a.normalize(); let b = b.reject_from(a).normalize(); glam::Mat3::from_cols(a, b, a.cross(b)) };
    Quat::from_mat3(&(m(to_a, to_b) * m(a, b).transpose())).normalize()
}
// the part of a turn that goes about a bone
pub(crate) fn twist(r: Quat, axis: Vec3) -> Quat {
    let a = axis.normalize();
    let t = a * Vec3::new(r.x, r.y, r.z).dot(a);
    let t = Quat::from_xyzw(t.x, t.y, t.z, r.w);
    let t = if t.length_squared() < 1e-8 { Quat::IDENTITY } else { t.normalize() };
    if t.w < 0.0 { -t } else { t }
}
// `full` against `up`, with only part of its turn about the bone: skin near the joint is not wrung out
pub(super) fn untwist(up: Quat, full: Quat, axis: Vec3, share: f32) -> Quat {
    let r = up.inverse() * full;
    let t = twist(r, axis);
    up * r * t.inverse() * Quat::IDENTITY.slerp(t, share)
}
impl Rig {
    // One step of a steered person. t: the clock, for eyes and lids; wide: see `pose`
    #[allow(clippy::too_many_arguments)]
    pub fn steer(&self, d: &Data, r: &Rest, b: &Bank, m: &mut Mover, w: &Want, t: f32, wide: f32, dt: f32) -> Pose {
        let now = m.step(b, w, dt);
        m.box_on(b, dt);
        self.dress(d, r, b, m, now, t, wide, dt)
    }
    // Build the full posed skeleton from the Mover's current frame (used when baking an impostor tile or promoting to Hero).
    pub fn dress_current(&self, d: &Data, r: &Rest, b: &Bank, m: &mut Mover, t: f32, wide: f32) -> Pose {
        let now = m.current_moment(b);
        self.dress(d, r, b, m, now, t, wide, 0.0)
    }
    // one recorded picture as it is, in the middle of the room
    #[allow(clippy::too_many_arguments)]
    pub fn still(&self, d: &Data, r: &Rest, b: &Bank, frame: f32, way: f32, t: f32, wide: f32) -> Pose {
        let mut m = Mover::new(b);
        (m.at, m.way, m.air) = (frame, way, true);
        self.dress(d, r, b, &mut m, b.sample(frame).0, t, wide, 0.0)
    }
    #[allow(clippy::too_many_arguments)]
    fn dress(&self, d: &Data, r: &Rest, b: &Bank, m: &mut Mover, mut now: Moment, t: f32, wide: f32, dt: f32) -> Pose {
        let dt = if m.hold { 0.0 } else { dt };
        m.guard.lay(b, &mut now);
        // Apply Mobility 27B Pro 3x3 Stand + Crouch additive Aim/Look Offsets (all 18 Look_* clips!)
        if let Some(aim) = b.aim() {
            if !m.air && (m.aim_now[0].abs() > 0.01 || m.aim_now[1].abs() > 0.01) {
                let dq = aim.sample(m.crouch_w, m.aim_now[0], m.aim_now[1]);
                for j in 1..N {
                    if !(13..=16).contains(&j) && !(21..=24).contains(&j) {
                        // (arms in the fighting stance stay where they are against the chest)
                        let dq = if j > HEAD { dq[j].slerp(Quat::IDENTITY, m.guard.w) } else { dq[j] };
                        now.q[j] = (dq * now.q[j]).normalize();
                    }
                }
            }
        }
        let way_q = Quat::from_rotation_y(m.way);
        let (g, p) = b.chain(&now, way_q);
        let n = d.bones.len();
        let ids = &self.ids;
        let (sw, cw) = m.way.sin_cos();
        let fwd_axis = Vec3::new(sw, 0.0, cw);
        let bank = m.bank;
        let bank_q = |share: f32| Quat::from_axis_angle(fwd_axis, bank * share);
        let lean = |i: usize| g[i] * Quat::from_rotation_x(-b.calm[i]);
        let across = Vec3::new(cw, 0.0, -sw); // to their left: turned about it by a positive angle they bend forward
        // (the body alone: the feet go where they are recorded, and no key is answered any later for it)
        let surge = if m.air || m.down() { 0.0 } else { m.surge };
        let heaved = |share: f32| Quat::from_axis_angle(across, surge * share);
        // their own way of holding themselves (not while they fall or lie)
        let held = if m.air || m.down() { Carriage::default() } else { m.borne };
        let bent = |share: f32| Quat::from_axis_angle(across, held.stoop * share);
        let still = (1.0 - m.v.length() / 0.25).clamp(0.0, 1.0);
        let shift = held.shift * still;
        thread_local! {
            static DRESS_SCRATCH: std::cell::RefCell<(Vec<Option<Quat>>, Vec<Quat>)> =
                const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
        }
        DRESS_SCRATCH.with(|cell| {
            let mut scratch = cell.borrow_mut();
            let (want, l) = &mut *scratch;
            if want.len() == n {
                want.fill(None);
                l.fill(Quat::IDENTITY);
            } else {
                want.clear();
                want.resize(n, None);
                l.clear();
                l.resize(n, Quat::IDENTITY);
            }
            // the hip that bears the weight stands higher, the shoulders make up for it
            let roll = |share: f32| Quat::from_axis_angle(fwd_axis, shift * 1.3 * share);
            want[ids.root] = Some(roll(1.0) * bank_q(0.20) * heaved(0.3) * lean(0));
            for k in 0..6 {
                let share = 0.25 + k as f32 * 0.14;
                want[ids.spine[k]] = Some(Quat::from_axis_angle(fwd_axis, -0.07 * held.load * (k + 1) as f32 / 6.0) * roll(1.0 - (k + 1) as f32 / 5.0) * bent((k + 1) as f32 / 6.0) * bank_q(share) * heaved(0.4 + k as f32 * 0.12) * lean(k + 1));
            }
            want[ids.neck2] = Some(bent(0.75) * bank_q(0.55) * heaved(0.7) * lean(6).slerp(lean(7), 0.5));
            want[ids.neck3] = Some(bent(0.55) * Quat::from_axis_angle(across, held.nod * 0.5) * bank_q(0.30) * heaved(0.5) * lean(7).slerp(lean(HEAD), 0.4));
            want[ids.head] = Some(bent(0.30) * Quat::from_axis_angle(across, held.nod) * bank_q(0.10) * heaved(0.3) * lean(HEAD));
            let (gx, gy, blink) = eyes(t);
            let eye_q = Quat::from_rotation_y(gx) * Quat::from_rotation_x(gy);
            l[ids.eye[0]] = eye_q;
            l[ids.eye[1]] = eye_q;
            let chest = bent(0.83) * bank_q(0.80) * heaved(1.0) * lean(5);
            let chest_inv = chest.inverse();
            let chest_z = chest * Vec3::Z;

            // legs as long as these make strides as long as these
            let leg = (r.j[ids.side[0][1]] - r.j[ids.side[0][0]]).length() + (r.j[ids.side[0][2]] - r.j[ids.side[0][1]]).length();
            let k = leg / -(b.off[SIDE[0] + 5].y + b.off[SIDE[0] + 6].y);
            m.scale = k;
            let ankle = r.j[ids.side[0][2]].y - r.floor;
            let hips = (p[SIDE[0] + 4] + p[SIDE[1] + 4]) * 0.5;
            let here = m.root * k;
            let seat = Vec3::new(here.x + hips.x * k, ankle + (hips.y - ANKLE) * k, here.y + hips.z * k);
            let (j0, turned) = (r.j[ids.root], want[ids.root].unwrap());
            let sit = seat - turned * ((r.j[ids.side[0][0]] + r.j[ids.side[1][0]]) * 0.5 - j0); // where the root's joint is
            let half = (r.j[ids.side[0][0]].x - r.j[ids.side[1][0]].x) * 0.5;
            let left = Vec3::new(cw, 0.0, -sw);
            m.reach = 0.0;
            // steps shorter than recorded, and turned when they go sideways
            let (middle, along) = (flat(hips), m.along(b));
            let aside = Quat::from_rotation_y(if m.air { 0.0 } else { m.skew + m.swing });
            let joined = std::mem::take(&mut m.joined) && dt > 0.0;
            // ---- the feet first: the ball goes where the recorded one is, the lowest point is as high
            let mut need = 0.0f32;
            let feet: [(Vec3, Quat, Quat); 2] = std::array::from_fn(|s| {
                let side = [1.0f32, -1.0][s];
                let o = SIDE[s];
                let si = &ids.side[s];
                let (hip, ank) = (r.j[si[0]], r.j[si[2]]);
                let ball = r.j[si[3]] - ank;
                let straight = Quat::from_rotation_y(-(ball.x.atan2(ball.z)) + side * 0.05);
                let (foot, toes) = (aside * g[o + 6] * straight, aside * g[o + 7] * straight);
                let heel = Vec3::new(0.0, -ANKLE, -0.045);
                let low = (g[o + 6] * heel).y.min((g[o + 6] * (TOE * Vec3::new(-side, 1.0, 1.0))).y) + p[o + 6].y;
                let mut at = here + if m.air { flat(p[o + 7]) } else { m.bent(middle, flat(p[o + 7]), along) } * k + flat(left) * side * (half - HALF * k + 0.09 * wide.max(0.0));
                let reach = foot * ball;
                let sole = |z: f32| (foot * Vec3::new(ball.x * (z > 0.0) as u32 as f32, -ankle, z)).y;
                let high = low.max(0.0) * k - sole(-0.035).min(sole(ball.z + 0.015));
                let from = sit + turned * (hip - j0);
                let most = leg * 0.985;
                // how far the hips must come down for this leg to reach
                let short = |at: Vec2| {
                    let d = Vec3::new(at.x - reach.x, high, at.y - reach.z) - from;
                    -d.y - (most * most - flat(d).length_squared()).max(0.0).sqrt()
                };
                // held to the floor while it stands there (suspended while airborne)
                let f = &mut m.feet[s];
                let down = !m.air && (b.foot[m.at as usize] >> s & 1 == 1);
                if joined && f.last != Vec2::ZERO {
                    // another recording, a little elsewhere: what is shown goes on from where it was
                    let d = f.last + f.pace * dt - at;
                    if d.length_squared() < 0.25 {
                        f.left.x += Vec3::new(d.x, 0.0, d.y);
                    }
                    f.last = at - f.pace * dt;
                    if f.held {
                        f.far = f.far.max(0.12);
                    }
                }
                let speed = if dt > 0.0 { (at - f.last) / dt } else { Vec2::ZERO };
                (f.last, f.pace) = (at, speed);
                f.left.fade(0.1, dt);
                if down && !f.was {
                    (f.held, f.at, f.far) = (true, at + flat(f.left.x), 0.0);
                }
                let max_f = 0.12 + f.far;
                if f.held && (!down || f.at.distance_squared(at) > max_f * max_f || short(f.at) > short(at).max(0.0) + 0.03) {
                    f.held = false;
                    let (x, v) = (f.at - at, if f.far > 0.2 { Vec2::ZERO } else { -speed });
                    f.left = Ease { x: Vec3::new(x.x, 0.0, x.y), v: Vec3::new(v.x, 0.0, v.y) };
                }
                f.was = down;
                at = if f.held { f.at } else { at + flat(f.left.x) };
                if m.feet[s].held {
                    need = need.max(short(at));
                }
                (Vec3::new(at.x - reach.x, high, at.y - reach.z), foot, toes)
            });
            let _ = way_q;
            let want_sunk = if m.air { 0.0 } else { need.clamp(0.006, 0.06) };
            m.sunk += (want_sunk - m.sunk) * if m.hold { 0.0 } else if dt > 0.0 { 1.0 - (-dt * 20.0).exp() } else { 1.0 };
            // the weight on one leg: the hips go over it and sink a little, the feet stay
            let sit = sit - Vec3::Y * (m.sunk + shift.abs() * 0.22) + left * shift;
            let loose_base = 0.5 * ((m.v.length() - 1.6) * (1.0 / 2.4)).clamp(0.0, 1.0);
            let fist = loose_base + (1.15 - loose_base) * m.guard.w;
            for s in 0..2 {
                let side = [1.0f32, -1.0][s];
                let o = SIDE[s];
                let si = &ids.side[s];
                let (to, foot, toes) = feet[s];
                let (hip, kne, ank) = (r.j[si[0]], r.j[si[1]], r.j[si[2]]);
                // ---- the leg: turned as recorded, then bent so that it ends at the foot
                let th = g[o + 4] * arc(kne - hip, -Vec3::Y);
                let sh = g[o + 5] * arc(ank - kne, -Vec3::Y);
                let from = sit + turned * (hip - j0);
                let (u, v) = (th * (kne - hip), sh * (ank - kne));
                let (l1, l2) = (u.length(), v.length());
                let gap = to - from;
                // a leg comes to its full length slowly, or the knee would snap
                let l12 = l1 + l2;
                let inv_l12 = 1.0 / l12;
                let gl_raw = gap.length();
                let line = gap * (1.0 / gl_raw.max(1e-6));
                let full = gl_raw * inv_l12;
                let gl = l12 * if full > 0.98 { 0.98 + 0.018 * (1.0 - ((0.98 - full) * (1.0 / 0.018)).exp()) } else { full.max(0.2) };
                let gap = line * gl;
                m.reach = m.reach.max((full - gl * inv_l12) * l12 * m.feet[s].held as u32 as f32);
                let uv_n = (u + v).normalize();
                let front = (u.reject_from(uv_n) + (g[o + 4] * Vec3::Z).reject_from(uv_n) * 0.03).normalize();
                let front = (arc(u + v, gap) * front).reject_from(line).normalize();
                let along = (l1 * l1 - l2 * l2 + gl * gl) * (0.5 / gl);
                let knee = line * along + front * (l1 * l1 - along * along).max(0.0).sqrt();
                let th = arc(u, knee) * th;
                let sh = arc(v, gap - knee) * sh;
                want[si[0]] = Some(untwist(turned, th, kne - hip, 0.4));
                want[si[4]] = Some(th);
                want[si[1]] = Some(sh);
                want[si[2]] = Some(foot);
                for &q in &self.toes[s] {
                    want[q] = Some(toes);
                }
                // ---- the arm: every bone points where the recorded one does; heavy people hold it farther out
                let collar = bent(0.83) * g[o] * Quat::from_rotation_x(-b.calm[5]);
                want[si[5]] = Some(collar);
                let (sho, elb, wri) = (r.j[si[6]], r.j[si[7]], r.j[si[8]]);
                let hb = &self.hand[s];
                let hinge = (elb - sho).cross(wri - elb); // the elbow bends about this; recorded about the upright axis
                let up = fit(elb - sho, hinge, Vec3::X * side, -Vec3::Y * side);
                let fore = fit(wri - elb, hinge, Vec3::X * side, -Vec3::Y * side);
                let hand = fit(r.j[hb[7]] - wri, r.j[hb[4]] - r.j[hb[13]], Vec3::new(side * 0.0945, 0.0075, -0.0035), Vec3::new(side * 0.0128, -0.0011, 0.0604));
                let hang = (-(chest_inv * (g[o + 1] * Vec3::X * side)).y).clamp(0.0, 1.0);
                let out_k = side * hang * 0.42 * (wide + 0.13).max(0.0);
                let out = |q: f32| Quat::from_axis_angle(chest_z, q * out_k);
                let upper = out(1.0) * g[o + 1] * up;
                let lower = out(0.45) * g[o + 2] * fore;
                let palm = out(0.45) * g[o + 3] * hand;
                // arms that swing less or more: what the upper arm goes ahead or behind of hanging, and all that hangs on it
                let along = upper * (elb - sho).normalize_or_zero();
                let ahead = along.dot(fwd_axis).atan2(-along.y);
                let more = Quat::from_axis_angle(across, ahead * (1.0 - held.swing * (1.0 - 0.85 * held.load * (s == 1) as u32 as f32)) * (1.0 - still) * (1.0 - m.guard.w));
                let (upper, lower, palm) = (more * upper, more * lower, more * palm);
                want[si[6]] = Some(untwist(collar, upper, elb - sho, 0.4));
                want[si[9]] = Some(upper);
                want[si[7]] = Some(lower);
                want[hb[0]] = Some(lower * Quat::IDENTITY.slerp(twist(lower.inverse() * palm, wri - elb), 0.55));
                want[si[8]] = Some(palm);
                self.fingers(r, s, fist, l); // fists
            }
            if let Some(at) = m.pin {
                m.base = at - here;
            }
            let mut o = Pose { r: vec![Quat::IDENTITY; n], t: vec![Vec3::ZERO; n], blink };
            for (i, q) in d.bones.iter().enumerate() {
                if q.parent == usize::MAX {
                    o.r[i] = want[i].unwrap_or(Quat::IDENTITY);
                    o.t[i] = sit + Vec3::new(m.base.x, 0.0, m.base.y);
                } else {
                    o.r[i] = want[i].unwrap_or(o.r[q.parent] * l[i]).normalize();
                    o.t[i] = o.t[q.parent] + o.r[q.parent] * (r.j[i] - r.j[q.parent]);
                }
            }
            o
        })
    }
}

#[cfg(test)]
mod cut_tests {
    use super::*;

    #[test]
    fn weight_goes_into_a_start_and_against_a_stop() {
        let run = |mut at: f32, push: f32, secs: f32| {
            for _ in 0..(secs * 60.0) as usize {
                at = super::heave(at, push, 1.0 / 60.0);
            }
            at
        };
        let (off, on, halt) = (run(0.0, 4.0, 0.25), run(0.1, 0.0, 0.6), run(0.0, -5.0, 0.25));
        assert!(off > 0.06 && off < 0.121, "{off}"); // forward
        assert!(on.abs() < 0.01, "{on}"); // upright again at an even pace
        assert!(halt < -0.06, "{halt}"); // back
        // a jerk in the numbers throws nobody over, and one frame of it hardly shows
        assert!(run(0.0, 1e4, 2.0) <= 0.12 && super::heave(0.0, 1e4, 1.0 / 60.0) < 0.02);
    }

    #[test]
    fn cut_off_recordings_are_refused_not_a_crash() {
        let dir = std::env::temp_dir().join(format!("treeworld-cut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("motion.bin");
        let mut b = b"MOTN".to_vec();
        for n in [1u32, 100, N as u32, 8] {
            b.extend(n.to_le_bytes());
        }
        b.extend(b"idle|100"); // the names, then nothing of the frames
        std::fs::write(&file, &b).unwrap();
        // the looks-around lie beside it, cut off too
        let mut a = b"AIMO".to_vec();
        for n in [1u32, 2, 9, N as u32] {
            a.extend(n.to_le_bytes());
        }
        a.extend([0u8; 7]);
        std::fs::write(dir.join("aim_offsets.bin"), &a).unwrap();
        assert!(Bank::load(file.to_str().unwrap()).is_none());
        assert!(super::AimGrid::load(dir.join("aim_offsets.bin").to_str().unwrap()).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
