// How a body goes to a thing and comes back up with it (a part of act.rs): recorded people do that (assets/moves/takes.bin, made by
// tools/takes.py). Which take depends on how high the thing lies, on what it weighs and on how many hands it needs. A recording is played down to
// the picture in which its hand is as low as this thing, and goes on from the picture on the way up that is as high; it is laid on the floor so
// that its hand comes down where the thing is, and the feet step there. What is still missing, a few centimetres, limbs.rs bends (`Limbs::reach`).
use super::*;
use crate::human::{Data, Rest, Rig};

pub(super) type Foot = (Vec3, Quat, Quat); // ankle, the foot, its toes
// what there is to know for the choice
pub(super) struct Case {
    pub high: f32,    // the wrist over the floor when it has the thing
    pub heavy: f32,   // 0 nothing .. 1 all they can lift like that
    pub kg: f32,
    pub handle: bool,
    pub dice: u32,    // nobody does it the same way every time
}
struct Clip {
    name: &'static str,
    low: f32,    // the picture in which the hand is lowest, or farthest out
    seek: bool,  // stops on the way down where the hand is high enough
    steps: bool, // the feet go where they were recorded
    tempo: f32,
}
fn choose(c: &Case, two: bool) -> Clip {
    let clip = |name, low, seek, tempo| Clip { name, low, seek, steps: seek, tempo };
    if two {
        return if c.high > 0.92 {
            clip("take_table2", 12.0, false, 1.1)
        } else if c.heavy < 0.30 {
            clip("take_waist", 17.0, true, 1.0)
        } else {
            clip("take_knees", 15.0, true, 1.15 + 0.5 * c.heavy)
        };
    }
    if c.high > 1.06 {
        clip("take_shelf", 22.0, false, 0.72)
    } else if c.high > 0.80 {
        clip("take_table", 9.0, false, 1.35)
    } else if c.kg > 4.0 || c.handle {
        clip("take_case", 16.0, true, 1.15 + 0.4 * c.heavy)
    } else if c.high < 0.30 && c.kg < 1.0 && c.dice % 4 == 3 {
        clip("take_tip", 30.0, true, 0.88)
    } else if c.dice % 2 == 0 {
        clip("take_stoop", 28.0, true, 0.84)
    } else {
        clip("take_bend", 26.0, true, 0.88)
    }
}
#[derive(Clone)]
pub(super) struct Take {
    a: f32,    // its first picture in the bank
    deep: f32, // pictures from there: the hand has it, the same height on the way up, the last one
    up: f32,
    last: f32,
    tempo: f32,
    way: f32,
    shift: Vec3,
    steps: bool,
    from: Option<[Foot; 2]>,
    to: [Foot; 2],
    lifts: [bool; 2], // a leg that is in the air down there
}
// what it takes to show a recorded picture
pub(super) struct Show<'a> {
    pub rig: &'a Rig,
    pub d: &'a Data,
    pub r: &'a Rest,
    pub b: &'a Bank,
    pub clock: f32,
    pub wide: f32,
}
impl<'a> Show<'a> {
    fn still(&self, f: f32, way: f32, by: Vec3) -> Limbs<'a> {
        let mut p = self.rig.still(self.d, self.r, self.b, f, way, self.clock, self.wide);
        p.t.iter_mut().for_each(|t| *t += by);
        Limbs::new(self.rig, self.d, self.r, p, way)
    }
}
fn feet(l: &Limbs) -> [Foot; 2] {
    [0, 1].map(|i| (l.joint("foot", i), l.held("foot", i), l.held("toe3-1", i)))
}
fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}
fn mid(p: impl Iterator<Item = Vec3>) -> Vec3 {
    let (n, s) = p.fold((0.0, Vec3::ZERO), |(n, s), p| (n + 1.0, s + p));
    s / f32::max(n, 1.0)
}
impl Take {
    // l: how they stand; to: the wrists where they have the thing; floor: the ground under them
    pub fn plan(w: &Show, stage: &Stage, l: &Limbs, floor: f32, to: &[(usize, Vec3)], c: &Case) -> Option<Take> {
        let two = to.len() == 2;
        let clip = choose(c, two);
        let name = if !two && to[0].0 == 0 { format!("{}_m", clip.name) } else { clip.name.to_string() };
        let (a, n) = w.b.named(&name)?;
        let (a, last) = (a as f32, n as f32 - 1.01);
        let see = |x: f32| w.still(a + x, l.way, Vec3::ZERO);
        let wrist = |l: &Limbs| mid(to.iter().map(|(k, _)| l.joint("wrist", *k)));
        let (mut deep, mut up) = (clip.low, clip.low);
        if clip.seek {
            let high = |x: f32| wrist(&see(x)).y;
            let want = c.high.max(high(clip.low)) + 0.015;
            while deep > 7.0 && high(deep - 1.0) < want { deep -= 1.0 }
            while up < last - 8.0 && high(up + 1.0) < want { up += 1.0 }
        }
        let down = see(deep);
        let (fa, fb) = (feet(l), feet(&down));
        // the feet go as little as they can, the hand comes as near as they let it
        // (a leg that swings up behind says nothing about where they stand)
        let own = match [0, 1].into_iter().find(|i| fb[*i].0.y > 0.24) {
            Some(i) => level(fa[1 - i].0 - fb[1 - i].0),
            None => level(mid(fa.iter().map(|f| f.0)) - mid(fb.iter().map(|f| f.0))),
        };
        let there = level(mid(to.iter().map(|t| t.1)) - wrist(&down));
        let shift = own + (there - own).clamp_length_max(if clip.steps { 0.24 } else { 0.09 }) + Vec3::Y * floor;
        let mut lifts = [false; 2];
        let to = [0, 1].map(|i| {
            let (p, q, t) = fb[i];
            lifts[i] = p.y > 0.24;
            let p = p + shift;
            let g = stage.ground(v2(p), floor, 0.35) - floor;
            (p + Vec3::Y * if g.abs() < 0.30 { g } else { 0.0 }, q, t)
        });
        Some(Take { a, deep, up, last, tempo: clip.tempo, way: l.way, shift, steps: clip.steps, from: None, to, lifts })
    }
    // the picture in which the hand has it
    pub fn low<'a>(&self, w: &Show<'a>) -> Limbs<'a> {
        w.still(self.a + self.deep, self.way, self.shift)
    }
    pub fn stands(&self, l: &Limbs) -> [Vec3; 2] {
        if self.steps { self.to.map(|f| f.0) } else { [0, 1].map(|k| l.joint("foot", k)) }
    }
    // how long down and up again, as recorded
    pub fn long(&self) -> (f32, f32) {
        ((self.deep / 30.0 * self.tempo).max(0.34), ((self.last - self.up) / 30.0 * self.tempo).max(0.42))
    }
    // The body at t: down until t1, up again from t2 on, which takes `up`. now: how they stand by themselves, and their feet
    pub fn pose(&mut self, w: &Show, now: &Limbs, own: [Foot; 2], t: f32, t1: f32, t2: f32, up: f32) -> (Pose, [Foot; 2]) {
        let ease = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
        let x = if t < t2 { self.deep * ease(t / t1) } else { self.up + (self.last - self.up) * ease((t - t2) / up) };
        let mut l = w.still(self.a + x, self.way, self.shift);
        if self.up != self.deep && t > t1 - 0.05 && t < t2 + 0.05 {
            let k = smooth((t - t1 + 0.05) / (t2 - t1 + 0.10));
            let (y, k) = if t < t2 { (self.up, 1.0 - k) } else { (self.deep, k) };
            l.blend(&w.still(self.a + y, self.way, self.shift).pose, k);
        }
        let recorded = feet(&l);
        let on = smooth(t / (t1 * 0.62)) * (1.0 - smooth((t - t2 - up * 0.50) / (up * 0.50)));
        l.blend(&now.pose, on);
        if !self.steps {
            return (l.pose, own);
        }
        let from = *self.from.get_or_insert(own);
        let back = smooth((t - t2) / (up * 0.45));
        // the foot that has farther to go steps first
        let far = [0, 1].map(|i| level(self.to[i].0 - from[i].0).length());
        let f = std::array::from_fn(|i| {
            let late = if far[i] >= far[1 - i] { 0.0 } else { 0.22 };
            let (a, b) = (from[i], own[i]);
            let base = (a.0.lerp(b.0, back), a.1.slerp(b.1, back), a.2.slerp(b.2, back));
            let to = if self.lifts[i] { recorded[i] } else { self.to[i] };
            let (go, home) = (((t / t1 - 0.03 - late) / 0.58).clamp(0.0, 1.0), (((t - t2) / up - 0.34 - late) / 0.42).clamp(0.0, 1.0));
            let u = smooth(go) * (1.0 - smooth(home));
            let arc = if self.lifts[i] { 0.0 } else { (std::f32::consts::PI * go).sin().max((std::f32::consts::PI * home).sin()) };
            // (from where it stands now to where it stands then: over the floor, not along it)
            let gap = level(to.0 - base.0).length();
            (base.0.lerp(to.0, u) + Vec3::Y * arc * (gap * 0.45).min(0.07), base.1.slerp(to.1, u), base.2.slerp(to.2, u))
        });
        (l.pose, f)
    }
}
