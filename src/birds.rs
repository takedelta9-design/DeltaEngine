// Birds: the files of library/birds (FORMAT.md there) and what the birds do with them. Every movement is a recorded clip that begins and
// ends in a key pose; a bird strings them together. The root of a clip goes its own way over the ground, so feet do not slide; on top of
// that a flying bird is steered: turned (with a bank added to the clip), raised and lowered.
use crate::pipes::Keeps;
use super::*;
use glam::Quat;

#[path = "fauna.rs"]
pub mod fauna;
#[path = "flock.rs"]
pub mod flock;

const LIB: &str = "library/birds";
const MOST: usize = 96; // birds that are drawn at once
const BONES: usize = 256;

pub struct Clip {
    name: String,
    at: usize,
    n: usize,
    rate: f32,
    to: String,
    go: Vec3, // from the first to the last picture, in the bird's own directions
    turn: f32,
}
impl Clip {
    fn secs(&self) -> f32 {
        (self.n - 1) as f32 / self.rate
    }
}
// the bones of a kind and how they move
pub struct Moves {
    names: Vec<String>,
    parent: Vec<usize>,
    rest: Vec<Vec3>,
    clips: Vec<Clip>,
    data: Vec<u8>,
    beats: f32, // of the wings, a second
}
pub struct Kind {
    pub name: String,
    moves: Moves,
    raw: Option<flock::Raw>, // until the flocks have made their pictures
    alb: wgpu::TextureView,
    nrm: wgpu::TextureView,
    samp: wgpu::Sampler,
    meshes: Vec<(wgpu::Buffer, wgpu::Buffer, u32, f32)>, // points, indices, how many, up to which distance
    bind: Vec<crate::view::Bound>,                          // drawn, and as a shadow in the two near maps
    span: f32,
    speed: f32,
    bank: f32,
    heights: [f32; 2],
    soars: f32,
    grip: f32, // half the thickness of the branch its toes were closed round
    swims: bool,
    hops: bool,
}
pub struct Pose {
    root: Vec3,
    turn: Quat,
    body: Vec3,
    puff: f32,
    q: Vec<Quat>,
}
impl std::ops::Deref for Kind {
    type Target = Moves;
    fn deref(&self) -> &Moves {
        &self.moves
    }
}
// copies of a sheet of feathers, each half as wide. A feather keeps its width as the picture of it shrinks: the cut-out is made a little
// stronger in each step
fn feather_mips(data: Vec<u8>, cut: bool) -> Vec<Vec<u8>> {
    let wide = ((data.len() / 4) as f64).sqrt() as usize;
    let mut lv = box_mips(data, wide, 4);
    if cut {
        for (m, l) in lv.iter_mut().enumerate().skip(1) {
            let k = 1.12f32.powi(m as i32);
            l.chunks_exact_mut(4).for_each(|p| p[3] = (p[3] as f32 * k).min(255.0) as u8);
        }
    }
    lv
}
// the colour feathers shine in, seen straight and along the surface
fn shimmer(name: &str) -> [f32; 8] {
    let js = grove::Species { text: std::fs::read_to_string(format!("{LIB}/{name}/bird.json")).unwrap_or_default() };
    let ir = js.list("iridescence");
    std::array::from_fn(|i| if i % 4 < 3 { ir.get(i / 4 * 3 + i % 4).copied().unwrap_or(0.0) } else { 0.0 })
}
impl Moves {
    fn read(name: &str) -> Option<Moves> {
        Moves::read_in(LIB, "bird.json", name)
    }
    fn read_in(lib: &str, json: &str, name: &str) -> Option<Moves> {
        let get = |f: &str| std::fs::read(format!("{lib}/{name}/{f}")).ok();
        let js = grove::Species { text: String::from_utf8(get(json)?).ok()? };
        let b = get("bones.bin")?;
        let u = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let f = |b: &[u8], o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let n = u(&b, 4) as usize;
        let names = (0..n).map(|i| String::from_utf8_lossy(&b[12 + i * 32..12 + i * 32 + 16]).trim_end_matches('\0').to_string()).collect();
        let parent = (0..n).map(|i| u(&b, 12 + i * 32 + 16) as i32).map(|p| if p < 0 { usize::MAX } else { p as usize }).collect();
        let rest = (0..n).map(|i| Vec3::new(f(&b, 12 + i * 32 + 20), f(&b, 12 + i * 32 + 24), f(&b, 12 + i * 32 + 28))).collect();
        let data = get("clips.bin")?;
        let list = js.text.split_once("\"clips\":").map_or("", |x| x.1);
        let clips = (0..u(&data, 8) as usize)
            .map(|i| {
                let o = 12 + i * 44;
                let name = String::from_utf8_lossy(&data[o..o + 24]).trim_end_matches('\0').to_string();
                let says = list.split_once(&format!("\"name\": \"{name}\"")).map_or("", |x| x.1.split('}').next().unwrap());
                let t = grove::Species { text: says.to_string() };
                let m = t.list("move");
                let to = says.split_once("\"to\": \"").map_or("", |x| x.1.split('"').next().unwrap()).to_string();
                Clip { name, at: u(&data, o + 24) as usize, n: u(&data, o + 28) as usize, rate: f(&data, o + 32), to, go: if m.len() == 3 { Vec3::new(m[0], m[1], m[2]) } else { Vec3::ZERO }, turn: t.list("turn").first().copied().unwrap_or(0.0).to_radians() }
            })
            .collect();
        let beats = js.list("beats_per_second").first().copied().unwrap_or(4.0).max(0.5);
        Some(Moves { names, parent, rest, clips, data, beats })
    }
    fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }
    // the picture at a time of a clip, between two stored ones
    fn pose(&self, c: &Clip, t: f32) -> Pose {
        let f = (t * c.rate).clamp(0.0, (c.n - 1) as f32);
        let i = (f as usize).min(c.n.saturating_sub(2));
        let k = f - i as f32;
        let nb = self.parent.len();
        let step = 48 + 8 * nb;
        let get = |i: usize| -> Pose {
            let b = &self.data[c.at + i * step..c.at + (i + 1) * step];
            let x = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
            let s = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]) as f32 / 32767.0;
            let q = (0..nb).map(|k| { let o = 48 + k * 8; Quat::from_xyzw(s(o), s(o + 2), s(o + 4), s(o + 6)) }).collect();
            Pose { root: Vec3::new(x(0), x(4), x(8)), turn: Quat::from_xyzw(x(12), x(16), x(20), x(24)), body: Vec3::new(x(28), x(32), x(36)), puff: x(40), q }
        };
        let (a, b) = (get(i), get((i + 1).min(c.n - 1)));
        let mid = |a: Quat, b: Quat| (a * (1.0 - k) + b * k).normalize();
        Pose { root: a.root.lerp(b.root, k), turn: mid(a.turn, b.turn), body: a.body.lerp(b.body, k), puff: a.puff + (b.puff - a.puff) * k, q: a.q.iter().zip(&b.q).map(|(a, b)| mid(*a, *b)).collect() }
    }
}
impl Kind {
    // the way down to a place: which landing, and where exactly the feet (or the belly) meet the surface
    fn pad(&self, home: Vec3, seat: Option<perch::Seat>) -> Option<(usize, Vec3)> {
        if let Some(t) = seat {
            return Some((self.clip("landing_perch")?, t.foot + t.rest));
        }
        let (y, wet) = floor(home.x, home.z);
        Some((self.clip(if wet { "landing_water" } else { "landing_ground" })?, Vec3::new(home.x, y, home.z)))
    }
    fn load(gpu: &Gpu, name: &str, pipes: &Pipes, sea: &[wgpu::BindGroupEntry], scene: &wgpu::TextureView, g_buf: &wgpu::Buffer, shared: &[wgpu::BindGroupEntry], suns: &[&wgpu::Buffer; 2], bones: &wgpu::Buffer, insts: &wgpu::Buffer) -> Option<Kind> {
        let f = Files::read(LIB, "bird.json", name)?;
        let near = f.js.list("span").first().copied().unwrap_or(0.0).max(0.3);
        Kind::make(gpu, f, [8.0 * near, 32.0 * near, 1600.0], pipes, sea, scene, g_buf, shared, suns, bones, insts)
    }
    // onto the card. far: up to which distance each of the three meshes is drawn
    fn make(gpu: &Gpu, f: Files, far: [f32; 3], pipes: &Pipes, sea: &[wgpu::BindGroupEntry], scene: &wgpu::TextureView, g_buf: &wgpu::Buffer, shared: &[wgpu::BindGroupEntry], suns: &[&wgpu::Buffer; 2], bones: &wgpu::Buffer, insts: &wgpu::Buffer) -> Option<Kind> {
        let d = &gpu.device;
        let Files { name, js, moves, mesh, mut alb, mut nrm } = f;
        let name = name.as_str();
        let part = |k: &str| grove::Species { text: js.text.split_once(&format!("\"{k}\":")).map_or(String::new(), |x| x.1.to_string()) };
        let one = |k: &str| js.list(k).first().copied().unwrap_or(0.0);
        let u = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let near = one("span").max(0.3);
        let meshes = (0..3)
            .map(|l| {
                let m = &mesh[l];
                let (nv, ni, np) = (u(&m, 4) as usize, u(&m, 8) as usize, u(&m, 12) as usize);
                let v = 16 + np * 32;
                let make = |label, data: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: data, usage });
                Some((make("bird points", &m[v..v + nv * 40], wgpu::BufferUsages::VERTEX), make("bird triangles", &m[v + nv * 40..v + nv * 40 + ni * 4], wgpu::BufferUsages::INDEX), ni as u32, far[l]))
            })
            .collect::<Option<Vec<_>>>()?;
        let tex = |lv: &mut Vec<Vec<u8>>, srgb: bool| -> (wgpu::TextureView, Vec<u8>) {
            let wide = ((lv[0].len() / 4) as f64).sqrt() as u32;
            let t = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("bird"),
                size: wgpu::Extent3d { width: wide, height: wide, depth_or_array_layers: 1 },
                mip_level_count: lv.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if srgb { wgpu::TextureFormat::Bc7RgbaUnormSrgb } else { wgpu::TextureFormat::Bc7RgbaUnorm },
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (m, data) in lv.iter().enumerate() {
                let s = wide >> m;
                let n = s.div_ceil(4);
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                    &crate::tex::bc7(data, s as usize),
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 16), rows_per_image: Some(n) },
                    wgpu::Extent3d { width: n * 4, height: n * 4, depth_or_array_layers: 1 },
                );
            }
            (t.create_view(&Default::default()), lv.swap_remove(2))
        };
        let ((alb, alb2), (nrm, nrm2)) = (tex(&mut alb, true), tex(&mut nrm, false));
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() });
        let ir = shimmer(name);
        let own = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("bird"), contents: bytemuck::cast_slice(&ir), usage: wgpu::BufferUsages::UNIFORM });
        let e = |b: u32, r| wgpu::BindGroupEntry { binding: b, resource: r };
        let mut bind = vec![landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("bird"),
            layout: &pipes.draw.get_bind_group_layout(0),
            entries: &[shared, sea, &[
                e(230, bones.as_entire_binding()),
                e(231, insts.as_entire_binding()),
                e(232, wgpu::BindingResource::TextureView(&alb)),
                e(233, wgpu::BindingResource::TextureView(&nrm)),
                e(234, wgpu::BindingResource::Sampler(&samp)),
                e(235, own.as_entire_binding()),
            ]].concat(),
        })];
        for s in suns {
            bind.push(landmap::bind(d, &wgpu::BindGroupDescriptor {
                label: Some("bird shadow"),
                layout: &pipes.shade.get_bind_group_layout(0),
                entries: &[
                    e(230, bones.as_entire_binding()),
                    e(231, insts.as_entire_binding()),
                    e(232, wgpu::BindingResource::TextureView(&alb)),
                    e(234, wgpu::BindingResource::Sampler(&samp)),
                    e(236, s.as_entire_binding()),
                ],
            }));
        }
        bind.push(landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("bird trail"),
            layout: &pipes.trail.get_bind_group_layout(0),
            entries: &[
                e(0, g_buf.as_entire_binding()),
                e(112, wgpu::BindingResource::TextureView(scene)),
                sea[0].clone(),
                sea[1].clone(),
                e(230, bones.as_entire_binding()),
                e(231, insts.as_entire_binding()),
                e(232, wgpu::BindingResource::TextureView(&alb)),
                e(234, wgpu::BindingResource::Sampler(&samp)),
            ],
        }));
        let fl = part("flight");
        let h = fl.list("height");
        let can = |k: &str| js.text.contains(&format!("\"{k}\": true"));
        Some(Kind {
            raw: Some(flock::Raw { mesh: { let [_, a, b] = mesh; [a, b] }, alb: alb2, nrm: nrm2, shimmer: ir }),
            name: name.into(), moves, alb, nrm, samp, meshes, bind,
            span: near,
            speed: part("speeds").list("glide").first().copied().unwrap_or(10.0).max(4.0),
            bank: fl.list("bank").first().copied().unwrap_or(30.0).to_radians(),
            heights: if h.len() == 2 { [h[0], h[1]] } else { [10.0, 80.0] },
            soars: fl.list("soars").first().copied().unwrap_or(0.0),
            grip: one("perch_radius").max(0.004),
            swims: can("swim"),
            hops: can("hop"),
        })
    }
}

