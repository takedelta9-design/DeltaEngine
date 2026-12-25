// The shapes of what came before the cars that are one body: carts and carriages with their horses, and the first forty years of motor cars, which are
// a frame with things on it: a bonnet, a tub or a cabin, mudguards, running boards, lamps on brackets. Tools: carmesh.rs; the rest: carform.rs.
use crate::carform::{Door, Form, Horses, LODS};
use crate::carmesh::*;
use crate::cars::Make;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const BODYM: M = M([1.0; 3], BODY);
const WINGS: M = M([1.0; 3], SECOND);
const BLACK: M = M([0.012, 0.012, 0.013], PLASTIC);
const NIGHT: M = M([0.006, 0.006, 0.007], DARK);
const FRAME: M = M([0.018, 0.018, 0.019], IRON);
const TYRE_IRON: M = M([0.075, 0.070, 0.066], IRON);
const RUB: M = M([0.020, 0.020, 0.021], RUBBER);
const NICKEL: M = M([0.74, 0.73, 0.70], CHROME);
const BRASSY: M = M([0.80, 0.56, 0.22], BRASS);
const LEATHER: M = M([0.075, 0.030, 0.016], HIDE);
const BLACK_LEATHER: M = M([0.016, 0.014, 0.013], HIDE);
const CLOTH: M = M([0.028, 0.026, 0.023], CANVAS);
const ASH: M = M([0.21, 0.145, 0.085], WOOD);
const PLANK: M = M([0.17, 0.125, 0.080], WOOD);
const PANE: M = M([0.022, 0.025, 0.024], GLASS);

// ---- wheels: about their own middle, the outside to +x
#[derive(Clone, Copy, PartialEq)]
pub enum Spokes { Wood(usize), Wire, Disc }
pub fn wheel(kind: Spokes, r: f32, tyre: f32, rubber: bool, m: M, lod: usize) -> Soup {
    let mut o = Soup::default();
    let n = [40, 20, 10][lod];
    let half = tyre * 0.5;
    let at = |x: f32| v3(x, 0.0, 0.0);
    // the tyre
    let thick = if rubber { tyre * 0.80 } else { 0.014 };
    if rubber {
        let k = [10, 6, 4][lod];
        let l: Vec<(f32, f32)> = (0..=k).map(|i| { let t = PI * i as f32 / k as f32; (0.5 - 0.5 * t.cos(), r - thick * 0.5 + (t.sin().powf(0.8) - 0.5) * thick) }).collect();
        o.turned(at(-half), at(half), &l, n, RUB);
    } else {
        o.turned(at(-half), at(half), &[(0.0, r - thick), (0.0, r), (1.0, r), (1.0, r - thick)], n, TYRE_IRON);
    }
    // the felloe: wood, or a rim of steel
    let rim = r - thick;
    let deep = match kind { Spokes::Wood(_) => 0.055, _ => 0.030 };
    let hw = half * if rubber { 0.72 } else { 0.92 };
    o.turned(at(-hw), at(hw), &[(0.0, rim), (0.0, rim - deep * 0.85), (0.15, rim - deep), (0.85, rim - deep), (1.0, rim - deep * 0.85), (1.0, rim)], n, m);
    let inner = rim - deep;
    match kind {
        Spokes::Wood(k) => {
            // they stand a little outwards, like a flat bowl
            let (hub, long) = (0.075 * (r / 0.5).sqrt(), 0.17 * (r / 0.5).sqrt());
            for i in 0..k {
                let t = i as f32 / k as f32 * TAU;
                let d = v3(0.0, t.cos(), t.sin());
                let (a, b) = (at(-0.03) + d * hub * 0.8, at(0.0) + d * (inner + 0.004));
                if lod == 2 { o.pipe(&[a, b], 0.017, 3, m) } else { o.turned(a, b, &[(0.0, 0.021), (0.25, 0.022), (0.75, 0.016), (1.0, 0.018)], if lod == 0 { 7 } else { 4 }, m) }
            }
            o.turned(at(-long * 0.55), at(long * 0.55), &[(0.0, 0.0), (0.0, hub * 0.75), (0.25, hub), (0.65, hub), (0.92, hub * 0.62), (0.92, hub * 0.55), (1.0, hub * 0.55), (1.0, 0.0)], [16, 9, 5][lod], m);
            if lod == 0 {
                for x in [0.28f32, 0.62] {
                    o.turned(at((x - 0.5) * long * 1.1 - 0.008), at((x - 0.5) * long * 1.1 + 0.008), &[(0.0, hub), (0.0, hub + 0.005), (1.0, hub + 0.005), (1.0, hub)], 16, TYRE_IRON);
                }
                o.turned(at(long * 0.53), at(long * 0.60), &[(0.0, hub * 0.45), (0.8, hub * 0.42), (1.0, 0.0)], 12, if rubber { BRASSY } else { TYRE_IRON });
            }
        }
        Spokes::Wire => {
            let hub = 0.045;
            if lod == 0 {
                for i in 0..56 {
                    let t = i as f32 / 56.0 * TAU;
                    let side = if i % 2 == 0 { 0.055 } else { -0.045 };
                    let lead = if i / 2 % 2 == 0 { 0.32 } else { -0.32 };
                    let a = at(side) + v3(0.0, (t + lead).cos(), (t + lead).sin()) * hub;
                    let b = at(-0.004 * side.signum()) + v3(0.0, t.cos(), t.sin()) * (inner + 0.003);
                    o.pipe(&[a, b], 0.0026, 3, m);
                }
            } else {
                for i in 0..[0, 18, 8][lod] {
                    let t = i as f32 / [1.0, 18.0, 8.0][lod] * TAU;
                    o.pipe(&[v3(0.0, t.cos(), t.sin()) * hub, v3(0.0, t.cos(), t.sin()) * inner], 0.006, 3, m);
                }
            }
            o.turned(at(-0.07), at(0.085), &[(0.0, 0.0), (0.0, hub), (0.15, hub), (0.2, hub * 0.7), (0.72, hub * 0.7), (0.78, hub * 1.05), (0.92, hub * 0.85), (1.0, hub * 0.4), (1.0, 0.0)], [14, 8, 5][lod], if lod < 2 { NICKEL } else { m });
        }
        Spokes::Disc => {
            o.turned(at(-hw), at(hw + 0.015), &[(0.72, inner + 0.002), (0.50, inner * 0.90), (0.42, inner * 0.72), (0.70, inner * 0.50), (0.74, inner * 0.40)], n, m);
            o.turned(at(0.0), at(hw + 0.035), &[(0.30, inner * 0.42), (0.75, inner * 0.40), (0.95, inner * 0.24), (1.0, 0.0)], [24, 10, 6][lod], NICKEL);
            if lod == 0 {
                for i in 0..12 {
                    let t = i as f32 / 12.0 * TAU;
                    let p = at(hw * 0.02) + v3(0.0, t.cos(), t.sin()) * inner * 0.79;
                    o.turned(p, p + Vec3::X * 0.004, &[(0.0, 0.013), (1.0, 0.013), (1.0, 0.0)], 7, NIGHT);
                }
            }
        }
    }
    o
}
pub fn wheels(o: &mut Form, lod: usize, one: &dyn Fn(usize) -> Soup) {
    for k in 0..4 {
        if o.round[k / 2] <= 0.0 {
            continue;
        }
        let w = one(k / 2);
        let mut s = Soup::default();
        if k % 2 == 0 { s.mirror(&w) } else { s = w }
        let at = o.wheels[k];
        o.lods[lod].add(&s.part(WHEELS + k as u8), Quat::IDENTITY, at);
    }
}
pub fn four(track: f32, r: [f32; 2], z: [f32; 2]) -> [Vec3; 4] {
    [0, 1, 2, 3].map(|k| v3(if k % 2 == 0 { -track } else { track }, r[k / 2], z[k / 2]))
}
// springs of steel leaves between two points, bent downwards
fn leaves(o: &mut Soup, a: Vec3, b: Vec3, sag: f32, lod: usize) {
    if lod == 2 {
        return;
    }
    let n = if lod == 0 { 4 } else { 1 };
    for k in 0..n {
        let f = 1.0 - k as f32 * 0.22;
        let l: Vec<Vec3> = (0..=8).map(|i| { let t = (i as f32 / 8.0 - 0.5) * f + 0.5; a.lerp(b, t) - Vec3::Y * (sag * (1.0 - (2.0 * t - 1.0).powi(2)) + k as f32 * 0.009) }).collect();
        o.drawn(&l, &[v2(0.022, -0.0042), v2(0.022, 0.0042), v2(-0.022, 0.0042), v2(-0.022, -0.0042)], false, FRAME);
    }
}
// a mudguard: a strip bent over the wheel, crowned across, along (z, y)
fn wing(l: &[(f32, f32)], x: f32, wide: f32, crown: f32, skirt: f32, flat: Option<f32>, lod: usize, m: M) -> Soup {
    let fine: Vec<Vec3> = {
        // through the points, softly
        let k = [5, 3, 1][lod];
        let p = |i: i32| { let q = l[i.clamp(0, l.len() as i32 - 1) as usize]; v2(q.0, q.1) };
        let mut o = vec![];
        for i in 0..l.len() as i32 - 1 {
            for s in 0..k {
                let t = s as f32 / k as f32;
                let (a, b, c, d) = (p(i - 1), p(i), p(i + 1), p(i + 2));
                let q = b + (c - a) * 0.5 * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * 0.5 * t * t + ((b - c) * 3.0 + d - a) * 0.5 * t * t * t;
                o.push(v3(x, q.y, q.x));
            }
        }
        let e = l[l.len() - 1];
        o.push(v3(x, e.1, e.0));
        o
    };
    let n = [8, 4, 2][lod];
    // over it and back under it; the outer edge (+x is the left side, drawn from front to back: right of the way is +x) hangs lower
    let over: Vec<Vec2> = (0..=n).map(|i| { let t = i as f32 / n as f32 * 2.0 - 1.0; v2(-t * wide * 0.5, -crown * t * t - skirt * ((-t - 0.75) / 0.25).max(0.0)) }).collect();
    let under = over.iter().rev().map(|p| *p + v2(0.0, -0.007));
    let out: Vec<Vec2> = over.iter().copied().chain(under).collect();
    let mut o = Soup::default();
    o.drawn(&fine, &out.iter().rev().copied().collect::<Vec<_>>(), false, m);
    // where it meets the running board it is as flat as that
    if let Some(end) = flat {
        for p in o.0.iter_mut().flat_map(|t| &mut t.p) {
            let k = (1.0 - (p.z - end).abs() / 0.42).clamp(0.0, 1.0);
            let i = fine.windows(2).position(|w| p.z <= w[0].z && p.z >= w[1].z).map(|i| fine[i].lerp(fine[i + 1], (fine[i].z - p.z) / (fine[i].z - fine[i + 1].z).max(1e-4)).y);
            let mid = i.unwrap_or(l.iter().min_by(|a, b| (a.0 - p.z).abs().total_cmp(&(b.0 - p.z).abs())).unwrap().1);
            p.y += (mid - p.y).max(0.0) * k * k * (3.0 - 2.0 * k) * 0.92;
        }
    }
    o
}
// a round lamp on its foot; way +z
fn lamp(o: &mut Soup, at: Vec3, r: f32, long: f32, m: M, lod: usize) {
    let n = [22, 10, 6][lod];
    let b = at - Vec3::Z * long;
    o.turned(b, at, &[(0.0, 0.0), (0.03, r * 0.35), (0.18, r * 0.70), (0.5, r * 0.94), (0.86, r), (0.86, r * 1.06), (1.0, r * 1.06), (1.0, r * 0.93)], n, m);
    if lod == 0 {
        // the bowl inside, a burner in it, and glass before it
        o.turned(at - Vec3::Z * long * 0.55, at - Vec3::Z * 0.004, &[(0.0, 0.0), (0.0, r * 0.30), (0.4, r * 0.66), (1.0, r * 0.94)], n, M([0.70, 0.70, 0.68], CHROME));
        let p = at - Vec3::Z * long * 0.42;
        o.turned(p, p + Vec3::Z * 0.045, &[(0.0, 0.012), (0.6, 0.016), (1.0, 0.0)], 8, M([0.9, 0.85, 0.72], HEAD));
        o.turned(at - Vec3::Z * 0.004, at + Vec3::Z * 0.010, &[(0.0, r * 0.94), (0.6, r * 0.6), (1.0, 0.0)], n, M([0.9, 0.92, 0.92], LENS));
    } else {
        o.turned(at - Vec3::Z * 0.004, at + Vec3::Z * 0.006, &[(0.0, r * 0.94), (1.0, 0.0)], n, M([0.52, 0.52, 0.48], HEAD));
    }
}
// a body with an outline of its own, parted by the outlines of what is cut into it
pub type G<'a> = &'a dyn Fn(Vec3) -> f32;
pub struct Part<'a> {
    pub f: F<'a>,
    pub lo: Vec3,
    pub hi: Vec3,
    pub cuts: Vec<(G<'a>, f32)>, // and how fine near it
    pub what: &'a dyn Fn(Vec3, Vec3) -> Option<u16>,
}
impl Part<'_> {
    pub fn made(&self, lod: usize, most: [usize; 3]) -> Shell {
        self.woven(lod, most, 0.045)
    }
    // cell: how fine its net is close by
    fn woven(&self, lod: usize, most: [usize; 3], cell: f32) -> Shell {
        let mut n = skin(self.f, self.lo, self.hi, [cell, 0.075, 0.13][lod]);
        for (g, fine) in &self.cuts {
            n.cut(*g, *fine * [1.0, 2.2, 5.0][lod]);
        }
        let mut s = Shell::new(n, |p, n| (self.what)(p, n));
        s.thin(most[lod], [0.0018, 0.006, 0.03][lod]);
        s
    }
}
// where a rim of it is folded inwards, so that sheet metal has an edge
pub fn folded(o: &mut Soup, s: &Shell, which: impl Fn(u16) -> bool, by: f32, m: M, part: impl Fn(Vec3) -> u8) {
    let (v, n) = (&s.net.v, &s.net.n);
    for [a, b] in s.rim(which) {
        let (a, b) = (a as usize, b as usize);
        let mut e = Soup::default();
        e.quad([v[b], v[a], v[a] - n[a] * by, v[b] - n[b] * by], m);
        o.0.extend(e.part(part((v[a] + v[b]) * 0.5)).0);
    }
}
// its inside: the same sheet, a little farther in and looking there
pub fn lined(o: &mut Soup, s: &Shell, which: impl Fn(u16) -> bool, by: f32, m: M, part: impl Fn(u16) -> u8) {
    let (v, n) = (&s.net.v, &s.net.n);
    for (t, k) in s.net.t.iter().zip(&s.kind).filter(|t| which(*t.1)) {
        let q = t.map(|c| v[c as usize] - n[c as usize] * by);
        o.0.push(Tri { p: [q[0], q[2], q[1]], n: [t[0], t[2], t[1]].map(|c| -n[c as usize]), m, part: part(*k), uv: [Vec2::ZERO; 3] });
    }
}
// a bench with buttons and pipes, its hips over the origin
pub fn bench(w: f32, high: f32, m: M, lod: usize) -> Soup {
    let mut o = Soup::default();
    if lod == 2 {
        o.bx([-w, -0.20, -0.22], [w, -0.02, 0.30], m);
        o.bx([-w, -0.02, -0.34], [w, high, -0.20], m);
        return o;
    }
    let f = |p: Vec3| {
        let folds = 0.009 * (p.x * 34.0).cos();
        let seat = rbox(p - v3(0.0, -0.11, 0.05), v3(w, 0.10 + folds, 0.27), 0.06);
        let q = p - v3(0.0, 0.0, -0.20);
        let (c, s) = (0.985, 0.17);
        let q = v3(q.x, q.y * c - q.z * s, q.z * c + q.y * s);
        let back = rbox(q - v3(0.0, high * 0.5 - 0.06, -0.03), v3(w, high * 0.5 + 0.06, 0.075 + folds), 0.06);
        smin(seat, back, 0.03)
    };
    let mut s = Shell::new(skin(&f, v3(-w - 0.05, -0.28, -0.52), v3(w + 0.05, high + 0.12, 0.42), if lod == 0 { 0.04 } else { 0.08 }), |_, _| Some(0));
    s.thin(if lod == 0 { 900 } else { 120 }, 0.004);
    s.put(&mut o, |_| Some((m, STILL)));
    o
}
pub fn helm(o: &mut Soup, r: f32, m: M, lod: usize) {
    let mut s = Soup::default();
    let n = if lod == 0 { 28 } else { 12 };
    let l: Vec<Vec3> = (0..n).map(|i| { let t = i as f32 / n as f32 * TAU; v3(t.cos() * r, t.sin() * r, 0.0) }).collect();
    s.drawn(&l, &ring(0.012, 0.012, if lod == 0 { 7 } else { 4 }), true, m);
    for i in 0..4 {
        let t = i as f32 * FRAC_PI_2 + 0.4;
        s.pipe(&[Vec3::ZERO - Vec3::Z * 0.02, v3(t.cos() * r, t.sin() * r, 0.0)], 0.007, 4, FRAME);
    }
    s.turned(Vec3::Z * -0.04, Vec3::Z * 0.01, &[(0.0, 0.0), (0.0, 0.03), (1.0, 0.03), (1.0, 0.0)], 10, FRAME);
    o.0.extend(s.part(HELM).0);
}
pub fn plate(o: &mut Soup, at: Vec3, front: bool) {
    let k = if front { 1.0 } else { -1.0 };
    let q = [v2(-0.21, -0.055), v2(0.21, -0.055), v2(0.21, 0.055), v2(-0.21, 0.055)].map(|p| at + v3(p.x * k, p.y, k * 0.006));
    o.bx([at.x - 0.215, at.y - 0.06, at.z - 0.004], [at.x + 0.215, at.y + 0.06, at.z + 0.004], BLACK);
    o.quad(q, M([0.55, 0.55, 0.50], PLATE));
}

