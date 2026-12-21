// The Neural Deformable Optimizer (NeDO: Zhou, Zhou, Cao, Macklin, Chen 2026, https://zhoujingyu.com/nedo.pdf). A small graph network
// that has learned how to walk down the energy of a deformable thing: it sees the slope at every point now, the slope before and the step
// before, and says where every point should go next. It knows nothing of cloth: anything that can say "this is my slope" can use it
// (cloth here; the soft tissue of the body is meant to follow).
// Our own code after the paper and its reference implementation (Apache 2.0). The weights are theirs: assets/cloth/nedo.bin, packed by
// tools/nedo_weights.py, licence in assets/cloth/LICENSE-NEDO.txt.
// `Hand` is the same step written by hand, after what the authors found the network to do (a slope divided by the stiffness at each point,
// the momentum of conjugate gradients, one step length for all): it costs a hundredth of the network on a CPU and needs no weights.
use glam::Vec3;

#[path = "nedo_gpu.rs"]
mod gpu;

const W: usize = 96;

struct Lin {
    nin: usize,
    nout: usize,
    wt: Vec<f32>, // turned: wt[i * nout + j] is what input i gives to output j
    b: Vec<f32>,
}
impl Lin {
    #[inline(always)]
    fn run<const FMA: bool>(&self, x: &[f32], out: &mut [f32]) {
        let n = self.nout;
        let out = &mut out[..n];
        out.copy_from_slice(&self.b);
        for (i, &xi) in x[..self.nin].iter().enumerate() {
            let col = &self.wt[i * n..(i + 1) * n];
            if FMA {
                for j in 0..n {
                    out[j] = col[j].mul_add(xi, out[j]);
                }
            } else {
                for j in 0..n {
                    out[j] += col[j] * xi;
                }
            }
        }
    }
}
struct Norm {
    w: Vec<f32>,
    b: Vec<f32>,
}
impl Norm {
    #[inline(always)]
    fn run(&self, x: &[f32], out: &mut [f32]) {
        let n = self.w.len();
        let inv_n = 1.0 / n as f32;
        let mean = x[..n].iter().sum::<f32>() * inv_n;
        let var = x[..n].iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() * inv_n;
        let k = 1.0 / (var + 1e-5).sqrt();
        for j in 0..n {
            out[j] = (x[j] - mean) * k * self.w[j] + self.b[j];
        }
    }
}
#[inline(always)]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}
// x * Phi(x), with the error function after Abramowitz and Stegun 7.1.26 (good to 1.5e-7)
#[inline(always)]
fn gelu(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * z);
    let erf = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-z * z).exp();
    0.5 * x * (1.0 + if x < 0.0 { -erf } else { erf })
}

// who is next to whom, each point itself included
pub struct Graph {
    pub start: Vec<u32>,
    pub near: Vec<u32>,
}
impl Graph {
    pub fn new(n: usize, edges: impl Iterator<Item = (u32, u32)>) -> Graph {
        let mut l: Vec<Vec<u32>> = (0..n as u32).map(|i| vec![i]).collect();
        for (a, b) in edges {
            if !l[a as usize].contains(&b) {
                l[a as usize].push(b);
                l[b as usize].push(a);
            }
        }
        let mut start = vec![0u32];
        let mut near = Vec::new();
        for q in l {
            near.extend(q);
            start.push(near.len() as u32);
        }
        Graph { start, near }
    }
    pub fn of(&self, i: usize) -> &[u32] {
        &self.near[self.start[i] as usize..self.start[i + 1] as usize]
    }
}
// what an optimizer remembers of the step before
#[derive(Clone)]
pub struct History {
    pub g: Vec<Vec3>,
    pub dx: Vec<Vec3>,
    pub log_s: [f32; 3], // the length of a step, per axis
    pub dir: Vec<Vec3>,  // Hand: the direction before
    pub gz: f32,
}
impl History {
    pub fn new(n: usize) -> History {
        History { g: vec![Vec3::ZERO; n], dx: vec![Vec3::ZERO; n], log_s: [(1e-4f32).ln(); 3], dir: vec![Vec3::ZERO; n], gz: 0.0 }
    }
}

