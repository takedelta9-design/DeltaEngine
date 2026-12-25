// Lorry and bus: boxes on heavy wheels. Tools: carmesh.rs; the rest: carform.rs, carold.rs.
use crate::carform::{Door, Form, LODS};
use crate::carmesh::*;
use crate::carold::{bench, folded, four, helm, lined, plate, wheels, Part, G};
use crate::cars::Make;
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::TAU;

fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}
fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
const BODYM: M = M([1.0; 3], BODY);
const BLACK: M = M([0.012, 0.012, 0.013], PLASTIC);
const NIGHT: M = M([0.006, 0.006, 0.007], DARK);
const FRAME: M = M([0.022, 0.022, 0.023], IRON);
const ZINC: M = M([0.26, 0.265, 0.27], STEEL);
const PANE: M = M([0.020, 0.024, 0.024], GLASS);
const FARPANE: M = M([0.014, 0.016, 0.018], GLASS);

fn wheel(r: f32, wide: f32, twin: bool, lod: usize) -> Soup {
    let mut o = Soup::default();
    let n = [36, 16, 8][lod];
    let half = wide * 0.5;
    let at = |x: f32| v3(x, 0.0, 0.0);
    let rim = r * 0.60;
    let e = |x: f32| (x + half) / wide;
    let rub = M([0.019, 0.019, 0.020], RUBBER);
    o.turned(at(-half), at(half), &[(0.0, rim), (0.0, r * 0.90), (e(-half + 0.02), r * 0.975), (e(-half + 0.05), r), (e(half - 0.05), r), (e(half - 0.02), r * 0.975), (1.0, r * 0.90), (1.0, rim * 1.08), (0.96, rim)], n, rub);
    if twin && lod < 2 {
        o.turned(at(-0.02), at(0.02), &[(0.0, r + 0.001), (1.0, r + 0.001)], n, NIGHT);
    }
    // steered wheels stand out, twins lie deep like a bowl
    let deep = if twin { -0.13 } else { 0.035 };
    let m = M([0.33, 0.335, 0.34], STEEL);
    o.turned(at(-half), at(half), &[(1.0, rim * 1.02), (e(half - 0.01), rim * 0.95), (e(half - 0.03), rim * 0.90), (e(half + deep - 0.02), rim * 0.72), (e(half + deep), rim * 0.55), (e(half + deep), 0.0)], n, m);
    let hub = if twin { 0.16 } else { 0.07 };
    o.turned(at(half + deep), at(half + deep + hub), &[(0.0, rim * 0.34), (0.8, rim * 0.32), (1.0, rim * 0.24), (1.0, 0.0)], n.min(20), m);
    if lod == 0 {
        for i in 0..10 {
            let t = i as f32 / 10.0 * TAU;
            let p = v3(half + deep, t.cos() * rim * 0.45, t.sin() * rim * 0.45);
            o.turned(p, p + Vec3::X * 0.022, &[(0.0, 0.013), (1.0, 0.011), (1.0, 0.0)], 6, ZINC);
            let p = v3(half + deep * 0.5 - 0.012, t.cos() * rim * 0.72, t.sin() * rim * 0.72);
            o.turned(p, p + Vec3::X * 0.006, &[(0.0, 0.022), (1.0, 0.022), (1.0, 0.0)], 8, NIGHT);
        }
    }
    o
}
fn lamps(o: &mut Soup, at: Vec3, w: f32, h: f32, m: M, lod: usize) {
    o.slab(at - v3(w, h, 0.03), at + v3(w, h, 0.012), if lod == 0 { 0.012 } else { 0.0 }, m);
}
fn mirror(o: &mut Soup, at: Vec3, foot: Vec3, h: f32) {
    let mut one = Soup::default();
    one.slab(at - v3(0.09, h, 0.045), at + v3(0.09, h, 0.045), 0.03, BLACK);
    one.quad([at + v3(0.078, -h + 0.02, -0.047), at + v3(-0.078, -h + 0.02, -0.047), at + v3(-0.078, h - 0.02, -0.047), at + v3(0.078, h - 0.02, -0.047)], M([0.6, 0.62, 0.64], CHROME));
    one.pipe(&[at - v3(0.05, h * 0.7, 0.0), foot - Vec3::Y * h * 0.7], 0.014, 5, BLACK);
    one.pipe(&[at + v3(-0.05, h * 0.7, 0.0), foot + Vec3::Y * h * 0.7], 0.014, 5, BLACK);
    o.both(&one);
}

