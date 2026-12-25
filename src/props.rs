// What lies and grows on the ground: fallen wood, stones, ferns, herbs (propscom.wgsl has the overview). Everything happens on the GPU:
// a cell decides what it holds when it comes into reach, a cull fills one indirect draw per mesh and level of detail.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Own, Swap, Twin};

const SLOTS: u32 = 256 * 256 + 160 * 160;
pub const LOOSE: u32 = 256; // and so many that somebody has picked up (PALL in propscom.wgsl)
const CAP: u32 = 1024; // instances per mesh and level of detail
const SCAP: u32 = 512; // and per mesh in a shadow map
const ICAP: u32 = 16384; // impostors
const VIEWS: u32 = 8; // baked views per side, and texels per side of one: PV_N, PV_T in propscom.wgsl
const VIEW_T: u32 = 64;
#[path = "snap.rs"]
pub mod snap;
#[derive(Clone, Copy, Debug, Default)]
pub struct Debris {
    pub pos: glam::Vec3,   // world center of solid collider
    pub rot: glam::Quat,   // world orientation matching prop_basis
    pub half: glam::Vec3,  // local half-extents (scaled)
    pub radius: f32,       // horizontal bounding radius
    pub top: f32,          // world-space top surface Y
    pub kind: u32,         // 1 branch, 2 log, 3 stump, 5 big rock, 6 rock, 7 boulder
    pub slot: u32,         // its place in the table on the graphics card
    pub tag: u32,
    pub grown: Grown,
}
// What has to be known of a scanned thing to draw it somewhere else than where it grew
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grown {
    pub mesh: u32,
    pub scale: f32,
    pub look: [u32; 2], // moss, dry, snow; how much forest is over it
    pub mid: glam::Vec3, // the middle of it from where the mesh begins
    pub solid: f32,      // how much of it there is, cubic metres
    pub grip: (glam::Vec3, f32), // where a hand closes round it, from its middle, and how thick it is there
}
// A place where something grew that somebody has taken: nothing grows there again
#[derive(Clone, Copy, Debug)]
pub struct Taken {
    pub slot: u32,
    pub tag: u32,
    pub cell: glam::IVec2,
}
fn grid(slot: u32) -> (i32, f32) {
    if slot >= 256 * 256 { (160, 7.0) } else { (256, 1.6) }
}
// which cell of the world this place in the table stands for when the camera is at `cam` (prop_cell in propscom.wgsl)
pub fn cell(slot: u32, cam: glam::Vec2) -> glam::IVec2 {
    let (n, wide) = grid(slot);
    let sl = (if slot >= 256 * 256 { slot - 256 * 256 } else { slot }) as i32;
    let base = (cam / wide).floor().as_ivec2() - n / 2;
    let d = glam::IVec2::new(sl % n, sl / n) - base;
    base + glam::IVec2::new(d.x.rem_euclid(n), d.y.rem_euclid(n))
}

// the land and the amount of debris as propsgen.wgsl counts them
pub fn made(gen: f32, debris: f32) -> [u32; 2] {
    [gen as u32, (debris * 100.0) as u32]
}
// What propsgen.wgsl writes at a place it has looked after: with this in it, it leaves the place as it is. The two have to agree
pub fn tag(slot: u32, cell: glam::IVec2, made: [u32; 2]) -> u32 {
    let hash = |x: u32| {
        let h = x.wrapping_mul(747796405).wrapping_add(2891336453);
        let h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
        (h >> 22) ^ h
    };
    let key = hash((cell.x as u32).wrapping_mul(73856093) ^ hash((cell.y as u32).wrapping_mul(19349663).wrapping_add(7)));
    let key = key ^ if slot >= 256 * 256 { 0x5bd1e995 } else { 0 };
    hash(key ^ made[0].wrapping_mul(2654435761) ^ made[1].wrapping_mul(40503)) | 1
}

