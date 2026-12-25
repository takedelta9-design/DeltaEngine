// The real body of somebody in the game. What it is made of and how its muscles pull: flesh.rs. What they do when something happens to them:
// nerves.rs, and behind it balance.rs, stagger.rs, stride.rs and fall.rs, none of which knows the game. In here is what lies between those and the rest:
// the recorded pose goes in (motion.rs, act.rs), the pose of every bone comes out; whatever they run into becomes a push; and the one who
// walks goes along with the body. (docs/RAGDOLL_PLAN.md)
#[path = "balance.rs"]
mod balance;
#[path = "effort.rs"]
mod effort;
#[path = "fall.rs"]
mod fall;
#[path = "flesh.rs"]
mod flesh;
#[path = "nerves.rs"]
mod nerves;
#[path = "stagger.rs"]
mod stagger;
#[path = "stride.rs"]
mod stride;

use super::super::Scene;
use super::phys::{self, World};
use super::Stage;
use crate::human::Pose as Bones;
use balance::{ahead_of, smooth, Wall};
use flesh::{limbs, Flesh};
use glam::{Quat, Vec2, Vec3};
use nerves::{Around, Hit, Mode, Nerves};
use stagger::{flat, up, yaw_of, yawed, Pose, ARM, CHEST, HEAD, LEG, NO, PELVIS};
use stride::Stride;

pub const PART_CHEST: usize = CHEST;
const G: f32 = 9.81;
const BREAKS: f32 = 550.0; // N: so hard a push ends whatever they are doing, and has them on the ground

// which bones of the skin go with a part
struct Hung {
    bone: usize,   // turns as the part does (of upper arm and thigh the second one)
    anchor: usize, // the joint that carries it
    twist: usize,  // the bone of the forearm that turns half way with the hand, or NO
}
pub struct Body {
    nerves: Nerves,
    hung: Vec<Hung>,
    of: Vec<usize>,                       // bone -> part that carries it
    between: Vec<(usize, usize, usize, f32)>, // bones of back and neck that lie between two parts, and how far
    kg: f32,
    wish: Pose, // the recorded pose of this picture and of the one before, part by part, with what is laid over it (stride.rs)
    was: Pose,
    bare: [Pose; 2], // the same without
    fences: Vec<(phys::Fence, Wall, Vec2)>, // what stands round somebody who falls, and the physics does not know; its middle
    grazed: f32, // for so long they do not mind running along something
    long: f32,    // between the two, seconds
    leapt: bool,  // they are somewhere else from one picture to the next
    stale: bool,  // the recorded pose has been told where it belongs, and is not there yet
    shown: f32,   // 0: the recorded pose is what one sees, 1: the body
    said: &'static str,
    dropped: bool,
    acted: f32,   // for so long they have done nothing but stand and go
    age: f32,
    pushes: Vec<(f32, usize, Vec3, f32)>, // when, on what, N, how long
    chest_v: Vec3,
    head_down: bool,
    pub carried: Vec<(f32, Vec3)>, // kg, and where
    hands: [[(Vec3, Quat); 2]; 2], // as recorded, and as shown
    pub strength: f32,
}

// how much of a turn goes about this axis
fn twist(r: Quat, axis: Vec3) -> Quat {
    let a = axis.normalize_or(Vec3::Y);
    let t = a * Vec3::new(r.x, r.y, r.z).dot(a);
    let t = Quat::from_xyzw(t.x, t.y, t.z, r.w);
    let t = if t.length_squared() < 1e-8 { Quat::IDENTITY } else { t.normalize() };
    if t.w < 0.0 { -t } else { t }
}
fn untwist(up: Quat, full: Quat, axis: Vec3, share: f32) -> Quat {
    let r = up.inverse() * full;
    let t = twist(r, axis);
    (up * r * t.inverse() * Quat::IDENTITY.slerp(t, share)).normalize()
}
fn mixed(a: &Pose, b: &Pose, u: f32) -> Pose {
    a.iter().zip(b).map(|(a, b)| (a.0.lerp(b.0, u), a.1.slerp(b.1, u))).collect()
}

