// Branches a bird can sit on. Once for each tree model: places on its wood that are level, as thin as a foot can hold, with nothing above
// them and free air to both sides, across the branch, for coming and going.
use super::*;
use glam::Quat;

#[derive(Clone, Copy, Debug)]
pub struct Perch {
    pub at: Vec3,   // the top of the branch, in the measure of the model
    pub over: Vec3, // level, across the branch: the bird looks this way or the other
    pub thick: f32, // half the thickness of the branch
    pub room: f32,  // how far the nearest leaf or twig is from its way
}
// the tree somebody sits in
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub foot: Vec3, // of the tree
    pub rest: Vec3, // from there to the top of the branch, without wind
    pub face: f32,  // the yaw of the bird when it lands
    pub mid: f32,   // height of the middle of the crown over the foot (the wind asks for it)
}
struct Near<'a> {
    cell: f32,
    of: std::collections::HashMap<[i32; 3], Vec<u32>>,
    p: &'a [Vec3],
}
impl<'a> Near<'a> {
    fn new(p: &'a [Vec3], cell: f32) -> Self {
        let mut of: std::collections::HashMap<[i32; 3], Vec<u32>> = Default::default();
        for (i, v) in p.iter().enumerate() {
            of.entry((*v / cell).floor().as_ivec3().to_array()).or_default().push(i as u32);
        }
        Near { cell, of, p }
    }
    fn each(&self, at: Vec3, r: f32, mut f: impl FnMut(usize)) {
        let (a, b) = (((at - r) / self.cell).floor().as_ivec3(), ((at + r) / self.cell).floor().as_ivec3());
        for x in a.x..=b.x {
            for y in a.y..=b.y {
                for z in a.z..=b.z {
                    if let Some(l) = self.of.get(&[x, y, z]) {
                        l.iter().filter(|i| self.p[**i as usize].distance(at) < r).for_each(|i| f(*i as usize));
                    }
                }
            }
        }
    }
    // the distance to the nearest point, up to r
    fn free(&self, at: Vec3, r: f32) -> f32 {
        let mut d = r;
        self.each(at, r, |i| d = d.min(self.p[i].distance(at)));
        d
    }
}
// raw: a v*_mesh.bin (points of 48 bytes: place, normal, tangent, uv, colour with 0 in its last byte for wood)
pub fn find(raw: &[u8]) -> Vec<Perch> {
    let n = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize;
    let f = |o: usize| f32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
    let v3 = |o: usize| Vec3::new(f(o), f(o + 4), f(o + 8));
    let (mut wood, mut nor, mut all) = (vec![], vec![], vec![]);
    for i in 0..n {
        let o = 8 + i * 48;
        let p = v3(o);
        if raw[o + 47] == 0 {
            wood.push(p);
            nor.push(v3(o + 12).normalize_or_zero());
            if i % 2 == 0 { all.push(p); }
        } else {
            all.push(p);
        }
    }
    let (w, a) = (Near::new(&wood, 0.25), Near::new(&all, 0.8));
    let mut out: Vec<Perch> = vec![];
    for i in 0..wood.len() {
        let (p, up) = (wood[i], nor[i]);
        if up.y < 0.80 || p.y < 1.2 { continue; }
        // the other side of the branch, and where it runs
        let (mut thick, mut along) = (f32::MAX, (0.0f32, Vec3::ZERO));
        w.each(p, 0.6, |j| {
            let d = wood[j] - p;
            let c = nor[j].dot(up);
            let (down, side) = (-d.dot(up), (d + up * -d.dot(up)).length());
            if c < -0.6 && down > 0.004 && side < 0.12 + down { thick = thick.min(down * 0.5); }
            if c > 0.85 && d.length() > along.0 { along = (d.length(), d); }
        });
        if !(0.006..0.11).contains(&thick) || along.0 < 0.08 { continue; }
        let dir = along.1 / along.0;
        if dir.y.abs() > 0.42 { continue; }
        let over = Vec3::new(dir.z, 0.0, -dir.x).normalize_or_zero();
        // above the back, and along the way in and out on both sides
        let mut room = a.free(p + Vec3::Y * 0.62, 0.6);
        for s in [-1.0f32, 1.0] {
            for k in 0..7 {
                if room < 0.12 { break; }
                let d = 0.55 * 1.45f32.powi(k);
                room = room.min(a.free(p + over * (s * d) + Vec3::Y * (0.45 + 0.10 * d), 0.9));
            }
        }
        if room >= 0.12 { out.push(Perch { at: p, over, thick, room }); }
    }
    // the freest ones, not next to each other
    out.sort_by(|a, b| b.room.total_cmp(&a.room));
    let mut keep: Vec<Perch> = vec![];
    for p in out {
        if keep.len() < 40 && keep.iter().all(|k| k.at.distance(p.at) > 0.5) { keep.push(p); }
    }
    keep
}
// a branch for a bird of this span near a place: not too low, as free as possible, and no other tree in the way
pub fn seat(r: &Renderer, at: glam::Vec2, within: f32, (span, grip): (f32, f32), tops: &canopy::Tops, seed: u32) -> Option<Seat> {
    r.near_trunks(at, within);
    let mut best: Option<(f32, Seat)> = None;
    for t in r.raw_near.borrow().iter() {
        let foot = world::to_local(glam::DVec3::new(f32::from_bits(t[0]) as f64, f32::from_bits(t[1]) as f64, f32::from_bits(t[2]) as f64));
        let sc = 0.40 + ((t[3] >> 4) & 127) as f32 / 127.0 * 1.15;
        let turn = Quat::from_rotation_y(((t[3] >> 11) & 4095) as f32 * (std::f32::consts::TAU / 4096.0));
        for (i, p) in r.perches[(t[3] & 15) as usize].iter().enumerate() {
            let (rest, room, thick) = (turn * p.at * sc, p.room * sc, p.thick * sc);
            if rest.y < 1.8 || room < 0.10 + 0.16 * span || thick > 0.02 + 0.05 * span { continue; }
            for s in [-1.0f32, 1.0] {
                let face = turn * p.over * s;
                let top = foot + rest;
                // what stands before and behind it farther off
                let mut bad = 0.0;
                for k in 1..9 {
                    for e in [-1.0f32, 1.0] {
                        let d = k as f32 * 6.0 * e;
                        let q = top + face * d;
                        let own = foot.distance(Vec3::new(q.x, foot.y, q.z)) < 7.0;
                        let high = top.y + d.abs() * if e < 0.0 { 0.2 } else { 0.1 };
                        if !own { bad += (tops.top(q.x, q.z).max(birds::floor(q.x, q.z).0 + 1.0) - high).clamp(0.0, 6.0) * if e < 0.0 { 1.0 } else { 0.5 }; }
                    }
                }
                let dice = (hash(seed ^ (i as u32 * 7919) ^ t[0]) & 255) as f32 / 255.0;
                let worth = 2.5 * room.min(0.5 * span + 0.2) / (0.5 * span + 0.2) + 0.06 * rest.y.min(12.0) - 0.5 * bad + 0.6 * dice - 0.7 * (thick / grip).ln().abs();
                if bad < 14.0 && best.map_or(true, |b| worth > b.0) {
                    best = Some((worth, Seat { foot, rest, face: face.x.atan2(face.z), mid: r.variants_c[(t[3] & 15) as usize][1] * sc }));
                }
            }
        }
    }
    best.map(|b| b.1)
}
fn hash(x: u32) -> u32 {
    let x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
    let x = (x ^ (x >> 16)).wrapping_mul(0x45d9f3b);
    x ^ (x >> 16)
}