// ---- motor cars on a frame. z: metres before the middle
struct Old {
    long: f32,
    wheels: (f32, [f32; 2], [f32; 2], f32, Spokes), // track, radius, z, how wide the tyre, spokes
    frame: f32,         // how high its rails lie
    bonnet: [f32; 6],   // from z (radiator) to z (cowl), half as wide there and there, how high there and there
    radiator: (f32, bool), // rounder at the top, of brass
    cowl: f32,          // z where the windscreen stands
    body: Body,
    plan: Line,         // z: half as wide the body is
    waist: f32,
    low: f32,
    back: f32,          // z of its end
    screen: (f32, f32, f32), // from, to height; how far it leans back
    seats: Vec<f32>,    // z of the benches
    seat: f32,          // how high hips are
    doors: Vec<(f32, f32)>, // z from, to
    wings: [Vec<(f32, f32)>; 2],
    crown: f32,
    lamp: (Vec3, f32),
}
#[derive(PartialEq, Clone, Copy)]
enum Body { Open, Closed, Boxed, Flat }

fn old(c: &Old, paint_wheels: M) -> Form {
    let (track, round, z, tyre, spokes) = c.wheels;
    let mut o = Form { round, wheels: four(track, round, z), ..Default::default() };
    let half = c.plan.at(c.seats[0]);
    let roof = c.screen.1 + 0.06;
    let end = if c.body == Body::Flat { c.seats[0] - 0.60 } else if c.body == Body::Boxed { c.seats[0] - 0.58 } else { c.back };
    for lod in 0..LODS {
        let mut q = Soup::default();
        let metal = if c.radiator.1 { BRASSY } else { NICKEL };
        // ---- frame, axles, springs, running boards
        let mut one = Soup::default();
        let nose = c.bonnet[0] + 0.06;
        one.bx([0.36, c.frame - 0.05, -c.long * 0.5 + 0.12], [0.41, c.frame + 0.05, nose + 0.20], FRAME);
        let y = round;
        for k in 0..2 {
            let s = c.frame - 0.02;
            leaves(&mut one, v3(0.47, s - 0.03, z[k] + 0.44), v3(0.47, s - 0.03, z[k] - 0.44), (s - 0.03 - y[k]).clamp(0.03, 0.12), lod);
        }
        let mut board = Soup::default();
        if !c.wings[0].is_empty() {
            let (a, b) = (c.wings[0].last().unwrap(), c.wings[1][0]);
            board.slab(v3(half * 0.90, a.1 - 0.012, b.0 - 0.02), v3(track + 0.12, a.1 + 0.014, a.0 + 0.02), 0.006, FRAME);
            if lod == 0 {
                for i in 0..7 {
                    let x = half * 0.90 + 0.02 + i as f32 * (track + 0.09 - half * 0.90) / 7.0;
                    board.bx([x, a.1 + 0.013, b.0], [x + 0.008, a.1 + 0.018, a.0], RUB);
                }
            }
            for (k, w) in c.wings.iter().enumerate() {
                one.0.extend(wing(w, track + 0.01, tyre + if c.crown > 0.05 { 0.16 } else { 0.10 }, c.crown, if k == 0 { c.crown * 0.8 } else { c.crown * 0.5 }, Some(if k == 0 { w.last().unwrap().0 } else { w[0].0 }), lod, WINGS).0);
                // the sheet between wing and frame
                if k == 0 && lod < 2 {
                    let e = w.last().unwrap();
                    let m = w[w.len() - 2];
                    one.quad([v3(track - 0.05, m.1, m.0), v3(track - 0.05, e.1, e.0), v3(0.42, e.1, e.0), v3(0.42, m.1 - 0.05, m.0)], WINGS);
                    one.quad([v3(0.42, m.1 - 0.05, m.0), v3(0.42, e.1, e.0), v3(track - 0.05, e.1, e.0), v3(track - 0.05, m.1, m.0)], WINGS);
                }
            }
        }
        one.0.extend(board.0);
        // lamps before the radiator, small ones by the windscreen
        lamp(&mut one, c.lamp.0, c.lamp.1, c.lamp.1 * 1.5, metal, lod);
        if lod < 2 {
            one.pipe(&[c.lamp.0 - v3(0.0, c.lamp.1, c.lamp.1 * 0.7), v3(c.lamp.0.x - 0.10, c.frame + 0.06, c.bonnet[0] - 0.02)], 0.012, 5, FRAME);
            let s = v3(half + 0.05, c.waist + 0.02, c.cowl + 0.03);
            lamp(&mut one, s, 0.045, 0.10, metal, lod.max(1));
            one.pipe(&[s - v3(0.0, 0.02, 0.05), s - v3(0.08, 0.07, 0.05)], 0.007, 4, FRAME);
        }
        // a tail lamp each side (law books came to it late: one would do)
        let tl = v3(half * 0.62, c.frame + if c.body == Body::Flat { 0.05 } else { 0.13 }, if c.body == Body::Boxed { c.back } else { c.back - 0.02 });
        one.turned(tl, tl - Vec3::Z * 0.05, &[(0.0, 0.035), (0.8, 0.035), (0.8, 0.028), (1.0, 0.0)], if lod == 0 { 12 } else { 6 }, M([0.30, 0.010, 0.008], TAIL));
        q.both(&one);
        for k in 0..2 {
            if lod < 2 { q.pipe(&[v3(-track, round[k], z[k]), v3(track, round[k], z[k])], 0.027, 6, FRAME) }
        }
        if lod < 2 {
            q.turned(v3(0.0, round[1], z[1] + 0.13), v3(0.0, round[1], z[1] - 0.13), &[(0.0, 0.03), (0.2, 0.10), (0.5, 0.135), (0.8, 0.10), (1.0, 0.0)], 12, FRAME);
            q.bx([-0.30, c.frame - 0.10, c.bonnet[1] - 0.45], [0.30, c.frame + 0.02, c.bonnet[0] - 0.05], NIGHT);
        }
        // ---- bonnet, radiator
        let [z0, z1, w0, w1, h0, h1] = c.bonnet;
        let bon = |p: Vec3| {
            let t = ((z0 - p.z) / (z0 - z1)).clamp(-0.1, 1.1);
            let (w, h) = (w0 + (w1 - w0) * t, h0 + (h1 - h0) * t);
            let r = 0.05 + c.radiator.0;
            let u = (p.x.abs() / w).min(1.0);
            rmax(p.x.abs() - w, rmax(p.y - h + 0.05 * u * u, c.frame + 0.02 - p.y, 0.01), r).max((p.z - z0 + 0.03).max(z1 - 0.08 - p.z))
        };
        let seam = |p: Vec3| if p.x.abs() > 0.03 { 1.0 } else { p.x.abs() - 0.0025 };
        let side = |p: Vec3| if p.y < h0 - 0.10 { ((p.y - c.frame - 0.06).abs() - 0.0025).max(-1.0) } else { 1.0 };
        // slits that let the warm air out
        let slits = |p: Vec3| {
            let t = (z0 - p.z) / (z0 - z1);
            if p.x.abs() < w0 * 0.8 || !(0.25..0.90).contains(&t) { return 1.0; }
            let s = (p.z / 0.045).rem_euclid(1.0) * 0.045 - 0.0225;
            (s.abs() - 0.006).max((p.y - (c.frame + h0) * 0.52).abs() - (h0 - c.frame) * 0.20)
        };
        let mut cuts: Vec<(G, f32)> = vec![];
        if lod == 0 {
            cuts.extend([(&seam as G, 0.02), (&side as G, 0.02), (&slits as G, 0.012)]);
        }
        let b = Part { f: &bon, lo: v3(-w1 - 0.1, c.frame - 0.05, z1 - 0.14), hi: v3(w1 + 0.1, h1.max(h0) + 0.1, z0 + 0.1), cuts, what: &|p, _| Some(if lod == 0 && (seam(p) < 0.0 || side(p) < 0.0 || slits(p) < 0.0) { 1 } else { 0 }) };
        b.made(lod, [2600, 260, 60]).put(&mut q, |k| Some((if k == 1 { NIGHT } else { BODYM }, STILL)));
        let shell = |p: Vec3| {
            let r = 0.05 + c.radiator.0;
            let d = rmax(p.x.abs() - w0 - 0.012, rmax(p.y - h0 - 0.020 + 0.05 * (p.x / w0).powi(2), c.frame - 0.04 - p.y, 0.01), r);
            rmax(d, (p.z - z0 - 0.035).abs() - 0.055, 0.012)
        };
        let core = |p: Vec3| {
            let r = 0.03 + c.radiator.0;
            if p.z < z0 { return 1.0; }
            rmax(p.x.abs() - w0 + 0.030, rmax(p.y - h0 + 0.065 + 0.05 * (p.x / w0).powi(2), c.frame + 0.03 - p.y, 0.02), r)
        };
        let r = Part { f: &shell, lo: v3(-w0 - 0.1, c.frame - 0.1, z0 - 0.09), hi: v3(w0 + 0.1, h0 + 0.12, z0 + 0.16), cuts: vec![(&core, 0.02)], what: &|p, _| Some((core(p) < 0.0) as u16) };
        let mut rs = r.woven(lod, [1800, 160, 40], 0.022);
        // (the core lies deeper than its shell)
        if lod == 0 {
            let deep: Vec<bool> = { let mut d = vec![true; rs.net.v.len()]; rs.net.t.iter().zip(&rs.kind).filter(|t| *t.1 == 0).for_each(|t| t.0.iter().for_each(|c| d[*c as usize] = false)); d };
            rs.net.v.iter_mut().zip(&deep).filter(|v| *v.1).for_each(|v| v.0.z -= 0.022);
        }
        rs.put(&mut q, |k| Some((if k == 1 { M([0.018, 0.018, 0.019], MESH) } else { metal }, STILL)));
        let cap = v3(0.0, h0 + 0.018, z0 + 0.03);
        q.turned(cap, cap + Vec3::Y * 0.05, &[(0.0, 0.026), (0.5, 0.026), (0.55, 0.036), (0.85, 0.036), (1.0, 0.0)], [14, 8, 4][lod], metal);
        if lod == 0 {
            // the crank
            let k = v3(0.0, c.frame - 0.02, z0 + 0.09);
            q.pipe(&[k - Vec3::Z * 0.1, k + Vec3::Z * 0.07, k + v3(0.0, -0.13, 0.07), k + v3(0.0, -0.13, 0.17)], 0.010, 6, FRAME);
        }
        // ---- the body
        let closed = matches!(c.body, Body::Closed | Body::Boxed | Body::Flat);
        let bent = |p: Vec3| c.plan.at(p.z) - if closed { 0.055 * ((p.y - c.waist) / (roof - c.waist)).max(0.0) } else { 0.0 } - 0.05 * ((c.waist - 0.28 - p.y) / 0.4).max(0.0).powi(2);
        let top = |p: Vec3| {
            let u = p.x / half;
            if closed {
                let round = if c.body == Body::Closed { 0.10 * ((c.seats[0] - 0.35 - p.z) / (c.seats[0] - 0.35 - end)).max(0.0).powf(2.5) } else { 0.0 };
                roof - 0.05 * u * u - round
            } else {
                // the edge of an open one dips where the doors are
                c.waist + 0.035 * (((c.seats[0] - p.z) / 0.55).sin().abs()) - 0.0
            }
        };
        let cowl = |p: Vec3| { let t = ((z1 - p.z) / (z1 - c.cowl)).clamp(0.0, 1.0); h1 + (c.waist + 0.01 - h1) * t * t * (3.0 - 2.0 * t) };
        let tub = |p: Vec3| {
            // before the windscreen it narrows down to the bonnet
            let t = ((z1 - p.z) / (z1 - c.cowl)).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            let w = (w1 + 0.003 + (bent(p) - w1) * s).max(0.1);
            let u = p.x / w;
            let y = if p.z > c.cowl { cowl(p) + 0.003 - 0.05 * u * u } else { top(p) };
            let lean = if p.y > c.waist && closed { c.screen.2 * (p.y - c.waist) } else { 0.0 };
            let front = if p.y > c.waist + 0.005 { p.z - (c.cowl - lean) } else { p.z - z1 - 0.10 };
            let e = if closed { 0.10 } else { 0.03 };
            let e = e + (0.05 + c.radiator.0 - e) * (1.0 - s);
            let sweep = 0.10 * (p.x / half).abs().powf(2.5) + if c.body == Body::Closed { 0.10 * ((p.y - c.waist) / (roof - c.waist)).max(0.0).powi(2) } else { 0.04 * ((p.y - c.low) / (c.waist - c.low)) };
            let d = rmax(rmax(p.x.abs() - w, p.y - y, e), rmax(end + sweep - p.z, c.low - p.y, 0.05), if closed { 0.12 } else { 0.09 });
            rmax(d, front, if closed && p.y > c.waist + 0.03 { 0.05 } else { 0.02 })
        };
        let door = |k: usize, p: Vec3| {
            let Some(d) = c.doors.get(k) else { return 1.0 };
            if p.x.abs() < 0.3 { return 1.0; }
            let hi = if closed { roof - 0.10 } else { c.waist + 0.5 };
            rmax((p.z - (d.0 + d.1) * 0.5).abs() - (d.0 - d.1).abs() * 0.5, (p.y - (c.low + 0.05 + hi) * 0.5).abs() - (hi - c.low - 0.05) * 0.5, 0.04)
        };
        let panes: Vec<(f32, f32)> = if closed { c.doors.iter().map(|d| (d.0.max(d.1) - 0.055, d.0.min(d.1) + 0.05)).chain(if c.body == Body::Closed { Some((c.doors.last().unwrap().0.min(c.doors.last().unwrap().1) - 0.06, end + 0.42)) } else { None }).filter(|p| p.0 - p.1 > 0.14).collect() } else { vec![] };
        let pane = |p: Vec3| {
            if p.x.abs() < 0.3 { return 1.0; }
            panes.iter().map(|w| rmax((p.z - (w.0 + w.1) * 0.5).abs() - (w.0 - w.1) * 0.5, (p.y - (c.waist + 0.06 + roof - 0.15) * 0.5).abs() - (roof - 0.15 - c.waist - 0.06) * 0.5, 0.045)).fold(1.0, f32::min)
        };
        let screen = |p: Vec3| if !closed || p.z < c.cowl - 0.25 { 1.0 } else { rmax(p.x.abs() - half + 0.13, (p.y - (c.waist + 0.075 + roof - 0.13) * 0.5).abs() - (roof - 0.13 - c.waist - 0.075) * 0.5, 0.04) };
        let rear = |p: Vec3| if !closed || p.z > end + 0.35 { 1.0 } else { rmax(p.x.abs() - 0.27, (p.y - (c.waist + roof) * 0.5 - 0.03).abs() - 0.10, 0.05) };
        // an open one: all of its top but a rim
        let hole = |p: Vec3| if closed || p.y < c.waist - 0.10 { 1.0 } else { rmax(p.x.abs() - c.plan.at(p.z) + 0.035, (p.z - c.cowl + 0.04).max(end + 0.04 + 0.10 * (p.x / half).abs().powf(2.5) - p.z), 0.05) };
        const GAP: f32 = 0.0025;
        let gaps: Vec<Box<dyn Fn(Vec3) -> f32>> = (0..c.doors.len()).flat_map(|k| [GAP, -GAP].map(|e| { let door = &door; Box::new(move |p: Vec3| door(k, p) + e) as Box<dyn Fn(Vec3) -> f32> })).collect();
        let edge = |p: Vec3| pane(p) - 0.012;
        // (it is cut off where the bonnet begins, which goes on under it)
        let nose = |p: Vec3| z1 - p.z;
        let cloth = |p: Vec3| if closed { top(v3(0.0, p.y, p.z)) - 0.095 - p.y } else { 1.0 };
        let mut cuts: Vec<(G, f32)> = vec![(&pane, 0.022), (&screen, 0.03), (&rear, 0.03), (&cloth, 0.03), (&hole, 0.03), (&nose, 0.03)];
        if lod == 0 {
            gaps.iter().for_each(|g| cuts.push((&**g, 0.022)));
            cuts.push((&edge, 0.022));
        }
        let what = |p: Vec3, n: Vec3| -> Option<u16> {
            if hole(p) < 0.0 || nose(p) < 0.0 { return None; }
            if n.y < -0.6 && p.y < c.low + 0.05 { return Some(6); }
            let k = (0..c.doors.len().min(2)).find(|k| lod == 0 && door(*k, p) < 0.0).map_or(0, |k| (k * 2 + 1 + (p.x > 0.0) as usize) as u16) << 8;
            if pane(p) < 0.0 { return Some(2 | k); }
            if screen(p) < 0.0 { return Some(3); }
            if rear(p) < 0.0 { return Some(4); }
            if lod == 0 && (0..c.doors.len()).any(|k| door(k, p).abs() < GAP) { return Some(1); }
            if lod == 0 && edge(p) < 0.0 { return Some(5 | k); }
            // the top of a closed one was cloth for a long while
            if closed && cloth(p) < 0.0 { return Some(7); }
            Some(k)
        };
        let t = Part { f: &tub, lo: v3(-half - 0.15, c.low - 0.08, end - 0.10), hi: v3(half + 0.15, roof + 0.12, z1 + 0.18), cuts, what: &what };
        let s = t.made(lod, [8000, 1100, 200]);
        let part = |k: u16| if k >> 8 > 0 { DOORS + (k >> 8) as u8 - 1 } else { STILL };
        s.put(&mut q, |k| Some((match k & 255 { 0 => BODYM, 1 | 6 => NIGHT, 2..=4 => if lod == 0 { PANE } else { M([0.014, 0.016, 0.017], GLASS) }, 5 => BLACK, _ => if c.body == Body::Closed { M([0.016, 0.016, 0.016], CANVAS) } else { WINGS } }, part(k))));
        if lod == 0 {
            lined(&mut q, &s, |k| matches!(k & 255, 0 | 5 | 7) , 0.025, if closed { M([0.13, 0.10, 0.07], HIDE) } else { LEATHER }, part);
            folded(&mut q, &s, |k| k >> 8 == 0, 0.024, BODYM, |_| STILL);
            for d in 1..=4u16 {
                folded(&mut q, &s, |k| k >> 8 == d, 0.024, BODYM, |_| DOORS + d as u8 - 1);
            }
        } else if !closed {
            lined(&mut q, &s, |k| k & 255 == 0, 0.02, LEATHER, |_| STILL);
        }
        if !closed {
            // the edge of the tub is rolled leather
            let v = &s.net.v;
            for [a, b] in s.rim(|_| true) {
                let (a, b) = (v[a as usize], v[b as usize]);
                if a.y > c.waist - 0.1 && a.z < c.cowl && b.y > c.waist - 0.1 && a.distance(b) > 0.004 && lod < 2 {
                    q.pipe(&[a, b], 0.016, 5, BLACK_LEATHER);
                }
            }
            // the windscreen in its frame, upright
            let (y0, y1, lean) = c.screen;
            let at = |x: f32, y: f32| v3(x, y, c.cowl + 0.02 - lean * (y - y0));
            let w = half - 0.09;
            let l = [at(-w, y0), at(-w, y1), at(w, y1), at(w, y0)];
            for k in 0..4 { q.pipe(&[l[k], l[(k + 1) % 4]], 0.011, if lod == 0 { 6 } else { 3 }, metal) }
            q.pipe(&[at(-w, (y0 + y1) * 0.5), at(w, (y0 + y1) * 0.5)], 0.007, 4, metal);
            if lod == 0 { q.quad([l[0], l[3], l[2], l[1]], PANE) }
            // the hood, folded down behind
            let h = v3(0.0, c.waist + 0.10, end - 0.03);
            let f = |p: Vec3| { let q = p - h; let x = q.x.abs(); let z = q.z - 0.36 * ((x - half + 0.16).max(0.0) / 0.16).powi(2); rbox(v3(x, q.y + 0.018 * ((q.y * 60.0).sin()), z), v3(half + 0.02, 0.085, 0.13), 0.06) };
            let mut s = Shell::new(skin(&f, h - v3(half + 0.1, 0.15, 0.25), h + v3(half + 0.1, 0.16, 0.62), [0.035, 0.08, 0.13][lod]), |_, _| Some(0));
            s.thin([1800, 160, 40][lod], [0.002, 0.005, 0.005][lod]);
            s.put(&mut q, |_| Some((CLOTH, STILL)));
        }
        // what is behind the cab
        if c.body == Body::Boxed {
            let f = |p: Vec3| { let r = roof + 0.10; rmax(rmax(p.x.abs() - half - 0.02, p.y - r + 0.06 * (p.x / half).powi(2), 0.09), rmax((p.z - (end + c.back) * 0.5).abs() - (end - c.back) * 0.5, c.low - p.y, 0.02), 0.03) };
            let halves = |p: Vec3| if p.z > c.back + 0.1 { 1.0 } else { p.x.abs() - 0.003 };
            let arch = |p: Vec3| if p.x.abs() < 0.45 { 1.0 } else { v2(p.z - z[1], p.y - round[1]).length() - round[1] - 0.10 };
            let panel = |p: Vec3| if p.x.abs() < half * 0.8 { 1.0 } else { rmax((p.z - (end + c.back) * 0.5).abs() - (end - c.back) * 0.5 + 0.13, (p.y - (c.low + roof) * 0.5 - 0.04).abs() - (roof - c.low) * 0.5 + 0.12, 0.02).abs() - 0.006 };
            let cuts: Vec<(G, f32)> = if lod == 0 { vec![(&halves, 0.03), (&panel, 0.02), (&arch, 0.03)] } else { vec![(&arch, 0.05)] };
            let b = Part { f: &f, lo: v3(-half - 0.12, c.low - 0.08, c.back - 0.08), hi: v3(half + 0.12, roof + 0.2, end + 0.08), cuts, what: &|p, n| if arch(p) < 0.0 { None } else { Some(if lod == 0 && (halves(p) < 0.0 || panel(p) < 0.0) { 1 } else if n.y < -0.6 { 2 } else { 0 }) } };
            b.made(lod, [2200, 260, 60]).put(&mut q, |k| Some((if k == 1 { WINGS } else if k == 2 { NIGHT } else { BODYM }, STILL)));
        }
        if c.body == Body::Flat {
            bed(&mut q, half + 0.12, c.frame + 0.13, end - 0.04, c.back, 0.42, lod);
        }
        // ---- inside
        if lod < 2 {
            // (as wide as the body is there)
            for i in 0..8 {
                let z = |i: i32| end + 0.08 + (c.cowl - 0.02 - end) * i as f32 / 8.0;
                let w = c.plan.at(z(i)).min(c.plan.at(z(i + 1))).min(half) - 0.07;
                q.bx([-w, c.low + 0.02, z(i)], [w, c.low + 0.05, z(i + 1)], M([0.03, 0.022, 0.016], WOOD));
            }
            for z in &c.seats {
                q.add(&bench(half - 0.09, 0.52, if closed { M([0.11, 0.085, 0.06], HIDE) } else { LEATHER }, lod), Quat::IDENTITY, v3(0.0, c.seat, *z));
            }
            let w = c.plan.at(c.cowl + 0.06).min(half) - 0.075;
            q.bx([-w, c.waist - 0.20, c.cowl + 0.01], [w, c.waist - 0.055, c.cowl + 0.045], M([0.12, 0.055, 0.025], WOOD));
            if lod == 0 {
                for x in [0.0f32, 0.16, -0.16] {
                    let p = v3(x + 0.12, c.waist - 0.11, c.cowl + 0.022);
                    q.turned(p, p - Vec3::Z * 0.015, &[(0.0, 0.045), (0.8, 0.045), (0.9, 0.036)], 14, metal);
                    q.turned(p, p - Vec3::Z * 0.009, &[(0.9, 0.037), (1.0, 0.0)], 14, M([0.30, 0.29, 0.25], DIAL));
                }
                // levers by the driver's side
                q.pipe(&[v3(0.02, c.low + 0.05, c.seats[0] + 0.45), v3(0.03, c.seat + 0.20, c.seats[0] + 0.38)], 0.009, 5, NICKEL);
            }
        }
        let x = half * 0.46;
        o.helm = (v3(x, c.seat + 0.40, c.seats[0] + 0.40), v3(0.0, 0.80, -0.62).normalize());
        if lod < 2 {
            helm(&mut q, 0.21, M([0.06, 0.026, 0.012], WOOD), lod);
            q.pipe(&[o.helm.0, o.helm.0 - o.helm.1 * 0.62], 0.016, 6, FRAME);
        }
        if lod == 0 {
            plate(&mut q, v3(0.0, c.frame - 0.05, z0 + 0.12), true);
            plate(&mut q, v3(0.0, c.frame + 0.12, if c.body == Body::Flat { c.back - 0.02 } else { c.back - 0.03 }), false);
            // a spare wheel at the back
            if matches!(c.body, Body::Open | Body::Closed) && c.wheels.4 != Spokes::Wood(10) {
                let s = wheel(spokes, round[1], tyre, true, paint_wheels, 1);
                q.add(&s, Quat::from_rotation_y(FRAC_PI_2), v3(0.0, c.frame + 0.42, c.back - 0.13));
            }
        }
        // bumpers of the thirties: two thin bars
        if c.crown > 0.05 && lod < 2 {
            for (z, k) in [(z0 + 0.26, 1.0f32), (c.back - 0.24, -1.0)] {
                let l: Vec<Vec3> = (0..=8).map(|i| { let t = i as f32 / 4.0 - 1.0; v3(t * (track + 0.12), c.frame - 0.04, z - k * 0.10 * t * t) }).collect();
                q.drawn(&l, &[v2(0.008, -0.035), v2(0.008, 0.035), v2(-0.008, 0.035), v2(-0.008, -0.035)], false, NICKEL);
                for s in [-0.38f32, 0.38] { q.pipe(&[v3(s, c.frame - 0.03, z - k * 0.24), v3(s, c.frame - 0.04, z - k * 0.01)], 0.013, 5, FRAME) }
            }
        }
        o.lods[lod] = q;
        wheels(&mut o, lod, &|k| wheel(spokes, round[k], tyre, true, paint_wheels, lod));
    }
    for (k, d) in c.doors.iter().enumerate().take(2) {
        for s in 0..2 {
            // (theirs open from the front: the hinge is behind)
            o.doors[k * 2 + s] = Door { hinge: v3(if s == 0 { -1.0 } else { 1.0 } * (c.plan.at(d.0) - 0.02), 0.6, d.0), open: if d.0 > d.1 { 1.15 } else { -1.15 } };
        }
    }
    let x = half * 0.46;
    o.seats = c.seats.iter().enumerate().flat_map(|(k, z)| if k == 0 { [v3(x, c.seat, *z), v3(-x, c.seat, *z)] } else { [v3(-x, c.seat, *z), v3(x, c.seat, *z)] }).collect();
    o.heads = vec![c.lamp.0];
    o.size = v3(half.max(track + 0.1), roof, c.long * 0.5);
    o
}
// a loading floor of planks with low sides
fn bed(o: &mut Soup, w: f32, y: f32, z1: f32, z0: f32, high: f32, lod: usize) {
    let n = [9, 1, 1][lod];
    for i in 0..n {
        let a = -w + 2.0 * w * i as f32 / n as f32;
        o.bx([a + 0.003, y - 0.035, z0], [a + 2.0 * w / n as f32 - 0.003, y, z1], PLANK);
    }
    let rows = [3, 1, 1][lod];
    for i in 0..rows {
        let (a, b) = (y + high * i as f32 / rows as f32 + 0.004, y + high * (i + 1) as f32 / rows as f32 - 0.004);
        for s in [-1.0f32, 1.0] {
            o.bx([s * w - 0.014, a, z0], [s * w + 0.014, b, z1], BODYM);
        }
        o.bx([-w, a, z0 - 0.014], [w, b, z0 + 0.014], BODYM);
        o.bx([-w, a, z1 - 0.014], [w, b, z1 + 0.014], BODYM);
    }
    if lod < 2 {
        let k = ((z1 - z0) / 0.8).round() as i32;
        for i in 0..=k {
            let z = z0 + 0.03 + (z1 - z0 - 0.06) * i as f32 / k as f32;
            for s in [-1.0f32, 1.0] {
                o.bx([s * (w + 0.02) - 0.012, y - 0.05, z - 0.025], [s * (w + 0.02) + 0.012, y + high, z + 0.025], FRAME);
            }
        }
        for z in [z0 + (z1 - z0) * 0.2, z0 + (z1 - z0) * 0.5, z0 + (z1 - z0) * 0.8] {
            o.bx([-w, y - 0.11, z - 0.04], [w, y - 0.035, z + 0.04], ASH);
        }
    }
}

