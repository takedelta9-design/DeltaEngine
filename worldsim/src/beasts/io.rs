// What the animals need to know of the land and the people, and animals.bin: written, and read back by the game.
use super::kinds::*;
use super::{at, wrap, Patch, N, NONE};
use crate::people::book::Book;
use crate::people::trades;
use crate::End;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub const MAGIC: u32 = 0x414E_494D; // "ANIM"
pub const VERSION: u32 = 2; // raise it whenever what is written changes: older files are then not read any more
const FINE: usize = 4096; // points of 64 m
const WIDE: usize = 512; // cells of 512 m

pub struct WorldData {
    pub seed: u32,
    pub patches: Vec<Patch>, // see `at` for the order
    pub places: Vec<Place>,
    pub ago: i32, // so many years were over before the first people came
}
// a spot of a place: the patch, and from and until which day somebody was there
pub type Spot = (u16, u16, i32, i32);
pub struct Place {
    pub x: u16,
    pub y: u16,
    pub from: i32,
    pub mother: Option<usize>, // whose people founded it; None: they came by ship
    pub folk: Vec<u16>,        // how many lived there, year by year
    pub farms: Vec<Spot>,
    pub homes: Vec<Spot>, // one for each patch that has houses
}

pub fn load_world(dir: &Path) -> Result<WorldData, End> {
    let get = |f: &str| std::fs::read(dir.join(f)).map_err(|e| End::Broke(format!("{f}: {e}")));
    // while a world is being made its world.json is still called world.part
    let w: serde_json::Value = serde_json::from_slice(&get("world.part").or_else(|_| get("world.json"))?).map_err(|e| End::Broke(e.to_string()))?;
    let num = |k: &str| w[k].as_f64().unwrap_or(0.0) as f32;
    let (seed, low, span, long) = (num("seed") as u32, num("low"), num("span"), num("long"));
    let seed = w["seed"].as_u64().map_or(seed, |s| s as u32);
    let (h, r, c, t) = (get("height.bin")?, get("river.bin")?, get("climate.bin")?, get("trees.bin")?);
    if h.len() != FINE * FINE * 4 || r.len() != FINE * FINE * 4 || c.len() != WIDE * WIDE * 4 || t.len() != WIDE * WIDE * 16 || long <= 0.0 {
        return Err(End::Broke("the world's files do not have the size they should have".into()));
    }
    // every patch is 4 x 4 of the fine points
    let (mut land, mut high, mut river) = (vec![false; N * N], vec![0.0f32; N * N], vec![false; N * N]);
    for y in 0..N {
        for x in 0..N {
            let (mut dry, mut sum) = (0, 0.0);
            for j in 0..4 {
                for i in 0..4 {
                    let q = ((y * 4 + j) * FINE + x * 4 + i) * 4;
                    let z = u16::from_le_bytes([h[q], h[q + 1]]) as f32 / 65535.0 * span + low;
                    if z > 0.0 {
                        dry += 1;
                        sum += z;
                    }
                    river[y * N + x] |= u32::from_le_bytes([r[q], r[q + 1], r[q + 2], r[q + 3]]) >> 12 & 15 != 0;
                }
            }
            land[y * N + x] = dry > 8;
            // (of the dry points only: the sea has no height in it)
            high[y * N + x] = sum / dry.max(1) as f32;
        }
    }
    let empty = Patch { first: NONE, biome: 0, grass: 0.0, most: 1.0, soil: 0.0, wet: 0.0, carrion: 0.0, dung: 0.0, temp: 0.0, swing: 0.0, rain: 0.0, wood: 0.0, folk: 0.0, yards: 0.0, small: [0.0; NS], seeds: [0.0; 12] };
    let mut patches = vec![empty; N * N];
    for y in 0..N {
        for x in 0..N {
            let i = y * N + x;
            if !land[i] {
                continue;
            }
            let cell = y / 2 * WIDE + x / 2;
            let cover = (t[cell * 16..cell * 16 + 16].iter().map(|b| (b & 15) as u32 + (b >> 4) as u32).sum::<u32>() as f32 / 15.0).min(1.0);
            let temp = c[cell * 4] as f32 / 255.0 * 80.0 - 40.0 - 0.0065 * high[i];
            let rain = (c[cell * 4 + 2] as f32 / 255.0).powi(2) * 5000.0;
            let sea = (-1..2).any(|j| (-1..2).any(|i| !land[wrap(y as i32 + j) * N + wrap(x as i32 + i)]));
            let mut biome = BIOME_ANY;
            let mut is = |yes: bool, b: u32| if yes { biome |= b };
            is(sea, BIOME_COAST);
            is(high[i] > 1000.0, BIOME_MOUNTAIN);
            is(temp < -1.5 && cover < 0.35, BIOME_TUNDRA);
            is(temp < 6.0 && cover > 0.3, BIOME_COLDWOOD);
            is(temp < 19.0 && cover > 0.35, BIOME_WOOD);
            is(temp > -1.0 && temp < 20.0 && cover < 0.5 && rain > 300.0, BIOME_OPEN);
            // dry grassland has its trees too: acacias and baobabs, far apart
            is(temp > 14.0 && rain > 110.0 && rain < 950.0, BIOME_DRY);
            is(temp > 7.0 && rain < 250.0, BIOME_DESERT);
            is(temp > 19.0 && rain >= 900.0 && cover > 0.4, BIOME_HOTWOOD);
            is(river[i], BIOME_RIVER);
            let most = (65536.0 * 0.3 * (1.0 - 0.7 * cover) * (rain / 600.0).clamp(0.08, 1.0)).max(200.0);
            patches[at(x, y)] = Patch { biome, grass: most * 0.6, most, soil: 0.5, wet: (rain / 1200.0).clamp(0.15, 0.9), temp, swing: c[cell * 4 + 1] as f32 / 255.0 * 40.0, rain, wood: cover, seeds: [1.0; 12], ..empty };
        }
    }
    // the people, if there are any
    const YEAR: i32 = crate::beasts::YEAR;
    let (mut places, mut ago) = (vec![], 0);
    if let Some(b) = Book::read(dir) {
        // the animals always live through as many years. People who have not been there for so long come into the later ones
        ago = crate::people::YEARS - b.years;
        let patch = |p: (f32, f32)| ((p.0.rem_euclid(long) / long * N as f32) as usize % N, (p.1.rem_euclid(long) / long * N as f32) as usize % N);
        // a house on the shore can stand in a patch that is mostly sea: then the nearest one with land
        let dry = |p: (f32, f32)| {
            let (x, y) = patch(p);
            (0i32..12).flat_map(|r| (-r..=r).flat_map(move |j| (-r..=r).filter(move |i| i.abs().max(j.abs()) == r).map(move |i| (i, j)))).map(|(i, j)| (wrap(x as i32 + i), wrap(y as i32 + j))).find(|p| land[p.1 * N + p.0]).map(|p| (p.0 as u16, p.1 as u16))
        };
        let spots = |l: &mut Vec<Spot>, at: (f32, f32), from: i32, to: i32| {
            let (Some((x, y)), from, to) = (dry(at), from + ago * YEAR, to.saturating_add(ago * YEAR)) else { return };
            match l.iter_mut().find(|s| s.0 == x && s.1 == y) {
                Some(s) => (s.2, s.3) = (s.2.min(from), s.3.max(to)),
                None => l.push((x, y, from, to)),
            }
        };
        for (i, p) in b.places.iter().enumerate() {
            let (x, y) = dry(p.at).unwrap_or((0, 0));
            let mut homes = vec![];
            for h in b.houses(i as u32) {
                let s = b.house(*h);
                spots(&mut homes, s.at, s.from, s.to);
            }
            let folk = (1..=crate::people::YEARS).map(|y| if y > ago { b.pop(y - ago, i as u32) as u16 } else { 0 }).collect();
            places.push(Place { x, y, from: p.from + ago * YEAR, mother: (p.mother != NONE).then_some(p.mother as usize), folk, farms: vec![], homes });
        }
        for f in (0..b.firms as u32).filter(|f| [trades::FARM, trades::HERDS].contains(&b.trade(*f))) {
            let s = b.shop(f);
            spots(&mut places[s.place as usize].farms, s.at, s.from, s.to);
        }
    }
    Ok(WorldData { seed, patches, places, ago })
}

