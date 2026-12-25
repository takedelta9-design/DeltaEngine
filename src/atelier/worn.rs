//! Clothes that are finished. What was drawn on the board and put on once is kept with how it hung: for every point of the cloth the skin under
//! it and the bones that carry it. Nobody has to be dressed again after that, and it fits whoever wears it:
//! - the player: the solver goes on from there (pieces.rs)
//! - people near by: the card bends it with their bones and dresses it, nothing is worked out (`gpu::Light`)
//! - people far off: few triangles in one colour each (`Far`), which npc_lod.rs draws like the rest of the body
use super::{dress, gpu, normals, pattern, pieces, Cloth};
use crate::creator::Scene;
use glam::Vec3;
use pieces::Home;
use std::sync::{Arc, OnceLock, RwLock};

pub const PLAYER: &str = "characters/outfit.worn";
pub const TOWN: bool = false; // whether the townspeople wear designs too: not yet, they keep what is painted on them
const CLOSET: &str = "characters/closet";
const MARK: &[u8] = b"WORN2\n";
const FAR_TRIS: usize = 3000;
pub const OFF: f32 = 0.006; // how far off the body it is from afar: the skin has other triangles than the cloth, and would come through

pub struct Worn {
    pub cloth: Cloth,
    pub mesh: dress::Mesh,
    pub home: Vec<Home>,
    skin: Vec<Vec3>, // where the skin under each point was on whoever it was made on, and how far above it the point was
    clear: Vec<f32>,
    joins: Vec<Vec<u32>>,
    pub under: Vec<bool>,
    pub stuff: usize,
    pub far: Far,
    shared: OnceLock<gpu::Shared>,
}
// from far away: which points of the cloth, their triangles, and of each its colour and what it shines like
pub struct Far {
    pub points: Vec<u32>,
    pub idx: Vec<u32>,
    pub colour: Vec<[f32; 3]>,
    pub made: Vec<usize>,
}

pub fn closet_file(name: &str) -> String {
    format!("{CLOSET}/{name}.worn")
}

// a finished garment as a file
pub fn write(p: &pattern::Pattern, home: &[Home], under: &[bool], skin: &[Vec3], ways: &[Vec3]) -> Vec<u8> {
    let text = p.text();
    let mut o = MARK.to_vec();
    o.extend((text.len() as u32).to_le_bytes());
    o.extend(text.as_bytes());
    o.extend((home.len() as u32).to_le_bytes());
    for (i, h) in home.iter().enumerate() {
        o.extend((h.v as u32).to_le_bytes());
        o.extend(h.on.map(|x| x.0));
        for x in h.off.to_array().into_iter().chain(h.on.map(|x| x.1)).chain([h.far, h.firm, h.near]).chain(skin[h.v].to_array()).chain([h.off.dot(ways[h.v])]) {
            o.extend(x.to_le_bytes());
        }
        o.push(under.get(i).copied().unwrap_or(false) as u8);
    }
    o
}
const EACH: usize = 4 + 4 + 14 * 4 + 1;
fn read(b: &[u8], points: usize, bones: usize) -> Option<(pattern::Pattern, Vec<Home>, Vec<bool>, Vec<Vec3>, Vec<f32>)> {
    let b = b.strip_prefix(MARK)?;
    let word = |b: &[u8]| Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?) as usize);
    let long = word(b)?;
    let text = std::str::from_utf8(b.get(4..4 + long)?).ok()?;
    let b = &b[4 + long..];
    let n = word(b)?;
    let b = b.get(4..)?;
    if b.len() != n.checked_mul(EACH)? {
        return None;
    }
    let (mut home, mut under, mut skin, mut clear) = (vec![], vec![], vec![], vec![]);
    for c in b.chunks_exact(EACH) {
        let f = |k: usize| f32::from_le_bytes(c[8 + k * 4..12 + k * 4].try_into().unwrap());
        let v = word(c)?;
        if v >= points || c[4..8].iter().any(|b| *b as usize >= bones) || (0..14).any(|k| !f(k).is_finite()) {
            return None;
        }
        home.push(Home { v, off: Vec3::new(f(0), f(1), f(2)), on: std::array::from_fn(|k| (c[4 + k], f(3 + k))), far: f(7), firm: f(8), near: f(9) });
        under.push(c[EACH - 1] != 0);
        skin.push(Vec3::new(f(10), f(11), f(12)));
        clear.push(f(13));
    }
    Some((pattern::Pattern::read(text)?, home, under, skin, clear))
}

