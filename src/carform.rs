// What vehicles look like, made out of numbers with the tools of carmesh.rs. Of each kind three shapes: from close by, with seats, a dashboard and seams;
// from across the street; from far away. None of them is one that a maker built: proportions of their time, faces of their own.
use crate::carmesh::*;
use crate::{carbig, carold};
use crate::cars::Make;
use glam::{Quat, Vec2, Vec3};

pub const LODS: usize = 3;
#[derive(Clone, Copy, Debug, Default)]
pub struct Door {
    pub hinge: Vec3,
    pub open: f32, // radians when it is wide open; 0: there is none
}
#[derive(Clone, Default)]
pub struct Form {
    pub lods: [Soup; LODS],
    pub wheels: [Vec3; 4], // front right, front left, back right, back left: the middle of each
    pub round: [f32; 2],   // how large they are, front and back
    pub doors: [Door; 4],
    pub helm: (Vec3, Vec3), // the middle of the steering wheel, the way its column looks (at the driver)
    pub seats: Vec<Vec3>,   // where hips are; the driver first
    pub heads: Vec<Vec3>,   // where its headlamps are, left
    pub size: Vec3,         // half as wide, as high and as long
    pub horses: Option<Horses>,
}
#[derive(Clone, Copy, Debug)]
pub struct Horses {
    pub x: f32, // two: how far from the middle each goes. One: 0
    pub z: f32, // the middle of their bodies
}
// how much of the sky a place of it sees: nearly nothing under the floor and in the wheel arches, little inside
pub fn shade(f: &Form, p: Vec3, n: Vec3, t: &Tri) -> f32 {
    if t.part >= WHEELS && t.part < DOORS {
        // the tread lies in the arch, the outside looks out of it
        let out = (n.x * p.x.signum()).max(0.0);
        return 0.35 + 0.65 * out;
    }
    let low = smooth(-0.25, 0.75, p.y + n.y * 0.35);
    let under = 0.5 + 0.5 * n.y;
    let open = if clear(t.m.1) { 1.0 } else { (0.25 + 0.75 * low) * (0.55 + 0.45 * under) + 0.45 * low * (1.0 - under) };
    let in_arch = f.wheels.iter().zip([0, 0, 1, 1]).any(|(w, k)| v2(p.y - w.y, p.z - w.z).length() < f.round[k] + 0.09 && p.x.abs() < w.x.abs() + 0.1 && p.x.abs() > w.x.abs() - 0.45 && f.round[k] > 0.0);
    if in_arch && matches!(t.m.1, DARK) { 0.12 } else { open.clamp(0.05, 1.0) }
}

fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
// corners taken off twice: a line without a kink
fn soft(l: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut l = l.to_vec();
    for t in [0.22f32, 0.25] {
        let n = l.len();
        l = (0..n).flat_map(|i| { let (a, b) = (l[i], l[(i + 1) % n]); let m = |t: f32| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t); [m(t), m(1.0 - t)] }).collect();
    }
    l
}
fn flat(l: &[(f32, f32)], r: f32) -> (Vec<Vec2>, f32) {
    (inset(&l.iter().map(|p| v2(p.0, p.1)).collect::<Vec<_>>(), r), r)
}
const BODYM: M = M([1.0; 3], BODY);
const BLACK: M = M([0.012, 0.012, 0.013], PLASTIC);
const GREY: M = M([0.06, 0.061, 0.064], PLASTIC);
const NIGHT: M = M([0.006, 0.006, 0.007], DARK);
const SHINY: M = M([0.78, 0.79, 0.80], CHROME);

// ---- cars that are one body: from about 1950 on. s: metres from the front bumper
pub struct Car {
    pub long: f32,
    pub axles: (f32, f32),
    pub wheel: f32,
    pub tyre: f32,
    pub low: Line,      // s: the lower edge of the body
    pub deck: Line,     // s: bonnet, waist, boot, in the middle
    pub crown: f32,     // how much lower the deck is at its sides
    pub wings: Line,    // s: by how much the wings rise over it (round ones)
    pub plan: Line,     // s: half as wide
    pub side: Line,     // y: how far the side stands out against that
    pub nose: Line,     // y: how far back the front is there
    pub tail: Line,     // y: how far before the end the back is
    pub bow: (f32, f32), // how far the front and the back sweep round at the corners
    pub edge: (f32, f32), // how round the shoulder is, and the corners in front and behind
    pub roof: Line,     // s: with the windscreen and the rear window
    pub house: Line,    // s: half as wide as the cabin is at the waist
    pub lean: f32,      // by how much its sides lean in for every metre up
    pub top: f32,       // how round the edge of the roof is
    pub sweep: (f32, f32), // how far the windscreen and the rear window curve round
    pub arch: f32,      // room round the wheels
    pub flare: f32,
    pub day: Vec<(f32, f32)>, // the outline of the side windows
    pub posts: Vec<(f32, f32, f32)>, // the posts between them: from .. to at the waist, and how far they lean back for every metre up
    pub screen: [f32; 5],  // lower edge, upper edge, half as wide below and above, where it ends (s)
    pub rear: [f32; 5],
    pub doors: Vec<Vec<(f32, f32)>>,
    pub lamp: Vec<(f32, f32)>, // the headlamp. Of today: round the corner (0 is the corner, below 0 in front, above 0 on the side), up. Old ones: from the front
    pub back: Vec<(f32, f32)>, // the tail lamp in the same way
    pub grille: Vec<(f32, f32)>, // seen from the front, right half and left half the same
    pub intake: Vec<(f32, f32)>,
    pub style: Style,
    pub plain: bool,           // bare plastic round the wheels and along the bottom
    pub slide: bool,           // the second door slides, and there is nothing behind the first seats
    pub extra: Extra,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Extra { None, Taxi, Police, Ambulance }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style { Round, Square, Now }

// a car's surface and all that is parted on it
struct Hull<'a> {
    c: &'a Car,
}
impl Hull<'_> {
    fn s(&self, p: Vec3) -> f32 {
        self.c.long * 0.5 - p.z
    }
    fn lower(&self, p: Vec3) -> f32 {
        let c = self.c;
        let (x, s) = (p.x.abs(), self.s(p));
        let w = c.plan.at(s);
        let u = (x / w).min(1.2);
        let steep = |l: &Line, s: f32| { let d = (l.at(s + 0.02) - l.at(s - 0.02)) / 0.04; (1.0 + d * d).sqrt() };
        let wing = c.wings.at(s);
        let top = c.deck.at(s) - c.crown * u * u * u + wing * smooth(0.45, 0.80, u);
        let a = (p.y - top) / steep(&c.deck, s);
        // the flare of the wheel arches
        let round = [c.axles.0, c.axles.1].iter().map(|a| { let d = v2(s - a, p.y - c.wheel).length() - c.wheel - c.arch; if p.y > c.wheel * 0.5 { (-(d - 0.02) * (d - 0.02) / 0.006).exp() } else { 0.0 } }).fold(0.0, f32::max);
        // of today: a sharp line along the side under the handles, and the doors drawn in above the sill
        let mut fold = 0.0;
        if c.style == Style::Now {
            let along = smooth(c.axles.0 + 0.1, c.axles.0 + 0.9, s) * (1.0 - smooth(c.axles.1 + 0.15, c.long - 0.15, s));
            let t = p.y - self.fold(s);
            fold = along * if t < 0.0 { 0.013 * smooth(-0.16, 0.0, t) } else { 0.013 * (1.0 - smooth(0.0, 0.035, t)) };
            let low = (p.y - 0.34 - 0.10 * (s - c.axles.0) / (c.axles.1 - c.axles.0)) / 0.07;
            fold -= 0.014 * smooth(c.axles.0 + 0.45, c.axles.0 + 0.9, s) * (1.0 - smooth(c.axles.1 - 0.75, c.axles.1 - 0.40, s)) * (-low * low).exp();
        }
        let b = x - w - c.side.at(p.y) - c.flare * round - fold;
        let f = c.nose.at(p.y) + c.bow.0 * u.powf(2.4) - s;
        let g = s - c.long + c.tail.at(p.y) + c.bow.1 * u.powf(2.4);
        let body = rmax(rmax(a, b, c.edge.0), rmax(f, g, 0.02), c.edge.1);
        rmax(body, c.low.at(s) - p.y, 0.035)
    }
    fn fold(&self, s: f32) -> f32 {
        let c = self.c;
        c.deck.at(c.long * 0.5) - 0.185 + 0.035 * (s - c.long * 0.5)
    }
    fn house(&self, p: Vec3) -> f32 {
        let c = self.c;
        let (x, s) = (p.x.abs(), self.s(p));
        let u = x / c.house.at(s).max(0.1);
        let waist = c.deck.at(s);
        let mid = (c.screen[4] + c.rear[4]) * 0.5;
        // the glass curves round towards the sides
        let bent = if s < mid { s - c.sweep.0 * u * u } else { s + c.sweep.1 * u * u };
        let d = (c.roof.at(bent + 0.02) - c.roof.at(bent - 0.02)) / 0.04;
        let a = (p.y - c.roof.at(bent) + 0.035 * u * u) / (1.0 + d * d).sqrt();
        let lean = c.lean * (p.y - waist).max(-0.05);
        let b = (x - c.house.at(s) + lean + 0.05 * (p.y - waist).max(0.0) * (p.y - waist).max(0.0)) / (1.0 + c.lean * c.lean).sqrt();
        let g = s - c.long + c.tail.at(p.y) + 0.03 + c.bow.1 * u.powf(2.4);
        rmax(rmax(a, b, c.top), rmax(waist - 0.25 - p.y, g, 0.03).max(c.roof.lo - s), 0.05)
    }
    fn at(&self, p: Vec3) -> f32 {
        smin(self.lower(p), self.house(p), if self.c.style == Style::Now { 0.035 } else { 0.05 })
    }
    // where the side is there
    fn wide(&self, s: f32, y: f32) -> f32 {
        let z = self.c.long * 0.5 - s;
        reach(&|t| self.at(Vec3::new(1.4 - t, y, z)), 1.4).map_or(0.0, |t| 1.4 - t)
    }
    fn ahead(&self, x: f32, y: f32, front: bool) -> f32 {
        let l = self.c.long * 0.5 + 0.3;
        let k = if front { 1.0 } else { -1.0 };
        reach(&|t| self.at(Vec3::new(x, y, k * (l - t))), l).map_or(0.0, |t| k * (l - t))
    }
    fn above(&self, x: f32, s: f32) -> f32 {
        reach(&|t| self.at(Vec3::new(x, 3.0 - t, self.c.long * 0.5 - s)), 3.0).map_or(0.0, |t| 3.0 - t)
    }
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
// how far along a line of sight a surface is
fn reach(f: &dyn Fn(f32) -> f32, far: f32) -> Option<f32> {
    let n = 90;
    let mut a = 0.0;
    for k in 1..=n {
        let b = far * k as f32 / n as f32;
        if f(b) < 0.0 {
            let (mut lo, mut hi) = (a, b);
            for _ in 0..16 {
                let m = (lo + hi) * 0.5;
                if f(m) < 0.0 { hi = m } else { lo = m }
            }
            return Some(hi);
        }
        a = b;
    }
    None
}
// the kinds of surface a body is parted into: numbers of its own, turned into material and part at the end
const K_BODY: u16 = 0;
const K_GAP: u16 = 1;
const K_UNDER: u16 = 2;
const K_PANE: u16 = 3;
const K_POST: u16 = 4;
const K_SEAL: u16 = 5;
const K_SCREEN: u16 = 6;
const K_FRIT: u16 = 7;
const K_REAR: u16 = 8;
const K_LAMP: u16 = 9;
const K_LAMPRIM: u16 = 10;
const K_TAIL: u16 = 11;
const K_TURN: u16 = 12;
const K_WHITE: u16 = 13;
const K_GRILLE: u16 = 14;
const K_INTAKE: u16 = 15;
const K_LOW: u16 = 16; // bare plastic along the bottom
const K_BAND: u16 = 17;
fn kind(k: u16, door: Option<usize>) -> u16 {
    k | door.map_or(0, |d| (d as u16 + 1) << 8)
}