// ---- animals.bin: what is alive after the last year, and what of the counted kinds lives in every patch
pub struct Found {
    pub seed: u32,
    pub years: i32,
    pub beasts: Vec<Live>,
    pub small: Vec<[u16; NS]>, // of patch x, y (256 m each, 1024 x 1024 of them) at y * 1024 + x; nothing in the sea
    pub died_out: [i32; NB],   // -1: lives; 0: there never was one; else the year in which the last one died
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Live {
    pub id: u64,
    pub mother: u64, // 0: from before the first year
    pub father: u64,
    pub herd: u64, // the same number: they go about together. Farm animals: whose they are, see `place`
    pub born: i32, // day, 0 is the first of year 1
    pub young: i32, // the day her young come, 0: none
    pub kind: u8,
    pub male: bool,
    pub health: u8, // 0..100
    pub food: u8,   // what it has on its ribs, 0 starving .. 255 full
    pub x: u16,     // the patch it is in
    pub y: u16,
    pub hx: u16, // the middle of where it lives
    pub hy: u16,
    pub traits: [u8; 6], // size, strength, shyness, speed, colour, yield (milk, wool, fur): 128 is usual
}
const FARM_HERD: u64 = 0xFA << 56; // herds of farm animals: this, and the place they belong to
pub fn herd_of(place: u32) -> u64 {
    FARM_HERD | place as u64
}
impl Live {
    // the place in people.bin a farm animal belongs to
    pub fn place(&self) -> Option<u32> {
        (self.herd >> 56 == 0xFA && super::kinds::KINDS[self.kind as usize].farm).then_some(self.herd as u32)
    }
}
pub const LIVE_BYTES: usize = 64;
const HEAD: usize = 12; // numbers in front

// Little endian. HEAD x u32: magic, version, seed, years, kinds one by one, kinds counted, patches a side, animals, how many counts, 0, the hash twice 32 bits.
// Then died_out (i32 each); for every patch from the upper left, row by row, a u32: bit k: kind k of the counted ones is there; then those
// counts (u16) in the same order (filled up to a multiple of four bytes); then the animals (64 bytes each); then the magic again.
pub fn save(dir: &Path, f: &Found, hash: u64) -> Result<(), End> {
    let part = dir.join("animals.bin.part");
    let mut w = BufWriter::with_capacity(4 << 20, File::create(&part)?);
    let counts: usize = f.small.iter().map(|p| p.iter().filter(|v| **v > 0).count()).sum();
    for v in [MAGIC, VERSION, f.seed, f.years as u32, NB as u32, NS as u32, N as u32, f.beasts.len() as u32, counts as u32, 0, hash as u32, (hash >> 32) as u32] {
        w.write_all(&v.to_le_bytes())?;
    }
    for y in f.died_out {
        w.write_all(&y.to_le_bytes())?;
    }
    for p in &f.small {
        let m = (0..NS).filter(|k| p[*k] > 0).fold(0u32, |m, k| m | 1 << k);
        w.write_all(&m.to_le_bytes())?;
    }
    for p in &f.small {
        for v in p.iter().filter(|v| **v > 0) {
            w.write_all(&v.to_le_bytes())?;
        }
    }
    if counts % 2 == 1 {
        w.write_all(&[0; 2])?;
    }
    for b in &f.beasts {
        let mut o = [0u8; LIVE_BYTES];
        for (k, v) in [b.id, b.mother, b.father, b.herd].into_iter().enumerate() {
            o[k * 8..k * 8 + 8].copy_from_slice(&v.to_le_bytes());
        }
        o[32..36].copy_from_slice(&b.born.to_le_bytes());
        o[36..40].copy_from_slice(&b.young.to_le_bytes());
        o[40..44].copy_from_slice(&[b.kind, b.male as u8, b.health, b.food]);
        for (k, v) in [b.x, b.y, b.hx, b.hy].into_iter().enumerate() {
            o[44 + k * 2..46 + k * 2].copy_from_slice(&v.to_le_bytes());
        }
        o[52..58].copy_from_slice(&b.traits);
        w.write_all(&o)?;
    }
    w.write_all(&MAGIC.to_le_bytes())?;
    w.flush()?;
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    std::fs::rename(&part, dir.join("animals.bin"))?;
    Ok(())
}
// None: there is none, or it is from another version, cut short, damaged, or of another world
pub fn read(dir: &Path) -> Option<Found> {
    let words = std::fs::read(dir.join("world.json")).or_else(|_| std::fs::read(dir.join("world.part"))).ok()?;
    let world: serde_json::Value = serde_json::from_slice(&words).ok()?;
    let f = parse(&std::fs::read(dir.join("animals.bin")).ok()?)?;
    (world["seed"].as_u64()? == f.seed as u64).then_some(f)
}
fn parse(b: &[u8]) -> Option<Found> {
    let u = |i: usize| b.get(i..i + 4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    let h: Vec<u32> = (0..HEAD).map(|i| u(i * 4)).collect::<Option<_>>()?;
    if h[0] != MAGIC || h[1] != VERSION || h[4] != NB as u32 || h[5] != NS as u32 || h[6] != N as u32 {
        return None;
    }
    let (many, counts) = (h[7] as usize, h[8] as usize);
    let masks = HEAD * 4 + NB * 4;
    let count0 = masks + N * N * 4;
    let live0 = count0 + counts.div_ceil(2) * 4;
    let end = live0 + many * LIVE_BYTES;
    if b.len() != end + 4 || u(end)? != MAGIC {
        return None;
    }
    let mut died_out = [0; NB];
    for (k, y) in died_out.iter_mut().enumerate() {
        *y = u(HEAD * 4 + k * 4)? as i32;
    }
    let mut small = vec![[0u16; NS]; N * N];
    let mut next = count0;
    for (q, p) in small.iter_mut().enumerate() {
        let mut m = u(masks + q * 4)?;
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            if k >= NS || next + 2 > live0 {
                return None;
            }
            p[k] = u16::from_le_bytes([b[next], b[next + 1]]);
            next += 2;
        }
    }
    if next != count0 + counts * 2 {
        return None;
    }
    let mut beasts = Vec::with_capacity(many);
    for c in b[live0..end].chunks_exact(LIVE_BYTES) {
        let l = |i: usize| u64::from_le_bytes(c[i..i + 8].try_into().unwrap());
        let d = |i: usize| i32::from_le_bytes(c[i..i + 4].try_into().unwrap());
        let s = |i: usize| u16::from_le_bytes([c[i], c[i + 1]]);
        let v = Live { id: l(0), mother: l(8), father: l(16), herd: l(24), born: d(32), young: d(36), kind: c[40], male: c[41] != 0, health: c[42], food: c[43], x: s(44), y: s(46), hx: s(48), hy: s(50), traits: c[52..58].try_into().unwrap() };
        if v.kind as usize >= NB || v.x as usize >= N || v.y as usize >= N || v.hx as usize >= N || v.hy as usize >= N {
            return None;
        }
        beasts.push(v);
    }
    Some(Found { seed: h[2], years: h[3] as i32, beasts, small, died_out })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_written_is_read_back() {
        let dir = std::env::temp_dir().join("treeworld_animals_test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("world.json"), "{\"seed\":7}").unwrap();
        let mut small = vec![[0u16; NS]; N * N];
        (small[5][0], small[5][NS - 1], small[N * N - 1][3]) = (9, 65535, 1);
        let b = Live { id: u64::MAX, mother: 2, father: 3, herd: herd_of(4), born: -5, young: 6, kind: NB as u8 - 1, male: true, health: 100, food: 200, x: 1023, y: 0, hx: 1, hy: 2, traits: [1, 2, 3, 4, 5, 6] };
        let mut died_out = [-1; NB];
        died_out[3] = 120;
        save(&dir, &Found { seed: 7, years: 300, beasts: vec![b; 3], small: small.clone(), died_out }, 1).unwrap();
        let f = read(&dir).unwrap();
        assert!(f.small == small && f.beasts == vec![b; 3] && f.died_out == died_out && f.years == 300 && b.place() == Some(4));
        let whole = std::fs::read(dir.join("animals.bin")).unwrap();
        std::fs::write(dir.join("animals.bin"), &whole[..whole.len() - 64]).unwrap();
        assert!(read(&dir).is_none()); // cut short
        std::fs::write(dir.join("animals.bin"), &whole).unwrap();
        std::fs::write(dir.join("world.json"), "{\"seed\":8}").unwrap();
        assert!(read(&dir).is_none()); // of another world
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
