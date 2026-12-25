// What somebody does about it when something happens to them. There is one body (flesh.rs) and always one pose for all of it, and here is
// decided which:
//   Quiet    the recorded pose, exactly. Nothing is reckoned
//   With     the recorded pose, by their own strength: what is struck gives a little, and the walk goes on. Struck on the run they go on
//            as well, but have to catch themselves meanwhile (stride.rs)
//   Stagger  thrown off balance: steps of their own (balance.rs plans them, stagger.rs makes the pose)
//   Fall     no step helps any more (fall.rs)
// Nothing in here knows the game: `Around` tells what is there, `Told` what becomes of the one who walks (cargo test moving_)
use super::balance::{ahead_of, seen, smooth, wrap, Balance, Foot, Skill, Wall};
use super::fall::{Fall, Phase};
use super::effort::turned;
use super::flesh::{speeds, treading, Flesh, How};
use super::phys::World;
use super::stagger::{flat, up, yaw_of, Fade, Pose, Rig, Stagger, ARM, CHEST, LEG, PELVIS};
use super::stride::Stride;
use glam::{Quat, Vec2, Vec3};

pub struct Around<'a> {
    pub ground: &'a dyn Fn(Vec2, f32) -> Option<f32>, // for a foot that comes from this height; none where no foot can stand
    pub floor: &'a dyn Fn(Vec2, f32) -> f32,          // whatever is there
    pub go: Vec2,                                     // where they are told to go, over the ground
    pub speed: Vec2,                                  // how fast the recorded walk goes
    pub dead: bool,
    pub owned: bool, // they do something that needs all of the body, a jump or a reach: then there is only the recorded pose
    pub deaf: bool,  // and whatever touches them at the moment is meant to
    pub stale: bool, // the recorded pose of this picture was made before it was told where it belongs
    pub load: [f32; 2], // what hangs in each hand, N
    pub clip: Option<Pose>, // the picture out of the recording that `Told::picture` asked for
    pub bare: Option<&'a Pose>, // the recorded pose without what `Nerves::laid` has laid over it
    pub walls: [Option<Wall>; 2], // what stands where they are going, and what stands in front of them
}
// something happens to them that is not simply a push
#[derive(Clone, Copy, Debug)]
pub enum Hit {
    Wall { into: Vec2, along: Vec2 }, // they ran into something that stands fast, so fast, and got no farther
    Trip(Vec2),                       // their feet stay behind, the trunk goes on so much faster
    Down { way: Vec2, fast: Option<Vec2>, spin: Vec3, why: &'static str }, // whatever they do, they go down now, and turn as they do
}
// what the one who walks is to do about it
#[derive(Default, Debug)]
pub struct Told {
    pub stop: bool,                   // the legs are not theirs any more: the recorded walk stands still from now on
    pub at: Option<(Vec2, f32)>,      // the weight of the recorded pose belongs here now, and it is to turn by so much
    pub put: Option<Vec2>,            // or its hips do: they lie there
    pub held: Option<[Vec2; 2]>,      // the balls of its feet stand here from now on. It takes over
    pub along: Vec2,                  // the body does not get on as fast, or gets on faster: the walk goes with it, by so much
    pub say: Vec<String>,
}
#[derive(Clone, Copy, Debug)]
pub struct Push {
    pub part: usize,
    pub force: Vec3,
    pub left: f32, // seconds
}
pub enum Mode {
    Quiet,
    With { calm: f32 }, // for so long nothing has happened any more
    Stagger(Box<Stagger>),
    Fall(Box<Fall>),
}
// from the pose they were in over into the recorded one, which goes on by itself meanwhile
struct Ease {
    from: Pose,
    fast: [Vec3; 3], // hips and feet, as they went
    off: Option<([Fade; 3], Vec<Fade>)>,
    t: f32,
    half: f32,
}
pub struct Nerves {
    pub flesh: Flesh,
    pub mode: Mode,
    pub pushes: Vec<Push>,
    pub skill: Skill,
    pub odd: f32, // -1 to 1: no two falls are alike
    pub steady: f32, // 0 to 1: they hold on to something
    was: Pose,  // where all of it was to be after the last step
    base: Pose, // and the recorded pose then
    moved: (Vec<Vec3>, Vec<Vec3>),
    fresh: bool,
    leapt: bool, // the recorded pose has been put somewhere else: that was no movement
    half: f32,   // how soon the recorded pose is to have them again
    ease: Option<Ease>,
    felt: Vec2,  // N s, what things gave them over the last tenth of a second
    pressed: Vec2, // and what people did
    speed: Vec2, // of the recorded walk
    lost: f32,   // for so long no step has helped
    stuck: f32,  // for so long something has held them while the recorded pose went on
    bounce: Option<(Vec2, f32)>, // they push themselves off what they have run into, so fast, once it has stopped them
    floor: f32,  // how high it is under their hips
    stance: Option<[Foot; 2]>, // how they stand when nothing is the matter, as seen from between the feet
    pub stride: Option<Box<Stride>>, // what is laid over the recorded run
    hit: Option<Hit>,
    pub told: Told,
}
// a push below this many m/s only moves what it strikes
const LIGHT: f32 = 0.15;
const PRESSED: f32 = 0.80; // and so much is it when it comes from somebody who has lost their balance themself: flung at them, not leaning on them
const FAST: f32 = 1.9;
const SOFT: f32 = 0.80; // so much of a shove that is only told, and not given by another body, reaches them
const SPREAD: [f32; 3] = [0.50, 0.25, 0.25]; // over chest, back and hips
const STEPS: u32 = 3; // and after so many it has to be over
const CRASH: f32 = 4.9; // m/s into something that stands fast: nobody stays on their feet after that

impl Nerves {
    pub fn new(flesh: Flesh) -> Nerves {
        let n = flesh.parts.len();
        let was = flesh.seen();
        // (somebody who has never stood still yet: about so far apart, the toes a little outward)
        let long = (flesh.rig.leg(0).0 + flesh.rig.leg(0).1) / 0.78;
        let stance = [0.135, -0.135].map(|x: f32| Foot { at: Vec2::new(x * long, 0.0), yaw: x.signum() * 0.15, high: 0.0 });
        Nerves {
            flesh, mode: Mode::Quiet, pushes: vec![], skill: Skill::default(), odd: 0.3, steady: 0.0, base: was.clone(), was, moved: (vec![Vec3::ZERO; n], vec![Vec3::ZERO; n]), fresh: true, leapt: false, half: 0.10, ease: None,
            felt: Vec2::ZERO, pressed: Vec2::ZERO, speed: Vec2::ZERO, lost: 0.0, stuck: 0.0, bounce: None, floor: 0.0, stance: Some(stance), stride: None, hit: None, told: Told::default(),
        }
    }
    pub fn quiet(&self) -> bool {
        matches!(self.mode, Mode::Quiet)
    }
    // nothing but the recorded pose, and nothing left over that would still have to fade
    pub fn plain(&self) -> bool {
        self.quiet() && self.ease.is_none() && !self.flesh.loose
    }
    // all of what was going on is over: they are somewhere else
    pub fn forget(&mut self) {
        (self.mode, self.fresh, self.ease, self.felt, self.pressed, self.lost, self.stride, self.hit, self.bounce) = (Mode::Quiet, true, None, Vec2::ZERO, Vec2::ZERO, 0.0, None, None, None);
        self.pushes.clear();
    }
    pub fn hits(&mut self, hit: Hit) {
        self.hit = Some(hit);
    }
    pub fn hit(&self) -> bool {
        self.hit.is_some()
    }
    // Once for every picture: what becomes of the recorded pose when something has struck them on the run. Says how far it has carried them off
    pub fn laid(&mut self, base: &mut Pose, dt: f32) -> Vec2 {
        let Some(s) = &mut self.stride else { return Vec2::ZERO };
        let by = s.lay(&self.flesh.rig, base, dt);
        if s.over() {
            self.stride = None;
        }
        by
    }
    // which picture of a recording is needed for the next step
    pub fn picture(&self) -> Option<(&'static str, f32)> {
        match &self.mode {
            Mode::Fall(f) => f.picture(),
            _ => None,
        }
    }
    // they are really going down: whoever holds something lets go of it
    pub fn gone_down(&self) -> bool {
        let f = &self.flesh;
        self.high() < 0.72 || (f.now[CHEST].1 * Vec3::Y).y < 0.64 || (0..f.parts.len()).any(|k| f.met[k].lies && k != LEG[0] + 2 && k != LEG[1] + 2)
    }
    // how high their hips are over the ground, as a share of the length of their legs
    fn high(&self) -> f32 {
        let f = &self.flesh;
        (f.now[PELVIS].0.y - self.floor) / (f.rig.leg(0).0 + f.rig.leg(0).1 + f.rig.ankle(0))
    }
    pub fn push(&mut self, part: usize, force: Vec3, secs: f32) {
        self.pushes.push(Push { part, force: force * SOFT, left: secs });
    }