pub fn car(c: &Car) -> Form {
    let h = Hull { c };
    let l2 = c.long * 0.5;
    let half = c.plan.at(c.long * 0.45);
    let mut o = Form { round: [c.wheel; 2], ..Default::default() };
    let track = c.plan.at(c.axles.0).min(c.plan.at(c.axles.1)) + c.side.at(c.wheel) - 0.02 - c.tyre * 0.5;
    for (k, w) in o.wheels.iter_mut().enumerate() {
        *w = Vec3::new(if k % 2 == 0 { -track } else { track }, c.wheel, l2 - if k < 2 { c.axles.0 } else { c.axles.1 });
    }
    let seat_y = c.low.at(c.long * 0.5) + 0.30;
    let front_seat = c.screen[4] + if c.style == Style::Now { 0.42 } else { 0.30 };
    let behind = front_seat + if c.style == Style::Now { 0.79 } else { 0.76 };
    let doors: Vec<(Vec<Vec2>, f32)> = c.doors.iter().map(|d| flat(d, 0.05)).collect();
    for (k, d) in c.doors.iter().enumerate().take(2) {
        let s = d.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        for side in 0..2 {
            let x = h.wide(s + 0.02, 0.6) - 0.03;
            o.doors[k * 2 + side] = Door { hinge: Vec3::new(if side == 0 { -x } else { x }, 0.6, l2 - s - 0.01), open: if k == 1 && c.slide { 0.0 } else { 1.15 } };
        }
    }
    let now = c.style == Style::Now;
    let day = flat(&soft(&c.day), if c.style == Style::Now { 0.045 } else { 0.03 });
    let lamp = flat(&if now { soft(&c.lamp) } else { c.lamp.clone() }, if c.style == Style::Now { 0.022 } else { 0.012 });
    let back = flat(&if now { soft(&c.back) } else { c.back.clone() }, 0.015);
    let grille = flat(&c.grille, 0.02);
    let intake = flat(&c.intake, 0.03);
    // the outlines, each below 0 inside. They are seen from the side, from the front or across a corner
    let g_arch = |p: Vec3| { let s = h.s(p); if p.x.abs() < 0.45 { return 1.0; } [c.axles.0, c.axles.1].iter().map(|a| v2(s - a, (p.y - c.wheel).max(-9.0)).length() - c.wheel - c.arch).fold(f32::MAX, f32::min) };
    let g_day = |p: Vec3| {
        let (x, s) = (p.x.abs(), h.s(p));
        if x < 0.35 { return 1.0; }
        // (a post is left between them and the panes in front and behind)
        let r = if s < (c.screen[4] + c.rear[4]) * 0.5 { &c.screen } else { &c.rear };
        let w = r[2] + (r[3] - r[2]) * ((p.y - r[0]) / (r[1] - r[0])).clamp(0.0, 1.0);
        let d = poly(v2(s, p.y), &day.0, day.1);
        if now { rmax(d, w + 0.062 - x, 0.03) } else { d }
    };
    let g_post = |p: Vec3| { let (s, up) = (h.s(p), p.y - 0.95); c.posts.iter().map(|w| { let s = s - w.2 * up; (w.0 - s).max(s - w.1) }).fold(f32::MAX, f32::min) };
    let pane = |p: Vec3, r: &[f32; 5], front: bool| {
        let (x, s) = (p.x.abs(), h.s(p));
        if (s < r[4]) != front { return 1.0; }
        // (the lower edge follows the bonnet, which falls towards its sides)
        let u = x / r[2];
        let y = p.y + if front { 0.030 * u * u } else { 0.015 * u * u };
        let w = r[2] + (r[3] - r[2]) * ((p.y - r[0]) / (r[1] - r[0])).clamp(-0.2, 1.2);
        rmax(x - w, rmax(r[0] - y, y - r[1], 0.05), 0.06)
    };
    let g_screen = |p: Vec3| pane(p, &c.screen, true);
    let g_rear = |p: Vec3| pane(p, &c.rear, false);
    // round the corner of a car of today, or straight from the front
    let (wf, wb) = (c.plan.at(0.5), c.plan.at(c.long - 0.4));
    let g_lamp = |p: Vec3| { let s = h.s(p); if s > 1.0 { 1.0 } else { poly(v2(if now { p.x.abs() - wf + s } else { p.x.abs() }, p.y), &lamp.0, lamp.1).max(if now { -1.0 } else { s - 0.45 }) } };
    let g_back = |p: Vec3| { let s = c.long - h.s(p); if s > 0.9 { 1.0 } else { poly(v2(if now { p.x.abs() - wb + s } else { p.x.abs() }, p.y), &back.0, back.1).max(if now { -1.0 } else { s - 0.40 }) } };
    let g_grille = |p: Vec3| if h.s(p) > 0.5 || c.grille.is_empty() { 1.0 } else { poly(v2(p.x.abs(), p.y), &grille.0, grille.1) };
    // (and at the corners the air for the brakes)
    let (iy, ix) = (c.intake.iter().map(|p| p.1).fold(0.0, f32::max), c.intake.iter().map(|p| p.0).fold(0.0, f32::max));
    let pocket = flat(&[(ix + 0.075, iy + 0.005), (half - 0.115, iy - 0.015), (half - 0.095, iy + 0.120), (half - 0.150, iy + 0.135), (ix + 0.05, iy + 0.055)], 0.018);
    let g_intake = |p: Vec3| if h.s(p) > 0.5 || c.intake.is_empty() { 1.0 } else { let q = v2(p.x.abs(), p.y); let d = poly(q, &intake.0, intake.1); if now { d.min(poly(q, &pocket.0, pocket.1)) } else { d } };
    let g_door = |k: usize, p: Vec3| if p.x.abs() < 0.4 { 1.0 } else { poly(v2(h.s(p), p.y), &doors[k].0, doors[k].1) };
    // bonnet and boot: a line that runs up over the wing and across before the windscreen
    // (where the rear pane ends below)
    let lid_from = { let mut s = c.rear[4]; while s < c.long && c.roof.at(s) > c.rear[0] - 0.02 { s += 0.01 } s + 0.03 };
    let bonnet_end = c.screen[4] - (c.screen[1] - c.screen[0]) * 1.75 - 0.02;
    let g_bonnet = |p: Vec3| { let s = h.s(p); if p.y < c.deck.at(s) - 0.20 { return 1.0; } let edge = c.plan.at(s) - 0.125 - 0.04 * (1.0 - s / 1.2).max(0.0); rmax(p.x.abs() - edge, (0.13 + 0.10 * (p.x / half) * (p.x / half) - s).max(s - bonnet_end - 0.10 * (p.x / half) * (p.x / half)), 0.08) };
    let lamp_low = c.lamp.iter().map(|p| p.1).fold(f32::MAX, f32::min) + 0.03;
    let g_under = |p: Vec3| p.y - c.low.at(h.s(p)) - 0.028;
    // of today: the lid of the boot, and the lines where the bumpers end
    let (tail_low, tail_in) = (c.back.iter().map(|p| p.1).fold(f32::MAX, f32::min), wb + c.back.iter().map(|p| p.0).fold(f32::MAX, f32::min));
    let lamp_side = c.lamp.iter().fold((0.0, 0.0), |a: (f32, f32), p| if p.0 > a.0 { *p } else { a });
    let hatch = c.rear[4] > c.long - 1.2;
    let g_lid = |p: Vec3| {
        let (x, s) = (p.x.abs(), h.s(p));
        if !now || s < c.rear[4] { return 1.0; }
        if c.slide {
            // two doors
            if s < c.long - 0.22 { return 1.0; }
            return rmax(x - half + 0.13, (c.low.at(c.long - 0.1) + 0.13 - p.y).max(p.y - c.roof.at(c.long - 0.2) + 0.15), 0.05).max(-x);
        }
        let u = x / half;
        let side = tail_in + 0.10;
        if hatch {
            // the pane goes up with it
            let r = &c.rear;
            let w = r[2] + 0.07 + (r[3] - r[2]) * ((p.y - r[0]) / (r[1] - r[0])).clamp(0.0, 1.1);
            return rmax(x - side - (w - side) * smooth(tail_low + 0.05, r[0], p.y), (tail_low - 0.19 - p.y).max(p.y - r[1] - 0.035), 0.05);
        }
        if s < c.rear[4] + 0.2 { 1.0 } else { rmax((x - side).max(tail_low - 0.19 - p.y), lid_from + 0.05 * u * u - s, 0.05) }
    };
    let g_seam = |p: Vec3| {
        let s = h.s(p);
        if !now || p.x.abs() < half * 0.8 { 1.0 }
        else if s < c.axles.0 && s > lamp_side.0 - 0.02 { p.y - lamp_side.1 + 0.02 + (s - lamp_side.0).max(0.0) * 0.12 }
        else if s > c.axles.1 { p.y - tail_low - 0.012 }
        else { 1.0 }
    };
    let valance = c.low.at(c.long - 0.05) + 0.105;
    let g_low = |p: Vec3| if c.plain { (p.y - c.low.at(h.s(p)) - 0.13).min(g_arch(p) - 0.052) } else if h.s(p) < c.long - 0.5 { 1.0 } else { rmax(p.x.abs() - half * 0.68 + (p.y - valance) * 0.8, p.y - valance, 0.03) };
    let band = match c.extra { Extra::Ambulance => (1.02, 0.09), Extra::Police => (0.70, 0.085), _ => (0.72, 0.035) };
    let g_band = |p: Vec3| if p.x.abs() < 0.5 || h.s(p) < 0.7 || h.s(p) > c.long - 0.45 { 1.0 } else { (p.y - band.0 - 0.02 * (h.s(p) - c.long * 0.5)).abs() - band.1 };
    let steps = [0.045, 0.075, 0.13];
    for lod in 0..LODS {
        let fine = lod == 0;
        let f = |p: Vec3| h.at(p);
        let top = c.roof.at(c.long * 0.55) + 0.1;
        let mut net = skin(&f, Vec3::new(-1.15, 0.02, -l2 - 0.1), Vec3::new(1.15, top, l2 + 0.1), steps[lod]);
        let near = [0.022, 0.05, 0.1][lod];
        net.cut(&g_arch, near);
        net.cut(&g_day, near);
        net.cut(&g_screen, near);
        net.cut(&g_rear, near);
        net.cut(&g_lamp, near);
        net.cut(&g_back, near);
        net.cut(&g_under, near * 2.0);
        const SEAL: f32 = 0.011;
        const GAP: f32 = 0.0021;
        if lod < 2 {
            net.cut(&g_post, near);
            net.cut(&g_grille, near);
            if c.plain || now { net.cut(&g_low, near) }
            if c.extra != Extra::None { net.cut(&g_band, near) }
            net.cut(&g_intake, near);
        }
        if fine {
            net.cut(&|p| g_day(p) - SEAL, near);
            net.cut(&|p| g_screen(p) + 0.035, near);
            net.cut(&|p| g_rear(p) + 0.03, near);
            net.cut(&|p| g_lamp(p) + 0.007, near);
            for k in 0..doors.len() {
                net.cut(&|p| g_door(k, p) - GAP, near);
                net.cut(&|p| g_door(k, p) + GAP, near);
            }
            if now { net.cut(&|p| if p.x.abs() < 0.5 || h.s(p) < c.axles.0 || h.s(p) > c.long - 0.2 { 1.0 } else { p.y - h.fold(h.s(p)) }, 0.05) }
            net.cut(&|p| g_bonnet(p) - GAP, near);
            net.cut(&|p| g_bonnet(p) + GAP, near);
            if now {
                for d in [-GAP, GAP] {
                    net.cut(&|p| g_lid(p) + d, near);
                    net.cut(&|p| g_seam(p) + d, near);
                }
            }
        }
        let what = |p: Vec3, n: Vec3| -> Option<u16> {
            if g_arch(p) < 0.0 && n.x.abs() > 0.2 {
                return None;
            }
            if g_under(p) < 0.0 {
                return Some(K_UNDER);
            }
            let right = p.x < 0.0;
            let door = (0..doors.len().min(2)).find(|k| fine && g_door(*k, p) < 0.0).map(|k| k * 2 + if right { 0 } else { 1 });
            if g_lamp(p) < 0.0 {
                return Some(if fine && g_lamp(p) > -0.007 { K_LAMPRIM } else { K_LAMP });
            }
            if g_back(p) < 0.0 {
                return Some(K_TAIL);
            }
            if g_day(p) < 0.0 {
                return Some(kind(if lod < 2 && g_post(p) < 0.0 { K_POST } else { K_PANE }, door));
            }
            if g_screen(p) < 0.0 {
                return Some(if fine && g_screen(p) > -0.035 { K_FRIT } else { K_SCREEN });
            }
            if g_rear(p) < 0.0 {
                return Some(if fine && g_rear(p) > -0.03 { K_FRIT } else { K_REAR });
            }
            if lod < 2 && g_grille(p) < 0.0 {
                return Some(K_GRILLE);
            }
            if lod < 2 && g_intake(p) < 0.0 {
                return Some(K_INTAKE);
            }
            if fine && g_day(p) < SEAL {
                return Some(kind(K_SEAL, door));
            }
            if fine && ((0..doors.len()).any(|k| g_door(k, p).abs() < GAP) || g_bonnet(p).abs() < GAP && p.y > lamp_low || g_lid(p).abs() < GAP || g_seam(p).abs() < GAP) {
                return Some(K_GAP);
            }
            if (c.plain || now) && lod < 2 && g_low(p) < 0.0 {
                return Some(kind(K_LOW, door));
            }
            if c.extra != Extra::None && lod < 2 && g_band(p) < 0.0 {
                return Some(kind(K_BAND, door));
            }
            Some(kind(K_BODY, door))
        };
        let mut shell = Shell::new(net, what);
        shell.thin([15000, 3000, 420][lod], [0.0016, 0.006, 0.03][lod]);
        let q = &mut o.lods[lod];
        let glass = if lod < 2 { M([0.020, 0.024, 0.024], GLASS) } else { M([0.014, 0.016, 0.018], GLASS) };
        shell.put(q, |k| {
            if fine && matches!(k & 255, K_GRILLE | K_INTAKE) { return None; } // (details() sets them back)
            let part = if k >> 8 > 0 { DOORS + (k >> 8) as u8 - 1 } else { STILL };
            Some((match k & 255 {
                K_BODY => BODYM,
                K_GAP => NIGHT,
                K_UNDER => M([0.02, 0.02, 0.021], DARK),
                K_PANE | K_SCREEN | K_REAR => glass,
                K_POST => M([0.010, 0.010, 0.011], PLASTIC),
                K_SEAL => if c.style == Style::Now { M([0.012, 0.012, 0.012], RUBBER) } else { SHINY },
                K_FRIT => M([0.006, 0.006, 0.007], PLASTIC),
                K_LAMP => if fine { M([0.9, 0.92, 0.94], LENS) } else { M([0.55, 0.57, 0.60], HEAD) },
                K_LAMPRIM => BLACK,
                K_TAIL => M([0.34, 0.012, 0.010], TAIL),
                K_TURN => M([0.60, 0.22, 0.02], TURN),
                K_WHITE => M([0.6, 0.6, 0.6], BACK),
                K_LOW => GREY,
                K_BAND => M(match c.extra { Extra::Police => [0.015, 0.045, 0.22], Extra::Ambulance => [0.42, 0.035, 0.012], _ => [0.012, 0.012, 0.013] }, PAINT),
                K_GRILLE | K_INTAKE => M([0.012, 0.012, 0.013], MESH),
                _ => BLACK,
            }, part))
        });
        // the lips of the arches and what is behind them
        for (a, b) in arch_rim(&shell, &g_arch) {
            let inward = |p: Vec3| p - Vec3::X * (p.x.signum() * if fine { 0.03 } else { 0.05 });
            let quad = [a, b, inward(b), inward(a)];
            q.quad(quad, if fine { BODYM } else { NIGHT });
        }
        for w in &o.wheels {
            housing(q, *w, c.wheel + c.arch + 0.006, w.x.abs() + c.tyre * 0.5 - 0.02, 0.36, [18, 9, 4][lod]);
        }
        if lod < 2 {
            details(q, &h, &shell, lod);
        }
        if fine {
            inside(q, &h, &shell, doors.len().min(2), seat_y, front_seat);
        }
        on_roof(q, &h, lod);
        if c.style != Style::Now {
            bumpers(q, &h, lod);
        }
        for (k, w) in o.wheels.iter().enumerate() {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            q.add(&wheel(c.style, c.wheel, c.tyre, lod, side).part(WHEELS + k as u8), Quat::IDENTITY, *w);
        }
    }
    let x = half * 0.42;
    o.helm = (Vec3::new(x, seat_y + 0.40, l2 - front_seat + 0.42), Vec3::new(0.0, 0.42, -1.0).normalize());
    o.seats = vec![Vec3::new(x, seat_y + 0.02, l2 - front_seat - 0.05), Vec3::new(-x, seat_y + 0.02, l2 - front_seat - 0.05), Vec3::new(-x, seat_y + 0.05, l2 - behind), Vec3::new(x, seat_y + 0.05, l2 - behind)];
    let y = c.lamp.iter().map(|p| p.1).sum::<f32>() / c.lamp.len() as f32;
    o.heads = vec![Vec3::new(half * 0.74, y, l2 - 0.15)];
    o.size = Vec3::new(half, top_of(&o.lods[1]), l2);
    o
}
fn top_of(s: &Soup) -> f32 {
    s.0.iter().flat_map(|t| t.p).map(|p| p.y).fold(0.0, f32::max)
}
// the edges of the body where the wheel arches are cut out
fn arch_rim(s: &Shell, g: &dyn Fn(Vec3) -> f32) -> Vec<(Vec3, Vec3)> {
    let v = &s.net.v;
    s.rim(|_| true).into_iter().map(|[a, b]| (v[a as usize], v[b as usize])).filter(|(a, b)| g(*a).abs() < 0.02 && g(*b).abs() < 0.02).map(|(a, b)| (b, a)).collect()
}
// the dark hollow a wheel stands in
fn housing(o: &mut Soup, w: Vec3, r: f32, out: f32, deep: f32, n: usize) {
    let s = w.x.signum();
    let at = |k: usize, x: f32| { let t = (k as f32 / n as f32) * 1.16 * std::f32::consts::PI - 0.08 * std::f32::consts::PI; Vec3::new(x * s, w.y + r * t.sin(), w.z + r * t.cos()) };
    for k in 0..n {
        let q = [at(k, out), at(k + 1, out), at(k + 1, out - deep), at(k, out - deep)];
        o.quad(if s > 0.0 { q } else { [q[3], q[2], q[1], q[0]] }, NIGHT);
        let c = Vec3::new((out - deep) * s, w.y, w.z);
        let t = [c, at(k, out - deep), at(k + 1, out - deep)];
        o.tri(if s > 0.0 { [t[0], t[2], t[1]] } else { t }, NIGHT);
    }
}
// what is put on: lamps, plates, mirrors, handles, wipers, bumpers and trim
fn details(o: &mut Soup, h: &Hull, shell: &Shell, lod: usize) {
    let c = h.c;
    let fine = lod == 0;
    let l2 = c.long * 0.5;
    let now = c.style == Style::Now;
    let mut one = Soup::default(); // the left side; the right one is its picture in a mirror
    if fine {
        // the lamp: a dark tub behind the lens, two bowls in it
        let v = &shell.net.v;
        let lens = |k: u16| k & 255 == K_LAMP;
        let deep = |p: Vec3| p + Vec3::new(-0.02 * p.x.signum(), 0.0, -0.075);
        for (t, _) in shell.net.t.iter().zip(&shell.kind).filter(|t| lens(*t.1)) {
            let q = t.map(|c| deep(v[c as usize]));
            o.tri(q, M([0.10, 0.10, 0.11], STEEL));
        }
        for [a, b] in shell.rim(lens) {
            let (a, b) = (v[a as usize], v[b as usize]);
            o.quad([a, b, deep(b), deep(a)], M([0.05, 0.05, 0.055], STEEL));
        }
    }
    if fine {
        // the openings for the air lie back, and bars go across the upper one
        let v = &shell.net.v;
        let deep = |p: Vec3| p - Vec3::Z * 0.045;
        let hole = |k: u16| matches!(k & 255, K_GRILLE | K_INTAKE);
        for (t, _) in shell.net.t.iter().zip(&shell.kind).filter(|t| hole(*t.1)) {
            o.tri(t.map(|c| deep(v[c as usize])), M([0.012, 0.012, 0.013], MESH));
        }
        for [a, b] in shell.rim(hole) {
            let (a, b) = (v[a as usize], v[b as usize]);
            o.quad([a, b, deep(b), deep(a)], BLACK);
        }
        if c.style == Style::Now && !c.grille.is_empty() {
            let (l, e) = flat(&c.grille, 0.02);
            let (lo, hi) = c.grille.iter().fold((f32::MAX, 0.0f32), |a, p| (a.0.min(p.1), a.1.max(p.1)));
            let n = ((hi - lo) / 0.036).round().max(2.0) as i32;
            for k in 1..n {
                let y = lo + (hi - lo) * k as f32 / n as f32;
                let mut w = 0.0;
                while poly(v2(w + 0.01, y), &l, e) < 0.0 { w += 0.01 }
                let bar: Vec<Vec3> = (0..=12).map(|i| { let x = w * (i as f32 / 6.0 - 1.0); Vec3::new(x, y, h.ahead(x, y, true) - 0.012) }).collect();
                o.drawn(&bar, &ring(0.0055, 0.011, 6), false, M([0.05, 0.05, 0.052], PLASTIC));
            }
        }
    }
    if fine && c.style == Style::Round && !c.grille.is_empty() {
        // a bright rim round the opening and bars from top to bottom
        let on = |x: f32, y: f32, by: f32| Vec3::new(x, y, h.ahead(x, y, true) + by);
        o.drawn(&c.grille.iter().map(|p| on(p.0, p.1, 0.004)).collect::<Vec<_>>(), &ring(0.011, 0.012, 7), true, SHINY);
        let (l, e) = flat(&c.grille, 0.0);
        let mid = c.grille.iter().map(|p| p.1).sum::<f32>() / c.grille.len() as f32;
        for k in -8..=8 {
            let x = k as f32 * 0.039;
            let end = |s: f32| { let mut y = mid; while poly(v2(x, y + s * 0.004), &l, e) < 0.0 { y += s * 0.004 } y };
            let (lo, hi) = (end(-1.0), end(1.0));
            let bar: Vec<Vec3> = (0..=5).map(|i| { let t = i as f32 / 5.0; on(x, lo + (hi - lo) * t, -0.016 + 0.014 * (t * (1.0 - t) * 4.0)) }).collect();
            o.drawn(&bar, &ring(0.0065, 0.010, 5), false, SHINY);
        }
    }
    let lamp: Vec<Vec3> = shell.net.t.iter().zip(&shell.kind).filter(|t| t.1 & 255 == K_LAMP).map(|t| shell.net.mid(t.0)).filter(|p| p.x > 0.0).collect();
    if fine && !lamp.is_empty() {
        let (lo, hi) = lamp.iter().fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(*p), a.1.max(*p)));
        let y = (lo.y + hi.y) * 0.5;
        let tall = (hi.y - lo.y) * 0.5;
        for (u, r) in [(0.30, 1.0f32), (0.62, 0.86)] {
            let x = lo.x + (hi.x - lo.x) * u;
            let r = (tall * 0.62 * r).min(0.062);
            // (no edge of it comes through the lens)
            let z = [(-1.2, 0.0), (1.2, 0.0), (0.0, 1.2), (0.0, -1.2), (0.85, 0.85), (0.0, 0.0)].map(|d| h.ahead(x + d.0 * r, y + d.1 * r, true)).into_iter().fold(f32::MAX, f32::min) - 0.058;
            let p = Vec3::new(x, y, z);
            one.turned(p, p + Vec3::Z * 0.05, &[(0.0, r * 0.35), (0.25, r * 0.72), (1.0, r), (1.0, r * 1.14), (0.0, r * 1.14)], 20, SHINY);
            one.turned(p + Vec3::Z * 0.012, p + Vec3::Z * 0.030, &[(0.0, r * 0.62), (0.4, r * 0.50), (0.8, r * 0.28), (1.0, 0.0)], 14, M([0.85, 0.88, 0.92], HEAD));
        }
    }
    // plates: made up, of no country
    let (py, by) = if c.style == Style::Now { (0.40, 0.60) } else { (0.36, 0.46) };
    let plate = |o: &mut Soup, y: f32, front: bool| {
        let z = h.ahead(0.0, y, front);
        let k = if front { 1.0 } else { -1.0 };
        let q = [v2(-0.26, y - 0.055), v2(0.26, y - 0.055), v2(0.26, y + 0.055), v2(-0.26, y + 0.055)].map(|p| Vec3::new(p.x * k, p.y, z + k * 0.0085));
        let (lo, hi) = (Vec3::new(-0.265, y - 0.06, z - 0.015), Vec3::new(0.265, y + 0.06, z + 0.015));
        o.slab(lo + Vec3::Z * k * -0.008, hi + Vec3::Z * k * -0.008, 0.003, BLACK);
        o.quad(q, M([0.66, 0.66, 0.62], PLATE));
    };
    plate(o, py, true);
    plate(o, by, false);
    // mirrors: a shell on a short foot
    let (ms, my) = (c.day[0].0 + 0.20, c.day[0].1 + 0.055);
    let round = c.style == Style::Round;
    let at = Vec3::new(h.wide(ms, my - 0.04) + if round { 0.085 } else { 0.10 }, my + 0.045, l2 - ms + 0.03);
    let shape = |p: Vec3| if round {
        // a small round one, flat behind
        let q = p - at;
        rmax(ellipse(q, Vec3::new(0.060, 0.060, 0.050)), -0.012 - q.z, 0.006)
    } else { let q = p - at; let back = -0.045 - q.z; rmax(rmax(ellipse(q, Vec3::new(0.125, 0.088, 0.105)), (q.x.abs() - 0.112).max(q.y.abs() - 0.066 - 0.012 * q.x / 0.112), 0.04), back, 0.012) };
    let mut mirror = Soup::default();
    let net = skin(&|p| shape(p + Vec3::new(at.x, 0.0, 0.0)), Vec3::new(-0.15, at.y - 0.12, at.z - 0.12), Vec3::new(0.15, at.y + 0.12, at.z + 0.12), if fine { 0.022 } else { 0.05 });
    let mut m = Shell::new(net, |_, n| Some(if n.z < -0.9 { 1 } else { 0 }));
    m.thin(if fine { 260 } else { 60 }, 0.01);
    m.put(&mut mirror, |k| Some((if k == 1 { M([0.6, 0.62, 0.64], CHROME) } else if c.style == Style::Now { BODYM } else { SHINY }, DOORS + 1)));
    let mut f = Soup::default();
    f.add(&mirror, Quat::IDENTITY, Vec3::new(at.x, 0.0, 0.0));
    if round {
        f.pipe(&[Vec3::new(at.x - 0.105, my - 0.055, at.z + 0.02), Vec3::new(at.x - 0.05, my - 0.02, at.z + 0.03), Vec3::new(at.x, my + 0.03, at.z + 0.025)], 0.0075, if fine { 7 } else { 3 }, SHINY);
    } else {
        f.drawn(&[Vec3::new(at.x - 0.13, my - 0.035, at.z + 0.01), Vec3::new(at.x - 0.03, my + 0.0, at.z)], &ring(0.028, 0.016, if fine { 8 } else { 4 }), false, BLACK);
    }
    // (in those years on the driver's side alone)
    let f = f.part(DOORS + 1);
    if round { o.0.extend(f.0) } else { one.0.extend(f.0) }
    // handles
    for (k, d) in c.doors.iter().enumerate().take(2) {
        let end = d.iter().map(|p| p.0).fold(0.0, f32::max);
        let y = c.day[0].1 - 0.105 + 0.02 * k as f32;
        let (s0, s1) = (end - 0.27, end - 0.07);
        let mut one_handle = Soup::default();
        let line: Vec<Vec3> = (0..=6).map(|i| { let t = i as f32 / 6.0; let s = s0 + (s1 - s0) * t; Vec3::new(h.wide(s, y) + 0.022 * (std::f32::consts::PI * t).sin().powf(0.4) - 0.004, y, l2 - s) }).collect();
        if fine {
            one_handle.drawn(&line, &ring(0.010, 0.013, 8), false, if c.style == Style::Now { BODYM } else { SHINY });
        }
        one.0.extend(one_handle.part(DOORS + 1 + 2 * k as u8).0);
    }
    if fine {
        // wipers lie on the lower edge of the windscreen
        for (x0, x1) in [(0.05f32, 0.62f32), (-0.62, -0.02)] {
            let y0 = c.screen[0] + 0.03;
            let on = |x: f32, y: f32| { let z = h.ahead(x, y, true); Vec3::new(x, y, z + 0.008) };
            let l: Vec<Vec3> = (0..=8).map(|i| { let t = i as f32 / 8.0; on(x0 + (x1 - x0) * t, y0 + 0.05 * (1.0 - t)) + Vec3::new(0.0, 0.006, 0.008) }).collect();
            o.drawn(&l, &ring(0.007, 0.010, 5), false, BLACK);
        }
        // the line under the lower door edge, and the exhaust
        let e = Vec3::new(-0.45, c.low.at(c.long - 0.1) - 0.005, -l2 + if now { 0.16 } else { 0.09 });
        o.turned(e + Vec3::Z * 0.2, e - Vec3::Z * 0.03, &[(0.0, 0.0), (0.0, 0.028), (1.0, 0.028), (1.0, 0.022), (0.4, 0.022), (0.4, 0.0)], 10, M([0.25, 0.25, 0.26], STEEL));
    }
    o.both(&one);
}
fn on_roof(o: &mut Soup, h: &Hull, lod: usize) {
    let c = h.c;
    let z = c.long * 0.5 - c.screen[4] - 0.10;
    let y = h.above(0.0, c.screen[4] + 0.10);
    match c.extra {
        Extra::Taxi => {
            o.slab(Vec3::new(-0.20, y - 0.015, z - 0.055), Vec3::new(0.20, y + 0.02, z + 0.055), 0.006, BLACK);
            o.slab(Vec3::new(-0.185, y + 0.02, z - 0.045), Vec3::new(0.185, y + 0.125, z + 0.045), if lod == 0 { 0.02 } else { 0.0 }, M([0.75, 0.52, 0.06], SIGN));
        }
        Extra::Police | Extra::Ambulance => {
            let w = c.house.at(c.screen[4]) - 0.18;
            o.slab(Vec3::new(-w * 0.3, y - 0.02, z - 0.10), Vec3::new(w * 0.3, y + 0.075, z + 0.10), 0.012, M([0.5, 0.5, 0.5], PLASTIC));
            for s in [-1.0f32, 1.0] {
                let (a, b) = (s * w * 0.3, s * w);
                o.slab(Vec3::new(a.min(b), y - 0.005, z - 0.11), Vec3::new(a.max(b), y + 0.095, z + 0.11), if lod == 0 { 0.03 } else { 0.0 }, M([0.02, 0.07, 0.40], BLUE));
            }
        }
        Extra::None => {}
    }
}
// bumpers of the time before they were a part of the body
fn bumpers(o: &mut Soup, h: &Hull, lod: usize) {
    let c = h.c;
    let round = c.style == Style::Round;
    let y = if round { 0.42 } else { 0.46 };
    let m = if round { SHINY } else { M([0.03, 0.03, 0.031], PLASTIC) };
    for front in [true, false] {
        let k = if front { 1.0 } else { -1.0 };
        let w = c.plan.at(if front { 0.30 } else { c.long - 0.30 }) + 0.035;
        // it follows the body and goes round its corners
        let (r, turns) = (if round { 0.17 } else { 0.09 }, [6, 3, 1][lod]);
        let mut half: Vec<(f32, f32)> = (0..[5, 3, 1][lod]).map(|i| { let x = (w - r) * i as f32 / [5, 3, 1][lod] as f32; (x, 0.05 * (x / w).powi(2)) }).collect();
        half.extend((0..=turns).map(|i| { let a = i as f32 / turns as f32 * 1.45; (w - r + r * a.sin(), 0.05 * ((w - r) / w).powi(2) + r * (1.0 - a.cos())) }));
        half.push((w + 0.005, 0.05 + r + 0.13));
        let at = |s: f32, p: &(f32, f32)| Vec3::new(s * p.0, y, k * (c.long * 0.5 + 0.045 - p.1));
        let l: Vec<Vec3> = half.iter().skip(1).rev().map(|p| at(-1.0, p)).chain(half.iter().map(|p| at(1.0, p))).collect();
        let (a, b) = if round { (0.022, 0.062) } else { (0.028, 0.055) };
        let out: Vec<Vec2> = if round { ring(a, b, [10, 6, 4][lod]) } else { vec![v2(a, -b), v2(a, b), v2(-a, b), v2(-a, -b)] };
        o.drawn(&l, &out, false, m);
        if !round && lod < 2 {
            o.drawn(&l.iter().map(|p| *p + Vec3::Z * k * 0.024 + Vec3::Y * 0.03).collect::<Vec<_>>(), &[v2(0.007, -0.006), v2(0.007, 0.006), v2(-0.007, 0.006), v2(-0.007, -0.006)], false, SHINY);
        }
        if round && lod < 2 {
            for x in [-0.36f32, 0.36] {
                let z = k * (c.long * 0.5 + 0.055);
                o.turned(Vec3::new(x, y - 0.10, z), Vec3::new(x, y + 0.12, z), &[(0.0, 0.0), (0.05, 0.026), (0.5, 0.034), (0.95, 0.026), (1.0, 0.0)], [10, 5, 4][lod], SHINY);
            }
        }
    }
}
fn ellipse(p: Vec3, r: Vec3) -> f32 {
    let (k, m) = ((p / r).length(), (p / (r * r)).length());
    k * (k - 1.0) / m.max(1e-4)
}
// what one sees through the windows
fn inside(o: &mut Soup, h: &Hull, shell: &Shell, doors: usize, seat: f32, front: f32) {
    let c = h.c;
    let l2 = c.long * 0.5;
    let v = &shell.net.v;
    let n = &shell.net.n;
    let (cloth, trim) = (M([0.035, 0.035, 0.038], HIDE), M([0.028, 0.028, 0.030], PLASTIC));
    let sky = M([0.20, 0.195, 0.185], HIDE);
    let load = M([0.14, 0.14, 0.145], PLASTIC);
    let floor = c.low.at(front) + 0.05;
    // the lining: the shell once more, a little farther in, looking inwards
    for (t, k) in shell.net.t.iter().zip(&shell.kind) {
        let (what, door) = (k & 255, k >> 8);
        if !matches!(what, K_BODY | K_POST | K_SEAL | K_FRIT | K_BAND | K_LOW | K_GAP) {
            continue;
        }
        let p = shell.net.mid(t);
        let s = h.s(p);
        let high = p.y > if c.slide { floor + 0.06 } else { c.day[0].1 - 0.10 };
        if door == 0 && (!high || s < c.screen[4] - 0.9 || !c.slide && p.y < c.deck.at(s) + 0.02) {
            continue;
        }
        let deep = if door > 0 && p.y < c.day[0].1 - 0.02 { 0.075 } else { 0.028 };
        let q = t.map(|c| v[c as usize] - n[c as usize] * deep);
        let m = if c.slide && s > front + 0.35 { load } else if p.y > c.day[0].1 + 0.12 { sky } else { trim };
        let part = if door > 0 { DOORS + door as u8 - 1 } else { STILL };
        o.0.push(Tri { p: [q[0], q[2], q[1]], n: [t[0], t[2], t[1]].map(|c| -n[c as usize]), m, part, uv: [Vec2::ZERO; 3] });
    }
    // the edges of the doors, and of the holes they leave
    for d in 0..doors as u16 * 2 {
        for [a, b] in shell.rim(|k| k >> 8 == d + 1) {
            let (a, b) = (a as usize, b as usize);
            let low = v[a].y < c.day[0].1 - 0.02;
            let deep = if low { 0.075 } else { 0.028 };
            let (p, q) = (v[a], v[b]);
            let (r, s) = (v[b] - n[b] * deep, v[a] - n[a] * deep);
            let mut e = Soup::default();
            e.quad([q, p, s, r], if low { BODYM } else { BLACK });
            o.0.extend(e.part(DOORS + d as u8).0);
            o.quad([p, q, r, s], if low { BODYM } else { BLACK });
        }
    }
    // floor, dashboard, seats, wheel
    let w = c.plan.at(front) - 0.10;
    let (dash, back) = (l2 - front + 0.62, l2 - c.rear[4] - 0.35);
    // (at the back the body rises over it)
    let back = (0..200).map(|k| back + k as f32 * 0.02).find(|z| c.low.at(l2 - z) < floor - 0.02).unwrap_or(back);
    o.bx([-w, floor - 0.02, back], [w, floor, dash + 0.35], M([0.02, 0.02, 0.021], HIDE));
    if c.slide {
        // a wall behind the seats
        let s = front + 0.36;
        let n = 14;
        let (lo, hi) = (floor, h.above(0.0, s) - 0.03);
        let at = |k: usize| { let y = lo + (hi - lo) * k as f32 / n as f32; (h.wide(s, y.min(hi - 0.01)) - 0.03, y, l2 - s) };
        for k in 0..n {
            let (a, b) = (at(k), at(k + 1));
            for z in [0.0, -0.02] {
                let q = [Vec3::new(-a.0, a.1, a.2 + z), Vec3::new(a.0, a.1, a.2 + z), Vec3::new(b.0, b.1, b.2 + z), Vec3::new(-b.0, b.1, b.2 + z)];
                o.quad(if z == 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, M([0.16, 0.16, 0.165], PLASTIC));
            }
        }
    }
    let waist = c.day[0].1;
    let board = |p: Vec3| {
        let q = p - Vec3::new(0.0, waist - 0.14, dash + 0.10);
        let a = rbox(q, Vec3::new(w - 0.02, 0.13, 0.21), 0.07);
        let hood = rbox(p - Vec3::new(w * 0.45, waist - 0.02, dash - 0.02), Vec3::new(0.19, 0.045, 0.12), 0.035);
        let mid = rbox(p - Vec3::new(0.0, floor + 0.24, dash - 0.18), Vec3::new(0.115, 0.24, 0.42), 0.05);
        smin(smin(a, hood, 0.05), mid, 0.06)
    };
    let mut s = Shell::new(skin(&board, Vec3::new(-w - 0.05, floor, dash - 0.75), Vec3::new(w + 0.05, waist + 0.12, dash + 0.4), 0.045), |_, _| Some(0));
    s.thin(700, 0.006);
    s.put(o, |_| Some((trim, STILL)));
    // the dials, and a screen in the middle for those of today
    let face = |o: &mut Soup, x: f32, y: f32, z: f32, a: f32, b: f32, m: M| o.quad([Vec3::new(x + a, y - b, z - 0.004), Vec3::new(x - a, y - b, z - 0.004), Vec3::new(x - a, y + b, z + 0.004), Vec3::new(x + a, y + b, z + 0.004)], m);
    face(o, w * 0.45, waist - 0.045, dash - 0.145, 0.15, 0.045, M([0.02, 0.02, 0.022], DIAL));
    if c.style == Style::Now {
        o.slab(Vec3::new(-0.13, waist - 0.09, dash - 0.135), Vec3::new(0.13, waist + 0.055, dash - 0.115), 0.006, BLACK);
        face(o, 0.0, waist - 0.018, dash - 0.137, 0.12, 0.066, M([0.03, 0.05, 0.07], DIAL));
    }
    let x = c.plan.at(c.long * 0.45) * 0.42;
    let now = c.style == Style::Now;
    let chair = seat_shape(false, now || c.style == Style::Square);
    for k in [-1.0f32, 1.0] {
        o.add(&chair_of(&chair, cloth), Quat::IDENTITY, Vec3::new(x * k, seat - 0.02, l2 - front));
    }
    if !c.slide && c.doors.len() > 1 {
        let bench = seat_shape(true, now);
        o.add(&chair_of(&bench, cloth), Quat::IDENTITY, Vec3::new(0.0, seat + 0.01, l2 - front - if now { 0.76 } else { 0.70 }));
    }
    // the steering wheel stands in the middle of itself: cars.wgsl puts it on its column and turns it
    let mut r = Soup::default();
    let round: Vec<Vec3> = (0..28).map(|i| { let t = i as f32 / 28.0 * std::f32::consts::TAU; Vec3::new(t.cos() * 0.185, t.sin() * 0.185, 0.0) }).collect();
    r.drawn(&round, &ring(0.013, 0.013, 7), true, M([0.018, 0.018, 0.019], HIDE));
    for t in [std::f32::consts::PI, 0.0, -std::f32::consts::FRAC_PI_2] {
        let d = Vec3::new(t.cos(), t.sin(), 0.0);
        r.drawn(&[Vec3::Z * -0.015, d * 0.18], &ring(0.016, 0.007, 6), false, trim);
    }
    r.turned(Vec3::Z * -0.05, Vec3::Z * 0.012, &[(0.0, 0.03), (0.5, 0.075), (0.9, 0.07), (1.0, 0.045), (1.0, 0.0)], 14, trim);
    o.0.extend(r.part(HELM).0);
}
// a seat for one, or a bench for three; the hips are over its origin. rests: for the heads, which came in the seventies
fn seat_shape(bench: bool, rests: bool) -> Shell {
    let w = if bench { 0.62 } else { 0.235 };
    let f = move |p: Vec3| {
        // the cushion is lower in the middle than at its sides
        let u = (p.x / w).abs().min(1.0);
        let dish = 0.018 * (1.0 - (u * if bench { 2.0 } else { 1.0 } * std::f32::consts::PI * 0.5).cos().abs());
        let base = rbox(p - Vec3::new(0.0, -0.075 + dish, 0.08), Vec3::new(w, 0.085, 0.26), 0.05);
        let t = if bench { 0.24f32 } else { 0.30 };
        let q = p - Vec3::new(0.0, 0.0, -0.17);
        let q = Vec3::new(q.x, q.y * t.cos() - q.z * t.sin(), q.z * t.cos() + q.y * t.sin());
        let tall = if rests { 0.31 } else { 0.27 };
        let back = rbox(q - Vec3::new(0.0, tall - 0.04, -dish * 1.4), Vec3::new(w - 0.05 * smooth(0.25, 0.5, q.y), tall, 0.065), 0.05);
        let heads = if bench { let x = (p.x.abs() - 0.40).abs(); Vec3::new(x, q.y, q.z) } else { q };
        let head = rbox(heads - Vec3::new(0.0, if bench { 0.60 } else { 0.67 }, 0.01), Vec3::new(0.125, if bench { 0.055 } else { 0.075 }, 0.045), 0.04);
        let seat = smin(base, back, 0.05);
        if rests { seat.min(head) } else { seat }
    };
    let mut s = Shell::new(skin(&f, Vec3::new(-w - 0.05, -0.2, -0.55), Vec3::new(w + 0.05, 0.85, 0.42), 0.045), |_, _| Some(0));
    s.thin(if bench { 700 } else { 520 }, 0.006);
    s
}
fn chair_of(s: &Shell, m: M) -> Soup {
    let mut o = Soup::default();
    s.put(&mut o, |_| Some((m, STILL)));
    o
}

