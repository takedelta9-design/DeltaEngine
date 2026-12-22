// The world from above while it comes into being. A new one is simulated (worldsim/) and shown as it happens: plates drift and collide, rivers
// and ice wear the land down, the woods come back, people settle. Of every world some pictures are kept (making.bin): they pass by while it is loaded.
use super::*;
use crate::pipes::Keeps;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use ui_kit::{rgba, Rect, UiCtx};
use worldsim::look::{self, Moment};

// One world at a time: a stopped one needs a moment to end, and the next may be the same one, in the same folder
static ONE: Mutex<()> = Mutex::new(());
// what the simulation's threads and the window share
#[derive(Default)]
struct Shared {
    next: Mutex<VecDeque<Moment>>,
    part: AtomicU32,
    words: Mutex<Option<(String, String)>>, // to the last picture
    stop: AtomicBool,
    unseen: AtomicU32, // how often it waited in vain for the window to take a picture
    end: Mutex<Option<Result<(), worldsim::End>>>,
}
impl look::Watch for Shared {
    fn show(&self, m: &Moment) {
        let mut n = self.next.lock().unwrap();
        if n.len() > 3 {
            n.pop_front(); // the window is hidden, or slower than the world
        }
        n.push_back(Moment { px: m.px.clone(), when: m.when.clone(), what: m.what.clone() });
    }
    fn part(&self, p: f32) {
        self.part.store(p.to_bits(), Relaxed);
    }
    fn say(&self, when: String, what: String) {
        *self.words.lock().unwrap() = Some((when, what));
    }
    fn stop(&self) -> bool {
        self.stop.load(Relaxed)
    }
    fn looks(&self) -> bool {
        true
    }
    // the years of the people go by faster than anybody could watch: it goes on when the window has taken a picture, unless the window is hidden
    fn wait(&self) {
        let full = || self.next.lock().unwrap().len() > 2;
        for _ in 0..40 {
            if !full() {
                self.unseen.store(0, Relaxed);
                return;
            }
            if self.stop() || self.unseen.load(Relaxed) > 3 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        self.unseen.fetch_add(1, Relaxed);
    }
}
enum From {
    Life { shared: Arc<Shared>, since: f32, hold: f32 }, // seconds since the last picture came in, and how long one usually takes
    Kept { file: look::Kept, pos: f32, still: f32, pct: f32 }, // between which two pictures it is; for how long nothing was loaded
}
pub struct Making {
    from: From,
    pub seed: String,
    pipe: wgpu::RenderPipeline,
    smp: wgpu::Sampler,
    ub: wgpu::Buffer,
    tex: [Option<wgpu::TextureView>; 2],
    bg: Option<wgpu::BindGroup>,
    turned: f32,
    age: f32,
    pub when: String,
    pub what: String,
}
// the map: a square at the right, as high as the window
fn place(w: f32, h: f32) -> Rect {
    let side = h.min(w * 0.62);
    Rect::new(w - side, (h - side) * 0.5, side, side)
}
impl Making {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat, seed: String, from: From) -> Making {
        let d = &gpu.device;
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("map"), source: wgpu::ShaderSource::Wgsl(include_str!("map.wgsl").into()) });
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("map"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_map"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs_map"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let smp = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let ub = d.create_buffer(&wgpu::BufferDescriptor { label: Some("map"), size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Making { from, seed, pipe, smp, ub, tex: [None, None], bg: None, turned: 1.0, age: 0.0, when: String::new(), what: String::new() }
    }
    // makes world `seed` into its folder, on threads of its own
    pub fn life(gpu: &Gpu, format: wgpu::TextureFormat, seed: u32) -> Making {
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        std::thread::spawn(move || {
            // the window, and the driver with the big shaders, need some of the processor as well
            let threads = std::thread::available_parallelism().map_or(8, |n| n.get()).saturating_sub(4).clamp(2, 16);
            let out = front::new_dir(seed);
            let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| worldsim::threads(threads).install(|| worldsim::make(seed, Path::new("library"), Path::new(&out), &*s))));
            *s.end.lock().unwrap() = Some(r.unwrap_or_else(|_| Err(worldsim::End::Broke("crash.log says why".into()))));
        });
        Making::new(gpu, format, seed.to_string(), From::Life { shared, since: 0.0, hold: 0.5 })
    }
    // the kept pictures of a world that is there; none if it was made before they were kept
    pub fn kept(gpu: &Gpu, format: wgpu::TextureFormat, name: &str) -> Option<Making> {
        let file = look::Kept::open(Path::new(&front::world_dir(name)))?;
        let mut m = Making::new(gpu, format, name.into(), From::Kept { file, pos: 0.0, still: 0.0, pct: 0.0 });
        m.turn_to(gpu, None, 0);
        Some(m)
    }
    pub fn part(&self) -> f32 {
        match &self.from {
            From::Life { shared, .. } => f32::from_bits(shared.part.load(Relaxed)),
            From::Kept { pct, .. } => *pct,
        }
    }
    // how the making ended, once
    pub fn end(&self) -> Option<Result<(), worldsim::End>> {
        match &self.from {
            From::Life { shared, .. } => shared.end.lock().unwrap().take(),
            _ => None,
        }
    }
    // all pictures have been shown
    pub fn told(&self) -> bool {
        match &self.from {
            From::Life { shared, .. } => self.turned >= 1.0 && shared.next.lock().unwrap().is_empty(),
            From::Kept { file, pos, .. } => *pos >= file.many as f32 - 1.05,
        }
    }
    fn put(&mut self, gpu: &Gpu, slot: usize, data: &[u8], format: wgpu::TextureFormat) {
        let n = look::M as u32;
        let size = wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 };
        let t = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some("the world from above"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        let row = if format == wgpu::TextureFormat::Bc1RgbaUnorm { n * 2 } else { n * 4 };
        let rows = data.len() as u32 / row;
        gpu.queue.write_texture(t.as_image_copy(), data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(rows) }, size);
        self.tex[slot] = Some(t.create_view(&Default::default()));
    }
    fn bind(&mut self, gpu: &Gpu) {
        let Some(b) = &self.tex[1] else { return };
        let a = self.tex[0].as_ref().unwrap_or(b);
        let view = |v| wgpu::BindingResource::TextureView(v);
        self.bg = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &self.pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: view(a) },
                wgpu::BindGroupEntry { binding: 2, resource: view(b) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.smp) },
            ],
        }));
    }
    // kept pictures i and the one behind it; was: the one before
    fn turn_to(&mut self, gpu: &Gpu, was: Option<usize>, i: usize) {
        let From::Kept { file, .. } = &mut self.from else { return };
        let first = if was == Some(i.wrapping_sub(1)) { None } else { file.get(i) };
        let Some(next) = file.get(i + 1) else { return };
        match first {
            Some(p) => self.put(gpu, 0, &p.bc1, wgpu::TextureFormat::Bc1RgbaUnorm),
            None => self.tex.swap(0, 1),
        }
        self.put(gpu, 1, &next.bc1, wgpu::TextureFormat::Bc1RgbaUnorm);
        (self.when, self.what) = (next.when, next.what);
        self.bind(gpu);
    }
    // pct: how much is loaded, for the kept pictures: the story goes with it
    pub fn step(&mut self, gpu: &Gpu, dt: f32, pct: f32) {
        self.age += dt;
        let mut jump = None;
        let mut fresh = None;
        match &mut self.from {
            From::Life { shared, since, hold } => {
                *since += dt;
                let mut n = shared.next.lock().unwrap();
                self.turned += dt / *hold * if n.len() > 1 { 1.7 } else { 1.0 };
                if self.turned >= 1.0 {
                    if let Some(m) = n.pop_front() {
                        *hold = (*hold * 0.6 + since.clamp(0.12, 2.5) * 0.4).max(0.12);
                        (*since, self.turned) = (0.0, 0.0);
                        fresh = Some(m);
                    } else {
                        self.turned = 1.0;
                        if let Some(w) = shared.words.lock().unwrap().take() {
                            (self.when, self.what) = w;
                        }
                    }
                }
            }
            From::Kept { file, pos, still, pct: last } => {
                *still = if pct > *last { 0.0 } else { *still + dt };
                *last = pct;
                let end = file.many as f32 - 1.001;
                // where nothing is heard of the loading for long it still creeps on
                let goal = ((pct + (*still * 0.0008).min(0.09)) * end).clamp(0.0, end);
                let was = *pos as usize;
                *pos = (*pos + ((goal - *pos) * 2.0).clamp(0.0, if pct >= 1.0 { 45.0 } else { 18.0 }).max(if goal > *pos { 0.3 } else { 0.0 }) * dt).min(end);
                self.turned = pos.fract();
                let i = *pos as usize;
                if i != was {
                    jump = Some((was, i));
                }
            }
        }
        if let Some(m) = fresh {
            self.tex.swap(0, 1);
            self.put(gpu, 1, bytemuck::cast_slice(&m.px), wgpu::TextureFormat::Rgba8Unorm);
            (self.when, self.what) = (m.when, m.what);
            self.bind(gpu);
        }
        if let Some((was, i)) = jump {
            self.turn_to(gpu, Some(was), i);
        }
    }
    // The words beside the map. pct: of what is being done, says: what that is, hint: which keys do something
    pub fn words(&self, ui: &mut UiCtx, pct: f32, says: &str, hint: &str) {
        let s = ui.screen;
        let map = place(s.w, s.h);
        let left = Rect::new(0.0, 0.0, map.x, s.h);
        ui.rect_grad(left, 0.0, rgba(9, 11, 10, 1.0), rgba(17, 20, 18, 1.0), 0.0, [0.0; 4], 0.0);
        let size = (s.h / 900.0).clamp(0.7, 1.8) * (left.w / (s.h / 900.0 * 620.0)).clamp(0.6, 1.0);
        let x = (left.w * 0.12).clamp(24.0, 120.0);
        let wide = left.w - x - 28.0 * size;
        let (paper, grey, brass) = (front::PAPER, front::GREY, ui_proto::BRASS);
        ui.text(x, s.h * 0.12, 26.0 * size, true, "DELTAENGINE", paper);
        ui.rect(Rect::new(x + 1.0, s.h * 0.12 + 37.0 * size, 30.0 * size, 2.0), 0.0, brass);
        ui.text(x, s.h * 0.12 + 50.0 * size, 14.0 * size, false, &format!("World {}", self.seed), grey);
        let y = s.h * 0.43;
        ui.text(x, y, 31.0 * size, true, &self.when, paper);
        let mut at = y + 52.0 * size;
        for l in lines(ui, 17.0 * size, wide, &self.what) {
            ui.text(x, at, 17.0 * size, false, &l, grey);
            at += 26.0 * size;
        }
        let by = s.h * 0.80;
        let pct = pct.clamp(0.0, 1.0);
        ui.rect(Rect::new(x, by, wide, 2.0), 0.0, rgba(235, 228, 215, 0.14));
        ui.rect(Rect::new(x, by, (wide * pct).max(2.0), 2.0), 0.0, brass);
        let p = format!("{:.0} %", pct * 100.0);
        let (pw, _) = ui.measure(13.0 * size, true, &p);
        ui.text(x + wide - pw, by - 24.0 * size, 13.0 * size, true, &p, brass);
        ui.text(x, by - 24.0 * size, 13.0 * size, false, says, grey);
        let mut at = by + 14.0 * size;
        for t in [front::compiling(), hint.to_string()].iter().filter(|t| !t.is_empty()) {
            for l in lines(ui, 12.5 * size, wide, t) {
                ui.text(x, at, 12.5 * size, false, &l, grey);
                at += 19.0 * size;
            }
        }
    }
}
impl atlas::Under for Making {
    // under the words; the window has w x h pixels
    fn draw(&self, gpu: &Gpu, p: &mut wgpu::RenderPass, w: f32, h: f32) {
        let Some(bg) = &self.bg else { return };
        let r = place(w, h);
        let at = |x: f32, y: f32| [x / w * 2.0 - 1.0, 1.0 - y / h * 2.0];
        let (a, b) = (at(r.x, r.y), at(r.x + r.w, r.y + r.h));
        let u = [a[0], a[1], b[0], b[1], self.turned.clamp(0.0, 1.0), (self.age / 1.2).clamp(0.0, 1.0), 0.0, 0.0];
        gpu.queue.write_buffer(&self.ub, 0, bytemuck::cast_slice(&u));
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, bg, &[]);
        p.draw(0..4, 0..1);
    }
}
impl Drop for Making {
    fn drop(&mut self) {
        if let From::Life { shared, .. } = &self.from {
            shared.stop.store(true, Relaxed);
        }
    }
}
// broken where they get wider than that
fn lines(ui: &mut UiCtx, px: f32, wide: f32, text: &str) -> Vec<String> {
    let mut o = vec![String::new()];
    for w in text.split_whitespace() {
        let last = o.last_mut().unwrap();
        let more = if last.is_empty() { w.to_string() } else { format!("{last} {w}") };
        if !last.is_empty() && ui.measure(px, false, &more).0 > wide {
            o.push(w.into());
        } else {
            *last = more;
        }
    }
    o
}