pub fn lorry() -> Form {
    let (r, z) = ([0.47, 0.47], [2.65, -1.95]);
    let mut o = Form { round: r, wheels: four(0.99, r, z), size: v3(1.21, 3.3, 3.95), ..Default::default() };
    let (front, back) = (3.92f32, 2.08f32);
    o.wheels[2].x = -0.90;
    o.wheels[3].x = 0.90;
    for lod in 0..LODS {
        let mut q = Soup::default();
        // ---- the cab, over the engine
        let f = |p: Vec3| {
            let u = p.x / 1.2;
            let up = ((p.y - 1.55) / 1.2).max(0.0);
            let ahead = front - 0.10 * u * u - 0.34 * up * up - 0.02 * ((0.9 - p.y) / 0.4).max(0.0);
            let w = 1.20 - 0.055 * up - 0.03 * ((0.75 - p.y) / 0.4).max(0.0);
            rmax(rmax(p.x.abs() - w, p.y - 2.78 + 0.07 * u * u, 0.12), rmax(rmax(p.z - ahead, back - p.z, 0.05), 0.46 - p.y, 0.05), 0.12)
        };
        let arch = |p: Vec3| if p.x.abs() < 0.5 { 1.0 } else { v2(p.z - z[0], p.y - r[0]).length() - r[0] - 0.09 };
        let screen = |p: Vec3| if p.z < 3.3 { 1.0 } else { rmax(p.x.abs() - 1.05, (p.y - 2.02).abs() - 0.42, 0.09) };
        let side = |p: Vec3| if p.x.abs() < 0.9 || p.z < 2.2 { 1.0 } else { rmax((p.z - 2.97).abs() - 0.53 + 0.18 * (p.y - 1.5).max(0.0), rmax(1.50 + 0.12 * ((p.z - 2.9) / 0.5).max(0.0) * -1.0 - p.y, p.y - 2.36, 0.05), 0.07) };
        let door = |p: Vec3| if p.x.abs() < 0.9 { 1.0 } else { rmax((p.z - 2.92).abs() - 0.62, (p.y - 1.66).abs() - 0.82, 0.07) };
        let gap = |p: Vec3| door(p).abs() - 0.003;
        let grille = |p: Vec3| if p.z < 3.6 { 1.0 } else { rmax(p.x.abs() - 0.78, (p.y - 1.16).abs() - 0.16, 0.03) };
        let low = |p: Vec3| p.y - 0.86;
        let mut cuts: Vec<(G, f32)> = vec![(&arch, 0.04), (&screen, 0.05), (&side, 0.03)];
        if lod < 2 { cuts.extend([(&grille as G, 0.04), (&low as G, 0.05)]) }
        if lod == 0 { cuts.push((&gap, 0.025)) }
        let cab = Part { f: &f, lo: v3(-1.3, 0.38, back - 0.1), hi: v3(1.3, 2.9, front + 0.12), cuts, what: &|p, n| {
            if arch(p) < 0.0 { return None; }
            let k = if lod == 0 && door(p) < 0.0 { 1 + (p.x > 0.0) as u16 } else { 0 } << 8;
            Some(if screen(p) < 0.0 { 2 } else if side(p) < 0.0 { 2 | k } else if lod < 2 && grille(p) < 0.0 { 3 } else if lod == 0 && gap(p) < 0.0 { 1 } else if n.y < -0.6 && p.y < 0.6 { 1 } else if lod < 2 && low(p) < 0.0 { 4 | k } else { k })
        } };
        let s = cab.made(lod, [7000, 1000, 170]);
        let part = |k: u16| if k >> 8 > 0 { DOORS + (k >> 8) as u8 - 1 } else { STILL };
        s.put(&mut q, |k| Some((match k & 255 { 0 => BODYM, 1 => NIGHT, 2 => if lod == 0 { PANE } else { FARPANE }, 3 => M([0.014, 0.014, 0.015], MESH), _ => M([0.045, 0.046, 0.048], PLASTIC) }, part(k))));
        if lod == 0 {
            lined(&mut q, &s, |k| matches!(k & 255, 0 | 1 | 4), 0.05, M([0.075, 0.073, 0.070], HIDE), part);
            folded(&mut q, &s, |k| k >> 8 == 0, 0.05, BODYM, |_| STILL);
            for d in 1..=2u16 { folded(&mut q, &s, |k| k >> 8 == d, 0.05, BODYM, |_| DOORS + d as u8 - 1) }
            q.bx([-1.1, 1.00, back + 0.1], [1.1, 1.04, front - 0.35], M([0.02, 0.02, 0.021], HIDE));
            q.slab(v3(-1.08, 1.16, front - 0.62), v3(1.08, 1.50, front - 0.26), 0.07, M([0.03, 0.03, 0.032], PLASTIC));
            for x in [-0.62f32, 0.62] { q.add(&bench(0.27, 0.68, M([0.035, 0.038, 0.050], HIDE), 0), Quat::IDENTITY, v3(x, 1.55, 2.72)) }
        }
        if lod < 2 {
            let mut one = Soup::default();
            lamps(&mut one, v3(0.93, 0.98, front - 0.075), 0.15, 0.085, M([0.55, 0.57, 0.60], HEAD), lod);
            lamps(&mut one, v3(0.93, 0.98 - 0.15, front - 0.075), 0.15, 0.035, M([0.60, 0.22, 0.02], TURN), lod);
            // steps under the door
            one.bx([1.06, 0.56, 2.15], [1.19, 0.60, 2.62], BLACK);
            one.pipe(&[v3(1.225, 1.75, 2.26), v3(1.245, 1.78, 2.26), v3(1.245, 2.25, 2.26), v3(1.225, 2.28, 2.26)], 0.012, 5, BLACK);
            q.both(&one);
            mirror(&mut q, v3(1.42, 1.95, front - 0.55), v3(1.16, 1.95, front - 0.62), 0.24);
        }
        // ---- the frame, tank, what keeps others from getting under it
        for s in [-1.0f32, 1.0] { q.bx([s * 0.42 - 0.04, 0.72, -3.9], [s * 0.42 + 0.04, 0.96, 2.4], FRAME) }
        if lod < 2 {
            q.turned(v3(0.95, 0.68, 1.3), v3(0.95, 0.68, 0.3), &[(0.0, 0.0), (0.0, 0.26), (1.0, 0.26), (1.0, 0.0)], 14, ZINC);
            q.slab(v3(-1.18, 0.45, 0.35), v3(-0.75, 0.92, 1.25), 0.02, BLACK);
            for s in [-1.0f32, 1.0] { for y in [0.55f32, 0.82] { q.bx([s * 1.17 - 0.012, y - 0.045, -1.2], [s * 1.17 + 0.012, y + 0.045, 0.2], ZINC) } }
            q.bx([-1.15, 0.46, -3.92], [1.15, 0.58, -3.86], M([0.03, 0.03, 0.031], IRON));
            for k in 0..2 { q.pipe(&[v3(-0.95, r[k], z[k]), v3(0.95, r[k], z[k])], 0.06, 6, FRAME) }
            for s in [-1.0f32, 1.0] {
                lamps(&mut q, v3(s * 0.93, 0.72, -3.90), 0.17, 0.065, M([0.34, 0.012, 0.010], TAIL), lod);
                q.bx([s * 0.97 - 0.27, 0.25, -2.55], [s * 0.97 + 0.27, 0.72, -2.54], RUBBERY);
                let arc: Vec<Vec3> = (0..=8).map(|i| { let t = 0.35 + 2.4 * i as f32 / 8.0; v3(s * 0.93, r[1] + 0.53 * t.sin(), z[1] + 0.53 * t.cos()) }).collect();
                q.drawn(&arc, &[v2(0.28, -0.006), v2(0.28, 0.006), v2(-0.28, 0.006), v2(-0.28, -0.006)], false, BLACK);
            }
            plate(&mut q, v3(0.0, 0.66, front + 0.015), true);
            plate(&mut q, v3(0.0, 0.76, -3.94), false);
        }
        // ---- the box it carries things in: sheets between posts, two doors behind
        let (y0, y1, z0, z1) = (1.02, 3.28, -3.95, 1.95);
        let white = M([0.52, 0.52, 0.51], PAINT);
        q.slab(v3(-1.19, y0, z0 + 0.02), v3(1.19, y1, z1), 0.0, white);
        if lod < 2 {
            for s in [-1.0f32, 1.0] {
                for y in [y0, y1] { q.slab(v3(s * 1.185 - 0.03, y - 0.05, z0), v3(s * 1.185 + 0.025, y + 0.05, z1 + 0.02), 0.01, ZINC) }
                for z in [z0 + 0.03, z1 - 0.01] { q.slab(v3(s * 1.185 - 0.03, y0, z - 0.03), v3(s * 1.185 + 0.025, y1, z + 0.03), 0.01, ZINC) }
                if lod == 0 {
                    for i in 1..10 { let z = z0 + (z1 - z0) * i as f32 / 10.0; q.bx([s * 1.191 - 0.003, y0 + 0.05, z - 0.004], [s * 1.191 + 0.002, y1 - 0.05, z + 0.004], ZINC) }
                    // rods and hinges of the doors
                    for x in [0.16f32, 0.72] {
                        q.pipe(&[v3(s * x, y0 + 0.02, z0 - 0.015), v3(s * x, y1 - 0.02, z0 - 0.015)], 0.013, 5, ZINC);
                        q.bx([s * x - 0.02, y0 + 0.55, z0 - 0.04], [s * x + 0.12, y0 + 0.59, z0 - 0.02], ZINC);
                    }
                }
            }
            for y in [y0, y1] { for z in [z0, z1] { q.slab(v3(-1.19, y - 0.05, z - 0.03), v3(1.19, y + 0.05, z + 0.03), 0.01, ZINC) } }
            q.bx([-0.005, y0, z0 - 0.004], [0.005, y1, z0 + 0.02], NIGHT);
        }
        if lod == 0 { helm(&mut q, 0.23, BLACK, lod) }
        o.lods[lod] = q;
        wheels(&mut o, lod, &|k| wheel(r[k], if k == 0 { 0.30 } else { 0.56 }, k == 1, lod));
    }
    o.helm = (v3(0.62, 1.62, 3.22), v3(0.0, 0.80, -0.60).normalize());
    o.seats = vec![v3(0.62, 1.57, 2.72), v3(-0.62, 1.57, 2.72)];
    for s in 0..2 { o.doors[s] = Door { hinge: v3(if s == 0 { -1.17 } else { 1.17 }, 1.2, 3.54), open: 1.1 } }
    o.heads = vec![v3(0.93, 0.98, front - 0.05)];
    o
}
const RUBBERY: M = M([0.016, 0.016, 0.016], RUBBER);

