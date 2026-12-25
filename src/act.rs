// What people do with things (stage.rs): look where the camera looks, take something and put it down, open a door, jump, stand on stairs.
// Jumps and the way up a high ledge are recorded (moves.rs). What the hands do is not: every movement is planned when it starts (which crouch reaches it with the least effort, which way the hand has to
// lie, where the fingers touch) and then played on top of the recorded walking and standing (limbs.rs does the bending).
use super::moves::{Move, Soft, MANTLE};
use super::stage::{Hurdle, Knock, Shape, Stage, LEAF, LEVER, SPINDLE};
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
    pass: Option<Pass>,  // on the move: the legs go on past it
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
// up onto something: the place they come down on, how high that is, how fast they go there, how far before that place the thing begins
#[derive(Clone, Copy)]
struct Onto {
    at: Vec2,
    top: f32,
    fly: f32,
    edge: f32,
}
// A jump at something: over it, or up onto it
struct Flight {
    over: Option<Over>,
    onto: Option<Onto>,
    way: Vec2,
    up: f32,
    t: f32, // seconds until the feet have to leave the ground
    hop: bool,
}
// from about 1.7 metres up: harder than this into the ground, on the move, and they stumble out of the landing
const HEAVY: f32 = 5.7;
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
        let land = |p: Vec2| stage.land(p);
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
    onto: Option<Onto>, // or up onto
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
        (self.over, self.onto, self.side, self.way) = (f.over, f.onto, to.y < 0.7 * to.length(), f.way);
        self
    }
    // where they have to leave the ground for it, and how fast
    fn leaves(&self, high: f32) -> Option<(Vec2, Vec2)> {
        if let Some(o) = &self.over {
            return Some((o.mid - o.way * o.fly * self.up / 9.81, o.way * o.fly));
        }
        let o = self.onto?;
        let down = (self.up + (self.up * self.up - 2.0 * 9.81 * (o.top - high)).max(0.0).sqrt()) / 9.81;
        Some((o.at - self.way * o.fly * down, self.way * o.fly))
    }
    // how fast they have to go in the end, if it is at something
    fn aims(&self) -> Option<f32> {
        self.over.map(|o| o.fly).or(self.onto.map(|o| o.fly))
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
    Jump(Box<Jump>),
    Move(Box<Move>), // recorded as a whole (moves.rs)
}
const OFF: f32 = 0.45; // so much of the way up again they stay where they are; from then on they may walk off
const PUSH: f32 = 0.80; // seconds until they walk into the door they push
const GRIP: f32 = 0.13; // seconds a hand takes to close
const CATCH: f32 = 0.06; // and in passing
// How they walk past something to take it on the way
#[derive(Clone, Copy)]
struct Pass {
    by: Vec2,  // the place beside it
    way: Vec2, // and the way they go there
    pace: f32, // no faster than that when the hand closes, m/s
}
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
    eager: f32, // E was pressed a moment too early: for so long it still counts
    pub ahead: Option<(Hurdle, &'static str)>, // what lies on their way, and what they do about it
    pass: Option<Pass>, // this is how they get past what they go for
    jumps: bool, // they are about to jump over or onto what is in front of them
    again: f32, // Space was pressed while they still came down: for so long they jump again as soon as they stand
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
    heavy: f32,      // they came down this much harder than the legs take without a stumble, metres a second
    braked: Option<Vec2>, // they stopped before something in this direction: going on that way they stay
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
    hips: Option<f32>, // how high the hips of somebody are who has fallen
    keys: Vec2,      // what the player asked for in the last step
    bow: [Vec3; 2],  // where each elbow points from the line between shoulder and wrist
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
            Do::Jump(j) => j.label(),
            Do::Move(_) => "mantle",
        }
    }
    // which way they are asked to go
    pub fn asked(&self) -> Vec2 {
        self.keys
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
    // what the player asks for, whether they can go or not
    pub fn keys(&self) -> Vec2 {
        self.keys
    }
    // they fall: the body has let go of whatever they were doing (body.rs)
    pub fn limp(&mut self) {
        (self.doing, self.auto, self.soft) = (Do::Nothing, None, None);
        (self.air, self.vy, self.fly, self.lands, self.leap, self.low) = (false, 0.0, 0.0, None, 0.0, false);
        self.again = 0.0;
        (self.dip, self.sunk, self.stay) = ((0.0, 0.0), 0.0, [None; 2]);
    }
    // so high their hips are while the body has them
    pub fn lies(&mut self, hips: Option<f32>) {
        self.hips = hips;
    }
    pub fn reset_at(&mut self, y: f32, at: Vec2) {
        self.hips = None;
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
            _ => false,
        }
    }
}

