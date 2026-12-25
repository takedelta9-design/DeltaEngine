// The small plants of the library in the world (floracom.wgsl has the overview): where each stands, which to draw, how they look on this day
// of the year. NO_FLORA=1 leaves them out.
use crate::pipes::Keeps;
use super::*;
use std::io::Read;

const SLOTS: u32 = 4 * (256 * 256 + 128 * 128); // FSLOTS, FIMPS in floracom.wgsl
const IMPS: u32 = 131072;
const VIEWS: u32 = 8; // impostors: PV_N in propscom.wgsl, FV_T in floraimp.wgsl
const VIEW_T: u32 = 96;
const NEAR: u32 = 1024; // FNEAR, FFAR in floracom.wgsl
const FAR: u32 = 6144;
const SIZE: u32 = 1024;
const KINDS: [&str; 8] = ["shrub", "flower", "fern", "grass", "reed", "cactus", "water", "moss"];

#[derive(Clone)]
struct Pass {
    args: wgpu::Buffer,
    pick: view::Bound,
    clamp: view::Bound,
    draw: view::Bound,
}
#[derive(Clone)]
pub struct Flora {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    args0: Vec<[u32; 5]>,
    gen: (wgpu::ComputePipeline, view::Bound),
    cull: [wgpu::ComputePipeline; 3], // the view, a sun map, clamp
    draw: wgpu::RenderPipeline,
    pre: (wgpu::RenderPipeline, view::Bound), // their depth alone, first
    sun: wgpu::RenderPipeline,
    imp: [(wgpu::RenderPipeline, view::Bound); 2], // what is further off: what it covers, then its light
    pass: Vec<Pass>, // the two sun maps, the view
    stage: wgpu::Buffer,
}
struct Picture {
    alb: Vec<Vec<u8>>, // mip by mip
    nrm: Vec<Vec<u8>>,
    bare: Option<Vec<Vec<u8>>>,
}
// Half the size, colours weighed by how solid they are; the cut-out keeps its share of the picture
fn half(a: &[u8], n: usize, cut: bool) -> Vec<u8> {
    let m = n / 2;
    let mut o = vec![0u8; m * m * 4];
    for y in 0..m {
        for x in 0..m {
            let at = |dx: usize, dy: usize| ((y * 2 + dy) * n + x * 2 + dx) * 4;
            let p = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            let w: [u32; 4] = std::array::from_fn(|i| if cut { a[p[i] + 3] as u32 + 1 } else { 1 });
            let s: u32 = w.iter().sum();
            let q = (y * m + x) * 4;
            for c in 0..3 {
                o[q + c] = ((0..4).map(|i| a[p[i] + c] as u32 * w[i]).sum::<u32>() / s) as u8;
            }
            let al = (0..4).map(|i| a[p[i] + 3] as u32).sum::<u32>() / 4;
            o[q + 3] = if cut { (al * 108 / 100).min(255) as u8 } else { al as u8 };
        }
    }
    o
}
fn mips(a: Vec<u8>, cut: bool, skip: usize) -> Vec<Vec<u8>> {
    let mut n = SIZE as usize;
    let mut v = vec![a];
    while n > 1 {
        v.push(half(v.last().unwrap(), n, cut));
        n /= 2;
    }
    v.drain(..skip);
    v
}
fn buf(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }
}
fn read(f: &str) -> Option<Vec<u8>> {
    let mut b = Vec::new();
    std::fs::File::open(f).ok()?.read_to_end(&mut b).ok()?;
    Some(b)
}
// a file of a plant: without it there are no small plants at all, so it says which one
fn need(f: &str) -> Option<Vec<u8>> {
    let b = read(f);
    if b.is_none() {
        eprintln!("flora: no small plants, {f} cannot be read");
    }
    b
}
impl Flora {
    pub fn new(gpu: &Gpu, s: &props::Shared) -> Option<Flora> {
        if std::env::var("NO_FLORA").is_ok() {
            return None;
        }
        let t0 = Instant::now();
        let d = &gpu.device;
        let names = &landmap::maps().plants;
        let lib = std::env::var("PLANTS_DIR").unwrap_or_else(|_| "library/plants".into());
        let (mut vb, mut ib, mut args0, mut info) = (Vec::new(), Vec::new(), Vec::new(), Vec::<[f32; 28]>::new());
        let mut bares = 0;
        let mut views: Vec<(u32, u32)> = (0..names.len() as u32).map(|i| (i, 0)).collect(); // a layer of impostors each: kind; 0 as it is, 1 without blossom, 2 bare
        for (i, n) in names.iter().enumerate() {
            let j = String::from_utf8(need(&format!("{lib}/{n}/plant.json"))?).ok()?;
            let after = |k: &str| j.split_once(&format!("\"{k}\"")).map(|x| x.1.trim_start_matches([' ', ':']));
            let one = |k: &str, e: f32| after(k).and_then(|x| x.split([',', '}', '\n']).next()).and_then(|x| x.trim().parse().ok()).unwrap_or(e);
            let list = |k: &str| -> Vec<f32> {
                let Some(x) = after(k).filter(|x| x.starts_with('[')) else { return vec![] };
                let inner = x.trim_start_matches(['[', ' ', '\n']);
                inner.split(']').next().unwrap_or("").split(',').filter_map(|v| v.trim().parse().ok()).collect()
            };
            let kind = after("kind").and_then(|x| x.split('"').nth(1)).and_then(|k| KINDS.iter().position(|q| *q == k)).unwrap_or(0);
            let evergreen = after("evergreen").is_some_and(|x| x.starts_with("true"));
            let (bl, wd, au) = (list("blossom"), list("water_depth"), list("autumn"));
            let two = |v: &[f32], e: [f32; 2]| if v.len() == 2 { [v[0], v[1]] } else { e };
            let (bl, wd) = (two(&bl, [-1.0, -1.0]), two(&wd, [-9.0, 0.0]));
            let au = if au.len() >= 3 { [au[0], au[1], au[2]] } else { [0.3, 0.22, 0.1] };
            let per = one("per_m2", 0.5);
            let bare = std::path::Path::new(&format!("{lib}/{n}/bare.rgba")).exists();
            let layer = if bare { bares += 1; (names.len() + bares - 1) as f32 } else { -1.0 };
            // the ball its impostor fills: the middle of the mesh, and how far it goes from there, across and up
            let pts = need(&format!("{lib}/{n}/mesh.bin"))?;
            let at = |o: usize| f32::from_le_bytes(pts[o..o + 4].try_into().unwrap());
            let pts: Vec<Vec3> = (0..u32::from_le_bytes(pts[..4].try_into().unwrap()) as usize).map(|v| glam::vec3(at(8 + v * 48), at(12 + v * 48), at(16 + v * 48))).collect();
            let (lo, hi) = pts.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
            let mid = (lo + hi) * 0.5;
            let wide = pts.iter().map(|p| (p.x - mid.x).hypot(p.z - mid.z)).fold(0.01, f32::max);
            let tall = ((hi.y - lo.y) * 0.5).max(0.01);
            let ball = pts.iter().map(|p| ((p.x - mid.x).hypot(p.z - mid.z) / wide).hypot((p.y - mid.y) / tall)).fold(1.0, f32::max);
            let mut extra = |yes: bool, how: u32| {
                if yes {
                    views.push((i as u32, how));
                    (views.len() - 1) as f32
                } else {
                    -1.0
                }
            };
            let plain = extra(bl[0] >= 0.0 && (!matches!(kind, 0 | 4 | 5) || kind == 0 && one("height", 0.5) < 2.0), 1);
            let naked = extra(bare, 2);
            info.push([
                one("radius", 0.5), one("height", 0.5), per, one("forest", 0.0),
                one("leaf_out", 100.0), one("leaf_fall", 290.0), bl[0], bl[1],
                au[0], au[1], au[2], one("sway", 0.3),
                one("slope_max", 1.0).min(1.4), wd[0], wd[1], kind as f32,
                evergreen as u32 as f32, layer, (per < 0.5) as u32 as f32, if after("climate").is_some_and(|x| x.starts_with("\"dry")) { 1.0 } else { 1.5 },
                mid.x, mid.y, mid.z, naked, wide * ball, tall * ball, wide * ball, plain,
            ]);
            for (l, f) in ["mesh.bin", "far.bin"].iter().enumerate() {
                let b = need(&format!("{lib}/{n}/{f}"))?;
                let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
                let (nv, ni) = (u(0) as usize, u(4) as usize);
                args0.push([ni as u32, 0, (ib.len() / 4) as u32, (vb.len() / 48) as u32, i as u32 * (NEAR + FAR) + l as u32 * NEAR]);
                vb.extend_from_slice(&b[8..8 + nv * 48]);
                ib.extend_from_slice(&b[8 + nv * 48..8 + nv * 48 + ni * 4]);
            }
        }
        let n = names.len() as u32;
        // pictures: read and made smaller on all processors at once, in blocks of 4 x 4 points (tex.rs)
        let press = |l: Vec<Vec<u8>>| -> Vec<Vec<u8>> { l.iter().map(|p| crate::tex::bc7(p, (p.len() / 4).isqrt())).collect() };
        let pics: Vec<Picture> = std::thread::scope(|sc| {
            let hs: Vec<_> = names
                .iter()
                .map(|n| {
                    let dir = format!("{lib}/{n}");
                    sc.spawn(move || Picture {
                        alb: press(mips(read(&format!("{dir}/albedo.rgba")).unwrap_or_else(|| panic!("{dir}/albedo.rgba cannot be read")), true, 0)),
                        nrm: press(mips(read(&format!("{dir}/normal.rgba")).unwrap_or_else(|| panic!("{dir}/normal.rgba cannot be read")), false, 1)),
                        bare: read(&format!("{dir}/bare.rgba")).map(|b| press(mips(b, true, 0))),
                    })
                })
                .collect();
            hs.into_iter().map(|h| h.join().unwrap()).collect()
        });
        let tex = |label: &str, size: u32, format, layers: Vec<&Vec<Vec<u8>>>| {
            let t = d.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers.len() as u32 },
                mip_level_count: size.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            for (z, l) in layers.iter().enumerate() {
                for (m, data) in l.iter().enumerate() {
                    let w = (size >> m).div_ceil(4) * 4;
                    gpu.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: z as u32 }, aspect: wgpu::TextureAspect::All },
                        data,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(w / 4) },
                        wgpu::Extent3d { width: w, height: w, depth_or_array_layers: 1 },
                    );
                }
                gpu.queue.submit(None);
            }
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
        };
        let alb = tex("flora colours", SIZE, wgpu::TextureFormat::Bc7RgbaUnormSrgb, pics.iter().map(|p| &p.alb).chain(pics.iter().filter_map(|p| p.bare.as_ref())).collect());
        let nrm = tex("flora normals", SIZE / 2, wgpu::TextureFormat::Bc7RgbaUnorm, pics.iter().map(|p| &p.nrm).collect());
        drop(pics);
        let samp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, anisotropy_clamp: 4, ..Default::default() });

        let init = |label, contents: &[u8], usage| d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage });
        let sto = |size: u64, extra| d.create_buffer(&wgpu::BufferDescriptor { label: Some("flora"), size, usage: wgpu::BufferUsages::STORAGE | extra, mapped_at_creation: false });
        let (tris, vb) = (ib.len() / 12, init("flora vertices", &vb, wgpu::BufferUsages::VERTEX));
        let ib = init("flora indices", &ib, wgpu::BufferUsages::INDEX);
        let info = init("flora kinds", bytemuck::cast_slice(&info), wgpu::BufferUsages::STORAGE);
        let slots = view::Own::own_buffer(d, &wgpu::BufferDescriptor { label: Some("small plants"), size: SLOTS as u64 * 32, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let com = include_str!("floracom.wgsl");
        let gen_mod = shader(gpu, "flora place", &format!("{}\n{}\n{}\n{}", far_ground(), include_str!("treesnear.wgsl"), com, include_str!("floragen.wgsl")));
        let cull_mod = shader(gpu, "flora pick", &format!("{}\n{}", com, include_str!("floracull.wgsl")));
        let draw_mod = shader(gpu, "flora", &format!("{}\n{}", com, include_str!("flora.wgsl")));
        let imp_mod = shader(gpu, "flora impostors", &format!("{}\n{}\n{}\n{}", include_str!("propscom.wgsl"), com, include_str!("flora.wgsl"), include_str!("floraimp.wgsl")));
        let comp = |m: &wgpu::ShaderModule, e: &str| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: None, module: m, entry_point: Some(e), compilation_options: Default::default(), cache: None });
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Unorm8x4];
        let targets = [Some(wgpu::ColorTargetState::from(s.fmt))];
        let render = |vs: &str, fs: &str, cmp: wgpu::CompareFunction, write: bool, multisample, targets: &[Option<wgpu::ColorTargetState>]| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module: &draw_mod, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })] },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample,
                fragment: Some(wgpu::FragmentState { module: &draw_mod, entry_point: Some(fs), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let gen = comp(&gen_mod, "flgen");
        let cull = [comp(&cull_mod, "flcull"), comp(&cull_mod, "flsun"), comp(&cull_mod, "flclamp")];
        let draw = render("vs_flora", "fs_flora", wgpu::CompareFunction::Equal, false, wgpu::MultisampleState { alpha_to_coverage_enabled: false, ..s.ms }, &targets);
        let none = [Some(wgpu::ColorTargetState { format: s.fmt, blend: None, write_mask: wgpu::ColorWrites::empty() })];
        let pre = render("vs_flora", "fs_flora_pre", wgpu::CompareFunction::Greater, true, s.ms, &none);
        let sun = render("vs_fsun", "fs_fsun", wgpu::CompareFunction::Less, true, Default::default(), &[]);
        // the same two passes for the impostors
        let flat = |fs: &str, cmp: wgpu::CompareFunction, write: bool, multisample, targets: &[Option<wgpu::ColorTargetState>]| {
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(fs),
                layout: None,
                vertex: wgpu::VertexState { module: &imp_mod, entry_point: Some("vs_fimp"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample,
                fragment: Some(wgpu::FragmentState { module: &imp_mod, entry_point: Some(fs), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let flat = [flat("fs_fimp_pre", wgpu::CompareFunction::Greater, true, s.ms, &none), flat("fs_fimp", wgpu::CompareFunction::Equal, false, wgpu::MultisampleState { alpha_to_coverage_enabled: false, ..s.ms }, &targets)];
        let (ia, ib2) = bake(gpu, &vb, &ib, &args0, &info, (&alb, &nrm, &samp), &attrs, &views);
        let isamp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
        let imps = sto(IMPS as u64 * 4, wgpu::BufferUsages::empty());
        let tv = |binding: u32, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let sm = |binding: u32, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::Sampler(v) };
        let group = |layout: wgpu::BindGroupLayout, entries: &[wgpu::BindGroupEntry]| landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("flora"), layout: &layout, entries });
        let sel: Vec<wgpu::Buffer> = (0..3u32).map(|k| init("flora pass", bytemuck::cast_slice(&[n, k, 0, 0]), wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST)).collect();
        let bg_gen = group(gen.get_bind_group_layout(0), &[buf(0, s.g), buf(1, s.inst), buf(10, &sel[2]), buf(80, &slots), buf(82, &info)]);
        let clouds = s.clouds.shadow_entries();
        let mut bg_pre = None;
        let mut bg_imp = None;
        let pass: Vec<Pass> = (0..3)
            .map(|k| {
                let list = sto((n * (NEAR + FAR)) as u64 * 4, wgpu::BufferUsages::empty());
                let args = sto(n as u64 * 40 + 16, wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST);
                let mut pick = vec![buf(0, s.g), buf(80, &slots), buf(82, &info), buf(83, &list), buf(84, &args)];
                let mut show = vec![buf(0, s.g), buf(180, &slots), buf(181, &info), buf(182, &list), tv(185, &alb), sm(187, &samp), buf(90, &s.near.ub)];
                if k < 2 {
                    pick.extend([buf(10, &sel[k]), buf(90, &s.near.ub)]);
                    show.push(buf(183, &sel[k]));
                } else {
                    let mut few = show.clone();
                    few.retain(|e| e.binding != 90);
                    few.extend([buf(11, s.hmap), sm(54, s.gi.2), tv(94, s.land)]);
                    few.extend(clouds.iter().cloned());
                    bg_pre = Some(group(pre.get_bind_group_layout(0), &few));
                    pick.extend([buf(10, &sel[k]), buf(85, &imps)]);
                    few.retain(|e| ![182, 185, 187].contains(&e.binding));
                    few.extend([buf(188, &imps), tv(190, &ia), tv(191, &ib2), sm(189, &isamp)]);
                    let far_pre = group(flat[0].get_bind_group_layout(0), &few);
                    show.extend([buf(11, s.hmap), tv(186, &nrm), sm(9, s.shadow_samp), tv(52, s.gi.0), tv(53, s.gi.1), sm(54, s.gi.2), tv(89, &s.near.sun), tv(94, s.land)]);
                    show.extend(clouds.iter().cloned());
                    match s.tlas {
                        Some((t, ct)) => {
                            show.push(wgpu::BindGroupEntry { binding: 120, resource: t.as_binding() });
                            show.push(wgpu::BindGroupEntry { binding: 121, resource: ct.as_binding() });
                        }
                        None => show.push(tv(8, s.shadow)),
                    }
                    let mut far = show.clone();
                    far.retain(|e| ![182, 185, 186, 187].contains(&e.binding));
                    far.extend([buf(188, &imps), tv(190, &ia), tv(191, &ib2), sm(189, &isamp)]);
                    bg_imp = Some([far_pre, group(flat[1].get_bind_group_layout(0), &far)]);
                }
                Pass {
                    pick: group(cull[if k < 2 { 1 } else { 0 }].get_bind_group_layout(0), &pick),
                    clamp: group(cull[2].get_bind_group_layout(0), &[buf(10, &sel[k]), buf(84, &args)]),
                    draw: group(if k < 2 { &sun } else { &draw }.get_bind_group_layout(0), &show),
                    args,
                }
            })
            .collect();
        println!("flora: {n} kinds of small plants, {}k triangles, {:.1}s", tris / 1000, t0.elapsed().as_secs_f32());
        let ([f0, f1], [g0, g1]) = (flat, bg_imp.unwrap());
        Some(Flora { vb, ib, args0, gen: (gen, bg_gen), cull, draw, pre: (pre, bg_pre.unwrap()), sun, imp: [(f0, g0), (f1, g1)], pass, stage: sel[2].clone() })
    }
    // a film wants to see what stands here: no tall plants around it. Before the place comes into reach
    pub fn clear(&self, q: &wgpu::Queue, x: f32, z: f32) {
        q.write_buffer(&self.stage, 4, bytemuck::cast_slice(&[3u32, x.to_bits(), z.to_bits()]));
    }
    // once per frame: cells that came into reach get their plants, then what the camera sees is picked
    pub fn place(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder) {
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("flora place"), timestamp_writes: None });
            p.set_pipeline(&self.gen.0);
            p.set_bind_group(0, &self.gen.1, &[]);
            p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
        }
        self.pick(q, e, 2);
    }
    // k: 0, 1 the sun maps close by (near.rs), 2 the view
    pub fn pick(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, k: usize) {
        let a = &self.pass[k];
        q.write_buffer(&a.args, 0, bytemuck::cast_slice(&self.args0));
        q.write_buffer(&a.args, self.args0.len() as u64 * 20, bytemuck::cast_slice(&[4u32, 0, 0, 0]));
        let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("flora pick"), timestamp_writes: None });
        p.set_pipeline(&self.cull[if k < 2 { 1 } else { 0 }]);
        p.set_bind_group(0, &a.pick, &[]);
        p.dispatch_workgroups(SLOTS.div_ceil(256), 1, 1);
        p.set_pipeline(&self.cull[2]);
        p.set_bind_group(0, &a.clamp, &[]);
        p.dispatch_workgroups((self.args0.len() as u32).div_ceil(64), 1, 1);
    }
    pub fn draw(&self, p: &mut wgpu::RenderPass, k: usize) {
        let a = &self.pass[k];
        // of the two shapes of a kind the view needs the full one only: further off are the impostors
        let shapes = |p: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, step: usize| {
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.set_vertex_buffer(0, self.vb.slice(..));
            p.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
            for i in (0..self.args0.len()).step_by(step) {
                p.draw_indexed_indirect(&a.args, i as u64 * 20);
            }
        };
        if k < 2 {
            return shapes(p, &self.sun, &a.draw, 1);
        }
        for (mesh, far) in [((&self.pre.0, &self.pre.1), &self.imp[0]), ((&self.draw, &a.draw), &self.imp[1])] {
            shapes(p, mesh.0, mesh.1, 2);
            p.set_pipeline(&far.0);
            p.set_bind_group(0, &far.1, &[]);
            p.draw_indirect(&a.args, self.args0.len() as u64 * 20);
        }
    }
}

