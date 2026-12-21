// `treeworld views <tag>`: the ten fixed views of the overhaul, each as a picture with its frame time, in out/views/<tag>/.
// The same ten are kept for the whole project as the before and after. `VIEW=3` draws only the fourth; `VIEWS_FAST=1` skips the timing.
use super::*;

pub struct View {
    pub name: &'static str,
    pub cam: Cam,
    pub sun: f32,
}

// the biggest tree near a place: where it stands and how large it is
fn big_tree(r: &Renderer, x0: f32, z0: f32) -> (Vec3, f32) {
    let mut best = (f32::MAX, Vec3::ZERO, 1.0f32);
    for i in &r.cpu_inst {
        let sc = 0.40 + ((i[3] >> 4) & 127) as f32 / 127.0 * 1.15;
        let var = i[3] & 15;
        if sc < 1.15 || var > 2 || f32::from_bits(i[1]) < -1.0e6 {
            continue;
        }
        let (x, z) = (f32::from_bits(i[0]), f32::from_bits(i[2]));
        let d = (x - x0).powi(2) + (z - z0).powi(2);
        if d < best.0 {
            best = (d, Vec3::new(x, f32::from_bits(i[1]), z), sc);
        }
    }
    (best.1, best.2)
}

pub fn list(r: &Renderer) -> Vec<View> {
    // SPOTS="name,x,z,height above the ground,fx,fy,fz,sun;...": these instead of the fixed ones
    if let Ok(s) = std::env::var("SPOTS") {
        return s
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                let (name, rest) = s.trim().split_once(',').expect("SPOTS");
                let v: Vec<f32> = rest.split(',').map(|x| x.trim().parse().expect("SPOTS: not a number")).collect();
                let cam = Cam { pos: Vec3::new(v[0], land(v[0], v[1]).0.max(land(v[0], v[1]).1) + v[2], v[1]), fwd: Vec3::new(v[3], v[4], v[5]).normalize() };
                View { name: name.to_string().leak(), cam, sun: v[6] }
            })
            .collect();
    }
    let eye = |x: f32, z: f32, h: f32, f: [f32; 3]| Cam { pos: Vec3::new(x, ground(x, z) + h, z), fwd: Vec3::from_array(f).normalize() };
    let (t, _) = big_tree(r, 2560.0, 603.0);
    let s = sun_dir(42.0);
    // towards the trunk from the sunny side, at arm's length
    let side = Vec3::new(s.x, 0.0, s.z).normalize();
    let across = Vec3::new(-side.z, 0.0, side.x);
    let p1 = t + side * 1.25 + across * 0.35;
    let trunk = Cam { pos: Vec3::new(p1.x, ground(p1.x, p1.z) + 1.5, p1.z), fwd: (t + Vec3::new(0.0, 1.45, 0.0) + across * 0.25 - Vec3::new(p1.x, t.y + 1.5, p1.z)).normalize() };
    // from the shaded side of the same tree, up through its crown into the sun
    let p2 = t - side * 3.0 + across * 0.8;
    let crown = Cam { pos: Vec3::new(p2.x, ground(p2.x, p2.z) + 1.6, p2.z), fwd: (s * 0.75 + Vec3::Y * 0.55).normalize() };
    // the first beach on the way from the origin towards the sea, and the way out to sea there
    let out = Vec3::new(0.9, 0.0, 0.25).normalize();
    let mut b = Vec3::ZERO;
    let mut was_land = false;
    for i in 0..4000 {
        let p = out * (i as f32 * 2.0);
        let h = ground(p.x, p.z);
        if was_land && h < 0.3 {
            b = p;
            break;
        }
        was_land = h > 3.0 || (was_land && h > 0.3);
    }
    let along = Vec3::new(-out.z, 0.0, out.x);
    let beach = Cam { pos: Vec3::new(b.x, 0.0, b.z) - out * 4.0 + Vec3::Y * (ground(b.x - out.x * 4.0, b.z - out.z * 4.0).max(0.0) + 1.7), fwd: (out * 0.75 + along * 0.65 - Vec3::Y * 0.12).normalize() };
    let sea_p = b + out * 150.0;
    let sea = Cam { pos: Vec3::new(sea_p.x, 3.0, sea_p.z), fwd: (Vec3::new(s.x, 0.0, s.z).normalize() * 0.9 + out * 0.3 - Vec3::Y * 0.10).normalize() };
    vec![
        View { name: "01_trunk", cam: trunk, sun: 42.0 },
        View { name: "02_crown_sun", cam: crown, sun: 42.0 },
        View { name: "03_forest_floor", cam: eye(2490.0, 440.0, 1.3, [0.6, -0.3, -0.7]), sun: 42.0 },
        View { name: "04_forest_edge", cam: eye(2479.0, 447.0, 1.8, [0.7, 0.1, -0.7]), sun: 42.0 },
        View { name: "05_meadow", cam: eye(520.0, 920.0, 1.5, [0.7, -0.2, 0.5]), sun: 42.0 },
        View { name: "06_cliff", cam: eye(478.0, -960.0, 3.0, [0.4, 0.15, -0.9]), sun: 42.0 },
        View { name: "07_river_bank", cam: eye(1000.0, -40.0, 2.5, [-1.0, -0.12, 0.0]), sun: 42.0 },
        View { name: "08_over_canopy", cam: path(2.0, 40.0), sun: 42.0 },
        View { name: "09_high", cam: eye(0.0, 0.0, 1500.0, [0.9, -0.35, 0.25]), sun: 42.0 },
        View { name: "10_evening", cam: eye(2560.0, 603.0, 1.8, [0.9, 0.02, 0.3]), sun: 7.0 },
        View { name: "11_beach", cam: beach, sun: 42.0 },
        View { name: "12_open_sea", cam: sea, sun: 25.0 },
    ]
}

