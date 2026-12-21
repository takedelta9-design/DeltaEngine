// The camera on its own: the fly-through, the picture sheets, the benchmark and the recorded video.
use super::*;

// ---------------------------------------------------------------- camera path
pub fn ground(x: f32, z: f32) -> f32 {
    let (h, water) = land(x, z);
    h.max(water)
}
// the same for a place counted from the middle of the world (world.rs)
pub fn ground_abs(x: f64, z: f64) -> f32 {
    let (h, water) = world::land_abs(x, z);
    h.max(water)
}
pub fn path(t: f32, total: f32) -> Cam {
    let at = |t: f32| (2400.0 * (0.025 * t).sin(), 1900.0 * (0.0183 * t + 1.0).sin());
    let (x, z) = at(t);
    let (x2, z2) = at(t + 0.6);
    let dir = Vec3::new(x2 - x, 0.0, z2 - z).normalize();
    let u = (t / total).clamp(0.0, 1.0);
    let bump = (std::f32::consts::PI * u).sin().powi(4);
    let clear = 26.0 + 380.0 * bump;
    let mut gmax = 0.0f32;
    for k in 0..6 {
        let s = k as f32 * 35.0;
        gmax = gmax.max(ground(x + dir.x * s, z + dir.z * s));
    }
    let pos = Vec3::new(x, gmax + clear, z);
    let yaw = 0.18 * (0.35 * t).sin();
    let pitch = -(0.04 + 0.26 * bump) + 0.02 * (0.5 * t).sin();
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let d = Vec3::new(dir.x * cy - dir.z * sy, 0.0, dir.x * sy + dir.z * cy);
    let fwd = Vec3::new(d.x * pitch.cos(), pitch.sin(), d.z * pitch.cos()).normalize();
    Cam { pos, fwd }
}

