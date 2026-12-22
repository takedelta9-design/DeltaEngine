// What the Timing page of the menu and its on-screen overlay show: frame times of the last seconds, where the CPU time goes, the GPU parts, a few facts.
// Lives in `UiState`. Only fed while the page is open or the overlay is on (`on`); the frame time ring alone is always written (one store a frame).

pub const N: usize = 240;
const SPAN: f32 = 0.5; // seconds the CPU numbers are averaged over

// names of the four CPU parts, in the order of `cpu`; what each really covers:
// game + update: from the start of the redraw to the call that draws the world (input, simulation, birds, people)
// recording + submit: that call, without the wait below (encoding all passes, submit)
// waiting for the GPU: the wait for the frame before last
// ui + present: building the menu and handing the picture to the window (includes waiting for the display)
pub const CPU_NAMES: [&str; 4] = ["game + update", "recording + submit", "waiting for the GPU", "ui + present"];

pub struct Timing {
    ring: [f32; N], // frame times, ms
    head: usize,
    count: usize,
    pub on: bool,
    pub cpu: [f32; 4],
    pub gpu_ok: bool, // the card has timestamps
    pub gpu_total: Option<f32>,
    pub parts: Vec<(&'static str, f32)>, // slowest first
    pub fps: f32,
    pub mean: f32,
    pub low1: f32, // the frame time that 1 % of the frames are slower than
    pub worst: f32,
    // facts
    pub drawn: (u32, u32),
    pub window: (u32, u32),
    pub upscaler: &'static str,
    pub rt: bool,
    pub trees: String,
    pub people: usize,
    pub card: String,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            ring: [0.0; N],
            head: 0,
            count: 0,
            on: false,
            cpu: [0.0; 4],
            gpu_ok: false,
            gpu_total: None,
            parts: Vec::new(),
            fps: 0.0,
            mean: 0.0,
            low1: 0.0,
            worst: 0.0,
            drawn: (0, 0),
            window: (0, 0),
            upscaler: "",
            rt: false,
            trees: String::new(),
            people: 0,
            card: String::new(),
        }
    }
}

impl Timing {
    // every frame, with the real time since the one before
    pub fn push(&mut self, dt: f32) {
        self.ring[self.head] = dt * 1000.0;
        self.head = (self.head + 1) % N;
        self.count = (self.count + 1).min(N);
    }
    pub fn len(&self) -> usize {
        self.count
    }
    // i = 0 is the oldest of the frames kept
    pub fn at(&self, i: usize) -> f32 {
        self.ring[(self.head + N - self.count + i) % N]
    }
    // the CPU times of this frame, ms; `dt` is what the frame took
    pub fn cpu_sample(&mut self, v: [f32; 4], dt: f32) {
        let a = 1.0 - (-dt / SPAN).exp();
        for (c, n) in self.cpu.iter_mut().zip(v) {
            *c = if *c == 0.0 { n } else { *c + (n - *c) * a };
        }
    }
    // fps, mean, slowest 1 % and worst of the frames kept
    pub fn stats(&mut self) {
        let n = self.count;
        if n == 0 {
            return;
        }
        let mut v = [0.0f32; N];
        for i in 0..n {
            v[i] = self.at(i);
        }
        let v = &mut v[..n];
        let sum: f32 = v.iter().sum();
        self.mean = sum / n as f32;
        self.fps = if self.mean > 0.0 { 1000.0 / self.mean } else { 0.0 };
        v.sort_unstable_by(f32::total_cmp);
        self.worst = v[n - 1];
        self.low1 = v[((n as f32 * 0.99) as usize).min(n - 1)];
    }
    // all of it as text (out/timing.txt)
    pub fn text(&self) -> String {
        use std::fmt::Write;
        let mut s = format!("{:.0} fps, {:.1} ms on average, slowest 1 % {:.1}, worst {:.1}; {} people\n", self.fps, self.mean, self.low1, self.worst, self.people);
        for (n, v) in CPU_NAMES.iter().zip(self.cpu) {
            let _ = writeln!(s, "  {n:<28}{v:>7.2}");
        }
        let _ = writeln!(s, "graphics card {:.2} ms", self.gpu_total.unwrap_or(0.0));
        for (n, v) in &self.parts {
            let _ = writeln!(s, "  {n:<28}{v:>7.2}");
        }
        s
    }
    // the smoothed GPU parts, slowest first
    pub fn gpu(&mut self, p: &crate::prof::Prof) {
        self.gpu_ok = p.can();
        let l = p.live.borrow();
        self.gpu_total = l.have.then_some(l.total as f32);
        self.parts.clear();
        self.parts.extend(l.parts.iter().map(|x| (x.name, x.ms as f32)));
        self.parts.sort_unstable_by(|a, b| b.1.total_cmp(&a.1));
    }
}
