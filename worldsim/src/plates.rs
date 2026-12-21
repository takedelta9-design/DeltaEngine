// The crust. Plates carry their own pieces of it about; where two meet the heavier goes down, where they part new floor is born.
// One cell of the world stands for about fifty kilometres of the real Earth, one step for two million years.
use crate::flow::{beside, ROUND};
use crate::grid::*;
use rayon::prelude::*;

pub const DT: f32 = 2.0; // million years
pub const THICK: usize = 0; // of the crust, km
pub const CONT: usize = 1; // 1 continent, 0 sea floor
pub const AGE: usize = 2; // of the sea floor, million years
pub const FOLD: usize = 3; // pressed together lately, km
pub const VOLC: usize = 4; // volcanoes, 1: one after the other
pub const SED: usize = 5; // what rivers laid down here, m
pub const WORN: usize = 6; // how much is gone from above, m
pub const HIGH: usize = 7; // the ground, m
pub const LIME: usize = 8; // shells in warm shallow water, m
pub const COAL: usize = 9; // sunken forests, m
pub const SALT: usize = 10; // dried up, m
pub const BASE: usize = 11; // how long since it was last folded, million years
pub const NF: usize = 12;

pub struct Plate {
    pub v: (f32, f32), // cells a step
    acc: (f32, f32),
    kick: (f32, f32, f32), // what tore it off, and how long it goes on
    pub alive: bool,
    pub area: usize,
}
pub struct Crust {
    pub n: usize,
    pub time: f32,
    pub plate: Vec<u8>,
    pub f: Vec<Field>,
    pub plates: Vec<Plate>,
    pub edge: Vec<u8>, // what happened here in this step: 1 goes down, 2 pressed together, 3 new floor
    pub rose: Field,   // by how much the ground was lifted in this step, m
    pressed: Vec<f32>, // plates a, b: how much went under in the collision
    pull: Vec<(f32, f32)>,
    spots: Vec<(f32, f32)>,
    rng: Rng,
    seed: u32,
}
// how high crust floats
pub fn float(thick: f32, cont: f32, age: f32) -> f32 {
    let sea = -520.0 - 62.0 * age.max(0.0).min(140.0).sqrt() + (thick - 7.0).max(0.0) * 74.0;
    let land = (thick - 35.5) * 78.0;
    let land = if land < 0.0 { land * 0.24 } else { land };
    lerp(sea, land, smooth(cont))
}
impl Crust {
    pub fn new(n: usize, seed: u32) -> Crust {
        let mut rng = Rng(seed.wrapping_mul(977));
        let k = 10;
        let seeds: Vec<(f32, f32, f32)> = (0..k).map(|_| (rng.next(), rng.next(), rng.range(0.0, 0.10))).collect();
        let wrap = |d: f32| d - d.round();
        let plate: Vec<u8> = (0..n * n).into_par_iter().map(|i| {
            let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
            let (x, y) = (x + 0.075 * fbm(x, y, 4, 5, 0.55, seed + 1), y + 0.075 * fbm(x, y, 4, 5, 0.55, seed + 2));
            (0..k).min_by(|a, b| { let d = |q: &(f32, f32, f32)| wrap(x - q.0).hypot(wrap(y - q.1)) + q.2; d(&seeds[*a]).total_cmp(&d(&seeds[*b])) }).unwrap() as u8
        }).collect();
        let land = Field::make(n, |x, y| { let (x, y) = (x as f32 / n as f32, y as f32 / n as f32); fbm(x, y, 2, 6, 0.5, seed + 5) });
        let cut = land.share(0.44);
        let cont = Field { n, v: land.v.iter().map(|v| step(-0.03, 0.03, v - cut)).collect() };
        let rough = Field::make(n, |x, y| { let (x, y) = (x as f32 / n as f32, y as f32 / n as f32); fbm(x, y, 7, 5, 0.55, seed + 9) });
        let thick = Field { n, v: cont.v.iter().zip(&rough.v).zip(&land.v).map(|((c, r), l)| lerp(7.0, 36.5 + 3.0 * r + 6.0 * (l - cut).clamp(-0.2, 0.5), *c)).collect() };
        let age = Field { n, v: rough.v.iter().map(|r| 60.0 + 50.0 * r).collect() };
        let high = Field::make(n, |x, y| { let i = y * n + x; float(thick.v[i], cont.v[i], age.v[i]) + 60.0 * rough.v[i] + 40.0 * (unit(hash2(x as i32, y as i32, seed)) - 0.5) });
        let zero = Field::new(n, 0.0);
        let mut f: Vec<Field> = (0..NF).map(|_| zero.clone()).collect();
        (f[THICK], f[CONT], f[AGE], f[HIGH]) = (thick, cont, age, high);
        f[BASE] = Field::new(n, 900.0);
        let spots = (0..5).map(|_| (rng.next() * n as f32, rng.next() * n as f32)).collect();
        let plates = (0..k).map(|_| Plate { v: (0.0, 0.0), acc: (0.0, 0.0), kick: (0.0, 0.0, 0.0), alive: true, area: 1 }).collect();
        Crust { n, time: 0.0, plate, f, plates, edge: vec![0; n * n], rose: zero, pressed: vec![0.0; 32 * 32], pull: vec![(0.0, 0.0); 32], spots, rng, seed }
    }
    // the slow stream in the mantle below
    fn stream(&self, x: f32, y: f32) -> (f32, f32) {
        let long = 130.0;
        let k = (self.time / long).floor();
        let w = smooth(self.time / long - k);
        let p = |x: f32, y: f32| { let s = |k: f32| noise(x * 2.0, y * 2.0, 2, self.seed + 900 + k as u32 * 13) + 0.6 * noise(x * 3.0, y * 3.0, 3, self.seed + 1900 + k as u32 * 17); lerp(s(k), s(k + 1.0), w) };
        let e = 0.01;
        ((p(x + e, y) - p(x - e, y)) / (2.0 * e), (p(x, y + e) - p(x, y - e)) / (2.0 * e))
    }
    fn drive(&mut self) {
        let n = self.n;
        let np = self.plates.len();
        let mut sum = vec![(0.0f32, 0.0f32, 0usize); np];
        for y in (0..n).step_by(8) {
            for x in (0..n).step_by(8) {
                let k = self.plate[y * n + x] as usize;
                let s = self.stream(x as f32 / n as f32, y as f32 / n as f32);
                sum[k] = (sum[k].0 + s.0, sum[k].1 + s.1, sum[k].2 + 1);
            }
        }
        let mut area = vec![0usize; np];
        self.plate.iter().for_each(|p| area[*p as usize] += 1);
        for k in 0..np {
            let p = &mut self.plates[k];
            p.area = area[k];
            p.alive = area[k] > 0;
            if !p.alive {
                continue;
            }
            let c = 1.0 / sum[k].2.max(1) as f32;
            let side = (area[k] as f32).sqrt();
            let pull = self.pull[k];
            let on = smooth(p.kick.2 / 12.0);
            let mut to = (sum[k].0 * c * 0.17 + pull.0 / side * 0.34 + p.kick.0 * on, sum[k].1 * c * 0.17 + pull.1 / side * 0.34 + p.kick.1 * on);
            p.kick.2 = (p.kick.2 - 1.0).max(0.0);
            let l = to.0.hypot(to.1);
            let most = 0.92f32;
            if l > most {
                to = (to.0 / l * most, to.1 / l * most);
            }
            p.v = (lerp(p.v.0, to.0, 0.10), lerp(p.v.1, to.1, 0.10));
        }
        // continents that are pressed together hold on to each other
        for a in 0..np {
            for b in a + 1..np {
                let c = self.pressed[a * 32 + b];
                if c <= 0.0 || !self.plates[a].alive || !self.plates[b].alive {
                    continue;
                }
                let (aa, ab) = (area[a] as f32, area[b] as f32);
                let (va, vb) = (self.plates[a].v, self.plates[b].v);
                let k = (c * 0.00006).min(0.5);
                let m = ((va.0 * aa + vb.0 * ab) / (aa + ab), (va.1 * aa + vb.1 * ab) / (aa + ab));
                self.plates[a].v = (lerp(va.0, m.0, k), lerp(va.1, m.1, k));
                self.plates[b].v = (lerp(vb.0, m.0, k), lerp(vb.1, m.1, k));
                let rel = (va.0 - vb.0).hypot(va.1 - vb.1);
                if c > 2600.0 && rel < 0.30 || c > 9000.0 {
                    // grown together
                    let (big, small) = if aa > ab { (a, b) } else { (b, a) };
                    self.plate.iter_mut().for_each(|p| if *p as usize == small { *p = big as u8 });
                    self.plates[small].alive = false;
                    self.plates[big].v = m;
                    for q in 0..np {
                        let (i, j) = (small.min(q) * 32 + small.max(q), big.min(q) * 32 + big.max(q));
                        if q != big {
                            self.pressed[j] += self.pressed[i];
                        }
                        self.pressed[i] = 0.0;
                    }
                }
            }
        }
        self.pressed.iter_mut().for_each(|p| *p *= 0.97);
        // a big one tears
        let live = self.plates.iter().filter(|p| p.alive).count();
        let mut land = vec![0.0f32; np];
        (0..n * n).for_each(|i| land[self.plate[i] as usize] += self.f[CONT].v[i]);
        let worth = |k: usize| area[k] as f32 + 0.9 * land[k];
        let Some(big) = (0..np).filter(|k| self.plates[*k].alive).max_by(|a, b| worth(*a).total_cmp(&worth(*b))) else { return };
        let share = area[big] as f32 / (n * n) as f32;
        if share > 0.27 || live < 8 && self.rng.next() < 0.12 {
            self.tear(big);
        }
    }
    fn tear(&mut self, k: usize) {
        let n = self.n;
        // its middle, on a world without edges
        let mut m = [0.0f64; 4];
        for i in 0..n * n {
            if self.plate[i] as usize == k {
                let (x, y) = ((i % n) as f64 / n as f64 * std::f64::consts::TAU, (i / n) as f64 / n as f64 * std::f64::consts::TAU);
                (m[0], m[1], m[2], m[3]) = (m[0] + x.cos(), m[1] + x.sin(), m[2] + y.cos(), m[3] + y.sin());
            }
        }
        let c = (m[1].atan2(m[0]) as f32 / std::f32::consts::TAU, m[3].atan2(m[2]) as f32 / std::f32::consts::TAU);
        let s = self.seed.wrapping_add(self.time as u32 * 31);
        let wrap = |d: f32| d - d.round();
        let mut best: Option<(f32, f32, Vec<bool>)> = None;
        for _ in 0..8 {
            let (a, off) = (self.rng.range(0.0, std::f32::consts::TAU), self.rng.range(-0.04, 0.04));
            let d = (a.cos(), a.sin());
            let side: Vec<bool> = (0..n * n).into_par_iter().map(|i| {
                let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
                wrap(x - c.0) * d.0 + wrap(y - c.1) * d.1 + 0.055 * fbm(x, y, 5, 5, 0.6, s) > off
            }).collect();
            let (mut p, mut q) = (0, 0);
            (0..n * n).filter(|i| self.plate[*i] as usize == k).for_each(|i| if side[i] { p += 1 } else { q += 1 });
            let even = p.min(q) as f32 / (p + q).max(1) as f32;
            if best.as_ref().map_or(true, |b| even > b.0) {
                best = Some((even, a, side));
            }
        }
        let Some((_, a, side)) = best.filter(|b| b.0 > 0.22) else { return };
        let new = (0..self.plates.len()).find(|i| !self.plates[*i].alive).unwrap_or(self.plates.len());
        if new >= 24 {
            return;
        }
        let d = (a.cos() * 0.62, a.sin() * 0.62);
        let v = self.plates[k].v;
        let p = Plate { v: (v.0 + d.0 * 0.3, v.1 + d.1 * 0.3), acc: (0.0, 0.0), kick: (d.0, d.1, 46.0), alive: true, area: 1 };
        if new == self.plates.len() { self.plates.push(p) } else { self.plates[new] = p }
        self.plates[k].kick = (-d.0, -d.1, 46.0);
        for i in 0..n * n {
            if self.plate[i] as usize == k && side[i] {
                self.plate[i] = new as u8;
            }
        }
        for q in 0..32 {
            self.pressed[new.min(q) * 32 + new.max(q)] = 0.0;
        }
    }
    pub fn step(&mut self) {
        let n = self.n;
        self.time += DT;
        self.drive();
        self.pull.iter_mut().for_each(|p| *p = (p.0 * 0.7, p.1 * 0.7));
        let np = self.plates.len();
        let shift: Vec<(i32, i32)> = self.plates.iter_mut().map(|p| {
            if !p.alive {
                return (0, 0);
            }
            p.acc = (p.acc.0 + p.v.0, p.acc.1 + p.v.1);
            let s = (p.acc.0.round(), p.acc.1.round());
            p.acc = (p.acc.0 - s.0, p.acc.1 - s.1);
            (s.0 as i32, s.1 as i32)
        }).collect();
        let m = n as i32 - 1;
        let from = |i: usize, k: usize| { let (x, y) = ((i % n) as i32, (i / n) as i32); (((y - shift[k].1) & m) * n as i32 + ((x - shift[k].0) & m)) as usize };
        let alive: Vec<usize> = (0..np).filter(|k| self.plates[*k].alive).collect();
        // who comes to lie here, and who has to go under
        let (plate, cont, age) = (&self.plate, &self.f[CONT], &self.f[AGE]);
        let claims: Vec<(u32, u8, [(u32, u8); 2])> = (0..n * n).into_par_iter().map(|i| {
            let mut win: Option<(f32, usize, usize)> = None;
            let mut lost = [(u32::MAX, 255u8); 2];
            let mut nl = 0;
            for &k in &alive {
                let s = from(i, k);
                if plate[s] as usize != k {
                    continue;
                }
                let c = cont.v[s];
                // light crust stays up; of two sea floors the older one goes down
                let w = if c > 0.35 { 1000.0 + k as f32 } else { 400.0 - age.v[s].min(200.0) - k as f32 * 3.0 + c * 300.0 };
                let gone = match win {
                    None => { win = Some((w, s, k)); continue }
                    Some((v, a, b)) if w > v => { win = Some((w, s, k)); (a as u32, b as u8) }
                    _ => (s as u32, k as u8),
                };
                if nl < 2 {
                    lost[nl] = gone;
                    nl += 1;
                }
            }
            win.map_or((u32::MAX, 255, lost), |(_, s, k)| (s as u32, k as u8, lost))
        }).collect();
        let old: Vec<Field> = std::mem::take(&mut self.f);
        self.f = old.par_iter().map(|o| Field { n, v: claims.iter().map(|c| if c.0 == u32::MAX { f32::NAN } else { o.v[c.0 as usize] }).collect() }).collect();
        self.plate = claims.iter().map(|c| c.1).collect();
        self.edge = vec![0; n * n];
        let zero = Field::new(n, 0.0);
        let (mut press, mut vent, mut wedge, mut born) = (zero.clone(), zero.clone(), zero.clone(), zero.clone());
        for (i, c) in claims.iter().enumerate() {
            for (s, k) in c.2.iter().filter(|l| l.0 != u32::MAX) {
                let (s, k, w) = (*s as usize, *k as usize, c.1 as usize);
                let rel = (self.plates[k].v.0 - self.plates[w].v.0, self.plates[k].v.1 - self.plates[w].v.1);
                let l = rel.0.hypot(rel.1).max(1e-4);
                let into = (rel.0 / l, rel.1 / l);
                let (cl, cw) = (old[CONT].v[s], self.f[CONT].v[i]);
                let (x, y) = ((i % n) as f32, (i / n) as f32);
                let put = |f: &mut Field, far: f32, aside: f32, much: f32| {
                    let p = (x + into.0 * far - into.1 * aside, y + into.1 * far + into.0 * aside);
                    f.v[((p.1.round() as i32 & m) * n as i32 + (p.0.round() as i32 & m)) as usize] += much;
                };
                let (r1, r2) = (self.rng.next(), self.rng.next());
                if cl > 0.35 && cw > 0.35 {
                    // two continents: nothing goes under, all of it is pressed together
                    self.edge[i] = 2;
                    let (a, b) = (k.min(w), k.max(w));
                    self.pressed[a * 32 + b] += 1.0;
                    put(&mut press, -20.0 + 56.0 * r1 * r1.sqrt(), 12.0 * (r2 - 0.5), old[THICK].v[s] * 0.80);
                    // what the rivers had laid down before it goes along
                    put(&mut wedge, 3.0 * r2, 0.0, 1.0 + (old[SED].v[s] * 0.001).min(3.0));
                } else {
                    self.edge[i] = 1;
                    let much = 1.0 + old[AGE].v[s].clamp(0.0, 150.0) / 90.0;
                    self.pull[k] = (self.pull[k].0 + into.0 * much, self.pull[k].1 + into.1 * much);
                    self.pull[w] = (self.pull[w].0 - into.0 * 0.25, self.pull[w].1 - into.1 * 0.25);
                    // the rock above the sinking floor melts: a row of volcanoes behind the trench
                    put(&mut vent, 22.0 + 16.0 * r1 + 9.0 * noise(x * 0.04, y * 0.04, 20, self.seed + 77), 8.0 * (r2 - 0.5), if cw > 0.5 { 5.5 } else { 8.0 });
                    put(&mut wedge, 1.5 + 3.5 * r2, 0.0, 1.0 + 1.2 * cl * old[THICK].v[s] / 10.0 + (old[SED].v[s] * 0.002).min(3.0));
                }
            }
        }
        // new floor where nobody is
        let mut open: Vec<usize> = (0..n * n).filter(|i| self.plate[*i] == 255).collect();
        let mut turn = self.time as u32;
        while !open.is_empty() {
            turn += 1;
            let got: Vec<(usize, u8)> = open.iter().filter_map(|i| {
                let r = hash2(*i as i32, turn as i32, 5) as usize;
                (0..4).map(|q| beside(n, *i, ROUND[(q + r) & 3])).find(|j| self.plate[*j] != 255).map(|j| (*i, self.plate[j]))
            }).collect();
            if got.is_empty() {
                break;
            }
            for (i, p) in got {
                self.plate[i] = p;
                self.edge[i] = 3;
                born.v[i] = 1.0;
                for (q, v) in [(THICK, 7.0), (CONT, 0.0), (AGE, 0.0), (FOLD, 0.0), (VOLC, 0.15), (SED, 0.0), (WORN, 0.0), (HIGH, -560.0), (LIME, 0.0), (COAL, 0.0), (SALT, 0.0), (BASE, 0.0)] {
                    self.f[q].v[i] = v;
                }
            }
            open.retain(|i| self.plate[*i] == 255);
        }
        // ---- what that does to the crust
        for (i, p) in self.spots.iter_mut().enumerate() {
            // plumes from far below hardly move
            let a = self.seed as f32 + i as f32 * 2.4 + self.time * 0.004;
            *p = (p.0 + a.cos() * 0.03, p.1 + a.sin() * 0.03);
            let beat = 0.5 + 0.9 * unit(hash2(i as i32, self.time as i32 / 3, 41));
            vent.v[((p.1 as i32 & m) * n as i32 + (p.0 as i32 & m)) as usize] += 34.0 * beat;
        }
        // folds run along the front and are not the same everywhere
        let (tx, seed) = (self.time * 0.0011, self.seed);
        let rough = |i: usize, s: u32| { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); ridged(x + tx * 0.0, y, 24, 3, 0.55, seed + s) };
        let press = { let (a, b) = (press.blur(4.0), press.blur(13.0)); Field::make(n, |x, y| { let i = y * n + x; (a.v[i] * 0.5 + b.v[i] * 0.5) * (0.45 + 0.95 * rough(i, 60)) }) };
        let vent = { let (a, b) = (vent.blur(1.6), vent.blur(7.0)); Field::make(n, |x, y| { let i = y * n + x; (a.v[i] * 0.30 + b.v[i] * 0.70) * (0.5 + 0.9 * rough(i, 61)) }) };
        let wedge = wedge.blur(2.2);
        let near_new = born.blur(4.5);
        let was = self.f[THICK].clone();
        for i in 0..n * n {
            let c = self.f[CONT].v[i];
            let t = &mut self.f[THICK].v[i];
            let add = press.v[i] * step(0.2, 0.6, c) + vent.v[i] + wedge.v[i] * 0.45 * (0.3 + c);
            *t += add;
            // the edges of a tearing continent are drawn out thin
            if c > 0.3 && near_new.v[i] > 0.002 {
                *t += (27.5 - *t).min(0.0) * (near_new.v[i] * 1.6).min(0.22);
            }
            *t = t.max(6.5);
            self.f[CONT].v[i] = (c + (vent.v[i] + wedge.v[i] * 0.25) * 0.045 * (1.0 - c)).min(1.0);
            self.f[AGE].v[i] += DT;
            self.f[FOLD].v[i] = self.f[FOLD].v[i] * 0.965 + press.v[i];
            self.f[VOLC].v[i] = self.f[VOLC].v[i] * 0.90 + vent.v[i] * 0.25;
            self.f[BASE].v[i] = if press.v[i] + vent.v[i] * 0.5 > 0.35 { 0.0 } else { self.f[BASE].v[i] + DT };
        }
        // too thick: it flows apart below, and makes a high plain
        for _ in 0..3 {
            let o = self.f[THICK].clone();
            self.f[THICK].each(|i, v| {
                let (x, y) = ((i % n) as i32, (i / n) as i32);
                let over = |t: f32| (t - 56.0).max(0.0);
                let s: f32 = ROUND[..4].iter().map(|q| over(o.at(x + q.0, y + q.1))).sum();
                *v += (s - 4.0 * over(o.v[i])) * 0.20;
            });
        }
        // the ground follows, a little slower under the sea
        let d = Field { n, v: (0..n * n).map(|i| {
            let (a, b) = (was.v[i], self.f[THICK].v[i]);
            let (c, g) = (self.f[CONT].v[i], self.f[AGE].v[i]);
            float(b, c, g) - float(a, c, (g - DT).max(0.0))
        }).collect() }.blur(0.8);
        let goal = Field { n, v: (0..n * n).map(|i| float(self.f[THICK].v[i], self.f[CONT].v[i], self.f[AGE].v[i])).collect() };
        let (gs, hs) = (goal.blur(3.0), self.f[HIGH].blur(3.0));
        // and the mantle below heaves and sinks a little
        let (t, s) = (self.time * 0.0035, self.seed);
        let sway = Field::make(n, |x, y| { let (x, y) = (x as f32 / n as f32, y as f32 / n as f32); 26.0 * fbm(x + t, y - t * 0.7, 5, 4, 0.65, s + 300) });
        for i in 0..n * n {
            let c = self.f[CONT].v[i];
            let k = lerp(0.16, 0.05, smooth(c));
            let up = d.v[i] + (gs.v[i] - hs.v[i]).clamp(-160.0, 160.0) * k;
            let up = up + sway.v[i] * smooth(c);
            self.f[HIGH].v[i] += up;
            self.rose.v[i] = up;
        }
    }
    // rock that the rivers took away or laid down: the crust gets lighter and comes up again around it
    pub fn unload(&mut self, gone: &Field) {
        let back = gone.blur(7.0);
        for i in 0..self.n * self.n {
            let g = gone.v[i];
            self.f[THICK].v[i] = (self.f[THICK].v[i] - g * 0.001).max(6.5);
            self.f[HIGH].v[i] += back.v[i] * 0.80;
            self.rose.v[i] += back.v[i] * 0.80;
            if g > 0.0 {
                self.f[WORN].v[i] += g;
                for q in [SED, LIME, COAL, SALT] {
                    // the youngest goes first
                    self.f[q].v[i] = (self.f[q].v[i] - g).max(0.0);
                }
            } else {
                self.f[SED].v[i] -= g;
                self.f[WORN].v[i] = (self.f[WORN].v[i] + g).max(0.0);
            }
        }
    }
}
