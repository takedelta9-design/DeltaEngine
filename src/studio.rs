// The room the creator's person stands in, and how they are drawn: the cage is refined on the GPU (refine.wgsl), lit (human.wgsl), and the
// light under the skin is spread (scatter.wgsl).
use crate::pipes::Keeps;
use crate::creator::Scene;
use crate::human::{self, Data};
use crate::creator::groom::{self, Groom};
use crate::creator::marks::{self, Mark};
use crate::creator::rind;
use crate::{init_gpu, wait, Gpu};
use glam::{Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

pub const DIR: &str = "assets/humans/";
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const SHADOW: u32 = 4096;
const MARKS: usize = 40_000;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct U {
    vp: [[f32; 4]; 4],
    sun: [[f32; 4]; 4],
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    fwd: [f32; 4],
    key: [f32; 4],
    skin: [f32; 4],
    hair: [f32; 4],
    pick: [f32; 4],
    dye: [f32; 4],
    spot: [f32; 4],
    surface: [f32; 4],
    body_detail: [f32; 4],
    fiber: [f32; 4],
    under: [[f32; 4]; 2],
}
#[derive(Clone, Copy)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub at: f32,   // height looked at
    pub fov: f32,
    pub lamp: f32, // the key light's direction, degrees
    pub lens: f32, // how open the lens is: 0 all sharp, 1 only what is looked at
    pub on: [f32; 2], // the spot on the floor it turns about, x and z
}
impl View {
    // eye, forward, right, up
    pub fn frame(&self) -> [Vec3; 4] {
        let mid = Vec3::new(self.on[0], self.at, self.on[1]);
        let dir = Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
        let mut eye = mid + dir * self.dist;
        eye.y = eye.y.max(0.03);
        let fwd = (mid - eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        [eye, fwd, right, right.cross(fwd)]
    }
    pub fn mix(&self, o: &View, k: f32) -> View {
        let m = |a: f32, b: f32| a + (b - a) * k;
        View { yaw: m(self.yaw, o.yaw), pitch: m(self.pitch, o.pitch), dist: self.dist * (o.dist / self.dist).powf(k), at: m(self.at, o.at), fov: m(self.fov, o.fov), lamp: m(self.lamp, o.lamp), lens: m(self.lens, o.lens), on: [m(self.on[0], o.on[0]), m(self.on[1], o.on[1])] }
    }
}

const BUNDLE: u32 = 8192;
// a head of hair, a pair of brows or of lashes on the GPU
pub struct Hairs {
    pub fit: usize,
    place: wgpu::BindGroup,
    show: wgpu::BindGroup,
    ib: wgpu::Buffer,
    cuts: [(u32, u32); 2], // all points of a strand, every second one: where its triangles begin, how many indices a strand has
    n: std::cell::Cell<u32>, // how many strands there are now
    per: u32,
    guides: u32,
    hang: Option<wgpu::Buffer>, // the guides as they hang now (comb.wgsl)
    pub groom: Option<(std::cell::RefCell<Groom>, wgpu::Buffer, wgpu::Buffer, wgpu::Buffer)>, // the style, and where its guides, strands and numbers go
    last_finish: std::cell::Cell<Option<[f32; 2]>>,
}
impl Hairs {
    // the first n of them, a bundle at a time: the list of triangles is that of one bundle
    fn draw(&self, p: &mut wgpu::RenderPass<'_>, cut: usize, n: u32) {
        p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
        let (from, long) = self.cuts[cut];
        for k in 0..n.div_ceil(BUNDLE) {
            p.draw_indexed(from..from + long * (n - k * BUNDLE).min(BUNDLE), (k * BUNDLE * self.per * 2) as i32, 0..1);
        }
    }
}
// what moves the hair, as comb.wgsl reads it
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Air {
    time: [f32; 4],
    wind: [f32; 4],
    hold: [f32; 4],
    head: [f32; 4],
    turn: [f32; 4],
    cap: [[f32; 4]; 8],
    mid: [f32; 4],
    moved: [f32; 4],
    flow: [f32; 4],
    trunk: [[f32; 4]; 4],
    skull: [[f32; 4]; 144],
    rind: [[f32; 4]; rind::ROUND * rind::ROWS / 4],
}
#[derive(Clone)]
pub struct Tex {
    pub bg: wgpu::BindGroup,
}
// Per-NPC lightweight GPU state sharing Studio's compiled pipelines, mesh topology, and full-res MRT/SSS targets.
// For which moment (view.rs) somebody's skin, clothes and hair are on the card, and what share of their hair: two eyes see the same body
type Done = std::cell::Cell<Option<(u32, f32)>>;
// clothes that somebody's bones bend, and whose they are
type Bent = std::cell::RefCell<Option<((usize, usize, u32), crate::atelier::gpu::Light)>>;
pub struct CharGpu {
    ub: wgpu::Buffer,
    cage: wgpu::Buffer,
    fine_bgs: [(wgpu::BindGroup, u32); 3],
    body_bg: wgpu::BindGroup,
    pub fit_vb: wgpu::Buffer,
    paint: wgpu::Buffer,
    pub air: wgpu::Buffer,
    shadow: wgpu::TextureView,
    bg: wgpu::BindGroup,
    sun_bg: wgpu::BindGroup,
    near_ub: [wgpu::Buffer; 2],
    near_bg: [wgpu::BindGroup; 2],
    day_ub: wgpu::Buffer,
    day_bg: std::cell::OnceCell<crate::view::Bound>,
    seed_ub: wgpu::Buffer,
    seed_bg: std::cell::OnceCell<crate::view::Bound>,
    pub soak: std::cell::RefCell<crate::soak::Soak>,
    wear: Bent, // their clothes, and whose they are
    hand: crate::creator::inhand::Draw,
    trail: Option<crate::trail::TrailExtra>,
    done: Done,
}
#[derive(Default)]
struct PrepScratch {
    cage: Vec<[f32; 4]>,
    vb: Vec<[f32; 11]>,
    p: Vec<Vec3>,
    n: Vec<Vec3>,
    along: Vec<Vec3>,
}
pub struct Studio {
    pub far: std::cell::Cell<bool>, // clothes in the creator as those far off have them
    bent: Bent,
    pub gpu: Gpu,
    pub w: u32,
    pub h: u32,
    ub: wgpu::Buffer,
    cage: wgpu::Buffer,
    fine: Vec<(wgpu::ComputePipeline, wgpu::BindGroup, u32)>,
    fine_tables: [(wgpu::Buffer, wgpu::Buffer); 3],
    base_buf: wgpu::Buffer,
    corner_buf: wgpu::Buffer,
    body_bg: wgpu::BindGroup,
    body_ib: wgpu::Buffer,
    body_n: u32,
    fit_vb: wgpu::Buffer,
    fit_ib: wgpu::Buffer,
    bg: wgpu::BindGroup,
    sun_bg: wgpu::BindGroup,
    g0: wgpu::BindGroupLayout,
    g1: wgpu::BindGroupLayout,
    none_shadow: wgpu::TextureView,
    blank_day: crate::daylight::Blank,
    reverse_z: bool,
    trail: Option<crate::trail::Trail>, // only in the world
    tick: std::cell::Cell<u32>,
    done: Done,
    pub soak: std::cell::RefCell<crate::soak::Soak>, // what water and soil have left on the person
    pub stood: [f32; 2], // lowest and highest point of the body as modelled
    cmp: wgpu::Sampler,
    day_ub: wgpu::Buffer,
    day_bg: std::cell::OnceCell<crate::view::Bound>, // as bg, with the light of the world in it
    near_ub: [wgpu::Buffer; 2],
    near_bg: [wgpu::BindGroup; 2],
    seed_pipe: wgpu::RenderPipeline,
    seed_ub: wgpu::Buffer,
    seed_bg: std::cell::OnceCell<crate::view::Bound>,
    seed_layout: wgpu::BindGroupLayout,
    pipes: Vec<wgpu::RenderPipeline>, // body, wet, hair, cornea, room, body shadow, fitted shadow
    shadow: wgpu::TextureView,
    on: crate::view::Each<Canvas>, // what people are drawn on, for each eye (view.rs)
    spread: wgpu::RenderPipeline,
    develop: wgpu::RenderPipeline,
    world_pipe: wgpu::RenderPipeline,
    post: [(crate::view::Bound, wgpu::Buffer); 3],
    pub out: wgpu::Texture,
    out_view: wgpu::TextureView,
    tex_layout: wgpu::BindGroupLayout,
    tex_cache: std::cell::RefCell<std::collections::HashMap<String, Tex>>,
    ribbon_cache: std::cell::RefCell<std::collections::HashMap<usize, (wgpu::Buffer, [(u32, u32); 2])>>,
    pressed: std::cell::RefCell<std::collections::HashMap<String, wgpu::TextureView>>,
    strand_layout: wgpu::BindGroupLayout,
    levels: std::sync::Arc<[human::Level; 2]>,
    paint: wgpu::Buffer, // a colour over the skin, for the views that show more than skin
    marks: wgpu::Buffer,
    sheet: wgpu::Texture,
    mark_pipe: wgpu::RenderPipeline,
    mark_bg: wgpu::BindGroup,
    move_layout: wgpu::BindGroupLayout,
    lie: wgpu::ComputePipeline, // lashes and brows
    moves: [wgpu::ComputePipeline; 3], // aim, swing, place
    air: wgpu::Buffer,
    smp: wgpu::Sampler,
    pub refined: (usize, usize), // points, triangles
    hand: crate::creator::inhand::Draw,
    cloth: [crate::creator::inhand::Draw; 3], // the test cloth and the design (atelier), drawn like a thing of cloth
    stage: crate::creator::stage::Draw,
    pub impostors: std::cell::RefCell<Option<crate::npc_imp::NpcImpostors>>,
    prep_scratch: std::cell::RefCell<PrepScratch>,
}

struct Canvas {
    ms: [wgpu::TextureView; 3],
    flat: [wgpu::TextureView; 3],
    depth: wgpu::TextureView,
    blur: [wgpu::TextureView; 2],
}
impl crate::view::Twin for Canvas {
    fn twin(&self, s: &crate::view::Swap) -> Canvas {
        Canvas { ms: self.ms.twin(s), flat: self.flat.twin(s), depth: self.depth.twin(s), blur: self.blur.twin(s) }
    }
}
pub struct WorldPrep {
    calls: Vec<(usize, usize, i32, std::ops::Range<u32>)>,
    doll: bool,
    cut: usize,
    share: f32,
    sun_mat: Mat4,
    u: U,
}

pub fn png(path: &str) -> (Vec<u8>, u32, u32) {
    let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {}", path, e))));
    let mut r = d.read_info().unwrap();
    let mut b = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut b).unwrap();
    let n = i.color_type.samples();
    let len = i.buffer_size();
    let o = if n == 4 {
        b.truncate(len);
        b
    } else {
        let mut o = Vec::with_capacity((len / n) * 4);
        match n {
            3 => {
                for p in b[..len].chunks_exact(3) {
                    o.extend_from_slice(&[p[0], p[1], p[2], 255]);
                }
            }
            2 => {
                for p in b[..len].chunks_exact(2) {
                    o.extend_from_slice(&[p[0], p[0], p[0], p[1]]);
                }
            }
            _ => {
                for &p in &b[..len] {
                    o.extend_from_slice(&[p, p, p, 255]);
                }
            }
        }
        o
    };
    (o, i.width, i.height)
}
pub fn write_png(path: &str, px: &[u8], w: u32, h: u32) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(px).unwrap();
}

