// How a bag changes places: from hand to hand, on and off the back, down to the ground and up again. Every way has a script (plan): where each hand goes
// and how it is turned, who holds the bag when, when an arm goes through a strap. Places in a script are in lengths of her arm from the middle between
// the shoulders: x to the side of the hand that has it, y up, z ahead. Taking it off is putting it on, backwards.
//   Pack: swung over the shoulder by its handle, then one arm after the other goes through its strap (thread).
//   Duffle: the free hand lifts its long strap over the head, the other one pushes it round to the back (over).
//   Sling: the hand that has the rope lifts it over the head itself.
//   Ground: a recorded half squat (CMU 69_68), for the heavy duffle a full one (69_70), as deep as the strap is low.
// What must pass through something else on the way is worked out first (route): two full hands change places by way of the ground.
use super::*;
use std::collections::VecDeque;

pub const GROUND: usize = 3;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    Swap,
    On,
    Off,
    Set,
    Take,
}
// where a hand is at a moment of the script
#[derive(Clone, Copy)]
pub enum Spot {
    P(f32, f32, f32),
    Live(usize), // carrying it as ever: 0 the hand that had it, 1 the other one
    Meet(f32),   // in front of them, so far along the strap (m)
    Handle,      // the handle, with the bag where it is worn
    Top,         // the long strap where it lies on the shoulder
    Strap(usize),// a strap, where it hangs now
}
#[derive(Clone, Copy)]
pub struct K {
    t: f32,
    at: Spot,
    turn: Turn,
    shut: f32,
}
#[derive(Clone)]
pub struct Script {
    keys: [Vec<K>; 2], // the hand that has it, the other one
    led: [Ramp; 2],    // how much the arm follows the script
    pub long: f32,
    pub holds: (f32, f32),       // it hangs from the first hand
    pub gives: Option<(f32, f32)>, // and goes over to the other one
    pub turns: (f32, f32),       // from hanging at the side to lying on the back
    pub rides: (f32, f32),       // from the hand to the back
    pub by: Vec<(f32, Vec3)>,    // on the way there
    pub thread: [Option<(f32, f32)>; 2], // an arm goes through its strap
    pub over: Option<(usize, f32, f32, f32)>, // this hand takes the long strap, has it over the head, lays it down
    duck: Ramp,
    meets: Ramp,                 // it is turned across them
}
pub struct Move {
    pub way: Way,
    pub t: f32,
    pub script: Script,
    pub from: usize,
    pub to: usize,
    pub down: Option<Down>,
    off: Option<(Vec3, Quat, f32)>, // how far from its way it hung when it was lifted onto them, and since when
}
impl Move {
    // the script's own time
    pub fn now(&self) -> f32 {
        if self.way == Way::Off { self.script.long - self.t } else { self.t }
    }
}
// down to the ground and up again
pub struct Down {
    clip: String,
    way: f32,
    pub low: f32,  // when they are down
    pub rise: f32, // and begin to get up
    deep: f32,     // the picture in which the hand is low enough
    up: f32,       // and the one from which they get up
    last: f32,
    shift: Vec3,
    from: [(Vec3, Quat, Quat); 2],
    to: [(Vec3, Quat, Quat); 2],
    toe: [Vec3; 2],
    pub place: (Vec3, Quat),
    first: usize, // the handle that is nearer
}
pub struct Errand {
    pub kind: Kind,
    pub hand: usize,
    to: Vec2,
    face: f32,
    left: f32,
    calm: f32,
}

pub fn plan_of(way: Way, kind: Kind) -> Script {
    use Spot::*;
    use Turn::*;
    let k = |t: f32, at: Spot, turn: Turn, shut: f32| K { t, at, turn, shut };
    let never = (9.0f32, 10.0f32);
    let bare = Script { keys: [vec![], vec![]], led: [Ramp(-1.0, 0.0, 99.0, 100.0), Ramp(98.0, 99.0, 99.0, 100.0)], long: 1.0, holds: (-1.0, 99.0), gives: None, turns: never, rides: never, by: vec![], thread: [None; 2], over: None, duck: Ramp(98.0, 99.0, 99.0, 100.0), meets: Ramp(98.0, 99.0, 99.0, 100.0) };
    // (on the way back the strap hangs wherever the hand lets go of it)
    let strap = if way == Way::On { Strap(2) } else { P(-0.20, -0.40, 0.70) };
    match way {
        Way::Swap => {
            let slow = 1.0 + 0.016 * (kind.kg() - 5.0);
            let s = |t: f32| t * slow;
            Script {
                keys: [
                    vec![k(0.0, Live(0), Carry, 1.0), k(s(0.46), Meet(-0.046), Front, 1.0), k(s(0.74), Meet(-0.046), Front, 1.0), k(s(0.84), Meet(-0.050), Front, 0.25), k(s(1.02), P(0.55, -0.72, 0.42), Front, 0.10), k(s(1.40), P(0.58, -1.05, 0.10), Carry, 0.0)],
                    vec![k(0.0, P(-0.60, -1.05, 0.10), Carry, 0.0), k(s(0.30), P(-0.40, -0.84, 0.52), Front, 0.05), k(s(0.50), Meet(0.056), Front, 0.10), k(s(0.60), Meet(0.046), Front, 1.0), k(s(0.76), Meet(0.046), Front, 1.0), k(s(1.36), Live(1), Carry, 1.0)],
                ],
                led: [Ramp(-1.0, 0.0, s(0.98), s(1.36)), Ramp(0.0, s(0.34), 99.0, 100.0)],
                long: s(1.40),
                holds: (-1.0, 99.0),
                gives: Some((s(0.60), s(0.74))),
                meets: Ramp(s(0.04), s(0.46), s(0.76), s(1.30)),
                ..bare
            }
        }
        Way::On | Way::Off => match kind {
            Kind::Pack => Script {
                keys: [
                    vec![k(0.0, Live(0), Carry, 1.0), k(0.28, P(0.86, -0.78, 0.16), Carry, 1.0), k(0.54, P(0.90, -0.14, 0.02), Lift, 1.0), k(0.76, P(0.60, 0.04, -0.28), Nape, 1.0), k(0.98, Handle, Nape, 1.0), k(1.46, Handle, Nape, 1.0), k(1.56, Handle, Nape, 0.15),
                         k(1.72, P(0.46, 0.50, -0.10), Lift, 0.10), k(1.88, P(0.94, 0.06, 0.18), Lift, 0.10), k(2.00, P(0.96, -0.42, 0.06), Through, 0.08), k(2.12, P(0.60, -0.74, -0.27), Through, 0.05), k(2.28, P(0.78, -0.98, -0.16), Through, 0.10), k(2.62, P(0.58, -1.08, 0.12), Carry, 0.10)],
                    vec![k(0.0, P(-0.58, -1.08, 0.10), Carry, 0.0), k(0.70, P(-0.62, -1.05, 0.06), Carry, 0.0), k(1.00, P(-0.60, -0.74, -0.27), Through, 0.05), k(1.22, P(-0.78, -0.98, -0.16), Through, 0.10), k(1.56, P(-0.58, -1.08, 0.12), Carry, 0.10)],
                ],
                led: [Ramp(-1.0, 0.0, 2.34, 2.66), Ramp(0.62, 0.90, 1.28, 1.60)],
                long: 2.70,
                holds: (-1.0, 1.50),
                turns: (0.24, 0.80),
                rides: (0.72, 1.00),
                thread: [Some((2.04, 2.46)), Some((0.98, 1.40))],
                ..bare
            },
            Kind::Duffle => Script {
                keys: [
                    vec![k(0.0, Live(0), Carry, 1.0), k(0.46, P(0.04, -0.46, 0.60), Front, 1.0), k(0.76, P(0.08, -0.46, 0.60), Front, 1.0), k(1.14, P(0.74, -0.50, 0.26), Carry, 1.0), k(1.52, P(0.86, -0.66, -0.10), Carry, 1.0), k(1.80, P(0.74, -0.66, -0.38), Push, 1.0), k(1.92, P(0.76, -0.70, -0.40), Push, 0.2), k(2.30, P(0.60, -1.06, 0.06), Carry, 0.0)],
                    vec![k(0.0, P(-0.58, -1.08, 0.10), Carry, 0.0), k(0.30, P(-0.50, -0.92, 0.60), Pinch, 0.15), k(0.60, strap, Pinch, 0.25), k(0.70, strap, Front, 1.0), k(1.00, P(-0.10, 0.24, 0.70), Raise, 1.0), k(1.22, P(-0.12, 0.74, 0.20), Raise, 1.0), k(1.50, Top, Nape, 1.0), k(1.60, Top, Nape, 0.2), k(1.82, P(-0.40, 0.12, 0.56), Nape, 0.05), k(2.04, P(-0.60, -0.46, 0.46), Front, 0.05), k(2.30, P(-0.58, -1.06, 0.12), Carry, 0.0)],
                ],
                led: [Ramp(-1.0, 0.0, 1.96, 2.30), Ramp(0.0, 0.32, 2.02, 2.42)],
                long: 2.44,
                holds: (-1.0, 1.86),
                turns: (1.22, 1.96),
                rides: (1.60, 2.06),
                over: Some((1, 0.68, 1.22, 1.52)),
                duck: Ramp(0.86, 1.16, 1.28, 1.60),
                meets: Ramp(0.04, 0.44, 0.82, 1.30),
                ..bare
            },
            Kind::Sling => Script {
                keys: [
                    vec![k(0.0, Live(0), Carry, 1.0), k(0.34, P(0.52, -0.40, 0.56), Front, 1.0), k(0.64, P(0.22, 0.36, 0.58), Raise, 1.0), k(0.86, P(0.02, 0.78, 0.16), Raise, 1.0), k(1.14, Top, Over, 1.0), k(1.24, Top, Over, 0.15), k(1.46, P(0.08, -0.14, 0.62), Front, 0.05), k(1.84, P(0.58, -1.06, 0.12), Carry, 0.0)],
                    vec![k(0.0, P(-0.58, -1.08, 0.10), Carry, 0.0), k(2.0, P(-0.58, -1.08, 0.10), Carry, 0.0)],
                ],
                led: [Ramp(-1.0, 0.0, 1.44, 1.84), Ramp(98.0, 99.0, 99.0, 100.0)],
                long: 1.90,
                holds: (-1.0, 0.44),
                turns: (0.30, 1.10),
                rides: (0.80, 1.30),
                by: vec![(0.64, Vec3::new(0.80, -0.50, 0.22)), (0.88, Vec3::new(0.74, -0.36, -0.22))],
                over: Some((0, 0.40, 0.86, 1.16)),
                duck: Ramp(0.50, 0.80, 0.92, 1.24),
                ..bare
            },
        },
        Way::Set | Way::Take => bare,
    }
}
// how they bend, not how they stand
fn bend_of(kind: Kind) -> (&'static str, f32, f32) {
    // the clip, its lowest picture, its last
    if kind == Kind::Duffle { ("bag_deep", 30.0, 58.0) } else { ("bag_bend", 27.0, 54.0) }
}
const REACH: f32 = 0.50; // the strap lies so far before the hips