// ---- the kinds
pub fn first() -> Form {
    // 1899: a carriage without a horse, the engine under a short bonnet
    old(&Old {
        long: 3.15, wheels: (0.60, [0.40, 0.40], [0.98, -0.98], 0.075, Spokes::Wood(12)), frame: 0.60,
        bonnet: [1.02, 0.42, 0.27, 0.31, 0.98, 1.04], radiator: (0.02, true), cowl: 0.30, body: Body::Open,
        plan: Line::new(&[(-1.6, 0.52), (-1.25, 0.60), (-0.6, 0.64), (0.0, 0.62), (0.5, 0.46)]),
        waist: 1.10, low: 0.62, back: -1.42, screen: (1.10, 1.62, 0.05), seats: vec![-0.34, -1.05], seat: 0.99, doors: vec![(-0.52, -0.86)],
        wings: [vec![(1.42, 0.72), (1.22, 0.86), (0.98, 0.90), (0.72, 0.82), (0.48, 0.58), (0.36, 0.46)], vec![(-0.36, 0.46), (-0.50, 0.60), (-0.72, 0.84), (-0.98, 0.91), (-1.24, 0.86), (-1.44, 0.72)]],
        crown: 0.012, lamp: (v3(0.40, 0.98, 1.22), 0.095),
    }, M([0.30, 0.20, 0.10], WOOD))
}
pub fn tourer() -> Form {
    old(&Old {
        long: 3.95, wheels: (0.68, [0.385, 0.385], [1.38, -1.32], 0.095, Spokes::Wood(12)), frame: 0.56,
        bonnet: [1.46, 0.62, 0.25, 0.36, 1.02, 1.09], radiator: (0.03, true), cowl: 0.34, body: Body::Open,
        plan: Line::new(&[(-2.0, 0.55), (-1.5, 0.64), (-0.8, 0.68), (0.0, 0.67), (0.4, 0.60), (0.7, 0.46)]),
        waist: 1.16, low: 0.58, back: -1.72, screen: (1.17, 1.68, 0.10), seats: vec![-0.30, -1.18], seat: 0.95, doors: vec![(-0.02, -0.50), (-0.66, -1.06)],
        wings: [vec![(1.88, 0.62), (1.74, 0.80), (1.50, 0.90), (1.24, 0.87), (0.98, 0.70), (0.76, 0.48), (0.62, 0.42)], vec![(-0.72, 0.42), (-0.86, 0.54), (-1.04, 0.78), (-1.32, 0.90), (-1.60, 0.85), (-1.82, 0.62)]],
        crown: 0.018, lamp: (v3(0.42, 0.92, 1.66), 0.105),
    }, M([1.0; 3], BODY))
}
pub fn early() -> Form {
    old(&Old {
        long: 4.15, wheels: (0.69, [0.355, 0.355], [1.42, -1.33], 0.125, Spokes::Disc), frame: 0.50,
        bonnet: [1.52, 0.60, 0.255, 0.42, 1.09, 1.13], radiator: (0.06, false), cowl: 0.42, body: Body::Closed,
        plan: Line::new(&[(-2.0, 0.52), (-1.6, 0.62), (-1.1, 0.69), (-0.4, 0.705), (0.2, 0.68), (0.5, 0.58), (0.7, 0.44)]),
        waist: 1.13, low: 0.44, back: -1.78, screen: (1.16, 1.63, 0.28), seats: vec![-0.24, -1.10], seat: 0.84, doors: vec![(0.22, -0.46), (-0.52, -1.06)],
        wings: [vec![(1.96, 0.42), (1.90, 0.62), (1.72, 0.82), (1.45, 0.89), (1.18, 0.82), (0.88, 0.60), (0.62, 0.40), (0.46, 0.355)], vec![(-0.78, 0.355), (-0.90, 0.46), (-1.06, 0.72), (-1.32, 0.86), (-1.60, 0.80), (-1.80, 0.60), (-1.90, 0.40)]],
        crown: 0.075, lamp: (v3(0.44, 0.90, 1.70), 0.105),
    }, M([1.0; 3], BODY))
}
pub fn oldvan() -> Form {
    old(&Old {
        long: 4.10, wheels: (0.75, [0.365, 0.365], [1.38, -1.32], 0.11, Spokes::Disc), frame: 0.54,
        bonnet: [1.48, 0.62, 0.25, 0.42, 1.08, 1.13], radiator: (0.04, false), cowl: 0.46, body: Body::Boxed,
        plan: Line::new(&[(-2.0, 0.78), (-0.4, 0.78), (0.2, 0.76), (0.5, 0.62), (0.7, 0.44)]),
        waist: 1.18, low: 0.50, back: -1.95, screen: (1.20, 1.76, 0.10), seats: vec![-0.18], seat: 0.92, doors: vec![(0.30, -0.42)],
        wings: [vec![(1.88, 0.50), (1.76, 0.74), (1.50, 0.88), (1.24, 0.85), (0.96, 0.66), (0.70, 0.44), (0.54, 0.38)], vec![(-0.74, 0.38), (-0.88, 0.52), (-1.04, 0.76), (-1.32, 0.87), (-1.60, 0.82), (-1.84, 0.56)]],
        crown: 0.03, lamp: (v3(0.44, 0.92, 1.64), 0.10),
    }, M([1.0; 3], BODY))
}
pub fn oldlorry() -> Form {
    old(&Old {
        long: 6.10, wheels: (0.82, [0.45, 0.47], [2.05, -1.75], 0.17, Spokes::Disc), frame: 0.80,
        bonnet: [2.30, 1.38, 0.32, 0.46, 1.42, 1.48], radiator: (0.03, false), cowl: 1.20, body: Body::Flat,
        plan: Line::new(&[(-3.0, 0.88), (0.6, 0.88), (1.0, 0.84), (1.25, 0.70), (1.5, 0.48)]),
        waist: 1.55, low: 0.82, back: -3.00, screen: (1.58, 2.22, 0.06), seats: vec![0.55], seat: 1.30, doors: vec![(1.04, 0.32)],
        wings: [vec![(2.66, 0.76), (2.52, 0.96), (2.26, 1.05), (1.96, 1.02), (1.68, 0.86), (1.42, 0.62), (1.24, 0.56)], vec![(0.10, 0.56), (0.02, 0.56)]],
        crown: 0.02, lamp: (v3(0.52, 1.18, 2.48), 0.12),
    }, M([0.045, 0.045, 0.047], STEEL))
}

