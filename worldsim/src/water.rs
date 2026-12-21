// Where water stands and where it runs today: lakes that run over, lakes that dry up before they can, rivers with a width and a level.
use crate::climate::*;
use crate::flow::*;
use crate::grid::*;
use std::collections::HashMap;

const YEAR: f32 = 3.156e7;
pub struct Water {
    pub w: Flow,
    pub q: Field,        // cubic metres a second
    pub stand: Vec<f32>, // the level of the lake here (not a number: none)
    pub sea: Vec<bool>,
    pub salt: Vec<bool>, // ground that such a lake leaves dry
}
pub fn water(h: &mut Field, level: f32, c: &Climate) -> Water {
    let n = h.n;
    let d = LONG / n as f32;
    let (run, rain, warm) = (c.run.to(n), c.rain.to(n), c.warm.to(n));
    let own = Field { n, v: run.v.iter().map(|r| r.max(0.0) * 1e-3 * d * d / YEAR).collect() };
    let sea = ocean(h, level, 0.0002);
    let mut stand = vec![f32::NAN; n * n];
    let mut sink = sea.clone();
    let mut salt = vec![false; n * n];
    for turn in 0..6 {
        let w = flow_to(h, &sink, level, 0.0, 1, Some(&stand));
        let mut cells = HashMap::<u32, Vec<u32>>::new();
        for i in 0..n * n {
            if w.lake[i] != u32::MAX {
                cells.entry(w.lake[i]).or_default().push(i as u32);
            }
        }
        // puddles are filled with mud
        let mut mud = 0;
        cells.retain(|_, l| {
            let deep = l.iter().map(|i| w.fill.v[*i as usize] - h.v[*i as usize]).fold(0.0, f32::max);
            let keep = l.len() >= 3 && deep > 0.9;
            if !keep {
                mud += 1;
                l.iter().for_each(|i| h.v[*i as usize] = w.fill.v[*i as usize]);
            }
            keep
        });
        let mut q = own.clone();
        let mut into = HashMap::<u32, f64>::new();
        let mut new = 0;
        for i in w.order.iter().rev() {
            let (i, j) = (*i as usize, w.to[*i as usize] as usize);
            if let Some(l) = cells.get(&(i as u32)) {
                let come = *into.get(&(i as u32)).unwrap_or(&0.0) as f32;
                let dry = ((thirst(warm.v[i]) * 1.25 - rain.v[i]).max(0.0) * 1e-3 * d * d / YEAR).max(1e-9);
                if come >= dry * l.len() as f32 {
                    q.v[i] += come - dry * l.len() as f32;
                } else {
                    // it never gets as high as its rim
                    let mut z: Vec<f32> = l.iter().map(|i| h.v[*i as usize]).collect();
                    z.sort_by(f32::total_cmp);
                    let many = ((come / dry) as usize).min(l.len() - 1);
                    let top = if many < 6 { z[0] + 0.05 } else { z[many] };
                    for i in l {
                        let i = *i as usize;
                        if h.v[i] <= top {
                            (stand[i], sink[i]) = (top, true);
                        } else if h.v[i] < top + 5.0 {
                            salt[i] = true;
                        }
                        if many < 6 {
                            salt[i] |= h.v[i] < top + 2.0;
                        }
                    }
                    new += 1;
                }
            }
            if i == j {
                continue;
            }
            let k = w.lake[i];
            if k != u32::MAX && cells.contains_key(&k) && w.lake[j] != k {
                *into.entry(k).or_default() += q.v[i] as f64;
            } else {
                q.v[j] += q.v[i];
            }
        }
        if new == 0 || turn == 5 {
            for (_, l) in &cells {
                l.iter().for_each(|i| stand[*i as usize] = w.fill.v[*i as usize]);
            }
            return Water { w, q, stand, sea, salt };
        }
    }
    unreachable!()
}
// metres from bank to bank
pub fn width(q: f32) -> f32 {
    (9.0 * q.sqrt()).clamp(1.2, 170.0)
}
pub const LEAST: f32 = 0.045; // the smallest brook, cubic metres a second
// one number per cell: where in it the river's node lies, which way it goes on, how wide and how far below its banks the water is
pub fn lines(h: &Field, w: &Water, level: f32, seed: u32) -> Vec<u32> {
    use rayon::prelude::*;
    let n = h.n;
    let wet = |i: usize| w.sea[i] || !w.stand[i].is_nan() && w.stand[i] > h.v[i];
    let is = |i: usize| w.q.v[i] >= LEAST && w.w.to[i] != i as u32 && !wet(i);
    let mut o: Vec<u32> = (0..n * n).into_par_iter().map(|i| {
        let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
        // the bends: slow swings, wider where the ground is flat
        let (a, b) = h.slope((i % n) as i32, (i / n) as i32);
        let free = lerp(15.0, 29.0, 1.0 - step(0.01, 0.08, a.hypot(b)));
        let sway = |s: u32| ((noise(x * n as f32 / 3.4, y * n as f32 / 3.4, 1 << 20, seed + s) * 1.7 + noise(x * n as f32 / 1.6, y * n as f32 / 1.6, 1 << 20, seed + s + 5) * 0.6) * free).clamp(-31.0, 31.0);
        let mut k = ((sway(900) + 32.0) as u32).min(63) | ((sway(901) + 32.0) as u32).min(63) << 6;
        if is(i) {
            let j = w.w.to[i] as usize;
            let way = ROUND.iter().position(|o| beside(n, i, *o) == j).unwrap() as u32 + 1;
            let wide = width(w.q.v[i]);
            let code = ((wide / 1.2).ln() / 150f32.ln() * 255.0).clamp(0.0, 255.0) as u32;
            // at the mouth and where it leaves a lake the water has the level of what it meets
            let bank = (0.35 + 0.055 * wide).min(4.5);
            let from = ROUND.iter().map(|o| beside(n, i, *o)).find(|u| w.w.to[*u] == i as u32 && !w.stand[*u].is_nan() && w.stand[*u] > h.v[*u]);
            let low = match from { Some(u) => h.v[i] - w.stand[u], None => bank };
            let low = if h.v[i] - low < level { h.v[i] - level } else { low };
            k |= way << 12 | code << 16 | ((low / 0.06).clamp(0.0, 127.0) as u32) << 24;
        }
        k
    }).collect();
    let near: Vec<u32> = (0..n * n).into_par_iter().map(|i| {
        let mut any = false;
        for y in -2..3 {
            for x in -2..3 {
                any |= o[beside(n, i, (x, y, 0.0))] >> 12 & 15 != 0;
            }
        }
        (any as u32) << 31
    }).collect();
    o.iter_mut().zip(near).for_each(|(a, b)| *a |= b);
    o
}