impl Body {
    pub fn new(s: &Scene, w: &mut World) -> Body {
        Self::new_for(s, w, 1)
    }
    pub fn new_for(s: &Scene, w: &mut World, person: u32) -> Body {
        let (d, rest) = (&s.d, &s.rest);
        let limbs = limbs();
        let j = |n: &str| rest.j[d.bone(n)];
        let hung: Vec<Hung> = limbs.iter().map(|l| Hung { bone: d.bone(&l.bone), anchor: d.bone(&l.anchor), twist: if l.twist.is_empty() { NO } else { d.bone(&l.twist) } }).collect();
        let mut of = vec![NO; d.bones.len()];
        for (i, b) in d.bones.iter().enumerate() {
            of[i] = hung.iter().position(|h| h.bone == i).or_else(|| hung.iter().position(|h| h.anchor == i)).unwrap_or(if b.parent == NO { NO } else { of[b.parent] });
        }
        // ---- as thick as their skin lies round them, and as heavy
        let lines: Vec<(Vec3, Vec3)> = limbs.iter().map(|l| l.line(&j)).collect();
        let mut wide = vec![(0.0f32, 0u32); limbs.len()];
        for v in 0..d.nb.min(s.hang.len()).min(rest.p.len()) {
            let k = of[s.hang[v]];
            if k != NO {
                let (a, b) = lines[k];
                let t = if a == b { 0.0 } else { ((rest.p[v] - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0) };
                wide[k] = (wide[k].0 + rest.p[v].distance(a + (b - a) * t), wide[k].1 + 1);
            }
        }
        let thick: Vec<f32> = limbs.iter().zip(&wide).map(|(l, w)| if w.1 > 8 { (w.0 / w.1 as f32).clamp(l.thick * 0.72, l.thick * 1.55) } else { l.thick }).collect();
        // (these round shapes overlap: all of them together are more than somebody is)
        let much: f32 = lines.iter().zip(&thick).map(|((a, b), r)| if a == b { 4.19 * r * r * r } else { std::f32::consts::PI * r * r * (a.distance(*b) + r * 1.33) }).sum();
        let kg = (much * 1000.0 * 0.62).clamp(48.0, 115.0);
        let at = |k: usize, mid: Vec3| {
            let q = s.pose.r[hung[k].bone];
            (s.pose.t[hung[k].anchor] + q * (mid - rest.j[hung[k].anchor]), q)
        };
        let flesh = Flesh::new(w, &limbs, &j, rest.floor, &thick, kg, &at, person);
        let kg = flesh.rig.kg;
        // BODY_PUSH "2.8 chest 700 180 0.25; ...": shoved at that second, there, with so many newtons, that way, for so long
        let pushes = std::env::var("BODY_PUSH").unwrap_or_default().split(';').filter_map(|l| {
            let q: Vec<&str> = l.split_whitespace().collect();
            let part = match *q.get(1)? { "head" => HEAD, "chest" => CHEST, "pelvis" => PELVIS, "knee" => LEG[0] + 1, "foot" => LEG[0] + 2, "arm" => ARM[0] + 2, _ => return None };
            let (n, yaw) = (q.get(2)?.parse::<f32>().ok()?, q.get(3)?.parse::<f32>().ok()?.to_radians());
            Some((q[0].parse().ok()?, part, Vec3::new(yaw.sin(), 0.0, yaw.cos()) * n, q.get(4).and_then(|x| x.parse().ok()).unwrap_or(0.25)))
        }).collect();
        let mut nerves = Nerves::new(flesh);
        // (no two people fall alike, and none of them twice)
        nerves.odd = ((person as f32 * 0.618).fract() - 0.5) * 2.0;
        let mut b = Body {
            nerves, hung, of, between: vec![(d.bone("spine04"), 1, 2, 0.5), (d.bone("spine02"), 2, 3, 0.5), (d.bone("neck02"), 4, 5, 0.33), (d.bone("neck03"), 4, 5, 0.67)],
            kg, wish: vec![], was: vec![], bare: [vec![], vec![]], fences: vec![], grazed: 0.0, long: 1.0 / 60.0, leapt: false, stale: false, shown: 0.0, said: "anim", dropped: false, acted: 9.0, age: 0.0, pushes, chest_v: Vec3::ZERO, head_down: false,
            carried: vec![], hands: [[(Vec3::ZERO, Quat::IDENTITY); 2]; 2], strength: 1.0,
        };
        if std::env::var("BODY_LOG").is_ok() {
            eprintln!("body: {kg:.1} kg in {} parts, thick {thick:.3?}", b.hung.len());
        }
        b.wish = b.parts(s, &s.pose);
        b.was = b.wish.clone();
        b.bare = [b.wish.clone(), b.wish.clone()];
        b
    }
    pub fn gone(&self, w: &mut World) {
        self.nerves.flesh.gone(w);
        self.fences.iter().for_each(|f| w.unfence(f.0));
    }
    // the parts of the body as a pose of all bones has them
    fn parts(&self, s: &Scene, p: &Bones) -> Pose {
        self.hung.iter().zip(&self.nerves.flesh.rig.bones).map(|(h, b)| {
            let q = p.r[h.bone];
            (p.t[h.anchor] + q * (b.mid - s.rest.j[h.anchor]), q)
        }).collect()
    }

    // ---------------- what others want of them, or want to know
    // N in the window: a shove, each from another side
    pub fn poke(&mut self, newtons: f32) {
        let a = self.pushes.len() as f32 * 2.4 + self.age * 1.7;
        self.pushes.push((self.age, CHEST, Vec3::new(a.sin(), 0.0, a.cos()) * newtons, 0.25));
    }
    pub fn shove(&mut self, part: usize, force: Vec3, secs: f32) {
        self.pushes.push((self.age, part.min(self.hung.len() - 1), force, secs.max(0.05)));
    }
    // knocked off their feet: whatever they do or stand against, they go down that way
    pub fn fells(&mut self, way: Vec3) {
        self.nerves.hits(Hit::Down { way: flat(way), fast: None, spin: Vec3::ZERO, why: "knocked down" });
    }
    // brushed in passing
    pub fn flinch(&mut self, dir: Vec3) {
        if self.nerves.plain() && self.acted > 0.4 {
            self.pushes.push((self.age, CHEST, dir.normalize_or_zero() * 60.0, 0.12));
        }
    }
    pub fn carried_at(&self, at: Vec3, rot: Quat) -> (Vec3, Quat) {
        let h = if self.hands[0][0].0.distance(at) < self.hands[1][0].0.distance(at) { self.hands[0] } else { self.hands[1] };
        let d = (h[1].1 * h[0].1.inverse()).normalize();
        (h[1].0 + d * (at - h[0].0), (d * rot).normalize())
    }
    pub fn mass(&self) -> f32 {
        self.kg
    }
    // they go as recorded
    pub fn is_puppet(&self) -> bool {
        matches!(self.nerves.mode, Mode::Quiet | Mode::With { .. })
    }
    // how fast their body really goes over the ground, once it goes by itself
    pub fn carried_off(&self) -> Option<Vec2> {
        (!self.is_puppet()).then(|| flat(self.nerves.flesh.weight().1))
    }
    // they catch themselves: until they stand again the legs go nowhere else
    pub fn halted(&self) -> bool {
        matches!(self.nerves.mode, Mode::Stagger(_))
    }
    // who tumbles: the ground-side of their hips and how fast, if that is fast enough to break something
    pub fn falling(&self, w: &World) -> Option<(Vec3, Vec3)> {
        let (at, _, v, _) = w.now(self.nerves.flesh.parts[PELVIS].id);
        (self.state() == "fall" && v.length() > 2.5).then_some((at - Vec3::Y * 0.2, v))
    }
    pub fn state(&self) -> &'static str {
        match &self.nerves.mode {
            Mode::Quiet | Mode::With { .. } => "anim",
            Mode::Stagger(_) => "balance",
            Mode::Fall(f) => match f.phase {
                fall::Phase::Lie => "down",
                fall::Phase::Up => "rise",
                _ => "fall",
            },
        }
    }