impl Net {
    pub fn on_card(&self) -> bool {
        self.gpu.is_some()
    }
}
pub struct Net {
    enc: [Lin; 2],
    norm1: Norm,
    proj: Lin,
    norm2: Norm,
    mlp: [Lin; 2],
    out: Norm,
    dir: [Lin; 2],
    scale: [Lin; 2],
    fma: bool,
    pub threads: usize,
    gpu: Option<gpu::Gpu>, // the same network on the graphics card: used when there is one
}
impl Net {
    pub fn load(path: &str) -> Option<Net> {
        let b = std::fs::read(path).ok()?;
        if b.len() != 8 + 113_574 * 4 || &b[..4] != b"NEDO" || u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize != W {
            return None;
        }
        // the order of the file: tools/nedo_weights.py
        let f: Vec<f32> = b[8..].chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let mut at = 0;
        let mut vec = |n: usize| {
            let v = f[at..at + n].to_vec();
            at += n;
            v
        };
        fn lin(nin: usize, nout: usize, vec: &mut dyn FnMut(usize) -> Vec<f32>) -> Lin {
            let w = vec(nin * nout);
            let b = vec(nout);
            let mut wt = vec![0.0; nin * nout];
            for j in 0..nout {
                for i in 0..nin {
                    wt[i * nout + j] = w[j * nin + i];
                }
            }
            Lin { nin, nout, wt, b }
        }
        let enc = [lin(9, W, &mut vec), lin(W, W, &mut vec)];
        let norm1 = Norm { w: vec(W), b: vec(W) };
        let proj = lin(W, W, &mut vec);
        let norm2 = Norm { w: vec(W), b: vec(W) };
        let mlp = [lin(W, 4 * W, &mut vec), lin(4 * W, W, &mut vec)];
        let out = Norm { w: vec(W), b: vec(W) };
        let dir = [lin(W, W, &mut vec), lin(W, 3, &mut vec)];
        let scale = [lin(W, W, &mut vec), lin(W, 3, &mut vec)];
        #[cfg(target_arch = "x86_64")]
        let fma = is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let fma = false;
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
        let gpu = gpu::Gpu::new(&f);
        Some(Net { enc, norm1, proj, norm2, mlp, out, dir, scale, fma, threads, gpu })
    }

    // the first half, point by point: what it sees -> h0 and its norm
    #[inline(always)]
    fn first<const FMA: bool>(&self, feat: &[[f32; 9]], h0: &mut [[f32; W]], n1: &mut [[f32; W]]) {
        let mut t = [0.0f32; W];
        for ((f, h), n) in feat.iter().zip(h0.iter_mut()).zip(n1.iter_mut()) {
            self.enc[0].run::<FMA>(f, &mut t);
            t.iter_mut().for_each(|x| *x = silu(*x));
            self.enc[1].run::<FMA>(&t, h);
            self.norm1.run(h, n);
        }
    }
    // the second half: the neighbours' mean, the block, and the heads. Returns the sum of what the scale head reads
    #[inline(always)]
    fn second<const FMA: bool>(&self, g: &Graph, from: usize, h0: &[[f32; W]], n1: &[[f32; W]], dir: &mut [Vec3]) -> [f32; W] {
        let (mut m, mut r, mut t, mut big, mut z) = ([0.0f32; W], [0.0f32; W], [0.0f32; W], [0.0f32; 4 * W], [0.0f32; W]);
        let mut sum = [0.0f32; W];
        for (k, d) in dir.iter_mut().enumerate() {
            let i = from + k;
            let near = g.of(i);
            m.fill(0.0);
            for &j in near {
                let q = &n1[j as usize];
                for c in 0..W {
                    m[c] += q[c];
                }
            }
            let inv = 1.0 / near.len() as f32;
            m.iter_mut().for_each(|x| *x *= inv);
            self.proj.run::<FMA>(&m, &mut r);
            for c in 0..W {
                r[c] += h0[i][c];
            }
            self.norm2.run(&r, &mut t);
            self.mlp[0].run::<FMA>(&t, &mut big);
            big.iter_mut().for_each(|x| *x = gelu(*x));
            self.mlp[1].run::<FMA>(&big, &mut t);
            for c in 0..W {
                r[c] += t[c];
            }
            self.out.run(&r, &mut z);
            for c in 0..W {
                sum[c] += z[c];
            }
            self.dir[0].run::<FMA>(&z, &mut t);
            t.iter_mut().for_each(|x| *x = silu(*x));
            let mut o = [0.0f32; 3];
            self.dir[1].run::<FMA>(&t, &mut o);
            *d = Vec3::new(o[0].tanh(), o[1].tanh(), o[2].tanh());
        }
        sum
    }
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn first_fast(&self, feat: &[[f32; 9]], h0: &mut [[f32; W]], n1: &mut [[f32; W]]) {
        self.first::<true>(feat, h0, n1)
    }
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn second_fast(&self, g: &Graph, from: usize, h0: &[[f32; W]], n1: &[[f32; W]], dir: &mut [Vec3]) -> [f32; W] {
        self.second::<true>(g, from, h0, n1, dir)
    }
    fn first_any(&self, feat: &[[f32; 9]], h0: &mut [[f32; W]], n1: &mut [[f32; W]]) {
        #[cfg(target_arch = "x86_64")]
        if self.fma {
            return unsafe { self.first_fast(feat, h0, n1) };
        }
        self.first::<false>(feat, h0, n1)
    }
    fn second_any(&self, g: &Graph, from: usize, h0: &[[f32; W]], n1: &[[f32; W]], dir: &mut [Vec3]) -> [f32; W] {
        #[cfg(target_arch = "x86_64")]
        if self.fma {
            return unsafe { self.second_fast(g, from, h0, n1, dir) };
        }
        self.second::<false>(g, from, h0, n1, dir)
    }

