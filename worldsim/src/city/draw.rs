// The plan of the city from above, as a picture (PNG): streets by class, buildings by kind, the higher the longer their shadow, parks, water, the
// railway. `worldsim plan <folder>` draws the whole of it and the middle from city.bin.
use super::net::{off, plus, sub, unit, P};
use super::{Build, City, Class, Ground};
use crate::people::Land;
use rayon::prelude::*;
use std::io::Write;
use std::path::Path;

type Rgb = [f32; 3];
pub struct Picture { pub w: usize, pub h: usize, px: Vec<Rgb>, from: P, per: f32 } // `per`: pixels for a metre
impl Picture {
    // so many metres wide and high about a place
    pub fn new(mid: P, metres: f32, w: usize) -> Picture {
        Picture { w, h: w, px: vec![[222.0, 226.0, 204.0]; w * w], from: plus(mid, (-0.5, -0.5), metres), per: w as f32 / metres }
    }
    pub fn fill(&mut self, l: &[P], c: Rgb, k: f32) {
        let q: Vec<P> = l.iter().map(|p| ((p.0 - self.from.0) * self.per, (p.1 - self.from.1) * self.per)).collect();
        let (lo, hi) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        let (first, last) = (lo.floor().max(0.0) as usize, hi.ceil().min(self.h as f32).max(0.0) as usize);
        let mut has = vec![0.0f32; self.w];
        const SUB: usize = 4;
        for y in first..last {
            has.iter_mut().for_each(|h| *h = 0.0);
            let (mut a, mut b) = (self.w, 0);
            for s in 0..SUB {
                let v = y as f32 + (s as f32 + 0.5) / SUB as f32;
                let mut x: Vec<f32> = (0..q.len()).filter_map(|i| { let (p, r) = (q[i], q[(i + 1) % q.len()]); ((p.1 > v) != (r.1 > v)).then(|| p.0 + (r.0 - p.0) * (v - p.1) / (r.1 - p.1)) }).collect();
                x.sort_by(f32::total_cmp);
                for w in x.chunks_exact(2) {
                    let (l, r) = (w[0].max(0.0), w[1].min(self.w as f32));
                    if r <= l {
                        continue;
                    }
                    let (i, j) = (l as usize, (r.ceil() as usize).min(self.w));
                    (a, b) = (a.min(i), b.max(j));
                    for (x, h) in has[i..j].iter_mut().enumerate() {
                        let x = (i + x) as f32;
                        *h += ((r.min(x + 1.0) - l.max(x)).max(0.0)) / SUB as f32;
                    }
                }
            }
            for x in a..b {
                let v = has[x].min(1.0) * k;
                let p = &mut self.px[y * self.w + x];
                (0..3).for_each(|i| p[i] += (c[i] - p[i]) * v);
            }
        }
    }
    pub fn line(&mut self, l: &[P], half: f32, c: Rgb) {
        let half = half.max(0.35 / self.per);
        for w in l.windows(2).filter(|w| off(w[0], w[1]) > 1e-3) {
            let u = unit(sub(w[1], w[0]));
            let v = (-u.1, u.0);
            self.fill(&[plus(w[0], v, half), plus(w[1], v, half), plus(w[1], v, -half), plus(w[0], v, -half)], c, 1.0);
        }
        if half * self.per > 0.8 {
            for p in l {
                self.fill(&(0..14).map(|i| { let a = i as f32 / 14.0 * std::f32::consts::TAU; plus(*p, (a.cos(), a.sin()), half) }).collect::<Vec<P>>(), c, 1.0);
            }
        }
    }
    pub fn png(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity((self.w * 3 + 1) * self.h);
        for r in self.px.chunks(self.w) {
            raw.push(0);
            r.iter().for_each(|p| raw.extend(p.map(|v| v.clamp(0.0, 255.0) as u8)));
        }
        let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::new(6));
        let body = z.write_all(&raw).and_then(|_| z.finish()).unwrap_or_default();
        let mut o = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
        let mut part = |name: &[u8], d: &[u8]| {
            let mut c = flate2::Crc::new();
            c.update(name);
            c.update(d);
            o.extend((d.len() as u32).to_be_bytes());
            o.extend(name);
            o.extend(d);
            o.extend(c.sum().to_be_bytes());
        };
        let mut head = vec![];
        head.extend((self.w as u32).to_be_bytes());
        head.extend((self.h as u32).to_be_bytes());
        head.extend([8, 2, 0, 0, 0]);
        part(b"IHDR", &head);
        part(b"IDAT", &body);
        part(b"IEND", &[]);
        o
    }
}
// homes in warm colours, work in cool ones, what belongs to everybody in between
fn colour(b: Build) -> Rgb {
    match b {
        Build::Tower => [86.0, 74.0, 132.0],
        Build::Office => [128.0, 116.0, 176.0],
        Build::Flats => [205.0, 128.0, 92.0],
        Build::Mixed => [190.0, 84.0, 74.0],
        Build::Terrace => [222.0, 164.0, 112.0],
        Build::Villa => [232.0, 196.0, 134.0],
        Build::Shop | Build::Market | Build::Mall => [214.0, 86.0, 140.0],
        Build::Hotel => [176.0, 78.0, 160.0],
        Build::School => [92.0, 156.0, 196.0],
        Build::Hospital => [70.0, 178.0, 178.0],
        Build::Civic | Build::Station => [62.0, 104.0, 168.0],
        Build::Works => [128.0, 132.0, 138.0],
        Build::Storage => [156.0, 154.0, 146.0],
        Build::CarPark => [176.0, 180.0, 190.0],
        Build::Worship => [44.0, 62.0, 104.0],
        Build::Leisure => [84.0, 172.0, 128.0],
    }
}
pub fn draw(c: &City, land: Option<&Land>, mid: P, metres: f32, w: usize) -> Picture {
    let mut o = Picture::new(mid, metres, w);
    let (per, from) = (o.per, o.from);
    if let Some(l) = land {
        // the land as it is: woods darker, hills in the light from the north-west, water
        o.px.par_iter_mut().enumerate().for_each(|(i, p)| {
            let q = plus(from, ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5), 1.0 / per);
            let s = l.spot_at(q);
            if s.wet() {
                *p = [150.0, 186.0, 212.0];
                return;
            }
            let (green, light) = l.looks_at(q);
            *p = [222.0 - 52.0 * green, 226.0 - 30.0 * green, 204.0 - 66.0 * green].map(|v| v * (1.0 + light));
        });
    }
    let seen = |p: P| (p.0 - mid.0).abs() < metres * 0.5 + 200.0 && (p.1 - mid.1).abs() < metres * 0.5 + 200.0;
    for a in &c.areas {
        let k = match a.ground { Ground::Park => [168.0, 206.0, 146.0], Ground::Square => [236.0, 226.0, 200.0], Ground::Water => [150.0, 186.0, 212.0], Ground::Rail => [176.0, 170.0, 166.0], Ground::Sport => [186.0, 218.0, 168.0], Ground::Empty => [214.0, 218.0, 188.0] };
        o.fill(&a.edge, k, 1.0);
        if a.ground == Ground::Rail {
            let n = a.edge.len() / 2;
            let l: Vec<P> = (0..n).map(|i| { let (p, q) = (a.edge[i], a.edge[a.edge.len() - 1 - i]); plus(p, sub(q, p), 0.5) }).collect();
            o.line(&l, 1.1, [96.0, 90.0, 92.0]);
        }
    }
    // the ground of the houses, then the streets, the large ones last
    for l in c.lots.iter().filter(|l| seen(l.at)) {
        let (s, k) = l.way.sin_cos();
        let g: Vec<P> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(u, v)| (l.at.0 + k * u * l.yard.0 - s * v * l.yard.1, l.at.1 + s * u * l.yard.0 + k * v * l.yard.1)).collect();
        let col = match l.build { Build::Villa | Build::Terrace | Build::Flats | Build::School | Build::Hospital => [206.0, 218.0, 184.0], _ => [220.0, 214.0, 204.0] };
        o.fill(&g, col, 1.0);
    }
    let mut streets: Vec<_> = c.streets.iter().filter(|s| s.line.iter().any(|p| seen(*p))).collect();
    streets.sort_by_key(|s| match s.class { Class::Footway => 0, Class::Lane => 1, Class::Street => 2, Class::Avenue => 3, Class::Motorway => 4 });
    for s in &streets {
        o.line(&s.line, s.half + s.pave, if s.class == Class::Motorway { [186.0, 120.0, 70.0] } else { [206.0, 200.0, 192.0] });
    }
    for s in &streets {
        let k = match s.class { Class::Motorway => [246.0, 188.0, 112.0], Class::Avenue => [255.0, 240.0, 184.0], Class::Footway => [240.0, 226.0, 202.0], _ => [255.0, 255.0, 252.0] };
        o.line(&s.line, s.half, k);
    }
    for l in c.lots.iter().filter(|l| seen(l.at)) {
        let q = l.corners();
        let high = l.storeys as f32 * l.high;
        let t = (high * 0.42, high * 0.42);
        // the shadow falls to the south-east
        let mut all: Vec<P> = q.iter().copied().chain(q.iter().map(|p| plus(*p, t, 1.0))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        o.fill(&hull_of(&all), [70.0, 72.0, 90.0], 0.30);
    }
    for l in c.lots.iter().filter(|l| seen(l.at)) {
        let q = l.corners();
        let k = colour(l.build);
        o.fill(&q, k.map(|v| v * 0.62), 1.0);
        let e = (0.5 / per).max(0.4);
        let (s, u) = l.way.sin_cos();
        let (x, y) = ((l.half.0 - e).max(0.1), (l.half.1 - e).max(0.1));
        let inner: Vec<P> = [(-x, -y), (x, -y), (x, y), (-x, y)].iter().map(|(a, b)| (l.at.0 + u * a - s * b, l.at.1 + s * a + u * b)).collect();
        o.fill(&inner, k, 1.0);
    }
    o
}
// the line round places that are in order from west to east
fn hull_of(l: &[P]) -> Vec<P> {
    let half = |it: &mut dyn Iterator<Item = &P>| { let mut o: Vec<P> = vec![]; for p in it { while o.len() > 1 && { let (a, b) = (o[o.len() - 2], o[o.len() - 1]); (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0) <= 0.0 } { o.pop(); } o.push(*p); } o.pop(); o };
    let mut o = half(&mut l.iter());
    o.extend(half(&mut l.iter().rev()));
    o
}
pub fn write(c: &City, land: Option<&Land>, dir: &Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    // the middle of what stands, and how far it reaches
    let n = c.lots.len().max(1) as f32;
    let m = c.lots.iter().fold((0.0, 0.0), |s, l| (s.0 + l.at.0 / n, s.1 + l.at.1 / n));
    let mut far: Vec<f32> = c.lots.iter().map(|l| off(l.at, m)).collect();
    far.sort_by(f32::total_cmp);
    let wide = far.get((far.len() as f32 * 0.995) as usize).copied().unwrap_or(500.0) * 2.0 + 500.0;
    let old = c.lots.iter().filter(|l| l.year < 1850).map(|l| l.at).collect::<Vec<P>>();
    let k = old.len().max(1) as f32;
    let heart = if old.is_empty() { m } else { old.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0 / k, s.1 + p.1 / k)) };
    let mut o = vec![];
    for (name, mid, metres, w) in [("plan.png", m, wide, 2000), ("plan_middle.png", heart, 1300.0, 1800)] {
        std::fs::write(dir.join(name), draw(c, land, mid, metres, w).png())?;
        o.push(dir.join(name));
    }
    Ok(o)
}
// the command: the city of a world, or a rough one on its land
pub fn plan(dir: &Path, library: &Path, to: &Path, rough: Option<i32>) -> Result<String, String> {
    let land = Land::read(dir, library).map_err(|e| format!("{e:?}"));
    let (c, land) = match rough {
        Some(ad) => {
            let land = land?;
            let at = *crate::people::regions(&land).first().ok_or("nobody can live there")?;
            let year = (ad - crate::people::FIRST + 1).clamp(1, crate::people::YEARS + 100);
            let t = std::time::Instant::now();
            let town = super::grown::Town::rough(&land, at, land.seed, year);
            let made = t.elapsed().as_secs_f32();
            let ends = town.gates();
            let c = town.show(year * 365, &ends);
            println!("grown in {made:.1} s, {} houses ever, shown in {:.1} s", town.houses.len(), t.elapsed().as_secs_f32() - made);
            std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
            c.write(to).map_err(|e| e.to_string())?;
            (c, Some(land))
        }
        None => (City::read(dir).map_err(|e| format!("no city.bin there that can be read: {e}"))?, land.ok()),
    };
    let l = write(&c, land.as_ref(), to).map_err(|e| e.to_string())?;
    Ok(format!("{}\n{}", says(&c), l.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")))
}
// a fault, and what it is about
fn explained(c: &City, f: &str) -> String {
    let n: Vec<usize> = f.split(' ').filter_map(|w| w.parse().ok()).collect();
    let lot = |k: usize| c.lots.get(k).map_or(String::new(), |l| format!("{:?} of {} at {:.0} {:.0}", l.build, l.year, l.at.0, l.at.1));
    match n[..] {
        [a, s] if f.contains("on street") => format!("{f} ({}; {:?})", lot(a), c.streets.get(s).map(|s| s.class)),
        [a, b] if f.starts_with("buildings") => format!("{f} ({}; {})", lot(a), lot(b)),
        _ => f.to_string(),
    }
}
// what there is, in a few lines
pub fn says(c: &City) -> String {
    let mut kinds: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for l in &c.lots {
        let k = kinds.entry(format!("{:?}", l.build)).or_default();
        *k = (k.0 + 1, k.1.max(l.storeys as usize));
    }
    let mut ways: std::collections::BTreeMap<String, f32> = Default::default();
    c.streets.iter().for_each(|s| *ways.entry(format!("{:?}", s.class)).or_default() += s.line.windows(2).map(|w| off(w[0], w[1])).sum::<f32>() / 1000.0);
    let faults = c.faults();
    format!(
        "{} in {}: {} buildings, {} homes and rooms for work ({} lived in, {} at work, {} empty), {} streets between {} crossings, {} districts, {} greens and other grounds\n{}\n{}\n{}\n{}",
        c.called(c.name), c.year, c.lots.len(), c.units.len(), c.units.iter().filter(|u| u.home != super::NONE).count(), c.units.iter().filter(|u| u.firm != super::NONE).count(), c.units.iter().filter(|u| u.home == super::NONE && u.firm == super::NONE).count(),
        c.streets.len(), c.nodes.len(), c.districts.len(), c.areas.len(),
        kinds.iter().map(|k| format!("{} {} (up to {})", k.0, k.1.0, k.1.1)).collect::<Vec<_>>().join(", "),
        ways.iter().map(|k| format!("{} {:.1} km", k.0, k.1)).collect::<Vec<_>>().join(", "),
        c.districts.iter().map(|d| format!("{} ({:?})", c.called(d.name), d.zone)).collect::<Vec<_>>().join(", "),
        if faults.is_empty() { "nothing wrong with it".to_string() } else { format!("{} FAULTS: {}", faults.len(), faults.iter().take(12).map(|f| explained(c, f)).collect::<Vec<_>>().join("; ")) },
    )
}