// ---- bicycle
pub fn bicycle() -> Form {
    let r = 0.34;
    let z = [0.53, -0.51];
    let mut o = Form { round: [r; 2], wheels: four(0.0, [r; 2], z), size: v3(0.3, 1.05, 0.9), ..Default::default() };
    for lod in 0..LODS {
        let mut q = Soup::default();
        let n = [8, 5, 3][lod];
        let (hub, crank) = (v3(0.0, r, z[1]), v3(0.0, 0.29, -0.06));
        let (sit, head, low) = (v3(0.0, 0.80, -0.24), v3(0.0, 0.86, 0.36), v3(0.0, 0.70, 0.41));
        let t = |q: &mut Soup, a: Vec3, b: Vec3, r: f32| q.pipe(&[a, b], r, n, BODYM);
        t(&mut q, sit, crank, 0.015);
        t(&mut q, low, crank, 0.017);
        t(&mut q, sit - Vec3::Y * 0.04, head, 0.014);
        t(&mut q, head + v3(0.0, 0.05, -0.02), low - v3(0.0, 0.04, -0.015), 0.019);
        for s in [-0.055f32, 0.055] {
            t(&mut q, crank + Vec3::X * s * 0.4, hub + Vec3::X * s, 0.009);
            t(&mut q, sit + Vec3::X * s * 0.4, hub + Vec3::X * s, 0.008);
        }
        q.pipe(&[sit, v3(0.0, 0.95, -0.29)], 0.012, n, NICKEL);
        // the saddle
        let f = |p: Vec3| { let q = p - v3(0.0, 0.97, -0.27); let w = 0.028 + 0.075 * ((0.06 - q.z) / 0.2).clamp(0.0, 1.0); rbox(q, v3(w, 0.022, 0.135), 0.02) };
        let mut s = Shell::new(skin(&f, v3(-0.16, 0.92, -0.44), v3(0.16, 1.03, -0.1), 0.03), |_, _| Some(0));
        s.thin([200, 60, 16][lod], 0.004);
        s.put(&mut q, |_| Some((LEATHER, STILL)));
        // fork and bars turn with the wheel in front
        let mut b = Soup::default();
        for s in [-0.05f32, 0.05] {
            b.pipe(&[v3(s * 0.5, 0.69, 0.415), v3(s, 0.45, 0.48), v3(s, r, z[0])], 0.010, n, BODYM);
        }
        b.pipe(&[v3(0.0, 0.86, 0.36), v3(0.0, 0.99, 0.32)], 0.012, n, NICKEL);
        for s in [-1.0f32, 1.0] {
            b.pipe(&[v3(0.0, 0.99, 0.32), v3(s * 0.12, 1.01, 0.33), v3(s * 0.25, 1.02, 0.22), v3(s * 0.27, 1.01, 0.10)], 0.010, n, NICKEL);
            b.pipe(&[v3(s * 0.262, 1.014, 0.16), v3(s * 0.27, 1.01, 0.08)], 0.015, n, BLACK_LEATHER);
        }
        if lod < 2 { lamp(&mut b, v3(0.0, 0.90, 0.50), 0.042, 0.08, NICKEL, 1) }
        q.0.extend(b.part(FORE).0);
        if lod < 2 {
            for (k, z) in z.iter().enumerate() {
                let (a, b) = if k == 0 { (0.35f32, 2.6f32) } else { (0.75, 3.5) };
                let l: Vec<Vec3> = (0..=10).map(|i| { let t = a + (b - a) * i as f32 / 10.0; v3(0.0, r + 0.375 * t.sin(), z + 0.375 * t.cos()) }).collect();
                let mut w = Soup::default();
                w.drawn(&l, &[v2(0.026, -0.008), v2(0.0, 0.004), v2(-0.026, -0.008), v2(0.0, 0.0)], false, BODYM);
                q.0.extend(w.part(if k == 0 { FORE } else { STILL }).0);
            }
            q.turned(crank - Vec3::X * 0.045, crank - Vec3::X * 0.042, &[(0.0, 0.0), (0.0, 0.092), (1.0, 0.092), (1.0, 0.0)], 22, NICKEL);
            for s in [-1.0f32, 1.0] {
                q.pipe(&[crank + v3(s * 0.05, 0.0, 0.0), crank + v3(s * 0.065, -0.10 * s, 0.13 * s)], 0.008, 5, NICKEL);
                let p = crank + v3(s * 0.11, -0.10 * s, 0.13 * s);
                q.bx([p.x - 0.045, p.y - 0.011, p.z - 0.035], [p.x + 0.045, p.y + 0.011, p.z + 0.035], RUB);
            }
            for y in [0.092f32, -0.092] { q.pipe(&[crank + v3(-0.044, y, 0.0), hub + v3(-0.044, y * 0.42, 0.0)], 0.0045, 4, FRAME) }
            q.turned(v3(0.0, 0.66, -0.80), v3(0.0, 0.66, -0.83), &[(0.0, 0.03), (0.8, 0.028), (1.0, 0.0)], 10, M([0.35, 0.01, 0.01], TAIL));
        }
        // (both wheels are in the middle: one of each pair is enough)
        let w = wheel(Spokes::Wire, r, 0.034, true, NICKEL, lod);
        for k in [1usize, 3] { q.add(&w.clone().part(WHEELS + k as u8), Quat::IDENTITY, o.wheels[k]) }
        o.lods[lod] = q;
    }
    o.seats = vec![v3(0.0, 0.99, -0.27)];
    o
}