pub fn write_png(path: &str, px: &[u8], w: u32, h: u32) {
    let f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut wr = e.write_header().unwrap();
    // the alpha channel of a frame is not a coverage: make the picture opaque
    let mut v = px.to_vec();
    for c in v.chunks_mut(4) {
        c[3] = 255;
    }
    wr.write_image_data(&v).unwrap();
}

pub fn run(r: &Renderer, tag: &str) {
    let dir = format!("out/views/{}", tag);
    std::fs::create_dir_all(&dir).unwrap();
    let only: Option<usize> = std::env::var("VIEW").ok().and_then(|s| s.parse().ok());
    let fast = std::env::var("VIEWS_FAST").is_ok();
    let mut report = format!("{}x{} drawn at {}x{}\n", r.w, r.h, r.rw, r.rh);
    let mut rows: Vec<Vec<(&str, f64)>> = Vec::new();
    let mut order: Vec<&str> = Vec::new();
    let views = list(r);
    for (k, v) in views.iter().enumerate() {
        if only.is_some_and(|o| o != k) {
            continue;
        }
        r.sun.set(sun_dir(v.sun));
        for i in 0..40 {
            r.frame(&v.cam, 3.0 + i as f32 / 60.0, true, true, 1500000.0, false);
        }
        let mut ms = 0.0f32;
        if !fast {
            // GPU time of each part
            r.prof.on.set(true);
            r.prof.sums.borrow_mut().clear();
            // each part by the fastest quarter of its frames: what another program does on the card at the same time does not count
            let n = 120;
            let mut all: Vec<(&str, Vec<f64>)> = Vec::new();
            for i in 0..n {
                r.frame(&v.cam, 4.0 + i as f32 / 60.0, true, true, 1500000.0, false);
                for (k, t) in r.prof.sums.take() {
                    match all.iter_mut().find(|a| a.0 == k) {
                        Some(a) => a.1.push(t),
                        None => all.push((k, vec![t])),
                    }
                }
            }
            r.prof.on.set(false);
            let s: Vec<_> = all
                .into_iter()
                .map(|(k, mut t)| {
                    t.sort_by(f64::total_cmp);
                    let m = t.len().div_ceil(4);
                    (k, t[..m].iter().sum::<f64>() / m as f64)
                })
                .collect();
            for (k, _) in &s {
                if !order.contains(k) {
                    order.push(k);
                }
            }
            rows.push(s);
            // whole frames, one after the other, as a window without overlap would run them
            wait(&r.gpu);
            let t0 = Instant::now();
            for i in 0..60 {
                r.frame(&v.cam, 5.0 + i as f32 / 60.0, true, true, 1500000.0, false);
            }
            wait(&r.gpu);
            ms = t0.elapsed().as_secs_f32() * 1000.0 / 60.0;
        }
        // VIEWS_MOVE=metres per second: the picture is taken at the end of a second of walking sideways and turning, as a frame of a
        // moving camera looks, not after standing still
        if let Some(speed) = std::env::var("VIEWS_MOVE").ok().and_then(|s| s.parse::<f32>().ok()) {
            let right = v.cam.fwd.cross(Vec3::Y).normalize();
            for i in (1..=60).rev() {
                let f = i as f32 / 60.0;
                let (sn, cs) = (0.25 * f).sin_cos();
                let fwd = Vec3::new(v.cam.fwd.x * cs - v.cam.fwd.z * sn, v.cam.fwd.y, v.cam.fwd.x * sn + v.cam.fwd.z * cs);
                r.frame(&Cam { pos: v.cam.pos - right * (speed * f), fwd }, 6.0 - f, true, true, 1500000.0, false);
            }
        }
        r.frame(&v.cam, 6.0, true, true, 1500000.0, true);
        write_png(&format!("{}/{}.png", dir, v.name), &r.frame_pixels(), r.w, r.h);
        let line = format!("{:<18} {:>6.2} ms  {:>4.0} fps   cam {:.1},{:.1},{:.1}  fwd {:.2},{:.2},{:.2}\n", v.name, ms, 1000.0 / ms.max(0.01), v.cam.pos.x, v.cam.pos.y, v.cam.pos.z, v.cam.fwd.x, v.cam.fwd.y, v.cam.fwd.z);
        print!("{}", line);
        report += &line;
    }
    if !rows.is_empty() {
        report += "\nGPU ms per part, columns in the order above\n";
        for k in &order {
            report += &format!("{:<26}{}\n", k, rows.iter().map(|t| t.iter().find(|x| x.0 == *k).map_or(format!("{:>8}", "-"), |x| format!("{:>8.2}", x.1))).collect::<String>());
        }
        report += &format!("{:<26}{}\n", "all parts", rows.iter().map(|t| format!("{:>8.2}", t.iter().map(|x| x.1).sum::<f64>())).collect::<String>());
    }
    if only.is_none() {
        std::fs::write(format!("{}/times.txt", dir), &report).unwrap();
    }
    println!("{}", report);
}