    // Before a step of the physics. `base`: the recorded pose as it is at the end of this step, in the room
    pub fn step(&mut self, w: &mut World, base: &Pose, around: &Around, dt: f32) {
        if std::mem::take(&mut self.fresh) {
            (self.was, self.base, self.ease, self.leapt) = (base.clone(), base.clone(), None, false);
            if self.flesh.loose {
                let still = vec![Vec3::ZERO; base.len()];
                self.flesh.put(w, base, &still, &still);
            }
        }
        if self.flesh.loose {
            self.flesh.sense(w);
        }
        if around.owned && !matches!(self.mode, Mode::Quiet | Mode::Fall(_)) {
            (self.mode, self.half) = (Mode::Quiet, 0.08);
        }
        if around.owned || !matches!(self.mode, Mode::Quiet | Mode::With { .. }) {
            self.stride = None;
        }
        // (whoever has died does not catch themselves any more)
        if around.dead && matches!(self.mode, Mode::With { .. } | Mode::Stagger(_)) {
            let v = flat(self.flesh.weight().1) + self.coming(0.0).unwrap_or_default();
            self.falls(if v.length() > 0.2 { v } else { ahead_of(yaw_of(self.flesh.now[PELVIS].1)) }, 0.0, "dies");
        }
        // ---- the recorded pose has them again: from here, and as fast as they go
        if self.quiet() && self.flesh.loose {
            let k = [PELVIS, LEG[0] + 2, LEG[1] + 2];
            self.was = self.flesh.seen();
            self.ease = Some(Ease { from: self.was.clone(), fast: k.map(|k| self.flesh.now[k].2), off: None, t: 0.0, half: self.half });
        }
        // ---- over from what was there into the recorded pose
        let mut goal = base.clone();
        if let Some(e) = &mut self.ease {
            if around.stale && e.off.is_none() {
                goal = e.from.clone(); // (it is not known yet where that will be)
            } else {
                let k = [PELVIS, LEG[0] + 2, LEG[1] + 2];
                let goes = if std::mem::take(&mut self.leapt) { [up(around.speed, 0.0), Vec3::ZERO, Vec3::ZERO] } else { k.map(|k| (base[k].0 - self.base[k].0) / dt) };
                goal = e.into(&self.flesh.rig, base, goes, dt);
                if e.t >= e.half * 5.5 {
                    self.ease = None;
                }
            }
        }
        (self.base, self.speed) = (base.clone(), around.speed);
        self.moved = speeds(&self.was, &goal, dt);
        if self.quiet() {
            self.flesh.put(w, &self.was, &self.moved.0, &self.moved.1);
            if around.owned || around.deaf {
                (self.felt, self.pressed) = (Vec2::ZERO, Vec2::ZERO);
            }
            if !around.owned && (!self.pushes.is_empty() || self.touched().length() > 3.5 || self.stride.is_some()) {
                self.flesh.wake(w, &self.was, &self.moved.0, &self.moved.1);
                self.flesh.sense(w);
                self.mode = Mode::With { calm: 0.0 };
            }
        }
        self.floor = (around.floor)(flat(base[PELVIS].0), base[PELVIS].0.y);
        if let Some(hit) = self.hit.take().filter(|_| !matches!(self.mode, Mode::Fall(_))) {
            if self.quiet() {
                if let Hit::Down { spin, .. } = hit {
                    // (all of them turns, about where their weight is)
                    let c = self.flesh.rig.weight(&self.was);
                    for k in 0..self.was.len() {
                        self.moved.0[k] += spin.cross(self.was[k].0 - c);
                        self.moved.1[k] = self.moved.1[k].clamp_length_max(5.0) * 0.5 + spin;
                    }
                }
                // (the recorded walk has been stopped already. Their body has not)
                if let Hit::Wall { into, along } | Hit::Down { fast: Some(into), way: along, .. } = hit {
                    let fast = if let Hit::Wall { .. } = hit { into + along } else { into };
                    let bones = &self.flesh.rig.bones;
                    let now = flat(self.moved.0.iter().zip(bones).map(|(v, b)| *v * b.kg).sum::<Vec3>() / self.flesh.rig.kg);
                    self.moved.0.iter_mut().for_each(|v| *v += up(fast - now, 0.0));
                }
                self.flesh.wake(w, &self.was, &self.moved.0, &self.moved.1);
                for (k, p) in self.flesh.parts.iter().enumerate() {
                    w.put(p.id, self.was[k].0, self.was[k].1, self.moved.0[k], self.moved.1[k]);
                }
                self.flesh.sense(w);
                self.mode = Mode::With { calm: 0.0 };
            }
            match hit {
                Hit::Down { way, why, .. } => self.falls(way, 0.08, why),
                Hit::Trip(by) => {
                    let odd = self.odd;
                    self.stride.get_or_insert_with(|| Box::new(Stride::new(odd))).trip(by);
                    self.told.say.push("stumbles out of a hard landing".into());
                }
                Hit::Wall { into, along } if matches!(self.mode, Mode::With { .. }) => {
                    // it stops them, and they push themselves off it. Above a certain speed that is more than their feet can catch
                    let fast = into.length();
                    let off = if fast > CRASH { 0.42 * fast } else { (0.30 * fast).clamp(0.30, 1.35) };
                    self.bounce = Some((-into.normalize_or_zero() * off, 0.0));
                    self.staggers(along * 0.5 + if around.walls[0].is_some() { into } else { into * 0.2 }, false, around);
                    self.told.say.push(format!("runs into something at {fast:.1} m/s"));
                }
                Hit::Wall { .. } => {}
            }
        }
        // ---- off the wall again: as hard as it takes until they go that fast
        if let Some((off, t)) = &mut self.bounce {
            *t += dt;
            let (way, gone) = (off.normalize_or_zero(), flat(self.flesh.weight().1));
            let left = off.length() - gone.dot(way);
            if left < 0.05 || *t > 0.35 || !matches!(self.mode, Mode::Stagger(_)) {
                self.bounce = None;
            } else if gone.dot(way) > -0.6 || *t > 0.16 {
                self.pushes.push(Push { part: CHEST, force: up(way, 0.0) * (left / 0.05).min(11.0) * self.flesh.rig.kg, left: dt });
            }
        }
        // ---- what pushes them, and what they do about it
        self.answer(around);
        let mut pushed = vec![];
        for p in &mut self.pushes {
            let share = (p.left / dt).min(1.0);
            // (somebody who shoves another one leans on all of their trunk)
            for (k, much) in if p.part == CHEST { [(CHEST, SPREAD[0]), (CHEST - 1, SPREAD[1]), (PELVIS, SPREAD[2])] } else { [(p.part, 1.0), (p.part, 0.0), (p.part, 0.0)] } {
                if much > 0.0 {
                    let id = self.flesh.parts[k].id;
                    let at = w.middle(id);
                    w.blow(id, p.force * (much * share * dt), at);
                    pushed.push((k, p.force * (much * share)));
                }
            }
            if let Some(s) = &mut self.stride {
                s.struck(flat(p.force) * (share * dt / self.flesh.rig.kg));
            }
            p.left -= dt;
        }
        self.pushes.retain(|p| p.left > 1e-4);
        // (what they carry hangs in their hands)
        if self.flesh.loose {
            for i in 0..2 {
                let (k, by) = (ARM[i] + 3, Vec3::NEG_Y * around.load[i]);
                w.force(self.flesh.parts[k].id, by, Vec3::ZERO);
                if around.load[i] > 0.0 {
                    pushed.push((k, by));
                }
            }
        }
        self.flesh.firm(dt);
        if let Some(s) = &mut self.stride {
            s.go(dt);
        }
        // (whoever gets up does not shove away who stands over them)
        let free = matches!(self.mode, Mode::Stagger(_) | Mode::Fall(_));
        let rises = matches!(&self.mode, Mode::Fall(f) if f.phase == Phase::Up);
        self.flesh.mingles(w, free && !rises);
        if free {
            self.flesh.passes(w, [false; 2]);
        }
        let mode = std::mem::replace(&mut self.mode, Mode::Quiet);
        self.mode = match mode {
            Mode::Quiet => Mode::Quiet,
            Mode::With { calm } => self.with(w, &goal, calm, pushed, around, dt),
            Mode::Stagger(s) => self.stagger(w, around.bare.unwrap_or(base), s, pushed, around, dt),
            Mode::Fall(f) => self.fall(w, f, base, around, dt),
        };
        self.was = goal;
    }
    // the pushes that are about to come, all of them together, as a change of speed over the ground
    fn coming(&self, dt: f32) -> Option<Vec2> {
        (!self.pushes.is_empty()).then(|| self.pushes.iter().map(|p| flat(p.force) * p.left.max(dt)).sum::<Vec2>() / self.flesh.rig.kg)
    }
    // N s, what has touched them lately. Somebody who leans on them or brushes them in stumbling is nothing: they stand like a post
    fn touched(&self) -> Vec2 {
        self.felt + if self.pressed.length() > PRESSED * self.flesh.rig.kg { self.pressed } else { Vec2::ZERO }
    }
    // does it take more than going on?
    fn answer(&mut self, around: &Around) {
        if !matches!(self.mode, Mode::With { .. }) {
            return;
        }
        let kg = self.flesh.rig.kg;
        // (struck on the run, and by now they have stopped or been stopped: then their own feet have to catch the rest of it)
        if let Some(u) = self.stride.as_ref().map(|s| s.u).filter(|u| u.length() > 0.50 && around.speed.length() < FAST - 0.3) {
            self.staggers(around.speed + u, true, around);
            return;
        }
        let felt = self.touched() / kg;
        let by = self.coming(0.0).unwrap_or_default() * (1.0 - 0.6 * self.steady) + felt;
        for p in &self.pushes {
            self.flesh.slack(p.part, smooth(p.force.length() * p.left, 4.0, 40.0));
        }
        if by.length() < LIGHT {
            return;
        }
        let v = around.speed;
        if v.length() < FAST {
            // they stand, or walk: their own feet, from where they are
            self.staggers(v, true, around);
            self.told.say.push(format!("staggers: {:.2} m/s", by.length()));
            return;
        }
        // on the run nobody stops for it, unless it is too much for any leg
        if by.length() > if by.normalize().dot(v.normalize()) > 0.7 { 2.0 } else { 1.7 } {
            self.falls(by + v, 0.08, "struck on the run");
        } else if self.stride.is_none() {
            let mut s = Stride::new(self.odd);
            s.struck(felt);
            self.stride = Some(Box::new(s));
            self.told.say.push(format!("stumbles on the run: {:.2} m/s", by.length()));
        }
    }
    // From now on they go by their own feet, from where those are. `v`: how fast they go. `on`: a foot in the air goes on to where it helps them.
    // Otherwise it only comes down
    fn staggers(&mut self, v: Vec2, on: bool, around: &Around) {
        let rig = &self.flesh.rig;
        let now = if self.flesh.loose { self.flesh.seen() } else { self.was.clone() };
        let yaw = yaw_of(now[PELVIS].1);
        let ankle = [0, 1].map(|i| rig.joint(&now, LEG[i] + 2));
        let feet = [0, 1].map(|i| Foot { at: flat(ankle[i]), yaw: yaw_of(now[LEG[i] + 2].1), high: (around.floor)(flat(ankle[i]), ankle[i].y) });
        let mut b = Balance::new(flat(rig.weight(&now)), v, yaw, feet, self.skill);
        if let Some(rest) = self.stance {
            b.rest = rest;
        }
        // (so fast goes this place on a foot)
        let fast = |i: usize, x: Vec3| self.flesh.now[LEG[i] + 2].2 + self.flesh.now[LEG[i] + 2].3.cross(x - self.flesh.now[LEG[i] + 2].0);
        if on {
            b.goes_on([0, 1].map(|i| {
                let (k, ball) = (LEG[i] + 2, rig.ball[i]);
                let heel = Vec3::new(rig.bones[k].at.x, ball.y, rig.bones[k].at.z - 0.05);
                let (ball, heel) = (rig.on(&now, k, ball), rig.on(&now, k, heel));
                ball.y.min(heel.y) - feet[i].high > 0.05 || flat(fast(i, ball)).length() > 0.6
            }), around.ground);
        }
        let mut s = Stagger::new(b, rig, &now);
        (s.odd, s.touch) = (self.odd, self.stride.as_ref().map_or(0.0, |s| s.up));
        // (and both of them start from where they are, however far that is from the plan)
        s.starts(rig, &now, [0, 1].map(|i| fast(i, ankle[i])));
        self.told.stop = true;
        self.lost = 0.0;
        self.stride = None;
        self.mode = Mode::Stagger(Box::new(s));
    }
    fn falls(&mut self, way: Vec2, late: f32, why: &str) {
        self.told.stop = true;
        self.stride = None;
        self.told.say.push(format!("falls ({why})"));
        self.mode = Mode::Fall(Box::new(Fall::new(&self.flesh.rig, &self.flesh.seen(), way, late, self.odd)));
        self.odd = (self.odd + 1.618 + 1.0).rem_euclid(2.0) - 1.0;
    }

