// The recorded way up a ledge that is too high to jump onto: both hands on it, a push, one knee, up (assets/humans/moves.bin, made by
// tools/moves.py). It is played as it was recorded, while its way over the floor is bent to what is there: it arrives at this very ledge.
// act.rs puts hands and feet onto what they touch and passes the body on.
use crate::human::limbs::smooth;
use crate::human::motion::Bank;
use crate::human::{Data, Pose, Rest};
use glam::{Quat, Vec2, Vec3};

// Frames are those of its clip; metres those of the recorded person; z is 0 at the edge (tools/moves.py)
pub struct Ledge {
    clip: &'static str,
    pub high: f32,     // what they got onto
    lift: (f32, f32),  // the frames in which the body leaves the floor below for the one above
    start: f32,        // the last frame to begin with: later the feet have pushed off
    end: f32,
    hands: (f32, f32), // the frames in which hands lie on it
    reach: (f32, f32), // how much farther from the edge than recorded, or nearer, the whole of it may be done
    room: f32,         // how far in the feet stand in the end
}
pub const MANTLE: Ledge = Ledge { clip: "move_mantle", high: 0.965, lift: (24.0, 33.0), start: 16.0, end: 66.0, hands: (19.0, 47.0), reach: (-0.04, 0.24), room: 0.82 };
impl Ledge {
    // how far from the edge the recording begins
    pub fn far(&self, b: &Bank, k: f32) -> f32 {
        b.named(self.clip).map_or(0.0, |(a, _)| -b.along(a as f32) * k - self.reach.0)
    }
    // is something so high still like the recorded one? k: how much larger this body is than the recorded one
    pub fn fits(&self, high: f32, k: f32) -> bool {
        (high - self.high * k).abs() < 0.34
    }
}
#[derive(Clone)]
pub struct Move {
    pub t: f32,
    pub way: f32,
    pub v: f32,      // metres a second over the floor
    pub fresh: bool, // the picture before this one shows something else: what is different fades away
    pub low: f32,
    pub top: f32,
    pub edge: Vec3,
    pub ledge: &'static Ledge,
    frame: f32,
    gone: f32, // from the edge
    off: f32,  // nearer to the edge than recorded, all the way
    slip: f32, // and what is left of where they began, which fades
}
pub struct Now {
    pub frame: f32, // in the bank
    pub at: Vec2,
    pub lift: f32,   // higher than recorded
    pub up: f32,     // 0 below .. 1 on top
    pub hold: f32,   // how firmly the hands are on the ledge
    pub part: f32,   // how much of the way up is done
    pub over: bool,
}
fn upto(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

impl Move {
    // onto a ledge as recorded, from wherever they are before it: the moment of the recording that is as far from the edge as they are
    pub fn ledge(l: &'static Ledge, b: &Bank, k: f32, from: Vec2, way: f32, v: f32, low: f32, edge: Vec3) -> Option<Move> {
        let (a, _) = b.named(l.clip)?;
        let (sw, cw) = way.sin_cos();
        let gap = (Vec2::new(edge.x, edge.z) - from).dot(Vec2::new(sw, cw));
        let far = |f: f32| -b.along(a as f32 + f) * k;
        let n = (l.start * 2.0) as usize;
        let frame = (0..=n).map(|i| i as f32 * 0.5).min_by(|x, y| (far(*x) - gap).abs().total_cmp(&(far(*y) - gap).abs()))?;
        let off = (far(frame) - gap).clamp(l.reach.0, l.reach.1);
        Some(Move { t: 0.0, way, v, fresh: true, low, top: edge.y, edge, ledge: l, frame, gone: -gap, off, slip: far(frame) - off - gap })
    }
    // how far in from the edge they need the top to be flat
    pub fn room(&self, k: f32) -> f32 {
        self.ledge.room * k + self.off
    }
    // k: how much larger this body is than the recorded one
    pub fn step(&mut self, b: &Bank, k: f32, dt: f32) -> Now {
        let l = self.ledge;
        self.t += dt;
        self.frame += dt * 30.0;
        let (a, n) = b.named(l.clip).unwrap_or((0, 2));
        let was = self.gone;
        // where they began fades into the recorded way over the first steps
        self.gone = b.along(a as f32 + self.frame.min(l.end)) * k + self.off + self.slip * (1.0 - smooth(self.t * (1.0 / 0.36)));
        if dt > 0.0 {
            self.v = ((self.gone - was) / dt).clamp(0.0, 4.0);
        }
        let up = upto(self.frame, l.lift.0, l.lift.1);
        let part = smooth(up);
        let (s, c) = self.way.sin_cos();
        Now {
            frame: a as f32 + self.frame.clamp(0.0, n as f32 - 1.01),
            at: Vec2::new(self.edge.x, self.edge.z) + Vec2::new(s, c) * self.gone,
            lift: (self.top - self.low - l.high * k) * part,
            up,
            hold: smooth(upto(self.frame, l.hands.0 - 4.0, l.hands.0)) * (1.0 - smooth(upto(self.frame, l.hands.1, l.hands.1 + 4.0))),
            part,
            over: self.frame >= l.end,
        }
    }
}

// What is left of how they were and how they moved, when something else takes the body: it fades, the picture does not jump
pub struct Soft {
    off: Vec<(Vec3, Vec3)>, // turned how far, and how fast
    hip: (Vec3, Vec3),
    t: f32,
    half: f32,
}
fn fade(x: Vec3, v: Vec3, half: f32, t: f32) -> Vec3 {
    let y = 2.0 * std::f32::consts::LN_2 / half;
    (x + (v + x * y) * t) * (-y * t).exp()
}
impl Soft {
    // the last two pictures, and the two of what comes now, the second of each the newer one
    pub fn new(root: usize, was: [&Pose; 2], now: [&Pose; 2], dt: f32, half: f32) -> Soft {
        let saa = |q: Quat| { let q = q.normalize(); if q.w < 0.0 { -q } else { q }.to_scaled_axis() };
        let dt = dt.max(1e-3);
        let speed = |p: [&Pose; 2], i: usize| (saa(p[1].r[i] * p[0].r[i].inverse()) / dt).clamp_length_max(14.0);
        let off = (0..was[1].r.len()).map(|i| {
            let (a, b) = (speed(was, i), speed(now, i));
            (saa(Quat::from_scaled_axis(a * dt) * was[1].r[i] * now[1].r[i].inverse()), (a - b).clamp_length_max(14.0))
        }).collect();
        let go = |p: [&Pose; 2]| ((p[1].t[root] - p[0].t[root]) / dt).clamp_length_max(9.0);
        let (a, b) = (go(was), go(now));
        Soft { off, hip: (was[1].t[root] + a * dt - now[1].t[root], (a - b).clamp_length_max(4.0)), t: 0.0, half }
    }
    pub fn put(&mut self, d: &Data, r: &Rest, p: &mut Pose, dt: f32) -> bool {
        for (i, b) in d.bones.iter().enumerate() {
            let o = fade(self.off[i].0, self.off[i].1, self.half, self.t);
            p.r[i] = (Quat::from_scaled_axis(o) * p.r[i]).normalize();
            p.t[i] = if b.parent == usize::MAX { p.t[i] + fade(self.hip.0, self.hip.1, self.half, self.t) } else { p.t[b.parent] + p.r[b.parent] * (r.j[i] - r.j[b.parent]) };
        }
        self.t += dt;
        self.t < self.half * 7.0
    }
}

// how far the body is inside the ground: the thickness of its parts under their joints
pub fn sunk(d: &Data, p: &Pose, ground: f32) -> f32 {
    const PARTS: [(&str, f32); 14] = [("upperleg01.L", 0.105), ("upperleg01.R", 0.105), ("spine04", 0.11), ("spine03", 0.11), ("spine02", 0.12), ("spine01", 0.12), ("neck01", 0.07), ("upperarm01.L", 0.06), ("upperarm01.R", 0.06), ("lowerarm01.L", 0.045), ("lowerarm01.R", 0.045), ("lowerleg01.L", 0.055), ("lowerleg01.R", 0.055), ("head", 0.10)];
    let h = d.bone("head");
    let crown = ground + 0.10 - (p.t[h] + p.r[h] * Vec3::new(0.0, 0.10, 0.005)).y;
    PARTS.iter().map(|(n, r)| ground + r - p.t[d.bone(n)].y).fold(crown, f32::max).max(0.0)
}
