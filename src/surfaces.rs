// What a city is made of: asphalt, paving, concrete, brick, render, dressed stone, roofing, lawn and the floors and tiles inside, in two texture arrays
// that are worked out here when the program starts. No files. city.wgsl reads them (`stuff`), always against their own mean, so that the colour of a
// wall is the one it was given.
//   the first picture: tone (0.5 is the mean), height; the second: slope to the right, slope up, roughness, how much of the sky a hollow keeps
use super::*;

pub const ASPHALT: u32 = 0;
pub const SLABS: u32 = 1;
pub const SETTS: u32 = 2;
pub const CONCRETE: u32 = 3;
pub const BRICK: u32 = 4;
pub const RENDER: u32 = 5;
pub const ASHLAR: u32 = 6;
pub const METAL: u32 = 7;
pub const GRAVEL: u32 = 8;
pub const TILES: u32 = 9;
pub const SLATE: u32 = 10;
pub const LAWN: u32 = 11;
pub const LEAVES: u32 = 12;
pub const WOOD: u32 = 13;
pub const FELT: u32 = 14;
pub const CARPET: u32 = 15;
pub const PARQUET: u32 = 16;
pub const BATH: u32 = 17;
pub const TERRAZZO: u32 = 18;
pub const SHEET: u32 = 19;
pub const RUBBLE: u32 = 20;
pub const THATCH: u32 = 21;
pub const COBBLES: u32 = 22;
pub const EARTH: u32 = 23;
pub const LAYERS: u32 = 24;
const SIDE: u32 = 512;
// metres across, and from the lowest to the highest point of it
const SHAPE: [(f32, f32); LAYERS as usize] = [
    (2.0, 0.006), (2.4, 0.006), (1.6, 0.014), (3.0, 0.004), (2.0, 0.010), (2.0, 0.004), (2.4, 0.016), (1.0, 0.0008), (2.0, 0.03), (2.0, 0.05),
    (2.0, 0.014), (3.0, 0.05), (1.2, 0.10), (2.0, 0.012), (4.0, 0.008), (1.0, 0.004), (1.2, 0.0012), (1.2, 0.002), (1.2, 0.001), (1.2, 0.03),
    (2.6, 0.035), (2.0, 0.05), (2.0, 0.035), (4.0, 0.045),
];

pub struct Surfaces {
    col: wgpu::TextureView,
    nrm: wgpu::TextureView,
    sampler: wgpu::Sampler,
    table: wgpu::Buffer,
}
impl Surfaces {
    pub fn new(gpu: &Gpu) -> Surfaces {
        let side = if tex::half() { SIDE / 2 } else { SIDE };
        let layers: Vec<[Vec<Vec<u8>>; 2]> = std::thread::scope(|s| {
            let l: Vec<_> = (0..LAYERS).map(|k| s.spawn(move || layer(k, side))).collect();
            l.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let make = |which: usize, label| {
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: LAYERS },
                mip_level_count: side.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (z, l) in layers.iter().enumerate() {
                for (m, px) in l[which].iter().enumerate() {
                    let s = side >> m;
                    gpu.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                        px,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                        wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
                    );
                }
            }
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("city surfaces"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        // the mean of each, which the colour of a wall is measured against, and how wide it is
        let table: Vec<[f32; 4]> = layers.iter().zip(SHAPE).map(|(l, s)| { let p = l[0].last().unwrap(); [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, s.0] }).collect();
        let table = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("city surfaces"), contents: bytemuck::cast_slice(&table), usage: wgpu::BufferUsages::UNIFORM });
        Surfaces { col: make(0, "city surfaces"), nrm: make(1, "city surfaces relief"), sampler, table }
    }
    // as city.wgsl has them
    pub fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 4] {
        let e = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        [
            e(303, wgpu::BindingResource::TextureView(&self.col)),
            e(304, wgpu::BindingResource::TextureView(&self.nrm)),
            e(305, wgpu::BindingResource::Sampler(&self.sampler)),
            e(306, self.table.as_entire_binding()),
        ]
    }
    // what they take on the card
    pub fn bytes() -> u64 {
        (0..=SIDE.ilog2()).map(|m| (SIDE as u64 >> m).pow(2) * 4 * LAYERS as u64 * 2).sum()
    }
}

