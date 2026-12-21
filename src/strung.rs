// A weight that hangs from straps, and the straps. The weight is a solid body: it moves and turns in all directions, and nothing holds it but the
// straps (which only pull), the legs it lies against and the floor. Worn on the back it rides there on springs (Ride). The straps are chains of points that fall, swing, go slack and lie on things.
// Small steps with corrected positions (XPBD, Macklin et al. 2016); a strap weighs nothing against what hangs on it, so it only follows the bag.
use glam::{Quat, Vec2, Vec3};

const STEPS: usize = 14;
const GIVES: f32 = 240.0; // newtons for a metre, for each kilogram
// the outline of the bag from its bottom to its top: how far it reaches back and forward at a height
pub struct Skin {
    pub side: [Vec<(f32, f32)>; 2],
    pub long: f32,
    pub top: f32,
    pub round: bool,
}
impl Skin {
    pub fn half(&self, s: usize, y: f32) -> f32 {
        let l = &self.side[s];
        let i = l.iter().position(|p| p.0 >= y).unwrap_or(l.len() - 1).max(1);
        let (a, b) = (l[i - 1], l[i]);
        a.1 + (b.1 - a.1) * ((y - a.0) / (b.0 - a.0).max(1e-4)).clamp(0.0, 1.0)
    }
    // the shortest way out for a ball inside it
    fn out(&self, p: Vec3, r: f32, ends: bool) -> Option<Vec3> {
        if p.y < -r || p.y > self.top + r {
            return None;
        }
        let y = p.y.clamp(0.0, self.top);
        let (up, down) = if ends { (self.top + r - p.y, p.y + r) } else { (9.0, 9.0) };
        if self.round {
            let flat = Vec3::new(p.x, 0.0, p.z);
            let d = self.half(1, y) + r - flat.length();
            if d <= 0.0 {
                return None;
            }
            return Some(if up < d && up < down { Vec3::Y * up } else if down < d { Vec3::Y * -down } else { flat.normalize_or(Vec3::NEG_Z) * d });
        }
        let s = (p.z > 0.0) as usize;
        let (dx, dz) = (self.long + r - p.x.abs(), self.half(s, y) + r - p.z.abs());
        if dx <= 0.0 || dz <= 0.0 {
            return None;
        }
        let m = dx.min(dz).min(up).min(down);
        Some(if m == dz { Vec3::Z * p.z.signum() * dz } else if m == dx { Vec3::X * p.x.signum() * dx } else if m == up { Vec3::Y * up } else { Vec3::Y * -down })
    }
}
pub struct Strap {
    pub p: Vec<Vec3>,
    pub v: Vec<Vec3>,
    pub long: Vec<f32>, // between neighbours
    pub grip: Option<usize>, // the first of the two points a hand closes on
    pub firm: f32,      // how well it is held, 0..1
    pub by: Option<usize>, // which hand
    pub own: Vec<f32>,  // the same as it was sewn
    pub pulls: bool,    // the weight hangs from it when it is held
    thick: f32,
    stiff: f32,         // webbing does not fold sharply
    was: [Vec3; 2],
}
impl Strap {
    // the whole strap somewhere else
    pub fn shift(&mut self, at: Vec3, q: Quat) {
        self.p.iter_mut().chain(&mut self.was).for_each(|p| *p = at + q * *p);
        self.v.iter_mut().for_each(|v| *v = q * *v);
    }
    // from a to b over the hand: `parts` pieces before and after it
    pub fn held(a: Vec3, b: Vec3, at: [Vec3; 2], parts: (usize, usize), slack: (f32, f32), thick: f32, stiff: f32) -> Strap {
        let mut p: Vec<Vec3> = (0..=parts.0).map(|i| a.lerp(at[0], i as f32 / parts.0 as f32)).collect();
        p.extend((0..=parts.1).map(|i| at[1].lerp(b, i as f32 / parts.1 as f32)));
        let long: Vec<f32> = p.windows(2).enumerate().map(|(i, q)| q[0].distance(q[1]) * if i < parts.0 { slack.0 } else if i == parts.0 { 1.0 } else { slack.1 }).collect();
        Strap { v: vec![Vec3::ZERO; p.len()], own: long.clone(), pulls: true, long, grip: Some(parts.0), firm: 1.0, by: Some(0), thick, stiff, was: at, p }
    }
    pub fn free(a: Vec3, b: Vec3, parts: usize, long: f32, out: Vec3, thick: f32, stiff: f32) -> Strap {
        let p: Vec<Vec3> = (0..=parts).map(|i| { let u = i as f32 / parts as f32; a.lerp(b, u) + out * (u * std::f32::consts::PI).sin() }).collect();
        Strap { v: vec![Vec3::ZERO; p.len()], own: vec![long / parts as f32; parts], pulls: false, long: vec![long / parts as f32; parts], grip: None, firm: 0.0, by: None, thick, stiff, was: [Vec3::ZERO; 2], p }
    }
    // which way it runs where a hand closes on it
    pub fn along(&self) -> Vec3 {
        let g = self.grip.unwrap_or(self.p.len() / 2);
        self.p[(g + 2).min(self.p.len() - 1)] - self.p[g.saturating_sub(1)]
    }
    pub fn mid(&self) -> Vec3 {
        let g = self.grip.unwrap_or(self.p.len() / 2);
        (self.p[g] + self.p[g + 1]) * 0.5
    }
}
#[derive(Clone, Copy, Default)]
pub struct Limb {
    pub a: Vec3,
    pub b: Vec3,
    pub r: f32,
}
pub struct Load {
    pub x: Vec3, // its weight
    pub v: Vec3,
    pub q: Quat,
    pub w: Vec3,
    pub kg: f32,
    pub size: Vec3,  // halves
    pub legs: [Limb; 6], // as they were: legs and trunk
    pub was: Option<(Vec3, Quat)>, // where it was pulled to while it rode
}
// worn on the back, or on its way there: where its weight is pulled to and how it lies there
#[derive(Clone, Copy)]
pub struct Ride {
    pub at: Vec3,
    pub turn: Quat,
    pub quick: f32, // how stiffly the straps hold it there, radians a second
    pub body: Vec3, // which way the back is; zero: not there yet
}
fn spin(q: Quat) -> Vec3 {
    (if q.w < 0.0 { -q } else { q }).to_scaled_axis()
}
// what is around it at the end of the step
pub struct Around<'a> {
    pub skin: &'a Skin,
    pub com: Vec3,
    pub ends: Vec<(Vec3, Vec3)>,      // where each strap is sewn on
    pub hands: Vec<Option<[Vec3; 2]>>, // where a hand holds each strap
    pub legs: [Limb; 6],
    pub gives: f32, // how hard it is against a leg
    pub floor: f32,
    pub slope: (Vec2, Vec2), // how the floor rises from a place
    pub rubs: bool, // it lies about: the floor holds on to it
    pub tame: f32, // they run: the arm works against its swinging
    pub stands: Option<(Vec3, Quat, f32)>, // set down here, how firmly
    pub ride: Option<Ride>,
}
#[derive(Default, Clone, Copy)]
pub struct Found {
    pub stretch: f32, // a strap longer than it is
    pub leg: f32,     // still inside a leg
    pub pull: f32,    // in newtons
}
impl Around<'_> {
    fn high(&self, p: Vec3) -> f32 {
        self.floor + (Vec2::new(p.x, p.z) - self.slope.0).clamp_length_max(1.5).dot(self.slope.1)
    }
}
impl Load {
    fn inertia(&self) -> Vec3 {
        let s = self.size * self.size * 4.0;
        Vec3::new(s.y + s.z, s.x + s.z, s.x + s.y) * self.kg / 12.0
    }
    fn turn(&mut self, by: Vec3) {
        self.q = (Quat::from_xyzw(by.x * 0.5, by.y * 0.5, by.z * 0.5, 0.0) * self.q * 1.0 + self.q).normalize();
    }
    fn easy(&self, t: Vec3) -> Vec3 {
        self.q * ((self.q.inverse() * t) / self.inertia())
    }
    // move the place r (from its weight) by c along n; `soft` metres per newton. Returns the push
    fn shove(&mut self, r: Vec3, n: Vec3, c: f32, soft: f32, h: f32) -> f32 {
        let rn = r.cross(n);
        let w = 1.0 / self.kg + rn.dot(self.easy(rn));
        let l = c / (w + soft / (h * h));
        self.x += n * l / self.kg;
        self.turn(self.easy(rn * l));
        l
    }
    pub fn step(&mut self, straps: &mut [Strap], o: &Around, dt: f32) -> Found {
        let mut found = Found::default();
        let h = dt / STEPS as f32;
        let g = Vec3::Y * -9.81;
        let legs0 = self.legs;
        let ride = o.ride.map(|r| (r, self.was.unwrap_or((r.at, r.turn))));
        for k in 0..STEPS {
            let u = (k + 1) as f32 / STEPS as f32;
            // a hand takes its strap along
            for (s, at) in straps.iter_mut().zip(&o.hands) {
                if let (Some(g), Some(at)) = (s.grip, at) {
                    for j in 0..2 {
                        let to = s.was[j].lerp(at[j], u);
                        let d = to - s.p[g + j];
                        s.p[g + j] += d * if s.firm >= 1.0 { 1.0 } else { s.firm * s.firm * 0.25 };
                    }
                }
            }
            // ---- the bag
            let (x0, q0) = (self.x, self.q);
            if let Some((r, (p0, t0))) = &ride {
                let (to, tv) = (p0.lerp(r.at, u), (r.at - *p0) / dt);
                let (turn, tw) = (t0.slerp(r.turn, u), spin(r.turn * t0.inverse()) / dt);
                let w = r.quick;
                self.v += ((to - self.x) * w * w + (tv - self.v) * 0.9 * w) * h;
                let w = w * 1.5;
                self.w += (spin(turn * self.q.inverse()) * w * w + (tw - self.w) * 0.9 * w) * h;
                self.x += self.v * h;
                self.turn(self.w * h);
                // the straps give so much and no more, and a back does not give at all
                let stop = |me: &mut Load, n: Vec3, far: f32| {
                    if far > 0.0 {
                        me.x -= n * far;
                        me.v -= n * (me.v - tv).dot(n).max(0.0);
                    }
                };
                let off = self.x - to;
                stop(self, off.normalize_or(Vec3::Y), off.length() - 0.075);
                let deep = (self.x - to).dot(r.body) - 0.006;
                stop(self, r.body, deep);
            } else {
            let hand = straps.iter().zip(&o.hands).find_map(|(s, p)| p.map(|p| (p[0] - s.was[0]) / dt));
            self.v += g * h;
            if let Some(hand) = hand {
                self.v += (hand - self.v) * (1.0 - (-h * (2.6 + 8.0 * o.tame)).exp()); // the soft things in it take the swing away
                self.w *= (-h * (2.6 + 7.0 * o.tame)).exp();
                self.w.y *= (-h * 2.0).exp(); // the fist holds against turning
            } else {
                self.w *= (-h * 1.2).exp();
            }
            let firm = o.stands.map_or(0.0, |s| s.2);
            if let Some((p, q, f)) = o.stands {
                // set down: it is led to its place
                let w = 26.0 * f;
                self.v += ((p + q * o.com - self.x) * w * w - self.v * 2.0 * w) * h;
                self.w += (spin(q * self.q.inverse()) * w * w - self.w * 2.0 * w) * h;
            }
            self.x += self.v * h;
            self.turn(self.w * h);
            // the straps hold it
            let many = o.hands.iter().flatten().count().max(1) as f32;
            for (s, (at, ends)) in straps.iter().zip(o.hands.iter().zip(&o.ends)) {
                let (Some(g), true) = (s.grip, at.is_some() && s.firm >= 1.0 && s.pulls) else { continue };
                for (pin, end, long) in [(s.p[g], ends.0, s.long[..g].iter().sum::<f32>()), (s.p[g + 1], ends.1, s.long[g + 1..].iter().sum())] {
                    let r = self.q * (end - o.com);
                    let d = pin - (self.x + r);
                    let far = d.length() - long;
                    if far > 0.0 {
                        let l = self.shove(r, d.normalize(), far, 0.004 / (self.kg * 9.81 / many), h);
                        if k + 1 == STEPS {
                            found.pull += l / (h * h);
                            found.stretch = found.stretch.max((pin - (self.x + self.q * (end - o.com))).length() - long);
                        }
                    }
                }
            }
            // it lies against the legs
            let mut hit: Vec<(Vec3, Vec3, Vec3)> = vec![];
            if firm < 0.5 {
                for (a, b) in legs0.iter().zip(&o.legs) {
                    let mut worst: Option<(f32, Vec3, Vec3, f32)> = None;
                    for j in 0..=8 {
                        let w = j as f32 / 8.0;
                        let p = a.a.lerp(b.a, u).lerp(a.b.lerp(b.b, u), w);
                        let l = self.q.inverse() * (p - self.x) + o.com;
                        if let Some(m) = o.skin.out(l, b.r, false) {
                            if worst.map_or(true, |x| m.length() > x.0) {
                                worst = Some((m.length(), l, m, w));
                            }
                        }
                    }
                    if let Some((deep, l, m, w)) = worst {
                        let n = -(self.q * m.normalize());
                        let r = self.q * (l - m.normalize() * (b.r - deep).max(0.0) - o.com);
                        // cloth and what is in it give way: the leg sinks in, and is pushed back the more
                        self.shove(r, n, deep, 1.0 / (self.kg * GIVES * o.gives), h);
                        hit.push((r, n, (b.a.lerp(b.b, w) - a.a.lerp(a.b, w)) / dt));
                        if k + 1 == STEPS {
                            found.leg = found.leg.max(deep);
                        }
                    }
                }
            }
            for j in 0..8 {
                let l = Vec3::new([-0.85, 0.85][j & 1] * self.size.x, 0.0, [-0.65, 0.65][j >> 1 & 1] * self.size.z) + Vec3::Y * [0.0, self.size.y * 1.8][j >> 2];
                let r = self.q * (l - o.com);
                let p = self.x + r;
                let n = Vec3::new(-o.slope.1.x, 1.0, -o.slope.1.y).normalize();
                let deep = (o.high(p) - p.y) * n.y;
                if deep > 0.0 {
                    let push = self.shove(r, n, deep, 0.0, h);
                    if o.rubs {
                        // cloth on the ground hardly slides
                        let r = self.q * (l - o.com);
                        let d = (self.x + r - (x0 + q0 * (l - o.com))).reject_from(n);
                        let far = d.length();
                        if far > 1e-7 {
                            let t = -d / far;
                            let rn = r.cross(t);
                            let w = 1.0 / self.kg + rn.dot(self.easy(rn));
                            let j = (far / w).min(push * 0.75);
                            self.x += t * j / self.kg;
                            self.turn(self.easy(rn * j));
                        }
                    }
                }
            }
            // a leg that swings into it while its strap is tight moves it aside, it does not throw it
            if let Some(hand) = hand {
                self.x = x0 + (self.x - x0).clamp_length_max((5.0 + hand.length()) * h);
            }
            self.v = (self.x - x0) / h;
            let d = self.q * q0.inverse();
            self.w = Vec3::new(d.x, d.y, d.z) * 2.0 * d.w.signum() / h;
            if o.rubs {
                // (it does not bounce off the ground)
                self.v.y = self.v.y.min(0.6);
                self.w = self.w.clamp_length_max(9.0);
            }
            for (r, n, leg) in hit {
                // soft against a leg: it does not bounce off, and drags along it a little
                let rel = self.v + self.w.cross(r) - leg;
                let vn = rel.dot(n);
                let rn = r.cross(n);
                let w = 1.0 / self.kg + rn.dot(self.easy(rn));
                let j = -vn * (1.0 - (-h * 14.0).exp()) / w;
                self.v += n * j / self.kg;
                self.w += self.easy(rn * j);
                let along = rel - n * vn;
                self.v -= along * (1.0 - (-h * 3.0).exp());
            }
            }
            // ---- the straps: they fall, swing with the bag and lie on what is in the way
            for (s, (at, ends)) in straps.iter_mut().zip(o.hands.iter().zip(&o.ends)) {
                let n = s.p.len();
                let held = at.is_some();
                let pin = |i: usize| i == 0 || i + 1 == n || held && s.grip.is_some_and(|g| i == g || i == g + 1);
                let pins: Vec<bool> = (0..n).map(pin).collect();
                let mut old = s.p.clone();
                let (e0, e1) = (self.x + self.q * (ends.0 - o.com), self.x + self.q * (ends.1 - o.com));
                for i in 0..n {
                    if !pins[i] {
                        s.v[i] = (s.v[i] + g * h) * (-h * 1.4).exp();
                        s.p[i] += s.v[i] * h;
                    }
                }
                (s.p[0], s.p[n - 1]) = (e0, e1);
                let mut on = vec![0u8; n];
                for _ in 0..4 {
                    for i in 0..n - 1 {
                        let d = s.p[i + 1] - s.p[i];
                        let (a, b) = (!pins[i] as u32 as f32, !pins[i + 1] as u32 as f32);
                        let l = d.length();
                        if a + b > 0.0 && l > 1e-6 {
                            let m = d * ((l - s.long[i]) / l / (a + b));
                            s.p[i] += m * a;
                            s.p[i + 1] -= m * b;
                        }
                    }
                    for i in 0..n - 2 {
                        let least = (s.long[i] + s.long[i + 1]) * (0.90 + 0.085 * ((s.stiff - 0.5) * 2.0).max(0.0));
                        let d = s.p[i + 2] - s.p[i];
                        let (a, b) = (!pins[i] as u32 as f32, !pins[i + 2] as u32 as f32);
                        let l = d.length();
                        if a + b > 0.0 && l < least && l > 1e-6 {
                            let m = d * ((l - least) / l / (a + b)) * s.stiff;
                            s.p[i] += m * a;
                            s.p[i + 2] -= m * b;
                        }
                    }
                    for i in 1..n - 1 {
                        if pins[i] {
                            continue;
                        }
                        for (a, b) in legs0.iter().zip(&o.legs) {
                            let (c, d) = (a.a.lerp(b.a, u), a.b.lerp(b.b, u));
                            let w = ((s.p[i] - c).dot(d - c) / (d - c).length_squared().max(1e-6)).clamp(0.0, 1.0);
                            let e = s.p[i] - c.lerp(d, w);
                            let l = e.length();
                            let r = b.r + 0.014 + s.thick;
                            if l < r && l > 1e-5 {
                                s.p[i] += e * ((r - l) / l).min(0.1);
                                on[i] = 1;
                            }
                        }
                        // the short piece between the hand and the bag is inside the gathered mouth, or above it
                        if !(held && s.grip.is_some_and(|g| i < g && o.skin.round)) {
                            let l = self.q.inverse() * (s.p[i] - self.x) + o.com;
                            if let Some(m) = o.skin.out(l, s.thick, true) {
                                s.p[i] += self.q * m.clamp_length_max(0.003);
                                on[i] = 2;
                            }
                        }
                        let low = o.high(s.p[i]) + s.thick;
                        if s.p[i].y < low {
                            s.p[i].y = low;
                            on[i] = 3;
                        }
                    }
                }
                for i in 0..n {
                    let v = ((s.p[i] - old[i]) / h).clamp_length_max(7.0);
                    let drag = match on[i] {
                        0 => v,
                        1 => v * (-h * 4.0).exp(),
                        2 => { let b = self.v + self.w.cross(s.p[i] - self.x); b + (v - b) * (-h * 14.0).exp() }
                        _ => v * (-h * 25.0).exp(),
                    };
                    s.v[i] = drag;
                }
                old.clear();
            }
        }
        for (s, at) in straps.iter_mut().zip(&o.hands) {
            if let Some(at) = at {
                s.was = *at;
                s.firm = (s.firm + dt / 0.12).min(1.0);
            }
        }
        self.legs = o.legs;
        self.was = o.ride.map(|r| (r.at, r.turn));
        found
    }
    // a hand closes on a strap, or lets go of it
    pub fn take(s: &mut Strap, by: Option<usize>, at: [Vec3; 2], toss: Vec3) {
        if s.by == by {
            return;
        }
        if by.is_none() {
            if let Some(g) = s.grip {
                s.v[g] += toss;
                s.v[g + 1] += toss;
            }
        }
        (s.by, s.firm, s.was) = (by, 0.0, at);
    }
}
