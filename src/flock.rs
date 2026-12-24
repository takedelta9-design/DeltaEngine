// Flocks of birds. Only their leaders are simulated here; the graphics card places every other bird from the leader's way (flock.wgsl) and
// draws the near ones as meshes with ready-made poses, the rest as pictures. The pictures are made here when the game loads: the bird seen
// from 64 sides in eight moments of a wing beat and gliding.
use super::*;
use std::collections::VecDeque;

pub const MOST_BIRDS: usize = 131072;
const MOST_FLOCKS: usize = 96;
const WILD: usize = 14; // flocks that are about on their own
const WAY: usize = 32;
const DT: f32 = 0.5;
const POSES: usize = 16;
const SIDES: usize = 8;
const CELL: usize = 32;
const LAYERS: usize = 9;
const SHEET: usize = SIDES * CELL;

// what is kept of a kind's files until its poses and pictures are made
pub(super) struct Raw {
    pub mesh: [Vec<u8>; 2],
    pub alb: Vec<u8>, // 512 x 512
    pub nrm: Vec<u8>,
    pub shimmer: [f32; 8],
}
const RAW: usize = 512;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Style {
    Cloud = 0,
    Wedge = 1,
    Loose = 2,
    Circle = 3,
}
// how a kind flocks: style, fewest and most, metres for each bird, height over the crowns, metres a second
fn ways(name: &str, r: f32) -> (Style, f32, f32, f32, [f32; 2], f32) {
    use Style::*;
    match name {
        "barn_swallow" => (Cloud, 250.0, 3500.0, 1.3, [14.0, 70.0], 10.0),
        "robin" => (Cloud, 40.0, 500.0, 1.0, [8.0, 40.0], 8.0),
        "herring_gull" => (Loose, 20.0, 260.0, 5.0, [10.0, 60.0], 10.5),
        "raven" => (Loose, 15.0, 300.0, 4.5, [12.0, 80.0], 12.0),
        "scarlet_macaw" => (Loose, 8.0, 70.0, 3.6, [8.0, 35.0], 14.0),
        "barn_owl" => (Loose, 2.0, 6.0, 9.0, [6.0, 14.0], 7.0),
        "mallard" => (Wedge, 9.0, 120.0, 2.2, [25.0, 110.0], 18.0),
        "grey_heron" => (Wedge, 4.0, 18.0, 3.6, [30.0, 120.0], 10.0),
        "white_stork" if r < 0.5 => (Wedge, 11.0, 90.0, 3.8, [60.0, 240.0], 12.0),
        "white_stork" => (Circle, 20.0, 220.0, 5.0, [50.0, 160.0], 10.5),
        "golden_eagle" => (Circle, 2.0, 7.0, 16.0, [90.0, 260.0], 12.0),
        _ => (Loose, 10.0, 60.0, 4.0, [20.0, 80.0], 11.0),
    }
}
struct Flock {
    kind: usize,
    many: usize,
    style: Style,
    room: f32,
    half: Vec3, // of what it takes up: to the side, up, forward
    speed: f32,
    high: f32,
    highs: [f32; 2],
    way: VecDeque<(Vec3, f32)>, // of the leader, the newest first, and how high the ground or the crowns are there
    lead: f32,                  // seconds the newest point lies ahead of now
    clock: f32,
    yaw: f32,
    rate: f32,
    climb: f32,
    home: glam::Vec2,
    goal: glam::Vec2,
    until: f32,
    life: f32,
    seed: u32,
    wild: bool,
}
fn turn_by(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}
// the ground, the water or the crowns of the trees; where the crowns are not known, a wood of usual height
fn under(tops: &canopy::Tops, x: f32, z: f32) -> f32 {
    let (y, wet) = floor(x, z);
    let t = tops.top(x, z);
    if t > -1.0e8 { y.max(t) } else if wet { y } else { y + 14.0 }
}
impl Flock {
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    fn new(kind: usize, bank: f32, name: &str, many: Option<usize>, at: glam::Vec2, yaw: f32, seed: u32, tops: &canopy::Tops, wild: bool) -> Flock {
        let mut o = Flock {
            kind, many: 0, style: Style::Loose, room: 1.0, half: Vec3::ONE, speed: 10.0, high: 30.0, highs: [30.0; 2], way: VecDeque::new(), lead: DT * 2.0, clock: 0.0, yaw, rate: 0.0, climb: 0.0,
            home: at, goal: at, until: 0.0, life: 0.0, seed: seed.wrapping_mul(2654435761) | 1, wild,
        };
        let r = o.dice();
        let (style, few, most, room, high, speed) = ways(name, r);
        // small ones are more common than large ones
        let n = { let u = o.dice(); few * (most / few).powf(u * u) };
        (o.style, o.room, o.speed) = (style, room, speed);
        o.many = many.unwrap_or(n as usize).clamp(1, MOST_BIRDS);
        o.highs = high;
        o.high = high[0] + (high[1] - high[0]) * o.dice();
        let n = o.many as f32;
        o.half = match style {
            Style::Cloud => { let r = room * (n * 0.24).cbrt(); Vec3::new(r * 1.35, r * 0.7, r * 1.35) }
            Style::Loose => { let r = room * (n * 0.24).cbrt(); Vec3::new(r * 1.5, r * 0.45, r * 1.6) }
            Style::Wedge => { let g = (n / 41.0).ceil() - 1.0; Vec3::new(room * 10.0 * g.sqrt(), room * (2.0 + 1.5 * g.sqrt()), room * 7.0 * g) }
            Style::Circle => Vec3::new((speed * speed / (9.81 * bank.tan())).max(18.0) * 1.5, (room * n * 0.12).clamp(3.0, 70.0), 0.0),
        };
        // the way behind the leader is kept for so long only: what would not fit is wider instead
        let long = if style == Style::Wedge { (5.5 * speed - 7.5 * room).max(5.0) } else { 4.0 * speed };
        if o.half.z > long {
            o.half.x *= (o.half.z / long).sqrt();
            o.half.y *= (o.half.z / long).powf(0.25);
            o.half.z = long;
            o.half.x = o.half.x.min(30.0 * speed);
        }
        o.life = 150.0 + 250.0 * o.dice();
        o.clock = 400.0 * o.dice();
        // the way it has come: the leader starts far enough back to end up here
        let pace = o.pace();
        let back = at - glam::Vec2::new(yaw.sin(), yaw.cos()) * pace * DT * WAY as f32;
        let y = under(tops, back.x, back.y) + o.high + o.half.y;
        o.way.push_front((Vec3::new(back.x, y, back.y), y - o.high - o.half.y));
        o.goal = at;
        o.until = 30.0;
        for _ in 0..WAY + 2 {
            o.walk(tops, None);
        }
        o.until = 0.0;
        o
    }
    fn pace(&self) -> f32 {
        if self.style == Style::Circle { 1.4 } else { self.speed }
    }
    fn at(&self) -> Vec3 {
        self.way[2.min(self.way.len() - 1)].0
    }
    // the leader half a second further on. eye: what wild ones stay around, and when they leave it
    fn walk(&mut self, tops: &canopy::Tops, eye: Option<Vec3>) {
        let p = self.way[0].0;
        let pace = self.pace();
        let here = glam::Vec2::new(p.x, p.z);
        self.until -= DT;
        if let Some(eye) = eye {
            if self.until < 0.0 || here.distance(self.goal) < 25.0 {
                let (a, d) = (self.dice() * std::f32::consts::TAU, self.dice());
                let to = glam::Vec2::new(a.sin(), a.cos());
                let eye = glam::Vec2::new(eye.x, eye.z);
                (self.goal, self.until) = if self.wild && self.life < 0.0 {
                    (here + (here - eye).normalize_or(to) * 5000.0, 1.0e6) // on its way somewhere else
                } else if self.style == Style::Cloud {
                    if self.wild && self.dice() < 0.12 {
                        self.home = eye + to * (150.0 + 450.0 * d);
                    }
                    (self.home + to * (30.0 + 130.0 * d), 4.0 + 6.0 * self.dice()) // round and round over one place
                } else if self.style == Style::Circle {
                    (self.home + to * 60.0 * d, 30.0)
                } else {
                    let far = if self.wild { 250.0 + 650.0 * d } else { 60.0 + 300.0 * d };
                    (eye + to * far, 20.0 + 30.0 * self.dice())
                };
                if self.dice() < 0.4 {
                    self.high = self.highs[0] + (self.highs[1] - self.highs[0]) * self.dice();
                }
            }
        }
        let to = self.goal - here;
        let most = 9.81 * 0.65 / pace.max(6.0) * if self.style == Style::Cloud { 1.3 } else { 0.6 };
        // those on the outside of a turn have to keep up
        let most = if self.style == Style::Circle { most } else { most.min(pace * if self.style == Style::Cloud { 0.5 } else { 0.4 } / self.half.x.max(1.0)) };
        let want = (turn_by(self.yaw, to.x.atan2(to.y)) * 0.6).clamp(-most, most);
        self.rate += (want - self.rate) * 0.3;
        self.yaw += self.rate * DT;
        let fwd = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let side = Vec3::new(fwd.z, 0.0, -fwd.x) * self.half.x.min(40.0);
        let mut q = p + fwd * pace * DT;
        // the highest ground and crowns it is about to cross, and those right here
        let ahead = (0..6).map(|i| { let a = q + fwd * (i as f32 * pace.max(6.0) * 1.4) + side * [0.0, 0.9, -0.9, 0.0, 0.5, -0.5][i]; under(tops, a.x, a.z) }).fold(f32::MIN, f32::max);
        let here = under(tops, q.x, q.z);
        let want = ahead + self.high + self.half.y;
        let up = if p.y < ahead + self.half.y + 4.0 { 7.0 } else { 3.0 };
        self.climb += (((want - p.y) * 0.22).clamp(-2.2, up) - self.climb) * 0.35;
        q.y += self.climb * DT;
        self.way.push_front((q, here));
        self.way.truncate(WAY);
    }
}
// points and pictures of a kind on the graphics card
struct Look {
    many: [u32; 2], // indices of the two meshes
    draw: [crate::view::Bound; 2],
    trail: [crate::view::Bound; 2],
    far: crate::view::Bound,
    far_trail: crate::view::Bound,
    beats: f32,
}
pub struct Flocks {
    flocks: Vec<Flock>,
    looks: Vec<Look>,
    compute: wgpu::ComputePipeline,
    bg: crate::view::Bound,
    draw: wgpu::RenderPipeline,
    trail: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    far_trail: wgpu::RenderPipeline,
    b_flocks: wgpu::Buffer,
    b_jobs: wgpu::Buffer,
    b_args: wgpu::Buffer,
    b_own: wgpu::Buffer,
    b_fall: wgpu::Buffer,
    owns: Vec<[f32; 12]>,
    dirty: bool,
    work: u32,
    dt: f32,
    next: f32,
    seed: u32,
    pub wild: bool, // flocks come and go on their own
    threat: Vec3,
}
const OWN: u64 = 256;