// ---------------------------------------------------------------- camera director
pub struct Key {
    pub t: f32,
    pub p: [f32; 3],   // x, z, altitude above the ground
    pub l: [f32; 3],   // look-at x, z, altitude
    pub sun: f32,      // sun elevation, degrees
}
pub struct Director {
    pub keys: Vec<Key>,
    pub tree: Vec3,
}
pub fn cr(p0: f32, p1: f32, p2: f32, p3: f32, s: f32) -> f32 {
    0.5 * (2.0 * p1 + (p2 - p0) * s + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * s * s + (3.0 * p1 - p0 - 3.0 * p2 + p3) * s * s * s)
}
impl Director {
    pub fn new(r: &Renderer) -> Self {
        // a big old tree in the forest near the start of the first flight
        let (tx0, tz0) = (30.0f32, 1599.0f32);
        let mut best = (f32::MAX, Vec3::ZERO, 0.0f32);
        for i in &r.cpu_inst {
            let sc = 0.40 + ((i[3] >> 4) & 127) as f32 / 127.0 * 1.15; // i_scale
            if sc < 1.2 {
                continue;
            }
            if f32::from_bits(i[1]) < -1.0e6 {
                continue;
            }
            let (x, z) = (f32::from_bits(i[0]), f32::from_bits(i[2]));
            let d = (x - tx0).powi(2) + (z - tz0).powi(2);
            if d < best.0 {
                best = (d, Vec3::new(x, f32::from_bits(i[1]), z), sc);
            }
        }
        let t = best.1;
        println!("close-up tree at ({:.0}, {:.0}), scale {:.2}", t.x, t.z, best.2);
        let orbit = |time: f32, deg: f32, rad: f32, alt: f32, lalt: f32, sun: f32| {
            let a = deg.to_radians();
            Key { t: time, p: [t.x + a.cos() * rad, t.z + a.sin() * rad, alt], l: [t.x, t.z, lalt], sun }
        };
        let fly = |time: f32, dx: f32, dz: f32, alt: f32, ldx: f32, ldz: f32, lalt: f32, sun: f32| Key { t: time, p: [t.x + dx, t.z + dz, alt], l: [t.x + ldx, t.z + ldz, lalt], sun };
        let world = |time: f32, x: f32, z: f32, alt: f32, sun: f32| Key { t: time, p: [x, z, alt], l: [0.0, 0.0, 0.0], sun };
        let keys = vec![
            orbit(-3.0, 180.0, 5.0, 1.4, 1.6, 42.0),
            orbit(0.0, 200.0, 4.2, 1.4, 1.6, 42.0),
            orbit(3.0, 235.0, 3.0, 1.7, 3.4, 41.0),
            orbit(6.0, 280.0, 4.6, 3.2, 7.5, 40.0),
            orbit(9.0, 330.0, 11.0, 6.5, 9.5, 39.0),
            orbit(12.0, 390.0, 17.0, 12.0, 11.5, 38.0),
            orbit(15.0, 440.0, 28.0, 22.0, 9.0, 36.0),
            fly(18.0, 60.0, 30.0, 36.0, 300.0, 50.0, 12.0, 34.0),
            fly(23.0, 450.0, 120.0, 40.0, 800.0, 150.0, 10.0, 31.0),
            fly(28.0, 950.0, 400.0, 70.0, 1300.0, 700.0, 5.0, 29.0),
            fly(34.0, 1500.0, 900.0, 220.0, 2000.0, 1200.0, 0.0, 27.0),
            fly(40.0, 1800.0, 500.0, 1300.0, 0.0, 0.0, 0.0, 26.0),
            world(48.0, -2500.0, 3500.0, 4000.0, 25.0),
            world(56.0, -7000.0, 8000.0, 8000.0, 23.0),
            world(64.0, -10000.0, 10500.0, 10000.0, 20.0),
            world(70.0, -10500.0, 11000.0, 10500.0, 11.0),
            world(76.0, -10500.0, 11000.0, 10500.0, 3.5),
            world(80.0, -10500.0, 11000.0, 10500.0, 3.5),
        ];
        Director { keys, tree: t }
    }
    pub fn at(&self, t: f32) -> (Cam, f32, f32) {
        let k = &self.keys;
        let mut i = 1;
        while i + 2 < k.len() && t >= k[i + 1].t {
            i += 1;
        }
        let s = ((t - k[i].t) / (k[i + 1].t - k[i].t)).clamp(0.0, 1.0);
        let s = s * s * (3.0 - 2.0 * s) * 0.35 + s * 0.65; // eased, but keeps the camera moving through each key
        let f = |g: &dyn Fn(&Key) -> f32| cr(g(&k[i - 1]), g(&k[i]), g(&k[i + 1]), g(&k[(i + 2).min(k.len() - 1)]), s);
        let (px, pz, pa) = (f(&|k| k.p[0]), f(&|k| k.p[1]), f(&|k| k.p[2]));
        let (lx, lz, la) = (f(&|k| k.l[0]), f(&|k| k.l[1]), f(&|k| k.l[2]));
        let sun = f(&|k| k.sun);
        let pos = Vec3::new(px, ground(px, pz) + pa.max(1.0), pz);
        let look = Vec3::new(lx, ground(lx, lz) + la, lz);
        let fwd = (look - pos).normalize_or_zero();
        let fwd = if fwd == Vec3::ZERO { Vec3::X } else { fwd };
        (Cam { pos, fwd }, sun, 8000.0f32.max((pos.y * 3.0).min(45000.0)))
    }
}
// The fly-through: keys for the route, then a path that keeps clear of every trunk, bush and crown on the way.
pub struct Tour {
    pub d: Director,
    pub off: Vec<[f32; 2]>, // how far the path steps aside, every TOUR_DT seconds
}
pub const TOUR_DT: f32 = 0.1;
pub const TOUR_LEN: f32 = 66.0;
impl Tour {
    pub fn new(r: &Renderer) -> Self {
        let k = |t: f32, x: f32, z: f32, a: f32, lx: f32, lz: f32, la: f32, sun: f32| Key { t, p: [x, z, a], l: [lx, lz, la], sun };
        // the middle of the lake near (x, z): the lowest line of its bed
        let bed = |x: f32, z: f32| {
            let low = |z: f32| (-3..=3).map(|i| terrain_h(x, z + i as f32 * 3.0)).sum::<f32>();
            (-50..=50).map(|i| z + i as f32).min_by(|a, b| low(*a).total_cmp(&low(*b))).unwrap()
        };
        let keys = vec![
            k(-3.0, 2563.5, 606.0, 1.0, 2568.0, 612.5, 0.3, 40.0),
            k(0.0, 2561.0, 606.5, 1.1, 2567.5, 611.5, 0.4, 40.0), // roots and the forest floor
            k(4.0, 2553.0, 608.0, 1.5, 2562.0, 615.0, 2.6, 40.0),
            k(8.0, 2536.0, 611.0, 1.8, 2530.0, 632.0, 5.0, 40.0), // turning through the trunks, up into the crowns
            k(12.0, 2508.0, 615.0, 1.9, 2478.0, 628.0, 3.0, 39.0),
            k(17.0, 2462.0, 617.0, 1.8, 2420.0, 618.0, 1.8, 39.0),
            k(22.0, 2400.0, 620.0, 1.7, 2350.0, 628.0, 1.8, 38.0),
            k(26.0, 2322.0, 625.0, 2.2, 2240.0, 660.0, 2.5, 38.0), // out into the meadow
            k(30.0, 2180.0, 690.0, 20.0, 2040.0, 720.0, 8.0, 37.0),
            k(34.0, 1920.0, 700.0, 36.0, 1680.0, 560.0, 8.0, 36.0),
            k(38.0, 1640.0, 420.0, 45.0, 1500.0, 130.0, 5.0, 35.0),
            k(42.0, 1500.0, 20.0, 24.0, 1400.0, bed(1400.0, -79.0), 1.0, 34.0), // down to the lake
            k(45.0, 1385.0, bed(1385.0, -79.0), 5.0, 1230.0, bed(1230.0, -58.0), 3.5, 33.0),
            k(48.0, 1235.0, bed(1235.0, -58.0), 2.6, 1080.0, bed(1080.0, -50.0), 3.5, 32.0), // over the water
            k(50.5, 1085.0, bed(1085.0, -50.0), 2.6, 930.0, bed(930.0, -45.0), 4.0, 31.0),
            k(53.0, 925.0, bed(925.0, -45.0), 6.0, 740.0, -10.0, 16.0, 29.5),
            k(55.5, 740.0, 10.0, 60.0, 640.0, 420.0, 30.0, 27.0),
            k(59.0, 480.0, 60.0, 260.0, 1100.0, 1500.0, 60.0, 22.0), // the climb, turning back over the whole forest
            k(63.0, 80.0, -260.0, 560.0, 1900.0, 2300.0, 60.0, 16.0),
            k(66.0, -250.0, -560.0, 760.0, 2300.0, 2700.0, 60.0, 12.0),
            k(69.0, -500.0, -800.0, 900.0, 2600.0, 3000.0, 60.0, 9.0),
        ];
        let d = Director { keys, tree: Vec3::ZERO };
        let n = (TOUR_LEN / TOUR_DT) as usize + 2;
        let at: Vec<(Vec3, f32)> = (0..n).map(|i| d.at(i as f32 * TOUR_DT).0.pos).map(|p| (p, p.y - ground(p.x, p.z))).collect();
        // trees that stand anywhere near the low part of the route
        let mut near: Vec<Vec<(f32, f32, f32)>> = vec![Vec::new(); n];
        for i in &r.cpu_inst {
            if f32::from_bits(i[1]) < -1.0e6 {
                continue;
            }
            let (x, z) = (f32::from_bits(i[0]), f32::from_bits(i[2]));
            if !(600.0..2650.0).contains(&x) || !(-250.0..850.0).contains(&z) {
                continue;
            }
            let sc = 0.40 + ((i[3] >> 4) & 127) as f32 / 127.0 * 1.15; // i_scale
            let v = r.variants[(i[3] & 15) as usize];
            let (top, rad) = ((v[1] * 2.0) * sc, v[3] * sc);
            for (j, (p, alt)) in at.iter().enumerate() {
                if *alt < top + 1.5 && (p.x - x).abs() < 25.0 && (p.z - z).abs() < 25.0 {
                    // among the trunks only those count; out in the open whole crowns do, as oaks hang almost to the ground
                    let open = (j as f32 * TOUR_DT - 15.5).clamp(0.0, 1.5) / 1.5;
                    let clear = if v[1] < 3.5 { rad + 1.0 } else if *alt > 3.2 { rad + 2.5 } else { 1.9 + (rad * 0.95 + 0.5 - 1.9).max(0.0) * open };
                    near[j].push((x, z, clear));
                }
            }
        }
        // several ways through the forest, each pushed clear of what stands in it; the one that stays freest wins
        let mut best = (f32::MAX, Vec::new());
        for way in -6i32..=6 {
            let mut off: Vec<[f32; 2]> = (0..n).map(|j| [0.0, way as f32 * 2.5 * ((j as f32 * TOUR_DT - 5.0) / 22.0).clamp(0.0, 1.0).mul_add(std::f32::consts::PI, 0.0).sin()]).collect();
            for _ in 0..1500 {
                let o = off.clone();
                for j in 1..n - 1 {
                    let mut c = [0, 1].map(|a| o[j][a] * 0.4 + (o[j - 1][a] + o[j + 1][a]) * 0.29995);
                    for (x, z, clear) in &near[j] {
                        let (dx, dz) = (at[j].0.x + c[0] - x, at[j].0.z + c[1] - z);
                        let l = (dx * dx + dz * dz).sqrt().max(0.01);
                        if l < *clear {
                            c[0] += dx / l * (clear - l) * 0.5;
                            c[1] += dz / l * (clear - l) * 0.5;
                        }
                    }
                    off[j] = c;
                }
            }
            let mut bad = 0.0;
            for j in 0..n {
                for (x, z, clear) in &near[j] {
                    let l = ((at[j].0.x + off[j][0] - x).powi(2) + (at[j].0.z + off[j][1] - z).powi(2)).sqrt();
                    bad += ((clear - l) / clear).max(0.0).powi(2);
                }
            }
            println!("tour: way {:+} leaves {:.2}", way, bad);
            if bad < best.0 {
                best = (bad, off);
            }
        }
        let mut off = best.1;
        for _ in 0..40 {
            let o = off.clone();
            for j in 1..n - 1 {
                off[j] = [0, 1].map(|a| o[j][a] * 0.5 + (o[j - 1][a] + o[j + 1][a]) * 0.25);
            }
        }
        // report what is left
        for j in (0..n).step_by(5) {
            for (x, z, clear) in &near[j] {
                let l = ((at[j].0.x + off[j][0] - x).powi(2) + (at[j].0.z + off[j][1] - z).powi(2)).sqrt();
                if l < clear * 0.75 {
                    println!("tour: {:.1} s is {:.1} m from a tree that wants {:.1}", j as f32 * TOUR_DT, l, clear);
                }
            }
        }
        Tour { d, off }
    }
    pub fn at(&self, t: f32) -> (Cam, f32, f32) {
        let (c, sun, far) = self.d.at(t);
        let f = (t / TOUR_DT).clamp(0.0, self.off.len() as f32 - 1.001);
        let (i, s) = (f as usize, f.fract());
        let o = [0, 1].map(|a| self.off[i][a] * (1.0 - s) + self.off[i + 1][a] * s);
        let g0 = ground(c.pos.x, c.pos.z);
        let (x, z) = (c.pos.x + o[0], c.pos.z + o[1]);
        // the ground is followed over a few metres, not bump by bump
        let smooth = |x: f32, z: f32| (ground(x, z) * 2.0 + ground(x + 1.5, z) + ground(x - 1.5, z) + ground(x, z + 1.5) + ground(x, z - 1.5)) / 6.0;
        (Cam { pos: Vec3::new(x, smooth(x, z) + c.pos.y - g0, z), fwd: c.fwd }, sun, far.max(60000.0))
    }
}
// `tour`: the fly-through as a clean 60 fps video. `tour sheet` draws one frame every two seconds instead, to check the route.
pub fn tour(r: &Renderer, sheet: bool) {
    let tour = Tour::new(r);
    let fps = if sheet { 0.5 } else { 60.0f32 };
    let out = if sheet { "out/tour_%02d.png" } else { "out/flythrough.mp4" };
    let size = format!("{}x{}", r.w, r.h);
    let mut a: Vec<&str> = vec!["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-"];
    a.extend(if sheet { vec!["-vf", "scale=640:-1"] } else { vec!["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-maxrate", "16M", "-bufsize", "32M", "-pix_fmt", "yuv420p", "-movflags", "+faststart"] });
    a.push(out);
    let mut ff = std::process::Command::new("ffmpeg").args(&a).stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg");
    let mut stdin = ff.stdin.take().unwrap();
    let frames = (TOUR_LEN * fps) as usize;
    let t0 = Instant::now();
    if let Some(t) = std::env::var("TOUR_AT").ok().and_then(|s| s.parse::<f32>().ok()) {
        // one settled frame of the route, full size, into out/still.rgba
        let (cam, el, far) = tour.at(t);
        println!("tour at {} s: CAM={:.1},{:.1},{:.1},{:.3},{:.3},{:.3} sun {:.1}", t, cam.pos.x, cam.pos.y, cam.pos.z, cam.fwd.x, cam.fwd.y, cam.fwd.z, el);
        r.sun.set(sun_dir(el));
        for _ in 0..20 {
            r.frame(&cam, 20.0 + t, true, true, far, false);
        }
        r.frame(&cam, 20.0 + t, true, true, far, true);
        std::fs::write("out/still.rgba", r.frame_pixels()).unwrap();
        return;
    }
    let (c0, s0, m0) = tour.at(0.0);
    r.sun.set(sun_dir(s0));
    for _ in 0..40 {
        r.frame(&c0, 20.0, true, true, m0, false); // exposure and light settle before the first picture
    }
    let (mut sum, mut worst) = (0.0f32, (0.0f32, 0.0f32));
    for f in 0..frames {
        let t = f as f32 / fps;
        let (cam, el, far) = tour.at(t);
        r.sun.set(sun_dir(el));
        if sheet {
            for _ in 0..12 {
                r.frame(&cam, 20.0 + t, true, true, far, false);
            }
        }
        let s = r.frame(&cam, 20.0 + t, true, true, far, true);
        stdin.write_all(&r.frame_pixels()).unwrap();
        let ms = s.cull_ms + s.shadow_ms + s.draw_ms;
        sum += ms;
        if ms > worst.0 {
            worst = (ms, t);
        }
        if f % 300 == 0 {
            println!("frame {}/{}  {:.1} ms  ({:.0}s elapsed)", f, frames, ms, t0.elapsed().as_secs_f32());
        }
    }
    drop(stdin);
    println!("{}  GPU average {:.1} ms, worst {:.1} ms at {:.1} s, {:.0} s in all, {}", out, sum / frames as f32, worst.0, worst.1, t0.elapsed().as_secs_f32(), ff.wait().unwrap());
}
// `shots`: short camera moves near the ground, cut together at 60 fps into out/shots.mp4; `shots sheet` draws three frames of each.
// SHOTS="x,z,height,fx,fy,fz,vx,vz,sun from,sun to,seconds;..." (v: metres per second, sun: degrees above the horizon)
pub fn shots(r: &Renderer, sheet: bool) {
    let spec = std::env::var("SHOTS").expect("SHOTS is not set");
    let size = format!("{}x{}", r.w, r.h);
    let mut a: Vec<&str> = vec!["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-"];
    a.extend(if sheet {
        vec!["-vf", "scale=640:-1,tile=3x6", "-frames:v", "1", "out/shots.png"]
    } else {
        vec!["-c:v", "libx264", "-preset", "medium", "-crf", "20", "-maxrate", "14M", "-bufsize", "28M", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "out/shots.mp4"]
    });
    let mut ff = std::process::Command::new("ffmpeg").args(&a).stdin(std::process::Stdio::piped()).spawn().expect("ffmpeg");
    let mut stdin = ff.stdin.take().unwrap();
    let smooth = |x: f32, z: f32| (ground(x, z) * 2.0 + ground(x + 1.5, z) + ground(x - 1.5, z) + ground(x, z + 1.5) + ground(x, z - 1.5)) / 6.0;
    let mut clock = 20.0;
    for shot in spec.split(';').filter(|s| !s.trim().is_empty()) {
        let v: Vec<f32> = shot.split(',').map(|x| x.trim().parse().expect("SHOTS: not a number")).collect();
        assert_eq!(v.len(), 11, "SHOTS: 11 numbers per shot");
        let fps = if sheet { 2.0 / v[10] } else { 60.0 };
        let n = if sheet { 3 } else { (v[10] * fps) as usize };
        let (mut ms, mut worst) = (0.0f32, 0.0f32);
        for f in 0..n {
            let t = f as f32 / fps;
            let (x, z) = (v[0] + v[6] * t, v[1] + v[7] * t);
            let cam = Cam { pos: Vec3::new(x, smooth(x, z) + v[2], z), fwd: Vec3::new(v[3], v[4], v[5]).normalize() };
            let u = t / v[10];
            r.sun.set(sun_dir(v[8] + (v[9] - v[8]) * u * u * (3.0 - 2.0 * u)));
            if f == 0 || sheet {
                for _ in 0..40 {
                    r.frame(&cam, clock + t, true, true, 60000.0, false); // light and exposure settle before the first picture
                }
            }
            let s = r.frame(&cam, clock + t, true, true, 60000.0, true);
            stdin.write_all(&r.frame_pixels()).unwrap();
            ms += s.cull_ms + s.shadow_ms + s.draw_ms;
            worst = worst.max(s.cull_ms + s.shadow_ms + s.draw_ms);
        }
        clock += v[10];
        println!("shot {}: {:.1} ms on average, {:.1} at worst", shot, ms / n as f32, worst);
    }
    drop(stdin);
    println!("{}", ff.wait().unwrap());
}
pub fn sun_dir(el_deg: f32) -> Vec3 {
    let (e, a) = (el_deg.to_radians(), 38f32.to_radians());
    Vec3::new(e.cos() * a.cos(), e.sin(), e.cos() * a.sin())
}

