// What the walls and roofs of buildings are made of: eight materials in three texture arrays, read by homes.wgsl (and by rooms.wgsl through it).
// Scanned ones (CC0) come from assets/walls (tools/fetch_walls.py, tools/bake_walls.py). Without them a plain substitute is made here: courses,
// joints and grain with their relief, so that light has something to catch.
use super::*;
use wgpu::util::DeviceExt;

// the layers, in the order of tools/fetch_walls.py. homes.wgsl has the same numbers
pub const BRICK: u32 = 0;
pub const PLASTER: u32 = 1;
pub const BOARDS: u32 = 2;
pub const STONE: u32 = 3;
pub const SLATE: u32 = 4;
pub const TILE: u32 = 5;
pub const THATCH: u32 = 6;
pub const TIN: u32 = 7;
const LAYERS: u32 = 8;
const ALB: u32 = 1024; // texels along a side of the scans' albedo and normals
const SUR: u32 = 512; // and of their roughness and shade

pub struct Walls {
    alb: wgpu::TextureView,
    nrm: wgpu::TextureView,
    sur: wgpu::TextureView,
    sampler: wgpu::Sampler,
    table: wgpu::Buffer, // per layer (mean linear albedo, metres across), then per layer (relief in metres, -, -, -)
}

impl Walls {
    pub fn new(gpu: &Gpu) -> Walls {
        let (alb, nrm, sur, table) = scans(gpu).unwrap_or_else(|| stand_in(gpu));
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("walls"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let table = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("walls table"), contents: bytemuck::cast_slice(&table), usage: wgpu::BufferUsages::UNIFORM });
        Walls { alb, nrm, sur, sampler, table }
    }
    // as homes.wgsl has them
    pub fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 5] {
        let e = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        [
            e(220, wgpu::BindingResource::TextureView(&self.alb)),
            e(221, wgpu::BindingResource::TextureView(&self.nrm)),
            e(222, wgpu::BindingResource::TextureView(&self.sur)),
            e(223, wgpu::BindingResource::Sampler(&self.sampler)),
            e(224, self.table.as_entire_binding()),
        ]
    }
}

type Made = (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, Vec<[f32; 4]>);

fn scans(gpu: &Gpu) -> Option<Made> {
    let file = |n: &str| std::fs::read(format!("assets/walls/{n}")).ok();
    let table = file("table.bin").filter(|t| t.len() == LAYERS as usize * 2 * 16);
    let load = |name, format, side: u32| tex::blocks(gpu, "walls", &file(name)?, format, side, LAYERS, side.ilog2() + 1);
    let got = (|| {
        let table = table?.chunks_exact(16).map(|c| std::array::from_fn(|i| f32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap()))).collect();
        Some((load("alb.bc3", wgpu::TextureFormat::Bc3RgbaUnormSrgb, ALB)?, load("nrm.bc5", wgpu::TextureFormat::Bc5RgUnorm, ALB)?, load("sur.bc5", wgpu::TextureFormat::Bc5RgUnorm, SUR)?, table))
    })();
    if got.is_none() {
        eprintln!("walls: no scans in assets/walls, plain substitutes are drawn (python tools/fetch_walls.py, then tools/bake_walls.py)");
    }
    got
}

// ---------------------------------------------------------------- the substitutes
// a texel: colour (as it looks on the screen, 0..1), height 0..1, roughness
struct Texel {
    col: Vec3,
    h: f32,
    rough: f32,
}
// metres across a square of it, and from its lowest to its highest point
const SHAPE: [(f32, f32); LAYERS as usize] = [(2.0, 0.012), (2.0, 0.006), (1.92, 0.016), (2.0, 0.045), (2.0, 0.018), (2.0, 0.055), (2.0, 0.08), (1.8, 0.022)];