pub fn bus() -> Form {
    let (r, z) = ([0.48, 0.48], [2.95, -2.85]);
    let mut o = Form { round: r, wheels: four(1.05, r, z), size: v3(1.26, 3.05, 5.6), ..Default::default() };
    let l = 5.58f32;
    let (waist, top) = (1.32, 2.52);
    // whoever gets in does it at the kerb, on the right
    let ways = [(4.72f32, 0.62f32), (0.35, 0.68)];
    o.wheels[2].x = -0.97;
    o.wheels[3].x = 0.97;
    for lod in 0..LODS {
        let mut q = Soup::default();
        let f = |p: Vec3| {
            let u = p.x / 1.25;
            let up = ((p.y - 1.2) / 1.7).max(0.0);
            let ahead = l - 0.09 * u * u - 0.16 * up * up;
            let behind = -l + 0.05 * u * u + 0.06 * up;
            let w = 1.25 - 0.035 * up - 0.03 * ((0.7 - p.y) / 0.4).max(0.0);
            rmax(rmax(p.x.abs() - w, p.y - 2.98 + 0.05 * u * u, 0.14), rmax(rmax(p.z - ahead, behind - p.z, 0.05), 0.32 - p.y, 0.04), 0.13)
        };
        let arch = |p: Vec3| if p.x.abs() < 0.5 { 1.0 } else { z.iter().map(|z| v2(p.z - z, p.y - r[0]).length() - r[0] - 0.085).fold(1.0, f32::min) };
        let entry = |p: Vec3| if p.x > -0.9 { 1.0 } else { ways.iter().map(|w| rmax((p.z - w.0).abs() - w.1, (p.y - 1.42).abs() - 1.00, 0.04)).fold(1.0, f32::min) };
        let leaf = |p: Vec3| if entry(p) > 0.0 { 1.0 } else { ways.iter().map(|w| (p.z - w.0).abs() - 0.012).fold(1.0, f32::min).min(entry(p).abs() - 0.03) };
        let band = |p: Vec3| {
            if p.z.abs() > l - 0.35 { return if p.z > 0.0 { rmax(p.x.abs() - 1.12, (p.y - 1.87).abs() - 0.62, 0.10) } else { rmax(p.x.abs() - 0.95, (p.y - 2.05).abs() - 0.40, 0.08) }; }
            if p.x.abs() < 0.9 { return 1.0; }
            rmax((p.z + 0.02).abs() - l + 0.40, (p.y - (waist + top) * 0.5).abs() - (top - waist) * 0.5, 0.09)
        };
        let posts = |p: Vec3| if p.z.abs() > l - 0.42 { 1.0 } else { let t = (p.z / 1.42).rem_euclid(1.0) * 1.42; (t - 0.71).abs() - 0.045 };
        let sign = |p: Vec3| if p.z > l - 0.45 { rmax(p.x.abs() - 0.80, (p.y - 2.70).abs() - 0.12, 0.02) } else { 1.0 };
        let skirt = |p: Vec3| p.y - 0.62;
        let mut cuts: Vec<(G, f32)> = vec![(&arch, 0.05), (&band, 0.05), (&entry, 0.05)];
        if lod < 2 { cuts.extend([(&posts as G, 0.05), (&sign as G, 0.05), (&skirt as G, 0.06)]) }
        if lod == 0 { cuts.push((&leaf, 0.03)) }
        let b = Part { f: &f, lo: v3(-1.4, 0.24, -l - 0.1), hi: v3(1.4, 3.1, l + 0.1), cuts, what: &|p, n| {
            if arch(p) < 0.0 { return None; }
            Some(if entry(p) < 0.0 { if lod == 0 && leaf(p) < 0.0 || lod == 0 && p.y < 0.55 { 1 } else { 2 } } else if band(p) < 0.0 { if lod < 2 && posts(p) < 0.0 { 1 } else { 2 } } else if lod < 2 && sign(p) < 0.0 { 3 } else if n.y < -0.6 && p.y < 0.5 { 4 } else if lod < 2 && skirt(p) < 0.0 { 5 } else { 0 })
        } };
        let s = b.made(lod, [12000, 2200, 300]);
        s.put(&mut q, |k| Some((match k { 0 => BODYM, 1 => BLACK, 2 => if lod == 0 { PANE } else { FARPANE }, 3 => M([0.55, 0.32, 0.03], SIGN), 4 => NIGHT, _ => M([0.035, 0.036, 0.038], PAINT) }, STILL)));
        if lod == 0 {
            lined(&mut q, &s, |k| k != 2, 0.045, M([0.30, 0.30, 0.29], PLASTIC), |_| STILL);
            q.bx([-1.18, 0.36, -l + 0.2], [1.18, 0.40, l - 0.3], M([0.045, 0.047, 0.050], HIDE));
            let cloth = M([0.025, 0.045, 0.12], HIDE);
            let mut z = 3.55;
            while z > -4.9 {
                for s in [-1.0f32, 1.0] {
                    // (nobody sits in the doorway)
                    if s < 0.0 && ways.iter().any(|w| (z - w.0).abs() < 1.05) { continue; }
                    q.slab(v3(s * 0.74 - 0.42, 0.80, z - 0.22), v3(s * 0.74 + 0.42, 0.90, z + 0.24), 0.03, cloth);
                    q.slab(v3(s * 0.74 - 0.42, 0.88, z - 0.28), v3(s * 0.74 + 0.42, 1.46, z - 0.20), 0.03, cloth);
                    q.bx([s * 0.74 - 0.30, 0.40, z - 0.05], [s * 0.74 + 0.30, 0.80, z + 0.02], BLACK);
                }
                z -= 0.80;
            }
            for (x, z) in [(-0.36f32, 4.0f32), (-0.36, 1.2), (-0.36, -0.5), (0.36, 2.6), (0.36, -2.2)] { q.pipe(&[v3(x, 0.40, z), v3(x, 2.88, z)], 0.017, 6, M([0.62, 0.42, 0.03], PAINT)) }
            q.slab(v3(0.10, 0.90, 4.80), v3(1.14, 1.20, 5.15), 0.05, BLACK);
            q.add(&bench(0.25, 0.62, cloth, 0), Quat::IDENTITY, v3(0.62, 1.12, 4.05));
            helm(&mut q, 0.24, BLACK, lod);
        }
        if lod < 2 {
            let mut one = Soup::default();
            lamps(&mut one, v3(0.93, 0.80, l - 0.075), 0.17, 0.09, M([0.55, 0.57, 0.60], HEAD), lod);
            lamps(&mut one, v3(1.02, 1.00, -l + 0.055), 0.10, 0.20, M([0.34, 0.012, 0.010], TAIL), lod);
            lamps(&mut one, v3(1.02, 1.28, -l + 0.062), 0.10, 0.06, M([0.60, 0.22, 0.02], TURN), lod);
            q.both(&one);
            mirror(&mut q, v3(1.40, 1.95, l - 0.05), v3(1.18, 2.35, l - 0.25), 0.18);
            plate(&mut q, v3(0.0, 0.55, l + 0.012), true);
            plate(&mut q, v3(0.0, 0.70, -l - 0.012), false);
            // the engine breathes at the back
            for i in 0..8 { let y = 0.98 + i as f32 * 0.055; q.bx([-0.70, y, -l - 0.004], [0.70, y + 0.030, -l + 0.03], NIGHT) }
            for x in [-0.45f32, 0.30] { q.pipe(&[v3(x, 1.24, l + 0.02), v3(x + 0.55, 1.30, l + 0.025)], 0.010, 4, BLACK) }
        }
        for w in &o.wheels {
            // the hollows the wheels stand in
            let s = w.x.signum();
            let n = [14, 7, 4][lod];
            let at = |k: usize, x: f32| { let t = k as f32 / n as f32 * std::f32::consts::PI * 1.1 - 0.16; v3(x * s, w.y + 0.57 * t.sin(), w.z + 0.57 * t.cos()) };
            for k in 0..n {
                let e = [at(k, 1.23), at(k + 1, 1.23), at(k + 1, 0.70), at(k, 0.70)];
                q.quad(if s > 0.0 { e } else { [e[3], e[2], e[1], e[0]] }, NIGHT);
                let t = [v3(0.70 * s, w.y, w.z), at(k + 1, 0.70), at(k, 0.70)];
                q.tri(if s > 0.0 { t } else { [t[0], t[2], t[1]] }, NIGHT);
            }
        }
        o.lods[lod] = q;
        wheels(&mut o, lod, &|k| wheel(r[k], if k == 0 { 0.29 } else { 0.55 }, k == 1, lod));
    }
    o.helm = (v3(0.62, 1.36, 4.58), v3(0.0, 0.85, -0.53).normalize());
    o.seats = vec![v3(0.62, 1.14, 4.05)];
    o.heads = vec![v3(0.93, 0.80, l - 0.05)];
    o
}
pub fn make(m: Make) -> Option<Form> {
    match m {
        Make::Lorry => Some(lorry()),
        Make::Bus => Some(bus()),
        _ => None,
    }
}
