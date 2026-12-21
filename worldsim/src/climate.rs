// Warmth by how far north, how high and how far from the sea; wind in belts; rain where the air is wet and has to rise.
use crate::grid::*;

// the share of the way from the warm middle (0) to the cold ends (90 degrees)
pub fn latitude(y: f32, warm: f32) -> f32 {
    let c = ((y - warm) * std::f32::consts::TAU).cos();
    45.0 * (1.0 - c)
}
pub struct Climate {
    pub warm: Field,  // mean of the year, degrees
    pub swing: Field, // half the difference between the warmest and the coldest month
    pub rain: Field,  // mm a year
    pub summer: Field, // the share of the rain that falls in the warm half
    pub run: Field,   // what is left of it for the rivers, mm a year
    air: Vec<Field>,  // the water in it, to go on from
}
const M: usize = 256;
// cold: how much colder than today all of it is; middle: where the warm belt lies (0..1 from top to bottom)
pub fn climate(h: &Field, sea: f32, middle: f32, cold: f32, seed: u32, n: usize, last: Option<&Climate>) -> Climate {
    let g = h.to(M);
    let hi = Field { n: M, v: g.v.iter().map(|x| (x - sea).max(0.0)).collect() };
    let water = Field { n: M, v: h.to(M).v.iter().map(|x| 1.0 - step(sea - 12.0, sea + 12.0, *x)).collect() };
    let near = water.blur(9.0);
    let near = Field { n: M, v: near.v.iter().map(|x| step(0.0, 0.55, *x)).collect() };
    let lat = |y: usize, shift: f32| latitude((y as f32 + 0.5) / M as f32, middle + shift);
    let base = |l: f32| 28.0 - 0.00415 * l * l - cold * (0.6 + l / 110.0);
    let mut halves = vec![];
    let mut air = vec![];
    let up = hi.blur(1.2);
    for half in [0.022f32, -0.022] {
        // the belts move with the sun
        let wind: Vec<(f32, f32)> = (0..M * M).map(|i| {
            let (x, y) = (i % M, i / M);
            let l = lat(y, half);
            let a = (std::f32::consts::PI * l / 30.0).sin();
            let to_pole = if lat((y + 1) % M, half) > l { 1.0 } else { -1.0 };
            let (fx, fy) = (x as f32 / M as f32, y as f32 / M as f32);
            let s = seed + (half > 0.0) as u32;
            (-a * 1.1 + 0.35 * fbm(fx, fy, 3, 2, 0.5, s), -a * 0.45 * to_pole + 0.35 * fbm(fx, fy, 3, 2, 0.5, s + 7))
        }).collect();
        let t = Field::make(M, |x, y| base(lat(y, half)) - hi.v[y * M + x] * 0.0078);
        let most = |t: f32| 5.0 * (0.0605 * t).exp() + 0.6;
        let mut q = last.map_or_else(|| Field::make(M, |x, y| most(t.v[y * M + x]) * 0.6), |l| l.air[halves.len()].clone());
        let (long, count) = if last.is_some() { (70, 25) } else { (260, 60) };
        let mut rain = Field::new(M, 0.0);
        for k in 0..long {
            let old = q.clone();
            let mut fall = Field::new(M, 0.0);
            let (qv, tv, uv) = (&mut q, &t, &up);
            let f: Vec<(f32, f32)> = {
                use rayon::prelude::*;
                (0..M * M).into_par_iter().map(|i| {
                    let (x, y) = ((i % M) as i32, (i / M) as i32);
                    let (u, v) = wind[i];
                    let mut a = old.line(x as f32 - u, y as f32 - v);
                    let full = most(tv.v[i]);
                    let l = lat(y as usize, half);
                    // air rises where the winds meet, and sinks between
                    let lift = 1.0 + 2.6 * (-(l / 9.0).powi(2)).exp() - 0.62 * (-((l - 28.0) / 8.0).powi(2)).exp() + 2.0 * (-((l - 56.0) / 16.0).powi(2)).exp();
                    let rise = (uv.line(x as f32 + u, y as f32 + v) - uv.line(x as f32 - u, y as f32 - v)).max(-150.0) * 0.5;
                    let wet = (a / full).clamp(0.0, 1.5);
                    let mut p = a * 0.0105 * lift * (0.35 + wet) * wet.sqrt() + a * (rise.max(0.0) * 0.0015).min(0.30);
                    p *= 1.0 - (-rise * 0.004).clamp(0.0, 0.75);
                    p += (a - p - full).max(0.0) * 0.6;
                    p = p.min(a * 0.6);
                    a -= p;
                    // the sea gives it back, forests a part of what they get
                    let w = water.v[i];
                    a += (full * 0.86 - a).max(0.0) * 0.11 * w + p * 0.60 * (1.0 - w);
                    (a, p)
                }).collect()
            };
            for (i, (a, p)) in f.into_iter().enumerate() {
                (qv.v[i], fall.v[i]) = (a, p);
            }
            if k >= long - count {
                rain.v.iter_mut().zip(&fall.v).for_each(|(r, p)| *r += p / count as f32);
            }
        }
        halves.push(rain.blur(1.0));
        air.push(q);
    }
    let (a, b) = (halves.remove(0), halves.remove(0));
    // a half year: warm where the sun is
    let rough = |x: f32, y: f32| 1.0 + 0.16 * fbm(x, y, 12, 3, 0.5, seed + 31);
    let year = Field::make(M, |x, y| (a.v[y * M + x] + b.v[y * M + x]) * 0.5 * 6400.0);
    let first = Field::make(M, |x, y| a.v[y * M + x] / (a.v[y * M + x] + b.v[y * M + x]).max(1e-6));
    let near_n = near.to(n);
    let rain = { let y = year.to(n); Field::make(n, |i, j| (y.v[j * n + i] * rough(i as f32 / n as f32, j as f32 / n as f32)).clamp(8.0, 4500.0)) };
    let hn = h.to(n);
    let warm = Field::make(n, |x, y| base(latitude((y as f32 + 0.5) / n as f32, middle)) - (hn.v[y * n + x] - sea).max(0.0) * 0.0078);
    let swing = Field::make(n, |x, y| { let l = latitude((y as f32 + 0.5) / n as f32, middle); 1.0 + l * (0.07 + 0.26 * (1.0 - near_n.v[y * n + x])) });
    // which side of the middle: on the one the first half is the warm one
    let summer = { let f = first.to(n); Field::make(n, |x, y| { let v = (y as f32 + 0.5) / n as f32 - middle; let south = (v * std::f32::consts::TAU).sin() > 0.0; let k = f.v[y * n + x]; if south { k } else { 1.0 - k } }) };
    let run = Field::make(n, |x, y| { let i = y * n + x; left(rain.v[i], warm.v[i]) });
    Climate { warm, swing, rain, summer, run, air }
}
// what could dry up in a year
pub fn thirst(t: f32) -> f32 {
    (420.0 * (0.052 * t).exp()).clamp(120.0, 2200.0)
}
pub fn left(p: f32, t: f32) -> f32 {
    let e = thirst(t);
    (p - p / (1.0 + (p / e).powf(2.2)).powf(1.0 / 2.2)).max(p * 0.02)
}