impl Worn {
    pub fn load(file: &str, s: &Scene) -> Option<Arc<Worn>> {
        let b = std::fs::read(file).ok()?;
        let w = Worn::made(&b, s);
        if w.is_none() {
            println!("{file}: made with another version, put it on once more in the creator");
        }
        w.map(Arc::new)
    }
    pub fn made(b: &[u8], s: &Scene) -> Option<Worn> {
        let (p, home, under, skin, clear) = read(b, s.d.nb, s.d.bones.len())?;
        let (cloth, _, mesh, _) = pieces::lay(s, &p, pieces::Hold::Hang)?;
        if cloth.pos.len() != home.len() {
            return None;
        }
        let mut joins = vec![vec![]; cloth.pos.len()];
        for t in &cloth.tris {
            (0..3).for_each(|k| joins[t[k] as usize].extend([t[(k + 1) % 3], t[(k + 2) % 3]]));
        }
        let at: Vec<Vec3> = home.iter().zip(&skin).map(|(h, p)| *p + h.off).collect();
        let far = Far::new(&cloth, &mesh, &under, &at);
        Some(Worn { cloth, mesh, home, skin, clear, joins, under, stuff: p.stuff, far, shared: OnceLock::new() })
    }
    // On the body as it is modelled. Somebody else has other shoulders and another waist than whoever it was made on: how much their skin is
    // elsewhere is evened out over the cloth, so that its folds stay as they were, and then nothing is nearer to the skin than it was
    pub fn at_rest(&self, s: &Scene) -> Vec<Vec3> {
        let skin = &s.rest.p[..s.d.nb];
        let was: Vec<Vec3> = self.home.iter().zip(&self.skin).map(|(h, p)| *p + h.off).collect();
        let mut by: Vec<Vec3> = self.home.iter().zip(&self.skin).map(|(h, p)| skin[h.v] - *p).collect();
        if by.iter().all(|d| d.length_squared() < 1e-8) {
            return was;
        }
        let even = |by: &mut Vec<Vec3>, times: usize| for _ in 0..times {
            *by = by.iter().zip(&self.joins).map(|(d, l)| if l.is_empty() { *d } else { *d * 0.5 + l.iter().map(|j| by[*j as usize]).sum::<Vec3>() * (0.5 / l.len() as f32) }).collect();
        };
        even(&mut by, 24);
        let ways = normals(skin, &pieces::sides(s));
        const CELL: f32 = 0.04;
        let cell = |p: Vec3| (p / CELL).floor().as_ivec3().to_array();
        let mut near = std::collections::HashMap::<[i32; 3], Vec<u32>>::new();
        skin.iter().enumerate().for_each(|(i, p)| near.entry(cell(*p)).or_default().push(i as u32));
        for round in 0..4 {
            for i in 0..by.len() {
                let q = was[i] + by[i];
                let c = cell(q);
                let mut best = (f32::MAX, 0);
                for k in 0..27 {
                    let Some(l) = near.get(&[c[0] + k % 3 - 1, c[1] + k / 3 % 3 - 1, c[2] + k / 9 - 1]) else { continue };
                    for v in l {
                        // (the arm beside the chest does not count: its skin faces the other way)
                        let v = *v as usize;
                        let far = skin[v].distance_squared(q);
                        if far < best.0 && ways[v].dot(ways[self.home[i].v]) > 0.2 {
                            best = (far, v);
                        }
                    }
                }
                if best.0 < CELL * CELL {
                    let n = ways[best.1];
                    let short = self.clear[i].clamp(0.003, 0.025) - (q - skin[best.1]).dot(n);
                    by[i] += n * short.max(0.0);
                }
            }
            if round < 3 {
                even(&mut by, 2);
            }
        }
        was.iter().zip(by).map(|(p, d)| *p + d).collect()
    }
    // as npc_lod.rs shows it: its few points on somebody's bones
    pub fn from_afar(&self, s: &Scene) -> (Vec<crate::creator::inhand::Vertex>, Vec<u32>) {
        let at = self.at_rest(s);
        let n = faces(self, &at);
        let v = self.far.points.iter().enumerate().map(|(k, i)| {
            let (i, c) = (*i as usize, self.far.colour[k]);
            let (mut p, mut o) = (Vec3::ZERO, Vec3::ZERO);
            for (b, w) in self.home[i].on {
                let b = b as usize;
                p += w * (s.pose.t[b] + s.pose.r[b] * (at[i] + n[i] * OFF - s.rest.j[b]));
                o += w * (s.pose.r[b] * n[i]);
            }
            [p.x, p.y, p.z, o.x, o.y, o.z, c[0], c[1], c[2], self.far.made[k] as f32]
        }).collect();
        (v, self.far.idx.clone())
    }
    pub fn shared(&self, dv: &wgpu::Device) -> &gpu::Shared {
        self.shared.get_or_init(|| gpu::Shared::new(dv, &self.cloth, &self.mesh, &self.under))
    }
}

