// Ice ages. Where more snow falls than melts the ice grows and flows down the valleys, wears them wide and deep and leaves lakes behind.
use crate::climate::Climate;
use crate::flow::*;
use crate::grid::*;

// how thick the ice lies in this climate; the second: how much passes, m2 a year through a cell's width
pub fn lies(h: &Field, sea: f32, c: &Climate, rounds: usize, seed: u32) -> (Field, Field) {
    let n = h.n;
    let d = LONG / n as f32;
    let (warm, swing, rain) = (c.warm.to(n), c.swing.to(n), c.rain.to(n));
    let gain = Field::make(n, |x, y| {
        let i = y * n + x;
        if h.v[i] < sea - 60.0 {
            return -20.0;
        }
        let (t, hot) = (warm.v[i], warm.v[i] + swing.v[i]);
        let snow = rain.v[i].min(2500.0) * 0.001 * step(6.0, -4.0, t);
        snow - 0.55 * (hot + 1.5).max(0.0)
    });
    let mut ice = Field::new(n, 0.0);
    let mut much = Field::new(n, 0.0);
    for r in 0..rounds {
        let top = Field { n, v: h.v.iter().zip(&ice.v).map(|(a, b)| a.max(sea) + b).collect() };
        let top = top.blur(0.8);
        let wet: Vec<bool> = h.v.iter().map(|z| *z < sea - 60.0).collect();
        let f = flow(&top, &wet, sea, 0.9, seed + r as u32);
        // down with it; below the snow line it melts away
        let mut q = Field { n, v: gain.v.iter().map(|g| g * d).collect() };
        for i in f.order.iter().rev() {
            let (i, j) = (*i as usize, f.to[*i as usize] as usize);
            q.v[i] = q.v[i].max(0.0);
            if i != j {
                q.v[j] += q.v[i];
            }
        }
        let s = Field::make(n, |x, y| { let (a, b) = top.slope(x as i32, y as i32); a.hypot(b).max(0.006) });
        let s = s.blur(1.5);
        let new = Field::make(n, |x, y| { let i = y * n + x; if q.v[i] <= 0.0 || wet[i] { 0.0 } else { (6.3 * (q.v[i] / s.v[i].powi(3)).powf(0.2)).min(620.0) } });
        // the ice stands level across a valley
        let full = Field { n, v: h.v.iter().zip(&new.v).map(|(a, b)| a + b).collect() }.blur(1.3);
        for i in 0..n * n {
            let z = if new.v[i] > 0.0 || gain.v[i] > -3.0 { (full.v[i] - h.v[i]).max(new.v[i] * 0.55).min(700.0) } else { 0.0 };
            let z = if new.v[i] <= 0.0 && full.v[i] < h.v[i] + 15.0 { 0.0 } else { z };
            ice.v[i] = lerp(ice.v[i], z, if r == 0 { 1.0 } else { 0.5 });
        }
        much = q;
    }
    (ice, much)
}
// what it wears off the ground below
pub fn grind(h: &mut Field, ice: &Field, much: &Field, sea: f32, k: f32) {
    let n = h.n;
    let top = Field { n, v: h.v.iter().zip(&ice.v).map(|(a, b)| a + b).collect() }.blur(1.0);
    let cut = Field::make(n, |x, y| {
        let i = y * n + x;
        if ice.v[i] < 12.0 || h.v[i] < sea - 220.0 {
            return 0.0;
        }
        let (a, b) = top.slope(x as i32, y as i32);
        (k * (much.v[i] * 0.001).powf(0.55) * (a.hypot(b) + 0.012).min(0.25) * step(10.0, 90.0, ice.v[i])).min(60.0)
    });
    let cut = { let (a, b) = (cut.blur(0.6), cut.blur(1.6)); Field { n, v: a.v.iter().zip(&b.v).map(|(a, b)| a.max(*b)).collect() } };
    h.each(|i, v| *v -= cut.v[i]);
}
