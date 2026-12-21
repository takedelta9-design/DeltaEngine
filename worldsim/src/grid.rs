// Square fields that close on themselves on both sides, and what is done with them.
use rayon::prelude::*;

pub const LONG: f32 = 262144.0; // metres from side to side

pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}
pub fn hash2(x: i32, y: i32, s: u32) -> u32 {
    hash((x as u32).wrapping_mul(0x9E3779B1) ^ hash((y as u32).wrapping_mul(0x85EBCA77) ^ s.wrapping_mul(0xC2B2AE3D)))
}
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}
pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E3779B9);
        unit(hash(self.0))
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}
pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
pub fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}
pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
// gradient noise that repeats after `per` cells; about -1..1
pub fn noise(x: f32, y: f32, per: i32, seed: u32) -> f32 {
    let (fx, fy) = (x.floor(), y.floor());
    let (u, v) = (x - fx, y - fy);
    let g = |i: i32, j: i32, dx: f32, dy: f32| {
        let a = unit(hash2((fx as i32 + i).rem_euclid(per), (fy as i32 + j).rem_euclid(per), seed)) * std::f32::consts::TAU;
        a.cos() * dx + a.sin() * dy
    };
    let q = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (su, sv) = (q(u), q(v));
    lerp(lerp(g(0, 0, u, v), g(1, 0, u - 1.0, v), su), lerp(g(0, 1, u, v - 1.0), g(1, 1, u - 1.0, v - 1.0), su), sv) * 1.5
}
// several sizes of it; x, y in 0..1 over the whole world, `first` waves from side to side at the coarsest
pub fn fbm(x: f32, y: f32, first: i32, n: u32, gain: f32, seed: u32) -> f32 {
    let (mut s, mut a, mut p, mut t) = (0.0, 1.0, first, 0.0);
    for o in 0..n {
        s += a * noise(x * p as f32, y * p as f32, p, seed.wrapping_add(o * 101));
        t += a;
        a *= gain;
        p *= 2;
    }
    s / t * 1.4
}
// sharp crests
pub fn ridged(x: f32, y: f32, first: i32, n: u32, gain: f32, seed: u32) -> f32 {
    let (mut s, mut a, mut p, mut t) = (0.0, 1.0, first, 0.0);
    for o in 0..n {
        let v = 1.0 - noise(x * p as f32, y * p as f32, p, seed.wrapping_add(o * 137)).abs() * 1.6;
        s += a * v.max(0.0).powi(2);
        t += a;
        a *= gain;
        p *= 2;
    }
    s / t
}