impl Far {
    fn new(c: &Cloth, mesh: &dress::Mesh, under: &[bool], at: &[Vec3]) -> Far {
        // the colour every point has, with its share of the print's other colour in it: from there nobody can tell a stripe
        let mut look = vec![([0.5f32; 3], 0usize); at.len()];
        let mut seen = vec![false; at.len()];
        for (s, p) in mesh.spots.iter().zip(&mesh.paint) {
            let w = [1.0 - s.w1 - s.w2, s.w1, s.w2];
            let v = s.v[(0..3).max_by(|a, b| w[*a].total_cmp(&w[*b])).unwrap()] as usize;
            if !std::mem::replace(&mut seen[v], true) {
                let up = p.how[2] as f32 / 255.0;
                let k = [0.0, 0.5, 0.5, 0.5, 0.31, 0.18, 0.5, 0.2, 0.4, up][(p.second[3] as usize).min(9)];
                let second = [0, 1, 2].map(|i| (p.second[i] as f32 / 255.0).powf(2.2));
                look[v] = (std::array::from_fn(|i| s.colour[i] + (second[i] - s.colour[i]) * k), s.made as usize);
            }
        }
        let tris: Vec<u32> = c.tris.iter().filter(|t| !t.iter().all(|v| under.get(*v as usize).copied().unwrap_or(false))).flatten().copied().collect();
        let thin = crate::npc_lod::thin(at, &tris, FAR_TRIS);
        let mut name = std::collections::HashMap::new();
        let mut points = vec![];
        let idx = thin.iter().map(|i| *name.entry(*i).or_insert_with(|| { points.push(*i); points.len() as u32 - 1 })).collect();
        Far { colour: points.iter().map(|i| look[*i as usize].0).collect(), made: points.iter().map(|i| look[*i as usize].1).collect(), points, idx }
    }
}
// which way every point of it faces on somebody
pub fn faces(w: &Worn, at: &[Vec3]) -> Vec<Vec3> {
    normals(at, &w.cloth.tris)
}

// what there is for the townspeople
static ALL: RwLock<Vec<Arc<Worn>>> = RwLock::new(vec![]);
pub fn fill(s: &Scene) {
    if !TOWN {
        return;
    }
    let mut l: Vec<String> = std::fs::read_dir(CLOSET).into_iter().flatten().flatten().filter_map(|e| e.path().to_str().map(|p| p.to_string())).filter(|p| p.ends_with(".worn")).collect();
    l.sort();
    let l: Vec<_> = l.iter().filter_map(|f| Worn::load(f, s)).collect();
    if !l.is_empty() {
        println!("{} designs for the townspeople", l.len());
    }
    *ALL.write().unwrap() = l;
}
// the same one always wears the same
pub fn pick(seed: u32) -> Option<Arc<Worn>> {
    let l = ALL.read().unwrap();
    let k = (seed.wrapping_mul(2654435761) >> 8) as usize;
    (!l.is_empty()).then(|| l[k % l.len()].clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_finished_garment_is_read_back_and_nothing_broken_is() {
        let p = pattern::Pattern::read("pattern 1\nfabric wool\npiece\n  0.0 0.0\n  0.2 0.0\n  0.2 0.2\n  0.0 0.2\n").unwrap();
        let home = vec![Home { v: 7, off: Vec3::new(0.1, -0.2, 0.3), on: [(1, 0.5), (2, 0.25), (3, 0.25), (0, 0.0)], far: 0.01, firm: 0.9, near: 0.4 }; 3];
        let b = write(&p, &home, &[true, false], &[Vec3::ONE; 8], &[Vec3::Z; 8]);
        let (q, h, u, skin, clear) = read(&b, 100, 10).unwrap();
        assert_eq!((skin, clear), (vec![Vec3::ONE; 3], vec![0.3; 3]));
        assert_eq!((q, u), (p, vec![true, false, false]));
        assert!(h.iter().all(|h| h.v == 7 && h.off == home[0].off && h.on == home[0].on && (h.far, h.firm, h.near) == (0.01, 0.9, 0.4)));
        // a point or a bone nobody has, a file cut short
        assert!(read(&b, 7, 10).is_none() && read(&b, 100, 3).is_none());
        assert!((0..b.len()).all(|n| read(&b[..n], 100, 10).is_none()));
    }
}