// ---- horses: about the ground under the middle of their body. The legs are parts of their own
fn capsule(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let (d, w) = (b - a, p - a);
    let t = (w.dot(d) / d.length_squared()).clamp(0.0, 1.0);
    (w - d * t).length() - ra - (rb - ra) * t
}
// where the legs hang from the body, and where they bend: fore, hind (z to the front)
pub const LEGS: [[Vec3; 2]; 2] = [[Vec3::new(0.155, 1.02, 0.50), Vec3::new(0.150, 0.55, 0.52)], [Vec3::new(0.155, 1.10, -0.52), Vec3::new(0.145, 0.60, -0.70)]];
// what grows: rows with a middle and a thickness, all lying across `up`
fn grown(s: &mut Soup, l: &[(Vec3, f32)], up: Vec3, n: usize, m: M) {
    let (x, z) = (up.any_orthonormal_vector(), up.cross(up.any_orthonormal_vector()));
    let slope = |k: usize| { let (a, b) = (k.saturating_sub(1), (k + 1).min(l.len() - 1)); (l[b].1 - l[a].1) / l[b].0.distance(l[a].0).max(1e-4) };
    let row = |k: usize, i: usize| { let t = i as f32 / n as f32 * TAU; let d = x * t.cos() + z * t.sin(); (l[k].0 + d * l[k].1, d) };
    for k in 1..l.len() {
        let way = (l[k].0 - l[k - 1].0).normalize_or(up);
        let down = way.dot(up) < 0.0;
        for i in 0..n {
            let q = [(k - 1, i), (k - 1, i + 1), (k, i + 1), (k, i)].map(|(k, i)| { let r = row(k, i); (r.0, (r.1 - way * (slope(k) + r.1.dot(way))).normalize()) });
            let q = if down { [q[3], q[2], q[1], q[0]] } else { q };
            s.sheet(q.map(|q| q.0), q.map(|q| q.1), m);
        }
    }
}
fn horse(lod: usize, coat: M) -> Soup {
    let mut o = Soup::default();
    let dark = M([coat.0[0] * 0.18, coat.0[1] * 0.16, coat.0[2] * 0.16], coat.1);
    let e = |p: Vec3, c: Vec3, r: Vec3| { let w = (p - c) / r; let k = w.length(); k * (k - 1.0) / (w / r).length().max(1e-4) };
    const CREST: [Vec3; 4] = [Vec3::new(0.0, 1.575, 0.36), Vec3::new(0.0, 1.70, 0.58), Vec3::new(0.0, 1.87, 0.80), Vec3::new(0.0, 1.975, 0.96)];
    let trunk = |p: Vec3| {
        let q = v3(p.x.abs(), p.y, p.z);
        // chest, barrel, croup: higher than they are wide
        let mut d = e(p, v3(0.0, 1.19, 0.44), v3(0.250, 0.335, 0.33));
        d = smin(d, e(p, v3(0.0, 1.185, -0.02), v3(0.290, 0.325, 0.58)), 0.16);
        d = smin(d, e(p, v3(0.0, 1.27, -0.52), v3(0.275, 0.290, 0.36)), 0.16);
        d = smin(d, capsule(p, v3(0.0, 1.50, 0.34), v3(0.0, 1.47, 0.08), 0.055, 0.035), 0.16); // the withers
        d = smin(d, capsule(q, v3(0.075, 1.10, 0.68), v3(0.06, 1.24, 0.66), 0.09, 0.09), 0.08); // the breast has two halves
        // shoulders and thighs
        d = smin(d, capsule(q, v3(0.12, 1.36, 0.40), v3(0.150, 1.02, 0.56), 0.10, 0.10), 0.09);
        d = smin(d, capsule(q, v3(0.150, 1.02, 0.54), v3(0.153, 0.97, 0.50), 0.10, 0.092), 0.08);
        d = smin(d, capsule(q, v3(0.13, 1.28, -0.55), v3(0.150, 1.03, -0.50), 0.17, 0.145), 0.10);
        // the neck: deep where it leaves the chest, narrow behind the jaw
        let n = capsule(v3(p.x * 1.5, p.y, p.z), v3(0.0, 1.35, 0.55), v3(0.0, 1.76, 0.96), 0.245, 0.125);
        smin(d, n, 0.13)
    };
    let body = |p: Vec3| {
        let q = v3(p.x.abs(), p.y, p.z);
        let mut d = trunk(p);
        // the skull, the round cheeks, the long nose, the lips; a flat brow
        let mut h = capsule(v3(p.x * 1.10, p.y, p.z), v3(0.0, 1.865, 1.02), v3(0.0, 1.78, 1.13), 0.095, 0.092);
        h = smin(h, e(q, v3(0.052, 1.715, 1.085), v3(0.042, 0.105, 0.085)), 0.05);
        h = smin(h, capsule(p, v3(0.0, 1.76, 1.16), v3(0.0, 1.50, 1.335), 0.080, 0.050), 0.05);
        h = smin(h, e(p, v3(0.0, 1.475, 1.340), v3(0.062, 0.058, 0.062)), 0.05);
        h = smin(h, e(p, v3(0.0, 1.430, 1.315), v3(0.040, 0.030, 0.040)), 0.03);
        h = smin(h, e(q, v3(0.075, 1.815, 1.125), v3(0.028, 0.030, 0.035)), 0.03); // over the eyes
        h = -smin(-h, e(q, v3(0.052, 1.485, 1.385), v3(0.013, 0.018, 0.013)), 0.012); // nostrils
        d = smin(d, h, 0.055);
        // the mane falls to the left
        for w in CREST.windows(2) {
            d = smin(d, capsule(p, w[0], w[1], 0.022, 0.024), 0.03);
            d = smin(d, capsule(v3(p.x * 2.2, p.y, p.z), w[0] + v3(0.13, -0.05, 0.0), w[1] + v3(0.13, -0.05, 0.0), 0.075, 0.080), 0.02);
        }
        d
    };
    let (up, dn) = ((CREST[3] - CREST[0]).normalize(), Vec3::X);
    let across = up.cross(dn);
    let mane = |p: Vec3| {
        let w = p - CREST[0];
        let (a, b) = (w.dot(up), w.dot(across).abs());
        (-0.03..0.80).contains(&a) && if p.x > 0.012 { b < 0.145 + 0.018 * (a * 47.0).sin() } else { b < 0.030 }
    };
    let mut s = Shell::new(skin(&body, v3(-0.5, 0.7, -1.05), v3(0.5, 2.2, 1.55), [0.030, 0.06, 0.12][lod]), |p, _| Some(if p.y < 1.53 && p.z > 1.29 { 1 } else if mane(p) { 1 } else { 0 }));
    s.thin([5200, 900, 130][lod], [0.0022, 0.008, 0.03][lod]);
    s.put(&mut o, |k| Some((if k == 1 { dark } else { coat }, STILL)));
    let tail = [(1.40, -0.76, 0.034), (1.415, -0.86, 0.036), (1.36, -0.94, 0.043), (1.24, -0.985, 0.056), (1.08, -1.01, 0.066), (0.90, -1.02, 0.062), (0.72, -1.01, 0.046), (0.56, -0.995, 0.026), (0.47, -0.985, 0.004)];
    let tail: Vec<(Vec3, f32)> = tail.iter().map(|p| (v3(0.0, p.0, p.1), p.2)).collect();
    grown(&mut o, &tail, v3(0.0, -0.95, -0.3).normalize(), [10, 5, 3][lod], dark);
    for s in [-1.0f32, 1.0] {
        // ears, turned a little outwards, hollow in front
        let a = v3(s * 0.050, 1.935, 0.99);
        if lod < 2 {
            let ear = |q: Vec3| {
                let (t, w) = (q.y / 0.145, q.x - q.y * 0.16);
                let r = 0.030 * (1.0 - t * t).max(0.0).sqrt() * (0.75 + 0.6 * t.clamp(0.0, 1.0) * (1.0 - t));
                ((w * w + q.z * q.z).sqrt() - r).max(-((w * w + (q.z - 0.020).powi(2)).sqrt() - r * 0.80)).max(-0.02 - q.y)
            };
            let mut l = Shell::new(skin(&ear, v3(-0.07, -0.03, -0.05), v3(0.07, 0.16, 0.05), [0.008, 0.013][lod]), |_, _| Some(0));
            l.thin([160, 40][lod], 0.004);
            let mut q = Soup::default();
            l.put(&mut q, |_| Some((coat, STILL)));
            if s < 0.0 { let r = q.clone(); q = Soup::default(); q.mirror(&r); }
            o.add(&q, Quat::IDENTITY, a);
        }
        if lod == 0 {
            let e = v3(s * 0.088, 1.800, 1.130);
            o.turned(e, e + v3(s * 0.018, 0.0, 0.005), &[(0.0, 0.019), (0.6, 0.014), (1.0, 0.0)], 10, BLACK);
        }
    }
    for fore in [true, false] {
        let [hip, knee] = LEGS[!fore as usize];
        let n = [11, 5, 3][lod];
        for left in [false, true] {
            let k = (!fore as u8) * 2 + left as u8;
            let x = if left { 1.0 } else { -1.0 };
            let f = |p: Vec3| v3(p.x * x, p.y, p.z);
            let (mut up, mut low) = (Soup::default(), Soup::default());
            let limb = |s: &mut Soup, l: &[(f32, f32, f32, f32)], m: M| { let l: Vec<(Vec3, f32)> = l.iter().map(|r| (f(v3(r.0, r.1, r.2)), r.3)).collect(); grown(s, &l, Vec3::Y, n, m) };
            if fore {
                limb(&mut up, &[(0.153, 1.04, 0.50, 0.098), (0.153, 0.92, 0.50, 0.088), (0.152, 0.80, 0.505, 0.070), (0.150, 0.66, 0.515, 0.050), (0.150, 0.60, 0.52, 0.047)], coat);
                limb(&mut up, &[(0.150, 0.60, 0.52, 0.047), (knee.x, knee.y, knee.z, 0.050), (0.150, 0.51, 0.52, 0.044)], dark);
                limb(&mut low, &[(0.150, 0.585, 0.522, 0.044), (0.150, 0.535, 0.527, 0.049), (0.150, 0.48, 0.522, 0.039), (0.150, 0.38, 0.518, 0.032), (0.150, 0.24, 0.518, 0.032), (0.150, 0.175, 0.520, 0.041), (0.150, 0.13, 0.542, 0.036), (0.150, 0.085, 0.565, 0.040)], dark);
                hoof(&mut low, f(v3(0.150, 0.0, 0.585)), n);
            } else {
                limb(&mut up, &[(hip.x, 1.14, -0.52, 0.155), (0.155, 1.02, -0.50, 0.150), (0.157, 0.91, -0.515, 0.128), (0.153, 0.80, -0.575, 0.092), (0.148, 0.71, -0.645, 0.060)], coat);
                limb(&mut up, &[(0.148, 0.71, -0.645, 0.060), (0.147, 0.66, -0.685, 0.051), (knee.x, knee.y, knee.z, 0.050), (0.145, 0.56, -0.70, 0.044)], dark);
                limb(&mut low, &[(0.145, 0.655, -0.715, 0.034), (0.145, 0.60, -0.710, 0.049), (0.145, 0.52, -0.700, 0.042), (0.145, 0.40, -0.688, 0.035), (0.145, 0.25, -0.670, 0.035), (0.145, 0.180, -0.660, 0.043), (0.145, 0.13, -0.635, 0.037), (0.145, 0.085, -0.612, 0.040)], dark);
                hoof(&mut low, f(v3(0.145, 0.0, -0.592)), n);
            }
            o.0.extend(up.part(LIMB + k * 2).0);
            o.0.extend(low.part(LIMB + k * 2 + 1).0);
        }
    }
    // ---- harness: collar, girth, back strap, bridle with blinkers
    if lod < 2 {
        let n = if lod == 0 { 26 } else { 11 };
        // out from a middle along a way until it is `by` off the hide
        let onto = |f: &dyn Fn(Vec3) -> f32, c: Vec3, d: Vec3, by: f32| { let mut t = 0.03; for _ in 0..40 { t += (by - f(c + d * t)).clamp(0.0, 0.03) * 0.9; } c + d * t };
        let about = |f: &dyn Fn(Vec3) -> f32, c: Vec3, up: Vec3, by: f32| -> Vec<Vec3> { (0..n).map(|i| { let t = i as f32 / n as f32 * TAU; onto(f, c, Vec3::X * t.sin() + up * t.cos(), by) }).collect() };
        let flat = [v2(-0.005, 0.026), v2(-0.005, -0.026), v2(0.005, -0.026), v2(0.005, 0.026)];
        // the collar leans back against the shoulders
        let lean = v3(0.0, 0.86, -0.51);
        let collar = about(&trunk, v3(0.0, 1.38, 0.66), lean, 0.028);
        o.drawn(&collar, &ring(0.036, 0.044, if lod == 0 { 9 } else { 4 }), true, BLACK_LEATHER);
        let hames: Vec<Vec3> = about(&trunk, v3(0.0, 1.375, 0.685), lean, 0.066);
        o.pipe(&hames[1..n / 2 - 1], 0.010, 5, BRASSY);
        o.pipe(&hames[n / 2 + 2..n], 0.010, 5, BRASSY);
        for z in [0.14f32, -0.34] {
            o.drawn(&about(&trunk, v3(0.0, 1.2, z), Vec3::Y, 0.006), &flat, true, BLACK_LEATHER);
        }
        let back: Vec<Vec3> = [0.30, 0.14, 0.02, -0.10, -0.22, -0.34, -0.45, -0.55, -0.64, -0.72].iter().map(|z| onto(&trunk, v3(0.0, 1.2, *z), Vec3::Y, 0.006)).collect();
        o.drawn(&back, &[v2(0.024, -0.004), v2(0.024, 0.004), v2(-0.024, 0.004), v2(-0.024, -0.004)], false, BLACK_LEATHER);
        o.slab(v3(-0.09, back[1].y - 0.01, 0.09), v3(0.09, back[1].y + 0.045, 0.19), 0.018, BLACK_LEATHER);
        for s in [-1.0f32, 1.0] {
            // the traces run from the collar back to what is pulled
            let side = |y: f32, z: f32| onto(&trunk, v3(0.0, y, z), Vec3::X * s, 0.010);
            o.drawn(&[side(1.22, 0.70) + v3(s * 0.03, 0.0, 0.0), side(1.17, 0.40), side(1.13, 0.10), side(1.10, -0.30), side(1.08, -0.62), v3(s * 0.30, 0.92, -1.20)], &[v2(0.004, -0.020), v2(0.004, 0.020), v2(-0.004, 0.020), v2(-0.004, -0.020)], false, BLACK_LEATHER);
            // the bridle: along the cheek to the bit, blinkers beside the eyes
            let cheek = |y: f32, z: f32| onto(&body, v3(0.0, y, z), Vec3::X * s, 0.004);
            o.drawn(&[cheek(1.90, 1.03), cheek(1.80, 1.075), cheek(1.68, 1.15), cheek(1.56, 1.24), cheek(1.475, 1.30)], &[v2(0.002, -0.010), v2(0.002, 0.010), v2(-0.002, 0.010), v2(-0.002, -0.010)], false, BLACK_LEATHER);
            let b = cheek(1.80, 1.085);
            let (u, w) = (v3(s * 0.030, 0.0, 0.085), v3(0.0, 0.062, 0.0));
            for t in [1.0f32, -1.0] {
                let m = [b - w * 0.8, b + u - w, b + u * 1.06 + w * 0.6, b + w * 0.8].map(|p| p + v3(s * 0.002 * t, 0.0, 0.0));
                o.quad(if (s > 0.0) == (t > 0.0) { [m[1], m[0], m[3], m[2]] } else { m }, BLACK_LEATHER);
            }
            o.turned(cheek(1.475, 1.30), cheek(1.475, 1.30) + v3(s * 0.008, 0.0, 0.0), &[(0.0, 0.0), (0.0, 0.026), (1.0, 0.026), (1.0, 0.0)], 9, BRASSY);
        }
        for (c, up) in [(v3(0.0, 1.60, 1.235), v3(0.0, 0.62, 0.78)), (v3(0.0, 1.85, 1.02), v3(0.0, 0.55, 0.83))] {
            let l = about(&body, c, up, 0.004);
            o.drawn(&l, &[v2(-0.003, 0.010), v2(-0.003, -0.010), v2(0.003, -0.010), v2(0.003, 0.010)], true, BLACK_LEATHER);
        }
    }
    o
}
fn hoof(o: &mut Soup, at: Vec3, n: usize) {
    let m = M([0.035, 0.030, 0.026], IRON);
    grown(o, &[(at, 0.0), (at, 0.066)], Vec3::NEG_Y, n, m);
    grown(o, &[(at, 0.066), (at + v3(0.0, 0.082, -0.026), 0.048), (at + v3(0.0, 0.098, -0.028), 0.036)], Vec3::Y, n, m);
}
const COATS: [[f32; 3]; 4] = [[0.105, 0.045, 0.020], [0.060, 0.028, 0.014], [0.18, 0.085, 0.036], [0.028, 0.022, 0.018]];
// one or two before it, their middle at z, how far apart
fn team(o: &mut Form, lod: usize, pair: bool, z: f32, coat: usize) {
    let h = horse(lod, M(COATS[coat % 4], HAIR));
    let mut q = Soup::default();
    let x = if pair { 0.42 } else { 0.0 };
    if pair {
        q.add(&h, Quat::IDENTITY, v3(-x, 0.0, z));
        q.add(&horse(lod, M(COATS[(coat + 1) % 4], HAIR)), Quat::IDENTITY, v3(x, 0.0, z));
    } else {
        q.add(&h, Quat::IDENTITY, v3(0.0, 0.0, z));
    }
    // what stands still in it turns with the shafts all the same
    q.0.iter_mut().filter(|t| t.part == STILL).for_each(|t| t.part = TEAM);
    o.lods[lod].0.extend(q.0);
    o.horses = Some(Horses { x, z });
}
fn shafts(o: &mut Soup, pair: bool, from: Vec3, z: f32, lod: usize) {
    let mut q = Soup::default();
    let n = [8, 5, 3][lod];
    if pair {
        // a pole between the two, and the swing bars their traces hang on
        q.pipe(&[from, v3(0.0, 0.95, z - 0.2), v3(0.0, 1.05, z + 0.85)], 0.034, n, ASH);
        q.pipe(&[v3(-0.78, from.y + 0.10, from.z + 0.22), v3(0.78, from.y + 0.10, from.z + 0.22)], 0.027, n, ASH);
    } else {
        for s in [-1.0f32, 1.0] {
            q.pipe(&[v3(s * 0.46, from.y, from.z), v3(s * 0.44, 1.02, z - 1.0), v3(s * 0.36, 1.10, z), v3(s * 0.34, 1.13, z + 0.72)], 0.027, n, ASH);
        }
    }
    o.0.extend(q.part(TEAM).0);
}
// from the bits back to where a driver has them, or has laid them down
fn reins(o: &mut Soup, hands: Vec3, z: f32, pair: bool) {
    let x = if pair { 0.42 } else { 0.0 };
    let mut q = Soup::default();
    for s in [-1.0f32, 1.0] {
        let pad = v3(s * x + s * 0.08, 1.59, z + 0.14);
        let a = hands + v3(s * 0.05, 0.03, 0.10);
        let mut l = vec![hands + v3(s * 0.03, 0.0, 0.0), a];
        l.extend((1..5).map(|k| { let t = k as f32 / 5.0; a.lerp(pad, t) - Vec3::Y * (0.05 * 4.0 * t * (1.0 - t)) }));
        l.extend([pad, v3(s * x + s * 0.20, 1.60, z + 0.52), v3(s * x + s * 0.075, 1.475, z + 1.30)]);
        q.pipe(&l, 0.006, 3, BLACK_LEATHER);
    }
    o.0.extend(q.part(TEAM).0);
}
fn lantern(o: &mut Soup, at: Vec3, lod: usize) {
    if lod == 2 { return; }
    o.slab(at - v3(0.055, 0.075, 0.055), at + v3(0.055, 0.075, 0.055), 0.008, M([0.85, 0.75, 0.55], HEAD));
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        o.bx([at.x + x * 0.058 - 0.006, at.y - 0.085, at.z + z * 0.058 - 0.006], [at.x + x * 0.058 + 0.006, at.y + 0.085, at.z + z * 0.058 + 0.006], BRASSY);
    }
    o.slab(at - v3(0.068, 0.10, 0.068), at + v3(0.068, -0.075, 0.068), 0.004, BRASSY);
    o.turned(at + Vec3::Y * 0.075, at + Vec3::Y * 0.175, &[(0.0, 0.085), (0.45, 0.045), (0.5, 0.028), (0.9, 0.028), (1.0, 0.0)], 8, BRASSY);
}
pub fn handcart() -> Form {
    let r = 0.36;
    let mut o = Form { round: [0.0, r], wheels: four(0.44, [0.0, r], [0.0, -0.15]), size: v3(0.5, 0.8, 1.2), ..Default::default() };
    for lod in 0..LODS {
        let mut q = Soup::default();
        bed(&mut q, 0.36, 0.52, 0.45, -0.95, 0.30, lod);
        for s in [-1.0f32, 1.0] {
            q.pipe(&[v3(s * 0.30, 0.47, -0.95), v3(s * 0.30, 0.50, 0.45), v3(s * 0.27, 0.80, 1.12)], 0.021, [7, 4, 3][lod], ASH);
            q.pipe(&[v3(s * 0.29, 0.50, 0.30), v3(s * 0.29, 0.02, 0.36)], 0.018, [7, 4, 3][lod], ASH);
        }
        q.pipe(&[v3(-0.30, 0.79, 1.10), v3(0.30, 0.79, 1.10)], 0.017, [7, 4, 3][lod], ASH);
        q.pipe(&[v3(-0.44, r, -0.15), v3(0.44, r, -0.15)], 0.02, 5, FRAME);
        o.lods[lod] = q;
        wheels(&mut o, lod, &|_| wheel(Spokes::Wood(10), r, 0.04, false, ASH, lod));
    }
    o
}
pub fn cart() -> Form {
    let r = 0.66;
    let mut o = Form { round: [0.0, r], wheels: four(0.76, [0.0, r], [0.0, -1.25]), size: v3(0.85, 1.6, 2.3), ..Default::default() };
    for lod in 0..LODS {
        let mut q = Soup::default();
        bed(&mut q, 0.62, 0.90, -0.10, -2.20, 0.46, lod);
        q.pipe(&[v3(-0.76, r, -1.25), v3(0.76, r, -1.25)], 0.032, 6, FRAME);
        for s in [-1.0f32, 1.0] {
            q.bx([s * 0.45 - 0.04, 0.68, -1.31], [s * 0.45 + 0.04, 0.80, -1.19], ASH);
            q.bx([s * 0.46 - 0.035, 0.79, -2.15], [s * 0.46 + 0.035, 0.87, 0.0], ASH);
        }
        shafts(&mut q, false, v3(0.0, 0.86, -0.15), 1.10, lod);
        // a board across to sit on
        q.slab(v3(-0.64, 1.36, -0.52), v3(0.64, 1.395, -0.18), 0.006, PLANK);
        if lod < 2 { reins(&mut q, v3(0.0, 1.40, -0.30), 1.10, false) }
        lantern(&mut q, v3(0.72, 1.20, -0.16), lod);
        o.lods[lod] = q;
        team(&mut o, lod, false, 1.10, 0);
        wheels(&mut o, lod, &|_| wheel(Spokes::Wood(14), r, 0.065, false, BODYM, lod));
    }
    o.seats = vec![v3(0.0, 1.42, -0.36)];
    o.heads = vec![v3(0.72, 1.20, -0.16)];
    o
}
pub fn wagon() -> Form {
    let r = [0.46, 0.60];
    let z = [-0.15, -2.45];
    let mut o = Form { round: r, wheels: four(0.80, r, z), size: v3(0.95, 1.9, 3.9), ..Default::default() };
    for lod in 0..LODS {
        let mut q = Soup::default();
        bed(&mut q, 0.80, 1.06, 0.25, -3.65, 0.52, lod);
        for s in [-1.0f32, 1.0] {
            q.bx([s * 0.40 - 0.05, 0.90, -3.6], [s * 0.40 + 0.05, 1.02, 0.2], ASH);
        }
        for k in 0..2 { q.pipe(&[v3(-0.80, r[k], z[k]), v3(0.80, r[k], z[k])], 0.034, 6, FRAME); q.bx([-0.55, r[k] + 0.02, z[k] - 0.06], [0.55, 0.92, z[k] + 0.06], ASH) }
        q.pipe(&[v3(0.0, 0.78, z[0]), v3(0.0, 0.78, z[1])], 0.045, 6, ASH);
        shafts(&mut q, true, v3(0.0, 0.70, z[0] + 0.05), 2.45, lod);
        q.slab(v3(-0.80, 1.72, -0.12), v3(0.80, 1.76, 0.26), 0.006, PLANK);
        q.slab(v3(-0.80, 1.76, -0.16), v3(0.80, 2.05, -0.13), 0.006, PLANK);
        for s in [-1.0f32, 1.0] { q.bx([s * 0.72 - 0.02, 1.10, 0.0], [s * 0.72 + 0.02, 1.72, 0.05], FRAME) }
        q.slab(v3(-0.80, 1.16, 0.28), v3(0.80, 1.19, 0.72), 0.005, PLANK);
        if lod < 2 { reins(&mut q, v3(0.30, 1.765, 0.10), 2.45, true) }
        lantern(&mut q, v3(0.90, 1.50, 0.15), lod);
        o.lods[lod] = q;
        team(&mut o, lod, true, 2.45, 2);
        wheels(&mut o, lod, &|k| wheel(Spokes::Wood([12, 14][k]), r[k], 0.075, false, BODYM, lod));
    }
    o.seats = vec![v3(0.32, 1.78, 0.06), v3(-0.32, 1.78, 0.06)];
    o.heads = vec![v3(0.90, 1.50, 0.15)];
    o
}
// a closed carriage for four with a box for the coachman; the cab is the same, shorter and with one horse
pub fn carriage(cab: bool) -> Form {
    let r = if cab { [0.42, 0.55] } else { [0.44, 0.56] };
    let z = if cab { [-0.10, -1.60] } else { [0.05, -1.75] };
    let ahead = if cab { 1.15 } else { 1.65 };
    let pair = !cab;
    let mut o = Form { round: r, wheels: four(0.70, r, z), size: v3(0.8, 2.2, if cab { 2.3 } else { 2.9 }), ..Default::default() };
    let mid = (z[0] + z[1]) * 0.5 - 0.08;
    let long = if cab { 0.52 } else { 0.68 };
    let (low, waist, roof) = (0.62, 1.30, if cab { 2.08 } else { 2.14 });
    for lod in 0..LODS {
        let mut q = Soup::default();
        // the body hangs like a boat between the axles: a door in its middle, round below
        let f = |p: Vec3| {
            let t = (p.z - mid) / long;
            let keel = low + 0.34 * t.abs().powf(2.6);
            let w = 0.63 - 0.10 * ((waist - p.y) / 0.6).max(0.0).powi(2);
            let e = long + 0.05 * ((p.y - low) / (waist - low)).clamp(0.0, 1.0) - 0.03 * ((p.y - waist) / 0.8).max(0.0);
            rmax(rmax(p.x.abs() - w, p.y - roof + 0.06 * (p.x / 0.63).powi(2) + 0.04 * t * t, 0.07), rmax((p.z - mid).abs() - e, keel - p.y, 0.09), 0.05)
        };
        let door = |p: Vec3| if p.x.abs() < 0.3 { 1.0 } else { rmax((p.z - mid).abs() - 0.29, (p.y - (low + 0.05 + roof - 0.12) * 0.5).abs() - (roof - low - 0.17) * 0.5, 0.05) };
        let gap = |p: Vec3| door(p).abs() - 0.003;
        let win = |p: Vec3| {
            let y = (p.y - (waist + 0.10 + roof - 0.20) * 0.5).abs() - (roof - waist - 0.30) * 0.5;
            if p.x.abs() > 0.3 { rmax((p.z - mid).abs() - 0.235, y, 0.05).min(rmax(((p.z - mid).abs() - long * 0.5 - 0.17).abs() - (long - 0.44).max(0.0) * 0.5, y, 0.03).max(if cab { 1.0 } else { -9.0 })) } else if p.z > mid { rmax(p.x.abs() - 0.42, y, 0.05) } else { rmax(p.x.abs() - 0.20, y + 0.10, 0.05) }
        };
        let edge = |p: Vec3| win(p) - 0.022;
        let line = |p: Vec3| (p.y - waist).abs() - 0.012;
        let cuts: Vec<(G, f32)> = if lod == 0 { vec![(&gap, 0.02), (&win, 0.02), (&edge, 0.022), (&line, 0.03)] } else { vec![(&win, 0.03)] };
        let b = Part { f: &f, lo: v3(-0.75, low - 0.08, mid - long - 0.16), hi: v3(0.75, roof + 0.1, mid + long + 0.16), cuts, what: &|p, n| Some(if win(p) < 0.0 { 2 } else if lod == 0 && gap(p) < 0.0 { 1 } else if lod == 0 && edge(p) < 0.0 { 3 } else if n.y > 0.6 && p.y > roof - 0.15 { 4 } else if lod == 0 && line(p) < 0.0 { 3 } else if p.y > waist { 5 } else { 0 }) };
        let s = b.made(lod, [5200, 700, 120]);
        s.put(&mut q, |k| Some((match k { 0 => BODYM, 1 => NIGHT, 2 => if lod == 0 { PANE } else { M([0.014, 0.016, 0.017], GLASS) }, 3 => M([0.42, 0.30, 0.10], PAINT), 4 => M([0.015, 0.015, 0.015], CANVAS), _ => WINGS }, STILL)));
        if lod == 0 {
            lined(&mut q, &s, |k| k != 2, 0.03, M([0.12, 0.020, 0.018], HIDE), |_| STILL);
            for (k, turn) in [(-1.0f32, 0.0f32), (1.0, PI)] {
                if cab && k > 0.0 { continue; }
                q.add(&bench(0.50, 0.50, M([0.11, 0.018, 0.016], HIDE), lod), Quat::from_rotation_y(turn), v3(0.0, 1.02, mid + k * (long - 0.34)));
            }
            for s in [-1.0f32, 1.0] {
                let h = v3(s * 0.65, waist - 0.12, mid - 0.24);
                q.pipe(&[h, h + v3(s * 0.03, 0.0, 0.0), h + v3(s * 0.03, 0.0, 0.10)], 0.008, 5, BRASSY);
                q.bx([s * 0.70 - 0.09, 0.50, mid - 0.17], [s * 0.70 + 0.09, 0.52, mid + 0.17], FRAME);
                q.pipe(&[v3(s * 0.72, 0.51, mid), v3(s * 0.58, 0.72, mid)], 0.012, 5, FRAME);
            }
        }
        // the frame, its springs in a round C, axles
        for s in [-1.0f32, 1.0] {
            q.pipe(&[v3(s * 0.42, 0.62, z[0] + 0.15), v3(s * 0.42, 0.56, mid), v3(s * 0.42, 0.66, z[1] - 0.2)], 0.024, [7, 4, 3][lod], FRAME);
            for k in 0..2 {
                leaves(&mut q, v3(s * 0.52, r[k] + 0.17, z[k] + 0.36), v3(s * 0.52, r[k] + 0.17, z[k] - 0.36), 0.12, lod);
                if lod < 2 { q.pipe(&[v3(s * 0.52, r[k] + 0.17, z[k] - 0.36), v3(s * 0.44, 0.62 + 0.06 * k as f32, z[k] - 0.30)], 0.014, 5, FRAME) }
            }
        }
        for k in 0..2 { q.pipe(&[v3(-0.70, r[k], z[k]), v3(0.70, r[k], z[k])], 0.026, 6, FRAME) }
        // the box
        let box_z = mid + long + 0.30;
        let seat = 1.62;
        q.slab(v3(-0.46, 1.18, box_z - 0.20), v3(0.46, seat - 0.16, box_z + 0.20), 0.03, WINGS);
        q.add(&bench(0.44, 0.22, BLACK_LEATHER, lod.max(1)), Quat::IDENTITY, v3(0.0, seat, box_z));
        q.slab(v3(-0.44, 1.00, box_z + 0.18), v3(0.44, 1.025, box_z + 0.62), 0.006, WINGS);
        q.quad([v3(-0.44, 1.02, box_z + 0.62), v3(0.44, 1.02, box_z + 0.62), v3(0.44, 1.38, box_z + 0.78), v3(-0.44, 1.38, box_z + 0.78)], BLACK_LEATHER);
        q.quad([v3(0.44, 1.02, box_z + 0.62), v3(-0.44, 1.02, box_z + 0.62), v3(-0.44, 1.38, box_z + 0.78), v3(0.44, 1.38, box_z + 0.78)], BLACK_LEATHER);
        // mudguards
        if lod < 2 {
            let mut one = Soup::default();
            for k in 0..2 {
                let l: Vec<(f32, f32)> = (0..=6).map(|i| { let t = 0.45 + 2.2 * i as f32 / 6.0; (z[k] + (r[k] + 0.06) * t.cos(), r[k] + (r[k] + 0.06) * t.sin()) }).collect();
                one.0.extend(wing(&l, 0.71, 0.15, 0.008, 0.0, None, lod, WINGS).0);
            }
            q.both(&one);
        }
        shafts(&mut q, pair, v3(0.0, 0.62, z[0] + 0.12), ahead, lod);
        if lod < 2 { reins(&mut q, v3(0.0, seat + 0.235, box_z + 0.05), ahead, pair) }
        for s in [-1.0f32, 1.0] { lantern(&mut q, v3(s * 0.62, 1.52, box_z - 0.02), lod) }
        o.lods[lod] = q;
        team(&mut o, lod, pair, ahead, if cab { 1 } else { 3 });
        wheels(&mut o, lod, &|k| wheel(Spokes::Wood([12, 14][k]), r[k], 0.045, !cab || k > 9, BODYM, lod));
        if lod == 0 { o.seats = vec![v3(0.0, seat, box_z), v3(-0.25, 1.04, mid - long + 0.34), v3(0.25, 1.04, mid - long + 0.34)] }
        o.heads = vec![v3(0.62, 1.52, box_z - 0.02)];
    }
    o
}
pub fn make(m: Make) -> Option<Form> {
    Some(match m {
        Make::Handcart => handcart(),
        Make::Cart => cart(),
        Make::Wagon => wagon(),
        Make::Carriage => carriage(false),
        Make::Cab => carriage(true),
        Make::Bicycle => bicycle(),
        Make::First => first(),
        Make::Tourer => tourer(),
        Make::Early => early(),
        Make::OldVan => oldvan(),
        Make::OldLorry => oldlorry(),
        _ => return None,
    })
}