#[derive(Clone)]
pub struct Field {
    pub n: usize,
    pub v: Vec<f32>,
}
impl Field {
    pub fn new(n: usize, x: f32) -> Field {
        Field { n, v: vec![x; n * n] }
    }
    pub fn make(n: usize, f: impl Fn(usize, usize) -> f32 + Sync) -> Field {
        let mut v = vec![0.0; n * n];
        v.par_chunks_mut(n).enumerate().for_each(|(y, r)| r.iter_mut().enumerate().for_each(|(x, o)| *o = f(x, y)));
        Field { n, v }
    }
    pub fn at(&self, x: i32, y: i32) -> f32 {
        let m = self.n as i32 - 1;
        self.v[((y & m) * self.n as i32 + (x & m)) as usize]
    }
    // in cells, between the middles of cells
    pub fn line(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let (u, v, i, j) = (x - fx, y - fy, fx as i32, fy as i32);
        lerp(lerp(self.at(i, j), self.at(i + 1, j), u), lerp(self.at(i, j + 1), self.at(i + 1, j + 1), u), v)
    }
    // smooth through all points
    pub fn cubic(&self, x: f32, y: f32) -> f32 {
        let (fx, fy) = (x.floor(), y.floor());
        let (u, v, i, j) = (x - fx, y - fy, fx as i32, fy as i32);
        let w = |t: f32| [(-0.5 * t + 1.0) * t * t - 0.5 * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t];
        let (a, b) = (w(u), w(v));
        (0..4).map(|q| b[q] * (0..4).map(|p| a[p] * self.at(i - 1 + p as i32, j - 1 + q as i32)).sum::<f32>()).sum()
    }
    // the same on a grid of another size (cells cover the same ground)
    pub fn to(&self, n: usize) -> Field {
        if n == self.n {
            return self.clone();
        }
        if n < self.n {
            let k = self.n / n;
            return Field::make(n, |x, y| { let mut s = 0.0; for j in 0..k { for i in 0..k { s += self.v[(y * k + j) * self.n + x * k + i]; } } s / (k * k) as f32 });
        }
        let k = self.n as f32 / n as f32;
        Field::make(n, |x, y| self.cubic((x as f32 + 0.5) * k - 0.5, (y as f32 + 0.5) * k - 0.5))
    }
    pub fn each(&mut self, f: impl Fn(usize, &mut f32) + Sync) {
        let n = self.n;
        self.v.par_chunks_mut(n).enumerate().for_each(|(y, r)| r.iter_mut().enumerate().for_each(|(x, o)| f(y * n + x, o)));
    }
    // like a bell of this width (in cells): three box filters each way
    pub fn blur(&self, s: f32) -> Field {
        let n = self.n;
        if s < 0.3 {
            return self.clone();
        }
        // boxes with a soft edge, so that every width is possible
        let w = (4.0 * s * s + 1.0).sqrt();
        let r = (w - 1.0) * 0.5;
        let (ri, rf) = (r.floor() as usize, r.fract());
        let mut a = self.v.clone();
        let mut b = vec![0.0f32; n * n];
        for _ in 0..2 {
            for _ in 0..3 {
                b.par_chunks_mut(n).zip(a.par_chunks(n)).for_each(|(o, l)| {
                    let mut sum: f64 = (0..=2 * ri).map(|i| l[(i + n - ri) % n] as f64).sum();
                    for x in 0..n {
                        let (p, q) = (l[(x + n - ri - 1) % n], l[(x + ri + 1) % n]);
                        o[x] = ((sum + (p + q) as f64 * rf as f64) / w as f64) as f32;
                        sum += (l[(x + ri + 1) % n] - l[(x + n - ri) % n]) as f64;
                    }
                });
                std::mem::swap(&mut a, &mut b);
            }
            // and the other way
            b.par_chunks_mut(n).enumerate().for_each(|(y, o)| (0..n).for_each(|x| o[x] = a[x * n + y]));
            std::mem::swap(&mut a, &mut b);
        }
        Field { n, v: a }
    }
    pub fn slope(&self, x: i32, y: i32) -> (f32, f32) {
        let d = LONG / self.n as f32;
        ((self.at(x + 1, y) - self.at(x - 1, y)) / (2.0 * d), (self.at(x, y + 1) - self.at(x, y - 1)) / (2.0 * d))
    }
    // the value with this share of all cells below it
    pub fn share(&self, q: f32) -> f32 {
        let mut l: Vec<f32> = self.v.iter().step_by((self.v.len() / 65536).max(1)).copied().collect();
        l.sort_by(f32::total_cmp);
        l[((l.len() - 1) as f32 * q) as usize]
    }
}
// to the nearest cell with something in it, in cells
pub fn distance(n: usize, is: impl Fn(usize) -> bool) -> Field {
    let mut d = Field::new(n, 1e9);
    for i in 0..n * n {
        if is(i) {
            d.v[i] = 0.0;
        }
    }
    let m = n as i32;
    for _ in 0..2 {
        for y in 0..m {
            for x in 0..m {
                let i = (y * m + x) as usize;
                let b = [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, 1.4142), (1, -1, 1.4142)].iter().map(|o| d.at(x + o.0, y + o.1) + o.2).fold(d.v[i], f32::min);
                d.v[i] = b;
            }
        }
        for y in (0..m).rev() {
            for x in (0..m).rev() {
                let i = (y * m + x) as usize;
                let b = [(1, 0, 1.0), (0, 1, 1.0), (1, 1, 1.4142), (-1, 1, 1.4142)].iter().map(|o| d.at(x + o.0, y + o.1) + o.2).fold(d.v[i], f32::min);
                d.v[i] = b;
            }
        }
    }
    d
}