pub fn bench(r: &Renderer) {
    r.force_shadow.set(std::env::var("BENCH_STATIC").is_err());
    let total = 40.0;
    let eye = |x: f32, z: f32| Cam { pos: Vec3::new(x, ground(x, z) + 1.8, z), fwd: Vec3::new(0.5, -0.3, 0.8).normalize() };
    let poses = [("eye level on a shore", eye(766.0, -29.0), true), ("eye level, inland", eye(2479.0, 447.0), true), ("low pass over the canopy (26 m up)", path(2.0, total), true), ("mid altitude (~140 m)", path(10.0, total), true), ("high overview (~400 m)", path(20.0, total), true), ("high, frustum culling OFF (draw everything in range)", path(20.0, total), false)];
    println!("\nresolution {}x{} drawn at {}x{}, {}x MSAA, {} trees in the world, view distance 8 km", r.w, r.h, r.rw, r.rh, r.msaa_n, r.n_inst.get());
    println!("{:<52} {:>9} {:>8} {:>8} {:>8} {:>9} {:>6}", "view", "trees drawn", "cull ms", "shad ms", "draw ms", "no trees", "fps");
    for (name, cam, fr) in poses {
        for _ in 0..4 {
            r.frame(&cam, 3.0, fr, true, 8000.0, false);
        }
        let (mut cm, mut dm, mut sm_, mut vis, mut nt) = (0.0, 0.0, 0.0, 0, 0.0);
        let n = 20;
        for _ in 0..n {
            let s = r.frame(&cam, 3.0, fr, true, 8000.0, false);
            cm += s.cull_ms;
            sm_ += s.shadow_ms;
            dm += s.draw_ms;
            vis = s.visible;
        }
        for _ in 0..n {
            nt += r.frame(&cam, 3.0, fr, false, 8000.0, false).draw_ms;
        }
        let (cm, dm, sm_, nt) = (cm / n as f32, dm / n as f32, sm_ / n as f32, nt / n as f32);
        println!("{:<52} {:>11} {:>8.2} {:>8.2} {:>8.2} {:>9.2} {:>6.0}", name, vis, cm, sm_, dm, nt, 1000.0 / (cm + sm_ + dm));
    }
}