// ---- wheels: about their own middle, the outside to +x (side 1) or -x
fn wheel(style: Style, r: f32, wide: f32, lod: usize, side: f32) -> Soup {
    let mut o = Soup::default();
    let n = [36, 16, 8][lod];
    let half = wide * 0.5;
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let rubber = M([0.017, 0.017, 0.018], RUBBER);
    let rim = r * match style { Style::Now => 0.70, Style::Square => 0.62, Style::Round => 0.60 };
    let e = |x: f32| (x + half) / wide;
    if lod == 2 {
        o.turned(at(-half), at(half), &[(0.0, 0.0), (0.0, r), (1.0, r), (1.0, rim)], n, rubber);
        o.turned(at(-half), at(half), &[(0.97, rim), (0.94, 0.0)], n, M([0.22, 0.225, 0.23], STEEL));
    } else {
        // round shoulders, a bulge in the side, the bead
        o.turned(at(-half), at(half), &[(0.03, rim * 0.95), (0.0, rim * 1.06), (0.0, r * 0.90), (e(-half + 0.012), r * 0.965), (e(-half + 0.032), r * 0.998), (e(0.0), r), (e(half - 0.032), r * 0.998), (e(half - 0.012), r * 0.965), (1.0, r * 0.90), (1.0, rim * 1.06), (0.97, rim * 1.0)], n, rubber);
        if lod == 0 {
            // three grooves round the tread
            for x in [-0.32f32, 0.0, 0.32] {
                o.turned(at(x * wide - 0.004), at(x * wide + 0.004), &[(0.0, r + 0.0008), (1.0, r + 0.0008)], n, NIGHT);
            }
        }
        match style {
            Style::Now => alloy(&mut o, rim, half, lod, n),
            _ => pressed(&mut o, rim, half, lod, n, style),
        }
        // the brake behind it
        if lod == 0 {
            o.turned(at(half - 0.125), at(half - 0.105), &[(0.0, 0.0), (0.0, rim * 0.80), (1.0, rim * 0.80), (1.0, 0.0)], 24, M([0.20, 0.195, 0.19], STEEL));
            o.slab(Vec3::new(half - 0.15, -0.07, rim * 0.42), Vec3::new(half - 0.085, 0.07, rim * 0.86), 0.012, M([0.05, 0.05, 0.052], STEEL));
        }
    }
    if side < 0.0 {
        let mut m = Soup::default();
        m.mirror(&o);
        return m;
    }
    o
}
// five double spokes, cut out of a dished plate
fn alloy(o: &mut Soup, rim: f32, half: f32, lod: usize, n: usize) {
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let metal = M([0.27, 0.275, 0.285], STEEL);
    let e = |x: f32| (x + half) / (2.0 * half);
    // the flange and the well behind it
    o.turned(at(-half), at(half), &[(1.0, rim * 1.005), (e(half + 0.002), rim * 0.985), (e(half - 0.006), rim * 0.955), (e(half - 0.03), rim * 0.93), (0.1, rim * 0.90)], n, metal);
    let dish = |r: f32| half - 0.018 - 0.030 * (1.0 - (r / rim)).powi(2) + if r < 0.055 { 0.006 } else { 0.0 };
    let step = std::f32::consts::TAU / 5.0;
    let hole = |p: Vec3| {
        let (r, t) = (v2(p.y, p.z).length(), p.y.atan2(p.z));
        // from the middle of one pair of spokes
        let a = ((t / step).fract() + 1.5).fract() - 0.5;
        let a = (a * step).abs();
        let across = r * a.sin();
        // the pair stands in a V: wide open holes between the pairs, narrow ones in them
        let spoke = (across - (0.012 + 0.30 * r)).abs() - (0.020 + 0.018 * smooth(rim * 0.45, rim, r));
        let ring = (0.082 - r).max(r - rim * 0.90);
        rmax(-spoke, ring.max(-9.0), 0.012)
    };
    let mut net = Net::default();
    let (nr, nt) = if lod == 0 { (11, 70) } else { (4, 30) };
    for i in 0..=nr {
        let r = rim * 0.955 * (i as f32 / nr as f32).max(0.02);
        for j in 0..nt {
            let t = j as f32 / nt as f32 * std::f32::consts::TAU;
            net.v.push(Vec3::new(dish(r), r * t.sin(), r * t.cos()));
            let d = (dish(r + 0.004) - dish(r - 0.004)) / 0.008;
            net.n.push(Vec3::new(1.0, -d * t.sin(), -d * t.cos()).normalize());
        }
    }
    for i in 0..nr as u32 {
        for j in 0..nt as u32 {
            let nt = nt as u32;
            let id = |i: u32, j: u32| i * nt + j % nt;
            net.t.push([id(i, j), id(i + 1, j + 1), id(i + 1, j)]);
            net.t.push([id(i, j), id(i, j + 1), id(i + 1, j + 1)]);
        }
    }
    net.cut(&hole, if lod == 0 { 0.02 } else { 0.05 });
    let mut s = Shell::new(net, |p, _| (hole(p) > 0.0).then_some(0));
    s.thin(if lod == 0 { 700 } else { 160 }, 0.003);
    s.put(o, |_| Some((metal, STILL)));
    if lod == 0 {
        let v = &s.net.v;
        for [a, b] in s.rim(|_| true) {
            let (a, b) = (v[a as usize], v[b as usize]);
            if v2(a.y, a.z).length() < rim * 0.94 {
                let d = Vec3::X * 0.028;
                o.quad([b, a, a - d, b - d], M([0.16, 0.165, 0.17], STEEL));
            }
        }
        for k in 0..5 {
            let t = (k as f32 + 0.5) * step;
            let p = Vec3::new(dish(0.052) - 0.002, 0.052 * t.sin(), 0.052 * t.cos());
            o.turned(p, p + Vec3::X * 0.008, &[(0.0, 0.0085), (1.0, 0.0075), (1.0, 0.0)], 6, M([0.10, 0.10, 0.105], STEEL));
        }
        o.turned(at(dish(0.0) - 0.002), at(dish(0.0) + 0.007), &[(0.0, 0.032), (0.7, 0.030), (1.0, 0.024), (1.0, 0.0)], 16, M([0.02, 0.02, 0.022], PLASTIC));
    }
    // (dark behind the spokes)
    o.turned(at(half - 0.16), at(half - 0.15), &[(1.0, rim * 0.90), (1.0, 0.0)], n, NIGHT);
}
// a pressed steel disc with slots, and a cap of chrome
fn pressed(o: &mut Soup, rim: f32, half: f32, lod: usize, n: usize, style: Style) {
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let e = |x: f32| (x + half) / (2.0 * half);
    let round = style == Style::Round;
    let m = if round { M([1.0; 3], BODY) } else { M([0.34, 0.345, 0.35], STEEL) };
    o.turned(at(-half), at(half), &[(1.0, rim * 1.005), (e(half + 0.002), rim * 0.98), (e(half - 0.008), rim * 0.94), (e(half - 0.035), rim * 0.90), (e(half - 0.042), rim * 0.84), (e(half - 0.022), rim * 0.66), (e(half - 0.028), rim * 0.50), (e(half - 0.036), 0.0)], n, m);
    let r = rim * if round { 0.62 } else { 0.40 };
    o.turned(at(half - 0.028), at(half + 0.012), &[(0.0, r), (0.35, r * 0.97), (0.75, r * 0.72), (0.95, r * 0.35), (1.0, 0.0)], n, SHINY);
    if lod == 0 {
        for k in 0..10 {
            let t = k as f32 / 10.0 * std::f32::consts::TAU;
            let p = Vec3::new(half - 0.031, rim * 0.77 * t.sin(), rim * 0.77 * t.cos());
            let mut s = Soup::default();
            s.turned(Vec3::ZERO, Vec3::X * 0.003, &[(0.0, 0.016), (1.0, 0.016), (1.0, 0.0)], 8, NIGHT);
            o.add(&s, Quat::IDENTITY, p);
        }
    }
}

