// Life: how the trees come back after the last ice age, decade by decade, and what grows where today. Then everything is written for the game.
use crate::climate::*;
use crate::look::{self, Moment, Tape, Watch};
use crate::End;
use std::path::Path;
use crate::grid::*;
use crate::plates::*;
use crate::water::*;
use crate::ice;
use rayon::prelude::*;

const N: usize = 512;
pub struct Kind {
    pub name: String,
    temp: [f32; 4],
    rain: [f32; 4],
    cold: f32,
    wet_feet: f32,
    drought: f32,
    salt: f32,
    shade: f32,
    soil: f32,
    steep: f32,
    tall: f32,
    grow: f32,
    age: f32,
    far: f32,
    fire: f32,
    near: f32,
    forest: f32,
    pub col: look::Rgb,
}
pub fn kinds(dir: &Path, file: &str) -> Vec<Kind> {
    let mut l: Vec<_> = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.join(file).exists()).collect();
    l.sort();
    l.iter().map(|p| {
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p.join(file)).unwrap()).unwrap();
        let f = |k: &str, d: f32| j[k].as_f64().map_or(d, |v| v as f32);
        let four = |k: &str| std::array::from_fn(|i| j[k][i].as_f64().unwrap() as f32);
        let m = &j["variants"][3]["leaf_mean"];
        Kind {
            name: p.file_name().unwrap().to_string_lossy().into(),
            temp: four("temp"), rain: four("rain"), cold: f("cold_month", -20.0), wet_feet: f("wet_feet", 0.3), drought: f("drought", 0.3), salt: f("salt", 0.1), shade: f("shade", 0.3),
            soil: f("soil_min", 0.3), steep: f("slope_max", 1.0), tall: f("height_max", 1.0), grow: f("grow", 0.5), age: f("age_max", 50.0), far: f("seed_far", 100.0), fire: f("fire", 0.3), near: f("water_near", 0.1), forest: f("forest", 0.0),
            col: if m.is_array() { std::array::from_fn(|i| m[i].as_f64().unwrap() as f32) } else { [0.08, 0.14, 0.04] },
        }
    }).collect()
}
// a good place to begin has some of these, so the library has to have every one of them
const HOMELY: [&str; 8] = ["oak", "beech", "maple", "linden", "ash", "hornbeam", "silver_birch", "cherry"];
// what is missing of the library, asked before hours of the world are worked out and not at their end
pub fn missing(library: &Path) -> Option<String> {
    let mut l: Vec<String> = HOMELY.iter().map(|t| format!("trees/{t}/species.json")).filter(|f| !library.join(f).is_file()).collect();
    if !library.join("plants").is_dir() {
        l.push("plants".into());
    }
    (!l.is_empty()).then(|| format!("{} lacks {}", library.display(), l.join(", ")))
}
// what the ground offers, one value per 512 m
struct Place {
    high: Field,
    steep: Field,
    wet: Field,   // share of it that is wet: by rivers, lakes and in flat bottoms
    soil: Field,
    coast: Field, // near the salt water
    sea: Vec<bool>,
}
fn trap(x: f32, t: &[f32; 4]) -> f32 {
    step(t[0], t[1], x) * (1.0 - step(t[2], t[3], x))
}
// 0..1: how well it does here
fn suits(k: &Kind, t: f32, cold: f32, rain: f32, p: &Place, i: usize) -> f32 {
    let w = p.wet.v[i];
    // water that comes from the side
    let rain = rain + 700.0 * w * k.near;
    let dry = (1.0 - rain / (thirst(t) * 0.95)).clamp(0.0, 1.0);
    let bog = step(0.35, 0.9, w) * (1.0 - k.wet_feet);
    let room = lerp(1.0, (w * 1.6).min(1.0), k.near * k.near);
    let salt = if k.salt > 0.95 { step(0.05, 0.4, p.coast.v[i]) } else { 1.0 - p.coast.v[i] * (1.0 - k.salt) * 0.5 };
    trap(t, &k.temp) * trap(rain, &k.rain) * step(k.cold - 5.0, k.cold + 1.0, cold) * (1.0 - step(0.0, 0.35, dry - k.drought)) * step(k.soil * 0.3, k.soil * 1.1 + 0.01, p.soil.v[i]) * (1.0 - step(k.steep * 0.6, k.steep * 1.1, p.steep.v[i])) * room * (1.0 - 0.8 * bog) * salt
}
fn places(h: &Field, level: f32, w: &Water, f: &[Field]) -> Place {
    let n = h.n;
    let k = n / N;
    let d = LONG / n as f32;
    let part = |g: &(dyn Fn(usize) -> f32 + Sync)| Field::make(N, |x, y| { let mut s = 0.0; for j in 0..k { for i in 0..k { s += g((y * k + j) * n + x * k + i); } } s / (k * k) as f32 });
    let slope = Field::make(n, |x, y| { let (a, b) = h.slope(x as i32, y as i32); a.hypot(b) });
    // wet ground: how little the place lies above the water it drains to
    let mut over = vec![1e4f32; n * n];
    for i in &w.w.order {
        let (i, j) = (*i as usize, w.w.to[*i as usize] as usize);
        over[i] = if w.sea[i] { 0.0 } else if !w.stand[i].is_nan() && w.stand[i] > h.v[i] { 0.0 } else if w.q.v[i] > 0.3 || i == j { 0.5 } else { over[j] + (h.v[i] - h.v[j]).max(0.0) + 0.15 * d / 64.0 };
    }
    let wet = part(&|i| if w.sea[i] { 0.0 } else { 1.0 - step(1.0, 9.0, over[i]) }).blur(0.5);
    let sed = f[SED].to(N);
    let steep = part(&|i| slope.v[i]);
    let soil = Field::make(N, |x, y| { let i = y * N + x; (1.55 - steep.v[i] * 1.9).max(0.04) + 0.5 * step(0.0, 300.0, sed.v[i]) + 0.4 * wet.v[i] });
    let sea: Vec<bool> = part(&|i| w.sea[i] as u32 as f32).v.iter().map(|s| *s > 0.5).collect();
    let coast = Field { n: N, v: sea.iter().map(|s| *s as u32 as f32).collect() }.blur(1.2);
    Place { high: part(&|i| (h.v[i] - level).max(0.0)), steep, wet, soil, coast: Field { n: N, v: coast.v.iter().map(|c| (c * 2.0).min(1.0)).collect() }, sea }
}
pub fn run(f: Vec<Field>, mut h: Field, level: f32, seed: u32, library: &Path, out: &Path, watch: &dyn Watch, mut tape: Tape) -> Result<(), End> {
    let n = h.n;
    watch.part(0.76);
    let sea = crate::flow::ocean(&h, level, 0.0002);
    // hollows below the sea that it does not reach: the game has one sea level
    h.each(|i, v| if !sea[i] { let z = *v - level; if z < 12.0 { *v = level + 2.0 + 10.0 * ((z - 12.0) * 0.1).exp() } });
    let now = climate(&h, level, 0.5, 0.0, seed, N, None);
    let w = water(&mut h, level, &now);
    let rivers = lines(&h, &w, level, seed);
    watch.part(0.80);
    let p = places(&h, level, &w, &f);
    let trees = kinds(&library.join("trees"), "species.json");
    let small = kinds(&library.join("plants"), "plant.json");
    // the ice age: 8 degrees colder, the sea 90 m lower
    let h1 = h.to(1024);
    let then = climate(&h1, level - 90.0, 0.5, 8.0, seed, N, Some(&now));
    let (ice1, _) = ice::lies(&h1, level - 90.0, &then, 6, seed);
    let (ice0, _) = ice::lies(&h1, level, &now, 4, seed);
    let m = trees.len();
    let low = h1.to(N);
    let land: Vec<usize> = (0..N * N).filter(|i| !p.sea[*i] || low.v[*i] > level - 90.0).collect::<Vec<_>>();
    let mut cover = vec![0.0f32; N * N * m];
    let mut age = vec![0.0f32; N * N];
    // how much two kinds are in each other's way
    let way: Vec<f32> = (0..m * m).map(|a| { let (s, k) = (&trees[a / m], &trees[a % m]); if a / m == a % m { 1.22 } else { (0.70 + 0.40 * (k.shade - s.shade) * (k.tall / s.tall).min(1.0) + 0.007 * (k.tall - s.tall)).clamp(0.22, 0.97) } }).collect();
    let suit = |cold: f32| -> Vec<f32> {
        let mut o = vec![0.0f32; N * N * m];
        o.par_chunks_mut(m).enumerate().for_each(|(i, o)| {
            let u = cold;
            if p.sea[i] && u < 0.3 {
                return;
            }
            let t = lerp(now.warm.v[i], then.warm.v[i], u);
            let (s, r) = (lerp(now.swing.v[i], then.swing.v[i], u), lerp(now.rain.v[i], then.rain.v[i], u));
            let (x, y) = ((i % N) as f32 / N as f32, (i / N) as f32 / N as f32);
            let ic = lerp(ice0.line(x * 1024.0, y * 1024.0), ice1.line(x * 1024.0, y * 1024.0), u);
            let bare = 1.0 - step(3.0, 12.0, ic);
            if bare > 0.0 {
                trees.iter().zip(o).for_each(|(k, o)| *o = suits(k, t, t - s, r, &p, i) * bare);
            }
        });
        o
    };
    let years = 21000.0f32;
    let dt = 10.0f32;
    let steps = (years / dt) as usize;
    // from 8 degrees colder to today, with the cold spell on the way
    let colder = |ago: f32| -> f32 { let a = step(10500.0, 17500.0, ago); let spell = 0.45 * step(11300.0, 12000.0, ago) * (1.0 - step(12700.0, 13400.0, ago)); (a + spell).min(1.0) };
    let mut st = suit(1.0);
    let mut last = 1.0;
    for i in 0..N * N {
        for s in 0..m {
            cover[i * m + s] = st[i * m + s] * 0.3;
        }
    }
    let fine = Field::make(1024, |x, y| { let (a, b) = h1.slope(x as i32, y as i32); h1.v[y * 1024 + x] + a.hypot(b) * 70.0 * fbm(x as f32 / 1024.0, y as f32 / 1024.0, 256, 2, 0.6, seed) });
    let q1 = { let k = n / 1024; Field::make(1024, |x, y| { let mut s = 0.0f32; for j in 0..k { for i in 0..k { s = s.max(w.q.v[(y * k + j) * n + x * k + i]); } } s }) };
    let lake1: Vec<bool> = { let k = n / 1024; (0..1024 * 1024).map(|a| { let (x, y) = (a % 1024, a / 1024); let i = (y * k + k / 2) * n + x * k + k / 2; !w.stand[i].is_nan() && w.stand[i] > h.v[i] }).collect() };
    let mut rng = Rng(seed.wrapping_mul(77).wrapping_add(5)); // large seeds go round
    let mut burnt = vec![0.0f32; N * N];
    for k in 0..=steps {
        let ago = years - k as f32 * dt;
        let u = colder(ago);
        if (u - last).abs() > 0.004 {
            st = suit(u);
            last = u;
        }
        // seeds travel: what stands next door, in two sweeps
        let reach: Vec<f32> = trees.iter().map(|k| (0.35 * (k.far / 600.0).powf(0.35)).min(0.6)).collect();
        let old = cover.clone();
        cover.par_chunks_mut(m).zip(age.par_iter_mut()).zip(burnt.par_iter_mut()).enumerate().for_each(|(i, ((c, a), b))| {
            let st = &st[i * m..i * m + m];
            let o = &old[i * m..i * m + m];
            if st.iter().all(|s| *s < 0.01) && o.iter().all(|s| *s < 0.005) {
                c.fill(0.0);
                *a = 0.0;
                return;
            }
            let (x, y) = ((i % N) as i32, (i / N) as i32);
            let side = |dx: i32, dy: i32| (((y + dy) & 511) * 512 + ((x + dx) & 511)) as usize * m;
            let near = [side(1, 0), side(-1, 0), side(0, 1), side(0, -1), side(1, 1), side(-1, 1), side(1, -1), side(-1, -1)];
            let mut here = [(0usize, 0.0f32); 40];
            let mut many = 0;
            for (s, v) in o.iter().enumerate() {
                if *v > 0.004 {
                    here[many] = (s, *v);
                    many += 1;
                }
            }
            let sum: f32 = here[..many].iter().map(|h| h.1).sum();
            for s in 0..m {
                let v = o[s];
                let seeds = near.iter().map(|j| old[j + s]).fold(0.0, f32::max);
                if st[s] < 0.01 {
                    c[s] = (v * (1.0 - dt / 60.0) - 0.0005).max(0.0);
                    continue;
                }
                let k = &trees[s];
                let full: f32 = here[..many].iter().map(|h| way[s * m + h.0] * h.1).sum();
                let room = st[s].powf(0.6) - full;
                let r = dt * 0.022 * (0.35 + k.grow.min(1.6));
                let new = v + r * v * room.max(-1.0) + reach[s] * 0.06 * seeds * st[s] * (1.0 - sum).max(0.02) - v * dt * 0.06 / k.age;
                c[s] = new.clamp(0.0, 1.0);
            }
            *a += dt;
            *b = (*b - dt / 25.0).max(0.0);
        });
        // fires where it is dry, storms elsewhere
        for _ in 0..9 {
            let i = land[(rng.next() * land.len() as f32) as usize % land.len()];
            let dry = 1.0 - (lerp(now.rain.v[i], then.rain.v[i], u) / thirst(lerp(now.warm.v[i], then.warm.v[i], u))).min(1.0);
            let fire = rng.next() < 0.15 + dry;
            let big = 1.5 + 9.0 * rng.next().powi(3) * if fire { 1.0 + dry } else { 0.7 };
            let (cx, cy, s) = ((i % N) as i32, (i / N) as i32, hash2(i as i32, k as i32, 3));
            let r = big.ceil() as i32 + 2;
            for y in -r..=r {
                for x in -r..=r {
                    let far = (x as f32).hypot(y as f32) * (1.0 + 0.9 * noise((cx + x) as f32 / 3.1, (cy + y) as f32 / 3.1, 1 << 20, s));
                    let hit = 1.0 - step(big * 0.7, big, far);
                    if hit > 0.0 {
                        let j = (((cy + y) & 511) * 512 + ((cx + x) & 511)) as usize;
                        let fuel: f32 = cover[j * m..j * m + m].iter().sum();
                        if fuel < 0.1 {
                            continue;
                        }
                        for s in 0..m {
                            cover[j * m + s] *= 1.0 - hit * 0.93 * if fire { 1.0 - trees[s].fire } else { 0.55 + 0.4 * (trees[s].tall / 40.0).min(1.0) };
                        }
                        age[j] *= 1.0 - hit * 0.8;
                        if fire {
                            burnt[j] = burnt[j].max(hit * fuel.min(1.0));
                        }
                    }
                }
            }
        }
        watch.part(0.84 + 0.15 * k as f32 / steps as f32);
        if watch.stop() {
            return Err(End::Stopped);
        }
        if k % 10 == 0 || k == steps {
            let cold = Field { n: N, v: (0..N * N).map(|i| lerp(now.warm.v[i], then.warm.v[i], u)).collect() };
            let wet = Field { n: N, v: (0..N * N).map(|i| lerp(now.rain.v[i], then.rain.v[i], u)).collect() };
            let tint: Vec<[f32; 4]> = (0..N * N).into_par_iter().map(|i| {
                let c = &cover[i * m..i * m + m];
                let sum: f32 = c.iter().sum();
                let mut o = [0.0f32; 4];
                for s in 0..m {
                    (0..3).for_each(|j| o[j] += trees[s].col[j] * c[s]);
                }
                let all = sum.max(1e-5);
                let full = (sum * 1.15).min(1.0);
                let young = 1.0 + 0.5 * (-age[i] / 60.0).exp();
                [o[0] / all * full * young, o[1] / all * full * young, o[2] / all * full * young, full]
            }).collect();
            let part = |j: usize| Field { n: N, v: tint.iter().map(|t| t[j]).collect() }.to(1024);
            let (cr, cg, cb, ca) = (part(0), part(1), part(2), part(3));
            let (cold, wet) = (cold.to(1024), wet.to(1024));
            let burn = Field { n: N, v: burnt.clone() }.to(1024);
            let low = level - 90.0 * u;
            let ground: Vec<look::Rgb> = (0..1024 * 1024).into_par_iter().map(|i| {
                let (a, b) = fine.slope((i % 1024) as i32, (i / 1024) as i32);
                let steep = a.hypot(b);
                let mut g = look::open(cold.v[i], wet.v[i], steep);
                let full = ca.v[i].clamp(0.0, 1.0) * (1.0 - step(0.5, 0.95, steep));
                let k = 1.0 / ca.v[i].max(0.02);
                g = look::mix(g, [cr.v[i] * k * 0.95, cg.v[i] * k * 0.95, cb.v[i] * k * 0.95].map(|v| v.max(0.0)), full);
                g = look::mix(g, [0.030, 0.022, 0.018], burn.v[i].clamp(0.0, 1.0) * 0.85);
                let river = step(0.8, 9.0, q1.v[i]) * 0.9;
                g = look::mix(g, [0.030, 0.10, 0.17], if lake1[i] { 0.95 } else { river });
                look::mix(g, [0.85, 0.88, 0.92], step(-5.0, -9.0, cold.v[i]) * 0.9)
            }).collect();
            let lie = Field { n: 1024, v: ice0.v.iter().zip(&ice1.v).map(|(a, b)| lerp(*a, *b, u.powf(0.7)).max(0.0)).collect() };
            let a = (ago / 100.0).round() as i32 * 100;
            let when = if a >= 1000 { format!("{},{:03} years ago", a / 1000, a % 1000) } else if a > 0 { format!("{a} years ago") } else { format!("{} years ago", crate::people::YEARS) };
            let what = if u > 0.6 { "The last ice age: the woods wait in the warm south." } else if k < steps { "The ice melts and the woods come back." } else { "The woods are back. Nobody has ever set foot on this land." };
            let m = Moment { px: look::draw(&look::Scene { high: &fine, level: low, ground: &ground, ice: Some(&lie), lava: None, edge: None }), when, what: what.into() };
            watch.show(&m);
            if k % 70 == 0 || k == steps {
                tape.add(&m)?;
            }
        }
    }
    export(&h, level, &w, &rivers, &p, &now, &f, &trees, &small, &cover, &age, seed, out)
}
// the files the game reads: assets/world/<seed>/
#[allow(clippy::too_many_arguments)]
fn export(h: &Field, level: f32, w: &Water, rivers: &[u32], p: &Place, c: &Climate, f: &[Field], trees: &[Kind], small: &[Kind], cover: &[f32], age: &[f32], seed: u32, dir: &Path) -> Result<(), End> {
    let n = h.n;
    let k = n / N;
    let m = trees.len();
    // a good place to begin: mild, woods with oak or beech, a river, a lake, hills and the sea not far away
    let id = |s: &str| trees.iter().position(|t| t.name == s);
    let pick = HOMELY.map(|s| id(s).unwrap());
    let best = |x: usize, y: usize, r: i32, g: &dyn Fn(usize) -> f32| { let mut b = f32::MIN; for j in (-r..=r).step_by((r as usize / 6).max(1)) { for i in (-r..=r).step_by((r as usize / 6).max(1)) { b = b.max(g(((y as i32 + j) & 511) as usize * N + ((x as i32 + i) & 511) as usize)); } } b };
    let flow = Field::make(N, |x, y| { let mut s = 0.0f32; for j in 0..k { for i in 0..k { let a = (y * k + j) * n + x * k + i; s = s.max(if w.sea[a] || !w.stand[a].is_nan() { 0.0 } else { w.q.v[a] }); } } s });
    let lake = Field::make(N, |x, y| { let mut s = 0.0f32; for j in 0..k { for i in 0..k { let a = (y * k + j) * n + x * k + i; s += (!w.stand[a].is_nan() && w.stand[a] > h.v[a]) as u32 as f32; } } s / (k * k) as f32 });
    let score = Field::make(N, |x, y| {
        let i = y * N + x;
        if p.sea[i] || p.high.v[i] < 12.0 || lake.v[i] > 0.1 {
            return -1.0;
        }
        let t = c.warm.v[i];
        let wood: f32 = pick.iter().map(|s| cover[i * m + s]).sum();
        let mix = pick.iter().filter(|s| best(x, y, 6, &|j| cover[j * m + **s]) > 0.12).count() as f32;
        let q = best(x, y, 2, &|j| flow.v[j]);
        step(5.5, 8.0, t) * (1.0 - step(12.5, 15.5, t)) * 2.0 + step(620.0, 900.0, c.rain.v[i]) * 3.5 + (step(0.0, 1.0, best(x, y, 12, &|j| -c.rain.v[j]) + 700.0)) * 1.5 + wood * 1.5 + mix * 0.35 + step(0.8, 7.0, q) * 3.4 + (best(x, y, 8, &|j| lake.v[j]) > 0.3) as u32 as f32 * 1.4
            + step(500.0, 1800.0, best(x, y, 24, &|j| p.high.v[j]) - p.high.v[i]) * 1.6 + (best(x, y, 36, &|j| p.sea[j] as u32 as f32) > 0.5) as u32 as f32 * 0.8 - step(0.10, 0.30, p.steep.v[i]) * 3.0
    });
    let i = (0..N * N).max_by(|a, b| score.v[*a].total_cmp(&score.v[*b])).unwrap();
    let (sx, sy) = (i % N * k, i / N * k);
    let (lo, span) = (-1500.0f32, 6500.0f32);
    let code = |z: f32| ((z - lo) / span * 65535.0).round().clamp(0.0, 65535.0) as u16;
    // lakes reach a little into their banks, so that the water meets the ground and not the edge of a cell
    let mut stand: Vec<f32> = (0..n * n).map(|i| if !w.stand[i].is_nan() && w.stand[i] > h.v[i] { w.stand[i] } else { f32::NAN }).collect();
    for _ in 0..2 {
        let old = stand.clone();
        stand.par_iter_mut().enumerate().for_each(|(i, s)| if s.is_nan() && !w.sea[i] {
            for o in crate::flow::ROUND {
                let z = old[crate::flow::beside(n, i, o)];
                if !z.is_nan() && h.v[i] >= z - 0.05 {
                    *s = if s.is_nan() { z } else { s.max(z) };
                }
            }
        });
    }
    // everything is turned so that the start lies in the middle of cell 0, 0
    let from = |n: usize, i: usize| { let k = n / N; let (x, y) = (i % n, i / n); ((y + sy / (4096 / N) * k) % n) * n + (x + sx / (4096 / N) * k) % n };
    let put = |name: &str, b: Vec<u8>| std::fs::write(dir.join(name), b);
    put("height.bin", (0..n * n).flat_map(|i| { let i = from(n, i); let l = if stand[i].is_nan() { 0 } else { code(stand[i] - level) }; let mut b = [0u8; 4]; b[..2].copy_from_slice(&code(h.v[i] - level).to_le_bytes()); b[2..].copy_from_slice(&l.to_le_bytes()); b }).collect())?;
    put("river.bin", (0..n * n).flat_map(|i| rivers[from(n, i)].to_le_bytes()).collect())?;
    put("climate.bin", (0..N * N).flat_map(|i| { let i = from(N, i); [((c.warm.v[i] + 0.0065 * p.high.v[i] + 40.0) / 80.0 * 255.0).clamp(0.0, 255.0) as u8, (c.swing.v[i] / 40.0 * 255.0) as u8, ((c.rain.v[i].max(0.0) / 5000.0).sqrt() * 255.0) as u8, (c.summer.v[i].clamp(0.0, 1.0) * 255.0) as u8] }).collect())?;
    let pack = |v: &[f32]| { let mut b = [0u8; 16]; v.iter().take(32).enumerate().for_each(|(s, v)| b[s / 2] |= ((v.clamp(0.0, 1.0) * 15.0).round() as u8) << (s % 2 * 4)); b };
    put("trees.bin", (0..N * N).flat_map(|i| { let i = from(N, i); pack(&cover[i * m..i * m + m]) }).collect())?;
    put("plants.bin", (0..N * N).flat_map(|i| {
        let i = from(N, i);
        let shade = cover[i * m..i * m + m].iter().sum::<f32>().min(1.0);
        let v: Vec<f32> = small.iter().map(|s| { let light = if s.forest > 0.2 { lerp(0.35, 1.0, shade) } else { 1.0 - shade * (1.0 - s.shade) * 0.8 }; if p.sea[i] { 0.0 } else { suits(s, c.warm.v[i], c.warm.v[i] - c.swing.v[i], c.rain.v[i], &p, i) * light } }).collect();
        pack(&v)
    }).collect())?;
    // rock: 0 granite 1 gneiss 2 slate 3 sandstone 4 limestone 5 basalt 6 clay and gravel; then soil, how old the wood is, what is to be found
    let (volc, worn, fold, sed, lime, coal, salt) = (f[VOLC].to(N), f[WORN].to(N), f[FOLD].to(N), f[SED].to(N), f[LIME].to(N), f[COAL].to(N), f[SALT].to(N));
    let rock: Vec<u8> = (0..N * N).flat_map(|a| {
        let i = from(N, a);
        let wild = |s: u32| noise((i % N) as f32 / 9.0, (i / N) as f32 / 9.0, 1 << 20, seed + s);
        let r = if volc.v[i] > 0.35 + 0.2 * wild(1) { 5 } else if lime.v[i] > 120.0 + 100.0 * wild(2) { 4 } else if sed.v[i] > 220.0 + 200.0 * wild(3) { if p.steep.v[i] < 0.05 { 6 } else { 3 } } else if worn.v[i] > 5000.0 + 2500.0 * wild(4) { 1 } else if fold.v[i] > 4.0 + 3.0 * wild(5) { 2 } else { 0 };
        let has = (coal.v[i] > 8.0) as u8 | ((salt.v[i] > 5.0) as u8) << 1 | ((volc.v[i] > 0.15 && worn.v[i] > 1500.0) as u8) << 2 | ((fold.v[i] > 5.0 && worn.v[i] > 3000.0) as u8) << 3;
        [r, (p.soil.v[i] / 2.5 * 255.0).clamp(0.0, 255.0) as u8, (age[i] / 400.0 * 255.0).clamp(0.0, 255.0) as u8, has]
    }).collect();
    put("rock.bin", rock)?;
    let names = |l: &[Kind]| l.iter().map(|k| format!("\"{}\"", k.name)).collect::<Vec<_>>().join(",");
    // this one says that the land is done: it appears whole or not at all
    put("world.new", format!("{{\"seed\":{seed},\"n\":{n},\"small\":{N},\"long\":{LONG},\"low\":{lo},\"span\":{span},\"north\":{},\n\"trees\":[{}],\n\"plants\":[{}]}}\n", sy as f32 / n as f32, names(trees), names(small)).into_bytes())?;
    std::fs::rename(dir.join("world.new"), dir.join("world.part"))?;
    Ok(())
}
