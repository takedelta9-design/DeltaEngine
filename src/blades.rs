// Which cells of the grass grids have to be looked at (the grids: sward.wgsl). The card used to go through all 716,800 of them in every picture;
// now it is told, grid by grid, the rectangle the view can touch, and for making new cells only the strips the camera has moved into.
use glam::{IVec2, Vec2, Vec3};

pub const MOST: usize = 16; // rectangles in one go (grasspatch.wgsl)
const N: i32 = super::GRASS_N as i32;
const LEVELS: usize = super::GRASS_L as usize;

pub static ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false); // look at every cell, to compare

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Patch {
    pub level: usize,
    pub min: IVec2, // in cells of its grid, counted from the middle of the world
    pub size: IVec2,
}
pub fn cell(level: usize) -> f32 {
    0.0625 * (1u32 << level) as f32
}
// as grass_range in sward.wgsl
fn range(level: usize) -> f32 {
    cell(level) * (N as f32 * 0.5 - 4.0) * 0.97
}
// the first cell of a grid (`base` in grass_cell_at)
pub fn base(level: usize, eye: Vec3) -> IVec2 {
    let inv = 1.0 / cell(level);
    IVec2::new((eye.x * inv).floor() as i32, (eye.z * inv).floor() as i32) - N / 2
}
// what a grid holds at `now` and did not hold at `was`
pub fn entered(level: usize, was: Option<IVec2>, now: IVec2, out: &mut Vec<Patch>) {
    let whole = Patch { level, min: now, size: IVec2::splat(N) };
    let Some(was) = was else { return out.push(whole) };
    let d = now - was;
    if d.x.abs() >= N || d.y.abs() >= N {
        return out.push(whole);
    }
    if d.x != 0 {
        let x = if d.x > 0 { was.x + N } else { now.x };
        out.push(Patch { level, min: IVec2::new(x, now.y), size: IVec2::new(d.x.abs(), N) });
    }
    if d.y != 0 {
        // without the corner the other strip has
        let y = if d.y > 0 { was.y + N } else { now.y };
        let x = if d.x < 0 { was.x } else { now.x };
        out.push(Patch { level, min: IVec2::new(x, y), size: IVec2::new(N - d.x.abs(), d.y.abs()) });
    }
}
// The view: where it is, and its middle, half its width and half its height at one metre's distance
pub struct View {
    pub eye: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub tall: f32, // the tallest grass there can be, m
}
impl View {
    fn corners(&self) -> [Vec3; 4] {
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| self.fwd + self.right * x + self.up * y)
    }
    // the box around what is seen of ground no lower than `low`, from the eye. None: some of the view goes over the horizon, or nearly
    fn foot(&self, low: f32) -> Option<(Vec2, Vec2)> {
        let (mut a, mut b) = (Vec2::ZERO, Vec2::ZERO);
        for c in self.corners() {
            if c.y > -0.08 {
                return None;
            }
            let at = Vec2::new(c.x, c.z) * ((self.eye.y - low).max(0.0) / -c.y);
            (a, b) = (a.min(at), b.max(at));
        }
        (a.abs().max_element().max(b.abs().max_element()) < 400.0).then_some((a, b))
    }
    // the lowest ground in the picture, or lower. `ground` counts from the middle of the world
    pub fn low(&self, ground: &dyn Fn(f64, f64) -> f32) -> Option<f32> {
        const K: i32 = 10;
        let mut low = ground(self.eye.x as f64, self.eye.z as f64) - 0.5;
        for _ in 0..8 {
            let (a, b) = self.foot(low)?;
            let step = (b - a) / K as f32;
            let mut least = f32::MAX;
            for i in 0..=K * K + 2 * K {
                let p = a + step * Vec2::new((i % (K + 1)) as f32, (i / (K + 1)) as f32);
                least = least.min(ground((self.eye.x + p.x) as f64, (self.eye.z + p.y) as f64));
            }
            // between two of these places it can still go down a little
            let want = least - 0.3 - step.max_element() * 0.25;
            if want >= low {
                return Some(low);
            }
            low = want - 0.5;
        }
        None
    }
    // the cells of one grid that can be in the picture; never too few
    pub fn patch(&self, level: usize, low: Option<f32>) -> Option<Patch> {
        if ALL.load(std::sync::atomic::Ordering::Relaxed) {
            return Some(Patch { level, min: base(level, self.eye), size: IVec2::splat(N) });
        }
        let c = cell(level);
        // how far a cell's grass reaches beyond its middle (`rad` in grasscull.wgsl), and a little more
        let more = c * 1.5 + 0.3 + self.tall * 0.93;
        let far = range(level) * 0.95 + more;
        let (mut a, mut b) = match low.and_then(|l| self.foot(l - c * 1.5 - 0.3)) {
            Some(f) => f,
            None => self.corners().iter().fold((Vec2::ZERO, Vec2::ZERO), |(a, b), c| { let at = Vec2::new(c.x, c.z) * far; (a.min(at), b.max(at)) }),
        };
        a = (a - more).max(Vec2::splat(-far));
        b = (b + more).min(Vec2::splat(far));
        let first = base(level, self.eye);
        let eye = Vec2::new(self.eye.x, self.eye.z);
        let lo = (((eye + a) / c).floor().as_ivec2() - 1).max(first);
        let hi = (((eye + b) / c).ceil().as_ivec2() + 1).min(first + N);
        let size = hi - lo;
        (size.x > 0 && size.y > 0).then_some(Patch { level, min: lo, size })
    }
}
// for the card (Patches in grasspatch.wgsl), and how many groups of 256 that makes
pub fn pack(list: &[Patch]) -> ([[i32; 4]; 1 + 2 * MOST], u32) {
    assert!(list.len() <= MOST);
    let mut o = [[0; 4]; 1 + 2 * MOST];
    let mut n = 0;
    for (k, p) in list.iter().enumerate() {
        o[1 + k] = [p.min.x, p.min.y, p.size.x, p.size.y];
        n += p.size.x * p.size.y;
        o[1 + MOST + k] = [n, p.level as i32, 0, 0];
    }
    o[0] = [list.len() as i32, n, 0, 0];
    (o, (n as u32).div_ceil(256))
}
pub fn all_levels(grids: u32) -> std::ops::Range<usize> {
    LEVELS - grids as usize..LEVELS
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view(eye: Vec3, yaw: f32, pitch: f32, fov: f32) -> View {
        let fwd = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
        let right = fwd.cross(Vec3::Y).normalize();
        let (ty, up) = ((fov * 0.5).to_radians().tan(), right.cross(fwd));
        View { eye, fwd, right: right * ty * 16.0 / 9.0, up: up * ty, tall: 2.1 }
    }
    // every cell that enters is in exactly one strip, and nothing else is
    #[test]
    fn grass_strips() {
        for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 3), (0, -2), (5, 7), (-5, 7), (5, -7), (-5, -7), (319, -319), (320, 0), (4000, 9)] {
            let (was, now) = (IVec2::new(-160, 40), IVec2::new(-160 + dx, 40 + dz));
            let mut l = vec![];
            entered(2, Some(was), now, &mut l);
            let mut n = vec![0u8; (N * N) as usize];
            for p in &l {
                for z in p.min.y..p.min.y + p.size.y {
                    for x in p.min.x..p.min.x + p.size.x {
                        n[((z - now.y) * N + x - now.x) as usize] += 1;
                    }
                }
            }
            for (i, n) in n.iter().enumerate() {
                let c = now + IVec2::new(i as i32 % N, i as i32 / N);
                let old = c.cmpge(was).all() && c.cmplt(was + N).all();
                assert!(*n == !old as u8, "moved {dx} {dz}: cell {c} is made {n} times");
            }
        }
    }
    // no cell with a blade in the picture lies outside the rectangle: tried for all cells, over hills. (The card's own test is a little wider at the
    // corners of the picture, where a ball can touch two sides without being seen)
    #[test]
    fn grass_view() {
        let hills = |x: f64, z: f64| (30.0 + 6.0 * (x * 0.05).sin() + 5.0 * (z * 0.07).cos() + 1.5 * (x * 0.31 + z * 0.23).sin()) as f32;
        let mut told = 0.0;
        // the first three as the camera from above has them
        for (yaw, pitch, up, fov) in [(0.785f32, -0.95f32, 17.0f32, 30.0f32), (0.785, -0.8, 9.0, 30.0), (0.785, -1.0, 40.0, 30.0), (2.4, -0.95, 8.0, 60.0), (4.0, -1.2, 40.0, 60.0), (5.0, -0.1, 1.7, 60.0), (0.9, 0.2, 1.7, 60.0), (3.0, -0.5, 12.0, 60.0), (0.0, -1.5, 20.0, 60.0)] {
            let (x, z) = (81234.5f32, -40321.25f32);
            let v = view(Vec3::new(x, hills(x as f64, z as f64) + up, z), yaw, pitch, fov);
            let low = v.low(&hills);
            // the four sides of the picture
            let k = v.corners();
            let sides: Vec<Vec3> = (0..4).map(|i| { let n = k[i].cross(k[(i + 1) % 4]).normalize(); if n.dot(v.fwd) > 0.0 { n } else { -n } }).collect();
            let (mut seen, mut asked) = (0, 0);
            for level in 0..LEVELS {
                let (c, first, p) = (cell(level), base(level, v.eye), v.patch(level, low));
                asked += p.map_or(0, |p| p.size.x * p.size.y);
                for i in 0..N * N {
                    let q = first + IVec2::new(i % N, i / N);
                    let at = (q.as_vec2() + 0.5) * c;
                    let h = hills(at.x as f64, at.y as f64);
                    let tall = v.tall;
                    let rel = Vec3::new(at.x, h, at.y) - v.eye;
                    if rel.length() > range(level) * 0.95 + c + tall {
                        continue;
                    }
                    // foot, middle and tip of blades all over the cell, bent to every side
                    let blade = (0..27).map(|j| rel + Vec3::new((j % 3 - 1) as f32 * (c * 0.5 + tall * 0.4 * (j / 9) as f32), tall * 0.925 * (j / 9) as f32, (j / 3 % 3 - 1) as f32 * (c * 0.5 + tall * 0.4 * (j / 9) as f32)));
                    if !blade.into_iter().any(|q| q.dot(v.fwd) > 0.0 && sides.iter().all(|n| n.dot(q) >= 0.0)) {
                        continue;
                    }
                    seen += 1;
                    let ok = p.is_some_and(|p| q.cmpge(p.min).all() && q.cmplt(p.min + p.size).all());
                    assert!(ok, "yaw {yaw} pitch {pitch}, {up} m up: grid {level} cell {q} at {rel} would be missing; {p:?}, low {low:?}");
                }
            }
            told = asked as f32 / (N * N * LEVELS as i32) as f32;
            println!("RESULT pitch {pitch:5.2}, {up:4.1} m up: {seen} cells can be seen, {asked} are asked about, {:.1} % of all; low {low:?}", told * 100.0);
            assert!(low.is_some() || pitch > -0.9);
        }
        assert!(told < 0.5);
    }
    // what asking the land costs, in a real world
    #[test]
    fn grass_low_cost() {
        // the world is not in the repository: without it there is nothing to ask
        if !std::path::Path::new(&crate::landmap::dir()).join("height.bin").exists() {
            println!("SKIPPED grass_low_cost: needs a made world");
            return;
        }
        let g = |x: f64, z: f64| crate::world::land_abs(x, z).0;
        let (mut ms, mut most, mut none) = (0.0, 0.0f64, 0);
        for i in 0..400 {
            let (x, z) = (i as f64 * 37.0 - 7000.0, i as f64 * 11.0);
            let v = view(Vec3::new(x as f32, g(x, z) + 17.0, z as f32), 0.785, -0.95, 30.0);
            let t = std::time::Instant::now();
            none += v.low(&g).is_none() as u32;
            let d = t.elapsed().as_secs_f64() * 1000.0;
            if i > 0 {
                (ms, most) = (ms + d, most.max(d));
            }
        }
        println!("RESULT the lowest ground in the picture: {:.3} ms, at most {most:.3}; not found {none} times of 400", ms / 399.0);
    }
    // the shader's way from a number to a cell: all cells of all rectangles, each once
    #[test]
    fn grass_pack() {
        let l = [Patch { level: 6, min: IVec2::new(-3, 7), size: IVec2::new(5, 2) }, Patch { level: 1, min: IVec2::new(9, -9), size: IVec2::new(1, 3) }];
        let (o, groups) = pack(&l);
        assert_eq!((o[0], groups), ([2, 13, 0, 0], 1));
        assert_eq!((o[1], o[2], o[1 + MOST], o[2 + MOST]), ([-3, 7, 5, 2], [9, -9, 1, 3], [10, 6, 0, 0], [13, 1, 0, 0]));
    }
}