// ---- the makes
pub fn saloon() -> Car {
    Car {
        long: 4.72,
        axles: (0.88, 3.70),
        wheel: 0.335,
        tyre: 0.225,
        low: Line::new(&[(0.0, 0.24), (0.3, 0.20), (0.8, 0.18), (1.4, 0.175), (3.2, 0.175), (4.0, 0.20), (4.72, 0.29)]),
        deck: Line::new(&[(0.0, 0.70), (0.25, 0.785), (0.6, 0.855), (1.0, 0.905), (1.5, 0.94), (2.2, 0.955), (3.0, 0.975), (3.7, 1.01), (4.2, 1.045), (4.55, 1.055), (4.72, 1.03)]),
        crown: 0.060,
        wings: Line::new(&[(0.0, 0.0), (0.5, 0.012), (1.2, 0.012), (1.6, 0.0), (4.72, 0.0)]),
        plan: Line::new(&[(0.0, 0.865), (0.4, 0.895), (0.9, 0.912), (1.6, 0.908), (2.4, 0.908), (3.2, 0.914), (3.8, 0.914), (4.3, 0.893), (4.72, 0.860)]),
        side: Line::new(&[(0.10, -0.085), (0.18, -0.060), (0.26, -0.030), (0.36, -0.014), (0.48, -0.010), (0.60, -0.004), (0.70, 0.0), (0.78, 0.002), (0.84, -0.006), (0.92, -0.026), (1.02, -0.058), (1.12, -0.10)]),
        nose: Line::new(&[(0.15, 0.13), (0.24, 0.045), (0.34, 0.010), (0.46, 0.0), (0.56, 0.006), (0.64, 0.030), (0.72, 0.075), (0.80, 0.16), (0.9, 0.30)]),
        tail: Line::new(&[(0.20, 0.16), (0.32, 0.055), (0.45, 0.010), (0.56, 0.0), (0.68, 0.014), (0.80, 0.030), (0.95, 0.026), (1.03, 0.016), (1.08, 0.030), (1.3, 0.06)]),
        bow: (0.34, 0.19),
        edge: (0.075, 0.13),
        roof: Line::new(&[(0.9, 0.70), (1.28, 0.925), (1.66, 1.155), (1.98, 1.335), (2.18, 1.415), (2.55, 1.458), (2.95, 1.452), (3.28, 1.400), (3.55, 1.300), (3.90, 1.145), (4.15, 1.045), (4.4, 0.93)]),
        house: Line::new(&[(1.0, 0.76), (1.5, 0.815), (2.0, 0.845), (2.8, 0.852), (3.4, 0.830), (3.9, 0.775), (4.3, 0.70)]),
        lean: 0.40,
        top: 0.085,
        sweep: (0.20, 0.20),
        arch: 0.042,
        flare: 0.014,
        day: vec![(1.50, 0.955), (2.60, 0.985), (3.50, 1.015), (3.86, 1.055), (3.80, 1.090), (3.42, 1.265), (3.05, 1.345), (2.55, 1.372), (2.26, 1.345), (1.95, 1.215)],
        posts: vec![(2.50, 2.585, -0.02), (3.42, 3.455, 0.10)],
        screen: [0.955, 1.372, 0.720, 0.560, 2.25],
        rear: [1.095, 1.372, 0.640, 0.520, 3.10],
        doors: vec![vec![(1.42, 0.24), (2.545, 0.24), (2.545, 0.98), (2.535, 1.375), (2.22, 1.365), (1.90, 1.225), (1.44, 0.93)], vec![(2.555, 0.24), (3.22, 0.24), (3.34, 0.40), (3.52, 0.66), (3.56, 1.0), (3.40, 1.285), (3.05, 1.37), (2.545, 1.385), (2.553, 0.98)]],
        lamp: vec![(-0.42, 0.640), (-0.34, 0.598), (0.02, 0.622), (0.30, 0.690), (0.36, 0.742), (0.06, 0.742), (-0.22, 0.708)],
        back: vec![(-0.44, 0.800), (0.10, 0.795), (0.30, 0.860), (0.34, 0.935), (0.05, 0.935), (-0.44, 0.905)],
        grille: vec![(-0.40, 0.555), (0.40, 0.555), (0.43, 0.625), (0.40, 0.665), (-0.40, 0.665), (-0.43, 0.625)],
        intake: vec![(-0.58, 0.225), (0.58, 0.225), (0.50, 0.335), (-0.50, 0.335)],
        style: Style::Now,
        plain: false,
        slide: false,
        extra: Extra::None,
    }
}
pub fn hatch() -> Car {
    Car {
        long: 4.02,
        axles: (0.80, 3.36),
        wheel: 0.315,
        tyre: 0.205,
        low: Line::new(&[(0.0, 0.25), (0.3, 0.20), (0.8, 0.18), (3.0, 0.18), (3.6, 0.22), (4.02, 0.30)]),
        deck: Line::new(&[(0.0, 0.72), (0.2, 0.80), (0.5, 0.88), (0.9, 0.94), (1.25, 0.975), (2.0, 0.985), (3.0, 1.01), (3.6, 1.04), (3.85, 1.05), (4.02, 1.03)]),
        crown: 0.065,
        wings: Line::new(&[(0.0, 0.0), (0.4, 0.014), (1.0, 0.014), (1.4, 0.0), (4.02, 0.0)]),
        plan: Line::new(&[(0.0, 0.820), (0.35, 0.850), (0.8, 0.872), (1.6, 0.870), (2.4, 0.870), (3.2, 0.876), (3.6, 0.862), (4.02, 0.815)]),
        nose: Line::new(&[(0.15, 0.12), (0.24, 0.045), (0.34, 0.010), (0.48, 0.0), (0.58, 0.008), (0.66, 0.034), (0.74, 0.075), (0.82, 0.15), (0.95, 0.30)]),
        tail: Line::new(&[(0.20, 0.13), (0.32, 0.045), (0.45, 0.006), (0.56, 0.0), (0.68, 0.012), (0.85, 0.026), (1.0, 0.040), (1.12, 0.075), (1.3, 0.16)]),
        bow: (0.32, 0.16),
        edge: (0.085, 0.14),
        roof: Line::new(&[(0.65, 0.70), (1.03, 0.93), (1.40, 1.165), (1.72, 1.350), (1.95, 1.430), (2.3, 1.475), (2.75, 1.472), (3.2, 1.440), (3.52, 1.385), (3.74, 1.25), (3.88, 1.08), (3.96, 0.94), (4.02, 0.80)]),
        house: Line::new(&[(0.9, 0.73), (1.4, 0.785), (1.9, 0.812), (2.6, 0.818), (3.2, 0.800), (3.7, 0.750), (4.0, 0.70)]),
        lean: 0.36,
        sweep: (0.20, 0.16),
        day: vec![(1.28, 0.985), (2.30, 1.005), (3.20, 1.045), (3.44, 1.085), (3.38, 1.165), (3.12, 1.315), (2.80, 1.372), (2.35, 1.398), (2.04, 1.372), (1.72, 1.235)],
        posts: vec![(2.27, 2.35, -0.02), (3.02, 3.05, 0.08)],
        screen: [0.985, 1.395, 0.690, 0.555, 2.05],
        rear: [1.10, 1.365, 0.590, 0.520, 3.30],
        doors: vec![vec![(1.22, 0.24), (2.312, 0.24), (2.312, 1.0), (2.302, 1.402), (2.00, 1.392), (1.67, 1.245), (1.24, 0.955)], vec![(2.322, 0.24), (2.86, 0.24), (2.98, 0.42), (3.17, 0.68), (3.21, 1.05), (3.12, 1.325), (2.80, 1.388), (2.312, 1.412), (2.320, 1.0)]],
        lamp: vec![(-0.34, 0.660), (-0.28, 0.610), (0.02, 0.630), (0.28, 0.705), (0.40, 0.800), (0.10, 0.790), (-0.16, 0.740)],
        back: vec![(-0.26, 0.800), (0.05, 0.780), (0.24, 0.860), (0.30, 1.010), (0.08, 1.020), (-0.10, 0.985), (-0.26, 0.930)],
        grille: vec![(-0.36, 0.585), (0.36, 0.585), (0.42, 0.660), (0.36, 0.690), (-0.36, 0.690), (-0.42, 0.660)],
        intake: vec![(-0.52, 0.235), (0.52, 0.235), (0.44, 0.360), (-0.44, 0.360)],
        ..saloon()
    }
}
pub fn estate() -> Car {
    Car {
        long: 4.66,
        axles: (0.86, 3.61),
        wheel: 0.325,
        deck: Line::new(&[(0.0, 0.70), (0.25, 0.785), (0.6, 0.855), (1.0, 0.905), (1.5, 0.94), (2.2, 0.955), (3.0, 0.975), (3.7, 1.00), (4.2, 1.03), (4.5, 1.04), (4.66, 1.02)]),
        plan: Line::new(&[(0.0, 0.855), (0.4, 0.885), (0.9, 0.902), (1.6, 0.898), (2.4, 0.898), (3.2, 0.904), (3.8, 0.902), (4.3, 0.880), (4.66, 0.840)]),
        tail: Line::new(&[(0.20, 0.14), (0.32, 0.050), (0.45, 0.008), (0.56, 0.0), (0.68, 0.012), (0.85, 0.024), (1.0, 0.036), (1.12, 0.070), (1.3, 0.18)]),
        roof: Line::new(&[(0.9, 0.70), (1.28, 0.925), (1.66, 1.155), (1.98, 1.340), (2.18, 1.425), (2.6, 1.478), (3.2, 1.482), (3.75, 1.455), (4.08, 1.400), (4.32, 1.24), (4.48, 1.06), (4.57, 0.92), (4.66, 0.80)]),
        house: Line::new(&[(1.0, 0.75), (1.5, 0.805), (2.0, 0.835), (2.8, 0.842), (3.4, 0.832), (4.0, 0.800), (4.5, 0.74)]),
        day: vec![(1.50, 0.955), (2.60, 0.985), (3.50, 1.010), (4.02, 1.050), (4.08, 1.090), (3.95, 1.225), (3.72, 1.330), (3.10, 1.385), (2.55, 1.392), (2.26, 1.355), (1.95, 1.218)],
        posts: vec![(2.50, 2.585, -0.02), (3.40, 3.47, 0.06)],
        rear: [1.095, 1.375, 0.610, 0.540, 3.85],
        doors: vec![vec![(1.42, 0.24), (2.545, 0.24), (2.545, 0.98), (2.535, 1.395), (2.22, 1.375), (1.90, 1.228), (1.44, 0.93)], vec![(2.555, 0.24), (3.14, 0.24), (3.26, 0.40), (3.42, 0.66), (3.47, 1.0), (3.41, 1.375), (3.05, 1.392), (2.545, 1.402), (2.553, 0.98)]],
        back: vec![(-0.30, 0.800), (0.05, 0.785), (0.28, 0.860), (0.32, 1.000), (0.08, 1.010), (-0.08, 0.960), (-0.30, 0.910)],
        ..saloon()
    }
}
pub fn offroad() -> Car {
    Car {
        long: 4.52,
        axles: (0.86, 3.52),
        wheel: 0.365,
        tyre: 0.235,
        low: Line::new(&[(0.0, 0.36), (0.3, 0.29), (0.8, 0.27), (3.4, 0.27), (4.1, 0.31), (4.52, 0.42)]),
        deck: Line::new(&[(0.0, 0.88), (0.18, 0.965), (0.5, 1.015), (1.0, 1.050), (1.35, 1.070), (2.2, 1.080), (3.2, 1.100), (4.0, 1.130), (4.35, 1.135), (4.52, 1.11)]),
        crown: 0.055,
        wings: Line::new(&[(0.0, 0.0), (0.4, 0.020), (1.0, 0.020), (1.5, 0.0), (4.52, 0.0)]),
        plan: Line::new(&[(0.0, 0.875), (0.35, 0.905), (0.85, 0.928), (1.6, 0.925), (2.4, 0.925), (3.3, 0.930), (3.9, 0.918), (4.52, 0.875)]),
        side: Line::new(&[(0.18, -0.070), (0.28, -0.045), (0.36, -0.022), (0.48, -0.012), (0.60, -0.010), (0.74, -0.002), (0.86, 0.002), (0.94, -0.006), (1.02, -0.024), (1.12, -0.056), (1.25, -0.11)]),
        nose: Line::new(&[(0.22, 0.13), (0.32, 0.050), (0.44, 0.012), (0.58, 0.0), (0.72, 0.004), (0.84, 0.020), (0.92, 0.055), (1.0, 0.14), (1.1, 0.30)]),
        tail: Line::new(&[(0.30, 0.13), (0.42, 0.045), (0.55, 0.008), (0.68, 0.0), (0.85, 0.014), (1.05, 0.030), (1.2, 0.060), (1.4, 0.15)]),
        bow: (0.24, 0.14),
        edge: (0.070, 0.12),
        roof: Line::new(&[(0.80, 0.78), (1.14, 1.020), (1.52, 1.295), (1.84, 1.510), (2.06, 1.605), (2.45, 1.662), (3.0, 1.665), (3.6, 1.630), (3.95, 1.560), (4.18, 1.370), (4.33, 1.160), (4.42, 1.0), (4.52, 0.88)]),
        house: Line::new(&[(1.0, 0.78), (1.5, 0.835), (2.0, 0.862), (2.8, 0.868), (3.5, 0.850), (4.1, 0.80), (4.5, 0.75)]),
        lean: 0.33,
        sweep: (0.18, 0.16),
        arch: 0.050,
        flare: 0.022,
        day: vec![(1.40, 1.075), (2.40, 1.095), (3.30, 1.125), (3.80, 1.170), (3.84, 1.215), (3.66, 1.420), (3.42, 1.505), (3.00, 1.565), (2.45, 1.582), (2.16, 1.545), (1.82, 1.375)],
        posts: vec![(2.38, 2.47, -0.02), (3.28, 3.35, 0.06)],
        screen: [1.080, 1.575, 0.735, 0.600, 2.16],
        rear: [1.190, 1.540, 0.620, 0.560, 3.70],
        doors: vec![vec![(1.34, 0.33), (2.425, 0.33), (2.425, 1.09), (2.415, 1.590), (2.12, 1.565), (1.77, 1.385), (1.36, 1.05)], vec![(2.435, 0.33), (3.00, 0.33), (3.10, 0.52), (3.30, 0.80), (3.36, 1.12), (3.30, 1.540), (2.98, 1.578), (2.425, 1.595), (2.433, 1.09)]],
        lamp: vec![(-0.36, 0.800), (-0.32, 0.745), (0.06, 0.760), (0.28, 0.810), (0.34, 0.865), (0.06, 0.865), (-0.20, 0.850)],
        back: vec![(-0.34, 0.940), (0.06, 0.925), (0.30, 0.980), (0.36, 1.070), (0.10, 1.085), (-0.34, 1.040)],
        grille: vec![(-0.40, 0.660), (0.40, 0.660), (0.47, 0.760), (0.40, 0.830), (-0.40, 0.830), (-0.47, 0.760)],
        intake: vec![(-0.56, 0.350), (0.56, 0.350), (0.50, 0.500), (-0.50, 0.500)],
        plain: true,
        ..saloon()
    }
}
pub fn van() -> Car {
    Car {
        long: 5.35,
        axles: (0.92, 4.14),
        wheel: 0.345,
        tyre: 0.225,
        low: Line::new(&[(0.0, 0.34), (0.3, 0.28), (0.8, 0.25), (4.2, 0.27), (4.9, 0.33), (5.35, 0.42)]),
        deck: Line::new(&[(0.0, 0.92), (0.2, 1.030), (0.5, 1.110), (0.8, 1.165), (1.1, 1.190), (2.0, 1.190), (3.5, 1.190), (5.35, 1.190)]),
        crown: 0.060,
        wings: Line::new(&[(0.0, 0.0), (0.4, 0.012), (0.9, 0.0), (5.35, 0.0)]),
        plan: Line::new(&[(0.0, 0.890), (0.35, 0.930), (0.8, 0.962), (1.5, 0.975), (3.0, 0.978), (4.6, 0.975), (5.35, 0.955)]),
        side: Line::new(&[(0.20, -0.055), (0.32, -0.030), (0.45, -0.010), (0.60, -0.006), (0.78, 0.0), (0.95, 0.002), (1.08, -0.004), (1.2, -0.012), (1.35, -0.026)]),
        nose: Line::new(&[(0.22, 0.13), (0.32, 0.050), (0.44, 0.012), (0.58, 0.0), (0.74, 0.010), (0.88, 0.038), (0.98, 0.080), (1.08, 0.17), (1.2, 0.34)]),
        tail: Line::new(&[(0.30, 0.08), (0.42, 0.02), (0.55, 0.0), (1.0, 0.0), (1.5, 0.018), (1.9, 0.045), (2.1, 0.09)]),
        bow: (0.26, 0.025),
        edge: (0.060, 0.07),
        roof: Line::new(&[(0.30, 0.78), (0.62, 1.050), (0.98, 1.360), (1.32, 1.660), (1.62, 1.880), (1.90, 2.005), (2.35, 2.062), (3.4, 2.080), (4.6, 2.078), (5.35, 2.060)]),
        house: Line::new(&[(0.4, 0.80), (0.9, 0.88), (1.4, 0.925), (2.0, 0.945), (3.0, 0.952), (5.35, 0.940)]),
        lean: 0.115,
        top: 0.11,
        sweep: (0.20, 0.0),
        arch: 0.050,
        flare: 0.016,
        day: vec![(0.98, 1.205), (1.30, 1.165), (2.08, 1.165), (2.08, 1.760), (1.76, 1.790), (1.44, 1.610)],
        posts: vec![(1.30, 1.345, 0.0)],
        screen: [1.150, 1.800, 0.830, 0.700, 1.95],
        rear: [1.230, 1.740, 0.780, 0.730, 4.95],
        doors: vec![vec![(0.94, 0.32), (2.155, 0.32), (2.155, 1.850), (1.72, 1.860), (1.40, 1.690), (0.93, 1.250)], vec![(2.21, 0.32), (3.38, 0.32), (3.38, 1.900), (2.21, 1.900)]],
        lamp: vec![(-0.24, 0.800), (-0.20, 0.720), (0.10, 0.735), (0.32, 0.860), (0.36, 0.985), (0.14, 0.960), (-0.14, 0.880)],
        back: vec![(-0.095, 0.800), (0.075, 0.800), (0.075, 1.260), (-0.095, 1.260)],
        grille: vec![(-0.50, 0.640), (0.50, 0.640), (0.56, 0.730), (0.50, 0.790), (-0.50, 0.790), (-0.56, 0.730)],
        intake: vec![(-0.60, 0.330), (0.60, 0.330), (0.56, 0.480), (-0.56, 0.480)],
        plain: true,
        slide: true,
        ..saloon()
    }
}
pub fn ambulance() -> Car {
    Car {
        long: 5.90,
        axles: (1.00, 4.65),
        wheel: 0.350,
        plan: Line::new(&[(0.0, 0.910), (0.35, 0.955), (0.8, 0.990), (1.5, 1.008), (3.0, 1.010), (5.0, 1.008), (5.90, 0.995)]),
        deck: Line::new(&[(0.0, 0.92), (0.2, 1.030), (0.5, 1.110), (0.8, 1.165), (1.1, 1.190), (2.0, 1.190), (3.5, 1.190), (5.90, 1.190)]),
        low: Line::new(&[(0.0, 0.34), (0.3, 0.28), (0.8, 0.26), (4.6, 0.28), (5.4, 0.34), (5.90, 0.42)]),
        roof: Line::new(&[(0.30, 0.78), (0.62, 1.050), (0.98, 1.360), (1.32, 1.660), (1.66, 1.930), (2.00, 2.240), (2.30, 2.420), (2.70, 2.500), (4.0, 2.510), (5.90, 2.500)]),
        house: Line::new(&[(0.4, 0.82), (0.9, 0.90), (1.4, 0.955), (2.0, 0.975), (3.0, 0.985), (5.90, 0.975)]),
        lean: 0.085,
        rear: [1.300, 1.900, 0.800, 0.760, 5.50],
        day: vec![(0.98, 1.205), (1.30, 1.165), (2.08, 1.165), (2.08, 1.760), (1.76, 1.790), (1.44, 1.610)],
        extra: Extra::Ambulance,
        plain: false,
        ..van()
    }
}
// the time of round wings and much chrome
pub fn round() -> Car {
    Car {
        long: 4.18,
        axles: (0.79, 3.33),
        wheel: 0.330,
        tyre: 0.150,
        low: Line::new(&[(0.0, 0.40), (0.25, 0.32), (0.7, 0.27), (3.4, 0.27), (3.9, 0.33), (4.18, 0.42)]),
        deck: Line::new(&[(0.0, 0.62), (0.10, 0.790), (0.30, 0.900), (0.7, 0.965), (1.2, 0.995), (1.7, 1.000), (2.8, 0.995), (3.2, 0.975), (3.6, 0.905), (3.95, 0.780), (4.18, 0.60)]),
        crown: 0.150,
        wings: Line::new(&[(0.0, 0.03), (0.25, 0.075), (0.8, 0.095), (1.3, 0.060), (1.8, 0.030), (2.8, 0.040), (3.3, 0.070), (3.8, 0.050), (4.18, 0.02)]),
        plan: Line::new(&[(0.0, 0.660), (0.25, 0.745), (0.7, 0.790), (1.4, 0.798), (2.4, 0.796), (3.2, 0.792), (3.7, 0.745), (4.18, 0.620)]),
        side: Line::new(&[(0.22, -0.075), (0.32, -0.035), (0.44, -0.008), (0.58, 0.004), (0.70, 0.0), (0.80, -0.014), (0.90, -0.040), (1.0, -0.085)]),
        nose: Line::new(&[(0.25, 0.10), (0.35, 0.040), (0.48, 0.008), (0.60, 0.0), (0.72, 0.012), (0.82, 0.050), (0.92, 0.13), (1.02, 0.26)]),
        tail: Line::new(&[(0.25, 0.09), (0.36, 0.030), (0.48, 0.004), (0.58, 0.0), (0.70, 0.030), (0.80, 0.085), (0.92, 0.20), (1.05, 0.40)]),
        bow: (0.20, 0.22),
        edge: (0.110, 0.15),
        roof: Line::new(&[(0.95, 0.70), (1.30, 0.980), (1.60, 1.235), (1.84, 1.405), (2.08, 1.468), (2.45, 1.488), (2.85, 1.468), (3.18, 1.380), (3.46, 1.205), (3.70, 1.010), (3.90, 0.80)]),
        house: Line::new(&[(1.0, 0.68), (1.5, 0.725), (2.0, 0.740), (2.8, 0.730), (3.3, 0.680), (3.8, 0.600)]),
        lean: 0.30,
        top: 0.120,
        sweep: (0.14, 0.20),
        arch: 0.050,
        flare: 0.010,
        day: vec![(1.66, 1.035), (2.40, 1.035), (3.04, 1.035), (3.22, 1.070), (3.16, 1.200), (2.98, 1.310), (2.62, 1.358), (2.12, 1.360), (1.90, 1.300)],
        posts: vec![(1.93, 1.96, -0.06), (2.36, 2.43, 0.0), (2.98, 3.02, 0.10)],
        screen: [1.055, 1.365, 0.580, 0.510, 2.04],
        rear: [1.100, 1.340, 0.420, 0.360, 2.80],
        doors: vec![vec![(1.56, 0.33), (2.395, 0.33), (2.395, 1.376), (2.08, 1.378), (1.84, 1.300), (1.57, 1.0)], vec![(2.405, 0.33), (2.88, 0.33), (2.98, 0.52), (3.14, 0.74), (3.20, 1.04), (3.08, 1.290), (2.72, 1.366), (2.405, 1.376)]],
        lamp: circle(0.560, 0.735, 0.090),
        back: circle(0.560, 0.655, 0.048),
        grille: (0..28).map(|k| { let t = k as f32 / 28.0 * std::f32::consts::TAU; let y = t.sin(); (t.cos().signum() * t.cos().abs().powf(0.62) * (0.355 - 0.045 * y), 0.602 + 0.098 * y.signum() * y.abs().powf(0.80)) }).collect(),
        intake: vec![],
        style: Style::Round,
        ..saloon()
    }
}
fn circle(x: f32, y: f32, r: f32) -> Vec<(f32, f32)> {
    (0..20).map(|k| { let t = k as f32 / 20.0 * std::f32::consts::TAU; (x + r * t.cos(), y + r * t.sin()) }).collect()
}
// the time of the ruler
pub fn square() -> Car {
    Car {
        long: 4.38,
        axles: (0.87, 3.43),
        wheel: 0.305,
        tyre: 0.175,
        low: Line::new(&[(0.0, 0.34), (0.2, 0.27), (0.6, 0.235), (3.6, 0.235), (4.1, 0.28), (4.38, 0.35)]),
        deck: Line::new(&[(0.0, 0.72), (0.03, 0.775), (0.12, 0.815), (0.5, 0.845), (1.0, 0.875), (1.6, 0.900), (2.4, 0.910), (3.2, 0.920), (3.7, 0.925), (4.2, 0.915), (4.34, 0.890), (4.38, 0.84)]),
        crown: 0.030,
        wings: Line::new(&[(0.0, 0.0), (0.3, 0.012), (1.2, 0.012), (1.6, 0.0), (4.38, 0.0)]),
        plan: Line::new(&[(0.0, 0.795), (0.3, 0.820), (0.9, 0.838), (1.7, 0.840), (3.0, 0.840), (3.7, 0.832), (4.38, 0.795)]),
        side: Line::new(&[(0.18, -0.055), (0.28, -0.028), (0.40, -0.012), (0.55, -0.004), (0.68, 0.002), (0.74, 0.004), (0.78, -0.004), (0.86, -0.018), (0.96, -0.042)]),
        nose: Line::new(&[(0.20, 0.09), (0.30, 0.030), (0.40, 0.008), (0.52, 0.0), (0.66, 0.012), (0.76, 0.030), (0.84, 0.060), (0.95, 0.12)]),
        tail: Line::new(&[(0.20, 0.10), (0.32, 0.030), (0.45, 0.004), (0.55, 0.0), (0.70, 0.010), (0.84, 0.028), (0.92, 0.050), (1.05, 0.10)]),
        bow: (0.075, 0.055),
        edge: (0.038, 0.055),
        roof: Line::new(&[(0.95, 0.66), (1.32, 0.905), (1.72, 1.160), (1.99, 1.325), (2.14, 1.375), (2.55, 1.405), (2.95, 1.398), (3.14, 1.365), (3.38, 1.180), (3.62, 0.960), (3.80, 0.80)]),
        house: Line::new(&[(1.0, 0.72), (1.5, 0.765), (2.0, 0.780), (2.8, 0.778), (3.3, 0.755), (3.8, 0.70)]),
        lean: 0.30,
        top: 0.055,
        sweep: (0.075, 0.075),
        arch: 0.045,
        flare: 0.012,
        day: vec![(1.52, 0.940), (2.40, 0.945), (3.10, 0.952), (3.50, 0.968), (3.42, 1.060), (3.18, 1.265), (3.02, 1.315), (2.55, 1.325), (2.16, 1.305), (2.00, 1.245)],
        posts: vec![(1.82, 1.845, 0.0), (2.44, 2.51, 0.0), (3.08, 3.13, 0.06)],
        screen: [0.955, 1.325, 0.660, 0.560, 2.08],
        rear: [0.985, 1.325, 0.620, 0.530, 2.90],
        doors: vec![vec![(1.44, 0.29), (2.475, 0.29), (2.475, 1.342), (2.14, 1.325), (1.90, 1.190), (1.45, 0.915)], vec![(2.485, 0.29), (2.96, 0.29), (3.06, 0.44), (3.22, 0.66), (3.25, 0.960), (3.16, 1.290), (2.98, 1.330), (2.485, 1.342)]],
        lamp: vec![(0.470, 0.585), (0.740, 0.585), (0.740, 0.725), (0.470, 0.725)],
        back: vec![(0.440, 0.590), (0.785, 0.590), (0.785, 0.770), (0.440, 0.770)],
        grille: vec![(-0.44, 0.590), (0.44, 0.590), (0.44, 0.720), (-0.44, 0.720)],
        intake: vec![],
        style: Style::Square,
        ..saloon()
    }
}
pub fn estate80() -> Car {
    Car {
        long: 4.52,
        axles: (0.88, 3.56),
        wheel: 0.310,
        deck: Line::new(&[(0.0, 0.73), (0.03, 0.785), (0.12, 0.825), (0.5, 0.855), (1.0, 0.885), (1.6, 0.910), (2.4, 0.920), (3.2, 0.930), (4.0, 0.935), (4.4, 0.930), (4.52, 0.90)]),
        plan: Line::new(&[(0.0, 0.800), (0.3, 0.825), (0.9, 0.843), (1.7, 0.845), (3.0, 0.845), (3.8, 0.840), (4.52, 0.805)]),
        low: Line::new(&[(0.0, 0.34), (0.2, 0.27), (0.6, 0.235), (3.7, 0.235), (4.2, 0.28), (4.52, 0.35)]),
        roof: Line::new(&[(0.95, 0.66), (1.32, 0.915), (1.72, 1.170), (1.99, 1.340), (2.14, 1.395), (2.6, 1.435), (3.4, 1.440), (4.0, 1.420), (4.18, 1.360), (4.34, 1.120), (4.44, 0.930), (4.52, 0.78)]),
        house: Line::new(&[(1.0, 0.725), (1.5, 0.770), (2.0, 0.785), (2.8, 0.788), (3.6, 0.782), (4.5, 0.745)]),
        tail: Line::new(&[(0.20, 0.10), (0.32, 0.030), (0.45, 0.004), (0.55, 0.0), (0.80, 0.008), (0.95, 0.020), (1.05, 0.045), (1.3, 0.16)]),
        day: vec![(1.52, 0.950), (2.40, 0.955), (3.20, 0.962), (4.06, 0.975), (4.04, 1.080), (3.94, 1.310), (3.40, 1.350), (2.55, 1.350), (2.16, 1.322), (2.00, 1.255)],
        posts: vec![(1.82, 1.845, 0.0), (2.44, 2.51, 0.0), (3.20, 3.30, 0.02)],
        rear: [0.990, 1.340, 0.640, 0.570, 3.90],
        doors: vec![vec![(1.44, 0.29), (2.475, 0.29), (2.475, 1.368), (2.14, 1.342), (1.90, 1.200), (1.45, 0.925)], vec![(2.485, 0.29), (3.08, 0.29), (3.16, 0.44), (3.26, 0.66), (3.29, 0.970), (3.27, 1.366), (2.485, 1.368)]],
        back: vec![(0.620, 0.560), (0.790, 0.560), (0.790, 0.880), (0.620, 0.880)],
        ..square()
    }
}
pub fn make(m: Make) -> Form {
    if let Some(f) = carold::make(m).or_else(|| carbig::make(m)) {
        return f;
    }
    car(&match m {
        Make::Round => round(),
        Make::Square => square(),
        Make::Estate80 => estate80(),
        Make::Hatch => hatch(),
        Make::Estate => estate(),
        Make::Offroad => offroad(),
        Make::Van => van(),
        Make::Ambulance => ambulance(),
        Make::Taxi => Car { extra: Extra::Taxi, ..saloon() },
        Make::Police => Car { extra: Extra::Police, ..saloon() },
        _ => saloon(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    // as large as the rules say, on its wheels, and from far away the same with less
    #[test]
    fn they_are_their_size() {
        for m in [Make::Cart, Make::Carriage, Make::First, Make::Early, Make::OldLorry, Make::Round, Make::Hatch, Make::Van, Make::Bus] {
            let (f, s) = (make(m), m.sort().size);
            // (the steering wheel is put in its place later)
            let boxes = f.lods.each_ref().map(|l| l.0.iter().filter(|t| t.part != HELM).flat_map(|t| t.p).fold((Vec3::MAX, Vec3::MIN), |a, p| (a.0.min(p), a.1.max(p))));
            println!("{m:?}: told {s:.2}, {:.2?}, {:?} triangles", boxes.map(|b| b.1 - b.0), f.lods.each_ref().map(|l| l.0.len()));
            let (lo, hi) = boxes[0];
            assert!(lo.y.abs() < 0.03, "{m:?} stands at {}", lo.y);
            // (mirrors stand out, horses go before it)
            assert!((hi.x - lo.x - s.x).abs() < 0.50 && hi.x + lo.x < 0.1, "{m:?} is {} wide", hi.x - lo.x);
            if f.horses.is_none() {
                assert!((hi.z - lo.z - s.z).abs() < 0.20, "{m:?} is {} long", hi.z - lo.z);
                assert!((hi.z + lo.z).abs() < 0.45, "{m:?} goes from {} to {}", lo.z, hi.z);
                // and its wheels are where they roll
                let b = crate::drive::build(m).unwrap();
                assert!((0..4).all(|k| f.wheels[k].distance(b.wheel_at(k)) < 0.08), "{m:?}: {:?}", f.wheels);
            }
            assert!((hi.y - s.y).abs() < 0.25, "{m:?} is {} high", hi.y);
            let far = boxes[2].1 - boxes[2].0;
            assert!((far.x - s.x).abs() < 0.15, "{m:?} is {} wide without its mirrors", far.x);
            for b in &boxes[1..] {
                // (the mirrors are left away)
                let d = (b.0 - lo).abs().max((b.1 - hi).abs());
                assert!(d.x < 0.30 && d.y < 0.15 && d.z < 0.12, "{m:?} from far away: {b:?}");
            }
            assert!(f.lods[0].0.len() < 48000 && f.lods[1].0.len() < 13000 && f.lods[2].0.len() < 3200);
        }
    }
    // people sit where the shapes have their seats
    #[test]
    fn seats_are_where_one_sits() {
        for m in [Make::Cart, Make::Wagon, Make::Carriage, Make::Cab, Make::Bicycle, Make::First, Make::Tourer, Make::Early, Make::OldLorry, Make::OldVan, Make::Round, Make::Hatch, Make::Saloon, Make::Lorry, Make::Bus] {
            for (a, b) in make(m).seats.iter().zip(crate::steer::seats(m)) {
                assert!(a.distance(Vec3::from(*b)) < 0.03, "{m:?}: {a} and {b:?}");
            }
        }
    }
    // every triangle of a body looks out of it, and its net has no holes but the wheel arches
    #[test]
    fn a_body_is_whole_and_looks_outwards() {
        let c = saloon();
        let h = Hull { c: &c };
        let f = |p: Vec3| h.at(p);
        let n = skin(&f, Vec3::new(-1.15, 0.02, -2.5), Vec3::new(1.15, 1.6, 2.5), 0.045);
        let mut wrong = 0;
        for t in &n.t {
            let w = (n.v[t[1] as usize] - n.v[t[0] as usize]).cross(n.v[t[2] as usize] - n.v[t[0] as usize]);
            wrong += (w.dot(n.n[t[0] as usize] + n.n[t[1] as usize] + n.n[t[2] as usize]) < 0.0) as usize;
        }
        println!("{} corners, {} triangles, {wrong} look inwards", n.v.len(), n.t.len());
        assert!(wrong * 500 < n.t.len());
        assert!(Shell::new(n, |_, _| Some(0)).rim(|_| true).is_empty(), "a hole");
    }
}