// the files of a kind, read and ready to be sent to the card
struct Files {
    name: String,
    js: grove::Species,
    moves: Moves,
    mesh: [Vec<u8>; 3],
    alb: Vec<Vec<u8>>, // and its smaller copies
    nrm: Vec<Vec<u8>>,
}
impl Files {
    fn read(lib: &str, json: &str, name: &str) -> Option<Files> {
        let get = |f: &str| std::fs::read(format!("{lib}/{name}/{f}")).ok();
        Some(Files {
            name: name.into(),
            js: grove::Species { text: String::from_utf8(get(json)?).ok()? },
            moves: Moves::read_in(lib, json, name)?,
            mesh: [get("lod0.bin")?, get("lod1.bin")?, get("lod2.bin")?],
            alb: feather_mips(get("albedo.rgba")?, true),
            nrm: feather_mips(get("normal.rgba")?, false),
        })
    }
}
#[derive(Clone)]
struct Pipes {
    trail: wgpu::RenderPipeline,
    draw: wgpu::RenderPipeline,
    shade: wgpu::RenderPipeline,
}
// what a bird has in mind
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mind {
    Rest, // on the ground or the water
    Roam, // in the air
    Land, // looking for a place to come down
}
pub struct Bird {
    pub kind: usize,
    pub size: f32,
    pub mind: Mind,
    at: Vec3, // the root at the start of the clip
    yaw: f32,
    clip: usize,
    t: f32,
    bank: f32, // -1 right .. 1 left
    rise: f32, // metres a second the steering adds
    home: Vec3,
    high: f32, // the height over the ground it wants
    until: f32,
    gate: Option<glam::Vec2>, // from which side it comes down: the one with the fewest trees in the way
    out: bool, // it has come too close to its landing place and flies away from it to line up again
    mix: (usize, f32, f32), // the clip it was taken out of, where, and how much of it is left in the pose
    off: Vec3, // what a landing still has to make up for, spread over the clip
    swing: f32, // ... and how far it still has to turn
    face: f32, // the yaw now
    pub seat: Option<perch::Seat>, // the branch it sits on or comes down to
    hold: f32, // how firmly: 0 in the air, 1 sitting
    pub asked: bool, // a branch has been looked for
    seed: u32,
    age: f32,
    pub root: Vec3,
    pub body: Vec3,
    pub fwd: Vec3,
    was: [(Vec<[f32; 8]>, Vec3); 2], // its bones in the frame before of each eye (view.rs), and where they count from
}
impl Bird {
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
}
pub struct Birds {
    pub kinds: Vec<Kind>,
    pub all: Vec<Bird>,
    pub tops: canopy::Tops, // how high the trees reach
    pipes: Pipes,
    bones: wgpu::Buffer,
    insts: wgpu::Buffer,
    suns: [wgpu::Buffer; 2],
    lists: Vec<(usize, usize, std::ops::Range<u32>)>, // kind, mesh, which of the instances
    pub low: bool,                                    // one of them is close enough for its shadow to be seen
    pub flocks: flock::Flocks,
    pub fauna: fauna::Fauna, // whatever walks
}
// the surface a bird can stand or swim on, and whether it is water
pub fn floor(x: f32, z: f32) -> (f32, bool) {
    let (h, w) = land(x, z);
    if w.max(0.0) > h { (w.max(0.0), true) } else { (h, false) }
}

