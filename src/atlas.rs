// The map of the people: everybody who lives in this world and ever did, where they live and work, what made them ill, over all the years. M opens it
// while playing. The land comes from map.bin, everything else from people.bin; the words on its pages are written in worldsim/src/people/book.rs.
use super::*;
use crate::pipes::Keeps;
use gamepad::*;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{mpsc, Arc};
use ui_kit::{rgba, Rect, UiCtx};
use wgpu::util::DeviceExt;
use winit::keyboard::KeyCode;
use worldsim::people::book::{self, Bit, Book, To, NEVER};
use worldsim::people::{map as land, roads, thousands, trades};

const LONG: f32 = 262144.0;
const ALIVE: i32 = i32::MAX;
const YEAR: f32 = 365.0;
const MOVING: usize = 24576; // shapes that are put together anew for every picture
const PAPER: [f32; 4] = front::PAPER;
const GREY: [f32; 4] = front::GREY;
const BRASS: [f32; 4] = ui_proto::BRASS;
const RED: [f32; 4] = [0.90, 0.33, 0.22, 1.0];
// of the businesses: from the land, made, sold and carried, for everybody
const SORTS: [(&str, [u8; 3]); 4] = [("Fields, herds, woods, water", [136, 178, 92]), ("Dug, made and built", [226, 150, 72]), ("Sold, carried, reckoned", [104, 164, 206]), ("Healing, schools, order", [196, 130, 190])];
fn sort(kind: usize) -> usize {
    use trades::*;
    match kind {
        FARM | HERDS | BOATS | WOODS => 0,
        SHOP | INN | CARTER | OFFICE | GARAGE => 2,
        DOCTOR | HOSPITAL | TEACHER | HALL => 3,
        _ => 1,
    }
}
fn wrap(d: f32) -> f32 {
    d - LONG * (d / LONG).round()
}
fn pack(c: [u8; 3], a: f32) -> u32 {
    u32::from_le_bytes([c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8])
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Shape {
    a: [f32; 2], // metres
    b: [f32; 2],
    size: [f32; 2], // half as wide: in metres, and at least so many pixels
    days: [f32; 2], // there from and until
    col: u32,
    kind: u32, // form, and what it is * 256
}
const LINE: u32 = 0;
const HOUSE: u32 = 1;
const RING: u32 = 2;
const GLOW: u32 = 3;
const FIELDS: u32 = 4;
const TIP: u32 = 5;
const PLAIN: u32 = 4 << 8;
const RIVER: u32 = 5 << 8;
const ALWAYS: [f32; 2] = [-1e9, 1e9];
impl Shape {
    fn line(a: (f32, f32), b: (f32, f32), wide: f32, px: f32, col: u32) -> Shape {
        Shape { a: a.into(), b: b.into(), size: [wide, px], days: ALWAYS, col, kind: LINE | PLAIN }
    }
    fn dot(a: (f32, f32), px: f32, col: u32) -> Shape {
        Shape::line(a, a, 0.0, px, col)
    }
    fn ring(a: (f32, f32), px: f32, col: u32) -> Shape {
        Shape { kind: RING | PLAIN, ..Shape::dot(a, px, col) }
    }
    fn glow(a: (f32, f32), px: f32, col: u32) -> Shape {
        Shape { kind: GLOW | PLAIN, ..Shape::dot(a, px, col) }
    }
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct U {
    mid: [f32; 2],
    mpp: f32,
    day: f32,
    rect: [f32; 4],
    win: [f32; 2],
    time: f32,
    show: f32,
    tone: [[f32; 4]; 6],
    flat: f32,
    grey: f32,
    pad: [f32; 2],
}
// what is drawn under the menus
pub trait Under {
    fn draw(&self, gpu: &Gpu, p: &mut wgpu::RenderPass, w: f32, h: f32);
}
// A world that was read: the book and what lies on the card
struct World {
    book: Arc<Book>,
    queue: wgpu::Queue,
    pipes: [wgpu::RenderPipeline; 2], // the land, the shapes
    groups: [wgpu::BindGroup; 2],
    ub: wgpu::Buffer,
    still: wgpu::Buffer, // all that stays where it is
    parts: [u32; 4], // where the paths begin in it, the streets, the houses, and the end
    rivers: Vec<f32>, // half as wide, the widest first: they come before all that
    moving: wgpu::Buffer,
    work: Vec<[u16; 4]>,   // for every year and place: people at work, by sort
    most: f32,             // people in the best year
    ills: Vec<u32>,        // who fell ill in every year
}
enum State {
    Closed,
    Reading(mpsc::Receiver<Result<World, String>>, Arc<AtomicU32>),
    There(Box<World>),
    Failed(String),
}
#[derive(Clone, Copy, PartialEq)]
enum Ink { Title, Kind, Head, Text, Link, When }
// a page as it was set: words with their places
struct Piece {
    x: f32,
    y: f32,
    w: f32,
    px: f32,
    ink: Ink,
    text: String,
    to: Option<To>,
    day: i32,
}
struct Sheet {
    to: To,
    wide: f32,
    pieces: Vec<Piece>,
    high: f32,
}
// the sickness whose days are shown: from when until when, and how many had it on each
struct Watch {
    strain: u32,
    from: i32,
    till: i32,
    daily: Vec<u32>,
}
#[derive(Clone, Copy, PartialEq)]
enum Drag { No, Map(f32), Time, Page }
// the mouse, or the pointer of a controller
#[derive(Clone, Copy, Default)]
struct Hand {
    at: (f32, f32),
    pressed: bool,
    down: bool,
    released: bool,
    wheel: f32,
}
pub struct Atlas {
    pub open: bool,
    show: f32,
    state: State,
    mid: (f32, f32),
    mpp: f32,
    fly: Option<((f32, f32), f32)>, // where to, and how close
    day: f32,
    play: bool,
    speed: usize,
    mode: usize, // people, work, sickness
    watch: Option<Watch>,
    to: To,
    back: Vec<(To, f32)>,
    sheet: Option<Sheet>,
    scroll: f32,
    typing: bool,
    text: String,
    found: (String, Vec<(String, String, To)>),
    pointer: (f32, f32),
    by_pad: bool,
    drag: Drag,
    was: (f32, f32),   // where the hand was: the mouse, or the controller's pointer
    mouse: (f32, f32), // where the mouse itself was
    hover: Option<To>,
    draws: (u32, u32), // how many of the moving shapes lie under the rest, and how many over it
    map: Rect,
    time: f32,
    me: Option<(f32, f32)>,
    began: bool,
    returns: bool, // "Back" was clicked
    pub visit: Option<((f32, f32), f32)>, // the player wants to be there: where, and how wide it is
}

// ---- Reading
fn read(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, dir: PathBuf, told: Arc<AtomicU32>) -> Result<World, String> {
    let file = dir.join("map.bin");
    let whole = || std::fs::metadata(&file).is_ok_and(|m| m.len() as usize == land::bytes());
    // the world that is being played knows more than its files: what has happened since
    let playing = towns::people().filter(|_| dir == Path::new(&landmap::dir()) && whole());
    let book = match playing.or_else(|| if whole() { Book::read(&dir).map(Arc::new) } else { None }) {
        Some(b) => b,
        // a world from before there were people, or from before they worked
        None => Arc::new(towns::book(&dir, &|p| told.store((p * 1000.0) as u32, Relaxed))?),
    };
    let bytes = std::fs::read(&file).map_err(|e| e.to_string())?;
    let mut from = 0;
    let mut views = vec![];
    for (n, mips) in land::SIZES {
        let size = wgpu::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 };
        let t = device.create_texture(&wgpu::TextureDescriptor { label: Some("atlas land"), size, mip_level_count: mips as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Bc1RgbaUnorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
        for k in 0..mips {
            let m = n >> k;
            let data = &bytes[from..from + m * m / 2];
            queue.write_texture(wgpu::TexelCopyTextureInfo { mip_level: k as u32, ..t.as_image_copy() }, data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(m as u32 * 2), rows_per_image: Some(m as u32 / 4) }, wgpu::Extent3d { width: m as u32, height: m as u32, depth_or_array_layers: 1 });
            from += m * m / 2;
        }
        views.push(t.create_view(&Default::default()));
    }
    let m = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("atlas"), source: wgpu::ShaderSource::Wgsl(include_str!("atlas.wgsl").into()) });
    let pipe = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>]| {
        device.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("atlas"),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        })
    };
    let shape = wgpu::VertexBufferLayout { array_stride: 40, step_mode: wgpu::VertexStepMode::Instance, attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x2, 3 => Float32x2, 4 => Unorm8x4, 5 => Uint32] };
    let pipes = [pipe("vs_land", "fs_land", &[]), pipe("vs_shape", "fs_shape", &[Some(shape)])];
    let smp = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
    let ub = device.create_buffer(&wgpu::BufferDescriptor { label: Some("atlas"), size: std::mem::size_of::<U>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let all = [
        wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[0]) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&views[1]) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&smp) },
        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(landmap::heights().ok_or("the world is not loaded")?) },
    ];
    let group = |k: usize, e: &[wgpu::BindGroupEntry]| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("atlas"), layout: &pipes[k].get_bind_group_layout(0), entries: e });
    let groups = [group(0, &[all[0].clone(), all[1].clone(), all[3].clone(), all[4].clone()]), group(1, &all)];
    let (shapes, parts, rivers) = built(&book);
    let still = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("atlas"), contents: bytemuck::cast_slice(&shapes), usage: wgpu::BufferUsages::VERTEX });
    let moving = device.create_buffer(&wgpu::BufferDescriptor { label: Some("atlas"), size: (MOVING * std::mem::size_of::<Shape>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let n = book.places.len();
    let years = book.counts.len();
    let mut work = vec![[0u16; 4]; years * n];
    for (firm, from, to) in book.jobs() {
        let (p, k) = (book.shop(firm).place as usize, sort(book.trade(firm)));
        for y in (from as usize + 364) / 365..(to.min(book.today) as usize).div_ceil(365).min(years) {
            work[y * n + p][k] += 1;
        }
    }
    let most = book.counts.iter().map(|c| c[0]).max().unwrap_or(1) as f32;
    let ills = (1..=years as i32).map(|y| (0..n as u32).map(|p| book.fell_ill(y, p)).sum()).collect();
    Ok(World { queue: queue.clone(), pipes, groups, ub, still, parts, rivers, moving, work, most, ills, book })
}
// Everything that stays where it is
fn built(b: &Book) -> (Vec<Shape>, [u32; 4], Vec<f32>) {
    // The rivers: from every node to the one it hands its water to (common.wgsl reads them the same way)
    let r = &landmap::maps().r;
    let n = landmap::N as usize;
    let spot = |c: usize| { let k = r[c]; ((c % n) as f32 * 64.0 + (k & 63) as f32 + 0.5, (c / n) as f32 * 64.0 + (k >> 6 & 63) as f32 + 0.5) };
    const WAY: [(usize, usize); 9] = [(0, 0), (1, 0), (0, 1), (4095, 0), (0, 4095), (1, 1), (4095, 1), (4095, 4095), (1, 4095)];
    let mut o: Vec<Shape> = r.iter().enumerate().filter(|k| (1..9).contains(&(k.1 >> 12 & 15))).map(|(c, k)| {
        let (x, y) = WAY[(k >> 12 & 15) as usize];
        let wide = 0.6 * ((k >> 16 & 255) as f32 / 255.0 * 5.010_635).exp();
        let next = (c / n + y) % n * n + (c % n + x) % n;
        // where it ends the sea or a lake begins, at its own place
        let to = if r[next] == 0 { ((next % n) as f32 * 64.0 + 32.0, (next / n) as f32 * 64.0 + 32.0) } else { spot(next) };
        Shape { kind: LINE | RIVER, ..Shape::line(spot(c), to, wide, 0.30 + 0.55 * (wide / 10.0).min(1.0), pack([58, 120, 146], 1.0)) }
    }).collect();
    o.sort_by(|a, b| b.size[0].total_cmp(&a.size[0]));
    let rivers: Vec<f32> = o.iter().map(|s| s.size[0]).collect();
    let days = |from: i32, to: i32| [from as f32, if to == ALIVE { 1e9 } else { to as f32 }];
    // The paths, as they run over the ground (worldsim/src/people/roads.rs); the world has the same ones
    for r in &b.roads {
        let (busy, road) = ((r.load / 60.0).min(1.0).sqrt(), (r.kind & roads::BETWEEN) as f32);
        let col = if r.kind & roads::BRIDGE != 0 { [240, 226, 196] } else { [222, 198, 152] };
        let see = if r.kind & roads::FERRY != 0 { 0.35 } else { 1.0 };
        o.push(Shape { a: r.a.into(), b: r.b.into(), size: [1.6 + 2.0 * busy + 0.6 * road, 0.55 + 0.75 * busy + 0.25 * road], days: days(r.from, ALIVE), col: pack(col, see), kind: LINE });
    }
    let mut parts = [rivers.len() as u32, o.len() as u32, 0, 0];
    for k in 0..b.streets {
        let (p, q, from) = b.street(k);
        o.push(Shape { a: p.into(), b: q.into(), size: [2.6, 0.5], days: days(from, ALIVE), col: pack([206, 188, 152], 1.0), kind: LINE | 1 << 8 });
    }
    parts[2] = o.len() as u32;
    let mut house = |s: book::Spot, col: u32, class: u32| {
        let (long, wide) = s.half;
        let (x, y) = (s.way.cos() * long, s.way.sin() * long);
        o.push(Shape { a: [s.at.0 - x, s.at.1 - y], b: [s.at.0 + x, s.at.1 + y], size: [wide, 0.55], days: days(s.from, s.to), col, kind: HOUSE | class << 8 });
    };
    const ROOFS: [[u8; 3]; 5] = [[206, 186, 154], [190, 140, 110], [176, 160, 140], [214, 200, 176], [168, 128, 104]];
    for h in 0..b.homes as u32 {
        let r = (h.wrapping_mul(0x9e37_79b9) >> 8 & 0xffff) as f32 / 65535.0;
        house(b.house(h), pack(ROOFS[(r * 5.0) as usize % 5], 1.0), 2);
    }
    for f in 0..b.firms as u32 {
        house(b.shop(f), pack(SORTS[sort(b.trade(f))].1, 1.0), 3);
    }
    parts[3] = o.len() as u32;
    (o, parts, rivers)
}

impl Atlas {
    pub fn new() -> Atlas {
        Atlas {
            open: false, show: 0.0, state: State::Closed, mid: (0.0, 0.0), mpp: 60.0, fly: None, day: 0.0, play: false, speed: 1, mode: 0, watch: None, to: To::World, back: vec![], sheet: None, scroll: 0.0,
            typing: false, text: String::new(), found: Default::default(), pointer: (0.0, 0.0), by_pad: false, drag: Drag::No, was: (0.0, 0.0), mouse: (0.0, 0.0), hover: None, draws: (0, 0), map: Rect::new(0.0, 0.0, 1.0, 1.0), time: 0.0, me: None, began: false, returns: false, visit: None,
        }
    }
    // still to be seen, while it fades
    pub fn seen(&self) -> bool {
        self.show > 0.01
    }
    pub fn typing(&self) -> bool {
        self.typing
    }
    pub fn toggle(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) {
        self.open = !self.open;
        (self.typing, self.drag) = (false, Drag::No);
        // another day has come since it was read
        let old = if let State::There(w) = &self.state { towns::people().is_some_and(|b| !Arc::ptr_eq(&b, &w.book)) } else { false };
        if self.open && (old || matches!(self.state, State::Closed | State::Failed(_))) {
            let (tx, rx) = mpsc::channel();
            let told = Arc::new(AtomicU32::new(0));
            self.state = State::Reading(rx, told.clone());
            let (d, q, dir) = (gpu.device.clone(), gpu.queue.clone(), PathBuf::from(landmap::dir()));
            std::thread::spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&d, &q, format, dir, told))).unwrap_or(Err("crash.log says why".into()));
                let _ = tx.send(r);
            });
        }
    }
    // read at once, for the check without a window
    pub fn ready(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, dir: &str) -> Result<(), String> {
        let w = read(&gpu.device, &gpu.queue, format, dir.into(), Default::default())?;
        self.day = w.book.today as f32;
        (self.state, self.open, self.show) = (State::There(Box::new(w)), true, 1.0);
        Ok(())
    }
    fn span(&self) -> (f32, f32) {
        let today = if let State::There(w) = &self.state { w.book.today } else { 0 };
        self.watch.as_ref().map_or((0.0, today as f32), |w| (w.from as f32 - 5.0, w.till as f32 + 5.0))
    }
    // to another page
    pub fn go(&mut self, to: To) {
        if to == self.to && self.sheet.is_some() {
            // (it lies open already, under the search: that is over)
            self.typing = false;
            self.text.clear();
            return;
        }
        self.back.push((self.to, self.scroll));
        self.turn(to, 0.0);
    }
    fn turn(&mut self, to: To, scroll: f32) {
        let State::There(w) = &self.state else { return };
        let b = &w.book;
        (self.to, self.scroll, self.typing) = (to, scroll, false);
        self.text.clear();
        let mut day = self.day;
        match to {
            To::World => self.mode = 0,
            To::Work | To::Firm(_) => self.mode = 1,
            To::Ills => self.mode = 2,
            _ => {}
        }
        if matches!(to, To::World | To::Work | To::Ills) && self.watch.take().is_some() {
            (day, self.play) = (b.today as f32, false);
        }
        // a time at which it was there
        let there = match to {
            To::Person(p) => (b.born(p).max(0), b.died(p)),
            To::Place(p) => (b.places[p as usize].from, b.places[p as usize].to),
            To::Firm(f) => (b.shop(f).from, b.shop(f).to),
            To::Home(h) => (b.house(h).from, b.house(h).to),
            _ => (0, ALIVE),
        };
        if to != To::World && self.watch.is_none() && (day < there.0 as f32 || day >= there.1 as f32) {
            (day, self.play) = (if there.1 == ALIVE { b.today as f32 } else { there.1 as f32 - 1.0 }, false);
        }
        if let To::Strain(s) = to {
            if self.watch.as_ref().is_none_or(|w| w.strain != s) {
                let x = &b.strains[s as usize];
                let mut n = vec![0u32; (x.till - x.from).max(0) as usize + 2];
                for k in b.cases_of(s) {
                    let c = b.case(*k);
                    (c.day..c.ends).for_each(|d| if let Some(n) = n.get_mut((d - x.from) as usize) { *n += 1 });
                }
                self.watch = Some(Watch { strain: s, from: x.from, till: x.till, daily: n });
                (day, self.play, self.mode, self.speed) = (x.from as f32, true, 2, 1);
            }
        }
        self.day = day;
        if let Some((at, wide)) = b.spot(to) {
            let mpp = wide * 2.0 / self.map.h.max(300.0);
            // who looks at houses goes on doing so
            let mpp = if matches!(to, To::Person(_) | To::Firm(_) | To::Home(_)) { mpp.min(self.mpp.max(0.5)) } else { mpp };
            self.fly = Some((at, mpp));
        }
    }
    fn home(&mut self) {
        if let Some(m) = self.me {
            self.fly = Some((m, self.mpp.clamp(8.0, 60.0)));
        }
    }
    fn return_back(&mut self) {
        if let Some((to, scroll)) = self.back.pop() {
            self.turn(to, scroll);
        }
    }
    fn step_time(&mut self, by: f32) {
        let (a, b) = self.span();
        let one = if self.watch.is_some() { 1.0 } else { YEAR };
        (self.day, self.play) = ((self.day + by * one).clamp(a, b), false);
    }
    fn start_stop(&mut self) {
        let (a, b) = self.span();
        self.play = !self.play;
        if self.play && self.day >= b - 1.0 {
            self.day = a;
        }
    }
    // a key while it is open; true: it shall close
    pub fn key(&mut self, k: KeyCode, text: Option<&str>) -> bool {
        if self.typing {
            match k {
                KeyCode::Escape => self.typing = false,
                KeyCode::Backspace => { self.text.pop(); }
                // only what is on the screen: results of an earlier search stay in `found`
                KeyCode::Enter | KeyCode::NumpadEnter => if let Some(f) = self.found.1.first().filter(|_| self.found.0 == self.text && self.text.trim().len() > 1) { self.go(f.2) } else { self.typing = false },
                _ => if let Some(t) = text { self.text.extend(t.chars().filter(|c| !c.is_control()).take(30usize.saturating_sub(self.text.chars().count()))) },
            }
            return false;
        }
        match k {
            KeyCode::Escape | KeyCode::KeyM => return true,
            KeyCode::KeyF | KeyCode::Slash => (self.typing, self.text) = (true, String::new()),
            KeyCode::Backspace => self.return_back(),
            KeyCode::Space => self.start_stop(),
            KeyCode::ArrowLeft => self.step_time(-1.0),
            KeyCode::ArrowRight => self.step_time(1.0),
            KeyCode::ArrowUp => self.scroll -= 90.0,
            KeyCode::ArrowDown => self.scroll += 90.0,
            KeyCode::KeyH => self.home(),
            KeyCode::Digit1 => self.go(To::World),
            KeyCode::Digit2 => self.go(To::Work),
            KeyCode::Digit3 => self.go(To::Ills),
            _ => {}
        }
        false
    }
    fn on(&self, p: (f32, f32)) -> (f32, f32) {
        let m = self.map;
        (m.x + m.w * 0.5 + wrap(p.0 - self.mid.0) / self.mpp, m.y + m.h * 0.5 + wrap(p.1 - self.mid.1) / self.mpp)
    }
    fn zoom(&mut self, by: f32, at: (f32, f32)) {
        let m = self.map;
        let d = (at.0 - m.x - m.w * 0.5, at.1 - m.y - m.h * 0.5);
        let new = (self.mpp * by).clamp(0.22, LONG / m.w.max(m.h));
        self.mid = (self.mid.0 + d.0 * (self.mpp - new), self.mid.1 + d.1 * (self.mpp - new));
        (self.mpp, self.fly) = (new, None);
    }

    // ---- One picture. me: where the player is and which way they look; true: it shall close
    pub fn draw(&mut self, ui: &mut UiCtx, pad: &Pad, keys: &std::collections::HashSet<KeyCode>, me: Option<((f32, f32), f32)>) -> bool {
        let dt = ui.input.dt;
        self.time += dt;
        self.show = (self.show + if self.open { dt } else { -dt } * 7.0).clamp(0.0, 1.0);
        if !self.seen() {
            return false;
        }
        self.me = me.map(|m| m.0);
        let s = ui.screen;
        let k = (s.h / 980.0).clamp(0.75, 2.2);
        let side = (440.0 * k).min(s.w * 0.42);
        self.map = Rect::new(0.0, 0.0, s.w - side, s.h);
        let panel = Rect::new(s.w - side, 0.0, side, s.h);
        let show = self.show;
        let dim = |c: [f32; 4], a: f32| [c[0], c[1], c[2], c[3] * a * show];

        if let State::Reading(rx, told) = &self.state {
            match rx.try_recv() {
                Ok(Ok(w)) => {
                    self.day = w.book.today as f32;
                    self.state = State::There(Box::new(w));
                    // (the page that lay open last, as it reads today)
                    self.sheet = None;
                }
                Ok(Err(e)) => self.state = State::Failed(e),
                Err(mpsc::TryRecvError::Disconnected) => self.state = State::Failed("it ended too early".into()),
                Err(mpsc::TryRecvError::Empty) => {
                    let pct = told.load(Relaxed) as f32 / 10.0;
                    ui.rect(s, 0.0, dim(rgba(11, 13, 12, 1.0), 0.94));
                    let t = if pct > 0.0 { format!("Three hundred years of people are lived, for this world the first time: {pct:.0} %") } else { "The map is unfolded".into() };
                    let (w, _) = ui.measure(17.0 * k, false, &t);
                    ui.text((s.w - w) * 0.5, s.h * 0.47, 17.0 * k, false, &t, dim(PAPER, 1.0));
                    return pad.nav.cancel || pad.just_pressed(BTN_BACK);
                }
            }
        }
        if let State::Failed(e) = &self.state {
            ui.rect(s, 0.0, dim(rgba(11, 13, 12, 1.0), 0.94));
            let t = format!("There is no map of the people of this world: {e}");
            let (w, _) = ui.measure(17.0 * k, false, &t);
            ui.text((s.w - w) * 0.5, s.h * 0.47, 17.0 * k, false, &t, dim(PAPER, 1.0));
            return pad.nav.cancel || pad.just_pressed(BTN_BACK);
        }
        let State::There(world) = std::mem::replace(&mut self.state, State::Closed) else { return false };
        if !self.began {
            // around the player, or where the people are if there are none near
            self.began = true;
            let b = &world.book;
            let near = |p: (f32, f32)| b.places.iter().filter(|q| q.pop > 0).map(|q| (wrap(q.at.0 - p.0).hypot(wrap(q.at.1 - p.1)), q.at)).min_by(|a, b| a.0.total_cmp(&b.0));
            self.mid = match self.me.and_then(|m| near(m).map(|n| (m, n))) {
                Some((m, n)) if n.0 < 40_000.0 => m,
                Some((_, n)) => n.1,
                None => b.places.first().map_or((0.0, 0.0), |p| p.at),
            };
            self.mpp = 36_000.0 / s.h;
            self.pointer = (self.map.w * 0.5, s.h * 0.5);
        }

        // ---- The hand
        if pad.active_this_frame {
            self.by_pad = true;
        } else if ui.input.mouse_pressed || ui.input.wheel_y != 0.0 || ui.input.mouse != self.mouse {
            self.by_pad = false;
        }
        self.mouse = ui.input.mouse;
        let mut close = false;
        let hand = if self.by_pad {
            let v = 900.0 * k * dt;
            self.pointer = ((self.pointer.0 + pad.rx * v).clamp(0.0, s.w - 2.0), (self.pointer.1 - pad.ry * v).clamp(0.0, s.h - 2.0));
            if pad.nav.cancel || pad.just_pressed(BTN_BACK) {
                close = true;
            }
            for (b, to) in [(BTN_LB, (self.mode + 2) % 3), (BTN_RB, (self.mode + 1) % 3)] {
                if pad.just_pressed(b) {
                    self.state = State::There(world);
                    self.go([To::World, To::Work, To::Ills][to]);
                    return close;
                }
            }
            if pad.just_pressed(BTN_X) {
                self.start_stop();
            }
            if pad.just_pressed(BTN_L3) {
                self.home();
            }
            if pad.just_pressed(BTN_Y) && !self.back.is_empty() {
                self.state = State::There(world);
                self.return_back();
                return close;
            }
            let over = panel.contains(self.pointer.0, self.pointer.1);
            let up = pad.down(BTN_DPAD_UP) as i32 as f32 - pad.down(BTN_DPAD_DOWN) as i32 as f32;
            self.scroll -= up * 1100.0 * k * dt;
            if over {
                self.scroll += (pad.rt - pad.lt) * 1400.0 * k * dt;
            } else if pad.rt + pad.lt > 0.05 {
                self.zoom((2.2 * (pad.lt - pad.rt) * dt).exp(), self.pointer);
            }
            Hand { at: self.pointer, pressed: pad.just_pressed(BTN_A), down: pad.down(BTN_A), released: pad.just_released(BTN_A), wheel: 0.0 }
        } else {
            Hand { at: ui.input.mouse, pressed: ui.input.mouse_pressed, down: ui.input.mouse_down, released: ui.input.mouse_released, wheel: ui.input.wheel_y }
        };
        let held = |c: KeyCode| (!self.typing && keys.contains(&c)) as i32 as f32;
        let pan = (held(KeyCode::KeyD) - held(KeyCode::KeyA) + pad.lx, held(KeyCode::KeyS) - held(KeyCode::KeyW) - pad.ly);
        let nearer = held(KeyCode::KeyE) + held(KeyCode::Equal) - held(KeyCode::KeyQ) - held(KeyCode::Minus);
        if pan.0.hypot(pan.1) > 0.08 {
            let v = 850.0 * k * dt * self.mpp;
            self.mid = (self.mid.0 + pan.0 * v, self.mid.1 + pan.1 * v);
            self.fly = None;
        }
        if nearer != 0.0 {
            self.zoom((-1.8 * nearer * dt).exp(), (self.map.w * 0.5, self.map.h * 0.5));
        }
        if let Some((to, mpp)) = self.fly {
            let e = 1.0 - (-5.0 * dt).exp();
            let d = (wrap(to.0 - self.mid.0), wrap(to.1 - self.mid.1));
            self.mid = (self.mid.0 + d.0 * e, self.mid.1 + d.1 * e);
            self.mpp *= (mpp / self.mpp).powf(e);
            if d.0.hypot(d.1) < self.mpp * 0.6 && (mpp / self.mpp - 1.0).abs() < 0.01 {
                self.fly = None;
            }
        }
        self.mpp = self.mpp.clamp(0.22, LONG / self.map.w.max(self.map.h));
        self.mid = (self.mid.0.rem_euclid(LONG), self.mid.1.rem_euclid(LONG));

        // ---- Time
        let (first, last) = self.span();
        if self.play {
            let v = if self.watch.is_some() { [4.0, 12.0, 40.0][self.speed] } else { [YEAR, 4.0 * YEAR, 15.0 * YEAR][self.speed] };
            self.day += v * dt;
            if self.day >= last {
                (self.day, self.play) = (last, false);
            }
        }
        self.day = self.day.clamp(first, last);
        let bar = Rect::new(22.0 * k, s.h - 46.0 * k, self.map.w - 44.0 * k, 30.0 * k);
        let over_bar = Rect::new(bar.x - 8.0, bar.y - 10.0 * k, bar.w + 16.0, bar.h + 16.0 * k).contains(hand.at.0, hand.at.1);
        let foot = Rect::new(0.0, s.h - 106.0 * k, self.map.w, 106.0 * k);

        // ---- What is pointed at
        let on_map = self.map.contains(hand.at.0, hand.at.1) && !foot.contains(hand.at.0, hand.at.1);
        let mut goes: Option<To> = None;
        self.hover = if on_map && !matches!(self.drag, Drag::Map(d) if d > 5.0) { self.pick(&world, hand.at) } else { None };
        if hand.pressed {
            // (a press on the panel may be on a result of the search, and those are there only while typing: page() reads it)
            self.typing &= panel.contains(hand.at.0, hand.at.1);
            self.drag = if over_bar { Drag::Time } else if on_map { Drag::Map(0.0) } else { Drag::No };
        }
        match self.drag {
            Drag::Map(d) if hand.down => {
                let by = (hand.at.0 - self.was.0, hand.at.1 - self.was.1);
                if !hand.pressed && by != (0.0, 0.0) {
                    self.mid = (self.mid.0 - by.0 * self.mpp, self.mid.1 - by.1 * self.mpp);
                    (self.drag, self.fly) = (Drag::Map(d + by.0.hypot(by.1)), None);
                }
            }
            Drag::Time if hand.down => {
                let t = ((hand.at.0 - bar.x) / bar.w).clamp(0.0, 1.0);
                (self.day, self.play) = (first + (last - first) * t, false);
            }
            _ => {}
        }
        if hand.released || !hand.down && !hand.pressed {
            if let (Drag::Map(d), true) = (self.drag, hand.released) {
                if d <= 5.0 {
                    goes = self.hover;
                }
            }
            self.drag = Drag::No;
        }
        if hand.wheel != 0.0 {
            if panel.contains(hand.at.0, hand.at.1) {
                self.scroll -= hand.wheel * 70.0 * k;
            } else {
                self.zoom(0.84f32.powf(hand.wheel), hand.at);
            }
        }

        self.put(&world, me);
        self.words(ui, &world, k, &dim, foot);
        self.times(ui, &world, k, &dim, hand, bar);
        if let Some(t) = self.page(ui, &world, k, &dim, hand, panel) {
            goes = Some(t);
        }
        if self.by_pad {
            let (x, y) = self.pointer;
            ui.rect(Rect::new(x - 7.0, y - 7.0, 14.0, 14.0), 7.0, dim(rgba(10, 10, 10, 1.0), 0.8));
            ui.rect(Rect::new(x - 4.5, y - 4.5, 9.0, 9.0), 4.5, dim(BRASS, 1.0));
        }
        self.was = hand.at;
        self.state = State::There(world);
        if std::mem::take(&mut self.returns) {
            self.return_back();
        } else if let Some(t) = goes {
            self.go(t);
        }
        close
    }
    // what lies under a point of the map
    fn pick(&self, w: &World, at: (f32, f32)) -> Option<To> {
        let b = &w.book;
        let m = self.map;
        let p = (self.mid.0 + (at.0 - m.x - m.w * 0.5) * self.mpp, self.mid.1 + (at.1 - m.y - m.h * 0.5) * self.mpp);
        let far = |q: (f32, f32)| wrap(q.0 - p.0).hypot(wrap(q.1 - p.1));
        let day = self.day as i32;
        let mut best = (f32::MAX, None);
        if self.mpp < 5.0 {
            let reach = 11.0f32.max(self.mpp * 6.0);
            for (i, q) in b.places.iter().enumerate().filter(|q| far(q.1.at) < 6000.0 + q.1.wide) {
                let _ = q;
                let i = i as u32;
                for f in b.businesses(i) {
                    let s = b.shop(*f);
                    if s.from <= day && s.to > day && far(s.at) - 3.0 < reach.min(best.0) {
                        best = (far(s.at) - 3.0, Some(To::Firm(*f)));
                    }
                }
                for h in b.houses(i) {
                    let s = b.house(*h);
                    if s.from <= day && s.to > day && far(s.at) < reach.min(best.0) {
                        best = (far(s.at), Some(To::Home(*h)));
                    }
                }
            }
        }
        if best.1.is_none() {
            for (i, q) in b.places.iter().enumerate().filter(|q| q.1.from <= day) {
                let d = far(q.at);
                if d < (20.0 * self.mpp).max(q.wide * 0.8) && d < best.0 {
                    best = (d, Some(To::Place(i as u32)));
                }
            }
        }
        best.1
    }
    // The shapes that change, and the numbers for the card
    fn put(&mut self, w: &World, me: Option<((f32, f32), f32)>) {
        let b = &w.book;
        let day = self.day as i32;
        let year = (book::year(day)).clamp(1, b.counts.len() as i32);
        let (mut low, mut top): (Vec<Shape>, Vec<Shape>) = (vec![], vec![]);
        let half = (self.map.w.max(self.map.h) * 0.5 + 60.0) * self.mpp;
        let seen = |p: (f32, f32), r: f32| wrap(p.0 - self.mid.0).abs() < half + r && wrap(p.1 - self.mid.1).abs() < half + r;
        let era = ((year as f32 - 60.0) / 230.0).clamp(0.0, 1.0);
        // houses show when they are more than a speck
        let near = 1.0 - ((self.mpp - 9.0) / 9.0).clamp(0.0, 1.0);
        let mut ill: Vec<(u32, book::Ill)> = vec![];
        let mut sick: HashMap<u32, (u32, u32)> = HashMap::new(); // of every place: who shows it, who carries it
        if self.mode == 2 {
            let only = self.watch.as_ref().map(|w| w.strain);
            for c in b.ill_on(day).filter(|c| only.is_none_or(|s| c.strain == s)) {
                let e = sick.entry(c.place).or_default();
                *e = (e.0 + (c.shows <= day) as u32, e.1 + 1);
                ill.push((b.sick_at(&c), c));
            }
        }
        let n = b.places.len();
        let working = &w.work[(year as usize - 1) * n..year as usize * n];
        let whole = [0, 1, 2, 3].map(|k| working.iter().map(|v| v[k] as f32).sum::<f32>().max(1.0));
        for (i, p) in b.places.iter().enumerate().filter(|p| p.1.from <= day && seen(p.1.at, 4000.0)) {
            let pop = if p.to <= day { 0 } else { b.pop(year, i as u32).max(1) };
            if pop > 0 {
                let per = 0.021 - 0.008 * era;
                let r = (pop.min(900) as f32 * per / (p.food / 24.0).clamp(0.12, 0.8) / 3.1416).sqrt().min(3.4) * 1150.0;
                low.push(Shape { a: p.at.into(), b: p.at.into(), size: [r, 0.0], days: ALWAYS, col: u32::MAX, kind: FIELDS | PLAIN });
            }
            let far = 1.0 - near * 0.999;
            if far > 0.02 {
                let r = 2.0 + 0.13 * (pop as f32).sqrt();
                if pop == 0 {
                    top.push(Shape::ring(p.at, 3.5, pack([150, 140, 128], 0.7 * far)));
                    continue;
                }
                let col = match self.mode {
                    1 => {
                        // what they do here more than elsewhere
                        let mix = |c: usize| (0..4).map(|k| { let t = (working[i][k] as f32 / whole[k]).powi(4) * 1e12; (SORTS[k].1[c] as f32 * t, t) }).fold((0.0, 1e-5), |a, b| (a.0 + b.0, a.1 + b.1));
                        [0, 1, 2].map(|c| { let m = mix(c); (m.0 / m.1) as u8 })
                    }
                    2 => [172, 168, 160],
                    _ => [246, 234, 204],
                };
                top.push(Shape::dot(p.at, r + 1.4, pack([24, 20, 16], 0.75 * far)));
                top.push(Shape::dot(p.at, r, pack(col, far)));
            }
        }
        if let (Some(x), 2) = (&self.watch, self.mode) {
            // which way it came
            for (to, d, from) in b.strains[x.strain as usize].seen.iter().filter(|x| x.1 <= day && x.2 != u32::MAX && x.2 != x.0) {
                let age = (self.day - *d as f32) / 25.0;
                let (p, q) = (b.places[*from as usize].at, b.places[*to as usize].at);
                top.push(Shape::line(p, q, 0.0, 0.8 + 0.8 * (1.0 - age).max(0.0), pack([232, 96, 60], 0.30 + 0.60 * (1.0 - age).max(0.0))));
                if age < 0.35 {
                    let t = age / 0.35;
                    top.push(Shape::dot((p.0 + wrap(q.0 - p.0) * t, p.1 + wrap(q.1 - p.1) * t), 3.4, pack([255, 214, 150], 1.0)));
                }
            }
        }
        for (i, e) in &sick {
            let p = &b.places[*i as usize];
            if seen(p.at, 4000.0) {
                let pop = b.pop(year, *i).max(1) as f32;
                let share = (e.1 as f32 / pop * 4.0).min(1.0);
                let r = 2.0 + 0.13 * pop.sqrt();
                let far = 1.0 - near * 0.85;
                top.push(Shape::glow(p.at, r + 10.0 + 26.0 * share.sqrt(), pack([240, 60, 34], (0.35 + 0.4 * share) * far)));
                if near < 0.9 {
                    top.push(Shape::dot(p.at, r, pack([236, 78, 50], (0.35 + 0.65 * share) * (1.0 - near))));
                }
            }
        }
        if near > 0.02 {
            for (h, c) in &ill {
                let at = b.house(*h).at;
                if !seen(at, 100.0) || top.len() > MOVING - 4096 {
                    continue;
                }
                let shows = c.shows <= day;
                top.push(Shape::glow(at, (16.0 / self.mpp).clamp(6.0, 60.0), pack(if shows { [244, 56, 30] } else { [240, 170, 60] }, 0.75 * near)));
                top.push(Shape::dot(at, (2.2 / self.mpp).clamp(1.6, 5.0), pack(if shows { [255, 92, 60] } else { [255, 205, 110] }, near)));
                // from whom
                if self.mpp < 4.0 && c.by != u32::MAX && day - c.day < 12 {
                    if let Some(q) = b.sick_before(c).map(|q| b.house(b.sick_at(&q)).at).filter(|q| *q != at && wrap(q.0 - at.0).hypot(wrap(q.1 - at.1)) < 9000.0) {
                        top.push(Shape::line(q, at, 0.0, 0.7, pack([255, 150, 90], 0.75 * (1.0 - (day - c.day) as f32 / 12.0))));
                    }
                }
            }
        }
        // whose page is open
        let pulse = 1.0 + 0.12 * (self.time * 3.0).sin();
        let ring = |at: (f32, f32), m: f32| Shape::ring(at, (m / self.mpp).max(9.0) * pulse, pack([255, 226, 150], 1.0));
        let house = |h: u32| b.house(h).at;
        match self.to {
            To::Place(p) => top.push(Shape::ring(b.places[p as usize].at, (b.places[p as usize].wide / self.mpp).max(11.0), pack([255, 226, 150], 0.8))),
            To::Person(p) => {
                let at = house(b.home(p));
                for q in b.kin(p) {
                    let h = house(b.home(q));
                    if h != at {
                        top.push(Shape::line(at, h, 0.0, 0.7, pack([250, 222, 160], 0.55)));
                        top.push(Shape::dot(h, 3.0, pack([250, 222, 160], 0.9)));
                    }
                }
                if let Some(f) = b.works_at(p, day) {
                    let f = b.shop(f).at;
                    top.push(Shape::line(at, f, 0.0, 1.0, pack([120, 190, 230], 0.8)));
                    top.push(Shape::ring(f, (14.0 / self.mpp).max(6.0), pack([120, 190, 230], 1.0)));
                }
                top.push(ring(at, 15.0));
            }
            To::Firm(f) => {
                let at = b.shop(f).at;
                for q in b.staff(f, day) {
                    let h = house(b.home(q));
                    top.push(Shape::line(h, at, 0.0, 0.6, pack([120, 190, 230], 0.45)));
                    top.push(Shape::dot(h, 2.4, pack([120, 190, 230], 0.9)));
                }
                top.push(ring(at, 22.0));
            }
            To::Home(h) => top.push(ring(house(h), 15.0)),
            _ => {}
        }
        match self.hover {
            Some(To::Home(h)) => top.push(Shape::ring(house(h), (11.0 / self.mpp).max(6.0), pack([255, 255, 255], 0.8))),
            Some(To::Firm(f)) => top.push(Shape::ring(b.shop(f).at, (17.0 / self.mpp).max(7.0), pack([255, 255, 255], 0.8))),
            Some(To::Place(p)) => top.push(Shape::ring(b.places[p as usize].at, 4.0 + 2.0 + 0.13 * (b.pop(year, p) as f32).sqrt(), pack([255, 255, 255], 0.8 * (1.0 - near)))),
            _ => {}
        }
        // the player
        if let Some((at, way)) = me {
            let tip = |px: f32| (at.0 + way.cos() * px * self.mpp, at.1 + way.sin() * px * self.mpp);
            top.push(Shape::glow(at, 30.0 * pulse, pack([255, 255, 255], 0.5)));
            for (far, wide, r, c) in [(20.0, 8.5, 8.6, [16, 22, 26]), (16.5, 6.4, 6.6, [86, 196, 255])] {
                top.push(Shape { kind: TIP | PLAIN, ..Shape::line(at, tip(far), 0.0, wide, pack(c, 1.0)) });
                top.push(Shape::dot(at, r, pack(c, 1.0)));
            }
        }
        low.truncate(2048);
        top.truncate(MOVING - 2048);
        self.draws = (low.len() as u32, top.len() as u32);
        w.queue.write_buffer(&w.moving, 0, bytemuck::cast_slice(&low));
        w.queue.write_buffer(&w.moving, 2048 * 40, bytemuck::cast_slice(&top));
        let (homes, firms) = match self.mode {
            1 => ([0.62, 0.62, 0.62, near * 0.75], [1.0, 1.0, 1.0, near]),
            2 => ([0.66, 0.66, 0.68, near], [0.50, 0.50, 0.52, near]),
            _ => ([1.0, 1.0, 1.0, near], [0.80, 0.80, 0.80, near]),
        };
        let modern = 0.92 + 0.10 * era;
        let u = U {
            mid: self.mid.into(), mpp: self.mpp, day: self.day.min(b.today as f32 - 0.5), rect: [self.map.x, self.map.y, self.map.w, self.map.h], win: [0.0, 0.0], time: self.time, show: self.show,
            tone: [[modern, modern, modern, 1.0], [modern, modern, modern, near], homes, firms, [1.0; 4], [1.0, 1.0, 1.0, 0.95]],
            flat: 0.73, grey: if self.mode == 2 { 0.55 } else if self.mode == 1 { 0.25 } else { 0.0 }, pad: [0.0; 2],
        };
        w.queue.write_buffer(&w.ub, 0, bytemuck::bytes_of(&u));
    }
    // the names on the map, what the colours mean, what is pointed at
    fn words(&self, ui: &mut UiCtx, w: &World, k: f32, dim: &dyn Fn([f32; 4], f32) -> [f32; 4], foot: Rect) {
        let b = &w.book;
        let day = self.day as i32;
        let year = book::year(day).clamp(1, b.counts.len() as i32);
        ui.push_clip(self.map);
        let mut l: Vec<(u32, u32)> = b.places.iter().enumerate().filter(|p| p.1.from <= day && p.1.to > day).map(|p| (b.pop(year, p.0 as u32), p.0 as u32)).collect();
        l.sort_by_key(|p| (std::cmp::Reverse(p.0), p.1));
        let mut taken: Vec<Rect> = vec![];
        for (pop, p) in l {
            let (x, y) = self.on(b.places[p as usize].at);
            if !self.map.contains(x, y) || taken.len() > 70 {
                continue;
            }
            let px = ((12.0 + (pop as f32).sqrt() * 0.16).min(20.0) * k).round();
            let name = &b.places[p as usize].name;
            let (wide, high) = ui.measure(px, pop > 400, name);
            let r = Rect::new(x - wide * 0.5, y - high - 8.0 * k - 0.13 * (pop as f32).sqrt(), wide, high);
            let room = Rect::new(r.x - 5.0, r.y - 2.0, r.w + 10.0, r.h + 4.0);
            if taken.iter().any(|t| t.x < room.x + room.w && room.x < t.x + t.w && t.y < room.y + room.h && room.y < t.y + t.h) {
                continue;
            }
            taken.push(room);
            ui.text_shadow(r.x, r.y, px, pop > 400, name, dim(PAPER, 0.95));
        }
        if self.mode > 0 {
            let rows = if self.mode == 1 { 4.0 } else { 2.0 };
            ui.rect(Rect::new(14.0 * k, 14.0 * k, 236.0 * k, (rows * 23.0 + 14.0) * k), 4.0, dim(rgba(13, 15, 14, 1.0), 0.72));
        }
        if self.mode == 1 {
            for (i, (name, c)) in SORTS.iter().enumerate() {
                let y = 24.0 * k + i as f32 * 23.0 * k;
                ui.rect(Rect::new(24.0 * k, y + 3.0 * k, 11.0 * k, 11.0 * k), 2.0, dim(rgba(c[0], c[1], c[2], 1.0), 1.0));
                ui.text_shadow(43.0 * k, y, 14.0 * k, false, name, dim(PAPER, 0.95));
            }
        } else if self.mode == 2 {
            for (i, (name, c)) in [("Ill", [244, 56, 30]), ("Has it, and does not know yet", [240, 170, 60])].iter().enumerate() {
                let y = 24.0 * k + i as f32 * 23.0 * k;
                ui.rect(Rect::new(24.0 * k, y + 3.0 * k, 11.0 * k, 11.0 * k), 5.5 * k, dim(rgba(c[0], c[1], c[2], 1.0), 1.0));
                ui.text_shadow(43.0 * k, y, 14.0 * k, false, name, dim(PAPER, 0.95));
            }
        }
        // how long something is
        let mut metres = 1.0f32;
        while metres / self.mpp < 70.0 * k {
            metres *= if metres.log10().fract().abs() < 0.2 { 2.0 } else if (metres / 2.0).log10().fract().abs() < 0.2 { 2.5 } else { 2.0 };
        }
        let (x, y) = (self.map.w - 26.0 * k - metres / self.mpp, foot.y - 26.0 * k);
        ui.rect(Rect::new(x, y, metres / self.mpp, 2.0), 0.0, dim(PAPER, 0.8));
        let t = if metres >= 1000.0 { format!("{:.0} km", metres / 1000.0) } else { format!("{metres:.0} m") };
        ui.text_shadow(x, y - 20.0 * k, 12.5 * k, false, &t, dim(PAPER, 0.9));
        if let Some(to) = self.hover {
            let (a, c) = match to {
                To::Place(p) => (b.places[p as usize].name.clone(), if b.places[p as usize].to <= day { "nobody lives here any more".into() } else { book::count(b.pop(year, p) as usize, "person", "people") }),
                To::Firm(f) => (b.firm(f), book::count(b.staff(f, day).len(), "person works here", "people work here")),
                To::Home(h) => b.about_home(h),
                _ => (String::new(), String::new()),
            };
            let (pa, pc) = (15.0 * k, 12.5 * k);
            let wide = ui.measure(pa, true, &a).0.max(ui.measure(pc, false, &c).0) + 22.0 * k;
            let at = if self.by_pad { self.pointer } else { ui.input.mouse };
            let r = Rect::new((at.0 + 16.0 * k).min(self.map.w - wide - 6.0), (at.1 + 14.0 * k).min(foot.y - 50.0 * k), wide, 46.0 * k);
            ui.rect_grad(r, 4.0, dim(rgba(13, 15, 14, 1.0), 0.93), dim(rgba(13, 15, 14, 1.0), 0.93), 1.0, dim(PAPER, 0.16), 0.0);
            ui.text(r.x + 11.0 * k, r.y + 6.0 * k, pa, true, &a, dim(PAPER, 1.0));
            ui.text(r.x + 11.0 * k, r.y + 26.0 * k, pc, false, &c, dim(GREY, 1.0));
        }
        ui.pop_clip();
    }
    fn click(&self, ui: &mut UiCtx, hand: Hand, r: Rect, px: f32, text: &str, on: bool, dim: &dyn Fn([f32; 4], f32) -> [f32; 4]) -> bool {
        let over = r.contains(hand.at.0, hand.at.1);
        ui.rect_grad(r, 3.0, dim(PAPER, if on { 0.15 } else if over { 0.10 } else { 0.05 }), dim(PAPER, if on { 0.15 } else if over { 0.10 } else { 0.05 }), 1.0, dim(if on { BRASS } else { PAPER }, if on { 0.7 } else { 0.12 }), 0.0);
        let (w, _) = ui.measure(px, on, text);
        ui.text(r.x + (r.w - w) * 0.5, r.y + (r.h - px * 1.2) * 0.5, px, on, text, dim(if on || over { PAPER } else { GREY }, 1.0));
        over && hand.pressed
    }
    // the years along the bottom, or the days of one sickness
    fn times(&mut self, ui: &mut UiCtx, w: &World, k: f32, dim: &dyn Fn([f32; 4], f32) -> [f32; 4], hand: Hand, bar: Rect) {
        let b = &w.book;
        let (first, last) = self.span();
        let day = self.day as i32;
        let year = book::year(day).clamp(1, b.counts.len() as i32);
        let foot = Rect::new(0.0, (bar.y - 74.0 * k).round(), self.map.w, bar.h + 90.0 * k);
        let fade = (30.0 * k).round();
        let dark = rgba(10, 12, 11, 1.0);
        ui.rect_grad(Rect { h: fade, ..foot }, 0.0, dim(dark, 0.0), dim(dark, 0.80), 0.0, [0.0; 4], 0.0);
        ui.rect_grad(Rect::new(foot.x, foot.y + fade, foot.w, foot.h - fade), 0.0, dim(dark, 0.80), dim(dark, 0.95), 0.0, [0.0; 4], 0.0);
        let n = ((bar.w / (4.0 * k)) as usize).clamp(40, 400);
        let step = bar.w / n as f32;
        let at = (self.day - first) / (last - first);
        let (red, top) = match &self.watch {
            Some(w) => (true, w.daily.iter().copied().max().unwrap_or(1).max(1) as f32),
            None if self.mode == 2 => (true, w.ills.iter().copied().max().unwrap_or(1).max(1) as f32),
            None => (false, w.most),
        };
        for i in 0..n {
            let t = (i as f32 + 0.5) / n as f32;
            let v = match &self.watch {
                Some(w) => w.daily.get((first + (last - first) * t - w.from as f32).max(0.0) as usize).copied().unwrap_or(0) as f32,
                None => {
                    let y = (t * b.counts.len() as f32) as usize;
                    if self.mode == 2 { w.ills[y.min(w.ills.len() - 1)] as f32 } else { b.counts[y.min(b.counts.len() - 1)][0] as f32 }
                }
            };
            let h = (v / top).powf(0.7) * bar.h + 1.0;
            let c = if red { RED } else { BRASS };
            ui.rect(Rect::new(bar.x + i as f32 * step, bar.y + bar.h - h, (step - 1.0).max(1.0), h), 0.0, dim(c, if t <= at { 0.95 } else { 0.30 }));
        }
        let x = bar.x + bar.w * at;
        ui.rect(Rect::new(x - 1.0, bar.y - 5.0 * k, 2.0, bar.h + 9.0 * k), 0.0, dim(PAPER, 1.0));
        // to the left when, to the right what there is to do
        let y = bar.y - 42.0 * k;
        let title = if self.watch.is_some() { book::date(day.max(0)) } else { format!("{}", year + worldsim::people::FIRST - 1) };
        let wide = ui.text(bar.x, y, 24.0 * k, true, &title, dim(PAPER, 1.0));
        let says = if let Some(x) = &self.watch {
            let now = x.daily.get((day - x.from).max(0) as usize).copied().unwrap_or(0);
            let (all, dead) = b.so_far(x.strain, day);
            format!("{}: {} have it, {} had it, {} died", book::upper(b.ill_name(x.strain)), thousands(now as usize), thousands(all.saturating_sub(now) as usize), thousands(dead))
        } else {
            let c = b.counts[year as usize - 1];
            let t = format!("{} in {}", book::count(c[0] as usize, "person", "people"), book::count(c[1] as usize, "place", "places"));
            match b.news.iter().rev().find(|n| n.year <= year && n.year > year - 4 && n.weight > 0.75) {
                Some(n) if self.play || self.day < b.today as f32 - 1.0 => format!("{t}.  {}", n.text),
                _ => t,
            }
        };
        let px = 14.0 * k;
        let (x0, right) = (bar.x + wide + 16.0 * k, bar.x + bar.w - 230.0 * k);
        let mut t = says;
        if ui.measure(px, false, &t).0 > right - x0 {
            while !t.is_empty() && ui.measure(px, false, &t).0 > right - x0 - 12.0 {
                t.pop();
            }
            t.push('…');
        }
        ui.text(x0, y + 9.0 * k, px, false, &t, dim(PAPER, 0.75));
        let r = |i: f32, w: f32| Rect::new(bar.x + bar.w - i * k, y + 2.0 * k, w * k, 27.0 * k);
        let names = if self.watch.is_some() { ["4 days a second", "12 days a second", "40 days a second"] } else { ["1 year a second", "4 years a second", "15 years a second"] };
        if self.click(ui, hand, r(220.0, 74.0), 13.0 * k, if self.play { "Pause" } else { "Play" }, self.play, dim) {
            self.start_stop();
        }
        if self.click(ui, hand, r(140.0, 140.0), 13.0 * k, names[self.speed], false, dim) {
            self.speed = (self.speed + 1) % 3;
        }
    }
    // the page at the right
    fn page(&mut self, ui: &mut UiCtx, w: &World, k: f32, dim: &dyn Fn([f32; 4], f32) -> [f32; 4], hand: Hand, r: Rect) -> Option<To> {
        let b = &w.book;
        ui.rect_grad(r, 0.0, dim(rgba(13, 15, 14, 1.0), 0.975), dim(rgba(16, 19, 17, 1.0), 0.975), 0.0, [0.0; 4], 0.0);
        ui.rect(Rect::new(r.x, r.y, 1.0, r.h), 0.0, dim(PAPER, 0.14));
        let x = r.x + 22.0 * k;
        let wide = r.w - 44.0 * k;
        let mut goes = None;
        let third = (wide - 12.0 * k) / 3.0;
        for (i, (t, to)) in [("People", To::World), ("Work", To::Work), ("Sickness", To::Ills)].into_iter().enumerate() {
            if self.click(ui, hand, Rect::new(x + i as f32 * (third + 6.0 * k), 18.0 * k, third, 30.0 * k), 14.0 * k, t, self.mode == i, dim) {
                goes = Some(to);
            }
        }
        // to look for somebody
        let f = Rect::new(x, 58.0 * k, wide, 32.0 * k);
        let over = f.contains(hand.at.0, hand.at.1);
        ui.rect_grad(f, 3.0, dim(rgba(6, 8, 7, 1.0), 0.8), dim(rgba(6, 8, 7, 1.0), 0.8), 1.0, dim(if self.typing { BRASS } else { PAPER }, if self.typing { 0.8 } else if over { 0.3 } else { 0.14 }), 0.0);
        let shown = if self.text.is_empty() && !self.typing { "Look for a person, a place, a business  (F)".to_string() } else { self.text.clone() };
        let tw = ui.text(f.x + 11.0 * k, f.y + 7.0 * k, 14.0 * k, false, &shown, dim(if self.text.is_empty() { GREY } else { PAPER }, 1.0));
        if self.typing && (self.time * 1.6).fract() < 0.55 {
            ui.rect(Rect::new(f.x + 12.0 * k + if self.text.is_empty() { 0.0 } else { tw }, f.y + 7.0 * k, 1.5, 18.0 * k), 0.0, dim(BRASS, 1.0));
        }
        if over && hand.pressed {
            (self.typing, self.text) = (true, String::new());
        }
        let top = 104.0 * k;
        // a place, a house or a business that stands today can be walked to
        let there = match self.to {
            To::Place(p) => Some(&b.places[p as usize]).filter(|p| p.to > b.today).map(|p| (p.at, p.wide)),
            To::Home(h) => Some(b.house(h)).filter(|s| s.to > b.today).map(|s| (s.at, 30.0)),
            To::Firm(f) => Some(b.shop(f)).filter(|s| s.to > b.today).map(|s| (s.at, 30.0)),
            _ => None,
        };
        let there = there.filter(|_| self.me.is_some() && !self.typing);
        let foot = if there.is_some() { 76.0 * k } else { 34.0 * k };
        let body = Rect::new(r.x, top, r.w, r.h - top - foot);
        if let Some(t) = there {
            if self.click(ui, hand, Rect::new(x, r.h - 66.0 * k, wide, 32.0 * k), 14.5 * k, "Go there", true, dim) {
                self.visit = Some(t);
            }
        }
        let hint = if self.by_pad { "LB RB pages   A open   Y back   triggers zoom   X play   B close" } else { "Wheel zoom   Drag move   Space play   H to me   Backspace back   M close" };
        ui.text(x, r.h - 25.0 * k, 11.5 * k, false, hint, dim(GREY, 0.8));
        if self.typing && self.text.trim().len() > 1 {
            if self.found.0 != self.text {
                self.found = (self.text.clone(), b.search(&self.text, 60));
            }
            ui.push_clip(body);
            let mut y = top;
            for (name, what, to) in &self.found.1 {
                let row = Rect::new(r.x + 10.0 * k, y, r.w - 20.0 * k, 40.0 * k);
                let over = row.contains(hand.at.0, hand.at.1);
                if over {
                    ui.rect(row, 3.0, dim(PAPER, 0.08));
                }
                ui.text(x, y + 3.0 * k, 14.5 * k, true, name, dim(if over { BRASS } else { PAPER }, 1.0));
                ui.text(x, y + 21.0 * k, 12.0 * k, false, what, dim(GREY, 1.0));
                if over && hand.pressed {
                    goes = Some(*to);
                }
                y += 42.0 * k;
                if y > body.y + body.h {
                    break;
                }
            }
            if self.found.1.is_empty() {
                ui.text(x, y, 14.0 * k, false, "Nobody of that name.", dim(GREY, 1.0));
            }
            ui.pop_clip();
            return goes;
        }
        if self.sheet.as_ref().is_none_or(|s| s.to != self.to || s.wide != wide) {
            self.sheet = Some(set(ui, b, self.to, wide, k, !self.back.is_empty()));
        }
        let Some(sheet) = &self.sheet else { return goes };
        self.scroll = self.scroll.clamp(0.0, (sheet.high - body.h + 20.0 * k).max(0.0));
        let mut jump = None;
        let mut back = false;
        ui.push_clip(body);
        for p in &sheet.pieces {
            let y = top + p.y - self.scroll;
            if y < top - 40.0 * k || y > body.y + body.h {
                continue;
            }
            let at = Rect::new(x + p.x, y, p.w, p.px * 1.3);
            let points = (p.to.is_some() || p.day != NEVER || p.ink == Ink::Kind && p.text.starts_with('‹')) && body.contains(hand.at.0, hand.at.1) && at.contains(hand.at.0, hand.at.1);
            let c = match p.ink {
                Ink::Title | Ink::Text => PAPER,
                Ink::Head | Ink::Link => BRASS,
                Ink::Kind | Ink::When => GREY,
            };
            ui.text(at.x, at.y, p.px, matches!(p.ink, Ink::Title | Ink::Head), &p.text, dim(if points { [1.0, 0.95, 0.82, 1.0] } else { c }, if p.ink == Ink::Text { 0.90 } else { 1.0 }));
            if points {
                ui.rect(Rect::new(at.x, at.y + p.px * 1.16, p.w, 1.0), 0.0, dim(BRASS, 0.9));
                if hand.pressed {
                    match p.to {
                        Some(t) => goes = Some(t),
                        None if p.day != NEVER => jump = Some(p.day),
                        None => back = true,
                    }
                }
            }
        }
        ui.pop_clip();
        if sheet.high > body.h {
            let h = (body.h * body.h / sheet.high).max(30.0 * k);
            let y = body.y + (body.h - h) * self.scroll / (sheet.high - body.h + 20.0 * k);
            let track = Rect::new(r.x + r.w - 12.0 * k, body.y, 12.0 * k, body.h);
            if hand.pressed && track.contains(hand.at.0, hand.at.1) {
                self.drag = Drag::Page;
            }
            if self.drag == Drag::Page && hand.down {
                self.scroll = ((hand.at.1 - body.y - h * 0.5) / (body.h - h)).clamp(0.0, 1.0) * (sheet.high - body.h + 20.0 * k);
            }
            ui.rect(Rect::new(r.x + r.w - 6.0 * k, y, 3.0 * k, h), 1.5 * k, dim(PAPER, if self.drag == Drag::Page { 0.5 } else { 0.22 }));
        }
        if let Some(d) = jump {
            // back into the whole time, unless the day belongs to the sickness that is watched
            let (a, z) = self.span();
            if (d as f32) < a || d as f32 > z {
                self.watch = None;
            }
            // over all the years: to the end of the year in which it was, so that it has happened and the year shown is the one clicked
            let d = if self.watch.is_some() { d } else { d.div_euclid(365) * 365 + 364 };
            (self.day, self.play) = ((d as f32).clamp(0.0, b.today as f32), false);
        }
        self.returns |= back;
        goes
    }
}
// A page is set: every word gets its place
fn set(ui: &mut UiCtx, b: &Book, to: To, wide: f32, k: f32, back: bool) -> Sheet {
    let p = b.page(to);
    let mut o: Vec<Piece> = vec![];
    let mut y = 0.0;
    if back {
        let t = "‹ Back".to_string();
        let (w, _) = ui.measure(13.0 * k, false, &t);
        o.push(Piece { x: 0.0, y, w, px: 13.0 * k, ink: Ink::Kind, text: t, to: None, day: NEVER });
    }
    if !p.kind.is_empty() {
        let (w, _) = ui.measure(13.0 * k, false, p.kind);
        o.push(Piece { x: wide - w, y, w, px: 13.0 * k, ink: Ink::Kind, text: p.kind.into(), to: None, day: NEVER });
    }
    y += 24.0 * k;
    y = flow(ui, &mut o, &[Bit::Say(p.title)], 0.0, y, wide, 25.0 * k, 31.0 * k, Ink::Title) + 8.0 * k;
    y = flow(ui, &mut o, &p.lead, 0.0, y, wide, 14.5 * k, 21.0 * k, Ink::Text) + 18.0 * k;
    for (head, lines) in &p.parts {
        o.push(Piece { x: 0.0, y, w: wide, px: 14.0 * k, ink: Ink::Head, text: head.clone(), to: None, day: NEVER });
        y += 25.0 * k;
        let left = lines.iter().map(|l| if l.when.is_empty() { 0.0 } else { ui.measure(13.0 * k, false, &l.when).0 + 12.0 * k }).fold(0.0, f32::max);
        for l in lines {
            if !l.when.is_empty() {
                let (w, _) = ui.measure(13.0 * k, false, &l.when);
                o.push(Piece { x: 0.0, y: y + 1.0 * k, w, px: 13.0 * k, ink: Ink::When, text: l.when.clone(), to: None, day: if l.day >= 0 { l.day } else { NEVER } });
            }
            y = flow(ui, &mut o, &l.bits, left, y, wide, 14.0 * k, 20.0 * k, Ink::Text) + 4.0 * k;
        }
        y += 16.0 * k;
    }
    Sheet { to, wide, pieces: o, high: y }
}
// words one after the other, a new line where the width ends; gives where the next line begins
#[allow(clippy::too_many_arguments)]
fn flow(ui: &mut UiCtx, o: &mut Vec<Piece>, bits: &[Bit], left: f32, mut y: f32, wide: f32, px: f32, high: f32, ink: Ink) -> f32 {
    let bold = ink == Ink::Title;
    let mut x = left;
    for b in bits {
        let (text, to) = match b {
            Bit::Say(t) => (t, None),
            Bit::Link(t, to) => (t, Some(*to)),
        };
        let ink = if to.is_some() { Ink::Link } else { ink };
        let mut now = Piece { x, y, w: 0.0, px, ink, text: String::new(), to, day: NEVER };
        for word in text.split_inclusive(' ') {
            let (w, _) = ui.measure(px, bold, word);
            let (bare, _) = ui.measure(px, bold, word.trim_end());
            if x + bare > wide && x > left && !word.starts_with([',', '.', ':', ';']) {
                if !now.text.is_empty() {
                    o.push(std::mem::replace(&mut now, Piece { x, y, w: 0.0, px, ink, text: String::new(), to, day: NEVER }));
                }
                (x, y) = (left, y + high);
                (now.x, now.y) = (x, y);
            }
            now.text.push_str(word);
            now.w += w;
            x += w;
        }
        if !now.text.is_empty() {
            o.push(now);
        }
    }
    y + high
}
impl Under for Atlas {
    fn draw(&self, gpu: &Gpu, p: &mut wgpu::RenderPass, w: f32, h: f32) {
        let State::There(a) = &self.state else { return };
        if !self.seen() || self.map.w > w + 0.5 || self.map.h > h + 0.5 {
            return;
        }
        gpu.queue.write_buffer(&a.ub, std::mem::offset_of!(U, win) as u64, bytemuck::cast_slice(&[w, h]));
        p.set_scissor_rect(self.map.x as u32, self.map.y as u32, (self.map.w as u32).max(1), (self.map.h as u32).max(1));
        p.set_pipeline(&a.pipes[0]);
        p.set_bind_group(0, &a.groups[0], &[]);
        p.draw(0..4, 0..1);
        p.set_pipeline(&a.pipes[1]);
        p.set_bind_group(0, &a.groups[1], &[]);
        p.set_vertex_buffer(0, a.moving.slice(..));
        p.draw(0..4, 0..self.draws.0);
        p.set_vertex_buffer(0, a.still.slice(..));
        p.draw(0..4, 0..a.rivers.partition_point(|w| *w > self.mpp * 0.022) as u32);
        p.draw(0..4, a.parts[0]..if self.mpp < 18.0 { a.parts[3] } else { a.parts[1] });
        p.set_vertex_buffer(0, a.moving.slice(..));
        p.draw(0..4, 2048..2048 + self.draws.1);
        p.set_scissor_rect(0, 0, w as u32, h as u32);
    }
}

