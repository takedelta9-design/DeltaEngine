//! What soft tissue touches. An arm against the ribs, the belly on the lap, one thigh against the other, a chair, the ground: flesh gives
//! way there, as far as there is any. What is pushed in on one side comes out beside it, and a dent takes a moment to fill again.
//!
//!   shapes   thighs, calves, upper arms, forearms, hands and the trunk, as `Limb`s of this body (hang.rs)
//!   pairs    which part of the tissue can meet which of them. As far as they are in each other in the body as modelled does not count
//!   dents    worked out once a picture from the pose alone, so nothing can start to shake. The springs of `Soft` pull towards the dented
//!            skin, so a knock still runs through the tissue as a wave
use super::{Data, Pose, Rest};
use crate::creator::cloth::hang::Limb;
use glam::{Mat3, Quat, Vec3};

const PAIRS: usize = 7;
// a chair or a bed: a block that stands still
#[derive(Clone, Copy)]
pub struct Block {
    pub at: Vec3,         // the middle of its upper side
    pub way: Vec3,        // level: sitting, where they look
    pub span: (f32, f32), // how far it goes that way
    pub half: f32,        // and to both sides
}
#[derive(Clone, Copy, Default)]
pub struct Around {
    pub block: Option<Block>,
    pub ground: Option<(Vec3, Vec3)>, // of somebody who kneels or lies: a place of it, and which way is up there
    pub gap: f32, // what is worn between one part of the body and another
}
pub struct Touch {
    limbs: Vec<Limb>,
    pairs: [Vec<(usize, f32)>; 12], // for every region and side: which limb, and how much of the way this side gives
    names: Vec<&'static str>,
    already: Vec<[f32; PAIRS]>,     // how deep each point is in each of them in the body as modelled
    pub most: Vec<f32>,             // how far each point can be pressed, metres
    slow: Vec<f32>,                 // seconds until a dent has filled again
    dent: Vec<Vec3>,                // now, turning with the bone
    want: Vec<Vec3>,
    next: Vec<Vec3>,
    hit: Vec<bool>,
    any: bool,
}
impl Touch {
    // v: the points of the tissue, region: which part each belongs to (twice `SOFT`, and one more on the right), most: see above
    pub fn new(d: &Data, r: &Rest, v: &[u32], region: &[u8], most: Vec<f32>) -> Touch {
        let mut limbs = vec![];
        let part = |names: &[&str], e: &str| -> Vec<Vec3> {
            (0..d.nb).filter(|v| { let n = d.bones[d.bone_of(*v)].name.as_str(); n.ends_with(e) && names.iter().any(|s| n.starts_with(s)) }).map(|v| r.p[v]).collect()
        };
        let mut index = [usize::MAX; 11];
        let mut called = vec![];
        // the right side is where x is less than nothing
        let ends = if r.j[d.bone("upperleg01.L")].x > 0.0 { [".L", ".R"] } else { [".R", ".L"] };
        for (s, e) in ends.iter().enumerate() {
            let b = |n: &str| d.bone(&format!("{n}{e}"));
            let mut add = |k: usize, bone: usize, to: Vec3, front: Vec3, from: f32, names: &[&str]| {
                let at = r.j[bone];
                let len = at.distance(to);
                if let Some(l) = Limb::new(bone, at, at, to, front, Some((len * from, if k < 2 { len * 0.88 } else { len })), [false, true], &part(names, e)) {
                    index[s * 5 + k] = limbs.len();
                    called.push(["thigh", "calf", "upper arm", "forearm", "hand"][k]);
                    limbs.push(l);
                }
            };
            add(0, b("upperleg01"), r.j[b("lowerleg01")], Vec3::Z, 0.20, &["upperleg"]);
            add(1, b("lowerleg01"), r.j[b("foot")], Vec3::Z, 0.14, &["lowerleg"]);
            add(2, b("upperarm01"), r.j[b("lowerarm01")], Vec3::Z, 0.35, &["upperarm"]);
            add(3, b("lowerarm01"), r.j[b("wrist")], Vec3::Z, 0.0, &["lowerarm"]);
            let palm = r.j[b("wrist")] + (r.j[b("finger3-1")] - r.j[b("wrist")]) * 1.5;
            add(4, b("wrist"), palm, Vec3::Z, 0.0, &["wrist", "metacarpal"]);
        }
        // (from the armpits down: higher up the arms belong to it)
        let low = r.j[d.bone("spine05")];
        let high = Vec3::new(low.x, r.j[d.bone("upperarm01.L")].y - 0.05 * r.height, low.z);
        let trunk: Vec<Vec3> = part(&["spine", "root", "pelvis", "breast"], "").into_iter().filter(|p| p.y < high.y + 0.02).collect();
        if let Some(l) = Limb::new(d.bone("spine03"), r.j[d.bone("spine03")], high, low, Vec3::Z, Some((0.0, high.distance(low))), [false; 2], &trunk) {
            index[10] = limbs.len();
            called.push("trunk");
            limbs.push(l);
        }
        let pairs: [Vec<(usize, f32)>; 12] = std::array::from_fn(|k| {
            let (own, other) = (k % 2 * 5, (1 - k % 2) * 5);
            let l: &[(usize, f32)] = match k / 2 {
                0 => &[(0, 0.6), (5, 0.6), (own + 3, 1.0), (other + 3, 1.0), (own + 4, 1.0), (other + 4, 1.0)],
                1 => &[(own + 1, 1.0), (other + 1, 1.0), (own + 4, 1.0), (other + 4, 1.0)],
                2 => &[(own + 2, 0.5), (own + 3, 1.0), (other + 3, 1.0), (own + 4, 1.0), (other + 4, 1.0)],
                3 => &[(other, 0.5), (own + 1, 0.5), (other + 1, 0.5), (own + 3, 1.0), (other + 3, 1.0), (own + 4, 1.0), (other + 4, 1.0)],
                4 => &[(10, 0.5)],
                _ => &[(own, 0.5), (other, 0.5), (other + 1, 0.5)],
            };
            l.iter().filter(|q| index[q.0] < limbs.len()).map(|q| (index[q.0], q.1)).collect()
        });
        let n = v.len();
        let slow = v.iter().map(|v| 0.09 + 1.6 * r.fat[*v as usize].min(0.10)).collect();
        let mut t = Touch { limbs, pairs, names: called, already: vec![[0.0; PAIRS]; n], most, slow, dent: vec![Vec3::ZERO; n], want: vec![Vec3::ZERO; n], next: vec![Vec3::ZERO; n], hit: vec![false; n], any: false };
        let modelled = t.stands(|b| (r.j[b], Quat::IDENTITY));
        for i in 0..n {
            for (k, (l, _)) in t.pairs[region[i] as usize].iter().enumerate() {
                let (at, q) = modelled[*l];
                t.already[i][k] = t.limbs[*l].near(q.inverse() * (r.p[v[i] as usize] - at), 0.0).map_or(0.0, |n| n.1);
            }
        }
        t
    }
    fn stands(&self, bone: impl Fn(usize) -> (Vec3, Quat)) -> Vec<(Vec3, Quat)> {
        self.limbs.iter().map(|l| {
            let (at, q) = bone(l.bone);
            (at + q * l.off, q * Quat::from_mat3(&Mat3::from_cols(l.side[0], l.axis, l.side[1])))
        }).collect()
    }
    // How a point has to move to get out of everything it is in; nothing if it is free. x: where it is, n: which way the skin faces
    fn push(&self, i: usize, region: usize, x: Vec3, n: Vec3, stands: &[(Vec3, Quat)], round: &Around) -> Vec3 {
        self.push_of(i, region, x, n, stands, round, usize::MAX - 1)
    }
    #[allow(clippy::too_many_arguments)]
    fn push_of(&self, i: usize, region: usize, x: Vec3, n: Vec3, stands: &[(Vec3, Quat)], round: &Around, only: usize) -> Vec3 {
        let mut push = Vec3::ZERO;
        let mut out = |way: Vec3, deep: f32| push += way * (deep - push.dot(way).max(0.0)).max(0.0);
        for (k, (l, share)) in self.pairs[region].iter().enumerate() {
            if only != usize::MAX - 1 && only != k { continue }
            let (at, q) = stands[*l];
            let (p, limb) = (q.inverse() * (x - at), &self.limbs[*l]);
            let Some((way, deep)) = limb.near(p, round.gap) else { continue };
            // (it does not begin all at once: towards the joint it is one with the rest of the body)
            let deep = (deep - self.already[i][k]) * ((p.y - limb.span.0) / 0.05).min(1.0);
            if deep <= 0.0 {
                continue;
            }
            // flesh goes in, never out: where the limb is under the skin altogether, the skin goes in as far as it can
            let way = q * way;
            let a = way.dot(n);
            if a > 0.2 { out(-n, (deep + 0.03) * share) } else { out((way - n * a.max(0.0)).normalize_or(-n), deep * share) }
        }
        if let Some(b) = &round.block {
            let d = x - b.at;
            let ahead = d.dot(b.way);
            if d.y < 0.0 && d.y > -0.20 && ahead > b.span.0 && ahead < b.span.1 && d.dot(Vec3::Y.cross(b.way)).abs() < b.half {
                out(Vec3::Y, -d.y);
            }
        }
        if let Some((at, up)) = round.ground {
            let deep = (at - x).dot(up);
            if deep > 0.0 && deep < 0.12 {
                out(up, deep);
            }
        }
        push
    }
    // The dents of this picture, added to where the skeleton puts the skin. turn: of the bone of every point
    #[allow(clippy::too_many_arguments)]
    pub fn press(&mut self, region: &[u8], link: &[[u32; 6]], x: &mut [Vec3], nrm: &[Vec3], turn: &[Quat], pose: &Pose, round: &Around, dt: f32) {
        let n = x.len();
        let stands = self.stands(|b| (pose.t[b], pose.r[b]));
        let mut touched = false;
        for i in 0..n {
            let p = self.push(i, region[i] as usize, x[i], nrm[i], &stands, round);
            let l = p.length();
            self.hit[i] = l > 1e-5;
            touched |= self.hit[i];
            self.want[i] = if self.hit[i] { p * (1.0 + (l / self.most[i].max(1e-4)).powi(4)).powf(-0.25) } else { Vec3::ZERO };
        }
        if !touched && !self.any {
            return;
        }
        if touched {
            // the skin beside it is drawn along
            for _ in 0..5 {
                for i in 0..n {
                    self.next[i] = if self.hit[i] { self.want[i] } else {
                        let l = link[i].iter().filter(|k| **k < u32::MAX - 1);
                        let c = link[i].iter().filter(|k| **k != u32::MAX - 1).count().max(1) as f32;
                        l.map(|k| self.want[*k as usize]).sum::<Vec3>() / c * 0.92
                    };
                }
                std::mem::swap(&mut self.want, &mut self.next);
            }
            // without a crease at the edge of what touches it
            for _ in 0..2 {
                for i in 0..n {
                    let l = link[i].iter().filter(|k| **k < u32::MAX - 1);
                    let c = l.clone().count() as f32;
                    self.next[i] = if c > 0.0 { self.want[i] * 0.6 + l.map(|k| self.want[*k as usize]).sum::<Vec3>() / c * 0.4 } else { self.want[i] };
                }
                std::mem::swap(&mut self.want, &mut self.next);
            }
            // and what went in comes out round about
            let mut sum = [(0.0f32, 0.0f32); 12];
            let free = |s: &Touch, i: usize| (s.most[i] - s.want[i].length()).max(0.0);
            for i in 0..n {
                let q = &mut sum[region[i] as usize];
                q.0 -= self.want[i].dot(nrm[i]);
                q.1 += free(self, i);
            }
            for i in 0..n {
                let q = sum[region[i] as usize];
                let by = free(self, i) * (0.45 * q.0.max(0.0) / q.1.max(1e-4)).min(0.5);
                self.want[i] += nrm[i] * by;
            }
        }
        let mut most = 0.0f32;
        for i in 0..n {
            let want = turn[i].inverse() * self.want[i];
            let d = &mut self.dent[i];
            let k = if dt <= 0.0 { 1.0 } else if want.length_squared() >= d.length_squared() { 1.0 - (-dt * 32.0).exp() } else { 1.0 - (-dt / self.slow[i]).exp() };
            *d = d.lerp(want, k);
            most = most.max(d.length_squared());
            x[i] += turn[i] * *d;
        }
        self.any = most > 1e-9;
    }
    pub fn carry_on(&mut self, old: &Touch) {
        if old.dent.len() == self.dent.len() {
            self.dent.copy_from_slice(&old.dent);
            self.any = old.any;
        }
    }
    pub fn who(&self, region: &[u8], x: &[Vec3], nrm: &[Vec3], turn: &[Quat], pose: &Pose, round: &Around) -> String {
        let stands = self.stands(|b| (pose.t[b], pose.r[b]));
        let mut o: std::collections::BTreeMap<(&str, &str), (usize, f32)> = Default::default();
        for i in 0..x.len() {
            let p = x[i] - turn[i] * self.dent[i];
            let name = super::SOFT[region[i] as usize / 2];
            let all = &self.pairs[region[i] as usize];
            for k in 0..=all.len() {
                let deep = if k == all.len() {
                    let none = self.push_of(i, region[i] as usize, p, nrm[i], &stands, round, usize::MAX);
                    none.length()
                } else {
                    self.push_of(i, region[i] as usize, p, nrm[i], &stands, &Around { gap: round.gap, ..Default::default() }, k).length()
                };
                if deep > 1e-4 {
                    let q = o.entry((name, if k == all.len() { "seat or ground" } else { self.names[all[k].0] })).or_default();
                    *q = (q.0 + 1, q.1.max(deep));
                }
            }
        }
        o.iter().map(|((a, b), (n, d))| format!("{a} in {b} {:.0} mm ({n})", d * 1000.0)).collect::<Vec<_>>().join(", ")
    }
    // For whoever measures: in each part, how far something is in it at most, how deep the deepest dent is, how far it is in it still, metres,
    // and how many points are touched. x: with the dents
    pub fn left(&self, region: &[u8], x: &[Vec3], nrm: &[Vec3], turn: &[Quat], pose: &Pose, round: &Around) -> [(f32, f32, f32, usize); 6] {
        let stands = self.stands(|b| (pose.t[b], pose.r[b]));
        let mut o = [(0.0f32, 0.0f32, 0.0f32, 0usize); 6];
        for i in 0..x.len() {
            let dent = turn[i] * self.dent[i];
            let k = region[i] as usize;
            let deep = |x: Vec3| self.push(i, k, x, nrm[i], &stands, round).length();
            let q = &mut o[k / 2];
            let was = deep(x[i] - dent);
            *q = (q.0.max(was), q.1.max(dent.length()), q.2.max(deep(x[i])), q.3 + (was > 1e-4) as usize);
        }
        o
    }
}
