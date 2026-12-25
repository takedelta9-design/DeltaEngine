// Pictures of the land and flights over it, without people: to look at the simulated world.
use super::*;
use std::io::Write;

// where a camera stands over the ground (or the water)
fn cam_over(x: f32, up: f32, z: f32, yaw: f32, pitch: f32) -> Cam {
    let y = { let (h, w) = land(x, z); h.max(w) }.max(0.0) + up;
    let (a, b) = (yaw.to_radians(), pitch.to_radians());
    Cam { pos: Vec3::new(x, y, z), fwd: Vec3::new(a.sin() * b.cos(), b.sin(), a.cos() * b.cos()).normalize() }
}
// a list of places, one per line: name x height-above-ground z yaw pitch sun [parameters]; a picture of each in out/look_<name>.png
// or `city <spot of plans.rs> <hour> [seconds]`: the city of this world from there, in out/look_<spot>_<hour>.png. With seconds it is a film (.mp4): down the
// street, round the city from above, or slowly past what one looks at
pub fn looks(r: &Renderer, start: &Params, list: &str) {
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.split_whitespace().collect();
        if p[0] == "city" {
            let t = downtown::get().expect("no city in this world");
            let (from, up, to, high, wide) = plans::spot(&t.city, p[1]);
            let hour: f32 = p[2].parse().unwrap();
            world::set_org(world::org_near(t.org));
            let at = |q: (f32, f32), h: f32| { let g = world::to_local2(t.org + glam::Vec2::from(q).as_dvec2()); Vec3::new(g.x, downtown::ground(g.x, g.y) + h, g.y) };
            let (pos, eye) = (at(from, up), at(to, high));
            let mut q = *start;
            let (elev, azim) = folk::sun(hour);
            q.set("sun_elev", elev);
            q.set("sun_azim", azim);
            q.set("fov", wide);
            *r.params.borrow_mut() = q;
            r.sun.set(q.sun_dir());
            // (the houses and rooms are read in while the pictures go by)
            for k in 0..240 {
                r.frame(&Cam { pos, fwd: (eye - pos).normalize() }, 10.0 + k as f32 / 60.0, true, true, 1500000.0, k == 239);
            }
            studio::write_png(&format!("out/look_{}_{}.png", p[1], p[2]), &r.frame_pixels(), r.w, r.h);
            println!("LOOK the city, {} at {hour}, from {:.0} {:.1} {:.0}", p[1], pos.x, pos.y, pos.z);
            let Some(secs) = p.get(3).and_then(|s| s.parse::<f32>().ok()) else { continue };
            let (a, z) = (glam::Vec2::from(from), glam::Vec2::from(to));
            let mut ff = std::process::Command::new("ffmpeg")
                .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &format!("out/look_{}_{}.mp4", p[1], p[2])])
                .stdin(std::process::Stdio::piped())
                .spawn()
                .expect("ffmpeg");
            let mut pipe = ff.stdin.take().unwrap();
            let n = (secs * 60.0) as i32;
            for f in 0..n {
                let k = f as f32 / n as f32;
                let (q, to) = match p[1] {
                    "above" => (z + glam::Vec2::from_angle(k * 1.6).rotate(a - z), z),
                    "street" | "lane" => (a.lerp(z, (k * secs * 1.6 / a.distance(z)).min(0.8)), z),
                    _ => { let side = (z - a).normalize().perp() * ((k - 0.5) * 3.0); (a + side, z + side * 0.3) }
                };
                let to = at(to.into(), 0.0);
                let (pos, eye) = (at(q.into(), up), Vec3::new(to.x, eye.y, to.z));
                r.frame(&Cam { pos, fwd: (eye - pos).normalize() }, 14.0 + f as f32 / 60.0, true, true, 1500000.0, f % 2 == 0);
                if f % 2 == 0 {
                    pipe.write_all(&r.frame_pixels()).unwrap();
                }
            }
            drop(pipe);
            ff.wait().unwrap();
            continue;
        }
        let v: Vec<f32> = p[1..7].iter().map(|x| x.parse().unwrap()).collect();
        let mut q = *start;
        q.set("sun_elev", v[5]);
        if let Some(t) = p.get(7) {
            q.apply_text(t);
        }
        *r.params.borrow_mut() = q;
        r.sun.set(q.sun_dir());
        let mut y = r.year.get();
        y[0] = p.get(8).and_then(|d| d.parse().ok()).unwrap_or(165.0);
        r.year.set(y);
        // and how hard it rains
        let rain: f32 = p.get(9).and_then(|d| d.parse().ok()).unwrap_or(0.0);
        r.weather.set(weather::Weather { on: rain > 0.0, rain, cloud: (rain * 3.0).min(1.0), wet: (rain * 2.0).min(1.0), river: 0.0 });
        let cam = cam_over(v[0], v[1], v[2], v[3], v[4]);
        let t0 = Instant::now();
        for k in 0..60 {
            r.frame(&cam, 10.0 + k as f32 / 60.0, true, true, 1500000.0, k == 59);
        }
        let px = r.frame_pixels();
        studio::write_png(&format!("out/look_{}.png", p[0]), &px, r.w, r.h);
        println!("LOOK {} at {:.0} {:.1} {:.0}, {:.1} s", p[0], cam.pos.x, cam.pos.y, cam.pos.z, t0.elapsed().as_secs_f32());
    }
}
// a flight: lines `seconds x height z yaw pitch sun [caption...]`; the camera goes through them smoothly. A line `cut [day] [rain]` starts
// again somewhere else. out/<name>_raw.mp4 and .srt
pub fn fly(r: &Renderer, start: &Params, list: &str, name: &str) {
    struct Key { t: f32, v: [f32; 6], say: String }
    let mut parts: Vec<(f32, f32, Vec<Key>)> = vec![];
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.split_whitespace().collect();
        if p[0] == "cut" || parts.is_empty() {
            let n = |i: usize, d: f32| if p[0] == "cut" { p.get(i).and_then(|x| x.parse().ok()).unwrap_or(d) } else { d };
            parts.push((n(1, 165.0), n(2, 0.0), vec![]));
        }
        if p[0] == "river" {
            // down a river: `river x z metres seconds height pitch sun caption`, in the middle of it, eyes ahead
            let n: Vec<f32> = p[1..8].iter().map(|x| x.parse().unwrap()).collect();
            let (mut x, mut z) = (n[0], n[1]);
            let mut way: Vec<[f32; 2]> = vec![];
            for _ in 0..(n[2] / 8.0) as usize + 12 {
                let Some(v) = world::river_at(x, z) else { break };
                (x, z) = (v.mid[0], v.mid[1]);
                way.push([x, z]);
                (x, z) = (x + v.way[0] * 8.0, z + v.way[1] * 8.0);
            }
            if way.len() < 20 {
                println!("no river at {} {}", n[0], n[1]);
                continue;
            }
            // the bends are cut a little, as one flies
            let calm = |i: usize, r: i32| -> [f32; 2] { let mut s = [0.0; 3]; for k in -r..=r { let q = way[(i as i32 + k).clamp(0, way.len() as i32 - 1) as usize]; let w = (r + 1 - k.abs()) as f32; s = [s[0] + q[0] * w, s[1] + q[1] * w, s[2] + w]; } [s[0] / s[2], s[1] / s[2]] };
            let m = way.len().saturating_sub(12).max(2);
            println!("river of {} m from {:.0} {:.0} to {:.0} {:.0}", m * 8, way[0][0], way[0][1], way[m - 1][0], way[m - 1][1]);
            let mut yaw = 0.0f32;
            for i in (0..m).step_by(5) {
                let (a, b) = (calm(i, 3), calm(i + 9, 8));
                let y = (b[0] - a[0]).atan2(b[1] - a[1]).to_degrees();
                yaw = if i == 0 { y } else { yaw + (y - yaw + 180.0).rem_euclid(360.0) - 180.0 };
                parts.last_mut().unwrap().2.push(Key { t: i as f32 / (m - 1) as f32 * n[3], v: [a[0], n[4], a[1], yaw, n[5], n[6]], say: p[8..].join(" ") });
            }
            continue;
        }
        if p[0] == "walk" {
            // a walk between the trees: `walk x z metres seconds height pitch sun caption`. The way with the most room round it, near there
            let n: Vec<f32> = p[1..8].iter().map(|x| x.parse().unwrap()).collect();
            let day = parts.last().unwrap().0;
            let mut y = r.year.get();
            y[0] = day;
            r.year.set(y);
            let c = cam_over(n[0], n[4], n[1], 0.0, 0.0);
            for k in 0..8 { r.frame(&c, k as f32 / 60.0, true, true, 1500000.0, k == 7); }
            let mut best = (f32::MIN, [0.0f32; 3]);
            for i in 0..90 {
                let (d, a) = ((i as f32).sqrt() * 7.0, i as f32 * 2.39996);
                let from = glam::Vec2::new(n[0] + d * a.sin(), n[1] + d * a.cos());
                let trees = r.trees_at(from, n[2] + 9.0);
                for q in 0..24 {
                    let yaw = q as f32 * 15.0f32.to_radians();
                    let way = glam::Vec2::new(yaw.sin(), yaw.cos());
                    // free room along the way and a little beyond it, and no steep ground
                    let room = trees.iter().map(|t| { let v = t.0 - from; let u = v.dot(way).clamp(-1.0, n[2] + 5.0); (v - way * u).length() - t.1 }).fold(6.0f32, f32::min);
                    let (h0, h1, h2) = (land(from.x, from.y), land(from.x + way.x * n[2] * 0.5, from.y + way.y * n[2] * 0.5), land(from.x + way.x * n[2], from.y + way.y * n[2]));
                    if [h0, h1, h2].iter().any(|h| h.1 > h.0) { continue; }
                    let worth = room - 0.12 * ((h1.0 - h0.0).abs() + (h2.0 - h1.0).abs()) - 0.01 * d + 0.02 * trees.len().min(40) as f32;
                    if worth > best.0 { best = (worth, [from.x, from.y, yaw]); }
                }
            }
            let [x, z, yaw] = best.1;
            println!("walk from {x:.1} {z:.1} towards {:.0}, worth {:.1}", yaw.to_degrees(), best.0);
            for i in 0..=4 {
                let u = i as f32 / 4.0;
                let turn = (u * std::f32::consts::TAU).sin() * 9.0;
                parts.last_mut().unwrap().2.push(Key { t: u * n[3], v: [x + yaw.sin() * n[2] * u, n[4], z + yaw.cos() * n[2] * u, yaw.to_degrees() + turn, n[5], n[6]], say: p[8..].join(" ") });
            }
            continue;
        }
        if p[0] != "cut" {
            let n: Vec<f32> = p[..7].iter().map(|x| x.parse().unwrap()).collect();
            parts.last_mut().unwrap().2.push(Key { t: n[0], v: std::array::from_fn(|i| n[i + 1]), say: p[7..].join(" ") });
        }
    }
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &format!("out/{name}_raw.mp4")])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let t0 = Instant::now();
    let (mut say, mut done): (Vec<(f32, String)>, f32) = (vec![], 0.0);
    for (day, rain, keys) in parts.iter().filter(|p| p.2.len() > 1) {
        let end = keys.last().unwrap().t;
        let mut y = r.year.get();
        y[0] = *day;
        r.year.set(y);
        r.weather.set(weather::Weather { on: *rain > 0.0, rain: *rain, cloud: (*rain * 3.0).min(1.0), wet: (*rain * 2.0).min(1.0), river: 0.0 });
        // a rain of more than 1: a storm. An hour goes by in a few seconds, and the river rises and falls again
        let storm = *rain > 1.0;
        let mut wx = weather::Weather::default();
        world::set_rise(0.0);
        // smooth through all points, at the speed the neighbours ask for
        let at = |t: f32| -> ([f32; 6], usize) {
            let i = keys.iter().rposition(|k| k.t <= t).unwrap_or(0).min(keys.len() - 2);
            let (a, b) = (&keys[i], &keys[i + 1]);
            let k = ((t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
            let (p, n) = (&keys[i.saturating_sub(1)], &keys[(i + 2).min(keys.len() - 1)]);
            let v = std::array::from_fn(|j| {
                let d = b.t - a.t;
                let straight = b.v[j] - a.v[j];
                let ma = if i == 0 { straight } else { (b.v[j] - p.v[j]) / (b.t - p.t) * d };
                let mb = if i + 2 >= keys.len() { straight } else { (n.v[j] - a.v[j]) / (n.t - a.t) * d };
                let (k2, k3) = (k * k, k * k * k);
                (2.0 * k3 - 3.0 * k2 + 1.0) * a.v[j] + (k3 - 2.0 * k2 + k) * ma + (-2.0 * k3 + 3.0 * k2) * b.v[j] + (k3 - k2) * mb
            });
            (v, i)
        };
        // the ground under the way, so that the camera glides over hills instead of following each hump
        let ground = |x: f32, z: f32| { let (h, w) = land(x, z); h.max(w).max(0.0) };
        let smooth = |t: f32| -> f32 { (-8..=8).map(|k| { let (v, _) = at((t + k as f32 * 0.25).clamp(0.0, end)); ground(v[0], v[2]) * (1.0 - (k as f32 / 9.0).abs()) }).sum::<f32>() / 9.0 };
        for f in -60..(end * 60.0) as i32 {
            let t = (f as f32 / 60.0).max(0.0);
            let (v, i) = at(t);
            let y = (smooth(t) + v[1]).max(ground(v[0], v[2]) + 1.5);
            let (a, b) = (v[3].to_radians(), v[4].to_radians());
            let c = Cam { pos: Vec3::new(v[0], y, v[2]), fwd: Vec3::new(a.sin() * b.cos(), b.sin(), a.cos() * b.cos()).normalize() };
            let mut q = *start;
            q.set("sun_elev", v[5]);
            if *day < 60.0 || *day > 330.0 { q.set("mist", 0.25); q.set("haze", 0.7); }
            if storm {
                if f >= 0 {
                    let on = t > 2.0 && t < end * 0.45;
                    wx.ease(if on { 0.25 } else { 0.20 }, on as u32 as f32, if t > 0.5 && t < end * 0.45 { 1.0 } else { 0.0 });
                    if f % 120 == 0 { println!("  {t:3.0} s: rain {:.2}, river up {:.2} m", wx.rain, world::rise()); }
                }
                r.weather.set(wx);
            }
            *r.params.borrow_mut() = q;
            r.sun.set(q.sun_dir());
            r.frame(&c, 10.0 + done + f as f32 / 60.0, true, true, 1500000.0, f >= 0);
            if f >= 0 {
                pipe.write_all(&r.frame_pixels()).unwrap();
                if !keys[i].say.is_empty() && say.last().map_or(true, |s| s.1 != keys[i].say) {
                    say.push((done + t, keys[i].say.clone()));
                }
            }
        }
        world::set_rise(0.0);
        done += end;
    }
    drop(pipe);
    ff.wait().unwrap();
    let srt: String = say.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}\n\n", i + 1, caption(s.0), caption(say.get(i + 1).map_or(done, |n| n.0)), s.1)).collect();
    std::fs::write(format!("out/{name}.srt"), srt).unwrap();
    println!("FLIGHT {name}: {done:.0} s in {:.0} s", t0.elapsed().as_secs_f32());
}

