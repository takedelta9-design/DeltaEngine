// `seam`: is there a ring around the camera? Level meadow from many places; points of known distance on the ground are looked up in the
// picture and their brightness, colour and roughness compared with those 2 m nearer. Whatever is fixed to the land averages out over the
// places, whatever is fixed to the camera stays.
use super::*;

pub fn run(r: &Renderer) {
    r.sun.set(sun_dir(38.0));
    let tn = (r.fov_y * 0.5).tan();
    let (w, h) = (r.w as f32, r.h as f32);
    let want: usize = std::env::var("SEAM_VIEWS").ok().and_then(|s| s.parse().ok()).unwrap_or(24);
    // level open places around the green meadow
    let trees: Vec<(f32, f32)> = r.cpu_inst.iter().filter(|i| f32::from_bits(i[1]) > -1.0e6).map(|i| (f32::from_bits(i[0]), f32::from_bits(i[2])))
        .filter(|t| (t.0 - 520.0).hypot(t.1 - 920.0) < 1250.0).collect();
    let mut sites = Vec::new();
    for k in 1..6000 {
        let (rad, an) = ((k as f32).sqrt() * 14.0, k as f32 * 2.3999632);
        let (x, z) = (520.0 + rad * an.cos(), 920.0 + rad * an.sin());
        let f = (k as f32 * 1.7).sin_cos();
        let h0 = terrain_h(x, z);
        let open = |d: f32| {
            let (px, pz) = (x + f.1 * d, z + f.0 * d);
            let ph = terrain_h(px, pz);
            ph > 6.0 && (ph - h0).abs() < 0.3 + d * 0.07
        };
        let clear = || trees.iter().all(|t| {
            let (dx, dz) = (t.0 - x, t.1 - z);
            let (along, side) = (dx * f.1 + dz * f.0, (dz * f.1 - dx * f.0).abs());
            along < -12.0 || along > 95.0 || side > 7.0 + along.max(0.0) * 0.25
        });
        if (0..=10).all(|i| open(i as f32 * 9.0)) && clear() && sites.iter().all(|s: &(f32, f32, f32, f32)| (s.0 - x).hypot(s.1 - z) > 25.0) {
            sites.push((x, z, f.1, f.0));
            if sites.len() == want {
                break;
            }
        }
    }
    println!("{} places", sites.len());
    let gamma_lut: [f32; 256] = std::array::from_fn(|i| (i as f32 / 255.0).powf(2.2));
    for eye in [1.7f32, 5.0, 30.0] {
        let (lo, hi) = ([2, 4, 18][(eye > 2.0) as usize + (eye > 6.0) as usize], 90);
        let bins: Vec<f32> = (lo / 2..hi / 2).map(|b| b as f32 * 2.0).collect();
        // per place and ring: brightness, red over green, roughness
        let mut all: Vec<Vec<Option<[f32; 3]>>> = Vec::with_capacity(sites.len());
        for s in &sites {
            let pos = Vec3::new(s.0, terrain_h(s.0, s.1) + eye, s.1);
            let pitch: f32 = if eye > 6.0 { -0.75 } else { -0.35 };
            let fwd = Vec3::new(s.2, pitch, s.3).normalize();
            let cam = Cam { pos, fwd };
            for i in 0..5 {
                r.frame(&cam, 4.0, true, true, 1500000.0, i == 4);
                wait(&r.gpu);
            }
            let px = r.frame_pixels();
            let right = fwd.cross(Vec3::Y).normalize();
            let up = right.cross(fwd);
            all.push(bins.iter().map(|&b| {
                let (mut l, mut l2, mut red, mut grn, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for i in 0..1500 {
                    let (d, a) = (b + (i as f32 * 0.618034).fract() * 2.0, ((i as f32 * 0.7548777).fract() - 0.5) * 0.5);
                    let (sa, ca) = a.sin_cos();
                    let (x, z) = (pos.x + (s.2 * ca - s.3 * sa) * d, pos.z + (s.3 * ca + s.2 * sa) * d);
                    let v = Vec3::new(x, terrain_h(x, z) + 0.15, z) - pos;
                    let k = v.dot(fwd);
                    if k < 0.1 { continue; }
                    let (u, t) = ((v.dot(right) / k / (tn * w / h) * 0.5 + 0.5) * w, (0.5 - v.dot(up) / k / tn * 0.5) * h);
                    if u < 0.0 || t < 0.0 || u >= w || t >= h { continue; }
                    let o = (t as usize * r.w as usize + u as usize) * 4;
                    let r_lin = gamma_lut[px[o] as usize];
                    let g_lin = gamma_lut[px[o + 1] as usize];
                    let b_lin = gamma_lut[px[o + 2] as usize];
                    let y = 0.2126 * r_lin + 0.7152 * g_lin + 0.0722 * b_lin;
                    l += y; l2 += y * y; red += r_lin; grn += g_lin; n += 1.0;
                }
                (n > 250.0).then(|| [l / n, red / grn.max(1e-4), ((l2 / n - (l / n) * (l / n)).max(0.0)).sqrt() / (l / n).max(1e-4)])
            }).collect());
        }
        let med = |mut v: Vec<f32>| { v.sort_by(f32::total_cmp); if v.is_empty() { 0.0 } else { v[v.len() / 2] } };
        println!("\neye {} m up\n{:>8}{:>12}{:>9}{:>10}{:>9}{:>11}{:>9}", eye, "metres", "brightness", "step %", "red/green", "step %", "roughness", "step %");
        let mut worst = [(0.0f32, 0.0f32); 3];
        for (j, b) in bins.iter().enumerate() {
            let val = |q: usize| med(all.iter().filter_map(|p| p[j].map(|v| v[q])).collect());
            let step = |q: usize| if j == 0 { 0.0 } else { 100.0 * (med(all.iter().filter_map(|p| Some((p[j]?[q].max(1e-4) / p[j - 1]?[q].max(1e-4)).ln())).collect()).exp() - 1.0) };
            let (v, s) = ([val(0), val(1), val(2)], [step(0), step(1), step(2)]);
            if v[0] == 0.0 { continue; }
            for q in 0..3 { if s[q].abs() > worst[q].0.abs() { worst[q] = (s[q], *b); } }
            println!("{:>8}{:>12.4}{:>9.1}{:>10.3}{:>9.1}{:>11.3}{:>9.1}{}", b, v[0], s[0], v[1], s[1], v[2], s[2], if s[0].abs() > 3.0 { "  <" } else { "" });
        }
        println!("worst: brightness {:.1}% at {} m, colour {:.1}% at {} m, roughness {:.1}% at {} m", worst[0].0, worst[0].1, worst[1].0, worst[1].1, worst[2].0, worst[2].1);
    }
}