fn chance(a: i32, b: i32, seed: u32) -> f32 {
    (worldsim::grid::hash((a as u32).wrapping_mul(73856093) ^ (b as u32).wrapping_mul(19349663) ^ seed) >> 8) as f32 / 16777216.0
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
// courses: `rows` of them down the square, `cols` pieces along each, every other one half a piece along. -> which piece, and where in it (0..1)
fn coursed(x: f32, y: f32, rows: i32, cols: i32) -> (i32, i32, f32, f32) {
    let r = (y * rows as f32).floor();
    let along = x * cols as f32 + 0.5 * (r as i32 % 2) as f32;
    ((along.floor() as i32).rem_euclid(cols), r as i32, along - along.floor(), y * rows as f32 - r)
}
// 0 in a joint `gap` wide (part of the piece), 1 on the piece, rounded between
fn within(t: f32, gap: f32) -> f32 {
    ((t.min(1.0 - t) - gap * 0.5) / (gap * 0.8)).clamp(0.0, 1.0)
}
// x to the right, y down the picture (down the wall, or down the roof towards the eaves), both 0..1
fn texel(layer: u32, x: f32, y: f32) -> Texel {
    let grain = noise(x, y, 160, 160, 11) * 0.6 + noise(x, y, 48, 48, 12) * 0.4;
    let blotch = noise(x, y, 5, 5, 13) * 0.65 + noise(x, y, 13, 13, 14) * 0.35;
    let rgb = |r: f32, g: f32, b: f32| Vec3::new(r, g, b) / 255.0;
    match layer {
        BRICK => {
            let (i, j, u, v) = coursed(x, y, 26, 8);
            let on = within(u, 0.045).min(within(v, 0.15));
            let (k, l) = (chance(i, j, 1), chance(i, j, 2));
            let brick = rgb(152.0, 76.0, 54.0).lerp(rgb(108.0, 48.0, 40.0), k).lerp(rgb(176.0, 108.0, 68.0), (l - 0.6).max(0.0) * 2.0);
            let brick = brick * (0.82 + 0.36 * grain);
            let mortar = rgb(168.0, 160.0, 146.0) * (0.85 + 0.3 * grain);
            Texel { col: mortar.lerp(brick, on), h: on * (0.66 + 0.16 * l + 0.08 * grain) + 0.1 * grain, rough: 0.9 }
        }
        PLASTER => {
            let col = rgb(212.0, 204.0, 188.0) * (0.86 + 0.2 * blotch + 0.08 * grain);
            Texel { col, h: 0.25 * grain + 0.55 * noise(x, y, 11, 11, 15) + 0.2 * blotch, rough: 0.92 }
        }
        BOARDS => {
            let n = 12;
            let i = (x * n as f32).floor() as i32;
            let u = x * n as f32 - i as f32;
            let on = within(u, 0.07);
            let vein = noise(x + chance(i, 0, 3), y, 150, 5, 16) * 0.6 + noise(x, y + chance(i, 1, 3), 320, 14, 17) * 0.4;
            // a butt joint somewhere along every board
            let cut = (chance(i, 5, 3) < 0.25 && (y - chance(i, 2, 3)).abs() < 0.003) as i32 as f32;
            let col = rgb(150.0, 126.0, 98.0) * (0.86 + 0.18 * chance(i, 3, 3)) * (0.78 + 0.44 * vein) * (0.45 + 0.55 * on) * (1.0 - 0.4 * cut);
            Texel { col, h: (on * (0.75 + 0.15 * vein + 0.1 * chance(i, 4, 3))) * (1.0 - cut), rough: 0.85 }
        }
        STONE => {
            // courses of uneven height, stones of uneven length
            let rows = 8;
            let y2 = y + 0.035 * noise(0.0, y, 1, rows, 18);
            let j = (y2 * rows as f32).floor() as i32;
            let v = y2 * rows as f32 - j as f32;
            let j = j.rem_euclid(rows);
            let n = 4 + (chance(j, 0, 4) * 3.0) as i32;
            let along = x * n as f32 + chance(j, 1, 4) + 0.22 * noise(x, chance(j, 2, 4), n * 2, 1, 19);
            let i = (along.floor() as i32).rem_euclid(n);
            let u = along - along.floor();
            let wob = 0.06 * (noise(x, y, 26, 26, 20) - 0.5);
            let on = within(u + wob, 0.07).min(within(v + wob * 2.0, 0.13));
            let k = chance(i, j, 5);
            let stone = rgb(140.0, 132.0, 118.0).lerp(rgb(96.0, 92.0, 86.0), k).lerp(rgb(160.0, 142.0, 112.0), (chance(i, j, 6) - 0.65).max(0.0) * 2.5);
            let stone = stone * (0.72 + 0.34 * grain + 0.22 * blotch);
            let mortar = rgb(150.0, 144.0, 130.0) * (0.75 + 0.3 * grain);
            let face = 0.55 + 0.3 * noise(x, y, 20, 20, 21) + 0.15 * grain;
            Texel { col: mortar.lerp(stone, on), h: on * face * 0.9 + 0.1 * grain, rough: 0.92 }
        }
        SLATE => {
            let (i, j, u, v) = coursed(x, y, 10, 8);
            let on = within(u, 0.035);
            let k = chance(i, j, 7);
            let col = rgb(90.0, 95.0, 106.0).lerp(rgb(78.0, 82.0, 92.0), k).lerp(rgb(100.0, 98.0, 104.0), (chance(i, j, 8) - 0.85).max(0.0) * 3.0);
            let col = col * (0.9 + 0.14 * grain + 0.1 * blotch);
            // each lies on the one below: highest at its lower edge, which throws a line
            let lap = 0.25 + 0.65 * v + 0.1 * chance(i, j, 9);
            let under = 1.0 - 0.55 * (1.0 - (v / 0.22).min(1.0));
            Texel { col: col * under * (0.5 + 0.5 * on), h: lap * (0.4 + 0.6 * on), rough: 0.55 + 0.2 * k }
        }
        TILE => {
            let rows = 8;
            let cols = 10;
            let j = (y * rows as f32).floor() as i32;
            let v = y * rows as f32 - j as f32;
            let i = ((x * cols as f32).floor() as i32).rem_euclid(cols);
            let u = x * cols as f32 - (x * cols as f32).floor();
            // round across, lapped down the roof
            let round = (u * std::f32::consts::PI).sin().max(0.0).sqrt();
            let k = chance(i, j, 10);
            let col = rgb(166.0, 82.0, 52.0).lerp(rgb(140.0, 66.0, 46.0), k).lerp(rgb(184.0, 108.0, 72.0), (chance(i, j, 11) - 0.82).max(0.0) * 4.0);
            let under = 1.0 - 0.62 * (1.0 - (v / 0.28).min(1.0));
            let col = col * (0.82 + 0.3 * grain + 0.1 * blotch) * under * (0.6 + 0.4 * round);
            Texel { col, h: round * 0.5 + v * 0.45 + 0.05 * grain, rough: 0.75 }
        }
        THATCH => {
            // straw down the slope, laid in coats with a ragged lower edge
            let rows = 5;
            let ragged = y + 0.035 * noise(x, y, 44, 6, 22);
            let v = ragged * rows as f32 - (ragged * rows as f32).floor();
            let straw = noise(x, y, 210, 12, 23) * 0.55 + noise(x, y, 96, 30, 24) * 0.45;
            let under = 1.0 - 0.55 * (1.0 - (v / 0.3).min(1.0));
            let col = rgb(150.0, 126.0, 80.0) * (0.45 + 1.0 * straw) * (0.8 + 0.3 * blotch) * under;
            Texel { col, h: 0.55 * v + 0.45 * straw, rough: 0.97 }
        }
        TIN | _ => {
            // corrugated sheets, two down the square, rust running from the laps
            let wave = 0.5 + 0.5 * (x * 12.0 * std::f32::consts::TAU).cos();
            // sheets three across, none quite the tone of the next, each lapped over its neighbour
            let sheet = ((x * 3.0) as i32, (y * 2.0) as i32);
            let tone = 0.86 + 0.28 * chance(sheet.0, sheet.1, 27);
            let seam = 1.0 - 0.4 * (1.0 - ((x * 3.0).fract() / 0.05).min(1.0));
            let v = y * 2.0 - (y * 2.0).floor();
            let lap = 1.0 - 0.45 * (1.0 - (v / 0.035).min(1.0));
            // thin streaks under some of the laps
            let rust = (noise(x, y, 3, 2, 25) * noise(x, y, 40, 4, 26) * (1.0 - 0.6 * v) - 0.3).max(0.0) * 1.8;
            let col = rgb(140.0, 142.0, 140.0).lerp(rgb(128.0, 74.0, 44.0), rust.min(1.0)) * (0.86 + 0.16 * grain + 0.12 * blotch) * lap * tone * seam * (0.68 + 0.5 * wave);
            Texel { col, h: wave * 0.9 + 0.1 * v, rough: (0.45 + 0.45 * rust).min(0.9) }
        }
    }
}

// a layer with all its smaller copies: albedo and height, normal (x right, y up the picture), roughness and shade
fn layer(k: u32, side: u32) -> [Vec<Vec<u8>>; 3] {
    let n = side as usize;
    let (metres, relief) = SHAPE[k as usize];
    let t: Vec<Texel> = (0..n * n).map(|i| texel(k, ((i % n) as f32 + 0.5) / n as f32, ((i / n) as f32 + 0.5) / n as f32)).collect();
    let h = |x: usize, y: usize| t[(y % n) * n + x % n].h;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut o: [Vec<Vec<u8>>; 3] = [vec![Vec::with_capacity(n * n * 4)], vec![Vec::with_capacity(n * n * 4)], vec![Vec::with_capacity(n * n * 4)]];
    let step = 2.0 * metres / n as f32;
    for y in 0..n {
        for x in 0..n {
            let p = &t[y * n + x];
            let slope = Vec3::new(-(h(x + 1, y) - h(x + n - 1, y)) * relief / step, -(h(x, y + n - 1) - h(x, y + 1)) * relief / step, 1.0).normalize();
            // what lies low between its neighbours sees less of the sky
            let r = (n / 64).max(1);
            let round = (h(x + r, y) + h(x + n - r, y) + h(x, y + r) + h(x, y + n - r)) * 0.25;
            let shade = 1.0 - (round - p.h).max(0.0) * 0.9;
            o[0][0].extend([byte(p.col.x), byte(p.col.y), byte(p.col.z), byte(p.h)]);
            o[1][0].extend([byte(slope.x * 0.5 + 0.5), byte(slope.y * 0.5 + 0.5), 255, 255]);
            o[2][0].extend([byte(p.rough), byte(shade), 0, 255]);
        }
    }
    for chain in &mut o {
        let mut s = n;
        while s > 1 {
            let big = chain.last().unwrap();
            let half = s / 2;
            let small: Vec<u8> = (0..half * half * 4).map(|i| {
                let (x, y, c) = (i / 4 % half * 2, i / 4 / half * 2, i % 4);
                (([(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| big[((y + b) * s + x + a) * 4 + c] as u32).sum::<u32>() + 2) / 4) as u8
            }).collect();
            chain.push(small);
            s = half;
        }
    }
    o
}

fn stand_in(gpu: &Gpu) -> Made {
    let side: u32 = if tex::half() { 256 } else { 512 };
    let layers: Vec<_> = std::thread::scope(|sc| {
        let l: Vec<_> = (0..LAYERS).map(|k| sc.spawn(move || layer(k, side))).collect();
        l.into_iter().map(|h| h.join().unwrap()).collect()
    });
    // mean linear albedo, which the colour of a building is measured against
    let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
    let mut table = vec![[0.0f32; 4]; LAYERS as usize * 2];
    for (k, l) in layers.iter().enumerate() {
        let a = &l[0][0];
        for c in 0..3 {
            table[k][c] = a.chunks_exact(4).map(|p| lin(p[c])).sum::<f32>() / (a.len() / 4) as f32;
        }
        table[k][3] = SHAPE[k].0;
        table[LAYERS as usize + k][0] = SHAPE[k].1;
    }
    let make = |which: usize, format| {
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("walls"),
            size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: LAYERS },
            mip_level_count: side.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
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
    (make(0, wgpu::TextureFormat::Rgba8UnormSrgb), make(1, wgpu::TextureFormat::Rgba8Unorm), make(2, wgpu::TextureFormat::Rgba8Unorm), table)
}

#[cfg(test)]
mod tests {
    use super::*;
    // the card goes by the same numbers
    #[test]
    fn the_card_has_the_same_layers() {
        let text = include_str!("homes.wgsl");
        for (name, is) in [("BRICK", BRICK), ("PLASTER", PLASTER), ("BOARDS", BOARDS), ("STONE", STONE), ("SLATE", SLATE), ("TILE", TILE), ("THATCH", THATCH), ("TIN", TIN)] {
            assert!(text.contains(&format!("const M_{name}: u32 = {is}u;")), "{name} is {is} here");
        }
    }
    // every substitute runs on into itself and has something in it
    #[test]
    fn substitutes_have_relief() {
        for k in 0..LAYERS {
            let l: Vec<f32> = (0..4096).map(|i| texel(k, (i % 64) as f32 / 64.0, (i / 64) as f32 / 64.0).h).collect();
            let (lo, hi) = l.iter().fold((1.0f32, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
            assert!(lo >= 0.0 && hi <= 1.001 && hi - lo > 0.3, "layer {k}: {lo} {hi}");
        }
    }
}