    // ---------------- goes on with what they did
    fn with(&mut self, w: &mut World, goal: &Pose, calm: f32, pushed: Vec<(usize, Vec3)>, around: &Around, dt: f32) -> Mode {
        // ---- Nobody hooks an arm or a leg into what they run past. Only the hands that go up against a wall are to find it there
        let braced = self.stride.as_ref().is_some_and(|s| s.up > 0.2);
        self.flesh.passes(w, [!braced, true]);
        // ---- The body and the walk stay together: the walk goes with the body. If something that stands fast holds the body all the same, they
        // go on from what their body really does, and not from where the recorded pose has got to without it
        let off = flat(self.flesh.now[PELVIS].0 - self.was[PELVIS].0);
        let far = off.length();
        let held = (0..self.flesh.parts.len()).any(|k| k != LEG[0] + 2 && k != LEG[1] + 2 && flat(self.flesh.met[k].still).length() > 60.0);
        self.stuck = if held && far > 0.12 { self.stuck + dt } else { 0.0 };
        let bent = (self.flesh.now[CHEST].1 * Vec3::Y).angle_between(self.was[CHEST].1 * Vec3::Y);
        if self.stuck > 0.08 || far > 0.45 || bent > 0.65 {
            let v = flat(self.flesh.weight().1);
            self.stuck = 0.0;
            self.staggers(v, true, around);
            self.told.say.push(format!("caught on something: {:.1} instead of {:.1} m/s, {far:.2} m off, bent by {:.0} degrees", v.length(), around.speed.length(), bent.to_degrees()));
            return std::mem::replace(&mut self.mode, Mode::Quiet);
        }
        let by = off.normalize_or_zero() * ((far - 0.06).max(0.0) * (14.0 * dt).min(0.5));
        let mut goal = goal.clone();
        if by != Vec2::ZERO {
            self.told.along = by;
            self.flesh.shift(up(by, 0.0), Vec3::ZERO, [1.0; 2]);
            [&mut self.was, &mut self.base, &mut goal].into_iter().flatten().for_each(|p| p.0 += up(by, 0.0));
        }
        let goal = &goal;
        let busy = !pushed.is_empty() || self.touched().length() > 2.0 || self.flesh.tone.iter().any(|t| *t < 0.95);
        let calm = if busy || self.stride.is_some() { 0.0 } else { calm + dt };
        let fast = self.moved.0[PELVIS].length();
        let rig = &self.flesh.rig;
        let ground = [0, 1].map(|i| rig.on(goal, LEG[i] + 2, rig.ball[i]).y);
        let low = ground[0].min(ground[1]);
        let held = treading(rig, &self.was, goal, dt, [low; 2]);
        // (whatever is recorded can be held, also a strike with all of the trunk in it, which no feet could carry)
        let help = if fast < 4.0 { [400.0, 600.0, 220.0] } else { [600.0, 900.0, 220.0] };
        let how = How { stand: held.map(|h| h as u32 as f32), air: held.map(|h| !h), help, gait: true, pushed, ..Default::default() };
        self.flesh.follow(w, goal, &how, dt);
        if calm > 0.35 {
            self.half = 0.06;
            return Mode::Quiet;
        }
        Mode::With { calm }
    }