fn caption(t: f32) -> String {
    let m = (t * 1000.0) as i32;
    format!("{:02}:{:02}:{:02},{:03}", m / 3600000, m / 60000 % 60, m / 1000 % 60, m % 1000)
}
// One kind of bird: stands, takes off, flies, glides, soars, comes down again, with the camera beside it all the way. out/bird_<name>_raw.mp4
pub fn birds(r: &Renderer, start: &Params, name: &str, near: glam::Vec2) {
    use crate::birds::Mind;
    let mut q = *start;
    q.set("sun_elev", 34.0);
    q.set("fov", 30.0);
    *r.params.borrow_mut() = q;
    r.sun.set(q.sun_dir());
    let dry = std::env::var("DRY").is_ok(); // only what it does, no pictures
    // the trees of the place have to stand before one can look for a gap between them
    r.frame(&cam_over(near.x, 60.0, near.y, 0.0, -20.0), 1.0, true, true, 1500000.0, true);
    let mut mine = r.birds.borrow_mut().take().expect("no birds");
    let kind = mine.kind(name).unwrap_or_else(|| panic!("no bird {name}"));
    let water = mine.swims(kind);
    // grazed short, or nothing would be seen of a small one
    q.set("grass_height", (mine.span(kind) * 0.11).clamp(0.04, 0.16));
    if water { q.set("waves", 0.16); }
    r.set_params(&q);
    // a level open place (or calm water near a bank) to start from and to come down on
    let mut best = (f32::MAX, glam::Vec2::ZERO);
    for k in 0..60000 {
        let (rad, an) = ((k as f32).sqrt() * 11.0, k as f32 * 2.3999632);
        let at = near + glam::Vec2::new(rad * an.cos(), rad * an.sin());
        let (h, wet) = crate::birds::floor(at.x, at.y);
        if wet != water || (!water && h < 4.0) {
            continue;
        }
        let round = |d: f32| (0..10).map(move |i| { let a = i as f32 * 0.6283; crate::birds::floor(at.x + a.sin() * d, at.y + a.cos() * d) });
        let bad = round(if water { 6.0 } else { 12.0 }).chain(round(if water { 15.0 } else { 45.0 })).map(|f| (f.0 - h).abs() + if f.1 != wet { 2.0 } else { 0.0 }).fold(0.0, f32::max)
            + if water && !round(160.0).any(|f| !f.1) { 3.0 } else { 0.0 }
            ;
        if bad > best.0.min(1.6) {
            continue;
        }
        let bad = bad + if water { 0.0 } else { let near = r.near_trunks(at, 85.0); near.len().min(64) as f32 * 0.12 + near.iter().filter(|t| (glam::Vec2::new(t.0.x, t.0.z) - at).length() < 30.0).count() as f32 };
        if bad < best.0 {
            best = (bad, at);
        }
        if best.0 < if water { 0.3 } else { 1.6 } {
            break;
        }
    }
    let at = best.1;
    println!("FILM {name} at {:.0} {:.0}, height {:.1}, uneven {:.2}", at.x, at.y, crate::birds::floor(at.x, at.y).0, best.0);
    if let Some(f) = &r.flora {
        f.clear(&r.gpu.queue, at.x, at.y);
    }
    // everything comes up anew, now that the clearing is known
    r.frame(&cam_over(at.x + 3000.0, 100.0, at.y, 0.0, -20.0), 1.0, true, true, 1500000.0, true);
    let sun = q.sun_dir();
    let i = mine.add(kind, at.x, at.y, sun.x.atan2(sun.z) + 2.2, 0.0, 77);
    mine.tell(i, Mind::Rest, 30.0, at);
    let (span, high) = (mine.span(kind), mine.usual(kind));
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "15", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &format!("out/bird_{name}_raw.mp4")])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let (mut eye, mut look) = (Vec3::ZERO, mine.all[i].body);
    let mut say: Vec<(f32, String)> = vec![];
    let (mut down, mut f) = (f32::MAX, -60i32);
    let (mut sat, mut next, mut branch) = (false, f32::MAX, None);
    let mut through = 0; // pictures in which it is inside a crown
    r.canopy.update(&r.gpu, Vec3::new(at.x, 0.0, at.y), 0.0);
    wait(&r.gpu);
    let t0 = Instant::now();
    loop {
        let t = f as f32 / 60.0;
        if f == 6 * 60 { mine.tell(i, Mind::Roam, high, at); }
        if f == 34 * 60 { mine.tell(i, Mind::Land, high, at); }
        r.canopy.update(&r.gpu, Vec3::new(at.x, 0.0, at.y), 20.0 + t);
        mine.tops = r.canopy.tops.borrow().clone();
        mine.step(1.0 / 60.0);
        let bird = mine.look(i);
        let doing = mine.doing(i).to_string();
        if bird.3 == Mind::Roam && bird.0.y < mine.tops.top(bird.0.x, bird.0.z) - 1.0 && !doing.starts_with("takeoff") { through += 1; }
        let rest = !(doing.starts_with("flap") || doing.starts_with("glide") || doing.starts_with("soar") || doing.starts_with("dive"));
        if t > 35.0 && branch.is_none() && bird.3 == Mind::Rest && !doing.starts_with("landing") && down > 1.0e6 { down = t; }
        if t > down + 8.0 || t > 170.0 {
            if let Some(g) = mine.gap(i) { println!("  sits {:.1} cm beside and {:.1} cm above its branch", glam::Vec2::new(g.x, g.z).length() * 100.0, g.y * 100.0); }
            // and once more, this time into a tree, if it is one that sits on branches and there is one near
            let grip = mine.grip(mine.all[i].kind).filter(|_| !sat && t < 120.0);
            let Some(s) = grip.and_then(|g| (0..70).find_map(|k| { let o = glam::Vec2::new((k as f32 * 2.39996).sin(), (k as f32 * 2.39996).cos()) * 24.0 * (k as f32).sqrt(); perch::seat(r, at + o, 24.0, g, &mine.tops, 5 + k) })) else { break };
            (sat, down) = (true, f32::MAX);
            (next, branch) = (t + 14.0, Some(s));
            println!("  a branch {:.1} m up, {:.0} m away", s.rest.y, glam::Vec2::new(s.foot.x - at.x, s.foot.z - at.y).length());
            mine.tell(i, Mind::Roam, high, at);
        }
        if t > next {
            if let Some(s) = branch.take() {
                mine.tell(i, Mind::Land, high, glam::Vec2::new(s.foot.x, s.foot.z));
                mine.sit(i, s, false);
            }
        }
        // beside it and a little ahead; on the ground closer and slowly round it
        let side = Vec3::new(bird.1.z, 0.0, -bird.1.x);
        let a = t * 0.16;
        let far = if rest { span * 1.35 + 0.35 } else { span * 2.3 + 0.4 };
        let want = if rest && doing.starts_with("perch") {
            // in front of it, where the air is free
            let a = (t * 0.35).sin() * 0.45;
            bird.0 + (bird.1 * a.cos() + side * a.sin()) * far * 1.25 + Vec3::Y * (span * 0.10 + 0.06)
        } else if rest { bird.0 + (bird.1 * a.cos() + side * a.sin()) * far + Vec3::Y * (span * 0.12 + 0.12) } else { bird.0 + side * far * (0.85 + 0.25 * (t * 0.21).sin()) + bird.1 * far * (0.75 * (t * 0.17).cos()) + Vec3::Y * span * (0.45 + 0.75 * (t * 0.13).sin()) };
        if f == -60 { eye = want; }
        let k = 1.0 - (-1.0f32 / 60.0 * if rest { 2.2 } else { 4.0 }).exp();
        // it flies on while the camera swings: the way of the bird is taken along whole
        eye += (want - eye) * k + if rest { Vec3::ZERO } else { (bird.0 - look) * (1.0 - k) };
        look = bird.0;
        let gy = { let f = crate::birds::floor(eye.x, eye.z); f.0 + if f.1 { 0.6 } else { 0.45 } };
        eye.y = eye.y.max(gy);
        if !rest { eye.y = eye.y.max(mine.tops.top(eye.x, eye.z).min(bird.0.y + 1.5) + 0.5); }
        let cam = Cam { pos: eye, fwd: (look - eye).normalize() };
        let doing_now = doing.clone();
        *r.birds.borrow_mut() = Some(mine);
        if !dry || f % 10 == 0 { r.frame(&cam, 20.0 + t, true, true, 1500000.0, f >= 0 && !dry); }
        if dry && f % 60 == 0 { println!("  {t:3.0} {doing:20} from home {:5.1} over ground {:5.1}", glam::Vec2::new(bird.2.x - at.x, bird.2.z - at.y).length(), bird.2.y - crate::birds::floor(bird.2.x, bird.2.z).0); }
        if f >= 0 && !dry { pipe.write_all(&r.frame_pixels()).unwrap(); }
        mine = r.birds.borrow_mut().take().unwrap();
        let doing = doing_now;
        if f >= 0 && say.last().map_or(true, |s| s.1 != doing) { say.push((t, doing)); }
        f += 1;
    }
    drop(pipe);
    ff.wait().unwrap();
    let end = f as f32 / 60.0;
    let nice = |s: &str| s.replace('_', " ");
    let srt: String = say.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}: {}\n\n", i + 1, caption(s.0), caption(say.get(i + 1).map_or(end, |n| n.0)), nice(name), nice(&s.1))).collect();
    std::fs::write(format!("out/bird_{name}.srt"), srt).unwrap();
    println!("FILM {name}: {end:.0} s in {:.0} s; {:.1} s inside crowns; {}", t0.elapsed().as_secs_f32(), through as f32 / 60.0, say.iter().map(|s| format!("{:.0} {}", s.0, s.1)).collect::<Vec<_>>().join(", "));
}

