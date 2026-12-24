// The surf around the camera (shore.wgsl): a square of 128 m, 512 cells a side, in which the sea at the beach is worked out as water that
// runs, breaks, climbs the sand and parts around what lies on it. It moves along with the camera as a torus and rests where no shore is near.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

const N: u32 = 512;
const CELL_M: f32 = 0.25;
const HALF: f32 = N as f32 * CELL_M * 0.5;
const DT: f32 = 1.0 / 120.0;
const MOST: u32 = 6; // steps in one frame: under 20 frames a second the surf runs slower than the clock
const CAUST: u32 = 512;
const DROPS: u32 = 16384;
#[derive(Clone)]
pub struct Shore {
    pub ub: wgpu::Buffer, // ShoreU in shoreread.wgsl
    first: wgpu::Buffer,  // the same for the first step of a frame, which has to know where the square was before
    pub top: wgpu::TextureView,
    pub bed: wgpu::TextureView,
    pub a: wgpu::TextureView,
    pub b: wgpu::TextureView,
    caust: wgpu::TextureView,
    pub under_c: wgpu::TextureView,
    pub under_d: wgpu::TextureView,
    samp: wgpu::Sampler,
    p_bed: (wgpu::ComputePipeline, view::Bound),
    p_step: (wgpu::ComputePipeline, Vec<view::Bound>), // by which of the two states is read, and whether it is the first step
    p_pub: (wgpu::ComputePipeline, Vec<view::Bound>),
    p_light: Vec<(wgpu::ComputePipeline, view::Bound)>,
    p_spray: (wgpu::ComputePipeline, view::Bound),
    d_spray: (wgpu::RenderPipeline, view::Bound),
    frame: std::cell::Cell<u32>,
    cur: std::cell::Cell<usize>,
    at: std::cell::Cell<Option<[f32; 2]>>, // centre of the square while it runs
    asked: std::cell::Cell<([f32; 3], (bool, bool))>,
    last: std::cell::Cell<f32>,
    rest: std::cell::Cell<f32>,
    wade: wgpu::Buffer, // who wades: eight spheres, then how each moves
    legs: std::cell::Cell<[[[f32; 4]; 8]; 2]>, // where they were in the last frame, and how fast
    bed_state: std::cell::Cell<Option<([f32; 2], f32, bool)>>,
    offline: bool,
}
// the net of light on the sea bed is the same for everybody
fn net(d: &wgpu::Device, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::TextureView {
    d.create_texture(&wgpu::TextureDescriptor { label: Some("net of light"), size: wgpu::Extent3d { width: CAUST, height: CAUST, depth_or_array_layers: 4 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] })
        .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}
impl Twin for Shore {
    fn twin(&self, s: &Swap) -> Shore {
        Shore {
            ub: self.ub.twin(s),
            first: self.first.twin(s),
            wade: self.wade.twin(s),
            top: self.top.twin(s),
            bed: self.bed.twin(s),
            a: self.a.twin(s),
            b: self.b.twin(s),
            under_c: self.under_c.twin(s),
            under_d: self.under_d.twin(s),
            at: Default::default(),
            asked: std::cell::Cell::new(([f32::NAN; 3], (false, false))),
            rest: Default::default(),
            legs: Default::default(),
            bed_state: Default::default(),
            ..self.clone()
        }
    }
}
impl Shore {
    pub fn new(gpu: &Gpu, g: &wgpu::Buffer, site: &site::Site, ocean: &ocean::Ocean, size: (u32, u32), fmt: wgpu::TextureFormat, ms: wgpu::MultisampleState) -> Shore {
        let d = &gpu.device;
        use wgpu::{BufferUsages as B, TextureUsages as T};
        let tex = |label: &str, (w, h, l): (u32, u32, u32), format, usage| {
            let kind = if w == N { Kind::Land } else { Kind::Drawn(view::SCENE) };
            let t = d.own_texture(kind, &wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: l }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(if l > 1 { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 }), ..Default::default() })
        };
        let (f32x4, f16x4) = (wgpu::TextureFormat::Rgba32Float, wgpu::TextureFormat::Rgba16Float);
        let rw = T::STORAGE_BINDING | T::TEXTURE_BINDING;
        let drawn = T::RENDER_ATTACHMENT | T::TEXTURE_BINDING;
        let sq = (N, N, 1);
        let s: Vec<_> = (0..2).map(|_| tex("surf: water", sq, f32x4, rw)).collect();
        let t: Vec<_> = (0..2).map(|_| tex("surf: foam", sq, f32x4, rw)).collect();
        let l: Vec<_> = (0..2).map(|_| tex("surf: up and down", sq, f32x4, rw)).collect();
        let bed = tex("surf: bed", sq, f32x4, rw);
        let top = tex("surf: stones", sq, wgpu::TextureFormat::R16Float, drawn);
        let (a, b) = (tex("surf: surface", sq, f16x4, rw), tex("surf: flow", sq, f16x4, rw));
        let caust = net(d, f16x4, rw);
        let under_c = tex("under water", (size.0, size.1, 1), fmt, drawn);
        let under_d = tex("under water depth", (size.0, size.1, 1), wgpu::TextureFormat::Depth32Float, drawn);
        let buf = |size: u64, usage| d.own_buffer(&wgpu::BufferDescriptor { label: Some("surf"), size, usage, mapped_at_creation: false });
        let (ub, first) = (buf(64, B::UNIFORM | B::COPY_DST), buf(64, B::UNIFORM | B::COPY_DST));
        let count = d.create_buffer(&wgpu::BufferDescriptor { label: Some("net of light"), size: (CAUST * CAUST * 16) as u64, usage: B::STORAGE, mapped_at_creation: false });
        let wade = buf(256, B::UNIFORM | B::COPY_DST);
        let m = shader(gpu, "surf", &format!("{}\n{}", GROUND, include_str!("shore.wgsl")));
        let pipe = |f: &str| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &m, entry_point: Some(f), compilation_options: Default::default(), cache: None });
        fn tv(binding: u32, v: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) }
        }
        fn bv(binding: u32, v: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: v.as_entire_binding() }
        }
        let group = |p: &wgpu::ComputePipeline, e: &[wgpu::BindGroupEntry]| landmap::bind(&d, &wgpu::BindGroupDescriptor { label: Some("surf"), layout: &p.get_bind_group_layout(0), entries: e });
        let p = pipe("sbed");
        let bg = group(&p, &[&[bv(0, g), bv(169, &ub), tv(183, &bed), tv(185, &top)][..], &site.entries(&[135, 136, 137])].concat());
        let p_bed = (p, bg);
        let p = pipe("sstep");
        let bgs = (0..4).map(|k| group(&p, &[&[bv(0, g), bv(169, if k < 2 { &ub } else { &first }), tv(180, &s[k % 2]), tv(181, &t[k % 2]), tv(182, &bed), tv(183, &s[1 - k % 2]), tv(184, &t[1 - k % 2]), tv(237, &l[k % 2]), tv(238, &l[1 - k % 2]), bv(239, &wade)][..], &ocean.entries(&[165, 167])].concat())).collect();
        let p_step = (p, bgs);
        let p = pipe("spub");
        let bgs = (0..2).map(|k| group(&p, &[bv(169, &ub), tv(180, &s[k]), tv(181, &t[k]), tv(182, &bed), tv(186, &a), tv(187, &b)])).collect();
        let p_pub = (p, bgs);
        let mut p_light = Vec::new();
        for f in ["cclear", "csplat", "cresolve"] {
            let p = pipe(f);
            let e = match f {
                "cclear" => vec![bv(188, &count)],
                "csplat" => [vec![bv(0, g), bv(188, &count)], ocean.entries(&[166, 167])].concat(),
                _ => vec![bv(188, &count), tv(189, &caust)],
            };
            let bg = group(&p, &e);
            p_light.push((p, bg));
        }
        let drops = buf(DROPS as u64 * 32, B::STORAGE);
        let p = pipe("kmove");
        let bg = group(&p, &[bv(0, g), bv(169, &ub), tv(168, &a), tv(176, &b), tv(182, &bed), bv(190, &drops), bv(239, &wade), wgpu::BindGroupEntry { binding: 167, resource: wgpu::BindingResource::Sampler(&ocean.samp) }]);
        let p_spray = (p, bg);
        let m = shader(gpu, "spray", include_str!("spray.wgsl"));
        let p = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("spray"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_spray"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::Greater), stencil: Default::default(), bias: Default::default() }),
            multisample: ms,
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_spray"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        });
        let bg = landmap::bind(&d, &wgpu::BindGroupDescriptor { label: Some("spray"), layout: &p.get_bind_group_layout(0), entries: &[bv(0, g), bv(191, &drops)] });
        let d_spray = (p, bg);
        let offline = !matches!(std::env::args().nth(1).as_deref(), None | Some("fly"));
        Shore { ub, first, top, bed, a, b, caust, under_c, under_d, samp: ocean.samp.clone(), p_bed, p_step, p_pub, p_light, p_spray, d_spray, frame: Default::default(), cur: Default::default(), at: Default::default(), asked: std::cell::Cell::new(([f32::NAN; 3], (false, false))), last: std::cell::Cell::new(f32::NAN), rest: Default::default(), wade, legs: Default::default(), bed_state: std::cell::Cell::new(None), offline }
    }
    // the bindings of shoreread.wgsl (and 167, the sampler of the sea)
    pub fn entries(&self, which: &[u32]) -> Vec<wgpu::BindGroupEntry<'_>> {
        which
            .iter()
            .map(|&b| wgpu::BindGroupEntry {
                binding: b,
                resource: match b {
                    167 => wgpu::BindingResource::Sampler(&self.samp),
                    169 => self.ub.as_entire_binding(),
                    _ => wgpu::BindingResource::TextureView(match b {
                        168 => &self.a,
                        176 => &self.b,
                        177 => &self.caust,
                        178 => &self.under_c,
                        179 => &self.under_d,
                        _ => &self.bed,
                    }),
                },
            })
            .collect()
    }
    // is there a beach in the square, and is the sea shallow enough somewhere for light to draw its net on the bed?
    fn beach(&self, c: [f32; 2], key: f32) -> (bool, bool) {
        let (was, yes) = self.asked.get();
        if was == [c[0], c[1], key] {
            return yes;
        }
        let (mut sea, mut sand, mut bed) = (false, false, false);
        let step = 2.0 / 13.0 * HALF;
        'scan: for y in 0..14 {
            let pz = c[1] + y as f32 * step - HALF;
            for x in 0..14 {
                let (h, w) = world::land_abs((c[0] + x as f32 * step - HALF) as f64, pz as f64);
                if w < 0.01 {
                    sea |= h < 0.0;
                    sand |= h > -1.6;
                    bed |= h > -10.0;
                    if sea && sand && bed {
                        break 'scan;
                    }
                }
            }
        }
        let yes = (sea && sand, sea && bed);
        self.asked.set(([c[0], c[1], key], yes));
        yes
    }
    // one frame. Returns whether the surf runs, and whether the ground has to be drawn with the sea at the shore
    // legs: feet, hips and chest of the person and of whoever is next to them, or the marks of their last steps (x, y, z, radius; from world::org)
    pub fn update(&self, gpu: &Gpu, e: &mut wgpu::CommandEncoder, pos: Vec3, time: f32, key: f32, props: Option<&props::Props>, legs: [[f32; 4]; 8]) -> (bool, bool) {
        let (q, d) = (&gpu.queue, &gpu.device);
        let dt = time - self.last.replace(time);
        self.frame.set(self.frame.get().wrapping_add(1) & 0xffff);
        let long = if (0.0..0.5).contains(&dt) { dt.min(0.05) } else { 0.0 };
        let snap = |v: f32| (v / 2.0).round() * 2.0;
        let c = [snap(pos.x), snap(pos.z)];
        let (on, lit) = if pos.y < 120.0 { self.beach(c, key) } else { (false, false) };
        let light = |p: &mut wgpu::ComputePass| {
            for (k, (pipe, bg)) in self.p_light.iter().enumerate() {
                p.set_pipeline(pipe);
                p.set_bind_group(0, bg, &[]);
                let [x, y, z] = [[256, CAUST * CAUST * 4 / 65536, 1], [CAUST / 8, CAUST / 8, 1], [CAUST / 8, CAUST / 8, 4]][k];
                p.dispatch_workgroups(x, y, z);
            }
        };
        let put = |b: &wgpu::Buffer, prev: Option<[f32; 2]>, ahead: f32| {
            let o = prev.unwrap_or([0.0; 2]);
            q.write_buffer(b, 0, bytemuck::cast_slice(&[c[0], c[1], HALF, CELL_M, o[0], o[1], prev.is_some() as u32 as f32, CELL_M, DT, ahead, on as u32 as f32, props.is_some() as u32 as f32, long, self.frame.get() as f32, 0.0, 0.0]));
        };
        if !on {
            self.at.set(None);
            self.bed_state.set(None);
            put(&self.ub, None, 0.0);
            if lit {
                light(&mut e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("light on the sea bed"), timestamp_writes: None }));
            }
            return (false, lit);
        }
        self.wading(q, legs, dt);
        let old = self.at.replace(Some(c));
        let wg = N / 8;
        let bed = |e: &mut wgpu::CommandEncoder| {
            if let Some(p) = props {
                p.shore_top(q, e, &self.top);
            } else {
                clear(e, &self.top);
            }
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("surf bed"), timestamp_writes: None });
            p.set_pipeline(&self.p_bed.0);
            p.set_bind_group(0, &self.p_bed.1, &[]);
            p.dispatch_workgroups(wg, wg, 1);
            self.bed_state.set(Some((c, key, props.is_some())));
        };
        let steps = |e: &mut wgpu::CommandEncoder, n: u32, first: bool| {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("surf"), timestamp_writes: None });
            p.set_pipeline(&self.p_step.0);
            for k in 0..n {
                let cur = self.cur.get();
                p.set_bind_group(0, &self.p_step.1[cur + if first && k == 0 { 2 } else { 0 }], &[]);
                p.dispatch_workgroups(wg, wg, 1);
                self.cur.set(1 - cur);
            }
        };
        if old.is_none() && self.offline {
            // a picture shows a shore whose waves have been coming in for a while
            put(&self.ub, Some(c), -16.0);
            put(&self.first, None, -16.0);
            let mut e = d.create_command_encoder(&Default::default());
            bed(&mut e);
            q.submit(Some(e.finish()));
            for k in 0..240 {
                let ahead = -16.0 + k as f32 * 8.0 * DT;
                put(&self.ub, Some(c), ahead);
                let mut e = d.create_command_encoder(&Default::default());
                steps(&mut e, 8, k == 0);
                q.submit(Some(e.finish()));
                if k % 24 == 23 {
                    wait(gpu);
                }
            }
        }
        let moved = old != Some(c);
        put(&self.ub, Some(c), 0.0);
        put(&self.first, if old.is_none() && self.offline { Some(c) } else { old }, 0.0);
        if moved || props.is_some() || self.bed_state.get() != Some((c, key, false)) {
            bed(e);
        }
        let left = self.rest.get() + if (0.0..0.5).contains(&dt) { dt } else { 0.0 };
        let mut n = ((left / DT) as u32).min(MOST);
        self.rest.set((left - n as f32 * DT).clamp(0.0, DT));
        if moved {
            n = n.max(1); // cells that came into the square are filled by the first step
        }
        steps(e, n, true);
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("surf surface"), timestamp_writes: None });
            p.set_pipeline(&self.p_pub.0);
            p.set_bind_group(0, &self.p_pub.1[self.cur.get()], &[]);
            p.dispatch_workgroups(wg, wg, 1);
            light(&mut p);
            if long > 0.0 {
                p.set_pipeline(&self.p_spray.0);
                p.set_bind_group(0, &self.p_spray.1, &[]);
                p.dispatch_workgroups(DROPS / 256, 1, 1);
            }
        }
        if let Some(p) = props {
            p.drift(e);
        }
        (true, true)
    }
}
impl Shore {
    // Who stands in the water, and how fast each of their spheres moves. One that has not moved at all is the mark of a step, and one that
    // is somewhere else altogether belongs to somebody else now: neither pushes the water
    fn wading(&self, q: &wgpu::Queue, legs: [[f32; 4]; 8], dt: f32) {
        let [was, speed] = self.legs.get();
        let o = world::org();
        let mut out = [[0.0f32; 4]; 16];
        let mut fast = [[0.0f32; 4]; 8];
        for i in 0..8 {
            let (a, b) = (was[i], legs[i]);
            if b[3] <= 0.0 || a[3] <= 0.0 || (i > 3 && a == b) {
                continue;
            }
            let v = if (0.001..0.2).contains(&dt) { std::array::from_fn(|k| (b[k] - a[k]) / dt) } else { [0.0f32; 3] };
            if v.iter().any(|v| v.abs() > 14.0) {
                continue;
            }
            for k in 0..3 {
                fast[i][k] = speed[i][k] + (v[k] - speed[i][k]) * 0.6;
            }
            // water gives way: at a run it is not pushed as fast as the foot goes
            let h = (2.2 / fast[i][0].hypot(fast[i][2]).max(0.01)).min(1.0);
            out[i] = [(b[0] as f64 + o.x) as f32, b[1], (b[2] as f64 + o.y) as f32, b[3]];
            out[i + 8] = [fast[i][0] * h, fast[i][1].clamp(-3.0, 3.0), fast[i][2] * h, 0.0];
        }
        self.legs.set([legs, fast]);
        q.write_buffer(&self.wade, 0, bytemuck::cast_slice(&out));
    }
    // the drops in the air, over everything that is solid
    pub fn spray(&self, p: &mut wgpu::RenderPass) {
        if self.at.get().is_some() {
            p.set_pipeline(&self.d_spray.0);
            p.set_bind_group(0, &self.d_spray.1, &[]);
            p.draw(0..6, 0..DROPS);
        }
    }
}
pub fn clear(e: &mut wgpu::CommandEncoder, v: &wgpu::TextureView) {
    e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("surf: no stones"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(NONE), store: wgpu::StoreOp::Store } })], ..Default::default() });
}
pub const NONE: wgpu::Color = wgpu::Color { r: -100.0, g: 0.0, b: 0.0, a: 0.0 };