    // One step of the optimizer: the slope at every point -> where every point should go. The caller may shorten the step (things in the
    // way) and then says what was really done: `done`.
    pub fn step(&self, graph: &Graph, grad: &[Vec3], h: &mut History, work: &mut Work) -> Vec<Vec3> {
        let n = grad.len();
        let peak = grad.iter().fold(0.0f32, |a, g| a.max(g.abs().max_element()));
        let rms = if peak > 0.0 {
            let inv_peak = 1.0 / peak;
            peak * (grad.iter().map(|g| (*g * inv_peak).length_squared()).sum::<f32>() * (1.0 / (3 * n.max(1)) as f32)).max(f32::MIN_POSITIVE).sqrt()
        } else {
            f32::MIN_POSITIVE
        };
        let rms = rms.max(f32::MIN_POSITIVE);
        let inv_rms = 1.0 / rms;
        let inv_s = Vec3::from(h.log_s.map(|l| 1.0 / l.exp().max(f32::MIN_POSITIVE)));
        let clip = |v: Vec3| Vec3::new((v.x * 0.1).tanh(), (v.y * 0.1).tanh(), (v.z * 0.1).tanh()) * 10.0;
        work.feat.clear();
        work.feat.reserve(n);
        for i in 0..n {
            let (a, b, c) = (clip(grad[i] * inv_rms), clip(h.g[i] * inv_rms), clip(h.dx[i] * inv_s));
            work.feat.push([a.x, a.y, a.z, b.x, b.y, b.z, c.x, c.y, c.z]);
        }
        let mut pooled = [0.0f32; W];
        let card = self.gpu.as_ref().map(|gpu| gpu.run(graph, &work.feat, &mut work.gpu));
        // NEDO=both: both ways, and how far apart they are
        static NEDO_BOTH: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let both = card.is_some() && *NEDO_BOTH.get_or_init(|| std::env::var("NEDO").map(|s| s == "both").unwrap_or(false));
        let mut dir = if card.is_none() || both { vec![Vec3::ZERO; n] } else { Vec::with_capacity(n) };
        if card.is_none() || both {
            work.h0.resize(n, [0.0; W]);
            work.n1.resize(n, [0.0; W]);
            let per = n.div_ceil(self.threads.max(1).min(n.div_ceil(96).max(1))).max(1);
            let inv_n = 1.0 / n.max(1) as f32;
            if n <= per {
                self.first_any(&work.feat, &mut work.h0, &mut work.n1);
                let q = self.second_any(graph, 0, &work.h0, &work.n1, &mut dir);
                for c in 0..W {
                    pooled[c] = q[c] * inv_n;
                }
            } else {
                let Work { feat, h0, n1, .. } = work;
                std::thread::scope(|sc| {
                    for ((f, a), b) in feat.chunks(per).zip(h0.chunks_mut(per)).zip(n1.chunks_mut(per)) {
                        sc.spawn(move || self.first_any(f, a, b));
                    }
                });
                let (h0, n1) = (&*h0, &*n1);
                let sums: Vec<[f32; W]> = std::thread::scope(|sc| {
                    let l: Vec<_> = dir.chunks_mut(per).enumerate().map(|(k, d)| sc.spawn(move || self.second_any(graph, k * per, h0, n1, d))).collect();
                    l.into_iter().map(|t| t.join().unwrap()).collect()
                });
                for q in &sums {
                    for c in 0..W {
                        pooled[c] += q[c] * inv_n;
                    }
                }
            }
        }
        if let Some((d, p)) = card {
            if both {
                let a = dir.iter().zip(&d).map(|(a, b)| (*a - Vec3::from(*b)).abs().max_element()).fold(0.0, f32::max);
                let b = pooled.iter().zip(&p).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
                println!("card against processor: direction {a:.2e}, pooled {b:.2e}");
            }
            if dir.is_empty() {
                dir.extend(d.into_iter().map(Vec3::from));
            } else {
                dir.iter_mut().zip(d).for_each(|(a, b)| *a = Vec3::from(b));
            }
            pooled = p;
        }
        let (mut t, mut q) = ([0.0f32; W], [0.0f32; 3]);
        self.scale[0].run::<false>(&pooled, &mut t);
        t.iter_mut().for_each(|x| *x = silu(*x));
        self.scale[1].run::<false>(&t, &mut q);
        for k in 0..3 {
            h.log_s[k] = (h.log_s[k] + 2.0 * (q[k] * 0.5).tanh() - 1.0).max(-20.0);
        }
        let s = Vec3::from(h.log_s.map(f32::exp));
        dir.iter_mut().for_each(|d| *d *= s);
        dir
    }
}
#[derive(Default)]
pub struct Work {
    feat: Vec<[f32; 9]>,
    h0: Vec<[f32; W]>,
    n1: Vec<[f32; W]>,
    gpu: Option<gpu::Bufs>,
}
impl History {
    // after a step: the slope it was made from, what was really moved, and the farthest a step may ever go
    pub fn done(&mut self, grad: &[Vec3], moved: impl Iterator<Item = Vec3>, most: f32) {
        self.g.copy_from_slice(grad);
        self.dx.iter_mut().zip(moved).for_each(|(a, b)| *a = b);
        for l in &mut self.log_s {
            *l = l.min(most.ln());
        }
    }
}