// One year at a place, again and again for every line of the list: `name x height z yaw pitch`. Leaves come, turn and fall, snow comes down
// the mountains, showers pass. Each place keeps the screen for `secs`. out/year_raw.mp4 and .srt
pub fn year(r: &Renderer, start: &Params, list: &str, secs: f32) {
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "out/year_raw.mp4"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let (mut say, mut t): (Vec<(f32, String)>, f32) = (vec![], 0.0);
    let t0 = Instant::now();
    let months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.split_whitespace().collect();
        let v: Vec<f32> = p[1..6].iter().map(|x| x.parse().unwrap()).collect();
        let cam = cam_over(v[0], v[1], v[2], v[3], v[4]);
        let n = (secs * 60.0) as i32;
        let mut wx = weather::Weather::default();
        for f in -50..n {
            let u = f.max(0) as f32 / n as f32;
            let day = 75.0 + 365.0 * u;
            let d = if day > 365.0 { day - 365.0 } else { day };
            // the sun at two in the afternoon, at 45 degrees north: the shadows of the year
            let tilt = (23.4f32 * ((d - 81.0) * 0.0172142).sin()).to_radians();
            let (lat, hour) = (45.0f32.to_radians(), 32.0f32.to_radians());
            let el = (lat.sin() * tilt.sin() + lat.cos() * tilt.cos() * hour.cos()).asin();
            let az = (tilt.cos() * hour.sin()).atan2(-(tilt.sin() * lat.cos() - tilt.cos() * lat.sin() * hour.cos()));
            let mut q = *start;
            q.set("sun_elev", el.to_degrees());
            q.set("sun_azim", (180.0 + az.to_degrees()).rem_euclid(360.0));
            *r.params.borrow_mut() = q;
            r.sun.set(q.sun_dir());
            let mut y = r.year.get();
            y[0] = d;
            r.year.set(y);
            // three showers in a year are enough to see
            let shower = [(128.0f32, 9.0f32), (262.0, 8.0), (318.0, 8.0)].iter().map(|s| (1.0 - ((day - s.0) / s.1).abs()).max(0.0)).fold(0.0, f32::max);
            wx.ease(0.25, (shower * 2.0).min(1.0), (shower * 4.0).min(1.0));
            r.weather.set(wx);
            r.frame(&cam, 10.0 + f as f32 / 60.0, true, true, 1500000.0, f >= 0);
            if f >= 0 {
                pipe.write_all(&r.frame_pixels()).unwrap();
                let m = months[((d / 30.42) as usize).min(11)].to_string();
                if say.last().map_or(true, |s| s.1 != m) {
                    say.push((t, m));
                }
                t += 1.0 / 60.0;
            }
        }
    }
    drop(pipe);
    ff.wait().unwrap();
    let srt: String = say.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}\n\n", i + 1, caption(s.0), caption(say.get(i + 1).map_or(t, |n| n.0)), s.1)).collect();
    std::fs::write("out/year.srt", srt).unwrap();
    println!("FILM year: {t:.0} s in {:.0} s", t0.elapsed().as_secs_f32());
}

