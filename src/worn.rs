// A bag on the back: where it sits, and how its straps run over shoulder, chest and ribs. Both are found once, on the body as it stands with what it
// wears: a strap is a string pulled tight round it. From then on the bones carry the strap along as they carry the skin under it (bags.rs).
use super::{Form, Kind, Scene};
use crate::human::{Pose, Rest};
use glam::{Quat, Vec3};
use std::f32::consts::PI;

const NODES: usize = 46;
struct Node {
    p: Vec3,
    n: Vec3,
    bones: ([u8; 4], [f32; 4]),
    over: Vec<(usize, usize)>, // the cloth that lies there: which piece, which point
}
pub struct Fit {
    pub mirrored: bool, // the long strap over the right shoulder instead of the left
    spin: Quat,         // a sack may be turned about itself: its rope comes round the other side
    top: usize,         // the point of the long strap on the shoulder
    hold: usize,        // and where the hand that lays it there has it: a little in front
    key: (u32, usize),
    p: Vec3, // the bag on the body as it stands
    q: Quat,
    com: Vec3,
    bones: [usize; 2], // the back it lies on, above and below
    straps: Vec<(usize, Vec<Node>)>,
    touch: Vec<(Vec3, Result<usize, (usize, usize)>)>, // where it lies against them: a place on the bag, the skin or cloth there
}
struct Skin {
    p: Vec3,
    n: Vec3,
    of: Result<usize, (usize, usize)>, // a point of the body, or of a piece of clothing
}
pub fn key(s: &Scene) -> (u32, usize) {
    (s.made, s.cloth.pieces.iter().map(|p| p.rest.len()).sum())
}
// the trunk and what is worn on it
fn trunk(s: &Scene, sho: Vec3, hip: Vec3, mid: f32) -> Vec<Skin> {
    let is: Vec<bool> = s.d.bones.iter().map(|b| ["root", "spine", "pelvis", "clavicle", "breast", "neck01", "upperleg01"].iter().any(|n| b.name.starts_with(n))).collect();
    let mut o: Vec<Skin> = (0..s.d.nb).filter(|v| s.rest.p[*v].y > hip.y - 0.12 && is[s.d.bone_of(*v)]).map(|v| Skin { p: s.rest.p[v], n: s.rest.n[v], of: Ok(v) }).collect();
    for (i, w) in s.cloth.pieces.iter().enumerate() {
        for (k, (p, n)) in w.rest.iter().zip(&w.rest_n).enumerate() {
            // (not the inner side of a sleeve)
            let out = n.x * p.x + n.z * (p.z - mid) > 0.0 || n.y > 0.5;
            if out && p.x.abs() < sho.x * 0.97 && (hip.y - 0.12..sho.y + 0.14).contains(&p.y) {
                o.push(Skin { p: *p, n: *n, of: Err((i, k)) });
            }
        }
    }
    o
}
// as low on the back as this kind is worn, lying against it with as little air as it can
fn seat(form: &Form, kind: Kind, over: f32, skin: &[Skin], sho: Vec3, hip: Vec3, mid: f32) -> (Vec3, Quat) {
    let top = kind.spec().top;
    let (tilt, low) = match kind { Kind::Pack => (0.0, sho.y + 0.02 - top), Kind::Sling => (0.20 * over, hip.y + 0.11), Kind::Duffle => (-0.34 * over, hip.y + 0.15) };
    let panel: Vec<Vec3> = [-0.85f32, -0.5, 0.0, 0.5, 0.85].iter().flat_map(|x| (0..6).map(move |j| (*x, 0.25 + 0.14 * j as f32))).map(|(x, v)| form.on(x, -1.0, v)).collect();
    let c = Vec3::Y * top * 0.5;
    let mut best = (f32::MAX, Vec3::ZERO, Quat::IDENTITY);
    for i in -3..=6 {
        let pitch = i as f32 * 0.05;
        let q = Quat::from_rotation_y(PI) * Quat::from_rotation_z(tilt) * Quat::from_rotation_x(pitch);
        let gaps: Vec<f32> = panel.iter().filter_map(|p| {
            let w = q * (*p - c) + Vec3::Y * (low + top * 0.5);
            let z = skin.iter().filter(|s| s.p.z < mid && (s.p.x - w.x).abs() < 0.035 && (s.p.y - w.y).abs() < 0.03).map(|s| s.p.z).fold(f32::MAX, f32::min);
            (z < f32::MAX).then_some(z - w.z)
        }).collect();
        let z = gaps.iter().copied().fold(0.5, f32::min);
        let air = gaps.iter().map(|g| g - z).sum::<f32>() / gaps.len().max(1) as f32 + 0.04 * pitch.abs();
        if air < best.0 {
            best = (air, Vec3::new(0.0, low + top * 0.5, z - 0.002) - q * c, q);
        }
    }
    (best.1, best.2)
}
// a string pulled tight round it, `off` above what it lies on. `tie` holds points to the side where a strap stays by itself
fn taut(skin: &[Skin], way: &[Vec3], tie: &dyn Fn(f32, &mut Vec3), off: f32) -> Vec<(Vec3, Vec3)> {
    let mut far = vec![0.0f32];
    way.windows(2).for_each(|q| far.push(far.last().unwrap() + q[0].distance(q[1])));
    let all = *far.last().unwrap();
    let mut p: Vec<Vec3> = (0..NODES).map(|i| {
        let x = all * i as f32 / (NODES - 1) as f32;
        let j = far.iter().rposition(|f| *f <= x).unwrap_or(0).min(way.len() - 2);
        way[j].lerp(way[j + 1], ((x - far[j]) / (far[j + 1] - far[j]).max(1e-4)).clamp(0.0, 1.0))
    }).collect();
    let mut n = vec![Vec3::Y; NODES];
    let mut near: Vec<Vec<usize>> = vec![vec![]; NODES];
    const TURNS: usize = 360;
    for t in 0..TURNS {
        if t % 8 == 0 {
            for i in 1..NODES - 1 {
                near[i] = (0..skin.len()).filter(|k| skin[*k].p.distance_squared(p[i]) < 0.075 * 0.075).collect();
            }
        }
        if t + 12 < TURNS {
            let old = p.clone();
            for i in 1..NODES - 1 {
                p[i] = old[i].lerp((old[i - 1] + old[i + 1]) * 0.5, 0.6);
                tie(i as f32 / (NODES - 1) as f32, &mut p[i]);
            }
        }
        for i in 1..NODES - 1 {
            let mut l: Vec<(f32, usize)> = near[i].iter().map(|k| (skin[*k].p.distance_squared(p[i]), *k)).collect();
            if l.is_empty() {
                continue;
            }
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            l.truncate(5);
            let (mut m, mut d, mut all) = (Vec3::ZERO, 0.0f32, 0.0);
            for (e, k) in &l {
                let w = 1.0 / (e + 1e-5);
                m += skin[*k].n * w;
                d += (p[i] - skin[*k].p).dot(skin[*k].n) * w;
                all += w;
            }
            n[i] = m.normalize_or(n[i]);
            p[i] += n[i] * (off - d / all).clamp(0.0, 0.02);
        }
    }
    (n[0], n[NODES - 1]) = (n[1], n[NODES - 2]);
    p.into_iter().zip(n).collect()
}
impl Fit {
    pub fn new(s: &Scene, form: &Form, mirrored: bool) -> Fit {
        // 1: over the left shoulder
        let over = if mirrored { -1.0f32 } else { 1.0 };
        let kind = form.kind;
        let j = |n: &str| s.rest.j[s.d.bone(n)];
        let (sho, hip, mid) = (j("upperarm01.L"), j("upperleg01.L"), j("spine03").z);
        let skin = trunk(s, sho, hip, mid);
        let (p, q) = seat(form, kind, over, &skin, sho, hip, mid);
        // the rope's lower corner comes out on the side away from that shoulder
        let spin = if kind == Kind::Sling && over > 0.0 { Quat::from_rotation_y(-0.713) } else { Quat::IDENTITY };
        let ends: Vec<(Vec3, Vec3)> = form.ends().iter().map(|e| (spin * e.0, spin * e.1)).collect();
        let touch = (0..42).filter_map(|i| {
            let a = form.on([-0.9f32, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9][i % 7], -1.0, 0.15 + 0.14 * (i / 7) as f32);
            let w = p + q * a;
            skin.iter().filter(|k| k.n.z < -0.2).min_by(|a, b| a.p.distance_squared(w).total_cmp(&b.p.distance_squared(w))).filter(|k| k.p.distance(w) < 0.10).map(|k| (spin.inverse() * a, k.of))
        }).collect();
        // the furthest of the skin near a place, some way
        let most = |x: f32, y: Option<f32>, f: &dyn Fn(Vec3) -> f32| skin.iter().filter(|k| if let Some(y) = y { (k.p.y - y).abs() < 0.025 && (x.is_nan() || (k.p.x - x).abs() < 0.03) } else { (k.p.x - x).abs() < 0.02 }).map(|k| k.p).max_by(|a, b| f(*a).total_cmp(&f(*b)));
        let top = |x: f32| most(x, None, &|p| p.y).unwrap_or(Vec3::new(x, sho.y + 0.05, sho.z)) + Vec3::Y * 0.02;
        let front = |x: f32, y: f32| most(x, Some(y), &|p| p.z).unwrap_or(Vec3::new(x, y, sho.z + 0.12)) + Vec3::Z * 0.02;
        let side = |s: f32, y: f32| most(f32::NAN, Some(y), &|p| p.x * s).unwrap_or(Vec3::new(s * 0.14, y, sho.z)) + Vec3::X * s * 0.02;
        let mut straps: Vec<(usize, Vec<Node>)> = vec![];
        for i in match kind { Kind::Pack => vec![1, 2], Kind::Duffle => vec![2], Kind::Sling => vec![0] } {
            let (mut a, mut b) = (p + q * ends[i].0, p + q * ends[i].1);
            let turned = kind == Kind::Duffle && mirrored;
            if turned {
                std::mem::swap(&mut a, &mut b);
            }
            let line = if kind == Kind::Pack {
                let d = a.x.signum();
                let (x0, x1, y) = (d * sho.x * 0.56, d * sho.x * 0.64, sho.y - 0.24);
                // down the front it stays out from the neck, then it goes back under the arm
                let way = [a, top(x0), front(x1, sho.y - 0.10), side(d, y), b];
                taut(&skin, &way, &|u, p| if (0.16..0.52).contains(&u) { p.x += (x0 + (x1 - x0) * ((u - 0.16) / 0.36) - p.x) * 0.5 }, 0.012)
            } else {
                // over one shoulder and across
                let d = over;
                let x0 = d * sho.x * if kind == Kind::Duffle { 0.50 } else { 0.46 };
                let way = [a, top(x0), front(d * 0.02, sho.y - 0.17), side(-d, b.y + 0.05), b];
                let (at, all) = (a.distance(way[1]), way.windows(2).map(|q| q[0].distance(q[1])).sum::<f32>());
                let u0 = at / all;
                taut(&skin, &way, &move |u, p| if (u - u0).abs() < 0.05 { p.x += (x0 - p.x) * 0.5 }, if kind == Kind::Duffle { 0.007 } else { 0.009 })
            };
            let mut line = line;
            if turned {
                line.reverse();
            }
            straps.push((i, line.into_iter().map(|(p, n)| {
                let far = |k: &&Skin| k.p.distance_squared(p);
                let v = skin.iter().filter(|k| k.of.is_ok()).min_by(|a, b| far(a).total_cmp(&far(b))).and_then(|k| k.of.ok()).unwrap_or(0);
                let mut l: Vec<(f32, (usize, usize))> = skin.iter().filter_map(|k| k.of.err().map(|e| (k.p.distance_squared(p), e))).filter(|k| k.0 < 0.045 * 0.045).collect();
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                Node { p, n, bones: s.d.hung(v), over: l.into_iter().take(6).map(|k| k.1).collect() }
            }).collect()));
        }
        let top = straps.last().map_or(0, |l| (3..l.1.len() - 3).max_by(|a, b| l.1[*a].p.y.total_cmp(&l.1[*b].p.y)).unwrap_or(15));
        let hold = if kind == Kind::Duffle { if mirrored { top.saturating_sub(5).max(3) } else { top + 5 } } else { top };
        let hold = straps.last().map_or(0, |l| hold.min(l.1.len() - 4));
        Fit { mirrored, spin, top, hold, key: key(s), p, q: q * spin, com: kind.spec().com, bones: match kind { Kind::Duffle => ["spine02", "spine05"], _ => ["spine01", "spine04"] }.map(|n| s.d.bone(n)), straps, touch }
    }
    pub fn fits(&self, s: &Scene) -> bool {
        self.key == key(s)
    }
    // where the bag belongs on this back, as it is bent now
    pub fn place(&self, r: &Rest, pose: &Pose) -> (Vec3, Quat) {
        let c = self.p + self.q * self.com;
        let [a, b] = self.bones;
        let at = (pose.r[a] * (c - r.j[a]) + pose.t[a]).lerp(pose.r[b] * (c - r.j[b]) + pose.t[b], 0.45);
        let q = pose.r[a].slerp(pose.r[b], 0.45) * self.q;
        (at - q * self.com, q)
    }
    // which way the body is from a bag that lies there
    pub fn body(&self, q: Quat) -> Vec3 {
        q * self.spin.inverse() * Vec3::NEG_Z
    }
    // which end of the long strap goes down behind them: the points before its top, or the ones after it
    pub fn top(&self) -> (usize, bool) {
        (self.hold, self.mirrored && self.straps.last().is_some_and(|s| s.0 == 2))
    }
    pub fn crest(&self) -> usize {
        self.top
    }
    // where the long strap lies on the shoulder, and which way is off it
    pub fn crown(&self, r: &Rest, pose: &Pose) -> (Vec3, Vec3) {
        let Some(d) = self.straps.last().map(|s| &s.1[self.hold]) else { return (Vec3::ZERO, Vec3::Y) };
        let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
        for x in 0..4 {
            let (b, w) = (d.bones.0[x] as usize, d.bones.1[x]);
            p += (pose.r[b] * (d.p - r.j[b]) + pose.t[b]) * w;
            n += pose.r[b] * d.n * w;
        }
        (p, n.normalize_or(Vec3::Y))
    }
    // pushed off by a back that bends and hips that turn
    pub fn clear(&self, s: &Scene, (at, q): (Vec3, Quat)) -> (Vec3, Quat) {
        let out = -self.body(q);
        let far = self.touch.iter().filter_map(|(a, of)| {
            let x = match of { Ok(v) => s.body.get(*v), Err((g, v)) => s.cloth.pieces.get(*g).and_then(|g| g.sim.x.get(*v)) }?;
            Some((*x - (at + q * *a)).dot(out))
        }).fold(0.0, f32::max);
        (at + out * far.min(0.08), q)
    }
    // every strap as it lies on them now: places, and which way is off the skin. `at`, `rot`: the bag, which may lag behind its place
    pub fn lie(&self, s: &Scene, at: Vec3, rot: Quat, ends: &[(Vec3, Vec3)]) -> Vec<(usize, Vec<(Vec3, Vec3)>)> {
        let (r, pose) = (&s.rest, &s.pose);
        let (bp, bq) = self.place(r, pose);
        self.straps.iter().map(|(i, nodes)| {
            let mut push = vec![0.0f32; nodes.len()];
            let mut o: Vec<(Vec3, Vec3)> = nodes.iter().enumerate().map(|(k, d)| {
                let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
                for x in 0..4 {
                    let (b, w) = (d.bones.0[x] as usize, d.bones.1[x]);
                    if w > 0.0 {
                        p += (pose.r[b] * (d.p - r.j[b]) + pose.t[b]) * w;
                        n += pose.r[b] * d.n * w;
                    }
                }
                let n = n.normalize_or(Vec3::Y);
                // cloth moves on the skin: the strap stays on top of it
                for (g, v) in &d.over {
                    if let Some(x) = s.cloth.pieces.get(*g).and_then(|g| g.sim.x.get(*v)) {
                        push[k] = push[k].max((*x - p).dot(n) + 0.005).min(0.05);
                    }
                }
                (p, n)
            }).collect();
            let last = o.len() - 1;
            let (d0, d1) = (at + rot * ends[*i].0 - (bp + bq * ends[*i].0), at + rot * ends[*i].1 - (bp + bq * ends[*i].1));
            for k in 0..=last {
                let p = push[k].max(push[k.saturating_sub(1)] * 0.7).max(push[(k + 1).min(last)] * 0.7);
                let w = |k: usize| (1.0 - k as f32 / 9.0).max(0.0);
                // a bag that swings takes the ends along, but not into the body
                let d = d0 * w(k) * w(k) + d1 * w(last - k) * w(last - k);
                o[k].0 = o[k].0 + o[k].1 * (p - d.dot(o[k].1).min(0.0)) + d;
            }
            (o[0].0, o[last].0) = (at + rot * ends[*i].0, at + rot * ends[*i].1);
            (*i, o)
        }).collect()
    }
}
