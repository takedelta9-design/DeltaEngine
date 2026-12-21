// Recorded single moves: up a ledge at a run or from a stand (assets/humans/moves.bin, made by tools/moves.py from several
// collections). Each is played as it was recorded, while its way over the floor is bent to what is there: it arrives at this very ledge, as
// fast as they were going. act.rs puts hands and feet onto what they touch and passes the body on.
use crate::human::limbs::smooth;
use crate::human::motion::Bank;
use crate::human::{Data, Pose, Rest};
use glam::{Quat, Vec2, Vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Up,
    Ledge, // onto something from a stand or a walk, as recorded: a step, a ledge as high as the hips
}
// A recorded way up. Frames are those of its clip; metres those of the recorded person; z is 0 at the edge (tools/moves.py)
pub struct Ledge {
    pub name: &'static str,
    clip: &'static str,
    pub high: f32,        // what they got onto
    lift: (f32, f32),     // the frames in which the body leaves the floor below for the one above
    start: f32,           // the last frame to begin with: later the feet have pushed off
    end: f32,
    pub hands: (f32, f32), // the frames in which hands lie on it
    reach: (f32, f32),    // how much farther from the edge than recorded, or nearer, the whole of it may be done
    room: f32,            // how far in the feet stand in the end
}
pub const STEP: Ledge = Ledge { name: "step up", clip: "move_step", high: 0.595, lift: (39.0, 53.0), start: 9.0, end: 63.0, hands: (0.0, 0.0), reach: (-0.12, 0.04), room: 0.45 };
pub const MANTLE: Ledge = Ledge { name: "mantle", clip: "move_mantle", high: 0.965, lift: (24.0, 33.0), start: 16.0, end: 66.0, hands: (19.0, 47.0), reach: (-0.04, 0.24), room: 0.82 };
#[derive(Clone)]
pub struct Move {
    pub kind: Kind,
    pub t: f32,
    pub way: f32,
    pub v: f32,      // metres a second over the floor
    pub fresh: bool, // the picture before this one shows something else: what is different fades away
    pub low: f32,
    pub top: f32,
    pub edge: Vec3,
    pub foot: (Vec3, Vec3), // the right foot when it began, and how fast it was
    clip: &'static str,
    frame: f32,
    from: Vec2,
    gone: f32,
    came: f32, // how fast they were
    pub ledge: Option<&'static Ledge>,
    off: f32,  // nearer to the edge than recorded, all the way
    slip: f32, // and what is left of where they began, which fades
}
pub struct Now {
    pub frame: f32, // in the bank
    pub at: Vec2,
    pub lift: f32,   // higher than recorded
    pub up: f32,     // 0 below .. 1 on top
    pub hold: f32,   // how firmly the left hand is on the ledge
    pub stand: f32,  // the right foot goes up there and stands
    pub late: f32,   // 0: the left foot still pushes off below .. 1: it has to come over the edge
    pub part: f32,   // of a recorded ledge: how much of the way up is done
    pub over: bool,
}
// the ledge it was recorded on: how far from the start of the recording, how high, metres of the recorded person
const EDGE: f32 = 0.74;
const HIGH: f32 = 1.03;
const PACE: f32 = 0.0863; // and how far they come in one picture
// where a runner has to be for it, metres before the edge
pub fn near_enough(k: f32, v: f32) -> f32 {
    (EDGE - PACE) * k + 0.09 * v
}
pub fn able<T: std::ops::Deref<Target = Bank>>(b: &Option<T>) -> bool {
    b.as_ref().is_some_and(|b| b.named("move_up").is_some())
}
fn upto(x: f32, a: f32, b: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

impl Move {
    fn new(kind: Kind, clip: &'static str, frame: f32, from: Vec2, way: f32, v: f32, low: f32) -> Move {
        Move { kind, t: 0.0, way, v, fresh: true, low, top: low, edge: Vec3::ZERO, foot: (Vec3::ZERO, Vec3::ZERO), clip, frame, from, gone: 0.0, came: v, ledge: None, off: 0.0, slip: 0.0 }
    }
    pub fn up(from: Vec2, way: f32, v: f32, low: f32, edge: Vec3) -> Move {
        Move { top: edge.y, edge, ..Move::new(Kind::Up, "move_up", 1.0, from, way, v, low) }
    }
    // onto a ledge as recorded, from wherever they are before it: the moment of the recording that is as far from the edge as they are
    pub fn ledge(l: &'static Ledge, b: &Bank, k: f32, from: Vec2, way: f32, v: f32, low: f32, edge: Vec3) -> Option<Move> {
        let (a, _) = b.named(l.clip)?;
        let (sw, cw) = way.sin_cos();
        let d = Vec2::new(sw, cw);
        let gap = (Vec2::new(edge.x, edge.z) - from).dot(d);
        let far = |f: f32| -b.along(a as f32 + f) * k;
        let n = (l.start * 2.0) as usize;
        let frame = (0..=n).map(|i| i as f32 * 0.5).min_by(|x, y| (far(*x) - gap).abs().total_cmp(&(far(*y) - gap).abs()))?;
        let off = (far(frame) - gap).clamp(l.reach.0, l.reach.1);
        let mut m = Move::new(Kind::Ledge, l.clip, frame, Vec2::new(edge.x, edge.z), way, v, low);
        (m.top, m.edge, m.ledge, m.off, m.slip) = (edge.y, edge, Some(l), off, far(frame) - off - gap);
        m.gone = -gap;
        Some(m)
    }
    // how far from the edge the recording begins: who is farther away walks up first
    pub fn ledge_far(l: &Ledge, b: &Bank, k: f32) -> f32 {
        b.named(l.clip).map_or(0.0, |(a, _)| -b.along(a as f32) * k - l.reach.0)
    }
    // how far in from the edge they need the top to be flat
    pub fn room(&self, k: f32) -> f32 {
        self.ledge.map_or(0.0, |l| l.room * k) + self.off
    }
    pub fn name(&self) -> &'static str {
        match self.kind { Kind::Up => "run up", Kind::Ledge => self.ledge.map_or("ledge", |l| l.name) }
    }
    fn dir(&self) -> Vec2 {
        let (s, c) = self.way.sin_cos();
        Vec2::new(s, c)
    }
    // k: how much larger this body is than the recorded one
    pub fn step(&mut self, b: &Bank, k: f32, dt: f32) -> Now {
        self.t += dt;
        let f = dt * 30.0;
        let (lift, up, hold, over);
        let (mut stand, mut late) = (0.0, 0.0);
        let mut part = 0.0;
        match self.kind {
            Kind::Up => {
                // the recording throws the leg up in three pictures; a person takes a little longer
                self.frame += f * (0.50 + 0.46 * smooth((self.frame - 2.0) * 0.25));
                let into = self.dir();
                let start = (self.from - Vec2::new(self.edge.x, self.edge.z)).dot(into);
                let at = |f: f32| (f * PACE - EDGE) * k;
                let was = self.gone;
                // from where they really were, as fast as they were, onto the recorded way
                let w = 1.0 - smooth(self.t * (1.0 / 0.34));
                self.gone = (at(self.frame) - start) * (1.0 - w) + self.came * self.t * w;
                if dt > 0.0 {
                    self.v = ((self.gone - was) / dt).clamp(1.5, 5.0);
                }
                stand = 1.0 - upto(self.frame, 13.5, 16.0);
                late = upto(self.frame, 5.0, 8.0);
                lift = (self.top - self.low - HIGH * k) * smooth(upto(self.frame, 0.5, 7.0));
                up = upto(self.frame, 1.0, 14.0);
                hold = upto(self.frame, 2.2, 5.0) * (1.0 - upto(self.frame, 9.5, 12.5));
                over = self.frame >= 17.5;
            }
            Kind::Ledge => {
                let l = self.ledge.unwrap();
                self.frame += f;
                let a = b.named(self.clip).map_or(0, |c| c.0) as f32;
                let was = self.gone;
                // where they began fades into the recorded way over the first steps
                self.gone = b.along(a + self.frame.min(l.end)) * k + self.off + self.slip * (1.0 - smooth(self.t * (1.0 / 0.36)));
                if dt > 0.0 {
                    self.v = ((self.gone - was) / dt).clamp(0.0, 4.0);
                }
                part = smooth(upto(self.frame, l.lift.0, l.lift.1));
                lift = (self.top - self.low - l.high * k) * part;
                up = upto(self.frame, l.lift.0, l.lift.1);
                hold = smooth(upto(self.frame, l.hands.0 - 4.0, l.hands.0)) * (1.0 - smooth(upto(self.frame, l.hands.1, l.hands.1 + 4.0)));
                over = self.frame >= l.end;
            }
        }
        let (a, n) = b.named(self.clip).unwrap_or((0, 2));
        Now { frame: a as f32 + self.frame.clamp(0.0, n as f32 - 1.01), at: self.from + self.dir() * self.gone, lift, up, hold, stand, late, part, over }
    }
    // the right foot on its way to its place on the ledge: from where it was, as fast as it was, up first and then in. How far along, too
    pub fn swing(&self, to: Vec3) -> (Vec3, f32) {
        const LONG: f32 = 0.34;
        const INV_LONG: f32 = 1.0 / LONG;
        let (p, v) = self.foot;
        let way = |p: Vec3, v: Vec3, t: f32, long: f32, inv_long: f32| {
            let u = (t * inv_long).clamp(0.0, 1.0);
            let k = u * u * (3.0 - 2.0 * u);
            p * (1.0 - k) + v * (long * u * (1.0 - u) * (1.0 - u)) + to * k
        };
        let u = (self.t * INV_LONG).min(1.0);
        let (flat, high) = (way(p, v, self.t, LONG, INV_LONG), way(p, v, self.t, LONG * 0.74, INV_LONG * (1.0 / 0.74)));
        (Vec3::new(flat.x, high.y + 0.09 * (u * std::f32::consts::PI).sin(), flat.z), u)
    }
    // where the right foot stands on the ledge, from its edge
    pub fn step_on(k: f32) -> f32 {
        0.20 * k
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