    // ---------------- off balance
    fn stagger(&mut self, w: &mut World, base: &Pose, mut s: Box<Stagger>, pushed: Vec<(usize, Vec3)>, around: &Around, dt: f32) -> Mode {
        let kg = self.flesh.rig.kg;
        let hips = self.flesh.now[PELVIS].0.y;
        // ---- what pushes them: they feel it, and how high it strikes
        s.b.push = Vec2::ZERO;
        for (k, f) in &pushed {
            let by = flat(*f) / kg;
            s.b.push += by;
            s.struck(by * dt, self.flesh.now[*k].0.y - hips);
        }
        s.b.wall = around.walls[0].or(around.walls[1]);
        s.front = around.walls[1];
        let mut pushed = pushed;
        for (k, m) in self.flesh.met.iter().enumerate() {
            let foot = k == LEG[0] + 2 || k == LEG[1] + 2;
            // (what stands fast stops them, it does not throw them back: no more of that than there is of their speed)
            let still = if foot { Vec2::ZERO } else { flat(m.still) * dt / kg };
            let still = still.clamp_length_max((-s.b.v.dot(still.normalize_or_zero())).max(0.0));
            let by = flat(m.things + m.people) / kg + still;
            if by.length() * kg > 0.2 {
                s.struck(by, self.flesh.now[k].0.y - hips);
                pushed.push((k, up(by, 0.0) * (kg / dt)));
            }
        }
        // ---- the plan goes by what the body really does
        let (c, v) = self.flesh.weight();
        let (dc, dv) = (flat(c) - s.b.c, flat(v) - s.b.v);
        s.b.c += dc * (7.0 * dt);
        s.b.v += dv * (5.0 + 35.0 * smooth(dv.length(), 0.25, 0.7)) * dt;
        let now = self.flesh.seen();
        for i in 0..2 {
            // a foot that has come down stands where it really came down, and one that has slid, where it is by now
            let up = s.b.swing.is_some_and(|q| q.leg == i && q.t >= 0.0);
            let off = flat(self.flesh.rig.joint(&now, LEG[i] + 2) - self.flesh.rig.joint(&self.flesh.goal, LEG[i] + 2));
            if !up && self.flesh.load(i) > 25.0 && (s.stood(i) < 0.15 || off.length() > 0.03) {
                s.b.feet[i].at += off * (dt * 10.0);
            }
        }
        let steps = s.b.steps;
        let goal = s.tick(&self.flesh.rig, base, dt, around.ground);
        let landed = s.b.steps > steps;

        // ---- is it lost? They look when the push is over, and again whenever a foot has come down
        let pushing = !self.pushes.is_empty() || self.bounce.is_some();
        let out = s.b.out().length();
        if s.b.since > 0.10 && !pushing && (landed || self.lost > 0.0 || s.b.since < 0.45) {
            let o = s.b.outlook(around.ground);
            // (whoever is nearly at rest does not go down any more, they take one more small step)
            let still = s.b.v.length() < 0.65;
            let much = o.lost.is_some() || !still && (s.b.steps + o.steps > STEPS + 1 || s.b.steps >= STEPS && out > 0.05);
            self.lost = if much { self.lost + dt } else { 0.0 };
        }
        let trunk = (self.flesh.now[CHEST].1 * Vec3::Y).y;
        let low = self.high() < 0.64;
        let apart = dc.length() > 0.35;
        // (The foot that is on its way still comes down: that it does not help is what makes a fall of it. Not when it goes ahead: there it does
        // not get far enough any more, and they go down on that knee)
        let ahead = seen(flat(v), s.b.yaw).normalize_or_zero().y;
        let foot = s.b.swing.is_some_and(|q| q.t >= 0.0 && q.u() < if ahead > 0.6 { 0.35 } else { 0.95 } && s.b.steps == 0);
        if self.lost > 0.04 && !foot || trunk < 0.45 || low || apart {
            let fast = flat(v);
            let way = if fast.length() > 0.3 { fast } else { flat(self.flesh.now[CHEST].1 * Vec3::Y) };
            let why = format!("after {} steps: {:.1} m/s, leaning {:.0} degrees, {out:.2} m out{}{}", s.b.steps, fast.length(), trunk.clamp(-1.0, 1.0).acos().to_degrees(), if low { ", low" } else { "" }, if apart { ", apart" } else { "" });
            self.falls(way, if s.b.since > 0.25 { 0.0 } else { 0.08 }, &why);
            return std::mem::replace(&mut self.mode, Mode::Quiet);
        }

        // ---- and follows
        let air = [0, 1].map(|i| s.b.swing.is_some_and(|q| q.leg == i && q.t >= 0.0));
        // (what holds them back is only there for the blow and for every step: nobody hangs on it)
        let long = if s.b.steps == 0 { s.b.since } else { s.b.since.min(s.b.both) };
        let still = 1.0 - 0.7 * smooth(long, 0.6, 1.0);
        let how = How { stand: air.map(|a| if a { 0.0 } else { 1.0 }), air, help: [150.0 * still, 150.0, 60.0], pushed, ..Default::default() };
        self.flesh.follow(w, &goal, &how, dt);
        s.gave(self.flesh.last.left.1);

        // ---- the recorded pose goes along underneath, and takes over when it is all over, or when they are told to go
        let yaw = wrap(s.b.yaw - yaw_of(base[PELVIS].1));
        self.told.at = Some((s.b.c, yaw));
        let fine = s.b.swing.is_none() && s.b.out() == Vec2::ZERO;
        let done = fine && s.b.quiet > 0.22 && s.calm() && (s.b.beside(0).at.distance(s.b.feet[0].at) < 0.16);
        let goes = fine && around.go.length() > 0.3 && s.b.since > 0.35 && s.b.v.length() < 1.4;
        // (nor does anybody go on treading about for ever)
        let enough = s.b.steps >= 2 * STEPS && s.b.swing.is_none() && s.b.v.length() < 0.5;
        if done || goes || enough {
            self.told.held = Some([0, 1].map(|i| flat(self.flesh.ball(i))));
            self.told.say.push(format!("stands again after {:.2} s, {} steps", s.b.since, s.b.steps));
            (self.leapt, self.half) = (true, if goes { 0.08 } else { 0.10 });
            return Mode::Quiet;
        }
        Mode::Stagger(s)
    }

