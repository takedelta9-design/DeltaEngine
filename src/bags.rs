// Bags: an improvised sling (a sack with a rope), a backpack and a duffle. Where one is decides the inventory (inventory.rs): in the left or the right
// hand she carries it over whatever the legs do, equipped it is on her back (worn.rs). In a hand it can be set down, opened and searched.
// Two halves: `step` before the muscles (body.rs) tells the arms where to go, `hang` after them lets the bag hang from the hand where it really is.
//   Legs and back are recorded: walking and standing as ever (motion.rs), down on a knee and up again from Quaternius' library, the low crouch from
//   the CMU recordings (tools/bags.py). What the load does to arm, shoulder and back follows the CMU suitcase takes (70_01..70_13).
//   The bag itself is a solid body that nothing holds but its straps; straps, handles and rope are chains that swing and go slack (strung.rs).
//   Searching, the hands go as they do in the recorded kneel (two hands at work low in front), fitted into the bag; opening and closing it is planned.
//   Elbows lie where they lie in 30000 recorded pictures of arms at work (tools/elbowrule.py), wrists bend and turn no more than those do.
#[path = "bagmoves.rs"]
pub mod moves;
#[path = "strung.rs"]
mod strung;
#[path = "worn.rs"]
mod worn;
use self::strung::{Around, Limb, Load, Ride, Skin, Strap};
use super::stage::bar;
use super::{act, Scene};
use crate::human::limbs::{smooth, yaw_of, Gaze, Hand, Limbs, OPEN};
use crate::human::motion::wrap;
use crate::human::Pose;
use glam::{Quat, Vec2, Vec3};
use super::goods::Look;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

type P = [f32; 10];
type C3 = [f32; 3];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Sling,
    Pack,
    Duffle,
}
// Measures of a bag: metres, kg. Its own directions: x along its width, y up, z to its front; the origin is in the middle of its bottom
struct Spec {
    kg: f32,
    grip: Vec3,  // where a hand holds it
    com: Vec3,   // where its weight is
    half: f32,   // how thick it is towards the leg, half
    long: f32,   // how long along it, half
    top: f32,    // the rim, closed
    out: f32,    // the arm held off the body
    swing: f32,  // how much of the arm's recorded swing is left
    lean: f32,   // the back leans away from it
    quick: f32,  // how stiffly the arm holds it: radians a second
    place: Vec3, // where it is set down: to the hand's side, ahead of the hips
}
impl Kind {
    // what the inventory keeps the others by (goods.rs)
    pub fn of(l: Look) -> Option<Kind> {
        match l { Look::Sling => Some(Kind::Sling), Look::Pack => Some(Kind::Pack), Look::Duffle => Some(Kind::Duffle), _ => None }
    }
    // from its bottom to its middle
    pub fn middle(self) -> Vec3 {
        Vec3::Y * self.spec().top * 0.5
    }
    pub const ALL: [Kind; 3] = [Kind::Sling, Kind::Pack, Kind::Duffle];
    pub fn name(self) -> &'static str {
        match self { Kind::Sling => "Sling", Kind::Pack => "Backpack", Kind::Duffle => "Duffle" }
    }
    pub fn kg(self) -> f32 {
        self.spec().kg
    }
    pub fn named(n: &str) -> Option<Kind> {
        match n { "sling" => Some(Kind::Sling), "pack" => Some(Kind::Pack), "duffle" => Some(Kind::Duffle), _ => None }
    }
    // the straps a hand closes on
    fn grips(self) -> &'static [usize] {
        if self == Kind::Duffle { &[0, 1] } else { &[0] }
    }
    fn spec(self) -> Spec {
        let v = Vec3::new;
        match self {
            Kind::Sling => Spec { kg: 5.0, grip: v(0.0, 0.52, 0.0), com: v(0.0, 0.16, 0.0), half: 0.155, long: 0.17, top: 0.385, out: 0.28, swing: 0.42, lean: 0.015, quick: 22.0, place: v(0.0, 0.0, 0.62) },
            Kind::Pack => Spec { kg: 9.0, grip: v(0.0, 0.560, -0.040), com: v(0.0, 0.20, 0.005), half: 0.125, long: 0.15, top: 0.47, out: 0.27, swing: 0.32, lean: 0.045, quick: 17.0, place: v(0.02, 0.0, 0.53) },
            Kind::Duffle => Spec { kg: 15.0, grip: v(0.0, 0.43, 0.0), com: v(0.0, 0.13, 0.0), half: 0.145, long: 0.30, top: 0.27, out: 0.30, swing: 0.20, lean: 0.10, quick: 13.0, place: v(0.0, 0.0, 0.52) },
        }
    }
}

// ---------------------------------------------------------------- what the hands do while it is searched
// what a hand does: where its fingers would point and its palm look, if its arm let it; x is towards the middle of the body
#[derive(Clone, Copy, PartialEq)]
pub enum Turn {
    Front, // a handle held in front of them
    Side,  // flat against the side
    Rim,   // the near edge of the opening, fingers inside
    Far,   // over the far edge
    In,    // down into it
    Seek,  // feeling about in it: as recorded
    Pinch, // a zip, a knot
    Take,  // something held up to be looked at
    Carry, // hanging at the side
    Lift,  // up at the shoulder, a strap over the fingers
    Nape,  // over their own shoulder, behind it
    Through, // an arm that goes back through a strap
    Push,  // a bag pushed round to the back
    Raise, // a strap held up over the head
    Over,  // laid down on the other shoulder
}
impl Turn {
    fn dirs(self) -> (Vec3, Vec3) {
        let v = Vec3::new;
        match self {
            Turn::Front => (v(0.06, -0.96, 0.20), v(0.12, -0.15, -0.98)),
            Turn::Side => (v(0.12, -0.40, 0.90), v(0.98, -0.05, -0.15)),
            Turn::Rim => (v(0.15, -0.75, 0.64), v(0.35, -0.55, -0.75)),
            Turn::Far => (v(0.15, -0.35, 0.92), v(0.10, -0.92, -0.38)),
            Turn::In | Turn::Seek => (v(0.10, -0.90, 0.42), v(0.75, -0.35, -0.55)),
            Turn::Pinch => (v(0.22, -0.55, 0.80), v(0.55, -0.70, -0.45)),
            Turn::Take => (v(0.42, 0.16, 0.88), v(0.82, 0.28, -0.48)),
            Turn::Carry => (v(0.0, -0.99, 0.10), v(0.97, 0.0, -0.22)),
            Turn::Lift => (v(0.45, 0.45, 0.35), v(0.60, -0.70, -0.30)),
            Turn::Nape => (v(0.25, -0.20, -0.94), v(0.10, -0.96, 0.22)),
            Turn::Through => (v(0.05, -0.80, -0.60), v(0.97, 0.05, -0.20)),
            Turn::Push => (v(0.15, -0.90, -0.38), v(0.92, 0.05, 0.25)),
            Turn::Raise => (v(0.35, 0.92, 0.12), v(0.70, -0.25, -0.62)),
            Turn::Over => (v(0.80, 0.05, -0.58), v(0.15, -0.95, 0.20)),
        }
    }
    // where in the hand the thing is: so far along the fingers (1: their base), so far out of the palm
    fn deep(self) -> (f32, f32) {
        match self { Turn::Pinch => (1.60, 0.030), Turn::In | Turn::Seek => (1.15, 0.030), Turn::Take => (1.08, 0.038), _ => (0.95, 0.020) }
    }
}
#[derive(Clone, Copy)]
struct Key {
    t: f32,
    p: Vec3, // in the bag's place: to the main hand's side, up, away from them. Where the thing held is (Seek: where the recording has it)
    turn: Turn,
    shut: f32,
    stop: bool,
}
// up at a .. b, down again at c .. d
#[derive(Clone, Copy, Default)]
pub struct Ramp(f32, f32, f32, f32);
impl Ramp {
    fn at(&self, t: f32) -> f32 {
        smooth((t - self.0) / (self.1 - self.0)) * (1.0 - smooth((t - self.2) / (self.3 - self.2)))
    }
}
// a strap, the hand (0 the one that carried it), from when to when, and if it has to be found first where it fell
type Grip = (usize, usize, f32, f32, bool);
struct Plan {
    keys: [Vec<Key>; 2], // the hand that carried it, the other one
    down: f32,           // it stands on the floor
    rise: f32,           // they begin to get up
    long: f32,
    zip: Ramp,
    flap: Ramp,
    grips: Vec<Grip>,    // which hand holds which strap
    other: Ramp,         // the other hand is busy
    thing: (f32, f32),   // from when to when something is in the hand
    room: (Vec3, Vec3),  // where the main hand feels about: middle, and how far from it (the other one on its side)
}
fn plan(kind: Kind) -> Plan {
    use Turn::*;
    let v = Vec3::new;
    let k = |t: f32, x: f32, y: f32, z: f32, turn: Turn, shut: f32| Key { t, p: Vec3::new(x, y, z), turn, shut, stop: true };
    let g = |t: f32, x: f32, y: f32, z: f32, turn: Turn, shut: f32| Key { t, p: Vec3::new(x, y, z), turn, shut, stop: false };
    let s = |t: f32, shut: f32| Key { t, p: Vec3::ZERO, turn: Seek, shut, stop: true };
    let still = Form { kind, ..Default::default() };
    // a hand that pulls the zip along
    let zip = |t0: f32, t1: f32, back: bool| -> Vec<Key> {
        (0..=6).map(|i| {
            let u = i as f32 / 6.0;
            let x = if back { 1.0 - u } else { u } * 1.84 - 0.92;
            Key { t: t0 + (t1 - t0) * u, p: still.rim(x) + Vec3::new(0.0, 0.016, 0.0), turn: Pinch, shut: 0.80, stop: i == 0 || i == 6 }
        }).collect()
    };
    let h = kind.spec().grip;
    match kind {
        Kind::Pack => {
            let mut a = vec![k(1.12, h.x, h.y, h.z, Front, 1.0), k(1.30, h.x, h.y + 0.004, h.z - 0.008, Front, 0.15)];
            a.extend(zip(1.80, 2.55, false));
            a.extend([
                k(2.95, 0.05, 0.485, 0.02, Far, 0.50), k(3.40, 0.05, 0.375, 0.15, Far, 0.40), g(3.75, 0.05, 0.47, 0.05, In, 0.20), s(4.15, 0.25), s(5.35, 0.30),
                k(5.70, 0.05, 0.270, 0.035, In, 0.55), k(5.85, 0.05, 0.270, 0.035, In, 0.60), g(6.20, 0.06, 0.44, -0.02, In, 0.60), k(6.65, 0.06, 0.60, -0.15, Take, 0.60), k(7.25, 0.055, 0.61, -0.15, Take, 0.60),
                g(7.65, 0.06, 0.46, -0.02, In, 0.60), k(8.05, 0.05, 0.285, 0.035, In, 0.60), k(8.20, 0.05, 0.295, 0.035, In, 0.15), s(8.55, 0.25), s(9.45, 0.30),
                g(9.80, 0.05, 0.47, 0.05, In, 0.20), k(10.10, 0.05, 0.375, 0.155, Far, 0.40), k(10.50, 0.06, 0.485, 0.02, Far, 0.50),
            ]);
            a.extend(zip(10.85, 11.50, true));
            a.extend([k(11.85, h.x, h.y - 0.015, h.z - 0.010, Front, 0.15), k(12.0, h.x, h.y, h.z, Front, 1.0)]);
            let b = vec![
                k(1.25, -0.17, 0.27, -0.05, Side, 0.15), k(2.55, -0.17, 0.27, -0.05, Side, 0.15), g(2.80, -0.13, 0.43, -0.11, Rim, 0.30), k(3.05, -0.075, 0.445, -0.045, Rim, 0.70), k(3.40, -0.08, 0.440, -0.075, Rim, 0.70),
                k(3.95, -0.08, 0.440, -0.075, Rim, 0.70), g(4.25, -0.06, 0.49, -0.02, In, 0.20), s(4.60, 0.25), s(5.30, 0.30), g(5.62, -0.07, 0.49, -0.03, In, 0.20), k(5.95, -0.08, 0.440, -0.075, Rim, 0.70),
                k(8.10, -0.08, 0.440, -0.075, Rim, 0.70), g(8.40, -0.06, 0.49, -0.02, In, 0.20), s(8.75, 0.25), s(9.40, 0.30), g(9.72, -0.07, 0.49, -0.03, In, 0.20), k(10.02, -0.08, 0.445, -0.06, Rim, 0.70),
                k(10.50, -0.08, 0.465, -0.03, Rim, 0.70), k(10.90, -0.17, 0.28, -0.05, Side, 0.15), k(12.0, -0.17, 0.28, -0.05, Side, 0.15), k(12.6, -0.20, 0.34, -0.10, Side, 0.10),
            ];
            Plan { keys: [a, b], down: 1.12, rise: 12.05, long: 13.80, zip: Ramp(1.80, 2.55, 10.85, 11.50), flap: Ramp(2.97, 3.42, 10.10, 10.52), grips: vec![(0, 0, -1.0, 1.24, false), (0, 0, 11.88, 99.0, true)], other: Ramp(0.62, 1.25, 11.95, 12.60), thing: (5.70, 8.12), room: (v(0.060, 0.300, 0.030), v(0.048, 0.026, 0.035)) }
        }
        Kind::Duffle => {
            let mut a = vec![k(1.12, h.x, h.y, h.z, Front, 1.0), k(1.30, 0.0, 0.40, 0.0, Front, 0.15)];
            a.extend(zip(1.82, 2.65, false));
            a.extend([
                k(3.02, 0.10, 0.275, 0.01, Far, 0.50), k(3.42, 0.10, 0.240, 0.105, Far, 0.50), g(3.75, 0.12, 0.32, 0.04, In, 0.20), s(4.10, 0.25), s(5.50, 0.30),
                k(5.85, 0.10, 0.145, 0.01, In, 0.55), k(6.00, 0.10, 0.145, 0.01, In, 0.60), g(6.35, 0.10, 0.34, -0.03, In, 0.60), k(6.85, 0.09, 0.50, -0.15, Take, 0.60), k(7.45, 0.085, 0.51, -0.15, Take, 0.60),
                g(7.85, 0.10, 0.34, -0.02, In, 0.60), k(8.25, 0.13, 0.165, 0.01, In, 0.60), k(8.40, 0.13, 0.175, 0.01, In, 0.15), s(8.75, 0.25), s(9.75, 0.30),
                g(10.08, 0.12, 0.32, 0.06, In, 0.20), k(10.38, 0.10, 0.245, 0.105, Far, 0.50), k(10.75, 0.12, 0.275, 0.01, Far, 0.50),
            ]);
            a.extend(zip(11.10, 11.85, true));
            a.extend([g(12.15, -0.02, 0.30, 0.12, Far, 0.20), k(12.50, 0.02, 0.17, 0.200, Far, 0.80), g(12.85, 0.01, 0.34, 0.10, Front, 0.90), k(13.20, h.x, h.y, h.z, Front, 1.0)]);
            let b = vec![
                k(1.30, -0.30, 0.20, -0.04, Side, 0.20), k(2.65, -0.30, 0.20, -0.04, Side, 0.20), g(2.90, -0.16, 0.33, -0.08, Rim, 0.30), k(3.12, -0.10, 0.265, -0.012, Rim, 0.70), k(3.42, -0.105, 0.240, -0.10, Rim, 0.70),
                g(3.72, -0.11, 0.33, -0.04, In, 0.20), s(4.05, 0.25), s(5.55, 0.30), g(5.85, -0.12, 0.32, -0.05, In, 0.20), k(6.15, -0.10, 0.240, -0.105, Rim, 0.70), k(8.25, -0.10, 0.240, -0.105, Rim, 0.70),
                g(8.55, -0.11, 0.32, -0.04, In, 0.20), s(8.88, 0.25), s(9.70, 0.30), g(10.0, -0.12, 0.32, -0.05, In, 0.20), k(10.30, -0.105, 0.240, -0.10, Rim, 0.70), k(10.75, -0.10, 0.268, -0.012, Rim, 0.70),
                k(11.12, -0.30, 0.20, -0.04, Side, 0.20), k(11.85, -0.30, 0.20, -0.04, Side, 0.20), g(12.20, -0.10, 0.24, -0.17, Rim, 0.30), k(12.50, -0.02, 0.16, -0.200, Rim, 0.85),
                g(12.85, -0.03, 0.34, -0.10, Front, 0.85), k(13.15, -0.05, 0.415, -0.030, Front, 0.70), k(13.60, -0.14, 0.42, -0.10, Front, 0.30),
            ];
            Plan { keys: [a, b], down: 1.12, rise: 13.30, long: 15.05, zip: Ramp(1.82, 2.65, 11.10, 11.85), flap: Ramp(3.10, 3.44, 10.38, 10.77), grips: vec![(0, 0, -1.0, 1.24, false), (1, 0, -1.0, 1.24, false), (0, 0, 12.52, 99.0, true), (1, 1, 12.52, 13.15, true), (1, 0, 13.15, 99.0, false)], other: Ramp(0.66, 1.30, 13.26, 13.90), thing: (5.85, 8.32), room: (v(0.150, 0.160, 0.005), v(0.100, 0.022, 0.035)) }
        }
        Kind::Sling => {
            let tug = |t: f32, s: f32| [k(t, 0.030 * s, 0.345, -0.030, Pinch, 0.85), k(t + 0.28, 0.072 * s, 0.375, -0.050, Pinch, 0.85), k(t + 0.54, 0.034 * s, 0.350, -0.030, Pinch, 0.85), k(t + 0.90, 0.100 * s, 0.385, -0.060, Pinch, 0.85)];
            let mut a = vec![k(1.28, h.x, h.y, h.z, Front, 1.0), k(1.46, 0.02, 0.49, -0.02, Front, 0.15)];
            a.extend(tug(1.85, 1.0));
            a.extend([
                k(3.05, 0.035, 0.385, 0.00, In, 0.35), k(3.55, 0.150, 0.335, 0.02, Far, 0.50), g(3.85, 0.09, 0.42, 0.01, In, 0.20), s(4.20, 0.25), s(5.50, 0.30),
                k(5.85, 0.03, 0.205, 0.03, In, 0.55), k(6.00, 0.03, 0.205, 0.03, In, 0.60), g(6.35, 0.05, 0.38, -0.03, In, 0.60), k(6.85, 0.06, 0.48, 0.03, Take, 0.60), k(7.45, 0.055, 0.49, 0.03, Take, 0.60),
                g(7.85, 0.05, 0.38, -0.01, In, 0.60), k(8.20, 0.05, 0.215, 0.03, In, 0.60), k(8.35, 0.05, 0.225, 0.03, In, 0.15), s(8.70, 0.25), s(9.60, 0.30),
                g(9.92, 0.10, 0.40, 0.01, In, 0.20), k(10.22, 0.150, 0.335, 0.02, Far, 0.50), k(10.72, 0.035, 0.385, 0.00, In, 0.50),
            ]);
            a.extend(tug(11.0, 1.0));
            a.extend([k(12.20, 0.02, 0.48, -0.03, Front, 0.20), k(12.40, h.x, h.y, h.z, Front, 1.0)]);
            let mut b = vec![k(1.55, -0.05, 0.40, -0.06, Pinch, 0.40)];
            b.extend(tug(1.90, -1.0));
            b.extend([
                k(3.05, -0.035, 0.385, 0.00, In, 0.35), k(3.55, -0.150, 0.335, 0.00, Rim, 0.60), k(4.10, -0.150, 0.335, 0.00, Rim, 0.60), g(4.40, -0.09, 0.41, -0.01, In, 0.20), s(4.75, 0.25), s(5.45, 0.30),
                g(5.75, -0.10, 0.41, -0.01, In, 0.20), k(6.05, -0.150, 0.335, 0.00, Rim, 0.60), k(8.30, -0.150, 0.335, 0.00, Rim, 0.60), g(8.60, -0.09, 0.41, -0.01, In, 0.20), s(8.93, 0.25), s(9.55, 0.30),
                g(9.85, -0.10, 0.41, 0.00, In, 0.20), k(10.15, -0.150, 0.335, 0.00, Rim, 0.60), k(10.72, -0.035, 0.385, 0.00, In, 0.50),
            ]);
            b.extend(tug(11.04, -1.0));
            b.extend([k(12.20, -0.07, 0.40, -0.07, Pinch, 0.50), k(12.70, -0.14, 0.42, -0.12, Pinch, 0.20)]);
            Plan { keys: [a, b], down: 1.28, rise: 12.45, long: 14.30, zip: Ramp(1.90, 2.75, 11.05, 11.85), flap: Ramp(3.07, 3.57, 10.22, 10.74), grips: vec![(0, 0, -1.0, 1.40, false), (0, 0, 12.26, 99.0, true)], other: Ramp(0.86, 1.55, 12.40, 13.0), thing: (5.85, 8.28), room: (v(0.065, 0.225, 0.030), v(0.055, 0.022, 0.040)) }
        }
    }
}
// between the keys, on a curve that stops where it has to
fn along(k: &[Key], t: f32, seek: Vec3) -> (Vec3, Turn, Turn, f32, f32) {
    let i = k.iter().rposition(|k| k.t <= t).unwrap_or(0).min(k.len() - 2);
    let (a, b) = (&k[i], &k[i + 1]);
    let at = |k: &Key| if k.turn == Turn::Seek { seek } else { k.p };
    let long = b.t - a.t;
    let u = ((t - a.t) / long).clamp(0.0, 1.0);
    let slope = |j: usize| if k[j].stop || j == 0 || j + 1 == k.len() { Vec3::ZERO } else { (at(&k[j + 1]) - at(&k[j - 1])) / (k[j + 1].t - k[j - 1].t) };
    let (m0, m1) = (slope(i) * long, slope(i + 1) * long);
    let (u2, u3) = (u * u, u * u * u);
    let p = if a.stop && b.stop {
        // from rest to rest as hands do: off gently, there gently
        at(a).lerp(at(b), u3 * (10.0 - 15.0 * u + 6.0 * u2))
    } else {
        at(a) * (2.0 * u3 - 3.0 * u2 + 1.0) + m0 * (u3 - 2.0 * u2 + u) + at(b) * (3.0 * u2 - 2.0 * u3) + m1 * (u3 - u2)
    };
    let w = smooth(u);
    (p, a.turn, b.turn, w, a.shut + (b.shut - a.shut) * w)
}
// there and back again between 0 and n, slowing at the ends
fn sway(x: f32, n: f32) -> f32 {
    let y = x.rem_euclid(2.0 * n);
    let d = if y > n { 2.0 * n - y } else { y };
    let e = d.min(n - d);
    let e = e + ((e * e + 36.0).sqrt() - e) * (1.0 - smooth(e / (n * 0.5)));
    if d < n * 0.5 { e } else { n - e }
}
// Where an elbow lies, from where the wrist is (from the shoulder, in lengths of the arm; x out to its side, y up the back, z ahead of the chest):
// fitted to recorded arms at work, tools/elbowrule.py; half of them are within 6 degrees of it
const ELBOW: [[f32; 3]; 10] = [[0.2435, -0.7928, -0.3491], [-0.4608, -0.0259, -0.4171], [0.0356, -0.2299, 0.5373], [0.1895, -0.3872, 0.0777], [0.0047, -0.0428, 0.4962], [-0.4860, 0.3991, -0.1478], [0.3571, 0.6013, 0.3769], [0.3701, -0.1237, -0.2599], [0.0890, 0.1044, -0.2885], [-0.2262, 0.1671, 0.2048]];
fn elbow_rule(w: Vec3) -> Vec3 {
    let w = w.clamp_length_max(1.0);
    let x = [1.0, w.x, w.y, w.z, w.x * w.x, w.y * w.y, w.z * w.z, w.x * w.y, w.x * w.z, w.y * w.z];
    x.iter().zip(&ELBOW).map(|(x, c)| Vec3::from_array(*c) * *x).sum()
}
// the chest's directions: left, up, ahead
fn chest(l: &Limbs) -> [Vec3; 3] {
    let up = (l.at("neck01") - l.hips()).normalize_or(Vec3::Y);
    let left = (l.joint("upperarm01", 0) - l.joint("upperarm01", 1)).reject_from(up).normalize_or(Vec3::X);
    [left, up, left.cross(up)]
}
// an arm at work: where its forearm and elbow pointed in the last picture, and how its hand is turned
#[derive(Clone, Copy)]
struct Work {
    on: bool,
    fore: Vec3,
    pole: Vec3,
    q: Quat,
    side: f32,
    bend: f32,
    roll: f32,
}
impl Work {
    const NONE: Work = Work { on: false, fore: Vec3::ZERO, pole: Vec3::ZERO, q: Quat::IDENTITY, side: 0.0, bend: 0.0, roll: 0.0 };
    fn see(&mut self, l: &Limbs, s: usize) {
        let (a, b, c) = (l.joint("upperarm01", s), l.joint("lowerarm01", s), l.joint("wrist", s));
        self.fore = (c - b).normalize_or(-Vec3::Y);
        self.pole = (b - a).reject_from((c - a).normalize_or(-Vec3::Y)).normalize_or(self.pole.normalize_or(-Vec3::Z));
    }
    // a hand that would like its fingers and palm there, on this forearm: the wrist gives a little, the forearm turns a little
    fn hand(&mut self, l: &Limbs, s: usize, fingers: Vec3, palm: Vec3, from: Quat, dt: f32) -> Quat {
        if !self.on {
            self.see(l, s);
            (self.on, self.q) = (true, from);
        }
        let u = self.fore;
        let bent = u.angle_between(fingers);
        const GIVE: f32 = 0.50;
        let b = GIVE * (bent / GIVE).tanh();
        let swing = Quat::from_axis_angle(u.cross(fingers).normalize_or(u.any_orthonormal_vector()), b);
        // 0: the palm faces the way the elbow folds (inwards on a hanging arm), up: it turns to the back
        let hand = [1.0f32, -1.0][s];
        let n = self.pole.cross(u).normalize_or(Vec3::X) * hand;
        let o = u.cross(n) * hand;
        let raw = palm.dot(o).atan2(palm.dot(n));
        const MID: f32 = 0.30;
        let mut d = wrap(raw - MID);
        if d.abs() > 2.4 && d * self.side < 0.0 {
            d += TAU * self.side.signum();
        }
        self.side = d;
        let roll = MID + 1.05 * (d / 1.05).tanh();
        let q = l.hand(s, swing * u, swing * (n * roll.cos() + o * roll.sin()));
        let far = self.q.angle_between(q);
        let go = (far * (1.0 - (-dt * 13.0).exp())).min(4.5 * dt);
        self.q = if far > 1e-4 { self.q.slerp(q, go / far).normalize() } else { q };
        (self.bend, self.roll) = (b, roll);
        self.q
    }
}