// the order in which things have to happen so that this bag gets there. Places: 0, 1 the hands, 2 the back, 3 the ground, 4 stowed away
pub fn route(now: [usize; 3], goal: [usize; 3]) -> Vec<(Kind, usize)> {
    let code = |p: &[usize; 3]| p[0] * 25 + p[1] * 5 + p[2];
    let mut best = [f32::MAX; 125];
    let mut via: [Option<(usize, usize, usize)>; 125] = [None; 125]; // before, which, where to
    let mut open = vec![(0.0f32, now)];
    best[code(&now)] = 0.0;
    while let Some(i) = (0..open.len()).min_by(|a, b| open[*a].0.total_cmp(&open[*b].0)) {
        let (c, p) = open.swap_remove(i);
        if c > best[code(&p)] {
            continue;
        }
        if p == goal {
            break;
        }
        for b in 0..3 {
            for to in 0..5 {
                let from = p[b];
                let full = |x: usize| p.iter().enumerate().any(|(i, q)| i != b && *q == x);
                if to == from || to < 3 && full(to) {
                    continue;
                }
                let cost = match (from, to) {
                    (4, _) if to < 3 => 1.0,
                    (0..=2, 4) if goal[b] == 4 => 1.0,
                    (0, 1) | (1, 0) => 1.0,
                    (0 | 1, 2) if !full(1 - from) => 1.6,
                    (2, 0 | 1) if !full(1 - to) => 1.6,
                    (0 | 1, 3) => 3.0,
                    (3, 0 | 1) => 3.0,
                    _ => continue,
                };
                let mut q = p;
                q[b] = to;
                if c + cost < best[code(&q)] {
                    best[code(&q)] = c + cost;
                    via[code(&q)] = Some((code(&p), b, to));
                    open.push((c + cost, q));
                }
            }
        }
    }
    let mut o = vec![];
    let mut at = code(&goal);
    while let Some((p, b, to)) = via[at] {
        o.push((Kind::ALL[b], to));
        if p == code(&now) {
            break;
        }
        at = p;
    }
    o.reverse();
    o
}

// a smooth path through the moments of a script: place, turns on both sides, how far between, how closed
fn through(keys: &[K], t: f32, at: &dyn Fn(Spot) -> Vec3) -> (Vec3, Turn, Turn, f32, f32) {
    let i = keys.iter().rposition(|k| k.t <= t).unwrap_or(0).min(keys.len() - 2);
    let (a, b) = (&keys[i], &keys[i + 1]);
    let long = b.t - a.t;
    let u = ((t - a.t) / long).clamp(0.0, 1.0);
    let p = |j: usize| at(keys[j].at);
    // where it stays for a while it also comes to rest
    let same = |x: usize, y: usize| p(x).distance(p(y)) < 0.012;
    let slope = |j: usize| if j == 0 || j + 1 == keys.len() || same(j, j - 1) || same(j, j + 1) { Vec3::ZERO } else {
        let (v0, v1) = ((p(j) - p(j - 1)) / (keys[j].t - keys[j - 1].t), (p(j + 1) - p(j)) / (keys[j + 1].t - keys[j].t));
        // (no faster than the slower side asks for, times a little)
        let v = (v0 + v1) * 0.5;
        v.clamp_length_max(1.7 * v0.length().min(v1.length()))
    };
    let (m0, m1) = (slope(i) * long, slope(i + 1) * long);
    let (u2, u3) = (u * u, u * u * u);
    let q = p(i) * (2.0 * u3 - 3.0 * u2 + 1.0) + m0 * (u3 - 2.0 * u2 + u) + p(i + 1) * (3.0 * u2 - 2.0 * u3) + m1 * (u3 - u2);
    let w = smooth(u);
    (q, a.turn, b.turn, w, a.shut + (b.shut - a.shut) * w)
}
// what a hand does in this moment
pub struct Wants {
    pub at: Vec3,
    pub turn: (Turn, Turn, f32),
    pub shut: f32,
    pub w: f32,
    pub live: f32, // how much of it is simply carrying
}
impl Move {
    pub fn hand(&self, i: usize, at: &dyn Fn(Spot) -> Vec3) -> Wants {
        let t = self.now();
        let (p, a, b, u, shut) = through(&self.script.keys[i], t, at);
        let r = &self.script.led[i];
        let w = if r.0 < -0.5 { 1.0 - smooth((t - r.2) / (r.3 - r.2)) } else { r.at(t) };
        let k = &self.script.keys[i];
        let j = k.iter().rposition(|k| k.t <= t).unwrap_or(0).min(k.len() - 2);
        let is = |k: &K| matches!(k.at, Spot::Live(_)) as u32 as f32;
        Wants { at: p, turn: (a, b, u), shut, w, live: is(&k[j]) + (is(&k[j + 1]) - is(&k[j])) * u }
    }
    pub fn duck(&self) -> f32 {
        self.script.duck.at(self.now())
    }
    pub fn across(&self) -> f32 {
        self.script.meets.at(self.now())
    }
    // how far it has gone over to the other hand
    pub fn given(&self) -> f32 {
        self.script.gives.map_or(0.0, |(a, b)| smooth((self.now() - a) / (b - a)))
    }
    pub fn held(&self) -> bool {
        match (&self.down, self.way) {
            (Some(d), Way::Set) => self.t < d.low + 0.10,
            (Some(d), _) => self.t > d.low + 0.06,
            _ => self.now() < self.script.holds.1,
        }
    }
}