// Every kind from all sides (florabake.wgsl), one layer for each of `what`: colour and coverage; normal, depth and petals, half as large and for the
// kinds alone. Drawn larger first and brought down level by level, by the program that does it for the debris
#[allow(clippy::too_many_arguments)]
fn bake(gpu: &Gpu, vb: &wgpu::Buffer, ib: &wgpu::Buffer, args0: &[[u32; 5]], info: &wgpu::Buffer, tex: (&wgpu::TextureView, &wgpu::TextureView, &wgpu::Sampler), attrs: &[wgpu::VertexAttribute], what: &[(u32, u32)]) -> (wgpu::TextureView, wgpu::TextureView) {
    const OVER: u32 = 3;
    const MIPS: u32 = 6;
    let t0 = Instant::now();
    let d = &gpu.device;
    let size = VIEWS * VIEW_T;
    let kinds = args0.len() as u32 / 2;
    let m = shader(gpu, "flora bake", &format!("{}\n{}\n{}\n{}", include_str!("propscom.wgsl"), include_str!("floracom.wgsl"), include_str!("flora.wgsl"), include_str!("florabake.wgsl")));
    let m_down = shader(gpu, "props bake", &format!("{}\n{}", include_str!("propscom.wgsl"), include_str!("propsbake.wgsl")));
    let fmts = [wgpu::TextureFormat::Rgba8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm];
    let make = |format, size: u32, layers, mips| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some("flora views"),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    };
    let big = fmts.map(|f| make(f, size * OVER, 1, 1).create_view(&Default::default()));
    let depth = make(wgpu::TextureFormat::Depth32Float, size * OVER, 1, 1).create_view(&Default::default());
    let first = make(fmts[1], size, 1, 1).create_view(&Default::default()); // the second picture at the size of the first, on the way to half of it
    let a = make(fmts[0], size, what.len() as u32, MIPS);
    let b = make(fmts[1], size / 2, kinds + 1, MIPS - 1); // (the last one is written when nobody needs it)
    let targets = fmts.map(|f| Some(wgpu::ColorTargetState::from(f)));
    let bufs = [Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: attrs })];
    let pipe = |m: &wgpu::ShaderModule, vs: &str, fs: &str, mesh: bool| {
        d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some(vs),
            layout: None,
            vertex: wgpu::VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: if mesh { &bufs } else { &[] } },
            primitive: Default::default(),
            depth_stencil: mesh.then(|| wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
            multiview_mask: None,
            cache: None,
        })
    };
    let (draw, first_down, down) = (pipe(&m, "vs_fbake", "fs_fbake", true), pipe(&m, "vs_fdown", "fs_fdown", false), pipe(&m_down, "vs_pdown", "fs_pdown", false));
    fn tv(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
        wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
    }
    fn onto(v: &wgpu::TextureView) -> Option<wgpu::RenderPassColorAttachment<'_>> {
        Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })
    }
    let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("flora bake"),
        layout: &draw.get_bind_group_layout(0),
        entries: &[buf(181, info), tv(185, tex.0), tv(186, tex.1), wgpu::BindGroupEntry { binding: 187, resource: wgpu::BindingResource::Sampler(tex.2) }],
    });
    let step: Vec<wgpu::Buffer> = (0..MIPS)
        .map(|l| {
            let (k, tile) = if l == 0 { (OVER, VIEW_T * OVER) } else { (2, VIEW_T >> (l - 1)) };
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("flora mip"), contents: bytemuck::cast_slice(&[k, tile, 0, 0]), usage: wgpu::BufferUsages::UNIFORM })
        })
        .collect();
    let one = |t: &wgpu::Texture, layer: u32, mip: u32| {
        t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_mip_level: mip, mip_level_count: Some(1), base_array_layer: layer, array_layer_count: Some(1), ..Default::default() })
    };
    for (i, &(kind, how)) in what.iter().enumerate() {
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("flora bake"),
                color_attachments: &[onto(&big[0]), onto(&big[1])],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_pipeline(&draw);
            p.set_bind_group(0, &bg, &[]);
            p.set_vertex_buffer(0, vb.slice(..));
            p.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
            let g = args0[kind as usize * 2];
            let v = (how << 12) | (kind << 6);
            p.draw_indexed(g[2]..g[2] + g[0], g[3] as i32, v..v + VIEWS * VIEWS);
        }
        let mut from = big.clone();
        for l in 0..MIPS {
            let to = [one(&a, i as u32, l), if l == 0 { first.clone() } else { one(&b, if how == 0 { kind } else { kinds }, l - 1) }];
            let down = if l == 0 { &first_down } else { &down };
            let bg = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("flora mip"),
                layout: &down.get_bind_group_layout(0),
                entries: &[buf(10, &step[l as usize]), tv(97, &from[0]), tv(98, &from[1])],
            });
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("flora mip"), color_attachments: &[onto(&to[0]), onto(&to[1])], ..Default::default() });
            p.set_pipeline(down);
            p.set_bind_group(0, &bg, &[]);
            p.draw(0..3, 0..1);
            drop(p);
            from = to;
        }
        gpu.queue.submit(Some(e.finish()));
    }
    wait(gpu);
    println!("plant impostors: {} kinds, {} pictures from {} sides, baked in {:.1}s", kinds, what.len(), VIEWS * VIEWS, t0.elapsed().as_secs_f32());
    let all = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    (all(&a), all(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    // the programs of the impostors are sound: all of them are put together without a world (SOFT=1: without the graphics card)
    #[test]
    fn plant_programs() {
        needs!(Card);
        let gpu = &init_gpu();
        let d = &gpu.device;
        let (views, com, draw) = (include_str!("propscom.wgsl"), include_str!("floracom.wgsl"), include_str!("flora.wgsl"));
        for (name, text) in [
            ("flora place", format!("{}\n{}\n{com}\n{}", far_ground(), include_str!("treesnear.wgsl"), include_str!("floragen.wgsl"))),
            ("flora pick", format!("{com}\n{}", include_str!("floracull.wgsl"))),
            ("flora", format!("{com}\n{draw}")),
            ("flora impostors", format!("{views}\n{com}\n{draw}\n{}", include_str!("floraimp.wgsl"))),
            ("flora bake", format!("{views}\n{com}\n{draw}\n{}", include_str!("florabake.wgsl"))),
        ] {
            let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
            let _m = shader(gpu, name, &text);
            let wrong = pollster::block_on(scope.pop());
            assert!(wrong.is_none(), "{name}: {}", wrong.unwrap());
            println!("{name}: sound");
        }
    }
}