// A wood over many years from one place: `name x height z yaw pitch day`, `secs` for each, `years` in all. Patches grow up, thin out, fall and
// come again. out/grow_raw.mp4 and .srt
pub fn grow(r: &Renderer, start: &Params, list: &str, secs: f32, years: f32) {
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "fast", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "out/grow_raw.mp4"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut pipe = ff.stdin.take().unwrap();
    let (mut say, mut t): (Vec<(f32, String)>, f32) = (vec![], 0.0);
    let t0 = Instant::now();
    for l in std::fs::read_to_string(list).expect("no list").lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let p: Vec<&str> = l.split_whitespace().collect();
        let v: Vec<f32> = p[1..7].iter().map(|x| x.parse().unwrap()).collect();
        let cam = cam_over(v[0], v[1], v[2], v[3], v[4]);
        let mut y = r.year.get();
        y[0] = v[5];
        r.year.set(y);
        let mut q = *start;
        q.set("sun_elev", 38.0);
        *r.params.borrow_mut() = q;
        r.sun.set(q.sun_dir());
        let n = (secs * 60.0) as i32;
        for f in -60..n {
            // a moment of standstill at both ends
            let u = ((f as f32 / n as f32 - 0.06) / 0.88).clamp(0.0, 1.0);
            let at = (u * years * 2.0).floor() * 0.5;
            if f == -60 || at != r.years.get() && f % 3 == 0 {
                r.grow(at);
            }
            r.frame(&cam, 10.0 + f as f32 / 60.0, true, true, 1500000.0, f >= 0);
            if f >= 0 {
                pipe.write_all(&r.frame_pixels()).unwrap();
                let m = match (r.years.get() / 10.0) as i32 * 10 { 0 => "Today".to_string(), k => format!("In {k} years") };
                if say.last().map_or(true, |s| s.1 != m) {
                    say.push((t, m));
                }
                t += 1.0 / 60.0;
            }
        }
    }
    drop(pipe);
    ff.wait().unwrap();
    r.grow(0.0);
    let srt: String = say.iter().enumerate().map(|(i, s)| format!("{}\n{} --> {}\n{}\n\n", i + 1, caption(s.0), caption(say.get(i + 1).map_or(t, |n| n.0)), s.1)).collect();
    std::fs::write("out/grow.srt", srt).unwrap();
    println!("FILM grow: {t:.0} s in {:.0} s", t0.elapsed().as_secs_f32());
}