impl Studio {
    pub fn new(d: &Data, w: u32, h: u32) -> Studio {
        Studio::new_with_gpu(init_gpu(), d, w, h, false)
    }
    pub fn new_with_gpu(gpu: Gpu, d: &Data, w: u32, h: u32, reverse_z: bool) -> Studio {
        let dv = &gpu.device;
        let st = wgpu::BufferUsages::STORAGE;
        let buf = |l: &str, b: &[u8], u: wgpu::BufferUsages| dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(l), contents: b, usage: u });
        let empty = |l: &str, n: u64, u: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some(l), size: n, usage: u, mapped_at_creation: false });
        let module = |l: &str, s: &str| dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(l), source: wgpu::ShaderSource::Wgsl(s.into()) });

        // the body twice refined: 13 thousand points become 214 thousand
        let l1 = human::refine(&d.face, d.nb);
        let l2 = human::refine(&l1.face, l1.n);
        let t1 = human::refine(&d.face_uv, d.uv.len());
        let t2 = human::refine(&t1.face, t1.n);
        let uv = t2.apply(&t1.apply(&d.uv));
        let base: Vec<[f32; 4]> = l2.apply(&l1.apply(&d.pos[..d.nb].iter().map(|p| [p.x, p.y, p.z, 1.0]).collect::<Vec<_>>()));
        let stood = base.iter().fold([f32::MAX, f32::MIN], |a, p| [a[0].min(p[1]), a[1].max(p[1])]);
        let mut seen: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::with_capacity(l2.n);
        let mut corner: Vec<[f32; 4]> = Vec::with_capacity(l2.n);
        let mut ib: Vec<u32> = Vec::with_capacity(l2.face.len() * 6);
        for (f, t) in l2.face.iter().zip(&t2.face) {
            let mut q = [0u32; 4];
            for k in 0..4 {
                q[k] = *seen.entry((f[k], t[k])).or_insert_with(|| {
                    corner.push([f32::from_bits(f[k]), uv[t[k] as usize][0], uv[t[k] as usize][1], 0.0]);
                    corner.len() as u32 - 1
                });
            }
            ib.extend_from_slice(&[q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
        let cage = empty("cage", d.nb as u64 * 16, st | wgpu::BufferUsages::COPY_DST);
        let p1 = empty("points 1", l1.n as u64 * 16, st);
        let p2 = empty("points 2", l2.n as u64 * 16, st | wgpu::BufferUsages::COPY_SRC);
        let n2 = empty("normals", l2.n as u64 * 16, st);
        let m = module("refine", include_str!("refine.wgsl"));
        let pass = |entry: &str, src: &wgpu::Buffer, start: &[u32], ent: &[[u32; 2]], dst: &wgpu::Buffer, n: usize| {
            let p = dv.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(entry), layout: None, module: &m, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
            let (s, e) = (buf("start", bytemuck::cast_slice(start), st), buf("entries", bytemuck::cast_slice(ent), st));
            let bg = dv.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(entry),
                layout: &p.get_bind_group_layout(0),
                entries: &[src, &s, &e, dst].iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>(),
            });
            ((p, bg, (n as u32).div_ceil(64)), (s, e))
        };
        let (rs, re) = l2.around();
        let (f0, t0) = pass("points", &cage, &l1.start, &l1.ent, &p1, l1.n);
        let (f1, t1) = pass("points", &p1, &l2.start, &l2.ent, &p2, l2.n);
        let (f2, t2) = pass("normals", &p2, &rs, &re, &n2, l2.n);
        let fine = vec![f0, f1, f2];
        let fine_tables = [t0, t1, t2];

        // ---- what is drawn with what
        use wgpu::ShaderStages as S;
        let e = |b: u32, v: S, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding: b, visibility: v, ty, count: None };
        let unif = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let store = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let layout = |l: &str, e: &[wgpu::BindGroupLayoutEntry]| dv.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(l), entries: e });
        // in the world (reverse_z) the sun, the sky and the bounce light of the forest come with it: daylight.rs
        let g0 = layout(
            "studio",
            &[vec![
                e(0, S::VERTEX_FRAGMENT, unif),
                e(1, S::VERTEX_FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                e(2, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
                e(3, S::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ], if reverse_z { crate::daylight::layout() } else { vec![] }].concat(),
        );
        let g1 = layout("body", &(0..5).map(|i| e(i, S::VERTEX, store)).collect::<Vec<_>>());
        let picture = |b| e(b, S::FRAGMENT, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false });
        let g2 = layout("picture", &[picture(0), picture(1)]);
        // the shadow pass cannot read the map it writes: the same bindings with a one pixel stand-in
        let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("studio"), bind_group_layouts: &[Some(&g0), Some(&g1), Some(&g2)], immediate_size: 0 });
        let gs = layout("strands", &[e(0, S::VERTEX, store), e(1, S::VERTEX_FRAGMENT, unif)]);
        let pls = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("strands"), bind_group_layouts: &[Some(&g0), Some(&g1), Some(&g2), Some(&gs)], immediate_size: 0 });
        let write = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None };
        let move_layout = layout("strands move", &[store, store, write, unif, write, unif].iter().enumerate().map(|(i, t)| e(i as u32, S::COMPUTE, *t)).collect::<Vec<_>>());
        let plm = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("strands move"), bind_group_layouts: &[Some(&move_layout)], immediate_size: 0 });
        let sw = module("comb", include_str!("comb.wgsl"));
        let lie = dv.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("strands"), layout: None, module: &module("strands", include_str!("strands.wgsl")), entry_point: Some("place"), compilation_options: Default::default(), cache: None });
        let moves = ["aim", "swing", "place"].map(|n| dv.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(n), layout: Some(&plm), module: &sw, entry_point: Some(n), compilation_options: Default::default(), cache: None }));
        let air = empty("air", std::mem::size_of::<Air>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let hm = module("human", &crate::daylight::human(reverse_z));
        let fit_vb = empty("fitted", (d.fuv.len() * 44) as u64, wgpu::BufferUsages::VERTEX | st | wgpu::BufferUsages::COPY_DST);
        let fit_ib = buf("fitted index", bytemuck::cast_slice(&d.ftri), wgpu::BufferUsages::INDEX | st);
        let vb = wgpu::VertexBufferLayout { array_stride: 44, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3] };
        let pipe = |l: &str, vs: &str, fs: Option<&str>, kind: u8| {
            // kind: 0 solid, 1 strands, 2 added on top, 3 the room, 4 shadow
            let add = wgpu::BlendState { color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add }, alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add } };
            let t = Some(wgpu::ColorTargetState { format: HDR, blend: if kind == 2 { Some(add) } else { None }, write_mask: wgpu::ColorWrites::ALL });
            let targets = [t.clone(), t.clone(), t];
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(l),
                layout: Some(if vs.starts_with("vs_strand") { &pls } else { &pl }),
                vertex: wgpu::VertexState { module: &hm, entry_point: Some(vs), compilation_options: Default::default(), buffers: if vs.starts_with("vs_fit") { std::slice::from_ref(&vb) } else { &[] }.iter().map(|b| Some(b.clone())).collect::<Vec<_>>().as_slice() },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(kind < 2 || kind == 4),
                    depth_compare: Some(if reverse_z && kind != 4 { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: if kind == 4 { 1 } else { 4 }, alpha_to_coverage_enabled: kind == 1 && fs != Some("fs_strand"), // strands write the mask themselves; both at once crash the driver
                    ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module: &hm, entry_point: Some(f), compilation_options: Default::default(), targets: if kind == 4 { &[] } else { &targets } }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipes = vec![
            pipe("skin", "vs_body", Some("fs_body"), 0),
            pipe("wet", "vs_fit", Some("fs_wet"), 0),
            pipe("hair", "vs_fit", Some("fs_hair"), 1),
            pipe("cornea", "vs_fit", Some("fs_cornea"), 2),
            pipe("room", "vs_room", Some("fs_room"), 3),
            pipe("skin shadow", "vs_body_sun", None, 4),
            pipe("hair shadow", "vs_fit_sun", Some("fs_fit_sun"), 4),
            pipe("strands", "vs_strand", Some("fs_strand"), 1),
            pipe("strand shadow", "vs_strand_sun", None, 4),
        ];
        let (corner, base, body_ib) = (buf("corner", bytemuck::cast_slice(&corner), st), buf("base", bytemuck::cast_slice(&base), st), buf("body index", bytemuck::cast_slice(&ib), wgpu::BufferUsages::INDEX));
        let paint = empty("paint", l2.n as u64 * 16, st | wgpu::BufferUsages::COPY_DST);
        let body = || {
            dv.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("body"),
                layout: &g1,
                entries: &[&p2, &n2, &base, &corner, &paint].iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>(),
            })
        };
        let tex = |l: &str, w: u32, h: u32, f: wgpu::TextureFormat, n: u32| {
            dv.create_texture(&wgpu::TextureDescriptor {
                label: Some(l),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: n,
                dimension: wgpu::TextureDimension::D2,
                format: f,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | if n == 1 { wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
                view_formats: &[],
            })
        };
        let view = |l: &str, w: u32, h: u32, f: wgpu::TextureFormat, n: u32| tex(l, w, h, f, n).create_view(&Default::default());
        let shadow = view("key shadow", SHADOW, SHADOW, wgpu::TextureFormat::Depth32Float, 1);
        let none = view("no shadow", 1, 1, wgpu::TextureFormat::Depth32Float, 1);
        let ub = empty("studio", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let near_ub = [
            empty("studio near0", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            empty("studio near1", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
        ];
        let lin = wgpu::FilterMode::Linear;
        let cmp = dv.create_sampler(&wgpu::SamplerDescriptor { mag_filter: lin, min_filter: lin, compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let smp = dv.create_sampler(&wgpu::SamplerDescriptor { mag_filter: lin, min_filter: lin, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 8, ..Default::default() });
        let day_ub = empty("daylight", std::mem::size_of::<crate::daylight::Day>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let blank = crate::daylight::Blank::new(dv);
        let g0_bind = |buf_u: &wgpu::Buffer, s: &wgpu::TextureView| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: buf_u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(s) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&cmp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&smp) },
            ];
            let views = blank.views();
            if reverse_z {
                entries.extend(crate::daylight::entries(&day_ub, &views));
            }
            dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("studio"), layout: &g0, entries: &entries })
        };
        let (bg, sun_bg) = (g0_bind(&ub, &shadow), g0_bind(&ub, &none));
        let near_bg = [g0_bind(&near_ub[0], &none), g0_bind(&near_ub[1], &none)];

        // World shadow seed pass: projects world tree/boulder/hill depth maps into the character's 2048x2048 shadow map
        let seed_wgsl = r#"
struct SeedU {
    near_from_sun: mat4x4<f32>,
    casc_from_sun: mat4x4<f32>,
    ranges: vec4<f32>, // near_r0, casc_r0, near_on, casc_on
}
@group(0) @binding(0) var<uniform> su: SeedU;
@group(0) @binding(1) var nsm_t: texture_depth_2d_array;
@group(0) @binding(2) var csm_t: texture_depth_2d_array;

struct VO {
    @builtin(position) pos: vec4<f32>,
    @location(0) l_near: vec3<f32>,
    @location(1) l_casc: vec3<f32>,
}
@vertex fn vs_seed(@builtin(vertex_index) i: u32) -> VO {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0))[i];
    let pw = vec4<f32>(p, 0.5, 1.0);
    let ln = su.near_from_sun * pw;
    let lc = su.casc_from_sun * pw;
    return VO(
        pw,
        vec3<f32>(ln.x * 0.5 + 0.5, 0.5 - ln.y * 0.5, ln.z),
        vec3<f32>(lc.x * 0.5 + 0.5, 0.5 - lc.y * 0.5, lc.z),
    );
}
@fragment fn fs_seed(v: VO) -> @builtin(frag_depth) f32 {
    var z_out = 1.0;
    if (su.ranges.z > 0.5) {
        let uv = v.l_near.xy;
        let lz = v.l_near.z;
        if (all(uv > vec2<f32>(0.01)) && all(uv < vec2<f32>(0.99)) && lz > 0.0 && lz < 1.0) {
            let dim = vec2<i32>(textureDimensions(nsm_t));
            let tc = clamp(vec2<i32>(uv * vec2<f32>(dim)), vec2<i32>(0), dim - 1);
            let zm = textureLoad(nsm_t, tc, 0, 0);
            let dist_m = (lz - zm) * su.ranges.x;
            if (dist_m > 0.12) {
                z_out = min(z_out, clamp(0.5 - dist_m / 6.0, 0.002, 0.999));
            }
        }
    }
    if (su.ranges.w > 0.5) {
        let uv = v.l_casc.xy;
        let lz = v.l_casc.z;
        if (all(uv > vec2<f32>(0.01)) && all(uv < vec2<f32>(0.99)) && lz > 0.0 && lz < 1.0) {
            let dim = vec2<i32>(textureDimensions(csm_t));
            let tc = clamp(vec2<i32>(uv * vec2<f32>(dim)), vec2<i32>(0), dim - 1);
            let zm = textureLoad(csm_t, tc, 0, 0);
            let dist_m = (lz - zm) * su.ranges.y;
            if (dist_m > 0.35) {
                z_out = min(z_out, clamp(0.5 - dist_m / 6.0, 0.002, 0.999));
            }
        }
    }
    return z_out;
}
"#;
        let depth_arr = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false };
        let seed_layout = layout("world shadow seed", &[e(0, S::VERTEX_FRAGMENT, unif), e(1, S::FRAGMENT, depth_arr), e(2, S::FRAGMENT, depth_arr)]);
        let seed_pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("world shadow seed"), bind_group_layouts: &[Some(&seed_layout)], immediate_size: 0 });
        let seed_mod = module("world shadow seed", seed_wgsl);
        let seed_pipe = dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("world shadow seed"),
            layout: Some(&seed_pl),
            vertex: wgpu::VertexState { module: &seed_mod, entry_point: Some("vs_seed"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Always), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &seed_mod, entry_point: Some("fs_seed"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        let seed_ub = empty("world shadow seed ub", 144, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);

        let target = |l: &str, f: wgpu::TextureFormat, n: u32| {
            let made = crate::view::Own::own_texture(dv, crate::view::Kind::Drawn(crate::view::SCENE), &wgpu::TextureDescriptor {
                label: Some(l),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: n,
                dimension: wgpu::TextureDimension::D2,
                format: f,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | if n == 1 { wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::empty() },
                view_formats: &[],
            });
            made.create_view(&Default::default())
        };
        let ms = ["shine", "glow", "albedo"].map(|l| target(l, HDR, 4));
        let flat = ["shine", "glow", "albedo"].map(|l| target(l, HDR, 1));
        let depth = target("depth", wgpu::TextureFormat::Depth32Float, 4);
        let (blur, blur2) = (target("spread", HDR, 1), target("spread 2", HDR, 1));
        let out = tex("creator", w, h, wgpu::TextureFormat::Rgba8UnormSrgb, 1);
        let out_view = out.create_view(&Default::default());
        let sm = module("scatter", include_str!("scatter.wgsl"));
        let g3 = {
            let t = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
            layout("scatter", &[e(0, S::FRAGMENT, t), e(1, S::FRAGMENT, t), e(2, S::FRAGMENT, t), e(3, S::FRAGMENT, unif)])
        };
        let pl3 = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("scatter"), bind_group_layouts: &[Some(&g3)], immediate_size: 0 });
        let full = |entry: &str, f: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl3),
                vertex: wgpu::VertexState { module: &sm, entry_point: Some("vs_full"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &sm,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: f, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let post_bind = |glow: &wgpu::TextureView| {
            let b = empty("scatter", 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
            let g = crate::view::Bound::new(dv, &wgpu::BindGroupDescriptor {
                label: Some("scatter"),
                layout: &g3,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&flat[0]) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(glow) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&flat[2]) },
                    wgpu::BindGroupEntry { binding: 3, resource: b.as_entire_binding() },
                ],
            });
            (g, b)
        };
        let on = crate::view::Each::new(dv, Canvas { ms, flat: flat.clone(), depth, blur: [blur.clone(), blur2.clone()] });
        let post = [post_bind(&flat[1]), post_bind(&blur), post_bind(&blur2)];
        let (spread, develop, world_pipe) = (
            full("fs_spread", HDR, None),
            full("fs_develop", wgpu::TextureFormat::Rgba8UnormSrgb, None),
            full("fs_world", HDR, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
        );
        let body_bg = body();
        let trail = reverse_z.then(|| crate::trail::Trail::new(dv, &p2, &corner, &flat[2], &crate::creator::inhand::vertex_layout(), w, h));
        let marks = empty("marks", (MARKS * std::mem::size_of::<Mark>()) as u64, st | wgpu::BufferUsages::COPY_DST);
        let sheet = dv.create_texture(&wgpu::TextureDescriptor { label: Some("labels"), size: wgpu::Extent3d { width: marks::SHEET.0 as u32, height: marks::SHEET.1 as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let flat_tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let gm = layout("marks", &[e(0, S::VERTEX, unif), e(1, S::VERTEX_FRAGMENT, store), e(2, S::VERTEX_FRAGMENT, flat_tex), e(3, S::FRAGMENT, flat_tex)]);
        let mark_bg = dv.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("marks"),
            layout: &gm,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: marks.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&flat[2]) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&sheet.create_view(&Default::default())) },
            ],
        });
        let mm = module("marks", include_str!("marks.wgsl"));
        let mark_pipe = dv.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: Some(&dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("marks"), bind_group_layouts: &[Some(&gm)], immediate_size: 0 })),
            vertex: wgpu::VertexState { module: &mm, entry_point: Some("vs_mark"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &mm, entry_point: Some("fs_mark"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8UnormSrgb, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        });
        let body_n = ib.len() as u32;
        let hand = crate::creator::inhand::Draw::new(dv, &g0, HDR, reverse_z);
        let stage = crate::creator::stage::Draw::new(dv, &g0, HDR, reverse_z);
        let cloth = [(); 3].map(|_| crate::creator::inhand::Draw::cloth(dv, &g0, HDR, reverse_z));
        let mut hand = hand;
        hand.wear = Some(Box::new(cloth[2].clone_shared()));
        let refined = (l2.n, ib.len() / 3);
        let impostors = std::cell::RefCell::new(if reverse_z {
            Some(crate::npc_imp::NpcImpostors::new(&gpu, d, &g2, &blank, HDR, reverse_z))
        } else {
            None
        });
        Studio { gpu, w, h, ub, cage, fine, fine_tables, base_buf: base, corner_buf: corner, body_bg, body_ib, body_n, fit_vb, fit_ib, bg, sun_bg, g0, g1, none_shadow: none, blank_day: blank, reverse_z, cmp, trail, tick: Default::default(), done: Default::default(), soak: Default::default(), stood, day_ub, day_bg: Default::default(), near_ub, near_bg, seed_pipe, seed_ub, seed_bg: Default::default(), seed_layout, pipes, shadow, on, spread, develop, world_pipe, post, out, out_view, tex_layout: g2, tex_cache: Default::default(), ribbon_cache: Default::default(), pressed: Default::default(), strand_layout: gs, levels: { let l = std::sync::Arc::new([l1, l2]); let _ = LEVELS.set(l.clone()); l }, paint, marks, sheet, mark_pipe, mark_bg, move_layout, lie, moves, air, smp, refined, hand, cloth, stage, impostors, prep_scratch: Default::default(), far: Default::default(), bent: Default::default() }
    }

    // the card, for what works something out on it (the cloth of atelier)
    pub fn card(&self) -> (wgpu::Device, wgpu::Queue) {
        (self.gpu.device.clone(), self.gpu.queue.clone())
    }

    // Create a lightweight per-NPC GPU state sharing all compiled pipelines, topology, and screen-size MRTs.
    pub fn make_char_gpu(&self, d: &Data) -> CharGpu {
        const NPC_SHADOW: u32 = 1024;
        let dv = &self.gpu.device;
        let st = wgpu::BufferUsages::STORAGE;
        let empty = |l: &str, n: u64, u: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some(l), size: n, usage: u, mapped_at_creation: false });
        let (n1, n2_cnt) = (self.levels[0].n, self.levels[1].n);
        let cage = empty("npc cage", d.nb as u64 * 16, st | wgpu::BufferUsages::COPY_DST);
        let p1 = empty("npc p1", n1 as u64 * 16, st);
        let p2 = empty("npc p2", n2_cnt as u64 * 16, st | wgpu::BufferUsages::COPY_SRC);
        let n2 = empty("npc n2", n2_cnt as u64 * 16, st);
        let paint = empty("npc paint", n2_cnt as u64 * 16, st | wgpu::BufferUsages::COPY_DST);
        let mk_fine = |idx: usize, src: &wgpu::Buffer, dst: &wgpu::Buffer| {
            let (ref pipe, _, groups) = self.fine[idx];
            let (ref s_buf, ref e_buf) = self.fine_tables[idx];
            let bg = dv.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("npc fine"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[src, s_buf, e_buf, dst]
                    .iter()
                    .enumerate()
                    .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
                    .collect::<Vec<_>>(),
            });
            (bg, groups)
        };
        let fine_bgs = [mk_fine(0, &cage, &p1), mk_fine(1, &p1, &p2), mk_fine(2, &p2, &n2)];
        let body_bg = dv.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("npc body"),
            layout: &self.g1,
            entries: &[&p2, &n2, &self.base_buf, &self.corner_buf, &paint]
                .iter()
                .enumerate()
                .map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() })
                .collect::<Vec<_>>(),
        });
        let fit_vb = empty("npc fitted", (d.fuv.len() * 44) as u64, wgpu::BufferUsages::VERTEX | st | wgpu::BufferUsages::COPY_DST);
        let air = empty("npc air", std::mem::size_of::<Air>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let shadow = dv
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("npc key shadow"),
                size: wgpu::Extent3d { width: NPC_SHADOW, height: NPC_SHADOW, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let ub = empty("npc studio", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let near_ub = [
            empty("npc near0", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
            empty("npc near1", std::mem::size_of::<U>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST),
        ];
        let day_ub = empty("npc daylight", std::mem::size_of::<crate::daylight::Day>() as u64, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let seed_ub = empty("npc shadow seed ub", 144, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let g0_bind = |buf_u: &wgpu::Buffer, s: &wgpu::TextureView| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: buf_u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(s) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.cmp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.smp) },
            ];
            let views = self.blank_day.views();
            if self.reverse_z {
                entries.extend(crate::daylight::entries(&day_ub, &views));
            }
            dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("npc studio"), layout: &self.g0, entries: &entries })
        };
        let bg = g0_bind(&ub, &shadow);
        let sun_bg = g0_bind(&ub, &self.none_shadow);
        let near_bg = [g0_bind(&near_ub[0], &self.none_shadow), g0_bind(&near_ub[1], &self.none_shadow)];
        let trail = self.trail.as_ref().map(|t| t.make_extra(dv, &p2, &self.corner_buf));
        CharGpu {
            ub,
            cage,
            fine_bgs,
            body_bg,
            fit_vb,
            paint,
            air,
            shadow,
            bg,
            sun_bg,
            near_ub,
            near_bg,
            day_ub,
            day_bg: Default::default(),
            seed_ub,
            seed_bg: Default::default(),
            soak: Default::default(),
            hand: self.hand.clone_shared(),
            wear: Default::default(),
            trail,
            done: Default::default(),
        }
    }

    // The clothes of somebody near by: nothing is worked out, their bones bend them on the card
    fn bend(&self, s: &Scene, on: &Bent, draw: &crate::creator::inhand::Draw, e: &mut wgpu::CommandEncoder) {
        let mut on = on.borrow_mut();
        match &s.atelier.worn {
            None => *on = None,
            Some(w) => {
                let (dv, q) = (&self.gpu.device, &self.gpu.queue);
                let who = (std::sync::Arc::as_ptr(w) as usize, s.rest.p.as_ptr() as usize, s.rest.height.to_bits());
                if on.as_ref().is_none_or(|x| x.0 != who) {
                    let bones: Vec<_> = w.home.iter().map(|h| h.on).collect();
                    *on = Some((who, crate::atelier::gpu::Light::new(dv, q, w.shared(dv), s.atelier.fitted.get_or_init(|| w.at_rest(s)), &bones, s.d.bones.len())));
                }
                let mut b = vec![];
                crate::npc_lod::bones(s, &s.pose, Vec3::ZERO, &mut b);
                on.as_ref().unwrap().1.step(q, e, &b);
            }
        }
        draw.adopt(on.as_ref().map(|x| x.1.drawn()));
    }
    // a colour for every point of the cage; a: how much it covers the skin
    pub fn paint(&self, c: &[[f32; 4]]) {
        self.gpu.queue.write_buffer(&self.paint, 0, bytemuck::cast_slice(&self.levels[1].apply(&self.levels[0].apply(c))));
    }
    pub fn paint_ready(&self, cg: &CharGpu, fine: &[[f32; 4]]) {
        self.gpu.queue.write_buffer(&cg.paint, 0, bytemuck::cast_slice(fine));
    }
    pub fn paint_extra(&self, cg: &CharGpu, c: &[[f32; 4]]) {
        self.gpu.queue.write_buffer(&cg.paint, 0, bytemuck::cast_slice(&self.levels[1].apply(&self.levels[0].apply(c))));
    }
    pub fn labels(&self, px: &[u8]) {
        let (w, h) = (marks::SHEET.0 as u32, marks::SHEET.1 as u32);
        self.gpu.queue.write_texture(self.sheet.as_image_copy(), px, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    }
    // the triangles of n strands with so many points each: all points, then every second one
    // (the same for everybody: it is made once for each number of points)
    fn ribbons(&self, per: usize) -> (wgpu::Buffer, [(u32, u32); 2]) {
        if let Some(r) = self.ribbon_cache.borrow().get(&per) {
            return r.clone();
        }
        let mut ix: Vec<u32> = vec![];
        let cuts = [1, 2].map(|step| {
            let from = ix.len() as u32;
            for k in 0..BUNDLE as usize {
                for a in (0..per - 1).step_by(step) {
                    let (a, b) = (((k * per + a) * 2) as u32, ((k * per + a + step) * 2) as u32);
                    ix.extend([a, a + 1, b, b, a + 1, b + 1]);
                }
            }
            (from, ((per - 1) / step * 6) as u32)
        });
        let r = (self.gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("strands"), contents: bytemuck::cast_slice(&ix), usage: wgpu::BufferUsages::INDEX }), cuts);
        self.ribbon_cache.borrow_mut().insert(per, r.clone());
        r
    }
    fn bind(&self, l: &wgpu::BindGroupLayout, b: &[&wgpu::Buffer]) -> wgpu::BindGroup {
        self.gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("strands"), layout: l, entries: &b.iter().enumerate().map(|(i, b)| wgpu::BindGroupEntry { binding: i as u32, resource: b.as_entire_binding() }).collect::<Vec<_>>() })
    }
    // lashes or brows
    pub fn hairs(&self, d: &Data, fit: usize, at: &[Vec3]) -> Hairs {
        self.hairs_with_vb(d, fit, at, &self.fit_vb)
    }
    pub fn hairs_for(&self, d: &Data, fit: usize, at: &[Vec3], cg: &CharGpu) -> Hairs {
        self.hairs_with_vb(d, fit, at, &cg.fit_vb)
    }
    fn hairs_with_vb(&self, d: &Data, fit: usize, at: &[Vec3], fit_vb: &wgpu::Buffer) -> Hairs {
        self.hairs_from(d, fit, crate::strands::grow(d, fit, at, &png(&format!("{}{}", DIR, d.fits[fit].tex))), fit_vb)
    }
    // the same, once they have been grown (on another thread)
    pub fn hairs_from(&self, d: &Data, fit: usize, s: crate::strands::Strands, fit_vb: &wgpu::Buffer) -> Hairs {
        let dv = &self.gpu.device;
        let buf = |b: &[u8], u: wgpu::BufferUsages| dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("strands"), contents: b, usage: u });
        let n = s.p.len() / s.per;
        let points = buf(bytemuck::cast_slice(&s.p), wgpu::BufferUsages::STORAGE);
        let out = dv.create_buffer(&wgpu::BufferDescriptor { label: Some("strands placed"), size: s.p.len().max(1) as u64 * 32, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let info = buf(bytemuck::cast_slice(&[s.per as u32, s.kind, s.width.to_bits(), d.fits[fit].v0 as u32, s.p.len() as u32, 0, 0, 0]), wgpu::BufferUsages::UNIFORM);
        let (ib, cuts) = self.ribbons(s.per);
        Hairs { fit, place: self.bind(&self.lie.get_bind_group_layout(0), &[&points, fit_vb, &self.fit_ib, &out, &info]), show: self.bind(&self.strand_layout, &[&out, &info]), cuts, n: std::cell::Cell::new(n as u32), per: s.per as u32, guides: 0, hang: None, ib, groom: None, last_finish: std::cell::Cell::new(None) }
    }
    // a head of hair
    pub fn style(&self, d: &Data, style: &groom::Style) -> Hairs {
        self.style_with_air(d, style, &self.air)
    }
    pub fn style_for(&self, d: &Data, style: &groom::Style, cg: &CharGpu) -> Hairs {
        self.style_with_air(d, style, &cg.air)
    }
    fn style_with_air(&self, d: &Data, style: &groom::Style, air: &wgpu::Buffer) -> Hairs {
        self.style_from(Groom::new(d, *style), air)
    }
    pub fn style_from(&self, g: Groom, air: &wgpu::Buffer) -> Hairs {
        let dv = &self.gpu.device;
        let (per, n) = (g.size.1, g.room());
        let (st, to) = (wgpu::BufferUsages::STORAGE, wgpu::BufferUsages::COPY_DST);
        let info = g.info();
        let gp = (info.guides as usize * groom::GPER) as u64;
        let buf = |l: &str, size: u64, u: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some(l), size, usage: u, mapped_at_creation: false });
        let (kids, rest, out, guide) = (buf("strands", n as u64 * 64, st | to), buf("guide hairs at rest", (gp + info.guides as u64) * 16, st | to), buf("strands placed", (n * per) as u64 * 32, st), buf("guide hairs", gp * 96, st | wgpu::BufferUsages::COPY_SRC));
        let ub = dv.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("style"), contents: bytemuck::bytes_of(&info), usage: wgpu::BufferUsages::UNIFORM | to });
        let (ib, cuts) = self.ribbons(per);
        Hairs { fit: usize::MAX, place: self.bind(&self.move_layout, &[&kids, &rest, &out, &ub, &guide, air]), show: self.bind(&self.strand_layout, &[&out, &ub]), cuts, n: std::cell::Cell::new(n as u32), per: per as u32, guides: info.guides, hang: Some(guide), ib, groom: Some((std::cell::RefCell::new(g), rest, kids, ub)), last_finish: std::cell::Cell::new(None) }
    }
    pub fn picture(&self, name: &str) -> Tex {
        if let Some(cached) = self.tex_cache.borrow().get(name) {
            return cached.clone();
        }
        ahead().lock().unwrap().seen.insert(name.to_string());
        #[cfg(test)]
        let _t = Late(name.to_string(), std::time::Instant::now());
        let d = &self.gpu.device;
        if name.ends_with(".bc7") {
            // a base skin: its colours, and the slope of its surface, which every colour of the same person shares
            let who = name.trim_end_matches(".bc7").rsplit('_').next().unwrap();
            return self.keep(name, &self.pressed(name, wgpu::TextureFormat::Bc7RgbaUnormSrgb), Some(&self.pressed(&format!("skinrelief_{}.bc5", who), wgpu::TextureFormat::Bc5RgUnorm)));
        }
        let (mut px, mut w, mut h) = ahead().lock().unwrap().pngs.remove(name).unwrap_or_else(|| png(&format!("{}{}", DIR, name)));
        let levels = 32 - w.max(h).leading_zeros();
        let t = d.create_texture(&wgpu::TextureDescriptor {
            label: Some(name),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for l in 0..levels {
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: l, origin: Default::default(), aspect: wgpu::TextureAspect::All },
                &px,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            // see-through pixels do not count for the colour, or hair gets pale edges
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            let mut o = vec![0u8; (nw * nh * 4) as usize];
            for y in 0..nh {
                for x in 0..nw {
                    let (mut c, mut a, mut plain) = ([0u32; 3], 0u32, [0u32; 3]);
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let i = (((y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)) * 4) as usize;
                        let al = px[i + 3] as u32;
                        a += al;
                        for k in 0..3 {
                            c[k] += px[i + k] as u32 * al;
                            plain[k] += px[i + k] as u32;
                        }
                    }
                    let i = ((y * nw + x) * 4) as usize;
                    for k in 0..3 {
                        o[i + k] = c[k].checked_div(a).unwrap_or(plain[k] / 4) as u8;
                    }
                    o[i + 3] = (a / 4) as u8;
                }
            }
            (px, w, h) = (o, nw, nh);
        }
        self.keep(name, &t.create_view(&Default::default()), None)
    }
    // relief: the slope of the surface; what has none gets a single level pixel, and the shader goes by its size
    fn keep(&self, name: &str, v: &wgpu::TextureView, relief: Option<&wgpu::TextureView>) -> Tex {
        let d = &self.gpu.device;
        let level = relief.is_none().then(|| {
            let size = wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
            d.create_texture(&wgpu::TextureDescriptor { label: Some("no relief"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rg8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default())
        });
        let r = relief.or(level.as_ref()).unwrap();
        let e = |binding, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let tex = Tex { bg: d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(name), layout: &self.tex_layout, entries: &[e(0, v), e(1, r)] }) };
        self.tex_cache.borrow_mut().insert(name.to_string(), tex.clone());
        tex
    }
    // a picture that tools/humanoit/pack.mjs has packed for the card, with all its smaller sizes: "SK4K", how many, the side of the first
    fn pressed(&self, name: &str, format: wgpu::TextureFormat) -> wgpu::TextureView {
        if let Some(v) = self.pressed.borrow().get(name) {
            return v.clone();
        }
        let f = ahead().lock().unwrap().files.remove(name).unwrap_or_else(|| std::fs::read(format!("{}{}", DIR, name)).unwrap_or_else(|e| panic!("{}{}: {}", DIR, name, e)));
        let n = |i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap());
        assert!(&f[..4] == b"SK4K", "{} is not a packed skin", name);
        let (levels, side) = (n(4), n(8));
        let t = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(name),
            size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut at = 12;
        for l in 0..levels {
            let w = side >> l;
            let row = w.div_ceil(4) * 16;
            let size = (row * w.div_ceil(4)) as usize;
            self.gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: l, origin: Default::default(), aspect: wgpu::TextureAspect::All },
                &f[at..at + size],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(w.div_ceil(4)) },
                wgpu::Extent3d { width: w.next_multiple_of(4), height: w.next_multiple_of(4), depth_or_array_layers: 1 },
            );
            at += size;
        }
        let v = t.create_view(&Default::default());
        self.pressed.borrow_mut().insert(name.to_string(), v.clone());
        v
    }

    pub fn draw(&self, s: &Scene, v: &View, time: f32) {
        let (gpu, q) = (&self.gpu, &self.gpu.queue);
        let d = &s.d;
        let doll = s.stage.doll;
        let mut calls: Vec<(usize, usize, i32, std::ops::Range<u32>)> = if doll { Vec::new() } else { Vec::with_capacity(s.worn.len()) };
        {
            let mut scr = self.prep_scratch.borrow_mut();
            if !doll {
                scr.cage.clear();
                scr.cage.extend(s.body.iter().map(|p| [p.x, p.y, p.z, 1.0]));
                q.write_buffer(&self.cage, 0, bytemuck::cast_slice(&scr.cage));
            }
            // the fitted parts are small: their normals are made here
            if !doll {
                for &(f, tex) in &s.worn {
                    let fit = &d.fits[f];
                    scr.p.clear();
                    d.skin_fit(&s.rest, &s.pose, fit, &mut scr.p);
                    let pn = scr.p.len();
                    scr.n.clear();
                    scr.n.resize(pn, Vec3::ZERO);
                    scr.along.clear();
                    scr.along.resize(pn, Vec3::ZERO); // the way the picture runs down: the way a strand grows
                    for t in d.ftri[fit.i0..fit.i0 + fit.ni].chunks(3) {
                        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                        let (e1, e2) = (scr.p[i1] - scr.p[i0], scr.p[i2] - scr.p[i0]);
                        let c = e1.cross(e2);
                        let (uv0, uv1, uv2) = (d.fuv[fit.v0 + i0], d.fuv[fit.v0 + i1], d.fuv[fit.v0 + i2]);
                        let (u1, u2) = ([uv1[0] - uv0[0], uv1[1] - uv0[1]], [uv2[0] - uv0[0], uv2[1] - uv0[1]]);
                        let det = u1[0] * u2[1] - u2[0] * u1[1];
                        let raw = (e2 * u1[0] - e1 * u2[0]) * det.signum();
                        let r2 = raw.length_squared();
                        let dir = if r2 > 1.0e-12 { raw * (c.length_squared() / r2).sqrt() } else { Vec3::ZERO };
                        for &i in t {
                            let w = d.fweld[fit.v0 + i as usize] as usize;
                            let qv = &mut scr.along[w];
                            *qv += if qv.dot(dir) < 0.0 { -dir } else { dir }; // a strand has no up or down
                            scr.n[w] += c;
                        }
                    }
                    scr.vb.clear();
                    calls.push((f, tex, fit.v0 as i32, fit.i0 as u32..(fit.i0 + fit.ni) as u32));
                    for i in 0..pn {
                        let w = d.fweld[fit.v0 + i] as usize;
                        let m = scr.n[w].normalize_or(Vec3::Y);
                        let uv = d.fuv[fit.v0 + i];
                        let a = scr.along[w].normalize_or_zero();
                        let p = scr.p[i];
                        scr.vb.push([p.x, p.y, p.z, m.x, m.y, m.z, uv[0], uv[1], a.x, a.y, a.z]);
                    }
                    q.write_buffer(&self.fit_vb, fit.v0 as u64 * 44, bytemuck::cast_slice(&scr.vb));
                }
            }
        }
        let mid = Vec3::new(v.on[0], v.at, v.on[1]);
        let [eye, fwd, right, up] = v.frame();
        let asp = self.w as f32 / self.h as f32;
        // the panel covers the left: the person stands in the middle of what is left
        let shift = Mat4::from_translation(Vec3::new(s.shift, 0.0, 0.0));
        let vp = shift * perspective(v.fov.to_radians(), asp, 0.05, 80.0) * look_at(eye, mid);
        let lamp = v.lamp.to_radians();
        let key = Vec3::new(lamp.sin() * 0.8, 0.62, lamp.cos() * 0.8).normalize();
        let c = Vec3::new(s.place.x, 0.95 + s.act.up, s.place.y); // light and shadow go along with the person
        let sun = Mat4::from_cols(Vec4::X / 1.3, Vec4::Y / 1.3, -Vec4::Z / 6.0, Vec4::W) * look_at(c + key * 3.0, c);
        let th = (v.fov.to_radians() * 0.5).tan();
        // a strand is an eighth of a millimetre: how many are worth drawing depends on how many pixels the head covers
        let head = s.pose.t[s.d.bone("head")];
        let fine = self.h as f32 * 0.5 / th / eye.distance(head).max(0.1); // pixels per metre there
        let share = (fine / 3500.0).clamp(0.22, 1.0);
        let cut = (fine < 1500.0) as usize;
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        let dt = s.tick.replace(0.0);
        // put somewhere else, they did not go there
        let led = head - s.led.replace(head);
        if !doll {
            self.ready_hair(s, &self.air, time, dt, led);
        }
        let u = U {
            vp: vp.to_cols_array_2d(),
            sun: sun.to_cols_array_2d(),
            eye: eye.extend(0.0).into(), // (the last: the share of dots left out while somebody is handed over to the crowd)
            right: right.extend(th).into(),
            up: up.extend(asp).into(),
            fwd: fwd.extend(s.reach).into(),
            key: key.extend(1.0).into(),
            skin: [s.c.tone, s.c.base.m[0], time, ((s.c.base.m[1] - 25.0) / 55.0).clamp(0.0, 1.0)],
            hair: [s.c.hair_dark, s.c.hair_red, s.c.hair_grey, share],
            pick: s.pick.into(),
            dye: [s.c.dye[0], s.c.dye[1], s.c.dye[2], 0.0],
            spot: [s.place.x, s.place.y, s.floor, self.h as f32],
            surface: s.c.detail[0..4].try_into().unwrap(),
            body_detail: s.c.detail[4..8].try_into().unwrap(),
            fiber: s.c.fiber,
            under: s.atelier.underwear(),
        };
        q.write_buffer(&self.ub, 0, bytemuck::bytes_of(&u));
        let scale = self.h as f32 * 0.5 / th;
        // sharp is the near side of what is looked at
        let focus = [(eye.distance(mid) - 0.09).max(0.2), v.lens * 0.016];
        for (i, dir) in [[1.0f32, 0.0], [0.0, 1.0], focus].iter().enumerate() {
            q.write_buffer(&self.post[i].1, 0, bytemuck::cast_slice(&[dir[0], dir[1], scale, if i < 2 { 0.0 } else { (time * 60.0).floor() % 64.0 * 5.588 }]));
        }

        if !doll {
            self.hand.ready(&gpu.device, q, &s.held);
        }
        for (draw, what) in self.cloth.iter().zip(s.atelier.drawn()) {
            draw.adopt(what);
        }
        // (somebody of the town, looked at in the creator)
        if s.atelier.card.is_none() && s.atelier.worn.is_some() {
            if self.far.get() {
                let (v, ix) = s.atelier.worn.as_ref().unwrap().from_afar(s);
                self.hand.mesh(&gpu.device, q, &v, &ix, 1);
            } else {
                let mut e = gpu.device.create_command_encoder(&Default::default());
                self.bend(s, &self.bent, &self.cloth[2], &mut e);
                q.submit([e.finish()]);
            }
        }
        self.stage.ready(&gpu.device, q, s);
        let mut e = gpu.device.create_command_encoder(&Default::default());
        if !doll {
            let mut p = e.begin_compute_pass(&Default::default());
            for (pipe, bg, n) in &self.fine {
                p.set_pipeline(pipe);
                p.set_bind_group(0, bg, &[]);
                p.dispatch_workgroups(*n, 1, 1);
            }
            for h in &s.hairs {
                p.set_bind_group(0, &h.place, &[]);
                if h.groom.is_none() {
                    p.set_pipeline(&self.lie);
                    p.dispatch_workgroups((h.n.get() * h.per).div_ceil(64), 1, 1);
                    continue;
                }
                for (pipe, n) in self.moves.iter().zip([(h.guides * groom::GPER as u32).div_ceil(64), h.guides.div_ceil(32), (drawn(h) * h.per).div_ceil(64)]) {
                    if n > 0 {
                        p.set_pipeline(pipe);
                        p.dispatch_workgroups(n.min(65535), n.div_ceil(65535), 1);
                    }
                }
            }
        }
        let skin = &s.pics[s.skin].1.bg;
        let solid = |k: &str| matches!(k, "eyes" | "teeth" | "tongue");
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("key shadow"), color_attachments: &[], depth_stencil_attachment: cleared(&self.shadow), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            p.set_bind_group(0, &self.sun_bg, &[]);
            p.set_bind_group(1, &self.body_bg, &[]);
            p.set_bind_group(2, skin, &[]);
            p.set_pipeline(&self.pipes[5]);
            p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
            if !doll {
                p.draw_indexed(0..self.body_n, 0, 0..1);
                self.hand.show(&mut p, true);
            }
            self.cloth.iter().for_each(|c| c.show(&mut p, true));
            self.stage.show(&mut p, true);
            p.set_pipeline(&self.pipes[6]);
            p.set_vertex_buffer(0, self.fit_vb.slice(..));
            p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
            let mut cur_tex: Option<usize> = None;
            for (f, t, v0, r) in &calls {
                if d.fits[*f].kind == "hair" {
                    if cur_tex != Some(*t) {
                        p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                        cur_tex = Some(*t);
                    }
                    p.draw_indexed(r.clone(), *v0, 0..1);
                }
            }
            p.set_pipeline(&self.pipes[8]);
            for h in s.hairs.iter().filter(|h| h.guides > 0 && !doll) {
                p.set_bind_group(3, &h.show, &[]);
                h.draw(&mut p, 1, drawn(h).min(24000)); // its shade is soft: fewer, thicker strands do
            }
        }
        {
            let at = |i: usize| Some(wgpu::RenderPassColorAttachment { view: &self.on.ms[i], depth_slice: None, resolve_target: Some(&self.on.flat[i]), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } });
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("studio"), color_attachments: &[at(0), at(1), at(2)], depth_stencil_attachment: cleared(&self.on.depth), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            p.set_bind_group(0, &self.bg, &[]);
            p.set_bind_group(1, &self.body_bg, &[]);
            p.set_bind_group(2, skin, &[]);
            p.set_pipeline(&self.pipes[0]);
            p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
            if !doll {
                p.draw_indexed(0..self.body_n, 0, 0..1);
                self.hand.show(&mut p, false);
            }
            self.cloth.iter().for_each(|c| c.show(&mut p, false));
            self.stage.show(&mut p, false);
            p.set_vertex_buffer(0, self.fit_vb.slice(..));
            p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
            // 0 solid parts, 1 the room, 2 strands, 3 the clear front of the eyes
            let mut cur_tex: Option<usize> = None;
            for stage in 0..4 {
                if stage == 3 {
                    p.set_pipeline(&self.pipes[7]);
                    for h in s.hairs.iter().filter(|_| !doll) {
                        p.set_bind_group(3, &h.show, &[]);
                        h.draw(&mut p, if h.guides > 0 { cut } else { 0 }, drawn(h));
                    }
                    p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
                }
                if stage == 1 {
                    p.set_pipeline(&self.pipes[4]);
                    p.draw(0..3, 0..1);
                }
                let mut pipe_set = false;
                for (f, t, v0, r) in &calls {
                    let kind = d.fits[*f].kind.as_str();
                    let go = match stage {
                        0 => solid(kind),
                        2 => kind == "hair", // the shell itself is only a guide for the strands
                        3 => kind == "eyes",
                        _ => false,
                    };
                    if !go {
                        continue;
                    }
                    let part = match (kind, stage) {
                        ("eyes", 0) => &s.ball[..],
                        ("eyes", _) => &s.cornea[..],
                        _ => std::slice::from_ref(r),
                    };
                    if !pipe_set {
                        p.set_pipeline(&self.pipes[[1, 4, 2, 3][stage]]);
                        pipe_set = true;
                    }
                    if cur_tex != Some(*t) {
                        p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                        cur_tex = Some(*t);
                    }
                    let k = match kind { "eyelashes" => 1, "eyebrows" => 2, "eyes" => 3, "teeth" | "tongue" => 4, _ => 0 };
                    for r in part {
                        p.draw_indexed(r.clone(), *v0, k..k + 1);
                    }
                }
            }
        }
        for (i, (pipe, to)) in [(&self.spread, &self.on.blur[0]), (&self.spread, &self.on.blur[1]), (&self.develop, &self.out_view)].into_iter().enumerate() {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("after"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, &self.post[i].0, &[]);
            p.draw(0..3, 0..1);
        }
        let n = s.marks.len().min(MARKS);
        if n > 0 {
            q.write_buffer(&self.marks, 0, bytemuck::cast_slice(&s.marks[..n]));
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("marks"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.out_view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.mark_pipe);
            p.set_bind_group(0, &self.mark_bg, &[]);
            p.draw(0..6, 0..n as u32);
        }
        q.submit(Some(e.finish()));
    }

    // The light of the world on the person, once per frame before draw_world_color. The views must stay the same ones
    pub fn daylight(&self, mut day: crate::daylight::Day, v: &crate::daylight::Views) {
        day.marks = self.soak.borrow().marks;
        self.gpu.queue.write_buffer(&self.day_ub, 0, bytemuck::bytes_of(&day));
        self.day_bg.get_or_init(|| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: self.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.shadow) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.cmp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.smp) },
            ];
            entries.extend(crate::daylight::entries(&self.day_ub, v));
            crate::view::Bound::new(&self.gpu.device, &wgpu::BindGroupDescriptor { label: Some("daylight"), layout: &self.g0, entries: &entries })
        });
    }

    // Last, once the person is in the world's depth: how far each of their pixels has moved since the frame before
    pub fn trail_world(&self, s: &Scene, e: &mut wgpu::CommandEncoder, prep: &WorldPrep, look: &crate::trail::Look, depth: &wgpu::TextureView, to: &wgpu::TextureView) {
        let b = s.d.bone("head");
        if let Some(t) = &self.trail {
            t.draw(&self.gpu.queue, e, look, (s.pose.t[b], s.pose.r[b]), depth, to, (!prep.doll).then_some((&self.body_ib, self.body_n, &self.hand)));
        }
    }

    // Step 1 (before near.draw): upload character pose/hair and run subdivision + strand compute.
    #[allow(clippy::too_many_arguments)]
    pub fn prep_world(
        &self,
        s: &Scene,
        e: &mut wgpu::CommandEncoder,
        vp: Mat4,
        eye: Vec3,
        fwd: Vec3,
        right: Vec3,
        up: Vec3,
        fov_y: f32,
        sun_dir: Vec3,
        exposure: f32,
        time: f32,
    ) -> WorldPrep {
        let (gpu, q) = (&self.gpu, &self.gpu.queue);
        let d = &s.d;
        // (nor is the first player drawn where the second one is too far off to see them)
        let doll = s.stage.doll || crate::view::place() > 0 && eye.distance(s.world_hips()) > crate::npc::SEEN;
        let (w, h) = (self.on.depth.texture().width(), self.on.depth.texture().height());
        // (the eye before this one has had it all done)
        let had = self.done.get().filter(|d| crate::view::place() > 0 && d.0 == crate::view::moment()).map(|d| d.1);
        let fresh = had.is_none();
        let mut calls: Vec<(usize, usize, i32, std::ops::Range<u32>)> = if doll { Vec::new() } else { Vec::with_capacity(s.worn.len()) };
        {
            let mut scr = self.prep_scratch.borrow_mut();
            if !doll && fresh {
                scr.cage.clear();
                scr.cage.extend(s.body.iter().map(|p| [p.x, p.y, p.z, 1.0]));
                q.write_buffer(&self.cage, 0, bytemuck::cast_slice(&scr.cage));
            }
            if !doll {
                for &(f, tex) in &s.worn {
                    let fit = &d.fits[f];
                    calls.push((f, tex, fit.v0 as i32, fit.i0 as u32..(fit.i0 + fit.ni) as u32));
                    if !fresh {
                        continue;
                    }
                    scr.p.clear();
                    d.skin_fit(&s.rest, &s.pose, fit, &mut scr.p);
                    let pn = scr.p.len();
                    scr.n.clear();
                    scr.n.resize(pn, Vec3::ZERO);
                    scr.along.clear();
                    scr.along.resize(pn, Vec3::ZERO);
                    for t in d.ftri[fit.i0..fit.i0 + fit.ni].chunks(3) {
                        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                        let (e1, e2) = (scr.p[i1] - scr.p[i0], scr.p[i2] - scr.p[i0]);
                        let c = e1.cross(e2);
                        let (uv0, uv1, uv2) = (d.fuv[fit.v0 + i0], d.fuv[fit.v0 + i1], d.fuv[fit.v0 + i2]);
                        let (u1, u2) = ([uv1[0] - uv0[0], uv1[1] - uv0[1]], [uv2[0] - uv0[0], uv2[1] - uv0[1]]);
                        let det = u1[0] * u2[1] - u2[0] * u1[1];
                        let raw = (e2 * u1[0] - e1 * u2[0]) * det.signum();
                        let r2 = raw.length_squared();
                        let dir = if r2 > 1.0e-12 { raw * (c.length_squared() / r2).sqrt() } else { Vec3::ZERO };
                        for &i in t {
                            let w = d.fweld[fit.v0 + i as usize] as usize;
                            let qv = &mut scr.along[w];
                            *qv += if qv.dot(dir) < 0.0 { -dir } else { dir };
                            scr.n[w] += c;
                        }
                    }
                    scr.vb.clear();
                    for i in 0..pn {
                        let w = d.fweld[fit.v0 + i] as usize;
                        let m = scr.n[w].normalize_or(Vec3::Y);
                        let uv = d.fuv[fit.v0 + i];
                        let a = scr.along[w].normalize_or_zero();
                        let p = scr.p[i];
                        scr.vb.push([p.x, p.y, p.z, m.x, m.y, m.z, uv[0], uv[1], a.x, a.y, a.z]);
                    }
                    q.write_buffer(&self.fit_vb, fit.v0 as u64 * 44, bytemuck::cast_slice(&scr.vb));
                }
            }
        }
        let asp = w as f32 / h as f32;
        let th = (fov_y * 0.5).tan();
        let mut key = sun_dir.normalize_or(Vec3::new(0.4, 0.7, 0.5).normalize());
        if key.y.abs() > 0.995 {
            key = Vec3::new(0.08, key.y.signum(), 0.0).normalize();
        }
        let root_b = s.d.bone("root");
        let head_b = s.d.bone("head");
        let hips = s.pose.t[root_b];
        let c = Vec3::new(hips.x, hips.y.max(s.act.ground() + 0.35), hips.z);
        let sun = Mat4::from_cols(Vec4::X / 1.3, Vec4::Y / 1.3, -Vec4::Z / 6.0, Vec4::W) * look_at(c + key * 3.0, c);
        let head = s.pose.t[head_b];
        let head_dist = eye.distance(head).max(0.1);
        let fine = h as f32 * 0.5 / th / head_dist;
        let share = (fine / 3500.0).clamp(0.22, 1.0);
        let cut = (fine < 1500.0) as usize;
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        let dt = s.tick.replace(0.0);
        let led = head - s.led.replace(head);
        if !doll && fresh {
            self.ready_hair(s, &self.air, time, dt, led);
        }
        let sun_strength = (sun_dir.y * 3.5).clamp(0.18, 1.0);
        let u = U {
            vp: vp.to_cols_array_2d(),
            sun: sun.to_cols_array_2d(),
            eye: eye.extend(0.0).into(),
            right: right.extend(th).into(),
            up: up.extend(asp).into(),
            fwd: fwd.extend(0.0).into(),
            key: key.extend(sun_strength).into(),
            skin: [s.c.tone, s.c.base.m[0], time, ((s.c.base.m[1] - 25.0) / 55.0).clamp(0.0, 1.0)],
            hair: [s.c.hair_dark, s.c.hair_red, s.c.hair_grey, share],
            pick: [0.0; 4],
            dye: [s.c.dye[0], s.c.dye[1], s.c.dye[2], s.hairs.iter().any(|h| h.guides > 0) as u32 as f32],
            spot: [s.place.x, s.place.y, s.act.ground(), h as f32],
            surface: s.c.detail[0..4].try_into().unwrap(),
            body_detail: s.c.detail[4..8].try_into().unwrap(),
            fiber: s.c.fiber,
            under: s.atelier.underwear(),
        };
        q.write_buffer(&self.ub, 0, bytemuck::bytes_of(&u));
        let scale = h as f32 * 0.5 / th;
        let _ = exposure;
        self.tick.set(self.tick.get() + 1);
        if fresh {
            self.soak.borrow_mut().step(s, time, self.stood);
        }
        let hdr_scale = 1.0f32; // daylight is in the world's own measure already
        for (i, dir) in [[1.0f32, 0.0], [0.0, 1.0], [hdr_scale, head_dist]].iter().enumerate() {
            // another noise every frame: the rebuild over time (taa.wgsl) averages it
            q.write_buffer(&self.post[i].1, 0, bytemuck::cast_slice(&[dir[0], dir[1], scale, (self.tick.get() % 64) as f32 * 5.588]));
        }

        if !doll {
            if fresh {
                self.hand.ready(&gpu.device, q, &s.held);
            }
            self.hand.wear.as_ref().unwrap().adopt(s.atelier.drawn()[2]);
        }
        if fresh {
            self.stage.ready(&gpu.device, q, s);
        }
        {
            if let Some(t) = self.trail.as_ref().filter(|_| fresh) {
                t.before(e, time, hips);
            }
            // (nearer to this eye than to the one before: more of their hair is wanted)
            if !doll && had.is_none_or(|h| h < share) {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("player skin+hair"), timestamp_writes: None });
                for (pipe, bg, n) in self.fine.iter().filter(|_| fresh) {
                    p.set_pipeline(pipe);
                    p.set_bind_group(0, bg, &[]);
                    p.dispatch_workgroups(*n, 1, 1);
                }
                for h in &s.hairs {
                    p.set_bind_group(0, &h.place, &[]);
                    if h.groom.is_none() {
                        p.set_pipeline(&self.lie);
                        p.dispatch_workgroups((h.n.get() * h.per).div_ceil(64), 1, 1);
                        continue;
                    }
                    for (pipe, n) in self.moves.iter().zip([(h.guides * groom::GPER as u32).div_ceil(64), h.guides.div_ceil(32), (drawn(h) * h.per).div_ceil(64)]).skip(if fresh { 0 } else { 2 }) {
                        if n > 0 {
                            p.set_pipeline(pipe);
                            p.dispatch_workgroups(n.min(65535), n.div_ceil(65535), 1);
                        }
                    }
                }
            }
        }
        if let Some(t) = self.trail.as_ref().filter(|_| fresh) {
            t.after(e);
        }
        self.done.set(Some((crate::view::moment(), had.unwrap_or(0.0).max(share))));
        WorldPrep { calls, doll, cut, share, sun_mat: sun, u }
    }

    // Step 2 (after world-only near.draw): project world tree/boulder/hill shadow maps into the character's 2048x2048 shadow map
    // so canopies, trunks, rocks, and hills cast dappled shadows directly onto her skin and hair.
    #[allow(clippy::too_many_arguments)]
    pub fn seed_world_shadow(
        &self,
        e: &mut wgpu::CommandEncoder,
        prep: &WorldPrep,
        near_sun_all: &wgpu::TextureView,
        near_m0: Mat4,
        near_r0: f32,
        casc_all: &wgpu::TextureView,
        casc_m0: Mat4,
        casc_r0: f32,
        near_on: bool,
        casc_on: bool,
    ) -> bool {
        if !near_on && !casc_on {
            return false;
        }
        let sun_inv = prep.sun_mat.inverse();
        let near_from_sun = if near_on { near_m0 * sun_inv } else { Mat4::ZERO };
        let casc_from_sun = if casc_on { casc_m0 * sun_inv } else { Mat4::ZERO };
        let mut data = [0.0f32; 36];
        data[0..16].copy_from_slice(&near_from_sun.to_cols_array());
        data[16..32].copy_from_slice(&casc_from_sun.to_cols_array());
        data[32..36].copy_from_slice(&[near_r0, casc_r0, if near_on { 1.0 } else { 0.0 }, if casc_on { 1.0 } else { 0.0 }]);
        self.gpu.queue.write_buffer(&self.seed_ub, 0, bytemuck::cast_slice(&data));
        let bg = self.seed_bg.get_or_init(|| {
            crate::view::Bound::new(&self.gpu.device, &wgpu::BindGroupDescriptor {
                label: Some("world shadow seed bg"),
                layout: &self.seed_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: self.seed_ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(near_sun_all) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(casc_all) },
                ],
            })
        });
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("player world shadow seed"),
            color_attachments: &[],
            depth_stencil_attachment: cleared(&self.shadow),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.seed_pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..3, 0..1);
        true
    }

    // Step 3 (immediately after seed_world_shadow): stamp the character's 214k body + strand hair into `near.sun_l[layer]`
    // so terrain, grass, wildflowers, rocks, logs, and trunks all receive crisp 1.75 cm real-time character shadows!
    pub fn cast_world_shadow(
        &self,
        s: &Scene,
        e: &mut wgpu::CommandEncoder,
        prep: &WorldPrep,
        target_view: &wgpu::TextureView,
        layer: usize,
        light_vp: Mat4,
    ) {
        let mut nu = prep.u;
        nu.sun = light_vp.to_cols_array_2d();
        self.gpu.queue.write_buffer(&self.near_ub[layer], 0, bytemuck::bytes_of(&nu));
        let skin = &s.pics[s.skin].1.bg;
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * prep.share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("player cast near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, &self.near_bg[layer], &[]);
        p.set_bind_group(1, &self.body_bg, &[]);
        p.set_bind_group(2, skin, &[]);
        p.set_pipeline(&self.pipes[5]);
        p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
        if !prep.doll {
            p.draw_indexed(0..self.body_n, 0, 0..1);
            self.hand.show(&mut p, true);
        }
        self.stage.show(&mut p, true);
        p.set_pipeline(&self.pipes[6]);
        p.set_vertex_buffer(0, self.fit_vb.slice(..));
        p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
        let mut cur_tex: Option<usize> = None;
        for (f, t, v0, r) in &prep.calls {
            if s.d.fits[*f].kind == "hair" {
                if cur_tex != Some(*t) {
                    p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                    cur_tex = Some(*t);
                }
                p.draw_indexed(r.clone(), *v0, 0..1);
            }
        }
        p.set_pipeline(&self.pipes[8]);
        for h in s.hairs.iter().filter(|h| h.guides > 0 && !prep.doll) {
            p.set_bind_group(3, &h.show, &[]);
            h.draw(&mut p, 1, drawn(h).min(18000));
        }
    }

    // Step 4 (after main world pass): render character self-shadow (preserving seeded world shadows if enabled),
    // then shade skin + SSS + eyes + hair into the world's 4x MSAA reverse-Z depth & linear HDR buffer.
    pub fn draw_world_color(
        &self,
        s: &Scene,
        e: &mut wgpu::CommandEncoder,
        prep: &WorldPrep,
        world_depth: &wgpu::TextureView,
        world_hdr: &wgpu::TextureView,
        seeded_world_shadow: bool,
    ) {
        let d = &s.d;
        let skin = &s.pics[s.skin].1.bg;
        let solid = |k: &str| matches!(k, "eyes" | "teeth" | "tongue");
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * prep.share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        {
            let depth_load = if seeded_world_shadow { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) };
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("player key shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow,
                    depth_ops: Some(wgpu::Operations { load: depth_load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, &self.sun_bg, &[]);
            p.set_bind_group(1, &self.body_bg, &[]);
            p.set_bind_group(2, skin, &[]);
            p.set_pipeline(&self.pipes[5]);
            p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
            if !prep.doll {
                p.draw_indexed(0..self.body_n, 0, 0..1);
                self.hand.show(&mut p, true);
            }
            self.stage.show(&mut p, true);
            p.set_pipeline(&self.pipes[6]);
            p.set_vertex_buffer(0, self.fit_vb.slice(..));
            p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
            let mut cur_tex: Option<usize> = None;
            for (f, t, v0, r) in &prep.calls {
                if d.fits[*f].kind == "hair" {
                    if cur_tex != Some(*t) {
                        p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                        cur_tex = Some(*t);
                    }
                    p.draw_indexed(r.clone(), *v0, 0..1);
                }
            }
            p.set_pipeline(&self.pipes[8]);
            for h in s.hairs.iter().filter(|h| h.guides > 0 && !prep.doll) {
                p.set_bind_group(3, &h.show, &[]);
                h.draw(&mut p, 1, drawn(h).min(24000));
            }
        }
        {
            let at = |i: usize| Some(wgpu::RenderPassColorAttachment { view: &self.on.ms[i], depth_slice: None, resolve_target: Some(&self.on.flat[i]), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } });
            let depth_att = Some(wgpu::RenderPassDepthStencilAttachment {
                view: world_depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            });
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("player world"), color_attachments: &[at(0), at(1), at(2)], depth_stencil_attachment: depth_att, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            p.set_bind_group(0, self.day_bg.get().map_or(&self.bg, |b| b), &[]);
            p.set_bind_group(1, &self.body_bg, &[]);
            p.set_bind_group(2, skin, &[]);
            p.set_pipeline(&self.pipes[0]);
            p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
            if !prep.doll {
                p.draw_indexed(0..self.body_n, 0, 0..1);
                self.hand.show(&mut p, false);
            }
            self.stage.show(&mut p, false);
            p.set_vertex_buffer(0, self.fit_vb.slice(..));
            p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
            let mut cur_tex: Option<usize> = None;
            for stage in [0usize, 2, 3] {
                if stage == 3 {
                    p.set_pipeline(&self.pipes[7]);
                    for h in s.hairs.iter().filter(|_| !prep.doll) {
                        p.set_bind_group(3, &h.show, &[]);
                        h.draw(&mut p, if h.guides > 0 { prep.cut } else { 0 }, drawn(h));
                    }
                    p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
                }
                let mut pipe_set = false;
                for (f, t, v0, r) in &prep.calls {
                    let kind = d.fits[*f].kind.as_str();
                    let go = match stage {
                        0 => solid(kind),
                        2 => kind == "hair",
                        3 => kind == "eyes",
                        _ => false,
                    };
                    if !go {
                        continue;
                    }
                    let part = match (kind, stage) {
                        ("eyes", 0) => &s.ball[..],
                        ("eyes", _) => &s.cornea[..],
                        _ => std::slice::from_ref(r),
                    };
                    if !pipe_set {
                        p.set_pipeline(&self.pipes[[1, 4, 2, 3][stage]]);
                        pipe_set = true;
                    }
                    if cur_tex != Some(*t) {
                        p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                        cur_tex = Some(*t);
                    }
                    let k = match kind { "eyelashes" => 1, "eyebrows" => 2, "eyes" => 3, "teeth" | "tongue" => 4, _ => 0 };
                    for r in part {
                        p.draw_indexed(r.clone(), *v0, k..k + 1);
                    }
                }
            }
        }
        for (i, to) in [(&self.on.blur[0]), (&self.on.blur[1])].into_iter().enumerate() {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("player sss"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.spread);
            p.set_bind_group(0, &self.post[i].0, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("player composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: world_hdr, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.world_pipe);
            p.set_bind_group(0, &self.post[2].0, &[]);
            p.draw(0..3, 0..1);
        }
    }

    // ---- Multi-character (NPC) world rendering using shared Studio pipelines, MRTs, SSS, and TAA trail
    pub fn daylight_extra(&self, cg: &CharGpu, mut day: crate::daylight::Day, v: &crate::daylight::Views) {
        day.marks = cg.soak.borrow().marks;
        self.gpu.queue.write_buffer(&cg.day_ub, 0, bytemuck::bytes_of(&day));
        cg.day_bg.get_or_init(|| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: cg.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&cg.shadow) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.cmp) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.smp) },
            ];
            entries.extend(crate::daylight::entries(&cg.day_ub, v));
            crate::view::Bound::new(&self.gpu.device, &wgpu::BindGroupDescriptor { label: Some("npc daylight"), layout: &self.g0, entries: &entries })
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prep_extra(
        &self,
        cg: &CharGpu,
        s: &Scene,
        e: &mut wgpu::CommandEncoder,
        vp: Mat4,
        eye: Vec3,
        fwd: Vec3,
        right: Vec3,
        up: Vec3,
        fov_y: f32,
        sun_dir: Vec3,
        exposure: f32,
        time: f32,
    ) -> WorldPrep {
        let _ = exposure;
        let (gpu, q) = (&self.gpu, &self.gpu.queue);
        let d = &s.d;
        let doll = s.stage.doll;
        let (w, h) = (self.on.depth.texture().width(), self.on.depth.texture().height());
        // (the eye before this one has had it all done)
        let had = cg.done.get().filter(|d| crate::view::place() > 0 && d.0 == crate::view::moment()).map(|d| d.1);
        let fresh = had.is_none();
        let mut calls: Vec<(usize, usize, i32, std::ops::Range<u32>)> = if doll { Vec::new() } else { Vec::with_capacity(s.worn.len()) };
        {
            let mut scr = self.prep_scratch.borrow_mut();
            if !doll && fresh {
                scr.cage.clear();
                scr.cage.extend(s.body.iter().map(|p| [p.x, p.y, p.z, 1.0]));
                q.write_buffer(&cg.cage, 0, bytemuck::cast_slice(&scr.cage));
            }
            if !doll {
                for &(f, tex) in &s.worn {
                    let fit = &d.fits[f];
                    calls.push((f, tex, fit.v0 as i32, fit.i0 as u32..(fit.i0 + fit.ni) as u32));
                    if !fresh {
                        continue;
                    }
                    scr.p.clear();
                    d.skin_fit(&s.rest, &s.pose, fit, &mut scr.p);
                    let pn = scr.p.len();
                    scr.n.clear();
                    scr.n.resize(pn, Vec3::ZERO);
                    scr.along.clear();
                    scr.along.resize(pn, Vec3::ZERO);
                    for t in d.ftri[fit.i0..fit.i0 + fit.ni].chunks(3) {
                        let (i0, i1, i2) = (t[0] as usize, t[1] as usize, t[2] as usize);
                        let (e1, e2) = (scr.p[i1] - scr.p[i0], scr.p[i2] - scr.p[i0]);
                        let c = e1.cross(e2);
                        let (uv0, uv1, uv2) = (d.fuv[fit.v0 + i0], d.fuv[fit.v0 + i1], d.fuv[fit.v0 + i2]);
                        let (u1, u2) = ([uv1[0] - uv0[0], uv1[1] - uv0[1]], [uv2[0] - uv0[0], uv2[1] - uv0[1]]);
                        let det = u1[0] * u2[1] - u2[0] * u1[1];
                        let raw = (e2 * u1[0] - e1 * u2[0]) * det.signum();
                        let r2 = raw.length_squared();
                        let dir = if r2 > 1.0e-12 { raw * (c.length_squared() / r2).sqrt() } else { Vec3::ZERO };
                        for &i in t {
                            let w = d.fweld[fit.v0 + i as usize] as usize;
                            let qv = &mut scr.along[w];
                            *qv += if qv.dot(dir) < 0.0 { -dir } else { dir };
                            scr.n[w] += c;
                        }
                    }
                    scr.vb.clear();
                    for i in 0..pn {
                        let w = d.fweld[fit.v0 + i] as usize;
                        let m = scr.n[w].normalize_or(Vec3::Y);
                        let uv = d.fuv[fit.v0 + i];
                        let a = scr.along[w].normalize_or_zero();
                        let p = scr.p[i];
                        scr.vb.push([p.x, p.y, p.z, m.x, m.y, m.z, uv[0], uv[1], a.x, a.y, a.z]);
                    }
                    q.write_buffer(&cg.fit_vb, fit.v0 as u64 * 44, bytemuck::cast_slice(&scr.vb));
                }
            }
        }
        let asp = w as f32 / h as f32;
        let th = (fov_y * 0.5).tan();
        let mut key = sun_dir.normalize_or(Vec3::new(0.4, 0.7, 0.5).normalize());
        if key.y.abs() > 0.995 {
            key = Vec3::new(0.08, key.y.signum(), 0.0).normalize();
        }
        let root_b = s.d.bone("root");
        let head_b = s.d.bone("head");
        let hips = s.pose.t[root_b];
        let c = Vec3::new(hips.x, hips.y.max(s.act.ground() + 0.35), hips.z);
        let sun = Mat4::from_cols(Vec4::X / 1.3, Vec4::Y / 1.3, -Vec4::Z / 6.0, Vec4::W) * look_at(c + key * 3.0, c);
        let head = s.pose.t[head_b];
        let head_dist = eye.distance(head).max(0.1);
        let fine = h as f32 * 0.5 / th / head_dist;
        let share = (fine / 4200.0).clamp(0.18, 0.85);
        let cut = (fine < 1800.0) as usize;
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        let dt = s.tick.replace(0.0);
        let led = head - s.led.replace(head);
        if !doll && fresh {
            self.ready_hair(s, &cg.air, time, dt, led);
        }
        let sun_strength = (sun_dir.y * 3.5).clamp(0.18, 1.0);
        let u = U {
            vp: vp.to_cols_array_2d(),
            sun: sun.to_cols_array_2d(),
            eye: eye.extend(s.handed).into(),
            right: right.extend(th).into(),
            up: up.extend(asp).into(),
            fwd: fwd.extend(0.0).into(),
            key: key.extend(sun_strength).into(),
            skin: [s.c.tone, s.c.base.m[0], time, ((s.c.base.m[1] - 25.0) / 55.0).clamp(0.0, 1.0)],
            hair: [s.c.hair_dark, s.c.hair_red, s.c.hair_grey, share],
            pick: [0.0; 4],
            dye: [s.c.dye[0], s.c.dye[1], s.c.dye[2], s.hairs.iter().any(|h| h.guides > 0) as u32 as f32],
            spot: [s.place.x, s.place.y, s.act.ground(), h as f32],
            surface: s.c.detail[0..4].try_into().unwrap(),
            body_detail: s.c.detail[4..8].try_into().unwrap(),
            fiber: s.c.fiber,
            under: s.atelier.underwear(),
        };
        q.write_buffer(&cg.ub, 0, bytemuck::bytes_of(&u));
        if fresh {
            cg.soak.borrow_mut().step(s, time, self.stood);
        }
        if !doll && fresh {
            cg.hand.ready(&gpu.device, q, &s.held);
            self.bend(s, &cg.wear, cg.hand.wear.as_ref().unwrap(), e);
        }
        {
            if let Some(t) = cg.trail.as_ref().filter(|_| fresh) {
                t.before(e, time, hips);
            }
            // (nearer to this eye than to the one before: more of their hair is wanted)
            if !doll && had.is_none_or(|h| h < share) {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("npc skin+hair"), timestamp_writes: None });
                for (idx, (bg, n)) in cg.fine_bgs.iter().enumerate().filter(|_| fresh) {
                    p.set_pipeline(&self.fine[idx].0);
                    p.set_bind_group(0, bg, &[]);
                    p.dispatch_workgroups(*n, 1, 1);
                }
                for h in &s.hairs {
                    p.set_bind_group(0, &h.place, &[]);
                    if h.groom.is_none() {
                        p.set_pipeline(&self.lie);
                        p.dispatch_workgroups((h.n.get() * h.per).div_ceil(64), 1, 1);
                        continue;
                    }
                    for (pipe, n) in self.moves.iter().zip([(h.guides * groom::GPER as u32).div_ceil(64), h.guides.div_ceil(32), (drawn(h) * h.per).div_ceil(64)]).skip(if fresh { 0 } else { 2 }) {
                        if n > 0 {
                            p.set_pipeline(pipe);
                            p.dispatch_workgroups(n.min(65535), n.div_ceil(65535), 1);
                        }
                    }
                }
            }
        }
        if let Some(t) = cg.trail.as_ref().filter(|_| fresh) {
            t.after(e);
        }
        cg.done.set(Some((crate::view::moment(), had.unwrap_or(0.0).max(share))));
        WorldPrep { calls, doll, cut, share, sun_mat: sun, u }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn seed_extra_shadow(
        &self,
        cg: &CharGpu,
        e: &mut wgpu::CommandEncoder,
        prep: &WorldPrep,
        near_sun_all: &wgpu::TextureView,
        near_m0: Mat4,
        near_r0: f32,
        casc_all: &wgpu::TextureView,
        casc_m0: Mat4,
        casc_r0: f32,
        near_on: bool,
        casc_on: bool,
    ) -> bool {
        if !near_on && !casc_on {
            return false;
        }
        let sun_inv = prep.sun_mat.inverse();
        let near_from_sun = if near_on { near_m0 * sun_inv } else { Mat4::ZERO };
        let casc_from_sun = if casc_on { casc_m0 * sun_inv } else { Mat4::ZERO };
        let mut data = [0.0f32; 36];
        data[0..16].copy_from_slice(&near_from_sun.to_cols_array());
        data[16..32].copy_from_slice(&casc_from_sun.to_cols_array());
        data[32..36].copy_from_slice(&[near_r0, casc_r0, if near_on { 1.0 } else { 0.0 }, if casc_on { 1.0 } else { 0.0 }]);
        self.gpu.queue.write_buffer(&cg.seed_ub, 0, bytemuck::cast_slice(&data));
        let bg = cg.seed_bg.get_or_init(|| {
            crate::view::Bound::new(&self.gpu.device, &wgpu::BindGroupDescriptor {
                label: Some("npc world shadow seed bg"),
                layout: &self.seed_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: cg.seed_ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(near_sun_all) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(casc_all) },
                ],
            })
        });
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("npc world shadow seed"),
            color_attachments: &[],
            depth_stencil_attachment: cleared(&cg.shadow),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_pipeline(&self.seed_pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..3, 0..1);
        true
    }

    pub fn cast_extra_shadow(
        &self,
        cg: &CharGpu,
        s: &Scene,
        e: &mut wgpu::CommandEncoder,
        prep: &WorldPrep,
        target_view: &wgpu::TextureView,
        layer: usize,
        light_vp: Mat4,
    ) {
        let mut nu = prep.u;
        nu.sun = light_vp.to_cols_array_2d();
        self.gpu.queue.write_buffer(&cg.near_ub[layer], 0, bytemuck::bytes_of(&nu));
        let skin = &s.pics[s.skin].1.bg;
        let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * prep.share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("npc cast near shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, &cg.near_bg[layer], &[]);
        p.set_bind_group(1, &cg.body_bg, &[]);
        p.set_bind_group(2, skin, &[]);
        p.set_pipeline(&self.pipes[5]);
        p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
        if !prep.doll {
            p.draw_indexed(0..self.body_n, 0, 0..1);
            cg.hand.show(&mut p, true);
        }
        p.set_pipeline(&self.pipes[6]);
        p.set_vertex_buffer(0, cg.fit_vb.slice(..));
        p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
        let mut cur_tex: Option<usize> = None;
        for (f, t, v0, r) in &prep.calls {
            if s.d.fits[*f].kind == "hair" {
                if cur_tex != Some(*t) {
                    p.set_bind_group(2, &s.pics[*t].1.bg, &[]);
                    cur_tex = Some(*t);
                }
                p.draw_indexed(r.clone(), *v0, 0..1);
            }
        }
        p.set_pipeline(&self.pipes[8]);
        for h in s.hairs.iter().filter(|h| h.guides > 0 && !prep.doll) {
            p.set_bind_group(3, &h.show, &[]);
            h.draw(&mut p, 1, drawn(h).min(12000));
        }
    }

    pub fn blank_day(&self) -> &crate::daylight::Blank {
        &self.blank_day
    }

    pub fn cast_impostor_shadow(
        &self,
        e: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        layer: usize,
        light_vp: Mat4,
    ) {
        let imp = self.impostors.borrow();
        if let Some(imp) = imp.as_ref() {
            imp.cast_shadow(&self.gpu, e, target_view, layer, light_vp);
        }
    }

    // Batched color + SSS + composite for Player + all visible Hero NPCs + all Crowd Impostors in one 4x MSAA pass!
    #[allow(clippy::too_many_arguments)]
    pub fn draw_world_color_all(
        &self,
        s: &Scene,
        prep: &WorldPrep,
        extras: &[(&Scene, &CharGpu, &WorldPrep)],
        e: &mut wgpu::CommandEncoder,
        world_depth: &wgpu::TextureView,
        world_hdr: &wgpu::TextureView,
        seeded_world_shadow: bool,
    ) {
        let has_impostors = self.impostors.borrow().as_ref().is_some_and(|i| i.any());
        if extras.is_empty() && !has_impostors {
            self.draw_world_color(s, e, prep, world_depth, world_hdr, seeded_world_shadow);
            return;
        }
        let depth_load = if seeded_world_shadow { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) };
        let render_key_shadow = |e: &mut wgpu::CommandEncoder,
                                 label: &str,
                                 shadow_view: &wgpu::TextureView,
                                 sun_bg: &wgpu::BindGroup,
                                 body_bg: &wgpu::BindGroup,
                                 fit_vb: &wgpu::Buffer,
                                 hand: &crate::creator::inhand::Draw,
                                 show_stage: bool,
                                 sc: &Scene,
                                 pr: &WorldPrep,
                                 max_hair: u32| {
            let skin = &sc.pics[sc.skin].1.bg;
            let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * pr.share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: shadow_view,
                    depth_ops: Some(wgpu::Operations { load: depth_load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, sun_bg, &[]);
            p.set_bind_group(1, body_bg, &[]);
            p.set_bind_group(2, skin, &[]);
            p.set_pipeline(&self.pipes[5]);
            p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
            if !pr.doll {
                p.draw_indexed(0..self.body_n, 0, 0..1);
                hand.show(&mut p, true);
            }
            if show_stage {
                self.stage.show(&mut p, true);
            }
            p.set_pipeline(&self.pipes[6]);
            p.set_vertex_buffer(0, fit_vb.slice(..));
            p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
            let mut cur_tex: Option<usize> = None;
            for (f, t, v0, r) in &pr.calls {
                if sc.d.fits[*f].kind == "hair" {
                    if cur_tex != Some(*t) {
                        p.set_bind_group(2, &sc.pics[*t].1.bg, &[]);
                        cur_tex = Some(*t);
                    }
                    p.draw_indexed(r.clone(), *v0, 0..1);
                }
            }
            p.set_pipeline(&self.pipes[8]);
            for h in sc.hairs.iter().filter(|h| h.guides > 0 && !pr.doll) {
                p.set_bind_group(3, &h.show, &[]);
                h.draw(&mut p, 1, drawn(h).min(max_hair));
            }
        };

        render_key_shadow(e, "player key shadow", &self.shadow, &self.sun_bg, &self.body_bg, &self.fit_vb, &self.hand, true, s, prep, 24000);
        for (ns, cg, np) in extras {
            render_key_shadow(e, "npc key shadow", &cg.shadow, &cg.sun_bg, &cg.body_bg, &cg.fit_vb, &cg.hand, false, ns, np, 14000);
        }

        // Single 4x MSAA MRT color pass for Player + Hero NPCs + all Crowd Impostors sharing world_depth
        {
            let imp_ref = self.impostors.borrow();
            let at = |i: usize| Some(wgpu::RenderPassColorAttachment { view: &self.on.ms[i], depth_slice: None, resolve_target: Some(&self.on.flat[i]), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard } });
            let depth_att = Some(wgpu::RenderPassDepthStencilAttachment {
                view: world_depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            });
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("characters world"), color_attachments: &[at(0), at(1), at(2)], depth_stencil_attachment: depth_att, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            let draw_one = |p: &mut wgpu::RenderPass<'_>,
                            g0_bg: &wgpu::BindGroup,
                            body_bg: &wgpu::BindGroup,
                            fit_vb: &wgpu::Buffer,
                            hand: &crate::creator::inhand::Draw,
                            show_stage: bool,
                            sc: &Scene,
                            pr: &WorldPrep| {
                let d = &sc.d;
                let skin = &sc.pics[sc.skin].1.bg;
                let solid = |k: &str| matches!(k, "eyes" | "teeth" | "tongue");
                let drawn = |h: &Hairs| if h.guides > 0 { ((h.n.get() as f32 * pr.share).ceil() as u32).min(h.n.get()) } else { h.n.get() };
                p.set_bind_group(0, g0_bg, &[]);
                p.set_bind_group(1, body_bg, &[]);
                p.set_bind_group(2, skin, &[]);
                p.set_pipeline(&self.pipes[0]);
                p.set_index_buffer(self.body_ib.slice(..), wgpu::IndexFormat::Uint32);
                if !pr.doll {
                    p.draw_indexed(0..self.body_n, 0, 0..1);
                    hand.show(p, false);
                }
                if show_stage {
                    self.stage.show(p, false);
                }
                p.set_vertex_buffer(0, fit_vb.slice(..));
                p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
                let mut cur_tex: Option<usize> = None;
                for stage in [0usize, 2, 3] {
                    if stage == 3 {
                        p.set_pipeline(&self.pipes[7]);
                        for h in sc.hairs.iter().filter(|_| !pr.doll) {
                            p.set_bind_group(3, &h.show, &[]);
                            h.draw(p, if h.guides > 0 { pr.cut } else { 0 }, drawn(h));
                        }
                        p.set_index_buffer(self.fit_ib.slice(..), wgpu::IndexFormat::Uint32);
                    }
                    let mut pipe_set = false;
                    for (f, t, v0, r) in &pr.calls {
                        let kind = d.fits[*f].kind.as_str();
                        let go = match stage {
                            0 => solid(kind),
                            2 => kind == "hair",
                            3 => kind == "eyes",
                            _ => false,
                        };
                        if !go {
                            continue;
                        }
                        let part = match (kind, stage) {
                            ("eyes", 0) => &sc.ball[..],
                            ("eyes", _) => &sc.cornea[..],
                            _ => std::slice::from_ref(r),
                        };
                        if !pipe_set {
                            p.set_pipeline(&self.pipes[[1, 4, 2, 3][stage]]);
                            pipe_set = true;
                        }
                        if cur_tex != Some(*t) {
                            p.set_bind_group(2, &sc.pics[*t].1.bg, &[]);
                            cur_tex = Some(*t);
                        }
                        let k = match kind { "eyelashes" => 1, "eyebrows" => 2, "eyes" => 3, "teeth" | "tongue" => 4, _ => 0 };
                        for r in part {
                            p.draw_indexed(r.clone(), *v0, k..k + 1);
                        }
                    }
                }
            };
            draw_one(&mut p, self.day_bg.get().map_or(&self.bg, |b| b), &self.body_bg, &self.fit_vb, &self.hand, true, s, prep);
            for (ns, cg, np) in extras {
                draw_one(&mut p, cg.day_bg.get().map_or(&cg.bg, |b| b), &cg.body_bg, &cg.fit_vb, &cg.hand, false, ns, np);
            }
            if let Some(imp) = imp_ref.as_ref() {
                imp.draw_in_pass(&mut p);
            }
        }
        for (i, to) in [(&self.on.blur[0]), (&self.on.blur[1])].into_iter().enumerate() {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("characters sss"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.spread);
            p.set_bind_group(0, &self.post[i].0, &[]);
            p.draw(0..3, 0..1);
        }
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("characters composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: world_hdr, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.world_pipe);
            p.set_bind_group(0, &self.post[2].0, &[]);
            p.draw(0..3, 0..1);
        }
    }

    pub fn trail_world_all(
        &self,
        s: &Scene,
        prep: &WorldPrep,
        extras: &[(&Scene, &CharGpu, &WorldPrep)],
        e: &mut wgpu::CommandEncoder,
        look: &crate::trail::Look,
        depth: &wgpu::TextureView,
        to: &wgpu::TextureView,
    ) {
        let b = s.d.bone("head");
        if let Some(t) = &self.trail {
            let ex: Vec<_> = extras
                .iter()
                .filter_map(|(_, cg, np)| {
                    if np.doll {
                        return None;
                    }
                    cg.trail.as_ref().map(|te| (te, &self.body_ib, self.body_n, &cg.hand))
                })
                .collect();
            t.draw_many(&self.gpu.queue, e, look, (s.pose.t[b], s.pose.r[b]), depth, to, (!prep.doll).then_some((&self.body_ib, self.body_n, &self.hand)), &ex);
        }
    }

    // where the guide hairs are, from the joint of the head: for measuring how hair moves
    // what moves the hair of one person in this picture, and their style if it changed
    fn ready_hair(&self, s: &Scene, air_buf: &wgpu::Buffer, time: f32, dt: f32, led: Vec3) {
        let q = &self.gpu.queue;
        let hd = s.d.bone("head");
        let head = s.pose.t[hd];
        let went = dt > 0.0 && led.length_squared() < 0.49;
        let mut air = Air {
            time: [dt, (dt * 240.0).ceil().clamp(1.0, 16.0), time, s.still as u32 as f32],
            wind: s.breeze().extend(2.0 * s.c.hair_gravity).into(),
            hold: [0.55 + 0.9 * s.c.hold, 0.0, 0.0, 0.0],
            head: head.extend(0.0).into(),
            turn: s.pose.r[hd].into(),
            cap: [[0.0; 4]; 8],
            mid: s.skull.0.extend(0.0).into(),
            moved: if went { led.extend(0.0).into() } else { [0.0; 4] },
            flow: (-s.going).extend(s.gone).into(),
            trunk: [[0.0; 4]; 4],
            skull: std::array::from_fn(|i| std::array::from_fn(|k| s.skull.1[i * 4 + k])),
            rind: [[0.0; 4]; rind::ROUND * rind::ROWS / 4],
        };
        for (c, (a, b, r)) in air.cap.chunks_mut(2).zip(s.caps()) {
            c[0] = a.extend(r).into();
            c[1] = b.extend(0.0).into();
            air.hold[1] += 1.0;
        }
        if let Some(r) = &s.rind {
            let now = (r.at.0 - head, r.at.1);
            let was = s.borne.replace(Some(now)).filter(|w| went && w.0.distance(now.0) < 0.3).unwrap_or(now);
            let was = (was.0, if was.1.dot(now.1) < 0.0 { -was.1 } else { was.1 });
            air.trunk = [now.0.extend(1.0).into(), now.1.into(), was.0.extend(0.0).into(), was.1.into()];
            bytemuck::cast_slice_mut::<_, f32>(&mut air.rind).copy_from_slice(&r.out);
        }
        q.write_buffer(air_buf, 0, bytemuck::bytes_of(&air));
        let head_j = s.rest.j[hd];
        let finish = [s.c.fiber[2], s.c.fiber[3]];
        for (h, (g, rest, kids, info)) in s.hairs.iter().filter_map(|h| Some((h, h.groom.as_ref()?))) {
            let mut g = g.borrow_mut();
            let mut combed = false;
            if let Some((r, k)) = g.comb(&s.rest, head_j, &s.c.style, &s.c.dabs) {
                h.n.set(g.count as u32);
                q.write_buffer(rest, 0, bytemuck::cast_slice(&r));
                q.write_buffer(kids, 0, bytemuck::cast_slice(&k));
                combed = true;
            }
            if combed || h.last_finish.get() != Some(finish) {
                let mut params = g.info();
                params.finish = finish;
                q.write_buffer(info, 0, bytemuck::bytes_of(&params));
                h.last_finish.set(Some(finish));
            }
        }
    }
    // moves the hair by dt and draws nothing (creator hair)
    pub fn only_hair(&self, s: &Scene, time: f32) {
        let head = s.pose.t[s.d.bone("head")];
        let (dt, led) = (s.tick.replace(0.0), head - s.led.replace(head));
        self.ready_hair(s, &self.air, time, dt, led);
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            for h in s.hairs.iter().filter(|h| h.groom.is_some()) {
                p.set_bind_group(0, &h.place, &[]);
                for (pipe, n) in self.moves.iter().zip([(h.guides * groom::GPER as u32).div_ceil(64), h.guides.div_ceil(32)]) {
                    p.set_pipeline(pipe);
                    p.dispatch_workgroups(n, 1, 1);
                }
            }
        }
        self.gpu.queue.submit(Some(e.finish()));
    }
    pub fn guides(&self, h: &Hairs) -> Vec<Vec<Vec3>> {
        let Some(b) = &h.hang else { return vec![] };
        let rb = self.gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("read"), size: b.size(), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(b, 0, &rb, 0, b.size());
        self.gpu.queue.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&self.gpu);
        let m = rb.slice(..).get_mapped_range().unwrap();
        bytemuck::cast_slice::<u8, [[f32; 4]; 6]>(&m).chunks(groom::GPER).map(|g| g.iter().map(|p| Vec3::new(p[2][0], p[2][1], p[2][2])).collect()).collect()
    }
    pub fn pixels(&self) -> Vec<u8> {
        let bpr = (self.w * 4).next_multiple_of(256);
        let rb = self.gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("read"), size: (bpr * self.h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(self.h) };
        e.copy_texture_to_buffer(self.out.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout }, wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 });
        self.gpu.queue.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&self.gpu);
        let m = rb.slice(..).get_mapped_range().unwrap();
        (0..self.h as usize).flat_map(|y| m[y * bpr as usize..y * bpr as usize + self.w as usize * 4].to_vec()).collect()
    }
}
fn cleared(view: &wgpu::TextureView) -> Option<wgpu::RenderPassDepthStencilAttachment<'_>> {
    Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None })
}
fn look_at(eye: Vec3, at: Vec3) -> Mat4 {
    let f = (at - eye).normalize();
    let r = f.cross(Vec3::Y).normalize();
    let u = r.cross(f);
    Mat4::from_cols(Vec4::new(r.x, u.x, -f.x, 0.0), Vec4::new(r.y, u.y, -f.y, 0.0), Vec4::new(r.z, u.z, -f.z, 0.0), Vec4::new(-r.dot(eye), -u.dot(eye), f.dot(eye), 1.0))
}
fn perspective(fov: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
    let k = 1.0 / (fov * 0.5).tan();
    Mat4::from_cols(Vec4::X * k / aspect, Vec4::Y * k, Vec4::new(0.0, 0.0, far / (near - far), -1.0), Vec4::new(0.0, 0.0, near * far / (near - far), 0.0))
}

