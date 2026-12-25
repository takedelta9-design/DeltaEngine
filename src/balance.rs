// How somebody stays on their feet, thought out before a limb moves: where their weight is going, where a foot has to come down to catch it,
// and whether that can still save them. There is no physics library in here and nothing is drawn: weight, speed and feet go in, a plan comes out.
// stagger.rs makes a whole pose of it, nerves.rs has the body follow that. (cargo test balance_ -- --nocapture)
//
// The model: all of the weight on a stick that stands on the ground. It speeds up away from the place it is pressed from, the more the farther it
// is from there: a = W2 (c - p). The place p can be moved about under the soles and no farther (`GRACE` aside), so there is one place that
// tells everything, x = c + v / W: as long as that is over the feet they can stay where they are, and once it is not a foot has to go there.
use glam::Vec2;

pub const W: f32 = 3.0; // 1/s. A stick of their height would tip with 3.3; somebody who bends on the way tips more slowly (people: 2.75)
const HEEL: f32 = 0.048; // as much of the sole as can be counted on: behind the ankle, ahead of it, and half its width
const TOE: f32 = 0.140;
const EDGE: f32 = 0.039;
const REACH: f32 = 0.52; // the weight farther than this from the foot that carries: the leg does not reach the ground any more
const GOES_ON: f32 = 0.08; // seconds a push is thought to last on
const GONE: f32 = 0.78; // and farther than this no leg gets there in time

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    pub at: Vec2, // the ankle, over the ground
    pub yaw: f32,
    pub high: f32, // of the ground there
}
// a foot on its way
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub leg: usize,
    pub t: f32, // below 0: the weight goes over to the other one first
    pub long: f32,
    pub from: Foot,
    pub to: Foot,
    pub calm: bool, // nothing has to be caught, they only come to stand better
}
impl Swing {
    pub fn u(&self) -> f32 {
        (self.t / self.long).clamp(0.0, 1.0)
    }
}
// what they know about the ground: how high it is there for a foot that comes from a height, and nothing where no foot can go
pub type Ground<'a> = &'a dyn Fn(Vec2, f32) -> Option<f32>;

// something that stands in their way, higher than the hips
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub n: Vec2,  // straight away from it
    pub at: f32,  // where its face is: x . n of every place on it
    pub top: f32, // how high it goes, in the room
}
impl Wall {
    pub fn far(&self, x: Vec2) -> f32 {
        x.dot(self.n) - self.at
    }
}
const THICK: f32 = 0.17; // nearer to a wall the weight of somebody does not get