#[derive(Clone)]
pub struct Props {
    imp: wgpu::RenderPipeline,
    bg_imp: view::Bound,
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    args0: Vec<[u32; 5]>,
    sargs0: Vec<[u32; 5]>,
    args: Vec<wgpu::Buffer>,           // the view, then shadow cascades 0 and 1
    pipes: [wgpu::ComputePipeline; 4], // place, pick, pick casters, clamp
    bg_gen: view::Bound,
    bg_pick: Vec<view::Bound>,
    bg_clamp: Vec<view::Bound>,
    draw: wgpu::RenderPipeline,
    bg_draw: view::Bound,
    pre: (wgpu::RenderPipeline, view::Bound), // their depth alone, first
    shadow: wgpu::RenderPipeline,
    bg_shadow: Vec<view::Bound>,
    nargs: Vec<wgpu::Buffer>,
    pipe_npick: wgpu::ComputePipeline,
    bg_npick: Vec<view::Bound>,
    bg_nclamp: Vec<view::Bound>,
    nsun: wgpu::RenderPipeline,
    ntop: wgpu::RenderPipeline,
    nsky: wgpu::RenderPipeline,
    bg_nsun: Vec<view::Bound>,
    bg_ntop: Vec<view::Bound>,
    bg_nsky: Vec<view::Bound>,
    // the shore (shore.rs): what lies there, as a hindrance to the water, as seen through it, and as carried by it
    pipe_spick: wgpu::ComputePipeline,
    bg_spick: view::Bound,
    bg_sclamp: view::Bound,
    shargs: wgpu::Buffer,
    stop: (wgpu::RenderPipeline, view::Bound),
    sunder: (wgpu::RenderPipeline, view::Bound),
    pdrift: (wgpu::ComputePipeline, view::Bound),
    // fast local solid-debris gather for player + ragdoll collision
    pipe_near: wgpu::ComputePipeline,
    bg_near: view::Bound,
    near_q: wgpu::Buffer,
    near_out: wgpu::Buffer,
    near_long: u64,
    info_cpu: Vec<[f32; 4]>,
    box_cpu: Vec<(glam::Vec3, glam::Vec3)>,
    form_cpu: Vec<(f32, glam::Vec3, f32)>, // of each mesh: how much of it there is, where a hand gets round it, how thick it is there
    slots: wgpu::Buffer,
    whole: u32,                  // so many meshes grow by themselves; after them come the halves of broken branches
    many: std::cell::Cell<usize>, // how many of all of them are drawn: the halves only when there are some
    moves: std::cell::RefCell<(f32, Vec<u32>)>, // counts how often something taken or loose has changed; the loose ones as they are
    swept: std::cell::Cell<(glam::IVec2, glam::IVec2, usize, usize, [u32; 2])>, // for which cells the taken places were emptied, how many; how many loose ones there were; the making of the land that was for
}
pub struct Shared<'a> {
    pub shore: &'a shore::Shore,
    pub g: &'a wgpu::Buffer,
    pub inst: &'a wgpu::Buffer,
    pub hmap: &'a wgpu::Buffer,
    pub shadow: &'a wgpu::TextureView,
    pub shadow_samp: &'a wgpu::Sampler,
    pub near: &'a near::Near,
    pub land: &'a wgpu::TextureView,
    pub gi: (&'a wgpu::TextureView, &'a wgpu::TextureView, &'a wgpu::Sampler),
    pub tlas: Option<(&'a wgpu::Tlas, &'a wgpu::Tlas)>,
    pub clouds: &'a rt_clouds::RtClouds,
    pub prev: &'a wgpu::Buffer,
    pub hiz: (&'a wgpu::TextureView, &'a wgpu::TextureView),
    pub fmt: wgpu::TextureFormat,
    pub ms: wgpu::MultisampleState,
}
impl Twin for Props {
    fn twin(&self, s: &Swap) -> Props {
        Props { slots: self.slots.twin(s), many: Default::default(), moves: Default::default(), swept: Default::default(), ..self.clone() }
    }
}
impl Props {
    pub fn new(gpu: &Gpu, s: &Shared) -> Option<Props> {
        let dir = std::env::var("PROPS_DIR").unwrap_or("assets/props".into());
        let (raw, whole) = match std::fs::read(format!("{}/props.bin", dir)) {
            Ok(r) => snap::load(&r), // and the halves of broken branches after them
            Err(_) => {
                println!("no debris: {}/props.bin is missing (tools/fetch_scans.py, props_mesh.py, props_tex.py)", dir);
                return None;
            }
        };
        let d = &gpu.device;
        let u = |o: usize| u32::from_le_bytes(raw[o..o + 4].try_into().unwrap());
        let f = |o: usize| f32::from_bits(u(o));
        let (n, nv, ni) = (u(0), u(4) as usize, u(8) as usize);
        let (mut info, mut kinds) = (Vec::new(), [[0u32; 4]; 16]);
        let (mut args0, mut sargs0) = (Vec::new(), Vec::new());
        for m in 0..n {
            let o = 12 + m as usize * 48;
            let kind = u(o + 4) as usize;
            if kinds[kind][1] == 0 {
                kinds[kind][0] = m;
            }
            if m < whole {
                kinds[kind][1] += 1;
            }
            info.push([f(o + 8), f(o + 12), f(o + 32), kind as f32]);
            for l in 0..2 {
                args0.push([u(o + 20 + l * 8), 0, u(o + 16 + l * 8), 0, (m * 2 + l as u32) * CAP]);
            }
            sargs0.push([u(o + 28), 0, u(o + 24), 0, m * SCAP]);
        }
        let vo = 12 + n as usize * 48;
        let layers = raw[vo..vo + nv * 28].chunks(28).map(|v| v[24]).max().unwrap() as u32 + 1;
        let init = |label, contents: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let vb = init("prop vertices", &raw[vo..vo + nv * 28], wgpu::BufferUsages::VERTEX);
        let ib = init("prop indices", &raw[vo + nv * 28..vo + nv * 28 + ni * 4], wgpu::BufferUsages::INDEX);
        let info_cpu = info.clone();
        let info = init("prop meshes", bytemuck::cast_slice(&info), wgpu::BufferUsages::STORAGE);
        let kinds = init("prop kinds", bytemuck::cast_slice(&kinds), wgpu::BufferUsages::UNIFORM);
        let sto = |size: u64, extra| d.create_buffer(&wgpu::BufferDescriptor { label: Some("props"), size, usage: wgpu::BufferUsages::STORAGE | extra, mapped_at_creation: false });
        let slots = d.own_buffer(&wgpu::BufferDescriptor { label: Some("debris"), size: (SLOTS + LOOSE) as u64 * 32, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let lists: Vec<wgpu::Buffer> = (0..3).map(|k| sto(if k == 0 { n * 2 * CAP + ICAP } else { n * SCAP } as u64 * 4, wgpu::BufferUsages::empty())).collect();
        let args: Vec<wgpu::Buffer> = (0..3).map(|k| sto(if k == 0 { n * 2 + 1 } else { n } as u64 * 20, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST)).collect();
        let sel: Vec<wgpu::Buffer> = (0..3u32)
            .map(|k| init("prop pass", bytemuck::cast_slice(&if k == 0 { [0, n * 2, CAP, ICAP] } else { [k - 1, n, SCAP, 0] }), wgpu::BufferUsages::UNIFORM))
            .collect();
        // textures: block-compressed, layer by layer, mip by mip
        let tex = |file: &str, format| {
            let data = std::fs::read(format!("{}/{}", dir, file)).expect("prop textures missing (run: python tools/props_tex.py)");
            tex::blocks(gpu, "prop textures", &data, format, 2048, layers, 12).unwrap_or_else(|| panic!("{} does not fit props.bin: run props_mesh.py and props_tex.py again", file))
        };
        let alb = tex("alb.bc3", wgpu::TextureFormat::Bc3RgbaUnormSrgb);
        let nrm = tex("nrm.bc5", wgpu::TextureFormat::Bc5RgUnorm);
        let sur = tex("sur.bc5", wgpu::TextureFormat::Bc5RgUnorm);
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let com = include_str!("propscom.wgsl").to_string();
        // PIMP_FROM=metres: impostors from there on whatever the size, to hold them against the meshes
        let com = match std::env::var("PIMP_FROM") {
            Ok(m) => com.replace("return max(clamp(r * 42.0, 14.0, 90.0), prop_near(r) * 1.4);", &format!("return {:.1};", m.parse::<f32>().unwrap())),
            _ => com,
        };
        let com = com.as_str();
        let gen_mod = shader(gpu, "props place", &format!("{}\n{}\n{}\n{}", far_ground(), include_str!("treesnear.wgsl"), com, include_str!("propsgen.wgsl")));
        let cull_mod = shader(gpu, "props pick", &format!("{}\n{}\n{}", include_str!("occl.wgsl"), com, include_str!("propscull.wgsl")));
        let draw_mod = shader(gpu, "props", &format!("{}\n{}", com, include_str!("props.wgsl")));
        let comp = |m: &wgpu::ShaderModule, e: &str| {
            d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: None, module: m, entry_point: Some(e), compilation_options: Default::default(), cache: None })
        };
        let pipes = [comp(&gen_mod, "pgen"), comp(&cull_mod, "pcull"), comp(&cull_mod, "pscull"), comp(&cull_mod, "pclamp")];
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Snorm8x4, 3 => Uint8x4];
        let targets = [Some(wgpu::ColorTargetState::from(s.fmt))];
        let highest = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Max };
        let tops = [Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R16Float, blend: Some(wgpu::BlendState { color: highest, alpha: highest }), write_mask: wgpu::ColorWrites::ALL })];
        let render = |vs: &str, fs: Option<&str>, cmp: Option<wgpu::CompareFunction>, multisample, targets: &[Option<wgpu::ColorTargetState>]| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &draw_mod,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 28, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })],
                },
                primitive: Default::default(),
                depth_stencil: cmp.map(|cmp| wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(cmp != wgpu::CompareFunction::Equal),
                    depth_compare: Some(cmp),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample,
                fragment: fs.map(|e| wgpu::FragmentState { module: &draw_mod, entry_point: Some(e), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let draw = render("vs_prop", Some("fs_prop"), Some(wgpu::CompareFunction::Equal), wgpu::MultisampleState { alpha_to_coverage_enabled: false, ..s.ms }, &targets);
        let none = [Some(wgpu::ColorTargetState { format: s.fmt, blend: None, write_mask: wgpu::ColorWrites::empty() })];
        let pre = render("vs_prop", Some("fs_prop_pre"), Some(wgpu::CompareFunction::Greater), s.ms, &none);
        let shadow = render("vs_pshadow", None, Some(wgpu::CompareFunction::Less), Default::default(), &[]);
        let draw1 = render("vs_prop", Some("fs_prop_one"), Some(wgpu::CompareFunction::Greater), Default::default(), &targets);
        let top1 = render("vs_nshore", Some("fs_nshore"), None, Default::default(), &tops);
        let nsun = render("vs_nsun", Some("fs_nsun"), Some(wgpu::CompareFunction::Less), Default::default(), &[]);
        let ntop = render("vs_ntop", Some("fs_ntop"), None, Default::default(), &tops);
        let sky_mod = shader(gpu, "near sky", include_str!("propsao.wgsl"));
        let nsky = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("near sky"),
            layout: None,
            vertex: wgpu::VertexState { module: &sky_mod, entry_point: Some("vs_nao"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &sky_mod, entry_point: Some("fs_nao"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::R8Unorm.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let pipe_npick = comp(&cull_mod, "pnear");
        let group = |layout: wgpu::BindGroupLayout, bufs: &[(u32, &wgpu::Buffer)], more: &[wgpu::BindGroupEntry]| {
            let mut entries: Vec<wgpu::BindGroupEntry> = bufs.iter().map(|(binding, x)| wgpu::BindGroupEntry { binding: *binding, resource: x.as_entire_binding() }).collect();
            entries.extend_from_slice(more);
            landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("props"), layout: &layout, entries: &entries })
        };
        let bg_gen = group(pipes[0].get_bind_group_layout(0), &[(0, s.g), (1, s.inst), (80, &slots), (81, &kinds), (82, &info)], &[]);
        let tv = |binding: u32, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let bg_pick = (0..3)
            .map(|k| {
                let more: Vec<wgpu::BindGroupEntry> = if k == 0 {
                    vec![
                        wgpu::BindGroupEntry { binding: 48, resource: s.prev.as_entire_binding() },
                        tv(49, s.hiz.0),
                        tv(51, s.hiz.1),
                    ]
                } else {
                    Vec::new()
                };
                group(pipes[if k == 0 { 1 } else { 2 }].get_bind_group_layout(0), &[(0, s.g), (80, &slots), (82, &info), (83, &lists[k]), (84, &args[k]), (10, &sel[k])], &more)
            })
            .collect();
        let bg_clamp = (0..3).map(|k| group(pipes[3].get_bind_group_layout(0), &[(84, &args[k]), (10, &sel[k])], &[])).collect();
        let sm = |binding: u32, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(v) };
        let nsel0 = init("shore pass", bytemuck::cast_slice(&[0, n * 2, CAP, 0]), wgpu::BufferUsages::UNIFORM);
        let cloud_sh = s.clouds.shadow_entries();
        let mut shown = [&[sm(9, s.shadow_samp), tv(52, s.gi.0), tv(53, s.gi.1), sm(54, s.gi.2), tv(85, &alb), tv(86, &nrm), tv(87, &sur), sm(88, &samp), tv(89, &s.near.sun), tv(94, s.land), wgpu::BindGroupEntry { binding: 90, resource: s.near.ub.as_entire_binding() }][..], &s.shore.entries(&[167, 168, 169]), &cloud_sh[..]].concat();
        if let Some((t, ct)) = s.tlas {
            shown.push(wgpu::BindGroupEntry { binding: 120, resource: t.as_binding() });
            shown.push(wgpu::BindGroupEntry { binding: 121, resource: ct.as_binding() });
        } else {
            shown.push(tv(8, s.shadow));
        }
        let bg_draw = group(draw.get_bind_group_layout(0), &[(0, s.g), (11, s.hmap), (80, &slots), (82, &info), (83, &lists[0]), (10, &sel[0])], &shown);
        let few = [&[sm(9, s.shadow_samp), sm(54, s.gi.2), tv(94, s.land), tv(85, &alb), sm(88, &samp)][..], &cloud_sh[..]].concat();
        let few: Vec<_> = few.into_iter().filter(|e| e.binding != 9).collect();
        let bg_pre = group(pre.get_bind_group_layout(0), &[(0, s.g), (11, s.hmap), (80, &slots), (82, &info), (83, &lists[0]), (10, &sel[0])], &few);
        let pre = (pre, bg_pre);
        let (shlist, shargs) = (sto(n as u64 * 2 * CAP as u64 * 4, wgpu::BufferUsages::empty()), sto(n as u64 * 40, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST));
        let pipe_spick = comp(&cull_mod, "pshore");
        let bg_spick = group(pipe_spick.get_bind_group_layout(0), &[(0, s.g), (80, &slots), (82, &info), (83, &shlist), (84, &shargs), (10, &sel[0]), (169, &s.shore.ub)], &[]);
        let bg_sclamp = group(pipes[3].get_bind_group_layout(0), &[(84, &shargs), (10, &nsel0)], &[]);
        let bg = group(top1.get_bind_group_layout(0), &[(80, &slots), (82, &info), (83, &shlist), (169, &s.shore.ub)], &[]);
        let stop = (top1, bg);
        let bg = group(draw1.get_bind_group_layout(0), &[(0, s.g), (11, s.hmap), (80, &slots), (82, &info), (83, &shlist), (10, &sel[0])], &shown);
        let sunder = (draw1, bg);
        let drift_mod = shader(gpu, "loose wood", &format!("{}\n{}", com, include_str!("propsdrift.wgsl")));
        let p = comp(&drift_mod, "pdrift");
        let bg = group(p.get_bind_group_layout(0), &[(0, s.g), (80, &slots), (82, &info), (169, &s.shore.ub)], &s.shore.entries(&[168, 176, 182]));
        let pdrift = (p, bg);
        let nlists: Vec<wgpu::Buffer> = (0..2).map(|_| sto(n as u64 * 2 * CAP as u64 * 4, wgpu::BufferUsages::empty())).collect();
        let nargs: Vec<wgpu::Buffer> = (0..2).map(|_| sto(n as u64 * 40, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST)).collect();
        let nsel: Vec<wgpu::Buffer> = (0..2u32).map(|k| init("near pass", bytemuck::cast_slice(&[k, n * 2, CAP, 0]), wgpu::BufferUsages::UNIFORM)).collect();
        let nub = &s.near.ub;
        let bg_npick = (0..2).map(|k| group(pipe_npick.get_bind_group_layout(0), &[(0, s.g), (80, &slots), (82, &info), (83, &nlists[k]), (84, &nargs[k]), (10, &nsel[k]), (90, nub)], &[])).collect();
        let bg_nclamp = (0..2).map(|k| group(pipes[3].get_bind_group_layout(0), &[(84, &nargs[k]), (10, &nsel[k])], &[])).collect();
        let near_g = |p: &wgpu::RenderPipeline| -> Vec<view::Bound> {
            (0..2).map(|k| group(p.get_bind_group_layout(0), &[(0, s.g), (80, &slots), (82, &info), (83, &nlists[k]), (10, &nsel[k]), (90, nub)], &[tv(85, &alb), sm(88, &samp)])).collect()
        };
        let (bg_nsun, bg_ntop) = (near_g(&nsun), near_g(&ntop));
        let bg_nsky = (0..2).map(|k| group(nsky.get_bind_group_layout(0), &[(10, &nsel[k]), (90, nub)], &[tv(92, &s.near.hgt)])).collect();
        let bg_shadow = (1..3).map(|k| group(shadow.get_bind_group_layout(0), &[(0, s.g), (80, &slots), (83, &lists[k]), (10, &sel[k])], &[])).collect();
        println!("debris: {} scanned meshes and {} halves of broken branches, {}k triangles, {} texture layers", whole, n - whole, ni / 3000, layers);
        // the impostors: bounds of each mesh, its views, the quad that shows them
        let mut bound: Vec<[f32; 4]> = Vec::new();
        let mut box_cpu: Vec<(glam::Vec3, glam::Vec3)> = Vec::new();
        let mut form_cpu: Vec<(f32, glam::Vec3, f32)> = Vec::new();
        for m in 0..n as usize {
            let a = args0[m * 2];
            let pts: Vec<glam::Vec3> = (0..a[0] as usize)
                .map(|i| {
                    let v = vo + (u(vo + nv * 28 + (a[2] as usize + i) * 4) + a[3]) as usize * 28;
                    glam::vec3(f(v), f(v + 4), f(v + 8))
                })
                .collect();
            let w = snap::form(&pts);
            let c = (w.lo + w.hi) * 0.5;
            bound.push([c.x, c.y, c.z, w.r]);
            box_cpu.push((w.lo, w.hi));
            form_cpu.push((w.solid, w.grip, w.thick));
        }
        let pbound = init("prop bounds", bytemuck::cast_slice(&bound), wgpu::BufferUsages::STORAGE);
        let (ia, ib2) = bake(gpu, &vb, &ib, &args0, &pbound, &[&alb, &nrm, &sur], &samp, &attrs);
        let imp_mod = shader(gpu, "prop impostors", &format!("{}\n{}\n{}", com, include_str!("props.wgsl"), include_str!("propsimp.wgsl")));
        let imp = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("prop impostors"),
            layout: None,
            vertex: wgpu::VertexState { module: &imp_mod, entry_point: Some("vs_pimp"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
            multisample: s.ms,
            fragment: Some(wgpu::FragmentState { module: &imp_mod, entry_point: Some("fs_pimp"), compilation_options: Default::default(), targets: &targets }),
            multiview_mask: None,
            cache: None,
        });
        let isamp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let mut imp_entries = vec![sm(9, s.shadow_samp), tv(52, s.gi.0), tv(53, s.gi.1), sm(54, s.gi.2), tv(89, &s.near.sun), tv(94, s.land), tv(97, &ia), tv(98, &ib2), sm(99, &isamp), s.shore.entries(&[167])[0].clone(), s.shore.entries(&[168])[0].clone(), s.shore.entries(&[169])[0].clone()];
        if let Some((t, ct)) = s.tlas {
            imp_entries.push(wgpu::BindGroupEntry { binding: 120, resource: t.as_binding() });
            imp_entries.push(wgpu::BindGroupEntry { binding: 121, resource: ct.as_binding() });
        } else {
            imp_entries.push(tv(8, s.shadow));
        }
        let bg_imp = group(
            imp.get_bind_group_layout(0),
            &[(0, s.g), (11, s.hmap), (80, &slots), (82, &info), (83, &lists[0]), (95, &pbound), (90, &s.near.ub)],
            &imp_entries,
        );

        // Fast GPU gather of solid debris around the player:
        // slots 0..128 reserved for big grid (logs, stumps, big rocks/boulders: slot >= 65536)
        // slots 128..256 reserved for near grid (rocks, fallen wood/branches: slot < 65536)
        // Keeping separate buckets ensures small pebbles never crowd out logs/stumps/boulders!
        const NEAR_CAP: u64 = 256;
        let near_wgsl = r#"
struct NearOut { big_count: atomic<u32>, small_count: atomic<u32>, _p1: u32, _p2: u32, data: array<vec4<u32>, 768> }
@group(0) @binding(0) var<uniform> q: vec4<f32>; // at.x, at.z, big_radius, small_radius
@group(0) @binding(1) var<storage, read> slots: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> pmesh: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> out: NearOut;
var<workgroup> wg_cnt: array<atomic<u32>, 2>;
var<workgroup> wg_base: array<u32, 2>;
@compute @workgroup_size(256)
fn pnear(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x < 2u) { atomicStore(&wg_cnt[lid.x], 0u); }
    workgroupBarrier();
    let slot = gid.x;
    var bucket = 2u;
    var off = 0u;
    var a = vec4<u32>(0u);
    var b = vec4<u32>(0u);
    if (slot < 91136u) {
        b = slots[slot * 2u + 1u];
        let sc = bitcast<f32>(b.x);
        if (sc > 0.001) {
            a = slots[slot * 2u];
            let m = a.w & 255u;
            let pm = pmesh[m];
            let kind = u32(pm.w + 0.5);
            // solid debris: 1 branch/wood, 2 log, 3 stump, 5 big rock, 6 rock, 7 boulder
            let solid = (kind >= 1u && kind <= 3u) || (kind >= 5u && kind <= 7u);
            if (solid && pm.x * sc >= 0.08) {
                let big = slot >= 65536u;
                let max_r = select(q.w, q.z, big);
                let p = vec2<f32>(bitcast<f32>(a.x), bitcast<f32>(a.z));
                let dp = p - q.xy;
                let lim = max_r + pm.x * sc;
                if (dot(dp, dp) <= lim * lim) {
                    bucket = select(1u, 0u, big);
                    off = atomicAdd(&wg_cnt[bucket], 1u);
                }
            }
        }
    }
    workgroupBarrier();
    if (lid.x == 0u) {
        let cb = atomicLoad(&wg_cnt[0u]);
        if (cb > 0u) { wg_base[0u] = atomicAdd(&out.big_count, cb); }
    } else if (lid.x == 1u) {
        let cs = atomicLoad(&wg_cnt[1u]);
        if (cs > 0u) { wg_base[1u] = atomicAdd(&out.small_count, cs); }
    }
    workgroupBarrier();
    if (bucket == 0u) {
        let k = wg_base[0u] + off;
        if (k < 128u) {
            out.data[k * 3u] = a;
            out.data[k * 3u + 1u] = b;
            out.data[k * 3u + 2u] = vec4<u32>(slot, 0u, 0u, 0u);
        }
    } else if (bucket == 1u) {
        let k = wg_base[1u] + off;
        if (k < 128u) {
            let idx = 128u + k;
            out.data[idx * 3u] = a;
            out.data[idx * 3u + 1u] = b;
            out.data[idx * 3u + 2u] = vec4<u32>(slot, 0u, 0u, 0u);
        }
    }
}
"#;
        let near_mod = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("props near"), source: wgpu::ShaderSource::Wgsl(near_wgsl.into()) });
        let pipe_near = comp(&near_mod, "pnear");
        let near_q = d.create_buffer(&wgpu::BufferDescriptor { label: Some("props near q"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let near_bytes = 16 + NEAR_CAP * 48;
        let near_out = d.create_buffer(&wgpu::BufferDescriptor { label: Some("props near out"), size: near_bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let near_long = near_bytes as u64;
        let bg_near = landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("props near"),
            layout: &pipe_near.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: near_q.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: slots.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: info.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: near_out.as_entire_binding() },
            ],
        });

        Some(Props { moves: Default::default(), imp, bg_imp, vb, ib, args0, sargs0, args, pipes, bg_gen, bg_pick, bg_clamp, draw, bg_draw, pre, shadow, bg_shadow, nargs, pipe_npick, bg_npick, bg_nclamp, nsun, ntop, nsky, bg_nsun, bg_ntop, bg_nsky, pipe_spick, bg_spick, bg_sclamp, shargs, stop, sunder, pdrift, pipe_near, bg_near, near_q, near_out, near_long, info_cpu, box_cpu, form_cpu, slots, whole, many: std::cell::Cell::new(whole as usize), swept: Default::default() })
    }
    // Gather exact world-space solid debris colliders (branches/wood, logs, stumps, rocks, boulders) around `at` directly from GPU `slots`.
    pub fn near_solids(&self, gpu: &Gpu, at: glam::Vec2, radius: f32) -> Vec<Debris> {
        let a = self.ask_solids(gpu, at, radius);
        wait(gpu);
        self.read_solids(&a.take().unwrap_or_default())
    }
    // the same, asked for now and read when it is there
    pub fn ask_solids(&self, gpu: &Gpu, at: glam::Vec2, radius: f32) -> Asked {
        let q = &gpu.queue;
        let small_r = radius.min(10.0);
        let from = crate::world::to_abs2(at).as_vec2();
        q.write_buffer(&self.near_q, 0, bytemuck::cast_slice(&[from.x, from.y, radius, small_r]));
        q.write_buffer(&self.near_out, 0, &[0u8; 16]);
        let mut e = gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("props near"), timestamp_writes: None });
            p.set_pipeline(&self.pipe_near);
            p.set_bind_group(0, &self.bg_near, &[]);
            p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
        }
        Asked::new(gpu, e, &self.near_out, self.near_long)
    }
    pub fn read_solids(&self, words: &[u32]) -> Vec<Debris> {
        if words.len() < 4 {
            return vec![];
        }
        let big_n = (words[0] as usize).min(128);
        let small_n = (words[1] as usize).min(128);
        let mut out = Vec::with_capacity(big_n + small_n);
        let indices = (0..big_n).chain(128..128 + small_n);
        for i in indices {
            let o = 4 + i * 12;
            let a = [words[o], words[o + 1], words[o + 2], words[o + 3]];
            let b = [words[o + 4], words[o + 5], words[o + 6], words[o + 7]];
            let m = (a[3] & 255) as usize;
            if m >= self.info_cpu.len() {
                continue;
            }
            let sc = f32::from_bits(b[0]);
            let base = crate::world::to_local(glam::DVec3::new(f32::from_bits(a[0]) as f64, f32::from_bits(a[1]) as f64, f32::from_bits(a[2]) as f64));
            // Match prop_basis in propscom.wgsl exactly
            let inv_i16 = 1.0 / 32767.0;
            let tx = ((b[1] & 0xffff) as i16 as f32 * inv_i16).clamp(-1.0, 1.0);
            let tz = (((b[1] >> 16) & 0xffff) as i16 as f32 * inv_i16).clamp(-1.0, 1.0);
            let up = glam::Vec3::new(tx, (1.0 - tx * tx - tz * tz).max(0.01).sqrt(), tz).normalize();
            let yaw = ((a[3] >> 8) & 4095) as f32 * (std::f32::consts::TAU / 4096.0);
            let (sy, cy) = yaw.sin_cos();
            let fdir = glam::Vec3::new(cy, 0.0, -sy);
            let bx = (fdir - up * fdir.dot(up)).normalize_or(glam::Vec3::X);
            let bz = bx.cross(up).normalize_or(glam::Vec3::Z);
            let rot = glam::Quat::from_mat3(&glam::Mat3::from_cols(bx, up, bz)).normalize();
            let (lo, hi) = self.box_cpu[m];
            let local_c = (lo + hi) * 0.5 * sc;
            let half = ((hi - lo) * 0.5 * sc).max(glam::Vec3::splat(0.05));
            let pos = base + rot * local_c;
            let kind = (self.info_cpu[m][3] + 0.5) as u32;
            let top_y = pos.y + (rot * glam::Vec3::new(half.x, 0.0, 0.0)).y.abs() + (rot * glam::Vec3::new(0.0, half.y, 0.0)).y.abs() + (rot * glam::Vec3::new(0.0, 0.0, half.z)).y.abs();
            let radius = half.x.hypot(half.z);
            let (solid, grip, thick) = self.form_cpu[m];
            let grown = Grown { mesh: m as u32, scale: sc, look: [b[2], a[3] >> 20 & 255], mid: local_c, solid: solid * sc * sc * sc, grip: (grip * sc, (thick * sc).clamp(0.010, 0.035)) };
            out.push(Debris { pos, rot, half, radius, top: top_y, kind, slot: words[o + 8], tag: b[3], grown });
        }
        out
    }
    // Before a picture: places where somebody took something stay empty, what they took is drawn where it is now. cam: as the picture will have it
    // made: as made() has it
    pub fn sync(&self, q: &wgpu::Queue, cam: glam::Vec2, taken: &[Taken], loose: &[(Grown, glam::Vec3, glam::Quat)], made: [u32; 2]) {
        let here = |slot: u32| (cam / grid(slot).1).floor().as_ivec2();
        let was = self.swept.get();
        let n = loose.len().min(LOOSE as usize);
        if was.2 != taken.len() || was.4 != made || was.0 != here(0) || was.1 != here(SLOTS - 1) {
            for t in taken.iter().filter(|t| cell(t.slot, cam) == t.cell) {
                q.write_buffer(&self.slots, t.slot as u64 * 32 + 16, bytemuck::cast_slice(&[0u32, 0, 0, tag(t.slot, t.cell, made)]));
            }
        }
        self.many.set(if loose.iter().any(|g| g.0.scale > 0.0 && g.0.mesh >= self.whole) { self.sargs0.len() } else { self.whole as usize });
        let mut words = vec![0u32; n.max(was.3) * 8];
        let half = |x: f32, y: f32| { let s = |v: f32| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16 as u32; s(x) | s(y) << 16 };
        for (w, (g, at, rot)) in words.chunks_mut(8).zip(loose) {
            let p = *at - *rot * g.mid;
            w.copy_from_slice(&[p.x.to_bits(), p.y.to_bits(), p.z.to_bits(), g.mesh | g.look[1] << 20 | 1 << 28, g.scale.to_bits(), half(rot.x, rot.y), g.look[0], half(rot.z, rot.w)]);
        }
        {
            let mut m = self.moves.borrow_mut();
            if m.1 != words || was.2 != taken.len() || was.4 != made {
                m.0 += 1.0;
                m.1.clone_from(&words);
            }
        }
        if !words.is_empty() {
            q.write_buffer(&self.slots, SLOTS as u64 * 32, bytemuck::cast_slice(&words));
        }
        self.swept.set((here(0), here(SLOTS - 1), taken.len(), n, made));
    }
    pub fn moves(&self) -> f32 {
        self.moves.borrow().0
    }
    // once per frame, before the shadow maps: cells that came into reach get their things
    pub fn place(&self, e: &mut wgpu::CommandEncoder) {
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("props place"), timestamp_writes: None });
        p.set_pipeline(&self.pipes[0]);
        p.set_bind_group(0, &self.bg_gen, &[]);
        p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
    }
    // k: 0 the view, 1 and 2 the first two shadow cascades
    pub fn pick(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, k: usize) {
        let a = if k == 0 { &self.args0 } else { &self.sargs0 };
        q.write_buffer(&self.args[k], 0, bytemuck::cast_slice(a));
        if k == 0 {
            q.write_buffer(&self.args[0], a.len() as u64 * 20, bytemuck::cast_slice(&[6u32, 0, 0, a.len() as u32 * CAP, 0]));
        }
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("props pick"), timestamp_writes: None });
        p.set_pipeline(&self.pipes[if k == 0 { 1 } else { 2 }]);
        p.set_bind_group(0, &self.bg_pick[k], &[]);
        p.dispatch_workgroups((SLOTS + LOOSE).div_ceil(256), 1, 1);
        p.set_pipeline(&self.pipes[3]);
        p.set_bind_group(0, &self.bg_clamp[k], &[]);
        p.dispatch_workgroups((a.len() as u32 + 1).div_ceil(64), 1, 1);
    }
    // what lies on the shore, from above: how high it stands in the water's way
    pub fn shore_top(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        q.write_buffer(&self.shargs, 0, bytemuck::cast_slice(&self.args0));
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("shore pick"), timestamp_writes: None });
            p.set_pipeline(&self.pipe_spick);
            p.set_bind_group(0, &self.bg_spick, &[]);
            p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
            p.set_pipeline(&self.pipes[3]);
            p.set_bind_group(0, &self.bg_sclamp, &[]);
            p.dispatch_workgroups((self.args0.len() as u32).div_ceil(64), 1, 1);
        }
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shore from above"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(shore::NONE), store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        self.shore_draw(&mut p, &self.stop);
    }
    // the same things as the eye would see them without the water
    pub fn shore_under(&self, e: &mut wgpu::CommandEncoder, color: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shore under water"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: color, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
            ..Default::default()
        });
        self.shore_draw(&mut p, &self.sunder);
    }
    fn shore_draw(&self, p: &mut wgpu::RenderPass, how: &(wgpu::RenderPipeline, view::Bound)) {
        p.set_pipeline(&how.0);
        p.set_bind_group(0, &how.1, &[]);
        p.set_vertex_buffer(0, self.vb.slice(..));
        p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
        for i in 0..self.whole as usize * 2 {
            p.draw_indexed_indirect(&self.shargs, i as u64 * 20);
        }
    }
    // the water carries the loose wood
    pub fn drift(&self, e: &mut wgpu::CommandEncoder) {
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("loose wood"), timestamp_writes: None });
        p.set_pipeline(&self.pdrift.0);
        p.set_bind_group(0, &self.pdrift.1, &[]);
        p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
    }
    // the close range maps (near.rs), k picks the map: what is in its reach, ...
    pub fn near_pick(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, k: usize) {
        q.write_buffer(&self.nargs[k], 0, bytemuck::cast_slice(&self.args0));
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("near pick"), timestamp_writes: None });
        p.set_pipeline(&self.pipe_npick);
        p.set_bind_group(0, &self.bg_npick[k], &[]);
        p.dispatch_workgroups((SLOTS + LOOSE).div_ceil(256), 1, 1);
        p.set_pipeline(&self.pipes[3]);
        p.set_bind_group(0, &self.bg_nclamp[k], &[]);
        p.dispatch_workgroups((self.args0.len() as u32).div_ceil(64), 1, 1);
    }
    // ... drawn as the sun sees it or from straight above, ...
    pub fn near_draw(&self, p: &mut wgpu::RenderPass, k: usize, top: bool) {
        p.set_pipeline(if top { &self.ntop } else { &self.nsun });
        p.set_bind_group(0, if top { &self.bg_ntop[k] } else { &self.bg_nsun[k] }, &[]);
        p.set_vertex_buffer(0, self.vb.slice(..));
        p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
        for i in 0..self.many.get() * 2 {
            p.draw_indexed_indirect(&self.nargs[k], i as u64 * 20);
        }
    }
    // ... and the sky it hides
    pub fn near_sky(&self, p: &mut wgpu::RenderPass, k: usize) {
        p.set_pipeline(&self.nsky);
        p.set_bind_group(0, &self.bg_nsky[k], &[]);
        p.draw(0..3, 0..1);
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass, k: usize) {
        if k == 0 {
            p.set_pipeline(&self.pre.0);
            p.set_bind_group(0, &self.pre.1, &[]);
            p.set_vertex_buffer(0, self.vb.slice(..));
            p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
            for i in 0..self.many.get() * 2 {
                p.draw_indexed_indirect(&self.args[0], i as u64 * 20);
            }
        }
        p.set_pipeline(if k == 0 { &self.draw } else { &self.shadow });
        p.set_bind_group(0, if k == 0 { &self.bg_draw } else { &self.bg_shadow[k - 1] }, &[]);
        p.set_vertex_buffer(0, self.vb.slice(..));
        p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
        for i in 0..self.many.get() * if k == 0 { 2 } else { 1 } {
            p.draw_indexed_indirect(&self.args[k], i as u64 * 20);
        }
        if k == 0 {
            static DRAW_PIMP: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *DRAW_PIMP.get_or_init(|| std::env::var("NO_PIMP").is_err()) {
                p.set_pipeline(&self.imp);
                p.set_bind_group(0, &self.bg_imp, &[]);
                p.draw_indirect(&self.args[0], self.args0.len() as u64 * 20);
            }
        }
    }
}