impl Flocks {
    pub(super) fn new(gpu: &Gpu, kinds: &mut [Kind], fmt: wgpu::TextureFormat, depth: Option<wgpu::DepthStencilState>, ms: wgpu::MultisampleState, scene: &wgpu::TextureView, g_buf: &wgpu::Buffer, shared: &[wgpu::BindGroupEntry]) -> Flocks {
        let t0 = Instant::now();
        let d = &gpu.device;
        let raws: Vec<Raw> = kinds.iter_mut().map(|k| k.raw.take().unwrap()).collect();
        let made = make(&kinds.iter().map(|k| &k.moves).collect::<Vec<_>>(), &raws);
        let module = shader(gpu, "flocks", include_str!("flock.wgsl"));
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Snorm8x4, 3 => Unorm16x2, 4 => Unorm8x4];
        let points = [Some(wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs[1..] })];
        let pipe = |label, vs, fs, mesh: bool, trail: bool| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: if mesh { &points } else { &[] } },
                primitive: if mesh { wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() } } else { wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() } },
                depth_stencil: if trail { None } else { depth.clone() },
                multisample: if trail { Default::default() } else { ms },
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(if trail { wgpu::TextureFormat::Rgba16Float } else { fmt }.into())] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let draw = pipe("flock", "vs_flock", "fs_flock", true, false);
        let trail = pipe("flock trail", "vs_flock_trail", "fs_flock_trail", true, true);
        let far = pipe("flock pictures", "vs_far", "fs_far", false, false);
        let far_trail = pipe("flock pictures trail", "vs_far", "fs_far_trail", false, true);
        let compute = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("flocks"), layout: None, module: &module, entry_point: Some("cs_flock"), compilation_options: Default::default(), cache: None });
        let buf = |label, size: usize, usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let st = wgpu::BufferUsages::STORAGE;
        let b_flocks = buf("flocks", MOST_FLOCKS * (64 + WAY * 16), st);
        let b_jobs = buf("flock jobs", (MOST_BIRDS / 64 + MOST_FLOCKS) * 16, st);
        let b_seen = buf("flock birds", 3 * MOST_BIRDS * 64, st);
        let b_args = buf("flock draws", kinds.len().max(1) * 3 * 32, st | wgpu::BufferUsages::INDIRECT);
        let b_own = buf("flock kinds", kinds.len().max(1) * 3 * OWN as usize, wgpu::BufferUsages::UNIFORM);
        let b_fall = buf("flock threat", 16, wgpu::BufferUsages::UNIFORM);
        fn e<'a>(b: u32, r: wgpu::BindingResource<'a>) -> wgpu::BindGroupEntry<'a> {
            wgpu::BindGroupEntry { binding: b, resource: r }
        }
        let light: Vec<wgpu::BindGroupEntry> = shared.iter().filter(|e| [0, 52, 53, 54].contains(&e.binding)).cloned().collect();
        let bg = crate::view::Bound::new(d, &wgpu::BindGroupDescriptor {
            label: Some("flocks"),
            layout: &compute.get_bind_group_layout(0),
            entries: &[
                e(0, g_buf.as_entire_binding()),
                e(240, b_flocks.as_entire_binding()),
                e(241, b_jobs.as_entire_binding()),
                e(242, b_seen.as_entire_binding()),
                e(243, b_args.as_entire_binding()),
                e(250, b_fall.as_entire_binding()),
            ],
        });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let sheet = |data: &[Vec<u8>], srgb: bool| {
            let lv: Vec<Vec<Vec<u8>>> = data.iter().map(|l| if srgb { mips_of_light(l.clone()) } else { mips_plain(l.clone()) }).collect();
            let t = d.create_texture(&wgpu::TextureDescriptor {
                label: Some("flock pictures"),
                size: wgpu::Extent3d { width: SHEET as u32, height: SHEET as u32, depth_or_array_layers: LAYERS as u32 },
                mip_level_count: lv[0].len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm },
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (z, l) in lv.iter().enumerate() {
                for (m, data) in l.iter().enumerate() {
                    let s = (SHEET >> m) as u32;
                    gpu.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                        data,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(s * 4), rows_per_image: Some(s) },
                        wgpu::Extent3d { width: s, height: s, depth_or_array_layers: 1 },
                    );
                }
            }
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let mut owns = vec![];
        let looks = kinds
            .iter()
            .zip(made)
            .zip(&raws)
            .enumerate()
            .map(|(i, ((k, m), raw))| {
                for l in 0..3 {
                    let s = &raw.shimmer;
                    owns.push([0.0, if l < 2 { (m.poses[l].len() / (POSES + 1)) as f32 } else { 0.0 }, m.half, 0.0, s[0], s[1], s[2], 0.0, s[4], s[5], s[6], 0.0]);
                }
                let own = |l: usize| wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &b_own, offset: (i * 3 + l) as u64 * OWN, size: std::num::NonZeroU64::new(48) });
                let poses = [0, 1].map(|l| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("flock poses"), contents: bytemuck::cast_slice(&m.poses[l]), usage: st }));
                let (pic, nor) = (sheet(&m.pic, true), sheet(&m.nor, false));
                let v = wgpu::BindingResource::TextureView;
                let group = |label, pipe: &wgpu::RenderPipeline, list: &[wgpu::BindGroupEntry]| crate::view::Bound::new(d, &wgpu::BindGroupDescriptor { label: Some(label), layout: &pipe.get_bind_group_layout(0), entries: list });
                Look {
                    many: [k.meshes[1].2, k.meshes[2].2],
                    draw: [0, 1].map(|l| group("flock", &draw, &[&light[..], &[
                        e(232, v(&k.alb)), e(233, v(&k.nrm)), e(234, wgpu::BindingResource::Sampler(&k.samp)),
                        e(244, own(l)), e(245, poses[l].as_entire_binding()), e(246, b_seen.as_entire_binding()),
                    ]].concat())),
                    trail: [0, 1].map(|l| group("flock trail", &trail, &[
                        e(0, g_buf.as_entire_binding()), e(112, v(scene)), e(232, v(&k.alb)), e(234, wgpu::BindingResource::Sampler(&k.samp)),
                        e(244, own(l)), e(245, poses[l].as_entire_binding()), e(246, b_seen.as_entire_binding()),
                    ])),
                    far: group("flock pictures", &far, &[&light[..], &[
                        e(244, own(2)), e(246, b_seen.as_entire_binding()), e(247, v(&pic)), e(248, v(&nor)), e(249, wgpu::BindingResource::Sampler(&smp)),
                    ]].concat()),
                    far_trail: group("flock pictures trail", &far_trail, &[
                        e(0, g_buf.as_entire_binding()), e(112, v(scene)), e(244, own(2)), e(246, b_seen.as_entire_binding()), e(247, v(&pic)), e(248, v(&nor)), e(249, wgpu::BindingResource::Sampler(&smp)),
                    ]),
                    beats: k.beats,
                }
            })
            .collect();
        println!("flocks: poses and pictures of {} kinds in {:.2}s", kinds.len(), t0.elapsed().as_secs_f32());
        Flocks {
            flocks: vec![], looks, compute, bg, draw, trail, far, far_trail, b_flocks, b_jobs, b_args, b_own, b_fall, owns,
            dirty: true, work: 0, dt: 0.0, next: 2.0, seed: 20261220, wild: std::env::var("FLOCKS").map_or(true, |v| v != "0"), threat: Vec3::splat(1.0e6),
        }
    }
    fn dice(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }
    pub fn many(&self) -> (usize, usize) {
        (self.flocks.len(), self.flocks.iter().map(|f| f.many).sum())
    }
    pub fn clear(&mut self) -> usize {
        self.dirty = true;
        std::mem::take(&mut self.flocks).len()
    }
    // a flock in the air over a place; many: how large, or as the kind likes it. Says how many birds came
    pub fn add(&mut self, kinds: &[Kind], tops: &canopy::Tops, kind: usize, many: Option<usize>, at: glam::Vec2, wild: bool) -> usize {
        let room = MOST_BIRDS - self.many().1;
        if room == 0 || self.flocks.len() >= MOST_FLOCKS {
            return 0;
        }
        let (yaw, seed) = (self.dice() * std::f32::consts::TAU, (self.dice() * 4.0e9) as u32);
        let mut f = Flock::new(kind, kinds[kind].bank, &kinds[kind].name, many, at, yaw, seed, tops, wild);
        f.many = f.many.min(room);
        let n = f.many;
        self.flocks.push(f);
        self.dirty = true;
        n
    }
    // fit: how well a kind likes a place. threat: what they keep away from
    pub fn step(&mut self, kinds: &[Kind], tops: &canopy::Tops, eye: Vec3, fwd: Vec3, threat: Vec3, day: bool, fit: &dyn Fn(&str, f32, f32) -> f32, dt: f32) {
        self.dt = dt;
        self.threat = threat;
        for f in &mut self.flocks {
            f.clock += dt;
            f.lead -= dt;
            f.life -= dt;
            while f.lead < 2.0 * DT {
                f.walk(tops, Some(eye));
                f.lead += DT;
            }
        }
        let n = self.flocks.len();
        let wild = self.wild;
        self.flocks.retain(|f| !f.wild || wild && f.at().distance(eye) < 2600.0);
        self.dirty |= n != self.flocks.len();
        self.next -= dt;
        if self.next < 0.0 && self.wild && day && !kinds.is_empty() && self.flocks.iter().filter(|f| f.wild).count() < WILD {
            self.next = 0.7;
            let (a, d) = (self.dice() * std::f32::consts::TAU, self.dice());
            let to = glam::Vec2::new(a.sin(), a.cos());
            // far off, or behind one's back
            let seen = to.dot(glam::Vec2::new(fwd.x, fwd.z)) > 0.2;
            let at = glam::Vec2::new(eye.x, eye.z) + to * if seen { 1000.0 + 700.0 * d } else { 300.0 + 900.0 * d };
            let k = ((self.dice() * kinds.len() as f32) as usize).min(kinds.len() - 1);
            let have = self.flocks.iter().filter(|f| f.wild && f.kind == k).count();
            if have < 4 && self.dice() < fit(&kinds[k].name, at.x, at.y) {
                self.add(kinds, tops, k, None, at, true);
            }
        }
    }
    pub fn recentre(&mut self, by: Vec3) {
        let by2 = glam::Vec2::new(by.x, by.z);
        for f in &mut self.flocks {
            f.way.iter_mut().for_each(|w| w.0 += by);
            f.home += by2;
            f.goal += by2;
        }
    }
    // from: the place the shaders count from, see frame_with_npcs
    pub fn prepare(&mut self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, kinds: &[Kind], from: Vec3) {
        if self.dirty {
            self.dirty = false;
            let mut jobs: Vec<[u32; 4]> = vec![];
            for (i, f) in self.flocks.iter().enumerate() {
                jobs.extend((0..f.many).step_by(64).map(|a| [i as u32, a as u32, (f.many - a).min(64) as u32, 0]));
            }
            self.work = jobs.len() as u32;
            if !jobs.is_empty() {
                q.write_buffer(&self.b_jobs, 0, bytemuck::cast_slice(&jobs));
            }
        }
        if self.work == 0 {
            return;
        }
        // each kind has its own stretch in the three lists
        let first: Vec<usize> = (0..kinds.len()).map(|k| self.flocks.iter().filter(|f| f.kind < k).map(|f| f.many).sum()).collect();
        let mut args = vec![[0u32; 8]; kinds.len() * 3];
        for (i, a) in args.iter_mut().enumerate() {
            a[0] = if i % 3 < 2 { self.looks[i / 3].many[i % 3] } else { 4 };
            self.owns[i][0] = (i % 3 * MOST_BIRDS + first[i / 3]) as f32;
            q.write_buffer(&self.b_own, i as u64 * OWN, bytemuck::cast_slice(&self.owns[i]));
        }
        q.write_buffer(&self.b_args, 0, bytemuck::cast_slice(&args));
        let t = self.threat - from;
        // (the time is used up: a frame with no step before it, as when paused, has birds that did not move)
        q.write_buffer(&self.b_fall, 0, bytemuck::cast_slice(&[t.x, t.y, t.z, self.dt]));
        if crate::view::last() {
            self.dt = 0.0;
        }
        let mut v: Vec<[f32; 4]> = Vec::with_capacity(self.flocks.len() * (4 + WAY));
        for f in &self.flocks {
            let k = &kinds[f.kind];
            let glide = if f.style == Style::Circle { 0.93 } else { k.soars * 0.6 };
            v.push([f.many as f32, f.kind as f32, first[f.kind] as f32, f.style as u32 as f32]);
            v.push([f.half.x, f.half.y, f.half.z, f.speed]);
            v.push([f.lead, f.clock, glide, (f.seed & 1023) as f32 / 64.0]);
            v.push([k.span, self.looks[f.kind].beats, (f.high * 0.25).clamp(2.0, 12.0), f.room]);
            v.extend((0..WAY).map(|i| { let (p, y) = f.way[i.min(f.way.len() - 1)]; let p = p - from; [p.x, p.y, p.z, y - from.y] }));
        }
        q.write_buffer(&self.b_flocks, 0, bytemuck::cast_slice(&v));
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("flocks"), timestamp_writes: None });
        p.set_pipeline(&self.compute);
        p.set_bind_group(0, &self.bg, &[]);
        p.dispatch_workgroups(self.work, 1, 1);
    }
    pub(super) fn show(&self, p: &mut wgpu::RenderPass, kinds: &[Kind], trail: bool) {
        if self.work == 0 {
            return;
        }
        let here = |k: usize| self.flocks.iter().any(|f| f.kind == k);
        p.set_pipeline(if trail { &self.trail } else { &self.draw });
        for (i, l) in self.looks.iter().enumerate().filter(|(i, _)| here(*i)) {
            for m in 0..2 {
                p.set_bind_group(0, if trail { &l.trail[m] } else { &l.draw[m] }, &[]);
                p.set_vertex_buffer(0, kinds[i].meshes[m + 1].0.slice(..));
                p.set_index_buffer(kinds[i].meshes[m + 1].1.slice(..), wgpu::IndexFormat::Uint32);
                p.draw_indexed_indirect(&self.b_args, (i * 3 + m) as u64 * 32);
            }
        }
        p.set_pipeline(if trail { &self.far_trail } else { &self.far });
        for (i, l) in self.looks.iter().enumerate().filter(|(i, _)| here(*i)) {
            p.set_bind_group(0, if trail { &l.far_trail } else { &l.far }, &[]);
            p.draw_indirect(&self.b_args, (i * 3 + 2) as u64 * 32);
        }
    }
}

