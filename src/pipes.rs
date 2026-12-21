// Shaders that are compiled once stay compiled. The driver needs minutes for the big ones (ground, ray tracing) and does not always keep them, so
// the game does: cache/<card>.bin. The file belongs to one card and one driver; with another one it starts again by itself.
// Every pipeline is made through here (Keeps), so each one that takes long is also named on the console and on the loading screen (slow).
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Instant;

// The driver hands out what it has compiled only while nothing is being compiled into the same cache. The ground takes minutes: with a cache
// of its own it keeps nobody else from being saved.
const ALONE: [&str; 3] = ["terrain", "terrain inland", "terrain plain"];
struct Cache {
    cache: wgpu::PipelineCache,
    file: String,
    saved: Mutex<usize>, // bytes
}
struct Kept {
    device: wgpu::Device,
    all: Vec<Cache>, // for everything, then those for ALONE
    ask: Mutex<mpsc::Sender<usize>>,
}
static KEPT: OnceLock<Option<Kept>> = OnceLock::new();
static BUSY: Mutex<Vec<(Instant, String)>> = Mutex::new(Vec::new());
const MOST: usize = 400 << 20; // shaders that are long gone pile up in the file: beyond this it starts again

pub fn open(adapter: &wgpu::Adapter, device: &wgpu::Device) {
    KEPT.get_or_init(|| {
        if cfg!(test) || !device.features().contains(wgpu::Features::PIPELINE_CACHE) || std::env::var("NO_SHADER_CACHE").is_ok() {
            return None;
        }
        let key = wgpu::util::pipeline_cache_key(&adapter.get_info())?;
        let common = format!("cache/{key}.bin");
        let get = |f: &str| std::fs::read(f).ok().filter(|d| d.len() < MOST);
        let first = get(&common);
        println!("compiled shaders kept: {:.1} MB", first.as_ref().map_or(0, |d| d.len()) as f32 / 1048576.0);
        let make = |file: String, data: Option<&[u8]>| {
            // the bytes are only ever our own, written below; what does not fit the card or its driver is thrown away (fallback)
            let cache = unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("shaders"), data, fallback: true }) };
            Cache { cache, file, saved: Mutex::new(data.map_or(0, |d| d.len())) }
        };
        let mut all = vec![make(common, first.as_deref())];
        for name in ALONE {
            let file = format!("cache/{key}_{}.bin", name.replace(' ', "_"));
            let own = get(&file);
            all.push(make(file, own.as_deref().or(first.as_deref())));
        }
        let (ask, asked) = mpsc::channel::<usize>();
        std::thread::spawn(move || {
            while let Ok(i) = asked.recv() {
                let more: std::collections::BTreeSet<usize> = std::iter::once(i).chain(asked.try_iter()).collect();
                if let Some(Some(k)) = KEPT.get() {
                    more.into_iter().for_each(|i| k.all[i].save());
                }
            }
        });
        Some(Kept { device: device.clone(), all, ask: Mutex::new(ask) })
    });
}
fn kept(d: &wgpu::Device) -> Option<&'static Kept> {
    KEPT.get().and_then(|k| k.as_ref()).filter(|k| k.device == *d)
}
fn which(label: Option<&str>) -> usize {
    ALONE.iter().position(|n| Some(*n) == label).map_or(0, |i| i + 1)
}
impl Cache {
    // Written beside the old file and put in its place, so that a half written one never counts
    fn save(&self) {
        let mut last = self.saved.lock().unwrap();
        let Some(data) = self.cache.get_data().filter(|x| x.len() != *last) else { return };
        let _ = std::fs::create_dir_all("cache");
        let new = format!("{}.{}.new", self.file, std::process::id());
        if std::fs::write(&new, &data).is_ok() && std::fs::rename(&new, &self.file).is_ok() {
            *last = data.len();
        }
    }
}
// everything, now
pub fn save(d: &wgpu::Device) {
    if let Some(k) = kept(d) {
        k.all.iter().for_each(|c| c.save());
    }
}
// what the card's driver has been at for the longest time, if that is long: its name and the seconds
pub fn slow() -> Option<(String, f32)> {
    let b = BUSY.lock().unwrap();
    b.iter().min_by_key(|x| x.0).map(|x| (x.1.clone(), x.0.elapsed().as_secs_f32())).filter(|x| x.1 > 3.0)
}
fn timed<T>(d: &wgpu::Device, label: Option<&str>, make: impl FnOnce(Option<&wgpu::PipelineCache>) -> T) -> T {
    let t = Instant::now();
    let name = label.unwrap_or("?");
    BUSY.lock().unwrap().push((t, name.into()));
    let o = make(kept(d).map(|k| &k.all[which(label)].cache));
    let s = t.elapsed().as_secs_f32();
    BUSY.lock().unwrap().retain(|x| x.0 != t || x.1 != name);
    if s > 0.25 {
        println!("shader {name:<24} {s:>6.2} s");
    }
    // whoever closes the game while it loads does not lose this one; written on a thread of its own, nobody waits for it
    if let (true, Some(k)) = (s > 1.0, kept(d)) {
        let _ = k.ask.lock().unwrap().send(which(label));
    }
    o
}
pub trait Keeps {
    fn render_pipe(&self, p: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline;
    fn compute_pipe(&self, p: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline;
}
impl Keeps for wgpu::Device {
    fn render_pipe(&self, p: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline {
        timed(self, p.label, |cache| self.create_render_pipeline(&wgpu::RenderPipelineDescriptor { cache, ..p.clone() }))
    }
    fn compute_pipe(&self, p: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline {
        timed(self, p.label, |cache| self.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { cache, ..p.clone() }))
    }
}
