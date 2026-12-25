// Vehicles on the card: the shapes of carform.rs once for each make, and for each camera (`Eye`) the ones it sees in this picture, all of one make and
// shape at once. After downtown.rs, whose light they stand in. cars.wgsl has the programs.
use super::*;
use crate::carform::{self, Form, LODS};
use crate::carmesh::{self, Point};
use crate::cars::{self, Make, Shown};
use crate::towns::Look3;
use glam::Quat;
use std::cell::RefCell;
use std::collections::HashMap;

// one vehicle as the card has it. cars.wgsl has the same
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct One {
    at: [f32; 3],
    what: u32, // make | paint << 8 | lamps << 16 | broken lamps << 24
    turn: [f32; 4],
    was: [f32; 3], // the same in the picture before
    steer: f32,
    was_turn: [f32; 4],
    roll: [f32; 2], // how far round the wheels are, in front and behind
    worn: f32,
    id: u32,
    sunk: [i8; 4], // 1/500 m
    doors: [u8; 4],
    hurt: [u8; 4],
    more: u32,
}
// what cars.wgsl has to know of a make
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Told {
    wheels: [[f32; 4]; 4], // the middle; how large
    doors: [[f32; 4]; 4],  // the hinge; how far they open
    helm: [f32; 4],
    look: [f32; 4],
    size: [f32; 4],
}
// what is drawn of one: first index, how many
type Piece = [u32; 2];
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Model {
    solid: [Piece; LODS],
    clear: Piece, // glass, from close by only
    wide: f32,
    round: [f32; 2], // the wheels
}
pub struct Drawn {
    pub models: Vec<Model>,
    shapes: (wgpu::Buffer, wgpu::Buffer),
    told: wgpu::Buffer,
    paints: wgpu::Buffer,
    letters: wgpu::TextureView,
    smp: wgpu::Sampler,
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    casc: wgpu::RenderPipeline,
    sun: wgpu::RenderPipeline,
    beam: wgpu::RenderPipeline,
    trail: wgpu::RenderPipeline,
    sheet: Piece, // what the light of the lamps lies on
    pub bytes: u64,
}
pub fn source() -> String {
    format!("{}\n{}", include_str!("city.wgsl"), include_str!("cars.wgsl"))
}
// ---- the shapes as the card takes them: all makes, and behind them the sheet the light of the lamps lies on
struct Packed {
    points: Vec<Point>,
    corners: Vec<u32>,
    told: Vec<Told>,
    models: Vec<Model>,
}
fn pack_all() -> Packed {
    let mut l: Vec<(Make, Form)> = Make::ALL.iter().map(|m| (*m, Form::default())).collect();
    worldsim::each(&mut l, |(m, f)| *f = carform::make(*m));
    let (mut points, mut corners, mut models): (Vec<Point>, Vec<u32>, Vec<Model>) = Default::default();
    for (_, f) in &l {
        let mut m = Model { round: f.round, ..Default::default() };
        for lod in 0..LODS {
            let (mut solid, mut clear) = (carmesh::Soup::default(), carmesh::Soup::default());
            f.lods[lod].0.iter().for_each(|t| if lod == 0 && carmesh::clear(t.m.1) { clear.0.push(*t) } else { solid.0.push(*t) });
            let dark = |p: Vec3, n: Vec3, t: &carmesh::Tri| carform::shade(f, p, n, t);
            m.solid[lod] = carmesh::pack(&solid, &dark, &mut points, &mut corners).into();
            if lod == 0 {
                m.clear = carmesh::pack(&clear, &dark, &mut points, &mut corners).into();
            }
            m.wide = f.lods[lod].0.iter().flat_map(|t| t.p).map(|p| p.length()).fold(m.wide, f32::max);
        }
        models.push(m);
    }
    // (across, and away from the lamps)
    let mut s = carmesh::Soup::default();
    let at = |i: i32, k: i32| Vec3::new(i as f32 / 4.0 - 1.0, 0.0, k as f32 / 10.0);
    (0..8).for_each(|i| (0..10).for_each(|k| s.quad([at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)], carmesh::M([1.0; 3], carmesh::PAINT))));
    models.push(Model { solid: [carmesh::pack(&s, &|_, _, _| 1.0, &mut points, &mut corners).into(); LODS], ..Default::default() });
    let told = l.iter().map(|(_, f)| Told {
        wheels: [0, 1, 2, 3].map(|k| f.wheels[k].extend(f.round[k / 2]).to_array()),
        doors: [0, 1, 2, 3].map(|k| f.doors[k].hinge.extend(f.doors[k].open).to_array()),
        helm: f.helm.0.extend(f.horses.map_or(0.0, |h| h.x)).to_array(),
        look: f.helm.1.extend(f.horses.map_or(0.0, |h| h.z)).to_array(),
        // (between shafts they turn little before the cart turns with them)
        size: f.size.extend(f.horses.map_or(0.0, |_| if f.round[0] > 0.0 { 1.0 } else { 0.25 })).to_array(),
    }).collect();
    Packed { points, corners, told, models }
}
// Working them out takes half a minute on one core, and another city or year asks for them again: they are kept in cache/ until a line of what makes
// them is another
const MADE_BY: [&str; 6] = [include_str!("cars.rs"), include_str!("carmesh.rs"), include_str!("carform.rs"), include_str!("carold.rs"), include_str!("carbig.rs"), include_str!("cardraw.rs")];
const KEPT: &str = "cache/vehicles.bin";
fn packed() -> Packed {
    let key = MADE_BY.iter().flat_map(|t| t.bytes()).fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    if let Some(p) = std::fs::read(KEPT).ok().and_then(|b| unkept(&b, key)) {
        return p;
    }
    let p = pack_all();
    // (written beside it and put in its place: half a file never counts)
    let new = format!("{KEPT}.{}.new", std::process::id());
    let _ = std::fs::create_dir_all("cache");
    if std::fs::write(&new, kept(&p, key)).is_ok() {
        let _ = std::fs::rename(&new, KEPT);
    }
    p
}
fn kept(p: &Packed, key: u64) -> Vec<u8> {
    let parts: [&[u8]; 4] = [bytemuck::cast_slice(&p.points), bytemuck::cast_slice(&p.corners), bytemuck::cast_slice(&p.told), bytemuck::cast_slice(&p.models)];
    let mut o = key.to_le_bytes().to_vec();
    parts.iter().for_each(|b| o.extend((b.len() as u64).to_le_bytes()));
    parts.iter().for_each(|b| o.extend(*b));
    o
}
fn unkept(b: &[u8], key: u64) -> Option<Packed> {
    let n = |k: usize| Some(u64::from_le_bytes(b.get(k * 8..k * 8 + 8)?.try_into().ok()?));
    let long = [n(1)? as usize, n(2)? as usize, n(3)? as usize, n(4)? as usize];
    if n(0)? != key || b.len() != 40 + long.iter().sum::<usize>() {
        return None;
    }
    let (p, b) = b[40..].split_at(long[0]);
    let (c, b) = b.split_at(long[1]);
    let (t, m) = b.split_at(long[2]);
    fn list<T: bytemuck::Pod>(b: &[u8]) -> Vec<T> {
        let mut o = vec![T::zeroed(); b.len() / std::mem::size_of::<T>()];
        bytemuck::cast_slice_mut(&mut o).copy_from_slice(b);
        o
    }
    Some(Packed { points: list(p), corners: list(c), told: list(t), models: list(m) })
}
const ONE: u64 = std::mem::size_of::<One>() as u64;
pub const MOST: usize = 2400; // in one picture, with those that only throw a shadow
fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}
impl Drawn {
    pub fn new(gpu: &Gpu, l: &Look3) -> Drawn {
        let d = &gpu.device;
        let Packed { points: v, corners: i, told, models } = packed();
        let paints: Vec<[f32; 4]> = (0..=255u8).map(|k| { let c = cars::colour(k); [c[0], c[1], c[2], 1.0] }).collect();
        let init = |label, data: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage });
        let shapes = (init("vehicles", bytemuck::cast_slice(&v), wgpu::BufferUsages::VERTEX), init("vehicles triangles", bytemuck::cast_slice(&i), wgpu::BufferUsages::INDEX));
        let bytes = shapes.0.size() + shapes.1.size() + ONE * MOST as u64;
        let m = shader(gpu, "vehicles", &source());
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm16x4, 2 => Unorm8x4, 3 => Unorm16x2, 4 => Unorm8x4];
        let buffers = [
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Point>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: 4, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![5 => Uint32] }),
        ];
        let pipe = |label: &str, vs: &str, fs: Option<&str>, depth: Option<wgpu::DepthStencilState>, to: &[Option<wgpu::ColorTargetState>]| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &buffers },
                primitive: Default::default(),
                multisample: if depth.is_some() && fs.is_some() { l.ms } else { Default::default() },
                depth_stencil: depth,
                fragment: fs.map(|fs| wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: to }),
                multiview_mask: None,
                cache: None,
            })
        };
        const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
        const PLAIN: [Option<wgpu::ColorTargetState>; 1] = [Some(wgpu::ColorTargetState { format: HDR, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        const OVER: wgpu::BlendComponent = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
        const GLASS: [Option<wgpu::ColorTargetState>; 1] = [Some(wgpu::ColorTargetState { format: HDR, blend: Some(wgpu::BlendState { color: OVER, alpha: OVER }), write_mask: wgpu::ColorWrites::COLOR })];
        assert_eq!(l.fmt, HDR);
        let dark = |bias| Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias });
        let behind = l.depth.clone().map(|d| wgpu::DepthStencilState { depth_write_enabled: Some(false), ..d });
        Drawn {
            shapes,
            told: init("makes", bytemuck::cast_slice(&told), wgpu::BufferUsages::STORAGE),
            paints: init("paints", bytemuck::cast_slice(&paints), wgpu::BufferUsages::UNIFORM),
            letters: letters(gpu),
            smp: d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() }),
            solid: pipe("vehicles", "vs_car", Some("fs_car"), l.depth.clone(), &PLAIN),
            clear: pipe("vehicle glass", "vs_car", Some("fs_glass"), behind.clone(), &GLASS),
            casc: pipe("vehicle shadows", "vs_car_casc", None, dark(wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 }), &[]),
            sun: pipe("vehicle near shadows", "vs_car_sun", None, dark(Default::default()), &[]),
            beam: pipe("light of vehicles", "vs_beam", Some("fs_beam"), behind, &GLASS),
            trail: pipe("vehicles trail", "vs_car_trail", Some("fs_car_trail"), None, &PLAIN),
            sheet: models[Make::ALL.len()].solid[0],
            models,
            bytes,
        }
    }
}
// the letters of number plates, in one row
const GLYPHS: &str = "ABCDEFGHJKLMNPRSTUVWXYZ0123456789-";
fn letters(gpu: &Gpu) -> wgpu::TextureView {
    let bold = ["C:/Windows/Fonts/seguisb.ttf", "C:/Windows/Fonts/arialbd.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"];
    let font = bold.iter().chain(&ui_gpu::FONTS).find_map(|f| std::fs::read(f).ok()).and_then(|b| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).ok());
    let (cw, ch, n) = (32usize, 64usize, GLYPHS.len());
    let w = cw * n;
    let mut px = vec![0u8; w * ch];
    for (k, c) in GLYPHS.chars().enumerate() {
        let Some(f) = &font else { break };
        // tall and narrow, as on a plate: drawn large and pressed together
        let (m, b) = f.rasterize(c, 78.0);
        for y in 0..ch {
            for x in 0..cw {
                let (sx, sy) = (((x as f32 + 0.5) / cw as f32 - 0.5) * 1.10 + 0.5, ((y as f32 + 0.5) / ch as f32 - 0.5) * 1.10 + 0.5);
                let (sx, sy) = ((sx * m.width as f32) as i32, if c == '-' { ((sy - 0.44) * 8.0 * m.height as f32) as i32 } else { (sy * m.height as f32) as i32 });
                if (0..m.width as i32).contains(&sx) && (0..m.height as i32).contains(&sy) {
                    px[y * w + k * cw + x] = b[sy as usize * m.width + sx as usize];
                }
            }
        }
    }
    let mut levels = vec![(w, ch, px)];
    while levels.len() < 5 {
        let (w, h, p) = levels.last().unwrap();
        let (a, b) = (w / 2, h / 2);
        let q = (0..a * b).map(|k| { let (x, y) = (k % a * 2, k / a * 2); ((p[y * w + x] as u32 + p[y * w + x + 1] as u32 + p[(y + 1) * w + x] as u32 + p[(y + 1) * w + x + 1] as u32) / 4) as u8 }).collect();
        levels.push((a, b, q));
    }
    let size = |l: &(usize, usize, Vec<u8>)| wgpu::Extent3d { width: l.0 as u32, height: l.1 as u32, depth_or_array_layers: 1 };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("letters of plates"), size: size(&levels[0]), mip_level_count: levels.len() as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
    for (k, l) in levels.iter().enumerate() {
        gpu.queue.write_texture(wgpu::TexelCopyTextureInfo { texture: &t, mip_level: k as u32, origin: Default::default(), aspect: wgpu::TextureAspect::All }, &l.2, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.0 as u32), rows_per_image: Some(l.1 as u32) }, size(l));
    }
    t.create_view(&Default::default())
}