pub fn video(r: &Renderer, secs: f32, out: &str) {
    let fps = 30.0f32;
    let frames = (secs * fps) as usize;
    let tmp = format!("{}.raw.mp4", out);
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "ultrafast", "-threads", "3", "-crf", "12", "-pix_fmt", "yuv420p", &tmp])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut stdin = ff.stdin.take().unwrap();
    let mut ass = String::from(format!(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: {}\nPlayResY: {}\n\n[V4+ Styles]\nFormat: Name,Fontname,Fontsize,PrimaryColour,SecondaryColour,OutlineColour,BackColour,Bold,Italic,Underline,StrikeOut,ScaleX,ScaleY,Spacing,Angle,BorderStyle,Outline,Shadow,Alignment,MarginL,MarginR,MarginV,Encoding\nStyle: Default,Consolas,{},&H00FFFFFF,&H000000FF,&H00000000,&H90000000,1,0,0,0,100,100,0,0,3,3,0,7,24,24,24,1\n\n[Events]\nFormat: Layer,Start,End,Style,Name,MarginL,MarginR,MarginV,Effect,Text\n",
        r.w, r.h, r.h / 30
    ));
    let cs = |f: usize| (f as f32 * 100.0 / fps).round() as u32;
    let stamp = |c: u32| format!("0:{:02}:{:02}.{:02}", c / 6000, (c / 100) % 60, c % 100);
    let dir = Director::new(r);
    let t0 = Instant::now();
    let (mut sum_ms, mut max_ms, mut max_vis) = (0.0f32, 0.0f32, 0u32);
    for f in 0..frames {
        let t = f as f32 / fps;
        let (cam, sun_el, max_d) = dir.at(t);
        r.sun.set(sun_dir(sun_el));
        // steady-state GPU time: best of 3 untouched renders, then the render that is read back
        let mut s = r.frame(&cam, t, true, true, max_d, false);
        // (repeat renders land on cached shadow cascades, so only the first one pays for any re-render)
        for _ in 0..2 {
            let s2 = r.frame(&cam, t, true, true, max_d, false);
            s.draw_ms = s.draw_ms.min(s2.draw_ms);
            s.cull_ms = s.cull_ms.min(s2.cull_ms);
        }
        r.frame(&cam, t, true, true, max_d, true);
        let px = r.frame_pixels();
        stdin.write_all(&px).unwrap();
        let ms = s.cull_ms + s.shadow_ms + s.draw_ms;
        sum_ms += ms;
        max_ms = max_ms.max(ms);
        max_vis = max_vis.max(s.visible);
        let alt = cam.pos.y - ground(cam.pos.x, cam.pos.z);
        ass += &format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{{\\an7}}{} trees in the world   {} drawn as impostors\\N{:.1} ms GPU ({:.0} fps)   {:.0} m above ground   sun {:.0} deg   {}x{}\n",
            stamp(cs(f)), stamp(cs(f + 1)), fmt_m(r.n_inst.get()), fmt_m(s.visible), ms, 1000.0 / ms, alt, sun_el, r.w, r.h
        );
        if f % 100 == 0 {
            println!("frame {}/{}  {:.1} ms  visible {}  ({:.0}s elapsed)", f, frames, ms, s.visible, t0.elapsed().as_secs_f32());
        }
    }
    drop(stdin);
    ff.wait().unwrap();
    println!("average {:.2} ms/frame ({:.0} fps), worst {:.2} ms, most trees drawn in one frame {}", sum_ms / frames as f32, 1000.0 * frames as f32 / sum_ms, max_ms, max_vis);
    let dir = std::path::Path::new(out).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let assname = dir.join("hud.ass");
    std::fs::write(&assname, ass).unwrap();
    let st = std::process::Command::new("ffmpeg")
        .current_dir(if dir.as_os_str().is_empty() { std::path::PathBuf::from(".") } else { dir.clone() })
        .args(["-y", "-loglevel", "error", "-i", std::path::Path::new(&tmp).file_name().unwrap().to_str().unwrap(), "-vf", "ass=hud.ass", "-c:v", "libx264", "-preset", "medium", "-crf", "24", "-maxrate", "6M", "-bufsize", "12M", "-pix_fmt", "yuv420p", std::path::Path::new(out).file_name().unwrap().to_str().unwrap()])
        .status()
        .unwrap();
    println!("hud burn-in: {}", st);
}