#[derive(Clone, Copy, Debug)]
pub struct Skill {
    pub grace: f32, // how far outside of the soles the weight may still be held, metres: hips, arms and a little luck. The only unseen help there is
    pub react: f32, // seconds until anything is done about a blow
    pub quick: f32, // of the time a step takes
    pub far: f32,   // and of its length
}
impl Default for Skill {
    fn default() -> Skill {
        Skill { grace: 0.14, react: 0.10, quick: 1.0, far: 1.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Balance {
    pub c: Vec2, // the weight over the ground, and its speed
    pub v: Vec2,
    pub p: Vec2, // where it is pressed from
    pub yaw: f32, // which way the hips face
    pub feet: [Foot; 2], // left, right
    pub swing: Option<Swing>,
    pub both: f32,  // seconds since a foot last came down
    pub since: f32, // seconds since the blow
    pub steps: u32,
    pub last: usize, // the foot that stepped last
    pub rest: [Foot; 2], // how they stand when nothing is the matter, as seen from between the feet
    pub skill: Skill,
    pub help: f32,  // how much of the unseen help they have used up lately, metre seconds: hips and arms can swing only so far
    pub quiet: f32, // for so long they have stood where they are
    pub spin: f32,   // how fast the hips turn
    pub low: f32,    // how far the hips have sunk, metres, and how fast they do
    pub sink: f32,
    pub push: Vec2,  // how hard they are being pushed at this moment, m/s2: they feel that it goes on
    pub wall: Option<Wall>, // and this is in the way: it stops them, and no foot has to
    pub press: Option<f32>, // how hard the feet are pressed on the ground, 1: as when standing. Told by the pose; in the mind it is reckoned
}

// what becomes of it if they go on like this
#[derive(Clone, Copy, Debug, Default)]
pub struct Outlook {
    pub lost: Option<f32>, // seconds until nothing helps any more
    pub steps: u32,
    pub far: f32, // the farthest the weight gets from what carries it
    pub time: f32, // until they stand
    pub way: f32,  // metres they are carried
}

pub fn ahead_of(yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(s, c)
}
pub fn left_of(yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(c, -s)
}
// as they see it: to the left, ahead
pub fn seen(d: Vec2, yaw: f32) -> Vec2 {
    Vec2::new(d.dot(left_of(yaw)), d.dot(ahead_of(yaw)))
}
pub fn unseen(d: Vec2, yaw: f32) -> Vec2 {
    left_of(yaw) * d.x + ahead_of(yaw) * d.y
}
pub fn smooth(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
pub fn wrap(a: f32) -> f32 {
    a.sin().atan2(a.cos())
}
// the corners of a sole
fn sole(f: &Foot) -> [Vec2; 4] {
    let (a, l) = (ahead_of(f.yaw), left_of(f.yaw) * EDGE);
    [f.at + a * TOE + l, f.at + a * TOE - l, f.at - a * HEEL - l, f.at - a * HEEL + l]
}
// the place on one sole nearest to `x`
pub fn on_sole(x: Vec2, f: &Foot) -> Vec2 {
    let d = seen(x - f.at, f.yaw);
    f.at + unseen(Vec2::new(d.x.clamp(-EDGE, EDGE), d.y.clamp(-HEEL, TOE)), f.yaw)
}
// the place nearest to `x` on everything two feet span
pub fn on_feet(x: Vec2, feet: &[Foot; 2]) -> Vec2 {
    let mut p = [Vec2::ZERO; 8];
    let (a, b) = (sole(&feet[0]), sole(&feet[1]));
    p[..4].copy_from_slice(&a);
    p[4..].copy_from_slice(&b);
    // round the outside, always to the point that has all the others on its left
    let first = (0..8).min_by(|i, j| p[*i].x.total_cmp(&p[*j].x).then(p[*i].y.total_cmp(&p[*j].y))).unwrap();
    let (mut at, mut inside, mut best, mut far) = (first, true, x, f32::MAX);
    for _ in 0..8 {
        let mut to = (at + 1) % 8;
        for k in 0..8 {
            if k == at || p[k].distance_squared(p[at]) < 1e-10 {
                continue;
            }
            let side = (p[to] - p[at]).perp_dot(p[k] - p[at]);
            if p[to].distance_squared(p[at]) < 1e-10 || side < -1e-9 || side.abs() <= 1e-9 && p[k].distance_squared(p[at]) > p[to].distance_squared(p[at]) {
                to = k;
            }
        }
        let (a, e) = (p[at], p[to] - p[at]);
        inside &= e.perp_dot(x - a) >= 0.0;
        let q = a + e * ((x - a).dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let d = q.distance_squared(x);
        if d < far {
            (best, far) = (q, d);
        }
        at = to;
        if at == first {
            break;
        }
    }
    if inside { x } else { best }
}

impl Balance {
    pub fn new(c: Vec2, v: Vec2, yaw: f32, feet: [Foot; 2], skill: Skill) -> Balance {
        let mid = (feet[0].at + feet[1].at) * 0.5;
        let rest = feet.map(|f| Foot { at: seen(f.at - mid, yaw), yaw: wrap(f.yaw - yaw), high: 0.0 });
        Balance { c, v, p: on_feet(c, &feet), yaw, feet, swing: None, both: 1.0, since: 0.0, steps: 0, last: 2, rest, skill, help: 0.0, quiet: 0.0, spin: 0.0, low: 0.0, sink: 0.0, push: Vec2::ZERO, wall: None, press: None }
    }
    // where the weight goes if nothing is done
    pub fn x(&self) -> Vec2 {
        self.stopped(self.c + self.v / W)
    }
    // no farther than the wall lets them
    fn stopped(&self, x: Vec2) -> Vec2 {
        match self.wall {
            Some(w) => x + w.n * (THICK - w.far(x)).max(0.0),
            None => x,
        }
    }
    // the same, when it is reckoned with that what pushes them goes on pushing for a moment
    fn soon(&self) -> Balance {
        Balance { v: self.v + self.push * GOES_ON, push: Vec2::ZERO, ..*self }
    }
    // nearest to it that the feet on the ground can press
    pub fn under(&self, x: Vec2) -> Vec2 {
        match &self.swing {
            Some(s) if s.t >= 0.0 => on_sole(x, &self.feet[1 - s.leg]),
            _ => on_feet(x, &self.feet),
        }
    }
    // between the feet, a little ahead of the ankles: there it rests
    pub fn middle(&self) -> Vec2 {
        let f = match &self.swing {
            Some(s) => [self.feet[1 - s.leg], s.to],
            None => self.feet,
        };
        (f[0].at + f[1].at) * 0.5 + (ahead_of(f[0].yaw) + ahead_of(f[1].yaw)) * 0.02
    }
    // how far it is outside of the feet
    pub fn out(&self) -> Vec2 {
        let x = self.x();
        x - self.under(x)
    }
    // they stand, and nothing goes on
    pub fn still(&self) -> bool {
        self.swing.is_none() && self.out() == Vec2::ZERO && self.v.length() < 0.16 && self.x().distance(self.middle()) < 0.07
    }
    // where this foot belongs beside the other one
    pub fn beside(&self, leg: usize) -> Foot {
        let o = &self.feet[1 - leg];
        let yaw = o.yaw - self.rest[1 - leg].yaw;
        Foot { at: o.at + unseen(self.rest[leg].at - self.rest[1 - leg].at, yaw), yaw: wrap(yaw + self.rest[leg].yaw), high: o.high }
    }

    // ---------------- one moment
    pub fn tick(&mut self, dt: f32, ground: Ground) {
        self.go(dt, ground, true);
    }
    fn go(&mut self, dt: f32, ground: Ground, think: bool) {
        self.since += dt;
        self.both += dt;
        // (one foot in the air at leisure, and something happens: no more leisure)
        if let Some(s) = self.swing.filter(|s| s.calm && self.out().length() > 0.05) {
            self.swing = (s.t >= 0.0).then_some(Swing { calm: false, long: s.long.min(s.t + 0.22), ..s });
        }
        if self.swing.is_none() && self.since >= self.skill.react && self.both > 0.035 {
            self.decide(ground, think);
        }
        self.quiet = if self.still() { self.quiet + dt } else { 0.0 };
        if think && self.quiet > 0.20 {
            self.close(ground);
        }
        let x = self.x();
        // ---- where they press from
        let goal = self.middle();
        let want = match &self.swing {
            // (the weight goes over to the foot that stays)
            Some(s) if s.calm => {
                let o = &self.feet[1 - s.leg];
                let on = o.at + ahead_of(o.yaw) * 0.035 + (goal - o.at) * smooth(s.u(), 0.6, 1.0) * 0.5;
                x + (x - on) * 1.5
            }
            _ => x + (x - goal) * 1.6,
        };
        let can = self.under(want);
        // before they have noticed anything they only stand there
        let left = (1.0 - smooth(self.help, 0.025, 0.055)) * (1.0 - smooth(if self.steps == 0 { self.since } else { self.since.min(self.both) }, 0.5, 0.8));
        let grace = self.skill.grace * ((self.since - self.skill.react) * 12.0).clamp(0.2, 1.0) * left;
        let more = (want - can).clamp_length_max(grace);
        self.help = (self.help + more.length() * dt) * (-dt / 0.6).exp();
        self.p += (can + more - self.p).clamp_length_max(9.0 * dt);
        // ---- a leg that would only throw them on gives, and they sink over it; one that holds them back pushes them up again
        let d = self.c - self.p;
        let off = d.length();
        let on = d.dot(self.v) > 0.0;
        let to = match &self.swing {
            Some(s) if s.t >= 0.0 && !s.calm => if on { 0.02 + 0.10 * (off / 0.30).min(1.0) } else { 0.03 },
            _ => 0.03 * (self.v.length() / 0.6).min(1.0),
        };
        let a = 100.0 * (to - self.low) - 16.0 * self.sink;
        let own = if off < REACH + self.skill.grace { (1.0 - a / 9.81).clamp(0.35, 1.6) } else { 0.0 };
        let press = if think { self.press.unwrap_or(own) } else { own };
        self.sink += (1.0 - own) * 9.81 * dt;
        self.low = (self.low + self.sink * dt).clamp(-0.02, 0.22);
        // ---- and how the weight goes on from there: exactly, whatever the length of the moment
        if press > 0.0 {
            let w = W * press.sqrt();
            let (s, k) = ((w * dt).sinh(), (w * dt).cosh());
            (self.c, self.v) = (self.p + d * k + self.v / w * s, d * w * s + self.v * k);
        } else {
            self.c += self.v * dt; // (nothing under them: they fly on)
        }
        if let Some(w) = self.wall {
            let deep = THICK - w.far(self.c);
            if deep > 0.0 {
                self.c += w.n * deep.min(1.5 * dt);
                self.v += w.n * (-self.v.dot(w.n)).max(0.0);
            }
        }
        self.face(dt);
        // ---- the foot on its way
        if let Some(mut s) = self.swing {
            s.t += dt;
            if s.calm && s.t >= 0.0 && s.t < dt * 1.5 && self.x().distance(on_sole(self.x(), &self.feet[1 - s.leg])) > 0.015 {
                s.t = -dt * 0.5; // (not yet)
            }
            // it can still be led elsewhere for the first part of its way
            if s.t >= 0.0 && s.u() < 0.6 && !s.calm {
                let to = self.soon().place(s.leg, s.long - s.t, s.long, ground).0;
                let most = 3.0 * dt;
                s.to.at += (to.at - s.to.at).clamp_length_max(most);
                s.to.yaw += wrap(to.yaw - s.to.yaw).clamp(-4.0 * dt, 4.0 * dt);
                s.to.high = to.high;
            }
            self.swing = Some(s);
            if s.t >= s.long {
                self.land(s.to);
            }
        }
    }
    // They have caught themselves, and stand anyhow: one step at leisure to stand well again
    fn close(&mut self, ground: Ground) {
        let off = |leg: usize| {
            let to = self.beside(leg);
            to.at.distance(self.feet[leg].at) + wrap(to.yaw - self.feet[leg].yaw).abs() * 0.25
        };
        if off(0).max(off(1)) < 0.15 {
            return;
        }
        // (with the foot that came down first: the weight is on the other one by now)
        let leg = if self.last < 2 { 1 - self.last } else { (off(1) > off(0)) as usize };
        let mut to = self.beside(leg);
        match ground(to.at, to.high) {
            Some(y) => to.high = y,
            None => return,
        }
        self.swing = Some(Swing { leg, t: -0.30, long: 0.38, from: self.feet[leg], to, calm: true });
        self.quiet = 0.0;
    }
    // Nobody stumbles sideways for long: the hips come round to where it goes, or turn their back to it, whichever is nearer
    fn face(&mut self, dt: f32) {
        let fast = self.v.length();
        // (as far as the hips turn over the foot that stands)
        let on = match &self.swing { Some(s) => 1 - s.leg, None => self.last.min(1) };
        let own = wrap(self.feet[on].yaw - self.rest[on].yaw - self.yaw);
        let to = if self.swing.is_none_or(|s| s.calm) && fast < 0.6 {
            let f = [0, 1].map(|i| wrap(self.feet[i].yaw - self.rest[i].yaw - self.yaw));
            let f = match &self.swing { Some(s) if s.calm => own * 0.5 + 0.5 * wrap(s.to.yaw - self.rest[s.leg].yaw - self.yaw), _ => (f[0] + f[1]) * 0.5 };
            (f * 4.0).clamp(-1.6, 1.6)
        } else if self.steps + self.swing.is_some_and(|s| !s.calm) as u32 > 0 && fast > 0.6 {
            let d = seen(self.v, self.yaw);
            let (side, along) = (d.x.abs(), if d.y > -0.35 * d.x.abs() { d.y } else { -d.y });
            let off = side.atan2(along) - 0.45; // so much of a slant is nothing
            let round = d.x.signum() * if d.y > -0.35 * d.x.abs() { 1.0 } else { -1.0 };
            let turn = (off.max(0.0) * round * 7.0).clamp(-3.6, 3.6) * ((fast - 0.6) / 0.6).min(1.0);
            if own * turn < 0.0 { turn * (1.0 - smooth(own.abs(), 0.35, 0.65)) } else { turn }
        } else {
            0.0
        };
        self.spin += (to - self.spin) * (dt * 14.0).min(1.0);
        self.yaw = wrap(self.yaw + self.spin * dt);
    }
    // the foot on its way is down, here
    pub fn land(&mut self, at: Foot) {
        if let Some(s) = self.swing.take() {
            self.feet[s.leg] = at;
            (self.both, self.last, self.steps) = (0.0, s.leg, self.steps + !s.calm as u32);
        }
    }

    // ---------------- does a foot have to go, and which
    fn decide(&mut self, ground: Ground, think: bool) {
        let out = self.out().length();
        if out < if self.steps > 0 { 0.02 } else { 0.045 } {
            // It is caught. But nobody stays behind in a stride as long as that: the other foot comes along while they are still moving
            if self.steps > 0 && self.last < 2 && self.v.length() > 0.45 {
                let leg = 1 - self.last;
                let gap = self.feet[self.last].at - self.feet[leg].at;
                if gap.length() > 0.50 && gap.normalize().dot(self.v.normalize()) > 0.5 {
                    let mut b = *self;
                    b.lift(leg, ground);
                    self.swing = b.swing;
                }
            }
            return;
        }
        let two = [0, 1].map(|leg| {
            let mut b = self.soon();
            b.lift(leg, ground);
            b
        });
        let leg = if think {
            // each of them in the mind first, to the end
            let cost = two.map(|b| b.cost(ground));
            let same = if self.last < 2 { 0.12 } else { 0.0 }; // (one after the other, where it is all the same)
            let cost = [0, 1].map(|i| cost[i] + if self.last == i { same } else { 0.0 });
            (cost[1] < cost[0]) as usize
        } else {
            let miss = [0, 1].map(|i| self.place(i, 0.27, 0.27, ground).1 + if self.last == i { 0.08 } else { 0.0 });
            (miss[1] < miss[0]) as usize
        };
        self.swing = two[leg].swing;
    }
    // what a step that has begun costs them, gone through to its end
    fn cost(&self, ground: Ground) -> f32 {
        let o = self.outlook(ground);
        // (where neither helps, the one that at least goes the right way)
        o.cost() + if let (Some(_), Some(s)) = (o.lost, &self.swing) { 6.0 * self.place(s.leg, 0.27, 0.27, ground).1 } else { 0.0 }
    }
    // It has them in the middle of a stride, with a foot in the air or both: one of them goes on to where it helps the most, another one comes
    // down where it is
    pub fn goes_on(&mut self, air: [bool; 2], ground: Ground) {
        let step = |leg: usize| {
            let mut b = *self;
            b.lift(leg, ground);
            b.swing.as_mut().unwrap().t = 0.0;
            (b.cost(ground), b.swing)
        };
        let best = (0..2).filter(|i| air[*i]).map(step).min_by(|a, b| a.0.total_cmp(&b.0));
        self.swing = best.and_then(|b| b.1);
    }
    fn lift(&mut self, leg: usize, ground: Ground) {
        let from = self.feet[leg];
        // the farther the weight still is from the other foot the longer until this one is free
        let load = (self.p.distance(on_sole(self.p, &self.feet[1 - leg])) / 9.0).clamp(if self.steps == 0 { 0.05 } else { 0.02 }, 0.08);
        let mut long = 0.26;
        let mut to = from;
        for _ in 0..2 {
            to = self.place(leg, load + long, long, ground).0;
            long = ((0.12 + 0.11 * to.at.distance(from.at)) * self.skill.quick).clamp(0.17, 0.28);
        }
        self.swing = Some(Swing { leg, t: -load, long, from, to, calm: false });
    }
    // Where this foot would have to come down in `t` seconds, as far as the leg gets, when all of its way takes `long`; and how much is
    // missing then
    pub fn place(&self, leg: usize, t: f32, long: f32, ground: Ground) -> (Foot, f32) {
        let other = &self.feet[1 - leg];
        let x = self.x();
        let near = on_sole(x, other);
        let p = near + (x - near).clamp_length_max(self.skill.grace);
        let e = (W * t).exp();
        let x = p + (x - p) * e;
        // the hips by then
        let (s, k) = ((W * t).sinh(), (W * t).cosh());
        let hips = p + (self.c - p) * k + self.v / W * s;
        let side = [1.0, -1.0][leg];
        // a little beyond it, so that the foot can hold back: the heel is short, the edges are close
        let way = seen(x - p, self.yaw).normalize_or_zero();
        let more = Vec2::new(way.x * 0.07, if way.y > 0.0 { way.y * 0.02 } else { way.y * 0.09 });
        let mut want = seen(x - hips, self.yaw) + more;
        // (and on its own side of the weight, as in every stride, unless it is sideways that they go)
        let straight = 1.0 - smooth(way.x.abs(), 0.35, 0.85);
        want.x += side * (0.09 * straight - want.x * side).clamp(0.0, 0.09);
        // as the leg reaches, from the hips, and never across the other one
        let far = self.skill.far;
        let mut d = Vec2::new((want.x * side).clamp(-0.24, 0.45 * far), want.y);
        let round = Vec2::new(d.x / (0.45 * far), d.y / if d.y > 0.0 { 0.54 * far } else { 0.46 * far });
        if round.length() > 1.0 {
            d /= round.length();
        }
        d.x *= side;
        let mut at = hips + unseen(d, self.yaw);
        let gap = seen(at - other.at, self.yaw);
        let least = 0.14 - 0.5 * (gap.y.abs() - 0.20).max(0.0) * (1.0 - straight); // (well ahead of the other one it may cross over)
        if gap.x * side < least {
            at += left_of(self.yaw) * (least * side - gap.x);
        }
        // (nor does a foot fly)
        let from = self.feet[leg].at;
        let at = from + (at - from).clamp_length_max(5.0 * long);
        let mut at = at;
        let high = ground(at, other.high);
        if high.is_none() {
            // no room there: as far as there is
            let mut lo = 0.0;
            for i in 1..=6 {
                let u = i as f32 / 6.0;
                if ground(from.lerp(at, u), other.high).is_none() {
                    break;
                }
                lo = u;
            }
            at = from.lerp(at, lo);
        }
        let f = Foot { at, yaw: wrap(self.yaw + self.spin * t.min(0.25) + side * 0.12), high: ground(at, other.high).unwrap_or(other.high) };
        let miss = x.distance(on_sole(x, &f));
        (f, miss)
    }

    // ---------------- what will come of it
    pub fn outlook(&self, ground: Ground) -> Outlook {
        const DT: f32 = 1.0 / 60.0;
        let mut b = *self;
        let mut o = Outlook::default();
        let from = b.c;
        for i in 0..150 {
            let far = b.c.distance(b.under(b.c));
            o.far = o.far.max(far);
            if far > GONE {
                o.lost = Some(i as f32 * DT);
                break;
            }
            if b.swing.is_none() && b.out().length() < 0.02 && b.v.length() < 0.35 {
                break;
            }
            b.go(DT, ground, false);
            o.time += DT;
        }
        (o.steps, o.way) = (b.steps - self.steps, b.c.distance(from));
        o
    }
}
impl Outlook {
    fn cost(&self) -> f32 {
        match self.lost {
            Some(t) => 20.0 - t,
            None => self.steps as f32 * 0.35 + self.far * 2.0 + self.time * 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stands(yaw: f32) -> Balance {
        let feet = [1.0, -1.0].map(|s| Foot { at: left_of(yaw) * s * 0.11, yaw: yaw + s * 0.1, high: 0.0 });
        let c = ahead_of(yaw) * 0.04;
        Balance::new(c, Vec2::ZERO, yaw, feet, Skill::default())
    }
    #[test]
    fn balance_under_the_feet() {
        let b = stands(0.0);
        assert!(on_feet(Vec2::new(0.0, 0.1), &b.feet) == Vec2::new(0.0, 0.1));
        let e = on_feet(Vec2::new(1.0, 0.05), &b.feet);
        assert!((e.x - 0.165).abs() < 0.03, "{e}");
        let e = on_feet(Vec2::new(0.0, -1.0), &b.feet);
        assert!((e.y + 0.055).abs() < 0.02, "{e}");
    }
    // Pushed for a quarter of a second, by so much, from every side: a small push moves no foot, a middling one is caught within three
    // steps, a hard one by nobody
    #[test]
    fn balance_shoves() {
        let flat = |_: Vec2, y: f32| Some(y);
        for n in [100.0f32, 150.0, 250.0, 350.0, 450.0, 550.0, 700.0, 850.0, 1100.0] {
            for deg in [0.0f32, 45.0, 90.0, 135.0, 180.0] {
                let mut b = stands(0.0);
                let push = ahead_of(deg.to_radians()) * n / 87.2;
                let (mut far, mut lost, mut said, mut stood, mut low) = (0.0f32, None, vec![], None, 0.0f32);
                let mut had = false;
                for i in 0..360 {
                    let t = i as f32 / 60.0;
                    b.push = if t < 0.25 { push } else { Vec2::ZERO };
                    b.v += b.push / 60.0;
                    b.tick(1.0 / 60.0, &flat);
                    if let Some(s) = &b.swing {
                        if !had && s.t >= 0.0 {
                            said.push(format!("{}{:.2}{}", ["L", "R"][s.leg], s.to.at.distance(s.from.at), if s.calm { "c" } else { "" }));
                            had = true;
                        }
                    } else { had = false; }
                    let f = b.c.distance(b.under(b.c));
                    if std::env::var("SAY").is_ok_and(|q| q == format!("{n} {deg}")) {
                        let w = b.swing.map_or(String::new(), |s| format!("{} {:.2}/{:.2} from {:.2?} to {:.2?}", ["L", "R"][s.leg], s.t, s.long, s.from.at, s.to.at));
                        println!("  {t:.2} c {:.2?} v {:.2?} x {:.2?} p {:.2?} low {:.2} yaw {:.0} feet {:.2?} {:.2?} far {f:.2} {w}", b.c, b.v, b.x(), b.p, b.low, b.yaw.to_degrees(), b.feet[0].at, b.feet[1].at);
                    }
                    far = far.max(f);
                    low = low.max(b.low);
                    if f > GONE && lost.is_none() { lost = Some(t); break; }
                    if stood.is_none() && t > 0.3 && b.still() { stood = Some(t); }
                }
                println!("{n:5.0} N {deg:4.0}: {:<9} {} steps {:<40} farthest {far:.2}, sinks {low:.2}, went {:.2} m, turned {:3.0}, stands after {:.1} s", lost.map_or("saved".into(), |t| format!("lost {t:.2}")), b.steps, said.join(" "), b.c.length(), b.yaw.to_degrees(), stood.unwrap_or(f32::NAN));
                assert!(n > 150.0 || b.steps == 0 && lost.is_none(), "{n} N, {deg}: that does not need a step");
                assert!(n > 550.0 || b.steps <= 3 && stood.is_some_and(|t| t < 1.6), "{n} N, {deg}: that can be caught");
                assert!(n < 850.0 || lost.is_some(), "{n} N, {deg}: nobody catches that");
            }
        }
    }
}