// The same step by hand. stiff: how hard each point is held (the diagonal of the curvature); slope(x, out) gives the slope anywhere.
// Returns the step for every point.
pub fn hand(x: &[Vec3], grad: &[Vec3], stiff: &[f32], h: &mut History, slope: &mut dyn FnMut(&[Vec3], &mut [Vec3])) -> Vec<Vec3> {
    let n = x.len();
    let mut z = Vec::with_capacity(n);
    let (mut gz, mut old) = (0.0f32, 0.0f32);
    for i in 0..n {
        let zi = grad[i] / stiff[i].max(1e-9);
        gz += grad[i].dot(zi);
        old += h.g[i].dot(zi);
        z.push(zi);
    }
    // conjugate gradients (Polak and Ribiere), starting afresh when the old direction no longer helps
    let beta = if h.gz > 0.0 { ((gz - old) / h.gz).clamp(0.0, 2.0) } else { 0.0 };
    let mut p = Vec::with_capacity(n);
    let (mut down, mut far2) = (0.0f32, 0.0f32);
    for i in 0..n {
        let pi = -z[i] + h.dir[i] * beta;
        down += grad[i].dot(pi);
        far2 = far2.max(pi.length_squared());
        p.push(pi);
    }
    if down >= 0.0 {
        far2 = 0.0;
        for (pi, zi) in p.iter_mut().zip(&z) {
            *pi = -*zi;
            far2 = far2.max(pi.length_squared());
        }
        down = -gz;
    }
    // how far: where the slope along the direction comes to nothing, from the slope here and a little way on
    let far = far2.sqrt().max(1e-12);
    let eps = (1e-4 / far).min(1.0);
    let mut probe = Vec::with_capacity(n);
    for i in 0..n {
        probe.push(x[i] + p[i] * eps);
    }
    let mut g2 = vec![Vec3::ZERO; n];
    slope(&probe, &mut g2);
    let down2: f32 = (0..n).map(|i| g2[i].dot(p[i])).sum();
    let curve = (down2 - down) / eps;
    let alpha = if curve > 1e-12 { (-down / curve).clamp(0.0, 1.5) } else { 0.3 };
    h.gz = gz;
    h.dir.copy_from_slice(&p);
    for v in &mut p {
        *v *= alpha;
    }
    p
}