// Every mesh from all sides into two texture arrays, a layer per mesh: colour and coverage; normal, depth and occlusion (propsbake.wgsl).
#[allow(clippy::too_many_arguments)]
fn bake(gpu: &Gpu, vb: &wgpu::Buffer, ib: &wgpu::Buffer, args0: &[[u32; 5]], bound: &wgpu::Buffer, tex: &[&wgpu::TextureView; 3], samp: &wgpu::Sampler, attrs: &[wgpu::VertexAttribute]) -> (wgpu::TextureView, wgpu::TextureView) {
    const OVER: u32 = 4; // the views are drawn this much larger first
    const MIPS: u32 = 5;
    let t0 = Instant::now();
    let d = &gpu.device;
    let n = args0.len() as u32 / 2;
    let m = shader(gpu, "props bake", &format!("{}\n{}", include_str!("propscom.wgsl"), include_str!("propsbake.wgsl")));
    let fmts = [wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm];
    let make = |format, size: u32, layers, mips| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some("prop views"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    let size = VIEWS * VIEW_T;
    let big: Vec<wgpu::TextureView> = fmts.iter().map(|&f| make(f, size * OVER, 1, 1).create_view(&Default::default())).collect();
    let depth = make(wgpu::TextureFormat::Depth32Float, size * OVER, 1, 1).create_view(&Default::default());
    let out: Vec<wgpu::Texture> = fmts.iter().map(|&f| make(f, size, n, MIPS)).collect();
    let targets: Vec<Option<wgpu::ColorTargetState>> = fmts.iter().map(|&f| Some(f.into())).collect();
    let bufs = [Some(wgpu::VertexBufferLayout { array_stride: 28, step_mode: wgpu::VertexStepMode::Vertex, attributes: attrs })];
    let pipe = |vs: &str, fs: &str, mesh: bool| {
        d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: if mesh { &bufs } else { &[] } },
            primitive: Default::default(),
            depth_stencil: mesh.then(|| wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
            multiview_mask: None,
            cache: None,
        })
    };
    let (draw, down) = (pipe("vs_pbake", "fs_pbake", true), pipe("vs_pdown", "fs_pdown", false));
    fn tv(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
    }
    let bg = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("props bake"),
        layout: &draw.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 82, resource: bound.as_entire_binding() }, tv(85, tex[0]), tv(86, tex[1]), tv(87, tex[2]), wgpu::BindGroupEntry { binding: 88, resource: wgpu::BindingResource::Sampler(samp) }],
    });
    let mip_u: Vec<wgpu::Buffer> = (0..MIPS)
        .map(|l| {
            let k = if l == 0 { OVER } else { 2 };
            let tile = if l == 0 { VIEW_T * OVER } else { VIEW_T >> (l - 1) };
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("prop mip"),
                contents: bytemuck::cast_slice(&[k, tile, 0, 0]),
                usage: wgpu::BufferUsages::UNIFORM,
            })
        })
        .collect();
    let down_bgl = down.get_bind_group_layout(0);
    let bg_down0 = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("prop mip"),
        layout: &down_bgl,
        entries: &[wgpu::BindGroupEntry { binding: 10, resource: mip_u[0].as_entire_binding() }, tv(97, &big[0]), tv(98, &big[1])],
    });
    fn target(v: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
        Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })
    }
    for i in 0..n {
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("props bake"),
                color_attachments: &[target(&big[0]), target(&big[1])],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&draw);
            p.set_bind_group(0, &bg, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            let a = args0[i as usize * 2];
            let k = VIEWS * VIEWS;
            p.draw_indexed(a[2]..a[2] + a[0], a[3] as i32, i * k..(i + 1) * k);
        }
        let views: Vec<[wgpu::TextureView; 2]> = (0..MIPS)
            .map(|l| {
                std::array::from_fn(|c| {
                    out[c].create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_mip_level: l,
                        mip_level_count: Some(1),
                        base_array_layer: i,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
            })
            .collect();
        for l in 0..MIPS as usize {
            let bg_step = if l > 0 {
                Some(d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("prop mip"),
                    layout: &down_bgl,
                    entries: &[wgpu::BindGroupEntry { binding: 10, resource: mip_u[l].as_entire_binding() }, tv(97, &views[l - 1][0]), tv(98, &views[l - 1][1])],
                }))
            } else {
                None
            };
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("prop mip"), color_attachments: &[target(&views[l][0]), target(&views[l][1])], ..Default::default() });
            p.set_pipeline(&down);
            p.set_bind_group(0, bg_step.as_ref().unwrap_or(&bg_down0), &[]);
            p.draw(0..3, 0..1);
        }
        gpu.queue.submit(Some(e.finish()));
    }
    wait(gpu);
    println!("debris impostors: {} meshes from {} sides, baked in {:.1}s", n, VIEWS * VIEWS, t0.elapsed().as_secs_f32());
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (view(&out[0]), view(&out[1]))
}