// ---------------------------------------------------------------- being carried, being searched
const SPEED: f32 = 25.0; // pictures of the recorded kneel in a second, while they search
const HEAVE: f32 = 1.38; // getting up takes this much longer with a full bag
const ARM: f32 = 0.036; // a forearm is this thick, from its middle
const GRIP: f32 = 0.034; // half of what a hand covers of a strap
pub const FIST: Hand = Hand { c: [[0.45, 0.60, 0.55], [1.20, 1.40, 0.80], [1.22, 1.45, 0.82], [1.25, 1.45, 0.82], [1.25, 1.42, 0.80]], thumb: 0.85 };
struct Dig {
    t: f32,
    plan: Plan,
    way: f32,
    home: Vec3,                        // under the hips while they are down
    shift: Vec3,
    from: [(Vec3, Quat, Quat); 2],     // the feet as they stood
    to: [(Vec3, Quat, Quat); 2],       // and while they are down
    place: (Vec3, Quat),
    lean: Quat,                        // as the ground is
    seen: [(Vec3, Vec3); 2],           // the recorded hands: their middle, how far they go from it
    toe: [Vec3; 2],                    // from the ankle
}
pub struct Bag {
    pub kind: Kind,
    pub place: usize, // 0 in the left hand, 1 in the right, 2 on the back
    hand: usize,      // the hand that has it, or had it last
    go: f32,          // on its way there: 0 just left .. 1 arrived
    came: usize,      // and where from (3: from behind them; 4: from where it lay or stood)
    from: (Vec3, Quat), // where it was then, as seen from the hips
    arm: f32,         // how much the arm is this bag's; climbing and falling need it themselves
    next: bool,       // it is to be searched as soon as they stand still
    home: bool,       // and goes on the back again after that
    rate: f32,        // how fast they search
    hasty: bool,
    pub at: Vec3,
    pub rot: Quat,
    form: Form,
    fresh: bool,
    load: Load,
    straps: Vec<Strap>,
    found: [Vec3; 2], // how far from its plan a hand finds a strap
    hold: Vec3, // the loaded hand gives way
    hold_v: Vec3,
    goal: Vec3,
    slosh_v: Vec3,
    squash_v: f32,
    rock: [f32; 2],
    rock_v: [f32; 2],
    bend: [f32; 3],
    bend_v: [f32; 3],
    tail: [Vec3; 2], // the hands in the last picture
    bow: [Vec3; 2],  // where the elbows point
    knees: [Vec3; 2], // and the knees, while they go down with it: a nearly straight leg has no side of its own, so they turn no faster than a body can
    work: [Work; 2],
    run: f32,        // how much they run, evened out
    lazy: [f32; 2],  // how far an arm swings, evened out
    gaze: Gaze,
    dig: Option<Dig>,
    thing: Option<(Vec3, Vec3)>,
    low: f32,        // the ground under it
    mid: Mid,
    fit: Option<worn::Fit>,
    laid: Vec<(usize, Vec<(Vec3, Vec3)>)>, // straps that lie on the body, and how much they do
    wraps: [f32; 3],
    mv: Option<moves::Move>, // on its way from hand to hand, to the back, to the ground
    stood: Option<(Vec3, Quat)>, // it was set down there
    idle: f32,       // for how long it has lain still
    led: Option<Loose>, // the arm as this bag had it in this picture
    led1: Option<Loose>, // and the other one, at the end of a move
    trunk: Option<moves::Torso>, // their body, while it goes around it
    worn_in: f32,    // how much the body bears it on the back
    pub kg: f32,     // with what is in it now
    lead: Option<(Vec3, Quat)>, // lying in the world it goes where its body goes (stage.rs), the straps follow
    posture: [f32; 5], // what it does to the back (forward, turned, to the left) and to the arms
    pub miss: f32,   // how far the hand that has it is from where it should be
    pub slip: f32,   // how far the strap is from the hand that holds it, for measuring
}
// what the first half of a step leaves to the second
#[derive(Clone, Copy, Default)]
struct Mid {
    way: f32,
    run: f32,
    lies: f32,
    heading: f32,
    bar: Vec3,         // the hole of the closed hand, as the hand sees it
    busy: [f32; 2],
    inner: [f32; 2],
    turn: Quat,
}
// an arm that was led and is let go: it goes back to its own movement little by little
#[derive(Clone, Copy, Default)]
struct Loose {
    shut: f32,
    w: f32,
    at: Vec3,
    turn: Quat,
}
// everything they carry
#[derive(Default)]
pub struct Bags {
    pub on: [Option<Box<Bag>>; 3],
    loose: [Loose; 2],
    lies: Vec<Box<Bag>>,  // on the ground
    orders: moves::Orders, // what is still to be done, one after the other
    errand: Option<moves::Errand>, // on the way to one that lies there
    then: Option<(Kind, bool)>, // and that one is to be searched, and goes on the back again
    keys: f32,
    posture: ([f32; 5], [f32; 5], f32), // what all of them did to the body in the last picture; what is left of it, and since when
    pub said: Option<&'static str>,
}
impl Bags {
    pub fn find(&self, k: Kind) -> Option<usize> {
        self.on.iter().position(|b| b.as_ref().is_some_and(|b| b.kind == k))
    }
    // where it is now: its middle
    pub fn pose(&self, k: Kind) -> Option<(Vec3, Quat)> {
        self.on.iter().flatten().chain(&self.lies).find(|b| b.kind == k && !b.fresh).map(|b| (b.at + b.rot * k.middle(), b.rot))
    }
    pub fn weigh(&mut self, k: Kind, kg: f32) {
        self.on.iter_mut().flatten().filter(|b| b.kind == k).for_each(|b| b.kg = kg);
    }
    // places count from somewhere else now (world.rs)
    pub fn recentre(&mut self, by: Vec3) {
        self.errand = None;
        for b in self.on.iter_mut().flatten().chain(&mut self.lies) {
            b.at += by;
            b.load.x += by;
            b.load.was = None;
            b.load.legs.iter_mut().for_each(|l| (l.a, l.b) = (l.a + by, l.b + by));
            b.straps.iter_mut().for_each(|s| s.shift(by, Quat::IDENTITY));
            b.tail.iter_mut().for_each(|t| *t += by);
            for p in [&mut b.goal, &mut b.hold] {
                if *p != Vec3::ZERO {
                    *p += by; // (nothing yet: 0)
                }
            }
            for p in [&mut b.stood, &mut b.lead].into_iter().flatten() {
                p.0 += by;
            }
        }
    }
    // one is on its way to a hand, to the back or to the ground, or is about to be
    pub fn moving(&self) -> bool {
        self.handling() || self.waiting() || self.then.is_some() || self.on.iter().flatten().any(|b| b.go < 1.0)
    }
    pub fn any(&self) -> bool {
        self.on.iter().any(|b| b.is_some())
    }
    pub fn in_hand(&self) -> bool {
        self.on[0].is_some() || self.on[1].is_some()
    }
    // they are searching one, or about to
    pub fn digging(&self) -> bool {
        self.on.iter().flatten().any(|b| b.next || b.dig.is_some())
    }
    // somebody wants to be off
    pub fn hurry(&mut self, on: bool) {
        self.on.iter_mut().flatten().for_each(|b| b.hasty = on);
    }
    // where one stands open on the ground, for the grass
    pub fn open(&self) -> Option<Vec3> {
        self.on.iter().flatten().find(|b| b.mid.lies > 0.0).or(self.lies.last()).map(|b| b.at + Vec3::Y * 0.10)
    }
    pub fn mesh(&self, eye: Vec3, o: &mut Vec<P>) {
        self.on.iter().flatten().chain(self.lies.iter().filter(|b| b.at.distance(eye) < 90.0)).for_each(|b| b.draw(o));
    }
}
const TRIP: f32 = 0.95; // seconds from a hand to the back, or the other way round
fn twin(p: &Pose) -> Pose {
    Pose { r: p.r.clone(), t: p.t.clone(), blink: p.blink }
}
// before the muscles: what the arms do
pub fn step(s: &mut Scene, dt: f32) {
    moves::next(s, dt);
    if !s.bags.any() && s.bags.loose.iter().all(|l| l.w <= 0.0) {
        return;
    }
    let mut all = std::mem::take(&mut s.bags);
    let pair = all.on[0].is_some() && all.on[1].is_some();
    let mut led = [None; 2];
    for i in [2, 0, 1] {
        if let Some(b) = &mut all.on[i] {
            b.step(s, dt, pair);
            if b.led.is_some() {
                led[b.hand] = b.led;
            }
        }
    }
    for b in all.on.iter_mut().flatten() {
        let l = b.led1.take();
        led[1 - b.hand] = led[1 - b.hand].or(l);
    }
    let way = s.mover.as_ref().map_or(0.0, |m| m.facing());
    // a weight that is gone from one moment to the next: the body comes back little by little
    let now: [f32; 5] = std::array::from_fn(|i| all.on.iter().flatten().map(|b| b.posture[i]).sum());
    let (was, rest, t) = &mut all.posture;
    let left = 1.0 - smooth(*t / 0.45);
    if (0..5).any(|i| (was[i] - now[i]).abs() > 0.022) {
        (*rest, *t) = (std::array::from_fn(|i| rest[i] * left + was[i] - now[i]), 0.0);
    } else {
        *t += dt;
    }
    *was = now;
    let w = 1.0 - smooth(*t / 0.45);
    if w > 0.0 && rest.iter().any(|r| r.abs() > 1e-4) && s.on_their_feet() && !s.pose.r.is_empty() {
        let r = rest.map(|r| r * w);
        let pose = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
        let mut l = Limbs::new(&s.rig, &s.d, &s.rest, pose, way);
        l.lean(&[0.0, 0.0, 0.0, 0.0, r[0], r[1], r[2], 0.0]);
        (0..2).for_each(|i| l.raise(i, Quat::from_axis_angle(l.face() * Vec3::Z, r[3 + i])));
        s.pose = l.pose;
    }
    // arms nobody leads any more
    for h in 0..2 {
        if let Some(l) = led[h] {
            all.loose[h] = l;
        } else if all.loose[h].w > 0.0 {
            let o = &mut all.loose[h];
            o.w = (o.w - dt / 0.32).max(0.0);
            let (o, w, f) = (*o, smooth(all.loose[h].w), Quat::from_rotation_y(way));
            if w > 0.0 && s.on_their_feet() && !s.pose.r.is_empty() {
                let pose = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
                let mut l = Limbs::new(&s.rig, &s.d, &s.rest, pose, way);
                let to = l.joint("wrist", h).lerp(l.joint("upperarm01", h) + f * o.at, w);
                let (turn, pole) = (l.held("wrist", h).slerp(f * o.turn, w), l.elbow(h, to));
                l.arm(h, to, turn, pole, smooth(w * 5.0));
                l.fingers(h, &OPEN.mix(&FIST, w * o.shut), w);
                s.pose = l.pose;
            }
        }
    }
    // set down: nobody has it any more
    for i in 0..2 {
        if all.on[i].as_ref().is_some_and(|b| b.place == moves::GROUND) {
            let b = all.on[i].take().unwrap();
            all.lies.push(b.let_go());
        }
    }
    s.bags = all;
    // to be searched: as soon as it is in the hand and they stand. Done with it: back where it was
    if let (Some((k, home)), false, false) = (s.bags.then, s.bags.handling(), s.bags.waiting()) {
        s.bags.then = None;
        if let Some(b) = s.bags.on[..2].iter_mut().flatten().find(|b| b.kind == k) {
            (b.next, b.home, b.hasty, b.rate) = (true, home, false, 1.0);
        }
    }
    let still = s.mover.as_ref().is_some_and(|m| m.speed() < 0.3);
    for i in 0..2 {
        let Some(b) = &mut s.bags.on[i] else { continue };
        if b.mv.is_some() {
            continue;
        }
        if b.next && b.go >= 1.0 && still {
            b.next = false;
            let mut b = s.bags.on[i].take().unwrap();
            b.begin(s);
            s.bags.on[i] = Some(b);
        } else if b.home && !b.next && b.dig.is_none() && b.go >= 1.0 {
            b.home = false;
            let k = b.kind;
            let _ = s.bag_to(k, Some(2));
        }
    }
}
// after the muscles and the clothes: the bags themselves
pub fn hang(s: &mut Scene, dt: f32) {
    if !s.bags.any() && s.bags.lies.is_empty() {
        return;
    }
    let mut all = std::mem::take(&mut s.bags);
    all.on.iter_mut().flatten().for_each(|b| b.hang(s, dt));
    let me = s.world_hips();
    all.lies.iter_mut().filter(|b| b.at.distance(me) < 60.0).for_each(|b| b.tumble(s, dt));
    s.bags = all;
}
impl Scene {
    // kneel down and look through it
    pub fn bag_search(&mut self, kind: Kind) -> Result<(), &'static str> {
        if self.bags.digging() {
            return Err("still busy with a bag");
        }
        if !act::free_to_act(&self.act, self) || self.act.holds() {
            return Err("not now");
        }
        let Some(at) = self.bags.find(kind) else { return Err("it is not with them") };
        let hand = if at < 2 { at } else if self.bags.on[1].is_none() { 1 } else { 0 };
        if self.bags.on[1 - hand].is_some() || at == 2 && self.bags.on[hand].is_some() {
            return Err("that takes both hands");
        }
        let way = self.mover.as_ref().map_or(0.0, |m| m.facing());
        lay(self, kind, hand, way, self.world_hips())?;
        if at == 2 {
            self.bag_to(kind, Some(hand))?;
        }
        self.act.stand_up();
        self.bags.then = Some((kind, at == 2));
        Ok(())
    }
    // the nearest to hand
    pub fn bag_search_any(&mut self) -> Result<(), &'static str> {
        let k = [1, 0, 2].iter().find_map(|i| self.bags.on[*i].as_ref().map(|b| b.kind));
        self.bag_search(k.ok_or("no bag at hand")?)
    }
}
// One that nobody has: it stands there, its straps fallen beside it
pub(super) fn left(kind: Kind, at: Vec3, rot: Quat) -> Box<Bag> {
    let mut b = Bag::new(kind, 1);
    let k = kind.spec();
    b.form.hang = 0.0;
    let (ends, skin) = (b.form.ends(), b.form.skin());
    b.straps = b.form.straps(&ends, Vec3::ZERO, Quat::IDENTITY);
    (b.load.x, b.load.q) = (k.com, Quat::IDENTITY);
    let toss = match kind { Kind::Pack => Vec3::new(0.0, 0.1, -0.9), Kind::Duffle => Vec3::new(0.0, 0.3, 1.5), Kind::Sling => Vec3::new(-0.3, 0.2, -1.2) };
    for (i, s) in b.straps.iter_mut().enumerate() {
        Load::take(s, None, [Vec3::ZERO; 2], if i == 1 { toss * Vec3::new(1.0, 1.0, -1.0) } else { toss });
    }
    let around = Around { skin: &skin, com: k.com, hands: vec![None; ends.len()], ends, legs: Default::default(), gives: 1.0, floor: 0.0, slope: (Vec2::ZERO, Vec2::ZERO), rubs: true, tame: 0.0, stands: Some((Vec3::ZERO, Quat::IDENTITY, 1.0)), ride: None };
    for _ in 0..240 {
        b.load.step(&mut b.straps, &around, 1.0 / 60.0);
    }
    b.straps.iter_mut().for_each(|s| s.shift(at, rot));
    (b.load.x, b.load.q, b.load.v, b.load.w) = (at + rot * k.com, rot, Vec3::ZERO, Vec3::ZERO);
    (b.at, b.rot, b.fresh) = (at, rot, false);
    Box::new(b).let_go()
}
// where it is set down, and how the ground lies there
pub fn lay(s: &Scene, kind: Kind, hand: usize, way: f32, hips: Vec3) -> Result<(Vec3, Quat), &'static str> {
    let (f, k, high) = (Quat::from_rotation_y(way), kind.spec(), s.act.ground());
    let p = hips + f * Vec3::new(k.place.x * [1.0, -1.0][hand], 0.0, k.place.z - 0.12);
    let g = |x: f32, z: f32| { let q = p + f * Vec3::new(x, 0.0, z); s.stage.ground(Vec2::new(q.x, q.z), high, 0.40) };
    let (y, e) = (g(0.0, 0.0), 0.18);
    let n = f * Vec3::new(g(-e, 0.0) - g(e, 0.0), 2.0 * e, g(0.0, -e) - g(0.0, e)).normalize();
    if (y - high).abs() > 0.22 || n.y < 0.93 {
        return Err("the ground is too steep here");
    }
    if s.stage.out(Vec2::new(p.x, p.z), y, 0.10).length() > 0.04 {
        return Err("something is in the way");
    }
    Ok((Vec3::new(p.x, y, p.z), Quat::from_rotation_arc(Vec3::Y, n)))
}
// words in a script line: "bag pack right", "bag pack back", "bag none", "dig"
pub fn cue(s: &mut Scene, q: &[&str]) {
    if let Some(i) = q.iter().position(|x| *x == "bag") {
        let to = match q.get(i + 2) { Some(&"left") => Some(0), Some(&"back") => Some(2), Some(&"away") => None, _ => Some(1) };
        match q.get(i + 1).and_then(|n| Kind::named(n)) {
            Some(k) if q.get(i + 2) == Some(&"down") => { let _ = s.bag_down(k, false); }
            Some(k) if q.get(i + 2) == Some(&"fall") => { let _ = s.bag_down(k, true); }
            Some(k) => { let _ = s.bag_to(k, to); }
            None => s.bags = Bags::default(),
        }
    }
    if q.contains(&"dig") {
        if let Err(why) = s.bag_search_any() {
            println!("no search: {why}");
        }
    }
}
impl Bag {
    pub fn new(kind: Kind, place: usize) -> Bag {
        let hand = place.min(1);
        let k = kind.spec();
        Bag {
            kind, place, hand, go: 1.0, came: place, from: (Vec3::ZERO, Quat::IDENTITY), arm: 1.0, next: false, home: false, rate: 1.0, hasty: false, at: Vec3::ZERO, rot: Quat::IDENTITY,
            form: Form { kind, side: [1.0, -1.0][hand], hang: 1.0, ..Default::default() }, fresh: true,
            load: Load { x: Vec3::ZERO, v: Vec3::ZERO, q: Quat::IDENTITY, w: Vec3::ZERO, kg: k.kg, size: Vec3::new(k.long, k.top * 0.5, k.half), legs: Default::default(), was: None },
            straps: vec![], found: [Vec3::ZERO; 2], hold: Vec3::ZERO, hold_v: Vec3::ZERO, goal: Vec3::ZERO, slosh_v: Vec3::ZERO, squash_v: 0.0, rock: [0.0; 2], rock_v: [0.0; 2], bend: [0.0; 3],
            bend_v: [0.0; 3], tail: [Vec3::ZERO; 2], bow: [Vec3::ZERO; 2], knees: [Vec3::ZERO; 2], work: [Work::NONE; 2], run: 0.0, lazy: [0.0; 2], gaze: Gaze::default(), dig: None, thing: None, low: 0.0, mid: Mid::default(), fit: None, laid: vec![],
            wraps: [0.0; 3], mv: None, stood: None, idle: 0.0, led: None, led1: None, trunk: None, worn_in: 0.0, posture: [0.0; 5], miss: 0.0, kg: k.kg, lead: None, slip: 0.0,
        }
    }
    fn clip(&self) -> String {
        format!("{}{}", if self.kind == Kind::Sling { "bag_squat" } else { "bag_kneel" }, ["_m", ""][self.hand])
    }
    // the recorded picture for a moment, the one it fades into, how far
    fn frames(&self, d: &Dig) -> (f32, f32, f32) {
        let t = d.t;
        let (up, w) = (t - d.plan.rise, smooth((t - d.plan.rise) / 0.35));
        let t = t.min(d.plan.rise);
        if self.kind == Kind::Sling {
            let a = if t < 1.25 { 2.0 + 34.0 * ((t - 0.06) / 1.19).clamp(0.0, 1.0) } else { 30.0 + sway((t - 1.25) * 8.0 + 6.0, 28.0) };
            (a, 36.0 - 34.0 * (up / 1.15 / HEAVE).clamp(0.0, 1.0), w)
        } else {
            let a = if t < 1.05 { 2.0 + 25.0 * ((t - 0.06) / 0.99).clamp(0.0, 1.0) } else { 27.0 + (sway((t - 1.05) * SPEED, 98.0) - 6.0).max(0.0) };
            (a, 27.0 - 25.0 * (up / 1.05 / HEAVE).clamp(0.0, 1.0), w)
        }
    }
    // where the recorded kneel has the hands in a picture: the one that carried the bag, the other; to the main hand's side, up, ahead
    fn recorded(&self, s: &Scene, way: f32, x: f32) -> [Vec3; 2] {
        let Some(b) = &s.bank else { return [Vec3::ZERO; 2] };
        let a = b.named(["bag_kneel_m", "bag_kneel"][self.hand]).map_or(0, |n| n.0);
        let l = Limbs::new(&s.rig, &s.d, &s.rest, s.rig.still(&s.d, &s.rest, b, a as f32 + x, way, 0.0, s.wide), way);
        let g = Quat::from_rotation_y(-way);
        [self.hand, 1 - self.hand].map(|i| g * (l.joint("wrist", i) + l.held("wrist", i) * l.in_hand(i, 1.15, 0.030)) * Vec3::new([1.0, -1.0][self.hand], 1.0, 1.0))
    }
    fn begin(&mut self, s: &mut Scene) {
        let (Some(b), Some(m)) = (&s.bank, &s.mover) else { return };
        let Some((a, _)) = b.named(&self.clip()) else { return };
        if self.dig.is_some() || m.speed() > 0.3 {
            return;
        }
        let (way, floor) = (m.facing(), s.act.ground());
        let Ok((spot, lean)) = lay(s, self.kind, self.hand, way, s.world_hips()) else { return };
        self.form.side = [1.0, -1.0][self.hand];
        let seen = {
            let l: Vec<[Vec3; 2]> = (0..=33).map(|i| self.recorded(s, way, 27.0 + 3.0 * i as f32 * 0.98)).collect();
            [0, 1].map(|h| {
                let (lo, hi) = l.iter().fold((Vec3::splat(9.0), Vec3::splat(-9.0)), |a, p| (a.0.min(p[h]), a.1.max(p[h])));
                ((lo + hi) * 0.5, (hi - lo) * 0.5)
            })
        };
        let f = Quat::from_rotation_y(way);
        let feet = |l: &Limbs| [0, 1].map(|i| (l.joint("foot", i), l.held("foot", i), l.held("toe3-1", i)));
        let now = Limbs::new(&s.rig, &s.d, &s.rest, twin(&s.pose), way);
        let low = if self.kind == Kind::Sling { 45.0 } else { 60.0 };
        let down = Limbs::new(&s.rig, &s.d, &s.rest, s.rig.still(&s.d, &s.rest, b, a as f32 + low, way, 0.0, s.wide), way);
        // they go back a little, so that it comes to stand where they were about to step
        let home = now.hips() * Vec3::new(1.0, 0.0, 1.0) + Vec3::Y * floor - f * Vec3::Z * 0.12;
        let shift = home - down.hips() * Vec3::new(1.0, 0.0, 1.0);
        let sgn = [1.0f32, -1.0][self.hand];
        let turn = lean * Quat::from_rotation_y(way + sgn * match self.kind { Kind::Pack => 0.16, Kind::Duffle => 0.05, Kind::Sling => 0.25 });
        // the recordings' floor is not quite ours: soles on it, the knee on it
        let ground = |p: Vec3| s.stage.ground(Vec2::new(p.x, p.z), floor, 0.35);
        let a = [0, 1].map(|i| { let (p, q) = (now.joint("toe3-1", i), down.joint("toe3-1", i) + shift); p.y - ground(p) + ground(q) });
        let b = [0, 1].map(|i| down.joint("toe3-1", i).y + shift.y);
        let mut to = feet(&down).map(|(p, q, t)| (p + shift, q, t));
        let mut shift = shift;
        if self.kind == Kind::Sling {
            (0..2).for_each(|i| to[i].0.y += a[i] - b[i]);
            shift.y += (a[0] - b[0] + a[1] - b[1]) * 0.5;
        } else {
            let (back, front) = (self.hand, 1 - self.hand);
            let knee = down.joint("lowerleg01", back) + shift;
            let up = ground(knee) + 0.060 - knee.y;
            shift.y += up;
            to[back].0.y += up - 0.008 + (ground(down.joint("toe3-1", back) + shift) - ground(knee));
            to[front].0.y += a[front] - b[front];
        }
        self.dig = Some(Dig { t: 0.0, plan: plan(self.kind), way, home, shift, from: feet(&now), to, place: (spot, turn), lean, toe: [0, 1].map(|i| now.held("foot", i).inverse() * (now.joint("toe3-1", i) - now.joint("foot", i))), seen });
        self.gaze = Gaze::default();
        self.gaze.off(true, 1.0);
        self.work = [Work::NONE; 2];
        (self.found, self.low) = ([Vec3::ZERO; 2], floor);
    }
    // the weight on the back: a little forward under it, and it keeps the arms off
    fn bear(&self, l: &mut Limbs) {
        let w = self.worn_in;
        l.lean(&[0.0, 0.0, 0.0, 0.0, 0.045 * (self.kg / 15.0).min(1.6) * w, 0.0, 0.0, 0.0]);
        let off = match self.kind { Kind::Duffle => 0.19 + 0.12 * self.mid.run, Kind::Pack => 0.06, Kind::Sling => 0.0 } * w;
        (0..2).for_each(|i| l.raise(i, Quat::from_axis_angle(l.face() * Vec3::Z, [off, -off][i])));
        // elbows do not swing back into a wide bag
        if self.kind == Kind::Duffle {
            for i in 0..2 {
                let f = l.face();
                let v = f.inverse() * (l.joint("lowerarm01", i) - l.joint("upperarm01", i));
                let a = -v.z.atan2(-v.y); // how far back
                const FAR: f32 = 0.26;
                if a > 0.0 {
                    let less = (a - FAR * (a / FAR).tanh()) * w;
                    l.raise(i, Quat::from_axis_angle(f * Vec3::X, -less));
                }
            }
        }
    }
    // is its strap in the hand?
    fn gripped(&self) -> bool {
        match &self.mv { Some(m) => m.held(), None => self.place < 2 && self.go > 0.56 }
    }
    // has it arrived on the back?
    fn worn(&self) -> bool {
        self.place == 2 && self.go >= 1.0 && self.mv.is_none()
    }
    // on its way from one place to another: out round the side, or across in front
    fn trip(&self, f: Quat, hips: Vec3, to: (Vec3, Quat)) -> (Vec3, Quat) {
        let u = smooth(self.go);
        let out = if self.came == 4 { Vec3::ZERO } else if self.place == 2 || self.came >= 2 { Vec3::new([0.26, -0.26][self.hand], 0.06, -0.04) } else { Vec3::new(0.0, 0.06, 0.26) };
        ((hips + f * self.from.0).lerp(to.0, u) + f * out * (PI * u).sin(), (f * self.from.1).slerp(to.1, u))
    }
    // where a hand is that carries it: what it holds, how it is turned, which way the arm hangs
    fn carry(&mut self, l: &Limbs, i: usize, run: f32, calm: f32, arm: f32, dt: f32) -> (Vec3, Quat, Vec3) {
        let k = self.kind.spec();
        let (f, sgn) = (l.face(), [1.0f32, -1.0][i]);
        let sho = l.joint("upperarm01", i);
        let rec = f.inverse() * (l.joint("wrist", i) - sho);
        let a = (rec.z.atan2(-rec.y).clamp(-0.9, 1.3) * k.swing * calm).clamp(-0.34, 0.40);
        self.lazy[i] = if self.fresh { a } else { self.lazy[i] + (a - self.lazy[i]) * (1.0 - (-dt / 0.06).exp()) };
        let a = self.lazy[i];
        let out = k.out + 0.10 * run;
        let dir = f * Vec3::new(sgn * out.sin(), -out.cos() * a.cos(), out.cos() * a.sin());
        let carried = l.hand(i, (dir + f * Vec3::new(0.0, 0.0, 0.05)).normalize(), f * Vec3::new(-sgn * 0.97, 0.0, -0.22));
        (sho + dir * arm * (0.982 - 0.055 * run) + carried * l.in_hand(i, 0.95, 0.020), carried, dir)
    }
    // it gives way and comes back: the heavier, the slower
    fn gives(&mut self, goal: Vec3, run: f32, dt: f32) {
        let k = self.kind.spec();
        if self.fresh || dt <= 0.0 || self.goal == Vec3::ZERO || self.hold.distance(goal) > 0.6 {
            (self.hold, self.hold_v, self.goal) = (goal, Vec3::ZERO, goal);
        } else {
            let gv = (goal - self.goal) / dt;
            self.goal = goal;
            let n = 4;
            for _ in 0..n {
                let h = dt / n as f32;
                // up and down the arm takes the bounce of the steps out, so that the bag rides level
                let gv = Vec3::new(gv.x, gv.y * (1.0 - run), gv.z);
                let w = Vec3::new(k.quick, k.quick + (9.0 - k.quick) * run, k.quick);
                let acc = (goal - self.hold) * w * w + (gv - self.hold_v) * 2.0 * 0.6 * w;
                self.hold_v += acc * h;
                self.hold += self.hold_v * h;
            }
            if self.hold.distance(goal) > 0.10 {
                self.hold = goal + (self.hold - goal).clamp_length_max(0.10);
            }
        }
    }
    fn step(&mut self, s: &mut Scene, dt: f32, pair: bool) {
        self.led = None;
        self.posture = [0.0; 5];
        if s.mover.is_none() || s.bank.is_none() || s.pose.r.is_empty() {
            return;
        }
        self.go = (self.go + dt / TRIP).min(1.0);
        let up = s.on_their_feet();
        let free = up && (!s.act.busy() || matches!(s.act.name(), "walk" | "run up"));
        self.arm += (free as u32 as f32 - self.arm) * (1.0 - (-dt / 0.10).exp());
        if (self.arm - 1.0).abs() < 0.002 {
            self.arm = 1.0;
        }
        if !up {
            (self.dig, self.next) = (None, false);
        }
        if self.mv.is_some() {
            return self.perform(s, dt, pair);
        }
        self.rate += ((if self.hasty { 2.6 } else { 1.0 }) - self.rate) * (1.0 - (-dt / 0.25).exp());
        if self.dig.is_some() {
            s.mover.as_mut().unwrap().calm();
        }
        let on = if self.worn() { self.arm } else { 0.0 };
        self.worn_in += (on - self.worn_in) * (1.0 - (-dt / 0.14).exp());
        if (on - self.worn_in).abs() < 0.001 {
            self.worn_in = on;
        }
        if self.worn() {
            let way = s.mover.as_ref().unwrap().facing();
            self.mid = Mid { way, heading: way + PI, run: smooth((s.mover.as_ref().unwrap().speed() - 1.8) / 2.5), ..Default::default() };
            if self.worn_in > 0.0 {
                let pose = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
                let mut l = Limbs::new(&s.rig, &s.d, &s.rest, pose, way);
                self.bear(&mut l);
                s.pose = l.pose;
            }
            return;
        }
        let (bank, mover) = (s.bank.as_ref().unwrap(), s.mover.as_ref().unwrap());
        let z = s.rig.size(&s.rest);
        let k = self.kind.spec();
        let (way, speed) = (mover.facing(), mover.speed());
        let (sgn, main, other) = ([1.0f32, -1.0][self.hand], self.hand, 1 - self.hand);
        let f = Quat::from_rotation_y(way);
        let stand = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
        let mut dig = self.dig.take();
        let pace = dt * if dig.is_some() { self.rate } else { 1.0 };
        if let Some(d) = &mut dig {
            d.t += pace;
        }

        // ---- the body below: recorded standing and walking, or recorded going down, being down, getting up
        if dig.is_none() {
            self.knees = [Vec3::ZERO; 2];
        }
        let mut l = match &dig {
            None => Limbs::new(&s.rig, &s.d, &s.rest, stand, way),
            Some(d) => {
                let (t, p) = (d.t, &d.plan);
                let a = bank.named(&self.clip()).unwrap().0 as f32;
                let (x, y, w) = self.frames(d);
                let still = |x: f32| { let mut q = s.rig.still(&s.d, &s.rest, bank, a + x, d.way, s.clock, s.wide); q.t.iter_mut().for_each(|t| *t += d.shift); q };
                let mut l = Limbs::new(&s.rig, &s.d, &s.rest, still(if w > 0.0 { y } else { x }), d.way);
                if w > 0.0 && w < 1.0 {
                    l.blend(&still(x), w);
                }
                let up = p.rise;
                l.blend(&stand, smooth(t / 0.50) * (1.0 - smooth((t - up - 0.60 * HEAVE) / (p.long - up - 0.62 * HEAVE))));
                // (knees point where this picture has them)
                let mixed = twin(&l.pose);
                let mut l = Limbs::new(&s.rig, &s.d, &s.rest, mixed, d.way);
                // the feet: the one in front first, then the one that goes back; getting up the other way round
                let front = if self.kind == Kind::Sling { main } else { other };
                let mut need = -1.0f32;
                // (back to where they stand by now, not to where they stood)
                let own = if t > up { let b = Limbs::new(&s.rig, &s.d, &s.rest, twin(&stand), d.way); [0, 1].map(|i| (b.joint("foot", i), b.held("foot", i), b.held("toe3-1", i))) } else { d.from };
                let feet = [0, 1].map(|i| {
                    let ((p0, q0, t0), (p1, q1, t1)) = (own[i], d.to[i]);
                    let (on, off) = if i == front { ((0.02, 0.36), (0.62, 1.02)) } else { ((0.20, 0.82), (0.30, 0.90)) };
                    let u = smooth((t - on.0) / (on.1 - on.0)) * (1.0 - smooth((t - up - off.0 * HEAVE) / (off.1 - off.0) / HEAVE));
                    let far = (p1 - p0).length();
                    let at = p0.lerp(p1, u) + Vec3::Y * (0.10 + 0.10 * far) * far.min(0.5) * 2.0 * (u * PI).sin().max(0.0) * 0.7;
                    let q = q0.slerp(q1, u);
                    // toes clear of the floor on the way
                    let (low, high) = (q * d.toe[i], (1.0 - u) * (p0 + q0 * d.toe[i]).y + u * (p1 + q1 * d.toe[i]).y + 0.035 * (u * PI).sin().max(0.0));
                    let at = at + Vec3::Y * (high - at.y - low.y).max(0.0);
                    let r = (at, q, t0.slerp(t1, u));
                    let g = at - l.joint("upperleg01", i);
                    let most = z.leg * 0.975;
                    need = need.max(-g.y - (most * most - g.x * g.x - g.z * g.z).max(0.0).sqrt());
                    r
                });
                let soft = 0.5 * (need + (need * need + 0.0020).sqrt()) * smooth(t / 0.4) * (1.0 - smooth((t - p.long + 0.45) / 0.45));
                l.lift(Vec3::Y * -soft.clamp(0.0, 0.3));
                for (i, (at, q, t)) in feet.into_iter().enumerate() {
                    let to = l.knee(i, at);
                    let front = act::swing(&mut self.knees[i], at - l.joint("upperleg01", i), to, dt);
                    l.leg(i, at, q, t, front, 1.0);
                }
                l
            }
        };
        // how much of this is carrying: 1 on their feet, 0 down there
        let c = dig.as_ref().map_or(1.0, |d| 1.0 - smooth((d.t - 0.05) / 0.70) * (1.0 - smooth((d.t - d.plan.rise - 0.40 * HEAVE) / 0.75 / HEAVE)));

        // ---- what the weight does to the back, and to the arm that is free
        let calm = 1.0 - ((speed - 2.0) / 2.5).clamp(0.0, 0.6);
        if self.worn_in > 0.0 {
            self.bear(&mut l);
        }
        let heavy = (self.kg / 15.0).min(1.6) * c * self.arm * if pair { 0.0 } else if self.place == 2 { 1.0 - self.go } else { self.go };
        self.posture = [0.03 * heavy, sgn * 0.05 * heavy, -sgn * k.lean * 15.0 / k.kg * heavy, 0.0, 0.0];
        l.lean(&[0.0, 0.0, 0.0, 0.0, self.posture[0], self.posture[1], self.posture[2], 0.0]);
        if !pair {
            self.posture[3 + other] = -sgn * 0.24 * calm * heavy;
            l.raise(other, Quat::from_axis_angle(f * Vec3::Z, self.posture[3 + other]));
        }

        // ---- the hand that carries it: the arm hangs long, the recorded swing is held back by the weight
        let run = smooth((speed - 1.8) / 2.5);
        self.run = if self.fresh { run } else { self.run + (run - self.run) * (1.0 - (-dt / 0.25).exp()) };
        let run = self.run * c;
        let sho = l.joint("upperarm01", main);
        let (goal, carried, dir) = self.carry(&l, main, run, calm, z.arm, dt);
        self.gives(goal, run, dt);
        let hung = self.at + self.rot * k.com - self.hold;
        let pulled = if self.fresh || dig.is_some() || self.go < 1.0 { Vec3::ZERO } else { Vec3::new(hung.x, 0.0, hung.z).clamp_length_max(0.25) * 0.06 };
        let mut live = goal + (self.hold - goal + pulled) * c;
        let mut has = self.arm;
        if self.go < 1.0 {
            // it changes places: the hand goes with it as far as an arm goes
            let q = Quat::from_rotation_y(way + sgn * FRAC_PI_2);
            let to = if self.place == 2 {
                self.fit.as_ref().map_or((l.hips() + f * Vec3::new(0.0, 0.10, -0.25), f * Quat::from_rotation_y(PI)), |t| t.place(&s.rest, &l.pose))
            } else {
                (self.hold - q * k.grip, q)
            };
            let (p, q) = self.trip(f, l.hips(), to);
            let v = f.inverse() * (p + q * k.grip - sho);
            let v = Vec3::new((v.x * sgn).max(0.02) * sgn, v.y, v.z.max(-0.30)).clamp_length(0.35 * z.arm, 0.97 * z.arm);
            // (out of the inventory)
            live = live.lerp(sho + f * v, 1.0 - smooth((self.go - 0.50) / 0.50));
            has *= if self.place < 2 { smooth(self.go / 0.50) } else { 0.0 };
        }
        // a hand that has hold of it stays closed, whatever the arm does
        let shut_on_it = self.gripped();

        // ---- where both hands go
        // fingers and palm as a thing asks for them, between two things
        let asks = |i: usize, a: Turn, b: Turn, w: f32| {
            let (x, (a0, a1), (b0, b1)) = (-[1.0f32, -1.0][i], a.dirs(), b.dirs());
            let m = |a: Vec3, b: Vec3| f * (a.lerp(b, w) * Vec3::new(x, 1.0, 1.0)).normalize_or(-Vec3::Y);
            (m(a0, b0), m(a1, b1))
        };
        let depth = |a: Turn, b: Turn, w: f32| { let (a, b) = (a.deep(), b.deep()); (a.0 + (b.0 - a.0) * w, a.1 + (b.1 - a.1) * w) };
        let mut deep = [Turn::Front.deep(); 2];
        let mut inner = [0.0f32; 2]; // how much the hands are in the bag
        let inside = |a: Turn, b: Turn, w: f32| { let m = |t: Turn| matches!(t, Turn::In | Turn::Seek) as u32 as f32; m(a) + (m(b) - m(a)) * w };
        let mut hands: [(Vec3, Quat, f32, f32); 2] = [(live, carried, has, 1.0), (Vec3::ZERO, Quat::IDENTITY, 0.0, 0.0)]; // what they hold, the turn, how much, closed how far
        let mut heading = way + sgn * FRAC_PI_2; // where the bag's front looks
        let mut lies = 0.0; // 1: it stands on the floor
        if let Some(d) = &dig {
            let (t, p) = (d.t, &d.plan);
            let spot = |q: Vec3| d.place.0 + d.lean * (f * (q * Vec3::new(sgn, 1.0, 1.0)));
            let handle = d.place.0 + d.place.1 * k.grip;
            let by = d.home + f * Vec3::new(sgn * 0.40, 0.24 + k.grip.y * 0.95, 0.30);
            let bow = |u: f32| live * (1.0 - u) * (1.0 - u) + by * 2.0 * u * (1.0 - u) + handle * u * u;
            // feeling about: the recorded hands, fitted into the bag
            let x = 27.0 + (sway((t - 1.05) * SPEED, 98.0) - 6.0).max(0.0);
            let seen = self.recorded(s, d.way, x);
            let feel = [0, 1].map(|h| {
                let ((mid, far), (c, e)) = (d.seen[h], p.room);
                let x = ((seen[h] - mid) / far.max(Vec3::splat(0.01))).clamp(Vec3::splat(-1.1), Vec3::splat(1.1));
                {
                    let v = Vec3::new([1.0, -1.0][h], 1.0, 1.0);
                    (c + x * e * v) * v
                }
            });
            // how far from the side of the leg to the place on the floor
            let u = smooth((t - 0.10) / (p.down - 0.12)) * (1.0 - smooth((t - p.rise - 0.04) / (p.long - p.rise - 0.25)));
            hands[0] = if t >= p.down && t <= p.rise {
                let (q, a, b, w, shut) = along(&p.keys[0], t, feel[0]);
                let (x, y) = asks(main, a, b, w);
                deep[0] = depth(a, b, w);
                inner[0] = inside(a, b, w);
                let grope = if a == Turn::Seek && b == Turn::Seek { 0.16 * (t * 5.3).sin() } else { 0.0 };
                (spot(q), self.work[0].hand(&l, main, x, y, carried, pace), 1.0, shut + grope)
            } else {
                let (x, y) = asks(main, Turn::Front, Turn::Front, 0.0);
                let q = self.work[0].hand(&l, main, x, y, carried, pace);
                (bow(u), carried.slerp(q, smooth(u * 1.2 - 0.1)), 1.0, 1.0)
            };
            let seek = |found: &mut [Vec3; 2], straps: &[Strap], i: usize, at: Vec3| {
                let mut off = Vec3::ZERO;
                for g in p.grips.iter().filter(|g| g.4 && g.1 == i) {
                    if t < g.2 {
                        let w = smooth((t - g.2 + 0.58) / 0.55);
                        if w > 0.0 {
                            let mut m = straps.get(g.0).map_or(at, |s| s.mid());
                            m.y = m.y.max(self.low + 0.065);
                            // (a strap that moves is followed calmly)
                            let to = (m - at).clamp_length_max(0.30);
                            found[i] = if w < 0.05 { to } else { found[i].lerp(to, 1.0 - (-pace / 0.07).exp()) };
                            off = found[i] * w;
                        }
                    } else {
                        off = found[i] * (1.0 - smooth((t - g.2 - 0.06) / 0.34));
                    }
                }
                off
            };
            if t >= p.down && t <= p.rise + 0.3 {
                hands[0].0 += seek(&mut self.found, &self.straps, 0, hands[0].0);
            }
            let w = p.other.at(t);
            if w > 0.0 {
                let (q, a, b, x, shut) = along(&p.keys[1], t, feel[1]);
                let q = spot(q);
                let q = q + seek(&mut self.found, &self.straps, 1, q);
                let (fingers, palm) = asks(other, a, b, x);
                deep[1] = depth(a, b, x);
                inner[1] = inside(a, b, x) * smooth((w - 0.9) * 10.0);
                let grope = if a == Turn::Seek && b == Turn::Seek { 0.16 * (t * 4.7 + 1.9).sin() } else { 0.0 };
                let from = l.held("wrist", other);
                hands[1] = (q, self.work[1].hand(&l, other, fingers, palm, from, pace), w, shut + grope);
            } else {
                self.work[1].on = false;
            }
            let set = yaw_of(d.place.1 * Vec3::Z);
            heading += wrap(set - heading) * smooth(u * 1.25 - 0.1);
            lies = smooth((t - p.down + 0.16) / 0.16) * (1.0 - smooth((t - p.rise - 0.02) / 0.10));
        }

        // ---- the back helps: bends, turns and leans so that both arms are long enough, and no more than that
        self.help(&mut l, &hands, &deep, if dig.is_some() { 1.0 - c } else { -1.0 }, z.arm, dt);

        // ---- eyes on what the hands do
        if let Some(d) = &dig {
            let (t, p) = (d.t, &d.plan);
            let mouth = d.place.0 + Vec3::Y * k.top * 0.80;
            let see = if t < p.down { self.at.lerp(d.place.0 + Vec3::Y * k.top * 0.7, smooth(t / 0.5)) } else if (p.thing.0 + 0.2..p.thing.1 - 0.15).contains(&t) { hands[0].0 } else if p.flap.at(t) < 0.4 { mouth.lerp(hands[0].0, 0.7) } else { mouth.lerp(hands[0].0, 0.35) };
            if self.gaze.off(t < 0.06 || t > p.rise + 0.45, dt) {
                let eye = l.eye();
                // a thing right below the eyes lies in no direction at all: the head only nods to it, it does not spin
                let v = f.inverse() * (see - eye);
                let far = v.z.max(0.0) + 0.5 * ((v.y.abs() * 0.75 - v.z).max(0.0));
                let v = Vec3::new(v.x.clamp(-0.6 * far, 0.6 * far), v.y, far.max(0.15));
                self.gaze.step(&mut l, Some(f * v), 0.35, s.clock, dt);
            }
        }

        // ---- arms and fingers
        // (the open bag as it stands there, without them)
        let edge = dig.as_ref().filter(|d| d.t > d.plan.down && d.t < d.plan.rise).map(|d| (d.place.0, d.place.1.inverse(), Form { arms: Default::default(), hands: [None; 2], legs: Default::default(), ..self.form.clone() }));
        for (i, (g, q, w, shut)) in hands.iter().enumerate() {
            let side = [main, other][i];
            if *w <= 0.0 {
                if i == 0 && shut_on_it {
                    l.fingers(side, &FIST, 1.0);
                }
                continue;
            }
            // on its way in and out the hand travels, not the joints
            let k = smooth(*w * 5.0);
            let turn = l.held("wrist", side).slerp(*q, *w);
            let there = *g - *q * l.in_hand(side, deep[i].0, deep[i].1);
            let to = if *w < 1.0 { l.joint("wrist", side).lerp(there, *w) + f * Vec3::new([0.07f32, -0.07][side], 0.0, 0.02) * (PI * *w).sin() } else { there };
            // the elbow, where elbows are
            let sh = l.joint("upperarm01", side);
            let line = (to - sh).normalize_or(-Vec3::Y);
            let [left, up, ahead] = chest(&l);
            let out = left * [1.0f32, -1.0][side];
            let v = (to - sh) / z.arm;
            let e = elbow_rule(Vec3::new(v.dot(out), v.dot(up), v.dot(ahead)));
            let real = (out * e.x + up * e.y + ahead * e.z).reject_from(line).normalize_or(-Vec3::Y);
            // the edge of the bag in its way: further out and higher, as far as real elbows go
            let real = match &edge {
                Some((at, q, form)) if inner[i] > 0.0 => {
                    let half = (to - sh).length().min(z.arm * 0.999) * 0.5;
                    let elbow = sh + line * half + real * (z.arm * z.arm * 0.25 - half * half).max(0.0).sqrt();
                    let gap = form.over(&Limb { a: *q * (elbow - *at), b: *q * (to - *at), r: ARM });
                    let wide = (out * 0.80 - up * 0.36 - ahead * 0.48).reject_from(line).normalize_or(real);
                    real.lerp(wide, inner[i] * smooth((0.02 - gap) / 0.08)).normalize_or(real)
                }
                _ => real,
            };
            let easy = l.elbow(side, to).reject_from(line).normalize_or(out);
            let pole = easy.lerp(real, 1.0 - c).normalize_or(real);
            let pole = if dig.is_some() && self.work[i].on && self.work[i].pole != Vec3::ZERO { self.work[i].pole.lerp(pole, 1.0 - (-dt * 12.0).exp()).reject_from(line).normalize_or(pole) } else { pole };
            // (near the shoulder an elbow could be anywhere: it goes there as an elbow does)
            let pole = if dig.is_none() && dt > 0.0 {
                let at = match self.bow[i] { p if p == Vec3::ZERO => l.joint("lowerarm01", side) - sh, p => p };
                self.bow[i] = at;
                act::swing(&mut self.bow[i], to - sh, pole, dt)
            } else {
                self.bow[i] = pole;
                pole
            };
            l.arm(side, to, turn, pole, k);
            self.work[i].see(&l, side);
            l.fingers(side, &OPEN.mix(&FIST, *shut), if i == 0 && shut_on_it { 1.0 } else { *w });
            if i == 0 {
                self.led = Some(Loose { shut: 1.0, w: *w, at: f.inverse() * (l.joint("wrist", side) - l.joint("upperarm01", side)), turn: f.inverse() * l.held("wrist", side) });
            }
        }
        // the bar a closed hand makes: the strap runs through it
        let bar = carried.inverse() * (dir + f * Vec3::new(0.0, 0.0, 0.05)).normalize().cross(f * Vec3::new(-sgn * 0.97, 0.0, -0.22)).normalize();
        self.mid = Mid { way, run, lies, heading, bar, busy: [hands[0].2, hands[1].2], inner, turn: hands[0].1 };
        s.pose = l.pose;
        self.dig = dig.filter(|d| d.t < d.plan.long);
        if self.dig.is_none() {
            (self.mid.lies, self.mid.inner) = (0.0, [0.0; 2]);
        }
    }
    // the back bends, turns and leans so that both arms are long enough, and no more than that. much: 0 standing .. 1 down there, below 0: not now
    fn help(&mut self, l: &mut Limbs, hands: &[(Vec3, Quat, f32, f32); 2], deep: &[(f32, f32); 2], much: f32, arm: f32, dt: f32) {
        let (f, main, other) = (l.face(), self.hand, 1 - self.hand);
        if much < 0.0 {
            self.bend = self.bend.map(|b| b * (-dt * 8.0).exp());
            self.bend_v = [0.0; 3];
        } else {
            let base = l.at("spine05");
            let sh = [l.joint("upperarm01", main), l.joint("upperarm01", other)];
            let wr = [0, 1].map(|i| hands[i].0 - hands[i].1 * l.in_hand([main, other][i], deep[i].0, deep[i].1));
            let cost = |b: &[f32; 3]| {
                let q = f * Quat::from_rotation_y(b[1] * 0.8) * Quat::from_rotation_x(b[0] * 0.8) * Quat::from_rotation_z(-b[2] * 0.8) * f.inverse();
                let mut e = b[0] * b[0] * 0.10 + b[1] * b[1] * 0.14 + b[2] * b[2] * 0.22;
                for i in 0..2 {
                    let far = (base + q * (sh[i] - base)).distance(wr[i]) / arm;
                    e += hands[i].2 * much * ((far - 0.88).max(0.0).powi(2) * 110.0 + (0.46 - far).max(0.0).powi(2) * 14.0);
                }
                e
            };
            let mut b = self.bend;
            let (mut e, mut step) = (cost(&b), 0.10f32);
            while step > 0.004 {
                let mut better = false;
                for j in 0..3 {
                    for s in [1.0f32, -1.0] {
                        let mut q = b;
                        q[j] = (q[j] + s * step).clamp([-0.32, -0.5, -0.25][j], [0.85, 0.5, 0.25][j]);
                        let x = cost(&q);
                        if x < e - 1e-7 {
                            (b, e, better) = (q, x, true);
                        }
                    }
                }
                if !better {
                    step *= 0.5;
                }
            }
            // a back has weight: it neither starts nor stops at once
            for j in 0..3 {
                self.bend_v[j] += ((b[j] - self.bend[j]) * 10.0 * 10.0 - self.bend_v[j] * 2.0 * 10.0) * dt;
                self.bend[j] += self.bend_v[j] * dt;
            }
        }
        if self.bend.iter().any(|b| b.abs() > 1e-4) {
            l.lean(&[0.0, 0.0, 0.0, 0.0, self.bend[0], self.bend[1], self.bend[2], 0.0]);
            (0..3).for_each(|i| self.posture[i] += self.bend[i]);
        }
    }
    // the second half: where the hands and the back really are, the bag hangs, stands or rides
    fn hang(&mut self, s: &mut Scene, dt: f32) {
        if s.mover.is_none() || s.bank.is_none() || s.pose.r.is_empty() {
            return;
        }
        if (self.place == 2 || self.mv.as_ref().is_some_and(|m| m.way == moves::Way::Off)) && !self.fit.as_ref().is_some_and(|t| t.fits(s)) {
            let over = self.fit.as_ref().is_some_and(|t| t.mirrored);
            self.fit = Some(worn::Fit::new(s, &Form { kind: self.kind, hang: 0.6, ..Default::default() }, over));
        }
        let Mid { way, run, lies, heading, bar, busy, inner, turn } = self.mid;
        let k = self.kind.spec();
        let (sgn, main, other) = ([1.0f32, -1.0][self.hand], self.hand, 1 - self.hand);
        let f = Quat::from_rotation_y(way);
        let (dig, mut mv) = (self.dig.take(), self.mv.take());
        let rides = mv.as_ref().is_some_and(|m| m.rides());
        let pose = std::mem::replace(&mut s.pose, Pose { r: vec![], t: vec![], blink: 0.0 });
        let back = if let (Some(t), true) = (&self.fit, if mv.is_some() { rides } else { self.place == 2 }) { Some(t.clear(s, t.place(&s.rest, &pose))) } else { None };
        let l = Limbs::new(&s.rig, &s.d, &s.rest, pose, way);
        let has = |i: usize| l.joint("wrist", i) + l.held("wrist", i) * l.in_hand(i, 0.95, 0.020);
        let at = [has(main), has(other)];
        // on its way, or where it is worn
        let ride = if let Some(m) = &mv {
            back.and_then(|b| m.ride(self, &l, at[0], b, heading))
        } else if self.place == 2 || self.go < 1.0 {
            let q = Quat::from_rotation_y(way + sgn * FRAC_PI_2);
            let to = back.unwrap_or((self.hold - q * k.grip, q));
            let (mut p, q) = if self.go < 1.0 { self.trip(f, l.hips(), to) } else { to };
            // as long as the hand has it, it hangs there
            let w = if self.go >= 1.0 || self.place == 2 { 0.0 } else { smooth((self.go - 0.16) / 0.40) };
            p += (at[0] - q * k.grip - p) * w;
            let body = match &self.fit { Some(t) if self.worn() => t.body(q), _ => Vec3::ZERO };
            Some(Ride { at: p + q * k.com, turn: q, quick: if self.worn() { 24.0 - 0.35 * k.kg } else { 34.0 }, body })
        } else {
            None
        };
        let mut ride = ride;
        if let (Some(m), Some(r)) = (&mut mv, &mut ride) {
            m.ease_in(&self.load, r, dt);
        }
        // the lowest ground under it
        let spot = if self.fresh { at[0] } else { self.at };
        let floor = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().map(|(x, z)| s.stage.ground(Vec2::new(spot.x + x * k.long, spot.z + z * k.long), s.act.ground(), 0.40)).fold(f32::MAX, f32::min);
        self.low = floor;
        let slope = {
            let (g, e) = (|x: f32, z: f32| s.stage.ground(Vec2::new(spot.x + x, spot.z + z), s.act.ground(), 0.40), 0.16);
            Vec2::new(g(e, 0.0) - g(-e, 0.0), g(0.0, e) - g(0.0, -e)).clamp_length_max(0.22) / (2.0 * e)
        };
        let floor = s.stage.ground(Vec2::new(spot.x, spot.z), s.act.ground(), 0.40);

        // ---- the bag: nothing holds it but its straps
        let bent = dig.is_some() || mv.as_ref().is_some_and(|m| m.down.is_some());
        let legs: [Limb; 6] = std::array::from_fn(|j| {
            let i = [main, other][(j >> 1) & 1];
            if j == 4 {
                let h = l.hips();
                let s = f * Vec3::X * 0.055;
                return Limb { a: h - s, b: h + s, r: if bent { 0.0 } else { 0.118 } };
            } else if j == 5 {
                return Limb { a: l.hips() + Vec3::Y * 0.04, b: l.at("spine01"), r: if bent { 0.0 } else { 0.112 } };
            }
            if j & 1 == 0 { Limb { a: l.joint("upperleg01", i), b: l.joint("lowerleg01", i), r: if mv.is_some() { 0.092 } else { 0.082 } } } else { Limb { a: l.joint("lowerleg01", i), b: l.joint("foot", i), r: 0.052 } }
        });
        let set = mv.as_ref().and_then(|m| m.down.as_ref().filter(|_| lies > 0.0).map(|d| (d.place.0, d.place.1, lies)));
        let stood = if set.is_some() { set } else { dig.as_ref().filter(|_| lies > 0.0).map(|d| (d.place.0, (d.place.1 * Quat::from_rotation_x(self.rock[0]) * Quat::from_rotation_z(self.rock[1])).normalize(), lies)) };
        // it still lies there, waiting for the hand
        let loose = mv.as_ref().is_some_and(|m| m.way == moves::Way::Take && !m.held());
        let mean = Quat::from_rotation_y(heading) * Vec3::X;
        let bar_at = { let b = l.held("wrist", main) * bar; if b.dot(mean) < 0.0 { -b } else { b } };
        let front = Quat::from_rotation_y(heading) * Vec3::Z;
        let grabs = mv.as_ref().map(|m| m.grabs(&at, mean, bar_at, sgn));
        let half: Vec<f32> = self.straps.iter().map(|s| s.grip.map_or(GRIP, |g| s.own[g] * 0.5)).collect();
        let held_at = |i: usize, strap: usize| {
            let x = if i == 0 { bar_at } else { mean };
            let off = if self.kind == Kind::Duffle && strap < 2 { front * [0.006, -0.006][strap] } else { Vec3::ZERO };
            match &grabs {
                Some((mid, x, wide)) if i == 0 => [*mid - *x * (GRIP + wide) + off, *mid + *x * (GRIP + wide) + off],
                _ => { let h = half.get(strap).copied().unwrap_or(GRIP); [at[i] - x * h + off, at[i] + x * h + off] }
            }
        };
        self.form.legs = Default::default();
        let ends = self.form.ends();
        let skin = self.form.skin();
        let near = ride.map_or(at[0], |r| r.at);
        if self.fresh || self.load.x.distance(near) > 1.5 && mv.as_ref().map_or(true, |m| m.down.is_none()) {
            self.fresh = true;
            let (p, q) = ride.map_or({ let q = Quat::from_rotation_y(heading); (at[0] - q * k.grip, q) }, |r| (r.at - r.turn * k.com, r.turn));
            (self.load.x, self.load.q, self.load.v, self.load.w, self.load.legs, self.load.was) = (p + q * k.com, q, Vec3::ZERO, Vec3::ZERO, legs, None);
            self.straps = self.form.straps(&ends, p, q);
            self.tail = at;
        }
        let gripped = self.gripped();
        let holds: Vec<Option<usize>> = (0..ends.len()).map(|i| {
            if let Some(m) = &mv {
                return m.holds(self.kind, i);
            }
            if !self.form.kind.grips().contains(&i) {
                return None;
            }
            match &dig {
                None => gripped.then_some(0),
                Some(d) => d.plan.grips.iter().find(|g| g.0 == i && d.t >= g.2 && d.t < g.3).map(|g| g.1),
            }
        }).collect();
        for (i, s) in self.straps.iter_mut().enumerate() {
            // let go, it falls to its own side
            let toss = if rides { Vec3::ZERO } else { self.load.q * match self.kind { Kind::Pack => Vec3::new(0.0, 0.1, -0.9), Kind::Duffle => Vec3::new(0.0, 0.3, [1.5, -1.5][i.min(1)]), Kind::Sling => Vec3::new(-0.3, 0.2, -1.2) } };
            Load::take(s, holds[i], held_at(holds[i].unwrap_or(0), i), toss);
        }
        if let Some((_, _, wide)) = &grabs {
            // two fists side by side need more of it
            for i in self.kind.grips() {
                let s = &mut self.straps[*i];
                let g = s.grip.unwrap_or(0);
                let (n, all) = (s.p.len() - 1, s.own.iter().sum::<f32>() - s.own[g]);
                (0..n).for_each(|j| s.long[j] = if j == g { s.own[g] + 2.0 * wide } else { s.own[j] * (1.0 - 2.0 * wide / all) });
            }
        }
        let old = self.load.v;
        let around = Around { slope: (Vec2::new(spot.x, spot.z), slope), rubs: loose, skin: &skin, com: k.com, ends, hands: holds.iter().enumerate().map(|(i, h)| h.map(|h| held_at(h, i))).collect(), legs, gives: if mv.is_some() { 4.0 } else { 1.0 }, floor, tame: run, stands: if loose { self.stood.map(|p| (p.0, p.1, 1.0)) } else { stood }, ride };
        if self.fresh {
            // let it come to rest first
            for _ in 0..150 {
                self.load.step(&mut self.straps, &around, 1.0 / 60.0);
                self.load.v *= 0.97;
                self.load.w *= 0.95;
            }
        } else if dt > 0.0 {
            self.load.step(&mut self.straps, &around, dt);
        }
        if dig.is_none() {
            let b = moves::Torso::of(&l, f);
            for s in &mut self.straps {
                let n = s.p.len() - 1;
                (1..n).filter(|j| s.by.is_none() || s.grip.map_or(true, |g| *j != g && *j != g + 1)).collect::<Vec<_>>().into_iter().for_each(|j| moves::outside(&b, &mut s.p[j]));
            }
        }
        let r = self.load.q;
        let p = self.load.x - r * k.com;

        // ---- what is soft about it: the bottom drags behind, it gives when set down, hands inside move it
        let form = &mut self.form;
        form.hang = if mv.as_ref().is_some_and(|m| m.down.is_some()) { form.hang + ((if loose { 0.0 } else { 1.0 - lies }) - form.hang) * (1.0 - (-dt * 18.0).exp()) } else { 1.0 - lies };
        if dt > 0.0 {
            let acc = r.inverse() * ((self.load.v - old) / dt).clamp_length_max(30.0) * (1.0 - lies);
            let w = 15.0;
            self.slosh_v += (-acc * 0.35 - form.slosh * w * w - self.slosh_v * 2.0 * 0.22 * w) * dt;
            form.slosh = (form.slosh + self.slosh_v * dt).clamp_length_max(0.035);
            if let Some(d) = &dig {
                if d.t >= d.plan.down - 0.05 && d.t - dt < d.plan.down - 0.05 {
                    self.squash_v = -1.1;
                }
            }
            if let Some(d) = mv.as_ref().filter(|m| m.way == moves::Way::Set).and_then(|m| m.down.as_ref().map(|d| (d.low + 0.02, m.t))) {
                if d.1 >= d.0 && d.1 - dt < d.0 {
                    self.squash_v = -0.8;
                }
            }
            self.squash_v += (-form.squash * 480.0 - self.squash_v * 13.0) * dt;
            form.squash += self.squash_v * dt;
            let mut pull = [0.0f32; 2];
            for i in 0..2 {
                let q = d_local(&at[i], &p, &r);
                let inside = busy[i] > 0.5 && lies > 0.5 && q.y < k.top + 0.06 && q.x.abs() < k.long + 0.04 && q.z.abs() < 0.20;
                let v = r.inverse() * ((at[i] - self.tail[i]) / dt);
                form.hands[i] = if inside { Some(q) } else { None };
                if inside {
                    pull = [pull[0] + v.z * 4.0, pull[1] - v.x * 4.0];
                }
            }
            for j in 0..2 {
                self.rock_v[j] += (pull[j] * [1.0, 0.6][j] - self.rock[j] * 300.0 - self.rock_v[j] * 11.0) * dt;
                self.rock[j] = (self.rock[j] + self.rock_v[j] * dt).clamp(-0.09, 0.09) * lies;
            }
        }
        self.tail = at;
        self.thing = None;
        (form.zip, form.flap) = (0.0, 0.0);
        if let Some(d) = &dig {
            form.flap = d.plan.flap.at(d.t);
            // the zip runs as the hand does, evenly
            let z = &d.plan.zip;
            form.zip = ((d.t - z.0) / (z.1 - z.0)).clamp(0.0, 1.0) * (1.0 - ((d.t - z.2) / (z.3 - z.2)).clamp(0.0, 1.0));
            if (d.plan.thing.0..d.plan.thing.1).contains(&d.t) {
                let q = l.held("wrist", main);
                let axis = (q * turn.inverse() * (f * Vec3::new(0.25 * sgn, 0.93, 0.28))).normalize();
                let m = l.joint("wrist", main) + q * l.in_hand(main, 1.12, 0.048);
                self.thing = Some((m, if d.t > d.plan.thing.0 + 0.3 { axis } else { (axis + f * Vec3::Z * 0.6).normalize() }));
            }
        }
        form.arms = [0, 1].map(|i| {
            let side = [main, other][i];
            let q = |p: Vec3| r.inverse() * (p - (self.load.x - r * k.com));
            (Limb { a: q(l.joint("lowerarm01", side)), b: q(l.joint("wrist", side)), r: ARM }, inner[i])
        });
        let fore = [main, other].map(|i| Limb { a: l.joint("lowerarm01", i), b: l.joint("wrist", i), r: if mv.as_ref().is_some_and(|m| m.rides()) { 0.038 } else { 0.0 } });
        form.legs = std::array::from_fn(|i| if i < 4 { legs[i] } else if i < 6 { Limb { r: if self.place == 2 { 0.0 } else { legs[i].r }, ..legs[i] } } else { fore[i - 6] }).map(|l: Limb| { let q = |p: Vec3| r.inverse() * (p - (self.load.x - r * k.com)); Limb { a: q(l.a), b: q(l.b), r: if lies < 1.0 { l.r } else { 0.0 } } });
        (self.at, self.rot) = (p, r);
        // how far a closed hand is from the strap it holds
        let near = |s: &Strap, p: Vec3| s.p.windows(2).map(|q| { let d = q[1] - q[0]; (q[0] + d * ((p - q[0]).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0)).distance(p) }).fold(f32::MAX, f32::min);
        let given = mv.as_ref().map_or(0.0, |m| m.given());
        self.slip = holds.iter().zip(&self.straps).filter(|(h, s)| h.is_some() && s.firm >= 1.0).map(|(h, s)| if given >= 1.0 { near(s, at[1]) } else if given > 0.0 { near(s, at[0]).max(near(s, at[1])) } else { near(s, at[h.unwrap()]) }).fold(0.0, f32::max);
        self.fresh = false;
        let body = mv.as_ref().map(|_| moves::Torso::of(&l, f));
        self.trunk = mv.as_ref().filter(|m| m.down.is_none()).map(|_| moves::Torso::of(&l, f));
        s.pose = l.pose;
        (self.dig, self.mv) = (dig, mv);
        // straps that lie on them
        let on = self.place == 2 || self.mv.as_ref().is_some_and(|m| m.way == moves::Way::Off);
        let w = if self.place == 2 { smooth((self.go - 0.35) / 0.65) } else { 0.0 };
        self.wraps = [w; 3];
        self.laid = match &self.fit { Some(t) if on => t.lie(s, p, r, &around.ends), _ => vec![] };
        if let (Some(m), Some(b), Some(t), true) = (&self.mv, &body, &self.fit, on) {
            for (i, line) in &mut self.laid {
                self.wraps[*i] = m.lead(*i, line, b, &at, around.ends[*i], (p, r), t.top());
                let n = line.len() - 1;
                line[1..n].iter_mut().for_each(|p| moves::outside(b, &mut p.0));
            }
        }
        // what lies on them is where the strap is: when it comes loose it falls from there
        if dt > 0.0 {
            for (i, line) in &self.laid {
                let (w, s) = (self.wraps[*i], &mut self.straps[*i]);
                if w <= 0.0 {
                    continue;
                }
                let n = s.p.len() - 1;
                for j in 0..=n {
                    let x = j as f32 / n as f32 * (line.len() - 1) as f32;
                    let a = (x as usize).min(line.len() - 2);
                    let to = s.p[j].lerp(line[a].0.lerp(line[a + 1].0, x - a as f32), w);
                    s.v[j] = s.v[j].lerp(((to - s.p[j]) / dt).clamp_length_max(1.5), w);
                    s.p[j] = to;
                }
            }
        }
    }
    // a strap as it is drawn: n pieces, and where its flat side looks
    fn strap(&self, i: usize, n: usize, side: f32) -> (Vec<Vec3>, Vec<Vec3>) {
        let back = self.rot.inverse();
        let own: Vec<Vec3> = self.straps[i].p.iter().map(|p| back * (*p - self.at)).collect();
        let (mut a, mut f) = (curve(&own, n), vec![Vec3::new(0.0, 0.45, 0.90 * side); n + 1]);
        if let Some((_, l)) = self.laid.iter().find(|l| l.0 == i) {
            let (p, m): (Vec<Vec3>, Vec<Vec3>) = l.iter().map(|(p, m)| (back * (*p - self.at), back * *m)).unzip();
            let (p, m) = (curve(&p, n), curve(&m, n));
            for j in 0..=n {
                a[j] = a[j].lerp(p[j], self.wraps[i]);
                f[j] = f[j].lerp(m[j], self.wraps[i]).normalize_or(m[j]);
            }
        }
        if let Some(b) = &self.trunk {
            // between the bag and them it lies on them, not in them
            for j in 0..=n {
                for _ in 0..2 {
                    self.form.legs[..6].iter().for_each(|l| dent(l, &mut a[j]));
                }
                let mut p = self.at + self.rot * a[j];
                moves::outside(b, &mut p);
                a[j] = back * (p - self.at);
            }
        }
        (a, f)
    }
    #[cfg(test)]
    pub fn lies_on_them(&self) -> &[(usize, Vec<(Vec3, Vec3)>)] {
        &self.laid
    }
    #[cfg(test)]
    pub fn clock(&self) -> f32 {
        self.dig.as_ref().map_or(-1.0, |d| d.t)
    }
}
fn d_local(p: &Vec3, at: &Vec3, r: &Quat) -> Vec3 {
    r.inverse() * (*p - *at)
}