// ---------------------------------------------------------------- what is asked
// E: use what is near: take it, drag it, hold on to it, open it. In the room with nothing near: put down what is held
pub fn use_it(s: &mut Scene, what: Option<&str>) {
    if s.bags.digging() || s.bags.moving() || !steady(s) {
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
            a.eager = 0.45;
        }
    } else if matches!(&a.doing, Do::Reach(r) if !r.put) {
        a.eager = 0.8; // (the next thing, as soon as they have this one)
    }
    s.act = a;
}
// They neither fall nor catch themselves: hands and legs are theirs
fn steady(s: &Scene) -> bool {
    s.on_their_feet() && !s.stage.body.as_ref().is_some_and(|b| b.halted())
}
// On their feet, with nothing else to do: only then a key starts something
pub(super) fn free_to_act(a: &Act, s: &Scene) -> bool {
    !a.busy() && !a.air && !s.bags.digging() && !s.bags.handling() && !s.bags.waiting() && s.mover.as_ref().is_some_and(|m| !m.down()) && steady(s)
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
// not the way they face: back, or to a side
fn aside(to: Vec2) -> bool {
    to.length() > 0.25 && to.y < 0.7 * to.length()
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
        let mut j = Jump::new(JumpKind::Stand, small, JumpPlan::Whole { cid }, b.ready(cid, off), m.velocity(), if small { 2.0 } else { 3.05 }, a.high, b);
        j.side = aside(to);
        return j;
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
    j.side = aside(local(m.velocity(), way));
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
fn flight(s: &Scene, me: Vec2, d: Vec2, way: f32, speed: f32, high: f32, asked: bool) -> Found {
    const G: f32 = 9.81;
    let h = s.stage.across(me, d, (0.8 + speed).max(1.5), false, asked.then_some(high))?;
    let half = (h.far - h.near) * 0.5;
    let mid = me + d * (h.near + half);
    let floor = |p: Vec2| s.stage.land(p);
    let slope = (floor(mid) - high).max(0.0);
    if h.high < STEPS_OVER + if speed < 2.1 { 0.05 } else { 0.0 } {
        return Some((h, "step over", None));
    }
    let free = |on: Vec2| s.stage.out(on, s.stage.ground(on, high, 0.3), R).length() <= 0.02 && s.stage.upon(on, high) - floor(on) <= 0.2;
    let over = |rise: f32, fly: f32, hop: bool| {
        let up = (2.0 * G * rise).sqrt();
        // the top of it is over the middle of the thing
        let t = (h.near + half - fly * up / G) / (speed + fly) * 2.0;
        free(mid + d * fly * up / G).then(|| Flight { over: Some(Over { mid, way: d, half, top: h.top, fly }), onto: None, way: d, up, t, hop })
    };
    // ---- up onto it
    let onto = || {
        let (at, top, rock) = s.stage.landing(me, d, high, &h)?;
        let go = top - high;
        if !(0.30..if asked { 1.12 } else { 0.95 }).contains(&go) || !asked && (!rock || d.dot(dir(way)) < -0.3) {
            return None;
        }
        let still = speed < 0.5;
        let far = at.distance(me);
        // (from a stand a wide one is a higher one)
        let over = |up: f32| (up + (up * up - 2.0 * G * go).max(0.0).sqrt()) / G;
        let up = [0.10, 0.18, 0.28, 0.40].map(|more| (2.0 * G * (go + more)).sqrt()).into_iter().find(|up| !still || far / over(*up) < 2.9)?;
        let when = |y: f32, s: f32| (up + s * (up * up - 2.0 * G * y).max(0.0).sqrt()) / G;
        let down = over(up);
        let fly = if still { far / down } else { speed.clamp(1.9, 4.6).min(far / down) };
        // Right in front of it they go up first and then over its edge (Act::step). Unasked only if they need not wait for that
        let ok = if still { fly < 3.0 } else if asked { fly > (0.3 * speed).max(0.7) } else { fly > (0.5 * speed).max(0.7) && h.near - 0.10 > fly * when((go - 0.25).max(0.0), -1.0) };
        ok.then(|| Flight { over: None, onto: Some(Onto { at, top, fly, edge: far - h.near }), way: d, up, t: (far - fly * down) / (speed + fly) * 2.0, hop: false })
    };
    if asked {
        if let Some(f) = onto() {
            return Some((h, "jumps up on it", Some(f)));
        }
        if h.built {
            return Some((h, "too big to jump", None));
        }
    }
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
    if asked {
        return Some(match leap() {
            Some(f) => (h, "leaps over it", Some(f)),
            None => (h, "too big to jump", None),
        });
    }
    // what they can clear they clear without being asked, backwards only what is low
    let back = d.dot(dir(way)) < -0.3;
    if let Some(f) = if back && h.high > 0.65 { None } else { leap() } {
        return Some((h, "leaps over it", Some(f)));
    }
    if let Some(f) = onto() {
        return Some((h, "jumps up on it", Some(f)));
    }
    Some((h, if h.high < 0.48 { "step up on it" } else if s.stage.landing(me, d, high, &h).is_some_and(|l| l.1 - high < 1.12) { "Space jumps up on it" } else { "too big" }, None))
}
// On their way, whichever way they face: what lies there is stepped over, hopped over, jumped up on
fn hop_over(s: &mut Scene, w: &Want) -> bool {
    s.act.ahead = None;
    if s.act.again > 0.0 && free_to_act(&s.act, s) {
        s.act.again = 0.0;
        leave_ground(s, false);
        return true;
    }
    let (Some(m), Some(b)) = (&s.mover, &s.bank) else { return false };
    let (v, me, high) = (m.velocity(), m.place(), s.act.high);
    let speed = v.length();
    let asked = s.act.leap > 0.0;
    // Space was pressed, but there was no run-up left for it: they stand before it by now
    if asked && w.go.length() > 0.3 && !s.act.low && free_to_act(&s.act, s) && (speed < 0.7 || s.act.leap < 0.2) {
        s.act.leap = 0.0;
        return spring(s, false).is_some();
    }
    if !(s.stage.world_mode || asked) || speed < 0.7 || w.go.length() < 0.3 || s.act.low || !free_to_act(&s.act, s) {
        return false;
    }
    let d = v / speed;
    if d.dot(w.go.normalize()) < 0.85 || wrap(m.wants_to_face() - m.facing()).abs() > 0.45 {
        return false; // turning
    }
    let found = flight(s, me, d, m.facing(), speed, high, asked);
    if let Some(l) = ledge(s, m, d, &found).filter(|l| asked && l.gap <= MANTLE.far(b, m.scale())) {
        return l.begin(s);
    }
    let Some((h, what, f)) = found else { return false };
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
// Something too high to jump onto, with room on it: up over its edge with both hands, as recorded (moves.rs)
struct Edge {
    way: f32, // straight at it
    gap: f32, // so far away
    at: Vec3,
}
type Found = Option<(Hurdle, &'static str, Option<Flight>)>;
fn ledge(s: &Scene, m: &Mover, d: Vec2, found: &Found) -> Option<Edge> {
    const EASY: f32 = 0.95; // up to here they rather jump
    let (me, high) = (m.place(), s.act.high);
    if found.as_ref().is_some_and(|f| f.2.as_ref().is_some_and(|f| f.onto.is_none_or(|o| o.top - high <= EASY))) || !s.act.hands.empty() {
        return None;
    }
    // where it begins, left of them, ahead and to the right: that is how it lies to them
    let begins = |w: f32| (0..150).map(|i| me + left(d) * w + d * (i as f32 * 0.02)).find(|p| s.stage.upon(*p, high) > high + 0.5);
    let (l, mid, r) = (begins(0.16)?, begins(0.0)?, begins(-0.16)?);
    let n = Vec2::new(r.y - l.y, l.x - r.x).normalize_or(d);
    let into = if n.dot(d) < 0.0 { -n } else { n };
    if into.dot(d) < 0.75 {
        return None;
    }
    let top = s.stage.upon(mid + into * 0.3, high);
    let flat = (1..=6).all(|i| { let p = mid + into * (0.15 * i as f32); (s.stage.upon(p, high) - top).abs() < 0.04 && s.stage.out(p, top, 0.15).length() < 0.02 });
    (flat && top - high > 0.6 && MANTLE.fits(top - high, m.scale())).then(|| Edge { way: yaw_of(v3(into, 0.0)), gap: (mid - me).dot(into), at: v3(mid, top) })
}
impl Edge {
    fn begin(&self, s: &mut Scene) -> bool {
        let (Some(m), Some(b)) = (&s.mover, &s.bank) else { return false };
        let high = s.act.high;
        let Some(mv) = Move::ledge(&MANTLE, b, m.scale(), m.place(), self.way, m.speed(), high, self.at) else { return false };
        s.act.log.push(format!("gets up onto {:.2} m, from {:.2} m at {:.1} m/s", self.at.y - high, self.gap, m.speed()));
        s.act.deeds.push(Deed::Climb);
        (s.act.leap, s.act.doing) = (0.0, Do::Move(Box::new(mv)));
        true
    }
}
// Space before something big. Standing they jump at once, moving as soon as they are near enough. What they will do, if anything
// `runs`: a run-up counts, if they have one
fn spring(s: &mut Scene, runs: bool) -> Option<String> {
    let (m, b) = (s.mover.as_ref()?, s.bank.as_ref()?);
    if !s.stage.on {
        return None;
    }
    let (v, way) = (m.velocity(), m.facing());
    let moves = runs && v.length() > 0.7;
    let speed = if moves { v.length() } else { 0.0 };
    let keys = s.act.keys;
    let d = if moves { v / speed } else if keys.length() > 0.3 { keys.normalize() } else { dir(way) };
    let found = flight(s, m.place(), d, way, speed, s.act.high, true);
    // so long until they are there; farther away it is a jump like any other
    let soon = |t: f32| (t <= 0.9).then_some(t.max(0.0) + 0.4);
    if let Some(l) = ledge(s, m, d, &found) {
        let more = l.gap - MANTLE.far(b, m.scale());
        let said = format!("gets up on it, {:.2} m", l.at.y - s.act.high);
        if more <= 0.0 {
            return l.begin(s).then_some(said);
        }
        s.act.leap = soon(more / speed.max(0.01))?;
        return Some(said);
    }
    let (h, what, f) = found?;
    let f = f?;
    if moves {
        s.act.leap = soon(f.t)?;
    } else {
        let to = local(d, way);
        // the one straight up: the one forward makes a long step first, into the thing
        let cid = b.mob().stand_jump(false, Vec2::ZERO);
        let j = Jump::new(JumpKind::Stand, false, JumpPlan::Whole { cid }, b.ready(cid, b.jump_frames(cid).0), v, f.up, s.act.high, b).at(f, to);
        let mut a = std::mem::take(&mut s.act);
        a.begin(j, s);
        s.act = a;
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
        j.over = s.stage.across(m.place(), d, off + 0.4, true, None).filter(|h| h.high < 0.5 && ((h.near + h.far) * 0.5 - off).abs() < v * t_up * 0.5).map(|h| {
            let half = (h.far - h.near) * 0.5;
            Over { mid: m.place() + d * (h.near + half), way: d, half, top: h.top, fly: v }
        });
    }
    a.begin(j, s);
}
// Space: a jump, onto what is in front of them or over it if there is something; crouching they stand up
// These tell what came of the key
pub fn jump_it(s: &mut Scene) -> String {
    leave_ground(s, false)
}
pub fn hop_it(s: &mut Scene) -> String {
    leave_ground(s, true)
}
fn leave_ground(s: &mut Scene, small: bool) -> String {
    if called_up(s) {
        return "gets up".into();
    }
    let mut a = std::mem::take(&mut s.act);
    a.ungrab(&mut s.stage, "");
    let lands = a.lands.map_or(9.0, |l| l.t);
    if matches!(&a.doing, Do::Jump(j) if !small && (j.phase == JumpPhase::Land || j.phase == JumpPhase::Air && lands < 0.25)) {
        a.again = 0.40;
    }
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
        s.act = a;
        if let Some(did) = (!small).then(|| spring(s, true)).flatten() {
            return did;
        }
        a = std::mem::take(&mut s.act);
        jump(&mut a, s, small);
        a.name().into()
    };
    s.act = a;
    did
}
// why a key does nothing
fn not_now(a: &Act, s: &Scene) -> String {
    let what = if !steady(s) { s.world_ragdoll_state() } else if a.busy() || a.air { a.name() } else { "busy" };
    format!("nothing, still in: {what}")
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
    // Whoever keeps walking takes it on the way, as long as one hand is enough and there is room to walk past it
    fn pass_by(&self, s: &Scene) -> Option<Pass> {
        let Do::Walk { then: Thing::Item(i), put: None, with, drag: false, .. } = &self.doing else { return None };
        let (m, it) = (s.mover.as_ref()?, s.stage.items.get(*i)?);
        let [k] = with[..] else { return None };
        if self.air || self.low || self.keys.length() < 0.3 || self.hands.pass.is_some() || !self.hands.open()[k] || it.kind.sack().is_some() {
            return None;
        }
        let kg = super::goods::weight(&s.stage.items, *i);
        let (me, p) = (m.place(), hands::grip_of(it));
        let (d, high) = (v2(p) - me, p.y - self.high);
        if kg > 6.0 || !(-0.25..1.55).contains(&high) || d.dot(self.keys) < 0.0 && d.length() > 0.35 {
            return None;
        }
        // Along the way the player goes, with it at their side. Only if it lies far off that way they turn towards it first
        let u = self.keys.normalize_or(dir(m.facing()));
        let way = if d.length() < 0.8 || d.normalize_or_zero().dot(u) > 0.35 { u } else { d.normalize_or(u) };
        let side = left(way) * [1.0, -1.0][k];
        // (as little aside as will do: from the ground it takes more of the arm)
        let (now, most) = (d.dot(side), if high < 0.55 { 0.46 } else { 0.86 });
        let mut off = [0.26f32, 0.32, 0.38, 0.44, 0.50, 0.56, 0.62, 0.68, 0.74, 0.80, 0.86];
        // (farther in on a table it takes a long arm: only where nothing nearer is free)
        let far = |r: f32| (r - now.clamp(0.26, 0.62)).abs();
        off.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
        let by = off.into_iter().filter(|r| *r <= most).map(|r| v2(p) - side * r).find(|q| Act::free(&s.stage, me, *q, self.high) && s.stage.out(*q + way * 0.30, self.high, R - 0.02).length() < 0.02)?;
        Some(Pass { by, way, pace: if kg > 2.5 { 1.3 } else if high < 0.55 { 2.1 } else { 3.1 } })
    }
    // the legs for that: there, not faster than they can take it, and not faster than the player wants to go
    fn past(p: &Pass, me: Vec2, facing: f32, w: &Want) -> Want {
        // (nobody turns back for it)
        let to = p.by - me;
        let to = to - p.way * to.dot(p.way).min(0.0);
        let left = to.dot(p.way).max(0.0);
        let go = (to + p.way * 0.35).normalize_or(p.way);
        let bend = wrap(yaw_of(v3(go, 0.0)) - facing).abs();
        let most = (p.pace + 2.0 * (left - 0.7).max(0.0)).min(if bend > 0.9 { 1.3 } else { 9.0 });
        let (gait, much) = if w.gait == 0 || most < 1.6 { (0, 1.0) } else if w.gait == 2 && most > 4.5 { (2, 1.0) } else { (1, (most / 3.1).clamp(0.55, 1.0)) };
        Want { go: go * much, face: None, gait, exact: false }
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
                    // whoever can reach it from where they are stays there
                    let r = me.distance(v2(p));
                    if put.is_none() && (0.30..0.70).contains(&r) && p.y - self.high < 1.45 && Act::free(&s.stage, me, me, self.high) {
                        return Some(me);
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
    // E came a moment too early: now it is near enough
    if s.act.eager > 0.0 && matches!(s.act.near, Some(Thing::Item(_) | Thing::Grown(_))) && s.act.hands.open().contains(&true) && free_to_act(&s.act, s) {
        s.act.eager = 0.0;
        s.act.said.clear();
        use_it(s, None);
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
    // who has fallen goes nowhere, nor does who has just run into something and catches themselves
    if !steady(s) {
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
    let pass = s.act.pass_by(s).filter(|_| asked);
    // they have run past it before a hand could get there: on they go
    let was = std::mem::replace(&mut s.act.pass, pass);
    let fast = s.mover.as_ref().is_some_and(|m| m.speed() > 1.8);
    if let (true, true, None, Do::Walk { then: Thing::Item(i), put: None, drag: false, .. }) = (asked, was.is_some() || fast, pass, &s.act.doing) {
        if (v2(hands::grip_of(&s.stage.items[*i])) - me).dot(was.map_or(s.act.keys, |p| p.way)) < 0.0 {
            s.act.doing = Do::Nothing;
            s.act.log.push("ran past it".into());
        }
    }
    match &s.act.doing {
        Do::Reach(r) if r.pass.is_some() => {
            let p = r.pass.unwrap();
            if r.t < r.down + CATCH {
                w = Act::past(&p, me, m.facing(), &Want { go: p.way, face: None, gait: w.gait, exact: false });
            } else if r.t < r.down + CATCH + r.up * 0.4 {
                w.gait = w.gait.min(1);
            }
        }
        Do::Walk { .. } if asked && pass.is_some() => w = Act::past(&pass.unwrap(), me, m.facing(), &w),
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
        Do::Reach(r) if r.t < r.down + GRIP + r.up * OFF => return stop(m.facing()),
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
        Do::Move(m) => return if m.v > 0.6 { Want { go: dir(m.way), face: None, gait: (m.v > 2.2) as usize, exact: false } } else { stop(m.way) },
        // the jump carries them itself (Act::step), it only wants to know where to
        Do::Jump(j) => {
            // backwards or sideways they keep their face where it was, and nobody turns round in the air
            if w.face.is_none() && (j.side || asked && wrap(yaw_of(v3(w.go, 0.0)) - m.facing()).abs() > 1.75) {
                w.face = Some(m.facing());
            }
            return w;
        }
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
    let (mut free, mut braked) = (f32::MAX, None);
    let out = if s.stage.world_mode {
        // faster they brake sooner, except at a sprint; what is thin must not be looked past
        let far = if s.act.jumps || w.gait == 2 { 0.045 } else { 0.2 } * speed;
        let n = (far / 0.2).ceil().max(1.0);
        (0..=n as i32).map(|i| near(0.14 + far * i as f32 / n)).find(|o| o.length() > 1e-3).unwrap_or_default()
    } else {
        // Straight on they begin to stop as far off as it takes them, and do not set off again because they have got slower.
        // At a slant they only turn along it, close to it
        let way = w.go.normalize_or_zero();
        let kept = s.act.braked.is_some_and(|b| asked && w.gait < 2 && b.dot(way) > 0.94);
        let far = if kept { 1.5 } else { 0.32 * speed };
        let n = (far / 0.1).ceil().max(1.0);
        let first = (0..=n as i32).map(|i| far * i as f32 / n).map(|k| (k, near(0.16 + k))).find(|(_, o)| o.length() > 1e-3);
        let straight = first.filter(|(_, o)| w.gait < 2 && -way.dot(o.normalize()) > 0.88);
        braked = straight.map(|_| way);
        straight.map_or_else(|| near(0.16 + 0.10 * speed), |(k, o)| {
            free = k + 0.16;
            o
        })
    };
    // (nor do they brake for what they are about to jump onto)
    if out.length() > 1e-3 && !s.act.air && s.act.leap <= 0.0 {
        let n = out.normalize();
        // sprinting straight into something nobody brakes: they strike it with all their speed (Stage::knock)
        let head_on_sprint = w.gait == 2 && speed > 2.6 && w.go.length() > 0.4 && (-w.go.normalize().dot(n) > 0.78) && dir(m.facing()).dot(-n) > 0.5;
        if !head_on_sprint {
            w.go -= n * w.go.dot(n).min(0.0);
            if w.go.length() < 0.25 {
                w.go = Vec2::ZERO;
            }
        }
    }
    if let Some(m) = s.mover.as_mut().filter(|_| free < f32::MAX) {
        m.room(free);
    }
    s.act.braked = braked;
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
                    (Some(o), _) if (me - o.mid).dot(o.way).abs() < o.half + 0.35 => s.stage.land(me),
                    (_, Some(o)) if self.vy > 0.0 || (me - o.at).dot(j.way) < 0.30 => o.top,
                    _ => under,
                },
                _ => under,
            }
        };
        let balls = [0, 1].map(|k| l.joint("toe3-1", k));
        let going = matches!(self.doing, Do::Move(_));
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
            // the body falls, lies there, gets up by itself: the pose waits for it on the ground below, and that may be a ledge by now
            let under = self.hips.map_or(under, |y| s.stage.ground(me, y, 0.0));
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
                    j.side = aside(local(mover.velocity(), way));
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
                if s.stage.bodies && !onto && l.falls() && (self.vy < -5.0 || down) {
                    s.stage.tumble = Some(v3(mover.velocity(), self.vy));
                    self.log.push(format!("falls: {:.1} m/s into the ground, {:.1} along it, {:.2} steep, in {:.2} s", l.into, l.along, l.steep, l.t));
                }
                if down {
                    let n = if s.stage.world_mode { crate::world::terrain_normal(me.x, me.y) } else { Vec3::Y };
                    let impact = (-v3(mover.velocity(), self.vy).dot(n)).max(0.5);
                    self.log.push(format!("landed at {:.1} m/s", impact));
                    self.heavy = if s.stage.bodies && !uphill { (impact - HEAVY).max(0.0) } else { 0.0 };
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
        // as soon as the landing lets go of them the trunk goes on over the feet (body.rs)
        if self.heavy > 0.0 && !self.air && matches!(self.doing, Do::Nothing) {
            if mover.speed() > 1.9 {
                s.stage.trip = Some(v3(mover.velocity().normalize_or_zero() * (0.9 + 0.7 * self.heavy).min(2.4), 0.0));
            }
            self.heavy = 0.0;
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
        self.again = (self.again - dt).max(0.0);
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
            Do::Jump(j) => {
                j.t += dt;
                haste = 0.55;
                let b = s.bank.as_ref().unwrap();
                // (the jumps in parts are recorded on the spot: they go as fast as they came)
                let parts = matches!(j.plan, JumpPlan::Parts { .. });
                let own = if parts && j.phase == JumpPhase::Load { j.came } else { j.pace(b, way, mover.scale()) };
                // (a key pressed together with Space still says which way)
                if let (JumpPhase::Load, JumpKind::Stand, None, JumpPlan::Whole { cid }, true) = (j.phase, j.kind, j.aims(), j.plan, j.t < 0.12 && self.keys.length() > 0.3) {
                    let to = local(self.keys, way);
                    let new = b.mob().stand_jump(j.small, to);
                    if new != cid {
                        let (t, pin, slip) = (j.t, j.pin, j.slip);
                        **j = Jump { t, pin, slip, side: aside(to), ..Jump::new(j.kind, j.small, JumpPlan::Whole { cid: new }, b.ready(new, b.jump_frames(new).0), j.came, j.up, j.ground0, b) };
                    }
                }
                match j.phase {
                    JumpPhase::Load => {
                        // from a stand it takes a while to get down for it: a little quicker than recorded
                        j.frame += dt * 30.0 * if j.kind == JumpKind::Stand { 1.25 } else { 1.0 };
                        let w = 1.0 - smooth(j.t / 0.22);
                        // (backwards and sideways only slow ones are recorded: they do not brake for the jump)
                        let own = if j.kind == JumpKind::Stride && own.length() < j.came.length() { own.normalize_or(j.came.normalize_or_zero()) * j.came.length() } else { own };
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
                        let fast = j.came.length();
                        let v = if let Some(o) = j.onto {
                            // onto the very place, there when they come down to it. As long as the feet are lower than its edge they stay before it
                            let after = |y: f32, s: f32| (self.vy + s * (self.vy * self.vy - 2.0 * 9.81 * (y - self.high)).max(0.0).sqrt()) / 9.81;
                            let (to, clear) = (o.at - me, if self.high < o.top - 0.20 { after(o.top - 0.20, -1.0) } else { 0.0 });
                            let mut go = to / after(o.top, 1.0).max(0.05);
                            if clear > 0.0 {
                                go = go.clamp_length_max((to.dot(j.way) - o.edge - R).max(0.0) / clear);
                            }
                            mover.velocity().lerp(go.clamp_length_max(6.0), 1.0 - (-dt / 0.03).exp())
                        } else if j.side || j.over.is_some() {
                            j.came
                        } else if (j.kind != JumpKind::Stand || fast > 0.9) && j.came.dot(dir(way)) > 0.0 {
                            // (the way they fly comes round to the way they face, as fast as before)
                            j.came = j.came.lerp(dir(way) * fast, 1.0 - (-dt * 6.0).exp()).normalize_or(dir(way)) * fast;
                            j.came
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
                        // Unless they want to go on: most landings are recorded on the spot or slowly. Then they keep their speed, less for what
                        // the knees take, and come round to where the player wants to go now; only who wants to go back is braked, and turns after it.
                        // (nor does anybody stop dead who comes down at a run: the walking ends that)
                        let fast = j.came.length();
                        let turn = if asked { j.came.angle_to(self.keys) } else { 0.0 };
                        let keep = if fast < 0.8 || !asked && !(parts && fast > 1.8) { 0.0 } else { 1.0 - 0.6 * upto(turn.abs(), 1.3, 2.4) };
                        let keep = fast * keep * (1.0 - 0.2 * smooth(j.t / 0.16));
                        if asked && fast > 0.8 && turn.abs() < 1.75 {
                            let most = (12.0 / fast).clamp(1.9, 3.4) * 1.5 * dt;
                            j.came = Vec2::from_angle(turn.clamp(-most, most)).rotate(j.came);
                        }
                        mover.carry(if own.length() < keep { j.came / fast * keep } else { own.lerp(mover.velocity(), w) });
                        let aside = asked && wrap(yaw_of(v3(self.keys, 0.0)) - way).abs() > 0.35;
                        let on = j.kind == JumpKind::Stride || parts && j.came.length() > 1.8;
                        let over = j.frame >= end - 0.5 || j.frame >= soon && if on { !asked || aside || j.frame >= soon + 6.0 } else { asked || j.frame >= soon + 12.0 };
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
                let pass = self.pass;
                if near < 0.45 && pass.is_none() {
                    // the last steps bring them exactly there
                    let k = 1.0 - (-dt * 3.0).exp();
                    mover.glide(((*to - me) * k).clamp_length_max(if s.stage.world_mode { 0.34 } else { 0.22 } * dt), (wrap(*face - way) * k).clamp(-0.9 * dt, 0.9 * dt));
                }
                if s.stage.world_mode && near < 0.40 && pass.is_none() {
                    // the recorded stop goes as far as it was recorded: what is too much of it is taken back, the feet stay where they tread
                    let (v, n) = (mover.velocity(), (*to - me).normalize_or_zero());
                    let past = -v.dot(n).min(0.0) + (v.dot(n) - near * 5.0).max(0.0) * -1.0;
                    mover.glide((if past > 0.0 { n * past } else { -n * (v.dot(n) - near * 5.0).max(0.0) }) * dt, 0.0);
                }
                let (by, off) = if s.stage.world_mode { (0.15, 0.30) } else { (0.06, 0.14) };
                // they do not want to stop: in passing
                if let (Thing::Item(i), Some(p)) = (*then, pass) {
                    let d = v2(hands::grip_of(&s.stage.items[i])) - me;
                    let (ahead, aside) = (d.dot(dir(way)), dir(way).perp_dot(d) * [-1.0, 1.0][with[0]]);
                    let v = mover.speed();
                    if v > 0.6 && ahead > -0.05 && ahead < (0.34 + 0.46 * v).min(1.5) && aside < 0.94 && (aside > 0.05 || ahead < 0.55) {
                        let mut r = self.reach(s, &l, i, None, with);
                        (r.pass, r.body, r.step, r.bend, r.me) = (Some(p), None, None, [0.0; 8], (me, way));
                        (r.down, r.up) = (((ahead - 0.26) / v).clamp(0.30, 0.80), 0.50);
                        self.log.push(format!("takes the {} in passing, at {v:.1} m/s", hands::name(s, i)));
                        next = Some(Do::Reach(Box::new(r)));
                    }
                }
                // (one hand finds it without all of them standing just so)
                let easy = s.stage.world_mode || matches!(then, Thing::Item(_)) && put.is_none() && !*drag && with.len() == 1;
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
                let there = if easy { near < 0.17 && turned < 0.45 && mover.speed() < 0.80 } else { there };
                // (the hands may have changed since they set out: F, or a bag that arrived meanwhile)
                let arrived = pass.is_none() && (there && (easy || self.settle > 1.0 || (drift < 0.65 && quiet))) || (*left < 0.0 && near < 0.35 && turned < 0.8);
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
                let grip = if r.pass.is_some() { CATCH } else { GRIP };
                let it = s.stage.items[r.h.item];
                let (t1, t2) = (r.down, r.down + grip);
                if r.pass.is_some() && r.t < t1 {
                    // the hand is there when they come past it, however fast that is
                    let left = ((v2(r.spot.p) - me).dot(dir(way)) - 0.26).max(0.0) / mover.speed().max(0.6);
                    r.t = (r.t - dt + dt * ((t1 - r.t) / left.max(dt)).clamp(0.55, 1.9)).max(0.0);
                }
                if r.pass.is_some() && r.t < t1 * 0.8 {
                    // How the hand closes on it counts for when they are beside it, not for where they are now
                    let mut q = Limbs::new(&s.rig, &s.d, &s.rest, twin(&l.pose), way);
                    q.lift(v3(dir(way), 0.0) * ((v2(r.spot.p) - me).dot(dir(way)) - 0.20).max(0.0));
                    q.lean(&r.bend);
                    let k = r.h.hands[0].0;
                    let h = Act::handy(&mut q, &it, r.h.item, &r.spot, k);
                    let w = r.spot.of(&h.hands[0].1);
                    let floor = r.spot.p.y - it.shape.half();
                    r.h.shape[k] = l.close(k, w.p, w.q, &|p| hands::far(&it, &r.spot, p).min(p.y - floor));
                    (r.h.hands, r.h.over) = (h.hands, h.over);
                }
                if r.pass.is_some() && r.t < t2 {
                    let to: Vec<(usize, Vec3)> = r.h.hands.iter().map(|(k, h)| (*k, r.spot.of(h).p)).collect();
                    // (out of the back, not out of the knees: those are running. And as if they stood, whatever the legs do at this moment)
                    let under = [0, 1].map(|k| l.hips() * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * (self.high + z.ankle) + v3(left(dir(way)) * [0.09, -0.09][k], 0.0));
                    let mut b = l.reach(&to, under, &z, Some(&r.bend));
                    b[0] = b[0].min(0.13);
                    let k = 1.0 - (-dt * 18.0).exp();
                    for i in 0..7 {
                        r.bend[i] += (b[i] - r.bend[i]) * k;
                    }
                }
                if r.t < t2 + r.up * OFF && r.pass.is_none() {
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
                let holding = if r.put { r.t < t1 + grip * 0.4 } else { r.t >= t2 };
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
        }

        // ---- the body
        self.touch = [None; 4];
        let climbs = matches!(&doing, Do::Move(_));
        if let (Do::Move(m), Some(b)) = (&mut doing, &s.bank) {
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
            let e = m.ledge;
            let (rest, (feet, hands)) = (m.top - m.low - e.high * mover.scale(), b.heights(n.frame));
            let up = |y: f32| rest * (smooth((y / e.high - 0.3) / 0.4) - n.part);
            for k in 0..2 {
                // a foot in the air goes over the edge, not through it
                let (f, q, t) = (l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k));
                let (ball, tip) = (l.joint("toe3-1", k), l.joint("toe3-1", k) + q * Vec3::Z * 0.07);
                // how deep the front of the foot is in the thing, from its face and from its top; out the shorter way
                let (deep, under) = ((tip - m.edge).dot(ahead), m.top + 0.016 - ball.y.min(tip.y));
                let more = up(feet[k] - 0.0895);
                let mut by = Vec3::Y * more;
                if deep > 0.0 && under > 0.0 && m.top > m.low + 0.1 {
                    let w = smooth((deep - under) / 0.05 + 0.5);
                    by += (-ahead * deep * (1.0 - w) + Vec3::Y * (under - more).max(0.0) * w) * smooth((feet[k] - 0.0895 - 0.04) / 0.08).max(w);
                } else if deep <= 0.0 {
                    // and not into the floor below either, whatever the picture before fades from
                    by.y = by.y.max(m.low + 0.016 - ball.y).max(m.low + z.ankle * 0.55 - f.y);
                }
                if by.length() > 1e-4 {
                    l.leg(k, f + by, q, t, ahead, 0.0);
                }
                let lift = up(hands[k]);
                if n.hold > 0.0 && lift.abs() > 1e-4 {
                    let (sho, elb, wri) = (l.joint("upperarm01", k), l.joint("lowerarm01", k), l.joint("wrist", k));
                    hand[k] = (At::new(wri + Vec3::Y * lift, l.held("wrist", k)), n.hold, OPEN, 0.0);
                    hand_poles[k] = Some((elb - sho).reject_from((wri - sho).normalize_or(Vec3::Y)).normalize_or(-ahead));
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
                // standing and walking go on from this very pose, up there. Shoulders are recorded twisted another way than in walking: the
                // pictures are blended as drawn, not joint by joint. The walker stands where the hips have come to be, not where the recording set out for
                mover.put(v2((l.joint("upperleg01", 0) + l.joint("upperleg01", 1)) * 0.5), m.way, dir(m.way) * m.v);
                mover.take_over(n.frame, e.high, true);
                (self.given, self.raw) = (true, None); // what the walker showed until now was somewhere else in its recordings
                // and the feet stay where they stand up there
                self.stay = [0, 1].map(|k| Some((l.joint("foot", k), l.held("foot", k), l.held("toe3-1", k))));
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
                if let (Some(o), true) = (&j.onto, self.air) {
                    // over the edge of what they come down on, not through it
                    let tip = v2(ball + l.held("foot", k) * Vec3::Z * 0.07);
                    let inn = (tip - o.at).dot(j.way) + o.edge;
                    up = up.max((o.top + 0.03 - ball.y).max(o.top + z.ankle - f.y).clamp(0.0, 0.40) * smooth((inn + 0.18) / 0.18));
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
        self.eager = (self.eager - dt).max(0.0);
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
        self.carrying(s, &l, mover.speed(), climbs, busy, &mut hand, dt);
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
        if !climbs {
            let me = mover.place();
            let vel = mover.velocity();
            let fwd = vel.normalize_or_zero();
            let back_pt = if fwd.length_squared() > 0.1 { me - fwd * 0.50 } else { self.was };
            let front_pt = if fwd.length_squared() > 0.1 { me + fwd * R } else { me };
            // what they stand on is no wall, also where it ends in front of them
            let step_y = s.stage.stair_y(back_pt, front_pt, self.high).max(if s.stage.world_mode { self.high } else { f32::MIN });
            // what they hop over is no wall for them
            let step_y = match &self.doing {
                Do::Jump(j) if self.air => step_y.max(j.over.as_ref().map(|o| o.top).or(j.onto.map(|o| o.top)).unwrap_or(step_y)),
                _ => step_y,
            };
            let out = s.stage.out(me, step_y, R - 0.02);
            (s.stage.bump, s.stage.shoved) = (Vec2::ZERO, Vec2::ZERO);
            if out.length() > 1e-4 {
                let n = out.normalize();
                let into = (-vel.dot(n)).max(0.0);
                // (never faster than they came: who has fallen over a ledge would be put beside it from one picture to the next)
                let by = (out * (1.0 - (-dt * 25.0).exp()).max(1.0 - 0.02 / out.length())).clamp_length_max((into + 2.0) * dt);
                let along = vel + n * into;
                let mut turn = 0.0;
                // The legs have to know of the wall, or they run on against it. Past it at a slant they turn along it, straight on they stop
                if dt > 0.0 && into > 0.3 && !self.air && matches!(self.doing, Do::Nothing) {
                    let wants = s.steer.as_ref().is_some_and(|w| w.go.length() > 0.25);
                    let stops = along.length() < 0.9 * into && (into > 1.2 || !wants);
                    s.stage.bump = -n * into;
                    if into > 1.2 {
                        let low = s.stage.out(me, step_y + 0.40, R - 0.02) == Vec2::ZERO;
                        s.stage.knock = Some(Knock { into: -n * into, along, low, stops });
                    }
                    if stops {
                        if let Some(b) = &s.bank {
                            mover.blocked(b);
                        }
                    } else {
                        turn = wrap(yaw_of(v3(along, 0.0)) - yaw_of(v3(vel, 0.0))).clamp(-10.0 * dt, 10.0 * dt);
                    }
                }
                mover.glide(by, turn); // (a foot that stands stays where it is)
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
                        (s.stage.bump, s.stage.shoved) = (n * v, n * v);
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
        let at = if climbs { v2((s.pose.t[s.d.bone("upperleg01.L")] + s.pose.t[s.d.bone("upperleg01.R")]) * 0.5) } else { mover.place() };
        // (nor does it jump when a body that lagged behind the legs falls: from then on it is the body that counts)
        let far = (at + self.lead - self.was).length();
        if std::mem::replace(&mut self.rode, climbs) != climbs || (12.0 * dt..1.2).contains(&far) {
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
// "3 stop 0 use can", "2 run 0 jump", "2 stop 0 look 60 -10" (degrees to the left, up)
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
            if q.contains(&"jump") {
                jump_it(s);
            }
            if q.contains(&"low") {
                crouch_it(s);
            }
            // "at 1.0 2.5 1.9": there they are, all at once, so high up
            if let Some(i) = q.iter().position(|x| *x == "at") {
                let n = |k: usize| q.get(i + k).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                s.place_world_on(Vec2::new(n(1), n(2)), 0.0, n(3));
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
