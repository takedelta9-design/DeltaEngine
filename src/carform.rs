// What vehicles look like, made out of numbers with the tools of carmesh.rs. Of each kind three shapes: from close by, with seats, a dashboard and seams;
// from across the street; from far away. None of them is one that a maker built: proportions of their time, faces of their own.
use crate::carmesh::*;
use crate::carold;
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
    pub lamp: Vec<(f32, f32)>, // the headlamp: across the corner, up
    pub lamp_way: f32,         // from which side that is seen: 0 from the front
    pub back: Vec<(f32, f32)>,
    pub back_way: f32,
    pub grille: Vec<(f32, f32)>, // seen from the front, right half and left half the same
    pub intake: Vec<(f32, f32)>,
    pub style: Style,
}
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
        let b = x - w - c.side.at(p.y) - c.flare * round;
        let f = c.nose.at(p.y) + c.bow.0 * u.powf(2.4) - s;
        let g = s - c.long + c.tail.at(p.y) + c.bow.1 * u.powf(2.4);
        let body = rmax(rmax(a, b, c.edge.0), rmax(f, g, 0.02), c.edge.1);
        rmax(body, c.low.at(s) - p.y, 0.035)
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
        rmax(rmax(a, b, c.top), rmax(waist - 0.25 - p.y, g, 0.03), 0.05)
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
    let front_seat = c.screen[4] + 0.42;
    let doors: Vec<(Vec<Vec2>, f32)> = c.doors.iter().map(|d| flat(d, 0.05)).collect();
    for (k, d) in c.doors.iter().enumerate().take(2) {
        let s = d.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        for side in 0..2 {
            let x = h.wide(s + 0.02, 0.6) - 0.03;
            o.doors[k * 2 + side] = Door { hinge: Vec3::new(if side == 0 { -x } else { x }, 0.6, l2 - s - 0.01), open: 1.15 };
        }
    }
    let day = flat(&c.day, if c.style == Style::Now { 0.045 } else { 0.03 });
    let lamp = flat(&c.lamp, if c.style == Style::Now { 0.022 } else { 0.012 });
    let back = flat(&c.back, 0.02);
    let grille = flat(&c.grille, 0.02);
    let intake = flat(&c.intake, 0.03);
    // the outlines, each below 0 inside. They are seen from the side, from the front or across a corner
    let g_arch = |p: Vec3| { let s = h.s(p); if p.x.abs() < 0.45 { return 1.0; } [c.axles.0, c.axles.1].iter().map(|a| v2(s - a, (p.y - c.wheel).max(-9.0)).length() - c.wheel - c.arch).fold(f32::MAX, f32::min) };
    let g_day = |p: Vec3| if p.x.abs() < 0.35 { 1.0 } else { poly(v2(h.s(p), p.y), &day.0, day.1) };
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
    let (ls, lc) = c.lamp_way.sin_cos();
    let g_lamp = |p: Vec3| { let s = h.s(p); if s > 1.1 { 1.0 } else { poly(v2(p.x.abs() * lc - s * ls, p.y), &lamp.0, lamp.1) } };
    let (bs, bc) = c.back_way.sin_cos();
    let g_back = |p: Vec3| { let s = c.long - h.s(p); if s > 0.9 { 1.0 } else { poly(v2(p.x.abs() * bc - s * bs, p.y), &back.0, back.1) } };
    let g_grille = |p: Vec3| if h.s(p) > 0.5 || c.grille.is_empty() { 1.0 } else { poly(v2(p.x.abs(), p.y), &grille.0, grille.1) };
    let g_intake = |p: Vec3| if h.s(p) > 0.5 || c.intake.is_empty() { 1.0 } else { poly(v2(p.x.abs(), p.y), &intake.0, intake.1) };
    let g_door = |k: usize, p: Vec3| if p.x.abs() < 0.4 { 1.0 } else { poly(v2(h.s(p), p.y), &doors[k].0, doors[k].1) };
    // bonnet and boot: a line that runs up over the wing and across before the windscreen
    let bonnet_end = c.screen[4] - (c.screen[1] - c.screen[0]) * 1.75 - 0.02;
    let g_bonnet = |p: Vec3| { let s = h.s(p); if p.y < c.deck.at(s) - 0.20 { return 1.0; } let edge = c.plan.at(s) - 0.125 - 0.04 * (1.0 - s / 1.2).max(0.0); rmax(p.x.abs() - edge, (0.13 + 0.10 * (p.x / half) * (p.x / half) - s).max(s - bonnet_end - 0.10 * (p.x / half) * (p.x / half)), 0.08) };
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
        const SEAL: f32 = 0.011;
        const GAP: f32 = 0.0021;
        if lod < 2 {
            net.cut(&g_post, near);
            net.cut(&g_grille, near);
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
            net.cut(&|p| g_bonnet(p) - GAP, near);
            net.cut(&|p| g_bonnet(p) + GAP, near);
        }
        let what = |p: Vec3, n: Vec3| -> Option<u16> {
            if g_arch(p) < 0.0 && n.x.abs() > 0.2 {
                return None;
            }
            let s = h.s(p);
            if n.y < -0.35 && p.y < c.low.at(s) + 0.10 {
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
            if fine && ((0..doors.len()).any(|k| g_door(k, p).abs() < GAP) || g_bonnet(p).abs() < GAP) {
                return Some(K_GAP);
            }
            Some(kind(K_BODY, door))
        };
        let mut shell = Shell::new(net, what);
        shell.thin([15000, 3000, 420][lod], [0.0016, 0.006, 0.03][lod]);
        let q = &mut o.lods[lod];
        let glass = if lod < 2 { M([0.020, 0.024, 0.024], GLASS) } else { M([0.014, 0.016, 0.018], GLASS) };
        shell.put(q, |k| {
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
            inside(q, &h, &shell, &g_door, doors.len().min(2), seat_y, front_seat);
        }
        for (k, w) in o.wheels.iter().enumerate() {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            q.add(&wheel(c.style, c.wheel, c.tyre, lod, side).part(WHEELS + k as u8), Quat::IDENTITY, *w);
        }
    }
    let x = half * 0.42;
    o.helm = (Vec3::new(x, seat_y + 0.40, l2 - front_seat + 0.42), Vec3::new(0.0, 0.42, -1.0).normalize());
    o.seats = vec![Vec3::new(x, seat_y + 0.02, l2 - front_seat - 0.05), Vec3::new(-x, seat_y + 0.02, l2 - front_seat - 0.05), Vec3::new(-x, seat_y + 0.05, l2 - front_seat - 0.87), Vec3::new(x, seat_y + 0.05, l2 - front_seat - 0.87)];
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
    let mut one = Soup::default(); // the left side; the right one is its picture in a mirror
    if fine {
        // the lamp: a dark tub behind the lens, two bowls in it
        let v = &shell.net.v;
        let lens = |k: u16| k & 255 == K_LAMP;
        let deep = |p: Vec3| p + Vec3::new(-0.02 * p.x.signum(), 0.0, -0.075);
        for (t, k) in shell.net.t.iter().zip(&shell.kind).filter(|t| lens(*t.1)) {
            let _ = k;
            let q = t.map(|c| deep(v[c as usize]));
            o.tri(q, M([0.10, 0.10, 0.11], STEEL));
        }
        for [a, b] in shell.rim(lens) {
            let (a, b) = (v[a as usize], v[b as usize]);
            o.quad([a, b, deep(b), deep(a)], M([0.05, 0.05, 0.055], STEEL));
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
            let z = h.ahead(x, y, true) - 0.075;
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
        let q = [v2(-0.26, y - 0.055), v2(0.26, y - 0.055), v2(0.26, y + 0.055), v2(-0.26, y + 0.055)].map(|p| Vec3::new(p.x * k, p.y, z + k * 0.014));
        let (lo, hi) = (Vec3::new(-0.265, y - 0.06, z - 0.02), Vec3::new(0.265, y + 0.06, z + 0.02));
        o.slab(lo + Vec3::Z * k * -0.008, hi + Vec3::Z * k * -0.008, 0.003, BLACK);
        o.quad(q, M([0.66, 0.66, 0.62], PLATE));
    };
    plate(o, py, true);
    plate(o, by, false);
    // mirrors: a shell on a short foot
    let (ms, my) = (c.day[0].0 + 0.20, c.day[0].1 + 0.055);
    let at = Vec3::new(h.wide(ms, my - 0.04) + 0.10, my + 0.045, l2 - ms + 0.03);
    let shape = |p: Vec3| { let q = (p - at) / Vec3::new(1.0 + 0.0, 1.0, 1.0); let back = -0.045 - q.z; rmax(ellipse(q, Vec3::new(0.115, 0.080, 0.085)), back, 0.012) };
    let mut m = Shell::new(skin(&shape, at - Vec3::new(0.0, 0.12, 0.12), at + Vec3::new(0.0, 0.12, 0.12), 0.025), |_, n| Some(if n.z < -0.9 { 1 } else { 0 }));
    let _ = &mut m;
    let mut mirror = Soup::default();
    let net = skin(&|p| shape(p + Vec3::new(at.x, 0.0, 0.0)), Vec3::new(-0.15, at.y - 0.12, at.z - 0.12), Vec3::new(0.15, at.y + 0.12, at.z + 0.12), if fine { 0.022 } else { 0.05 });
    let mut m = Shell::new(net, |_, n| Some(if n.z < -0.9 { 1 } else { 0 }));
    m.thin(if fine { 260 } else { 60 }, 0.01);
    m.put(&mut mirror, |k| Some((if k == 1 { M([0.6, 0.62, 0.64], CHROME) } else if c.style == Style::Now { BODYM } else { SHINY }, DOORS + 1)));
    one.add(&mirror, Quat::IDENTITY, Vec3::new(at.x, 0.0, 0.0));
    let foot = [Vec3::new(at.x - 0.13, my - 0.035, at.z + 0.01), Vec3::new(at.x - 0.03, my + 0.0, at.z)];
    let mut f = Soup::default();
    f.drawn(&foot, &ring(0.028, 0.016, if fine { 8 } else { 4 }), false, BLACK);
    one.0.extend(f.part(DOORS + 1).0);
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
        let e = Vec3::new(-0.45, 0.25, -l2 + 0.09);
        o.turned(e + Vec3::Z * 0.2, e - Vec3::Z * 0.03, &[(0.0, 0.0), (0.0, 0.028), (1.0, 0.028), (1.0, 0.022), (0.4, 0.022), (0.4, 0.0)], 10, M([0.25, 0.25, 0.26], STEEL));
    }
    o.both(&one);
}
fn ellipse(p: Vec3, r: Vec3) -> f32 {
    let (k, m) = ((p / r).length(), (p / (r * r)).length());
    k * (k - 1.0) / m.max(1e-4)
}
// what one sees through the windows
fn inside(o: &mut Soup, h: &Hull, shell: &Shell, g_door: &dyn Fn(usize, Vec3) -> f32, doors: usize, seat: f32, front: f32) {
    let c = h.c;
    let l2 = c.long * 0.5;
    let v = &shell.net.v;
    let n = &shell.net.n;
    let (cloth, trim) = (M([0.035, 0.035, 0.038], HIDE), M([0.028, 0.028, 0.030], PLASTIC));
    let sky = M([0.20, 0.195, 0.185], HIDE);
    // the lining: the shell once more, a little farther in, looking inwards
    for (t, k) in shell.net.t.iter().zip(&shell.kind) {
        let (what, door) = (k & 255, k >> 8);
        if !matches!(what, K_BODY | K_POST | K_SEAL | K_FRIT) {
            continue;
        }
        let p = shell.net.mid(t);
        let s = h.s(p);
        let high = p.y > c.day[0].1 - 0.10;
        if door == 0 && (!high || s < c.screen[4] - 0.9 || p.y < c.deck.at(s) + 0.02) {
            continue;
        }
        let deep = if door > 0 && p.y < c.day[0].1 - 0.02 { 0.075 } else { 0.028 };
        let q = t.map(|c| v[c as usize] - n[c as usize] * deep);
        let m = if p.y > c.day[0].1 + 0.12 { sky } else { trim };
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
            // (the frame lies 5 mm farther out than the door)
            let out = |p: Vec3| p + Vec3::new(0.0, 0.0, 0.0);
            o.quad([out(p), out(q), r, s], if low { BODYM } else { BLACK });
        }
    }
    let _ = g_door;
    // floor, dashboard, seats, wheel
    let w = c.plan.at(front) - 0.10;
    let floor = c.low.at(front) + 0.05;
    let (dash, back) = (l2 - front + 0.62, l2 - c.rear[4] - 0.35);
    o.bx([-w, floor - 0.02, back], [w, floor, dash + 0.35], M([0.02, 0.02, 0.021], HIDE));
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
    let chair = seat_shape(false);
    for k in [-1.0f32, 1.0] {
        o.add(&chair_of(&chair, cloth), Quat::IDENTITY, Vec3::new(x * k, seat - 0.02, l2 - front));
    }
    if c.rear[4] - front > 0.9 && c.doors.len() > 1 {
        let bench = seat_shape(true);
        o.add(&chair_of(&bench, cloth), Quat::IDENTITY, Vec3::new(0.0, seat + 0.01, l2 - front - 0.84));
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
// a seat for one, or a bench for three; the hips are over its origin
fn seat_shape(bench: bool) -> Shell {
    let w = if bench { 0.62 } else { 0.235 };
    let f = move |p: Vec3| {
        let x = if bench { p.x } else { p.x };
        // the cushion is lower in the middle than at its sides
        let u = (x / w).abs().min(1.0);
        let dish = 0.018 * (1.0 - (u * if bench { 2.0 } else { 1.0 } * std::f32::consts::PI * 0.5).cos().abs());
        let base = rbox(p - Vec3::new(0.0, -0.075 + dish, 0.08), Vec3::new(w, 0.085, 0.26), 0.05);
        let t = 0.30f32;
        let q = p - Vec3::new(0.0, 0.0, -0.17);
        let q = Vec3::new(q.x, q.y * t.cos() - q.z * t.sin(), q.z * t.cos() + q.y * t.sin());
        let back = rbox(q - Vec3::new(0.0, 0.27, -dish * 1.4), Vec3::new(w - 0.05 * smooth(0.25, 0.5, q.y), 0.31, 0.065), 0.05);
        let heads = if bench { let x = (p.x.abs() - 0.40).abs(); Vec3::new(x, q.y, q.z) } else { q };
        let head = rbox(heads - Vec3::new(0.0, 0.67, 0.01), Vec3::new(0.125, 0.075, 0.045), 0.04);
        smin(base, back, 0.05).min(head)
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
    let metal = M([0.42, 0.43, 0.44], STEEL);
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
        lamp: vec![(0.300, 0.625), (0.340, 0.585), (0.640, 0.640), (0.640, 0.715), (0.560, 0.735), (0.330, 0.672)],
        lamp_way: 0.62,
        back: vec![(0.34, 0.80), (0.72, 0.80), (0.72, 0.90), (0.62, 0.935), (0.34, 0.915)],
        back_way: 0.45,
        grille: vec![(-0.40, 0.555), (0.40, 0.555), (0.43, 0.625), (0.40, 0.665), (-0.40, 0.665), (-0.43, 0.625)],
        intake: vec![(-0.58, 0.225), (0.58, 0.225), (0.50, 0.335), (-0.50, 0.335)],
        style: Style::Now,
    }
}
pub fn make(m: Make) -> Form {
    carold::make(m).unwrap_or_else(|| car(&saloon()))
}

#[cfg(test)]
mod tests {
    use super::*;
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