static LEVELS: std::sync::OnceLock<std::sync::Arc<[human::Level; 2]>> = std::sync::OnceLock::new();
// a colour for every point of the cage, as the fine skin needs it
pub fn finer(c: &[[f32; 4]]) -> Option<Vec<[f32; 4]>> {
    let l = LEVELS.get()?;
    Some(l[1].apply(&l[0].apply(c)))
}
// Pictures another thread has read for the one that draws, each of them once: the disk and the unpacking would hold up the picture
#[derive(Default)]
struct Ahead {
    files: std::collections::HashMap<String, Vec<u8>>,
    pngs: std::collections::HashMap<String, (Vec<u8>, u32, u32)>,
    seen: std::collections::HashSet<String>,
}
fn ahead() -> &'static std::sync::Mutex<Ahead> {
    static ALL: std::sync::OnceLock<std::sync::Mutex<Ahead>> = std::sync::OnceLock::new();
    ALL.get_or_init(Default::default)
}
pub fn read_ahead(name: &str) {
    let mut l = vec![name.to_string()];
    if let Some(who) = name.strip_suffix(".bc7").and_then(|n| n.rsplit('_').next()) {
        l.push(format!("skinrelief_{who}.bc5"));
    }
    for n in l {
        if !ahead().lock().unwrap().seen.insert(n.clone()) {
            continue;
        }
        let path = format!("{DIR}{n}");
        if n.ends_with(".png") {
            let p = png(&path);
            ahead().lock().unwrap().pngs.insert(n, p);
        } else if let Ok(f) = std::fs::read(path) {
            ahead().lock().unwrap().files.insert(n, f);
        }
    }
}
#[cfg(test)]
struct Late(String, std::time::Instant);
#[cfg(test)]
impl Drop for Late {
    fn drop(&mut self) {
        println!("PICTURE {} {:.0} ms", self.0, self.1.elapsed().as_secs_f32() * 1000.0);
    }
}