// ---------------------------------------------------------------- poses and pictures
struct Made {
    half: f32,                  // half the width of a picture, metres
    poses: [Vec<[u32; 4]>; 2],  // of the two meshes: 16 moments of a beat and gliding, after one another
    pic: Vec<Vec<u8>>,
    nor: Vec<Vec<u8>>,
}
#[derive(Clone, Copy)]
struct P {
    p: Vec3,
    n: Vec3,
    t: Vec3,
}
struct Mesh<'a> {
    v: &'a [u8],
    ix: Vec<u32>,
}
fn mesh(b: &[u8]) -> Mesh<'_> {
    let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
    let (nv, ni, at) = (u(4), u(8), 16 + u(12) * 32);
    Mesh { v: &b[at..at + nv * 40], ix: b[at + nv * 40..at + nv * 40 + ni * 4].chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() }
}
// the points of a mesh at a time of a clip, seen from the middle of the body
fn posed(k: &Moves, m: &Mesh, clip: usize, t: f32) -> Vec<P> {
    let p = k.pose(&k.clips[clip], t);
    let nb = k.parent.len();
    let (mut qs, mut ps) = (vec![p.turn; nb], vec![Vec3::ZERO; nb]);
    for j in 1..nb {
        let a = k.parent[j];
        qs[j] = (qs[a] * p.q[j]).normalize();
        ps[j] = ps[a] + qs[a] * if j == 1 { p.body } else { k.rest[j] - k.rest[a] };
    }
    let mid = ps[1];
    let f = |b: &[u8], o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let s = |b: u8| b as i8 as f32 / 127.0;
    m.v.chunks_exact(40)
        .map(|b| {
            let (at, n, t) = (Vec3::new(f(b, 0), f(b, 4), f(b, 8)), Vec3::new(s(b[12]), s(b[13]), s(b[14])), Vec3::new(s(b[16]), s(b[17]), s(b[18])));
            let mut o = P { p: -mid, n: Vec3::ZERO, t: Vec3::ZERO };
            for i in 0..4 {
                let w = u16::from_le_bytes([b[32 + 2 * i], b[33 + 2 * i]]) as f32 / 65535.0;
                if w > 0.0 {
                    let j = b[28 + i] as usize;
                    o.p += w * (ps[j] + qs[j] * (at - k.rest[j]));
                    o.n += w * (qs[j] * n);
                    o.t += w * (qs[j] * t);
                }
            }
            o.n = o.n.normalize_or(Vec3::Y);
            o.t = o.t.normalize_or(Vec3::X);
            o
        })
        .collect()
}
// as in flock.wgsl
fn view_dir(i: usize, j: usize) -> Vec3 {
    let e = |i: usize| i as f32 / (SIDES - 1) as f32 * 2.0 - 1.0;
    let (y, z) = (0.5 * (e(i) + e(j)), 0.5 * (e(i) - e(j)));
    Vec3::new((1.0 - y.abs() - z.abs()).max(0.0), y, z).normalize()
}
fn side_of(d: Vec3) -> Vec3 {
    (if d.y.abs() < 0.95 { Vec3::Y } else { Vec3::Z }).cross(d).normalize()
}
fn light(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}
fn srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8
}
// one sheet: the bird at one moment, from all sides. Colour and normal, both times how much of the texel it covers
fn picture(m: &Mesh, at: &[P], half: f32, raw: &Raw, lut: &[f32; 256]) -> (Vec<u8>, Vec<u8>) {
    const FINE: usize = 4;
    const W: usize = CELL * FINE;
    let mut pic = vec![0u8; SHEET * SHEET * 4];
    let mut nor = [128u8, 128, 128, 0].repeat(SHEET * SHEET);
    let uv: Vec<[f32; 2]> = m.v.chunks_exact(40).map(|b| [20, 22].map(|o| u16::from_le_bytes([b[o], b[o + 1]]) as f32 / 65535.0 * RAW as f32)).collect();
    let mut deep = vec![f32::MIN; W * W];
    let mut col = vec![[0.0f32; 7]; W * W];
    for j in 0..SIDES {
        for i in 0..SIDES {
            let d = view_dir(i, j);
            let r = side_of(d);
            let u = d.cross(r);
            let q: Vec<Vec3> = at.iter().map(|p| Vec3::new((p.p.dot(r) / half * 0.5 + 0.5) * W as f32, (0.5 - p.p.dot(u) / half * 0.5) * W as f32, p.p.dot(d))).collect();
            deep.fill(f32::MIN);
            col.fill([0.0; 7]);
            for t in m.ix.chunks_exact(3) {
                let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
                let (pa, pb, pc) = (q[a], q[b], q[c]);
                // rows run downwards, so what faces the eye turns the other way round
                let area = (pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x);
                if area >= -1.0e-6 {
                    continue;
                }
                let lo = pa.min(pb).min(pc);
                let hi = pa.max(pb).max(pc);
                for y in (lo.y - 0.5).ceil().max(0.0) as usize..=((hi.y - 0.5).floor().min(W as f32 - 1.0).max(-1.0) + 1.0) as usize {
                    if y >= W || y as f32 + 0.5 > hi.y {
                        break;
                    }
                    for x in (lo.x - 0.5).ceil().max(0.0) as usize..W {
                        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                        if fx > hi.x {
                            break;
                        }
                        let wb = ((fx - pa.x) * (pc.y - pa.y) - (fy - pa.y) * (pc.x - pa.x)) / area;
                        let wc = ((pb.x - pa.x) * (fy - pa.y) - (pb.y - pa.y) * (fx - pa.x)) / area;
                        let wa = 1.0 - wb - wc;
                        if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                            continue;
                        }
                        let z = wa * pa.z + wb * pb.z + wc * pc.z;
                        let o = y * W + x;
                        if z <= deep[o] {
                            continue;
                        }
                        let s = [0, 1].map(|k| ((wa * uv[a][k] + wb * uv[b][k] + wc * uv[c][k]) as usize).min(RAW - 1));
                        let s = (s[1] * RAW + s[0]) * 4;
                        if raw.alb[s + 3] < 128 {
                            continue;
                        }
                        deep[o] = z;
                        let n = (at[a].n * wa + at[b].n * wb + at[c].n * wc).normalize_or(d);
                        let v = &m.v[a * 40..a * 40 + 40];
                        let shine = raw.nrm[s + 3] as f32 / 255.0 * 0.3;
                        let c = |k: usize| lut[raw.alb[s + k] as usize] * v[24 + k] as f32 / 128.0 + raw.shimmer[k] * shine;
                        col[o] = [c(0), c(1), c(2), n.x, n.y, n.z, (v[15] as i8 as f32 / 127.0).max(0.0)];
                    }
                }
            }
            for y in 0..CELL {
                for x in 0..CELL {
                    let (mut s, mut n) = ([0.0f32; 7], 0.0f32);
                    for k in 0..FINE * FINE {
                        let o = (y * FINE + k / FINE) * W + x * FINE + k % FINE;
                        if deep[o] > f32::MIN {
                            n += 1.0;
                            s.iter_mut().zip(&col[o]).for_each(|(s, c)| *s += c);
                        }
                    }
                    let w = 1.0 / (FINE * FINE) as f32;
                    let o = ((j * CELL + y) * SHEET + i * CELL + x) * 4;
                    (0..3).for_each(|k| pic[o + k] = srgb(s[k] * w));
                    pic[o + 3] = (n * w * 255.0 + 0.5) as u8;
                    (0..3).for_each(|k| nor[o + k] = ((s[3 + k] * w * 0.5 + 0.5) * 255.0 + 0.5) as u8);
                    nor[o + 3] = (s[6] * w * 255.0 + 0.5) as u8;
                }
            }
        }
    }
    (pic, nor)
}
const DEEP: usize = 4; // copies of a sheet, each half as wide: down to 4 texels a picture
fn mips_plain(base: Vec<u8>) -> Vec<Vec<u8>> {
    let mut v = crate::tex::box_mips(base, SHEET, 4);
    v.truncate(DEEP);
    v
}
// colours are mixed as light
fn mips_of_light(base: Vec<u8>) -> Vec<Vec<u8>> {
    let mut lv = vec![base];
    for m in 1..DEEP {
        let (w, b) = (SHEET >> m, lv.last().unwrap());
        let mut o = vec![0u8; w * w * 4];
        for y in 0..w {
            for x in 0..w {
                let at = [0, 4, w * 8, w * 8 + 4].map(|k| y * 2 * w * 8 + x * 8 + k);
                (0..3).for_each(|k| o[(y * w + x) * 4 + k] = srgb(at.iter().map(|a| light(b[a + k])).sum::<f32>() * 0.25));
                o[(y * w + x) * 4 + 3] = (at.iter().map(|a| b[a + 3] as u32).sum::<u32>() / 4) as u8;
            }
        }
        lv.push(o);
    }
    lv
}
fn make(kinds: &[&Moves], raws: &[Raw]) -> Vec<Made> {
    let lut: [f32; 256] = std::array::from_fn(|i| light(i as u8));
    let cores = std::thread::available_parallelism().map_or(8, |n| n.get()).min(12);
    let each = |n: usize, f: &(dyn Fn(usize) + Sync)| {
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..cores.min(n) {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    f(i);
                });
            }
        });
    };
    // all moments of both meshes
    let moments: Vec<std::sync::OnceLock<Vec<P>>> = (0..kinds.len() * 2 * (POSES + 1)).map(|_| Default::default()).collect();
    each(moments.len(), &|i| {
        let (k, l, t) = (i / (2 * (POSES + 1)), i / (POSES + 1) % 2, i % (POSES + 1));
        let kind = kinds[k];
        let m = mesh(&raws[k].mesh[l]);
        let (clip, at) = if t < POSES { (kind.clip("flap"), t as f32 / POSES as f32 / kind.beats) } else { (kind.clip("glide"), 0.0) };
        let _ = moments[i].set(posed(kind, &m, clip.unwrap_or(0), at));
    });
    let of = |k: usize, l: usize, t: usize| moments[(k * 2 + l) * (POSES + 1) + t].get().unwrap();
    let halves: Vec<f32> = (0..kinds.len()).map(|k| (0..=POSES).flat_map(|t| of(k, 0, t)).map(|p| p.p.length()).fold(0.0, f32::max) * 1.02).collect();
    let sheets: Vec<std::sync::OnceLock<(Vec<u8>, Vec<u8>)>> = (0..kinds.len() * LAYERS).map(|_| Default::default()).collect();
    each(sheets.len(), &|i| {
        let (k, t) = (i / LAYERS, i % LAYERS);
        let _ = sheets[i].set(picture(&mesh(&raws[k].mesh[0]), of(k, 0, t * POSES / (LAYERS - 1)), halves[k], &raws[k], &lut));
    });
    let mut sheets = sheets.into_iter().map(|s| s.into_inner().unwrap());
    (0..kinds.len())
        .map(|k| {
            let (pic, nor) = sheets.by_ref().take(LAYERS).unzip();
            let half = halves[k];
            let s = |v: f32| ((v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16) as u32;
            let b = |v: Vec3| { let c = |x: f32| (x.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8; u32::from_le_bytes([c(v.x), c(v.y), c(v.z), 0]) };
            let poses = [0, 1].map(|l| (0..=POSES).flat_map(|t| of(k, l, t)).map(|p| { let q = p.p / half; [s(q.x) | s(q.y) << 16, s(q.z), b(p.n), b(p.t)] }).collect());
            Made { half, poses, pic, nor }
        })
        .collect()
}

// without a graphics card: the poses are whole, the pictures show the bird from the side they say
#[test]
fn flock_pictures() {
    needs!(Library);
    let names: Vec<String> = std::fs::read_dir(LIB).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| std::path::Path::new(&format!("{LIB}/{n}/clips.bin")).exists()).collect();
    let get = |n: &str, f: &str| std::fs::read(format!("{LIB}/{n}/{f}")).unwrap();
    let moves: Vec<Moves> = names.iter().map(|n| Moves::read(n).unwrap()).collect();
    let spans: Vec<f32> = names.iter().map(|n| grove::Species { text: String::from_utf8(get(n, "bird.json")).unwrap() }.list("span")[0]).collect();
    let raws: Vec<Raw> = std::thread::scope(|s| {
        let h: Vec<_> = names
            .iter()
            .map(|n| s.spawn(move || Raw { mesh: ["lod1.bin", "lod2.bin"].map(|f| get(n, f)), alb: feather_mips(get(n, "albedo.rgba"), true).swap_remove(2), nrm: feather_mips(get(n, "normal.rgba"), false).swap_remove(2), shimmer: shimmer(n) }))
            .collect();
        h.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let t = Instant::now();
    let made = make(&moves.iter().collect::<Vec<_>>(), &raws);
    println!("{} kinds in {:.2} s", names.len(), t.elapsed().as_secs_f32());
    for ((span, m), name) in spans.iter().zip(&made).zip(&names) {
        let cover = |layer: usize, i: usize, j: usize| -> (f32, [usize; 4]) {
            let (mut n, mut b) = (0.0, [CELL, CELL, 0, 0]);
            for y in 0..CELL {
                for x in 0..CELL {
                    let a = m.pic[layer][((j * CELL + y) * SHEET + i * CELL + x) * 4 + 3];
                    n += a as f32 / 255.0;
                    if a > 8 {
                        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                    }
                }
            }
            (n, b)
        };
        // corner (last, last) looks from above, (0, 0) from below, (last, 0) from the front
        let w = SIDES - 1;
        let (top, below, front) = (cover(8, w, w), cover(8, 0, 0), cover(8, w, 0));
        let wide = |b: [usize; 4]| (b[2] + 1 - b[0].min(b[2])) as f32 / CELL as f32 * 2.0 * m.half;
        println!("{name:14} span {:.2}, picture {:.2} wide | from above {:.0} texels, {:.2} m across; below {:.0}, {:.2} m; front {:.0}, {:.2} m | {} + {} points", span, 2.0 * m.half, top.0, wide(top.1), below.0, wide(below.1), front.0, wide(front.1), m.poses[0].len() / 17, m.poses[1].len() / 17);
        assert!((wide(top.1) / span - 1.0).abs() < 0.2 && wide(front.1) > 0.7 * span, "{name}");
        assert!(top.0 > front.0 && (top.0 / below.0 - 1.0).abs() < 0.2, "{name}");
    }
    // one sheet to look at
    if let Ok(to) = std::env::var("SHEET_OUT") {
        let k = names.iter().position(|n| n == "herring_gull").unwrap();
        let mut px = vec![0u8; SHEET * SHEET * 3 * 3];
        for (z, l) in [0usize, 4, 8].iter().enumerate() {
            for i in 0..SHEET * SHEET {
                let s = &made[k].pic[*l][i * 4..i * 4 + 4];
                (0..3).for_each(|c| px[(i / SHEET * SHEET * 3 + z * SHEET + i % SHEET) * 3 + c] = srgb(light(s[c]) + 0.15 * (1.0 - s[3] as f32 / 255.0)));
            }
        }
        let mut e = png::Encoder::new(std::fs::File::create(to).unwrap(), (SHEET * 3) as u32, SHEET as u32);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }
}
// the leaders over the real land: never into the ground, never faster than they can, and around the player
#[test]
fn flock_leaders() {
    needs!(Assets, Library);
    let tops = canopy::Tops::none();
    for (n, name) in ["barn_swallow", "herring_gull", "white_stork", "mallard", "golden_eagle", "scarlet_macaw"].iter().enumerate() {
        let (mut low, mut fast, mut far, mut steep) = (f32::MAX, 0.0f32, 0.0f32, 0.0f32);
        for s in 0..4u32 {
            let at = glam::Vec2::new(900.0 * s as f32 - 1300.0, 700.0 * n as f32 - 1500.0);
            let eye = Vec3::new(at.x + 200.0, 0.0, at.y);
            let mut f = Flock::new(n, 0.45, name, None, at, s as f32, 77 + s, &tops, s % 2 == 0);
            f.life = 1.0e9;
            for _ in 0..1200 {
                let was = f.way[0].0;
                f.walk(&tops, Some(eye));
                let (p, y) = f.way[0];
                assert!(p.is_finite());
                low = low.min(p.y - f.half.y - y);
                let go = p - was;
                fast = fast.max(glam::Vec2::new(go.x, go.z).length() / DT / f.pace());
                steep = steep.max(go.y.abs() / DT);
                far = far.max(p.distance(eye));
            }
        }
        println!("{name:14} lowest bird of the middle {low:.0} m over the crowns, speed x {fast:.2}, climbs {steep:.1} m/s, up to {far:.0} m away");
        assert!(low > 0.0 && fast < 1.01 && steep < 7.5 && far < 2600.0, "{name}");
    }
}