// ---------------------------------------------------------------- the shape
#[derive(Clone)]
struct Form {
    kind: Kind,
    side: f32,  // the zip runs towards this end
    hang: f32,  // 1 hanging, 0 standing on the floor
    zip: f32,   // how far it is open
    flap: f32,  // how far the opening is pulled apart
    slosh: Vec3,
    squash: f32,
    hands: [Option<Vec3>; 2],
    legs: [Limb; 8], // what it is pressed against
    arms: [(Limb, f32); 2], // forearms (elbow to wrist) that reach into it, and how much they do
}
impl Default for Form {
    fn default() -> Form {
        Form { kind: Kind::Pack, side: 1.0, hang: 0.0, zip: 0.0, flap: 0.0, slosh: Vec3::ZERO, squash: 0.0, hands: [None; 2], legs: Default::default(), arms: Default::default() }
    }
}
// out of a leg, the shortest way
fn dent(l: &Limb, p: &mut Vec3) {
    if l.r <= 0.0 {
        return;
    }
    let w = ((*p - l.a).dot(l.b - l.a) / (l.b - l.a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    let e = *p - l.a.lerp(l.b, w);
    let (d, r) = (e.length(), l.r + 0.004);
    if d < r + 0.03 && d > 1e-4 {
        // soft shoulders to the dent
        let x = ((r + 0.03 - d) / 0.03).min(1.0);
        *p += e / d * if d < r { r - d + 0.004 } else { 0.004 * x * x };
    }
}
// seen from above: how far a place is from the arm, how far along it, how high the arm's underside is there
fn under(l: &Limb, p: Vec3) -> (f32, f32, f32) {
    let (d, e) = (Vec2::new(l.b.x - l.a.x, l.b.z - l.a.z), Vec2::new(p.x - l.a.x, p.z - l.a.z));
    let w = e.dot(d) / d.length_squared().max(1e-5);
    let c = w.clamp(0.0, 1.0);
    ((e - d * c).length(), w, l.a.y + (l.b.y - l.a.y) * c - l.r)
}
fn upto(x: f32, a: f32, b: f32) -> f32 {
    let x = ((x - a) / (b - a)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
// a smooth line through (place, value)
fn table(l: &[(f32, f32)], x: f32) -> f32 {
    let i = l.iter().rposition(|p| p.0 <= x).unwrap_or(0).min(l.len() - 2);
    let d = |j: usize| if j == 0 || j + 1 == l.len() { let k = j.min(l.len() - 2); (l[k + 1].1 - l[k].1) / (l[k + 1].0 - l[k].0) } else { (l[j + 1].1 - l[j - 1].1) / (l[j + 1].0 - l[j - 1].0) };
    let h = l[i + 1].0 - l[i].0;
    let u = ((x - l[i].0) / h).clamp(0.0, 1.0);
    let (u2, u3) = (u * u, u * u * u);
    l[i].1 * (2.0 * u3 - 3.0 * u2 + 1.0) + d(i) * h * (u3 - 2.0 * u2 + u) + l[i + 1].1 * (3.0 * u2 - 2.0 * u3) + d(i + 1) * h * (u3 - u2)
}
const SEWN: f32 = 0.82; // and the handles on them
const BAND: f32 = 0.43; // where the bands go round the duffle
const NECK: f32 = 0.80 * (1.0 - FOOT) + FOOT;
const FOOT: f32 = 0.16; // the share of the way from the middle of the bottom to the rim that is bottom
impl Form {
    // the outline that straps and legs feel
    fn skin(&self) -> Skin {
        let line = |s: f32| (0..=14).map(|i| { let p = self.on(0.25, s, FOOT + (1.0 - FOOT) * i as f32 / 14.0); (p.y, p.z.abs().max(0.004)) }).collect::<Vec<_>>();
        let side = [line(-1.0), line(1.0)].map(|mut l| { l.sort_by(|a, b| a.0.total_cmp(&b.0)); l });
        let top = side[0].last().unwrap().0;
        Skin { side, long: self.kind.spec().long * 0.96, top, round: self.kind == Kind::Sling }
    }
    // where the straps are sewn on
    fn ends(&self) -> Vec<(Vec3, Vec3)> {
        let v = Vec3::new;
        match self.kind {
            Kind::Pack => {
                let m = |s: f32| (self.on(s * 0.36, -1.0, 0.90) - Vec3::Z * 0.004, self.on(s * 0.80, -1.0, 0.22) - Vec3::Z * 0.003);
                vec![(self.on(-0.30, -1.0, 0.93), self.on(0.30, -1.0, 0.93)), m(1.0), m(-1.0)]
            }
            Kind::Duffle => {
                let m = |s: f32| (self.on(-BAND, s, SEWN) + Vec3::Z * s * 0.004, self.on(BAND, s, SEWN) + Vec3::Z * s * 0.004);
                vec![m(1.0), m(-1.0), (self.on(-0.995, 1.0, 0.62) + v(-0.012, -0.018, 0.010), self.on(0.995, 1.0, 0.62) + v(0.012, -0.018, 0.010))]
            }
            Kind::Sling => {
                // tied into the neck; with the neck undone it lies on the back
                let neck = NECK - 0.30 * self.flap;
                let (a, b) = (self.wall(0.0, -1.0, neck), self.wall(0.0, 1.0, neck));
                let mid = (a + b) * 0.5 + Vec3::Y * 0.008;
                vec![(mid.lerp(a + v(0.0, 0.0, -0.010), self.zip.max(self.flap)), self.wall(-0.35, -0.94, FOOT + 0.02) + v(-0.006, 0.004, -0.014))]
            }
        }
    }
    fn straps(&self, ends: &[(Vec3, Vec3)], at: Vec3, q: Quat) -> Vec<Strap> {
        let g = self.kind.spec().grip;
        let w = |p: Vec3| at + q * p;
        let hand = [w(g - Vec3::X * GRIP), w(g + Vec3::X * GRIP)];
        let e: Vec<(Vec3, Vec3)> = ends.iter().map(|e| (w(e.0), w(e.1))).collect();
        match self.kind {
            Kind::Pack => vec![
                Strap::held(e[0].0, e[0].1, hand, (4, 4), (1.0, 1.0), 0.006, 0.25),
                Strap::free(e[1].0, e[1].1, 12, 0.50, q * Vec3::Z * -0.10, 0.009, 0.45),
                Strap::free(e[2].0, e[2].1, 12, 0.50, q * Vec3::Z * -0.10, 0.009, 0.45),
            ],
            Kind::Duffle => vec![
                Strap::held(e[0].0, e[0].1, hand, (6, 6), (1.0, 1.0), 0.007, 0.95),
                Strap::held(e[1].0, e[1].1, hand, (6, 6), (1.0, 1.0), 0.007, 0.95),
                Strap::free(e[2].0, e[2].1, 22, 0.92, q * Vec3::new(0.0, -0.16, 0.20), 0.006, 0.25),
            ],
            Kind::Sling => vec![Strap::held(e[0].0, e[0].1, hand, (5, 14), (1.0, 1.32), 0.008, 0.15)],
        }
    }
    // corners: how square it is seen from above
    fn square(&self) -> f32 {
        match self.kind { Kind::Sling => 2.15, Kind::Pack => 3.6, Kind::Duffle => 7.0 }
    }
    fn round(&self, th: f32) -> (f32, f32) {
        let e = 2.0 / self.square();
        let (s, c) = th.sin_cos();
        (c.signum() * c.abs().powf(e), s.signum() * s.abs().powf(e))
    }
    // how high an arm passes over the edge of the opening (1: it does not); below 0 the cloth has to give way
    fn over(&self, l: &Limb) -> f32 {
        let mut g = 1.0f32;
        for i in 0..40 {
            let (x, z) = self.round(i as f32 / 40.0 * TAU);
            for v in [0.82, 0.88, 0.94, 1.0] {
                let p = self.wall(x, z, v);
                let (off, w, y) = under(l, p);
                if off < 0.03 && (0.0..1.0).contains(&w) {
                    g = g.min(y - p.y);
                }
            }
        }
        g
    }
    // once round it in even steps
    fn ring(&self, n: usize) -> Vec<(f32, f32)> {
        let k = self.kind.spec();
        const M: usize = 4000;
        let p: Vec<(f32, f32)> = (0..=M).map(|i| self.round(i as f32 / M as f32 * TAU)).collect();
        let mut far = vec![0.0f32];
        for q in p.windows(2) {
            far.push(far.last().unwrap() + ((q[1].0 - q[0].0) * k.long).hypot((q[1].1 - q[0].1) * k.half));
        }
        let all = far[M];
        (0..n).map(|i| {
            let want = all * i as f32 / n as f32;
            let j = far.partition_point(|x| *x <= want).clamp(1, M);
            let u = (want - far[j - 1]) / (far[j] - far[j - 1]).max(1e-9);
            (p[j - 1].0 + (p[j].0 - p[j - 1].0) * u, p[j - 1].1 + (p[j].1 - p[j - 1].1) * u)
        }).collect()
    }
    fn rim(&self, x: f32) -> Vec3 {
        // (to the side the zip ends at; before anything is open)
        let p = Form { side: 1.0, zip: 0.0, flap: 0.0, ..self.clone() }.wall(x, 0.0, 1.0);
        Vec3::new(p.x, p.y, 0.0)
    }
    // how far the opening is apart at this place along it
    fn gap(&self, ux: f32) -> f32 {
        let x = ux * self.side;
        let s = self.zip * 2.3 - 1.15;
        let o = upto(s - x, -0.02, 0.30);
        match self.kind {
            Kind::Sling => self.flap,
            Kind::Pack => o * (0.22 + 0.78 * self.flap),
            Kind::Duffle => o * (0.25 + 0.75 * self.flap) * (1.0 - upto(ux.abs(), 0.80, 0.99)),
        }
    }
    // the cloth: (ux, uz) goes round it, v from the middle of the bottom (0) to the rim (1)
    fn wall(&self, ux: f32, uz: f32, v: f32) -> Vec3 {
        let t = ((v - FOOT) / (1.0 - FOOT)).max(0.0);
        let q = (v / FOOT).min(1.0);
        let (round, rise) = ((q * FRAC_PI_2).sin().powf(0.85), q * q * q);
        let ground = 1.0 - self.hang;
        let front = uz.max(0.0);
        let mut p;
        match self.kind {
            Kind::Pack => {
                let g = self.gap(ux);
                let a = (0.134 + 0.020 * (PI * (t * 0.95).min(1.0)).sin()) * if t > 0.0 { 1.0 } else { round };
                let lid = upto(t, 0.60, 1.0);
                let b = if t > 0.0 { (0.086 + 0.014 * (PI * t).sin() + 0.006 * ground * (1.0 - t)) * (1.0 - lid).max(0.0).powf(0.72) + 0.004 } else { 0.090 * round };
                let top = 0.47 - 0.125 * ux.abs().powf(2.7) - 0.012 * ground;
                let y = 0.024 * rise + (top - 0.024) * t.powf(0.97);
                let r = upto(t, 0.56, 1.0) * g;
                p = Vec3::new(ux * a, y, uz * b);
                p.z += r * if uz > 0.0 { (0.070 + 0.085 * self.flap) * uz } else { 0.055 * uz };
                p.y -= r * (front * (0.035 + 0.115 * self.flap) + 0.012);
                // the pocket in front
                let box_ = |x: f32, a: f32, b: f32, e: f32| upto(x, a - e, a + e) * (1.0 - upto(x, b - e, b + e));
                p.z += 0.034 * front.powf(0.5) * box_(p.x, -0.100, 0.100, 0.014) * box_(p.y, 0.050, 0.265, 0.016) * (uz > 0.3) as u32 as f32;
            }
            Kind::Duffle => {
                let g = self.gap(ux);
                let a = 0.292 * if t > 0.0 { 1.0 - 0.05 * upto(t, 0.55, 1.0) } else { round.max(q * 0.98) };
                let ang = -0.96 + (0.96 + FRAC_PI_2) * t;
                let wide = 0.138 + 0.012 * ground * (1.0 - t);
                let b = if t > 0.0 { wide * ang.cos().max(0.0).powf(0.80) + 0.004 } else { wide * 0.64 * round };
                let y = if t > 0.0 { 0.022 + (0.248 - 0.018 * ground) * (ang.sin() + 0.82) / 1.82 } else { 0.022 * rise };
                let r = upto(t, 0.48, 1.0) * g;
                p = Vec3::new(ux * a, y, uz * b);
                p.z += r * uz * (0.055 + 0.060 * self.flap);
                p.y -= r * (0.012 + 0.030 * self.flap);
                // hanging from its middle the ends go down; standing it sinks in between
                p.y -= self.hang * 0.030 * (ux * ux) - self.hang * 0.016 * t * (1.0 - ux * ux);
                p.y -= ground * 0.014 * t * (PI * (ux * 0.5 + 0.5)).sin();
            }
            Kind::Sling => {
                const RC: [(f32, f32); 8] = [(0.0, 0.118), (0.15, 0.158), (0.35, 0.166), (0.55, 0.140), (0.72, 0.078), (0.80, 0.030), (0.86, 0.036), (1.0, 0.088)];
                const YC: [(f32, f32); 8] = [(0.0, 0.020), (0.15, 0.060), (0.35, 0.140), (0.55, 0.222), (0.72, 0.292), (0.80, 0.325), (0.86, 0.345), (1.0, 0.388)];
                const RO: [(f32, f32); 8] = [(0.0, 0.124), (0.15, 0.166), (0.35, 0.178), (0.55, 0.174), (0.72, 0.164), (0.80, 0.152), (0.86, 0.158), (1.0, 0.205)];
                const YO: [(f32, f32); 8] = [(0.0, 0.020), (0.15, 0.054), (0.35, 0.122), (0.55, 0.188), (0.72, 0.244), (0.80, 0.282), (0.86, 0.296), (1.0, 0.232)];
                let g = self.flap;
                let mix = |a: &[(f32, f32)], b: &[(f32, f32)]| table(a, t) * (1.0 - g) + table(b, t) * g;
                let mut r = mix(&RC, &RO) + 0.030 * self.zip * (1.0 - g) * (-((t - 0.80) / 0.09).powi(2)).exp();
                r *= 1.0 - 0.07 * self.hang * (1.0 - upto(t, 0.5, 0.8)) + 0.03 * (1.0 - self.hang);
                let th = uz.atan2(ux);
                let near = (-((t - 0.82) / 0.16).powi(2)).exp();
                r *= 1.0 + (0.16 * (1.0 - g) + 0.05 * g) * near * (th * 13.0 + 0.7).sin() + 0.035 * upto(t, 0.8, 1.0) * (th * 5.0 + 1.0).sin();
                let y = if t > 0.0 { mix(&YC, &YO) + 0.012 * upto(t, 0.85, 1.0) * (th * 4.0).sin() } else { 0.020 * rise };
                let r = if t > 0.0 { r } else { r * round };
                p = Vec3::new(ux * r, y, uz * r);
            }
        }
        // cloth is never even
        let amp = match self.kind { Kind::Sling => 0.0075, Kind::Pack => 0.0032, Kind::Duffle => 0.0052 } * q;
        let (x, y, z) = (p.x * 1.0, p.y, p.z);
        let lump = (x * 31.0 + y * 17.0 + 1.3).sin() * (y * 37.0 - z * 23.0 + 0.4).sin() * 0.6 + (y * 74.0 + (x * 22.0 + z * 13.0).sin() * 1.6).sin() * 0.4 * (PI * t).sin().max(0.0);
        let out = Vec3::new(ux * 0.6, 0.0, uz).normalize_or(Vec3::ZERO);
        p += out * lump * amp * (1.0 - 0.8 * upto(t, 0.9, 1.0));
        // a hand inside pushes it out
        for h in self.hands.iter().flatten() {
            let d = p - *h;
            p += out * 0.020 * (-d.length_squared() / 0.0075).exp() * q;
        }
        // a forearm lies over the edge and folds it down, towards them
        for (l, much) in self.arms.iter().filter(|a| a.1 > 0.0) {
            let (off, w, y) = under(l, p);
            if p.y > y {
                let k = much * (1.0 - upto(off, l.r * 0.9, l.r + 0.060)) * upto(w, -0.05, 0.05) * (1.0 - upto(w, 0.92, 1.10)) * upto(t, 0.25, 0.50);
                let drop = (p.y - y) * 0.90 * k;
                let d = Vec3::new(l.a.x - l.b.x, 0.0, l.a.z - l.b.z).normalize_or(Vec3::ZERO);
                p += d * (drop * 0.30).min(0.035) - Vec3::Y * drop;
            }
        }
        p.y *= 1.0 + self.squash;
        let s = 1.0 - self.squash * 0.6;
        p.x *= s;
        p.z *= s;
        let low = (1.0 - p.y / 0.42).clamp(0.0, 1.0);
        p += self.slosh * low * self.hang;
        // and a leg dents it
        for _ in 0..2 {
            self.legs.iter().for_each(|l| dent(l, &mut p));
        }
        p
    }
    fn paint(&self, ux: f32, uz: f32, v: f32, p: Vec3) -> C3 {
        let t = (v - FOOT) / (1.0 - FOOT);
        let m = |a: C3, b: C3, k: f32| -> C3 { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k) };
        let grain = 1.0 + 0.10 * ((p.x * 190.0).sin() * (p.y * 210.0 + p.z * 170.0).sin()) + 0.06 * ((p.x * 41.0 + p.z * 33.0).sin() * (p.y * 37.0).sin());
        let c = match self.kind {
            Kind::Pack => {
                let body = m([0.135, 0.165, 0.085], [0.060, 0.058, 0.055], 1.0 - upto(t, 0.10, 0.13));
                // piping round the pocket
                let e = |x: f32, a: f32| (-((x - a) / 0.006).powi(2)).exp();
                let k = if uz > 0.3 { (e(p.x.abs(), 0.100) * (0.04..0.27).contains(&p.y) as u32 as f32).max(e(p.y, 0.265) * (p.x.abs() < 0.105) as u32 as f32) } else { 0.0 };
                m(body, [0.035, 0.040, 0.030], k * 0.8)
            }
            Kind::Duffle => m([0.075, 0.110, 0.180], [0.045, 0.048, 0.055], (1.0 - upto(t, 0.06, 0.09)).max(upto(ux.abs(), 0.965, 0.985))),
            Kind::Sling => {
                let th = uz.atan2(ux);
                let on = |a: f32, b: f32, w: f32, h: f32| (wrap(th - a).abs() < w && (t - b).abs() < h) as u32 as f32;
                let c = m([0.370, 0.290, 0.175], [0.200, 0.150, 0.090], 0.6 * (1.0 - upto(t, 0.0, 0.16)));
                let c = m(c, [0.260, 0.115, 0.075], on(1.15, 0.36, 0.36, 0.115));
                let c = m(c, [0.130, 0.175, 0.230], on(2.75, 0.28, 0.30, 0.090));
                m(c, [0.180, 0.200, 0.105], on(-0.65, 0.42, 0.30, 0.100))
            }
        };
        c.map(|x| x * grain)
    }
    // a place on the cloth where it is this far along, front (1) or back (-1)
    fn on(&self, ux: f32, side: f32, v: f32) -> Vec3 {
        let n = self.square();
        self.wall(ux, side * (1.0 - ux.abs().powf(n)).max(0.0).powf(1.0 / n), v)
    }
}

// ---------------------------------------------------------------- drawing
struct Pen<'a> {
    o: &'a mut Vec<P>,
    at: Vec3,
    rot: Quat,
    floor: f32,
}
impl Pen<'_> {
    fn p(&self, p: Vec3) -> Vec3 {
        let mut q = self.at + self.rot * p;
        q.y = q.y.max(self.floor + 0.004);
        q
    }
    fn tri(&mut self, v: [(Vec3, Vec3, C3); 3], k: f32) {
        for (p, n, c) in v {
            self.o.push([p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], k]);
        }
    }
    // a band along points, flat side along `face`
    fn band(&mut self, pts: &[Vec3], face: impl Fn(usize) -> Vec3, wide: impl Fn(f32) -> f32, thick: f32, c: C3) {
        let n = pts.len();
        let w: Vec<Vec3> = pts.iter().map(|p| self.p(*p)).collect();
        let ring: Vec<[(Vec3, Vec3); 8]> = (0..n).map(|i| {
            let d = (w[(i + 1).min(n - 1)] - w[i.saturating_sub(1)]).normalize_or(Vec3::X);
            // on the floor it lies flat
            let flat = 1.0 - ((w[i].y - self.floor) / (wide(0.5) * 0.6 + 0.004)).clamp(0.0, 1.0);
            let up = (self.rot * face(i)).lerp(Vec3::Y, smooth(flat * 1.6)).reject_from(d).normalize_or(d.any_orthonormal_vector());
            let s = d.cross(up);
            let (a, b) = (wide(i as f32 / (n - 1) as f32) * 0.5, thick * 0.5);
            let q = |x: f32, y: f32, m: Vec3| (w[i] + s * a * x + up * b * y, m);
            [q(-1.0, 1.0, up), q(1.0, 1.0, up), q(1.0, 1.0, s), q(1.0, -1.0, s), q(1.0, -1.0, -up), q(-1.0, -1.0, -up), q(-1.0, -1.0, -s), q(-1.0, 1.0, -s)]
        }).collect();
        for r in ring.windows(2) {
            for j in [0, 2, 4, 6] {
                let q = |r: &[(Vec3, Vec3); 8], j: usize| (r[j].0, r[j].1, c);
                self.tri([q(&r[0], j), q(&r[0], j + 1), q(&r[1], j + 1)], 0.0);
                self.tri([q(&r[0], j), q(&r[1], j + 1), q(&r[1], j)], 0.0);
            }
        }
    }
    fn rope(&mut self, pts: &[Vec3], r: f32, c: C3) {
        let w: Vec<Vec3> = pts.iter().map(|p| self.p(*p)).collect();
        for (i, q) in w.windows(2).enumerate() {
            bar(self.o, q[0], q[1], r, r, c.map(|x| x * [1.0, 0.72][i & 1]), 0.0, false);
        }
    }
}
// a strap faces away from the bag, and upwards where it lies over it
fn face(side: f32) -> impl Fn(usize) -> Vec3 {
    move |_| Vec3::new(0.0, 0.45, 0.90 * side)
}
fn curve(p: &[Vec3], n: usize) -> Vec<Vec3> {
    // smooth through all points
    let k = p.len() - 1;
    (0..=n).map(|i| {
        let x = i as f32 / n as f32 * k as f32;
        let (j, u) = ((x as usize).min(k - 1), x - (x as usize).min(k - 1) as f32);
        let (a, b, c, d) = (p[j.saturating_sub(1)], p[j], p[j + 1], p[(j + 2).min(k)]);
        (b * 2.0 + (c - a) * u + (a * 2.0 - b * 5.0 + c * 4.0 - d) * u * u + (b * 3.0 - a - c * 3.0 + d) * u * u * u) * 0.5
    }).collect()
}
const BLACK: C3 = [0.040, 0.040, 0.042];
const BRASS: C3 = [0.50, 0.42, 0.24];
impl Bag {
    fn draw(&self, o: &mut Vec<P>) {
        if self.fresh {
            return;
        }
        let first = o.len();
        let f = &self.form;
        let mut pen = Pen { o, at: self.at, rot: self.rot, floor: self.low };
        let lag = -f.slosh * f.hang;
        // ---- the cloth, outside
        // (finer when it is looked into)
        let (nt, nv) = if self.dig.is_some() { (144, 60) } else { (88, 36) };
        let ring = f.ring(nt);
        let grid = |v0: f32, v1: f32, nv: usize, inside: f32| -> Vec<Vec<(Vec3, f32, f32, f32)>> {
            (0..=nv).map(|j| {
                let v = v0 + (v1 - v0) * j as f32 / nv as f32;
                (0..nt).map(|i| {
                    let (ux, uz) = ring[i];
                    let p = f.wall(ux, uz, v);
                    let mid = Vec3::new(p.x * 0.96, p.y, if f.kind == Kind::Sling { p.z * 0.96 } else { 0.0 });
                    (p.lerp(mid, inside) - Vec3::Y * 0.002 * inside, ux, uz, v)
                }).collect()
            }).collect()
        };
        let sheet = |pen: &mut Pen, g: &Vec<Vec<(Vec3, f32, f32, f32)>>, flip: f32, c: &dyn Fn(&(Vec3, f32, f32, f32)) -> C3| {
            let nv = g.len() - 1;
            let n = |j: usize, i: usize| {
                let a = g[j][(i + 1) % nt].0 - g[j][(i + nt - 1) % nt].0;
                let b = g[(j + 1).min(nv)][i].0 - g[j.saturating_sub(1)][i].0;
                b.cross(a).normalize_or(if j == 0 { -Vec3::Y } else { Vec3::Y }) * flip
            };
            let pts: Vec<Vec<(Vec3, Vec3, C3)>> = (0..=nv).map(|j| (0..nt).map(|i| (pen.p(g[j][i].0), pen.rot * n(j, i), c(&g[j][i]))).collect()).collect();
            for j in 0..nv {
                for i in 0..nt {
                    let k = (i + 1) % nt;
                    pen.tri([pts[j][i], pts[j][k], pts[j + 1][k]], 0.0);
                    pen.tri([pts[j][i], pts[j + 1][k], pts[j + 1][i]], 0.0);
                }
            }
        };
        sheet(&mut pen, &grid(0.0, 1.0, nv, 0.0), 1.0, &|q| f.paint(q.1, q.2, q.3, q.0));
        // ---- inside: lining down to what is in it
        let open = f.zip.max(f.flap);
        if open > 0.02 {
            let (low, lining): (f32, C3) = match f.kind { Kind::Pack => (0.56, [0.050, 0.055, 0.045]), Kind::Duffle => (0.50, [0.060, 0.065, 0.075]), Kind::Sling => (0.50, [0.200, 0.150, 0.090]) };
            let g = grid(low, 1.0, 16, 0.05);
            let deep = move |q: &(Vec3, f32, f32, f32)| { let k = 0.35 + 0.65 * upto(q.3, low, 1.0); lining.map(|x| x * k) };
            sheet(&mut pen, &g, -1.0, &deep);
            // clothes and things, bedded in each other
            let cloths: [C3; 6] = [[0.30, 0.09, 0.07], [0.33, 0.31, 0.27], [0.09, 0.14, 0.20], [0.24, 0.20, 0.10], [0.11, 0.16, 0.10], [0.20, 0.20, 0.21]];
            let rim: Vec<Vec3> = g[0].iter().map(|q| q.0).collect();
            let mid = rim.iter().sum::<Vec3>() / nt as f32;
            let seeds: [(f32, f32); 9] = [(0.0, 0.0), (0.55, 0.3), (-0.5, 0.35), (0.2, -0.5), (-0.3, -0.45), (0.85, -0.2), (-0.85, -0.1), (0.15, 0.65), (-0.1, 0.2)];
            let nr = 22;
            let (ax, az) = (rim.iter().map(|p| p.x.abs()).fold(0.01, f32::max), rim.iter().map(|p| p.z.abs()).fold(0.01, f32::max));
            let cell = |p: Vec3| {
                let q = (p.x / ax, p.z / az);
                let mut l: Vec<(f32, usize)> = seeds.iter().enumerate().map(|(i, s)| ((q.0 - s.0).hypot(q.1 - s.1), i)).collect();
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                (l[0].1, l[1].0 - l[0].0)
            };
            let stir: Vec<Vec3> = f.hands.iter().flatten().copied().collect();
            let bed = |i: usize, r: usize| {
                let p = mid.lerp(rim[i], r as f32 / nr as f32);
                let (c, e) = cell(p);
                let dent = stir.iter().map(|h| 0.035 * (-((p.x - h.x).powi(2) + (p.z - h.z).powi(2)) / 0.0030).exp()).sum::<f32>();
                (p + Vec3::Y * (0.030 * upto(e, 0.0, 0.45) + 0.006 * ((p.x * 90.0 + c as f32).sin() * (p.z * 80.0).sin()) - dent), cloths[c % 6].map(|x| x * (0.35 + 0.65 * upto(e, 0.0, 0.16))))
            };
            for r in 0..nr {
                for i in 0..nt {
                    let k = (i + 1) % nt;
                    let q = [bed(i, r), bed(k, r), bed(k, r + 1), bed(i, r + 1)];
                    let n = { let n = (q[1].0 - q[3].0).cross(q[2].0 - q[0].0).normalize_or(Vec3::Y); pen.rot * if n.y < 0.0 { -n } else { n } };
                    let v = q.map(|(p, c)| (pen.p(p), n, c));
                    pen.tri([v[0], v[1], v[2]], 0.0);
                    pen.tri([v[0], v[2], v[3]], 0.0);
                }
            }
            // a jar and a tin among them
            let y = mid.y + 0.026;
            for (p, a, r, h, c) in [(Vec3::new(ax * 0.50, y, az * 0.35), Vec3::new(0.3, 0.9, 0.2), 0.027, 0.045, [0.42, 0.40, 0.36]), (Vec3::new(-ax * 0.45, y, -az * 0.30), Vec3::new(0.95, 0.15, 0.3), 0.024, 0.060, [0.36, 0.22, 0.06])] {
                let (p, a) = (pen.p(p), (pen.rot * a).normalize());
                bar(pen.o, p - a * h * 0.5, p + a * h * 0.5, r, r, c, 3.0, false);
            }
        }
        // ---- what is sewn on
        match f.kind {
            Kind::Pack => self.pack(&mut pen),
            Kind::Duffle => self.duffle(&mut pen),
            Kind::Sling => self.sling(&mut pen, lag),
        }
        // ---- what they took out
        if let Some((m, a)) = self.thing {
            match f.kind {
                Kind::Pack => {
                    bar(pen.o, m - a * 0.052, m + a * 0.052, 0.034, 0.034, [0.50, 0.49, 0.46], 3.0, false);
                    bar(pen.o, m - a * 0.038, m + a * 0.038, 0.0348, 0.0348, [0.48, 0.12, 0.06], 0.0, false);
                }
                Kind::Duffle => {
                    bar(pen.o, m - a * 0.085, m + a * 0.065, 0.034, 0.034, [0.10, 0.28, 0.34], 3.0, true);
                    bar(pen.o, m + a * 0.080, m + a * 0.122, 0.014, 0.014, [0.45, 0.44, 0.40], 3.0, false);
                }
                Kind::Sling => {
                    bar(pen.o, m - a * 0.004, m + a * 0.004, 0.037, 0.035, [0.50, 0.08, 0.05], 3.0, true);
                    bar(pen.o, m + a * 0.034, m + a * 0.052, 0.0028, 0.0022, [0.16, 0.10, 0.05], 0.0, false);
                }
            }
        }
        // out of the inventory it grows to its size on the way
        if self.came > 2 && self.go < 0.4 {
            let (c, g) = (self.at + self.rot * self.kind.spec().com, 0.15 + 0.85 * smooth(self.go / 0.4));
            for p in &mut o[first..] {
                let x = c + (Vec3::new(p[0], p[1], p[2]) - c) * g;
                (p[0], p[1], p[2]) = (x.x, x.y, x.z);
            }
        }
    }
    // a zip along the rim: both tapes, and the slider
    fn zipper(&self, pen: &mut Pen, from: f32, to: f32) {
        let f = &self.form;
        for side in [1.0f32, -1.0] {
            let pts: Vec<Vec3> = (0..=60).map(|i| { let x = from + (to - from) * i as f32 / 60.0; f.on(x, side, 1.0) + Vec3::Y * 0.0022 + Vec3::Z * side * 0.001 }).collect();
            pen.band(&pts, |_| Vec3::Y, |_| 0.011, 0.0035, BLACK);
            let teeth: Vec<Vec3> = pts.iter().map(|p| *p + Vec3::Y * 0.0020 - Vec3::Z * side * 0.0035).collect();
            pen.band(&teeth, |_| Vec3::Y, |_| 0.004, 0.0030, BRASS);
        }
        let x = ((f.zip * 1.84 - 0.92) * f.side).clamp(from, to);
        let p = (f.on(x, 1.0, 1.0) + f.on(x, -1.0, 1.0)) * 0.5 + Vec3::Y * 0.005;
        pen.band(&[p - Vec3::X * 0.008, p + Vec3::X * 0.008], |_| Vec3::Y, |_| 0.013, 0.007, BRASS);
        let hang = Vec3::new(0.010 * f.side, if f.hang > 0.5 { -0.018 } else { 0.020 }, 0.012);
        pen.band(&[p + Vec3::Y * 0.003, p + Vec3::Y * 0.003 + hang, p + Vec3::Y * 0.003 + hang * 1.8], |_| Vec3::Z, |_| 0.007, 0.003, [0.30, 0.10, 0.05]);
    }
    fn pack(&self, pen: &mut Pen) {
        let f = &self.form;
        let v = Vec3::new;
        self.zipper(pen, -0.93, 0.93);
        // the pocket's own zip
        let line: Vec<Vec3> = (0..=20).map(|i| { let ux = -0.60 + 1.20 * i as f32 / 20.0; f.on(ux, 1.0, FOOT + (1.0 - FOOT) * 0.475) + Vec3::Z * 0.002 }).collect();
        pen.band(&line, |_| Vec3::Z, |_| 0.008, 0.003, BLACK);
        let e = line[17] + Vec3::Z * 0.004;
        pen.band(&[e, e - Vec3::Y * 0.028], |_| Vec3::Z, |_| 0.006, 0.0025, [0.30, 0.10, 0.05]);
        // a band across each side that pulls it tight, with its buckle
        for s in [1.0f32, -1.0] {
            let l: Vec<Vec3> = (0..=16).map(|i| {
                let th = if s > 0.0 { -0.85 + 1.70 * i as f32 / 16.0 } else { PI - 0.85 + 1.70 * i as f32 / 16.0 };
                let (ux, uz) = f.round(th);
                f.wall(ux, uz, 0.60) + v(ux, 0.0, uz).normalize() * 0.003
            }).collect();
            let q = l.clone();
            pen.band(&l, move |i| v(q[i].x, 0.0, q[i].z * 2.0), |_| 0.016, 0.003, BLACK);
            let m = l[if s > 0.0 { 12 } else { 4 }];
            pen.band(&[m - Vec3::Z * 0.014 + Vec3::X * s * 0.004, m + Vec3::Z * 0.014 + Vec3::X * s * 0.004], |_| Vec3::X * s, |_| 0.024, 0.008, [0.055, 0.055, 0.058]);
        }
        // shoulder straps: padded above, a thin band below
        for h in [1, 2] {
            let (pts, up) = self.strap(h, 48, -1.0);
            pen.band(&pts[..=30], |i| up[i], |u| 0.052 * (1.0 - 0.35 * u * u), 0.011, [0.060, 0.066, 0.050]);
            pen.band(&pts[29..], |i| up[29 + i], |_| 0.020, 0.003, BLACK);
            let (m, n) = (pts[30], pts[32]);
            let d = (n - m).normalize_or(-Vec3::Y);
            pen.band(&[m - d * 0.010, m + d * 0.012], |_| up[31], |_| 0.030, 0.009, [0.055, 0.055, 0.058]);
        }
        // the loop on top
        pen.band(&self.strap(0, 36, -1.0).0, face(-1.0), |u| 0.018 + 0.005 * (u * PI).sin(), 0.006, BLACK);
    }
    fn duffle(&self, pen: &mut Pen) {
        let f = &self.form;
        let v = Vec3::new;
        const WEB: C3 = [0.330, 0.255, 0.150];
        self.zipper(pen, -0.90, 0.90);
        let x = BAND;
        for side in [1.0f32, -1.0] {
            for s in [1.0f32, -1.0] {
                let l: Vec<Vec3> = (0..=26).map(|i| { let p = f.on(x * s, side, 0.02 + (SEWN - 0.02) * i as f32 / 26.0); p + v(0.0, if i < 6 { -0.001 } else { 0.0 }, side * 0.003) }).collect();
                let q = l.clone();
                pen.band(&l, move |i| { let d = q[(i + 1).min(26)] - q[i.saturating_sub(1)]; Vec3::X.cross(d) * side }, |_| 0.032, 0.004, WEB);
                // a patch of leather where the handle is sewn on
                let e = l[25];
                pen.band(&[e - Vec3::Y * 0.030 + Vec3::Z * side * 0.003, e + Vec3::Y * 0.012], |_| Vec3::Z * side, |_| 0.042, 0.005, [0.150, 0.075, 0.035]);
            }
            let pts = self.strap(if side > 0.0 { 0 } else { 1 }, 52, side).0;
            pen.band(&pts, face(side), |_| 0.030, 0.005, WEB);
            // what the hand holds is wrapped
            pen.band(&pts[22..=30], face(side), |_| 0.034, 0.011, [0.150, 0.075, 0.035]);
        }
        // rings at the ends, and the long strap that hangs from them
        for s in [1.0f32, -1.0] {
            let c = f.on(s * 0.995, 1.0, 0.62) + v(s * 0.010, 0.0, 0.0);
            let ring: Vec<Vec3> = (0..=16).map(|i| { let a = i as f32 / 16.0 * TAU; c + v(0.006 * s, a.cos() * 0.019, a.sin() * 0.019) }).collect();
            let w: Vec<Vec3> = ring.iter().map(|p| pen.p(*p)).collect();
            w.windows(2).for_each(|q| bar(pen.o, q[0], q[1], 0.0030, 0.0030, BRASS, 3.0, false));
        }
        let (pts, up) = self.strap(2, 88, 1.0);
        pen.band(&pts, |i| up[i], |_| 0.030, 0.004, WEB.map(|x| x * 0.85));
        // (worn, the pad is on the shoulder)
        let worn = self.fit.as_ref().map_or(12.0, |t| (t.crest() as f32 / 45.0 * 88.0 - 9.0).clamp(2.0, 68.0));
        let pad = 35.0 + (worn - 35.0) * self.wraps[2];
        let (a, u) = (pad as usize, pad.fract());
        let (p, m): (Vec<Vec3>, Vec<Vec3>) = (a..=a + 18).map(|i| (pts[i].lerp(pts[i + 1], u), up[i].lerp(up[i + 1], u))).unzip();
        pen.band(&p, |i| m[i], |_| 0.050, 0.010, [0.150, 0.075, 0.035]);
    }
    fn sling(&self, pen: &mut Pen, lag: Vec3) {
        let f = &self.form;
        let v = Vec3::new;
        const ROPE: C3 = [0.470, 0.380, 0.230];
        let (undone, open) = (f.zip, f.flap);
        let neck = NECK;
        // three turns round the neck; undone they slip down the sack
        let coil: Vec<Vec3> = (0..=78).map(|i| {
            let a = i as f32 / 78.0 * TAU * 3.0;
            let k = i as f32 / 78.0;
            let vv = neck - 0.018 + 0.036 * k - 0.30 * open - 0.03 * undone * k;
            let p = f.wall(a.cos(), a.sin(), vv);
            let r = v(a.cos(), 0.0, a.sin());
            p + r * (0.006 + 0.012 * undone * (1.0 - open) + 0.004 * (a * 2.0).sin() * undone)
        }).collect();
        pen.rope(&coil, 0.0062, ROPE);
        // the knot and its two ends
        let k = coil[4] * v(1.0, 1.0, 1.0);
        let out = v(k.x, 0.0, k.z).normalize_or(Vec3::X);
        for (a, b) in [(v(0.0, 0.5, 0.8), 0.014), (v(0.0, -0.5, 0.8), 0.014)] {
            let q = k + out * 0.010;
            pen.rope(&[q - a * b, q + a * b], 0.0085 * (1.0 - 0.35 * undone), ROPE);
        }
        for s in [1.0f32, -1.0] {
            let pts = curve(&[k + out * 0.012, k + out * 0.040 + v(0.0, 0.004, s * 0.022), k + out * (0.050 + 0.02 * undone) + v(0.0, -0.035, s * 0.040) + lag, k + out * 0.046 + v(0.0, -0.080, s * 0.046) + lag * 1.5], 12);
            pen.rope(&pts, 0.0052, ROPE);
        }
        // what it is carried by: up from the neck, through the hand, and down again behind it to a corner of the sack
        pen.rope(&self.strap(0, 95, 1.0).0, 0.0072, ROPE);
        let corner = f.wall(-0.35, -0.94, FOOT + 0.02);
        // a corner of the cloth tied off round a pebble, so that the rope holds
        let c = pen.p(corner + v(-0.006, 0.000, -0.012));
        bar(pen.o, c, c + Vec3::Y * 0.001, 0.019, 0.019, [0.330, 0.255, 0.155], 0.0, true);
        // big stitches round the patches
        let on = |th: f32, t: f32| { let p = f.wall(th.cos(), th.sin(), FOOT + (1.0 - FOOT) * t); p + v(th.cos(), 0.0, th.sin()) * 0.0022 };
        for (a, b, w, h) in [(1.15f32, 0.36f32, 0.36f32, 0.115f32), (2.75, 0.28, 0.30, 0.090), (-0.65, 0.42, 0.30, 0.100)] {
            let n = 9;
            for i in 0..n {
                let u = -1.0 + 2.0 * (i as f32 + 0.5) / n as f32;
                for s in [1.0f32, -1.0] {
                    for (p, q) in [(on(a + w * u, b + h * s * 0.90), on(a + w * u + 0.02, b + h * s * 1.14)), (on(a + w * s * 0.92, b + h * u), on(a + w * s * 1.10, b + h * u + 0.008))] {
                        let (p, q) = (pen.p(p), pen.p(q));
                        bar(pen.o, p, q, 0.0017, 0.0017, [0.56, 0.50, 0.38], 0.0, false);
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod check {
    use super::*;
    use crate::*;
    // every bag through hand, back, search and the other hand, in numbers
    #[test]
    fn bags_in_the_world() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let mut spot = (f32::MAX, Vec2::ZERO);
        for i in 0..3000 {
            let p = Vec2::new((i as f32 * 7.3).sin() * 140.0, (i as f32 * 11.7).cos() * 140.0);
            let (h, w) = land(p.x, p.y);
            let rough = (0..8).map(|k| { let a = k as f32 * 0.785; (1..5).map(|q| (ground(p.x + a.sin() * q as f32 * 3.0, p.y + a.cos() * q as f32 * 3.0) - h).abs()).fold(0.0, f32::max) }).fold(0.0, f32::max);
            if h > w + 2.0 && rough < spot.0 {
                spot = (rough, p);
            }
        }
        println!("BAG place {:?}, {:.2} m uneven", spot.1, spot.0);
        let gpu = &init_gpu();
        std::thread::scope(|th| { let only = std::env::var("BAG_ONLY").ok(); if only.is_none() { th.spawn(|| crowded(spot.1, gpu)); } for kind in Kind::ALL { if only.as_ref().is_some_and(|o| o != kind.name()) { continue; } th.spawn(move || {
            let (mut sc, _st) = creator::Scene::new_world(gpu.clone(), 64, 64, None).expect("human assets must exist");
            sc.place_world(spot.1, 0.0);
            sc.stage.bodies &= std::env::var("BAG_BARE").is_err();
            let dt = 1.0 / 60.0;
            let (hands, feet, root) = ([sc.d.bone("wrist.L"), sc.d.bone("wrist.R")], [sc.d.bone("foot.L"), sc.d.bone("foot.R")], sc.d.bone("root"));
            let _ = feet;
            let mut past: Vec<[Vec3; 2]> = vec![];
            let (mut name, mut dug, mut t1) = ("", false, 0.0f32);
            // slip, jolt, off its place, deepest in the body, strap under the skin, strap off it
            let mut m = [0.0f32; 6];
            let mut when = [0.0f32; 6];
            let (mut deep, mut lies) = (String::new(), String::new());
            let mut f = 0;
            loop {
                let t = f as f32 * dt;
                f += 1;
                // (off the back first, and on again after it)
                let dig = sc.bags.digging() || sc.bags.moving();
                // (the next thing is asked for when the bag has arrived, however long that takes)
                if t1 > 0.0 && t < t1 + 1.2 + dt && t < 60.0 && sc.bags.moving() { t1 += dt; }
                let d = if t > 18.0 && dug && !dig && t1 == 0.0 { t1 = t; 0.0 } else if t1 > 0.0 { t - t1 } else { 0.0 };
                let (n, go, gait) = match t {
                    t if t < 0.5 => ("empty", 0.0, 0), t if t < 1.6 => ("to the right hand", 0.0, 0), t if t < 4.0 => ("walking, in the hand", 1.0, 0), t if t < 7.0 => ("running, in the hand", 1.0, 2),
                    t if t < 8.5 => ("stopping", 0.0, 0), t if t < 9.8 => ("to the back", 0.0, 0), t if t < 12.5 => ("walking, worn", -1.0, 0), t if t < 15.5 => ("running, worn", -1.0, 2), t if t < 17.0 => ("stopping, worn", 0.0, 0),
                    _ if t1 == 0.0 => ("searching", 0.0, 0), _ if d < 1.2 => ("back on", 0.0, 0), _ if d < 2.6 => ("to the left hand", 0.0, 0), _ if d < 4.5 => ("jogging, left hand", 1.0, 1), _ => ("", 0.0, 0),
                };
                if n != name {
                    if !name.is_empty() {
                        println!("BAG {:<9}{:<22} strap out of the hand {:>4.0} mm at {:>5.2} | hand jolt {:>4.0} mm at {:>5.2} | off its place {:>4.0} mm | in the body {:>3.0} mm ({lies}) | strap under the skin {:>3.0} mm at {:.2} ({deep}), off it {:>3.0} mm", kind.name(), name, m[0] * 1e3, when[0], m[1] * 1e3, when[1], m[2] * 1e3, m[3] * 1e3, m[4] * 1e3, when[4], m[5] * 1e3);
                    }
                    match n {
                        "to the right hand" => sc.bag_to(kind, Some(1)).unwrap(),
                        "to the back" => sc.bag_to(kind, Some(2)).unwrap(),
                        "searching" => { println!("BAG search: {:?}", sc.bag_search_any()); dug = true; }
                        "to the left hand" => sc.bag_to(kind, Some(0)).unwrap(),
                        _ => {}
                    }
                    (name, m, when) = (n, [0.0; 6], [0.0; 6]);
                    deep.clear();
                    lies.clear();
                    if n.is_empty() {
                        break;
                    }
                }
                let hips = sc.world_hips();
                sc.set_world_steer(Vec2::new(0.0, go), None, gait, (hips - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(dt);
                past.push(hands.map(|j| sc.pose.t[j] - sc.pose.t[root]));
                macro_rules! see { ($i:expr, $v:expr) => {{ let v = $v; if v > m[$i] { (m[$i], when[$i]) = (v, t); } }} }
                if let [.., x, y, z] = past[..] {
                    (0..2).for_each(|k| see!(1, ((z[k] - y[k]) - (y[k] - x[k])).length()));
                }
                let Some(b) = sc.bags.on.iter().flatten().next() else { continue };
                if std::env::var("BAG_TRACE").is_ok() && (12.20..13.2).contains(&b.clock()) {
                    let q = |p: Vec3| { let p = p - b.load.x; format!("{:.2} {:.2} {:.2}", p.x, p.y, p.z) };
                    println!("BAG trace {:>6.3} bend {:.2?} found {:.2?} {:.2?} | hands {} / {} | straps {} / {} firm {:.2} {:.2} | root {:.3?} {}", b.clock(), b.bend, b.found[0].to_array(), b.found[1].to_array(), q(b.tail[0]), q(b.tail[1]), q(b.straps[0].mid()), q(b.straps[1].mid()), b.straps[0].firm, b.straps[1].firm, (sc.pose.t[root] - b.load.x).to_array(), sc.world_ragdoll_state());
                }
                if let [.., x, y, z] = past[..] {
                    for k in 0..2 {
                        let (v0, v1) = ((y[k] - x[k]) * 1e3, (z[k] - y[k]) * 1e3);
                        if (v1 - v0).length() > 34.0 {
                            println!("BAG jolt {:<9}{t:>6.2} go {:.2} dig {:>5.2} hand {k}: {:.0?} then {:.0?} mm, hand at {:.2?}", kind.name(), b.go, b.clock(), v0.to_array(), v1.to_array(), z[k].to_array());
                        }
                    }
                }
                see!(0, b.slip);
                if b.worn() && f % 4 == 0 {
                    let (p, q) = b.fit.as_ref().unwrap().place(&sc.rest, &sc.pose);
                    see!(2, (b.at + b.rot * b.kind.spec().com).distance(p + q * b.kind.spec().com));
                    // the skin and the cloth near it
                    let skin: Vec<(Vec3, Vec3)> = (0..sc.d.nb).filter(|v| sc.body[*v].distance_squared(b.at) < 0.7).map(|v| { let (i, w) = sc.d.hung(v); (sc.body[v], (0..4).map(|x| sc.pose.r[i[x] as usize] * sc.rest.n[v] * w[x]).sum::<Vec3>().normalize_or(Vec3::Y)) }).collect();
                    let sign = |p: Vec3| { let mut l: Vec<(f32, f32)> = skin.iter().map(|k| (k.0.distance_squared(p), (p - k.0).dot(k.1))).collect(); l.sort_by(|a, b| a.0.total_cmp(&b.0)); if l.is_empty() { 1.0 } else { l[..4].iter().map(|k| k.1).sum::<f32>() / 4.0 } };
                    for i in 0..30 {
                        let x = b.at + b.rot * b.form.on([-0.85f32, -0.5, 0.0, 0.5, 0.85][i % 5], -1.0, 0.25 + 0.14 * (i / 5) as f32);
                        let g = sign(x);
                        if -g > m[3].max(0.008) {
                            let v = (0..sc.d.nb).min_by(|a, b| sc.body[*a].distance_squared(x).total_cmp(&sc.body[*b].distance_squared(x))).unwrap();
                            lies = format!("place {i} {}", sc.d.bones[sc.d.bone_of(v)].name);
                        }
                        see!(3, -g);
                    }
                    for (_, l) in b.lies_on_them() {
                        for (n, (p, _)) in l.iter().enumerate().skip(4).take(l.len() - 8) {
                            let g = sign(*p);
                            if -g > m[4].max(0.012) {
                                let v = (0..sc.d.nb).min_by(|a, b| sc.body[*a].distance_squared(*p).total_cmp(&sc.body[*b].distance_squared(*p))).unwrap();
                                deep = format!("{n} of {} in {}", l.len(), sc.d.bones[sc.d.bone_of(v)].name);
                            }
                            see!(4, -g);
                            see!(5, g);
                        }
                    }
                }
                assert!(t < 60.0, "it never ends: {name}");
            }
        }); } });
    }
    // all three at once, over the ground and off their feet
    fn crowded(at: Vec2, gpu: &Gpu) {
        let (mut sc, _st) = creator::Scene::new_world(gpu.clone(), 64, 64, None).expect("human assets must exist");
        sc.place_world(at, 0.0);
        let mut worst = [(0.0f32, 0.0f32); 2];
        let mut state = String::new();
        for f in 0..1140 {
            let t = f as f32 / 60.0;
            match f {
                10 => sc.bag_to(Kind::Pack, Some(2)).unwrap(),
                20 => sc.bag_to(Kind::Duffle, Some(1)).unwrap(),
                30 => sc.bag_to(Kind::Sling, Some(0)).unwrap(),
                300 => println!("BAG three: searching with both hands full: {:?}", sc.bag_search(Kind::Duffle)),
                310 => sc.bag_to(Kind::Pack, Some(1)).unwrap(),
                480 => sc.world_shove(1, Vec3::new(0.3, 0.1, 1.0).normalize() * 1500.0, 0.25),
                600 => println!("BAG three: collapses: {:?}", sc.world_death(1)),
                800 => println!("BAG three: gets up: {:?}", sc.world_death(1)),
                1050 => sc.bag_to(Kind::Pack, None).unwrap(),
                _ => {}
            }
            let hips = sc.world_hips();
            let go = if (60..440).contains(&f) { 1.0 } else { 0.0 };
            sc.set_world_steer(Vec2::new(0.0, go), None, 1, (hips - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            let now = format!("{} {:?}", sc.world_ragdoll_state(), [0, 1, 2].map(|i| sc.bags.on[i].as_ref().map(|b| b.kind)));
            if now != state {
                println!("BAG three {t:>5.2} s: {now}");
                state = now;
            }
            for b in sc.bags.on.iter().flatten() {
                assert!(b.at.is_finite() && b.rot.is_finite() && b.straps.iter().all(|s| s.p.iter().all(|p| p.is_finite())), "{:?} at {t}", b.kind);
                let g = ground(b.at.x, b.at.z) - (b.at + b.rot * b.kind.spec().com).y;
                if b.slip > worst[0].0 { worst[0] = (b.slip, t) }
                if g > worst[1].0 { worst[1] = (g, t) }
            }
        }
        println!("BAG three: strap out of a hand {:.0} mm at {:.2} s, a bag's middle under the ground {:.0} mm at {:.2} s", worst[0].0 * 1e3, worst[0].1, worst[1].0 * 1e3, worst[1].1);
    }
    // a bag is in the picture, in the hand and on the back: the same small picture with and without it
    #[test]
    fn bags_are_drawn() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let (w, h) = (640u32, 360u32);
        let (mut sc, st) = creator::Scene::new_world(init_gpu(), w, h, None).expect("human assets must exist");
        sc.place_world(Vec2::new(18.38, 100.47), 0.0);
        let dv = st.gpu.device.clone();
        let tex = |n: u32, f: wgpu::TextureFormat, u: wgpu::TextureUsages| dv.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: n, dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | u, view_formats: &[] });
        let depth = tex(4, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty()).create_view(&Default::default());
        let hdr = tex(1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::COPY_SRC);
        let view = hdr.create_view(&Default::default());
        let bpr = (w * 8).next_multiple_of(256);
        let rb = dv.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let picture = |sc: &Scene| -> Vec<u8> {
            let eye = sc.world_hips() + Vec3::new(1.2, 0.5, -2.2);
            let fwd = (sc.world_hips() + Vec3::Y * 0.1 - eye).normalize();
            let right = fwd.cross(Vec3::Y).normalize();
            let up = right.cross(fwd);
            let (a, b) = (1.6 * h as f32 / w as f32, 1.6);
            let vp = Mat4::from_cols(Vec4::new(right.x * a, up.x * b, 0.0, fwd.x), Vec4::new(right.y * a, up.y * b, 0.0, fwd.y), Vec4::new(right.z * a, up.z * b, 0.0, fwd.z), Vec4::new(-right.dot(eye) * a, -up.dot(eye) * b, 0.1, -fwd.dot(eye)));
            let mut e = dv.create_command_encoder(&Default::default());
            let prep = st.prep_world(sc, &mut e, vp, eye, fwd, right, up, 55f32.to_radians(), Vec3::new(0.4, 0.7, 0.5).normalize(), 1.0, 1.0);
            {
                let _ = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 }), store: wgpu::StoreOp::Store } })], ..Default::default() });
                let _ = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), ..Default::default() });
            }
            st.draw_world_color_all(sc, &prep, &[], &mut e, &depth, &view, false);
            e.copy_texture_to_buffer(hdr.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            st.gpu.queue.submit(Some(e.finish()));
            rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            wait(&st.gpu);
            let o = rb.slice(..).get_mapped_range().unwrap().to_vec();
            rb.unmap();
            o
        };
        for kind in Kind::ALL {
            for place in [1usize, 2, 0] {
                sc.bag_to(kind, Some(place)).unwrap();
                for _ in 0..80 {
                    let hips = sc.world_hips();
                    sc.set_world_steer(Vec2::ZERO, None, 0, (hips - Vec3::Z * 3.0, Vec3::Z));
                    sc.step_world(1.0 / 60.0);
                }
                let with = picture(&sc);
                let b = sc.bags.on[place].take();
                let without = picture(&sc);
                sc.bags.on[place] = b;
                let n = with.chunks(8).zip(without.chunks(8)).filter(|(a, b)| a != b).count();
                let lit = with.chunks(8).filter(|a| a[..6] != [0, 0x38, 0, 0x38, 0, 0x38]).count();
                println!("DRAWN {:<9}place {place}: {n} points of the picture are bag or its shadow ({lit} in all are her and what she has)", kind.name());
                assert!(n > 100, "the bag is not to be seen");
            }
            sc.bag_to(kind, None).unwrap();
        }
    }
}