// The page on a device that is the processor itself, never the card: every view once, as pictures of the land and of the words.
//   OUT=<folder> WORLD=<folder of a world> cargo test --release atlas_by_hand -- --nocapture
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atlas_by_hand() {
        let Ok(out) = std::env::var("OUT") else { return };
        let dir = std::env::var("WORLD").unwrap_or_else(|_| "assets/world/42".into());
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { force_fallback_adapter: true, ..Default::default() })).expect("the one of Windows");
        assert_eq!(adapter.get_info().device_type, wgpu::DeviceType::Cpu, "this would be a real card");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_features: wgpu::Features::TEXTURE_COMPRESSION_BC, ..Default::default() })).unwrap();
        let gpu = Gpu { instance, adapter, device, queue, name: "the processor".into() };
        let (w, h) = std::env::var("SIZE").ok().and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1920u32, 1080u32));
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let tex = |usage| gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
        let behind = tex(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
        let t = tex(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let v = t.create_view(&Default::default());
        let mut ug = ui_gpu::UiRenderer::new(&gpu, format, &behind.create_view(&Default::default()), (w, h));
        let mut st = ui_kit::UiState::new();
        let pads = gamepad::Gamepads::new();
        landmap::choose(dir.clone());
        landmap::load(&gpu);
        let mut a = Atlas::new();
        let t0 = Instant::now();
        a.ready(&gpu, format, &dir).unwrap();
        println!("read after {:.2} s", t0.elapsed().as_secs_f32());
        let bpr = (w * 4).next_multiple_of(256);
        let rb = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let keys = Default::default();
        // where somebody would stand: near the first place
        let (first, big, person, firm, ill, home) = {
            let State::There(x) = &a.state else { panic!() };
            let b = &x.book;
            let big = (0..b.places.len()).max_by_key(|p| b.places[*p].pop).unwrap() as u32;
            let firm = *b.businesses(big).iter().max_by_key(|f| b.staff(**f, b.today - 1).len()).unwrap();
            let person = b.staff(firm, b.today - 1).into_iter().find(|p| b.kin(*p).len() > 3).unwrap();
            let ill = (0..b.strains.len() as u32).max_by_key(|s| b.strains[*s as usize].cases).unwrap();
            (b.places[big as usize].at, big, person, firm, ill, b.home(person))
        };
        let me = Some(((first.0 + 700.0, first.1 + 400.0), 0.7));
        let only = std::env::var("ONLY").unwrap_or_default();
        let mut shot = |a: &mut Atlas, name: &str, mouse: (f32, f32)| {
            // it flies there first; the last picture is the one that counts
            let ms = Instant::now();
            let mut n = 0;
            for k in 0..90 {
                let ui_in = ui_kit::UiInput { dt: 1.0 / 30.0, now: k as f32 / 30.0, mouse, ..Default::default() };
                let mut ctx = UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
                assert!(!a.draw(&mut ctx, &Pad::default(), &keys, me));
                let (quads, blur) = ctx.finish();
                n = quads.len();
                if k < 89 || !only.is_empty() && !only.split(',').any(|o| name.starts_with(o)) {
                    continue;
                }
                let each = ms.elapsed().as_secs_f32() * 1000.0 / 90.0;
                let mut e = gpu.device.create_command_encoder(&Default::default());
                {
                    let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() });
                    Under::draw(a, &gpu, &mut p, w as f32, h as f32);
                }
                ug.render(&gpu, &mut e, &v, w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, blur);
                e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
                gpu.queue.submit(Some(e.finish()));
                rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                gpu.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                let m = rb.slice(..).get_mapped_range().unwrap();
                let px: Vec<u8> = (0..h as usize).flat_map(|y| m[y * bpr as usize..y * bpr as usize + w as usize * 4].to_vec()).collect();
                drop(m);
                rb.unmap();
                studio::write_png(&format!("{out}/{name}.png"), &px, w, h);
                println!("{name}: {n} pieces of menu, {:?} moving shapes, {each:.2} ms to put it together, {:.2} m in a pixel, day {:.0}", a.draws, a.mpp, a.day);
            }
        };
        let no = (-9.0, -9.0);
        shot(&mut a, "1_world", no);
        a.mpp = LONG / w as f32;
        shot(&mut a, "2_whole", no);
        a.go(To::Work);
        a.mpp = 60.0;
        shot(&mut a, "3_work", no);
        a.go(To::Place(big));
        shot(&mut a, "4_place", (w as f32 * 0.36, h as f32 * 0.45));
        a.go(To::Firm(firm));
        shot(&mut a, "5_business", no);
        a.go(To::Person(person));
        shot(&mut a, "6_person", no);
        a.go(To::Home(home));
        shot(&mut a, "7_home", no);
        a.go(To::Ills);
        a.mpp = 60.0;
        shot(&mut a, "8_ills", no);
        a.go(To::Strain(ill));
        a.play = false;
        let (p, q) = a.span();
        a.day = p + (q - p) * 0.35;
        shot(&mut a, "9_outbreak", no);
        (a.fly, a.mpp, a.mid) = (None, 2.2, first);
        shot(&mut a, "10_outbreak_near", no);
        a.go(To::World);
        (a.day, a.mpp) = (60.0 * 365.0, 60.0);
        shot(&mut a, "11_year60", no);
        a.key(KeyCode::KeyF, None);
        "berg".chars().for_each(|c| { a.key(KeyCode::KeyA, Some(&c.to_string())); });
        shot(&mut a, "12_search", no);
        (a.fly, a.mpp, a.mid, a.day, a.typing) = (None, 0.35, first, a.span().1, false);
        shot(&mut a, "13_near", no);
        // a stretch of coast with a river, and a lake
        let r = &landmap::maps().r;
        let wide = |c: usize| if (1..9).contains(&(r[c] >> 12 & 15)) { r[c] >> 16 & 255 } else { 0 };
        let c = (0..r.len()).filter(|c| wide(*c) < 190).max_by_key(|c| wide(*c)).unwrap();
        (a.fly, a.mpp, a.mid) = (None, 6.0, ((c % 4096) as f32 * 64.0, (c / 4096) as f32 * 64.0));
        shot(&mut a, "14_river", no);
    }
}
