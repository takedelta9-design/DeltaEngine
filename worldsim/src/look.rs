// What somebody who watches gets to see of the world while it is made: the whole of it from above, lit from the upper left. Some of the
// pictures are kept in making.bin, for the loading screen of the game
use crate::climate::left;
use crate::grid::*;
use rayon::prelude::*;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub type Rgb = [f32; 3];
pub const M: usize = 1024; // the picture, from side to side
pub struct Moment {
    pub px: Vec<[u8; 4]>, // as the screen wants it
    pub when: String,
    pub what: String,
}
pub trait Watch: Sync {
    fn show(&self, _: &Moment) {}
    fn part(&self, _: f32) {} // of the whole work
    fn say(&self, _when: String, _what: String) {} // new words to the last picture
    fn stop(&self) -> bool {
        false
    }
    fn looks(&self) -> bool {
        false // somebody does: then every year of the people is drawn, not only those that are kept
    }
    fn wait(&self) {} // until what was shown has been seen
}
// the same for a part of the work: from a, b of the whole
pub struct Part<'a>(pub &'a dyn Watch, pub f32, pub f32);
impl Watch for Part<'_> {
    fn show(&self, m: &Moment) {
        self.0.show(m)
    }
    fn part(&self, p: f32) {
        self.0.part(self.1 + p * self.2)
    }
    fn say(&self, when: String, what: String) {
        self.0.say(when, what)
    }
    fn stop(&self) -> bool {
        self.0.stop()
    }
    fn looks(&self) -> bool {
        self.0.looks()
    }
    fn wait(&self) {
        self.0.wait()
    }
}
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
// All of one moment; high and ground have M x M cells, the rest any number. edge: where plates meet, 1 they collide, 2 they tear, 3 they slide
pub struct Scene<'a> {
    pub high: &'a Field,
    pub level: f32,
    pub ground: &'a [Rgb],
    pub ice: Option<&'a Field>,
    pub lava: Option<&'a Field>,
    pub edge: Option<&'a [u8]>,
}
pub fn draw(s: &Scene) -> Vec<[u8; 4]> {
    draw_near(s, 1.0)
}
// a part of the world, so many times larger
pub fn draw_near(s: &Scene, zoom: f32) -> Vec<[u8; 4]> {
    let m = s.high.n;
    let ice = s.ice.map(|i| i.to(m));
    let top = match &ice {
        Some(i) => Field { n: m, v: s.high.v.iter().zip(&i.v).map(|(a, b)| a + b).collect() },
        None => s.high.clone(),
    };
    let wide = top.blur(6.0);
    let lava = s.lava.map(|l| l.to(m));
    let line = |kind: u8| s.edge.map(|e| { let n = (e.len() as f32).sqrt() as usize; Field { n, v: e.iter().map(|x| (*x == kind) as u32 as f32).collect() }.blur(0.6).to(m) });
    let (meet, tear) = (line(1), line(2));
    let sun = [-0.52f32, -0.56, 0.645];
    let curve: Vec<u8> = (0..4096).map(|i| { let v = (i as f32 / 4095.0).powi(2) * 4.0; let v = (v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14); (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8 }).collect();
    (0..m * m).into_par_iter().map(|i| {
        let (x, y) = ((i % m) as i32, (i / m) as i32);
        let z = top.v[i] - s.level;
        let (sx, sy) = top.slope(x, y);
        let (sx, sy) = (sx * zoom, sy * zoom);
        let mut c: Rgb;
        if z <= 0.0 {
            let k = (-z / 420.0).clamp(0.0, 1.0);
            c = mix([0.150, 0.420, 0.440], [0.030, 0.150, 0.270], (k * 3.0).min(1.0).sqrt());
            c = mix(c, [0.010, 0.040, 0.105], ((k - 0.12) / 0.75).clamp(0.0, 1.0).sqrt());
            // the bottom shows through a little
            let r = 1.0 - (sx * sun[0] + sy * sun[1]) * 5.0;
            c = c.map(|v| v * r.clamp(0.70, 1.4));
            c = mix(c, [0.55, 0.70, 0.70], (1.0 + z / 9.0).clamp(0.0, 1.0) * 0.35);
        } else {
            let k = 5.0;
            let l = (1.0 + (sx * sx + sy * sy) * k * k).sqrt();
            let nl = ((-sx * k * sun[0] - sy * k * sun[1] + sun[2]) / l).max(0.0);
            let hollow = (1.0 + (top.v[i] - wide.v[i]) / 900.0).clamp(0.55, 1.15);
            c = s.ground[i];
            if let Some(ic) = &ice {
                c = mix(c, [0.80, 0.87, 0.93], step(4.0, 30.0, ic.v[i]));
            }
            c = [c[0] * (1.60 * nl + 0.34 * hollow), c[1] * (1.50 * nl + 0.40 * hollow), c[2] * (1.32 * nl + 0.52 * hollow)];
            if let Some(g) = &lava {
                let k = step(0.75, 2.2, g.v[i]) * step(150.0, 900.0, z) * step(60.0, 260.0, top.v[i] - wide.v[i]);
                c = [c[0] + 1.5 * k, c[1] + 0.35 * k, c[2] + 0.05 * k];
            }
        }
        if let (Some(a), Some(b)) = (&meet, &tear) {
            c = mix(c, [0.95, 0.20, 0.05], a.v[i] * 0.45);
            c = mix(c, [1.00, 0.62, 0.14], b.v[i] * 0.45);
        }
        let b = c.map(|v| curve[((v.clamp(0.0, 4.0) * 0.25).sqrt() * 4095.0) as usize]);
        [b[0], b[1], b[2], 255]
    }).collect()
}
// million years
pub fn ago(m: f32) -> String {
    if m >= 20.0 { format!("{:.0} million years ago", (m / 10.0).round() * 10.0) } else if m >= 1.5 { format!("{m:.0} million years ago") } else { "1 million years ago".into() }
}

// ---- The kept pictures: one after the other, each with its words in front. Four by four pixels are 8 bytes, the way graphics cards read them (BC1)
pub const WORDS: usize = 160;
const SIZE: usize = WORDS + M * M / 2;
pub fn pack(px: &[[u8; 4]]) -> Vec<u8> {
    let m = (px.len() as f64).sqrt() as usize;
    let mut o = vec![0u8; m * m / 2];
    o.par_chunks_mut(8).enumerate().for_each(|(b, o)| {
        let (bx, by) = (b % (m / 4) * 4, b / (m / 4) * 4);
        let p: [[f32; 3]; 16] = std::array::from_fn(|i| { let q = px[(by + i / 4) * m + bx + i % 4]; [q[0] as f32, q[1] as f32, q[2] as f32] });
        let mid: Rgb = std::array::from_fn(|k| p.iter().map(|q| q[k]).sum::<f32>() / 16.0);
        // the line through the colours along which they differ the most
        let mut way = [0.30f32, 0.60, 0.11];
        for _ in 0..4 {
            let mut w = [1e-3f32; 3];
            for q in &p {
                let d: Rgb = std::array::from_fn(|k| q[k] - mid[k]);
                let a = d[0] * way[0] + d[1] * way[1] + d[2] * way[2];
                (0..3).for_each(|k| w[k] += d[k] * a);
            }
            let l = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
            way = w.map(|v| v / l);
        }
        let at: [f32; 16] = std::array::from_fn(|i| (0..3).map(|k| (p[i][k] - mid[k]) * way[k]).sum());
        let (lo, hi) = at.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
        let code = |t: f32| -> u16 { let c: Rgb = std::array::from_fn(|k| (mid[k] + way[k] * t).clamp(0.0, 255.0) / 255.0); ((c[0] * 31.0).round() as u16) << 11 | ((c[1] * 63.0).round() as u16) << 5 | (c[2] * 31.0).round() as u16 };
        let (mut a, mut b, mut flip) = (code(hi), code(lo), false);
        if a < b {
            (a, b, flip) = (b, a, true);
        }
        let mut bits = 0u32;
        if a != b {
            for i in 0..16 {
                let t = ((at[i] - lo) / (hi - lo).max(1e-3) * 3.0).round() as u32; // 0 at lo
                let t = if flip { 3 - t.min(3) } else { t.min(3) };
                bits |= [1u32, 3, 2, 0][t as usize] << (i * 2);
            }
        }
        o[..2].copy_from_slice(&a.to_le_bytes());
        o[2..4].copy_from_slice(&b.to_le_bytes());
        o[4..].copy_from_slice(&bits.to_le_bytes());
    });
    o
}
// writes them; each part of the work has a file of its own, so that a world that was stopped goes on with the pictures it has
pub struct Tape {
    file: std::fs::File,
}
impl Tape {
    fn part(dir: &Path, part: usize) -> PathBuf {
        dir.join(format!("making_{part}.part"))
    }
    pub fn new(dir: &Path, part: usize) -> std::io::Result<Tape> {
        Tape::at(&Tape::part(dir, part))
    }
    pub fn at(file: &Path) -> std::io::Result<Tape> {
        Ok(Tape { file: std::fs::File::create(file)? })
    }
    pub fn add(&mut self, m: &Moment) -> std::io::Result<()> {
        let mut w = format!("{}\n{}", m.when, m.what).into_bytes();
        w.resize(WORDS, 0);
        self.file.write_all(&w)?;
        self.file.write_all(&pack(&m.px))
    }
    pub fn join(dir: &Path, parts: usize) -> std::io::Result<()> {
        if (0..parts).all(|p| !Tape::part(dir, p).exists()) {
            return Ok(()); // joined already
        }
        let new = dir.join("making.new");
        let mut o = std::fs::File::create(&new)?;
        for p in 0..parts {
            if let Ok(mut f) = std::fs::File::open(Tape::part(dir, p)) {
                std::io::copy(&mut f, &mut o)?;
            }
        }
        drop(o);
        std::fs::rename(new, dir.join("making.bin"))?;
        (0..parts).for_each(|p| { let _ = std::fs::remove_file(Tape::part(dir, p)); });
        Ok(())
    }
}
// how the land was made, then how people came to it
pub struct Kept {
    files: Vec<(std::fs::File, usize)>,
    pub many: usize,
}
pub struct Picture {
    pub bc1: Vec<u8>,
    pub when: String,
    pub what: String,
}
impl Kept {
    pub fn open(dir: &Path) -> Option<Kept> {
        let files: Vec<_> = ["making.bin", "making_people.bin"].iter().filter_map(|f| { let f = std::fs::File::open(dir.join(f)).ok()?; let n = f.metadata().ok()?.len() as usize / SIZE; Some((f, n)) }).collect();
        let many = files.iter().map(|f| f.1).sum();
        (many > 1).then_some(Kept { files, many })
    }
    pub fn get(&mut self, i: usize) -> Option<Picture> {
        let mut b = vec![0u8; SIZE];
        let mut i = i.min(self.many - 1);
        let (file, _) = self.files.iter_mut().find(|f| { let here = i < f.1; if !here { i -= f.1; } here })?;
        file.seek(SeekFrom::Start((i * SIZE) as u64)).ok()?;
        file.read_exact(&mut b).ok()?;
        let words = String::from_utf8_lossy(&b[..WORDS]).trim_end_matches('\0').to_string();
        let (when, what) = words.split_once('\n').unwrap_or((&words, ""));
        Some(Picture { when: when.into(), what: what.into(), bc1: b.split_off(WORDS) })
    }
}
// the colour of land from warmth and water; green: how much plants have taken hold
pub fn land(t: f32, p: f32, steep: f32, green: f32) -> Rgb {
    let wet = left(p, t) + p * 0.35;
    let dry = mix([0.52, 0.36, 0.19], [0.34, 0.31, 0.25], step(15.0, -5.0, t));
    let bare = mix([0.36, 0.26, 0.17], [0.30, 0.27, 0.235], step(60.0, 400.0, wet));
    let wood = mix(mix([0.022, 0.085, 0.016], [0.055, 0.130, 0.028], step(23.0, 12.0, t)), [0.030, 0.075, 0.034], step(8.0, 1.0, t));
    let grass = mix([0.30, 0.27, 0.085], [0.17, 0.21, 0.075], step(16.0, 4.0, t));
    let mut k = mix(dry, grass, step(60.0, 220.0, wet));
    k = mix(k, wood, step(190.0, 470.0, wet));
    k = mix(k, [0.21, 0.185, 0.145], step(1.5, -2.5, t) * 0.8);
    k = mix(mix(dry, bare, step(60.0, 300.0, wet)), k, green);
    k = mix(k, [0.215, 0.195, 0.180], step(0.22, 0.60, steep) * 0.85);
    mix(k, [0.82, 0.85, 0.89], step(-3.0, -8.0, t + steep * 5.0))
}
// open ground without trees
pub fn open(t: f32, p: f32, steep: f32) -> Rgb {
    let wet = left(p, t) + p * 0.35;
    let dry = mix([0.52, 0.36, 0.19], [0.34, 0.31, 0.25], step(15.0, -5.0, t));
    let grass = mix([0.27, 0.25, 0.080], [0.135, 0.185, 0.060], step(16.0, 4.0, t));
    let mut k = mix(dry, grass, step(60.0, 240.0, wet));
    k = mix(k, [0.20, 0.18, 0.125], step(2.0, -3.0, t) * 0.8);
    mix(k, [0.215, 0.195, 0.180], step(0.25, 0.65, steep) * 0.85)
}