// `treeworld clip <view> <seconds> <file.mp4>`: one of the fixed views as a film, the camera turning slowly: for what only shows when
// it moves (water, wind). Two frames are drawn for each one kept, so the picture gathers as it does in the window at 60 a second.
pub fn clip(r: &Renderer, k: usize, secs: f32, out: &str) {
    use std::io::Write;
    let views = list(r);
    let v = &views[k.min(views.len() - 1)];
    r.sun.set(sun_dir(v.sun));
    let mut ff = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", r.w, r.h), "-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "medium", "-crf", "21", "-maxrate", "8M", "-bufsize", "16M", "-pix_fmt", "yuv420p", out])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .expect("ffmpeg");
    let mut stdin = ff.stdin.take().unwrap();
    let cam_at = |t: f32| {
        let a = 0.22 * (t * 0.35).sin();
        let (sn, cs) = a.sin_cos();
        Cam { pos: v.cam.pos, fwd: Vec3::new(v.cam.fwd.x * cs - v.cam.fwd.z * sn, v.cam.fwd.y, v.cam.fwd.x * sn + v.cam.fwd.z * cs) }
    };
    for i in 0..40 {
        r.frame(&cam_at(0.0), 10.0 + i as f32 / 60.0 - 40.0 / 60.0, true, true, 1500000.0, false);
    }
    for f in 0..(secs * 30.0) as usize {
        let t = f as f32 / 30.0;
        r.frame(&cam_at(t - 1.0 / 60.0), 10.0 + t - 1.0 / 60.0, true, true, 1500000.0, false);
        r.frame(&cam_at(t), 10.0 + t, true, true, 1500000.0, true);
        stdin.write_all(&r.frame_pixels()).unwrap();
    }
    drop(stdin);
    ff.wait().unwrap();
    println!("wrote {}", out);
}