    // ---------------- down
    fn fall(&mut self, w: &mut World, mut f: Box<Fall>, base: &Pose, around: &Around, dt: f32) -> Mode {
        if f.phase == Phase::Up {
            return self.rise(w, f, base, around, dt);
        }
        let was = f.phase;
        f.tick(&mut self.flesh, w, around.floor, around.dead, dt);
        if f.phase != was && f.phase == Phase::Lie {
            self.told.say.push(format!("lies still after {:.2} s, struck with {:.1} m/s at the most", f.all, f.hard.0));
        }
        self.told.put = Some(flat(self.flesh.now[PELVIS].0));
        // ---- and up again: soon when they are told to go, after a moment otherwise
        let wait = if around.go.length() > 0.3 { 0.35 } else { (0.9 + 0.25 * (f.hard.0 - 2.0)).clamp(0.9, 1.8) };
        if f.phase == Phase::Lie && f.t > wait && !around.dead {
            f.rises(&self.flesh);
            self.told.say.push(format!("gets up over {}", if f.rise.as_ref().is_some_and(|r| r.sits) { "sitting" } else { "both hands" }));
        }
        Mode::Fall(f)
    }
    fn rise(&mut self, w: &mut World, mut f: Box<Fall>, base: &Pose, around: &Around, dt: f32) -> Mode {
        let hips = self.flesh.now[PELVIS];
        self.told.put = Some(flat(hips.0));
        let Some(r) = &mut f.rise else { return Mode::Fall(f) };
        let Some(clip) = &around.clip else {
            // (the first step of it: the picture is asked for only now)
            f.hold(&mut self.flesh, w, dt);
            return Mode::Fall(f);
        };
        self.flesh.falls(w, false);
        self.flesh.level.fill(1.0);
        let goal = r.goal(&self.flesh, clip, around.floor, dt);
        let on = r.stands();
        let g = 9.81 * self.flesh.rig.kg;
        let both = on[0].min(on[1]);
        let how = How { stand: on, help: [0.25 * g, g * (1.0 - 0.8 * both), 3.0 * self.flesh.rig.kg], gait: true, quick: 22.0, ..Default::default() };
        self.flesh.follow(w, &goal, &how, dt);
        let (end, out) = r.ends();
        let gone = r.off > 0.15;
        if around.dead || gone {
            let v = flat(self.flesh.weight().1);
            self.falls(if v.length() > 0.2 { v } else { flat(hips.1 * Vec3::Y) }, 0.0, if gone { "pushed over while getting up" } else { "dies" });
            return std::mem::replace(&mut self.mode, Mode::Quiet);
        }
        if r.frame >= end || r.frame >= out && around.go.length() > 0.3 {
            self.told.put = None;
            self.told.at = Some((flat(self.flesh.weight().0), wrap(yaw_of(hips.1) - yaw_of(base[PELVIS].1))));
            self.told.held = Some([0, 1].map(|i| flat(self.flesh.ball(i))));
            self.told.say.push(format!("stands again {:.2} s after it was lost", f.all));
            (self.leapt, self.half) = (true, 0.12);
            return Mode::Quiet;
        }
        f.all += dt;
        Mode::Fall(f)
    }