    // ---------------- once for every picture, before the steps of the physics: the recorded pose as it is by now
    pub fn begin_frame(&mut self, s: &mut Scene, dt: f32) {
        let mut wish = self.parts(s, &s.pose);
        self.bare = [std::mem::take(&mut self.bare[1]), wish.clone()];
        // ---- about to run into a wall: the hands go up
        let v = s.mover.as_ref().map_or(Vec2::ZERO, |m| m.velocity());
        let fast = v.length();
        let sees = if fast > 3.0 && s.stage.bodies && s.act.keys().dot(v) > 0.0 && self.plain(s) {
            let at = flat(wish[PELVIS].0);
            Self::wall(&s.stage, at, v / fast, 0.40 + 0.55 * fast, s.act.ground())
                .map(|w| (w, (w.far(at) - 0.28).max(0.0) / (-w.n.dot(v)).max(0.1)))
                .filter(|(w, _)| -w.n.dot(v) > 2.6 && w.top > s.act.ground() + 1.25)
        } else {
            None
        };
        if sees.is_some() && self.nerves.stride.is_none() && self.is_puppet() {
            self.nerves.stride = Some(Box::new(Stride::new(self.nerves.odd)));
        }
        if let Some(q) = &mut self.nerves.stride {
            q.sees(sees);
        }
        // ---- struck on the run they are carried off, and the recorded run with them
        let by = self.nerves.laid(&mut wish, dt.max(1e-4));
        if by != Vec2::ZERO {
            self.bare[1].iter_mut().for_each(|p| p.0 += up(by, 0.0));
            if let Some(m) = &mut s.mover {
                m.shove(by);
            }
        }
        self.was = std::mem::replace(&mut self.wish, wish);
        self.long = dt.max(1e-4);
        self.leapt = self.was[PELVIS].0.distance(self.wish[PELVIS].0) > 0.85;
        if std::mem::take(&mut self.stale) || self.leapt {
            self.was = self.wish.clone();
            self.bare[0] = self.bare[1].clone();
        }
    }
    // is all of the body theirs? What act.rs does with them needs it, and so does what is done with a bag
    fn plain(&self, s: &Scene) -> bool {
        matches!(s.act.name(), "-" | "walk") && !s.mover.as_ref().is_some_and(|m| m.down()) && !s.bags.digging() && !s.bags.handling()
    }
    // What stands in the way of somebody who goes `way` from here, no farther than `far`, and is higher than their hips
    fn wall(stage: &Stage, at: Vec2, way: Vec2, far: f32, y: f32) -> Option<Wall> {
        const R: f32 = 0.10;
        let n = (far / 0.12).ceil();
        let out = |q: Vec2, h: f32| stage.out(q, y + h, R);
        let q = (0..=n as i32).map(|i| at + way * (far * i as f32 / n)).find(|q| out(*q, 0.42).length() > 1e-3)?;
        let by = out(q, 0.42);
        let n = by.normalize();
        if n.dot(way) > -0.2 {
            return None;
        }
        // (inside() of the room a block counts when it is this much higher than where it is asked for)
        let over = if stage.world_mode { 0.48 } else { 0.28 };
        let top = [0.42f32, 0.50, 0.58, 0.66, 0.74, 0.82, 0.92, 1.05, 1.2].into_iter().take_while(|h| out(q, *h).length() > 1e-3).last().unwrap_or(0.42);
        Some(Wall { n, at: (q + by).dot(n) - R, top: y + top + over })
    }
    // Out in the world fences, hedges and what stands in the yards are nothing to the physics. Whoever is thrown against one finds it there all the
    // same, until they are on their feet again
    fn fenced(&mut self, w: &mut World, stage: &Stage, walls: [Option<Wall>; 2], y: f32) {
        const WIDE: f32 = 0.9;
        if self.nerves.plain() && !self.nerves.hit() {
            self.fences.drain(..).for_each(|f| w.unfence(f.0));
            return;
        }
        let at = flat(self.nerves.flesh.weight().0);
        for q in walls.into_iter().flatten() {
            let mid = at - q.n * q.far(at);
            let side = Vec2::new(q.n.y, -q.n.x);
            let known = self.fences.iter().any(|(_, f, m)| f.n.dot(q.n) > 0.95 && (f.at - q.at).abs() < 0.10 && m.distance(mid) < WIDE * 0.6);
            // (no trunk is to be in it already: that would throw them out)
            let clear = self.nerves.flesh.now[..=CHEST].iter().all(|p| q.far(flat(p.0)) > 0.06 || (flat(p.0) - mid).dot(side).abs() > WIDE + 0.1 || p.0.y > q.top + 0.1);
            if !known && clear && self.fences.len() < 6 {
                let thick = (1..=12).map(|k| k as f32 * 0.08).take_while(|d| stage.out(mid - q.n * *d, y + 0.42, 0.02).length() > 1e-3).last().unwrap_or(0.08);
                let (lo, c) = (y - 0.4, mid - q.n * (thick * 0.5));
                let f = w.fence(Vec3::new(c.x, (lo + q.top) * 0.5, c.y), Vec3::new(WIDE, (q.top - lo) * 0.5, thick * 0.5), yawed(q.n.x.atan2(q.n.y)));
                self.fences.push((f, q, mid));
            }
        }
    }
    // the recorded pose is moved: whoever walks goes there, and what was made of this picture goes along
    fn moved(&mut self, s: &mut Scene, by: Vec2, turn: f32) {
        if let Some(m) = &mut s.mover {
            m.loose();
            m.glide(by, turn);
        }
        let (q, about) = (yawed(turn), self.wish[PELVIS].0);
        for p in self.was.iter_mut().chain(&mut self.wish).chain(self.bare.iter_mut().flatten()) {
            *p = (about + q * (p.0 - about) + up(by, 0.0), (q * p.1).normalize());
        }
    }

