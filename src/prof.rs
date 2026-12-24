// GPU time of each part of a frame, from timestamps. `mark` ends a part: the time since the mark before it is booked under its name.
// Only the `prof` command switches it on; without it every call is a no-op.
use super::*;

const MAX: u32 = 128; // (two pictures in one take twice as many)
// the live way: a few readback buffers, one frame each, none of them waited for
const SLOTS: usize = 3;
pub const IDLE_GAP: &str = "(waits for the processor)";
const SPAN: f64 = 0.5; // seconds the numbers are averaged over
const IDLE: f64 = 1.0; // seconds a part may stay away before it is dropped
pub const NEEDS: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS).union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES);
struct Slot {
    buf: wgpu::Buffer,
    state: std::cell::Cell<u8>, // 0 free, 1 copy recorded, 2 mapping
    res: std::sync::Arc<std::sync::atomic::AtomicU8>, // 0 not yet, 1 mapped, 2 failed
    names: std::cell::RefCell<Vec<&'static str>>, // the marks of the frame in this buffer
}
pub struct Part {
    pub name: &'static str,
    pub ms: f64,
    pub sum: f64, // of all its frames so far, and how many
    pub n: u32,
    idle: f64,
    cur: f64,
    hit: bool,
}
// smoothed GPU times of the live frames
#[derive(Default)]
pub struct Live {
    pub parts: Vec<Part>,
    pub total: f64,
    pub have: bool,
}
pub struct Prof {
    set: Option<wgpu::QuerySet>,
    raw: wgpu::Buffer,
    rb: wgpu::Buffer,
    slots: Vec<Slot>,
    cur: std::cell::Cell<Option<usize>>,
    queued: std::cell::Cell<Option<usize>>,
    active: std::cell::Cell<bool>,
    armed: std::cell::Cell<bool>,
    pub live: std::cell::RefCell<Live>,
    pub waited: std::cell::Cell<f32>, // ms the last live frame waited for the GPU
    pub on: std::cell::Cell<bool>,
    names: std::cell::RefCell<Vec<&'static str>>,
    pub sums: std::cell::RefCell<Vec<(&'static str, f64)>>,
}
impl Prof {
    pub fn new(gpu: &Gpu) -> Prof {
        let d = &gpu.device;
        let set = d.features().contains(NEEDS).then(|| d.create_query_set(&wgpu::QuerySetDescriptor { label: Some("prof"), ty: wgpu::QueryType::Timestamp, count: MAX }));
        let buf = |usage| d.create_buffer(&wgpu::BufferDescriptor { label: Some("prof"), size: MAX as u64 * 8, usage, mapped_at_creation: false });
        Prof {
            set,
            raw: buf(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            rb: buf(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            slots: (0..SLOTS).map(|_| Slot { buf: buf(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ), state: Default::default(), res: Default::default(), names: Default::default() }).collect(),
            cur: Default::default(),
            queued: Default::default(),
            active: Default::default(),
            armed: Default::default(),
            live: Default::default(),
            waited: Default::default(),
            on: Default::default(),
            names: Default::default(),
            sums: Default::default(),
        }
    }
    fn next(&self, name: &'static str) -> Option<(&wgpu::QuerySet, u32)> {
        let set = self.set.as_ref().filter(|_| self.on.get())?;
        let mut n = self.names.borrow_mut();
        n.push(name);
        assert!(n.len() as u32 <= MAX, "prof: too many marks");
        Some((set, n.len() as u32 - 1))
    }
    pub fn mark(&self, e: &mut wgpu::CommandEncoder, name: &'static str) {
        if let Some((s, i)) = self.next(name) {
            e.write_timestamp(s, i);
        }
    }
    pub fn mark_in(&self, p: &mut wgpu::RenderPass, name: &'static str) {
        if let Some((s, i)) = self.next(name) {
            p.write_timestamp(s, i);
        }
    }
    pub fn end(&self, e: &mut wgpu::CommandEncoder) {
        let n = self.names.borrow().len() as u32;
        if let (Some(s), true) = (self.set.as_ref(), n > 0) {
            e.resolve_query_set(s, 0..n, &self.raw, 0);
            if let Some(i) = self.cur.take().filter(|_| n > 1) {
                // live: into a free buffer, which is mapped after the submit (`submitted`)
                e.copy_buffer_to_buffer(&self.raw, 0, &self.slots[i].buf, 0, n as u64 * 8);
                *self.slots[i].names.borrow_mut() = self.names.take();
                self.slots[i].state.set(1);
                self.queued.set(Some(i));
                self.on.set(false);
                self.armed.set(false);
            } else {
                e.copy_buffer_to_buffer(&self.raw, 0, &self.rb, 0, n as u64 * 8);
            }
        }
    }
    pub fn can(&self) -> bool {
        self.set.is_some()
    }
    // before a live frame: read what has come in, and switch the marks on for this frame when `want` and a buffer is free
    pub fn arm(&self, gpu: &Gpu, want: bool, live: bool, dt: f32) {
        if self.set.is_none() {
            return;
        }
        if self.slots.iter().any(|s| s.state.get() == 2) {
            self.poll(gpu, dt as f64);
        }
        let free = if want && live { self.slots.iter().position(|s| s.state.get() == 0) } else { None };
        if want && live && !self.active.replace(true) {
            *self.live.borrow_mut() = Default::default();
        }
        if !(want && live) {
            self.active.set(false);
        }
        match free {
            Some(i) => {
                self.names.borrow_mut().clear();
                self.cur.set(Some(i));
                self.on.set(true);
                self.armed.set(true);
            }
            None => {
                self.cur.set(None);
                if self.armed.replace(false) {
                    self.on.set(false);
                    self.names.borrow_mut().clear();
                }
            }
        }
    }
    // right after the submit of a live frame
    pub fn submitted(&self) {
        if let Some(i) = self.queued.take() {
            let s = &self.slots[i];
            s.state.set(2);
            s.res.store(0, std::sync::atomic::Ordering::SeqCst);
            let res = s.res.clone();
            s.buf.slice(..).map_async(wgpu::MapMode::Read, move |r| res.store(if r.is_ok() { 1 } else { 2 }, std::sync::atomic::Ordering::SeqCst));
        }
    }
    fn poll(&self, gpu: &Gpu, dt: f64) {
        let ms = gpu.queue.get_timestamp_period() as f64 / 1e6;
        for s in &self.slots {
            if s.state.get() != 2 {
                continue;
            }
            match s.res.load(std::sync::atomic::Ordering::SeqCst) {
                0 => continue,
                1 => {
                    {
                        let v = s.buf.slice(..).get_mapped_range().unwrap();
                        self.absorb(&s.names.borrow(), bytemuck::cast_slice::<u8, u32>(&v), ms, dt);
                    }
                    s.buf.unmap();
                }
                _ => {}
            }
            s.state.set(0);
        }
    }
    fn absorb(&self, names: &[&'static str], v: &[u32], ms: f64, dt: f64) {
        if names.len() < 2 || v.len() < names.len() * 2 {
            return;
        }
        let ts = |i: usize| v[i * 2] as u64 | ((v[i * 2 + 1] as u64) << 32);
        let a = 1.0 - (-dt / SPAN).exp();
        let mut lv = self.live.borrow_mut();
        for p in lv.parts.iter_mut() {
            p.cur = 0.0;
            p.hit = false;
        }
        let mut prev = ts(0);
        for i in 1..names.len() {
            let cur = ts(i);
            let d = cur.saturating_sub(prev) as f64 * ms;
            prev = cur;
            let k = match lv.parts.iter().position(|p| p.name == names[i]) {
                Some(k) => k,
                None => {
                    lv.parts.push(Part { name: names[i], ms: -1.0, sum: 0.0, n: 0, idle: 0.0, cur: 0.0, hit: false });
                    lv.parts.len() - 1
                }
            };
            lv.parts[k].cur += d;
            lv.parts[k].hit = true;
        }
        for p in lv.parts.iter_mut() {
            if p.hit {
                (p.sum, p.n) = (p.sum + p.cur, p.n + 1);
                p.ms = if p.ms < 0.0 { p.cur } else { p.ms + (p.cur - p.ms) * a };
                p.idle = 0.0;
            } else {
                p.idle += dt;
            }
        }
        lv.parts.retain(|p| p.idle < IDLE);
        let total = ts(names.len() - 1).saturating_sub(ts(0)) as f64 * ms;
        lv.total = if lv.have { lv.total + (total - lv.total) * a } else { total };
        lv.have = true;
    }
    // after the frame has finished on the GPU
    pub fn collect(&self, gpu: &Gpu) {
        let names = self.names.take();
        if names.is_empty() {
            return;
        }
        let v = read_u32s(gpu, &self.rb, names.len() * 2);
        let ts = |i: usize| v[i * 2] as u64 | ((v[i * 2 + 1] as u64) << 32);
        let ms = gpu.queue.get_timestamp_period() as f64 / 1e6;
        let mut sums = self.sums.borrow_mut();
        let mut prev = ts(0);
        for i in 1..names.len() {
            let cur = ts(i);
            let dt = cur.saturating_sub(prev) as f64 * ms;
            prev = cur;
            match sums.iter_mut().find(|s| s.0 == names[i]) {
                Some(s) => s.1 += dt,
                None => sums.push((names[i], dt)),
            }
        }
    }
}

// `prof`: where the time of a frame goes at ground level, and how fast frames follow each other the way the window runs them
pub fn run(r: &Renderer) {
    let eye = |x: f32, z: f32, h: f32, f: [f32; 3]| Cam { pos: Vec3::new(x, ground(x, z) + h, z), fwd: Vec3::from_array(f).normalize() };
    let views = [
        ("forest floor", eye(2490.0, 440.0, 1.3, [0.6, -0.3, -0.7])),
        ("forest, level", eye(2560.0, 603.0, 1.8, [0.9, 0.02, 0.3])),
        ("dry meadow", eye(2400.0, 300.0, 1.3, [0.5, -0.35, 0.8])),
        ("green meadow", eye(520.0, 920.0, 1.5, [0.7, -0.2, 0.5])),
        ("shore", eye(766.0, -29.0, 1.8, [0.5, 0.0, 0.8])),
        ("start, 160 m up", eye(0.0, 0.0, 160.0, [0.98, -0.3, 0.0])),
        ("lake", eye(-992.0, 1395.0, 3.0, [0.1, -0.05, -1.0])),
        ("rapids", eye(1000.0, -40.0, 2.5, [-1.0, -0.12, 0.0])),
        ("rock wall", eye(478.0, -960.0, 3.0, [0.4, 0.15, -0.9])),
    ];
    r.sun.set(sun_dir(42.0));
    let n = 40;
    // PROF_MOVE=1: only the frames on the move
    let moving = std::env::var("PROF_MOVE").is_ok();
    let (mut table, mut order): (Vec<Vec<(&str, f64)>>, Vec<&str>) = (Vec::new(), Vec::new());
    let mut flow = Vec::new();
    for (_, cam) in views.iter().take(if moving { 1 } else { views.len() }) {
        for i in 0..30 {
            r.frame(cam, 3.0 + i as f32 / 60.0, true, true, 1500000.0, false);
        }
        r.prof.on.set(true);
        r.prof.sums.borrow_mut().clear();
        for i in 0..n {
            r.frame(cam, 4.0 + i as f32 / 60.0, true, true, 1500000.0, false);
        }
        r.prof.on.set(false);
        let s: Vec<_> = r.prof.sums.take().into_iter().map(|(k, v)| (k, v / n as f64)).collect();
        for (k, _) in &s {
            if !order.contains(k) {
                order.push(k);
            }
        }
        table.push(s);
        // as the window runs: frames overlap, then frames one by one
        let mut t = [0.0f32; 2];
        for (j, live) in [(0, true), (1, false)] {
            r.set_live(live);
            for i in 0..10 {
                r.frame(cam, 5.0 + i as f32 / 60.0, true, true, 1500000.0, false);
            }
            wait(&r.gpu);
            let t0 = Instant::now();
            for i in 0..80 {
                r.frame(cam, 5.2 + i as f32 / 60.0, true, true, 1500000.0, false);
            }
            wait(&r.gpu);
            t[j] = t0.elapsed().as_secs_f32() * 1000.0 / 80.0;
        }
        r.set_live(false);
        flow.push(t);
    }
    println!("\nGPU ms per part, {}x{} drawn at {}x{}", r.w, r.h, r.rw, r.rh);
    let row = |name: &str, v: Vec<String>| println!("{:<26}{}", name, v.iter().map(|s| format!("{:>17}", s)).collect::<String>());
    row("", views.iter().map(|v| v.0.to_string()).collect());
    for k in &order {
        row(k, table.iter().map(|t| t.iter().find(|x| x.0 == *k).map_or("-".into(), |x| format!("{:.2}", x.1))).collect());
    }
    row("all parts", table.iter().map(|t| format!("{:.2}", t.iter().map(|x| x.1).sum::<f64>())).collect());
    row("frame, overlapping", flow.iter().map(|t| format!("{:.2} ({:.0} fps)", t[0], 1000.0 / t[0])).collect());
    row("frame, one by one", flow.iter().map(|t| format!("{:.2} ({:.0} fps)", t[1], 1000.0 / t[1])).collect());
    // travelling: how even the frames are while new land streams in
    println!("\nframe times on the move, frames overlapping");
    r.set_live(true);
    for (name, h, speed) in [("walking pace x4, 6 m/s", 1.8, 6.0), ("riding, 25 m/s", 3.0, 25.0), ("flying low, 120 m/s", 60.0, 120.0)] {
        let mut x = 2400.0f32;
        let mut ms: Vec<f32> = Vec::new();
        for i in 0..930 {
            let t0 = Instant::now();
            let cam = eye(x, 300.0, h, [1.0, -0.1, 0.1]);
            r.frame(&cam, 10.0 + i as f32 / 60.0, true, true, 1500000.0, false);
            x += speed / 60.0;
            if i >= 30 {
                ms.push(t0.elapsed().as_secs_f32() * 1000.0);
            }
        }
        let mean = ms.iter().sum::<f32>() / ms.len() as f32;
        let mut slow: Vec<(usize, f32)> = ms.iter().copied().enumerate().collect();
        slow.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("   slowest frames: {}", slow[..5].iter().map(|s| format!("{:.0} ms at {}", s.1, s.0)).collect::<Vec<_>>().join(", "));
        ms.sort_by(f32::total_cmp);
        println!("{:<26} mean {:>6.1}   99th percentile {:>6.1}   worst {:>6.1} ms", name, mean, ms[ms.len() * 99 / 100], ms[ms.len() - 1]);
    }
    r.set_live(false);
}
