// What people do with things (stage.rs): look where the camera looks, take something and put it down, open a door, climb, jump, stand on stairs.
// Nothing of this is recorded. Every movement is planned when it starts (which crouch reaches it with the least effort, which way the hand has to
// lie, where the fingers touch) and then played on top of the recorded walking and standing (limbs.rs does the bending).
use super::moves::{self, Move, Soft};
use super::stage::{Hurdle, Shape, Stage, LEAF, LEVER, SPINDLE};
use super::Scene;
use crate::human::limbs::{down_of, heading, smooth, yaw_of, Bend, Gaze, Hand, Limbs, Size, FLAT, OPEN};
use crate::human::mobility::JumpPlan;
use crate::human::motion::{wrap, Bank, LocoMode, Mover, Want, ALIKE};
use crate::human::Pose;
use glam::{Quat, Vec2, Vec3};
#[path = "hands.rs"]
pub mod hands;
#[path = "takes.rs"]
mod takes;
use takes::Take;
use super::goods::Place;
use hands::{Grab, Hands, Held, Hold};

const R: f32 = 0.24; // a person's radius for walls
fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
fn v2(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
fn dir(yaw: f32) -> Vec2 {
    Vec2::new(yaw.sin(), yaw.cos())
}
fn left(d: Vec2) -> Vec2 {
    Vec2::new(d.y, -d.x)
}
fn upto(x: f32, a: f32, b: f32) -> f32 {
    smooth((x - a) / (b - a))
}
// a joint between two ends turns about the line through them, at a speed a body has
pub(super) fn swing(was: &mut Vec3, line: Vec3, to: Vec3, dt: f32) -> Vec3 {
    let line = line.normalize_or(-Vec3::Y);
    let to = to.reject_from(line).normalize_or_zero();
    let a = was.reject_from(line).normalize_or(to);
    let by = line.dot(a.cross(to)).atan2(a.dot(to));
    let most = (by.abs() * (1.0 - (-dt / 0.035).exp())).min(13.0 * dt);
    *was = (Quat::from_axis_angle(line, by.signum() * most) * a).normalize_or(to);
    *was
}
fn twin(p: &Pose) -> Pose {
    Pose { r: p.r.clone(), t: p.t.clone(), blink: p.blink }
}

// a place and a turn
#[derive(Clone, Copy, Default, Debug)]
pub struct At {
    pub p: Vec3,
    pub q: Quat,
}
impl At {
    fn new(p: Vec3, q: Quat) -> At {
        At { p, q }
    }
    fn of(&self, o: &At) -> At {
        At { p: self.p + self.q * o.p, q: self.q * o.q }
    }
    fn back(&self) -> At {
        At { p: self.q.inverse() * -self.p, q: self.q.inverse() }
    }
    fn mix(&self, o: &At, k: f32) -> At {
        At { p: self.p.lerp(o.p, k), q: self.q.slerp(o.q, k) }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thing {
    Item(usize),
    Grown(u32),  // a branch or a stone where it grew: its place in the forest's table
    Door,
    Fixed(Vec3), // a tree, a boulder: the place on it to hold on to
}
// taking something, or putting it down
#[derive(Clone)]
struct Reach {
    put: bool,
    t: f32,
    down: f32,
    up: f32,
    bend: Bend,
    step: Option<usize>, // this foot goes back for it
    spot: At,            // where the thing lies
    from: Vec3,          // the way the hand comes
    me: (Vec2, f32),     // where they stand for it, and face
    live: bool,          // the recorded stop goes on underneath: they reach for it while they come to a stand
    snatch: bool,        // on the move: the legs walk on past it
    body: Option<Take>,  // how somebody recorded goes down for it
    h: Held,
}
#[derive(Clone)]
struct Open {
    t: f32,
    side: f32, // 1: pushes it, -1: pulls it
    s: usize,
    hand: At, // the wrist against the lever
    shape: Hand,
    bend: Bend,
    flat: bool, // at a run: no handle, the flat hand against the leaf
    off: f32, // seconds since the hand let go
    last: At,
    me: (Vec2, f32),
}
// one stretch of a hand or foot: it is there from `on` to `off`, then goes to the next place
#[derive(Clone, Copy)]
struct Touch {
    on: f32,
    off: f32,
    at: At,
    home: bool, // wherever they stand in the end
    kind: u8,   // hands: 0 loose, 1 flat, 2 hooked over an edge
}
#[derive(Clone)]
struct Climb {
    name: &'static str,
    t: f32,
    long: f32,
    fade: f32,
    way: f32,
    edge: Vec3,
    end: Vec2,
    top: f32,
    low: f32, // the ground they came from
    run: f32, // speed they go on with
    hips: Vec<(f32, Vec3, [f32; 3])>, // when, where, (pelvis forward, back bent, leaning left)
    v0: Vec3,
    v1: Vec3,
    limbs: [Vec<Touch>; 4], // hands, feet
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum JumpKind {
    Stand,  // off both feet
    Stride, // on the move, off one foot
    Drop,   // they walked off an edge
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum JumpPhase {
    Load, // down and off the floor, as recorded
    Air,  // the flight: the recorded one, as long as this one lasts
    Land, // the feet catch them; then walking and standing have the body again
}
// A jump is a recording, played to what happens here: how high they come and where they land is worked out, the recording shows how a body does
// it. On the floor it carries them as it was recorded, in the air they fly
// a thing they hop over: where the middle of it is, which way they go, how far it reaches to both sides of the middle, where its top is
#[derive(Clone, Copy)]
struct Over {
    mid: Vec2,
    way: Vec2,
    half: f32,
    top: f32,
    fly: f32, // how fast
}
// A jump at something: over it, or up onto it
struct Flight {
    over: Option<Over>,
    onto: Option<(Vec2, f32)>, // the place they come down on, how high it is
    way: Vec2,
    up: f32,
    fly: f32,
    t: f32, // seconds until the feet have to leave the ground
    hop: bool,
}
// Where a flight ends
#[derive(Clone, Copy, Debug)]
pub struct Lands {
    pub t: f32,     // in so many seconds
    pub into: f32,  // how hard they come against the ground there, metres a second
    pub along: f32, // and how fast along it
    pub steep: f32, // how steep it is: metres down for each metre on
}
impl Lands {
    // at, high: where they are; they go up with `vy` and over the ground with `v`. `bare`: only the land counts, not what lies on it
    fn of(stage: &Stage, at: Vec2, high: f32, vy: f32, v: Vec2, bare: bool) -> Lands {
        const G: f32 = 9.81;
        const LONG: f32 = 3.0;
        let y = |t: f32| high + vy * t - 0.5 * G * t * t;
        let land = |p: Vec2| if stage.world_mode { crate::world::terrain_h(p.x, p.y) } else { 0.0 };
        let in_it = |t: f32| { let p = at + v * t; y(t) <= if bare { land(p) } else { stage.ground(p, y(t), 0.05) } };
        let (mut a, mut b) = (0.0, 0.0);
        while b < LONG && (b == 0.0 || !in_it(b)) {
            (a, b) = (b, b + 0.04);
        }
        for _ in 0..4 {
            let m = (a + b) * 0.5;
            if in_it(m) { b = m } else { a = m }
        }
        let p = at + v * b;
        let n = if stage.world_mode && (bare || stage.ground(p, y(b), 0.10) < land(p) + 0.05) { crate::world::terrain_normal(p.x, p.y) } else { Vec3::Y };
        let w = Vec3::new(v.x, vy - G * b, v.y);
        let into = (-w.dot(n)).max(0.0);
        Lands { t: b, into, along: (w + n * into).length(), steep: n.x.hypot(n.z) / n.y.max(0.05) }
    }
    // Nobody lands on their feet from that: too hard (from more than three metres up), on a wall, or at a speed no legs keep up with
    fn falls(&self) -> bool {
        self.into > 8.0 || self.steep > 1.35 || self.into.hypot(self.along) > 11.0
    }
}
#[derive(Clone)]
struct Jump {
    kind: JumpKind,
    small: bool,        // a hop
    phase: JumpPhase,
    t: f32,             // seconds in this phase
    ground0: f32,       // the ground they left
    peak: f32,          // how high above it they came
    up: f32,            // metres a second, when the feet leave it
    came: Vec2,         // how fast they were when it began
    air_t: f32,
    plan: JumpPlan,
    flown: bool,        // of a jump in parts: the first one is over
    marks: [f32; 4],    // frames: the feet leave the floor, are back on it, from when on they can walk off, the end
    frame: f32,
    fresh: bool,        // the picture before this one shows something else
    pin: [Option<Vec2>; 2], // a foot that stands: where the ball of it is, and stays
    over: Option<Over>, // what it goes over
    onto: Option<(Vec2, f32, f32)>, // or up onto: the place, how high that is, how fast they go there
    side: bool,         // not the way they face
    way: Vec2,          // the way there
    slip: [Vec2; 2],    // how far that is from where the recording has it; fades once the foot is up
}
impl Jump {
    fn label(&self) -> &'static str {
        match (self.kind, self.small, self.phase) {
            (JumpKind::Drop, _, JumpPhase::Land) => "drop land",
            (JumpKind::Drop, ..) => "fall",
            (_, true, JumpPhase::Load) => "hop load",
            (_, true, JumpPhase::Air) => "hop air",
            (_, true, JumpPhase::Land) => "hop land",
            (JumpKind::Stand, _, JumpPhase::Load) => "jump load",
            (JumpKind::Stand, _, JumpPhase::Air) => "jump air",
            (JumpKind::Stand, _, JumpPhase::Land) => "jump land",
            (JumpKind::Stride, _, JumpPhase::Load) => "leap load",
            (JumpKind::Stride, _, JumpPhase::Air) => "leap air",
            (JumpKind::Stride, _, JumpPhase::Land) => "leap land",
        }
    }
    // the recording that shows this phase
    fn clip(&self) -> usize {
        match self.plan {
            JumpPlan::Whole { cid } => cid,
            JumpPlan::Parts { land, .. } if self.phase == JumpPhase::Land => land,
            JumpPlan::Parts { air, .. } if self.flown => air,
            JumpPlan::Parts { start, .. } => start,
        }
    }
    fn bank_frame(&self, b: &Bank) -> f32 {
        let (a, len) = b.clip_span(self.clip());
        let last = (len - 1) as f32 - 0.01;
        let round = self.flown && self.phase == JumpPhase::Air; // falling goes on and on
        a as f32 + if round { self.frame.rem_euclid(last) } else { self.frame.clamp(0.0, last) }
    }
    fn new(kind: JumpKind, small: bool, plan: JumpPlan, frame: f32, came: Vec2, up: f32, ground0: f32, b: &Bank) -> Jump {
        let drop = kind == JumpKind::Drop;
        let marks = match plan {
            JumpPlan::Whole { cid } => {
                let (off, land, end) = b.jump_frames(cid);
                let soon = if kind == JumpKind::Stride { land + 3.0 } else { b.caught(cid, land) };
                [off, land, soon.min(end), end]
            }
            JumpPlan::Parts { start, land, .. } => {
                let end = (b.clip_span(land).1 - 1) as f32;
                [b.jump_frames(start).0, 0.0, if kind == JumpKind::Stride || came.length() > 1.8 { 4.0 } else { b.caught(land, 0.0) }, end]
            }
        };
        Jump { kind, small, phase: if drop { JumpPhase::Air } else { JumpPhase::Load }, t: 0.0, ground0, peak: 0.0, up, came, air_t: 0.0, plan, flown: drop, marks, frame, fresh: true, pin: [None; 2], over: None, onto: None, side: false, way: Vec2::ZERO, slip: [Vec2::ZERO; 2] }
    }
    fn at(mut self, f: Flight, to: Vec2) -> Jump {
        (self.over, self.onto, self.side, self.way) = (f.over, f.onto.map(|(p, y)| (p, y, f.fly)), to.y < 0.7 * to.length(), f.way);
        self
    }
    // where they have to leave the ground for it, and how fast
    fn leaves(&self, high: f32) -> Option<(Vec2, Vec2)> {
        if let Some(o) = &self.over {
            return Some((o.mid - o.way * o.fly * self.up / 9.81, o.way * o.fly));
        }
        let (at, top, fly) = self.onto?;
        let down = (self.up + (self.up * self.up - 2.0 * 9.81 * (top - high)).max(0.0).sqrt()) / 9.81;
        let d = self.way;
        Some((at - d * fly * down, d * fly))
    }
    // how fast they have to go in the end, if it is at something
    fn aims(&self) -> Option<f32> {
        self.over.as_ref().map(|o| o.fly).or(self.onto.map(|o| o.2))
    }
    // how far the recording goes over the floor with this step, as fast: metres a second
    fn pace(&self, b: &Bank, way: f32, scale: f32) -> Vec2 {
        let f = self.bank_frame(b);
        let (a, len) = b.clip_span(self.clip());
        let (p, q) = ((f - 0.5).max(a as f32), (f + 0.5).min((a + len - 1) as f32 - 0.01));
        b.travel(p, q, way) * (scale * 30.0 / (q - p).max(0.1))
    }
}
#[derive(Clone, Default)]
enum Do {
    #[default]
    Nothing,
    Walk { to: Vec2, face: f32, left: f32, then: Thing, put: Option<At>, with: Vec<usize>, drag: bool },
    Reach(Box<Reach>),
    Door(Box<Open>),
    Climb(Box<Climb>),
    Near(Vec2, f32), // running up to something: which way, for how long at most
    Jump(Box<Jump>),
    Move(Box<Move>), // recorded as a whole (moves.rs)
}
const OFF: f32 = 0.45; // so much of the way up again they stay where they are; from then on they may walk off
const PUSH: f32 = 0.80; // seconds until they walk into the door they push
// What they have just done that can be heard. It is noted where it happens; sound.rs reads it once a picture
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed {
    Jump,            // the feet push off
    Climb,           // hands on an edge
    Rustle,          // the body gets down or up, a thing goes from hand to hand or out of a hand
    Take(f32),       // a hand closes on it: kg
    Set(f32),        // it is put down: kg
    Stow(f32, bool), // into a bag or onto the back; true: into furniture
    Fetch(f32, bool),
    Cupboard,        // furniture is opened
    Bag,             // a bag is opened to look through it
    Shove,
    Hold,            // hands on something heavy or firm
    Shut,            // they have walked away from the furniture they looked into
    Chew,            // a mouthful of what they eat
    Work(AtWork),    // the recorded hands at work, mostly of other people
}
// where the hands go in a recording of work (motion.rs, play_emote)
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AtWork {
    Table,
    Shelf,
    Ground,
}
// the small scenes from 8 on are work, in the order table, shelf, shelf, seat, table, stoop, bend
pub fn work_of(i: usize) -> Option<AtWork> {
    Some(match i.checked_sub(8)? % 7 {
        1 | 2 => AtWork::Shelf,
        5 | 6 => AtWork::Ground,
        _ => AtWork::Table,
    })
}
// The last few, and how many there have been in all: a reader keeps its own count
#[derive(Clone, Copy)]
pub struct Deeds {
    n: u32,
    last: [Deed; 8],
}
impl Default for Deeds {
    fn default() -> Deeds {
        Deeds { n: 0, last: [Deed::Rustle; 8] }
    }
}
impl Deeds {
    pub fn push(&mut self, d: Deed) {
        self.last[self.n as usize % 8] = d;
        self.n = self.n.wrapping_add(1);
    }
    // what is new since the count was `seen`, the oldest first
    pub fn since(&self, seen: &mut u32) -> impl Iterator<Item = Deed> + '_ {
        // (a count from another life: nothing is new)
        let new = if *seen > self.n { 0 } else { (self.n - *seen).min(8) };
        *seen = self.n;
        (self.n - new..self.n).map(|i| self.last[i as usize % 8])
    }
}

#[derive(Default)]
pub struct Act {
    pub deeds: Deeds,
    pub guard: bool, // the player wants the hands up (the fighting stance)
    pub ahead: Option<(Hurdle, &'static str)>, // what lies on their way, and what they do about it
    jumps: bool, // they are about to jump over or onto what is in front of them
    leap: f32, // Space was pressed before something big: for so long they jump at it as soon as they are near enough
    shift: [f32; 2], // how much farther a foot comes down, so as not to stand on a stick
    auto: Option<Box<Open>>,       // the door taken by the handle in passing, without being asked
    pub cam: Option<(Vec3, Vec3)>, // where the camera is and which way it looks
    pub near: Option<Thing>,       // what E would use now
    pub up: f32,                   // how much higher than on the floor the camera should be
    pub said: String,
    pub log: Vec<String>,          // what happened, for measuring
    pub touch: [Option<Vec3>; 4],  // where hands and feet should be now, for measuring
    gaze: Gaze,
    front: bool, // the camera is in front of them
    doing: Do,
    pub hands: Hands, // what they hold, drag, pack (hands.rs)
    high: f32, // the ground under them
    vy: f32,
    air: bool,
    fly: f32,        // seconds in the air
    lands: Option<Lands>, // in the air: where that ends
    lost: f32,       // for so long the ground has been going down steeper than they can run
    dip: (f32, f32), // knees giving way after a landing: metres, metres a second
    foot: [f32; 2],  // the ground under each foot
    swing: [(f32, f32, Option<f32>); 2], // a foot in the air: for how long, the ground it left, the ground it goes to
    foot_v: [f32; 2],
    out: [Vec2; 2], // feet kept out of crates and walls
    set: [Vec2; 2], // feet set down a little farther or nearer than recorded, so that they stand on one step
    sunk: f32,
    size: Size,
    shown: Option<Pose>, // the last picture
    glance: (Option<Thing>, f32),
    turn: f32,
    was: Vec2,
    keys: Vec2,      // what the player asked for in the last step
    bow: [Vec3; 2],  // where each elbow points from the line between shoulder and wrist
    kneel: [Vec3; 2], // the same of the knees, climbing
    settle: f32,     // seconds there already, feet not yet
    lead: Vec2,      // the camera catches up when something else takes the body
    rode: bool,
    low: bool,       // they crouch
    soft: Option<Soft>,
    before: Option<Pose>, // the picture before the last one
    raw: Option<Pose>,    // recorded walking in the last step, while a move has the body
    given: bool,     // a recorded move has just passed the body on
    sag: f32,        // how far the knees were bent already when they touched down
    stood: f32,      // how high the recorded hips were then
    clear: [f32; 2], // a foot held up over an edge while they fall off it
    aside: [Vec2; 2],
    stay: [Option<(Vec3, Quat, Quat)>; 2], // a foot that a move left standing, until they walk off
    strayed: [Vec3; 2],
    ram: (f32, f32), // the shoulder against a door: how much, and which (1: the left one)
    ledge: (f32, f32), // the ground under them in the last picture; how much of a step up they have not climbed yet
    wrist: [Option<(Vec3, Quat)>; 2], // where the hands were, seen from the shoulders: none jumps from there
}
impl Act {
    pub fn stand_up(&mut self) {
        self.low = false;
    }
    pub fn holds(&self) -> bool {
        !self.hands.empty() || self.hands.grab.is_some()
    }
    // which foot the recording shown now has on the floor
    pub fn feet_down(&self, b: &Bank, m: &Mover) -> [bool; 2] {
        let f = match &self.doing {
            Do::Jump(j) if j.phase == JumpPhase::Air => 0,
            Do::Jump(j) => b.clip_foot(j.bank_frame(b) as usize),
            Do::Nothing | Do::Walk { .. } => m.recorded_feet(b),
            _ => 0,
        };
        [f & 1 == 1, f >> 1 & 1 == 1]
    }
    fn begin(&mut self, j: Jump, s: &mut Scene) {
        self.deeds.push(Deed::Jump);
        self.log.push(format!("{:?} jump{} from {:.1} m/s, up with {:.2} m/s", j.kind, if j.small { " (hop)" } else { "" }, j.came.length(), j.up));
        if let Some(m) = &mut s.mover {
            m.set_airborne(true);
        }
        self.doing = Do::Jump(Box::new(j));
    }
    pub fn busy(&self) -> bool {
        !matches!(self.doing, Do::Nothing)
    }
    pub fn name(&self) -> &'static str {
        match &self.doing {
            Do::Nothing => if self.air { "air" } else if self.hands.dig.as_ref().is_some_and(|d| d.stand.is_none()) { "stow" } else if self.hands.pass.is_some() { "hand over" } else { "-" },
            Do::Walk { .. } => "walk",
            Do::Reach(r) => if r.put { "put" } else { "take" },
            Do::Door(_) => "door",
            Do::Climb(c) => c.name,
            Do::Near(..) => "run up",
            Do::Jump(j) => j.label(),
            Do::Move(m) => m.name(),
        }
    }
    // which way they are asked to go
    pub fn asked(&self) -> Vec2 {
        self.keys
    }
    // the body follows worked-out paths of hips, hands and feet, not a recording
    pub fn computed(&self) -> bool {
        matches!(self.doing, Do::Climb(_))
    }
    pub fn ground(&self) -> f32 {
        self.high
    }
    // from the shoulder joints to the skin of the back
    pub fn back_deep(&self) -> f32 {
        self.size.wide * 0.62
    }
    pub fn airborne(&self) -> bool {
        self.air
    }
    // they fall: the body has let go of whatever they were doing (body.rs)
    pub fn limp(&mut self) {
        (self.doing, self.auto, self.soft) = (Do::Nothing, None, None);
        (self.air, self.vy, self.fly, self.lands, self.leap, self.low) = (false, 0.0, 0.0, None, 0.0, false);
        (self.dip, self.sunk, self.stay) = ((0.0, 0.0), 0.0, [None; 2]);
    }
    pub fn reset_at(&mut self, y: f32, at: Vec2) {
        self.high = y;
        self.up = y;
        self.foot = [y, y];
        self.swing = [(0.0, y, None); 2];
        self.foot_v = [0.0; 2];
        self.air = false;
        self.vy = 0.0;
        self.fly = 0.0;
        self.dip = (0.0, 0.0);
        self.doing = Do::Nothing;
        self.was = at;
        self.shown = None;
        self.before = None;
        self.raw = None;
        self.stay = [None; 2];
        self.strayed = [Vec3::ZERO; 2];
        (self.ledge, self.wrist) = ((y, 0.0), [None; 2]);
        (self.low, self.turn, self.keys, self.soft, self.given) = (false, 0.0, Vec2::ZERO, None, false);
    }
    // One at a time has the legs. Here it is what they do; otherwise it is the recorded walking and standing
    pub fn owns(&self) -> bool {
        match &self.doing {
            Do::Reach(r) => !r.live,
            Do::Door(o) => o.off <= 0.0 && o.t < if o.side > 0.0 { PUSH } else { 0.92 },
            Do::Climb(c) => c.run == 0.0 && c.t < c.long,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------- what is asked
// E: use what is near: take it, drag it, hold on to it, open it. In the room with nothing near: put down what is held
pub fn use_it(s: &mut Scene, what: Option<&str>) {
    if s.bags.digging() || s.bags.moving() {
        return;
    }
    let mut a = std::mem::take(&mut s.act);
    if !a.busy() && !a.air {
        a.low = false;
        let named = what.and_then(|n| if n == "door" { Some(Thing::Door) } else { s.stage.items.iter().position(|i| i.kind.name == n).map(Thing::Item) });
        let mine = match named { Some(Thing::Item(i)) => a.hands.slot(i), None if !s.stage.world_mode && a.near.is_none() => a.hands.held.iter().position(|h| h.is_some()), _ => None };
        if a.hands.grab.is_some() {
            a.ungrab(&mut s.stage, "");
        } else if let Some(k) = mine {
            a.lay_down(s, k);
        } else if let Some(t) = named.or(a.near) {
            a.take(s, t, None);
        } else {
            a.said = "nothing within reach".into();
        }
    }
    s.act = a;
}
// On their feet, with nothing else to do: only then a key starts something
pub(super) fn free_to_act(a: &Act, s: &Scene) -> bool {
    !a.busy() && !a.air && !s.bags.digging() && !s.bags.handling() && !s.bags.waiting() && s.mover.as_ref().is_some_and(|m| !m.down()) && s.on_their_feet()
}
// They lie where they collapsed: whatever is pressed first, they get up. Was that so?
fn called_up(s: &mut Scene) -> bool {
    if s.hunger.dead() && s.mover.as_ref().is_some_and(|m| m.down()) {
        return true; // (nobody calls the dead)
    }
    match &mut s.mover {
        Some(m) if m.down() => {
            m.get_up();
            true
        }
        _ => false,
    }
}
fn local(v: Vec2, way: f32) -> Vec2 {
    let (s, c) = (-way).sin_cos();
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}
// how fast they leave the floor in a hop of this length, and no higher than that
fn hop_up(b: &Bank, cid: usize) -> f32 {
    let (off, land, _) = b.jump_frames(cid);
    (9.81 * 0.5 * 1.1 * (land - off) / 30.0).clamp(1.3, 2.1)
}
// Which jump, and from which moment of it: on the move the one that suits the feet as they are
fn make_jump(a: &mut Act, s: &Scene, m: &Mover, b: &Bank, small: bool) -> Jump {
    let (v, way, me) = (m.speed(), m.facing(), m.place());
    let to = local(if a.keys.length() > 0.1 { a.keys } else if v > 0.5 { m.velocity() } else { Vec2::ZERO }, way);
    // longer in the air than a recorded jump can be drawn out to: then up, falling and landing are shown one after the other
    let long = |cid: usize, up: f32, v: Vec2| { let (off, land, _) = b.jump_frames(cid); !small && Lands::of(&s.stage, me, a.high, up, v, false).t > (land - off) / 30.0 + 0.45 };
    if v < 0.75 {
        let cid = b.mob().stand_jump(small, to);
        let (off, ..) = b.jump_frames(cid);
        if long(cid, 3.05, m.velocity() + a.keys.clamp_length_max(1.0)) {
            return Jump::new(JumpKind::Stand, false, b.mob().parts(0.0, 0, Vec2::ZERO), 0.0, m.velocity(), 3.05, a.high, b);
        }
        return Jump::new(JumpKind::Stand, small, JumpPlan::Whole { cid }, b.ready(cid, off), m.velocity(), if small { 2.0 } else { 3.05 }, a.high, b);
    }
    // who runs downhill goes down already: that much they push off less, and do not sail over half the slope
    let d = m.velocity() / v;
    let down = if s.stage.world_mode { (crate::world::terrain_h(me.x - d.x * 0.4, me.y - d.y * 0.4) - crate::world::terrain_h(me.x + d.x * 0.4, me.y + d.y * 0.4)) / 0.8 } else { 0.0 };
    let up = (2.75 + 0.12 * v.min(5.0) - 0.6 * down.max(0.0) * v).max(1.7);
    let (cid, frame) = leap(m, b, 0.40);
    if long(cid, up, m.velocity()) {
        return Jump::new(JumpKind::Stride, false, b.mob().parts(v, m.plant_foot(b), local(m.velocity(), way)), 0.0, m.velocity(), up, a.high, b);
    }
    let mut j = Jump::new(JumpKind::Stride, small, JumpPlan::Whole { cid }, frame, m.velocity(), if small { hop_up(b, cid) } else { up }, a.high, b);
    j.side = local(m.velocity(), way).y < 0.7 * v;
    j
}
// on the move: the recording and its moment that go on best from this one, with the feet off the floor in `most` seconds at the latest
fn leap(m: &Mover, b: &Bank, most: f32) -> (usize, f32) {
    let (l_arr, l_n) = b.mob().leaps(m.speed() / m.scale(), local(m.velocity(), m.facing()));
    let l: Vec<(usize, f32, f32)> = l_arr[..l_n].iter().copied().map(|c| { let off = b.jump_frames(c).0; (c, off - most * 30.0, off - 2.0) }).collect();
    let (cid, f, _) = m.enter(b, &l, |c, f| 1.5 * (b.jump_frames(c).0 - f) / 30.0);
    (cid, (f - b.clip_span(cid).0) as f32)
}
// Sticks and stones on their way. Low ones they step over (the feet see to that), what they can clear they hop over, big logs they leave alone.
// The hop begins when the top of it will be over the middle of the thing, in a moment of their steps that the recording goes on from
const STEPS_OVER: f32 = 0.11;
fn flight(s: &Scene, me: Vec2, d: Vec2, way: f32, speed: f32, high: f32, asked: bool) -> Option<(Hurdle, &'static str, Option<Flight>)> {
    const G: f32 = 9.81;
    let h = s.stage.across(me, d, (0.8 + speed).max(1.2), false)?;
    let half = (h.far - h.near) * 0.5;
    let mid = me + d * (h.near + half);
    let floor = |p: Vec2| crate::world::terrain_h(p.x, p.y);
    let slope = (floor(mid) - high).max(0.0);
    if h.high < STEPS_OVER + if speed < 2.1 { 0.05 } else { 0.0 } {
        return Some((h, "step over", None));
    }
    let free = |on: Vec2| s.stage.out(on, s.stage.ground(on, high, 0.3), R).length() <= 0.02 && s.stage.top(on, f32::MAX) - floor(on) <= 0.2;
    let over = |rise: f32, fly: f32, hop: bool| {
        let up = (2.0 * G * rise).sqrt();
        // the top of it is over the middle of the thing
        let t = (h.near + half - fly * up / G) / (speed + fly) * 2.0;
        free(mid + d * fly * up / G).then(|| Flight { over: Some(Over { mid, way: d, half, top: h.top, fly }), onto: None, way: d, up, fly, t, hop })
    };
    // ---- a hop. Slowly they fold their legs over it, fast the whole body goes over; out of a walk they push off a little faster
    let (fast, fly) = (upto(speed, 1.4, 3.0), speed.max(1.9));
    let rise = (0.09 + h.high * (0.60 + 0.25 * fast) + (h.high - 0.38).max(0.0) * 1.2 * (1.0 - fast) + 3.0 * ((half + 0.14) / fly).powi(2)).max(0.16) + slope;
    if speed > 0.5 && h.high <= 0.42 + 0.08 * fast && rise <= 0.60 + 0.06 * fast + slope {
        return Some(match over(rise, fly, true) { Some(f) => (h, "hop", Some(f)), None => (h, "no room behind it", None) });
    }
    // ---- a leap with the legs drawn up. Who is near already goes slower and steeper
    let leap = || {
        let (still, to) = (speed < 0.5, h.near + half);
        let (mut fly, mut rise) = (speed.max(2.4), 0.0);
        for _ in 0..12 {
            // over its edges with the legs drawn up, and off the ground before they come to it
            let high = |wide: f32| 0.5 * G * ((half + wide) / fly).powi(2);
            rise = (h.high - 0.24 + high(0.16)).max(high(0.30)).max(0.25) + slope;
            let there = to / (2.0 * rise / G).sqrt();
            fly = if still { there.clamp(1.2, 3.4) } else { fly.min(there).max(0.5) };
        }
        let ok = if still { (to - fly * (2.0 * rise / G).sqrt()).abs() < 0.12 } else { fly > (0.5 * speed).max(1.5) };
        if rise < 0.80 && ok { over(rise, fly, false) } else { None }
    };
    // ---- up onto it
    let onto = |by_itself: bool| {
        let (at, top, rock) = s.stage.landing(me, d, &h)?;
        let go = top - high;
        if !(0.30..if by_itself { 0.95 } else { 1.12 }).contains(&go) || by_itself && (!rock || d.dot(dir(way)) < -0.3) {
            return None;
        }
        let up = (2.0 * G * (go + 0.10)).sqrt();
        let when = |y: f32, s: f32| (up + s * (up * up - 2.0 * G * y).max(0.0).sqrt()) / G;
        let (far, down) = (at.distance(me), when(go, 1.0));
        let fly = speed.clamp(1.9, 4.6).min(far / down);
        // and the feet are up there when they come to its edge
        let ok = fly > (0.5 * speed).max(0.7) && h.near - 0.10 > fly * when((go - 0.25).max(0.0), -1.0);
        ok.then(|| Flight { over: None, onto: Some((at, top)), way: d, up, fly, t: (far - fly * down) / (speed + fly) * 2.0, hop: false })
    };
    if asked {
        return Some(match leap() {
            Some(f) => (h, "leaps over it", Some(f)),
            None => match onto(false) { Some(f) => (h, "jumps up on it", Some(f)), None => (h, "too big to jump", None) },
        });
    }
    // what they can clear they clear without being asked, backwards only what is low
    let back = d.dot(dir(way)) < -0.3;
    if let Some(f) = if back && h.high > 0.65 { None } else { leap() } {
        return Some((h, "leaps over it", Some(f)));
    }
    if let Some(f) = onto(true) {
        return Some((h, "jumps up on it", Some(f)));
    }
    Some((h, if h.high < 0.48 { "step up on it" } else if onto(false).is_some() { "Space jumps up on it" } else { "too big" }, None))
}
// On their way, whichever way they face: what lies there is stepped over, hopped over, jumped up on
fn hop_over(s: &mut Scene, w: &Want) -> bool {
    s.act.ahead = None;
    let (Some(m), Some(b)) = (&s.mover, &s.bank) else { return false };
    let (v, me, high) = (m.velocity(), m.place(), s.act.high);
    let speed = v.length();
    if !s.stage.world_mode || speed < 0.7 || w.go.length() < 0.3 || s.act.low || !free_to_act(&s.act, s) {
        return false;
    }
    let d = v / speed;
    if d.dot(w.go.normalize()) < 0.85 || wrap(m.wants_to_face() - m.facing()).abs() > 0.45 {
        return false; // turning
    }
    let Some((h, what, f)) = flight(s, me, d, m.facing(), speed, high, s.act.leap > 0.0) else { return false };
    s.act.ahead = Some((h, what));
    let Some(f) = f.filter(|f| f.t >= -0.10 && h.near >= 0.2) else { return false };
    let left = (f.t * 30.0).max(1.0);
    let to = local(d, m.facing());
    let (l_arr, l_n) = b.mob().leaps(speed / m.scale(), to);
    let l: Vec<(usize, f32, f32)> = l_arr[..l_n].iter().copied().map(|c| (c, b.jump_frames(c).0)).filter(|(_, off)| left <= off + 0.5).map(|(c, off)| (c, off - left - 1.0, off - left + 1.0)).collect();
    if l.is_empty() {
        return true;
    }
    let (cid, at, unlike) = m.enter(b, &l, |_, _| 0.0);
    if unlike > ALIKE && f.t > 0.09 {
        return true; // another moment of this step suits better, there is time
    }
    let j = Jump::new(JumpKind::Stride, f.hop, JumpPlan::Whole { cid }, (at as f32 - b.clip_span(cid).0 as f32).max(0.0), v, f.up, high, b).at(f, to);
    let mut a = std::mem::take(&mut s.act);
    a.log.push(format!("{what}: {:.2} m high, {:.2} m deep", h.high, h.far - h.near));
    a.leap = 0.0;
    a.begin(j, s);
    s.act = a;
    true
}
// Space before something big. Standing they jump at once, moving as soon as they are near enough. What they will do, if anything
fn spring(a: &mut Act, s: &mut Scene) -> Option<String> {
    let (m, b) = (s.mover.as_ref()?, s.bank.as_ref()?);
    if !s.stage.world_mode || a.hands.both() {
        return None;
    }
    let (v, way) = (m.velocity(), m.facing());
    let speed = v.length();
    let d = if speed > 0.7 { v / speed } else if a.keys.length() > 0.3 { a.keys.normalize() } else { dir(way) };
    let (h, what, f) = flight(s, m.place(), d, way, if speed > 0.7 { speed } else { 0.0 }, a.high, true)?;
    let f = f?;
    if speed > 0.7 {
        if f.t > 0.9 {
            return None; // that is far yet
        }
        a.leap = f.t.max(0.0) + 0.4;
    } else {
        if h.near > 1.1 {
            return None;
        }
        let to = local(d, way);
        // the one straight up: the one forward makes a long step first, into the thing
        let cid = b.mob().stand_jump(false, Vec2::ZERO);
        let j = Jump::new(JumpKind::Stand, false, JumpPlan::Whole { cid }, b.ready(cid, b.jump_frames(cid).0), v, f.up, a.high, b).at(f, to);
        a.begin(j, s);
    }
    Some(format!("{what}, {:.2} m", h.high))
}
fn jump(a: &mut Act, s: &mut Scene, small: bool) {
    let (Some(m), Some(b)) = (&s.mover, &s.bank) else { return };
    let mut j = make_jump(a, s, m, b, small);
    let v = j.came.length();
    if s.stage.world_mode && j.kind == JumpKind::Stride {
        let (d, t_up) = (j.came / v, j.up / 9.81);
        let off = v * ((j.marks[0] - j.frame).max(0.0) / 30.0 + t_up); // where the top of it is
        j.over = s.stage.across(m.place(), d, off + 0.4, true).filter(|h| h.high < 0.5 && ((h.near + h.far) * 0.5 - off).abs() < v * t_up * 0.5).map(|h| {
            let half = (h.far - h.near) * 0.5;
            Over { mid: m.place() + d * (h.near + half), way: d, half, top: h.top, fly: v }
        });
    }
    a.begin(j, s);
}
// Space: up the thing in front or over it, or a jump; crouching they stand up
// These tell what came of the key
pub fn climb_it(s: &mut Scene) -> String {
    if called_up(s) {
        return "gets up".into();
    }
    let mut a = std::mem::take(&mut s.act);
    a.ungrab(&mut s.stage, "");
    let did = if !free_to_act(&a, s) {
        not_now(&a, s)
    } else if a.low {
        a.low = false;
        "stands up".into()
    } else if hands::load(s).gait == 0 {
        // (the load keeps them from jumping, not from getting up)
        a.said = "too much to carry for a jump".into();
        a.said.clone()
    } else {
        a.said.clear();
        if let Some(did) = spring(&mut a, s) {
            s.act = a;
            return did;
        }
        match a.plan(s) {
            Some(c) => {
                let did = format!("{}, {:.2} m", c.name, c.top - c.low);
                a.start(s, c);
                did
            }
            None => {
                jump(&mut a, s, false);
                if a.said.is_empty() { a.name().into() } else { format!("{}, {}", a.name(), a.said) }
            }
        }
    };
    s.act = a;
    did
}
pub fn hop_it(s: &mut Scene) -> String {
    if called_up(s) {
        return "gets up".into();
    }
    let mut a = std::mem::take(&mut s.act);
    a.ungrab(&mut s.stage, "");
    let did = if !free_to_act(&a, s) {
        not_now(&a, s)
    } else if a.low {
        a.low = false;
        "stands up".into()
    } else if hands::load(s).gait == 0 {
        // (the load keeps them from jumping, not from getting up)
        a.said = "too much to carry for a jump".into();
        a.said.clone()
    } else {
        jump(&mut a, s, true);
        a.name().into()
    };
    s.act = a;
    did
}
// why a key does nothing
fn not_now(a: &Act, s: &Scene) -> String {
    let what = if !s.on_their_feet() { s.world_ragdoll_state() } else if a.busy() || a.air { a.name() } else { "busy" };
    format!("nothing, still in: {what}")
}
pub fn jump_it(s: &mut Scene) {
    let mut a = std::mem::take(&mut s.act);
    if free_to_act(&a, s) {
        jump(&mut a, s, false);
    }
    s.act = a;
}
// C: down, and up again; in the air nothing
pub fn crouch_it(s: &mut Scene) -> String {
    if called_up(s) {
        return "gets up".into();
    }
    let mut a = std::mem::take(&mut s.act);
    let mut did = not_now(&a, s);
    if free_to_act(&a, s) {
        a.low = !a.low;
        did = if a.low { "crouches" } else { "stands up" }.into();
        a.deeds.push(Deed::Rustle);
    }
    s.act = a;
    did
}
// J: one of the small scenes, for somebody who just stands there. Why not, if not
pub fn emote_it(s: &mut Scene, i: usize) -> Result<(), &'static str> {
    if !free_to_act(&s.act, s) {
        return Err("not now");
    }
    if s.act.low {
        return Err("stand up first (C)");
    }
    let (Some(b), Some(m)) = (&s.bank, &mut s.mover) else { return Err("no recordings") };
    if !m.quiet() || s.act.keys.length() > 0.05 {
        return Err("stand still first");
    }
    m.play_emote(b, i);
    if let Some(at) = work_of(i) {
        s.act.deeds.push(Deed::Work(at));
    }
    Ok(())
}
// K: they collapse; lying there, they get up. Was it a collapse?
pub fn collapse_it(s: &mut Scene, way: usize) -> Result<bool, &'static str> {
    if called_up(s) {
        return Ok(false);
    }
    if !free_to_act(&s.act, s) {
        return Err("not now");
    }
    s.act.low = false;
    let (Some(b), Some(m)) = (&s.bank, &mut s.mover) else { return Err("no recordings") };
    m.play_death(b, way);
    Ok(true)
}
pub fn where_is(stage: &Stage, t: Thing, from: Vec2) -> Vec3 {
    match t {
        Thing::Item(i) => hands::grip_of(&stage.items[i]),
        Thing::Grown(slot) => stage.debris.iter().find(|d| d.slot == slot).map_or(v3(from, 0.0), |d| d.pos),
        Thing::Fixed(p) => p,
        Thing::Door => stage.door.grip(if (from - stage.door.hinge).dot(stage.door.face()) > 0.0 { 1.0 } else { -1.0 }).0,
    }
}
impl Act {
    // a runner starts when they are near enough for it
    fn start(&mut self, s: &Scene, c: Climb) {
        let Some(m) = &s.mover else { return };
        let (v, gap) = (m.speed(), (v2(c.edge) - m.place()).dot(dir(c.way)));
        // as high as the hips, at a run, and room to run on: one hand on it and up, as recorded
        let on = v2(c.edge) + dir(c.way) * 1.15;
        if c.name == "mantle" && v > 2.4 && (0.78..1.36).contains(&(c.top - self.high)) && moves::able(&s.bank) && gap > 0.42 && (s.stage.top(on, c.top + 0.05) - c.top).abs() < 0.01 {
            self.doing = if gap > moves::near_enough(m.scale(), v) {
                Do::Near(dir(c.way), 1.2)
            } else {
                self.log.push(format!("runs up {:.2} m, from {:.2} m at {:.1} m/s", c.top - self.high, gap, v));
                self.deeds.push(Deed::Climb);
                Do::Move(Box::new(Move::up(m.place(), c.way, v, self.high, c.edge)))
            };
            return;
        }
        // a step or a ledge about as high as the recorded one, and room on it: as recorded
        let ledge = match c.name { "step up" => Some(&moves::STEP), "mantle" => Some(&moves::MANTLE), _ => None };
        if let (Some(l), Some(b)) = (ledge, &s.bank) {
            let k = m.scale();
            let both = self.hands.empty() || l.hands.1 == 0.0;
            if (c.top - self.high - l.high * k).abs() < 0.28 && both {
                if gap > Move::ledge_far(l, b, k) {
                    self.doing = Do::Near(dir(c.way), 1.6);
                    return;
                }
                let flat = |mv: &Move| [0.3, 0.6, 1.0].iter().all(|u| (s.stage.top(v2(c.edge) + dir(c.way) * mv.room(k) * *u, c.top + 0.05) - c.top).abs() < 0.01);
                if let Some(mv) = Move::ledge(l, b, k, m.place(), c.way, v, self.high, c.edge).filter(flat) {
                    self.log.push(format!("{} onto {:.2} m as recorded, from {:.2} m at {:.1} m/s", l.name, c.top - self.high, gap, v));
                    self.deeds.push(Deed::Climb);
                    self.doing = Do::Move(Box::new(mv));
                    return;
                }
            }
        }
        if v > 1.0 && gap > 0.48 + 0.21 * v {
            self.doing = Do::Near(dir(c.way), 1.2);
        } else {
            self.log.push(format!("{} over {:.2} m, {:.2} s, from {:.2} m at {:.1} m/s", c.name, c.top - self.high, c.long, gap, v));
            self.deeds.push(Deed::Climb);
            self.doing = Do::Climb(Box::new(c));
        }
    }
    // is the straight way from a to b free?
    fn free(stage: &Stage, a: Vec2, b: Vec2, mut y: f32) -> bool {
        let n = (a.distance(b) / 0.10).ceil() as usize + 1;
        (0..=n).all(|i| {
            let p = a.lerp(b, i as f32 / n as f32);
            let g = stage.ground(p, y, 0.30);
            let ok = i == 0 || stage.out(p, g, R - 0.02).length() < 0.02;
            y = g;
            ok
        })
    }
    // where to stand for something at p
    fn stand(stage: &Stage, me: Vec2, y: f32, p: Vec3, near: f32) -> Option<Vec2> {
        let mut best = (f32::MAX, None);
        for r in [near, near + 0.07, near - 0.06, near + 0.15, near + 0.24] {
            for k in 0..32 {
                let q = v2(p) + dir(k as f32 * std::f32::consts::TAU / 32.0) * r;
                let c = me.distance(q) + (r - near).abs() * 2.5;
                if c < best.0 && Act::free(stage, me, q, y) {
                    best = (c, Some(q));
                }
            }
        }
        best.1
    }
    fn go_to(&mut self, s: &Scene, t: Thing, put: Option<At>, with: Vec<usize>, drag: bool) {
        let Some(m) = &s.mover else { return };
        let me = m.place();
        let p = put.map_or(where_is(&s.stage, t, me), |a| a.p);
        let d = &s.stage.door;
        let to = match t {
            Thing::Door => {
                if d.angle.abs() > 0.35 {
                    self.said = "it is open".into();
                    return;
                }
                let side = (me - d.hinge).dot(d.face()).signum();
                // pushing, in front of it; pulling, beside the way it swings
                let (x, z) = if side > 0.0 { (SPINDLE.0 - 0.24, 0.50) } else { (LEAF.0 + 0.02, 0.47) };
                let q = d.hinge + d.along * x + d.face() * side * z;
                if Act::free(&s.stage, me, q, self.high) { Some((q, if side > 0.0 { yaw_of(v3(d.away, 0.0)) } else { yaw_of(v3(-d.away, 0.0)) })) } else { None }
            }
            // a tree: near enough for a hand
            Thing::Fixed(p) => {
                let n = (me - v2(p)).normalize_or(-dir(m.facing()));
                let q = if me.distance(v2(p)) < 0.50 { me } else { v2(p) + n * 0.46 };
                let face = if me.distance(v2(p)) < 0.15 { m.facing() } else { yaw_of(v3(-n, 0.0)) };
                (q == me || Act::free(&s.stage, me, q, self.high)).then_some((q, face))
            }
            Thing::Grown(_) => None,
            Thing::Item(i) => {
                let two = with.len() == 2;
                let q = if let (None, false) = (put, drag) { self.beside(s, i, me, two) } else { None };
                let q = q.or_else(|| {
                    if two && put.is_none() && !drag {
                        return None;
                    }
                    if drag {
                        // before the edge of it that is nearest to them
                        let d = (v2(s.stage.items[i].at) - me).normalize_or(dir(m.facing()));
                        let e = hands::Edge::near(&s.stage.items[i], me, d)?;
                        let q = e - d * 0.40;
                        return (me.distance(q) < 0.1 || Act::free(&s.stage, me, q, self.high)).then_some(q);
                    }
                    // a low board in front leaves no room for the knees: farther off
                    let under = if s.stage.world_mode { 0.0 } else { s.stage.top(v2(p), p.y) - self.high };
                    let arms = if put.is_some() { self.hands.slot(i).and_then(|k| self.hands.held[k].as_ref()).filter(|h| h.how == Hold::Arms).map(|h| h.deep(&s.stage.items[i])) } else { None };
                    Act::stand(&s.stage, me, self.high, p, arms.unwrap_or(if p.y - self.high < 0.70 { 0.54 } else { 0.44 }) + 0.17 * upto(under, 0.15, 0.30) * (1.0 - upto(under, 0.62, 0.72)))
                });
                q.map(|q| (q, yaw_of(p - v3(q, p.y))))
            }
        };
        // in the forest nobody walks up to the centimetre: who could reach it from where they are stays there
        let to = to.map(|(q, face)| if s.stage.world_mode && me.distance(q) < 0.16 { (me, yaw_of(v3(v2(p) - me, 0.0))) } else { (q, face) });
        match to {
            Some((to, face)) => self.doing = Do::Walk { to, face, left: 1.5 + me.distance(to) / 0.7, then: t, put, with, drag },
            None => self.said = "cannot get to it from here".into(),
        }
    }
}

// ---------------------------------------------------------------- how a hand takes something
impl Act {
    // the lever as something to hold: its turn is that of the door, and half of its own
    fn lever(d: &super::stage::Door, side: f32) -> At {
        let (p, _) = d.grip(side);
        let n = v3(d.face(), 0.0);
        At::new(p, Quat::from_axis_angle(n, d.lever * 0.5) * Quat::from_rotation_y(yaw_of(-n * side)))
    }
    fn open(&self, s: &Scene, l: &Limbs) -> Open {
        let d = &s.stage.door;
        let side = (v2(l.hips()) - d.hinge).dot(d.face()).signum();
        let (p, along) = d.grip(side);
        let into = v3(-d.face() * side, 0.0);
        let k = if v2(p - l.hips()).dot(left(dir(l.way))) > 0.0 { 0 } else { 1 };
        let k = if self.hands.open()[k] { k } else { 1 - k };
        // over the top of it, fingers behind
        let q = l.hand(k, into * 0.90 - Vec3::Y * 0.30, -Vec3::Y * 0.95 - into * 0.30);
        let w = At::new(p - q * l.in_hand(k, 1.0, 0.0105 + 0.012), q);
        let (a, b) = (p - along * LEVER.0 * 0.62, p + along * LEVER.0 * 0.38);
        let bar = |x: Vec3| {
            let t = ((x - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            (x - a - (b - a) * t).length() - 0.0105
        };
        let shape = l.close(k, w.p, w.q, &|x| bar(x).min((x - v3(d.hinge, 0.0)).dot(v3(d.face(), 0.0)) * side - 0.022));
        let bend = l.reach(&[(k, w.p)], [0, 1].map(|k| l.joint("foot", k)), &self.size, None);
        Open { t: 0.0, side, s: k, hand: Act::lever(d, side).back().of(&w), shape, bend, flat: false, off: 0.0, last: w, me: (Vec2::ZERO, l.way) }
    }
}

// ---------------------------------------------------------------- climbing
impl Act {
    fn plan(&mut self, s: &Scene) -> Option<Climb> {
        let m = s.mover.as_ref()?;
        let me = m.place();
        let speed = m.speed();
        let go = s.steer.map_or(Vec2::ZERO, |w| w.go);
        let d = if go.length() > 0.2 { go.normalize() } else { dir(m.facing()) };
        let far = 1.0 + speed * 0.42;
        // in the room a block, in the forest a log or a rock: a place on its edge, the way in, how deep it is, its top
        let (e, into, thick, top) = if s.stage.world_mode {
            s.stage.obstacle(me, d, self.high, far + 0.3)?
        } else {
            let (i, e, n) = s.stage.ahead(me, d, self.high, far)?;
            let b = s.stage.blocks[i];
            if (b.hi - b.lo).min_element() < 0.10 {
                return None;
            }
            // hands need an edge on both sides
            let mid = Vec2::new((b.lo.x + b.hi.x) * 0.5, (b.lo.z + b.hi.z) * 0.5);
            let half = Vec2::new(b.hi.x - b.lo.x, b.hi.z - b.lo.z) * 0.5;
            let lf = left(-n);
            let x = (e - mid).dot(lf);
            let most = (half.dot(lf.abs()) - 0.32).max(0.0);
            (e + lf * (x.clamp(-most, most) - x), -n, half.dot(n.abs()) * 2.0, b.hi.y)
        };
        if self.hands.both() || self.hands.drags().is_some() {
            self.said = "not with both hands full".into();
            return None;
        }
        let z = self.size;
        let mut h = top - self.high;
        let room_in = if s.stage.world_mode { 0.45 } else { 0.30 }; // how far from the edge they stand in the end; a rock is round
        if h < 0.40 {
            return None; // a stair, not a ledge
        }
        let lf = left(into);
        let wild = s.stage.world_mode;
        if wild {
            h = s.stage.top(e + into * room_in, f32::MAX) - self.high;
        }
        let room = |p: Vec2, y: f32| if wild { s.stage.out(p, y, R - 0.04).length() < 0.05 } else { !s.stage.blocks.iter().any(|b| p.x > b.lo.x - 0.1 && p.x < b.hi.x + 0.1 && p.y > b.lo.z - 0.1 && p.y < b.hi.z + 0.1 && b.lo.y < y + 1.3 && b.hi.y > y + 0.05) };
        let d0 = (e - me).dot(into);
        let way = yaw_of(v3(into, 0.0));
        let w = |side: f32, up: f32, inn: f32| v3(e + lf * side + into * inn, self.high + up);
        let l = self.shown.as_ref()?;
        let id = |n: &str| s.d.bone(n);
        let now = |n: &str| At::new(l.t[id(n)], l.r[id(n)]);
        let hips = (l.t[id("upperleg01.L")] + l.t[id("upperleg01.R")]) * 0.5;
        let h0 = hips.y - self.high;
        // 8: in the air, running: it goes on as recorded until it has somewhere to go
        let start = |n: &str, off: f32| { let at = now(n); Touch { on: 0.0, off, at, home: false, kind: if speed > 1.0 && n.starts_with("foot") && at.p.y > self.high + z.ankle + 0.035 { 8 } else { 0 } } };
        let home = |on: f32| Touch { on, off: 99.0, at: At::default(), home: true, kind: 0 };
        let t = Limbs::new(&s.rig, &s.d, &s.rest, twin(l), way);
        let face = Quat::from_rotation_y(way);
        let flat = |k: usize, side: f32, inn: f32, on: f32, off: f32| {
            let out = [1.0f32, -1.0][k];
            let q = t.hand(k, v3((into * 0.94 + lf * out * 0.28).normalize(), -0.06), -Vec3::Y);
            Touch { on, off, at: At::new(w(side * out, h + 0.016, inn) - q * t.in_hand(k, 0.55, 0.0), q), home: false, kind: 1 }
        };
        let hook = |k: usize, side: f32, on: f32, off: f32| {
            let out = [1.0f32, -1.0][k];
            let q = t.hand(k, v3(into * 0.12, 0.99), v3(into, -0.12));
            Touch { on, off, at: At::new(w(side * out, h + 0.012, -0.020) - q * t.in_hand(k, 1.04, 0.0), q), home: false, kind: 2 }
        };
        // a foot on top, a foot against the wall, a foot in the air
        let sole = |side: f32, inn: f32, on: f32, off: f32| Touch { on, off, at: At::new(w(side, h + z.ankle, inn), face), home: false, kind: 0 };
        let wall = |side: f32, up: f32, on: f32, off: f32| {
            let q = face * Quat::from_rotation_x(-0.95);
            Touch { on, off, at: At::new(w(side, up, -0.02) - q * Vec3::new(0.0, -z.ankle, z.ball), q), home: false, kind: 0 }
        };
        let air = |side: f32, up: f32, inn: f32, on: f32, off: f32, pitch: f32| Touch { on, off, at: At::new(w(side, up, inn), face * Quat::from_rotation_x(pitch)), home: false, kind: 0 };
        // the leg that goes up first: the one that is farther back; of a runner the one that is in the air already
        let apart = l.t[id("foot.L")] - l.t[id("foot.R")];
        let lead = if speed > 1.0 { (apart.y < 0.0) as usize } else { (apart.dot(v3(into, 0.0)) > 0.0) as usize };
        let sg = [1.0f32, -1.0][lead];
        let top = self.high + h;
        let mut c = Climb { name: "", t: 0.0, long: 0.0, fade: 0.30, way, edge: w(0.0, h, 0.0), end: e + into * room_in, top, low: self.high, run: 0.0, hips: vec![(0.0, hips, [0.0, 0.0, 0.0])], v0: v3(m.velocity(), 0.0), v1: Vec3::ZERO, limbs: Default::default() };
        let (a, tk) = (z.arm, z.trunk);
        let feet = ["foot.L", "foot.R"];
        let hands = ["wrist.L", "wrist.R"];
        // how long it takes to come near enough, and the two steps until then
        let come = |d: f32| ((d0 - d).max(0.0) / speed.max(1.5)).min(0.6);
        let steps = |k: usize, t0: f32, off: f32| {
            let floor = |inn: f32, on: f32| Touch { on, off, at: At::new(w([0.10, -0.10][k], z.ankle, inn), face), home: false, kind: 0 };
            if t0 < 0.06 { vec![start(feet[k], off)] } else if k == lead { vec![start(feet[k], 0.0), floor(-0.40, t0 * 0.55 + 0.10)] } else { vec![start(feet[k], t0 * 0.55 + 0.06), floor(-0.34, t0 + 0.20)] }
        };
        let then = |mut a: Vec<Touch>, b: Vec<Touch>| { a.extend(b); a };
        if thick < 0.45 || !room(e + into * 0.3, top) {
            self.said = "no room up there".into();
            return None;
        }
        if h <= 0.75 {
            let on = speed > 0.9;
            let t0 = come(0.40);
            let k = if on { 0.85 } else { 1.0 };
            let inn = if on { 0.62 } else { room_in };
            let a = (d0 - 0.31).max(0.02) / speed.max(1.5);
            let t = if on { [a, a + 0.15, a + 0.29, a + 0.47] } else { [0.34, 0.60, 0.86, 1.05].map(|t| t0 + t * k) };
            let t0 = if on { (t[0] - 0.28).max(0.0) } else { t0 };
            c.hips.push((t[0], w(0.0, if on { h0 + 0.05 } else { h0 * 0.96 }, -0.31), [if on { 0.12 } else { 0.22 }, 0.16, 0.0]));
            c.hips.push((t[1], w(0.0, h * 0.55 + h0 * 0.93, -0.02), [0.42, 0.22, 0.0]));
            c.hips.push((t[2], w(0.0, h + h0 * 0.96, 0.22), [0.14, 0.10, 0.0]));
            c.hips.push((t[3], w(0.0, h + h0, inn), [0.0, 0.0, 0.0]));
            (c.name, c.long, c.end) = ("step up", t[3], e + into * inn);
            c.limbs[2 + lead] = vec![start(feet[lead], 0.0), if on { sole(sg * 0.09, 0.17, (t[0] + 0.06).max(0.24), 99.0) } else { home(t0 + 0.38 * k) }];
            c.limbs[3 - lead] = then(if on { vec![start(feet[1 - lead], t[1])] } else { steps(1 - lead, t0, t0 + 0.46 * k) }, vec![if on { sole(-sg * 0.08, 0.66, c.long, 99.0) } else { home(t0 + 0.92 * k) }]);
            if on {
                (c.run, c.v1, c.fade) = (speed.min(2.4), v3(into * speed.min(2.4), 0.0), 0.2);
            }
            return Some(c.fit(&z));
        }
        if h > z.hip + tk + a + 0.50 {
            self.said = "too high".into();
            return None;
        }
        // up on straight arms: the shoulders stand over the hands; then a leg over, and up
        let prop = |t: f32| (t, w(0.0, (h + a * 0.90 - tk * 0.86).max(h + 0.10), -0.19), [0.38, 0.28, sg * -0.10]);
        // t: when the first foot is up there
        let over = |t: f32| [(t, w(sg * -0.05, h + 0.24, -0.07), [0.72, 0.48, sg * -0.12]), (t + 0.22, w(sg * -0.03, h + 0.46, 0.07), [0.70, 0.40, sg * -0.06]), (t + 0.50, w(0.0, h + h0 * 0.84, 0.21), [0.38, 0.24, 0.0]), (t + 0.82, w(0.0, h + h0, room_in), [0.0, 0.0, 0.0])];
        if h <= 1.35 {
            let t0 = come(0.42);
            c.hips.push((t0 + 0.24, w(0.0, h0 - 0.15, -0.36), [0.42, 0.20, 0.0]));
            c.hips.push(prop(t0 + 0.54));
            c.hips.extend(over(t0 + 0.84));
            (c.name, c.long) = ("mantle", t0 + 1.66);
            for k in 0..2 {
                c.limbs[k] = vec![start(hands[k], (t0 - 0.12).max(0.0)), flat(k, 0.21, 0.10, t0 + 0.22, t0 + if k == lead { 0.86 } else { 0.98 })];
            }
            c.limbs[2 + lead] = then(steps(lead, t0, t0 + 0.28), vec![home(t0 + 0.80)]);
            c.limbs[3 - lead] = then(steps(1 - lead, t0, t0 + 0.34), vec![air(-sg * 0.12, h - z.leg * 0.80, -0.24, t0 + 0.64, t0 + 0.84, 0.7), home(t0 + 1.28)]);
        } else {
            let t0 = come(0.46);
            let hang = (h - a * 0.93 - tk).max(h0 * 0.80);
            for (t, up, inn, b) in [(0.26, h0 - 0.20, -0.42, [0.40, 0.15, 0.0]), (0.52, hang + 0.04, -0.33, [-0.05, -0.12, 0.0]), (0.74, hang, -0.30, [0.0, 0.0, 0.0]), (1.08, h - 0.62, -0.31, [0.10, 0.05, 0.0]), (1.36, h - 0.24, -0.30, [0.40, 0.30, 0.0])] {
                c.hips.push((t0 + t, w(0.0, up, inn), b));
            }
            c.hips.push(prop(t0 + 1.64));
            c.hips.extend(over(t0 + 1.94));
            (c.name, c.long) = ("climb", t0 + 2.76);
            for k in 0..2 {
                let o = k as f32 * 0.03;
                c.limbs[k] = vec![start(hands[k], t0 + 0.05), hook(k, 0.21, t0 + 0.48 + o, t0 + 1.14 + o * 3.0), flat(k, 0.21, 0.10, t0 + 1.36 + o, t0 + if k == lead { 1.96 } else { 2.08 })];
            }
            c.limbs[2 + lead] = then(steps(lead, t0, t0 + 0.42), vec![wall(sg * 0.11, (hang - 0.44).max(0.14), t0 + 0.76, t0 + 1.40), home(t0 + 1.90)]);
            c.limbs[3 - lead] = then(steps(1 - lead, t0, t0 + 0.44), vec![wall(-sg * 0.10, (h - 1.14).max(0.12), t0 + 1.04, t0 + 1.66), air(-sg * 0.12, h - z.leg * 0.74, -0.24, t0 + 1.86, t0 + 1.94, 0.6), home(t0 + 2.38)]);
        }
        Some(c.fit(&z))
    }
}
impl Climb {
    // hands and feet stay only as long as the body leaves them in reach, and come only once it is near enough
    fn fit(mut self, z: &Size) -> Climb {
        let f = Quat::from_rotation_y(self.way);
        for i in 0..4 {
            let sg = [1.0f32, -1.0][i % 2];
            let from = |t: f32| {
                let (p, l) = self.at(t);
                p + f * if i < 2 { Quat::from_rotation_x(l[0] + l[1] * 0.6) * Vec3::new(sg * z.wide, z.trunk, 0.0) } else { Vec3::new(sg * 0.09, 0.0, 0.0) }
            };
            let most = if i < 2 { z.arm * if self.run > 0.0 { 1.0 } else { 1.10 } } else { z.leg * 0.985 };
            let mut l = self.limbs[i].clone();
            for (k, q) in l.iter_mut().enumerate().skip((i < 2) as usize) {
                let p = if q.home { v3(self.end, self.top + z.ankle) + f * Vec3::X * sg * 0.09 } else { q.at.p };
                let end = q.off.min(self.long);
                let n = ((end - q.on) / 0.02).max(0.0) as usize;
                let near: Vec<bool> = (0..=n).map(|j| from(q.on + j as f32 * 0.02).distance(p) < most).collect();
                let Some(a) = near.iter().position(|x| *x) else { continue };
                let b = near[a..].iter().position(|x| !*x).map_or(n, |x| a + x);
                let on = q.on;
                if k > 0 {
                    q.on = on + a as f32 * 0.02;
                }
                if b < n {
                    q.off = (on + b as f32 * 0.02).max(q.on + 0.02);
                }
            }
            // no faster than a limb moves
            for k in 1..l.len() {
                let least = if i < 2 { 0.16 } else { 0.24 };
                if l[k].on - l[k - 1].off < least {
                    l[k - 1].off = (l[k].on - least).max(l[k - 1].on);
                }
            }
            self.limbs[i] = l;
        }
        self
    }
    // the pelvis at t: a smooth curve through its places
    fn at(&self, t: f32) -> (Vec3, [f32; 3]) {
        let k = &self.hips;
        let t = t.clamp(0.0, self.long);
        let i = (1..k.len() - 1).take_while(|i| k[*i].0 <= t).count();
        let (a, b) = (k[i], k[i + 1]);
        let h = b.0 - a.0;
        let slope = |i: usize| -> (Vec3, Vec3) {
            if i == 0 {
                return (self.v0, Vec3::ZERO);
            }
            if i == k.len() - 1 {
                return (self.v1, Vec3::ZERO);
            }
            let (p, q, r) = (k[i - 1], k[i], k[i + 1]);
            let (h0, h1) = (q.0 - p.0, r.0 - q.0);
            let s = |a: Vec3, b: Vec3, c: Vec3| ((b - a) / h0 * h1 + (c - b) / h1 * h0) / (h0 + h1);
            (s(p.1, q.1, r.1), s(p.2.into(), q.2.into(), r.2.into()))
        };
        let (sa, sb) = (slope(i), slope(i + 1));
        let u = ((t - a.0) / h).clamp(0.0, 1.0);
        let (u2, u3) = (u * u, u * u * u);
        let mix = |p: Vec3, m: Vec3, q: Vec3, n: Vec3| p * (2.0 * u3 - 3.0 * u2 + 1.0) + m * h * (u3 - 2.0 * u2 + u) + q * (3.0 * u2 - 2.0 * u3) + n * h * (u3 - u2);
        (mix(a.1, sa.0, b.1, sb.0), mix(a.2.into(), sa.1, b.2.into(), sb.1).into())
    }
    // a hand or foot at t: where it is, how much this says (the rest is as recorded), how it touches. home: where it stands in the end
    // how firmly a hand holds: comes and goes over a moment
    fn firm(&self, i: usize, t: f32) -> f32 {
        self.limbs[i].iter().filter(|q| q.kind > 0).map(|q| upto(t, q.on - 0.02, q.on + 0.12) * (1.0 - upto(t, q.off - 0.14, q.off))).fold(0.0, f32::max)
    }
    fn limb(&self, i: usize, t: f32, home: &At) -> (At, f32, u8) {
        let l = &self.limbs[i];
        let hand = i < 2;
        if l.is_empty() {
            return (*home, 0.0, 0);
        }
        let at = |q: &Touch| if q.home { *home } else { q.at };
        let k = l.iter().take_while(|q| q.on <= t).count().max(1) - 1;
        let a = &l[k];
        if t <= a.off {
            return (at(a), if (hand && k == 0) || a.kind == 8 { 0.0 } else { 1.0 }, a.kind);
        }
        let Some(b) = l.get(k + 1) else {
            // let go: back to what the body does
            return (at(a), 1.0 - upto(t, a.off, a.off + if hand { 0.30 } else { 0.15 }), 0);
        };
        let w = smooth((t - a.off) / (b.on - a.off).max(0.01));
        let (p, q) = (at(a), at(b));
        if (hand && k == 0) || a.kind == 8 {
            return (q, w, if w > 0.7 { b.kind } else { 0 });
        }
        let mut m = p.mix(&q, w);
        if !hand && q.p.y - p.p.y > 0.25 {
            let u = (t - a.off) / (b.on - a.off).max(0.01);
            let into = v3(dir(self.way), 0.0);
            let (xi, xo) = ((p.p - self.edge).dot(into), (q.p - self.edge).dot(into));
            let xm = xi.max(-0.23).min(-0.17).min(xo);
            let x = xi + (xm - xi) * smooth(u / 0.45) + (xo - xm) * smooth((u - 0.52) / 0.48);
            let tight = upto(self.top + 0.45 - self.at(t).0.y, 0.0, 0.30);
            let out = v3(left(dir(self.way)), 0.0) * [1.0, -1.0][i % 2] * 0.30 * tight * (std::f32::consts::PI * smooth(u)).sin();
            m.p = m.p + into * (x - (m.p - self.edge).dot(into)) + out;
            m.p.y = p.p.y + (q.p.y - p.p.y) * smooth((u - 0.05) / 0.66);
        }
        // around the edge, not through it
        let out = v3(-dir(self.way), 0.0);
        let hop = (std::f32::consts::PI * w).sin();
        let rise = (q.p.y - p.p.y).abs();
        m.p += if hand {
            Vec3::Y * 0.05 * hop + out * 0.04 * hop
        } else if rise > 0.25 {
            Vec3::Y * 0.10 * hop
        } else {
            Vec3::Y * 0.05 * hop
        };
        if !hand {
            m.q *= Quat::from_rotation_x(0.45 * hop * (1.0 - w));
        }
        (m, 1.0, if w > 0.5 { b.kind } else { a.kind })
    }
}

// ---------------------------------------------------------------- one step
// what the legs are told, instead of or besides what the player asks
pub fn wish(s: &mut Scene, mut w: Want) -> Want {
    // kneeling over a bag they go nowhere, but whoever wants to be off finishes sooner
    let digs = s.bags.digging();
    s.bags.hurry(digs && w.go.length() > 0.3);
    if let (true, Some(m)) = (digs, &s.mover) {
        w = Want { go: Vec2::ZERO, face: Some(m.facing()), gait: 0, exact: true };
    }
    // a bag on the ground is fetched or set down: the way there, then standing still. Whoever starts to walk gives it up
    if s.bags.walked_off(w.go.length()) {
        s.bags.drop_orders();
    }
    if let Some((go, face)) = super::bags::moves::legs(s) {
        w = Want { go, face, gait: 0, exact: true };
    }
    let w = allowed(s, w);
    s.act.jumps = hop_over(s, &w);
    let h = &s.act.hands;
    let free = free_to_act(&s.act, s) && !s.act.low && h.empty() && h.grab.is_none() && (h.push.is_none() || h.strikes()) && h.chore.is_none() && !s.bags.in_hand();
    let on = s.act.guard;
    if let Some(m) = &mut s.mover {
        m.set_guard(on, free);
    }
    w
}
// on a floor or a bridge: how the land lies under it is nothing to them
fn on_built(at: Vec2, high: f32) -> bool {
    crate::towns::top(at, high + 0.3).is_some_and(|top| top > crate::world::terrain_h(at.x, at.y) + 0.02)
}
fn allowed(s: &mut Scene, mut w: Want) -> Want {
    if !s.stage.on {
        return w;
    }
    let Some(m) = &s.mover else { return w };
    let me = m.place();
    let stop = |face: f32| Want { go: Vec2::ZERO, face: Some(face), gait: 0, exact: true };
    let asked = w.go.length() > 0.3;
    // keys held down since before do not end what was begun with them; a new one does
    let was = std::mem::replace(&mut s.act.keys, w.go);
    // who has fallen goes nowhere
    if !s.on_their_feet() {
        return stop(m.facing());
    }
    let anew = asked && (was.length() < 0.3 || was.angle_to(w.go).abs() > 0.5);
    let mut drop = false;
    if let (Some(d), Do::Nothing) = (&s.act.hands.dig, &s.act.doing) {
        if d.stays() {
            if anew {
                // they would rather go: the hand comes out again
                s.act.hands.give_up();
            } else if let Some((to, face)) = d.stand {
                let (d, r) = (to - me, to.distance(me));
                return Want { go: if r > 0.14 + 0.15 * m.speed() { d / r * (r / 0.55).clamp(0.30, 1.0) } else { Vec2::ZERO }, face: if r < 0.9 { Some(face) } else { None }, gait: 0, exact: true };
            } else {
                return stop(m.facing());
            }
        }
    }
    match &s.act.doing {
        Do::Reach(r) if r.snatch => {
            if r.t < r.down {
                // past it, on the side of the hand that takes it
                let side = left(dir(m.facing())) * if r.h.hands[0].0 == 0 { 1.0 } else { -1.0 };
                let to = v2(r.spot.p) - side * 0.25 + dir(m.facing()) * 0.25;
                return Want { go: (to - me).normalize_or(dir(m.facing())), face: None, gait: 0, exact: false };
            }
            w.gait = if r.t < r.down + 0.10 + r.up * 0.75 { 0 } else { w.gait.min(1) };
        }
        Do::Walk { to, face, .. } => {
            if !anew {
                let d = *to - me;
                let r = d.length();
                // close by but behind them: they turn round where they stand, there is no room for a bend
                if s.stage.world_mode && (0.30..1.2).contains(&r) && m.speed() < 0.5 && wrap(yaw_of(v3(d, 0.0)) - m.facing()).abs() > 1.2 {
                    return Want { go: Vec2::ZERO, face: Some(yaw_of(v3(d, 0.0))), gait: 0, exact: true };
                }
                // (the step in which they stop goes on for a bit)
                return Want { go: if r > if s.stage.world_mode { 0.14 + 0.15 * m.speed() } else { 0.06 } { d / r * (r / 0.55).clamp(0.30, 1.0) } else { Vec2::ZERO }, face: if r < 0.9 { Some(*face) } else { None }, gait: 0, exact: true };
            }
            drop = true; // the player wants something else
        }
        // (with the thing in the hand they walk on while they come up)
        Do::Reach(r) if r.t < r.down + 0.13 + r.up * OFF => return stop(m.facing()),
        Do::Reach(_) => w.gait = w.gait.min(1),
        Do::Door(o) => {
            let d = &s.stage.door;
            let z = (me - d.hinge).dot(d.away);
            if o.side > 0.0 && o.t > PUSH && z < 0.85 {
                // through the middle of the doorway
                let mid = d.hinge + d.along * 0.61 + d.away * (z + 0.6);
                return Want { go: (mid - me).normalize() * upto(o.t, PUSH - 0.1, PUSH + 0.45).max(0.5), face: Some(yaw_of(v3(d.away, 0.0))), gait: 0, exact: true };
            }
            if o.side < 0.0 && (0.92..1.65).contains(&o.t) {
                return Want { go: (d.away + d.along * 0.25) * 0.75, face: Some(o.me.1), gait: 0, exact: true };
            }
            if o.off < 0.15 {
                return stop(if o.side < 0.0 { o.me.1 } else { m.facing() });
            }
        }
        Do::Near(d, _) => return Want { go: *d, face: None, ..w },
        Do::Move(m) => return if m.v > 0.6 { Want { go: dir(m.way), face: None, gait: (m.v > 2.2) as usize, exact: false } } else { stop(m.way) },
        Do::Climb(c) => {
            // once the body is there, the player has the legs again
            if c.t < c.long {
                return if c.run > 0.0 { Want { go: dir(c.way), face: None, gait: (c.run > 2.2) as usize, exact: false } } else { stop(c.way) };
            }
        }
        // the jump carries them itself (Act::step), it only wants to know where to
        Do::Jump(_) => return w,
        _ => {}
    }
    let speed = m.speed();
    {
        let mut a = std::mem::take(&mut s.act);
        a.held_back(s, me, &mut w);
        s.act = a;
    }
    if s.act.low {
        if w.gait == 2 && asked && !s.stage.under(me, s.act.high) {
            s.act.low = false; // a sprint stands them up
        }
        w.gait = 0;
    }
    if drop {
        s.act.doing = Do::Nothing;
    }
    // along walls, not into them (stepping up along climbable stairs so running up stairs is never blocked as a wall)
    let near = |k: f32| { let p = me + w.go * k; s.stage.out(p, s.stage.stair_y(me, p, s.act.high).max(if s.stage.world_mode { s.act.high } else { f32::MIN }), R) };
    let out = if s.stage.world_mode {
        // faster they brake sooner, except at a sprint; what is thin must not be looked past
        let far = if s.act.jumps || w.gait == 2 { 0.045 } else { 0.2 } * speed;
        let n = (far / 0.2).ceil().max(1.0);
        (0..=n as i32).map(|i| near(0.14 + far * i as f32 / n)).find(|o| o.length() > 1e-3).unwrap_or_default()
    } else {
        near(0.16 + 0.10 * speed)
    };
    if out.length() > 1e-3 && !s.act.air {
        let n = out.normalize();
        // in world_mode, sprinting straight head-on into a tree or boulder lets momentum make real physical contact (firing stage.bump)
        let head_on_sprint = s.stage.world_mode && w.gait == 2 && speed > 2.6 && w.go.length() > 0.4 && (-w.go.normalize().dot(n) > 0.78) && dir(m.facing()).dot(-n) > 0.5;
        if !head_on_sprint {
            w.go -= n * w.go.dot(n).min(0.0);
            if w.go.length() < 0.25 {
                w.go = Vec2::ZERO;
            }
        }
    }
    // sheer cliffs in world_mode: deflect uphill movement along the slope contour above ~44 degrees
    let built = s.stage.world_mode && on_built(me, s.act.high);
    if s.stage.world_mode && !s.act.air && !built && w.go.length() > 0.1 && s.stage.steady < 0.5 {
        let n3 = crate::world::terrain_normal(me.x, me.y);
        let uphill = Vec2::new(-n3.x, -n3.z);
        let slope = uphill.length() / n3.y.max(0.05);
        if slope > 0.96 {
            let up_dir = uphill.normalize_or_zero();
            let into = w.go.dot(up_dir);
            if into > 0.0 {
                let block = ((slope - 0.96) / 0.24).clamp(0.0, 1.0);
                w.go -= up_dir * (into * block);
            }
        }
    }
    // uphill steps get shorter, steeply downhill too
    if s.stage.world_mode && !s.act.air && !built && w.go.length() > 0.1 {
        let d = w.go.normalize();
        let h = |k: f32| crate::world::terrain_h(me.x + d.x * k, me.y + d.y * k);
        let rise = (h(0.6) - h(-0.3)) / 0.9;
        w.go *= (1.0 - 0.85 * (rise - 0.06).max(0.0) - 0.45 * (-rise - 0.22).max(0.0)).clamp(0.55, 1.0);
    }
    // standing and looking far to the side, they turn round in the end
    if let (false, None, true, Some((_, c))) = (asked, w.face, s.act.turn > 0.6, s.act.cam) {
        w.face = Some(yaw_of(c));
    }
    w
}

pub fn step(s: &mut Scene, dt: f32) {
    let mut a = std::mem::take(&mut s.act);
    if s.stage.on && s.steer.is_some() && s.mover.is_some() {
        a.step(s, dt);
    } else {
        a.fell(&mut s.stage, Vec3::ZERO);
        if let (Some(b), Some(m)) = (&s.bank, &mut s.mover) {
            m.pause(b, false);
        }
        // back on the plain floor
        a.high = if a.high.abs() > 1e-4 { a.high * (-dt * 7.0).exp() } else { 0.0 };
        if a.high != 0.0 {
            s.pose.t.iter_mut().for_each(|t| t.y += a.high);
        }
        (a.up, a.foot, a.doing, a.air, a.vy, a.dip, a.near, a.shown) = (a.high, [a.high; 2], Do::Nothing, false, 0.0, (0.0, 0.0), None, None);
        a.was = s.place;
        a.gaze.rest();
    }
    s.act = a;
    hands::sacks(s);
}
impl Act {
    fn step(&mut self, s: &mut Scene, dt: f32) {
        let mut mover = s.mover.take().unwrap();
        self.size = s.rig.size(&s.rest);
        let z = self.size;
        let way = mover.facing();
        if let Some((_, cam_fwd)) = self.cam {
            let cf = cam_fwd.normalize_or(Vec3::Z);
            let aim_yaw = wrap(cf.x.atan2(cf.z) - way);
            let aim_pitch = cf.y.clamp(-0.98, 0.98).asin();
            // Look where the camera looks (gently fades when camera is facing back at her front)
            let w_aim = if aim_yaw.abs() < 1.95 { 1.0 } else { (1.0 - (aim_yaw.abs() - 1.95) / 0.8).clamp(0.0, 1.0) };
            mover.set_aim(aim_yaw * w_aim, aim_pitch * w_aim);
        } else {
            mover.set_aim(0.0, 0.0);
        }
        let mut first = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
        if self.low != (mover.mode() == LocoMode::Crouch) && !(mover.mode() == LocoMode::Crouch && s.stage.under(mover.place(), self.high)) {
            mover.set_mode(if self.low { LocoMode::Crouch } else { LocoMode::Normal });
        }
        // who wants to stand up under something stays down until they are out, and may go on there
        s.stage.tall = if mover.mode() == LocoMode::Crouch { 1.20 } else { 1.5 };
        self.low &= !self.air;
        if !matches!(self.doing, Do::Move(_) | Do::Jump(_)) {
            if let (true, Some(o)) = (std::mem::take(&mut self.given), &self.shown) {
                let o2 = self.before.as_ref().unwrap_or(o);
                let mut now = twin(&first);
                now.t.iter_mut().for_each(|t| t.y += self.high);
                let now2 = self.raw.take().unwrap_or_else(|| twin(&now));
                self.soft = Some(Soft::new(s.d.bone("root"), [o2, o], [&now2, &now], dt, 0.075));
            }
            if !self.soft.as_mut().is_some_and(|q| q.put(&s.d, &s.rest, &mut first, dt)) {
                self.soft = None;
            } else {
                // between two poses a foot may come to lie lower than in either
                let mut l = Limbs::new(&s.rig, &s.d, &s.rest, first, way);
                for k in 0..2 {
                    let f = l.joint("foot", k);
                    let least = 0.05 + (f.y - l.joint("toe3-1", k).y - 0.03).max(0.0);
                    if f.y < least {
                        let (q, t) = (l.held("foot", k), l.held("toe3-1", k));
                        l.leg(k, Vec3::new(f.x, least, f.z), q, t, Vec3::Z, 0.0);
                    }
                }
                first = l.pose;
            }
        } else {
            let mut raw = twin(&first);
            raw.t.iter_mut().for_each(|t| t.y += self.high);
            self.raw = Some(raw);
        }
        let mut l = Limbs::new(&s.rig, &s.d, &s.rest, first, way);
        // feet that a move left standing stay there until they walk off
        let off = self.air || self.keys.length() > 0.3 || mover.speed() > 0.25 || !matches!(self.doing, Do::Nothing | Do::Reach(_));
        for k in 0..2 {
            let (f, q, t) = (l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k));
            match self.stay[k] {
                // as it stands: the place and the way it points
                Some((p, pq, pt)) if !off => {
                    self.strayed[k] = (p - Vec3::Y * self.high - f).clamp_length_max(0.4); // here the floor they stand on is still at 0
                    l.leg(k, f + self.strayed[k], pq, pt, v3(dir(way), 0.0), 0.0);
                }
                _ => {
                    (self.stay[k], self.strayed[k]) = (None, self.strayed[k] * (-dt / 0.07).exp());
                    if self.strayed[k].length() > 1e-4 {
                        l.leg(k, f + self.strayed[k], q, t, v3(dir(way), 0.0), 0.0);
                    }
                }
            }
        }

        // ---- the ground under each foot, and under the body
        let me = mover.place();
        let fwd_v = mover.velocity().normalize_or_zero();
        // at a jog and faster nobody minds a branch: it breaks on the shin. (the others of the world have no pieces to leave behind)
        if s.stage.world_mode && s.stage.owns() {
            // (a leap out of a walk is faster than the walk, but still goes over it)
            if !matches!(self.doing, Do::Jump(_)) {
                let runs = s.on_their_feet() && mover.speed() > if s.stage.tramples { 1.9 } else { 2.3 };
                s.stage.trampling(runs);
            }
            if s.stage.tramples && !self.air {
                for _ in 0..s.stage.trample(v3(me + fwd_v * 0.12, self.high), v3(mover.velocity(), 0.0), 0.36) {
                    self.log.push(format!("breaks a branch at {:.1} m/s", mover.speed()));
                }
            }
        }
        let back_pt = if fwd_v.length_squared() > 0.1 { me - fwd_v * 0.50 } else { self.was };
        let step_up = s.stage.stair_y(back_pt, me, self.high);
        let under = s.stage.ground(me, step_up, if s.stage.world_mode { 0.50 } else { 0.30 });
        // what is narrower than a step does not lift the whole body
        let under = if s.stage.world_mode && !self.air {
            let d = if mover.speed() > 0.3 { fwd_v } else { dir(way) };
            let g = |k: f32| s.stage.ground(me + d * k, self.high, 0.50);
            let (a, c) = (g(-0.26), g(0.26));
            under.clamp(a.min(c), a.max(c))
        } else {
            // what they hop over is not what they come down on
            match &self.doing {
                Do::Jump(j) if self.air => match (&j.over, j.onto) {
                    (Some(o), _) if (me - o.mid).dot(o.way).abs() < o.half + 0.35 => crate::world::terrain_h(me.x, me.y),
                    (_, Some((at, top, _))) if self.vy > 0.0 || (me - at).dot(j.way) < 0.30 => top,
                    _ => under,
                },
                _ => under,
            }
        };
        let balls = [0, 1].map(|k| l.joint("toe3-1", k));
        let going = matches!(self.doing, Do::Climb(_) | Do::Move(_));
        let mut want = [0.0f32; 2]; // where each foot stands or will stand
        let mut now = [0.0f32; 2]; // the ground it is shown over at this moment
        if s.stage.world_mode {
            // continuous terrain + stepped-on debris: sample actual heel/ball ground directly without indoor stair-edge quantization
            let lies = |p: Vec2| s.stage.ground(p, self.high, 0.50) - crate::world::terrain_h(p.x, p.y);
            // on top of a rock, a foot that comes over its edge goes on level
            let up_there = lies(me) > 0.25;
            let level = |p: Vec2| { let y = s.stage.ground(p, self.high, 0.48); if up_there && y < self.high - 0.30 { self.high } else { y } };
            for k in 0..2 {
                let ball = v2(balls[k]) + self.set[k];
                let heel = v2(l.joint("foot", k)) + self.set[k];
                let here = level(ball).max(level(heel));
                match s.bank.as_ref().and_then(|b| mover.landing(b, k)) {
                    None => {
                        self.swing[k] = (0.0, self.foot[k], None);
                        (want[k], now[k]) = (here, here);
                    }
                    Some((p, left)) => {
                        let w = &mut self.swing[k];
                        w.0 += dt;
                        let u = (w.0 / (w.0 + left).max(1e-3)).clamp(0.0, 1.0);
                        let d = p - v2(balls[k]);
                        let fwd = d.normalize_or(dir(way));
                        // nobody puts a foot down on a stick: a little before it or behind it, where heel and toes are free
                        let toes = v2(l.held("foot", k) * Vec3::Z).normalize_or(dir(way)) * 0.085;
                        let free = |e: f32| [0.0, 1.0, -0.8, -1.7].iter().all(|t| lies(p + fwd * e + toes * *t) < 0.035);
                        let e = if free(0.0) {
                            0.0
                        } else {
                            let was = self.shift[k];
                            [was, 0.07, -0.07, 0.14, -0.14, 0.21, -0.21, 0.28, -0.28].into_iter().find(|e| free(*e)).unwrap_or(0.0)
                        };
                        self.shift[k] = e;
                        self.set[k] += (fwd * e - self.set[k]) * (1.0 - (-dt / 0.06).exp());
                        want[k] = level(p + fwd * e);
                        w.2 = Some(want[k]);
                        let go = w.1 + (want[k] - w.1) * smooth(u);
                        // (downhill it only has to clear the slope below it, not the place it came from: held as high as that it met the hip)
                        let go = if want[k] < w.1 && lies(ball).max(lies(heel)) < 0.03 { go.min(here) } else { go };
                        // it is up before it comes to what it passes over
                        let far = (d.length() / left.max(0.08) * 0.10).clamp(0.08, 0.40).min((d + fwd * e).length());
                        now[k] = (1..5).map(|i| s.stage.ground(ball + fwd * far * 0.25 * i as f32, self.high, 0.48)).fold(go.max(here), f32::max);
                    }
                }
            }
        } else {
            for k in 0..2 {
                // a step down is a step; what lies deeper is an edge, and the foot goes on level
                let g = |p: Vec2| { let y = s.stage.ground(p, self.high, 0.45); if y < self.high - 0.38 { self.high } else { y } };
                let ball = v2(balls[k]) + self.set[k];
                let here = g(ball).max(g(v2(l.joint("foot", k).lerp(balls[k], 0.45)) + self.set[k]));
                match s.bank.as_ref().and_then(|b| mover.landing(b, k)) {
                    None => {
                        self.swing[k] = (0.0, self.foot[k], None);
                        (want[k], now[k]) = (here, here);
                    }
                    Some((p, left)) => {
                        // up early, down late, and never through an edge on the way
                        let w = &mut self.swing[k];
                        w.0 += dt;
                        let u = w.0 / (w.0 + left);
                        let toes = { let f = v2(l.held("foot", k) * Vec3::Z).normalize_or(dir(way)); f * 0.085 };
                        let on = |e: f32| { let q = p + toes * e; (g(q + toes) - g(q)).abs() < 0.01 && (g(q - toes * 0.4) - g(q)).abs() < 0.01 };
                        let e = [0.0, -0.4, 0.4, -0.8, 0.8, -1.2, 1.2, -1.6, 1.6].into_iter().find(|e| on(*e)).unwrap_or(0.0);
                        self.set[k] += (toes * e - self.set[k]) * (1.0 - (-dt / 0.05).exp());
                        let p = p + toes * e;
                        let d = p - ball;
                        let fwd = d.normalize_or_zero();
                        let far = (d.length() / left.max(0.08) * 0.08).clamp(0.06, 0.26).min(d.length());
                        // a step once chosen stays chosen, unless the place is clearly on another one
                        want[k] = match w.2 {
                            Some(y) if [-0.07, 0.07].iter().any(|e| (g(p + fwd * *e) - y).abs() < 0.01) => y,
                            _ => g(p),
                        };
                        w.2 = Some(want[k]);
                        let rise = want[k] - w.1;
                        let go = w.1 + rise * if rise > 0.0 { upto(u, 0.0, 0.62) } else { upto(u, 0.35, 1.0) };
                        // over everything the foot passes, heel and toes
                        now[k] = (0..5).map(|i| g(ball + fwd * far * 0.25 * i as f32)).fold(go.max(here).max(g(v2(l.joint("foot", k)) + self.set[k])), f32::max);
                    }
                }
            }
        }
        for k in 0..2 {
            let t = v2(l.held("foot", k) * Vec3::Z).normalize_or(dir(way));
            let ball = v2(balls[k]) + self.set[k];
            let mut by = Vec2::ZERO;
            for p in [ball + t * 0.10, ball, ball - t * (z.ball + 0.05)] {
                by += s.stage.foot_out(p + by, self.foot[k], me);
            }
            let by = if going || self.air { Vec2::ZERO } else { by.clamp_length_max(0.35) };
            self.out[k] += (by - self.out[k]) * (1.0 - (-dt / 0.035).exp());
        }
        let (lo, hi) = (want[0].min(want[1]), want[0].max(want[1]));
        let mut jumping_now = matches!(self.doing, Do::Jump(_));
        s.stage.tumble = None;
        let limp = !s.on_their_feet();
        if limp {
            // the body falls, lies there, gets up by itself: the pose waits for it on the ground below
            (self.high, self.vy, self.air, self.foot) = (under, 0.0, false, [under; 2]);
        }
        if !going && !limp {
            let drop_thresh = if s.stage.world_mode { 0.45 } else { 0.38 };
            let landed = matches!(&self.doing, Do::Jump(j) if j.phase == JumpPhase::Land);
            if !self.air && (!jumping_now || landed) && under < self.high - drop_thresh {
                (self.air, self.vy) = (true, 0.0);
                if let Some(b) = &s.bank {
                    let plan = b.mob().parts(mover.speed(), mover.plant_foot(b), local(mover.velocity(), way));
                    let mut j = Jump::new(JumpKind::Drop, false, plan, 0.0, mover.velocity(), 0.0, self.high, b);
                    j.side = local(mover.velocity(), way).y < 0.7 * mover.speed();
                    mover.set_airborne(true);
                    self.doing = Do::Jump(Box::new(j));
                    jumping_now = true;
                }
            }
            if self.air {
                self.vy -= 9.81 * dt;
                self.high += self.vy * dt;
                let (mut bare, mut onto) = (false, false);
                if let Do::Jump(j) = &mut self.doing {
                    j.air_t += dt;
                    j.peak = j.peak.max(self.high - j.ground0);
                    (bare, onto) = (j.over.is_some(), j.onto.is_some());
                }
                let l = Lands::of(&s.stage, me, self.high, self.vy, mover.velocity(), bare);
                self.lands = (!onto).then_some(l);
                // uphill the ground comes up to them before they come down to it
                let sunk = crate::world::terrain_h(me.x, me.y) - self.high; // (just off a slope it may be a little, far in they have run into a hill)
                let uphill = s.stage.world_mode && !onto && self.vy > 0.0 && sunk > 0.01 && matches!(&self.doing, Do::Jump(j) if j.air_t > 0.1 || sunk > 0.15);
                let down = self.vy <= 0.0 && self.high <= under || uphill;
                if s.stage.world_mode && s.stage.bodies && !onto && l.falls() && (self.vy < -5.0 || down) {
                    s.stage.tumble = Some(v3(mover.velocity(), self.vy));
                    self.log.push(format!("falls: {:.1} m/s into the ground, {:.1} along it, {:.2} steep, in {:.2} s", l.into, l.along, l.steep, l.t));
                }
                if down {
                    let n = if s.stage.world_mode { crate::world::terrain_normal(me.x, me.y) } else { Vec3::Y };
                    let impact = (-v3(mover.velocity(), self.vy).dot(n)).max(0.5);
                    self.log.push(format!("landed at {:.1} m/s", impact));
                    if let Do::Jump(j) = &mut self.doing {
                        let parts = matches!(j.plan, JumpPlan::Parts { .. });
                        (j.phase, j.t, j.frame, j.fresh) = (JumpPhase::Land, 0.0, if parts { 0.0 } else { j.marks[1] }, parts);
                        self.log.push(format!("  peak +{:.2} m, air {:.2} s", j.peak, j.air_t));
                        // the recording takes up a jump on the level; what is more than that the knees take
                        self.dip = (0.0, -((impact - 3.4) * 0.8).clamp(0.0, 3.6));
                    } else {
                        self.dip.1 = self.vy.max(-6.5);
                    }
                    (self.high, self.vy, self.air, self.foot, self.lands) = (if uphill { self.high } else { under }, 0.0, false, [under; 2], None);
                }
            } else if s.stage.world_mode {
                // down a wall nobody runs: they lose their footing. Slowly they get down much steeper ones
                let (h, v) = (|k: f32| crate::world::terrain_h(me.x + fwd_v.x * k, me.y + fwd_v.y * k), mover.speed());
                let most = 2.0 - 0.2 * v;
                let wall = v > 0.5 && !jumping_now && s.stage.steady < 0.5 && s.stage.bodies && h(0.0) - h(0.6) > most * 0.6 && h(0.0) - h(1.6) > most * 1.6 && !on_built(me, self.high) && !on_built(me + fwd_v * 1.6, self.high);
                self.lost = if wall { self.lost + dt } else { 0.0 };
                if self.lost > 0.10 {
                    self.lost = 0.0;
                    s.stage.tumble = Some(v3(mover.velocity(), -1.5));
                    self.log.push(format!("loses their footing at {v:.1} m/s"));
                }
                // continuous hillside tracking: tight symmetric spring uphill & downhill so she never floats downhill or lags uphill
                let was = self.high;
                let move_w = (mover.speed() / 1.8).clamp(0.0, 1.0);
                let stand_goal = lo.max(under - 0.14) + (hi - lo).min(0.32) * 0.45;
                let goal = stand_goal + (under - stand_goal) * move_w;
                let hl = 0.028;
                let y = 2.0 * std::f32::consts::LN_2 / hl;
                let j = self.vy + (self.high - goal) * y;
                let e = (-y * dt).exp();
                (self.high, self.vy) = (goal + (self.high - goal + j * dt) * e, (self.vy - j * y * dt) * e);
                // down a small edge quickly, but not at once
                let least = was - (0.9 + 0.5 * mover.speed()) * dt;
                self.high = self.high.clamp(under - 0.04, (under + 0.06).max(least));
            } else {
                // between the two feet, nearer to the lower one; climbing stairs at a run tracks the tread under the pelvis promptly
                let goal = lo.max(self.high - 0.30) + (hi - lo).min(0.4) * 0.42;
                let goal = if under > goal + 0.06 { goal.max(under - 0.04) } else { goal };
                let hl = if goal > self.high { 0.045 } else { 0.10 };
                let y = 2.0 * std::f32::consts::LN_2 / hl;
                let j = self.vy + (self.high - goal) * y;
                let e = (-y * dt).exp();
                (self.high, self.vy) = (goal + (self.high - goal + j * dt) * e, (self.vy - j * y * dt) * e);
                if under > self.high + 0.14 {
                    self.high = under - 0.14;
                }
            }
        }
        for k in 0..2 {
            let loose = self.air || going;
            let t = if loose { self.high } else { now[k].clamp(self.high - 0.36, self.high + 0.45) };
            if loose {
                (self.foot[k], self.foot_v[k], self.set[k]) = (t, 0.0, Vec2::ZERO);
            } else {
                let y = 2.0 * std::f32::consts::LN_2 / 0.034;
                let (x, e) = (self.foot[k] - t, (-y * dt).exp());
                let j = self.foot_v[k] + x * y;
                (self.foot[k], self.foot_v[k]) = (t + (x + j * dt) * e, (self.foot_v[k] - j * y * dt) * e);
            }
        }
        // knees give way and come back (skipped while Jump owns landing absorption)
        let y = 2.0 * std::f32::consts::LN_2 / 0.17;
        let (j, e) = (self.dip.1 + self.dip.0 * y, (-y * dt).exp());
        self.dip = (((self.dip.0 + j * dt) * e).clamp(-0.36, 0.05), (self.dip.1 - j * y * dt) * e);

        l.lift(Vec3::Y * self.high);
        let mut feet: [(Vec3, Quat, Quat); 2] = std::array::from_fn(|k| (l.joint("foot", k) + v3(self.set[k] + self.out[k], self.foot[k] - self.high), l.held("foot", k), l.held("toe3-1", k)));
        if s.stage.world_mode {
            // where the ground behind them is higher, downhill or off a rock, a foot that swings goes with the hips and only has to clear it:
            // as high over that ground as recorded the heel would come up to the hip, and the knee would turn over
            for k in 0..2 {
                let (as_recorded, high) = (l.joint("foot", k).y, feet[k].0.y);
                let over = as_recorded - self.high - z.ankle;
                if high > as_recorded && over > 0.06 {
                    let clear = as_recorded.max(self.foot[k] + z.ankle + 0.06 + (over - 0.06) * 0.25);
                    feet[k].0.y = high + (clear.min(high) - high) * upto(over, 0.06, 0.28);
                }
            }
        }
        if self.air && !jumping_now {
            let tuck = ((self.high - under) / 0.35).clamp(0.0, 1.0) * 0.07;
            feet.iter_mut().for_each(|f| f.0.y += tuck);
        }

        // Up a step the body follows the foot that stands on it, not all at once. (Only what is seen: for walls and steps they are up there)
        let steep = self.high - self.ledge.0 - 1.2 * mover.speed() * dt;
        self.ledge.1 *= (-dt * std::f32::consts::LN_2 / 0.060).exp();
        if self.air || going || jumping_now || !s.stage.world_mode {
            self.ledge.1 = 0.0;
        } else if steep > 0.015 && steep < 0.45 {
            self.ledge.1 = (self.ledge.1 + steep).min(0.17);
        }
        self.ledge.0 = self.high;

        // ---- on with what they are doing
        let mut hand: [(At, f32, Hand, f32); 2] = [(At::default(), 0.0, OPEN, 0.0); 2]; // wrist, how much, fingers, how much
        let mut hand_poles: [Option<Vec3>; 2] = [None, None];
        let mut bend: Bend = [0.0; 8];
        let mut see: Option<Vec3> = None; // what the eyes are on
        let mut haste = 0.0f32;
        self.fly = if self.air && !jumping_now { self.fly + dt } else { (self.fly - dt * 3.0).clamp(0.0, 0.25) };
        if self.fly > 0.0 && !jumping_now {
            for (k, h) in hand.iter_mut().enumerate() {
                let sg = [1.0f32, -1.0][k];
                let f = Quat::from_rotation_y(heading(l.turn("spine01")));
                let p = l.joint("upperarm01", k) + f * Vec3::new(sg * 0.62, -0.42, 0.30) * z.arm;
                *h = (At::new(p, l.hand(k, f * Vec3::new(sg * 0.35, 0.05, 0.9), f * Vec3::new(sg * -0.2, -1.0, 0.0))), 0.55 * upto(self.fly, 0.0, 0.25), OPEN, 0.5 * upto(self.fly, 0.0, 0.2));
            }
        }
        // The door, in passing. Nobody has to ask: walking up to it, the hand on that side takes the handle, presses it, and the leaf
        // swings away ahead of them as they walk through, whichever side they come from. The arm stretched, or the door wide, it lets go
        if matches!(self.doing, Do::Nothing) && self.auto.is_none() && self.hands.open().contains(&true) && self.hands.grab.is_none() && !self.air && !s.stage.door.held {
            let d = &s.stage.door;
            let side = (me - d.hinge).dot(d.face()).signum();
            let p = v2(d.grip(side).0);
            let x = (me - d.hinge).dot(d.along);
            // (only walking towards it: who stops short of it and turns away does not want through)
            if d.angle.abs() < 0.12 && p.distance(me) < 1.15 && (p - me).dot(dir(way)) > 0.35 && (-0.1..1.0).contains(&x) && self.keys.dot((p - me).normalize_or_zero()) > 0.3 {
                let mut o = self.open(s, &l);
                o.me = (me, -1.0); // (the second: when the hand had it)
                if mover.speed() > 2.3 {
                    let d = &s.stage.door;
                    let into = v3(-d.face() * o.side, 0.0);
                    let mut p = d.grip(o.side).0 - v3(d.along, 0.0) * 0.10 + Vec3::Y * 0.30;
                    p -= v3(d.face(), 0.0) * ((p - v3(d.hinge, p.y)).dot(v3(d.face(), 0.0)) - o.side * 0.022);
                    let q = l.hand(o.s, Vec3::Y * 0.92 + into * 0.38, into);
                    o.hand = Act::lever(d, o.side).back().of(&At::new(p - q * l.in_hand(o.s, 0.55, 0.012), q));
                    (o.flat, o.shape) = (true, FLAT);
                }
                self.log.push(format!("takes the door handle in passing, {} hand, from the {} side", ["left", "right"][o.s], if o.side > 0.0 { "near" } else { "far" }));
                self.auto = Some(Box::new(o));
            }
        }
        if let Some(mut o) = self.auto.take() {
            o.t += dt;
            let d = &mut s.stage.door;
            let keep = if !matches!(self.doing, Do::Nothing) || self.air {
                d.held = false;
                false
            } else if o.off <= 0.0 {
                // the hand goes out to it as they come, and has it as soon as the arm is long enough
                let reach = Act::lever(d, o.side).of(&o.hand).p.distance(l.joint("upperarm01", o.s)) / z.arm;
                let w = upto(o.t, 0.0, 0.22).min(1.0 - 0.5 * upto(reach, 1.0, 1.6));
                if o.me.1 < 0.0 && o.t > 0.15 && reach < 1.0 {
                    o.me.1 = o.t;
                }
                let had = if o.me.1 < 0.0 { 0.0 } else { o.t - o.me.1 };
                d.held = o.me.1 >= 0.0;
                let was = d.angle;
                let rel = me - d.hinge;
                // ahead of the body that walks through
                let to = (rel.dot(d.away * o.side) + 0.62).atan2(rel.dot(d.along).max(0.30)).clamp(0.0, 1.35) * upto(had, 0.0, 0.14);
                d.lever = if o.flat { 0.0 } else { 0.66 * upto(had, -0.1, 0.06) * (1.0 - upto(d.angle.abs(), 0.25, 0.6)) };
                if d.held {
                    d.angle = (was.abs() + (to - was.abs()).max(0.0) * (1.0 - (-dt * 16.0).exp())) * o.side;
                    if dt > 0.0 {
                        d.speed = (d.angle - was) / dt;
                    }
                }
                let h = Act::lever(d, o.side).of(&o.hand);
                let far = h.p.distance(l.joint("upperarm01", o.s)) / z.arm;
                o.last = h;
                hand[o.s] = (h, w, OPEN.mix(&o.shape, upto(had, -0.08, 0.04)), w);
                if o.t < 0.45 {
                    see = Some(h.p);
                }
                if d.angle.abs() > 1.04 || (had > 0.4 && far > 1.12) || o.t > 6.0 {
                    o.off = 1e-4;
                    // from now on the hand goes with them, not with the door
                    o.last = At::new(v3(me, self.high), Quat::from_rotation_y(way)).back().of(&h);
                    d.held = false;
                    d.speed = d.speed.abs().max(1.0) * o.side;
                    self.log.push(format!("lets go of the door at {:.0} degrees, arm {:.0}% stretched", d.angle.to_degrees(), far * 100.0));
                }
                true
            } else {
                o.off += dt;
                let k = 1.0 - upto(o.off, 0.0, 0.40);
                hand[o.s] = (At::new(v3(me, self.high), Quat::from_rotation_y(way)).of(&o.last), k, OPEN, k);
                o.off < 0.40
            };
            if keep {
                self.auto = Some(o);
            }
        }
        self.leap = (self.leap - dt).max(0.0);
        let mut doing = std::mem::take(&mut self.doing);
        let mut next = None;
        let mut grabs: Option<Box<Grab>> = None;
        let mut steps = [Vec3::ZERO; 2]; // a foot set somewhere else
        let mut posed = false; // trunk and legs are recorded: the feet are where they belong already
        let mut rests: Option<(At, f32)> = None; // where the carried thing would be, how much that counts
        if matches!(doing, Do::Nothing) && !self.air {
            if let Some(p) = self.digging(s, &l, &mut feet, me, way, mover.speed(), &mut hand, &mut hand_poles, &mut bend, &mut see, dt) {
                l = Limbs::new(&s.rig, &s.d, &s.rest, p, way);
                posed = true;
            }
        } else if self.hands.dig.is_some() {
            (self.hands.dig, self.hands.chore) = (None, None);
        }
        match &mut doing {
            Do::Nothing | Do::Move(_) => {}
            Do::Near(_, left) => {
                *left -= dt;
                // planned afresh from where they are by now
                s.mover = Some(mover);
                next = Some(Do::Nothing);
                if *left > 0.0 {
                    if let Some(c) = self.plan(s) {
                        see = Some(c.edge);
                        self.start(s, c);
                        next = Some(match std::mem::take(&mut self.doing) { Do::Near(d, _) => Do::Near(d, *left), o => o });
                    }
                }
                mover = s.mover.take().unwrap();
            }
            Do::Jump(j) => {
                j.t += dt;
                haste = 0.55;
                let b = s.bank.as_ref().unwrap();
                // (the jumps in parts are recorded on the spot: they go as fast as they came)
                let parts = matches!(j.plan, JumpPlan::Parts { .. });
                let own = if parts && j.phase == JumpPhase::Load { j.came } else { j.pace(b, way, mover.scale()) };
                match j.phase {
                    JumpPhase::Load => {
                        // from a stand it takes a while to get down for it: a little quicker than recorded
                        j.frame += dt * 30.0 * if j.kind == JumpKind::Stand { 1.25 } else { 1.0 };
                        let w = 1.0 - smooth(j.t / 0.22);
                        let mut v = own.lerp(j.came, w);
                        if let (JumpKind::Stride, Some((from, fly))) = (j.kind, j.leaves(self.high)) {
                            // the run-up ends at the right place, at the right speed
                            let (d, left) = (fly.normalize_or_zero(), (j.marks[0] - j.frame).max(0.0) / 30.0);
                            let (fly, far) = (fly.length(), (from - me).dot(d));
                            let go = if left > 0.07 { (2.0 * far / left - fly).clamp(0.5 * fly.min(j.came.length()), fly * 1.2) } else { fly };
                            v = d * go;
                        }
                        mover.carry(v);
                        if j.frame >= j.marks[0] {
                            (self.air, self.vy) = (true, j.up);
                            (j.phase, j.t, j.frame, j.came) = (JumpPhase::Air, 0.0, j.marks[0], mover.velocity());
                            if let Some(o) = &j.over {
                                // so fast that the top of it is over the middle of the thing
                                let want = (o.mid - me).dot(o.way) / (j.up / 9.81);
                                // and in any case beyond it when they come down
                                let beyond = ((o.mid - me).dot(o.way) + o.half + 0.12) / (2.0 * j.up / 9.81);
                                j.came = o.way * want.clamp(o.fly * 0.88, o.fly * 1.2).max(beyond.min(o.fly * 1.5));
                            }
                            if let Some((at, top, v)) = j.onto {
                                // and so fast that they come down on the very place
                                let down = (j.up + (j.up * j.up - 2.0 * 9.81 * (top - self.high)).max(0.0).sqrt()) / 9.81;
                                j.came = ((at - me) / down).clamp_length_max(v * 1.25 + 0.2);
                            }
                        }
                    }
                    JumpPhase::Air => {
                        match j.plan {
                            JumpPlan::Whole { .. } => {
                                let above = if j.onto.is_some() { self.high - under } else { (self.high - under).max(0.0) };
                                let left = self.lands.map_or((self.vy + (self.vy * self.vy + 2.0 * 9.81 * above).max(0.0).sqrt()) / 9.81, |l| l.t);
                                let u = j.air_t / (j.air_t + left).max(1e-3);
                                j.frame = j.frame.max(j.marks[0] + (j.marks[1] - j.marks[0]) * u).min(j.marks[1]);
                            }
                            JumpPlan::Parts { start, .. } => {
                                j.frame += dt * 30.0;
                                if !j.flown && j.frame >= (b.clip_span(start).1 - 1) as f32 {
                                    (j.flown, j.frame, j.fresh) = (true, 0.0, true);
                                }
                            }
                        }
                        // Flying they keep their speed. From a stand they come as far as a slow walk, if the player wants that
                        let v = if j.side || j.aims().is_some() {
                            j.came
                        } else if j.kind == JumpKind::Stride || j.came.length() > 0.9 {
                            dir(way) * j.came.dot(dir(way)).max(0.0) + (j.came - dir(way) * j.came.dot(dir(way))) * (-j.air_t * 2.0).exp()
                        } else {
                            j.came.lerp(self.keys.clamp_length_max(1.0) * 1.3, smooth(j.air_t / 0.3) * (self.keys.length() > 0.3) as u32 as f32)
                        };
                        mover.carry(v);
                    }
                    JumpPhase::Land => {
                        j.frame += dt * 30.0;
                        let [_, _, soon, end] = j.marks;
                        let asked = self.keys.length() > 0.3;
                        // what is left of the flight's speed is gone with the knees' giving way
                        let w = 1.0 - smooth(j.t / 0.16);
                        // unless the player holds on to it: the landings in parts are recorded on the spot
                        let fast = j.came.length();
                        // (nor does anybody stop dead who comes down at a run: the walking ends that)
                        let on_they_go = fast > 1.0 && own.length() < 0.5 * fast && if self.keys.length() > 0.3 { self.keys.normalize().dot(j.came / fast) > 0.7 } else { parts && fast > 1.8 };
                        mover.carry(if on_they_go { j.came * (1.0 - 0.2 * smooth(j.t / 0.16)) } else { own.lerp(mover.velocity(), w) });
                        let aside = asked && wrap(yaw_of(v3(self.keys, 0.0)) - way).abs() > 0.35;
                        let on = j.kind == JumpKind::Stride || j.came.length() > 1.8;
                        let over = j.frame >= end - 0.5 || j.frame >= soon && if on { !asked || aside } else { asked || j.frame >= soon + 12.0 };
                        if over {
                            let f = j.bank_frame(b);
                            mover.set_airborne(false);
                            mover.take_over(f, b.low(f), false);
                            for k in 0..2 {
                                if let Some(p) = j.pin[k] {
                                    mover.hold_foot(k, p);
                                }
                            }
                            next = Some(Do::Nothing);
                        }
                    }
                }
            }
            Do::Walk { to, face, left, then, put, with, drag } => {
                *left -= dt;
                see = Some(put.map_or(where_is(&s.stage, *then, me), |p| p.p));
                let near = me.distance(*to);
                let turned = wrap(way - *face).abs();
                if near < 0.45 {
                    // the last steps bring them exactly there
                    let k = 1.0 - (-dt * 3.0).exp();
                    mover.glide(((*to - me) * k).clamp_length_max(if s.stage.world_mode { 0.34 } else { 0.22 } * dt), (wrap(*face - way) * k).clamp(-0.9 * dt, 0.9 * dt));
                }
                if s.stage.world_mode && near < 0.40 {
                    // the recorded stop goes as far as it was recorded: what is too much of it is taken back, the feet stay where they tread
                    let (v, n) = (mover.velocity(), (*to - me).normalize_or_zero());
                    let past = -v.dot(n).min(0.0) + (v.dot(n) - near * 5.0).max(0.0) * -1.0;
                    mover.glide((if past > 0.0 { n * past } else { -n * (v.dot(n) - near * 5.0).max(0.0) }) * dt, 0.0);
                }
                let (by, off) = if s.stage.world_mode { (0.15, 0.30) } else { (0.06, 0.14) };
                // something small, and they do not want to stop: in passing
                if let (Thing::Item(i), None, false, 1, true) = (*then, *put, *drag, with.len(), s.stage.world_mode) {
                    let it = &s.stage.items[i];
                    let (d, high) = (v2(it.at) - me, it.at.y - self.high);
                    let light = it.kind.kg < 1.6 && !it.kind.handle && it.kind.sack().is_none();
                    if light && self.hands.pass.is_none() && self.hands.open()[with[0]] && (-0.1..0.55).contains(&high) && self.keys.length() > 0.3 && self.keys.dot(d.normalize_or_zero()) > 0.6 * self.keys.length() && mover.speed() > 0.9 && (0.45..1.25).contains(&d.length()) && d.normalize_or_zero().dot(dir(way)) > 0.85 {
                        let mut r = self.reach(s, &l, i, None, with);
                        (r.snatch, r.body, r.step, r.bend, r.me) = (true, None, None, [0.0; 8], (me, way));
                        (r.down, r.up) = ((d.length() / mover.speed().clamp(1.2, 2.2)).clamp(0.40, 0.80), 0.55);
                        self.log.push(format!("takes the {} in passing", hands::name(s, i)));
                        next = Some(Do::Reach(Box::new(r)));
                    }
                }
                let there = near < by && turned < off && (mover.speed() < 0.30 || s.stage.world_mode);
                // what is seen decides: hips at rest, both feet flat on the floor and not on their way somewhere
                let quiet = [0, 1].iter().all(|k| {
                    let at = l.joint("foot", *k);
                    let was = self.shown.as_ref().map_or(at, |o| o.t[s.d.bone(["foot.L", "foot.R"][*k])]);
                    let (high, fast) = if s.stage.world_mode { (0.04, 0.30) } else { (0.025, 0.13) };
                    at.y < self.foot[*k] + z.ankle + high && v2(at - was).length() < fast * dt.max(1e-4)
                });
                let drift = self.shown.as_ref().map_or(0.0, |o| v2(l.hips() - (o.t[s.d.bone("upperleg01.L")] + o.t[s.d.bone("upperleg01.R")]) * 0.5).length() / dt.max(1e-4));
                self.settle = if there { self.settle + dt } else { 0.0 };
                let there = if s.stage.world_mode { near < 0.17 && turned < 0.35 && mover.speed() < 0.80 } else { there };
                // (the hands may have changed since they set out: F, or a bag that arrived meanwhile)
                let arrived = (there && (s.stage.world_mode || self.settle > 1.0 || (drift < 0.65 && quiet))) || (*left < 0.0 && near < 0.35 && turned < 0.8);
                let mut full = false;
                if let (Thing::Item(i), true) = (*then, arrived) {
                    match (put.is_some(), self.hands.slot(i).and_then(|k| self.hands.held[k].as_ref())) {
                        // it goes down from whatever hand has it now
                        (true, Some(h)) => *with = h.hands.iter().map(|x| x.0).collect(),
                        (true, None) => full = true,
                        (false, _) => full = with.iter().any(|k| !self.hands.open()[*k]),
                    }
                }
                if next.is_some() || arrived && self.hands.pass.is_some() {
                    // (on the way from one hand into the other: a moment more)
                } else if full {
                    // one hand's worth goes into the other one, if that is free
                    match (*then, put.is_none(), *drag, &with[..]) {
                        (Thing::Item(i), true, false, &[k]) if self.hands.open()[1 - k] => self.hands.todo.push_front((i, hands::To::Hand(1 - k))),
                        (_, true, ..) => self.said = "their hands are full now".into(),
                        _ => {}
                    }
                    next = Some(Do::Nothing);
                } else if arrived {
                    next = Some(match *then {
                        Thing::Item(i) if *drag => {
                            let g = self.drag(s, &l, i, with);
                            if g.is_some() {
                                self.deeds.push(Deed::Hold);
                            }
                            self.log.push(if g.is_some() { format!("drags the {}", hands::name(s, i)) } else { "cannot get a grip on it".into() });
                            grabs = g.map(Box::new);
                            Do::Nothing
                        }
                        Thing::Grown(_) => Do::Nothing,
                        Thing::Fixed(_) => {
                            let g = self.hold_on(s, &l);
                            if g.is_some() {
                                self.deeds.push(Deed::Hold);
                            }
                            self.log.push(if g.is_some() { "holds on".into() } else { "nothing to hold on to".into() });
                            grabs = g.map(Box::new);
                            Do::Nothing
                        }
                        Thing::Item(i) => {
                            let t0 = std::time::Instant::now();
                            let mut r = self.reach(s, &l, i, *put, with);
                            r.me = (me, way);
                            let b = r.bend;
                            self.log.push(format!("{} {}: {:.2} m off, sinks {:.0} cm, pelvis {:.0}, back {:.0}, turns {:.0}, leans {:.0} degrees, heels {:.0} cm, {:.2} s; planned in {:.1} ms", if r.put { "puts down" } else { "takes" }, s.stage.items[i].kind.name, me.distance(v2(r.spot.p)), b[0] * 100.0, b[3].to_degrees(), b[4].to_degrees(), b[5].to_degrees(), b[6].to_degrees(), b[7] * 100.0, r.down + r.up, t0.elapsed().as_secs_f32() * 1000.0));
                            Do::Reach(Box::new(r))
                        }
                        Thing::Door => {
                            let mut o = self.open(s, &l);
                            o.me = (me, way);
                            self.log.push(format!("{} the door with the {} hand", if o.side > 0.0 { "pushes" } else { "pulls" }, ["left", "right"][o.s]));
                            Do::Door(Box::new(o))
                        }
                    });
                } else if *left < 0.0 {
                    self.log.push(format!("did not get there: {:.2} m, {:.0} degrees", near, turned.to_degrees()));
                    self.said = "cannot get to it from here".into();
                    next = Some(Do::Nothing);
                }
            }
            Do::Reach(r) => {
                r.t += dt;
                const GRIP: f32 = 0.13;
                let it = s.stage.items[r.h.item];
                let (t1, t2) = (r.down, r.down + GRIP);
                if r.snatch && r.t < t1 {
                    // the hand is there when they come past it, however fast that is
                    let left = ((v2(r.spot.p) - me).dot(dir(way)) - 0.36).max(0.0) / mover.speed().max(0.6);
                    r.t = (r.t - dt + dt * ((t1 - r.t) / left.max(dt)).clamp(0.55, 1.9)).max(0.0);
                }
                if r.snatch && r.t < t2 {
                    let to: Vec<(usize, Vec3)> = r.h.hands.iter().map(|(k, h)| (*k, r.spot.of(h).p)).collect();
                    let b = l.reach(&to, [0, 1].map(|k| l.joint("foot", k)), &z, Some(&r.bend));
                    let k = 1.0 - (-dt * 18.0).exp();
                    for i in 0..7 {
                        r.bend[i] += (b[i] - r.bend[i]) * k;
                    }
                }
                if r.t < t2 + r.up * OFF && !r.snatch {
                    let k = 1.0 - (-dt * 10.0).exp();
                    mover.glide((r.me.0 - me) * k, wrap(r.me.1 - way) * k);
                }
                let low = upto(r.t, 0.0, t1 * 0.96) * (1.0 - upto(r.t, t2 + r.up * 0.04, t2 + r.up)); // the body starts before the hand and comes back slower
                bend = r.bend.map(|b| b * low);
                if let (Some(b), Some(bank)) = (&mut r.body, &s.bank) {
                    let w = takes::Show { rig: &s.rig, d: &s.d, r: &s.rest, b: bank, clock: s.clock, wide: s.wide };
                    let (p, f) = b.pose(&w, &l, feet, r.t, t1, t2, r.up);
                    feet = f;
                    l = Limbs::new(&s.rig, &s.d, &s.rest, p, way);
                    posed = true;
                } else if let Some(k) = r.step {
                    // one foot back, and back again: in the air only while it moves
                    let (u, v) = (((r.t - 0.04) / (t1 * 0.62)).clamp(0.0, 1.0), ((r.t - t2 - r.up * 0.30) / (r.up * 0.62)).clamp(0.0, 1.0));
                    let lift = (std::f32::consts::PI * u).sin().max((std::f32::consts::PI * v).sin()).max(0.0);
                    steps[k] = l.face() * Vec3::new([0.02, -0.02][k], 0.055 * lift, -0.24 * upto(u, 0.16, 0.86) * (1.0 - upto(v, 0.16, 0.86)));
                }
                see = Some(r.spot.p);
                let (rest, wrists) = self.rest(&l, &it, &r.h);
                let up; // 0 down there .. 1 where it is carried
                let thing = if r.put {
                    let k = upto(r.t, 0.06, t1);
                    up = 1.0 - k;
                    rests = Some((rest, 1.0 - k));
                    let mut p = rest.mix(&r.spot, k);
                    p.p += Vec3::Y * 0.05 * (std::f32::consts::PI * k).sin() + r.from * (1.0 - upto(r.t, t1 * 0.75, t1)) * upto(r.t, t1 * 0.4, t1 * 0.75);
                    if r.t < t1 { p } else { r.spot }
                } else {
                    let k = upto(r.t, t2, t2 + r.up);
                    up = k;
                    rests = Some((rest, k));
                    let mut p = r.spot.mix(&rest, k);
                    p.p += (Vec3::Y * 0.07 + r.from * 0.3) * (std::f32::consts::PI * k.sqrt()).sin();
                    p
                };
                let holding = if r.put { r.t < t1 + GRIP * 0.4 } else { r.t >= t2 };
                for (k, mut w) in Act::on_the_way(&it, &r.h, &r.spot, &thing, &wrists, up) {
                    let (how, shut);
                    if r.put {
                        w.p += r.from * upto(r.t, t2, t2 + r.up * 0.35);
                        // (from wherever the arm had it until now)
                        let had = self.hands.carry[k].clamp(0.0, 1.0);
                        (how, shut) = ((had + (1.0 - had) * upto(r.t, 0.0, 0.18)) * (1.0 - upto(r.t, t2, t2 + r.up * 0.85)), 1.0 - upto(r.t, t1, t2 + 0.05));
                    } else {
                        let come = (r.t / t1).clamp(0.0, 1.0);
                        w.p += r.from * (1.0 - upto(come, 0.62, 1.0));
                        // (the recorded hand goes there by itself, and is led the last part of the way)
                        (how, shut) = (if r.body.is_some() { upto(come, 0.22, 0.94) } else { upto(come, 0.06, 0.90) }, upto(r.t, t1 - 0.05, t2));
                    }
                    let open = if r.h.hands.len() == 2 { OPEN.mix(&FLAT, 0.6) } else { OPEN };
                    hand[k] = (w, how, open.mix(&r.h.shape[k], shut), how.max(shut));
                }
                let it = &mut s.stage.items[r.h.item];
                if !r.put && r.t < t2 && it.loose() {
                    // a foot or a knee does not push it away from the hand that comes for it
                    (it.at, it.rot, it.v) = (r.spot.p, r.spot.q, Vec3::ZERO);
                }
                if holding {
                    (it.at, it.rot, it.place, it.still, it.v) = (thing.p, thing.q, Place::Hand, false, Vec3::ZERO);
                } else if r.put && it.held() {
                    (it.at, it.rot, it.place, it.v) = (r.spot.p, r.spot.q, Place::Loose, Vec3::ZERO);
                    self.hands.held[r.h.hands[0].0] = None;
                    self.deeds.push(Deed::Set(it.kind.kg));
                }
                let slot = r.h.hands[0].0;
                if !r.put && r.t >= t2 && self.hands.held[slot].is_none() {
                    self.hands.held[slot] = Some(r.h.clone());
                    self.deeds.push(Deed::Take(it.kind.kg));
                }
                if r.t > t2 + r.up * 0.5 {
                    see = None;
                }
                if r.t >= t2 + r.up {
                    // (what hangs in an arm goes over into the swing by itself)
                    r.h.hands.iter().for_each(|h| self.hands.carry[h.0] = !r.put as i32 as f32);
                    next = Some(Do::Nothing);
                }
            }
            Do::Door(o) => {
                o.t += dt;
                if o.t < if o.side > 0.0 { PUSH } else { 0.92 } {
                    let k = 1.0 - (-dt * 10.0).exp();
                    mover.glide((o.me.0 - me) * k, wrap(o.me.1 - way) * k);
                }
                let d = &mut s.stage.door;
                let (t1, t2) = (0.58, 0.72);
                let (p, _) = d.grip(o.side);
                if o.off <= 0.0 {
                    d.held = o.t > t1;
                    see = Some(if o.t < t2 + 0.2 { p } else { p + v3(d.away * o.side, 0.35) * 1.2 });
                    let was = d.angle;
                    let to = if o.side > 0.0 {
                        // ahead of the body that walks into it
                        let rel = me - d.hinge;
                        (rel.dot(d.away) + 0.56).atan2(rel.dot(d.along).max(0.30)).clamp(0.0, 1.35).min(1.35 * upto(o.t, t2 + 0.1, t2 + 0.9)).max(0.34 * upto(o.t, t2 + 0.18, t2 + 0.75))
                    } else {
                        1.12 * upto(o.t, t2 + 0.18, t2 + 1.35)
                    };
                    // no farther than the arm reaches
                    let to = if o.side < 0.0 && o.last.p.distance(l.joint("upperarm01", o.s)) > z.arm * 1.04 && o.t < 3.0 { was } else { to };
                    d.lever = 0.66 * upto(o.t, t2, t2 + 0.24) * (1.0 - upto(d.angle, 0.25, 0.6));
                    d.angle = was + (to - was).max(0.0) * (1.0 - (-dt * 16.0).exp());
                    if dt > 0.0 {
                        d.speed = (d.angle - was) / dt;
                    }
                    let mut h = Act::lever(d, o.side).of(&o.hand);
                    let far = h.p.distance(l.joint("upperarm01", o.s)) / z.arm;
                    o.last = h;
                    let w = upto(o.t, 0.04, t1);
                    h.p += v3(d.face() * o.side, 0.02) * 0.07 * (1.0 - upto(o.t, t1 * 0.6, t1));
                    hand[o.s] = (h, w, OPEN.mix(&o.shape, upto(o.t, t1 - 0.05, t2)), w);
                    bend = o.bend.map(|b| b * upto(o.t, 0.0, t1) * (1.0 - upto(d.angle, 0.15, 0.7)));
                    if d.angle > 1.04 || (o.t > t2 + 0.5 && far > 1.15) {
                        o.off = 1e-4;
                        d.held = false;
                        d.speed = d.speed.max(1.35);
                        self.log.push(format!("lets go of the door at {:.0} degrees, arm {:.0}% stretched", d.angle.to_degrees(), far * 100.0));
                    }
                } else {
                    o.off += dt;
                    let k = 1.0 - upto(o.off, 0.0, 0.45);
                    hand[o.s] = (o.last, k, OPEN, k);
                    bend = o.bend.map(|b| b * k * (1.0 - upto(d.angle, 0.15, 0.7)));
                    let z = (me - d.hinge).dot(d.away);
                    if (o.off > 0.45 && (o.side < 0.0 || z > 0.80)) || o.off > 4.0 {
                        next = Some(Do::Nothing);
                    }
                }
            }
            Do::Climb(c) => {
                if c.t == 0.0 {
                    // from where everything is at this very moment
                    if let Some(o) = &self.shown {
                        let id = |n: &str| s.d.bone(n);
                        c.hips[0].1 = (o.t[id("upperleg01.L")] + o.t[id("upperleg01.R")]) * 0.5;
                        for (l, n) in c.limbs.iter_mut().zip(["wrist.L", "wrist.R", "foot.L", "foot.R"]) {
                            if let Some(q) = l.first_mut() {
                                q.at = At::new(o.t[id(n)], o.r[id(n)]);
                            }
                        }
                    }
                }
                if c.t == 0.0 && c.run == 0.0 {
                    // the recorded person already waits where this ends
                    mover.put(c.end, c.way, Vec2::ZERO);
                    // it has no running legs to lend any more
                    c.limbs.iter_mut().flatten().filter(|q| q.kind == 8).for_each(|q| q.kind = 0);
                    if let Some(b) = &s.bank {
                        mover.stand(b);
                    }
                }
                c.t += dt;
                haste = 0.6;
                if c.t < c.long * 0.55 && c.run == 0.0 {
                    see = Some(c.edge);
                }
            }
        }

        // ---- the body
        self.touch = [None; 4];
        let climb = if let Do::Climb(c) = &doing { Some(c.clone()) } else { None };
        let climbed = climb.is_some() || matches!(&doing, Do::Move(_));
        if let Some(c) = climb {
            let end = c.t >= c.long;
            let w = 1.0 - upto(c.t, c.long, c.long + c.fade);
            let (hips, lean) = c.at(c.t);
            let hips = if end { hips + c.v1 * (c.t - c.long) } else { hips };
            // where they stand in the end: the recorded person, on top
            let on = if c.run > 0.0 { c.low + (c.top - c.low) * ((hips.y - c.hips[0].1.y) / (c.top - c.low)).clamp(0.0, 1.0) } else { c.top };
            l.wall = if c.run > 0.0 { None } else { Some((c.edge, v3(-dir(c.way), 0.0), c.top)) };
            l.lift(Vec3::Y * (on - self.high));
            (self.high, self.vy, self.foot) = (on, 0.0, [on; 2]);
            if c.run > 0.0 {
                // the recorded run goes on underneath, where the body is
                mover.shove(v2(hips - l.hips()));
                mover.loose();
                let d = hips - l.hips();
                l.lift(Vec3::new(d.x, 0.0, d.z));
            }
            let stand = twin(&l.pose);
            let homes: [(At, Quat); 2] = [0, 1].map(|k| (At::new(l.joint("foot", k), l.held("foot", k)), l.held("toe3-1", k)));
            let begin = upto(c.t, 0.0, 0.14); // pelvis and back come from how they were
            l.trunk(hips, c.way, lean[0], lean[1], lean[2]);
            if let (true, Some(o)) = (begin < 1.0, if c.run > 0.0 { Some(&stand) } else { self.shown.as_ref() }) {
                l.blend(o, begin);
                l.seat(hips, l.turn("root"));
            }
            // arms too short for their hold pull the body along
            let grips: [(At, f32, u8); 2] = [0, 1].map(|k| c.limb(k, c.t, &At::default()));
            let mut pull = Vec3::ZERO;
            for (k, g) in grips.iter().enumerate() {
                if g.2 > 0 && g.1 > 0.98 {
                    let v = g.0.p - l.joint("upperarm01", k);
                    pull += v.normalize_or_zero() * (v.length() - z.arm * 1.03).clamp(0.0, 0.25) * 0.5 * c.firm(k, c.t);
                    self.touch[k] = Some(g.0.p);
                }
            }
            l.lift(pull);
            if w < 1.0 {
                l.blend(&stand, w);
            }
            for k in 0..2 {
                let (f, u, _) = c.limb(2 + k, c.t, &homes[k].0);
                let home = homes[k].0;
                let mut f = home.mix(&f, if c.run > 0.0 { u.min(w) } else { u });
                if c.run > 0.0 {
                    // toes over the edge, not through it
                    let inn = (f.p - c.edge).dot(v3(dir(c.way), 0.0));
                    // the one that is in the air already starts sooner
                    let (from, over) = if c.limbs[2 + k].first().is_some_and(|q| q.at.p.y > c.low + 0.25) { (1.30, 1.05) } else { (0.95, 0.77) };
                    f.p.y = f.p.y.max(c.low + (c.top + z.ankle - c.low) * smooth((inn + from) / over));
                }
                // the knee stays before the leg, however high that goes; close to the wall it has to go out to the side
                let d = Quat::from_rotation_y(-c.way) * (f.p - l.joint("upperleg01", k)).normalize_or(-Vec3::Y);
                let tight = if c.run > 0.0 { 0.0 } else { upto(c.top + 0.50 - l.hips().y, 0.0, 0.30) * upto(f.p.y, c.top - 0.50, c.top - 0.10) };
                let front = Quat::from_rotation_y(c.way) * Vec3::new([1.0, -1.0][k] * (0.30 + 0.80 * tight), d.z + 0.10, -d.y + 0.10);
                let hip = l.joint("upperleg01", k);
                if c.t <= dt * 1.5 {
                    let o = self.shown.as_ref().unwrap_or(&l.pose);
                    let at = |n: [&str; 2]| o.t[s.d.bone(n[k])];
                    self.kneel[k] = (at(["lowerleg01.L", "lowerleg01.R"]) - at(["upperleg01.L", "upperleg01.R"])).reject_from((at(["foot.L", "foot.R"]) - at(["upperleg01.L", "upperleg01.R"])).normalize_or(-Vec3::Y)).normalize_or(front);
                }
                let front = if c.run > 0.0 { front } else { swing(&mut self.kneel[k], f.p - hip, front, dt) };
                let toes = homes[k].1.slerp(f.q, ((f.q.angle_between(homes[k].0.q) - 0.02) / 0.15).clamp(0.0, 1.0));
                l.leg(k, f.p, f.q, toes, front, if c.run > 0.0 { w.min(begin) } else { w });
                self.touch[2 + k] = if c.limbs[2 + k].iter().any(|q| q.kind < 8 && q.on <= c.t && c.t <= q.off) { Some(f.p) } else { None };
            }
            let over = Hand { c: [[0.2, 0.2, 0.1], [1.30, 0.22, 0.08], [1.32, 0.22, 0.08], [1.32, 0.22, 0.08], [1.30, 0.24, 0.10]], thumb: 0.1 };
            for (k, g) in grips.iter().enumerate() {
                hand[k] = (g.0, g.1 * w, [OPEN, FLAT, over][g.2 as usize], g.1 * w * 0.9);
            }
            let up = l.hips().y - z.hip;
            self.up = up + (1.0 - w) * (self.high - up);
            if end && w <= 0.0 {
                next = Some(Do::Nothing);
            }
        } else if let (Do::Move(m), Some(b)) = (&mut doing, &s.bank) {
            let n = m.step(b, mover.scale(), dt);
            let at = n.at;
            self.high = if n.up > 0.46 { m.top } else { m.low };
            let root = s.d.bone("root");
            let base = v3(at, m.low + n.lift);
            let still = |f: f32, at: Vec3| {
                let mut p = s.rig.still(&s.d, &s.rest, b, f, m.way, s.clock, s.wide);
                p.t.iter_mut().for_each(|t| *t += at);
                p
            };
            let mut p = still(n.frame, base);
            if let (true, Some(o)) = (m.fresh, &self.shown) {
                let i = s.d.bone("foot.R");
                m.foot = (o.t[i], self.before.as_ref().map_or(Vec3::ZERO, |b| (o.t[i] - b.t[i]) / dt.max(1e-3)).clamp_length_max(8.0));
            }
            if let (true, Some(o)) = (std::mem::take(&mut m.fresh), &self.shown) {
                let old = still(n.frame - dt * 30.0, base - v3(dir(m.way), 0.0) * m.v * dt);
                self.soft = Some(Soft::new(root, [self.before.as_ref().unwrap_or(o), o], [&old, &p], dt, 0.065));
            }
            if !self.soft.as_mut().is_some_and(|q| q.put(&s.d, &s.rest, &mut p, dt)) {
                self.soft = None;
            }
            l = Limbs::new(&s.rig, &s.d, &s.rest, p, m.way);
            let ahead = v3(dir(m.way), 0.0);
            // a ledge higher or lower than the recorded one: the body goes up by the difference while it is in between; a foot or hand that is
            // up there before that, or down here after it, is moved by what is missing
            let fix = m.ledge.map(|e| {
                let (rest, (feet, hands)) = (m.top - m.low - e.high * mover.scale(), b.heights(n.frame));
                let up = |y: f32| rest * (smooth((y / e.high - 0.3) / 0.4) - n.part);
                (feet.map(|y| up(y - 0.0895)), hands.map(|y| up(y)), e.hands.1 > 0.0, feet.map(|y| smooth((y - 0.0895 - 0.04) / 0.08)))
            });
            for k in 0..2 {
                if let Some((feet, hands, on, loose)) = fix {
                    // a foot in the air goes over the edge, not through it
                    let (f, q, t) = (l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k));
                    let (ball, tip) = (l.joint("toe3-1", k), l.joint("toe3-1", k) + q * Vec3::Z * 0.07);
                    // how deep the front of the foot is in the thing, from its face and from its top; out the shorter way
                    let (deep, under) = ((tip - m.edge).dot(ahead), m.top + 0.016 - ball.y.min(tip.y));
                    let mut by = Vec3::Y * feet[k];
                    if deep > 0.0 && under > 0.0 && m.top > m.low + 0.1 {
                        let w = smooth((deep - under) / 0.05 + 0.5);
                        by += (-ahead * deep * (1.0 - w) + Vec3::Y * (under - feet[k]).max(0.0) * w) * loose[k].max(w);
                    } else if deep <= 0.0 {
                        // and not into the floor below either, whatever the picture before fades from
                        by.y = by.y.max(m.low + 0.016 - ball.y).max(m.low + z.ankle * 0.55 - f.y);
                    }
                    if by.length() > 1e-4 {
                        l.leg(k, f + by, q, t, ahead, 0.0);
                    }
                    if on && n.hold > 0.0 && hands[k].abs() > 1e-4 && self.hands.open()[k] {
                        let (sho, elb, wri) = (l.joint("upperarm01", k), l.joint("lowerarm01", k), l.joint("wrist", k));
                        hand[k] = (At::new(wri + Vec3::Y * hands[k], l.held("wrist", k)), n.hold, OPEN, 0.0);
                        hand_poles[k] = Some((elb - sho).reject_from((wri - sho).normalize_or(Vec3::Y)).normalize_or(-ahead));
                    }
                    continue;
                }
                // hands and feet that were on the floor stay on it
                let f = l.joint("foot", k);
                let (q, t) = (l.held("foot", k), l.held("toe3-1", k));
                {
                    // over the edge, not through it; the right one then stands there
                    let inn = (f - m.edge).dot(ahead);
                    let high = m.low + (m.top + z.ankle - m.low) * smooth((inn + 0.66) / 0.44);
                    let w = if k == 0 { n.late } else { 1.0 };
                    let mut to = Vec3::new(f.x, f.y + (high - f.y).max(0.0) * w, f.z);
                    let (mut foot, mut flat) = (q, 0.0);
                    if k == 1 && n.stand > 0.0 {
                        let side = v3(left(dir(m.way)), 0.0);
                        let on = m.edge + ahead * Move::step_on(mover.scale()) - side * 0.11 + Vec3::Y * z.ankle;
                        let (p, u) = m.swing(on);
                        flat = n.stand * smooth(u);
                        to = to.lerp(p, n.stand);
                        // a leg folds only so far: on its way past the hips the foot swings out to the side
                        let (d, out) = (to - l.joint("upperleg01", k), (-side * 0.85 - Vec3::Y * 0.5).normalize());
                        let (r, along) = (z.leg * 0.44, d.dot(out));
                        if d.length() < r {
                            to += out * ((along * along + r * r - d.length_squared()).sqrt() - along);
                        }
                        foot = q.slerp(Quat::from_rotation_y(m.way - 0.05), flat * 0.9);
                    }
                    let line = (to - l.joint("upperleg01", k)).normalize_or(-Vec3::Y);
                    let knee = ahead * (0.15 - line.y) + Vec3::Y * (line.dot(ahead) + 0.15) - v3(left(dir(m.way)), 0.0) * 0.45;
                    l.leg(k, to, foot, t.slerp(foot, flat), knee, if k == 1 { n.stand * upto(m.t, 0.0, 0.10) } else { 0.0 });
                }
                let (sho, elb, wri) = (l.joint("upperarm01", k), l.joint("lowerarm01", k), l.joint("wrist", k));
                let pole = (elb - sho).reject_from((wri - sho).normalize_or(Vec3::Y)).normalize_or(-ahead);
                if k == 0 && n.hold > 0.0 {
                    let side = v3(left(dir(m.way)), 0.0);
                    let q = l.hand(0, (ahead * 0.96 + side * 0.20 - Vec3::Y * 0.06).normalize(), -Vec3::Y);
                    let on = m.edge + side * 0.24 + ahead * 0.09 + Vec3::Y * 0.016;
                    hand[0] = (At::new(on - q * l.in_hand(0, 0.55, 0.0), q), n.hold, FLAT, n.hold);
                    hand_poles[0] = Some(pole);
                }
            }
            (self.foot, self.vy, self.sunk, self.dip) = ([self.high; 2], 0.0, 0.0, (0.0, 0.0));
            let goal = m.low + (m.top - m.low) * smooth(n.up);
            self.up += (goal - self.up) * (1.0 - (-dt * 18.0).exp());
            haste = 0.6;
            see = Some(v3(at, self.high + 0.9) + ahead * 4.0);
            mover.put(at, m.way, dir(m.way) * m.v);
            if n.over {
                self.log.push(format!("on again at {:.1} m/s after {:.2} s", m.v, m.t));
                match m.ledge {
                    // standing and walking go on from this very pose, up there
                    Some(e) => {
                        // shoulders are recorded twisted another way than in walking: the pictures are blended as drawn, not joint by joint
                        // the walker stands where the hips have come to be, not where the recording set out for
                        mover.put(v2((l.joint("upperleg01", 0) + l.joint("upperleg01", 1)) * 0.5), m.way, dir(m.way) * m.v);
                        mover.take_over(n.frame, e.high, true);
                        (self.given, self.raw) = (true, None); // what the walker showed until now was somewhere else in its recordings
                        // and the feet stay where they stand up there
                        self.stay = [0, 1].map(|k| Some((l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k))));
                    }
                    None => {
                        mover.take_over(n.frame, 0.0, true);
                        (self.given, self.raw) = (true, None);
                    }
                }
                next = Some(Do::Nothing);
            }
        } else if let (Do::Jump(j), Some(b)) = (&mut doing, &s.bank) {
            // the recorded jump, where they are and as high as they are: its lowest foot is at the height the fall has by now
            let f = j.bank_frame(b);
            let (k, way) = (mover.scale(), mover.facing());
            let still = |f: f32, at: Vec3| {
                let mut p = s.rig.still(&s.d, &s.rest, b, f, way, s.clock, s.wide);
                p.t.iter_mut().for_each(|t| *t += at);
                p
            };
            let base = v3(mover.place(), self.high - k * b.low(f));
            let mut p = still(f, base);
            if let (true, Some(o)) = (std::mem::take(&mut j.fresh), &self.shown) {
                let old = still(f - dt * 30.0, base - v3(mover.velocity(), 0.0) * dt);
                self.soft = Some(Soft::new(s.d.bone("root"), [self.before.as_ref().unwrap_or(o), o], [&old, &p], dt, 0.07));
            }
            if !self.soft.as_mut().is_some_and(|q| q.put(&s.d, &s.rest, &mut p, dt)) {
                self.soft = None;
            }
            l = Limbs::new(&s.rig, &s.d, &s.rest, p, way);
            // a foot that stands stays where it stands: where it was when they went down for the jump, where it touched down after it
            let (ankles, floor) = (b.heights(f).0, b.low(f));
            for k in 0..2 {
                // until the ball of it leaves the floor, not only the heel
                let down = !self.air && (ankles[k] < floor + 0.0895 + 0.04 || b.clip_foot(f as usize) >> k & 1 == 1);
                let ball = v2(l.joint("toe3-1", k));
                j.pin[k] = match (down, j.pin[k]) {
                    (false, _) => None,
                    (true, Some(p)) => Some(p),
                    (true, None) if j.phase == JumpPhase::Load && j.kind == JumpKind::Stand && j.t <= dt * 1.5 => Some(self.shown.as_ref().map_or(ball, |o| v2(o.t[s.d.bone(["toe3-1.L", "toe3-1.R"][k])]))),
                    (true, None) => Some(ball + j.slip[k]),
                };
                match j.pin[k] {
                    Some(p) => j.slip[k] = (p - ball).clamp_length_max(0.45),
                    None => j.slip[k] *= (-dt / 0.05).exp(),
                }
                if j.slip[k].length() > 1e-4 {
                    let (a, q, t) = (l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k));
                    l.leg(k, a + v3(j.slip[k], 0.0), q, t, v3(dir(way), 0.0), 0.0);
                }
            }
            // On a slope every foot stands on its own ground, as steep as that is, not on the level under the hips; in the air it is ready for
            // that shortly before. The hips come down until the lower foot gets there, and farther where they came down hard
            let level = if self.air { (1.0 - j.air_t / 0.14).max(1.0 - self.lands.map_or(1.0, |l| l.t) / 0.20).clamp(0.0, 1.0) } else { 1.0 };
            let level = if s.stage.world_mode && j.onto.is_none() { smooth(level) } else { 0.0 };
            let mut own = [0.0f32; 2]; // how much higher the ground of each foot is than that under the hips
            {
                let legs = [0, 1].map(|k| (l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k)));
                let mut need = 0.0f32;
                for k in 0..2 {
                    let on = |p: Vec3| { let y = s.stage.ground(v2(p), under, 0.48) - under; if y < -0.60 { 0.0 } else { y } };
                    own[k] = if level > 0.0 { on(l.joint("toe3-1", k)).max(on(legs[k].0)) * level } else { 0.0 };
                    let d = legs[k].0 + Vec3::Y * own[k] - l.joint("upperleg01", k);
                    let most = z.leg * 0.985;
                    let near = 1.0 - upto(legs[k].0.y - self.high - z.ankle, 0.05, 0.25);
                    need = need.max((-d.y - (most * most - d.x * d.x - d.z * d.z).max(0.0).sqrt()) * near);
                }
                self.sunk += (need.clamp(0.0, 0.26) * level - self.sunk) * (1.0 - (-dt / 0.035).exp());
                // (never down onto the ground, however hard that was)
                let hips = (l.joint("upperleg01", 0).y + l.joint("upperleg01", 1).y) * 0.5 - self.high;
                let sink = (self.sunk + if self.air { 0.0 } else { (-self.dip.0).max(0.0) }).min((hips - z.leg * 0.52).max(0.0));
                if sink > 5e-4 || own[0].abs() + own[1].abs() > 1e-3 {
                    l.lift(Vec3::Y * -sink);
                    for (k, (f, q, t)) in legs.into_iter().enumerate() {
                        let n = crate::world::terrain_normal(f.x, f.z);
                        let near = level * (1.0 - upto(f.y - self.high - z.ankle, 0.025, 0.15));
                        let (axis, ang) = Quat::from_rotation_arc(Vec3::Y, n).to_axis_angle();
                        let tilt = if n.y < 0.9995 { Quat::from_axis_angle(axis, ang.min(0.50) * near) } else { Quat::IDENTITY };
                        l.leg(k, f + Vec3::Y * (own[k] + z.ball * 0.30 * (1.0 - n.y) * near), tilt * q, tilt * t, v3(dir(way), 0.0), 0.0);
                    }
                }
            }
            // falling off something, a foot that is still over it stays on it: the leg folds until the edge is behind
            for k in 0..2 {
                let (f, ball) = (l.joint("foot", k), l.joint("toe3-1", k));
                let heel = f + l.held("foot", k) * Vec3::new(0.0, 0.0, -0.07);
                let g = if self.air && j.over.is_none() { s.stage.top(v2(f), j.ground0 + 0.02).max(s.stage.top(v2(ball), j.ground0 + 0.02)).max(s.stage.top(v2(heel), j.ground0 + 0.02)) } else { f32::MIN };
                let need = (g + 0.035 - ball.y).max(g + z.ankle + 0.01 - f.y).max(0.0);
                // once the edge is above the foot, the foot comes out from over it towards the body
                let mut aside = Vec2::ZERO;
                if need > 0.10 {
                    let hip = v2(l.joint("upperleg01", k));
                    let free = |by: Vec2| s.stage.top(v2(f) + by, j.ground0 + 0.02) < f.y - z.ankle && s.stage.top(v2(ball) + by, j.ground0 + 0.02) < ball.y - 0.03 && s.stage.top(v2(heel) + by, j.ground0 + 0.02) < f.y - z.ankle;
                    aside = (1..=12).map(|i| (hip - v2(f).lerp(v2(ball), 0.5)) * (i as f32 / 12.0) * 1.2).find(|by| free(*by)).unwrap_or(Vec2::ZERO);
                }
                let mut up = if aside == Vec2::ZERO { need.min(0.30) } else { 0.0 };
                // a leap into a hill: the hill comes up to the foot, above the ground they left, long before they are about to land
                if self.air && s.stage.world_mode {
                    let hill = [f, ball, heel].map(|p| crate::world::terrain_h(p.x, p.z));
                    up = up.max((hill[1] + 0.035 - ball.y).max(hill[0].max(hill[2]) + z.ankle + 0.01 - f.y).min(0.60));
                }
                if let (Some(o), true) = (&j.over, self.air || j.phase == JumpPhase::Load && j.pin[k].is_none()) {
                    // over a stick they fold early and come down late
                    let off = ((v2(f.lerp(ball, 0.5)) - o.mid).dot(o.way).abs() - o.half - 0.06).max(0.0);
                    let w = (1.0 - smooth(off / (0.30 + 0.09 * j.came.length()))) * if self.air { smooth(j.air_t / 0.10).max((self.clear[k] / 0.2).min(1.0)) } else { 1.0 };
                    up = (o.top + 0.05 - ball.y).max(o.top + 0.05 + z.ankle * 0.8 - f.y).clamp(0.0, 0.36) * w;
                    if !self.air {
                        up = up.min(self.clear[k] + 4.0 * dt);
                    }
                }
                self.clear[k] = up.max(self.clear[k] * (-dt / 0.06).exp());
                self.aside[k] += (aside - self.aside[k]) * (1.0 - (-dt / 0.03).exp());
                // on the ground no foot is under it, whatever the picture before fades from
                let pen = if self.air { 0.0 } else { (self.high + own[k] + 0.016 - ball.y).max(self.high + own[k] + z.ankle * 0.55 - f.y).max(0.0) };
                // nor into a wall they fall against
                let tip = v2(ball + l.held("foot", k) * Vec3::Z * 0.07) + self.aside[k];
                let wall = s.stage.foot_out(tip, f.y - z.ankle, mover.place());
                let by = v3(self.aside[k] + wall, self.clear[k].max(pen));
                if by.length() > 1e-3 {
                    let (q, t) = (l.held("foot", k), l.held("toe3-1", k));
                    l.leg(k, f + by, q, t, v3(dir(way), 0.0), 0.0);
                }
            }
            self.foot = own.map(|y| self.high + y);
            self.up += (self.high.min(under.max(j.ground0)) - self.up) * (1.0 - (-dt * 18.0).exp());
        } else {
            let dip = (-self.dip.0).max(0.0);
            bend[0] += dip;
            bend[3] += dip * 0.9;
            bend[4] += dip * 0.7;
            let idle = matches!(doing, Do::Nothing);
            self.holding(&mut s.stage, s.c.traits, &l, &mover, idle, &mut hand, &mut bend, &mut see, dt);
            // against what weighs in the arms: back with it before the belly, away from it at the side
            let heft = if matches!(doing, Do::Reach(_)) { [0.0; 2] } else { self.hands.weighs(&s.c.traits, &s.stage.items) };
            for i in 0..2 {
                self.hands.heft[i] += (heft[i] - self.hands.heft[i]) * (1.0 - (-dt * 5.0).exp());
            }
            bend[4] -= self.hands.heft[0];
            bend[6] += self.hands.heft[1];
            // no hand free for the door: the shoulder first, and the weight behind it
            let d = &s.stage.door;
            let past = me - d.hinge;
            let ahead = past.dot(d.away).abs();
            let to = v2(d.grip(past.dot(d.face()).signum()).0) - me;
            let shut = d.angle.abs() < 1.0 && ahead < 0.95 && to.length() < 1.2 && (-0.1..1.05).contains(&past.dot(d.along)) && to.dot(dir(way)) > 0.0;
            let on = shut && idle && !self.hands.open().contains(&true) && self.keys.dot(to.normalize_or_zero()) > 0.3;
            if on && self.ram.0 < 0.02 {
                self.ram.1 = if left(dir(way)).dot(to) > 0.0 { 1.0 } else { -1.0 };
            }
            self.ram.0 += (on as i32 as f32 - self.ram.0) * (1.0 - (-dt * if on { 9.0 } else { 4.5 }).exp());
            if self.ram.0 > 1e-3 {
                let k = self.ram.0;
                bend[5] -= 0.62 * self.ram.1 * k;
                bend[3] += 0.10 * k;
                bend[4] += 0.12 * k;
                bend[6] += 0.12 * self.ram.1 * k;
            }
            if let Some(t) = self.hands.push {
                let k = hands::thrust(t);
                // out of the hips and the legs, not only with the arms
                bend[0] += 0.035 * k;
                bend[2] += 0.055 * k;
                bend[3] += 0.16 * k;
                bend[4] += 0.10 * k;
            }
            // natural uphill forward lean / downhill upright braking lean on forest terrain
            if s.stage.world_mode && !self.air {
                let face_d = dir(way);
                let g_fwd = ((crate::world::terrain_h(me.x + face_d.x * 0.45, me.y + face_d.y * 0.45)
                    - crate::world::terrain_h(me.x - face_d.x * 0.45, me.y - face_d.y * 0.45))
                    / 0.90)
                    .clamp(-0.65, 0.65);
                let move_w = (mover.speed() / 2.2).clamp(0.0, 1.0);
                if g_fwd > 0.0 {
                    bend[3] += g_fwd * 0.22 * move_w;
                    bend[4] += g_fwd * 0.14 * move_w;
                } else {
                    bend[3] += g_fwd * 0.16 * move_w;
                    bend[4] += g_fwd * 0.10 * move_w;
                    bend[0] += (-g_fwd) * 0.05 * move_w;
                }
            }
            let active = posed || self.ledge.1 > 1e-3 || bend.iter().any(|b| b.abs() > 1e-5);
            if active {
                l.lean(&bend);
                l.lift(Vec3::Y * -self.ledge.1);
            }
            let f = l.face();
            let deep = (bend[0] / 0.35).clamp(0.0, 1.0);
            // the heel goes up about the ball
            let tip = |by: f32, foot: &mut (Vec3, Quat, Quat)| {
                let q = Quat::from_axis_angle(foot.1 * Vec3::X, (by / z.ball).clamp(0.0, 0.85).asin());
                let ball = foot.1 * Vec3::new(0.0, 0.0, z.ball);
                foot.0 += ball - q * ball;
                foot.1 = q * foot.1;
            };
            {
                for (k, foot) in feet.iter_mut().enumerate() {
                    foot.0 += steps[k];
                    let back = v2(steps[k]).length() * 0.22;
                    if bend[7] + back > 1e-4 {
                        tip(bend[7].max(back), foot);
                    }
                }
            }
            // hips come down until planted feet can be reached
            let mut need = 0.0f32;
            let spd = mover.speed();
            for (k, foot) in feet.iter().enumerate() {
                let d = foot.0 - l.joint("upperleg01", k);
                let most = z.leg * 0.990;
                let reach = -d.y - (most * most - d.x * d.x - d.z * d.z).max(0.0).sqrt();
                if s.stage.world_mode {
                    // only lower pelvis for feet actually near the ground so extended trailing running strides never slam her into a deep squat
                    let plant_w = 1.0 - upto(foot.0.y - self.foot[k] - z.ankle, 0.03, 0.15);
                    need = need.max(reach * plant_w);
                } else {
                    need = need.max(reach);
                }
            }
            let uneven = (self.foot[0] - self.foot[1]).abs() + (self.foot[0] - self.high).abs() + self.set[0].length() + self.set[1].length() + self.out[0].length() + self.out[1].length();
            let max_sunk = if s.stage.world_mode {
                let run_w = ((spd - 1.0) / 2.5).clamp(0.0, 1.0);
                0.24 * (1.0 - run_w) + 0.08 * run_w
            } else {
                0.30
            };
            let need = if active || uneven > 0.004 || self.air { need.clamp(0.0, max_sunk) } else { 0.0 };
            self.sunk += (need - self.sunk) * (1.0 - (-dt / 0.035).exp());
            let slope_ik = s.stage.world_mode && !self.air;
            if active || uneven > 0.0005 || self.sunk > 0.0005 || self.air || slope_ik {
                l.lift(Vec3::Y * -self.sunk);
                for k in 0..2 {
                    let front = f * Vec3::new([0.30, -0.30][k] * (0.5 + deep), 0.0, 1.0);
                    let w = (deep * 1.3).min(1.0);
                    let mut foot = feet[k];
                    if slope_ik {
                        // align planted sole pitch & roll cleanly with the hillside normal
                        let n = crate::world::terrain_normal(foot.0.x, foot.0.z);
                        let ground_w = 1.0 - upto(foot.0.y - self.foot[k] - z.ankle, 0.025, 0.15);
                        if ground_w > 1e-3 && n.y < 0.9995 {
                            let (axis, ang) = Quat::from_rotation_arc(Vec3::Y, n).to_axis_angle();
                            let tilt = Quat::from_axis_angle(axis, ang.min(0.50) * ground_w);
                            foot.1 = tilt * foot.1;
                            foot.2 = tilt * foot.2;
                            foot.0.y += z.ball * 0.30 * (1.0 - n.y) * ground_w;
                        }
                    }
                    if slope_ik {
                        // a leg folds only so far: nearer to the hip the foot goes down instead, or the knee would turn over
                        let d = foot.0 - l.joint("upperleg01", k);
                        let (least, flat) = (z.leg * 0.46, d.x.hypot(d.z));
                        let low = -(least * least - flat * flat).max(0.0).sqrt();
                        // (one that stands on the ground stays there, however deep they crouch)
                        let swings = upto(foot.0.y - self.foot[k] - z.ankle, 0.03, 0.15);
                        if flat < least && d.y > low {
                            foot.0.y += (low - d.y) * swings;
                        }
                    }
                    l.leg(k, foot.0, foot.1, foot.2, front, w);
                    // a shin only leans so far over the foot: in deep bends the heels leave the floor by themselves
                    {
                        let over = l.ankle_bend(k) - 0.62;
                        if over > 0.0 {
                            tip((over * 0.95).sin() * z.ball, &mut foot);
                            l.leg(k, foot.0, foot.1, foot.2, front, w);
                        }
                    }
                    self.touch[2 + k] = Some(foot.0);
                }
            }
            self.up += (self.high - self.up) * (1.0 - (-dt * 18.0).exp());
        }

        // ---- where they look
        self.notice(s, &l);
        let eye = l.eye();
        // (bent right over it the way to it turns round within a picture: the head does not)
        let mut to = see.map(|p| p - eye).map(|t| { let f = v3(dir(way), 0.0); t + f * (0.24 - t.dot(f)).max(0.0) });
        self.glance.1 += dt;
        if self.glance.0 != self.near {
            self.glance = (self.near, 0.0);
        }
        // lying there they look at nothing
        let lies = mover.down();
        to = to.filter(|_| !lies);
        if let (None, false, Some((c, f))) = (to, self.air || lies, self.cam) {
            let body = heading(l.turn("spine01"));
            let a = wrap(yaw_of(f) - body).abs();
            self.front = a > if self.front { 1.75 } else { 2.0 };
            let speed = mover.speed();
            if self.front {
                // somebody looks them in the face: they look back, not all the time
                if speed < 2.5 && (1.0..6.0).contains(&c.distance(eye)) && (s.clock / 4.6).fract() < 0.72 {
                    to = Some(c - eye);
                }
            } else if a < 1.55 || (a < 1.75 && self.turn > 0.0) {
                to = Some(f);
            }
            let a = wrap(yaw_of(f) - way).abs();
            self.turn = if a > 1.05 && !self.front && speed < 0.2 { self.turn + dt } else if a < 0.25 || self.front || speed > 0.5 { 0.0 } else { self.turn };
            // a first look at something new within reach
            if let (Some(t), true) = (self.near, (0.15..1.0).contains(&self.glance.1) && !self.front) {
                let p = where_is(&s.stage, t, me) - eye;
                if wrap(yaw_of(p) - body).abs() < 1.1 && p.length() < 2.4 {
                    to = Some(p);
                }
            }
        }
        if mover.speed() > 4.5 {
            to = to.map(|t| t.normalize() + v3(dir(way), 0.0) * 1.2);
        }
        if self.gaze.off(lies, dt) {
            self.gaze.step(&mut l, to, haste.max(if see.is_some() { 0.45 } else { 0.0 }), s.clock, dt);
        }

        // ---- what is carried
        let busy = if let Do::Reach(r) = &doing { Some(r.h.item) } else { None };
        if let (Some((was, k)), Do::Reach(r)) = (rests, &doing) {
            let go = self.rest(&l, &s.stage.items[r.h.item], &r.h).0.of(&was.back());
            for (i, _) in &r.h.hands {
                hand[*i].0 = hand[*i].0.mix(&go.of(&hand[*i].0), k);
            }
        }
        self.carrying(s, &l, mover.speed(), climbed, busy, &mut hand, dt);
        self.shoving(&mut s.stage, s.c.traits, s.place, &l, &mut hand, dt);
        // ---- arms, then what hangs on them
        for (k, h) in hand.iter().enumerate() {
            let pole = hand_poles[k].unwrap_or_else(|| l.elbow(k, l.path(k, h.0.p, h.1)));
            let sho = l.joint("upperarm01", k);
            let pole = if h.1 > 0.0 {
                swing(&mut self.bow[k], h.0.p - sho, pole, dt)
            } else {
                let (line, out) = (l.joint("wrist", k) - sho, l.joint("lowerarm01", k) - sho);
                let out = out.reject_from(line.normalize_or(-Vec3::Y));
                if out.length() > 0.015 {
                    self.bow[k] = out.normalize();
                }
                pole
            };
            // no hand is quicker than a hand, whatever two movements it is between
            let (mut p, mut q) = l.on_way(k, h.0.p, h.0.q, h.1);
            if let (Some((o, r)), true) = (self.wrist[k], h.1 > 0.0) {
                let f = Quat::from_rotation_y(way);
                let (now, turn) = (f.inverse() * (p - sho), f.inverse() * q);
                let (d, a) = (now - o, r.angle_between(turn));
                p = sho + f * (o + d.clamp_length_max(8.0 * dt));
                if a > 13.0 * dt {
                    q = f * r.slerp(turn, 13.0 * dt / a);
                }
            }
            l.arm_to(k, p, q, pole, h.1);
            {
                let f = Quat::from_rotation_y(-way);
                self.wrist[k] = Some((f * (l.joint("wrist", k) - l.joint("upperarm01", k)), f * l.held("wrist", k)));
            }
            l.fingers(k, &h.2, h.3);
            if h.1 > 0.99 {
                self.touch[k] = Some(h.0.p);
            }
        }
        self.follow(&mut s.stage, s.place, &l, way, busy, dt);
        if let Some(g) = grabs {
            self.hands.grab = Some(g);
        }

        s.pose = l.pose;
        self.doing = next.unwrap_or(doing);
        // ---- walls, tree trunks & tall boulders
        if !climbed {
            let me = mover.place();
            let vel = mover.velocity();
            let fwd = vel.normalize_or_zero();
            let back_pt = if fwd.length_squared() > 0.1 { me - fwd * 0.50 } else { self.was };
            let front_pt = if fwd.length_squared() > 0.1 { me + fwd * R } else { me };
            // what they stand on is no wall, also where it ends in front of them
            let step_y = s.stage.stair_y(back_pt, front_pt, self.high).max(if s.stage.world_mode { self.high } else { f32::MIN });
            // what they hop over is no wall for them
            let step_y = match &self.doing {
                Do::Jump(j) if self.air => step_y.max(j.over.as_ref().map(|o| o.top).or(j.onto.map(|o| o.1)).unwrap_or(step_y)),
                _ => step_y,
            };
            let out = s.stage.out(me, step_y, R - 0.02);
            s.stage.bump = Vec2::ZERO;
            if out.length() > 1e-4 {
                let by = out * (1.0 - (-dt * 25.0).exp()).max(1.0 - 0.02 / out.length());
                if dt > 0.0 {
                    let n = out.normalize();
                    let into = (-vel.dot(n)).max(0.0);
                    if s.stage.world_mode && (into > 1.7 || out.length() > 0.016) {
                        s.stage.bump = -n * into.max(by.length() / dt);
                    } else if out.length() > 0.02 {
                        s.stage.bump = -by / dt;
                    }
                }
                mover.glide(by, 0.0); // (a foot that stands stays where it is)
            }
            // ---- crates: nobody stands inside one. Walking, it is pushed along ahead of them; at a run they crash into it (body.rs)
            let me = mover.place();
            for it in s.stage.items.iter_mut() {
                let Some(h) = it.solid() else { continue };
                if !it.loose() || it.tow.is_some() || v2(it.at).distance_squared(me) > 4.0 || it.at.y - h.y > self.high + 1.0 || it.at.y + h.y < self.high + 0.06 {
                    continue;
                }
                const NEAR: f32 = 0.25;
                let turn = Quat::from_rotation_y(yaw_of(it.rot * Vec3::Z));
                let q = turn.inverse() * v3(me - v2(it.at), 0.0);
                let q = Vec2::new(q.x, q.z);
                let e = Vec2::new(h.x, h.z);
                let c = q.clamp(-e, e);
                let d = q - c;
                let out = if d.length() > 1e-5 {
                    if d.length() >= NEAR { continue }
                    d.normalize() * (NEAR - d.length())
                } else {
                    // inside: out through the nearest side
                    let s = [(e.x - q.x, Vec2::X), (e.x + q.x, -Vec2::X), (e.y - q.y, Vec2::Y), (e.y + q.y, -Vec2::Y)];
                    let (far, n) = s.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                    *n * (far + NEAR)
                };
                let out = v2(turn * Vec3::new(out.x, 0.0, out.y));
                // (who stands in its way because they have just let go of it steps back at a walk)
                let by = (out * (1.0 - (-dt * 25.0).exp()).max(1.0 - 0.02 / out.length().max(1e-4)).max(0.0)).clamp_length_max((mover.speed() + 0.9) * dt);
                if dt > 0.0 && by.length() > 1e-4 {
                    let v = by.length() / dt;
                    let n = -by.normalize();
                    if v > 2.0 {
                        s.stage.bump = n * v;
                    }
                    // it goes ahead of them, no faster than a walk
                    let along = Vec2::new(it.v.x, it.v.z).dot(n);
                    let more = (v.min(1.1) - along).max(0.0);
                    it.v += v3(n, 0.0) * more;
                }
                mover.shove(by);
            }
        }
        // the camera follows the body, also up a wall
        let at = if climbed { v2((s.pose.t[s.d.bone("upperleg01.L")] + s.pose.t[s.d.bone("upperleg01.R")]) * 0.5) } else { mover.place() };
        if std::mem::replace(&mut self.rode, climbed) != climbed {
            self.lead = self.was + v2(s.going) * dt - at;
        }
        self.lead *= (-dt / 0.12).exp();
        let at = at + self.lead;
        if dt > 0.0 {
            let v = (at - self.was) / dt;
            s.going = Vec3::new(v.x, 0.0, v.y).clamp_length_max(9.0);
        }
        (self.was, s.place) = (at, at);
        self.before = std::mem::replace(&mut self.shown, Some(twin(&s.pose)));
        if let Some(b) = &s.bank {
            mover.pause(b, self.owns());
        }
        s.mover = Some(mover);
        self.chores(s, dt);
    }
}

// ---------------------------------------------------------------- for measuring and filming: words in a script line do what keys do
// "3 stop 0 use can", "2 run 0 climb", "2 stop 0 look 60 -10" (degrees to the left, up)
pub fn cue(s: &mut Scene, text: &str, from: f32, to: f32, cam: Option<(Vec3, Vec3)>) {
    let mut at = 0.0;
    s.act.cam = cam;
    for l in text.split(';') {
        let q: Vec<&str> = l.split_whitespace().collect();
        let long: f32 = q.first().and_then(|x| x.parse().ok()).unwrap_or(0.0);
        if from >= at && from < at + long {
            if let Some(i) = q.iter().position(|x| *x == "look") {
                let n = |k: usize| q.get(i + k).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
                let (y, p) = (n(1), n(2));
                let eye = s.pose.t[s.d.bone("head")] - Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) * 2.5;
                s.act.cam = Some((eye, Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos())));
            }
        }
        if from <= at && to > at {
            if let Some(i) = q.iter().position(|x| *x == "use") {
                use_it(s, q.get(i + 1).copied());
            }
            if q.contains(&"climb") {
                climb_it(s);
            }
            if q.contains(&"jump") {
                jump_it(s);
            }
            if q.contains(&"low") {
                crouch_it(s);
            }
            super::bags::cue(s, &q);
        }
        at += long;
    }
    if !s.act.said.is_empty() {
        let t = std::mem::take(&mut s.act.said);
        s.act.log.push(t);
    }
}