    // ---------------- before every step of the physics
    pub fn step_before(&mut self, s: &mut Scene, w: &mut World, dt: f32, _i: usize, _steps: usize) {
        self.age += dt;
        // the recorded pose at the end of this step
        let u = (1.0 - (w.over() - dt) / self.long).clamp(0.0, 1.0);
        let (base, bare) = (mixed(&self.was, &self.wish, u), mixed(&self.bare[0], &self.bare[1], u));
        if self.leapt {
            self.nerves.forget();
        }
        let plain = self.plain(s);
        let owned = self.leapt || !plain;
        self.acted = if owned || s.act.name() != "-" { 0.0 } else { self.acted + dt };
        self.nerves.steady = s.stage.steady;
        self.nerves.flesh.strength = self.strength;
        self.strikes(s, plain, dt);
        let firm = 1.0 - 0.6 * s.stage.steady;
        for (from, part, by, secs) in std::mem::take(&mut self.pushes) {
            if from > self.age {
                self.pushes.push((from, part, by, secs));
            } else if !owned || !matches!(self.nerves.mode, Mode::Quiet) {
                if by.length() >= 100.0 {
                    s.act.log.push(format!("body: pushed with {:.0} N for {secs:.2} s", by.length()));
                }
                self.nerves.push(part, by * firm, secs);
            } else if by.length() * firm >= BREAKS {
                self.nerves.push(part, by * firm, secs);
                self.nerves.hits(Hit::Down { way: flat(by), fast: None, spin: Vec3::ZERO, why: "shoved out of what they were doing" });
            }
        }
        // ---- what is round them
        let (me, held) = (flat(base[PELVIS].0), self.held(&base));
        let clip = self.nerves.picture().and_then(|(name, frame)| self.picture(s, name, frame));
        let stage = &s.stage;
        let ground = |p: Vec2, y: f32| {
            let g = stage.ground(p, y, 0.30);
            (g > y - 0.35 && stage.foot_out(p, g, me).length() < 0.03).then_some(g)
        };
        let floor = |p: Vec2, y: f32| stage.ground(p, y, 0.10);
        // (whoever has to catch themselves has an eye for what stands about: where they go, and in front of them)
        let walls = if self.is_puppet() && !self.nerves.hit() || !stage.on {
            [None; 2]
        } else {
            let (at, v) = self.nerves.flesh.weight();
            let (at, v, y) = (flat(at), flat(v), s.act.ground());
            let front = ahead_of(yaw_of(self.nerves.flesh.now[PELVIS].1));
            [if v.length() > 0.25 { Self::wall(stage, at, v.normalize(), 0.95, y) } else { None }, Self::wall(stage, at, front, 0.80, y)]
        };
        if stage.world_mode {
            self.fenced(w, stage, walls, s.act.ground());
        }
        let around = Around {
            ground: &ground, floor: &floor, go: s.act.keys(), speed: s.mover.as_ref().map_or(Vec2::ZERO, |m| m.velocity()), dead: s.hunger.dead(), owned,
            deaf: self.acted < 0.85 || !self.carried.is_empty() || stage.bump.length() > 0.05, stale: self.stale, load: held, clip, bare: Some(&bare), walls,
        };
        self.nerves.step(w, &base, &around, dt);
        // ---- and what becomes of the one who walks
        let told = std::mem::take(&mut self.nerves.told);
        s.act.log.extend(told.say.iter().map(|l| format!("body: {l}")));
        if told.stop {
            if let (Some(m), Some(b)) = (&mut s.mover, &s.bank) {
                m.blocked(b);
            }
        }
        if told.along != Vec2::ZERO {
            // (feet that stand stay where they stand)
            if let Some(m) = &mut s.mover {
                m.glide(told.along, 0.0);
            }
            for p in self.was.iter_mut().chain(&mut self.wish).chain(self.bare.iter_mut().flatten()) {
                p.0 += up(told.along, 0.0);
            }
        }
        if let Some((c, turn)) = told.at {
            let by = c - flat(self.nerves.flesh.rig.weight(&self.wish));
            self.moved(s, by, turn);
        }
        if let Some(hips) = told.put {
            self.moved(s, hips - flat(self.wish[PELVIS].0), 0.0);
        }
        if let (Some(balls), Some(m)) = (told.held, &mut s.mover) {
            (0..2).for_each(|i| m.hold_foot(i, balls[i]));
            self.stale = true;
        }
    }
    // what hangs in each hand, N
    fn held(&self, base: &Pose) -> [f32; 2] {
        let mut load = [0.0f32; 2];
        for &(kg, at) in &self.carried {
            let d = ARM.map(|a| base[a + 3].0.distance(at));
            let both = (d[0] - d[1]).abs() < 0.25;
            for h in 0..2 {
                load[h] += if both { 0.5 } else if d[h] < d[1 - h] { 1.0 } else { 0.0 } * kg * G;
            }
        }
        load
    }
    // one picture of a recording, facing ahead, over the middle of the room
    fn picture(&self, s: &Scene, name: &str, frame: f32) -> Option<Pose> {
        let b = s.bank.as_ref()?;
        let (first, n) = b.named(name)?;
        let p = s.rig.still(&s.d, &s.rest, b, first as f32 + frame.clamp(0.0, n as f32 - 1.0), 0.0, s.clock, s.wide);
        Some(self.parts(s, &p))
    }
    // what they run into, or come down on: act.rs says so
    fn strikes(&mut self, s: &mut Scene, plain: bool, dt: f32) {
        let (knock, trip, tumble) = (s.stage.knock.take(), s.stage.trip.take(), s.stage.tumble.take());
        self.grazed -= dt;
        if matches!(self.nerves.mode, Mode::Fall(_)) {
            return;
        }
        if let Some(v) = tumble {
            // no legs land that: they turn over the way they fly
            let way = flat(v);
            let spin = Vec3::Y.cross(up(way.normalize_or_zero(), 0.0)) * (0.35 * way.length()).min(1.5);
            self.nerves.hits(Hit::Down { way: if way.length() > 0.2 { way } else { ahead_of(yaw_of(self.wish[PELVIS].1)) }, fast: None, spin, why: "will not land on their feet" });
            return;
        }
        if !plain || !self.carried.is_empty() && s.act.name() != "-" {
            return;
        }
        if let Some(k) = knock.filter(|_| self.acted > 0.25) {
            let into = k.into.length();
            // (over what does not reach up to their weight they go head first, if they are fast)
            let (at, y) = (flat(self.wish[PELVIS].0), s.act.ground());
            let low = || Self::wall(&s.stage, at - k.into / into * 0.2, k.into / into, 0.7, y).is_some_and(|w| w.top < y + 0.97);
            if k.stops && (k.low && into > 2.4 || into > 4.4 && low()) {
                self.nerves.hits(Hit::Down { way: k.into, fast: Some(k.into + k.along), spin: Vec3::ZERO, why: "over something low" });
            } else if k.stops && into > 1.6 {
                self.nerves.hits(Hit::Wall { into: k.into, along: k.along });
            } else if !k.stops && into > 1.6 && self.grazed <= 0.0 {
                // in passing: a shoulder
                let by = -k.into.normalize() * (0.22 * into).min(0.9);
                self.nerves.push(CHEST, up(by, 0.0) * (self.kg / 0.12), 0.12);
                self.grazed = 0.7;
            }
        }
        // a crate in the way of somebody who runs takes their legs away
        let ran = s.stage.shoved.length();
        let v = s.mover.as_ref().map_or(Vec2::ZERO, |m| m.velocity());
        let fast = v.length();
        if ran > 0.5 * fast && fast > 3.2 && self.acted > 0.25 && self.is_puppet() {
            self.nerves.hits(Hit::Down { way: v, fast: Some(v), spin: Vec3::ZERO, why: "over something that was in the way" });
        }
        if let Some(v) = trip {
            self.nerves.hits(Hit::Trip(flat(v)));
        }
        // how they stand when nothing is the matter: that is how they want to stand again
        if self.nerves.plain() && fast < 0.05 && self.acted > 0.6 && s.act.name() == "-" {
            self.nerves.stands_like(&self.wish);
        }
    }

