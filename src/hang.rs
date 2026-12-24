//! Cloth that hangs: skirts, dresses and coats below the waist, aprons. It is held along its upper edge and falls from there by its own
//! weight. What is cut wider than it can hang falls into folds by itself; nothing here draws a fold.
//!   small steps  about 480 a second, each threads, bending and touch once (XPBD, Macklin et al. 2019, "Small steps in physics simulation")
//!   frame        everything is counted from the hips, so nobody can run out of their skirt. What the cloth feels of the way is how the hips
//!                gain and lose speed, and the air
//!   body         legs, feet and hips as `Limb`s: round a bone, how thick this body is there on every side. In every small step they stand
//!                where they are at that moment, between the last picture and this one, so a fast knee does not jump through
//! Not done: cloth touching itself.
use crate::human::{Data, Pose, Rest};
use glam::{Mat3, Quat, Vec3};

const RATE: f32 = 480.0;
const ROUND: usize = 16; // directions round a limb
const ALONG: usize = 10; // places along it

// ---------------------------------------------------------------- the body as cloth feels it
pub(crate) struct Limb {
    pub(crate) bone: usize,
    pub(crate) off: Vec3, // of the body as it was modelled: where the limb begins, from the joint, which way it goes, and two ways across
    pub(crate) axis: Vec3,
    pub(crate) side: [Vec3; 2],
    pub(crate) span: (f32, f32), // along the axis, from its beginning
    caps: [bool; 2],  // rounded off at its beginning, at its end. Where it is not, it is open: another one goes on there
    r: [[f32; ROUND + 1]; ALONG],
    most: f32,
}
#[derive(Clone, Copy)]
struct Stands {
    m: Mat3,
    at: Vec3,
}
// the angle of (x, z) from z in sixteenths of a turn, 0 to 16, good to a quarter of a degree
fn sixteenths(x: f32, z: f32) -> f32 {
    let (a, b) = (x.abs(), z.abs());
    let t = a.min(b) / a.max(b).max(1e-9);
    let q = t * (2.0 + 0.6952 * (1.0 - t));
    let q = if a > b { 4.0 - q } else { q };
    let q = if z < 0.0 { 8.0 - q } else { q };
    if x < 0.0 { 16.0 - q } else { q }
}
impl Limb {
    // points: the skin of it, as modelled
    pub(crate) fn new(bone: usize, joint: Vec3, from: Vec3, to: Vec3, front: Vec3, span: Option<(f32, f32)>, caps: [bool; 2], points: &[Vec3]) -> Option<Limb> {
        let axis = (to - from).normalize_or(Vec3::NEG_Y);
        let u = front.reject_from(axis).normalize_or(axis.any_orthonormal_vector());
        let side = [axis.cross(u), u];
        let along = |p: &Vec3| (*p - from).dot(axis);
        let (lo, hi) = span.unwrap_or_else(|| points.iter().map(along).fold((f32::MAX, f32::MIN), |a, s| (a.0.min(s), a.1.max(s))));
        if points.len() < 12 || hi - lo < 0.03 {
            return None;
        }
        let mut r = [[0.0f32; ROUND + 1]; ALONG];
        for p in points {
            let q = *p - from;
            let s = (q.dot(axis) - lo) / (hi - lo) * (ALONG - 1) as f32;
            if !(-0.6..=ALONG as f32 - 0.4).contains(&s) {
                continue;
            }
            let (x, z) = (q.dot(side[0]), q.dot(side[1]));
            let k = sixteenths(x, z).round() as usize % ROUND;
            let cell = &mut r[(s.round().max(0.0) as usize).min(ALONG - 1)][k];
            *cell = cell.max((x * x + z * z).sqrt());
        }
        // where no point of the skin happened to lie: from what is round it
        for row in &mut r {
            for _ in 0..ROUND {
                let was = *row;
                for k in 0..ROUND {
                    if was[k] == 0.0 {
                        let (a, b) = (was[(k + ROUND - 1) % ROUND], was[(k + 1) % ROUND]);
                        row[k] = if a > 0.0 && b > 0.0 { (a + b) * 0.5 } else { a.max(b) };
                    }
                }
            }
        }
        for k in 1..ALONG {
            if r[k][0] == 0.0 {
                r[k] = r[k - 1];
            }
        }
        for k in (0..ALONG - 1).rev() {
            if r[k][0] == 0.0 {
                r[k] = r[k + 1];
            }
        }
        let mut most = 0.0f32;
        for row in &mut r {
            row[ROUND] = row[0];
            most = row.iter().copied().fold(most, f32::max);
        }
        Some(Limb { bone, off: from - joint, axis, side, span: (lo, hi), caps, r, most })
    }
    // how far a place is off its middle line, which way that is, and how thick it is there. In its own axes: across, along, across
    pub(crate) fn near(&self, q: Vec3, gap: f32) -> Option<(Vec3, f32)> {
        let s = q.y;
        let c = s.clamp(self.span.0, self.span.1);
        if s < c && !self.caps[0] || s > c && !self.caps[1] {
            return None;
        }
        let d = Vec3::new(q.x, s - c, q.z);
        let far = d.length_squared();
        let reach = self.most + gap;
        if far >= reach * reach {
            return None;
        }
        let a = sixteenths(q.x, q.z);
        let i = (a as usize).min(ROUND - 1);
        let f = a - i as f32;
        let l = (c - self.span.0) / (self.span.1 - self.span.0) * (ALONG - 1) as f32;
        let j = (l as usize).min(ALONG - 2);
        let g = l - j as f32;
        let (r0, r1) = (&self.r[j], &self.r[j + 1]);
        let r = (r0[i] * (1.0 - f) + r0[i + 1] * f) * (1.0 - g) + (r1[i] * (1.0 - f) + r1[i + 1] * f) * g + gap;
        if far >= r * r {
            return None;
        }
        let far = far.sqrt();
        Some((if far > 1e-5 { d / far } else { Vec3::Z }, r - far))
    }
}
// Hips, thighs, calves and feet of this body. class, along: as the tailor sorts the skin (`Tailor`); waist, crotch: heights as modelled
pub(super) struct Limbs {
    all: Vec<Limb>,
    root: usize,
    thigh: [(usize, usize, usize); 2], // hip joint, knee, and which of `all`
}
impl Limbs {
    pub fn new(d: &Data, r: &Rest, class: &[u8], along: &[f32], waist: f32, crotch: f32, shoes: f32) -> Limbs {
        let root = d.bone("root");
        let pick = |f: &dyn Fn(usize) -> bool| -> Vec<Vec3> { (0..d.nb).filter(|v| f(*v)).map(|v| r.p[v]).collect() };
        let mut all = vec![];
        let trunk = pick(&|v| matches!(class[v], 1 | 4 | 5) && r.p[v].y < waist + 0.04 && r.p[v].y > crotch - 0.015);
        let mid = trunk.iter().map(|p| p.z).sum::<f32>() / trunk.len().max(1) as f32;
        let from = Vec3::new(0.0, waist + 0.03, mid);
        all.extend(Limb::new(root, r.j[root], from, from - Vec3::Y, Vec3::Z, Some((0.0, waist + 0.03 - crotch)), [false; 2], &trunk));
        let mut thigh = [(root, root, usize::MAX); 2];
        for (k, e) in [".L", ".R"].iter().enumerate() {
            let b = |n: &str| d.bone(&format!("{n}{e}"));
            let (hip, knee, foot, toe) = (b("upperleg01"), b("lowerleg01"), b("foot"), b("toe3-1"));
            let c = 4 + k as u8;
            thigh[k] = (hip, knee, all.len());
            let len = |a: usize, b: usize| (r.j[b] - r.j[a]).length();
            all.extend(Limb::new(hip, r.j[hip], r.j[hip], r.j[knee], Vec3::Z, Some((0.03, len(hip, knee))), [true, true], &pick(&|v| class[v] == c && along[v] > 0.02 && along[v] < 1.04)));
            all.extend(Limb::new(knee, r.j[knee], r.j[knee], r.j[foot], Vec3::Z, Some((0.0, len(knee, foot))), [true, true], &pick(&|v| class[v] == c && along[v] > 0.96)));
            let sole = pick(&|v| class[v] == 8 && (r.p[v].x > 0.0) == (r.j[foot].x > 0.0));
            let mut l = Limb::new(foot, r.j[foot], r.j[foot], r.j[toe], Vec3::Y, None, [true, true], &sole);
            if let Some(l) = &mut l {
                // (its ends are rounded off by themselves: as much shorter)
                l.r.iter_mut().flatten().for_each(|x| *x = (*x + shoes).min(0.075));
                (l.most, l.span) = (0.075, (l.span.0 + 0.03, l.span.1 - 0.03));
                l.span.1 = l.span.1.max(l.span.0 + 0.04);
            }
            all.extend(l);
        }
        Limbs { all, root, thigh }
    }
    // how both thighs are turned against the hips, together: from sixty degrees on all of it, up to twenty nothing
    fn lap(&self, pose: &Pose) -> Quat {
        let down = pose.r[self.root] * Vec3::NEG_Y;
        let go = |(a, b, _): (usize, usize, usize)| (pose.t[b] - pose.t[a]).normalize_or(down);
        let thighs = (go(self.thigh[0]) + go(self.thigh[1])).normalize_or(down);
        let far = down.angle_between(thighs);
        if far < 0.35 || far > 2.8 {
            return Quat::IDENTITY;
        }
        Quat::IDENTITY.slerp(Quat::from_rotation_arc(down, thighs), ((far - 0.35) / 0.7).min(1.0))
    }
    // what hangs straight down, brought over the lap: along the thighs, and down again from the knees
    fn bent(&self, pose: &Pose, from: Vec3, lap: Quat) -> impl Fn(Vec3) -> Vec3 {
        let mid = |f: &dyn Fn(&(usize, usize, usize)) -> usize| (pose.t[f(&self.thigh[0])] + pose.t[f(&self.thigh[1])]) * 0.5 - from;
        let (hip, knee) = (mid(&|t| t.0), mid(&|t| t.1));
        let len = hip.distance(knee);
        let down = lap.inverse() * (knee - hip).normalize_or(Vec3::NEG_Y);
        let flat = lap.angle_between(Quat::IDENTITY) < 0.01;
        move |p: Vec3| {
            if flat {
                return p;
            }
            let ease = |t: f32| { let t = t.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            let s = (p - hip).dot(down);
            let on = hip + Quat::IDENTITY.slerp(lap, ease((s + 0.10) / 0.18)) * (p - hip);
            // (from the knees on as it was)
            on.lerp(knee + (p - (hip + down * len)), ease((s - len + 0.08) / 0.16))
        }
    }
    fn stand(&self, pose: &Pose, from: Vec3) -> Vec<(Vec3, Quat)> {
        self.all.iter().map(|l| {
            let q = pose.r[l.bone] * Quat::from_mat3(&Mat3::from_cols(l.side[0], l.axis, l.side[1]));
            (pose.t[l.bone] - from + pose.r[l.bone] * l.off, q)
        }).collect()
    }
}

// ---------------------------------------------------------------- a sheet of cloth
#[derive(Clone, Copy)]
pub(super) struct Feel {
    pub bend: f32,  // how stiff against bending and against going askew: swings a second
    pub skew: f32,
    pub calm: f32,  // how soon it comes to rest
    pub air: f32,   // how much the air takes hold of it
    pub grip: f32,
}
#[derive(Clone, Copy)]
struct Link {
    a: u32,
    b: u32,
    len: f32,
    kind: u32, // 0 a thread, 1 askew, 2 bending
}
// what is the same for everything one person wears in this picture
pub(super) struct Air {
    pub gap: f32, // how far off the skin it stays: more where there is something else under it
    pub wind: Vec3,
    pub floor: f32, // the lowest place of the body: nothing hangs lower
    pub seat: Option<Seat>,
}
// what somebody sits or lies on: a block that stands still
#[derive(Clone, Copy)]
pub(super) struct Seat {
    pub at: Vec3,          // its upper side, under their hips
    pub way: Vec3,         // sitting: where they look, lying: where the feet point
    pub span: (f32, f32),  // how far it goes that way
    pub half: f32,         // and to both sides
    pub tidy: f32,         // how much they smooth it down meanwhile, 0 to 1
}
impl Seat {
    // Does it lie on it, or nearly? Then what presses on it from above does not push it aside: it stays flat between them and the bed
    fn under(&self, x: Vec3) -> bool {
        let d = x - self.at;
        d.y < 0.05 && d.y > -0.03 && d.dot(self.way) > self.span.0 && d.dot(self.way) < self.span.1 - 0.03 && d.dot(Vec3::Y.cross(self.way)).abs() < self.half - 0.03
    }
    // out of it: which way, how far
    fn near(&self, x: Vec3) -> Option<(Vec3, f32)> {
        let deep = self.at.y - x.y;
        if !(0.0..0.45).contains(&deep) {
            return None;
        }
        let d = x - self.at;
        let side = Vec3::Y.cross(self.way);
        let (a, b) = (d.dot(self.way), d.dot(side));
        if a < self.span.0 || a > self.span.1 || b.abs() > self.half {
            return None;
        }
        let (front, by) = (self.span.1 - a, self.half - b.abs());
        Some(if deep <= front.min(by) { (Vec3::Y, deep) } else if front < by { (self.way, front) } else { (side * b.signum(), by) })
    }
}
#[derive(Default)]
pub(super) struct Sheet {
    cols: usize,
    rows: usize, // the first is held
    closed: bool,
    pub x: Vec<Vec3>, // from `from`
    v: Vec<Vec3>,
    was: Vec<Vec3>,
    n: Vec<Vec3>,
    held: Vec<Vec3>,
    out: Vec<Vec3>,
    links: Vec<Link>,
    tether: Vec<f32>, // how far from the place above it that is held
    lap: Quat, // how far both thighs are turned forward: nothing in walking, a quarter of a circle in sitting. What is out turns with them
    stood: Vec<(Vec3, Quat)>,
    from: Vec3,
    speed: Vec3,
    caught: u32,        // for so many pictures its threads have been pulled far apart
    settled: Vec<Vec3>, // how it hangs on somebody who stands still, seen from the hips
    flat: Vec<Vec3>,    // the pattern it was settled with, seen from there too
    stale: bool,        // it has been cut anew since
}
impl Sheet {
    // p: the cloth as it was cut, row by row from the edge it is held by
    pub fn new(p: &[Vec3], cols: usize, closed: bool) -> Sheet {
        let rows = p.len() / cols;
        let mut s = Sheet { cols, rows, closed, x: p.to_vec(), v: vec![Vec3::ZERO; p.len()], was: p.to_vec(), n: vec![Vec3::Z; p.len()], ..Default::default() };
        s.cut(p);
        s
    }
    // the same pattern in another size
    pub fn cut(&mut self, p: &[Vec3]) {
        let (m, rows) = (self.cols, self.rows);
        self.links.clear();
        let mut link = |a: usize, b: usize, kind: u32| self.links.push(Link { a: a as u32, b: b as u32, len: p[a].distance(p[b]), kind });
        let next = |a: usize, by: usize| if self.closed { Some((a + by) % m) } else { (a + by < m).then_some(a + by) };
        for r in 1..rows {
            let (at, up) = (r * m, (r - 1) * m);
            for a in 0..m {
                link(up + a, at + a, 0);
            }
            for a in 0..m {
                if let Some(b) = next(a, 1) {
                    link(at + a, at + b, 0);
                    link(up + a, at + b, 1);
                    link(up + b, at + a, 1);
                }
            }
            for a in 0..m {
                if let Some(b) = next(a, 2) {
                    link(at + a, at + b, 2);
                }
                if r > 1 {
                    link(at + a - 2 * m, at + a, 2);
                }
            }
        }
        self.tether = vec![0.0; p.len()];
        for i in m..p.len() {
            self.tether[i] = self.tether[i - m] + p[i].distance(p[i - m]) * 1.012;
        }
        self.stale = true;
    }
    fn normals(&mut self) {
        let (m, n) = (self.cols, self.x.len());
        for i in m..n {
            let a = i % m;
            let (l, r) = if self.closed { (i - a + (a + m - 1) % m, i - a + (a + 1) % m) } else { (i - (a > 0) as usize, i + (a + 1 < m) as usize) };
            let down = self.x[if i + m < n { i + m } else { i }] - self.x[i - m];
            self.n[i] = down.cross(self.x[r] - self.x[l]).normalize_or_zero();
        }
    }
    // which way is out for each column: away from the middle of the edge it is held by, across the hips (they may lie); an apron only
    // knows the front
    fn face(&mut self, held: &[Vec3], hips: Quat) {
        let mid = held.iter().sum::<Vec3>() / held.len() as f32;
        let (up, front) = (hips * Vec3::Y, hips * Vec3::Z);
        // (upright they are held level, however the hips tilt in walking)
        let up = Vec3::Y.lerp(up, ((0.9 - up.y) * 4.0).clamp(0.0, 1.0)).normalize_or(Vec3::Y);
        let flat = |v: Vec3| v.reject_from(up).normalize_or(front);
        self.out.clear();
        self.out.extend(held.iter().map(|p| if self.closed { flat(*p - mid) } else { flat(front) }));
    }
    // Is there a leg on the wrong side of it, right outside? Then back over it, a little in every picture
    fn round_the_legs(&mut self, body: &Limbs) {
        let m = self.cols;
        for (k, (l, s)) in body.all.iter().zip(&self.stood).enumerate().skip(1) {
            let lap = if body.thigh.iter().any(|t| t.2 == k) { self.lap } else { Quat::IDENTITY };
            let axis = s.1 * Vec3::Y;
            let (a, b) = (s.0 + axis * l.span.0, l.span.1 - l.span.0);
            for i in m..self.x.len() {
                let o = lap * self.out[i % m];
                // the nearest places of the way out from here and of the bone
                let w = self.x[i] - a;
                let (e, c, d) = (o.dot(axis), axis.dot(w), o.dot(w));
                let den = 1.0 - e * e;
                if den < 0.4 {
                    continue; // (it goes the same way: a thigh of somebody who sits)
                }
                let t = ((c - e * d) / den).clamp(0.0, b);
                let go = e * t - d; // so far out
                let off = (w + o * go - axis * t).length();
                let thick = l.r[((t / b * (ALONG - 1) as f32) as usize).min(ALONG - 1)][4] * 0.85;
                if go > 0.02 && go < 0.5 && off < thick {
                    let by = (go + (thick * thick - off * off).sqrt()).min(0.04);
                    self.x[i] += o * by;
                    let v = self.v[i];
                    self.v[i] = v + o * (0.3 - v.dot(o)).max(0.0);
                }
            }
        }
    }
    // Time goes on by dt. held: where its upper edge is now
    pub fn step(&mut self, held: &[Vec3], body: &Limbs, pose: &Pose, air: &Air, f: Feel, dt: f32) {
        let from = pose.t[body.root];
        let now = body.stand(pose, from);
        let steps = ((dt * RATE).round() as usize).clamp(2, 20);
        let (h, part) = (dt / steps as f32, 1.0 / steps as f32);
        let go = (from - self.from) / dt;
        let before = self.speed;
        self.speed = before.lerp(go, 1.0 - (-dt * 30.0).exp());
        let kick = (before - self.speed).clamp_length_max(30.0 * dt) * part;
        self.from = from;
        self.normals();
        self.face(held, pose.r[body.root]);
        self.lap = body.lap(pose);
        let turned: Vec<Quat> = (0..body.all.len()).map(|k| if body.thigh.iter().any(|t| t.2 == k) { self.lap } else { Quat::IDENTITY }).collect();
        let m = self.cols;
        let floor = air.floor - from.y + 0.012;
        let seat = air.seat.map(|s| Seat { at: s.at - from + Vec3::Y * 0.006, ..s });
        let calm = (-f.calm * h).exp();
        let (neat, tidy) = match seat {
            Some(s) if s.tidy > 0.0 && self.settled.len() == self.x.len() => (self.neat(body, pose, from), 1.0 - (-3.5 * s.tidy * h).exp()),
            _ => (vec![], 0.0),
        };
        let stiff = |swings: f32| 1.0 / (swings * std::f32::consts::TAU * h).powi(2);
        let give = [0.0, stiff(f.skew), stiff(f.bend)];
        let pull = Vec3::NEG_Y * 9.81 * h;
        let was_held = std::mem::take(&mut self.held);
        let mut limbs: Vec<(Stands, Stands)> = vec![]; // now, and one small step ago
        for k in 1..=steps {
            let t = k as f32 * part;
            limbs.clear();
            limbs.extend(self.stood.iter().zip(&now).map(|(a, b)| {
                let at = |t: f32| Stands { m: Mat3::from_quat(a.1.lerp(b.1, t)), at: a.0.lerp(b.0, t) };
                (at(t), at(t - part))
            }));
            for i in 0..m {
                self.x[i] = was_held[i].lerp(held[i] - from, t);
            }
            for i in m..self.x.len() {
                let mut v = self.v[i] + pull + kick;
                // the air pushes on a surface, hardly along it, and never faster than it moves itself
                let w = air.wind - v;
                let across = w.dot(self.n[i]);
                v += self.n[i] * (across * (1.0 - (-f.air * across.abs() * h).exp())) + w * (0.25 * h);
                v = (v * calm).clamp_length_max(9.0);
                self.was[i] = self.x[i];
                self.x[i] += v * h;
            }
            for l in &self.links {
                let (a, b) = (l.a as usize, l.b as usize);
                let d = self.x[b] - self.x[a];
                let len = d.length().max(1e-6);
                let (wa, wb) = ((a >= m) as u32 as f32, (b >= m) as u32 as f32);
                let by = d * ((len - l.len) / (len * (wa + wb + give[l.kind as usize])).max(1e-9));
                self.x[a] += by * wa;
                self.x[b] -= by * wb;
            }
            for i in m..self.x.len() {
                let mut x = self.x[i];
                if tidy > 0.0 {
                    let by = (neat[i] - x) * tidy;
                    x += by;
                    self.was[i] += by;
                }
                let d = x - self.x[i % m];
                let far = d.length_squared();
                if far > self.tether[i] * self.tether[i] {
                    x = self.x[i % m] + d * (self.tether[i] / far.sqrt());
                }
                let sat_on = seat.is_some_and(|s| s.under(x));
                for ((l, (s, before)), lap) in body.all.iter().zip(&limbs).zip(&turned) {
                    let q = s.m.transpose() * (x - s.at);
                    if let Some((n, deep)) = l.near(q, air.gap) {
                        // out of it, and carried along by it as far as it grips
                        let mut n = s.m * n;
                        let deep = if sat_on { deep * ((n.y + 0.9) * 1.7).clamp(0.0, 1.0) } else { deep };
                        let o = *lap * self.out[i % m];
                        let behind = -n.dot(o);
                        if behind > 0.0 {
                            // The body is on the inside, always: what has come behind a leg goes round it, back to its own side
                            n = (n + o * (behind + 0.7)).normalize_or(o);
                        }
                        x += n * deep;
                        let along = s.at + s.m * q - (before.at + before.m * q);
                        // Only what the leg itself moves gives it speed. Getting out of where it should not have been does not
                        let hit = (self.x[i] - self.was[i]).dot(n).min(0.0);
                        self.was[i] += n * (deep + hit - along.dot(n).max(0.0)).max(0.0);
                        let slid = (x - self.was[i]) - along;
                        let slid = slid.reject_from_normalized(n);
                        let far = slid.length();
                        if far > 1e-7 {
                            x -= slid * (f.grip * deep / far).min(1.0);
                        }
                    }
                }
                if let Some((n, deep)) = seat.and_then(|s| s.near(x)) {
                    // (somebody else's chair may have been in the cloth already: not all at once)
                    x += n * deep.min(0.006);
                    let go = x - self.was[i];
                    let along = go.reject_from_normalized(n);
                    self.was[i] = x - along * 0.6;
                }
                if x.y < floor {
                    self.was[i].y = floor;
                    x.y = floor;
                    x -= Vec3::new(x.x - self.was[i].x, 0.0, x.z - self.was[i].z) * 0.5;
                }
                self.x[i] = x;
                self.v[i] = (x - self.was[i]) / h;
            }
        }
        self.held = held.iter().map(|p| *p - from).collect();
        self.stood = now;
        self.round_the_legs(body);
        // caught somewhere, on a hand's breadth of nothing: it does not come loose by itself
        self.caught = if self.stretch() > 0.8 { self.caught + 1 } else { 0 };
        if self.caught > 12 || self.x.iter().any(|p| !p.is_finite()) {
            self.place(held, body, pose, air);
        }
    }
    // where it would be if it had been smoothed down over the legs as they are
    fn neat(&self, body: &Limbs, pose: &Pose, from: Vec3) -> Vec<Vec3> {
        let q = pose.r[body.root];
        // it hangs down, however the hips are turned; on somebody who lies it goes along the legs
        let up = q * Vec3::Y;
        let level = Quat::from_rotation_arc(up, if up.y > -0.9 { Vec3::Y } else { up });
        let q = Quat::IDENTITY.slerp(level, 0.85 * ((up.y - 0.3) * 2.5).clamp(0.0, 1.0)) * q;
        let bent = body.bent(pose, from, self.lap);
        self.settled.iter().map(|s| bent(q * *s)).collect()
    }
    // Put on afresh: as it hangs on somebody who stands, then out of the way of the legs as they are now
    pub fn place(&mut self, held: &[Vec3], body: &Limbs, pose: &Pose, air: &Air) {
        let gap = air.gap;
        let from = pose.t[body.root];
        (self.from, self.speed, self.caught) = (from, Vec3::ZERO, 0);
        self.stood = body.stand(pose, from);
        self.held = held.iter().map(|p| *p - from).collect();
        self.v.fill(Vec3::ZERO);
        self.lap = body.lap(pose);
        if self.settled.len() == self.x.len() {
            self.x = self.neat(body, pose, from);
        }
        let m = self.cols;
        self.x[..m].copy_from_slice(&self.held);
        self.face(held, pose.r[body.root]);
        let seat = air.seat.map(|s| Seat { at: s.at - from + Vec3::Y * 0.006, ..s });
        let limbs: Vec<Stands> = self.stood.iter().map(|s| Stands { m: Mat3::from_quat(s.1), at: s.0 }).collect();
        for _ in 0..6 {
            for i in m..self.x.len() {
                let sat_on = seat.is_some_and(|s| s.under(self.x[i]));
                for (k, (l, s)) in body.all.iter().zip(&limbs).enumerate() {
                    if let Some((n, deep)) = l.near(s.m.transpose() * (self.x[i] - s.at), gap) {
                        let lap = if body.thigh.iter().any(|t| t.2 == k) { self.lap } else { Quat::IDENTITY };
                        let (n, o) = (s.m * n, lap * self.out[i % m]);
                        let deep = if sat_on { deep * ((n.y + 0.9) * 1.7).clamp(0.0, 1.0) } else { deep };
                        self.x[i] += (n + o * (1.7 * (-n.dot(o)).max(0.0))).normalize_or(o) * deep;
                    }
                }
                if let Some((n, deep)) = seat.and_then(|s| s.near(self.x[i])) {
                    self.x[i] += n * deep;
                }
            }
            self.round_the_legs(body);
            for l in self.links.iter().filter(|l| l.kind < 2) {
                let (a, b) = (l.a as usize, l.b as usize);
                let d = self.x[b] - self.x[a];
                let len = d.length().max(1e-6);
                let (wa, wb) = ((a >= m) as u32 as f32, (b >= m) as u32 as f32);
                let by = d * ((len - l.len) / (len * (wa + wb + l.kind as f32 * 3.0)).max(1e-9));
                self.x[a] += by * wa;
                self.x[b] -= by * wb;
            }
        }
    }
    // Lets it hang on somebody who stands as they were modelled, until it is at rest. Once for every pattern and body.
    // p: the cloth as it was cut, on that body
    pub fn settle(&mut self, p: &[Vec3], body: &Limbs, stand: &Pose, f: Feel, gap: f32) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        let m = self.cols;
        let from = stand.t[body.root];
        // Another size of the same (somebody drags a slider of the body): from the folds it has already, that is soon done
        let again = self.settled.len() == self.x.len() && self.flat.iter().zip(p).all(|(a, b)| a.distance_squared(*b - from) < 0.0025);
        for (i, (x, q)) in self.x.iter_mut().zip(p).enumerate() {
            // (nothing is ever quite round: that is where the folds begin)
            let a = (i % m) as f32;
            let row = (i / m) as f32 / self.rows as f32;
            *x = *q - from + if again { stand.r[body.root] * self.settled[i] - self.flat[i] } else { Vec3::new((a * 2.4).sin(), 0.0, (a * 1.7).cos()) * 0.004 * row };
        }
        self.flat = p.iter().map(|q| *q - from).collect();
        self.stood = body.stand(stand, from);
        self.held = p[..m].iter().map(|q| *q - from).collect();
        (self.from, self.speed) = (from, Vec3::ZERO);
        self.v.fill(Vec3::ZERO);
        let floor = stand.t.iter().map(|t| t.y).fold(f32::MAX, f32::min) - 0.05;
        let still = Air { gap, wind: Vec3::ZERO, floor, seat: None };
        for k in if again { 62 } else { 0 }..70 {
            self.step(&p[..m], body, stand, &still, Feel { calm: if k < 45 { 3.0 } else { 14.0 }, ..f }, 1.0 / 50.0);
        }
        let back = stand.r[body.root].inverse();
        self.settled = self.x.iter().map(|x| back * *x).collect();
    }
    // The cloth as it is drawn, twice as fine: `out` has a row of its own above the edge that is held, then two rows for each of these
    pub fn show(&self, out: &mut [Vec3]) {
        let m = self.cols;
        let wide = if self.closed { 2 * m } else { 2 * m - 1 };
        debug_assert_eq!(out.len(), wide * 2 * self.rows);
        let at = |r: isize, a: usize| -> Vec3 {
            let last = self.rows as isize - 1;
            if r < 0 { self.x[a] * 2.0 - self.x[m + a] } else if r > last { self.x[last as usize * m + a] * 2.0 - self.x[(last as usize - 1) * m + a] } else { self.x[r as usize * m + a] }
        };
        let between = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| (b + c) * 0.5625 - (a + d) * 0.0625;
        for r in 0..self.rows {
            for half in 0..2 {
                let row = 1 + 2 * r + half;
                if row >= 2 * self.rows {
                    break;
                }
                let q = |a: usize| if half == 0 { at(r as isize, a) } else { between(at(r as isize - 1, a), at(r as isize, a), at(r as isize + 1, a), at(r as isize + 2, a)) };
                for a in 0..m {
                    out[row * wide + 2 * a] = self.from + q(a);
                    if self.closed || a + 1 < m {
                        let [l, n, nn] = if self.closed { [(a + m - 1) % m, (a + 1) % m, (a + 2) % m] } else { [a.saturating_sub(1), a + 1, (a + 2).min(m - 1)] };
                        out[row * wide + 2 * a + 1] = self.from + between(q(l), q(a), q(n), q(nn));
                    }
                }
            }
        }
    }
    // and back: something else has moved the cloth as it is drawn (a layer under it)
    pub fn moved(&mut self, out: &[Vec3]) {
        let m = self.cols;
        let wide = if self.closed { 2 * m } else { 2 * m - 1 };
        for r in 1..self.rows {
            for a in 0..m {
                let i = r * m + a;
                let to = out[(1 + 2 * r) * wide + 2 * a] - self.from;
                let by = to - self.x[i];
                if by.length_squared() > 1e-10 {
                    let n = by.normalize();
                    self.x[i] = to;
                    let v = self.v[i];
                    self.v[i] = v - n * v.dot(n).min(0.0);
                }
            }
        }
    }
    pub fn worst(&self) -> String {
        let l = self.links.iter().filter(|l| l.kind == 0).max_by(|a, b| (self.x[a.a as usize].distance(self.x[a.b as usize]) / a.len).total_cmp(&(self.x[b.a as usize].distance(self.x[b.b as usize]) / b.len))).unwrap();
        let m = self.cols;
        let p = |i: u32| format!("row {} of {} place {} at {:.3}", i as usize / m, self.rows, i as usize % m, self.x[i as usize]);
        format!("{} -- {}, cut {:.4}; over it held {:.3}", p(l.a), p(l.b), l.len, self.x[l.a as usize % m])
    }
    // which way it faces, for the cloth as it is drawn
    pub fn faces(&self, p: &[Vec3], out: &mut Vec<Vec3>) {
        let wide = if self.closed { 2 * self.cols } else { 2 * self.cols - 1 };
        let front = self.out.get(self.cols / 2).copied().unwrap_or(Vec3::Z);
        let at = |r: usize, c: usize| p[r * wide + c];
        let rows = p.len() / wide;
        out.clear();
        for i in 0..p.len() {
            let (r, c) = (i / wide, i % wide);
            let across = at(r, (c + 1).min(wide - 1)) - at(r, c.saturating_sub(1));
            let n = (at((r + 1).min(rows - 1), c) - at(r.saturating_sub(1), c)).cross(across).normalize_or(front);
            out.push(if c > 0 && c + 1 < wide || n.dot(front) > -0.5 { n } else { -n });
        }
    }
    // how far its threads are stretched at most, 0: not at all
    pub fn stretch(&self) -> f32 {
        self.links.iter().filter(|l| l.kind == 0).map(|l| self.x[l.a as usize].distance(self.x[l.b as usize]) / l.len - 1.0).fold(0.0, f32::max)
    }
}