// what a bird that likes to fly `high` takes for the ground: over a wood that is the crowns
fn base(tops: &canopy::Tops, x: f32, z: f32, high: f32) -> f32 {
    floor(x, z).0.max(tops.top(x, z) + 2.0 - 0.6 * high)
}

impl Birds {
    pub fn new(gpu: &Gpu, fmt: wgpu::TextureFormat, depth: Option<wgpu::DepthStencilState>, ms: wgpu::MultisampleState, scene: &wgpu::TextureView, g_buf: &wgpu::Buffer, sea: &[wgpu::BindGroupEntry], shared: &[wgpu::BindGroupEntry]) -> Option<Birds> {
        let mut names: Vec<String> = std::fs::read_dir(LIB)
            .ok()?
            .flatten()
            .filter(|e| ["bird.json", "clips.bin", "lod2.bin", "normal.rgba"].iter().all(|f| e.path().join(f).exists()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        if names.is_empty() {
            return None;
        }
        let d = &gpu.device;
        let (flock_depth, fauna_depth) = (depth.clone(), depth.clone());
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Unorm16x2, 4 => Unorm8x4, 5 => Uint8x4, 6 => Unorm16x4];
        let buffers = [Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })];
        let module = shader(gpu, "bird", concat!(include_str!("searead.wgsl"), "\n", include_str!("treewind.wgsl"), "\n", include_str!("bird.wgsl")));
        let shadow = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("bird shadow"), source: wgpu::ShaderSource::Wgsl(include_str!("birdshade.wgsl").into()) });
        let draw = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("bird"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_bird"), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: depth,
            multisample: ms,
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_bird"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let shade = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("bird shadow"),
            layout: None,
            vertex: wgpu::VertexState { module: &shadow, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &buffers },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &shadow, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        let trail = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("bird trail"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_trail"), compilation_options: Default::default(), buffers: &buffers },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_trail"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba16Float.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let pipes = Pipes { trail, draw, shade };
        let buf = |label, size, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bones = buf("bird bones", (2 * MOST * BONES * 32) as u64, wgpu::BufferUsages::STORAGE);
        let insts = buf("birds", (MOST * 64) as u64, wgpu::BufferUsages::STORAGE);
        let suns = [0, 1].map(|_| buf("bird sun", 64, wgpu::BufferUsages::UNIFORM));
        let mut kinds: Vec<Kind> = names
            .iter()
            .filter_map(|n| {
                let k = Kind::load(gpu, n, &pipes, sea, scene, g_buf, shared, &[&suns[0], &suns[1]], &bones, &insts);
                if k.is_none() {
                    println!("bird {n}: files incomplete, left out");
                }
                k
            })
            .collect();
        println!("birds: {}", kinds.iter().map(|k| format!("{} ({} movements)", k.name, k.clips.len())).collect::<Vec<_>>().join(", "));
        let flocks = flock::Flocks::new(gpu, &mut kinds, fmt, flock_depth, ms, scene, g_buf, shared);
        let fauna = fauna::Fauna::new(gpu, fmt, fauna_depth, ms, scene, g_buf, sea, shared, &pipes);
        Some(Birds { tops: canopy::Tops::none(), kinds, all: vec![], pipes, bones, insts, suns, lists: vec![], low: false, flocks, fauna })
    }
    pub fn kind(&self, name: &str) -> Option<usize> {
        self.kinds.iter().position(|k| k.name == name)
    }
    pub fn swims(&self, kind: usize) -> bool {
        self.kinds[kind].swims
    }
    pub fn span(&self, kind: usize) -> f32 {
        self.kinds[kind].span
    }
    pub fn usual(&self, kind: usize) -> f32 {
        (self.kinds[kind].heights[0] * 0.5 + self.kinds[kind].heights[1] * 0.25).clamp(14.0, 70.0)
    }
    pub fn look(&self, i: usize) -> (Vec3, Vec3, Vec3, Mind) {
        let b = &self.all[i];
        (b.body, b.fwd, b.root, b.mind)
    }
    pub fn doing(&self, i: usize) -> &str {
        &self.kinds[self.all[i].kind].clips[self.all[i].clip].name
    }
    // a bird at rest at a place (or in the air when high > 0)
    pub fn add(&mut self, kind: usize, x: f32, z: f32, yaw: f32, high: f32, seed: u32) -> usize {
        let k = &self.kinds[kind];
        let (y, wet) = floor(x, z);
        let name = if high > 0.0 { "glide" } else if wet { "swim_idle" } else { "stand_idle" };
        let clip = k.clip(name).or(k.clip("stand_idle")).unwrap_or(0);
        let at = Vec3::new(x, y + high.max(0.0), z);
        let usual = k.heights[0] + (k.heights[1] - k.heights[0]) * 0.3;
        let mut b = Bird {
            kind, size: 1.0, mind: if high > 0.0 { Mind::Roam } else { Mind::Rest }, at, yaw, clip, t: 0.0, bank: 0.0, rise: 0.0, home: at,
            high: if high > 0.0 { high } else { usual }, until: 0.0, out: false, gate: None, mix: (0, 0.0, 0.0), off: Vec3::ZERO, swing: 0.0, face: yaw, seat: None, hold: 0.0, asked: false, seed: seed.wrapping_mul(2654435761) | 1, age: 0.0, root: at, body: at, fwd: Vec3::Z, was: Default::default(),
        };
        b.size = 0.95 + 0.10 * b.dice();
        b.t = b.dice() * k.clips[clip].secs() * 0.9;
        b.until = 4.0 + 20.0 * b.dice();
        self.all.push(b);
        self.all.len() - 1
    }
    // it takes its place on a branch, at once or as the place to come down to
    pub fn sit(&mut self, i: usize, seat: perch::Seat, now: bool) {
        let b = &mut self.all[i];
        let k = &self.kinds[b.kind];
        let (Some(clip), Some(_)) = (k.clip("perch_idle"), k.clip("landing_perch")) else { return };
        let at = seat.foot + seat.rest;
        (b.seat, b.home, b.gate, b.asked) = (Some(seat), at, None, true);
        if now {
            (b.clip, b.at, b.root, b.body, b.yaw, b.face, b.mind, b.hold) = (clip, at, at, at, seat.face, seat.face, Mind::Rest, 1.0);
        }
    }
    // how far its feet are from the branch it sits on
    pub fn gap(&self, i: usize) -> Option<Vec3> {
        let b = &self.all[i];
        b.seat.filter(|_| b.hold >= 1.0).map(|t| b.root - (t.foot + t.rest))
    }
    pub fn home_of(&self, i: usize) -> glam::Vec2 {
        glam::Vec2::new(self.all[i].home.x, self.all[i].home.z)
    }
    // span and the thickness its toes close round, if it is one that sits on branches
    pub fn grip(&self, kind: usize) -> Option<(f32, f32)> {
        let k = &self.kinds[kind];
        k.clip("landing_perch").map(|_| (k.span, k.grip))
    }
    // for a film: what it shall do from now on, until it is told something else
    pub fn tell(&mut self, i: usize, mind: Mind, high: f32, home: glam::Vec2) {
        let b = &mut self.all[i];
        (b.mind, b.high, b.home) = (mind, high, Vec3::new(home.x, 0.0, home.y));
        b.until = 1.0e9;
    }
    // someone comes close: up and away
    pub fn scare(&mut self, p: Vec3) {
        for b in &mut self.all {
            let k = &self.kinds[b.kind];
            if b.mind == Mind::Rest && b.body.distance(p) < 5.0 + 5.0 * k.span {
                b.mind = Mind::Roam;
                b.until = 25.0 + 20.0 * b.dice();
                // not when it has finished preening: now
                let c = &k.clips[b.clip];
                let off = match c.to.as_str() {
                    "stand" => "takeoff_ground",
                    "perch" => "takeoff_perch",
                    "swim" => "takeoff_water",
                    _ => "",
                };
                let still = c.go.length() < 0.01 && c.name.contains('_') && !c.name.starts_with("takeoff") && !c.name.starts_with("landing");
                if let (true, Some(to)) = (still, k.clip(off)) {
                    b.mix = (b.clip, b.t, 1.0);
                    (b.clip, b.t) = (to, 0.0);
                }
            }
        }
    }
    // places count from somewhere else now (world.rs)
    pub fn recentre(&mut self, by: Vec3) {
        self.flocks.recentre(by);
        self.fauna.recentre(by);
        for b in &mut self.all {
            for p in [&mut b.at, &mut b.home, &mut b.root, &mut b.body] {
                *p += by;
            }
            b.was.iter_mut().for_each(|w| w.1 += by);
            if let Some(s) = &mut b.seat {
                s.foot += by;
            }
        }
    }
    pub fn leave(&mut self, eye: Vec3, far: f32) {
        self.all.retain(|b| b.body.distance(eye) < far);
    }
    // what comes after the clip that has just ended
    fn next(&mut self, i: usize) -> usize {
        let b = &mut self.all[i];
        let k = &self.kinds[b.kind];
        let r = b.dice();
        let to = k.clips[b.clip].to.as_str();
        let up = b.at.y - if b.mind == Mind::Roam { base(&self.tops, b.at.x, b.at.z, b.high) } else { floor(b.at.x, b.at.z).0 };
        let pick = |names: &[&str]| names.iter().find_map(|n| k.clip(n));
        // two metres on the ground turns into water, or the water into ground, or a house stands there: no further on foot or swimming
        // (one that is inside a house already may walk out of it)
        let house = |p: Vec3| crate::towns::out_whole(glam::Vec2::new(p.x, p.z), b.at.y, 0.2, 0.4, 0.1) != glam::Vec2::ZERO;
        let on = b.at + Quat::from_rotation_y(b.yaw) * Vec3::Z * 2.0;
        let edge = floor(on.x, on.z).1 != floor(b.at.x, b.at.z).1 || house(on) && !house(b.at);
        let go = match (to, b.mind) {
            ("stand", Mind::Rest) => match r {
                r if r < 0.45 => pick(&["stand_idle"]),
                r if r < 0.58 => pick(&["stand_preen"]),
                r if r < 0.66 => pick(&["stand_ruffle"]),
                r if r < 0.74 => pick(&["stand_call"]),
                _ if edge => pick(&["stand_idle"]),
                _ if k.hops => pick(&["hop_start", "walk_start"]),
                _ => pick(&["walk_start", "hop_start"]),
            },
            ("stand", _) => pick(&["takeoff_ground"]),
            ("perch", Mind::Rest) => match r {
                r if r < 0.66 => pick(&["perch_idle"]),
                r if r < 0.84 => pick(&["perch_preen", "perch_idle"]),
                _ => pick(&["perch_ruffle", "perch_idle"]),
            },
            ("perch", _) => pick(&["takeoff_perch", "takeoff_ground"]),
            ("walk", m) => if m != Mind::Rest || r < 0.22 || edge { pick(&["walk_stop"]) } else { pick(&["walk"]) },
            ("hop", m) => if m != Mind::Rest || r < 0.22 || edge { pick(&["hop_stop"]) } else { pick(&["hop"]) },
            ("swim", Mind::Rest) => if r < 0.6 || edge { pick(&["swim_idle"]) } else { pick(&["swim_start", "swim_idle"]) },
            ("swim", _) => pick(&["takeoff_water"]),
            ("swimming", m) => if m != Mind::Rest || r < 0.2 || edge { pick(&["swim_stop"]) } else { pick(&["swim"]) },
            ("flap", Mind::Land) if up > 3.0 => pick(&["flap_to_glide"]),
            ("flap", Mind::Roam) if up > b.high * 0.92 && r < 0.35 + 0.6 * k.soars => pick(&["flap_to_glide"]),
            ("flap", _) => pick(&["flap"]),
            ("glide", Mind::Roam) if up < b.high * 0.75 && k.soars < 0.5 || up < b.high * 0.35 => pick(&["glide_to_flap"]),
            ("glide", Mind::Roam) if k.soars > 0.4 && up > 25.0 && r < 0.5 => pick(&[if b.seed & 256 == 0 { "glide_to_soar_left" } else { "glide_to_soar_right" }, "glide"]),
            ("glide", Mind::Roam) if k.soars < 0.4 && r < 0.6 => pick(&["glide_to_flap"]),
            ("glide", _) => pick(&["glide"]),
            ("soar_left", m) => if m != Mind::Roam || r < 0.12 { pick(&["soar_left_to_glide"]) } else { pick(&["soar_left"]) },
            ("soar_right", m) => if m != Mind::Roam || r < 0.12 { pick(&["soar_right_to_glide"]) } else { pick(&["soar_right"]) },
            ("dive", _) => pick(&["dive_to_glide"]),
            _ => None,
        };
        go.or(pick(&["stand_idle"])).unwrap_or(0)
    }
    pub fn step(&mut self, dt: f32) {
        for i in 0..self.all.len() {
            {
                let b = &mut self.all[i];
                b.age += dt;
                b.until -= dt;
                if b.until < 0.0 {
                    let r = b.dice();
                    let k = &self.kinds[b.kind];
                    (b.mind, b.until) = match b.mind {
                        Mind::Rest => (Mind::Roam, 30.0 + 60.0 * r),
                        _ => (Mind::Land, 1.0e7),
                    };
                    b.high = k.heights[0] + (k.heights[1] - k.heights[0]) * 0.5 * r;
                }
            }
            let mut left = dt;
            self.all[i].mix.2 = (self.all[i].mix.2 - dt / 0.35).max(0.0);
            for _ in 0..4 {
                let b = &self.all[i];
                let c = &self.kinds[b.kind].clips[b.clip];
                if b.t + left < c.secs() {
                    break;
                }
                left -= c.secs() - b.t;
                let (go, turn) = (c.go, c.turn);
                let b = &mut self.all[i];
                b.at += Quat::from_rotation_y(b.yaw + b.swing) * go + b.off;
                b.off = Vec3::ZERO;
                b.yaw += turn + b.swing;
                b.swing = 0.0;
                b.t = 0.0;
                let c = self.next(i);
                self.all[i].clip = c;
            }
            let b = &mut self.all[i];
            let k = &self.kinds[b.kind];
            let c = &k.clips[b.clip];
            b.t += left;
            let p = k.pose(c, b.t);
            let share = { let u = (b.t / c.secs()).min(1.0); u * u * (3.0 - 2.0 * u) };
            let root = b.at + Quat::from_rotation_y(b.yaw + b.swing * share) * p.root + b.off * share;
            let air = matches!(c.name.as_str(), "flap" | "glide" | "flap_to_glide" | "glide_to_flap" | "soar_left" | "soar_right");
            let circling = c.name.starts_with("soar");
            let (mut want, mut climb) = (0.0, 0.0);
            let mut land_now = None;
            if air {
                let fwd = Quat::from_rotation_y(b.yaw) * Vec3::Z;
                let to = glam::Vec2::new(b.home.x - root.x, b.home.z - root.z);
                let way = to.x.atan2(to.y);
                // the highest ground it is about to cross
                let near = (0..7).map(|q| { let p = root + fwd * (q as f32 * k.speed * 0.8); base(&self.tops, p.x, p.z, b.high) }).fold(f32::MIN, f32::max);
                let crown = (0..4).map(|q| { let p = root + fwd * (q as f32 * k.speed * 0.6); self.tops.top(p.x, p.z) }).fold(f32::MIN, f32::max);
                if b.mind != Mind::Land {
                    b.out = false;
                    b.gate = None;
                }
                if b.mind == Mind::Land {
                    // not down into a house: beside it (a branch is where it is)
                    if b.gate.is_none() && b.seat.is_none() {
                        let at = glam::Vec2::new(b.home.x, b.home.z);
                        let by = crate::towns::out_whole(at, floor(at.x, at.y).0, 0.5 + 0.5 * k.span, 0.5, 0.2);
                        b.home += Vec3::new(by.x, 0.0, by.y);
                    }
                    // in a straight line to where the landing can begin, sinking on the way. Too close or beside it: out again, and once more
                    if let Some((l, pad)) = k.pad(b.home, b.seat) {
                        let go = k.clips[l].go;
                        let d = to.length();
                        let begin = d - go.z;
                        let off_line = turn_to(b.yaw, way).abs();
                        // how wide it turns: a point inside that circle it would go round for ever
                        let wide = k.speed * k.speed / (9.81 * k.bank.tan());
                        let room = 40.0 + 3.0 * k.speed + 1.5 * wide;
                        let home = glam::Vec2::new(b.home.x, b.home.z);
                        let gate = *b.gate.get_or_insert_with(|| {
                            if let Some(t) = b.seat {
                                return -glam::Vec2::new(t.face.sin(), t.face.cos());
                            }
                            let bad = |a: f32| {
                                let dir = glam::Vec2::new(a.sin(), a.cos());
                                let mut n = 0.6 * (dir.dot(to.normalize_or_zero()) + 1.0);
                                for s in 1..(room / 6.0) as i32 {
                                    let (s, w) = (s as f32 * 6.0, glam::Vec2::new(dir.y, -dir.x) * k.span * 0.5);
                                    let h = pad.y + (s - go.z).max(0.0) * 0.28 + 0.1 * s.min(go.z);
                                    for p in [home + dir * s + w, home + dir * s - w] {
                                        n += (self.tops.top(p.x, p.y).max(floor(p.x, p.y).0) + 0.5 - h).clamp(0.0, 12.0);
                                    }
                                }
                                n
                            };
                            let a = (0..24).map(|i| i as f32 * 0.2618).min_by(|a, b| bad(*a).total_cmp(&bad(*b))).unwrap();
                            glam::Vec2::new(a.sin(), a.cos())
                        });
                        let start = home + gate * (room * 1.1 + wide);
                        let to_start = start - glam::Vec2::new(root.x, root.z);
                        // in line with the way down, whether from its start or farther out
                        let lined = (-to.normalize_or_zero()).dot(gate) > 0.96 && d > room * 0.7;
                        if !b.out && !lined && begin > 2.5 * k.speed && (-to.normalize_or_zero()).dot(gate) < 0.80 {
                            b.out = true;
                        }
                        if !b.out && (begin < -4.0 - k.span || begin < 1.2 * k.speed && off_line > 0.6) {
                            b.out = true;
                        }
                        if b.out && (lined || to_start.length() < (0.25 * room).max(1.5 * wide)) {
                            b.out = false;
                        }
                        if b.out {
                            want = turn_to(b.yaw, to_start.x.atan2(to_start.y));
                            climb = (((pad.y + room * 0.36).max(crown + 2.0) - root.y) * 0.4).clamp(-3.0, 3.5);
                        } else {
                            // onto the line of the way down first, then along it: a branch is met squarely
                            let along = (-to).dot(gate);
                            let aim = home + gate * (along - 1.6 * k.speed - 4.0).max(0.0) - glam::Vec2::new(root.x, root.z);
                            want = turn_to(b.yaw, aim.x.atan2(aim.y));
                            climb = ((pad.y - go.y + begin.max(0.0) * 0.28 - root.y) * 1.1 - if begin > 0.0 && off_line < 0.5 { 0.28 * k.speed - 0.8 } else { 0.0 }).clamp(-6.0, 3.0);
                            // now: the rest of the way is the landing itself. What it misses by is made up on the way down
                            let fwd = Quat::from_rotation_y(b.seat.map_or(b.yaw, |t| t.face)) * go;
                            let miss = pad - (root + fwd);
                            let side = glam::Vec2::new(miss.x, miss.z).length();
                            if c.name == "glide" && begin < 0.5 && side < 5.0 + 2.0 * k.span && miss.y.abs() < 1.5 + k.span {
                                land_now = Some((l, miss));
                            }
                        }
                    }
                } else {
                    let above = near + b.high - root.y;
                    climb = if circling { (above * 0.15).clamp(0.2, 2.2) + 0.9 } else if c.name == "flap" { (above * 0.4).clamp(-2.0, 3.2) } else { (above * 0.2).clamp(-1.0, 0.8) };
                    if near + 4.0 > root.y || crown + 1.0 > root.y {
                        climb = climb.max(4.0);
                    }
                    // round and round its home, never over the same spot twice
                    let round = (b.age * 0.07 + (b.seed & 1023) as f32).sin() * 0.9 + 1.25;
                    want = turn_to(b.yaw, way + round * if b.seed & 512 == 0 { 1.0 } else { -1.0 } * (90.0 / to.length().max(30.0)).min(1.0));
                }
            }
            let bank = if air && !circling { (want * 1.4).clamp(-1.0, 1.0) } else { 0.0 };
            b.bank += (bank - b.bank) * (1.0 - (-dt * 1.8).exp());
            b.rise += (climb - b.rise) * (1.0 - (-dt * 1.2).exp());
            let mut now = root;
            if air {
                b.yaw += 9.81 * (k.bank * b.bank).tan() / k.speed * dt;
                now.y += b.rise * dt;
            }
            b.at = now - Quat::from_rotation_y(b.yaw + b.swing * share) * p.root - b.off * share;
            let mut face = b.yaw + b.swing * share;
            if let Some((l, miss)) = land_now {
                b.mix = (b.clip, b.t, 1.0);
                b.clip = l;
                b.t = 0.0;
                b.off = miss - (now - root); // it has sunk a little since that was measured
                b.swing = b.seat.map_or(0.0, |t| turn_to(b.yaw, t.face));
                face = b.yaw;
                b.at = now - Quat::from_rotation_y(b.yaw) * k.pose(&k.clips[l], 0.0).root;
                b.mind = Mind::Rest;
                b.until = if b.until > 1.0e8 { 1.0e9 } else { 15.0 + 50.0 * b.dice() };
            }
            if !air && matches!(c.to.as_str(), "stand" | "walk" | "hop") && !c.name.starts_with("landing") && !c.name.starts_with("takeoff") {
                // the ground is not as level as the one the steps were recorded on
                now.y = floor(now.x, now.z).0;
                b.at.y = now.y - p.root.y;
            }
            b.root = now;
            b.face = face;
            b.fwd = Quat::from_rotation_y(face) * p.turn * Vec3::Z;
            b.body = now + Quat::from_rotation_y(face) * p.turn * p.body;
            // it takes over the swaying of the branch as its feet close, and leaves it as they open
            let c = &k.clips[b.clip];
            let sits = c.name.starts_with("perch") || c.name == "landing_perch" && b.t > c.secs() - 1.2 || c.name == "takeoff_perch" && b.t < 0.3;
            b.hold = (b.hold + dt * if sits { 1.4 } else { -2.5 }).clamp(0.0, 1.0);
            if b.mind == Mind::Roam && b.hold <= 0.0 && air {
                (b.seat, b.asked) = (None, false);
            }
        }
    }
    // the bones of those near enough to be seen
    // from: the place the shaders count the bones from, see frame_with_npcs
    pub fn prepare(&mut self, q: &wgpu::Queue, cam: &Cam, from: Vec3) {
        self.fauna.prepare(q, cam, from);
        self.lists.clear();
        let mut seen: Vec<(usize, usize, usize)> = self
            .all
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let v = b.body - cam.pos;
                let d = v.length();
                let l = self.kinds[b.kind].meshes.iter().position(|m| d < m.3)?;
                (d < 6.0 || v.dot(cam.fwd) > -2.0).then_some((b.kind, l, i))
            })
            .collect();
        seen.sort();
        seen.truncate(MOST);
        self.low = seen.iter().any(|s| { let b = &self.all[s.2]; (b.body - cam.pos).length() < 60.0 && b.body.y - floor(b.body.x, b.body.z).0 < 25.0 }) || self.fauna.low;
        let mut bones = vec![[0.0f32; 8]; seen.len() * BONES];
        let mut before = bones.clone();
        let mut insts = vec![[0.0f32; 16]; seen.len()];
        for (n, (kind, _, i)) in seen.iter().enumerate() {
            let (k, b) = (&self.kinds[*kind], &mut self.all[*i]);
            let mut p = k.pose(&k.clips[b.clip], b.t);
            if b.mix.2 > 0.0 {
                let w = { let u = b.mix.2; u * u * (3.0 - 2.0 * u) };
                let a = k.pose(&k.clips[b.mix.0], b.mix.1);
                let mid = |x: Quat, y: Quat| x.lerp(y, w);
                (p.turn, p.body, p.puff) = (mid(p.turn, a.turn), p.body.lerp(a.body, w), p.puff + (a.puff - p.puff) * w);
                for (q, a) in p.q.iter_mut().zip(&a.q) {
                    *q = mid(*q, *a);
                }
            }
            if b.bank.abs() > 0.01 {
                if let Some(c) = k.clip(if b.bank > 0.0 { "turn_left" } else { "turn_right" }) {
                    let c = &k.clips[c];
                    let a = k.pose(c, c.secs() * b.bank.abs());
                    for (q, a) in p.q.iter_mut().zip(&a.q) {
                        *q = (*q * *a).normalize();
                    }
                }
            }
            let turn = (Quat::from_rotation_y(b.face) * p.turn).normalize();
            let nb = k.parent.len();
            let (mut qs, mut ps) = (vec![turn; nb], vec![b.root - from; nb]);
            for j in 1..nb {
                let a = k.parent[j];
                qs[j] = (qs[a] * p.q[j]).normalize();
                ps[j] = ps[a] + qs[a] * (if j == 1 { p.body } else { k.rest[j] - k.rest[a] }) * b.size;
            }
            for j in 0..nb.min(BONES) {
                let t = ps[j] - qs[j] * k.rest[j] * b.size;
                bones[n * BONES + j] = [qs[j].x, qs[j].y, qs[j].z, qs[j].w, t.x, t.y, t.z, 0.0];
            }
            let mine = n * BONES..n * BONES + nb.min(BONES);
            let now = bones[mine.clone()].to_vec();
            // seen for the first time, or put somewhere else: it has no way behind it
            let was = &mut b.was[crate::view::place()];
            let step = was.1 - from;
            let same = was.0.len() == now.len() && (0..3).all(|k| (was.0[0][4 + k] + step[k] - now[0][4 + k]).abs() < 2.0);
            if same {
                for (o, w) in before[mine].iter_mut().zip(&was.0) {
                    *o = [w[0], w[1], w[2], w[3], w[4] + step.x, w[5] + step.y, w[6] + step.z, 0.0];
                }
            } else {
                before[mine].copy_from_slice(&now);
            }
            *was = (now, from);
            let (y, wet) = floor(b.body.x, b.body.z);
            let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
            let ride = if wet && y < 1.0 { s(0.05, 3.0, y - land(b.body.x, b.body.z).0) * (1.0 - s(0.2, 2.5, b.root.y - y)) } else { 0.0 };
            let o = world::org().as_vec2();
            let t = b.seat.map_or([0.0; 8], |t| [t.foot.x + o.x, t.foot.y, t.foot.z + o.y, b.hold, t.rest.x, t.rest.y, t.rest.z, t.mid]);
            insts[n] = std::array::from_fn(|i| if i < 8 { [(n * BONES) as f32, b.size, p.puff, y, b.body.x + o.x, b.body.y, b.body.z + o.y, ride][i] } else { t[i - 8] });
        }
        if !seen.is_empty() {
            q.write_buffer(&self.bones, 0, bytemuck::cast_slice(&bones));
            q.write_buffer(&self.bones, (MOST * BONES * 32) as u64, bytemuck::cast_slice(&before));
            q.write_buffer(&self.insts, 0, bytemuck::cast_slice(&insts));
        }
        let mut i = 0;
        while i < seen.len() {
            let mut j = i;
            while j < seen.len() && (seen[j].0, seen[j].1) == (seen[i].0, seen[i].1) {
                j += 1;
            }
            self.lists.push((seen[i].0, seen[i].1, i as u32..j as u32));
            i = j;
        }
    }
    fn show(&self, p: &mut wgpu::RenderPass, which: usize) {
        for (k, l, r) in &self.lists {
            let k = &self.kinds[*k];
            let m = &k.meshes[if which == 1 || which == 2 { (*l).max(1) } else { *l }];
            p.set_bind_group(0, &k.bind[which], &[]);
            p.set_vertex_buffer(0, m.0.slice(..));
            p.set_index_buffer(m.1.slice(..), wgpu::IndexFormat::Uint32);
            p.draw_indexed(0..m.2, 0, r.clone());
        }
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass) {
        if !self.lists.is_empty() {
            p.set_pipeline(&self.pipes.draw);
            self.show(p, 0);
        }
        self.fauna.draw(p);
        self.flocks.show(p, &self.kinds, false);
    }
    // the flocks, once a frame before anything is drawn. from: as in prepare
    pub fn flock(&mut self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, from: Vec3) {
        self.flocks.prepare(q, e, &self.kinds, from);
    }
    // see flock.rs
    pub fn flocks_step(&mut self, eye: Vec3, fwd: Vec3, threat: Vec3, day: bool, fit: &dyn Fn(&str, f32, f32) -> f32, dt: f32) {
        self.flocks.step(&self.kinds, &self.tops, eye, fwd, threat, day, fit, dt);
    }
    pub fn flock_add(&mut self, kind: usize, many: Option<usize>, at: glam::Vec2) -> usize {
        self.flocks.add(&self.kinds, &self.tops, kind, many, at, false)
    }
    // how far each pixel of them has moved, for the smoothing over time
    pub fn trail(&self, e: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        if self.lists.is_empty() && self.flocks.many().0 == 0 && self.fauna.many() == 0 {
            return;
        }
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bird trail"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipes.trail);
        self.show(&mut p, 3);
        self.fauna.trail(&mut p);
        self.flocks.show(&mut p, &self.kinds, true);
    }
    // into a near map of the sun
    pub fn cast(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, k: usize, m: Mat4) {
        self.fauna.cast(q, e, view, k, m);
        if self.lists.is_empty() {
            return;
        }
        q.write_buffer(&self.suns[k], 0, bytemuck::cast_slice(&m.to_cols_array()));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bird shadows"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.pipes.shade);
        self.show(&mut p, k + 1);
    }
}
fn turn_to(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