    // ---------------- and after it
    pub fn step_after(&mut self, s: &mut Scene, w: &mut World, dt: f32) {
        self.nerves.after(w, dt);
        let f = &self.nerves.flesh;
        s.act.lies(matches!(self.nerves.mode, Mode::Fall(_)).then(|| f.now[PELVIS].0.y));
        let now = self.state();
        if f.loose {
            let (down, fast) = (f.met[HEAD].lies, f.now[HEAD].2.length());
            if down && !self.head_down && fast > 0.6 {
                s.act.log.push(format!("body: head strikes at {fast:.1} m/s"));
            }
            self.head_down = down;
        }
        if now != self.said {
            if now == "fall" {
                // the body has let go of whatever they were doing
                s.act.limp();
                if let Some(m) = &mut s.mover {
                    m.set_airborne(false);
                }
                self.dropped = false;
            }
            self.said = now;
        }
        if now == "fall" && !self.dropped && self.nerves.gone_down() {
            self.dropped = true;
            for i in s.act.fell(&mut s.stage, self.chest_v) {
                s.act.log.push(format!("body: lets go of the {}", s.stage.items[i].kind.name));
            }
        }
        if f.loose {
            self.chest_v = f.now[CHEST].2;
        }
    }

    // ---------------- once for every picture, after the steps: the pose of all bones as the body has it
    pub fn apply_pose(&mut self, s: &mut Scene, w: &World) {
        // (what one sees of the body lags a little behind, by less than a step: that difference comes and goes softly)
        let on = !self.nerves.plain();
        self.shown = if on { (self.shown + self.long / 0.07).min(1.0) } else { (self.shown - self.long / 0.10).max(0.0) };
        for h in 0..2 {
            self.hands[h] = [self.wish[ARM[h] + 3]; 2];
        }
        if self.shown <= 0.0 {
            return;
        }
        let u = smooth(self.shown, 0.0, 1.0);
        let seen: Pose = self.nerves.flesh.parts.iter().zip(&self.wish).map(|(p, q)| {
            let (at, rot) = w.seen(p.id);
            (q.0.lerp(at, u), q.1.slerp(rot, u))
        }).collect();
        for h in 0..2 {
            self.hands[h][1] = seen[ARM[h] + 3];
        }
        let old = s.pose.r.clone();
        let bones = &self.nerves.flesh.rig.bones;
        for (i, b) in s.d.bones.iter().enumerate() {
            let k = self.of[i];
            if k == NO {
                continue;
            }
            let h = &self.hung[k];
            let along = self.nerves.flesh.parts[k].along;
            let on_up = |p: &Bones| p.t[b.parent] + p.r[b.parent] * (s.rest.j[i] - s.rest.j[b.parent]);
            if h.anchor == i {
                // (the first bone of upper arm and thigh takes only part of their turning about themselves, for the skin of shoulder and hip)
                let r = if h.bone == i { seen[k].1 } else { untwist(if b.parent == NO { Quat::IDENTITY } else { s.pose.r[b.parent] }, seen[k].1, along, 0.4) };
                (s.pose.r[i], s.pose.t[i]) = (r, seen[k].0 + seen[k].1 * (s.rest.j[i] - bones[k].mid));
            } else if h.bone == i {
                (s.pose.r[i], s.pose.t[i]) = (seen[k].1, on_up(&s.pose));
            } else if h.twist == i {
                let fore = seen[k].1;
                (s.pose.r[i], s.pose.t[i]) = ((fore * Quat::IDENTITY.slerp(twist(fore.inverse() * seen[k + 1].1, along), 0.55)).normalize(), on_up(&s.pose));
            } else if let Some(&(_, a, c, u)) = self.between.iter().find(|x| x.0 == i) {
                (s.pose.r[i], s.pose.t[i]) = (seen[a].1.slerp(seen[c].1, u), on_up(&s.pose));
            } else {
                // fingers, toes, face: as recorded, on the part that carries them
                (s.pose.r[i], s.pose.t[i]) = ((seen[k].1 * old[h.bone].inverse() * old[i]).normalize(), on_up(&s.pose));
            }
        }
    }
}