// ---- a camera
type Lot = (u32, u32, u32, u32); // first index, how many, from which place of the list, how many of them
#[derive(Default)]
struct Seen {
    solid: Vec<Lot>,
    clear: Vec<Lot>,
    beam: Vec<Lot>,
    went: Vec<Lot>, // those that move, for the rebuild over time
    casc: [Vec<Lot>; 3],
    was: HashMap<u32, (Vec3, Quat)>, // where each was in the picture before
}
pub struct Eye {
    all: wgpu::Buffer,
    which: wgpu::Buffer,
    g: wgpu::Buffer,
    town: wgpu::Buffer, // where the middle of the city is (downtown.rs)
    own: crate::view::Bound,
    solid: crate::view::Bound,
    clear: crate::view::Bound,
    casc: Vec<crate::view::Bound>,
    near: Vec<crate::view::Bound>,
    suns: [wgpu::Buffer; 2],
    queue: wgpu::Queue,
    seen: RefCell<Seen>,
}
// from which distance the next shape does, for one about as long as a car
const SWAP: [f32; 2] = [26.0, 85.0];
const REACH: f32 = 900.0;
impl Eye {
    // light: what the surfaces of the city ask for (downtown.rs)
    pub fn new(gpu: &Gpu, c: &Drawn, l: &Look3, light: &[wgpu::BindGroupEntry], town: &wgpu::Buffer) -> Eye {
        let d = &gpu.device;
        let ub = |label, data: &[u8]| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST });
        let all = d.create_buffer(&wgpu::BufferDescriptor { label: Some("vehicles seen"), size: ONE * MOST as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let which = d.create_buffer(&wgpu::BufferDescriptor { label: Some("vehicles by shape"), size: 4 * 7 * MOST as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let group = |p: &wgpu::RenderPipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("vehicles"), layout: &p.get_bind_group_layout(0), entries: e });
        let own = [entry(0, l.g.as_entire_binding()), entry(340, all.as_entire_binding()), entry(341, c.told.as_entire_binding())];
        let mut full: Vec<wgpu::BindGroupEntry> = [&own[..], &[entry(342, c.paints.as_entire_binding()), entry(343, wgpu::BindingResource::TextureView(&c.letters)), entry(344, wgpu::BindingResource::Sampler(&c.smp))], light, l.scene].concat();
        // (no surface of the streets is on a vehicle)
        full.retain(|e| !(303..=306).contains(&e.binding));
        // (nor does glass ask for paint, for letters, or for the light that comes back from the ground)
        let glass: Vec<wgpu::BindGroupEntry> = full.iter().filter(|e| ![52, 53, 342, 343, 344].contains(&e.binding)).cloned().collect();
        let dark: Vec<wgpu::BindGroupEntry> = own.iter().chain(light.iter().filter(|e| e.binding == 300)).cloned().collect();
        let suns = [0, 1].map(|_| ub("vehicles sun", &[0u8; 64]));
        Eye {
            solid: group(&c.solid, &full),
            clear: group(&c.clear, &glass),
            own: group(&c.beam, &[&own[..], &light.iter().filter(|e| e.binding == 300).cloned().collect::<Vec<_>>()].concat()),
            g: l.g.clone(),
            town: town.clone(),
            casc: (0..3u32).map(|k| { let w = ub("vehicles cascade", bytemuck::cast_slice(&[k, 0, 0, 0])); group(&c.casc, &[&dark[..], &[entry(309, w.as_entire_binding())]].concat()) }).collect(),
            near: suns.iter().map(|s| group(&c.sun, &[&dark[..], &[entry(310, s.as_entire_binding())]].concat())).collect(),
            suns,
            all,
            which,
            queue: gpu.queue.clone(),
            seen: Default::default(),
        }
    }
    // What this camera sees of them. me: its place in the city; sides: of what it sees (downtown::sides)
    pub fn pick<'a>(&self, c: &Drawn, l: impl Iterator<Item = &'a Shown>, me: Vec3, sides: &[Vec4; 4], far: f32) {
        let makes = Make::ALL.len();
        let mut lists: Vec<Vec<u32>> = vec![vec![]; makes * LODS * 5 + makes + 1];
        let mut all: Vec<One> = vec![];
        let mut o = self.seen.borrow_mut();
        let mut now = HashMap::new();
        for s in l {
            let m = &c.models[s.make as usize];
            let away = s.at.distance(me);
            if away > REACH.min(far) {
                continue;
            }
            let seen = sides.iter().all(|e| e.dot((s.at - me).extend(1.0)) > -m.wide);
            if !seen && away > 330.0 || all.len() == MOST {
                continue;
            }
            // (a bus is as large at 60 m as a car at 26)
            let big = (m.wide / 2.6).max(0.6);
            let lod = SWAP.iter().filter(|d| away > **d * big).count();
            let k = all.len() as u32;
            let was = if away < 330.0 { o.was.get(&s.id).copied() } else { None };
            all.push(one(s, c, was));
            // (farther off nobody asks where it was)
            if away < 330.0 {
                now.insert(s.id, (s.at, s.turn));
            }
            let make = s.make as usize;
            if seen {
                lists[make * LODS + lod].push(k);
                if lod == 0 {
                    lists[makes * LODS * 5 + make].push(k);
                }
                if o.was.get(&s.id).is_some_and(|w| w.0 != s.at) && away < 300.0 {
                    lists[(makes * 4 + make) * LODS + lod].push(k);
                }
                if s.lamps & cars::HEAD > 0 && away < 220.0 {
                    lists[makes * LODS * 5 + makes].push(k);
                }
            }
            for (n, reach) in [60.0f32, 160.0, 330.0].iter().enumerate() {
                if away < *reach {
                    lists[(makes * (n + 1) + make) * LODS + lod.max(1).max(n.min(LODS - 1))].push(k);
                }
            }
        }
        o.was = now;
        let mut flat: Vec<u32> = vec![];
        let mut put = |l: &[Vec<u32>], shape: &dyn Fn(usize) -> Piece| -> Vec<Lot> {
            l.iter().enumerate().filter(|l| !l.1.is_empty()).map(|(k, l)| { let [a, n] = shape(k); let at = flat.len() as u32; flat.extend(l); (a, n, at, l.len() as u32) }).filter(|l| l.1 > 0).collect()
        };
        let n = makes * LODS;
        let solid = |k: usize| c.models[k / LODS].solid[k % LODS];
        o.solid = put(&lists[..n], &solid);
        for k in 0..3 {
            o.casc[k] = put(&lists[n * (k + 1)..n * (k + 2)], &solid);
        }
        o.went = put(&lists[n * 4..n * 5], &solid);
        o.clear = put(&lists[n * 5..n * 5 + makes], &|k| c.models[k].clear);
        o.beam = put(&lists[n * 5 + makes..], &|_| c.sheet);
        if !flat.is_empty() {
            self.queue.write_buffer(&self.all, 0, bytemuck::cast_slice(&all));
            self.queue.write_buffer(&self.which, 0, bytemuck::cast_slice(&flat));
        }
    }
    fn show(&self, c: &Drawn, p: &mut wgpu::RenderPass, l: &[Lot], pipe: &wgpu::RenderPipeline, bg: &crate::view::Bound) {
        if l.is_empty() {
            return;
        }
        p.set_pipeline(pipe);
        p.set_bind_group(0, bg, &[]);
        p.set_vertex_buffer(0, c.shapes.0.slice(..));
        p.set_vertex_buffer(1, self.which.slice(..));
        p.set_index_buffer(c.shapes.1.slice(..), wgpu::IndexFormat::Uint32);
        for (a, n, at, many) in l {
            p.draw_indexed(*a..a + n, 0, *at..at + many);
        }
    }
    pub fn draw(&self, c: &Drawn, p: &mut wgpu::RenderPass) {
        self.show(c, p, &self.seen.borrow().solid, &c.solid, &self.solid);
    }
    // glass, after everything that can be seen through it
    pub fn clear(&self, c: &Drawn, p: &mut wgpu::RenderPass) {
        self.show(c, p, &self.seen.borrow().beam, &c.beam, &self.own);
        self.show(c, p, &self.seen.borrow().clear, &c.clear, &self.clear);
    }
    pub fn shade(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize) {
        self.show(c, p, &self.seen.borrow().casc[k], &c.casc, &self.casc[k]);
    }
    // how far each of its pixels has moved, for the rebuild over time. depth: of the picture, with all its samples
    pub fn trail(&self, d: &wgpu::Device, c: &Drawn, e: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, to: &wgpu::TextureView) {
        let o = self.seen.borrow();
        if o.went.is_empty() {
            return;
        }
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("vehicles trail"),
            layout: &c.trail.get_bind_group_layout(0),
            entries: &[entry(0, self.g.as_entire_binding()), entry(112, wgpu::BindingResource::TextureView(depth)), entry(300, self.town.as_entire_binding()), entry(340, self.all.as_entire_binding()), entry(341, c.told.as_entire_binding())],
        });
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vehicles trail"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        self.show(c, &mut p, &o.went, &c.trail, &bg);
    }
    pub fn sun(&self, q: &wgpu::Queue, k: usize, m: Mat4) {
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
    }
    pub fn cast(&self, c: &Drawn, p: &mut wgpu::RenderPass, k: usize) {
        self.show(c, p, &self.seen.borrow().casc[0], &c.sun, &self.near[k]);
    }
    // what the last picture took: draws, triangles, and the same for the shadows
    pub fn counted(&self) -> [u64; 4] {
        let o = self.seen.borrow();
        let sum = |l: &[Lot]| l.iter().map(|l| l.1 as u64 / 3 * l.3 as u64).sum::<u64>();
        [(o.solid.len() + o.clear.len()) as u64, sum(&o.solid) + sum(&o.clear), o.casc.iter().map(|l| l.len() as u64).sum(), o.casc.iter().map(|l| sum(l)).sum()]
    }
}
fn one(s: &Shown, c: &Drawn, was: Option<(Vec3, Quat)>) -> One {
    let round = c.models[s.make as usize].round;
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    // (somebody who was put somewhere else has no place before this one)
    let (at, turn) = was.filter(|w| w.0.distance(s.at) < 4.0).unwrap_or((s.at, s.turn));
    One {
        at: s.at.into(),
        what: s.make as u32 | (s.paint as u32) << 8 | (s.lamps as u32) << 16 | (s.hurt.lamps as u32) << 24,
        turn: s.turn.into(),
        was: at.into(),
        steer: s.steer,
        was_turn: turn.into(),
        roll: round.map(|r| (s.rolled / r.max(0.05)).rem_euclid(std::f32::consts::TAU)),
        worn: s.worn,
        id: s.id,
        sunk: s.sunk.map(|v| (v * 500.0).clamp(-127.0, 127.0) as i8),
        doors: s.doors.map(byte),
        hurt: s.hurt.sides.map(byte),
        // where the horses are in their step (2.3 m), and how fast they go
        more: s.hurt.dead as u32 | ((s.rolled / 2.3).rem_euclid(1.0) * 255.9) as u32 * 256 | ((s.speed.abs() * 25.0).min(255.0) as u32) << 16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // what is kept in cache/ comes back as it was, and only for the program that made it
    #[test]
    fn shapes_are_kept() {
        let p = Packed { points: vec![Point { at: [1.0, 2.0, 3.0], n: [4; 4], col: [5; 4], uv: [6; 2], more: [7; 4] }; 3], corners: vec![0, 1, 2], told: vec![Told { wheels: [[1.5; 4]; 4], doors: [[2.5; 4]; 4], helm: [3.5; 4], look: [4.5; 4], size: [5.5; 4] }], models: vec![Model { solid: [[0, 3]; LODS], clear: [0, 0], wide: 2.0, round: [0.3; 2] }] };
        let b = kept(&p, 77);
        let q = unkept(&b, 77).expect("it is the same");
        assert!(kept(&q, 77) == b && q.models[0].wide == 2.0);
        assert!(unkept(&b, 78).is_none() && unkept(&b[..b.len() - 1], 77).is_none() && unkept(&[], 77).is_none());
    }
}