// What they do, in numbers: how far hands and feet are from where they should be, whether feet go into things, how hard joints jerk
pub fn check(s: &mut Scene, text: &str, rate: f32, out: Option<&str>) {
    let long: f32 = text.split(';').filter_map(|l| l.split_whitespace().next()?.parse::<f32>().ok()).sum();
    let parts = ["wrist.L", "wrist.R", "foot.L", "foot.R", "lowerarm01.L", "lowerarm01.R", "lowerleg01.L", "lowerleg01.R", "head", "root"];
    let ids = parts.map(|n| s.d.bone(n));
    let toes = ["toe3-1.L", "toe3-1.R"].map(|n| s.d.bone(n));
    let mut was: Vec<[Vec3; 10]> = Vec::new();
    let (mut worst, mut slow) = ([(0.0f32, 0.0f32, ""); 10], 0.0f32);
    let (mut miss, mut deep, mut arm) = ([(0.0f32, 0.0f32, ""); 4], [(0.0f32, 0.0f32, ""); 2], (0.0f32, 0.0f32));
    let mut text_out = String::from("# time doing ground place(2) facing head(yaw,down) eyes(yaw,down) door lever joints\n");
    let mut doing = "";
    let (mut slid, mut joined) = ([(0.0f32, 0.0f32); 2], (0u32, 0u32));
    for i in 0..(long * rate) as usize {
        let t = i as f32 / rate;
        s.steer = Some(super::script(text, t));
        let cam = s.act.cam;
        cue(s, text, t, (i + 1) as f32 / rate, None);
        if s.act.cam.is_none() && text.contains("look") {
            s.act.cam = cam;
        }
        let t0 = std::time::Instant::now();
        s.step(1.0 / rate);
        slow = slow.max(t0.elapsed().as_secs_f32() * 1000.0);
        let n = s.act.name();
        if n != doing {
            println!("{t:6.2} s  {}   at {:.2} {:.2}, ground {:.2}", n, s.place.x, s.place.y, s.act.ground());
            doing = n;
        }
        for l in s.act.log.drain(..) {
            println!("{t:6.2} s    {l}");
        }
        let j = ids.map(|b| s.pose.t[b]);
        let hands = s.act.owns() && matches!(n, "take" | "put" | "door");
        if let Some(o) = was.last() {
            for k in 0..2 {
                let (a, b) = (o[2 + k], j[2 + k]);
                if hands && (a.y - b.y).abs() < 0.002 && b.y - s.act.ground() < s.act.size.ankle + 0.02 {
                    let d = v2(b - a).length();
                    slid[k] = (slid[k].0 + d, slid[k].1.max(d * rate));
                }
            }
        }
        let count = s.mover.as_ref().map_or(0, |m| m.jumps);
        joined = (joined.0 + if hands { count - joined.1 } else { 0 }, count);
        was.push(j);
        if was.len() > 3 {
            let k = was.len() - 1;
            for x in 0..10 {
                // how much the speed changes from picture to picture, metres a second
                let a = (was[k][x] - was[k - 1][x] * 2.0 + was[k - 2][x]).length() * rate;
                if a > worst[x].0 {
                    worst[x] = (a, t, n);
                }
            }
        }
        for x in 0..4 {
            if let Some(p) = s.act.touch[x] {
                let e = p.distance(j[x]);
                if e > miss[x].0 {
                    miss[x] = (e, t, n);
                }
            }
        }
        for k in 0..2 {
            // the sole under the ball, inside a block or under the floor
            let p = s.pose.t[toes[k]] - Vec3::Y * 0.012;
            let e = s.stage.blocks.iter().filter(|b| p.cmpgt(b.lo).all() && p.cmplt(b.hi).all()).map(|b| (b.hi.y - p.y).min(p.x - b.lo.x).min(b.hi.x - p.x).min(p.z - b.lo.z).min(b.hi.z - p.z)).fold(-p.y, f32::max);
            if e > deep[k].0 {
                deep[k] = (e, t, n);
            }
        }
        let l = |a: &str, b: &str| s.pose.t[s.d.bone(a)].distance(s.pose.t[s.d.bone(b)]);
        arm = (arm.0.max(l("upperarm01.L", "wrist.L") / s.act.size.arm), arm.1.max(l("upperarm01.R", "wrist.R") / s.act.size.arm));
        text_out += &format!("{t:.4} {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}", n.replace(' ', "_"), s.act.ground(), s.place.x, s.place.y, s.mover.as_ref().map_or(0.0, |m| m.facing()), s.act.gaze.head.0, s.act.gaze.head.1, s.act.gaze.eye.0, s.act.gaze.eye.1, s.stage.door.angle, s.stage.door.lever);
        for p in j {
            text_out += &format!(" {:.4} {:.4} {:.4}", p.x, p.y, p.z);
        }
        text_out.push('\n');
    }
    let show = |l: &[(f32, f32, &str)], n: &[&str], k: f32| l.iter().zip(n).map(|(a, n)| format!("{n} {:.0} ({} {:.2})", a.0 * k, a.2, a.1)).collect::<Vec<_>>().join(", ");
    println!("hands and feet off their places, mm: {}", show(&miss, &["left hand", "right hand", "left foot", "right foot"], 1000.0));
    println!("soles inside things, mm: {}", show(&deep, &["left", "right"], 1000.0));
    println!("biggest change of speed in one picture, cm/s: {}", show(&worst, &parts, 100.0));
    println!("standing feet slid while the hands were busy, cm: left {:.1} (at most {:.0} a second), right {:.1} ({:.0}); recordings joined meanwhile: {}", slid[0].0 * 100.0, slid[0].1 * 100.0, slid[1].0 * 100.0, slid[1].1 * 100.0, joined.0);
    println!("arms at most {:.0}% and {:.0}% of their length; slowest step {slow:.1} ms", arm.0 * 100.0, arm.1 * 100.0);
    for i in &s.stage.items {
        println!("  {} at {:.2} {:.2} {:.2}{}", i.kind.name, i.at.x, i.at.y, i.at.z, if i.held() { ", held" } else { "" });
    }
    if let Some(p) = out {
        std::fs::write(p, text_out).unwrap();
    }
}