// ---------------------------------------------------------------- down and up again
impl Bag {
    // the recorded bend, as deep as it has to be for a hand at `high` over the floor; the bag stands, or is to stand, at `place`
    pub fn stoop(&self, s: &Scene, way: Way, place: (Vec3, Quat), high: f32, reach: Vec3) -> Option<Down> {
        let (b, m) = (s.bank.as_ref()?, s.mover.as_ref()?);
        let (n, low, last) = bend_of(self.kind);
        let clip = format!("{n}{}", ["_m", ""][self.hand]);
        let a = b.named(&clip)?.0 as f32;
        let (face, floor) = (m.facing(), s.act.ground());
        let f = Quat::from_rotation_y(face);
        let see = |x: f32| Limbs::new(&s.rig, &s.d, &s.rest, s.rig.still(&s.d, &s.rest, b, a + x, face, 0.0, s.wide), face);
        // the picture in which the recorded hand is as low as it has to be, and the one going up that is as high
        let hand = |x: f32| { let l = see(x); (l.joint("wrist", self.hand) + l.held("wrist", self.hand) * l.in_hand(self.hand, 0.95, 0.020)).y };
        let want = high.max(hand(low)) + 0.01;
        let (mut deep, mut up) = (low, low);
        while deep > 8.0 && hand(deep - 1.0) < want { deep -= 1.0 }
        while up < last - 8.0 && hand(up + 1.0) < want { up += 1.0 }
        let now = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), face);
        let down = see(deep);
        let feet = |l: &Limbs| [0, 1].map(|i| (l.joint("foot", i), l.held("foot", i), l.held("toe3-1", i)));
        // the recording is laid so that its hand comes down where the strap is, and the feet go as little as they can
        let flat = |v: Vec3| v * Vec3::new(1.0, 0.0, 1.0);
        let (fa, fb) = (feet(&now), feet(&down));
        let own = flat((fa[0].0 + fa[1].0 - fb[0].0 - fb[1].0) * 0.5);
        let hip = flat(reach) - f * Vec3::new([1.0, -1.0][self.hand] * 0.09, 0.0, REACH);
        let there = hip - flat(down.hips());
        let mut shift = own + (there - own).clamp_length_max(0.16) + Vec3::Y * floor;
        let ground = |p: Vec3| s.stage.ground(Vec2::new(p.x, p.z), floor, 0.35);
        let mut to = fb.map(|(p, q, t)| (p + shift, q, t));
        let mut by = 0.0;
        for i in 0..2 {
            let (p, q) = (now.joint("toe3-1", i), down.joint("toe3-1", i) + shift);
            let want = p.y - ground(p) + ground(q) + (q.y - to[i].0.y - (p.y - fa[i].0.y)).max(0.0);
            let d = want - q.y;
            to[i].0.y += d;
            by += d * 0.5;
        }
        shift.y += by;
        let tempo = if self.kind == Kind::Duffle { 1.10 } else { 1.0 };
        let t_low = (deep / 30.0 * tempo).max(0.62) + if way == Way::Set { 0.06 } else { 0.10 };
        // (two handles have to come together first)
        let rise = t_low + if way == Way::Set { 0.16 } else if self.kind == Kind::Duffle { 0.52 } else { 0.24 };
        let first = self.nearest_grip(Vec2::new(now.hips().x, now.hips().z));
        Some(Down { first, clip, way: face, low: t_low, rise, deep, up, last, shift, from: fa, to, toe: [0, 1].map(|i| now.held("foot", i).inverse() * (now.joint("toe3-1", i) - now.joint("foot", i))), place })
    }
    pub fn stooped<'a>(&self, s: &'a Scene, stand: &Pose, d: &Down, t: f32, knees: &mut [Vec3; 2], dt: f32) -> Limbs<'a> {
        let bank = s.bank.as_ref().unwrap();
        let a = bank.named(&d.clip).unwrap().0 as f32;
        let long = d.rise + (d.last - d.up) / 30.0 * 1.15;
        let x = if t < d.rise { d.deep * ease((t / d.low).clamp(0.0, 1.0)) } else { d.up + (d.last - d.up) * ease(((t - d.rise) / (long - d.rise)).clamp(0.0, 1.0)) };
        // (from the one low picture to the other, where it stops)
        let still = |x: f32| { let mut q = s.rig.still(&s.d, &s.rest, bank, a + x, d.way, s.clock, s.wide); q.t.iter_mut().for_each(|t| *t += d.shift); q };
        let mut l = Limbs::new(&s.rig, &s.d, &s.rest, still(x), d.way);
        let cross = smooth((t - d.low + 0.04) / (d.rise - d.low + 0.08));
        if t > d.low - 0.04 && t < d.rise + 0.04 && d.up != d.deep {
            let y = if t < d.rise { d.up } else { d.deep };
            let w = if t < d.rise { 1.0 - cross } else { cross };
            l.blend(&still(y), w);
        }
        let on = smooth(t / 0.34) * (1.0 - smooth((t - long + 0.36) / 0.36));
        l.blend(stand, on);
        let mixed = twin(&l.pose);
        let mut l = Limbs::new(&s.rig, &s.d, &s.rest, mixed, d.way);
        let z = s.rig.size(&s.rest);
        let front = 1 - self.hand;
        let mut need = -1.0f32;
        // (back to where they stand by now: who had just stopped has put a foot down somewhere else meanwhile)
        let own = if t > long - 0.50 { let b = Limbs::new(&s.rig, &s.d, &s.rest, twin(stand), d.way); [0, 1].map(|i| (b.joint("foot", i), b.held("foot", i), b.held("toe3-1", i))) } else { d.from };
        let feet = [0, 1].map(|i| {
            let ((p0, q0, t0), (p1, q1, t1)) = (own[i], d.to[i]);
            let late = if i == front { 0.0 } else { 0.14 };
            let u = smooth((t - 0.02 - late) / 0.30) * (1.0 - smooth((t - long + 0.48 - late) / 0.34));
            let far = (p1 - p0).length();
            let at = p0.lerp(p1, u) + Vec3::Y * 0.42 * far.min(0.16) * (u * PI).sin().max(0.0);
            let q = q0.slerp(q1, u);
            let (low, high) = (q * d.toe[i], (1.0 - u) * (p0 + q0 * d.toe[i]).y + u * (p1 + q1 * d.toe[i]).y + 0.020 * (u * PI).sin().max(0.0) * (far / 0.06).min(1.0));
            let at = at + Vec3::Y * (high - at.y - low.y).max(0.0);
            let g = at - l.joint("upperleg01", i);
            let most = z.leg * 0.975;
            need = need.max(-g.y - (most * most - g.x * g.x - g.z * g.z).max(0.0).sqrt());
            (at, q, t0.slerp(t1, u))
        });
        let soft = 0.5 * (need + (need * need + 0.0016).sqrt()) * smooth(t / 0.3) * (1.0 - smooth((t - long + 0.3) / 0.3));
        l.lift(Vec3::Y * -soft.clamp(0.0, 0.3));
        for (i, (at, q, t)) in feet.into_iter().enumerate() {
            let to = l.knee(i, at);
            let front = act::swing(&mut knees[i], at - l.joint("upperleg01", i), to, dt);
            l.leg(i, at, q, t, front, 1.0);
        }
        l
    }
}
impl Down {
    pub fn long(&self) -> f32 {
        self.rise + (self.last - self.up) / 30.0 * 1.15 + 0.02
    }
    // 1 with the hand at the ground, 0 carrying as ever
    pub fn at(&self, t: f32) -> f32 {
        smooth((t - 0.04) / (self.low - 0.04)) * (1.0 - smooth((t - self.rise) / (self.long() - self.rise - 0.16)))
    }
}
fn ease(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

// ---------------------------------------------------------------- straps on their way over an arm or the head
// thickness of an arm from the finger tips (0) to the shoulder (1), with its sleeve
fn thick(x: f32) -> f32 {
    table(&[(0.0, 0.026), (0.10, 0.046), (0.20, 0.046), (0.28, 0.036), (0.45, 0.048), (0.62, 0.054), (0.80, 0.062), (1.0, 0.074)], x)
}
// a strap that goes round an arm, `a` of the way from the finger tips to the shoulder. ends: where it is sewn on; worn: how it lies when it is all the way up
pub fn round(arm: [Vec3; 4], a: f32, ends: (Vec3, Vec3), worn: &[(Vec3, Vec3)], out: Vec3) -> Vec<(Vec3, Vec3)> {
    let n = worn.len();
    let cuts = [arm[0].distance(arm[1]), arm[1].distance(arm[2]), arm[2].distance(arm[3])];
    let all: f32 = cuts.iter().sum();
    let mut x = a.clamp(0.0, 1.0) * all;
    let mut i = 0;
    while i < 2 && x > cuts[i] { x -= cuts[i]; i += 1 }
    let q = arm[i].lerp(arm[i + 1], (x / cuts[i]).min(1.0));
    // along the arm, evenly round the elbow
    let dir = |j: usize| (arm[j + 1] - arm[j]).normalize_or(Vec3::Y);
    let w = x / cuts[i];
    let d = if w > 0.5 && i < 2 { dir(i).lerp(dir(i + 1), w - 0.5) } else if w < 0.5 && i > 0 { dir(i).lerp(dir(i - 1), 0.5 - w) } else { dir(i) }.normalize_or(Vec3::Y);
    let r = thick(a) + 0.010;
    let away = (q - (ends.0 + ends.1) * 0.5).normalize_or(out).lerp(out, 0.35);
    let m = away.reject_from(d).normalize_or(out);
    let e = { let e = m.cross(d); if e.dot(ends.0 - ends.1) < 0.0 { -e } else { e } };
    let w = smooth((a - 0.70) / 0.30);
    (0..n).map(|k| {
        let u = k as f32 / (n - 1) as f32;
        let turn = |phi: f32| { let o = e * phi.cos() + m * phi.sin(); (q + o * r, o) };
        let (p, o) = if u < 0.36 {
            let (t, o) = turn(0.0);
            let v = u / 0.36;
            let c = t - d.cross(e).normalize_or(m) * d.cross(e).dot(m).signum() * 0.5 * t.distance(ends.0) * 0.5;
            (ends.0 * (1.0 - v) * (1.0 - v) + c * 2.0 * v * (1.0 - v) + t * v * v, o.lerp(m, 0.4 * (1.0 - v)).normalize_or(o))
        } else if u > 0.64 {
            let (t, o) = turn(PI);
            let v = (1.0 - u) / 0.36;
            let c = t - d.cross(e).normalize_or(m) * d.cross(e).dot(m).signum() * 0.5 * t.distance(ends.1) * 0.5;
            (ends.1 * (1.0 - v) * (1.0 - v) + c * 2.0 * v * (1.0 - v) + t * v * v, o.lerp(m, 0.4 * (1.0 - v)).normalize_or(o))
        } else {
            turn(PI * (u - 0.36) / 0.28)
        };
        let n = o.lerp(worn[k].1, w).normalize_or(worn[k].1);
        (p.lerp(worn[k].0, w) + n * 0.055 * 4.0 * w * (1.0 - w) * (u * PI).sin(), n)
    }).collect()
}
// how wide the trunk and the head are at a height over the hips (in parts of the way to the shoulders): to the side, front and back
fn girth(y: f32) -> (f32, f32) {
    let l = [(-0.3, 0.19, 0.14), (0.1, 0.17, 0.13), (0.45, 0.16, 0.13), (0.75, 0.18, 0.14), (0.98, 0.20, 0.11), (1.12, 0.09, 0.09), (1.25, 0.075, 0.09), (1.42, 0.10, 0.125), (1.60, 0.095, 0.12), (1.74, 0.03, 0.03), (1.80, 0.0, 0.0)];
    let i = l.iter().rposition(|p| p.0 <= y).unwrap_or(0).min(l.len() - 2);
    let u = ((y - l[i].0) / (l[i + 1].0 - l[i].0)).clamp(0.0, 1.0);
    (l[i].1 + (l[i + 1].1 - l[i].1) * u, l[i].2 + (l[i + 1].2 - l[i].2) * u)
}
// a strap never lies in the trunk: out of it, the shortest way
pub fn outside(b: &Torso, p: &mut Vec3) {
    let (up, high) = ((b.sho - b.hips).normalize_or(Vec3::Y), b.sho.distance(b.hips));
    let y = (*p - b.hips).dot(up) / high;
    if !(-0.22..0.94).contains(&y) {
        return;
    }
    let q = b.f.inverse() * (*p - b.hips - up * (y * high));
    let (ax, az) = girth(y);
    let e = Vec2::new(q.x / (ax + 0.010), q.z / (az + 0.010));
    let d = e.length();
    if d < 1.0 && d > 0.05 {
        // (softly at its upper and lower end)
        let w = smooth((y + 0.22) / 0.15) * (1.0 - smooth((y - 0.80) / 0.14));
        *p += b.f * Vec3::new(q.x, 0.0, q.z) * ((1.0 / d - 1.0) * w).min(3.0);
    }
}
// the parts of them that straps go round
pub struct Torso {
    hips: Vec3,
    sho: Vec3,
    f: Quat,
    arms: [[Vec3; 4]; 2], // finger tips, wrist, elbow, shoulder
}
impl Torso {
    pub fn of(l: &Limbs, f: Quat) -> Torso {
        let arms = [0, 1].map(|i| { let (w, q) = (l.joint("wrist", i), l.held("wrist", i)); [w + q * l.in_hand(i, 1.95, 0.012), w, l.joint("lowerarm01", i), l.joint("upperarm01", i)] });
        Torso { hips: l.hips(), sho: (arms[0][3] + arms[1][3]) * 0.5, f, arms }
    }
}
// the long strap held up by a hand at `hand`, on its way over the head: one half of it goes down behind them (the points before its top, or after it),
// the other in front. behind: how far that half is over the head; land: how far it lies where it is worn
fn aloft(b: &Torso, hand: Vec3, ends: (Vec3, Vec3), worn: &[(Vec3, Vec3)], (top, after): (usize, bool), behind: f32, land: f32) -> Vec<(Vec3, Vec3)> {
    let n = worn.len();
    let f = b.f;
    let (up, high) = ((b.sho - b.hips).normalize_or(Vec3::Y), b.sho.distance(b.hips));
    (0..n).map(|k| {
        let (end, v) = if k <= top { (ends.0, 1.0 - k as f32 / top as f32) } else { (ends.1, (k - top) as f32 / (n - 1 - top) as f32) };
        let rear = (k > top) == after && k != top;
        let sag = Vec3::NEG_Y * 0.10 * (PI * v).sin() * (1.0 - land);
        let p = hand.lerp(end, v) + sag;
        // round the body, not through it
        let y = (p - b.hips).dot(up) / high;
        let mid = b.hips + up * (y * high);
        let q = f.inverse() * (p - mid);
        let (ax, az) = girth(y);
        let (ax, az) = (ax + 0.016, az + 0.016);
        let k2 = (1.0 - (q.x / ax.max(1e-3)).powi(2)).max(0.0);
        let z = az * k2.sqrt() * smooth(v * 8.0);
        let (front, back) = (if k2 > 0.0 { q.z.max(z) } else { q.z }, if k2 > 0.0 { q.z.min(-z) } else { q.z });
        let to = if rear { front + (back - front) * behind } else { front };
        // over the head on its way there
        let hop = if rear && k2 > 0.0 && y > 0.9 { 4.0 * behind * (1.0 - behind) * ((1.80 - y) * high).max(0.0) * k2.sqrt() } else { 0.0 };
        let p = p + f * Vec3::Z * (to - q.z) + up * hop;
        let o = (p - mid).reject_from(up).normalize_or(f * Vec3::Z * if rear { -1.0 } else { 1.0 });
        let o = o.lerp(worn[k].1, land).normalize_or(worn[k].1);
        (p.lerp(worn[k].0, land) + o * 0.05 * 4.0 * land * (1.0 - land) * (PI * v).sin(), o)
    }).collect()
}
// through places at their times, coming from rest and to rest
fn spline(k: &[(f32, Vec3)], t: f32) -> Vec3 {
    if t <= k[0].0 {
        return k[0].1;
    }
    let n = k.len();
    let Some(i) = (0..n - 1).find(|i| t < k[*i + 1].0) else { return k[n - 1].1 };
    let slope = |j: usize| if j == 0 || j + 1 == n { Vec3::ZERO } else { (k[j + 1].1 - k[j - 1].1) / (k[j + 1].0 - k[j - 1].0) };
    let long = k[i + 1].0 - k[i].0;
    let u = (t - k[i].0) / long;
    let (u2, u3) = (u * u, u * u * u);
    k[i].1 * (2.0 * u3 - 3.0 * u2 + 1.0) + slope(i) * long * (u3 - 2.0 * u2 + u) + k[i + 1].1 * (3.0 * u2 - 2.0 * u3) + slope(i + 1) * long * (u3 - u2)
}
impl Move {
    // the hand that has it before it is on the back, or after
    fn main(&self) -> usize {
        if self.way == Way::On { self.from } else { self.to }
    }
    pub fn rides(&self) -> bool {
        matches!(self.way, Way::On | Way::Off)
    }
    // between the hand and the back
    pub fn ride(&self, b: &Bag, l: &Limbs, hand: Vec3, back: (Vec3, Quat), heading: f32) -> Option<Ride> {
        let (t, c) = (self.now(), &self.script);
        if !self.rides() || t <= c.turns.0 {
            return None;
        }
        let k = b.kind.spec();
        let q = Quat::from_rotation_y(heading).slerp(back.1, smooth((t - c.turns.0) / (c.turns.1 - c.turns.0)));
        let sgn = [1.0f32, -1.0][self.main()];
        let (f, arm) = (l.face(), l.joint("upperarm01", 0).distance(l.joint("lowerarm01", 0)) + l.joint("lowerarm01", 0).distance(l.joint("wrist", 0)));
        let mid = (l.joint("upperarm01", 0) + l.joint("upperarm01", 1)) * 0.5;
        let mut way = vec![(if c.by.is_empty() { c.rides.0 } else { c.turns.0 }, hand + q * (k.com - k.grip))];
        way.extend(c.by.iter().map(|(t, v)| (*t, mid + f * (*v * Vec3::new(sgn, 1.0, 1.0)) * arm)));
        way.push((c.rides.1, back.0 + back.1 * k.com));
        Some(Ride { at: spline(&way, t), turn: q, quick: 34.0, body: Vec3::ZERO })
    }
    pub fn ease_in(&mut self, l: &Load, r: &mut Ride, dt: f32) {
        if self.off.is_none() {
            self.off = Some((l.x - r.at, l.q * r.turn.inverse(), 0.0));
        }
        let o = self.off.as_mut().unwrap();
        let w = 1.0 - smooth(o.2 / 0.45);
        (r.at, r.turn) = (r.at + o.0 * w, (Quat::IDENTITY.slerp(o.1, w) * r.turn).normalize());
        o.2 += dt;
    }
    // which hand has a strap (0 the one that carried it)
    pub fn holds(&self, kind: Kind, i: usize) -> Option<usize> {
        let (t, grip) = (self.now(), kind.grips().contains(&i));
        match (&self.down, self.way) {
            (Some(d), Way::Set) => (grip && t < d.low + 0.10).then_some(0),
            (Some(d), _) => {
                if !grip { None }
                else if i == d.first || kind != Kind::Duffle { (t > d.low + 0.06).then_some(0) }
                // the other hand brings the second handle
                else if t > d.low + 0.40 { Some(0) } else { (t > d.low + 0.04).then_some(1) }
            }
            (_, Way::Swap) => grip.then_some(0),
            _ => {
                let long = if kind == Kind::Duffle { 2 } else { 0 };
                match self.script.over {
                    Some((h, from, _, land)) if i == long => (t < land + 0.06 && (h == 0 || t > from)).then_some(h),
                    _ => (grip && t < self.script.holds.1).then_some(0),
                }
            }
        }
    }
    // where the hands have the strap: its middle there, which way it runs, how much more of it two fists need (on each side)
    pub fn grabs(&self, at: &[Vec3; 2], mean: Vec3, bar: Vec3, sgn: f32) -> (Vec3, Vec3, f32) {
        if self.way != Way::Swap {
            return (at[0], bar, 0.0);
        }
        let (t, k) = (self.now(), &self.script.keys);
        let x = bar.lerp(mean, smooth(self.across() * 2.0)).normalize_or(mean);
        let off = |a: f32, b: f32| smooth((t - a) / (b - a));
        let (one, two) = (at[0] - x * sgn * 0.046 * off(0.0, k[0][1].t), at[1] + x * sgn * 0.046 * (1.0 - off(k[1][4].t, k[1][5].t - 0.04)));
        let both = off(k[1][1].t, k[1][3].t) * (1.0 - off(k[0][2].t, k[0][4].t));
        (one.lerp(two, self.given()), x, 0.026 * both)
    }
    // a strap on its way over an arm or the head: changes how it lies, and tells how much it does that
    pub fn lead(&self, i: usize, line: &mut Vec<(Vec3, Vec3)>, b: &Torso, at: &[Vec3; 2], ends: (Vec3, Vec3), (p, r): (Vec3, Quat), top: (usize, bool)) -> f32 {
        let t = self.now();
        let ends = (p + r * ends.0, p + r * ends.1);
        if let Some((h, from, over, land)) = self.script.over {
            let l = smooth((t - over) / (land - over));
            if l < 1.0 {
                *line = aloft(b, at[h], ends, line, top, smooth((t - over + 0.18) / 0.30), l);
            }
            return smooth((t - from) / 0.24);
        }
        // strap 1 is on their right
        let side = (i == 1) as usize;
        let Some((from, to)) = self.script.thread[(side != self.main()) as usize] else { return 1.0 };
        let a = ((t - from) / (to - from)).clamp(0.0, 1.0);
        if a < 1.0 {
            *line = round(b.arms[side], a, ends, line, b.f * Vec3::new([1.0, -1.0][side], 0.0, 0.0));
        }
        smooth((t - from + 0.30) / 0.30)
    }
}

// ---------------------------------------------------------------- the first half of a step while a bag changes places
impl Bag {
    pub fn perform(&mut self, s: &mut Scene, dt: f32, pair: bool) {
        let mut mv = self.mv.take().unwrap();
        mv.t += dt;
        if mv.down.is_some() {
            s.mover.as_mut().unwrap().calm();
        }
        let (t, now) = (mv.t, mv.now());
        let (way, speed) = { let m = s.mover.as_ref().unwrap(); (m.facing(), m.speed()) };
        let z = s.rig.size(&s.rest);
        let k = self.kind.spec();
        let (sgn, main, other) = ([1.0f32, -1.0][self.hand], self.hand, 1 - self.hand);
        let f = Quat::from_rotation_y(way);
        let stand = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
        let mut knees = if mv.down.is_some() { self.knees } else { [Vec3::ZERO; 2] };
        let mut l = match &mv.down {
            Some(d) => self.stooped(s, &stand, d, t, &mut knees, dt),
            None => Limbs::new(&s.rig, &s.d, &s.rest, stand, way),
        };
        self.knees = knees;
        // ---- the weight, and who has it
        let c = mv.down.as_ref().map_or(1.0, |d| 1.0 - d.at(t));
        let calm = 1.0 - ((speed - 2.0) / 2.5).clamp(0.0, 0.6);
        if self.worn_in > 0.0 {
            self.bear(&mut l);
        }
        let (has, side) = match (&mv.down, mv.way) {
            (Some(d), Way::Set) => (1.0 - smooth((t - d.low) / 0.15), sgn),
            (Some(d), _) => (smooth((t - d.rise + 0.05) / 0.30), sgn),
            (_, Way::Swap) => (1.0, sgn * (1.0 - 2.0 * mv.given())),
            _ => (1.0 - smooth((now - mv.script.turns.0) / (mv.script.rides.1 - mv.script.turns.0)), sgn),
        };
        let heavy = (self.kg / 15.0).min(1.6) * self.arm * has * if pair { 0.0 } else { 1.0 };
        self.posture = [0.03 * heavy * c + 0.17 * mv.duck(), side * 0.05 * heavy * c, -side * k.lean * 15.0 / k.kg * heavy * c, 0.0, 0.0];
        l.lean(&[0.0, 0.0, 0.0, 0.0, self.posture[0], self.posture[1], self.posture[2], 0.0]);
        if !pair {
            let (a, b) = if mv.way == Way::Swap { (1.0 - smooth(now / 0.35), smooth((now - mv.script.long + 0.35) / 0.35)) } else { (1.0, 0.0) };
            let m = -sgn * 0.24 * calm * heavy * c;
            (self.posture[3 + other], self.posture[3 + main]) = (m * a, -m * b);
            (0..2).for_each(|i| l.raise(i, Quat::from_axis_angle(f * Vec3::Z, self.posture[3 + i])));
        }
        // ---- where each hand would simply carry it
        let run = smooth((speed - 1.8) / 2.5);
        self.run += (run - self.run) * (1.0 - (-dt / 0.25).exp());
        let run = self.run * c;
        let (goal, carried, dir) = self.carry(&l, main, run, calm, z.arm, dt);
        let (goal1, carried1, dir1) = self.carry(&l, other, run, calm, z.arm, dt);
        self.gives(goal, run, dt);
        let live = goal + (self.hold - goal) * c;

        // ---- where they go now
        let asks = |i: usize, a: Turn, b: Turn, w: f32| {
            let (x, (a0, a1), (b0, b1)) = (-[1.0f32, -1.0][i], a.dirs(), b.dirs());
            let m = |a: Vec3, b: Vec3| f * (a.lerp(b, w) * Vec3::new(x, 1.0, 1.0)).normalize_or(-Vec3::Y);
            (m(a0, b0), m(a1, b1))
        };
        let depth = |a: Turn, b: Turn, w: f32| { let (a, b) = (a.deep(), b.deep()); (a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w) };
        let mut deep = [Turn::Front.deep(); 2];
        let mut hands = [(live, carried, 1.0f32, 1.0f32), (Vec3::ZERO, Quat::IDENTITY, 0.0, 0.0)];
        let mut easy = [1.0f32; 2]; // 1: the arm hangs as ever
        let mut heading = way + sgn * FRAC_PI_2;
        let mut lies = 0.0;
        if let Some(d) = &mv.down {
            let u = d.at(t);
            // a handle that lies some way: the hand turns to it, as far as a wrist does
            let to_bar = |i: usize, dir: Vec3| {
                let (fingers, palm) = asks(i, Turn::Front, Turn::Front, 0.0);
                let n = dir.cross(fingers).normalize_or(palm);
                (fingers, if n.dot(palm) < 0.0 { -n } else { n })
            };
            let flat = |q: Quat| { let x = q * Vec3::X; (-x.z).atan2(x.x) };
            if mv.way == Way::Set {
                let handle = d.place.0 + d.place.1 * k.grip;
                let held = t < d.low + 0.10;
                let hips = l.hips();
                let by = Vec3::new(hips.x, self.low + 0.24 + k.grip.y * 0.95, hips.z) + f * Vec3::new(sgn * 0.40, 0.0, 0.30);
                let (x, y) = to_bar(main, d.place.1 * Vec3::X);
                let q = self.work[0].hand(&l, main, x, y, carried, dt);
                let turn = carried.slerp(q, smooth(u * 1.2 - 0.1));
                hands[0] = if held {
                    (live * (1.0 - u) * (1.0 - u) + by * 2.0 * u * (1.0 - u) + handle * u * u, turn, 1.0, 1.0)
                } else {
                    let x = t - d.low - 0.10;
                    (handle + Vec3::Y * 0.07 * smooth(x / 0.22) - f * Vec3::Z * 0.05 * smooth(x / 0.22), turn, 1.0 - smooth((x - 0.08) / 0.46), 1.0 - smooth(x / 0.12))
                };
                easy[0] = 1.0 - u;
                let set = flat(d.place.1);
                heading += wrap(set - heading) * smooth(u * 1.25 - 0.1);
                lies = smooth((t - d.low + 0.12) / 0.20);
                if t >= d.low + 0.09 { lies = 1.0 }
            } else {
                let grab = d.low + 0.06;
                let see = |i: usize| { let mut m = self.straps[i].mid(); m.y = m.y.max(self.low + 0.050); m };
                let bar = { let b = self.straps[d.first].along(); Vec3::new(b.x, 0.0, b.z).normalize_or(f * Vec3::X) };
                if t < grab {
                    let m = see(d.first);
                    self.found[0] = if self.found[0] == Vec3::ZERO || t < 0.1 { m } else { self.found[0].lerp(m, 1.0 - (-dt / 0.04).exp()) };
                }
                let (x, y) = to_bar(main, bar);
                let q = self.work[0].hand(&l, main, x, y, l.held("wrist", main), dt);
                let up = if t < d.rise { 0.0 } else { 1.0 - u };
                let above = Vec3::Y * 0.11 * (1.0 - smooth((t - d.low + 0.20) / 0.20));
                let w = smooth(t / (d.low - 0.04));
                hands[0] = (self.found[0].lerp(live, up) + above, q.slerp(carried, smooth(up * 1.2 - 0.1)), w, 0.12 + 0.88 * smooth((t - d.low + 0.02) / 0.10));
                easy[0] = up;
                let set = flat(self.rot);
                let want = way + sgn * FRAC_PI_2;
                heading = set + wrap(want - set) * smooth(up * 1.2);
                if self.kind == Kind::Duffle {
                    // the other hand brings the second handle over to the first
                    let far = see(1 - d.first);
                    if t < d.low + 0.04 {
                        self.found[1] = if self.found[1] == Vec3::ZERO || t < 0.1 { far } else { self.found[1].lerp(far, 1.0 - (-dt / 0.04).exp()) };
                    }
                    let go = smooth((t - d.low - 0.12) / 0.26);
                    let (x, y) = to_bar(other, bar);
                    let q = self.work[1].hand(&l, other, x, y, l.held("wrist", other), dt);
                    let to = hands[0].0 - f * Vec3::X * sgn * 0.075 + Vec3::Y * 0.010;
                    let w = smooth((t - 0.10) / (d.low - 0.14)) * (1.0 - smooth((t - d.low - 0.46) / 0.42));
                    hands[1] = (self.found[1].lerp(to, go) + above + Vec3::Y * 0.09 * (PI * go).sin(), q, w, (0.12 + 0.88 * smooth((t - d.low + 0.04) / 0.10)) * (1.0 - smooth((t - d.low - 0.40) / 0.10)));
                    easy[1] = 0.0;
                }
            }
        } else {
            let sho = [l.joint("upperarm01", 0), l.joint("upperarm01", 1)];
            let mid = (sho[0] + sho[1]) * 0.5;
            let fit = self.fit.as_ref();
            let back = fit.map(|t| t.place(&s.rest, &l.pose));
            let crown = fit.map(|t| { let (p, n) = t.crown(&s.rest, &l.pose); p + n * 0.010 });
            // the long strap: it is taken where the free hand reaches it
            if self.kind == Kind::Duffle && mv.way == Way::On && now < 0.66 {
                let st = &mut self.straps[2];
                if now < 0.40 && st.by.is_none() {
                    let want = mid + f * Vec3::new(-0.36 * sgn, -0.55, 0.40) * z.arm;
                    let far = |j: usize| ((st.p[j] + st.p[j + 1]) * 0.5).distance(want);
                    st.grip = (3..st.p.len() - 4).min_by(|a, b| far(*a).total_cmp(&far(*b)));
                }
                let m = st.mid();
                self.found[1] = if self.found[1] == Vec3::ZERO || now < 0.05 { m } else { self.found[1].lerp(m, 1.0 - (-dt / 0.05).exp()) };
            }
            let found = self.found[1];
            let front = mid + f * Vec3::new(0.0, -0.70 * z.arm, k.half + 0.235);
            let spot = |p: Spot| match p {
                Spot::P(x, y, w) => mid + f * Vec3::new(x * sgn, y, w) * z.arm,
                Spot::Live(0) => live,
                Spot::Live(_) => goal1,
                Spot::Meet(x) => front - f * Vec3::X * sgn * x,
                Spot::Handle => back.map_or(mid, |(p, q)| p + q * k.grip),
                Spot::Top => crown.unwrap_or(mid),
                Spot::Strap(_) => found,
            };
            for i in 0..2 {
                let w = mv.hand(i, &spot);
                let side = [main, other][i];
                let (a, b, u) = w.turn;
                if w.w <= 0.0 {
                    self.work[i].on = false;
                    hands[i] = (w.at, l.held("wrist", side), 0.0, w.shut);
                    continue;
                }
                let (fingers, palm) = asks(side, a, b, u);
                deep[i] = depth(a, b, u);
                let as_ever = [carried, carried1][i];
                let from = if i == 0 && mv.t < 0.2 && mv.way != Way::Off { carried } else { l.held("wrist", side) };
                let q = self.work[i].hand(&l, side, fingers, palm, from, dt);
                hands[i] = (w.at, q.slerp(as_ever, smooth(w.live * 1.3 - 0.15)), w.w * self.arm, w.shut);
                easy[i] = w.live;
            }
            // which way its front looks: away from them while it is in front
            let a = mv.across();
            heading = if mv.way == Way::Swap && now > mv.script.keys[0][2].t - 0.02 { way - sgn * FRAC_PI_2 * (1.0 - a) } else { way + sgn * FRAC_PI_2 * (1.0 - a) };
        }
        self.help(&mut l, &hands, &deep, if mv.down.is_some() { 1.0 - c } else if self.kind == Kind::Duffle && mv.rides() && now < 1.0 { 0.9 } else { 0.35 }, z.arm, dt);

        // ---- eyes
        let see = match &mv.down {
            Some(d) => Some(if mv.way == Way::Set { d.place.0 + Vec3::Y * k.top * 0.8 } else { hands[0].0 }),
            None if mv.duck() > 0.05 => Some(l.eye() + f * Vec3::new(0.0, -0.55, 0.60)),
            _ => None,
        };
        let away = match &mv.down { Some(d) => t > d.rise + 0.35, None => see.is_none() };
        if self.gaze.off(away, dt) {
            let eye = l.eye();
            let v = f.inverse() * (see.unwrap_or(eye + f * Vec3::Z) - eye);
            let far = v.z.max(0.0) + 0.5 * ((v.y.abs() * 0.75 - v.z).max(0.0));
            let v = Vec3::new(v.x.clamp(-0.6 * far, 0.6 * far), v.y, far.max(0.15));
            self.gaze.step(&mut l, Some(f * v), 0.35, s.clock, dt);
        }

        // ---- arms and fingers
        for i in 0..2 {
            let side = [main, other][i];
            let (g, q, w, shut) = hands[i];
            if w <= 0.0 {
                self.work[i].on = false;
                continue;
            }
            let turn = l.held("wrist", side).slerp(q, w);
            let there = g - q * l.in_hand(side, deep[i].0, deep[i].1);
            let to = if w < 1.0 { l.joint("wrist", side).lerp(there, w) + f * Vec3::new([0.07f32, -0.07][side], 0.0, 0.02) * (PI * w).sin() } else { there };
            let sh = l.joint("upperarm01", side);
            let line = (to - sh).normalize_or(-Vec3::Y);
            let [left, up, ahead] = chest(&l);
            let out = left * [1.0f32, -1.0][side];
            let v = (to - sh) / z.arm;
            let e = elbow_rule(Vec3::new(v.dot(out), v.dot(up), v.dot(ahead)));
            let real = (out * e.x + up * e.y + ahead * e.z).reject_from(line).normalize_or(-Vec3::Y);
            let plain = l.elbow(side, to).reject_from(line).normalize_or(out);
            let pole = plain.lerp(real, 1.0 - easy[i]).normalize_or(real);
            let pole = if self.work[i].on && self.work[i].pole != Vec3::ZERO { self.work[i].pole.lerp(pole, 1.0 - (-dt * 12.0).exp()).reject_from(line).normalize_or(pole) } else { pole };
            l.arm(side, to, turn, pole, smooth(w * 5.0));
            self.work[i].see(&l, side);
            l.fingers(side, &OPEN.mix(&FIST, shut), w);
            if i == 0 {
                self.miss = 0.0;
            }
            if w >= 1.0 {
                let o = (l.joint("wrist", side) + l.held("wrist", side) * l.in_hand(side, deep[i].0, deep[i].1)).distance(g);
                self.miss = self.miss.max(o);
                #[cfg(test)]
                if o > 0.025 {
                    let q = |p: Vec3| (f.inverse() * (p - l.hips()) * 1e3).round().to_array();
                    println!("MISS {} {:?} t {t:.2} now {now:.2} hand {i} off {:.0} grip {:?} wrist to {:?} got {:?} shoulder {:?} far {:.2} of {:.2}", self.kind.name(), mv.way, o * 1e3, q(g), q(to), q(l.joint("wrist", side)), q(sh), there.distance(sh), z.arm);
                }
            }
            if i == 0 {
                self.led = Some(Loose { shut: 1.0, w, at: f.inverse() * (l.joint("wrist", side) - l.joint("upperarm01", side)), turn: f.inverse() * l.held("wrist", side) });
            }
        }
        let bar = carried.inverse() * (dir + f * Vec3::new(0.0, 0.0, 0.05)).normalize().cross(f * Vec3::new(-sgn * 0.97, 0.0, -0.22)).normalize();
        self.mid = Mid { way, run, lies, heading, bar, busy: [0.0; 2], inner: [0.0; 2], turn: hands[0].1 };
        let _ = dir1;
        let pose = l.pose;
        s.pose = pose;
        // ---- there
        if t >= mv.down.as_ref().map_or(mv.script.long, |d| d.long()) {
            match mv.way {
                Way::Swap => self.hand = mv.to,
                Way::Set => {
                    self.stood = mv.down.as_ref().map(|d| d.place);
                    self.place = GROUND;
                }
                _ => {}
            }
            // both arms go on from where they are
            let j = |n: &str, i: usize| s.d.bone(&format!("{n}.{}", ["L", "R"][i]));
            let arm = |i: usize, shut: f32| Some(Loose { shut, w: 1.0, at: f.inverse() * (s.pose.t[j("wrist", i)] - s.pose.t[j("upperarm01", i)]), turn: f.inverse() * s.pose.r[j("wrist", i)] });
            (self.led, self.led1) = (arm(self.hand, if matches!(mv.way, Way::On | Way::Set) { 0.1 } else { 1.0 }), arm(1 - self.hand, 0.1));
            match mv.way {
                Way::Swap => (self.goal, self.hold, self.hold_v) = (goal1, hands[1].0, Vec3::ZERO),
                Way::On | Way::Set => (self.goal, self.hold_v) = (Vec3::ZERO, Vec3::ZERO),
                _ => {}
            }
            self.bow = [self.hand, 1 - self.hand].map(|i| s.pose.t[j("lowerarm01", i)] - s.pose.t[j("upperarm01", i)]);
            self.work = [Work::NONE; 2];
            self.mid.lies = 0.0;
        } else {
            self.mv = Some(mv);
        }
    }
}

// ---------------------------------------------------------------- what is asked for, one thing after the other
impl Bags {
    pub fn lying(&self) -> impl Iterator<Item = &Box<Bag>> {
        self.lies.iter()
    }
    // where each kind is: 0, 1 the hands, 2 the back, 3 on the ground, 4 stowed away
    pub fn places(&self) -> [usize; 3] {
        Kind::ALL.map(|k| self.find(k).unwrap_or(if self.lies.iter().any(|b| b.kind == k) { GROUND } else { 4 }))
    }
    pub fn place_of(&self, k: Kind) -> Option<usize> {
        Some(self.places()[Kind::ALL.iter().position(|q| *q == k).unwrap()]).filter(|p| *p < 4)
    }
    // hands are busy with a bag: nothing else for them now
    pub fn handling(&self) -> bool {
        self.errand.is_some() || self.on.iter().flatten().any(|b| b.mv.is_some())
    }
    // down at the ground, or on the way to something there: the legs have nothing else to do either
    pub fn stooping(&self) -> bool {
        self.errand.is_some() || self.on.iter().flatten().any(|b| b.mv.as_ref().is_some_and(|m| m.down.is_some()))
    }
    // a new press of the keys, not the one they came with
    pub fn walked_off(&mut self, go: f32) -> bool {
        let was = std::mem::replace(&mut self.keys, go);
        go > 0.3 && was <= 0.3 && self.errand.is_some()
    }
    pub fn drop_orders(&mut self) {
        self.orders.clear();
        (self.errand, self.then) = (None, None);
    }
    pub fn waiting(&self) -> bool {
        !self.orders.is_empty()
    }
}
// the next thing, as soon as the last one is done
pub fn next(s: &mut Scene, dt: f32) {
    let up = s.on_their_feet();
    if !up {
        s.bags.orders.clear();
        s.bags.errand = None;
        // who is knocked over does not keep hold of a bag
        let hard = matches!(s.world_ragdoll_state(), "fall" | "down");
        for i in 0..3 {
            let goes = s.bags.on[i].as_ref().is_some_and(|b| hard && b.dig.is_none() && (i < 2 && !b.mv.as_ref().is_some_and(|m| m.way == Way::Off) || b.mv.is_some()));
            if goes {
                let b = s.bags.on[i].take().unwrap();
                s.bags.lies.push(b.let_go());
            }
        }
        return;
    }
    if let Some(e) = &mut s.bags.errand {
        e.left -= dt;
        let Some(m) = &mut s.mover else { return };
        let (me, way) = (m.place(), m.facing());
        let (far, turned) = (me.distance(e.to), wrap(e.face - way));
        if far < 0.45 {
            let k = 1.0 - (-dt * 3.0).exp();
            m.glide(((e.to - me) * k).clamp_length_max(0.22 * dt), (turned * k).clamp(-0.9 * dt, 0.9 * dt));
        }
        let there = far < 0.07 && turned.abs() < 0.14 && m.speed() < 0.30;
        e.calm = if there { e.calm + dt } else { 0.0 };
        if e.calm > 0.10 || e.left < 0.0 && far < 0.30 && turned.abs() < 0.6 {
            let e = s.bags.errand.take().unwrap();
            if let Err(why) = take_up(s, e.kind, e.hand) {
                s.bags.said = Some(why);
                s.bags.orders.clear();
            }
        } else if e.left < 0.0 {
            #[cfg(test)]
            println!("MOVE not there: {far:.2} m, {turned:.2} rad, {:.2} m/s, calm {:.2}", m.speed(), e.calm);
            s.bags.errand = None;
            s.bags.orders.clear();
            s.bags.said = Some("there is no getting at it");
        }
        return;
    }
    if s.bags.orders.is_empty() || s.bags.on.iter().flatten().any(|b| b.mv.is_some() || b.go < 1.0 || b.dig.is_some() || b.next) || s.act.busy() && !matches!(s.act.name(), "walk" | "run up") {
        return;
    }
    let (kind, to) = s.bags.orders[0];
    let Some(from) = Some(s.bags.places()[Kind::ALL.iter().position(|k| *k == kind).unwrap()]) else { return };
    let still = s.mover.as_ref().is_some_and(|m| m.speed() < 0.3);
    if (to == GROUND || from == GROUND) && !still {
        return; // (wish lets them stop first)
    }
    s.bags.orders.pop_front();
    let did = match (from, to) {
        (a, b) if a == b => Ok(()),
        (3, 0 | 1) => go_for(s, kind, to),
        (0 | 1, 3) => put_down(s, kind, from),
        // its strap comes off over the hand it was put on with; from there it goes on to the other one
        (2, 0 | 1) if kind != Kind::Pack && s.bags.on[2].as_ref().and_then(|b| b.fit.as_ref()).is_some_and(|t| t.mirrored != (to == 0)) && s.bags.on[0].is_none() && s.bags.on[1].is_none() => {
            let mut b = s.bags.on[2].take().unwrap();
            b.start(s, Way::Off, 2, 1 - to);
            s.bags.on[1 - to] = Some(b);
            s.bags.orders.push_front((kind, to));
            Ok(())
        }
        (0..=2, 0..=2) => {
            let mut b = s.bags.on[from].take().unwrap();
            let way = if to == 2 { Way::On } else if from == 2 { Way::Off } else { Way::Swap };
            b.start(s, way, from, to);
            s.bags.on[to] = Some(b);
            Ok(())
        }
        (4, _) if to < 3 => { s.bag_out(kind, to); Ok(()) }
        _ => { if from < 3 { s.bags.on[from] = None } else { s.bags.lies.retain(|b| b.kind != kind) } Ok(()) }
    };
    if let Err(why) = did {
        s.bags.orders.clear();
        s.bags.said = Some(why);
    }
}
impl Bag {
    pub fn start(&mut self, s: &Scene, way: Way, from: usize, to: usize) {
        let script = plan_of(way, self.kind);
        self.hand = match way { Way::Off => to, Way::On | Way::Swap | Way::Set => from, Way::Take => to };
        self.place = to;
        self.work = [Work::NONE; 2];
        self.arm = 1.0;
        if way == Way::Off {
            (self.hold_v, self.goal) = (Vec3::ZERO, Vec3::ZERO);
        }
        // the long strap goes over the shoulder away from the hand
        if way == Way::On && self.kind != Kind::Pack && !self.fit.as_ref().is_some_and(|t| t.fits(s) && t.mirrored == (self.hand == 0)) {
            self.fit = Some(worn::Fit::new(s, &Form { kind: self.kind, hang: 0.6, ..Default::default() }, self.hand == 0));
        }
        // the long strap is taken where it will lie on the shoulder
        if let (true, Kind::Duffle, Some(t), Some(l)) = (matches!(way, Way::On | Way::Off), self.kind, &self.fit, self.straps.get_mut(2)) {
            let n = l.long.len();
            l.grip = Some(if t.mirrored { n - 5 } else { 4 });
        }
        self.mv = Some(Move { way, t: 0.0, script, from, to, down: None, off: None });
    }
    // nobody holds it any more
    pub fn let_go(mut self: Box<Self>) -> Box<Bag> {
        self.lead = None;
        (self.mv, self.dig, self.next, self.home) = (None, None, false, false);
        (self.place, self.go, self.idle) = (GROUND, 1.0, 0.0);
        (self.bend, self.bend_v, self.work, self.posture, self.gaze) = ([0.0; 3], [0.0; 3], [Work::NONE; 2], [0.0; 5], Gaze::default());
        (self.hold_v, self.goal) = (Vec3::ZERO, Vec3::ZERO);
        self.wraps = [0.0; 3];
        self.laid.clear();
        self
    }
}
// where they have to stand for it, and off they go
fn go_for(s: &mut Scene, kind: Kind, hand: usize) -> Result<(), &'static str> {
    let Some(m) = &s.mover else { return Err("not now") };
    let me = m.place();
    let b = s.bags.lies.iter().find(|b| b.kind == kind).ok_or("it is not here")?;
    let strap = b.straps[b.nearest_grip(me)].mid();
    let (at, k) = (Vec2::new(strap.x, strap.z), kind.spec());
    if at.distance(me) > 4.0 {
        return Err("it is too far off");
    }
    let high = s.act.ground();
    let sgn = [1.0f32, -1.0][hand];
    let mut best = (f32::MAX, me, 0.0f32);
    let first = { let d = at - me; if d.length() > 0.25 { d.x.atan2(d.y) } else { m.facing() } };
    for i in 0..24 {
        let face = first + i as f32 * TAU / 24.0;
        let f = Quat::from_rotation_y(face);
        let p = strap - f * Vec3::new(sgn * 0.09, 0.0, REACH);
        let p = Vec2::new(p.x, p.z);
        let y = s.stage.ground(p, high, 0.50);
        if (y - strap.y).abs() > 0.75 || s.stage.out(p, y, 0.20).length() > 0.03 {
            continue;
        }
        // not on top of it, and not far round
        // the hand as it likes to take a handle that lies that way
        let twist = {
            let g = b.nearest_grip(me);
            let d = b.straps[g].along();
            let want = f * Vec3::new(-sgn * 0.5, 0.0, -0.85).normalize();
            let p = Vec3::new(-d.z, 0.0, d.x).normalize_or(want);
            p.dot(want).abs().clamp(0.0, 1.0).acos()
        };
        let low = [0.0f32, 0.10, 0.22].iter().map(|z| {
            let q = p + { let v = f * Vec3::new(0.0, 0.0, *z); Vec2::new(v.x, v.z) };
            let l = b.rot.inverse() * (Vec3::new(q.x, b.at.y + 0.10, q.y) - b.at);
            let o = Vec3::new(l.x.abs() - k.long, 0.0, l.z.abs() - k.half);
            let o = if (b.rot * Vec3::Y).y > 0.7 { Vec2::new(o.x, o.z).max(Vec2::ZERO).length() + o.x.max(o.z).min(0.0) } else { let c = b.at + b.rot * k.com; Vec2::new(c.x - q.x, c.z - q.y).length() - k.top * 0.5 };
            (0.13 - o).max(0.0)
        }).fold(0.0, f32::max);
        let cost = me.distance(p) + 0.35 * wrap(face - m.facing()).abs() + low * 12.0 + 0.45 * twist;
        if cost < best.0 {
            best = (cost, p, face);
        }
    }
    if best.0 == f32::MAX {
        return Err("there is no getting at it");
    }
    s.bags.errand = Some(Errand { kind, hand, to: best.1, face: wrap(best.2), left: 2.5 + me.distance(best.1) / 0.6, calm: 0.0 });
    Ok(())
}
fn take_up(s: &mut Scene, kind: Kind, hand: usize) -> Result<(), &'static str> {
    let i = s.bags.lies.iter().position(|b| b.kind == kind).ok_or("it is not here")?;
    let me = s.mover.as_ref().map_or(Vec2::ZERO, |m| m.place());
    let mut b = s.bags.lies.swap_remove(i);
    let floor = s.act.ground();
    let mid = b.straps[b.nearest_grip(me)].mid();
    let place = (b.at, b.rot);
    b.start(s, Way::Take, GROUND, hand);
    match b.stoop(s, Way::Take, place, mid.y - floor, mid) {
        Some(d) => b.mv.as_mut().unwrap().down = Some(d),
        None => { s.bags.lies.push(b.let_go()); return Err("not now") }
    }
    (b.found, b.low, b.idle) = ([Vec3::ZERO; 2], floor, 0.0);
    s.bags.on[hand] = Some(b);
    Ok(())
}
fn put_down(s: &mut Scene, kind: Kind, hand: usize) -> Result<(), &'static str> {
    let way = s.mover.as_ref().map_or(0.0, |m| m.facing());
    let (spot, lean) = lay(s, kind, hand, way, s.world_hips())?;
    let k = kind.spec();
    let sgn = [1.0f32, -1.0][hand];
    let turn = lean * Quat::from_rotation_y(way + sgn * 0.30);
    let mut b = s.bags.on[hand].take().ok_or("it is not with them")?;
    b.start(s, Way::Set, hand, hand);
    let handle = spot + turn * k.grip;
    match b.stoop(s, Way::Set, (spot, turn), handle.y - s.act.ground(), handle) {
        Some(d) => b.mv.as_mut().unwrap().down = Some(d),
        None => { b.mv = None; s.bags.on[hand] = Some(b); return Err("not now") }
    }
    b.low = s.act.ground();
    s.bags.on[hand] = Some(b);
    Ok(())
}
// which way the legs go while a bag on the ground is fetched
pub fn legs(s: &Scene) -> Option<(Vec2, Option<f32>)> {
    let m = s.mover.as_ref()?;
    if let Some(e) = &s.bags.errand {
        let d = e.to - m.place();
        let r = d.length();
        return Some((if r > 0.06 { d / r * (r / 0.55).clamp(0.30, 1.0) } else { Vec2::ZERO }, if r < 0.9 { Some(e.face) } else { None }));
    }
    let low = s.bags.stooping() || s.bags.orders.front().is_some_and(|(k, to)| *to == GROUND || s.bags.lies.iter().any(|b| b.kind == *k));
    low.then_some((Vec2::ZERO, Some(m.facing())))
}
impl Scene {
    // out of the inventory into a hand or on the back
    fn bag_out(&mut self, kind: Kind, to: usize) {
        let mut b = Box::new(Bag::new(kind, to));
        (b.came, b.go, b.from) = (3, 0.0, (Vec3::new(0.0, 0.05, -0.24), Quat::from_rotation_y(PI)));
        self.bags.on[to] = Some(b);
    }
    // into a hand (0 left, 1 right), on the back (2), or away. What was there changes places with it
    pub fn bag_to(&mut self, kind: Kind, to: Option<usize>) -> Result<(), &'static str> {
        if self.bags.digging() {
            return Err("still busy with a bag");
        }
        let i = Kind::ALL.iter().position(|k| *k == kind).unwrap();
        // (what is under way is finished first)
        let mut now = self.bags.places();
        if let Some(e) = &self.bags.errand {
            now[Kind::ALL.iter().position(|k| *k == e.kind).unwrap()] = e.hand;
        }
        let mut goal = now;
        goal[i] = to.unwrap_or(4);
        if let (Some(p), Some(o)) = (to, (0..3).find(|j| *j != i && Some(now[*j]) == to)) {
            let _ = p;
            // what lay on the ground, or came from outside, pushes the other one there
            goal[o] = if now[i] == GROUND && now.iter().any(|x| *x == 1 - to.unwrap().min(1)) || now[i] != GROUND { now[i] } else { 1 - to.unwrap().min(1) };
        }
        self.bags.orders = route(now, goal).into_iter().collect();
        if self.bags.orders.is_empty() && now != goal {
            return Err("not now");
        }
        Ok(())
    }
    // set it down; `fall`: just let it go. What is on the back comes off first
    pub fn bag_down(&mut self, kind: Kind, fall: bool) -> Result<(), &'static str> {
        if self.bags.digging() || self.bags.handling() {
            return Err("not now");
        }
        let Some(at) = self.bags.find(kind) else { return Err("it is not with them") };
        if at < 2 && fall {
            let b = self.bags.on[at].take().unwrap();
            self.bags.lies.push(b.let_go());
            return Ok(());
        }
        if at < 2 {
            lay(self, kind, at, self.mover.as_ref().map_or(0.0, |m| m.facing()), self.world_hips())?;
        }
        let mut now = self.bags.places();
        let i = Kind::ALL.iter().position(|k| *k == kind).unwrap();
        let goal = { let mut g = now; g[i] = GROUND; g };
        now[i] = at;
        self.bags.orders = route(now, goal).into_iter().collect();
        Ok(())
    }
}
pub type Orders = VecDeque<(Kind, usize)>;
// What hands.rs asks for. It says where each bag belongs, these movements bring it there
impl Bags {
    // all of them to where they belong, one after the other
    pub fn send(&mut self, goal: [usize; 3]) {
        self.orders = route(self.places(), goal).into_iter().collect();
    }
    pub fn nr(k: Kind) -> usize {
        Kind::ALL.iter().position(|q| *q == k).unwrap()
    }
    // the hand opens: from now on it goes where its body falls
    pub fn slip_off(&mut self, k: Kind) {
        if let Some(b) = self.find(k).and_then(|i| self.on[i].take()) {
            self.lies.push(b.let_go());
        }
        self.orders.retain(|o| o.0 != k);
    }
    pub fn gone(&mut self, k: Kind) {
        self.lies.retain(|b| b.kind != k);
        if let Some(i) = self.find(k) {
            self.on[i] = None;
        }
    }
    // it lies in the world with its middle there
    pub fn led(&mut self, k: Kind, mid: Vec3, rot: Quat) {
        let at = mid - rot * k.middle();
        match self.lies.iter_mut().find(|b| b.kind == k) {
            Some(b) => {
                if b.at.distance(at) > 0.001 || b.rot.angle_between(rot) > 0.004 {
                    b.idle = 0.0;
                }
                b.lead = Some((at, rot));
            }
            None => self.lies.push(left(k, at, rot)),
        }
    }
}