    // After the step
    pub fn after(&mut self, w: &mut World, dt: f32) {
        self.flesh.sense(w);
        if self.flesh.loose {
            self.flesh.tell(w);
        }
        // What others gave them: things, and people who have lost their balance. Whoever walks into one of those only gets slower by it
        let (mut by, mut people) = (Vec2::ZERO, Vec2::ZERO);
        for k in 0..self.flesh.parts.len() {
            if k == LEG[0] + 2 || k == LEG[1] + 2 {
                continue;
            }
            let m = if self.flesh.loose { self.flesh.met[k] } else { w.met(self.flesh.parts[k].id) };
            by += flat(m.things);
            people += flat(m.people);
        }
        let way = self.speed.normalize_or_zero();
        people -= way * people.dot(way).min(0.0);
        if let Some(s) = self.stride.as_mut().filter(|_| by.length() > 0.5) {
            s.struck(by / self.flesh.rig.kg);
        }
        let old = (-dt / 0.10).exp();
        (self.felt, self.pressed) = (self.felt * old + by, self.pressed * old + people);
    }
    // stands quietly, both feet on the ground: this is how they stand
    pub fn stands_like(&mut self, base: &Pose) {
        let rig = &self.flesh.rig;
        let yaw = yaw_of(base[PELVIS].1);
        let f = [0, 1].map(|i| (flat(rig.joint(base, LEG[i] + 2)), yaw_of(base[LEG[i] + 2].1)));
        let mid = (f[0].0 + f[1].0) * 0.5;
        self.stance = Some(f.map(|f| Foot { at: seen(f.0 - mid, yaw), yaw: wrap(f.1 - yaw), high: 0.0 }));
    }
}
impl Ease {
    // `goes`: how fast hips and feet of the recorded pose are
    fn into(&mut self, rig: &Rig, base: &Pose, goes: [Vec3; 3], dt: f32) -> Pose {
        // (hips and feet as they lie in the room, everything else against what carries it)
        let own = |k: usize| k == PELVIS || k == LEG[0] + 2 || k == LEG[1] + 2;
        let rel = |q: &Pose, k: usize| if own(k) { q[k].1 } else { (q[rig.bones[k].up].1.inverse() * q[k].1).normalize() };
        let ends = |q: &Pose| [q[PELVIS].0, rig.joint(q, LEG[0] + 2), rig.joint(q, LEG[1] + 2)];
        let was = ends(&self.from);
        let to = ends(base);
        let (at, turn) = self.off.get_or_insert_with(|| {
            let turn = (0..base.len()).map(|k| Fade { x: turned(rel(&self.from, k) * rel(base, k).inverse()), v: Vec3::ZERO }).collect();
            (std::array::from_fn(|i| Fade { x: was[i] - to[i], v: self.fast[i] - goes[i] }), turn)
        });
        self.t += dt;
        let at = at.each_mut().map(|a| a.go(self.half, dt));
        let turn: Vec<Quat> = turn.iter_mut().map(|t| Quat::from_scaled_axis(t.go(self.half, dt))).collect();
        let mut p = base.clone();
        p[PELVIS] = (to[0] + at[0], (turn[PELVIS] * base[PELVIS].1).normalize());
        for k in 1..p.len() {
            let on = if own(k) { Quat::IDENTITY } else { p[rig.bones[k].up].1 };
            p[k].1 = (on * turn[k] * rel(base, k)).normalize();
        }
        rig.hang(&mut p, 1);
        for i in 0..2 {
            // (the feet come back over the floor, whatever hips and knees do meanwhile)
            let foot = p[LEG[i] + 2].1;
            rig.step(&mut p, i, to[1 + i] + at[1 + i], foot, None);
        }
        rig.hang(&mut p, 1);
        p
    }
}