struct Texel { col: Vec3, h: f32, rough: f32 }
fn chance(a: i32, b: i32, seed: u32) -> f32 {
    (worldsim::grid::hash((a as u32).wrapping_mul(73856093) ^ (b as u32).wrapping_mul(19349663) ^ seed.wrapping_mul(0x9e37_79b9)) >> 8) as f32 / 16777216.0
}
// smooth noise over the square, `nx` by `ny` cells, that repeats with it
fn noise(x: f32, y: f32, nx: i32, ny: i32, seed: u32) -> f32 {
    let (x, y) = (x * nx as f32, y * ny as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - x.floor()), s(y - y.floor()));
    let at = |i: i32, j: i32| chance(i.rem_euclid(nx), j.rem_euclid(ny), seed);
    let a = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * fx;
    let b = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * fx;
    a + (b - a) * fy
}
// pebbles: the nearest of one point in each cell. -> how far it is (in cells), and its own number
fn pebble(x: f32, y: f32, n: i32, seed: u32) -> (f32, f32) {
    let (x, y) = (x * n as f32, y * n as f32);
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let mut best = (9.0f32, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let c = ((ix + i).rem_euclid(n), (iy + j).rem_euclid(n));
            let p = Vec2::new((ix + i) as f32 + chance(c.0, c.1, seed), (iy + j) as f32 + chance(c.0, c.1, seed + 1));
            let d = p.distance(Vec2::new(x, y));
            if d < best.0 {
                best = (d, chance(c.0, c.1, seed + 2));
            }
        }
    }
    best
}
// stones of any shape, `nx` by `ny` of them. -> how far the nearest is, how much farther the next one, and its own number
fn stones(x: f32, y: f32, nx: i32, ny: i32, seed: u32) -> (f32, f32, f32) {
    let q = Vec2::new(x * nx as f32, y * ny as f32);
    let c = q.floor();
    let (mut a, mut b, mut id) = (9.0f32, 9.0f32, 0.0);
    for j in -1..=1 {
        for i in -1..=1 {
            let (u, v) = ((c.x as i32 + i).rem_euclid(nx), (c.y as i32 + j).rem_euclid(ny));
            let d = (c + Vec2::new(i as f32, j as f32) + 0.18 + 0.64 * Vec2::new(chance(u, v, seed), chance(u, v, seed + 1))).distance(q);
            if d < a {
                (a, b, id) = (d, a, chance(u, v, seed + 2));
            } else {
                b = b.min(d);
            }
        }
    }
    (a, b - a, id)
}
use glam::Vec2;
// rows of pieces, every other one half a piece along. -> which piece, and where in it (0..1)
fn coursed(x: f32, y: f32, rows: i32, cols: i32) -> (i32, i32, f32, f32) {
    let r = (y * rows as f32).floor();
    let along = x * cols as f32 + 0.5 * (r as i32 % 2) as f32;
    ((along.floor() as i32).rem_euclid(cols), r as i32, along - along.floor(), y * rows as f32 - r)
}
fn squares(x: f32, y: f32, n: i32) -> (i32, i32, f32, f32) {
    let (u, v) = (x * n as f32, y * n as f32);
    (u.floor() as i32, v.floor() as i32, u - u.floor(), v - v.floor())
}
// 0 in a joint `gap` wide (part of the piece), 1 on the piece, rounded between
fn within(t: f32, gap: f32) -> f32 {
    ((t.min(1.0 - t) - gap * 0.5) / (gap * 0.8)).clamp(0.0, 1.0)
}
// x to the right, y down the picture, both 0..1. Colours are tones round 0.5; the mean is taken out again when they are read
fn texel(k: u32, x: f32, y: f32) -> Texel {
    let grain = noise(x, y, 170, 170, 11) * 0.6 + noise(x, y, 52, 52, 12) * 0.4;
    let blotch = noise(x, y, 4, 4, 13) * 0.6 + noise(x, y, 11, 11, 14) * 0.4;
    let g = |v: f32| Vec3::splat(v);
    match k {
        ASPHALT => {
            // stones of all greys in a dark binder, the wheels have polished them
            let (d, n) = pebble(x, y, 110, 31);
            let (e, m) = pebble(x, y, 60, 35);
            let small = (1.0 - d * 1.5).clamp(0.0, 1.0);
            let big = (1.0 - e * 2.0).clamp(0.0, 1.0);
            let tone = 0.36 + 0.26 * n * small + 0.20 * m * big + 0.10 * (grain - 0.5) + 0.05 * (blotch - 0.5);
            Texel { col: Vec3::new(tone * 1.01, tone, tone * 0.985), h: 0.5 * small * n + 0.5 * big, rough: 0.92 - 0.1 * big * m }
        }
        SLABS => {
            // flags of 60 by 40 centimetres in a running bond
            let (i, j, u, v) = coursed(x, y, 6, 4);
            let on = within(u, 0.016).min(within(v, 0.024));
            let tone = 0.46 + 0.10 * chance(i, j, 41) + 0.09 * (grain - 0.5) + 0.07 * (blotch - 0.5);
            let edge = 1.0 - 0.10 * (1.0 - ((u.min(1.0 - u) * 0.6).min(v.min(1.0 - v) * 0.4) / 0.03).min(1.0));
            Texel { col: g((tone * edge) * (0.45 + 0.55 * on)) * Vec3::new(1.01, 1.0, 0.98), h: on * (0.8 + 0.1 * chance(i, j, 42)) + 0.1 * grain, rough: 0.86 }
        }
        SETTS => {
            // small stones, laid by hand
            let wob = 0.014 * (noise(x, y, 9, 9, 51) - 0.5);
            let (i, j, u, v) = coursed(x + wob, y + wob * 0.6, 16, 16);
            let on = within(u, 0.12).min(within(v, 0.12));
            let round = (u * std::f32::consts::PI).sin().max(0.0).powf(0.35) * (v * std::f32::consts::PI).sin().max(0.0).powf(0.35);
            let tone = 0.38 + 0.24 * chance(i, j, 52) + 0.12 * (grain - 0.5);
            let warm = 0.96 + 0.08 * chance(i, j, 53);
            Texel { col: g(tone * (0.42 + 0.58 * on)) * Vec3::new(warm, 1.0, 2.0 - warm), h: on * round * (0.8 + 0.2 * chance(i, j, 54)), rough: 0.75 }
        }
        CONCRETE => {
            let (d, _) = pebble(x, y, 26, 61);
            let hole = (1.0 - d * 9.0).clamp(0.0, 1.0);
            let run = noise(x, y, 60, 3, 62);
            let tone = 0.50 + 0.10 * (blotch - 0.5) + 0.06 * (grain - 0.5) + 0.05 * (run - 0.5) - 0.18 * hole;
            Texel { col: g(tone) * Vec3::new(1.01, 1.0, 0.98), h: 0.7 + 0.2 * grain - 0.7 * hole, rough: 0.88 }
        }
        BRICK => {
            let (i, j, u, v) = coursed(x, y, 26, 8);
            let on = within(u, 0.045).min(within(v, 0.15));
            let (a, b) = (chance(i, j, 1), chance(i, j, 2));
            let face = g(0.40 + 0.18 * a) * (0.88 + 0.24 * grain) * Vec3::new(1.0 + 0.10 * b, 1.0, 1.0 - 0.06 * b);
            let face = if b > 0.93 { face * 0.62 } else { face };
            let mortar = Vec3::new(0.60, 0.70, 0.74) * (0.88 + 0.2 * grain);
            Texel { col: mortar.lerp(face, on), h: on * (0.70 + 0.14 * b + 0.06 * grain) + 0.1 * grain, rough: 0.90 }
        }
        RENDER => {
            let t = noise(x, y, 90, 90, 71);
            Texel { col: g(0.50 + 0.06 * (blotch - 0.5) + 0.07 * (grain - 0.5)), h: 0.5 * t + 0.4 * grain + 0.1 * noise(x, y, 14, 14, 72), rough: 0.93 }
        }
        ASHLAR => {
            let (i, j, u, v) = coursed(x, y, 6, 3);
            let on = within(u, 0.014).min(within(v, 0.028));
            let bed = noise(x, y + 0.13 * chance(i, j, 82), 5, 46, 81);
            let tone = 0.46 + 0.09 * chance(i, j, 83) + 0.05 * (bed - 0.5) + 0.06 * (grain - 0.5) + 0.05 * (blotch - 0.5);
            Texel { col: g(tone * (0.55 + 0.45 * on)) * Vec3::new(1.015, 1.0, 0.97), h: on * (0.85 + 0.05 * bed) + 0.1 * grain, rough: 0.85 }
        }
        METAL => {
            let brush = noise(x, y, 340, 6, 91) * 0.6 + noise(x, y, 120, 3, 92) * 0.4;
            Texel { col: g(0.5 + 0.05 * (brush - 0.5) + 0.03 * (blotch - 0.5)), h: brush, rough: 0.34 + 0.08 * brush }
        }
        GRAVEL => {
            let (d, n) = pebble(x, y, 64, 101);
            let s = (1.0 - d * 1.3).clamp(0.0, 1.0);
            Texel { col: g((0.24 + 0.42 * n) * (0.45 + 0.75 * s) + 0.05 * blotch) * Vec3::new(1.02, 1.0, 0.95), h: s.sqrt() * (0.6 + 0.4 * n), rough: 0.93 }
        }
        TILES => {
            let (rows, cols) = (7, 9);
            let j = (y * rows as f32).floor() as i32;
            let v = y * rows as f32 - j as f32;
            let i = (x * cols as f32).floor() as i32;
            let u = x * cols as f32 - i as f32;
            let round = (u * std::f32::consts::PI).sin().max(0.0).sqrt();
            let under = 1.0 - 0.62 * (1.0 - (v / 0.28).min(1.0));
            let tone = (0.44 + 0.20 * chance(i, j, 111)) * (0.86 + 0.2 * grain + 0.1 * blotch) * under * (0.6 + 0.4 * round);
            Texel { col: g(tone), h: round * 0.5 + v * 0.45 + 0.05 * grain, rough: 0.78 }
        }
        SLATE => {
            let (i, j, u, v) = coursed(x, y, 10, 8);
            let on = within(u, 0.03);
            let under = 1.0 - 0.5 * (1.0 - (v / 0.16).min(1.0));
            let tone = (0.44 + 0.14 * chance(i, j, 121)) * (0.9 + 0.14 * grain + 0.08 * blotch) * under * (0.55 + 0.45 * on);
            Texel { col: g(tone), h: (0.25 + 0.65 * v + 0.1 * chance(i, j, 122)) * (0.4 + 0.6 * on), rough: 0.55 }
        }
        LAWN => {
            // blades seen from above: short strokes of every direction, trodden and dry in places
            let a = noise(x, y, 220, 60, 131);
            let b = noise(x, y, 70, 230, 132);
            let blade = a.max(b);
            let dry = (noise(x, y, 7, 7, 133) * 0.6 + noise(x, y, 23, 23, 134) * 0.4 - 0.5).max(0.0) * 1.6;
            let green = Vec3::new(0.30, 0.44, 0.13).lerp(Vec3::new(0.50, 0.47, 0.22), dry) * (0.45 + 0.95 * blade);
            Texel { col: green, h: blade * 0.8 + 0.2 * grain, rough: 0.95 }
        }
        LEAVES => {
            // leaves over one another, each of them whole: blue tells them apart, what no leaf covers is air
            let mut o = Texel { col: Vec3::new(0.16, 0.26, 0.25), h: 0.0, rough: 0.8 };
            for (n, seed, deep) in [(10, 141, 0.62f32), (9, 142, 0.82), (8, 143, 1.0)] {
                let (px, py) = (x * n as f32, y * n as f32);
                for k in 0..9 {
                    let (i, j) = (px.floor() as i32 + k % 3 - 1, py.floor() as i32 + k / 3 - 1);
                    let c = |k: u32| chance(i.rem_euclid(n), j.rem_euclid(n), seed * 16 + k);
                    if c(0) > 0.74 {
                        continue;
                    }
                    let way = glam::Vec2::from_angle(c(1) * std::f32::consts::TAU);
                    let p = glam::Vec2::new(px - i as f32 - 0.1 - 0.8 * c(2), py - j as f32 - 0.1 - 0.8 * c(3));
                    let t = p.dot(way) / (0.52 + 0.16 * c(4));
                    let wide = 0.27 * (1.0 - t * t).max(0.0).powf(0.75) * (1.0 - 0.30 * t);
                    let w = p.perp_dot(way);
                    if w.abs() < wide {
                        let vein = 1.0 - 0.35 * (1.0 - (w.abs() / 0.03).min(1.0)) - 0.10 * ((t * 9.0 + w.abs() * 14.0).sin() * 0.5 + 0.5);
                        let own = c(5);
                        let tone = deep * vein * (if w > 0.0 { 1.0 } else { 0.86 }) * (0.85 + 0.3 * own);
                        o = Texel { col: Vec3::new((0.24 + 0.14 * own) * tone, (0.42 + 0.14 * own) * tone, own * own), h: 1.0, rough: 0.8 };
                    }
                }
            }
            o
        }
        WOOD => {
            let n = 14;
            let i = (x * n as f32).floor() as i32;
            let u = x * n as f32 - i as f32;
            let on = within(u, 0.09);
            let vein = noise(x + chance(i, 0, 151), y + chance(i, 1, 151), 190, 7, 152) * 0.6 + noise(x, y + chance(i, 2, 151), 380, 16, 153) * 0.4;
            let tone = (0.42 + 0.16 * chance(i, 3, 151)) * (0.72 + 0.5 * vein) * (0.30 + 0.70 * on);
            Texel { col: g(tone) * Vec3::new(1.04, 1.0, 0.94), h: on * (0.8 + 0.15 * vein), rough: 0.78 }
        }
        FELT => {
            // sheets a metre wide, welded where they overlap
            let u = (x * 4.0).fract();
            let lap = (u < 0.035) as i32 as f32;
            let tone = 0.44 + 0.14 * (blotch - 0.5) + 0.16 * (grain - 0.5) + 0.05 * chance((x * 4.0) as i32, 0, 161) - 0.14 * lap;
            Texel { col: g(tone), h: 0.4 * grain + 0.6 * (1.0 - u) * 0.3 + 0.3 * lap, rough: 0.9 }
        }
        CARPET => Texel { col: g(0.5 + 0.22 * (noise(x, y, 200, 200, 171) - 0.5) + 0.06 * (blotch - 0.5)), h: noise(x, y, 200, 200, 171), rough: 1.0 },
        PARQUET => {
            // strips a hand wide, laid like fish bones would be too much: a ship's floor
            let (rows, cols) = (12, 2);
            let j = (x * rows as f32).floor() as i32;
            let u = x * rows as f32 - j as f32;
            let along = y * cols as f32 + chance(j, 0, 181);
            let i = (along.floor() as i32).rem_euclid(cols);
            let v = along - along.floor();
            let on = within(u, 0.03).min(within(v, 0.004));
            let vein = noise(x + chance(i, j, 182), y, 260, 6, 183);
            let tone = (0.42 + 0.17 * chance(i, j, 184)) * (0.80 + 0.36 * vein) * (0.55 + 0.45 * on);
            Texel { col: g(tone) * Vec3::new(1.05, 1.0, 0.92), h: on, rough: 0.42 }
        }
        BATH => {
            let (i, j, u, v) = squares(x, y, 6);
            let on = within(u, 0.022).min(within(v, 0.022));
            Texel { col: g((0.50 + 0.025 * chance(i, j, 191)) * (0.72 + 0.28 * on)), h: on, rough: 0.9 - 0.72 * on }
        }
        TERRAZZO => {
            let (d, n) = pebble(x, y, 70, 201);
            let chip = ((0.42 - d) * 6.0).clamp(0.0, 1.0);
            let (_, _, u, v) = squares(x, y, 2);
            let on = within(u, 0.006).min(within(v, 0.006));
            Texel { col: g((0.50 + chip * (n - 0.45) * 0.42) * (0.7 + 0.3 * on)), h: on, rough: 0.35 }
        }
        RUBBLE => {
            // stones as they came out of the field, lime between them
            let wob = 0.03 * (noise(x, y, 11, 11, 211) - 0.5) + 0.010 * (noise(x, y, 41, 41, 214) - 0.5);
            let (d, gap, id) = stones(x + wob, y - wob, 9, 18, 212);
            let on = ((gap - 0.06) / 0.16).clamp(0.0, 1.0);
            let face = g(0.34 + 0.24 * id) * (0.86 + 0.26 * grain + 0.10 * blotch) * Vec3::new(0.98 + 0.07 * chance((id * 977.0) as i32, 1, 213), 1.0, 0.99 - 0.08 * chance((id * 977.0) as i32, 2, 213));
            Texel { col: (g(0.60) * (0.9 + 0.16 * grain)).lerp(face, on), h: 0.34 + on * (0.26 + 0.24 * (1.0 - d * d).max(0.0) + 0.08 * grain) + 0.08 * grain, rough: 0.92 }
        }
        THATCH => {
            // straws down the slope, layer over layer
            let a = noise(x, y, 230, 9, 221) * 0.6 + noise(x, y + 0.3, 120, 6, 222) * 0.4;
            let lay = (y * 6.0 + 0.10 * noise(x, y, 26, 6, 223)).fract();
            let tone = (0.30 + 0.42 * a) * (0.74 + 0.34 * lay) * (0.84 + 0.32 * blotch);
            Texel { col: Vec3::new(tone * 1.05, tone, tone * 0.86), h: 0.55 * a + 0.4 * lay, rough: 0.97 }
        }
        COBBLES => {
            // round ones out of the river, set in earth
            let (d, gap, id) = stones(x, y, 15, 15, 231);
            let on = ((gap - 0.03) / 0.22).clamp(0.0, 1.0);
            let dome = (1.0 - (d * 1.25).powi(2)).max(0.0).sqrt();
            let stone = g((0.36 + 0.28 * id) * (0.72 + 0.34 * dome) * (0.92 + 0.16 * grain)) * Vec3::new(0.97 + 0.09 * chance((id * 977.0) as i32, 1, 232), 1.0, 1.02 - 0.08 * chance((id * 977.0) as i32, 2, 232));
            Texel { col: (Vec3::new(0.27, 0.23, 0.18) * (0.8 + 0.4 * grain)).lerp(stone, on), h: on * dome * (0.75 + 0.25 * id), rough: 0.80 - 0.12 * on * dome }
        }
        EARTH => {
            // trodden hard, with small stones in it
            let (d, id) = pebble(x, y, 46, 241);
            let bit = ((0.30 + 0.16 * id - d) * 7.0).clamp(0.0, 1.0) * (id > 0.45) as i32 as f32;
            let wave = noise(x, y, 6, 6, 242) * 0.5 + noise(x, y, 17, 17, 243) * 0.35 + noise(x, y, 60, 60, 244) * 0.15;
            let tone = 0.34 + 0.24 * wave + 0.12 * (grain - 0.5);
            Texel { col: (Vec3::new(1.10, 1.0, 0.84) * tone).lerp(Vec3::new(0.52, 0.50, 0.47) * (0.7 + 0.5 * id), bit * 0.8), h: 0.75 * wave + 0.2 * bit + 0.05 * grain, rough: 0.95 }
        }
        SHEET | _ => {
            // corrugated sheet, upright
            let wave = 0.5 + 0.5 * (x * 8.0 * std::f32::consts::TAU).cos();
            let step = ((wave - 0.35) * 3.0).clamp(0.0, 1.0);
            Texel { col: g((0.44 + 0.10 * step) * (0.94 + 0.1 * blotch)), h: step, rough: 0.5 }
        }
    }
}
fn layer(k: u32, side: u32) -> [Vec<Vec<u8>>; 2] {
    let n = side as usize;
    let (metres, relief) = SHAPE[k as usize];
    let t: Vec<Texel> = (0..n * n).map(|i| texel(k, ((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32)).collect();
    let h = |x: usize, y: usize| t[(y % n) * n + x % n].h;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let step = 2.0 * metres / n as f32;
    let (mut a, mut b) = (Vec::with_capacity(n * n * 4), Vec::with_capacity(n * n * 4));
    for y in 0..n {
        for x in 0..n {
            let p = &t[y * n + x];
            let slope = Vec3::new(-(h(x + 1, y) - h(x + n - 1, y)) * relief / step, -(h(x, y + n - 1) - h(x, y + 1)) * relief / step, 1.0).normalize();
            let r = (n / 64).max(1);
            let round = (h(x + r, y) + h(x + n - r, y) + h(x, y + r) + h(x, y + n - r)) * 0.25;
            a.extend([byte(p.col.x), byte(p.col.y), byte(p.col.z), byte(p.h)]);
            b.extend([byte(slope.x * 0.5 + 0.5), byte(slope.y * 0.5 + 0.5), byte(p.rough), byte(1.0 - (round - p.h).max(0.0) * 0.9)]);
        }
    }
    [tex::box_mips(a, n, 4), tex::box_mips(b, n, 4)]
}

#[cfg(test)]
mod tests {
    use super::*;
    // every one goes on over its own edge, and is neither black nor burnt out
    #[test]
    fn surfaces_repeat_without_a_seam() {
        for k in 0..LAYERS {
            let l = layer(k, 64);
            let mean = l[0].last().unwrap();
            assert!(mean[1] > 50 && mean[1] < 190, "surface {k}: mean {mean:?}");
            for t in [0.13f32, 0.5, 0.87] {
                let (a, b) = (noise(0.0, t, 9, 9, k), noise(1.0, t, 9, 9, k));
                assert!((a - b).abs() < 1e-4);
            }
        }
    }
}