// ---------------------------------------------------------------- lying about
impl Bag {
    pub fn nearest_grip(&self, me: Vec2) -> usize {
        let far = |i: usize| { let m = self.straps[i].mid(); m.y * 3.0 * -1.0 + Vec2::new(m.x, m.z).distance(me) };
        *self.kind.grips().iter().min_by(|a, b| far(**a).total_cmp(&far(**b))).unwrap()
    }
    // it falls, tumbles and comes to rest
    pub fn tumble(&mut self, s: &Scene, dt: f32) {
        if self.idle > 0.8 || dt <= 0.0 {
            return;
        }
        let (k, lead) = (self.kind.spec(), self.lead);
        let c = self.load.x;
        let high = c.y.max(self.low);
        let g = |x: f32, z: f32| s.stage.ground(Vec2::new(x, z), high, 0.10);
        let e = 0.16;
        let y = g(c.x, c.z);
        let slope = Vec2::new(g(c.x + e, c.z) - g(c.x - e, c.z), g(c.x, c.z + e) - g(c.x, c.z - e)).clamp_length_max(0.5) / (2.0 * e);
        self.low = y - slope.length() * k.long;
        self.form.legs = Default::default();
        self.form.hands = [None; 2];
        self.form.arms = Default::default();
        let (ends, skin) = (self.form.ends(), self.form.skin());
        for st in &mut self.straps {
            Load::take(st, None, [Vec3::ZERO; 2], Vec3::ZERO);
        }
        let around = Around { skin: &skin, com: k.com, ends, hands: vec![None; self.straps.len()], legs: Default::default(), gives: 1.0, floor: y, slope: (Vec2::new(c.x, c.z), slope), rubs: true, tame: 0.0, stands: lead.or(self.stood).map(|p| (p.0, p.1, 1.0)), ride: None };
        self.load.legs = Default::default();
        let put = |l: &mut Load| if let Some((at, q)) = lead { (l.x, l.q, l.v, l.w) = (at + q * k.com, q, Vec3::ZERO, Vec3::ZERO) };
        put(&mut self.load);
        self.load.step(&mut self.straps, &around, dt);
        put(&mut self.load);
        self.load.was = None;
        (self.rot, self.at) = (self.load.q, self.load.x - self.load.q * k.com);
        // what is soft about it comes to rest as well
        self.squash_v += (-self.form.squash * 480.0 - self.squash_v * 13.0) * dt;
        self.form.squash += self.squash_v * dt;
        self.form.slosh *= (-dt * 9.0).exp();
        self.form.hang += ((if (self.rot * Vec3::Y).y > 0.8 { 0.0 } else { 0.55 }) - self.form.hang) * (1.0 - (-dt * 10.0).exp());
        let quiet = self.load.v.length() < 0.05 && self.load.w.length() < 0.25 && self.straps.iter().all(|s| s.v.iter().all(|v| v.length() < 0.10));
        self.idle = if quiet { self.idle + dt } else { 0.0 };
        self.slip = 0.0;
    }
}
#[cfg(test)]
mod check {
    use super::*;
    use crate::*;
    // every way from every place to every other, in numbers: BAG_ONLY=Backpack, BAG_TRACE=swap
    #[test]
    fn bag_moves() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let gpu = &init_gpu();
        std::thread::scope(|th| { let only = std::env::var("BAG_ONLY").ok(); for kind in Kind::ALL { if only.as_ref().is_some_and(|o| o != kind.name()) { continue; } th.spawn(move || {
            let (mut sc, _st) = creator::Scene::new_world(gpu.clone(), 64, 64, None).expect("human assets must exist");
            sc.place_world(Vec2::new(18.38, 100.47), 0.0);
            let trace = std::env::var("BAG_TRACE").ok();
            let dt = 1.0 / 60.0;
            let (hands, root) = ([sc.d.bone("wrist.L"), sc.d.bone("wrist.R")], sc.d.bone("root"));
            type Do = fn(&mut Scene, Kind) -> Result<(), &'static str>;
            let steps: Vec<(&str, f32, Do)> = vec![
                ("out of the inventory", 0.0, |s, k| s.bag_to(k, Some(1))),
                ("swap to left", 0.0, |s, k| s.bag_to(k, Some(0))),
                ("swap to right", 0.0, |s, k| s.bag_to(k, Some(1))),
                ("on from right", 0.0, |s, k| s.bag_to(k, Some(2))),
                ("off to right", 0.0, |s, k| s.bag_to(k, Some(1))),
                ("set down", 0.0, |s, k| s.bag_down(k, false)),
                ("take with left", 0.0, |s, k| s.bag_to(k, Some(0))),
                ("on from left", 0.0, |s, k| s.bag_to(k, Some(2))),
                ("off to left", 0.0, |s, k| s.bag_to(k, Some(0))),
                ("fall", 0.0, |s, k| s.bag_down(k, true)),
                ("wait", 0.0, |_, _| Ok(())),
                ("take with right", 0.0, |s, k| s.bag_to(k, Some(1))),
                ("walking swap", 0.8, |s, k| s.bag_to(k, Some(0))),
                ("walking on", 0.8, |s, k| s.bag_to(k, Some(2))),
                ("walking off", 0.8, |s, k| s.bag_to(k, Some(0))),
                ("search", 0.0, |s, k| s.bag_search(k)),
            ];
            let mut past: Vec<[Vec3; 2]> = vec![];
            let mut lines: Vec<Vec<Vec3>> = vec![];
            for (name, go, act) in steps {
                let did = act(&mut sc, kind);
                let tr = trace.as_ref().is_some_and(|t| name.contains(t.as_str()));
                // slip, jolt, bag in the body, strap in the body, strap jumps, bag jolt
                let mut m = [(0.0f32, 0.0f32, String::new()), (0.0, 0.0, String::new()), (0.0, 0.0, String::new()), (0.0, 0.0, String::new()), (0.0, 0.0, String::new()), (0.0, 0.0, String::new()), (0.0, 0.0, String::new())];
                let mut was: Vec<Vec3> = vec![];
                let mut n = 0;
                let mut calm = 0;
                loop {
                    let t = n as f32 * dt;
                    let hips = sc.world_hips();
                    sc.set_world_steer(Vec2::new(0.0, go), None, 0, (hips - Vec3::Z * 3.0, Vec3::Z));
                    sc.step_world(dt);
                    n += 1;
                    if let Some(w) = sc.bags.said.take() { println!("MOVE {} {name}: said {w} at {t:.2}", kind.name()); }
                    past.push(hands.map(|j| sc.pose.t[j] - sc.pose.t[root]));
                    let busy = sc.bags.handling() || sc.bags.waiting() || sc.bags.digging() || sc.bags.on.iter().flatten().any(|b| b.go < 1.0);
                    calm = if busy { 0 } else { calm + 1 };
                    if calm > 40 || t > 30.0 { break; }
                    let Some(b) = sc.bags.on.iter().flatten().chain(sc.bags.lies.iter()).next() else { continue };
                    let at = b.mv.as_ref().map_or(if b.dig.is_some() { b.clock() } else { -(n as f32) * dt }, |m| m.now());
                    macro_rules! see { ($i:expr, $v:expr, $s:expr) => {{ let v = $v; if v > m[$i].0 { m[$i] = (v, at, $s); } }} }
                    if let [.., x, y, z] = past[..] {
                        for k in 0..2 {
                            let j = ((z[k] - y[k]) - (y[k] - x[k])).length();
                            see!(1, j, format!("{}", ["L", "R"][k]));
                            if j > 0.040 { println!("JOLT {} {name} {at:.2} hand {k} main {} {:.0} mm: {:.0?} then {:.0?}, at {:.2?}, hold {:.2?} goal {:.2?} bend {:.2?} posture {:.2?} loose {:.2?}", kind.name(), b.hand, j * 1e3, ((y[k] - x[k]) * 1e3).to_array(), ((z[k] - y[k]) * 1e3).to_array(), z[k].to_array(), (b.hold - sc.pose.t[root]).to_array(), (b.goal - sc.pose.t[root]).to_array(), b.bend, b.posture, sc.bags.loose.map(|l| l.w)); }
                        }
                    }
                    see!(0, b.slip, String::new());
                    if b.mv.is_some() { see!(6, b.miss, String::new()); }
                    let com = b.load.x - sc.pose.t[root];
                    was.push(com);
                    if let [.., x, y, z] = was[..] { if b.place < 3 { let j = (z - y - (y - x)).length(); see!(5, j, String::new()); if j > 0.06 { println!("BJOLT {} {name} {at:.2} {:.0} mm: bag at {:.2?} then {:.2?}, place {:.2?}, up {:.2} lies {:.2}, hand {:.2?}", kind.name(), j * 1e3, y.to_array(), z.to_array(), b.mv.as_ref().and_then(|m| m.down.as_ref()).map(|d| d.place).or(b.dig.as_ref().map(|d| d.place)).map(|p| (p.0 + p.1 * b.kind.spec().com - sc.pose.t[root]).to_array()), (b.rot * Vec3::Y).y, b.mid.lies, (b.tail[0] - sc.pose.t[root]).to_array()); } } }
                    // the straps as they are drawn
                    let now: Vec<Vec<Vec3>> = (0..b.straps.len()).map(|i| b.strap(i, 40, 1.0).0.iter().map(|p| b.at + b.rot * *p).collect()).collect();
                    if lines.len() == now.len() && b.place < 3 {
                        for (i, (o, w)) in now.iter().zip(&lines).enumerate() {
                            for (j, (p, q)) in o.iter().zip(w).enumerate() { see!(4, (*p - *q).length(), format!("strap {i} point {j}")); }
                        }
                    }
                    let moving = b.mv.is_some();
                    if moving && n % 2 == 0 {
                        let skin: Vec<(Vec3, Vec3, usize)> = (0..sc.d.nb).filter(|v| sc.body[*v].distance_squared(b.at) < 1.2).map(|v| { let (i, w) = sc.d.hung(v); (sc.body[v], (0..4).map(|x| sc.pose.r[i[x] as usize] * sc.rest.n[v] * w[x]).sum::<Vec3>().normalize_or(Vec3::Y), v) }).collect();
                        let sign = |p: Vec3| { let mut l: Vec<(f32, f32, usize)> = skin.iter().map(|k| (k.0.distance_squared(p), (p - k.0).dot(k.1), k.2)).filter(|k| k.0 < 0.02).collect(); l.sort_by(|a, b| a.0.total_cmp(&b.0)); if l.len() < 4 { (1.0, 0) } else { (l[..4].iter().map(|k| k.1).sum::<f32>() / 4.0, l[0].2) } };
                        let part = |v: usize| sc.d.bones[sc.d.bone_of(v)].name.to_string();
                        for i in 0..72 {
                            let th = (i % 12) as f32 / 12.0 * TAU;
                            let (x, z) = b.form.round(th);
                            let (g, v) = sign(b.at + b.rot * b.form.wall(x, z, 0.15 + 0.16 * (i / 12) as f32));
                            if -g > m[2].0 { see!(2, -g, format!("{} u{:.1} v{:.1}", part(v), th, 0.15 + 0.16 * (i / 12) as f32)); }
                        }
                        for (i, o) in now.iter().enumerate() {
                            for (j, p) in o.iter().enumerate() {
                                let (g, v) = sign(*p);
                                let part = part(v);
                                // (a fist is closed round it)
                                if -g > m[3].0 && !["finger", "metacarpal", "wrist"].iter().any(|n| part.starts_with(n)) { see!(3, -g, format!("strap {i} point {j} in {part}")); }
                            }
                        }
                    }
                    if tr && n % 3 == 0 {
                        let o = sc.world_hips();
                        let f = Quat::from_rotation_y(-sc.mover.as_ref().unwrap().facing());
                        let q = |p: Vec3| { let p = f * (p - o); format!("{:+.2} {:+.2} {:+.2}", p.x, p.y, p.z) };
                        println!("TRACE {} {name} {at:.2}: L {} R {} bag {} up {:.2} slip {:.0} wraps {:.2?} strap {} | {}", kind.name(), q(sc.pose.t[hands[0]]), q(sc.pose.t[hands[1]]), q(b.load.x), (b.rot * Vec3::Y).y, b.slip * 1e3, b.wraps, q(b.straps[0].mid()), b.straps.get(1).map_or(String::new(), |s| q(s.mid())));
                    }
                    lines = now;
                }
                println!("MOVE {:<9}{name:<21}{:>5.2} s {:?} | off strap {:>3.0} mm {:>5.2} | hand jolt {:>3.0} {:>5.2} {} | bag in body {:>3.0} {:>5.2} {} | strap in body {:>3.0} {:>5.2} {} | strap goes {:>3.0} {:>5.2} {} | bag jolt {:>3.0} {:>5.2} | hand off {:>3.0} {:>5.2} | {:?}", kind.name(), n as f32 * dt, did.err().unwrap_or("ok"), m[0].0 * 1e3, m[0].1, m[1].0 * 1e3, m[1].1, m[1].2, m[2].0 * 1e3, m[2].1, m[2].2, m[3].0 * 1e3, m[3].1, m[3].2, m[4].0 * 1e3, m[4].1, m[4].2, m[5].0 * 1e3, m[5].1, m[6].0 * 1e3, m[6].1, sc.bags.places());
            }
        }); } });
    }
}