#[cfg(test)]
mod tests {
    use super::*;
    // tag() is a second copy of what the card counts: when one is changed the other has to follow
    #[test]
    fn tags_as_the_card_has_them() {
        let (common, gen) = (include_str!("common.wgsl"), include_str!("propsgen.wgsl"));
        for t in ["x * 747796405u + 2891336453u", "((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u", "(h >> 22u) ^ h", "hash_u(bitcast<u32>(cx) * 73856093u ^ hash_u(bitcast<u32>(cz) * 19349663u + 7u))"] {
            assert!(common.contains(t), "{t}");
        }
        for t in ["cell_key(cell.x, cell.y) ^ select(0u, 0x5bd1e995u, big)", "hash_u(key ^ (u32(pv(P_GEN)) * 2654435761u) ^ (u32(pv(P_DEBRIS) * 100.0) * 40503u)) | 1u"] {
            assert!(gen.contains(t), "{t}");
        }
        let c = glam::IVec2::new(-31, 77);
        assert_ne!(tag(5, c, made(1.0, 1.0)), tag(5, c, made(2.0, 1.0)));
        assert_ne!(tag(5, c, made(1.0, 1.0)), tag(256 * 256 + 5, c, made(1.0, 1.0)));
    }
    // the sun goes its way all day: nothing on the land is made anew for it
    #[test]
    fn sun_leaves_the_land_alone() {
        use crate::params::Params;
        let a = Params::default();
        let with = |n: &str, v: f32| { let mut b = a; assert!(b.set(n, v)); a.differs(&b) };
        assert_eq!(with("sun_elev", 12.0), (false, false));
        // a day of an hour in steps of half a second: the light volumes are never thrown away for it
        let at = |s: u32| { let mut b = a; let (e, z) = crate::folk::sun(s as f32 / 300.0); b.set("sun_elev", e); b.set("sun_azim", z.rem_euclid(360.0)); b };
        assert!((0..7200).all(|s| !at(s).sun_jumps(&at((s + 1) % 7200))));
        assert!(at(0).sun_jumps(&at(900)));
        assert_eq!(with("fov", 90.0), (false, false));
        assert_eq!(with("bounce", 0.5), (false, true));
        assert_eq!(with("waves", 2.0), (true, false));
        assert_eq!(with("debris", 2.0), (true, false));
    }
}
