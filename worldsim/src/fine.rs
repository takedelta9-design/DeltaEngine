// The last few million years, on finer and finer ground: valleys, ice ages, plains.
use crate::climate::*;
use crate::flow::*;
use crate::grid::*;
use crate::plates::*;
use crate::look::{self, Moment, Tape, Watch};
use crate::{ice, softness, works, End};
use rayon::prelude::*;

pub const LONG_AGO: f32 = 60.0; // million years: how long this part lasts

pub fn finish(mut f: Vec<Field>, mut level: f32, seed: u32, watch: &dyn Watch, mut tape: Tape) -> Result<(Field, f32), End> {
    let lift = f.pop().unwrap();
    let mut h = f[HIGH].clone();
    let mut c = climate(&h, level, 0.5, 0.0, seed, 512, None);
    let (mut done, mut left) = (0.0f32, LONG_AGO);
    const WORK: f32 = 46.0 * 1.0 + 26.0 * 4.2 + 5.0 * 19.0; // how long a round takes, counted in rounds of the first size
    for (n, rounds) in [(1024usize, 46usize), (2048, 26), (4096, 5)] {
        let s = Field::make(h.n, |x, y| { let (a, b) = h.slope(x as i32, y as i32); a.hypot(b) }).blur(1.0).to(n);
        let up = lift.to(n);
        h = h.to(n);
        let d = LONG / n as f32;
        // what the coarser ground could not show
        let z = level;
        h.each(|i, v| {
            let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
            *v += (s.v[i] * d * 0.6 + 1.0) * fbm(x, y, n as i32 / 8, 3, 0.7, seed + n as u32) * step(-30.0, 10.0, *v - z);
        });
        let soft = softness(&f, seed).to(n);
        let own = works(&c, n);
        let mut q;
        for r in 0..rounds {
            let sea = ocean(&h, level, 0.004);
            let k = if n == 1024 { 0.5 } else { 0.22 };
            done += (n as f32 / 1024.0).powi(2) * if n == 1024 { 1.0 } else { 1.1 };
            left -= k * 2.0;
            watch.part(0.30 + 0.45 * (done / WORK).min(1.0));
            if watch.stop() {
                return Err(End::Stopped);
            }
            h.each(|i, v| if !sea[i] { *v += up.v[i].clamp(-30.0, 260.0) * k });
            let w = flow(&h, &sea, level, 0.6, r as u32 + n as u32);
            // water in cells of this size, but the laws want the same ground everywhere: see carve
            q = w.gather(&own);
            let give = Field { n, v: soft.v.iter().map(|s| s * k).collect() };
            let was = h.clone();
            let out = carve(&mut h, &w, &q, &give, &sea, 1.7);
            creep(&mut h, 0.05, |i| !sea[i]);
            delta(&mut h, &sea, level, out, 12 * n / 1024);
            let gone = Field { n, v: was.v.iter().zip(&h.v).map(|(a, b)| (a - b).max(0.0)).collect() }.to(512).blur(7.0).to(n);
            h.each(|i, v| if !sea[i] { *v += gone.v[i] * 0.8 });
            level += (h.share(0.44) - level) * 0.05;
            // the cold comes and goes; the sea sinks while the ice lies on the land
            if n == 1024 && r >= 30 && r % 4 == 0 || n == 2048 && r == 8 {
                let low = level - 90.0;
                let cc = climate(&h, low, 0.5, 8.0, seed, 512, Some(&c));
                let (ice, much) = ice::lies(&h, low, &cc, 5, seed + r as u32);
                for _ in 0..3 {
                    ice::grind(&mut h, &ice, &much, low, 46.0);
                }
                let m = moment(&h, low, &cc, &q, &f, Some(&ice), left, "Ice age: glaciers grind the valleys wide, the sea sinks.");
                watch.show(&m);
                tape.add(&m)?;
            } else {
                let m = moment(&h, level, &c, &q, &f, None, left, if n == 1024 { "Rivers cut their valleys into the land." } else { "Smaller streams find their way, the ground gets finer." });
                watch.show(&m);
                if r % 3 == 0 {
                    tape.add(&m)?;
                }
            }
        }
        c = climate(&h, level, 0.5, 0.0, seed, 512, Some(&c));
    }
    Ok((h, level))
}
#[allow(clippy::too_many_arguments)]
fn moment(h: &Field, level: f32, c: &Climate, q: &Field, f: &[Field], ice: Option<&Field>, left: f32, what: &'static str) -> Moment {
    let m = look::M;
    let k = h.n / m;
    let small = h.to(m);
    let wide = Field::make(m, |x, y| { let mut s = 0.0f32; for j in 0..k { for i in 0..k { s = s.max(q.v[(y * k + j) * h.n + x * k + i]); } } s });
    let a = (512.0 / h.n as f32).powi(2);
    let (warm, rain) = (c.warm.to(m), c.rain.to(m));
    let ground: Vec<look::Rgb> = (0..m * m).into_par_iter().map(|i| {
        let (sx, sy) = small.slope((i % m) as i32, (i / m) as i32);
        let g = look::land(warm.v[i], rain.v[i], sx.hypot(sy), 1.0);
        look::mix(g, [0.035, 0.11, 0.19], step(120.0, 1300.0, wide.v[i] * a) * 0.85)
    }).collect();
    Moment { px: look::draw(&look::Scene { high: &small, level, ground: &ground, ice, lava: Some(&f[VOLC]), edge: None }), when: look::ago(left), what: what.into() }
}
