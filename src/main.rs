// Real-time octahedral-impostor forest: millions of trees, GPU generated, GPU culled, one indirect draw.
// Headless: renders to a texture, benchmarks frame times and records a fly-through video.
#[cfg(test)]
#[macro_use] // (before the others: they use its needs!)
mod needs;
mod seat;
mod build;
mod country;
mod landmarks;
mod walls;
mod downtown;
mod facades;
mod plans;
mod kit;
mod stands;
mod streets;
mod surfaces;
mod above;
mod creator;
mod daylight;
mod gi;
mod houses;
mod within;
mod doings;
mod folk;
mod held;
mod paths;
mod human;
mod hunger;
mod inside;
mod lamps;
mod limbs_shell;
mod atelier;
mod params;
mod things;
mod times;
mod pipes;
mod prof;
mod proftown;
mod speed;
mod timing;
mod seam;
mod strands;
mod studio;
mod near;
mod npc;
mod npc_imp;
mod npc_lod;
mod props;
mod flora;
mod canopy;
mod perch;
mod rays;
mod rooms;
mod rt_clouds;
mod rt_gi;
mod rt_refl;
mod rt_sun;
mod underwater;
mod ocean;
mod relief;
mod shore;
mod tess;
mod site;
mod soak;
mod sound;
mod clock;
mod taa;
mod trail;
mod carbig;
mod cardraw;
mod carform;
mod carmesh;
mod carold;
mod cars;
mod drive;
mod fleet;
mod horses;
mod steer;
mod traffic;
mod ride;
mod roads;
mod motes;
mod tex;
mod tour;
mod daily;
mod today;
mod family;
mod towns;
mod yards;
mod gamepad;
mod ui;
mod ui_bag;
mod ui_talk;
mod ui_gpu;
mod ui_kit;
mod ui_proto;
mod view;
mod views;
mod window;
mod birds;
mod front;
mod fsr;
mod atlas;
mod making;
mod measure;
mod blades;
mod pause;
mod saves;
mod weather;
mod wild;
mod grove;
mod landfilm;
mod landmap;
mod look;
mod world;
use crate::pipes::Keeps;
use glam::{Mat4, Vec3, Vec4};
use gi::*;
use params::Params;
use view::Own;
use relief::*;
use tex::*;
use tour::*;
use world::*;
use std::io::Write;
use std::time::Instant;
use wgpu::util::DeviceExt;

const GRID: u32 = 3072;
const CELL: f32 = 6.0;
const NG: usize = 12;
const FPX: usize = 192;
const ATLAS: usize = NG * FPX; // 2304
const MIPS: usize = 6;
const VARIANTS: usize = 16;
const SM_RES: u32 = 2048;
// half-depth of a cascade along the sun. The cascade is centred on the ground, so this only has to cover the square's far corners
// (1.41 rr at a low sun) plus terrain relief and tree height
fn zr_of(rr: f32) -> f32 {
    1.5 * rr + 600.0
}
const CASC_R: [f32; 3] = [160.0, 650.0, 2600.0];
const CASC_BIAS_M: [f32; 3] = [0.8, 1.5, 3.5];
const COMMON: &str = include_str!("common.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    vp_rel: [[f32; 4]; 4],    // these three take places counted from cam_pos (see common.wgsl)
    cam_pos: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    cam_fwd: [f32; 4],
    sun: [f32; 4],
    planes: [[f32; 4]; 4],
    info: [u32; 4],
    variants: [[f32; 4]; 16],
    vcol: [[f32; 4]; 16],
    sm: [[[f32; 4]; 4]; 3],
    sm_bias: [f32; 4],
    sm_r: [f32; 4],
    far: [f32; 4],
    win: [f32; 4],
    sun_rad: [f32; 4],
    amb_sky: [f32; 4],
    amb_gnd: [f32; 4],
    ms: [f32; 4],
    p: [[f32; 4]; 17],
    lake_o: [f32; 4],
    lakes: [[f32; 4]; 21],
    vpt_rel: [[f32; 4]; 4],   // vp_rel without this frame's shift
    prev_rel: [[f32; 4]; 4],  // the same of the frame before
    jit: [f32; 4],            // the shift in clip space; z = the picture is rebuilt over time; w = nothing gathered yet can be used
    rt: [f32; 4],             // the block whose trees rays can hit: centre x z, half width, 1 = there is one (rays.rs)
    touch: [[f32; 4]; 8],     // live character feet/body spheres [x,y,z,r] (0..4) + decaying footstep trample trail (4..8)
    vfx: [[f32; 4]; 16],      // see common.wgsl
    vaut: [[f32; 4]; 16],
    year: [f32; 4],
    wx: [f32; 4],
    atmo0: [f32; 4],          // airmass, tr_m, 1/hm, 1/hf (params::frame_atmo)
    atmo1: [f32; 4],          // ozone.rgb, e_sun
    atmo2: [f32; 4],          // tr_r.rgb, air
    cloud_st: [f32; 4],       // sun_trans(CLOUD_Y).rgb, 0
    org: [f32; 4],            // where fine things count from, and cam_pos from there
    cam_lo: [f32; 4],         // the rest of the camera's place that cam_pos cannot hold
    cut: [[f32; 4]; 2],       // what is opened round the player in the view from above
    clouds: [f32; 4],         // x = how far the clouds have gone (cloud_step)
}
const WIN_OFF: u64 = 976;
// The clouds go on from where they are at the speed of this moment: the time times the speed would move the whole sky at once when a
// slider is moved. was: how far they have gone, and the time then
fn cloud_step(was: (f64, f32), time: f32, p: &Params) -> (f64, f32) {
    let speed = p.get("cloud_speed") * p.get("wind").max(0.15);
    (was.0 + (time - was.1) as f64 * speed as f64, time)
}
// the day of the year the world starts on (DAY=): a June morning
fn start_day() -> f32 {
    std::env::var("DAY").ok().and_then(|d| d.parse().ok()).unwrap_or(165.0)
}
const P_OFF: u64 = 1056;   // byte offset of `p` // byte offset of `win` in Globals

// ---------------------------------------------------------------- GPU
#[derive(Clone)]
struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
}
fn init_gpu() -> Gpu {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::DX12;
    desc.flags.remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    #[cfg(test)]
    if dry_run::ON.load(std::sync::atomic::Ordering::Relaxed) {
        // no card at all: wgpu checks whatever it is asked for and draws nothing
        desc.backends = wgpu::Backends::NOOP;
        desc.backend_options.noop.enable = true;
    }
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        // (SMALL_CARD=1: pictures from the one in the processor, while something else has the large one)
        power_preference: if std::env::var("SMALL_CARD").is_ok() { wgpu::PowerPreference::LowPower } else { wgpu::PowerPreference::HighPerformance },
        compatible_surface: None,
        force_fallback_adapter: cfg!(test) && std::env::var("SOFT").is_ok(),
        ..Default::default()
    }))
    .expect("no GPU adapter");
    let info = adapter.get_info();
    let name = format!("{} ({:?})", info.name, info.backend);
    let al = adapter.limits();
    let mut limits = wgpu::Limits::default();
    // PHOTON WEAVE Vulkan RT (rays.rs / rt_gi.rs / rt_refl.rs): on by default on RT-capable Vulkan GPUs; RAYS=0 falls back cleanly
    let can = adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
    rays::CAN.store(can, std::sync::atomic::Ordering::Relaxed);
    let rt = can && std::env::var("RAYS").map(|s| s != "0").unwrap_or(true);
    rays::ON.store(rt, std::sync::atomic::Ordering::Relaxed);
    if rt {
        limits = limits.using_minimum_supported_acceleration_structure_values();
        limits.max_blas_primitive_count = al.max_blas_primitive_count;
        limits.max_tlas_instance_count = al.max_tlas_instance_count;
        limits.max_acceleration_structures_per_shader_stage = al.max_acceleration_structures_per_shader_stage;
    }
    limits.max_storage_buffer_binding_size = al.max_storage_buffer_binding_size.min(1 << 30);
    limits.max_buffer_size = al.max_buffer_size.min(1 << 30);
    limits.max_storage_textures_per_shader_stage = 8;
    limits.max_sampled_textures_per_shader_stage = al.max_sampled_textures_per_shader_stage.min(48);
    limits.max_samplers_per_shader_stage = al.max_samplers_per_shader_stage.min(32);
    #[allow(unused_mut)]
    let mut desc = wgpu::DeviceDescriptor {
        label: Some("treeworld"),
        required_features: (wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::SHADER_EARLY_DEPTH_TEST | wgpu::Features::INDIRECT_FIRST_INSTANCE) & if cfg!(test) { adapter.features() } else { wgpu::Features::all() } | (adapter.features() & (prof::NEEDS | wgpu::Features::PIPELINE_CACHE | wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES)) | wgpu::Features::FLOAT32_FILTERABLE | if rt { wgpu::Features::EXPERIMENTAL_RAY_QUERY } else { wgpu::Features::empty() },
        required_limits: limits,
        memory_hints: wgpu::MemoryHints::Manual { suballocated_device_memory_block_size: 32 << 20..64 << 20 }, // (larger ones stay half empty)
        trace: wgpu::Trace::Off,
        experimental_features: if rt { unsafe { wgpu::ExperimentalFeatures::enabled() } } else { wgpu::ExperimentalFeatures::disabled() },
    };
    #[cfg(test)]
    if dry_run::ON.load(std::sync::atomic::Ordering::Relaxed) {
        desc.required_features.remove(wgpu::Features::TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES); // it would say that it can draw into nothing
    }
    let (device, queue) = fsr::open(&adapter, &desc).unwrap_or_else(|| pollster::block_on(adapter.request_device(&desc)).expect("device"));
    pipes::open(&adapter, &device);
    // the driver was reset, updated or gave up: wgpu says so here and nowhere else (Destroyed is our own doing)
    device.set_device_lost_callback(|reason, why| {
        if reason != wgpu::DeviceLostReason::Destroyed {
            let _ = CARD_LOST.set(why);
        }
    });
    // The frame it happens in still runs to its end, and what it asks of a card that is gone is an error: that must not end the program
    // before the game is written down (card_lost). Any other error is fatal, as it is by default
    device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| {
        if CARD_LOST.get().is_none() {
            panic!("wgpu error: {e:?}");
        }
    }));
    Gpu { instance, adapter, device, queue, name }
}
static CARD_LOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
const MAX_T: usize = 640; // trees of one question: more than the 25 x 25 cells it can reach, or those on one side are left out
// something the card was asked for: it is there a few frames later, and nobody waits for it
pub struct Asked {
    buf: wgpu::Buffer,
    there: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl Asked {
    // e: what works it out into `from`; the first `long` bytes of that are wanted
    fn new(gpu: &Gpu, mut e: wgpu::CommandEncoder, from: &wgpu::Buffer, long: u64) -> Asked {
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: Some("asked"), size: long, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        e.copy_buffer_to_buffer(from, 0, &buf, 0, long);
        gpu.queue.submit(Some(e.finish()));
        let there = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let t = there.clone();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| t.store(r.is_ok(), std::sync::atomic::Ordering::Release));
        Asked { buf, there }
    }
    fn ready(&self, gpu: &Gpu) -> bool {
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        self.there.load(std::sync::atomic::Ordering::Acquire)
    }
    fn take(&self) -> Option<Vec<u32>> {
        self.there.load(std::sync::atomic::Ordering::Acquire).then(|| bytemuck::cast_slice(&self.buf.slice(..).get_mapped_range().unwrap()).to_vec())
    }
}
fn wait(gpu: &Gpu) {
    let _ = gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
}
// what stands before every shader of the world; rays: whether the card can follow rays
fn shader_text(src: &str, rays: bool) -> String {
    if rays {
        format!("enable wgpu_ray_query;\nconst RT_PIPELINE: bool = true;\n{}\n{}\n{}\n{}", params::wgsl_prelude(), COMMON, include_str!("rays.wgsl"), src)
    } else {
        format!("const RT_PIPELINE: bool = false;\n{}\n{}\nfn ray_trust(q: vec3<f32>) -> f32 {{ return 0.0; }}\nfn roof(q: vec3<f32>, up: vec3<f32>) -> f32 {{ return 0.0; }}\nfn sun_vis(q: vec3<f32>, px: vec2<f32>) -> f32 {{ return shadow_vis(q, 1.0); }}\nfn ground_sun(q: vec3<f32>, px: vec2<f32>, z: f32) -> f32 {{ return shadow_vis(q, 1.0); }}\nfn sun_vis_cheap(q: vec3<f32>) -> f32 {{ return shadow_vis_cheap(q, 1.0); }}\nfn sun_vis_mist(q: vec3<f32>) -> f32 {{ return shadow_vis_cheap(q, 1.0); }}\nfn sun_ray_fast(q: vec3<f32>) -> f32 {{ return 1.0; }}\n{}", params::wgsl_prelude(), COMMON, src)
    }
}
fn shader(gpu: &Gpu, label: &str, src: &str) -> wgpu::ShaderModule {
    let mut text = shader_text(src, rays::ON.load(std::sync::atomic::Ordering::Relaxed));
    if tex::half() {
        text = text.replace("const SHEET: f32 = 2048.0;", "const SHEET: f32 = 1024.0;");
    }
    gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(text.into()),
    })
}
fn read_u32s(gpu: &Gpu, rb: &wgpu::Buffer, n: usize) -> Vec<u32> {
    rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    wait(gpu);
    let v: Vec<u32> = bytemuck::cast_slice::<u8, u32>(&rb.slice(..).get_mapped_range().unwrap())[..n].to_vec();
    rb.unmap();
    v
}

struct Cam {
    pos: Vec3,
    fwd: Vec3,
}
#[derive(Default)]
struct Stats {
    shadow_ms: f32,
    cull_ms: f32,
    draw_ms: f32,
    visible: u32,
}

enum GiSystem {
    Rt(rt_gi::RtGi),
    Legacy(Gi),
}
impl view::Twin for GiSystem {
    fn twin(&self, s: &view::Swap) -> GiSystem {
        match self {
            GiSystem::Rt(r) => GiSystem::Rt(r.twin(s)),
            GiSystem::Legacy(g) => GiSystem::Legacy(g.twin(s)),
        }
    }
}
impl GiSystem {
    fn up(&self) -> &wgpu::TextureView {
        match self {
            GiSystem::Rt(r) => &r.up,
            GiSystem::Legacy(g) => &g.up[0],
        }
    }
    fn down(&self) -> &wgpu::TextureView {
        match self {
            GiSystem::Rt(r) => &r.down,
            GiSystem::Legacy(g) => &g.down[0],
        }
    }
    fn samp(&self) -> &wgpu::Sampler {
        match self {
            GiSystem::Rt(r) => &r.samp,
            GiSystem::Legacy(g) => &g.samp,
        }
    }
    fn reset(&self) {
        match self {
            GiSystem::Rt(r) => r.reset(),
            GiSystem::Legacy(g) => g.reset(),
        }
    }
    fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, key: f32) {
        match self {
            GiSystem::Rt(r) => r.update(q, e, pos, key),
            GiSystem::Legacy(g) => g.update(q, e, pos, key),
        }
    }
}

struct Renderer {
    view: view::View, // whose picture is drawn: its fields are read as if they were the renderer's own (Deref in view.rs)
    halves: view::Halves, // for two eyes
    gpu: Gpu,
    fov_y: f32,
    n_inst: std::cell::Cell<u32>,
    forests: [view::Forest; 2], // the second: for a second eye that is too far from the first for the same one
    pipe_gen: wgpu::ComputePipeline,
    bg_gen: view::Bound,
    pipe_cgen: wgpu::ComputePipeline,
    bg_cgen: view::Bound,
    rr_buf: wgpu::Buffer,
    variants: [[f32; 4]; 16],
    vcol: [[f32; 4]; 16],
    g_buf: wgpu::Buffer,
    args: wgpu::Buffer,
    args_rb: wgpu::Buffer,
    pipe_count: wgpu::ComputePipeline,
    pipe_prefix: wgpu::ComputePipeline,
    pipe_scatter: wgpu::ComputePipeline,
    bg_cull: view::Bound,
    bins: wgpu::Buffer,
    near_args: wgpu::Buffer,
    // occlusion culling: last frame's camera and its reduced depth
    occlusion: bool,
    prev_buf: wgpu::Buffer,
    pipe_hiz: [wgpu::ComputePipeline; 2],
    bg_hiz: [view::Bound; 2],
    mesh_idx: Vec<u32>,
    mesh_vb: Vec<wgpu::Buffer>,
    mesh_ib: Vec<wgpu::Buffer>,
    pipe_mesh: wgpu::RenderPipeline,
    pipe_mesh_pre: wgpu::RenderPipeline,
    bg_mesh: Vec<view::Bound>,
    bg_mesh_pre: Vec<view::Bound>,
    cpu_inst: Vec<[u32; 4]>,
    shadows: bool,
    force_shadow: std::cell::Cell<bool>,
    sun: std::cell::Cell<Vec3>,
    pipe_scull: wgpu::ComputePipeline,
    pipe_shadow: wgpu::RenderPipeline,
    bg_scull: Vec<view::Bound>,
    bg_shadow: Vec<view::Bound>,
    sargs: Vec<wgpu::Buffer>,
    ocean: ocean::Ocean,
    perches: Vec<Vec<perch::Perch>>, // branches to sit on, for each model of a tree
    years: std::cell::Cell<f32>, // since the world was entered: the trees grow with them
    raw_near: std::cell::RefCell<Vec<[u32; 4]>>, // what near_trunks read last
    variants_c: [[f32; 4]; 16],                  // the middle and the radius of each kind of tree
    birds: std::cell::RefCell<Option<birds::Birds>>,
    homes: Option<towns::Homes>,
    country: Option<country::Country>,
    yards: Option<yards::Yards>,
    rooms: Option<rooms::Rooms>,
    lamps: lamps::Lamps,
    weather: std::cell::Cell<weather::Weather>,
    rain: weather::Rain,
    motes: motes::Motes,
    prof: prof::Prof,
    pipe_land_cs: wgpu::ComputePipeline,
    bg_land_cs: view::Bound,
    pipe_land: wgpu::ComputePipeline,
    bg_land: view::Bound,
    live: std::cell::Cell<bool>, // frames overlap: the CPU prepares the next one while the GPU draws this one
    last: std::cell::RefCell<Option<wgpu::SubmissionIndex>>,
    seen: std::cell::Cell<u32>,  // trees drawn, read back now and then while live
    seen_busy: std::cell::Cell<bool>,
    seen_done: std::sync::Arc<std::sync::atomic::AtomicBool>,
    casters: near::Casters,
    pipe_sky: wgpu::RenderPipeline,
    bg_sky: view::Bound,
    pipe_plain: wgpu::RenderPipeline,        // ground without water, stone, snow and all that (tilemax.wgsl says where)
    bg_plain: [view::Bound; 2],
    how_ground: std::cell::Cell<f32>,        // 0 as it should be, 1 all of it by the large program, 2 and with flat tiles: to measure what the others save
    pipe_terrain: [wgpu::RenderPipeline; 2], // without and with the sea at the shore: all of it in one shader makes every pixel of the land slower
    pipe_grass: wgpu::RenderPipeline,
    pipe_petal: wgpu::RenderPipeline,
    bg_grass: Vec<view::Bound>,
    pipe_gcull: wgpu::ComputePipeline,
    bg_gcull: view::Bound,
    grass_args: wgpu::Buffer,
    grass_patch: [wgpu::Buffer; 2],
    pipe_mist: wgpu::RenderPipeline,
    bg_mist: view::Bound,
    pipe_mistblur: wgpu::ComputePipeline,
    bg_mistblur: view::Bound,
    pipe_ao: wgpu::RenderPipeline,
    pipe_aoblur: wgpu::RenderPipeline,
    bg_ao: view::Bound,
    bg_aoblur: view::Bound,
    pipe_ggen: wgpu::ComputePipeline,
    bg_ggen: view::Bound,
    pgen: std::cell::Cell<f32>, // counts what changes the light: the light volumes begin afresh
    lgen: std::cell::Cell<f32>, // counts what changes what grows and lies on the land. Not the sun: it moves all day long
    rgen: std::cell::Cell<f32>,
    // far field: canopy map bake + march
    bg_mips: Vec<view::Bound>,
    pipe_cmip_up: wgpu::ComputePipeline,
    pipe_far: wgpu::RenderPipeline,
    pipe_finf: wgpu::RenderPipeline,
    bg_finf: view::Bound,
    pipe_ginf: wgpu::ComputePipeline,
    bg_ginf: view::Bound,
    bg_far: view::Bound,
    bg_terrain: [[view::Bound; 2]; 2],
    pipe_tilemax: wgpu::ComputePipeline,
    bg_tilemax: view::Bound,
    pipe_tree: wgpu::RenderPipeline,
    bg_tree: view::Bound,
    msaa_n: u32,
    params: std::cell::RefCell<Params>,
    world_key: std::cell::RefCell<[f32; params::WORLD_KEY_LEN]>,
    pipe_cloud: wgpu::RenderPipeline,
    bg_cloud: view::Bound,
    pipe_post: wgpu::RenderPipeline,
    bg_post: view::Bound,
    bg_post_hdr: view::Bound,
    bg_post_taa: Vec<view::Bound>, // one for each of taa.views, then FSR's
    rays: rays::Rays,
    cloud_way: std::cell::Cell<(f64, f32)>,         // how far the clouds have gone, and the time that was
    moved: std::cell::RefCell<(Vec<props::Taken>, Vec<(props::Grown, Vec3, glam::Quat)>)>, // what was taken out of the forest: where nothing grows again, and where it is now
    vfx: ([[f32; 4]; 16], [[f32; 4]; 16]),
    year: std::cell::Cell<[f32; 4]>,
    pipe_tnear: wgpu::ComputePipeline,
    bg_tnear: view::Bound,
    tnear_q: wgpu::Buffer,
    tnear_out: wgpu::Buffer,
    pipe_down: wgpu::RenderPipeline,
    pipe_up: wgpu::RenderPipeline,
    bg_bloom_up: Vec<view::Bound>,
    bg_bloom: Vec<view::Bound>, // [0] samples the HDR frame, [i] samples bloom mip i - 1
    bg_bloom_hdr: view::Bound,
}


impl Renderer {
    fn globals(&self, cam: &Cam, time: f32, frustum: bool, max_dist: f32) -> Globals {
        let fwd = cam.fwd.normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let view = Mat4::from_cols(
            Vec4::new(right.x, up.x, -fwd.x, 0.0),
            Vec4::new(right.y, up.y, -fwd.y, 0.0),
            Vec4::new(right.z, up.z, -fwd.z, 0.0),
            Vec4::W,
        ) * Mat4::from_translation(-self.lo.get());
        let mut pr = *self.params.borrow();
        self.weather.get().onto(&mut pr);
        let fov_y = self.fov().to_radians();
        let tan_y = (fov_y * 0.5).tan();
        let f = 1.0 / tan_y;
        let aspect = self.w as f32 / self.h as f32;
        let near = 0.1;
        // infinite far plane, reversed Z (depth 1 at the near plane, 0 at infinity)
        let proj = Mat4::from_cols(Vec4::new(f / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, f, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0));
        let vp = proj * view;
        // the whole picture is shifted by a part of a pixel, another one every frame (taa.rs)
        let jit = self.taa.jitter(self.rw, self.rh);
        let vpj = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(jit[0], jit[1], 0.0, 1.0)) * vp;
        let here = cam.pos.as_dvec3();
        let (prev_rel, fresh) = match self.taa.prev.get() {
            Some((m, pos)) if (pos - here).length() < 60.0 => ((m * Mat4::from_translation((here - pos).as_vec3())).to_cols_array_2d(), 0.0),
            _ => (vp.to_cols_array_2d(), 1.0),
        };
        let (r3, r0, r1) = (vp.row(3), vp.row(0), vp.row(1));
        let norm = |p: Vec4| {
            let l = p.truncate().length();
            (p.truncate() / l).extend((p.w - p.truncate().dot(cam.pos)) / l).to_array()
        };
        let sun = self.sun.get().normalize();
        let mut sm = [[[0.0f32; 4]; 4]; 3];
        let mut sm_bias = [0.0f32; 4];
        let mut sm_r = [CASC_R[0], CASC_R[1], CASC_R[2], 9400.0];
        if self.shadows && !self.rays.on && sun.y > -0.01 {
            let rl = Vec3::Y.cross(sun).normalize();
            let ul = sun.cross(rl);
            let flat = Vec3::new(cam.fwd.x, 0.0, cam.fwd.z).normalize_or_zero();
            let scale = (cam.pos.y / 500.0).clamp(1.0, 6.0); // cascades widen as the camera climbs
            // a map stays due until frame() has drawn it: this runs more than once per frame when the window streams
            let mut dirty = self.dirty.get();
            // build all three candidate matrices, then re-render only the most overdue cascade this frame (fair, no starvation)
            let mut cand = [(Mat4::IDENTITY, 0.0f32); 3];
            let mut stale = [0.0f32; 3];
            let mut st = self.casc.borrow_mut();
            for c in 0..3 {
                let rr = CASC_R[c] * scale;
                let zr = zr_of(rr);
                let cx = cam.pos.x + flat.x * rr * 0.25;
                let cz = cam.pos.z + flat.z * rr * 0.25;
                let cen = Vec3::new(cx, tour::ground_abs(cx as f64, cz as f64).max(0.0), cz);
                let texel = 2.0 * rr / SM_RES as f32;
                let sx = (rl.dot(cen) / texel).round() * texel;
                let sy = (ul.dot(cen) / texel).round() * texel;
                let r0 = Vec4::new(rl.x / rr, rl.y / rr, rl.z / rr, -sx / rr);
                let r1 = Vec4::new(ul.x / rr, ul.y / rr, ul.z / rr, -sy / rr);
                let inv_2zr = 0.5 / zr;
                let r2 = Vec4::new(-sun.x * inv_2zr, -sun.y * inv_2zr, -sun.z * inv_2zr, (cen.dot(sun) + zr) * inv_2zr);
                cand[c] = (Mat4::from_cols(Vec4::new(r0.x, r1.x, r2.x, 0.0), Vec4::new(r0.y, r1.y, r2.y, 0.0), Vec4::new(r0.z, r1.z, r2.z, 0.0), Vec4::new(r0.w, r1.w, r2.w, 1.0)), rr);
                let moved = (cam.pos.x - st[c].0.x).hypot(cam.pos.z - st[c].0.z) + (cam.pos.y - st[c].0.y).abs() * 0.3;
                let sun_ang = (1.0 - st[c].3.dot(sun)).max(0.0).sqrt() * std::f32::consts::SQRT_2 / 0.0061; // 1.0 at ~0.35 degrees
                let rescale = (st[c].4 / rr - 1.0).abs() / 0.2;
                stale[c] = if !st[c].2 { 1e9 } else { (moved / ([0.12, 0.12, 0.08][c] * rr)).max(sun_ang).max(rescale) };
            }
            let winner = (0..3).max_by(|&a, &b| stale[a].partial_cmp(&stale[b]).unwrap()).unwrap();
            static CASC_FORCE: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
            let fmask = *CASC_FORCE.get_or_init(|| std::env::var("CASC_FORCE").ok().and_then(|s| s.parse().ok()).unwrap_or(0));
            for c in 0..3 {
                let go = self.force_shadow.get() || (fmask >> c) & 1 == 1 || !st[c].2 || (c == winner && stale[c] > 1.0);
                if go {
                    st[c] = (cam.pos, cand[c].0.to_cols_array_2d(), true, sun, cand[c].1);
                    dirty[c] = true;
                }
                sm[c] = st[c].1;
                sm_bias[c] = CASC_BIAS_M[c] * (st[c].4 / CASC_R[c]).sqrt() / (2.0 * zr_of(st[c].4));
                sm_r[c] = st[c].4;
            }
            static CASC_ONLY: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
            if let Some(k) = *CASC_ONLY.get_or_init(|| std::env::var("CASC_ONLY").ok().and_then(|s| s.parse::<usize>().ok())) {
                for c in 0..3 {
                    dirty[c] = dirty[c] && c == k;
                }
            }
            sm_bias[3] = 1.0;
            self.dirty.set(dirty);
        }
        let lt = params::light(&pr, sun, cam.pos.y);
        let mut pp = [[0.0f32; 4]; 17];
        for i in 0..params::NP {
            pp[i / 4][i % 4] = pr.v[i];
        }
        pp[16][3] = self.lgen.get();   // the last slot is not a parameter: it counts changes of the land
        // nothing in the world stands higher than this (the far march clips its rays to it)
        // the levels of the lakes around the camera, worked out again when it enters another square or the world changes
        let lakes = {
            let key = ((cam.pos.x / LAKE_C).floor() as i32, (cam.pos.z / LAKE_C).floor() as i32, pr.world_key());
            let mut c = self.lakes.borrow_mut();
            if c.as_ref().map_or(true, |c| c.0 != key) {
                *c = Some((key, lake_table(cam.pos.x, cam.pos.z)));
            }
            c.as_ref().unwrap().1
        };
        let ymax = landmap::maps().top + 40.0 * pr.get("hills") + 60.0 * pr.get("mountains") - pr.get("sea_level");
        let (atmo0, atmo1, atmo2, cloud_st) = params::frame_atmo(&pr, sun.y);
        static TREE_MARCH: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        static TREE_VIEWS: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        Globals {
            vp_rel: vpj.to_cols_array_2d(),
            vpt_rel: vp.to_cols_array_2d(),
            prev_rel,
            org: { let o = self.gorg.get(); [o.x as f32, o.y as f32, (here.x - o.x) as f32, (here.z - o.y) as f32] },
            cam_lo: self.lo.get().extend(0.0).to_array(),
            cut: self.cut.get(),
            clouds: [self.cloud_way.get().0 as f32, 0.0, 0.0, 0.0],
            jit: [jit[0], jit[1], if self.taa.fsr_on() { 2.0 } else { self.taa.on as u32 as f32 }, fresh],
            rt: self.around.built.get(),
            touch: {
                let o = world::org();
                self.touch.get().map(|t| if t[3] > 0.0 { [(t[0] as f64 + o.x) as f32, t[1], (t[2] as f64 + o.y) as f32, t[3]] } else { t })
            },
            vfx: self.vfx.0,
            vaut: self.vfx.1,
            year: self.year.get(),
            wx: [self.weather.get().rain, world::rise(), self.years.get(), if self.taa.on { self.h } else { self.rh } as f32],
            atmo0,
            atmo1,
            atmo2,
            cloud_st: [cloud_st[0], cloud_st[1], cloud_st[2], self.how_ground.get()],
            cam_pos: [cam.pos.x, cam.pos.y, cam.pos.z, time],
            cam_right: [right.x, right.y, right.z, tan_y * aspect],
            cam_up: [up.x, up.y, up.z, tan_y],
            cam_fwd: [fwd.x, fwd.y, fwd.z, self.rh as f32],
            sun: [sun.x, sun.y, sun.z, max_dist],
            planes: [norm(r3 + r0), norm(r3 - r0), norm(r3 + r1), norm(r3 - r1)],
            info: [
                self.n_inst.get(),
                frustum as u32,
                *TREE_MARCH.get_or_init(|| std::env::var("TREE_MARCH").ok().and_then(|s| s.parse().ok()).unwrap_or(130)),
                *TREE_VIEWS.get_or_init(|| std::env::var("TREE_VIEWS").ok().and_then(|s| s.parse().ok()).unwrap_or(4)),
            ],
            variants: self.variants,
            vcol: self.vcol,
            sm,
            sm_bias,
            sm_r,
            far: self.far_params(),
            win: { let w = self.forest().win.get(); [w[0], w[1], 0.0, 0.0] },
            sun_rad: [lt.sun_rad.x, lt.sun_rad.y, lt.sun_rad.z, ymax],
            amb_sky: [lt.amb_sky.x, lt.amb_sky.y, lt.amb_sky.z, lt.exposure],
            amb_gnd: [lt.amb_gnd.x, lt.amb_gnd.y, lt.amb_gnd.z, 0.0],
            ms: [lt.ms.x, lt.ms.y, lt.ms.z, 0.0],
            p: pp,
            lake_o: lakes.0,
            lakes: lakes.1,
        }
    }

    // impostors fade out over [s0, s1] and the canopy march takes over; FAR=0 switches the far field off (impostors everywhere)
    fn far_params(&self) -> [f32; 4] {
        static FAR_PARAMS: std::sync::OnceLock<[f32; 4]> = std::sync::OnceLock::new();
        *FAR_PARAMS.get_or_init(|| {
            let on = std::env::var("FAR").map(|s| s != "0").unwrap_or(true);
            let s0: f32 = std::env::var("FAR_S0").ok().and_then(|s| s.parse().ok()).unwrap_or(2700.0);
            let s1: f32 = std::env::var("FAR_S1").ok().and_then(|s| s.parse().ok()).unwrap_or(5000.0);
            let dbg: f32 = std::env::var("FAR_DEBUG").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
            [s0, s1, if on { 1.0 } else { 0.0 }, dbg]
        })
    }

    // trees that were planted (grove.rs) go into their slots: when the list changes, and after the forest's own were made anew
    fn sow(&self, anew: bool) {
        let (told, forest) = (grove::told(), self.forest());
        if anew || told != forest.sown.get() {
            forest.sown.set(told);
            self.rays.stale(); // (they have the trees as they were when they last asked)
            for (slot, tree) in grove::slots(&self.vfx.0, GRID, CELL, forest.win.get()) {
                self.gpu.queue.write_buffer(&forest.inst, slot as u64 * 16, bytemuck::cast_slice(&tree));
            }
        }
    }

    // The generated window (instances, height map, canopy map, max pyramid) is a torus onto the infinite world that scrolls with the camera.
    // Every 72 m of travel the window centre steps and only the strip of cells/texels that entered is generated, so trees appear ahead of the
    // camera and vanish behind it a row at a time. A teleport (or the first frame) regenerates everything, in slices so no dispatch is long.
    // Returns whether it had a strip to generate.
    fn follow_window(&self, cam: &Cam) -> bool {
        let forest = self.forest();
        let first = !forest.made.get();
        let cur = forest.win.get();
        // (two eyes have it between them, and the picture of the second finds it made)
        let mid = self.halves.middle(cam.pos);
        let nc = [(mid.x / 72.0).round() * 72.0, (mid.z / 72.0).round() * 72.0];
        if !first && nc == cur {
            self.sow(false);
            return false;
        }
        let t0 = Instant::now();
        let jump = first || (nc[0] - cur[0]).abs() > 600.0 || (nc[1] - cur[1]).abs() > 600.0;
        forest.win.set(nc);
        forest.made.set(true);
        let old = if jump { [1.0e9f32, 1.0e9] } else { cur };
        let mut gl = self.globals(cam, 0.0, true, 1500000.0);
        gl.win = [nc[0], nc[1], old[0], old[1]];
        let q = &self.gpu.queue;
        let d = &self.gpu.device;
        q.write_buffer(&self.g_buf, 0, bytemuck::bytes_of(&gl));
        let run = |f: &dyn Fn(&mut wgpu::ComputePass)| {
            let mut e = d.create_command_encoder(&Default::default());
            {
                let mut p = e.begin_compute_pass(&Default::default());
                f(&mut p);
            }
            q.submit(Some(e.finish()));
        };
        run(&|p| {
            p.set_pipeline(&self.pipe_gen);
            p.set_bind_group(0, &self.bg_gen, &[]);
            p.dispatch_workgroups(GRID / 16, GRID / 16, 1);
        });
        self.sow(true);
        let slices: u32 = if jump { 16 } else { 1 };
        for sl in 0..slices {
            let (y0, y1) = (4096 * sl / slices, 4096 * (sl + 1) / slices);
            q.write_buffer(&self.rr_buf, 0, bytemuck::cast_slice(&[y0, y1, 0u32, 0]));
            run(&|p| {
                p.set_pipeline(&self.pipe_cgen);
                p.set_bind_group(0, &self.bg_cgen, &[]);
                p.dispatch_workgroups(256, (y1 - y0).div_ceil(16), 1);
            });
            if jump {
                wait(&self.gpu);
            }
        }
        run(&|p| {
            p.set_pipeline(&self.pipe_cmip_up);
            for l in 1..8u32 {
                let sz = 4096u32 >> l;
                let gr = (sz * sz + 255) / 256;
                p.set_bind_group(0, &self.bg_mips[l as usize], &[]);
                p.dispatch_workgroups(gr.min(65535), (gr + 65534) / 65535, 1);
            }
        });
        forest.scrolls.set(forest.scrolls.get() + 1);
        static INF_LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *INF_LOG.get_or_init(|| std::env::var("INF_LOG").is_ok()) {
            wait(&self.gpu);
            println!("window -> ({:.0}, {:.0}) {} {:.1} ms", nc[0], nc[1], if jump { "FULL" } else { "strip" }, t0.elapsed().as_secs_f32() * 1000.0);
        }
        !jump
    }

    // keep the infinite clipmap following the camera: level l (texel 4.5 * 3^l m) is a torus that steps 64 texels at a time, and only
    // the texels that entered its window are generated
    // One level per frame: the levels often step together, and a level that waits a frame or two just keeps the origin it has
    fn update_inf(&self, cam: &Cam, scrolled: bool) {
        const INF_TS: [f32; 7] = [4.5, 13.5, 40.5, 121.5, 364.5, 1093.5, 3280.5];
        let mut org = [0.0f32; 14];
        let mid = self.halves.middle(cam.pos);
        for l in 0..7 {
            let ts = INF_TS[l];
            let snap = ts * 64.0;
            org[l * 2] = (mid.x / snap).round() * snap;
            org[l * 2 + 1] = (mid.z / snap).round() * snap;
        }
        let forest = self.forest();
        let old = forest.inf_org.get();
        let far = |l: usize| {
            let ts = INF_TS[l];
            old[l * 2].is_nan() || (org[l * 2] - old[l * 2]).abs() > 400.0 * ts || (org[l * 2 + 1] - old[l * 2 + 1]).abs() > 400.0 * ts
        };
        if !(0..7).any(far) {
            // (and none for the second eye if it has had its turn with the first)
            let mut busy = scrolled || view::place() == 1 && std::ptr::eq(forest, &self.forests[0]);
            for l in 0..7 {
                if (old[l * 2], old[l * 2 + 1]) != (org[l * 2], org[l * 2 + 1]) {
                    if busy {
                        org[l * 2] = old[l * 2];
                        org[l * 2 + 1] = old[l * 2 + 1];
                    }
                    busy = true;
                }
            }
        }
        let mut meta = [0.0f32; 56];
        let mut any = false;
        for l in 0..7 {
            let ts = INF_TS[l];
            let moved = old[l * 2] != org[l * 2] || old[l * 2 + 1] != org[l * 2 + 1];
            let full = old[l * 2].is_nan() || (org[l * 2] - old[l * 2]).abs() > 400.0 * ts || (org[l * 2 + 1] - old[l * 2 + 1]).abs() > 400.0 * ts;
            any |= moved || full;
            meta[l * 4] = org[l * 2];
            meta[l * 4 + 1] = org[l * 2 + 1];
            meta[l * 4 + 2] = ts;
            meta[l * 4 + 3] = if full { 2.0 } else if moved { 1.0 } else { 0.0 };
            meta[28 + l * 4] = if full { 0.0 } else { old[l * 2] };
            meta[28 + l * 4 + 1] = if full { 0.0 } else { old[l * 2 + 1] };
        }
        if !any {
            return;
        }
        forest.inf_org.set(org);
        self.gpu.queue.write_buffer(&forest.inf_meta, 0, bytemuck::cast_slice(&meta));
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.pipe_ginf);
            p.set_bind_group(0, &self.bg_ginf, &[]);
            p.dispatch_workgroups(128, 128, 7);
        }
        let t0 = Instant::now();
        self.gpu.queue.submit(Some(e.finish()));
        static INF_LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *INF_LOG.get_or_init(|| std::env::var("INF_LOG").is_ok()) {
            wait(&self.gpu);
            println!("inf regen {:?} took {:.1} ms", (0..7).map(|l| meta[l * 4 + 3] as u32).collect::<Vec<_>>(), t0.elapsed().as_secs_f32() * 1000.0);
        }
    }

    // so many years later: every tree stands anew at its size of that time
    pub fn grow(&self, years: f32) {
        self.years.set(years);
        self.rays.stale();
        self.forests.iter().for_each(|f| f.win.set([1.0e9; 2]));
        self.pgen.set(self.pgen.get() + 1.0);
        self.lgen.set(self.lgen.get() + 1.0);
        // the ground's relief heaps soil and roots round the trunks as they were when it was baked
        self.rgen.set(self.rgen.get() + 1.0);
    }

    pub fn set_params(&self, p: &Params) {
        if *self.params.borrow() != *p {
            let (land, light) = self.params.borrow().differs(p);
            // the light volumes follow a sun that goes its way by themselves; when it jumps they begin again
            let jumped = self.params.borrow().sun_jumps(p);
            if land || light || jumped {
                self.pgen.set(self.pgen.get() + 1.0);
            }
            if land {
                self.lgen.set(self.lgen.get() + 1.0);
            }
            if self.params.borrow().relief_diff(p) {
                self.rgen.set(self.rgen.get() + 1.0);
            }
            *self.params.borrow_mut() = *p;
            set_world(p);
        }
    }

    fn unpack_trunk(&self, inst: [u32; 4], at: glam::Vec2, radius: f32) -> Option<(Vec3, f32, f32)> {
        let y = f32::from_bits(inst[1]);
        if y < -1.0e6 {
            return None;
        }
        let p = world::to_local2(glam::DVec2::new(f32::from_bits(inst[0]) as f64, f32::from_bits(inst[2]) as f64));
        let (x, z) = (p.x, p.y);
        let dx = x - at.x;
        let dz = z - at.y;
        if dx * dx + dz * dz > radius * radius {
            return None;
        }
        let v = (inst[3] & 15) as usize;
        let sc = 0.40 + ((inst[3] >> 4) & 127) as f32 / 127.0 * 1.15;
        if self.vfx.0[v][1] as u32 & grove::SHRUB != 0 {
            return None; // shrubs are soft brush, not solid trunks (treesnear.wgsl)
        }
        // exact treesnear.wgsl trunk radius: slender birches (kind 2) = 0.10*sc, full trees = 0.34*sc
        let r = (self.vfx.0[v][0] * sc).clamp(0.05, 1.6);
        let h = (self.variants[v][0] * sc * 0.65).clamp(2.5, 14.0);
        Some((Vec3::new(x, terrain_h(x, z), z), r, h))
    }

    // Fast CPU lookup around initial origin for find_spawn() spiral search.
    fn near_trunks_cpu(&self, at: glam::Vec2, radius: f32) -> Vec<(Vec3, f32, f32)> {
        let mut out = Vec::new();
        let cells = (radius / CELL).ceil() as i32 + 1;
        let from = world::to_abs2(at) / CELL as f64;
        let (cx0, cz0) = (from.x.floor() as i32, from.y.floor() as i32);
        let g = GRID as i32;
        for dz in -cells..=cells {
            let row = (cz0 + dz).rem_euclid(g) as usize * GRID as usize;
            for dx in -cells..=cells {
                let sx = (cx0 + dx).rem_euclid(g) as usize;
                if let Some(t) = self.unpack_trunk(self.cpu_inst[sx + row], at, radius) {
                    out.push(t);
                }
            }
        }
        out
    }

    // Live GPU tree trunks within `radius` m of `at` (reads the streaming torus of the forest so collision works anywhere in the infinite world).
    fn near_trunks(&self, at: glam::Vec2, radius: f32) -> Vec<(Vec3, f32, f32)> {
        let a = self.ask_trunks(at, radius);
        wait(&self.gpu);
        self.read_trunks(&a.take().unwrap_or_default(), at, radius)
    }
    // the same, asked for now and read when it is there
    fn ask_trunks(&self, at: glam::Vec2, radius: f32) -> Asked {
        let from = world::to_abs2(at);
        let q = [from.x as f32, from.y as f32, radius, (radius / CELL).ceil() + 1.0];
        self.gpu.queue.write_buffer(&self.tnear_q, 0, bytemuck::cast_slice(&q));
        self.gpu.queue.write_buffer(&self.tnear_out, 0, bytemuck::cast_slice(&[0u32; 4]));
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("near trees"), timestamp_writes: None });
            p.set_pipeline(&self.pipe_tnear);
            p.set_bind_group(0, &self.bg_tnear, &[]);
            p.dispatch_workgroups(1, 1, 1);
        }
        Asked::new(&self.gpu, e, &self.tnear_out, ((1 + MAX_T) * 16) as u64)
    }
    fn read_trunks(&self, raw: &[u32], at: glam::Vec2, radius: f32) -> Vec<(Vec3, f32, f32)> {
        let raw: &[[u32; 4]] = bytemuck::cast_slice(raw);
        let count = raw.first().map_or(0, |r| r[0] as usize).min(MAX_T);
        let mut out = Vec::with_capacity(count);
        let raw = raw.get(1..1 + count).unwrap_or_default();
        *self.raw_near.borrow_mut() = raw.to_vec();
        for &inst in raw {
            if let Some(t) = self.unpack_trunk(inst, at, radius) {
                out.push(t);
            }
        }
        out
    }

    // every tree and shrub near a place, with how far its crown reaches: for a camera that must not run into leaves
    fn trees_at(&self, at: glam::Vec2, radius: f32) -> Vec<(glam::Vec2, f32)> {
        let mut out: Vec<(glam::Vec2, f32)> = vec![];
        let part = 14.0f32;
        let k = (radius / part).ceil() as i32;
        for j in -k..=k {
            for i in -k..=k {
                self.near_trunks(at + glam::Vec2::new(i as f32, j as f32) * part, part);
                for t in self.raw_near.borrow().iter() {
                    let p = world::to_local2(glam::DVec2::new(f32::from_bits(t[0]) as f64, f32::from_bits(t[2]) as f64));
                    let sc = 0.40 + ((t[3] >> 4) & 127) as f32 / 127.0 * 1.15;
                    // a big tree carries its crown overhead, a young one from the ground up
                    let r = self.variants_c[(t[3] & 15) as usize][3] * sc;
                    let r = if r > 4.5 { 1.2 } else { r * 0.7 };
                    if p.distance(at) < radius && !out.iter().any(|o| o.0.distance(p) < 0.01) { out.push((p, r)); }
                }
            }
        }
        out
    }

    // Find a scenic dry-land spawn clearing near origin with trees nearby but clear of any trunk.
    fn find_spawn(&self) -> (glam::Vec2, f32) {
        for k in 0..8000 {
            let (rad, an) = ((k as f32).sqrt() * 3.5, k as f32 * 2.3999632);
            let (sa, ca) = an.sin_cos();
            let at = glam::Vec2::new(rad * ca, rad * sa);
            let h = terrain_h(at.x, at.y);
            if h < 4.0 || h > 160.0 || !towns::clear(at, 3.0) {
                continue;
            }
            let sx = terrain_h(at.x + 2.0, at.y) - h;
            let sz = terrain_h(at.x, at.y + 2.0) - h;
            if sx * sx + sz * sz > 0.2304 {
                continue;
            }
            let near = if !self.cpu_inst.is_empty() {
                self.near_trunks_cpu(at, 12.0)
            } else {
                self.near_trunks(at, 12.0)
            };
            let clear = near.iter().all(|(p, r, _)| {
                let lim = r + 2.2;
                let (dx, dz) = (p.x - at.x, p.z - at.y);
                dx * dx + dz * dz > lim * lim
            });
            if clear && !near.is_empty() {
                return (at, 0.0);
            }
        }
        (glam::Vec2::ZERO, 0.0)
    }

    // returns stats; optionally copies the picture into `frame_rb`
    fn frame(&self, cam: &Cam, time: f32, frustum: bool, trees: bool, max_dist: f32, readback: bool) -> Stats {
        self.frame_with(cam, time, frustum, trees, max_dist, readback, None)
    }

    fn frame_with(&self, cam: &Cam, time: f32, frustum: bool, trees: bool, max_dist: f32, readback: bool, player: Option<(&creator::Scene, &studio::Studio)>) -> Stats {
        self.frame_with_npcs(cam, time, frustum, trees, max_dist, readback, player, None, 0.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn frame_with_npcs(&self, cam: &Cam, time: f32, frustum: bool, trees: bool, max_dist: f32, readback: bool, player: Option<(&creator::Scene, &studio::Studio)>, mut crowd: Option<&mut npc::NpcManager>, dt: f32) -> Stats {
        view::next_moment();
        // a change to the shape of the world (sea level, mountains, forest cover ...) regenerates the trees and every map
        let wk = self.params.borrow().world_key();
        if *self.world_key.borrow() != wk {
            *self.world_key.borrow_mut() = wk;
            set_world(&self.params.borrow());
            self.rays.stale();
            self.forests.iter().for_each(|f| f.forget());
        }
        self.cloud_way.set(cloud_step(self.cloud_way.get(), time, &self.params.borrow()));
        // the camera as it is given counts from world::org. Everything that is drawn looks things up by places from the middle of the world,
        // and is placed by its way from the camera: cam is now the place as 32 bits can hold it, lo what that leaves out, seen the same place
        // counted as the simulation counts
        let eye = world::to_abs(cam.pos);
        let own = cam.pos;
        let cam = &Cam { pos: eye.as_vec3(), fwd: cam.fwd };
        self.lo.set((eye - cam.pos.as_dvec3()).as_vec3());
        let seen = world::to_local(cam.pos.as_dvec3());
        let g0 = self.gorg.get();
        if (eye.x - g0.x).abs().max((eye.z - g0.y).abs()) > 4000.0 {
            self.gorg.set(world::org_near(glam::DVec2::new(eye.x, eye.z)));
        }
        let scrolled = self.follow_window(cam);
        // (the shadow maps are due when the trees in them have changed)
        if self.scrolls.replace(self.forest().scrolls.get()) != self.forest().scrolls.get() {
            self.dirty.set([true; 3]);
        }
        self.rays.update(&self.around, &self.gpu, &self.forest().inst, cam.pos, self.year.get(), readback || self.halves.still.get());
        self.taa.n.set(self.taa.n.get().wrapping_add(1));
        let gl = self.globals(cam, time, frustum, max_dist);
        let vpt = Mat4::from_cols_array_2d(&gl.vpt_rel);
        self.taa.prev.set(Some((vpt * Mat4::from_translation(self.lo.get()), eye)));
        let q = &self.gpu.queue;
        let d = &self.gpu.device;
        q.write_buffer(&self.g_buf, 0, bytemuck::bytes_of(&gl));
        if let Some(c) = &self.country {
            c.pick(q, cam.pos.as_dvec3());
        }
        if let Some(h) = &self.homes {
            let vp = Mat4::from_cols_array_2d(&gl.vp_rel);
            h.pick(cam.pos.as_dvec3(), vp, 8000.0);
            if let Some(y) = &self.yards { y.pick(cam.pos.as_dvec3(), vp, 2) }
            if let Some(r) = &self.rooms {
                r.prepare(q, h, cam.pos, vp, gl.cam_up[3], self.focus.get().unwrap_or(glam::DVec2::new(cam.pos.x as f64, cam.pos.z as f64)), self.cut.get());
            }
            self.lamps.prepare(q, cam.pos);
        }
        self.update_inf(cam, scrolled);
        q.write_buffer(&self.args, 0, bytemuck::cast_slice(&[4u32, 0, 0, 0]));
        q.write_buffer(&self.bins, 0, &[0u8; 256]);
        let mut na = [0u32; 384];
        for v in 0..VARIANTS {
            na[v * 8] = self.mesh_idx[v];
            na[(16 + v) * 8] = self.mesh_idx[VARIANTS + v];
            na[(32 + v) * 8] = self.mesh_idx[2 * VARIANTS + v];
        }
        // the occlusion test looks at the frame before this one, unless the camera jumped
        let mut pv = [0.0f32; 20];
        let vp_abs = (vpt * Mat4::from_translation(-cam.pos)).to_cols_array_2d();
        if let Some((vp, pos)) = self.prev_cam.get() {
            pv[..16].copy_from_slice(bytemuck::cast_slice(&vp));
            let m = (cam.pos - pos).length();
            pv[16] = m;
            pv[17] = (m < 30.0 && self.occlusion) as u32 as f32;
            pv[18] = (vp == vp_abs) as u32 as f32;
        }
        q.write_buffer(&self.prev_buf, 0, bytemuck::cast_slice(&pv));
        self.prev_cam.set(Some((vp_abs, cam.pos)));
        q.write_buffer(&self.near_args, 0, bytemuck::cast_slice(&na));
        let t0 = Instant::now();
        if trees {
            let mut e = d.create_command_encoder(&Default::default());
            self.prof.mark(&mut e, "start");
            {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("cull"), timestamp_writes: None });
                p.set_bind_group(0, &self.bg_cull, &[]);
                // the block of cells around the camera that holds every tree within the drawing distance (cull_slot)
                let dmax = if gl.far[2] > 0.5 { gl.far[1].min(gl.sun[3]) } else { gl.sun[3] };
                let b = GRID.min((dmax.min(1.0e5) / CELL).ceil() as u32 * 2 + 4);
                let groups = (b * b + 255) / 256;
                p.set_pipeline(&self.pipe_count);
                p.dispatch_workgroups(groups, 1, 1);
                p.set_pipeline(&self.pipe_prefix);
                p.dispatch_workgroups(1, 1, 1);
                p.set_pipeline(&self.pipe_scatter);
                p.dispatch_workgroups(groups, 1, 1);
            }
            self.prof.mark(&mut e, "tree cull");
            q.submit(Some(e.finish()));
            self.settle();
        }
        let cull_ms = t0.elapsed().as_secs_f32() * 1000.0;
        let mut shadow_ms = 0.0;
        // what lies on the ground; from high up none of it is as large as a pixel
        static SHOW_PROPS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let cam_agl = own.y - ground(own.x, own.z).max(0.0);
        let props = self.props.as_ref().filter(|_| cam_agl < 550.0 && self.params.borrow().get("debris") > 0.0 && *SHOW_PROPS.get_or_init(|| std::env::var("NO_PROPS").is_err()));
        if let Some(pr) = props {
            let mut e = d.create_command_encoder(&Default::default());
            let moved = self.moved.borrow();
            let off = world::org();
            let grown: Vec<_> = moved.1.iter().map(|g| { let mut g = g.clone(); g.1 = (g.1.as_dvec3() + glam::DVec3::new(off.x, 0.0, off.y)).as_vec3(); g }).collect();
            pr.sync(q, glam::Vec2::new(cam.pos.x, cam.pos.z), &moved.0, &grown, props::made(self.lgen.get(), self.params.borrow().get("debris")));
            pr.place(&mut e);
            pr.pick(q, &mut e, 0);
            self.prof.mark(&mut e, "debris place + cull");
            q.submit(Some(e.finish()));
        }
        let flora = self.flora.as_ref().filter(|_| cam_agl < 1250.0); // as far as the largest are seen
        if let Some(fl) = flora {
            let mut e = d.create_command_encoder(&Default::default());
            fl.place(q, &mut e);
            self.prof.mark(&mut e, "flora place + cull");
            q.submit(Some(e.finish()));
        }
        if trees && self.shadows && !self.rays.on && gl.sun[1] > -0.01 {
            let ts = Instant::now();
            let dirty = self.dirty.get();
            for a in &self.sargs {
                q.write_buffer(a, 0, bytemuck::cast_slice(&[4u32, 0, 0, 0]));
            }
            let mut e = d.create_command_encoder(&Default::default());
            if let Some(pr) = props {
                for c in (0..2).filter(|&c| dirty[c]) {
                    pr.pick(q, &mut e, c + 1);
                }
            }
            {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("shadow cull"), timestamp_writes: None });
                p.set_pipeline(&self.pipe_scull);
                for c in (0..3).filter(|&c| dirty[c]) {
                    p.set_bind_group(0, &self.bg_scull[c], &[]);
                    p.dispatch_workgroups((self.n_inst.get() + 255) / 256, 1, 1);
                }
            }
            for c in (0..3).filter(|&c| dirty[c]) {
                let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("shadow"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &self.shadow_views[c],
                        depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_pipeline(&self.pipe_shadow);
                p.set_bind_group(0, &self.bg_shadow[c], &[]);
                p.draw_indirect(&self.sargs[c], 0);
                if let (Some(pr), true) = (props, c < 2) {
                    pr.draw(&mut p, c + 1);
                }
                if let Some(h) = &self.homes {
                    h.shade(&mut p, c);
                }
                if let Some(x) = &self.country {
                    x.shade(&mut p, c);
                }
                if let Some(y) = &self.yards { y.shade(&mut p, c) }
            }
            self.prof.mark(&mut e, "shadow cascades");
            q.submit(Some(e.finish()));
            self.settle();
            shadow_ms = ts.elapsed().as_secs_f32() * 1000.0;
            self.dirty.set([false; 3]);
        }
        let mut e = d.create_command_encoder(&Default::default());
        // Update dynamic Player & Hero NPC silhouette proxies in Vulkan TLAS before RT GI, reflections & shadows
        if self.rays.on {
            let mut char_proxies = [[0.0f32; 4]; 8];
            let mut n_chars = 0usize;
            if let Some((sc, _)) = player {
                let hips = sc.world_hips();
                char_proxies[n_chars] = [hips.x, sc.act.ground(), hips.z, sc.world_yaw()];
                n_chars += 1;
            }
            if let Some(mgr) = crowd.as_deref() {
                n_chars = mgr.visible_hero_proxies(own, &mut char_proxies, n_chars);
            }
            let off = world::org();
            for c in &mut char_proxies[..n_chars] {
                (c[0], c[2]) = ((c[0] as f64 + off.x) as f32, (c[2] as f64 + off.y) as f32);
            }
            self.rays.update_characters_into(&self.around, &mut e, &char_proxies[..n_chars]);
        }
        let t1 = Instant::now();
        static RT_SYNC_ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let rt_sync = *RT_SYNC_ON.get_or_init(|| std::env::var("RT_SYNC").is_ok());
        let sync_pass = |e: &mut wgpu::CommandEncoder, label: &str| {
            if rt_sync {
                let ts = Instant::now();
                let old = std::mem::replace(e, d.create_command_encoder(&Default::default()));
                q.submit(Some(old.finish()));
                wait(&self.gpu);
                eprintln!("  [RT_SYNC] {label}: {:.2}ms", ts.elapsed().as_secs_f32() * 1000.0);
            }
        };
        let sun_up = gl.sun[1] > -0.01;
        let (p_grass_on, p_tess, p_fov, p_bounce, p_rt_gi, p_debris, p_refl_scale, p_cloud_cover, p_mist, p_bloom, p_local_exp, p_waves, p_contact) = {
            let prm = self.params.borrow();
            (
                cam_agl < 900.0 && prm.get("grass_density") > 0.001 && prm.get("grass_detail") > 0.0,
                prm.get("tessellation") > 0.5,
                self.fov().to_radians(),
                prm.get("bounce"),
                prm.get("rt_gi"),
                prm.get("debris"),
                prm.get("refl_scale"),
                {
                    let mut now = *prm;
                    self.weather.get().onto(&mut now); // it brings clouds of its own
                    now.get("cloud_cover")
                },
                prm.get("mist"),
                prm.get("bloom"),
                prm.get("local_exposure"),
                prm.get("waves"),
                prm.get("contact_ao"),
            )
        };
        let grass_on = p_grass_on;
        if !sun_up {
            if !self.land_night.get() {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("land light"), timestamp_writes: None });
                p.set_pipeline(&self.pipe_land);
                p.set_bind_group(0, &self.bg_land, &[]);
                p.dispatch_workgroups(64, 64, 1);
                self.land_night.set(true);
                self.land_state.set(None);
            }
        } else {
            self.land_night.set(false);
            let cam_i = [gl.cam_pos[0].floor() as i32, gl.cam_pos[2].floor() as i32];
            let sun_a = [gl.sun[0], gl.sun[1], gl.sun[2]];
            let pgen = self.pgen.get();
            let (u_data, copy_back, next_state) = match self.land_state.get() {
                Some((old_i, old_s, old_g))
                    if old_g == pgen
                        && (Vec3::from_array(sun_a) - Vec3::from_array(old_s)).length_squared() < 1e-8
                        && (cam_i[0] as i64 - old_i[0] as i64).abs() < 512
                        && (cam_i[1] as i64 - old_i[1] as i64).abs() < 512 =>
                {
                    let dx = cam_i[0] - old_i[0];
                    let dy = cam_i[1] - old_i[1];
                    let moved = dx != 0 || dy != 0;
                    ([dx, dy, 1, 0], moved, (if moved { cam_i } else { old_i }, old_s, old_g))
                }
                _ => ([0, 0, 0, 0], true, (cam_i, sun_a, pgen)),
            };
            q.write_buffer(&self.land_u, 0, bytemuck::cast_slice(&u_data));
            {
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("land light"), timestamp_writes: None });
                p.set_pipeline(&self.pipe_land_cs);
                p.set_bind_group(0, &self.bg_land_cs, &[]);
                p.dispatch_workgroups(9, 9, 1);
                p.set_pipeline(&self.pipe_land);
                p.set_bind_group(0, &self.bg_land, &[]);
                p.dispatch_workgroups(64, 64, 1);
            }
            if copy_back {
                e.copy_texture_to_texture(
                    self.land_tex.as_image_copy(),
                    self.land_prev.as_image_copy(),
                    wgpu::Extent3d { width: 512, height: 512, depth_or_array_layers: 1 },
                );
                self.land_state.set(Some(next_state));
            }
        }
        self.prof.mark(&mut e, "land light");
        sync_pass(&mut e, "land light");
        if p_bounce > 0.0 && (!self.rays.on || p_rt_gi > 0.0) {
            self.gi.update(q, &mut e, cam.pos, self.pgen.get());
        } else {
            self.gi.reset();
        }
        self.prof.mark(&mut e, "light volume");
        sync_pass(&mut e, "gi.update");
        self.relief.update(q, &mut e, cam.pos, self.gorg.get(), cam_agl, self.rgen.get());
        sync_pass(&mut e, "relief.update");
        self.site.update(q, &mut e, cam.pos, self.lgen.get());
        self.ocean.update(q, &mut e, time, self.lgen.get(), cam.pos);
        self.prof.mark(&mut e, "caches + sea");
        sync_pass(&mut e, "site + ocean");
        let (surf, shallow) = self.shore.update(&self.gpu, &mut e, cam.pos, time, self.lgen.get(), props, self.touch.get());
        self.prof.mark(&mut e, "surf");
        sync_pass(&mut e, "shore");
        self.tess.pick(q, &mut e, cam.pos, p_tess);
        self.prof.mark(&mut e, "ground patches");
        if rt_sync {
            sync_pass(&mut e, "tess.pick");
        } else {
            // Submit compute pre-passes separately so heavy frame-0 init (RT GI + relief + ocean + land light)
            // never stacks with the main frame pass into a single >2s Windows TDR command buffer.
            q.submit(Some(e.finish()));
            e = d.create_command_encoder(&Default::default());
            // the card may have stood still until this came: that is nobody's work
            self.prof.mark(&mut e, prof::IDLE_GAP);
        }
        if grass_on {
            // vertices per cell: 4 blades of 27, 9 or 3. From high up the grids that do not reach the ground are left out (the slots start
            // with the coarsest)
            let grids = (0..GRASS_L).filter(|&l| 0.0625 * (1u32 << l) as f32 * (GRASS_N / 2) as f32 > cam_agl * 0.95).count() as u32;
            if grids > 0 {
                let lgen = self.lgen.get();
                let v3 = |v: [f32; 4], k: f32| Vec3::new(v[0], v[1], v[2]) * k;
                let view = blades::View { eye: v3(gl.cam_pos, 1.0), fwd: v3(gl.cam_fwd, 1.0), right: v3(gl.cam_right, gl.cam_right[3]), up: v3(gl.cam_up, gl.cam_up[3]), tall: 2.1 * self.params.borrow().get("grass_height") };
                // cells that came into reach
                let (mut fresh, mut have) = (Vec::with_capacity(blades::MOST), self.ggen_state.get());
                for l in blades::all_levels(grids) {
                    let now = blades::base(l, view.eye);
                    blades::entered(l, have[l].filter(|h| h.1 == lgen).map(|h| h.0), now, &mut fresh);
                    have[l] = Some((now, lgen));
                }
                self.ggen_state.set(have);
                // cells that can be in the picture
                let low = view.low(&|x, z| world::land_abs(x, z).0);
                let seen: Vec<_> = blades::all_levels(grids).filter_map(|l| view.patch(l, low)).collect();
                let [fresh_n, seen_n] = [(&fresh, 0), (&seen, 1)].map(|(l, k)| {
                    let (words, groups) = blades::pack(l);
                    q.write_buffer(&self.grass_patch[k], 0, bytemuck::cast_slice(&words));
                    groups
                });
                q.write_buffer(&self.grass_args, 0, bytemuck::cast_slice(&[108u32, 0, 0, 0, 36, 0, 0, 0, 12, 0, 0, 0, 24, 0, 0, 0]));
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("grass cells"), timestamp_writes: None });
                if fresh_n > 0 {
                    p.set_pipeline(&self.pipe_ggen);
                    p.set_bind_group(0, &self.bg_ggen, &[]);
                    p.dispatch_workgroups(fresh_n, 1, 1);
                }
                drop(p);
                self.prof.mark(&mut e, "grass, new cells");
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("grass cull"), timestamp_writes: None });
                p.set_pipeline(&self.pipe_gcull);
                p.set_bind_group(0, &self.bg_gcull, &[]);
                p.dispatch_workgroups(seen_n, 1, 1);
            }
        }
        self.prof.mark(&mut e, "grass, picking");
        sync_pass(&mut e, "grass cells + cull");
        // Prepare Player + Hero NPCs + time-sliced Crowd Impostor atlas bakes before close-range shadows
        let fov_y = p_fov;
        // people stand where the simulation has them: counted from world::org
        let to_rel = Mat4::from_translation(-seen);
        let vp_m = Mat4::from_cols_array_2d(&gl.vp_rel) * to_rel;
        let cam_eye = own;
        let cam_fwd = Vec3::from_slice(&gl.cam_fwd[..3]);
        let cam_right = Vec3::from_slice(&gl.cam_right[..3]);
        let cam_up = Vec3::from_slice(&gl.cam_up[..3]);
        let sun_v = Vec3::from_slice(&gl.sun[..3]);
        let rgb = |v: [f32; 4]| [v[0], v[1], v[2]];
        let bounce = p_bounce;
        let day_views = daylight::Views { up: self.gi.up(), down: self.gi.down(), samp: self.gi.samp(), land: &self.land };
        let player_prep = player.map(|(sc, st)| {
            st.prep_world(sc, &mut e, vp_m, cam_eye, cam_fwd, cam_right, cam_up, fov_y, sun_v, gl.amb_sky[3], time)
        });
        if let (Some((sc, st)), Some(mgr)) = (player, crowd.as_deref_mut()) {
            if let Some(i) = st.impostors.borrow_mut().as_mut() {
                i.shade_from(&self.near.sun, &self.near.ub);
            }
            mgr.prepare_impostor_frame(
                st,
                &mut e,
                vp_m,
                cam_eye,
                cam_right,
                cam_up,
                sun_v,
                rgb(gl.sun_rad),
                rgb(gl.amb_sky),
                rgb(gl.amb_gnd),
                bounce,
                self.rays.on,
                p_rt_gi,
                sc.act.ground(),
                time,
                dt,
                Some(&day_views),
            );
        }
        let hero_npcs: Vec<(&creator::Scene, &studio::CharGpu)> = crowd
            .as_deref()
            .map(|mgr| mgr.visible_heroes(own))
            .unwrap_or_default();
        let npc_preps: Vec<studio::WorldPrep> = match player {
            Some((_, st)) => hero_npcs
                .iter()
                .map(|(ns, cg)| st.prep_extra(cg, ns, &mut e, vp_m, cam_eye, cam_fwd, cam_right, cam_up, fov_y, sun_v, gl.amb_sky[3], time))
                .collect(),
            None => Vec::new(),
        };
        if let Some(b) = self.birds.borrow_mut().as_mut() {
            b.prepare(q, &Cam { pos: own, fwd: cam.fwd }, seen);
            b.flock(q, &mut e, seen);
        }
        // Of those near by, whose picture is drawn at all, and who is on a map of the sun (as far as an arm reaches from the hips, and more):
        // each of them has a shadow map of their own to fill, and is drawn once more into every map
        const REACH: f32 = 2.0;
        let (tan, wide) = ((fov_y * 0.5).tan(), self.w as f32 / self.h as f32);
        let in_view = |at: Vec3| {
            let (d, r) = (at - own, REACH);
            let (z, x, y) = (d.dot(cam_fwd), d.dot(cam_right.normalize()).abs(), d.dot(cam_up.normalize()).abs());
            z > -r && x < z.max(0.0) * tan * wide + r * (1.0 + tan * wide) && y < z.max(0.0) * tan + r * (1.0 + tan)
        };
        let heroes: Vec<_> = hero_npcs.iter().zip(&npc_preps).map(|((ns, cg), np)| (*ns, *cg, np)).collect();
        let shown: Vec<_> = heroes.iter().copied().filter(|h| in_view(h.0.world_hips())).collect();
        self.prof.mark(&mut e, "people, getting ready");
        // sun shadows and hidden sky at close range (world-only first so world shadow seeding never self-shadows characters)
        static SHOW_NEAR: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        static SHOW_FAR: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        static SHOW_INF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let near_res = if self.shadows && cam_agl < 120.0 && *SHOW_NEAR.get_or_init(|| std::env::var("NO_NEAR").is_err()) {
            let built = |e: &mut wgpu::CommandEncoder, map: &wgpu::TextureView, k: usize, m: Mat4| {
                let m = m * to_rel.inverse();
                self.country.iter().for_each(|c| c.cast(q, e, map, k, m));
                self.homes.iter().for_each(|h| {
                    h.cast(q, e, map, k, m);
                    // (the wide map is too coarse to show the wind, near.rs)
                    if k == 1 { h.cast_streets(q, e, map, k, m) }
                });
            };
            Some(self.near.draw(q, &mut e, &self.casters, &near::Scene {
                cam, sun: self.sun.get().normalize(), gen: self.pgen.get(), debris: p_debris, fresh: self.force_shadow.get(), always: self.birds.borrow().as_ref().is_some_and(|b| b.low) || crowd.as_deref().is_some_and(|m| m.shadow_turn()), built: &built, trees, props, flora, land: &self.tess, grass: grass_on.then_some(&self.grass_args),
            }))
        } else {
            self.near.off(q);
            None
        };
        if let (Some((wide, mats)), Some(b)) = (near_res.filter(|_| sun_up), self.birds.borrow().as_ref()) {
            if b.low {
                b.cast(q, &mut e, self.near.sun_layer(0), 0, mats[0] * to_rel.inverse());
                if wide {
                    b.cast(q, &mut e, self.near.sun_layer(1), 1, mats[1] * to_rel.inverse());
                }
            }
        }
        if let (Some((wide, mats)), Some(h)) = (near_res.filter(|_| sun_up), &self.homes) {
            h.cast_streets(q, &mut e, self.near.sun_layer(0), 0, mats[0] * to_rel.inverse());
            if let Some(y) = &self.yards {
                y.cast(q, &mut e, self.near.sun_layer(0), 0, mats[0] * to_rel.inverse());
            }
            if let Some(r) = &self.rooms {
                r.cast(q, &mut e, self.near.sun_layer(0), 0, mats[0] * to_rel.inverse());
                if wide {
                    r.cast(q, &mut e, self.near.sun_layer(1), 1, mats[1] * to_rel.inverse());
                }
            }
        }
        self.prof.mark(&mut e, "close range shadows");
        let mut seeded_world_shadow = false;
        if let (Some((sc, st)), Some(prep)) = (player, player_prep.as_ref()) {
            let (near_on, near_m0) = match near_res {
                Some((_, mats)) if sun_up => (true, mats[0]),
                _ => (false, Mat4::IDENTITY),
            };
            let casc_m0 = { let o = world::org(); Mat4::from_cols_array_2d(&gl.sm[0]) * Mat4::from_translation(Vec3::new(o.x as f32, 0.0, o.y as f32)) };
            let casc_r0 = 2.0 * zr_of(gl.sm_r[0]);
            let near_r0 = 2.0 * (18.0 * 1.6 + 10.0);
            if self.shadows {
                let casc_on = !self.rays.on && sun_up;
                if near_on || casc_on {
                    seeded_world_shadow = st.seed_world_shadow(&mut e, prep, &self.near.sun, near_m0, near_r0, &self.shadow_all, casc_m0, casc_r0, near_on, casc_on);
                    for (_, cg, np) in &shown {
                        st.seed_extra_shadow(cg, &mut e, np, &self.near.sun, near_m0, near_r0, &self.shadow_all, casc_m0, casc_r0, near_on, casc_on);
                    }
                }
            }
            if let Some((wide, mats)) = near_res.filter(|_| sun_up) {
                st.cast_world_shadow(sc, &mut e, prep, self.near.sun_layer(0), 0, mats[0]);
                if wide {
                    st.cast_world_shadow(sc, &mut e, prep, self.near.sun_layer(1), 1, mats[1]);
                }
                let on_map = |at: Vec3, k: usize| mats[k].project_point3(at).truncate().abs().max_element() < 1.0 + REACH / near::R[k];
                for (ns, cg, np) in &heroes {
                    for k in (0..=wide as usize).filter(|k| on_map(ns.world_hips(), *k)) {
                        st.cast_extra_shadow(cg, ns, &mut e, np, self.near.sun_layer(k), k, mats[k]);
                    }
                }
                // ONE instanced draw call casts alpha-tested shadows for ALL 90-100 crowd impostors!
                st.cast_impostor_shadow(&mut e, self.near.sun_layer(0), 0, mats[0]);
                if wide {
                    st.cast_impostor_shadow(&mut e, self.near.sun_layer(1), 1, mats[1]);
                }
            }
        }
        self.prof.mark(&mut e, "people's shadows");
        if let (Some(pr), true) = (props, surf) {
            pr.shore_under(&mut e, &self.under[0], &self.under[1]);
            self.prof.mark(&mut e, "under water");
        }
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("terrain depth"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.pre_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.tess.depth(&mut p);
        }
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("terrain tile max"), timestamp_writes: None });
            p.set_pipeline(&self.pipe_tilemax);
            p.set_bind_group(0, &self.bg_tilemax, &[]);
            p.dispatch_workgroups(self.rw.div_ceil(8), self.rh.div_ceil(8), 1);
        }
        self.prof.mark(&mut e, "ground depth");
        sync_pass(&mut e, "ground depth");
        if let Some(rr) = &self.rt_refl {
            let half_res = p_refl_scale <= 0.75;
            rr.dispatch(&mut e, half_res);
            self.prof.mark(&mut e, "rt reflections");
            sync_pass(&mut e, "rt reflections");
        }
        if let Some(rs) = &self.rt_sun {
            rs.dispatch(&mut e);
            self.prof.mark(&mut e, "sun on the ground");
            sync_pass(&mut e, "sun on the ground");
        }
        if rt_sync {
            let sub = |label: &str, clear: bool, resolve: bool, f: &mut dyn FnMut(&mut wgpu::RenderPass)| {
                let mut enc = d.create_command_encoder(&Default::default());
                {
                    let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(label),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &self.msaa,
                            depth_slice: None,
                            resolve_target: resolve.then_some(&self.hdr_view),
                            ops: wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &self.depth,
                            depth_ops: Some(wgpu::Operations { load: if clear { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    f(&mut p);
                }
                let ts = Instant::now();
                q.submit(Some(enc.finish()));
                wait(&self.gpu);
                eprintln!("    [RT_SYNC sub] {label}: {:.2}ms", ts.elapsed().as_secs_f32() * 1000.0);
            };
            if trees {
                sub("tree meshes", true, false, &mut |p| {
                    for (pipe, bgs) in [(&self.pipe_mesh_pre, &self.bg_mesh_pre), (&self.pipe_mesh, &self.bg_mesh)] {
                        p.set_pipeline(pipe);
                        for i in 0..3 * VARIANTS {
                            let slot = i / VARIANTS * 16 + i % VARIANTS;
                            p.set_bind_group(0, &bgs[i], &[]);
                            p.set_vertex_buffer(0, self.mesh_vb[i].slice(..));
                            p.set_index_buffer(self.mesh_ib[i].slice(..), wgpu::IndexFormat::Uint32);
                            p.draw_indexed_indirect(&self.near_args, (slot * 32) as u64);
                        }
                    }
                });
                sub("tree impostors", false, false, &mut |p| {
                    p.set_pipeline(&self.pipe_tree);
                    p.set_bind_group(0, &self.bg_tree, &[]);
                    p.draw_indirect(&self.args, 0);
                });
            }
            if let Some(h) = &self.homes {
                sub("homes", !trees, false, &mut |p| { h.draw(p); if let Some(r) = &self.rooms { r.draw(p) } h.glass(p); if let Some(y) = &self.yards { y.draw(p) } });
            }
            if let Some(x) = &self.country {
                sub("country", !trees && self.homes.is_none(), false, &mut |p| x.draw(p));
            }
            if let Some(pr) = props {
                sub("debris", !trees && self.homes.is_none(), false, &mut |p| pr.draw(p, 0));
            }
            if let Some(fl) = flora {
                sub("flora", false, false, &mut |p| fl.draw(p, 2));
            }
            if grass_on {
                sub("grass", !trees && props.is_none(), false, &mut |p| {
                    p.set_pipeline(&self.pipe_grass);
                    for i in 0..3 {
                        p.set_bind_group(0, &self.bg_grass[i], &[]);
                        p.draw_indirect(&self.grass_args, i as u64 * 16);
                    }
                    p.set_pipeline(&self.pipe_petal);
                    p.set_bind_group(0, &self.bg_grass[3], &[]);
                    p.draw_indirect(&self.grass_args, 48);
                });
            }
            sub("ground", !trees && props.is_none() && !grass_on, false, &mut |p| {
                p.set_pipeline(&self.pipe_terrain[shallow as usize]);
                let refl_slot = self.rt_refl.as_ref().map_or(0, |rr| rr.cur_idx());
                p.set_bind_group(0, &self.bg_terrain[refl_slot][shallow as usize], &[]);
                p.draw(0..4, 0..self.rw.div_ceil(8) * self.rh.div_ceil(8));
                p.set_pipeline(&self.pipe_plain);
                p.set_bind_group(0, &self.bg_plain[refl_slot], &[]);
                p.draw(0..4, 0..self.rw.div_ceil(8) * self.rh.div_ceil(8));
                self.shore.spray(p);
            });
            if trees && self.far_params()[2] > 0.5 && *SHOW_FAR.get_or_init(|| std::env::var("FAR_NODRAW").is_err()) {
                sub("far", false, false, &mut |p| {
                    p.set_pipeline(&self.pipe_far);
                    p.set_bind_group(0, &self.bg_far, &[]);
                    p.draw(0..3, 0..1);
                });
                if *SHOW_INF.get_or_init(|| std::env::var("INF").map(|s| s != "0").unwrap_or(true)) {
                    sub("finf", false, false, &mut |p| {
                        p.set_pipeline(&self.pipe_finf);
                        p.set_bind_group(0, &self.bg_finf, &[]);
                        p.draw(0..3, 0..1);
                    });
                }
            }
            sub("sky", false, true, &mut |p| {
                p.set_pipeline(&self.pipe_sky);
                p.set_bind_group(0, &self.bg_sky, &[]);
                p.draw(0..3, 0..1);
            });
        } else {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.msaa,
                    depth_slice: None,
                    resolve_target: Some(&self.hdr_view),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // nearest things first: the ground shader is the expensive one and must not run under trees and grass
            if trees {
                for (pipe, bgs) in [(&self.pipe_mesh_pre, &self.bg_mesh_pre), (&self.pipe_mesh, &self.bg_mesh)] {
                    p.set_pipeline(pipe);
                    for i in 0..3 * VARIANTS {
                        let slot = i / VARIANTS * 16 + i % VARIANTS;
                        p.set_bind_group(0, &bgs[i], &[]);
                        p.set_vertex_buffer(0, self.mesh_vb[i].slice(..));
                        p.set_index_buffer(self.mesh_ib[i].slice(..), wgpu::IndexFormat::Uint32);
                        p.draw_indexed_indirect(&self.near_args, (slot * 32) as u64);
                    }
                }
                self.prof.mark_in(&mut p, "tree meshes");
                p.set_pipeline(&self.pipe_tree);
                p.set_bind_group(0, &self.bg_tree, &[]);
                p.draw_indirect(&self.args, 0);
                self.prof.mark_in(&mut p, "tree impostors");
            }
            if let Some(h) = &self.homes {
                h.draw(&mut p);
                if let Some(r) = &self.rooms { r.draw(&mut p) }
                self.prof.mark_in(&mut p, "houses");
                if let Some(y) = &self.yards { y.draw(&mut p) }
                self.prof.mark_in(&mut p, "yards");
            }
            if let Some(x) = &self.country {
                x.draw(&mut p);
                self.prof.mark_in(&mut p, "fields");
            }
            if let Some(pr) = props {
                pr.draw(&mut p, 0);
                self.prof.mark_in(&mut p, "debris");
            }
            if let Some(fl) = flora {
                fl.draw(&mut p, 2);
                self.prof.mark_in(&mut p, "flora");
            }
            if let Some(b) = self.birds.borrow().as_ref() {
                b.draw(&mut p);
            }
            // grass blades around the camera; none when flying high, where a blade is far smaller than a pixel
            if grass_on {
                p.set_pipeline(&self.pipe_grass);
                for i in 0..3 {
                    p.set_bind_group(0, &self.bg_grass[i], &[]);
                    p.draw_indirect(&self.grass_args, i as u64 * 16);
                }
                p.set_pipeline(&self.pipe_petal);
                p.set_bind_group(0, &self.bg_grass[3], &[]);
                p.draw_indirect(&self.grass_args, 48);
            }
            self.prof.mark_in(&mut p, "grass");
            // plain ground first, with the small program: most of what is close
            let refl_slot = self.rt_refl.as_ref().map_or(0, |rr| rr.cur_idx());
            let tiles = 0..self.rw.div_ceil(8) * self.rh.div_ceil(8);
            p.set_pipeline(&self.pipe_plain);
            p.set_bind_group(0, &self.bg_plain[refl_slot], &[]);
            p.draw(0..4, tiles.clone());
            p.set_pipeline(&self.pipe_terrain[shallow as usize]);
            p.set_bind_group(0, &self.bg_terrain[refl_slot][shallow as usize], &[]);
            p.draw(0..4, tiles);
            self.prof.mark_in(&mut p, "ground");
            self.shore.spray(&mut p);
            if trees && self.far_params()[2] > 0.5 && *SHOW_FAR.get_or_init(|| std::env::var("FAR_NODRAW").is_err()) {
                p.set_pipeline(&self.pipe_far);
                p.set_bind_group(0, &self.bg_far, &[]);
                p.draw(0..3, 0..1);
                if *SHOW_INF.get_or_init(|| std::env::var("INF").map(|s| s != "0").unwrap_or(true)) {
                    p.set_pipeline(&self.pipe_finf);
                    p.set_bind_group(0, &self.bg_finf, &[]);
                    p.draw(0..3, 0..1);
                }
            }
            self.prof.mark_in(&mut p, "far forest marches");
            // Sky drawn after opaque geometry so Early-Z Equal 0.0 skips sky_air(12) on all occluded samples
            p.set_pipeline(&self.pipe_sky);
            p.set_bind_group(0, &self.bg_sky, &[]);
            p.draw(0..3, 0..1);
            if let Some(h) = &self.homes { h.clear(&mut p) }
            self.prof.mark_in(&mut p, "sky");
        }
        // Volumetric clouds post-resolve: reads MSAA depth to skip all occluded pixels without frag_depth writes
        if p_cloud_cover > 0.001 {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("volumetric clouds"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(&self.pipe_cloud);
            p.set_bind_group(0, &self.bg_cloud, &[]);
            p.draw(0..3, 0..1);
        }
        self.prof.mark(&mut e, "clouds + resolve");
        sync_pass(&mut e, "frame (sky+trees+ground+clouds)");
        if let (Some((sc, st)), Some(prep)) = (player, player_prep.as_ref()) {
            let rt_gi = p_rt_gi;
            let day = daylight::Day::new(rgb(gl.sun_rad), rgb(gl.amb_sky), rgb(gl.amb_gnd), bounce, seen, sc.act.ground(), time, self.taa.n.get(), self.rays.on, rt_gi);
            st.daylight(day, &day_views);
            let extras: Vec<(&creator::Scene, &studio::CharGpu, &studio::WorldPrep)> = shown
                .iter()
                .map(|(ns, cg, np)| {
                    let nday = daylight::Day::new(rgb(gl.sun_rad), rgb(gl.amb_sky), rgb(gl.amb_gnd), bounce, seen, ns.act.ground(), time, self.taa.n.get(), self.rays.on, rt_gi);
                    st.daylight_extra(cg, nday, &day_views);
                    (*ns, *cg, *np)
                })
                .collect();
            st.draw_world_color_all(sc, prep, &extras, &mut e, &self.depth, &self.hdr_view, seeded_world_shadow);
            let of = |m: &[[f32; 4]; 4]| (Mat4::from_cols_array_2d(m) * to_rel).to_cols_array_2d();
            let look = trail::Look { draw: of(&gl.vp_rel), now: of(&gl.vpt_rel), was: of(&gl.prev_rel), eye: [own.x, own.y, own.z, gl.cam_pos[3]], right: gl.cam_right, up: gl.cam_up, fwd: gl.cam_fwd };
            if self.taa.no_move.get() {
                self.taa.no_trail(&mut e);
            } else {
                self.taa.trail_dirty.set(true);
                st.trail_world_all(sc, prep, &extras, &mut e, &look, &self.depth, &self.taa.trail);
            }
            self.prof.mark(&mut e, "player");
        } else {
            self.taa.no_trail(&mut e);
        }
        if self.taa.on && !self.taa.no_move.get() {
            if let Some(b) = self.birds.borrow().as_ref() {
                b.trail(&mut e, &self.taa.trail);
            }
            if let Some(h) = &self.homes { h.trail(d, &mut e, &self.depth, &self.taa.trail) }
        }
        self.lamps.draw(d, &mut e, &self.depth, &self.hdr_view);
        // smoke, leaves, insects, breath and dust over the scene
        let eye3 = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
        let wind = self.params.borrow().get("wind");
        let tops = self.canopy.tops.borrow();
        self.motes.draw(&self.gpu, &mut e, &self.depth, &self.hdr_view, &motes::View { crown: &|x, z| tops.top(x, z), time, day: gl.year[0], eye: eye3(gl.cam_pos), vp: Mat4::from_cols_array_2d(&gl.vp_rel), fwd: eye3(gl.cam_fwd), rain: self.weather.get().rain, wind, sun: self.sun.get().normalize(), sun_rad: eye3(gl.sun_rad), amb: eye3(gl.amb_sky), exposure: gl.amb_sky[3], cut: gl.cut });
        self.prof.mark(&mut e, "small life");
        // Underwater optical shader & split half-above / half-below meniscus waterline pass
        let uw_on = self.underwater.draw(q, &mut e, cam.pos, p_waves);
        self.prof.mark(&mut e, "underwater + meniscus");
        sync_pass(&mut e, "underwater");
        // bloom: halve six times, then add each level back into the one above
        let pass = |e: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipe: &wgpu::RenderPipeline, bg: &wgpu::BindGroup, load: wgpu::LoadOp<wgpu::Color>| {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, bg, &[]);
            p.draw(0..3, 0..1);
        };
        // the occlusion map for the next frame's cull
        if self.occlusion {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("occlusion map"), timestamp_writes: None });
            let (tx, ty) = (self.rw.div_ceil(8), self.rh.div_ceil(8));
            p.set_pipeline(&self.pipe_hiz[0]);
            p.set_bind_group(0, &self.bg_hiz[0], &[]);
            p.dispatch_workgroups(tx, ty, 1);
            p.set_pipeline(&self.pipe_hiz[1]);
            p.set_bind_group(0, &self.bg_hiz[1], &[]);
            p.dispatch_workgroups(tx.div_ceil(8), ty.div_ceil(8), 1);
        }
        // contact shadows, with rays on as well (ssao.wgsl). The slider at 0 leaves the passes out, so that what they cost can be measured
        if p_contact > 0.0 {
            pass(&mut e, &self.ao_views[0], &self.pipe_ao, &self.bg_ao, wgpu::LoadOp::Clear(wgpu::Color::WHITE));
            pass(&mut e, &self.ao_views[1], &self.pipe_aoblur, &self.bg_aoblur, wgpu::LoadOp::Clear(wgpu::Color::WHITE));
        }
        self.prof.mark(&mut e, "occlusion map + AO");
        sync_pass(&mut e, "hiz + ao");
        if p_mist > 0.0 {
            let (bed, wl) = world::land(own.x, own.z);
            if bed < wl && cam.pos.y < wl - 0.5 {
                if !self.mist_zero.get() {
                    let _ = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("mist clear"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &self.mist_views[1],
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    self.mist_zero.set(true);
                }
            } else {
                self.mist_zero.set(false);
                pass(&mut e, &self.mist_views[0], &self.pipe_mist, &self.bg_mist, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
                let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("mist blur"), timestamp_writes: None });
                p.set_pipeline(&self.pipe_mistblur);
                p.set_bind_group(0, &self.bg_mistblur, &[]);
                p.dispatch_workgroups(self.rw.div_ceil(8), self.rh.div_ceil(8), 1);
            }
        }
        self.prof.mark(&mut e, "mist and light shafts");
        sync_pass(&mut e, "mist");
        if p_bloom > 0.001 || p_local_exp > 0.001 {
            let nb = self.bloom_views.len();
            for i in 0..nb {
                let bg = if i == 0 && !uw_on { &self.bg_bloom_hdr } else { &self.bg_bloom[i] };
                pass(&mut e, &self.bloom_views[i], &self.pipe_down, bg, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
            }
            for i in (1..nb).rev() {
                pass(&mut e, &self.bloom_views[i - 1], &self.pipe_up, &self.bg_bloom_up[i], wgpu::LoadOp::Load);
            }
        }
        if self.weather.get().rain >= 0.01 {
            self.rain.keep_out(q, glam::DVec2::new(eye.x, eye.z));
        }
        if self.taa.on {
            match &self.taa.fsr {
                Some(f) if f.on.get() => e = f.draw(e, uw_on, gl.jit, 2.0 * gl.cam_up[3].atan()),
                _ => self.taa.draw(&mut e, uw_on),
            }
            self.prof.mark(&mut e, "rebuild over time");
            // no drops fall past eyes that are under water
            let (bed, wl) = world::land(own.x, own.z);
            let rain = if bed < wl && own.y < wl { 0.0 } else { self.weather.get().rain };
            self.rain.draw(&mut e, self.taa.out(self.taa.n.get()), rain);
        }
        let post_bg_use = if self.taa.on {
            &self.bg_post_taa[self.taa.which(self.taa.n.get())]
        } else if uw_on {
            &self.bg_post
        } else {
            &self.bg_post_hdr
        };
        pass(&mut e, &self.post_view, &self.pipe_post, post_bg_use, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        self.prof.mark(&mut e, "bloom + post");
        if !view::last() {
            q.submit(Some(e.finish()));
            return Stats { shadow_ms, cull_ms, draw_ms: t1.elapsed().as_secs_f32() * 1000.0, visible: 0 };
        }
        self.prof.end(&mut e);
        if self.live.get() {
            return self.go(e);
        }
        e.copy_buffer_to_buffer(&self.args, 0, &self.args_rb, 0, 16);
        q.submit(Some(e.finish()));
        wait(&self.gpu);
        self.prof.collect(&self.gpu);
        let draw_ms = t1.elapsed().as_secs_f32() * 1000.0;
        let visible = read_u32s(&self.gpu, &self.args_rb, 4)[1];
        if readback {
            self.read_back();
        }
        Stats { shadow_ms, cull_ms, draw_ms, visible }
    }
    fn read_back(&self) {
        let mut e = self.gpu.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            self.resolve.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.frame_rb,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.bpr), rows_per_image: Some(self.h) },
            },
            wgpu::Extent3d { width: self.w, height: self.h, depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit(Some(e.finish()));
    }

    // between the parts of a frame that are timed one by one
    fn settle(&self) {
        if !self.live.get() && !self.prof.on.get() {
            wait(&self.gpu);
        }
    }
    // hands a live frame to the GPU and waits only for the one before it, so at most two are under way
    fn go(&self, mut e: wgpu::CommandEncoder) -> Stats {
        use std::sync::atomic::Ordering::SeqCst;
        let read = !self.seen_busy.get();
        if read {
            e.copy_buffer_to_buffer(&self.args, 0, &self.args_rb, 0, 16);
        }
        let now = self.gpu.queue.submit(Some(e.finish()));
        if read {
            self.seen_busy.set(true);
            self.seen_done.store(false, SeqCst);
            let done = self.seen_done.clone();
            self.args_rb.slice(..).map_async(wgpu::MapMode::Read, move |r| done.store(r.is_ok(), SeqCst));
        }
        self.prof.submitted();
        let waiting = Instant::now();
        if let Some(before) = self.last.replace(Some(now)) {
            let _ = self.gpu.device.poll(wgpu::PollType::Wait { submission_index: Some(before), timeout: None });
        }
        self.prof.waited.set(waiting.elapsed().as_secs_f32() * 1000.0);
        if self.seen_busy.get() && self.seen_done.load(SeqCst) {
            self.seen.set(bytemuck::cast_slice::<u8, u32>(&self.args_rb.slice(..).get_mapped_range().unwrap())[1]);
            self.args_rb.unmap();
            self.seen_busy.set(false);
        }
        Stats { shadow_ms: 0.0, cull_ms: 0.0, draw_ms: 0.0, visible: self.seen.get() }
    }
    // back to frames one by one
    pub fn set_live(&self, on: bool) {
        wait(&self.gpu);
        if self.seen_busy.replace(false) {
            self.args_rb.unmap();
        }
        *self.last.borrow_mut() = None;
        self.live.set(on);
    }

    fn frame_pixels(&self) -> Vec<u8> {
        self.frame_rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&self.gpu);
        let mut out = Vec::with_capacity((self.w * self.h * 4) as usize);
        {
            let m = self.frame_rb.slice(..).get_mapped_range().unwrap();
            for y in 0..self.h as usize {
                let o = y * self.bpr as usize;
                out.extend_from_slice(&m[o..o + self.w as usize * 4]);
            }
        }
        self.frame_rb.unmap();
        out
    }
}

fn mk_tex_fmt(d: &wgpu::Device, fmt: wgpu::TextureFormat, label: &str) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: VARIANTS as u32 },
        mip_level_count: MIPS as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
// The ground shader as the two far passes use it: without the light volume, which never reaches that far. Leaving the lookup in makes the
// infinite march (finf.wgsl) hang the GPU on AMD (device lost), even though it would never be taken there.
const GRASS_N: u32 = 320; // cells per side of a grass grid, and how many grids: GN and GL in sward.wgsl
const GRASS_L: u32 = 7;
const GRASS_SLOTS: u64 = (GRASS_N * GRASS_N * GRASS_L) as u64;
// the ground and the grass on it, for every shader that has to know them
// the ground, the grass over it, and the reading of the land cache
const GROUND: &str = concat!(include_str!("ground.wgsl"), "\n", include_str!("sward.wgsl"), "\n", include_str!("siteread.wgsl"), "\n", include_str!("searead.wgsl"), "\n", include_str!("shoreread.wgsl"));
// for the shaders that fill the caches, or have no use for them: the same without the land cache
const NO_SITE: &str = "fn th(p: vec2<f32>) -> f32 { return terrain_g(p); }\nfn land_c(p: vec2<f32>) -> f32 { return land_h(p); }\nfn site_at(xz: vec2<f32>, seed: f32) -> Site { var st: Site; st.ok = false; st.mixed = false; return st; }\n";
// and without the simulated sea: still water
const NO_SEA: &str = "fn sea_gust(xz: vec2<f32>) -> f32 { return 1.0; }\nfn sea_shift(xz: vec2<f32>, amp: vec3<f32>, step: f32) -> vec3<f32> { return vec3<f32>(0.0); }\nfn sea_surf(xz: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, amp: vec3<f32>) -> vec4<f32> { return vec4<f32>(0.0); }\nfn sea_swash(xz: vec2<f32>) -> f32 { return 0.0; }\n\nfn surf_h(xz: vec2<f32>, depth: f32) -> vec2<f32> { return vec2<f32>(0.0); }\nfn sea_surf_break(xz: vec2<f32>, depth: f32) -> vec3<f32> { return vec3<f32>(0.0); }\nfn sea_rise(xz: vec2<f32>, h: f32) -> f32 { return 0.0; }";
// the surf around the camera is never seen by the far passes
const NO_SHORE: &str = "fn sea_hand(p: vec2<f32>, depth: f32) -> f32 { return 1.0; } fn shore_grad(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(0.0); }\nstruct Shore { k: f32, y: f32, h: f32, foam: f32, wet: f32, air: f32 }\nfn shore_at(p: vec2<f32>) -> Shore { return Shore(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); }\nfn shore_smooth(p: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }\nfn sea_level(p: vec2<f32>, h: f32) -> f32 { return sea_rise(p, h); }\nfn shore_flow(p: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }\nfn caustic(q: vec2<f32>, depth: f32, fp: f32) -> vec3<f32> { return vec3<f32>(1.0); }\nfn shore_under(px: vec2<f32>) -> vec4<f32> { return vec4<f32>(0.0); }\nfn shore_sun(p: vec3<f32>) -> f32 { return 1.0; }\n";
// The ground is drawn up to 8.6 km away, the land cache ends at 7.8: beyond it the ground reads the height map of the window, with a point
// every 4.5 m. Nothing else may use this: what makes the cache, the mesh or the grass needs the land itself
const GROUND_OUT: [(&str, &str); 2] = [
    ("fn th_out(p: vec2<f32>) -> f32 { return terrain_g(p); }", "fn th_out(p: vec2<f32>) -> f32 { let k = f32(HM / 2u) * TS - 3.0 * TS; return hmap_h(clamp(p, g.win.xy - k, g.win.xy + k)); }"),
    ("fn land_out(p: vec2<f32>) -> f32 { return terrain_h(p); }", "fn land_out(p: vec2<f32>) -> f32 { let c = vec2<i32>(floor(p / LW_D - 0.5)); let lk = max(max(lw_lake(c), lw_lake(c + vec2<i32>(1, 0))), max(lw_lake(c + vec2<i32>(0, 1)), lw_lake(c + vec2<i32>(1, 1)))); water_y = select(0.0, lk, lk > 0.5); above_w = 1.0e4; fresh = 0.0; riv_q = vec4<f32>(0.0); riv_fall = 0.0; return th_out(p); }"),
];
// The program for plain ground: the same text without the lines between `//<all` and `//>`, and with those that stand behind `//+`.
// tilemax.wgsl hands it only tiles where what is cut out would not have shown
fn plain_text() -> String {
    let s = ground_text(false).replace("\r\n", "\n");
    let (mut o, mut out) = (String::with_capacity(s.len()), false);
    for l in s.lines() {
        match l.trim() {
            "//<all" => {
                assert!(!out, "a cut within a cut");
                out = true;
            }
            "//>" => {
                assert!(out, "the end of a cut that never began");
                out = false;
            }
            t if !out => {
                o.push_str(t.strip_prefix("//+").unwrap_or(l));
                o.push('\n');
            }
            _ => {}
        }
    }
    assert!(!out, "a cut without an end");
    o
}
// what plain ground asks for (with and without rays); programs_are_sound holds this against the program itself
const PLAIN_USES: [&[u32]; 2] = [
    &[0, 1, 8, 9, 33, 34, 35, 39, 46, 47, 52, 53, 54, 74, 75, 89, 90, 91, 94, 130, 131, 132, 133, 134, 135, 136, 137, 192, 194, 195, 196, 199],
    &[0, 1, 9, 33, 34, 35, 39, 46, 47, 52, 53, 54, 74, 75, 89, 90, 91, 94, 130, 131, 132, 133, 134, 135, 136, 137, 139, 192, 194, 195, 196, 199],
];
// the text of the ground for the two programs that draw it; shore: with the surf around the camera
fn ground_text(shore: bool) -> String {
    let mut s = if shore {
        GROUND.to_string()
    } else {
        format!("{}{}", &GROUND[..GROUND.find("// ---- SHORE READ").unwrap()], NO_SHORE).replace("vec2<f32>(textureDimensions(under_d))", "vec2<f32>(1.0)")
    };
    for (a, b) in GROUND_OUT {
        assert!(s.contains(a), "{a}");
        s = s.replace(a, b);
    }
    // the sun's rays of every pixel are followed before (rt_sun.wgsl)
    assert!(s.matches(", frag_px)").count() == 2 && s.matches("sun_vis(").count() == 2, "the ground asks for the sun in another way");
    let s = s.replace("sun_vis(", "ground_sun(").replace(", frag_px)", ", frag_px, frag_z)");
    format!("{}\n{}\n{}", gexp(&s), include_str!("treesnear.wgsl"), include_str!("terrain.wgsl"))
}
fn gexp(s: &str) -> String {
    let mut s = s.to_string();
    let on = |k: &str| std::env::var("GEXP").is_ok_and(|e| e.split(',').any(|x| x == k));
    let mut put = |a: &str, b: &str| {
        assert!(s.contains(a), "{}", a);
        s = s.replace(a, b);
    };
    if on("m4") {
        put("var m = max(m0, 2);", "var m = 4;");
    }
    if on("tf") {
        put("mix(0.06, 0.20, clamp(spom_amp, 0.0, 1.0))", "0.06");
    }
    if on("rock") {
        put("if (dist < ROCK_FAR && dot(geo_n, geo_n) > 0.5) {", "if (dist < ROCK_FAR && dot(geo_n, geo_n) > 0.5 && max(slope, 1.0 - geo_n.y) > 0.08) {");
    }
    if on("flat") {
        put("smoothstep(170.0, 250.0, dist)), st.ok)", "smoothstep(170.0, 250.0, dist)), false)");
    }
    s
}
// the ground without the surf; site, sea: whether it reads the land cache and the simulated sea
fn ground_reading(site: bool, sea: bool) -> String {
    let (a, b) = (GROUND.find("// ---- SITE READ").unwrap(), GROUND.find("// ---- SEA READ").unwrap());
    let c = GROUND.find("// ---- SHORE READ").unwrap();
    format!("{}{}{}\n{}", &GROUND[..a], if site { &GROUND[a..b] } else { NO_SITE }, if sea { &GROUND[b..c] } else { NO_SEA }, NO_SHORE)
        .replace("vec2<f32>(textureDimensions(under_d))", "vec2<f32>(1.0)")
}
fn far_ground() -> String {
    far_ground_with(false, false)
}
// site, sea: whether the shader reads the land cache and the simulated sea (then its bind group needs Site::entries, Ocean::entries)
fn far_ground_with(site: bool, sea: bool) -> String {
    let s = ground_reading(site, sea);
    let s = s.as_str();
    let look = "gi_at(vec3<f32>(wp.x, h0, wp.z), 0.6, n)";
    assert!(s.contains(look), "far_ground: the light volume lookup in ground.wgsl has changed");
    let march = "relief_march(lp, d, h0, grad, dist, fpx, amp, spom_seed)";
    assert!(s.contains(march), "far_ground: the relief march in ground.wgsl has changed");
    let (sun, sky) = ("near_sun(rel_l(spom_hit)) * near_grass(rel_l(spom_hit))", "near_sky(spom_hit.xz + g.org.xy)");
    assert!(s.contains(sun) && s.contains(sky), "far_ground: the close range maps in ground.wgsl have changed");
    let (mirror, rock) = ("land_mirror(wp, rm, dist)", "rock_march(lp, d, h0, pn, pw, ml, ts, rfp, dist, rkk)");
    assert!(s.contains(mirror) && s.contains(rock), "far_ground: the mirror or the rock relief in ground.wgsl has changed");
    let (over, low) = ("near_sun(rel_l(lp) + vec3<f32>(0.0, 0.2, 0.0))", "gi_at(vec3<f32>(wp.x, h0, wp.z), 0.4, vec3<f32>(0.0, 1.0, 0.0))");
    assert!(s.contains(over) && s.contains(low), "far_ground: the light on the grass in ground.wgsl has changed");
    let (sv1, sv2) = ("sun_vis(wp + vec3<f32>(0.0, 0.25, 0.0), frag_px)", "sun_vis(abs_l(spom_hit) + vec3<f32>(0.0, 0.08, 0.0), frag_px)");
    assert!(s.contains(sv1) && s.contains(sv2), "far_ground: the ray-traced sun shadow lookup in ground.wgsl has changed");
    let s = s.replace(over, "1.0").replace(low, "Amb(g.amb_gnd.rgb, g.amb_sky.rgb, 0.0)").replace(sun, "1.0").replace(sky, "1.0").replace(mirror, "vec4<f32>(0.0)").replace("rt_refl_fetch(frag_px)", "vec4<f32>(0.0)").replace(rock, "Rock(lp, vec3<f32>(0.0), 1.0, 1.0, false)").replace("sky_reflect(r)", "sky_air(r, 4)").replace("sky_reflect(rd)", "sky_air(rd, 4)").replace("cloud_shadow(wp)", "cloud_shadow_far(wp)").replace(sv1, "1.0").replace(sv2, "1.0");
    s.replace(look, "Amb(g.amb_gnd.rgb, g.amb_sky.rgb, 0.0)").replace(march, "Hit(lp, 1.0, false, 1.0, 0.0, lp.xz)")
}
fn shadow_src_module(gpu: &Gpu) -> wgpu::ShaderModule {
    shader(gpu, "shadow", include_str!("shadow.wgsl"))
}

struct LoadProgress {
    pct: f32,
    phase: String,
    detail: String,
}
impl LoadProgress {
    fn new() -> Self {
        LoadProgress { pct: 0.02, phase: "Initializing renderer...".into(), detail: String::new() }
    }
    fn set(shared: Option<&std::sync::Arc<std::sync::Mutex<LoadProgress>>>, pct: f32, phase: impl Into<String>, detail: impl Into<String>) {
        if let Some(p) = shared {
            if let Ok(mut g) = p.lock() {
                g.pct = pct;
                g.phase = phase.into();
                g.detail = detail.into();
            }
        }
    }
    // an old world gets its people, p of them are there
    fn people(shared: Option<&std::sync::Arc<std::sync::Mutex<LoadProgress>>>, p: f32) {
        LoadProgress::set(shared, 0.07 + 0.10 * p, "The people of this world live, build and move...", "three hundred years, only the first time");
    }
}

fn build(full_w: u32, full_h: u32, atlas_dir: &str, start: Params) -> Renderer {
    build_with(init_gpu(), None, full_w, full_h, atlas_dir, start, true, None)
}

// The big shaders of the scene are compiled beside everything else that is loaded, each on a thread of its own. Whoever needs one waits for it (get).
struct Later(std::thread::JoinHandle<(wgpu::ShaderModule, Vec<wgpu::RenderPipeline>)>);
// name, where it begins for points and for pixels, strips instead of triangles, does it stand in the world (writes depth and tests it; if not it is the
// sky: drawn last, only where nothing stands), soft edges. These belong to the shaders: vs_tiles makes strips of four corners, fs_sky comes after the land
type Stage = (&'static str, &'static str, &'static str, bool, bool, bool);
impl Later {
    fn new(gpu: &Gpu, msaa: u32, name: &'static str, src: impl FnOnce() -> String + Send + 'static, parts: &'static [Stage]) -> Later {
        let gpu = gpu.clone();
        Later(std::thread::spawn(move || {
            let module = shader(&gpu, name, &src());
            let make = |p: &Stage| {
                let (label, vs, fs, strip, deep, soft) = *p;
                gpu.device.render_pipe(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: None,
                    vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                    primitive: wgpu::PrimitiveState { topology: if strip { wgpu::PrimitiveTopology::TriangleStrip } else { wgpu::PrimitiveTopology::TriangleList }, strip_index_format: None, ..Default::default() },
                    depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(deep), depth_compare: Some(if deep { wgpu::CompareFunction::Greater } else { wgpu::CompareFunction::Equal }), stencil: Default::default(), bias: Default::default() }),
                    multisample: wgpu::MultisampleState { count: msaa, mask: !0, alpha_to_coverage_enabled: soft },
                    fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rgba16Float.into())] }),
                    multiview_mask: None,
                    cache: None,
                })
            };
            let pipes = std::thread::scope(|t| { let h: Vec<_> = parts.iter().map(|p| t.spawn(|| make(p))).collect(); h.into_iter().map(|h| h.join().unwrap()).collect() });
            (module, pipes)
        }))
    }
    fn get<const N: usize>(self) -> (wgpu::ShaderModule, [wgpu::RenderPipeline; N]) {
        let (m, p) = self.0.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
        (m, p.try_into().unwrap())
    }
}

// They know nothing of the world that will be loaded, so they begin before it is chosen: with a cold cache the ground takes minutes
struct Early {
    terrain: Later,
    inland: Later,
    plain: Later,
    tree: Later,
    grass: Later,
    far: Later,
    finf: Later,
}
impl Early {
    fn new(gpu: &Gpu) -> Early {
        let later = |name: &'static str, src: fn() -> String, parts: &'static [Stage]| Later::new(gpu, msaa(), name, src, parts);
        let terrain = later("terrain", || ground_text(true), &[("sky", "vs_sky", "fs_sky", false, false, false), ("terrain", "vs_tiles", "fs_terrain", true, true, true)]);
        let inland = later("terrain inland", || ground_text(false), &[("terrain inland", "vs_tiles", "fs_terrain", true, true, true)]);
        let plain = later("terrain plain", plain_text, &[("terrain plain", "vs_tiles", "fs_terrain", true, true, true)]);
        let tree = later("tree", || {
            let s = include_str!("tree.wgsl").to_string();
            if std::env::var("TREE_NODEPTH").is_ok() { s.replace("@builtin(frag_depth) depth: f32,", "").replace("out.depth = clip.z / clip.w;", "") } else { s }
        }, &[("tree", "vs_tree", "fs_tree", true, true, true)]);
        let grass = later("grass", || format!("{}\n{}", GROUND, include_str!("grass.wgsl")), &[("grass", "vs_grass", "fs_grass", false, true, false), ("petals", "vs_petal", "fs_petal", false, true, false)]);
        let far = later("far", || format!("{}\n{}", far_ground_with(true, false), include_str!("far.wgsl")), &[("far", "vs_far", "fs_far", false, true, false)]);
        let finf = later("finf", || format!("{}\n{}", far_ground_with(false, true), include_str!("finf.wgsl")), &[("finf", "vs_inf", "fs_inf", false, true, false)]);
        Early { terrain, inland, plain, tree, grass, far, finf }
    }
}
fn msaa() -> u32 {
    std::env::var("TREE_MSAA").ok().and_then(|s| s.parse().ok()).unwrap_or(4)
}

fn build_with(gpu: Gpu, early: Option<Early>, full_w: u32, full_h: u32, atlas_dir: &str, start: Params, need_cpu_inst: bool, progress: Option<&std::sync::Arc<std::sync::Mutex<LoadProgress>>>) -> Renderer {
    let scale = drawn_share();
    // everything below that says w, h means the size the scene is drawn at
    let (w, h) = ((full_w as f32 * scale).round() as u32, (full_h as f32 * scale).round() as u32);
    set_world(&start);
    let msaa_n = msaa();
    println!("GPU: {}", gpu.name);
    let halves = view::Halves::new(&gpu.device); // (before anything an eye has for itself is made)
    let Early { terrain: job_terrain, inland: job_inland, plain: job_plain, tree: job_tree, grass: job_grass, far: job_far, finf: job_finf } = early.unwrap_or_else(|| Early::new(&gpu));
    LoadProgress::set(progress, 0.06, "Loading forest canopy atlases...", "16 tree variants + baked AO");
    let d = &gpu.device;
    let meta = std::fs::read_to_string(format!("{}/meta.json", atlas_dir)).expect("meta.json");
    // tiny hand parse of the variants' centre/radius
    let mut variants = [[0.0f32; 4]; 16];
    {
        let mut k = 0;
        let mut rest = meta.as_str();
        while let Some(i) = rest.find("\"center\":[") {
            rest = &rest[i + 10..];
            let j = rest.find(']').unwrap();
            let c: Vec<f32> = rest[..j].split(',').map(|s| s.trim().parse().unwrap()).collect();
            let r = rest[j..].find("\"radius\":").unwrap() + j + 9;
            let e = rest[r..].find(|ch| ch == '}' || ch == ',').unwrap() + r;
            let rad: f32 = rest[r..e].trim().parse().unwrap();
            variants[k] = [c[0], c[1], c[2], rad];
            k += 1;
        }
        assert_eq!(k, VARIANTS, "the tree set must hold {} variants (treegen bake-world2)", VARIANTS);
    }
    // species, material and mean leaf colour of each variant
    let mut vcol = [[0.0f32, 0.0, 0.0, -1.0]; 16];
    let mut vmat = [0usize; 16];
    let mut vfx = [[0.0f32; 4]; 16];
    let mut vaut = [[0.0f32; 4]; 16];
    {
        const SPECIES: [&str; 9] = ["oak", "beech", "birch", "spruce", "pine", "acacia", "snag", "shrub", "maple"];
        let body = &meta[..meta.find("\"materials\"").unwrap_or(meta.len())];
        for (k, ch) in body.split("{\"species\":\"").skip(1).enumerate().take(16) {
            let name = &ch[..ch.find('"').unwrap()];
            let sp = SPECIES.iter().position(|n| *n == name).unwrap_or(0);
            let num = |key: &str| -> Vec<f32> {
                let i = ch.find(key).unwrap() + key.len();
                let t = ch[i..].trim_start_matches('[');
                let e = t.find(|c| c == ']' || c == '}').unwrap();
                t[..e].split(',').filter_map(|x| x.trim().parse().ok()).collect()
            };
            vmat[k] = num("\"mat\":")[0] as usize;
            let lm = num("\"leaf_mean\":");
            // the far canopy shows lit leaf faces with light coming through them: brighter than the plain mean of the texture
            let code = if ch.contains("\"code\":") { num("\"code\":")[0] } else { sp as f32 };
            let gain = if code < 99.0 || num("\"flags\":")[0] as u32 & grove::GRADED != 0 { 2.4 } else { 1.7 };
            vcol[k] = [lm[0] * gain, lm[1] * gain, lm[2] * gain, code];
            if code > 99.0 {
                let f = num("\"fall\":");
                let flags = num("\"flags\":")[0];
                vfx[k] = [num("\"trunk\":")[0], flags, num("\"height\":")[0], 0.0];
                vaut[k] = [f[0], f[1], f[2], if flags as u32 & grove::EVERGREEN != 0 { 0.0 } else { f[3].round() + 1000.0 * f[4].round() }];
            } else {
                let flags = match sp { 3 | 4 => grove::NEEDLES | grove::EVERGREEN, 6 => grove::DEAD, 7 => grove::SHRUB, _ => 0 };
                vfx[k] = [if sp == 2 || sp == 7 { 0.10 } else { 0.34 }, flags as f32, 12.0, 14.0];
            }
        }
    }

    // how tall a kind gets here: its oldest model, or a little more than the grown one
    for k in 0..16 {
        if vcol[k][3] > 99.0 {
            vfx[k][3] = (0..16).filter(|&j| vcol[j][3] == vcol[k][3]).map(|j| vfx[j][2]).fold(0.0, f32::max) * 1.12;
        }
    }
    let year = [start_day(), 0.0, 0.0, 0.0f32];

    // textures
    let t0 = Instant::now();
    let mk_tex = |fmt: wgpu::TextureFormat, label: &str| {
        d.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: ATLAS as u32, height: ATLAS as u32, depth_or_array_layers: VARIANTS as u32 },
            mip_level_count: MIPS as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    };
    // (thin branches suffer from being pressed: only where half is enough, or where a city needs the room on a card of 8 GB: few of them stand near there)
    let city = std::path::Path::new(&landmap::dir()).join("city.bin").exists();
    let half = tex::half() || city && view::room(d).is_some_and(|r| r < 10_000_000_000);
    let alb_tex = mk_tex(if half { wgpu::TextureFormat::Bc7RgbaUnormSrgb } else { wgpu::TextureFormat::Rgba8UnormSrgb }, "albedo atlas");
    let ndm_tex = mk_tex(if half { wgpu::TextureFormat::Bc7RgbaUnorm } else { wgpu::TextureFormat::Rgba8Unorm }, "normal/depth atlas");
    let aux_tex = mk_tex_fmt(d, wgpu::TextureFormat::Bc4RUnorm, "impostor AO atlas");
    let levels: Vec<(Vec<Vec<u8>>, Vec<Vec<u8>>, Vec<Vec<u8>>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..VARIANTS)
            .map(|v| {
                sc.spawn(move || {
                    let a = load_levels(atlas_dir, v, true);
                    let n = load_levels(atlas_dir, v, false);
                    let ao = ao_levels(&n[0]);
                    let press = |l: Vec<Vec<u8>>, f: fn(&[u8], usize) -> Vec<u8>| -> Vec<Vec<u8>> { l.iter().enumerate().map(|(m, l)| f(l, ATLAS >> m)).collect() };
                    if half { (press(a, bc7), press(n, bc7), press(ao, bc4)) } else { (a, n, press(ao, bc4)) }
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut tex_bytes = 0usize;
    for (v, (a, n, ao)) in levels.iter().enumerate() {
        // (a row of blocks is as long as four rows of points)
        for (tex, lv, bpp, tall) in [(&alb_tex, a, 4u32, if half { 4u32 } else { 1 }), (&ndm_tex, n, 4, if half { 4 } else { 1 }), (&aux_tex, ao, 2, 4)] {
            for (m, data) in lv.iter().enumerate() {
                let sz = (ATLAS >> m) as u32;
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo { texture: tex, mip_level: m as u32, origin: wgpu::Origin3d { x: 0, y: 0, z: v as u32 }, aspect: wgpu::TextureAspect::All },
                    data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(sz * bpp), rows_per_image: Some(sz / tall) },
                    wgpu::Extent3d { width: sz, height: sz, depth_or_array_layers: 1 },
                );
                tex_bytes += data.len();
            }
        }
    }
    drop(levels);
    println!("atlases (+baked AO): {} variants, {:.0} MB on the GPU, loaded in {:.1}s", VARIANTS, tex_bytes as f32 / 1048576.0, t0.elapsed().as_secs_f32());
    let alb_view = alb_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let aux_view = aux_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let ndm_view = ndm_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let samp = d.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    // buffers
    let g_buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("globals"), size: std::mem::size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let cap = (GRID * GRID) as u64;
    let inst = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("instances"), size: cap * 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

    // 1) the forest: a torus of GRID x GRID cell slots, generated for window (0,0) here (the camera director picks trees from it) and then
    //    streamed by `follow_window`
    let t0 = Instant::now();
    towns::load(&|p| LoadProgress::people(progress, p));
    landmap::load(&gpu);
    let gen_mod = shader(&gpu, "gen", include_str!("gen.wgsl"));
    let pipe_gen = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("gen"), layout: None, module: &gen_mod, entry_point: Some("gen"), compilation_options: Default::default(), cache: None });
    let bg_gen = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("gen"),
        layout: &pipe_gen.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
        ],
    });
    gpu.queue.write_buffer(&g_buf, WIN_OFF, bytemuck::cast_slice(&[0.0f32, 0.0, 1.0e9, 1.0e9]));
    gpu.queue.write_buffer(&g_buf, P_OFF, bytemuck::cast_slice(&start.v));
    {
        gpu.queue.write_buffer(&g_buf, 224, bytemuck::cast_slice(&variants));
        gpu.queue.write_buffer(&g_buf, 480, bytemuck::cast_slice(&vcol));
        gpu.queue.write_buffer(&g_buf, std::mem::offset_of!(Globals, vfx) as u64, bytemuck::cast_slice(&[vfx, vaut]));
        gpu.queue.write_buffer(&g_buf, std::mem::offset_of!(Globals, year) as u64, bytemuck::cast_slice(&year));
    }
    {
        let mut e = d.create_command_encoder(&Default::default());
        {
            let mut p = e.begin_compute_pass(&Default::default());
            p.set_pipeline(&pipe_gen);
            p.set_bind_group(0, &bg_gen, &[]);
            p.dispatch_workgroups(GRID / 16, GRID / 16, 1);
        }
        gpu.queue.submit(Some(e.finish()));
    }
    wait(&gpu);
    let n_inst = GRID * GRID;
    println!("forest torus: {} cell slots ({:.1} km window), first fill {:.0} ms", n_inst, GRID as f32 * CELL / 1000.0, t0.elapsed().as_secs_f32() * 1000.0);

    let visible = d.create_buffer(&wgpu::BufferDescriptor { label: Some("visible"), size: cap * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let hsv = d.create_buffer(&wgpu::BufferDescriptor { label: Some("hill shadow per tree"), size: cap * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let args = d.create_buffer(&wgpu::BufferDescriptor { label: Some("args"), size: 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let args_rb = d.create_buffer(&wgpu::BufferDescriptor { label: Some("args_rb"), size: 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

    LoadProgress::set(progress, 0.18, "Building 3D volumetric clouds & Vulkan RT...", "Perlin-Worley volumes + TLAS/BLAS");
    // True 3D volumetric cloud noise volumes (64^3 Perlin-Worley + 32^3 Worley erosion)
    let clouds = rt_clouds::RtClouds::new(&gpu);
    // Hardware Vulkan RT world acceleration structure (trees + dynamic character/Hero NPC proxies)
    let (rays, around) = {
        let trees: Vec<(Vec<f32>, Vec<u32>)> = (0..VARIANTS)
            .flat_map(|v| {
                let raw = std::fs::read(format!("{}/v{}_mesh.bin", atlas_dir, v)).expect("mesh bin (run treegen bake-world)");
                let nv = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize;
                let ni = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
                // an evergreen never loses its leaves: the two thinner ones are then next to nothing
                let end = |l: usize| if l > 0 && vaut[v][3] < 1.0 { 12 } else { ni * 4 };
                rays::LEAF.iter().enumerate().map(|(l, side)| if rays::ON.load(std::sync::atomic::Ordering::Relaxed) { rays::soup(&raw[8..8 + if end(l) < 13 { 3 } else { nv } * 48], if end(l) < 13 { bytemuck::cast_slice(&[0u32, 1, 2]) } else { &raw[8 + nv * 48..8 + nv * 48 + ni * 4] }, *side) } else { Default::default() }).collect::<Vec<_>>()
            })
            .collect();
        rays::Rays::new(&gpu, &trees, vaut, year)
    };
    let ray_world = around.tlas.borrow();
    let ray_chars = around.char_tlas.borrow();
    let ray_entry: Vec<wgpu::BindGroupEntry> = ray_world
        .iter()
        .map(|t| wgpu::BindGroupEntry { binding: 120, resource: t.as_binding() })
        .chain(ray_chars.iter().map(|t| wgpu::BindGroupEntry { binding: 121, resource: t.as_binding() }))
        .collect();
    let cloud_sh = clouds.shadow_entries();
    let cloud_full = clouds.full_entries();

    // 2) cull
    let cull_mod = shader(&gpu, "cull", concat!(include_str!("occl.wgsl"), "\n", include_str!("cull.wgsl")));
    let bins = d.create_buffer(&wgpu::BufferDescriptor { label: Some("bins"), size: 256, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bgl_entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    };
    let size = view::Size { w: full_w, h: full_h, rw: w, rh: h };
    let hiz_tex = |of: fn(view::Size) -> [u32; 2]| {
        let [tw, th] = of(size);
        d.own_texture(view::Kind::Past(of), &wgpu::TextureDescriptor { label: Some("occlusion map"), size: wgpu::Extent3d { width: tw, height: th, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::R32Float, usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] })
            .create_view(&Default::default())
    };
    let hiz_views = [hiz_tex(|s| [s.rw.div_ceil(8), s.rh.div_ceil(8)]), hiz_tex(|s| [s.rw.div_ceil(32), s.rh.div_ceil(32)])];
    let prev_buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("last camera"), size: 80, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bgl_tex = |binding: u32| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    };
    let cull_bgl = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cull"),
        entries: &[
            bgl_entry(0, wgpu::BufferBindingType::Uniform),
            bgl_entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
            bgl_entry(2, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(3, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(7, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(18, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(19, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(11, wgpu::BufferBindingType::Storage { read_only: true }),
            bgl_entry(20, wgpu::BufferBindingType::Storage { read_only: false }),
            bgl_entry(48, wgpu::BufferBindingType::Uniform),
            bgl_tex(49),
            bgl_tex(51),
            wgpu::BindGroupLayoutEntry {
                binding: 192,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D3, multisampled: false },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 194,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            landmap::layout(210),
            landmap::layout(211),
            landmap::layout(212),
        ],
    });
    let cull_pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("cull"), bind_group_layouts: &[Some(&cull_bgl)], immediate_size: 0 });
    let near_list = d.create_buffer(&wgpu::BufferDescriptor { label: Some("near list"), size: 48 * 1024 * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let near_args = d.create_buffer(&wgpu::BufferDescriptor { label: Some("near args"), size: 48 * 32, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    // world heightfield (for hill shadows), generated once on the GPU
    let hmap = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("heightmap"), size: 4096 * 4096 * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let mkc = |name: &str| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(name), layout: Some(&cull_pl), module: &cull_mod, entry_point: Some(name), compilation_options: Default::default(), cache: None });
    let (pipe_count, pipe_prefix, pipe_scatter) = (mkc("count"), mkc("prefix"), mkc("scatter"));
    let bg_cull = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("cull"),
        layout: &cull_bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: args.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 7, resource: bins.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 18, resource: near_list.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 19, resource: near_args.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 20, resource: hsv.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 48, resource: prev_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 49, resource: wgpu::BindingResource::TextureView(&hiz_views[0]) },
            wgpu::BindGroupEntry { binding: 51, resource: wgpu::BindingResource::TextureView(&hiz_views[1]) },
            cloud_sh[0].clone(),
            cloud_sh[1].clone(),
        ],
    });

    // 3) render pipelines
    let fmt = wgpu::TextureFormat::Rgba16Float;   // the scene is rendered in linear HDR; post.wgsl maps it to the display
    let ms = |a2c: bool| wgpu::MultisampleState { count: msaa_n, mask: !0, alpha_to_coverage_enabled: a2c };
    let depth_state = |write: bool, cmp: wgpu::CompareFunction| {
        Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() })
    };
    let site = site::Site::new(&gpu, &g_buf, &inst);
    let ocean = ocean::Ocean::new(&gpu, &g_buf);
    let shore = shore::Shore::new(&gpu, &g_buf, &site, &ocean, (w, h), fmt, ms(false));
    let pre_view = d
        .own_texture(view::Kind::Drawn(view::SCENE), &wgpu::TextureDescriptor {
            label: Some("terrain depth"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: msaa_n,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let tile_z = d.create_buffer(&wgpu::BufferDescriptor {
        label: Some("terrain tile z"),
        size: (w.div_ceil(8) * h.div_ceil(8)) as u64 * 16,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let tilemax_mod = shader(&gpu, "tilemax", &format!("{}\n{}", far_ground_with(true, false), include_str!("tilemax.wgsl")));
    let pipe_tilemax = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
        label: Some("tilemax"),
        layout: None,
        module: &tilemax_mod,
        entry_point: Some("tile_max"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bg_tilemax = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("tilemax"),
        layout: &pipe_tilemax.get_bind_group_layout(0),
        entries: &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 46, resource: wgpu::BindingResource::TextureView(&pre_view) },
            wgpu::BindGroupEntry { binding: 199, resource: tile_z.as_entire_binding() },
        ][..], &site.entries(&[130, 131, 132, 135, 136, 137])[..]].concat(),
    });
    let (_, [pipe_tree]) = job_tree.get::<1>();
    let one = |p: &wgpu::RenderPipeline| {
        landmap::bind(&d, &wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() }] })
    };
    let rt_on = rays::ON.load(std::sync::atomic::Ordering::Relaxed);
    // shadow maps: 3 cascades in one depth array, sampled with a comparison sampler. With rays nothing is drawn into it, but it is bound
    let shadow_tex = d.own_texture(if rt_on { view::Kind::World } else { view::Kind::Land }, &wgpu::TextureDescriptor {
        label: Some("shadow cascades"),
        size: wgpu::Extent3d { width: SM_RES, height: SM_RES, depth_or_array_layers: 3 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let shadow_all = shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let shadow_views: Vec<wgpu::TextureView> = (0..3)
        .map(|c| shadow_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: c, array_layer_count: Some(1), ..Default::default() }))
        .collect();
    let shadow_samp = d.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    let shadow_mod = shadow_src_module(&gpu);
    let pipe_shadow = d.render_pipe(&wgpu::RenderPipelineDescriptor {
        label: Some("shadow"),
        layout: None,
        vertex: wgpu::VertexState { module: &shadow_mod, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: depth_state(true, wgpu::CompareFunction::Less),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &shadow_mod, entry_point: Some("fs_shadow"), compilation_options: Default::default(), targets: &[] }),
        multiview_mask: None,
        cache: None,
    });
    let scull_mod = shader(&gpu, "scull", include_str!("scull.wgsl"));
    let pipe_scull = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("scull"), layout: None, module: &scull_mod, entry_point: Some("scull"), compilation_options: Default::default(), cache: None });
    let mut sargs = Vec::new();
    let mut bg_scull = Vec::new();
    let mut bg_shadow = Vec::new();
    for c in 0..3u32 {
        let list = d.create_buffer(&wgpu::BufferDescriptor { label: Some("shadow list"), size: cap * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        let a = d.create_buffer(&wgpu::BufferDescriptor { label: Some("shadow args"), size: 16, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let ci = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("cascade index"), contents: bytemuck::cast_slice(&[c, 0u32, 0, 0]), usage: wgpu::BufferUsages::UNIFORM });
        bg_scull.push(landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("scull"),
            layout: &pipe_scull.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: list.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: a.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 10, resource: ci.as_entire_binding() },
            ],
        }));
        bg_shadow.push(landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &pipe_shadow.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: list.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&ndm_view) },
                wgpu::BindGroupEntry { binding: 10, resource: ci.as_entire_binding() },
            ],
        }));
        sargs.push(a);
    }
    // ---- ground materials: 45 layers of albedo + height and normal + roughness + AO, read in parallel
    LoadProgress::set(progress, 0.36, "Loading terrain materials...", "45 PBR layers at 2K");
    let t_mat = Instant::now();
    let mat_dir = std::env::var("MAT_DIR").unwrap_or("assets/mat".into());
    let (tab, raw_alb, raw_nrm, raw_sur) = std::thread::scope(|sc| {
        let dir = mat_dir.as_str();
        let h_tab = sc.spawn(move || std::fs::read(format!("{}/table.bin", dir)).expect("assets/mat/table.bin missing (run: python tools/bake_materials.py)"));
        let h_alb = sc.spawn(move || std::fs::read(format!("{}/alb.bc3", dir)).expect("ground materials missing: alb.bc3"));
        let h_nrm = sc.spawn(move || std::fs::read(format!("{}/nrm.bc5", dir)).expect("ground materials missing: nrm.bc5"));
        let h_sur = sc.spawn(move || std::fs::read(format!("{}/sur.bc5", dir)).expect("ground materials missing: sur.bc5"));
        (h_tab.join().unwrap(), h_alb.join().unwrap(), h_nrm.join().unwrap(), h_sur.join().unwrap())
    });
    // block-compressed, layer by layer, mip by mip
    let upload_mat = |data: Vec<u8>, fmt: wgpu::TextureFormat, size: u32| tex::blocks(&gpu, "ground materials", &data, fmt, size, 45, size.ilog2() + 1).expect("ground material texture out of date: run python tools/bake_materials.py");
    let mat_tab = d.create_buffer(&wgpu::BufferDescriptor { label: Some("material table"), size: 90 * 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    assert_eq!(tab.len(), 90 * 16, "assets/mat/table.bin is out of date: run python tools/bake_materials.py");
    gpu.queue.write_buffer(&mat_tab, 0, &tab);
    let mat_alb = upload_mat(raw_alb, wgpu::TextureFormat::Bc3RgbaUnormSrgb, 2048);
    let mat_nrm = upload_mat(raw_nrm, wgpu::TextureFormat::Bc5RgUnorm, 2048);
    let mat_sur = upload_mat(raw_sur, wgpu::TextureFormat::Bc5RgUnorm, 1024);
    let mat_samp = d.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ground materials"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    println!("ground materials: 45 layers at {}K, loaded in {:.1}s", if tex::half() { 1 } else { 2 }, t_mat.elapsed().as_secs_f32());
    LoadProgress::set(progress, 0.50, "Building lighting & forest debris...", "45 scanned rock, log & foliage meshes");
    let relief = Relief::new(&gpu, &g_buf, &inst, &mat_alb, &mat_nrm, &mat_sur, &mat_samp, &mat_tab);
    let (land_tex, land) = {
        let t = d.own_texture(view::Kind::Land, &wgpu::TextureDescriptor {
            label: Some("land light"),
            size: wgpu::Extent3d { width: 512, height: 512, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let v = t.create_view(&Default::default());
        (t.tex, v)
    };
    let gi = if rays::ON.load(std::sync::atomic::Ordering::Relaxed) {
        GiSystem::Rt(rt_gi::RtGi::new(&gpu, &g_buf, &hmap, ray_world.as_ref().unwrap(), ray_chars.as_ref().unwrap(), &land))
    } else {
        GiSystem::Legacy(Gi::new(&gpu, &g_buf, &inst, &hmap, &shadow_all, &shadow_samp, &clouds))
    };
    let near = near::Near::new(&gpu);
    // the terrain mesh, depth only; the ground itself is shaded from that depth (see terrain.wgsl)
    let tess = tess::Tess::new(&gpu, &g_buf, &site, &shore, &ocean, &relief, &near, depth_state(true, wgpu::CompareFunction::Greater), ms(false));
    let land_prev = d.own_texture(view::Kind::Land, &wgpu::TextureDescriptor {
        label: Some("land light prev"),
        size: wgpu::Extent3d { width: 512, height: 512, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let land_prev_view = land_prev.create_view(&Default::default());
    let land_u = d.own_buffer(&wgpu::BufferDescriptor {
        label: Some("land light u"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let land_cs_tex = d.own_texture(view::Kind::Land, &wgpu::TextureDescriptor {
        label: Some("land cloud shadow"),
        size: wgpu::Extent3d { width: 65, height: 65, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let land_cs_view = land_cs_tex.create_view(&Default::default());
    let land_mod = shader(&gpu, "land light", include_str!("landlight.wgsl"));
    let pipe_land_cs = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("land cloud shadow"), layout: None, module: &land_mod, entry_point: Some("land_cs"), compilation_options: Default::default(), cache: None });
    let bg_land_cs = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("land cloud shadow"),
        layout: &pipe_land_cs.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 98, resource: wgpu::BindingResource::TextureView(&land_cs_view) },
            cloud_sh[0].clone(),
            cloud_sh[1].clone(),
        ],
    });
    let pipe_land = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("land light"), layout: None, module: &land_mod, entry_point: Some("land"), compilation_options: Default::default(), cache: None });
    let bg_land = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("land light"),
        layout: &pipe_land.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 95, resource: wgpu::BindingResource::TextureView(&land) },
            wgpu::BindGroupEntry { binding: 96, resource: wgpu::BindingResource::TextureView(&land_prev_view) },
            wgpu::BindGroupEntry { binding: 97, resource: land_u.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 99, resource: wgpu::BindingResource::TextureView(&land_cs_view) },
        ],
    });
    let shadow_t_entry: Vec<wgpu::BindGroupEntry> = if rt_on { Vec::new() } else { vec![wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&shadow_all) }] };
    let shadow_both_entry: Vec<wgpu::BindGroupEntry> = if rt_on {
        Vec::new()
    } else {
        vec![
            wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&shadow_all) },
            wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
        ]
    };
    let shared = props::Shared { shore: &shore, g: &g_buf, inst: &inst, hmap: &hmap, shadow: &shadow_all, shadow_samp: &shadow_samp, near: &near, land: &land, gi: (gi.up(), gi.down(), gi.samp()), tlas: ray_world.as_ref().zip(ray_chars.as_ref()), clouds: &clouds, prev: &prev_buf, hiz: (&hiz_views[0], &hiz_views[1]), fmt, ms: ms(true) };
    let props = props::Props::new(&gpu, &shared);
    let flora = flora::Flora::new(&gpu, &shared);
    LoadProgress::set(progress, 0.72, "Building close-up tree geometry...", "16 tree species + LOD meshes");
    let fmip = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("canopy max pyramid"), size: 22369621 * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    // Adaptive 0.5x..4x hardware Vulkan RT reflections (writes rw x rh HDR reflection target read by ground.wgsl)
    let rt_refl = ray_world.as_ref().zip(ray_chars.as_ref()).map(|(tlas, ctlas)| {
        rt_refl::RtRefl::new(&gpu, w, h, &g_buf, &hmap, &pre_view, gi.up(), gi.down(), gi.samp(), &land, tlas, ctlas, &ocean, &clouds)
    });
    let rt_sun = ray_world.is_some().then(|| {
        rt_sun::RtSun::new(&gpu, w, h, &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
            wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(&land) },
        ][..], &ray_entry[..]].concat(), &pre_view)
    });
    let refl_fb_view = d
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("rt_refl fallback"),
            size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let refl_fb_smp = d.create_sampler(&wgpu::SamplerDescriptor::default());
    // per-cell grass data (ground height and slope, cover, colour), cached: only cells that enter the square are computed
    let grass_cells = d.own_buffer(&wgpu::BufferDescriptor { label: Some("grass cells"), size: GRASS_SLOTS * 48, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let (grass_src, [pipe_grass, pipe_petal]) = job_grass.get::<2>();
    // what to draw this frame: three lists of cells (clumps, blades, tufts) plus compact flower-blade list, each with its own indirect draw
    let grass_lists: Vec<wgpu::Buffer> = (0..4).map(|_| d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass list"), size: GRASS_SLOTS * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false })).collect();
    let grass_args = d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass args"), size: 64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    // the three lists, and the compact flower-blade list for the petals
    let bg_grass: Vec<view::Bound> = [(&pipe_grass, 0), (&pipe_grass, 1), (&pipe_grass, 2), (&pipe_petal, 3usize)]
        .iter()
        .map(|(pipe, i)| {
            let list = &grass_lists[*i];
            landmap::bind(&d, &wgpu::BindGroupDescriptor {
                label: Some("grass"),
                layout: &pipe.get_bind_group_layout(0),
                entries: &[&[
                    wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
                    wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 36, resource: grass_cells.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 38, resource: list.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
                    wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
                    wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
                    wgpu::BindGroupEntry { binding: 89, resource: wgpu::BindingResource::TextureView(&near.sun) },
                    wgpu::BindGroupEntry { binding: 90, resource: near.ub.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 91, resource: wgpu::BindingResource::TextureView(&near.sky) },
                    wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(&land) },
                ][..], &shadow_t_entry[..], &cloud_sh[..], &ray_entry[..]].concat(),
            })
        })
        .collect();
    // the cells to make and the cells to look at in this picture (blades.rs)
    let grass_patch = [0; 2].map(|_| d.create_buffer(&wgpu::BufferDescriptor { label: Some("grass patches"), size: 16 * (1 + 2 * blades::MOST as u64), usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
    let gcull_mod = shader(&gpu, "grasscull", &format!("{}\n{}\n{}\n{}", GROUND, include_str!("grasspatch.wgsl"), include_str!("occl.wgsl"), include_str!("grasscull.wgsl")));
    let pipe_gcull = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("grass cull"), layout: None, module: &gcull_mod, entry_point: Some("gcull"), compilation_options: Default::default(), cache: None });
    let bg_gcull = landmap::bind(&d, &wgpu::BindGroupDescriptor {
        label: Some("grass cull"),
        layout: &pipe_gcull.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 36, resource: grass_cells.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 42, resource: grass_lists[0].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 43, resource: grass_lists[1].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 44, resource: grass_lists[2].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 45, resource: grass_args.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 46, resource: grass_lists[3].as_entire_binding() },
            wgpu::BindGroupEntry { binding: 48, resource: prev_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 49, resource: wgpu::BindingResource::TextureView(&hiz_views[0]) },
            wgpu::BindGroupEntry { binding: 51, resource: wgpu::BindingResource::TextureView(&hiz_views[1]) },
            wgpu::BindGroupEntry { binding: 200, resource: grass_patch[1].as_entire_binding() },
        ],
    });
    let ggen_mod = shader(&gpu, "grassgen", &format!("{}\n{}\n{}", GROUND, include_str!("grasspatch.wgsl"), include_str!("grassgen.wgsl")));
    let pipe_ggen = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("grass cells"), layout: None, module: &ggen_mod, entry_point: Some("ggen"), compilation_options: Default::default(), cache: None });
    let bg_ggen = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("grass cells"),
        layout: &pipe_ggen.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 37, resource: grass_cells.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 200, resource: grass_patch[0].as_entire_binding() },
        ],
    });
    // ---- far field: canopy map (baked from the instances on the first frame) and the march pipeline
    let cheight = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("canopy height"), size: 4096 * 4096 * 4, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
    let ccolor = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("canopy colour"), size: 4096 * 4096 * 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let cmap_mod = shader(&gpu, "cmap", include_str!("cmap.wgsl"));
    let pipe_cmip_up = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("cmip_up"), layout: None, module: &cmap_mod, entry_point: Some("cmip_up"), compilation_options: Default::default(), cache: None });
    let mut bg_mips = Vec::new();
    for l in 0..8u32 {
        let ub = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("mip level"), contents: bytemuck::cast_slice(&[l, 0u32, 0, 0]), usage: wgpu::BufferUsages::UNIFORM });
        bg_mips.push(landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("cmap"),
            layout: &pipe_cmip_up.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 23, resource: fmip.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 24, resource: ub.as_entire_binding() },
            ],
        }));
    }
    let cgen_mod = shader(&gpu, "cgen", include_str!("cgen.wgsl"));
    let pipe_cgen = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("cgen"), layout: None, module: &cgen_mod, entry_point: Some("cgen"), compilation_options: Default::default(), cache: None });
    let rr_buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some("cgen rows"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bg_cgen = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("cgen"),
        layout: &pipe_cgen.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 12, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 21, resource: cheight.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 22, resource: ccolor.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 23, resource: fmip.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 25, resource: rr_buf.as_entire_binding() },
        ],
    });
    let (_, [pipe_far]) = job_far.get::<1>();
    let inf_meta = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("inf meta"), size: 224, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let inf_data = d.wide_buffer(&wgpu::BufferDescriptor { label: Some("inf clipmap"), size: 7 * 1024 * 1024 * 16, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
    let inf_mod = shader(&gpu, "inf", include_str!("inf.wgsl"));
    let pipe_ginf = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("ginf"), layout: None, module: &inf_mod, entry_point: Some("ginf"), compilation_options: Default::default(), cache: None });
    let bg_ginf = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("ginf"),
        layout: &pipe_ginf.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 26, resource: inf_meta.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 27, resource: inf_data.as_entire_binding() },
        ],
    });
    let bg_far = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("far"),
        layout: &pipe_far.get_bind_group_layout(0),
        entries: &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 21, resource: cheight.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 22, resource: ccolor.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 23, resource: fmip.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 33, resource: wgpu::BindingResource::TextureView(&mat_alb) },
            wgpu::BindGroupEntry { binding: 34, resource: wgpu::BindingResource::TextureView(&mat_nrm) },
            wgpu::BindGroupEntry { binding: 39, resource: wgpu::BindingResource::TextureView(&mat_sur) },
            wgpu::BindGroupEntry { binding: 47, resource: mat_tab.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 35, resource: wgpu::BindingResource::Sampler(&mat_samp) },
        ][..], &site.entries(&[130, 131, 132, 133, 134, 135, 136, 137])[..]].concat(),
    });
    let (_, [pipe_finf]) = job_finf.get::<1>();
    let bg_finf = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("finf"),
        layout: &pipe_finf.get_bind_group_layout(0),
        entries: &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 26, resource: inf_meta.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 27, resource: inf_data.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 33, resource: wgpu::BindingResource::TextureView(&mat_alb) },
            wgpu::BindGroupEntry { binding: 34, resource: wgpu::BindingResource::TextureView(&mat_nrm) },
            wgpu::BindGroupEntry { binding: 39, resource: wgpu::BindingResource::TextureView(&mat_sur) },
            wgpu::BindGroupEntry { binding: 47, resource: mat_tab.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 35, resource: wgpu::BindingResource::Sampler(&mat_samp) },
        ][..], &ocean.entries(&[165, 166, 167])[..]].concat(),
    });
    let bg_tree = landmap::bind(&d, &wgpu::BindGroupDescriptor {
        label: Some("tree"),
        layout: &pipe_tree.get_bind_group_layout(0),
        entries: &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: visible.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&alb_view) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&ndm_view) },
            wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&samp) },
            wgpu::BindGroupEntry { binding: 20, resource: hsv.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::TextureView(&aux_view) },
            wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
            wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
            wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
        ][..], &shadow_both_entry[..], &ray_entry[..]].concat(),
    });

    // close-up meshes: load & build LODs for all 16 variants in parallel across CPU cores
    let loaded_meshes: Vec<(Vec<u8>, usize, usize, (Vec<u8>, Vec<u32>), (Vec<u8>, Vec<u32>), Vec<perch::Perch>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..VARIANTS)
            .map(|v| {
                sc.spawn(move || {
                    let raw = std::fs::read(format!("{}/v{}_mesh.bin", atlas_dir, v)).expect("mesh bin (run treegen bake-world)");
                    let nv = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize;
                    let ni = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
                    let (vb, ib) = (&raw[8..8 + nv * 48], &raw[8 + nv * 48..8 + nv * 48 + ni * 4]);
                    let l = light_mesh(vb, ib, 7, 2, 1.38);
                    let t = light_mesh(vb, ib, 14, 4, 1.9);
                    let seats = perch::find(&raw);
                    (raw, nv, ni, l, t, seats)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut mesh_vb = Vec::new();
    let mut mesh_ib = Vec::new();
    let mut mesh_idx = Vec::new();
    let (mut light, mut thin) = (Vec::with_capacity(VARIANTS), Vec::with_capacity(VARIANTS));
    let mut tris = 0usize;
    let mut perches = Vec::with_capacity(VARIANTS);
    for (raw, nv, ni, l, t, seats) in loaded_meshes {
        perches.push(seats);
        mesh_vb.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("tree mesh vb"), contents: &raw[8..8 + nv * 48], usage: wgpu::BufferUsages::VERTEX }));
        mesh_ib.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("tree mesh ib"), contents: &raw[8 + nv * 48..8 + nv * 48 + ni * 4], usage: wgpu::BufferUsages::INDEX }));
        mesh_idx.push(ni as u32);
        tris += ni / 3;
        light.push(l);
        thin.push(t);
    }
    println!("branches for birds: {}", perches.iter().map(|p| format!("{} ({:.2})", p.len(), p.first().map_or(0.0, |q| q.room))).collect::<Vec<_>>().join(", "));
    let mut light_tris = 0usize;
    let mut bark = Vec::new();
    for (vb, ib) in &light {
        let wood = ib.iter().position(|&i| vb[i as usize * 48 + 47] != 0).unwrap_or(ib.len()); // the bark comes first
        mesh_vb.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("light tree vb"), contents: vb, usage: wgpu::BufferUsages::VERTEX }));
        mesh_ib.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("light tree ib"), contents: bytemuck::cast_slice(ib), usage: wgpu::BufferUsages::INDEX }));
        mesh_idx.push(ib.len() as u32);
        light_tris += ib.len() / 3;
        bark.push((mesh_vb[mesh_vb.len() - 1].clone(), mesh_ib[mesh_ib.len() - 1].clone(), wood as u32));
    }
    let mut thin_tris = 0usize;
    for (vb, ib) in &thin {
        mesh_vb.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("thin tree vb"), contents: vb, usage: wgpu::BufferUsages::VERTEX }));
        mesh_ib.push(d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("thin tree ib"), contents: bytemuck::cast_slice(ib), usage: wgpu::BufferUsages::INDEX }));
        mesh_idx.push(ib.len() as u32);
        thin_tris += ib.len() / 3;
    }
    let k = 1e-3 / VARIANTS as f32;
    println!("tree meshes: {} variants, on average {:.0}k triangles up close, {:.1}k from 30 m, {:.1}k from 85 m", VARIANTS, tris as f32 * k, light_tris as f32 * k, thin_tris as f32 * k);
    let mat_tex = |file: &str, size: u32, fmt: wgpu::TextureFormat| {
        let base = std::fs::read(format!("{}/{}", atlas_dir, file)).expect("material texture");
        let lv = box_mips(base, size as usize, 4);
        let t = d.create_texture(&wgpu::TextureDescriptor {
            label: Some(file),
            size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            mip_level_count: lv.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: fmt,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (m, data) in lv.iter().enumerate() {
            let sz = (size >> m).max(1);
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &t, mip_level: m as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(sz * 4), rows_per_image: Some(sz) },
                wgpu::Extent3d { width: sz, height: sz, depth_or_array_layers: 1 },
            );
        }
        t.create_view(&Default::default())
    };
    let n_mat = vmat.iter().max().unwrap() + 1;
    // "bark_tint":[[r,g,b],...] per material; white when the tree set has none
    let mut bark_tint = vec![[1.0f32; 3]; n_mat.max(16)];
    if let Some(i) = meta.find("\"bark_tint\":[") {
        let body = &meta[i + 13..];
        for (k, ch) in body.split('[').skip(1).enumerate().take(16) {
            let e = ch.find(']').unwrap_or(ch.len());
            let v: Vec<f32> = ch[..e].split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() == 3 { bark_tint[k] = [v[0], v[1], v[2]]; }
        }
    }
    let bark_alb: Vec<_> = (0..n_mat).map(|m| mat_tex(&format!("bark{}_albedo.rgba", m), 1024, wgpu::TextureFormat::Rgba8UnormSrgb)).collect();
    let bark_nrm: Vec<_> = (0..n_mat).map(|m| mat_tex(&format!("bark{}_normal.rgba", m), 1024, wgpu::TextureFormat::Rgba8Unorm)).collect();
    let leaf_tex: Vec<_> = (0..n_mat).map(|m| mat_tex(&format!("leaf{}.rgba", m), 1024, wgpu::TextureFormat::Rgba8UnormSrgb)).collect();
    // what is left on the twigs in winter; kinds that stay green have none
    let bare_tex: Vec<_> = (0..n_mat).map(|m| { let f = format!("bare{}.rgba", m); if std::path::Path::new(&format!("{}/{}", atlas_dir, f)).exists() { mat_tex(&f, 1024, wgpu::TextureFormat::Rgba8UnormSrgb) } else { leaf_tex[m].clone() } }).collect();
    let leaf_nrm: Vec<_> = (0..n_mat).map(|m| mat_tex(&format!("leaf{}_n.rgba", m), 1024, wgpu::TextureFormat::Rgba8Unorm)).collect();
    let msamp = d.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    });
    let mesh_mod = shader(&gpu, "mesh", concat!(include_str!("treewind.wgsl"), "\n", include_str!("mesh.wgsl")));
    let vattrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Unorm8x4];
    // Trees are drawn twice: first their depth alone, with the cut-out of leaves and bark as sample coverage, then lit where the depth
    // is their own. Leaves overlap many times over, and lighting each layer was three quarters of what trees cost.
    let pipe_mesh_pre = d.render_pipe(&wgpu::RenderPipelineDescriptor {
        label: Some("mesh depth"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &mesh_mod,
            entry_point: Some("vs_mesh"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vattrs })],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: depth_state(true, wgpu::CompareFunction::Greater),
        multisample: ms(true),
        fragment: Some(wgpu::FragmentState { module: &mesh_mod, entry_point: Some("fs_mesh_depth"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: None, write_mask: wgpu::ColorWrites::empty() })] }),
        multiview_mask: None,
        cache: None,
    });
    let pipe_mesh = d.render_pipe(&wgpu::RenderPipelineDescriptor {
        label: Some("mesh"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &mesh_mod,
            entry_point: Some("vs_mesh"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 48, step_mode: wgpu::VertexStepMode::Vertex, attributes: &vattrs })],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, ..Default::default() },
        depth_stencil: depth_state(false, wgpu::CompareFunction::Equal),
        multisample: ms(false),
        fragment: Some(wgpu::FragmentState { module: &mesh_mod, entry_point: Some("fs_mesh"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
        multiview_mask: None,
        cache: None,
    });
    println!("stems that cast shadows up close: {:.1}k triangles on average", bark.iter().map(|b| b.2).sum::<u32>() as f32 / 3e3 / VARIANTS as f32);
    let casters = near::Casters::new(&gpu, &g_buf, &inst, &near, &mesh_mod, bark, &grass_src, &grass_cells, &grass_lists[..3]);
    let mut bg_mesh_pre = Vec::new();
    let bg_mesh: Vec<view::Bound> = (0..3 * VARIANTS as u32)
        .map(|i| {
            let v = i % VARIANTS as u32;
            let slot = i / VARIANTS as u32 * 16 + v;
            let vs = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("variant select"), contents: bytemuck::cast_slice(&{
                let t = bark_tint[vmat[v as usize]];
                [slot, t[0].to_bits(), t[1].to_bits(), t[2].to_bits()]
            }), usage: wgpu::BufferUsages::UNIFORM });
            let pre = landmap::bind(&d, &wgpu::BindGroupDescriptor {
                label: Some("mesh depth"),
                layout: &pipe_mesh_pre.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: near_list.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 10, resource: vs.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&bark_alb[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(&leaf_tex[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 18, resource: wgpu::BindingResource::TextureView(&bare_tex[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::Sampler(&msamp) },
                ],
            });
            bg_mesh_pre.push(pre);
            landmap::bind(&d, &wgpu::BindGroupDescriptor {
                label: Some("mesh"),
                layout: &pipe_mesh.get_bind_group_layout(0),
                entries: &[&[
                    wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 2, resource: near_list.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 10, resource: vs.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(&bark_alb[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 14, resource: wgpu::BindingResource::TextureView(&bark_nrm[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 15, resource: wgpu::BindingResource::TextureView(&leaf_tex[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 18, resource: wgpu::BindingResource::TextureView(&bare_tex[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 16, resource: wgpu::BindingResource::Sampler(&msamp) },
                    wgpu::BindGroupEntry { binding: 17, resource: wgpu::BindingResource::TextureView(&leaf_nrm[vmat[v as usize]]) },
                    wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
                    wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
                    wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
                ][..], &shadow_both_entry[..], &ray_entry[..]].concat(),
            })
        })
        .collect();

    // CPU copy of the generated forest (only needed for offline Director / video / shots modes; fly mode reads live GPU inst_buf directly)
    let cpu_inst: Vec<[u32; 4]> = if need_cpu_inst {
        let size = n_inst as u64 * 16;
        let stg = d.create_buffer(&wgpu::BufferDescriptor { label: Some("inst readback"), size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut e = d.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(&inst, 0, &stg, 0, size);
        gpu.queue.submit(Some(e.finish()));
        stg.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&gpu);
        let v = bytemuck::cast_slice::<u8, [u32; 4]>(&stg.slice(..).get_mapped_range().unwrap()).to_vec();
        stg.unmap();
        v
    } else {
        Vec::new()
    };
    LoadProgress::set(progress, 0.86, "Compiling post-processing & shadow passes...", "TAA, bloom, mist & AO");

    // targets
    let tex = |label: &str, fmt: wgpu::TextureFormat, samples: u32, usage: wgpu::TextureUsages| {
        d.own_texture(view::Kind::Drawn(view::SCENE), &wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format: fmt, usage, view_formats: &[] })
    };
    let msaa = tex("msaa", fmt, msaa_n, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
    let hdr_tex = tex("hdr", fmt, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
    let hdr_view = hdr_tex.create_view(&Default::default());
    let out_fmt = wgpu::TextureFormat::Rgba8UnormSrgb;
    let resolve = d.own_texture(view::Kind::Drawn(view::DISPLAY), &wgpu::TextureDescriptor { label: Some("display"), size: wgpu::Extent3d { width: full_w, height: full_h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: out_fmt, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
    let post_view = resolve.create_view(&Default::default());
    // post: bloom chain + tone mapping
    let lin = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let nbloom = 6u32;
    let bloom_tex = d.own_texture(view::Kind::Drawn(|s| [(s.rw / 2).max(64), (s.rh / 2).max(64)]), &wgpu::TextureDescriptor {
        label: Some("bloom"),
        size: wgpu::Extent3d { width: (w / 2).max(64), height: (h / 2).max(64), depth_or_array_layers: 1 },
        mip_level_count: nbloom,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let bloom_views: Vec<wgpu::TextureView> = (0..nbloom).map(|m| bloom_tex.create_view(&wgpu::TextureViewDescriptor { base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
    let blur_mod = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("blur"), source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()) });
    let mk_blur = |fs: &str, blend: Option<wgpu::BlendState>| {
        d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some(fs),
            layout: None,
            vertex: wgpu::VertexState { module: &blur_mod, entry_point: Some("vs_blur"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &blur_mod, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend, write_mask: wgpu::ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        })
    };
    let pipe_down = mk_blur("fs_down", None);
    let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
    let pipe_up = mk_blur("fs_up", Some(wgpu::BlendState { color: add, alpha: add }));
    let blur_bg = |pipe: &wgpu::RenderPipeline, v: &wgpu::TextureView| {
        landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("blur"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(v) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&lin) }],
        })
    };
    let depth = tex("depth", wgpu::TextureFormat::Depth32Float, msaa_n, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
    let cloud_mod = shader(&gpu, "volumetric clouds", include_str!("cloud.wgsl"));
    let pipe_cloud = d.render_pipe(&wgpu::RenderPipelineDescriptor {
        label: Some("cloud"),
        layout: None,
        vertex: wgpu::VertexState { module: &cloud_mod, entry_point: Some("vs_cloud"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &cloud_mod,
            entry_point: Some("fs_cloud"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let bg_cloud = view::Bound::new(d, &wgpu::BindGroupDescriptor {
        label: Some("volumetric clouds"),
        layout: &pipe_cloud.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) },
            cloud_full[0].clone(),
            cloud_full[1].clone(),
            cloud_full[2].clone(),
        ],
    });
    let underwater = underwater::Underwater::new(&gpu, w, h, fmt, &g_buf, &hmap, &depth, &hdr_view, &lin, gi.samp(), &land, &ocean, &clouds);
    // [0] reads the post-underwater HDR frame (for the first halving), [i] reads bloom mip i - 1; the up pass uses the same layout
    let bg_bloom_hdr = blur_bg(&pipe_down, &hdr_view);
    let mut bg_bloom = vec![blur_bg(&pipe_down, &underwater.out_view)];
    for m in 0..nbloom as usize {
        bg_bloom.push(blur_bg(&pipe_down, &bloom_views[m]));
    }
    let bg_bloom_up: Vec<view::Bound> = (0..nbloom as usize).map(|m| blur_bg(&pipe_up, &bloom_views[m])).collect();
    let hiz_mod = shader(&gpu, "occlusion map", include_str!("hiz.wgsl"));
    let pipe_hiz = ["hiz_a", "hiz_b"].map(|f| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &hiz_mod, entry_point: Some(f), compilation_options: Default::default(), cache: None }));
    let bg_hiz: [view::Bound; 2] = std::array::from_fn(|i| {
        let src = if i == 0 { wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) } } else { wgpu::BindGroupEntry { binding: 51, resource: wgpu::BindingResource::TextureView(&hiz_views[0]) } };
        landmap::bind(&d, &wgpu::BindGroupDescriptor { label: Some("occlusion map"), layout: &pipe_hiz[i].get_bind_group_layout(0), entries: &[src, wgpu::BindGroupEntry { binding: 50, resource: wgpu::BindingResource::TextureView(&hiz_views[i]) }] })
    });
    // ambient occlusion: [0] raw, [1] blurred (cleared white once at init for RT mode)
    let ao_fmt = wgpu::TextureFormat::R8Unorm;
    let ao_half_fmt = wgpu::TextureFormat::Rg16Float; // occlusion and the depth it was found at (ssao.wgsl)
    let ao_views: [wgpu::TextureView; 2] = std::array::from_fn(|i| {
        let k = 2 - i as u32; // half size, then full
        d.own_texture(view::Kind::Past([view::HALF, view::SCENE][i]), &wgpu::TextureDescriptor {
            label: Some("ao"),
            size: wgpu::Extent3d { width: w.div_ceil(k), height: h.div_ceil(k), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if i == 0 { ao_half_fmt } else { ao_fmt },
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
    });
    view::white(&gpu, &ao_views);
    let mk_ao = |label: &str, src: &str, fs: &str, fmt: wgpu::TextureFormat| {
        let m = shader(&gpu, label, src);
        d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: None,
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs_ao"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            multiview_mask: None,
            cache: None,
        })
    };
    let pipe_ao = mk_ao("ao", include_str!("ssao.wgsl"), "fs_ao", ao_half_fmt);
    let pipe_aoblur = mk_ao("ao blur", include_str!("ssaoblur.wgsl"), "fs_blur", ao_fmt);
    // mist and light shafts: [0] at half size, [1] full
    let mist_fmt = wgpu::TextureFormat::Rgba16Float;
    let mist_views: [wgpu::TextureView; 2] = std::array::from_fn(|i| {
        let k = 2 - i as u32;
        let extra = if i == 1 { wgpu::TextureUsages::STORAGE_BINDING } else { wgpu::TextureUsages::empty() };
        d.own_texture(view::Kind::Past([view::HALF, view::SCENE][i]), &wgpu::TextureDescriptor {
            label: Some("mist"),
            size: wgpu::Extent3d { width: w.div_ceil(k), height: h.div_ceil(k), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: mist_fmt,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | extra,
            view_formats: &[],
        })
        .create_view(&Default::default())
    });
    let pipe_mist = mk_ao("mist", include_str!("mist.wgsl"), "fs_mist", mist_fmt);
    let mistblur_mod = shader(&gpu, "mist blur", include_str!("mistblur.wgsl"));
    let pipe_mistblur = d.compute_pipe(&wgpu::ComputePipelineDescriptor {
        label: Some("mist blur"),
        layout: None,
        module: &mistblur_mod,
        entry_point: Some("cs_blur"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bg_mist = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("mist"),
        layout: &pipe_mist.get_bind_group_layout(0),
        entries: &[&[
            wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) },
            wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
            wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(&land) },
        ][..], &shadow_both_entry[..], &cloud_sh[..], &ray_entry[..]].concat(),
    });
    let bg_mistblur = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("mist blur"),
        layout: &pipe_mistblur.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) },
            wgpu::BindGroupEntry { binding: 41, resource: wgpu::BindingResource::TextureView(&mist_views[0]) },
            wgpu::BindGroupEntry { binding: 42, resource: wgpu::BindingResource::TextureView(&mist_views[1]) },
        ],
    });
    let bg_ao = landmap::bind(d, &wgpu::BindGroupDescriptor {
        label: Some("ao"),
        layout: &pipe_ao.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() }, wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) }],
    });
    let bg_aoblur = landmap::bind(&d, &wgpu::BindGroupDescriptor {
        label: Some("ao blur"),
        layout: &pipe_aoblur.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 40, resource: wgpu::BindingResource::TextureView(&depth) }, wgpu::BindGroupEntry { binding: 41, resource: wgpu::BindingResource::TextureView(&ao_views[0]) }, wgpu::BindGroupEntry { binding: 42, resource: wgpu::BindingResource::Sampler(&d.create_sampler(&Default::default())) }],
    });
    let post_mod = shader(&gpu, "post", include_str!("post.wgsl"));
    let pipe_post = d.render_pipe(&wgpu::RenderPipelineDescriptor {
        label: Some("post"),
        layout: None,
        vertex: wgpu::VertexState { module: &post_mod, entry_point: Some("vs_post"), compilation_options: Default::default(), buffers: &[] },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &post_mod, entry_point: Some("fs_post"), compilation_options: Default::default(), targets: &[Some(out_fmt.into())] }),
        multiview_mask: None,
        cache: None,
    });
    let post_bg = |scene: &wgpu::TextureView| {
        landmap::bind(&d, &wgpu::BindGroupDescriptor {
            label: Some("post"),
            layout: &pipe_post.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 30, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 31, resource: wgpu::BindingResource::Sampler(&lin) },
                wgpu::BindGroupEntry { binding: 32, resource: wgpu::BindingResource::TextureView(&bloom_views[0]) },
                wgpu::BindGroupEntry { binding: 38, resource: wgpu::BindingResource::TextureView(&bloom_views[3]) },
                wgpu::BindGroupEntry { binding: 41, resource: wgpu::BindingResource::TextureView(&ao_views[1]) },
                wgpu::BindGroupEntry { binding: 96, resource: wgpu::BindingResource::TextureView(&mist_views[1]) },
            ],
        })
    };
    let bg_post = post_bg(&underwater.out_view);
    let rain = weather::Rain::new(&gpu, wgpu::TextureFormat::Rgba16Float, &depth, &[&[wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() }][..], &ray_entry[..]].concat());
    let birds = birds::Birds::new(&gpu, fmt, depth_state(true, wgpu::CompareFunction::Greater), ms(true), &depth, &g_buf, &ocean.entries(&[165, 167]), &[&[
        wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
        wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
        wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
    ][..], &shadow_both_entry[..], &ray_entry[..]].concat());
    let walls = towns::Look3 { g: &g_buf, fmt, depth: depth_state(true, wgpu::CompareFunction::Greater), ms: ms(false), scene: &[&[
        wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
        wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
        wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
        wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(&land) },
    ][..], &shadow_both_entry[..], &ray_entry[..], &cloud_sh[..]].concat() };
    let homes = towns::Homes::new(&gpu, &walls);
    let rooms = homes.as_ref().map(|h| rooms::Rooms::new(&gpu, &walls, h));
    let country = country::Country::new(&gpu, &walls);
    let lamps = lamps::Lamps::new(&gpu, &g_buf, fmt, msaa_n);
    let yards = yards::Yards::new(&gpu, &walls);
    let bg_post_hdr = post_bg(&hdr_view);
    let mut taa = taa::Taa::new(&gpu, &g_buf, &hdr_view, &underwater.out_view, &depth, full_w, full_h);
    taa.fsr = fsr::Fsr::new(&gpu, &g_buf, &hdr_view, &underwater.out_view, &depth, &taa.trail, None, full_w, full_h);
    let bg_post_taa: Vec<_> = taa.views.iter().chain(taa.fsr.as_ref().map(|f| &f.out)).map(|v| post_bg(v)).collect();
    let bpr = (full_w * 4 + 255) / 256 * 256;
    let frame_rb = d.create_buffer(&wgpu::BufferDescriptor { label: Some("frame_rb"), size: (bpr * full_h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });

    // Tiny compute gather: collects live tree instances around the player from the streaming GPU torus `inst`
    let tnear_src = format!(
        "@group(0) @binding(0) var<uniform> q: vec4<f32>;\n\
         @group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;\n\
         @group(0) @binding(2) var<storage, read_write> out: array<vec4<u32>>;\n\
         @compute @workgroup_size(1) fn tnear() {{\n\
             let n = {}i;\n\
             let cell = {:.1};\n\
             let cx0 = i32(floor(q.x / cell));\n\
             let cz0 = i32(floor(q.y / cell));\n\
             let rad = q.z;\n\
             let cells = min(i32(q.w), 12i);\n\
             var count = 0u;\n\
             for (var dz = -cells; dz <= cells; dz++) {{\n\
                 for (var dx = -cells; dx <= cells; dx++) {{\n\
                     let sx = (((cx0 + dx) % n) + n) % n;\n\
                     let sz = (((cz0 + dz) % n) + n) % n;\n\
                     let t = inst[u32(sz) * {}u + u32(sx)];\n\
                     let y = bitcast<f32>(t.y);\n\
                     if (y < -1.0e6) {{ continue; }}\n\
                     let px = bitcast<f32>(t.x);\n\
                     let pz = bitcast<f32>(t.z);\n\
                     if (length(vec2<f32>(px - q.x, pz - q.y)) <= rad && count < {}u) {{\n\
                         count += 1u;\n\
                         out[count] = t;\n\
                     }}\n\
                 }}\n\
             }}\n\
             out[0] = vec4<u32>(count, 0u, 0u, 0u);\n\
         }}\n",
        GRID, CELL, GRID, MAX_T
    );
    let tnear_mod = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("tnear"), source: wgpu::ShaderSource::Wgsl(tnear_src.into()) });
    let pipe_tnear = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("tnear"), layout: None, module: &tnear_mod, entry_point: Some("tnear"), compilation_options: Default::default(), cache: None });
    let tnear_q = d.create_buffer(&wgpu::BufferDescriptor { label: Some("tnear q"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let tnear_bytes = ((1 + MAX_T) * 16) as u64;
    let tnear_out = d.create_buffer(&wgpu::BufferDescriptor { label: Some("tnear out"), size: tnear_bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let bg_tnear = landmap::bind(&d, &wgpu::BindGroupDescriptor {
        label: Some("tnear"),
        layout: &pipe_tnear.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: tnear_q.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: tnear_out.as_entire_binding() },
        ],
    });

    // nothing above needs the ground's own shaders, which take the driver the longest by far
    LoadProgress::set(progress, 0.88, "Getting the ground ready for your graphics card...", "");
    let (_, [pipe_sky, pipe_land_sea]) = job_terrain.get::<2>();
    let (_, [pipe_inland]) = job_inland.get::<1>();
    let (_, [pipe_plain]) = job_plain.get::<1>();
    let pipe_terrain = [pipe_inland, pipe_land_sea];
    let bg_sky = one(&pipe_sky);
    let sun_entry: Vec<wgpu::BindGroupEntry> = rt_sun.iter().map(|s| wgpu::BindGroupEntry { binding: 139, resource: wgpu::BindingResource::TextureView(&s.view) }).collect();
    // k: inland, with the sea, plain ground
    let bg_ground: [[view::Bound; 3]; 2] = [0, 1].map(|slot| {
        let refl_entries: [wgpu::BindGroupEntry; 2] = match &rt_refl {
            Some(rr) => rr.entries_for(slot),
            None => [
                wgpu::BindGroupEntry { binding: 195, resource: wgpu::BindingResource::TextureView(&refl_fb_view) },
                wgpu::BindGroupEntry { binding: 196, resource: wgpu::BindingResource::Sampler(&refl_fb_smp) },
            ],
        };
        [0, 1, 2].map(|k| {
            let mut all = [&[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::Sampler(&shadow_samp) },
                wgpu::BindGroupEntry { binding: 11, resource: hmap.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 23, resource: fmip.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 33, resource: wgpu::BindingResource::TextureView(&mat_alb) },
                wgpu::BindGroupEntry { binding: 34, resource: wgpu::BindingResource::TextureView(&mat_nrm) },
                wgpu::BindGroupEntry { binding: 39, resource: wgpu::BindingResource::TextureView(&mat_sur) },
                wgpu::BindGroupEntry { binding: 47, resource: mat_tab.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 35, resource: wgpu::BindingResource::Sampler(&mat_samp) },
                wgpu::BindGroupEntry { binding: 46, resource: wgpu::BindingResource::TextureView(&pre_view) },
                wgpu::BindGroupEntry { binding: 199, resource: tile_z.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 74, resource: wgpu::BindingResource::TextureView(&relief.view) },
                wgpu::BindGroupEntry { binding: 75, resource: relief.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 52, resource: wgpu::BindingResource::TextureView(gi.up()) },
                wgpu::BindGroupEntry { binding: 53, resource: wgpu::BindingResource::TextureView(gi.down()) },
                wgpu::BindGroupEntry { binding: 54, resource: wgpu::BindingResource::Sampler(gi.samp()) },
                wgpu::BindGroupEntry { binding: 89, resource: wgpu::BindingResource::TextureView(&near.sun) },
                wgpu::BindGroupEntry { binding: 90, resource: near.ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 91, resource: wgpu::BindingResource::TextureView(&near.sky) },
                wgpu::BindGroupEntry { binding: 94, resource: wgpu::BindingResource::TextureView(&land) },
            ][..], &shadow_t_entry[..], &ray_entry[..], &cloud_sh[..], &refl_entries[..], &sun_entry[..], &site.entries(&[130, 131, 132, 133, 134, 135, 136, 137])[..], &ocean.entries(&[165, 166, 167])[..], &shore.entries(&[168, 169, 176, 177, 178, 179][..if k == 1 { 6 } else { 0 }])[..]].concat();
            if k == 2 {
                all.retain(|e| PLAIN_USES[rt_sun.is_some() as usize].contains(&e.binding));
            }
            landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("terrain"), layout: &if k == 2 { &pipe_plain } else { &pipe_terrain[k] }.get_bind_group_layout(0), entries: &all })
        })
    });
    let [[b0, b1, b2], [b3, b4, b5]] = bg_ground;
    let (bg_terrain, bg_plain) = ([[b0, b1], [b3, b4]], [b2, b5]);
    let prof = prof::Prof::new(&gpu);
    drop(cloud_sh);
    drop(cloud_full);
    drop(sun_entry);
    drop(ray_entry);
    drop(ray_world);
    drop(ray_chars);
    let shore_under = (shore.under_c.clone(), shore.under_d.clone());
    let here = view::Here {
        focus: Default::default(), touch: std::cell::Cell::new([[0.0; 4]; 8]), cut: Default::default(), fov: Default::default(), lo: std::cell::Cell::new(Vec3::ZERO),
        gorg: std::cell::Cell::new(glam::DVec2::ZERO), relief, site, shore, tess, props, flora, ggen_state: Default::default(),
        lakes: Default::default(), casc: std::cell::RefCell::new([(Vec3::ZERO, [[0.0; 4]; 4], false, Vec3::Y, 1.0); 3]),
        dirty: std::cell::Cell::new([true; 3]), shadow_all, shadow_views, near, gi, land, land_tex, land_prev: land_prev.tex, land_u,
        land_state: std::cell::Cell::new(None), land_night: std::cell::Cell::new(false), around, canopy: canopy::Canopy::new(&gpu, &inst, &variants), scrolls: Default::default(),
    };
    let forests = [0; 2].map(|_| view::Forest::new(inst.clone(), inf_meta.clone(), 0));
    let view = view::View {
        w: full_w, h: full_h, rw: w, rh: h, msaa, hdr_view, depth, pre_view, ao_views, mist_views, mist_zero: std::cell::Cell::new(false),
        bloom_views, under: [shore_under.0, shore_under.1], underwater, rt_refl, rt_sun, resolve: resolve.tex, post_view, frame_rb, bpr, taa, prev_cam: std::cell::Cell::new(None), here: Some(Box::new(here)),
    };
    Renderer {
        view,
        birds: std::cell::RefCell::new(birds),
        homes,
        country,
        yards,
        rooms,
        lamps,
        weather: Default::default(),
        rain,
        motes: motes::Motes::new(&gpu, wgpu::TextureFormat::Rgba16Float),
        cloud_way: Default::default(),
        moved: Default::default(),
        vfx: (vfx, vaut),
        year: std::cell::Cell::new(year),
        pipe_tnear, bg_tnear, tnear_q, tnear_out,
        pipe_plain, bg_plain, how_ground: Default::default(),
        grass_patch, years: Default::default(), raw_near: Default::default(), perches, variants_c: variants, gpu, fov_y: 60f32.to_radians(), n_inst: std::cell::Cell::new(n_inst), forests, halves, pipe_gen, bg_gen, pipe_cgen, bg_cgen, rr_buf, variants, vcol, pipe_grass, pipe_petal, bg_grass, pipe_gcull, bg_gcull, grass_args, pipe_mist, bg_mist, pipe_mistblur, bg_mistblur, pipe_ao, pipe_aoblur, bg_ao, bg_aoblur, pipe_ggen, bg_ggen, pgen: std::cell::Cell::new(1.0), lgen: std::cell::Cell::new(1.0), rgen: std::cell::Cell::new(1.0), g_buf, args, args_rb, pipe_count, pipe_prefix, pipe_scatter, bins, near_args, occlusion: std::env::var("OCCLUSION").map(|s| s != "0").unwrap_or(true), prev_buf, pipe_hiz, bg_hiz, mesh_idx, mesh_vb, mesh_ib, pipe_mesh, pipe_mesh_pre, bg_mesh, bg_mesh_pre, cpu_inst, force_shadow: std::cell::Cell::new(false), sun: std::cell::Cell::new(Vec3::new(0.62, 0.60, 0.50)), shadows: std::env::var("SHADOWS").map(|s| s != "0").unwrap_or(true), pipe_scull, pipe_shadow, bg_scull, bg_shadow, sargs, bg_cull, ocean, prof, pipe_land_cs, bg_land_cs, pipe_land, bg_land, live: Default::default(), last: Default::default(), seen: Default::default(), seen_busy: Default::default(), seen_done: Default::default(), casters, pipe_sky, bg_sky, pipe_terrain, bg_terrain, pipe_tilemax, bg_tilemax, bg_mips, pipe_cmip_up, pipe_far, pipe_finf, bg_finf, pipe_ginf, bg_ginf, bg_far,
        pipe_tree, bg_tree, msaa_n,
        params: std::cell::RefCell::new(start), world_key: std::cell::RefCell::new(start.world_key()), bg_cloud, pipe_cloud, pipe_post, bg_post, bg_post_hdr, bg_post_taa, rays, pipe_down, pipe_up, bg_bloom, bg_bloom_hdr, bg_bloom_up,
    }
}

// The mesh for trees at mid distance, made from the full one: no twigs, and only every nth leaf card, flat and larger so the crown stays
// as full. Stems thinner than `stem` / 255 m go. Vertices are 48 bytes: position, normal, tangent, uv, then colour (red = radius of the stem) with the material in alpha.
fn light_mesh(vb: &[u8], ib: &[u8], stem: u8, nth: usize, grow: f32) -> (Vec<u8>, Vec<u32>) {
    const S: usize = 48;
    let at = |i: usize| -> Vec3 { Vec3::from_array(std::array::from_fn(|k| f32::from_le_bytes(vb[i * S + k * 4..i * S + k * 4 + 4].try_into().unwrap()))) };
    let (red, leaf) = (|i: usize| vb[i * S + 44], |i: usize| vb[i * S + 47] != 0);
    let nv = vb.len() / S;
    let thick = (0..nv).filter(|&i| !leaf(i)).map(red).max().unwrap_or(0);
    let keep = stem.min(thick / 4).max(1);
    let (mut out, mut idx) = (Vec::new(), Vec::new());
    let mut map = vec![u32::MAX; nv];
    for t in ib.chunks_exact(12) {
        let t: [usize; 3] = std::array::from_fn(|k| u32::from_le_bytes(t[k * 4..k * 4 + 4].try_into().unwrap()) as usize);
        if t.iter().any(|&i| leaf(i)) || t.iter().all(|&i| red(i) < keep) {
            continue;
        }
        for i in t {
            if map[i] == u32::MAX {
                map[i] = (out.len() / S) as u32;
                out.extend_from_slice(&vb[i * S..i * S + S]);
            }
            idx.push(map[i]);
        }
    }
    // a card is nine vertices in a row: three across, three along
    let first = (0..nv).find(|&i| leaf(i)).unwrap_or(nv);
    for c in (first..nv).step_by(9 * nth) {
        if c + 9 > nv {
            break;
        }
        let base = (out.len() / S) as u32;
        let mid = at(c + 4);
        for k in [0, 2, 6, 8] {
            let o = out.len();
            out.extend_from_slice(&vb[(c + k) * S..(c + k) * S + S]);
            let p = mid + (at(c + k) - mid) * grow;
            out[o..o + 12].copy_from_slice(bytemuck::cast_slice(&p.to_array()));
        }
        idx.extend_from_slice(&[base, base + 2, base + 1, base + 1, base + 2, base + 3]);
    }
    (out, idx)
}

fn fmt_m(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{:.2}M", n as f32 / 1e6)
    } else {
        format!("{}k", n / 1000)
    }
}

#[cfg(windows)]
fn hide_console_if_owned() {
    extern "system" {
        fn GetConsoleWindow() -> *mut core::ffi::c_void;
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
    }
    unsafe {
        let hwnd = GetConsoleWindow();
        if hwnd.is_null() {
            return;
        }
        let mut pids = [0u32; 4];
        let n = GetConsoleProcessList(pids.as_mut_ptr(), 4);
        let force = std::env::var("TREEWORLD_NO_CONSOLE").is_ok();
        // Hide console when double-clicked (n <= 1) or launched from start.bat (TREEWORLD_NO_CONSOLE=1),
        // while preserving stdout when invoked directly from an existing PowerShell / terminal session.
        if force || n <= 1 {
            ShowWindow(hwnd, 0); // SW_HIDE
            CONSOLE_HIDDEN.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
#[cfg(not(windows))]
fn hide_console_if_owned() {}
// Without the console nobody sees why the program is gone: a box says it. Only for the thread that the window lives on; when another one
// breaks, the game is still there and says it itself
#[cfg(windows)]
static CONSOLE_HIDDEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(windows)]
fn say_it_stopped(why: String) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(window: *mut core::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
        fn ClipCursor(rect: *const core::ffi::c_void) -> i32;
    }
    if !CONSOLE_HIDDEN.load(std::sync::atomic::Ordering::Relaxed) || std::thread::current().name() != Some("main") {
        return;
    }
    // (the pointer may be held inside the window)
    unsafe { ClipCursor(std::ptr::null()) };
    // on a thread of its own: the box runs a message loop, and that must not call back into the window that just broke
    let _ = std::thread::spawn(move || {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // (what one can do about it, where that is known)
        let full = why.to_lowercase().contains("memory");
        let help = if full { "The memory of the graphics card is full. Close other programs that use it, an AI server or another game, and start again.\n\n" } else { "" };
        let text = wide(&format!("The game stopped:\n\n{help}{why}\n\nThe whole report is in crash.log in the game's folder."));
        // an error sign, in front of everything
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), wide("DELTAENGINE").as_ptr(), 0x10 | 0x10000 | 0x40000) };
    })
    .join();
}

struct LoadedWorld {
    r: Box<Renderer>,
    player: Option<(creator::Scene, studio::Studio)>,
    who: saves::Who,
    save: Option<saves::Save>, // the game that goes on, as it goes on
    anew: bool,                // its people are not those it was written for
    spawn_xz: glam::Vec2,
    spawn_yaw: f32,
    params: Params,
}

// how much of the picture is really drawn (taa.wgsl works out the rest): --scale, or what the settings say
static SHARE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
fn drawn_share() -> f32 {
    let a: Vec<String> = std::env::args().collect();
    let usual = SHARE.get().copied().unwrap_or(if std::env::var("TAA").is_ok_and(|s| s == "0") { 0.8 } else { 0.67 });
    a.iter().position(|x| x == "--scale").and_then(|i| a.get(i + 1)).and_then(|s| s.parse::<f32>().ok()).unwrap_or(usual).clamp(0.4, 1.0)
}
// A game that goes on among other people: what would lie in their houses goes, and the player stands in the open, as near as can be to where they were
fn settle(s: &mut saves::Save, r: &Renderer) {
    s.settle(towns::built, |p| { let q = world::to_local2(p); downtown::ground(q.x, q.y) as f64 });
    let trunk = |q: glam::Vec2| r.near_trunks(q, 4.0).iter().any(|(p, wide, _)| glam::Vec2::new(p.x, p.z).distance(q) < wide + 0.8);
    let from = world::to_local2(glam::DVec2::new(s.at[0], s.at[1]));
    // (the second one beside the first: the land is there only around those)
    let stand = |s: &mut saves::Save, not: Option<glam::Vec2>| {
        let to = towns::outdoors(from, |q| !trunk(q) && not.is_none_or(|n| n.distance(q) > 1.2)).unwrap_or_else(|| r.find_spawn().0);
        let at = world::to_abs2(to);
        (s.at[0], s.at[1], s.high) = (at.x, at.y, None);
        to
    };
    let first = stand(s, None);
    if let Some(two) = &mut s.second {
        stand(two, Some(first));
    }
}
// Interactive world with instant native GPU loading screen + parallel world & character initialization.
// the folder of the trees that grow at the start. Reads the maps of the world: not before it is known which one is played
fn trees_here() -> String {
    std::env::var("ATLAS_DIR").unwrap_or_else(|_| grove::here().dir.clone())
}
fn fly_with_loading(w: u32, h: u32, start: Params, settings: front::Settings) {
    use gamepad::{BTN_A, BTN_B, BTN_BACK, BTN_DPAD_LEFT, BTN_L3, BTN_RB};
    use seat::{Press, Seat};
    use std::sync::{mpsc, Arc, Mutex};
    use winit::application::ApplicationHandler;
    use winit::event::{DeviceEvent, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::keyboard::{KeyCode, PhysicalKey};
    use winit::window::{CursorGrabMode, Window, WindowId};

    fsr::WANT.store(true, std::sync::atomic::Ordering::Relaxed);
    let gpu = init_gpu();
    let early = Early::new(&gpu);
    let gpu_name = gpu.name.clone();

    let progress = Arc::new(Mutex::new(LoadProgress::new()));
    let (tx, rx) = mpsc::channel::<LoadedWorld>();
    let begin: Box<dyn FnOnce(u32, u32, Option<saves::Save>)> = {
        let gpu_bg = gpu.clone();
        let prog_bg = progress.clone();
        let live_flag = std::env::var("LIVE").map(|s| s != "0").unwrap_or(true);
        Box::new(move |w: u32, h: u32, mut save: Option<saves::Save>| { std::thread::spawn(move || {
            // a game that goes on: its land, and everything counts from near its place, before anything is worked out
            let mut start = start;
            // (whoever begins anew is one of the people who live there, and so is whoever goes on in a game from before anybody was)
            today::begin(folk::Folk::default().clock, &[], &[]);
            if save.is_none() {
                today::starts(1);
            }
            let mut anew = false;
            if let Some(s) = &mut save {
                s.params(&mut start);
                towns::ready(&|p| LoadProgress::people(Some(&prog_bg), p));
                anew = s.strangers(saves::people_of(landmap::dir().as_ref()));
                today::begin(s.clock.unwrap_or(0.0), &s.deeds, &s.falls);
                if s.family.is_empty() { today::starts(1) } else { today::family(&s.family, &s.folder()) }
                grove::choose([s.at[0] as f32, s.at[1] as f32]);
                world::set_org(world::org_near(glam::DVec2::new(s.at[0], s.at[1])));
            }
            let scale = drawn_share();
            let (rw, rh) = ((w as f32 * scale).round() as u32, (h as f32 * scale).round() as u32);
            // Overlap playable character loading (1.3-2.2 s) concurrently with forest atlas/debris loading!
            let gpu_char = gpu_bg.clone();
            let (person, who) = saves::Who::begin(std::path::Path::new(""), save.as_ref());
            let char_handle = std::thread::spawn(move || creator::Scene::new_world(gpu_char, rw, rh, person));

            let r = build_with(gpu_bg, Some(early), w, h, &trees_here(), start, false, Some(&prog_bg));
            r.set_live(live_flag);
            LoadProgress::set(Some(&prog_bg), 0.92, "Finalizing character & world spawn...", "Subdivision skin & ragdoll physics");
            let mut player = char_handle.join().unwrap_or(None);
            if let Some(s) = save.as_mut().filter(|_| anew) {
                settle(s, &r);
            }
            let (spawn_xz, spawn_yaw) = match &save {
                Some(s) => (world::to_local2(glam::DVec2::new(s.at[0], s.at[1])), s.at[2] as f32),
                None => r.find_spawn(),
            };
            // at home, if that is where they get up: a new game, or a new life in one that goes on
            let home = if save.as_ref().is_none_or(|s| s.wakes) { today::me(0).and_then(family::wakes) } else { None };
            let (spawn_xz, spawn_yaw) = home.map_or((spawn_xz, spawn_yaw), |h| (world::to_local2(h.0), h.1));
            if let Some((sc, _)) = &mut player {
                sc.stage.trunks = r.near_trunks(spawn_xz, 22.0);
                sc.stage.trunks_dirty = true;
                match &save {
                    Some(s) => {
                        s.touched(sc);
                        sc.place_world_high(spawn_xz, spawn_yaw, home.map(|h| h.2).or(s.high).unwrap_or(f32::MIN));
                    }
                    None => match home {
                        Some(h) => sc.place_world_high(spawn_xz, spawn_yaw, h.2),
                        None => sc.place_world(spawn_xz, spawn_yaw),
                    },
                }
            }
            LoadProgress::set(Some(&prog_bg), 1.0, "Entering forest...", "");
            pipes::save(&r.gpu.device);
            let _ = tx.send(LoadedWorld { r: Box::new(r), player, who, save, anew, spawn_xz, spawn_yaw, params: start });
        }); })
    };

    // a key on the start screen or in the pause menu
    fn front_key(f: &mut front::Keys, k: KeyCode, again: bool) {
        f.any = true;
        match k {
            KeyCode::ArrowUp | KeyCode::KeyW => f.up = true,
            KeyCode::ArrowDown | KeyCode::KeyS => f.down = true,
            KeyCode::ArrowLeft | KeyCode::KeyA => f.left = true,
            KeyCode::ArrowRight | KeyCode::KeyD => f.right = true,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space if !again => f.ok = true,
            KeyCode::Escape if !again => f.back = true,
            KeyCode::Escape => {}
            KeyCode::Backspace | KeyCode::Delete => f.erase = true,
            _ => f.digit = [KeyCode::Digit0, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9]
                .iter()
                .position(|d| *d == k)
                .or_else(|| [KeyCode::Numpad0, KeyCode::Numpad1, KeyCode::Numpad2, KeyCode::Numpad3, KeyCode::Numpad4, KeyCode::Numpad5, KeyCode::Numpad6, KeyCode::Numpad7, KeyCode::Numpad8, KeyCode::Numpad9].iter().position(|d| *d == k))
                .map(|d| d as u8),
        }
    }

    struct App {
        gpu: Gpu,
        gpu_name: String,
        init_w: u32,
        init_h: u32,
        progress: Arc<Mutex<LoadProgress>>,
        rx: mpsc::Receiver<LoadedWorld>,
        begin: Option<Box<dyn FnOnce(u32, u32, Option<saves::Save>)>>, // starts to load the world for a picture of this size
        want: bool,                       // it shall, as soon as the window has its size
        steady: (f32, (u32, u32)),        // for how long the window has had this size, in seconds
        waiting: Option<LoadedWorld>,     // loaded, not entered yet
        failed: bool,
        front: front::Front,
        sound: sound::Sound,
        front_keys: front::Keys,
        making: Option<making::Making>, // the world from above, while it is made or loaded
        ready: f32, // seconds since it was loaded
        game: String, // the folder of this game in saves/; empty: none yet
        who: saves::Who, // and who is played in it
        anew: bool, // its people are not those it was written for: they are told so when they see the world
        family: family::Family, // of the books
        theirs_too: family::Second, // and whom the second player is in them
        played: f64,  // seconds
        unsaved: f32, // seconds since the last time it was saved
        tell_saved: bool, // the player asked for it and waits to hear of it
        lost: (bool, bool), // the last time it could not be saved; and they were told so when they wanted to leave
        saver: Option<std::thread::JoinHandle<std::io::Result<()>>>,
        entered: f32, // seconds in the world, until the start counts as a good one
        r: Option<Box<Renderer>>,
        win: Option<Arc<Window>>,
        screen: Option<window::Screen>,
        ui_gpu: Option<ui_gpu::UiRenderer>,
        ui_state: ui_kit::UiState,
        atlas: atlas::Atlas, // the map of the world and its people
        atlas_by: usize, // who opened it
        pause: pause::Pause,
        pause_by: usize, // who opened it: it is in their half
        agreed: bool, // the other one does not mind that the world stands still
        joining: Option<mpsc::Receiver<creator::Scene>>, // the second player is being made
        kept: Option<Box<saves::Save>>, // what is known of the second player when there is none
        workshop: bool, // Debug was opened from the pause menu and goes back there
        measure: Option<measure::Measure>, // what the ground costs here is being found out
        clock: f32, // seconds the world has moved: it stands still in the pause
        pads: gamepad::Gamepads,
        keys: std::collections::HashSet<KeyCode>,
        params: Params,
        last: Instant,
        t0: Instant,
        grabbed: bool,
        acc: f32,
        frames: u32,
        fps: f32,
        visible_str: String,
        mouse: (f32, f32),
        mouse_down: bool,
        mouse_pressed: bool,
        mouse_released: bool,
        right_pressed: bool,
        wheel_y: f32,
        me: Seat, // whoever is played with mouse and keyboard, or the controller that plugged in first; for a moment the other one (turn)
        other: Option<Box<Seat>>, // the second player
        player: Option<(creator::Scene, studio::Studio)>, // the person of `me`
        npcs: npc::NpcManager,
        folk: folk::Folk, // the people of the towns
        sun_t: f32, // seconds until the sun moves on
        flock_kind: usize, // of the next flock that is called for
        beast_kind: usize,
        wild: wild::Wild,
        debris_ready: bool,
    }
    const KNOCK: f32 = 1150.0;
    use creator::act::hands;
    impl App {
        // The second player sits where the first one does, until it is turned back. False: there is none
        fn turn(&mut self) -> bool {
            self.player.as_mut().is_some_and(|(sc, _)| seat::turn(&mut self.me, &mut self.other, sc, &mut self.npcs))
        }
        // the same for the second player, if there is one
        fn second<T>(&mut self, f: impl FnOnce(&mut App) -> T) -> Option<T> {
            self.turn().then(|| {
                let x = f(self);
                self.turn();
                x
            })
        }
        fn both(&mut self, f: impl Fn(&mut App)) {
            f(self);
            self.second(f);
        }
        fn table(&mut self) -> Option<seat::Table<'_>> {
            let (sc, st) = self.player.as_mut()?;
            Some(seat::Table { me: &mut self.me, other: &mut self.other, sc, st, npcs: &mut self.npcs, folk: &mut self.folk })
        }
        fn press(&mut self, key: &str, p: Press) {
            let now = self.now_s();
            let Some((says, shakes)) = self.table().map(|mut t| t.press(key, p, now)) else { return };
            if let Some((t, col)) = says {
                self.toast(t, col);
            }
            if let Some((lo, hi, secs)) = shakes {
                self.pads.rumble(self.me.who, lo, hi, secs);
            }
        }
        fn spawn_npcs(&mut self, count: usize) {
            let now_s = self.now_s();
            let fwd_xz = glam::Vec2::new(self.me.yaw.cos(), self.me.yaw.sin());
            let res = if let Some((sc, st)) = &mut self.player {
                self.npcs.spawn_many(count, sc, st, fwd_xz, now_s)
            } else {
                Err("Character not ready yet".to_string())
            };
            let key_lbl = if count > 1 { "Shift+P" } else { "P" };
            match res {
                Ok(msg) => {
                    self.me.last_key = Some((key_lbl.to_string(), msg.clone(), now_s));
                    self.toast(msg, ui_kit::rgba(128, 184, 143, 1.0));
                }
                Err(msg) => {
                    self.toast(msg, ui_kit::rgba(190, 96, 78, 1.0));
                }
            }
        }
        // a herd ahead of the player
        fn spawn_beasts(&mut self) {
            let at = glam::Vec2::new(self.me.pos.x, self.me.pos.z) + glam::Vec2::new(self.me.yaw.cos(), self.me.yaw.sin()) * 32.0;
            let Some(r) = &self.r else { return };
            let mut g = r.birds.borrow_mut();
            let Some(b) = g.as_mut() else { return };
            // asking for a herd switches the animals back on: it would be neither seen nor heard
            b.fauna.on = true;
            let n = b.fauna.put(self.beast_kind, 0, at);
            let name = birds::fauna::Fauna::kinds().nth(self.beast_kind).unwrap_or("");
            drop(g);
            self.toast(if n > 0 { format!("{n} {name}") } else { format!("No room for {name} there") }, ui_kit::PLAYER_COLORS[0]);
        }
        // birds in the air ahead of the player; many: 0 = as the kind likes it
        fn spawn_flock(&mut self, many: usize) {
            let at = glam::Vec2::new(self.me.pos.x, self.me.pos.z) + glam::Vec2::new(self.me.yaw.cos(), self.me.yaw.sin()) * if many > 0 { 140.0 } else { 90.0 };
            let Some(r) = &self.r else { return };
            let mut g = r.birds.borrow_mut();
            let Some(b) = g.as_mut().filter(|b| !b.kinds.is_empty()) else { return };
            let k = self.flock_kind % b.kinds.len();
            let name = b.kinds[k].name.replace('_', " ");
            let n = b.flock_add(k, (many > 0).then_some(many), at);
            let all = b.flocks.many();
            drop(g);
            let msg = if n > 0 { format!("{n} {name} birds  ({} in {} flocks)", all.1, all.0) } else { "The sky is full: clear some flocks first".to_string() };
            self.me.last_key = Some((if many > 0 { "Shift+L" } else { "L" }.to_string(), msg.clone(), self.now_s()));
            self.toast(msg, ui_kit::PLAYER_COLORS[0]);
        }
        fn clear_npcs(&mut self) {
            let now_s = self.now_s();
            let n = if let Some((sc, st)) = &mut self.player {
                self.npcs.clear(sc, st)
            } else {
                0
            };
            let msg = if n > 0 { format!("Cleared {n} NPC{}", if n == 1 { "" } else { "s" }) } else { "No NPCs to clear".to_string() };
            self.me.last_key = Some(("O".to_string(), msg.clone(), now_s));
            self.toast(msg, ui_kit::PLAYER_COLORS[0]);
        }
        // the world is built for a picture of one size: the window's own, unless one was chosen. A window takes a moment to get its
        fn load_world(&mut self) {
            let (long, size) = self.steady;
            let size = if self.init_w > 0 { (self.init_w, self.init_h) } else { size };
            if self.init_w == 0 && (long < 0.25 || size.0 < 640 || size.1 < 360) {
                return;
            }
            if let Some(b) = self.begin.take() {
                front::starting();
                landmap::choose(front::world_dir(self.front.world()));
                println!("picture {} x {}, {:.0} % of it drawn", size.0, size.1, drawn_share() * 100.0);
                b(size.0, size.1, self.front.load.clone());
            }
        }
        fn full_screen(&self, on: bool) {
            if let Some(w) = &self.win {
                w.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
            }
        }
        // F11, anywhere; it holds from the next start on as well
        fn toggle_full_screen(&mut self) {
            let on = self.win.as_ref().is_some_and(|w| w.fullscreen().is_none());
            self.full_screen(on);
            self.front.set.full = on;
            let _ = self.front.set.write();
        }
        // The game goes to the disk. asked: the player wants it now; by itself it happens every three minutes and at the end.
        // Not before everything of the last time is back in the world, and not for a game that has hardly begun
        fn save_game(&mut self, asked: bool) {
            if !self.debris_ready || (!asked && self.game.is_empty() && self.played < 20.0) {
                return;
            }
            // (the end of somebody is not written over the last time they were alive)
            if self.player.as_ref().is_some_and(|p| p.0.hunger.dead()) {
                return;
            }
            self.saved(true);
            if let Some(s) = self.second(|a| a.theirs()).flatten() {
                self.kept = Some(s);
            }
            let (Some(r), Some((sc, _))) = (&self.r, &self.player) else {
                // the world is in (debris_ready) but the character did not load: a save that was asked for says so
                if asked {
                    self.toast("Not saved: the character could not be loaded", ui_kit::rgba(190, 96, 78, 1.0));
                }
                return;
            };
            if self.game.is_empty() {
                self.game = saves::fresh();
            }
            let mut s = saves::Save::of(&self.game, self.front.world(), self.played, [self.me.yaw, self.me.pitch, self.me.orbit_dist], r, &self.wild, &self.folk, &self.params, sc);
            s.far = Some(self.me.above.kept());
            s.second = self.kept.clone();
            self.who.put(std::path::Path::new(""), &mut s);
            self.saver = Some(s.write());
            self.unsaved = 0.0;
            if self.front.set.save != self.game {
                self.front.set.save = self.game.clone();
                let _ = self.front.set.write();
            }
            self.tell_saved = asked;
        }
        // the second player as the game keeps them, while it is their turn
        fn theirs(&mut self) -> Option<Box<saves::Save>> {
            let (sc, _) = self.player.as_ref().filter(|p| !p.0.hunger.dead())?;
            Some(Box::new(saves::Save::theirs([self.me.yaw, self.me.pitch, self.me.orbit_dist], self.me.above.kept(), sc)))
        }
        // did it get there? wait: until it has
        fn saved(&mut self, wait: bool) {
            if !self.saver.as_ref().is_some_and(|h| wait || h.is_finished()) {
                return;
            }
            let tell = std::mem::take(&mut self.tell_saved);
            match self.saver.take().map(|h| h.join().unwrap_or_else(|_| Err(std::io::Error::other("the program broke off")))) {
                Some(Err(e)) => {
                    eprintln!("the game could not be saved: {e}");
                    self.toast(format!("The game could not be saved: {e}"), ui_kit::rgba(190, 96, 78, 1.0));
                    self.lost.0 = true;
                    self.unsaved = self.unsaved.max(150.0); // it is tried again in half a minute
                }
                _ => {
                    self.lost = (false, false);
                    if tell {
                        self.toast("Saved", ui_kit::PLAYER_COLORS[0]);
                    }
                }
            }
        }
        // time goes by for the player's stomach. Who dies of it falls down and lies there for a moment, then it says so
        fn hunger(&mut self, dt: f32) {
            let Some((sc, _)) = self.player.as_mut().filter(|_| self.me.walking) else { return };
            // (dead in the books since last night: of an illness, or of their age)
            if if self.me.who == 0 { self.family.died() } else { self.theirs_too.died() } {
                sc.hunger.die();
            }
            // (and nobody walks about who is locked up)
            if self.me.who == 0 && !sc.hunger.dead() && !self.pause.open && !self.atlas.open && self.family.put_away(self.folk.day()) {
                if self.bag_open() {
                    self.toggle_bag();
                }
                self.set_pause(true);
                return;
            }
            let was = sc.hunger.level();
            let runs = sc.world_runs();
            sc.hunger.step(dt / folk::HOUR, runs);
            let now = sc.hunger.level();
            if now != hunger::Level::Dead {
                if now > was {
                    let hungry = now == hunger::Level::Hungry;
                    let left = sc.hunger.left();
                    self.toast(if hungry { "You are hungry".into() } else { format!("You are starving. Without food you die in {left:.0} hours") }, ui_kit::rgba(190, 96, 78, 1.0));
                }
                return;
            }
            self.me.dead += dt;
            let hour = self.folk.hour();
            let heirs = self.me.who == 0 && self.family.dies(worldsim::people::lineage::How::Hunger, hour);
            // (from a ladder or a jump they come down first: it is tried again)
            let _ = sc.world_death(1);
            if self.bag_open() {
                self.toggle_bag();
            }
            if self.me.who > 0 {
                self.theirs_too.dies(worldsim::people::lineage::How::Hunger, hour);
                return; // (whoever has died here leaves the game a moment later: see the picture)
            }
            if self.me.dead > 4.5 && !self.menu_open() && !self.atlas.open {
                self.front_keys = Default::default();
                self.pause.die(!self.game.is_empty());
                if heirs {
                    self.family.mourns(self.folk.day());
                }
                (self.pause_by, self.agreed) = (0, false);
                self.grab(false);
            }
        }
        // Whoever was played is dead, and it goes on as somebody else, on another morning. The program starts again for it: what has been built in between
        // stands only once the world is loaded anew. False: that did not work
        fn goes_on(&mut self, n: family::Next) -> bool {
            self.saved(true);
            let (Some(r), Some((sc, _))) = (&self.r, &mut self.player) else { return false };
            let person = family::looks(sc, n.who);
            if self.game.is_empty() {
                self.game = saves::fresh();
            }
            let mut s = saves::Save::of(&self.game, self.front.world(), self.played, [self.me.yaw, self.me.pitch, self.me.orbit_dist], r, &self.wild, &self.folk, &self.params, sc);
            s.far = Some(self.me.above.kept());
            s.second = self.kept.clone();
            self.who.put(std::path::Path::new(""), &mut s);
            s.goes_on(n, family::lives_at(n.who), person);
            self.saver = Some(s.write());
            self.saved(true);
            self.front.set.save = self.game.clone();
            let _ = self.front.set.write();
            front::arrived();
            let on = if self.lost.0 { Err("the game could not be saved".to_string()) } else { front::again(false, self.front.set.rays, true).map_err(|e| format!("no second start: {e}")) };
            if let Err(e) = &on {
                self.toast(e.clone(), seat::RED);
            }
            on.is_ok()
        }
        // Time has passed until then, and they get up at home
        fn wakes(&mut self, clock: f64) {
            let hours = (clock - self.folk.clock).max(0.0);
            (self.folk.clock, self.sun_t) = (self.folk.clock + hours, 0.0);
            if let Some(r) = &self.r {
                let mut y = r.year.get();
                y[0] = (start_day() + self.folk.day() as f32).rem_euclid(365.0) + 1.0;
                r.year.set(y);
                r.grow(r.years.get() + (hours / 24.0 / 365.0) as f32);
            }
            self.clear_npcs();
            if let (Some(h), Some((sc, _))) = (today::me(0).and_then(family::wakes), &mut self.player) {
                // (they have eaten there, whatever they had in their hands)
                sc.hunger = Default::default();
                sc.daily.wakes(0, self.folk.day());
                sc.place_world_high(world::to_local2(h.0), h.1, h.2);
                self.me.focus = sc.world_hips() + Vec3::Y * 0.42;
                (self.me.walking, self.me.astray) = (true, false);
                self.sound.moved();
                (self.me.yaw, self.me.pitch) = (h.1.cos().atan2(h.1.sin()), 0.0);
                self.recentre();
                (self.me.arrived, self.me.fade) = (0, 1.0);
            }
            self.set_pause(false);
            self.save_game(false);
        }
        // Before the program ends the game is written down. False: that did not work, and they hear of it for the first time
        fn may_go(&mut self, asked: bool) -> bool {
            self.save_game(asked);
            self.saved(true);
            if self.lost.0 && !std::mem::replace(&mut self.lost.1, true) {
                self.toast("Once more to leave without saving", ui_kit::rgba(190, 96, 78, 1.0));
                return false;
            }
            true
        }
        // Nothing can be drawn any more. The game is made from what is in memory, so it is written down first; then the program says why
        // and ends (the panic goes into crash.log, and into a box where there is no console)
        fn card_lost(&mut self, why: &str) -> ! {
            let playing = self.debris_ready && self.player.is_some();
            if playing {
                self.save_game(true); // (also a game that has hardly begun: it is said to be saved)
                self.saved(true);
            }
            let saved = if !playing {
                ""
            } else if self.lost.0 {
                " The game could not be saved."
            } else {
                " The game is saved."
            };
            panic!("The graphics card stopped answering (a driver reset or update, say).{saved} Start the game again. ({why})");
        }
        // out of the program by the user's own wish
        fn leave(&mut self, el: &ActiveEventLoop) {
            if !self.may_go(false) {
                return;
            }
            front::arrived();
            el.exit();
        }
        // the splash and the start screen, or how far the world is once it has been chosen
        fn show_front(&mut self, el: &ActiveEventLoop, dt: f32, t: f32) {
            let mut k = std::mem::take(&mut self.front_keys);
            if !self.front.gone() {
                self.pads.poll(dt);
                let n = &self.pads.pads[0].nav;
                k.up |= n.up;
                k.down |= n.down;
                k.left |= n.left;
                k.right |= n.right;
                k.ok |= n.confirm;
                k.back |= n.cancel;
                k.any |= n.confirm || n.cancel || n.menu;
            }
            if let Some(w) = &self.win {
                let z = w.inner_size();
                self.steady = if self.steady.1 == (z.width, z.height) { (self.steady.0 + dt, self.steady.1) } else { (0.0, (z.width, z.height)) };
            }
            self.want |= self.front.gone();
            if self.want {
                self.load_world();
            }
            self.ready = if self.waiting.is_some() { self.ready + dt } else { 0.0 };
            // the kept pictures of the world that is being loaded
            if let (true, None, Some(sc)) = (self.front.gone(), &self.making, &self.screen) {
                self.making = making::Making::kept(&self.gpu, sc.format(), self.front.world());
            }
            if let Some(end) = self.making.as_ref().filter(|_| self.front.making()).and_then(|m| m.end()) {
                match end {
                    Ok(_) => {
                        let name = self.making.as_ref().map(|m| m.seed.clone()).unwrap_or_default();
                        self.front.made(&name);
                    }
                    Err(e) => {
                        self.making = None;
                        self.front.unmade(match e {
                            worldsim::End::Broke(s) => format!("The world could not be made: {s}"),
                            worldsim::End::Stopped => String::new(),
                        });
                    }
                }
            }
            if self.front.making() && k.back {
                self.making = None; // it stops by itself then
                self.front.unmade("Stopped. Make this world again and it goes on from the last part that was finished.".into());
                k = Default::default();
            }
            let loading = self.front.gone();
            let (pct, phase, detail) = self.progress.lock().map(|g| (g.pct, g.phase.clone(), g.detail.clone())).unwrap_or((0.0, "Loading...".into(), String::new()));
            let pct = if self.waiting.is_some() { 1.0 } else { pct };
            if let Some(m) = &mut self.making {
                m.step(&self.gpu, dt, pct);
            }
            let mut go = front::Go::Stay;
            if let (Some(sc), Some(ug), Some(w)) = (self.screen.as_mut(), self.ui_gpu.as_mut(), self.win.as_ref()) {
                let sz = w.inner_size();
                sc.fit(&self.gpu, sz.width, sz.height);
                let (sw, sh) = sc.size();
                let ui_in = ui_kit::UiInput { dt, now: t, mouse: self.mouse, mouse_pressed: self.mouse_pressed, ..Default::default() };
                let mut ctx = ui_kit::UiCtx::begin(&mut self.ui_state, ug, &self.pads, ui_in, sw as f32, sh as f32);
                if let (Some(m), true) = (&self.making, loading || self.front.making()) {
                    if loading {
                        m.words(&mut ctx, pct, &phase, "Esc: quit");
                    } else {
                        m.words(&mut ctx, m.part(), "The world is being made", "Esc: stop, it can go on later");
                    }
                } else if loading {
                    ui_proto::draw_loading_screen(&mut ctx, pct, &phase, &detail, &self.gpu_name, t);
                } else {
                    go = self.front.draw(&mut ctx, k, front::Loading { failed: self.failed, gpu: &self.gpu_name });
                }
                let (quads, need_blur) = ctx.finish();
                sc.show_with_ui(&self.gpu, ug, &quads, need_blur, self.making.as_ref().map(|m| m as &dyn atlas::Under));
                self.ui_state.recycle_quads(quads);
                w.request_redraw();
            }
            self.mouse_pressed = false;
            match go {
                front::Go::Stay => {}
                front::Go::Play => self.want = true,
                front::Go::Make(seed) => self.making = self.screen.as_ref().map(|sc| making::Making::life(&self.gpu, sc.format(), seed)),
                front::Go::Full(on) => self.full_screen(on),
                front::Go::Quit => self.leave(el),
                front::Go::Restart { safe, rays, play } => {
                    front::arrived();
                    match front::again(safe, rays, play) {
                        Ok(_) => el.exit(),
                        Err(e) => eprintln!("no second start: {e}"),
                    }
                }
            }
            // a hundred pictures a second are plenty here, the simulation and the shaders need the processor
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
        // seen from above, on foot
        fn from_above(&self) -> bool {
            self.me.over() && self.player.is_some()
        }
        fn toggle_above(&mut self) {
            self.me.above.on = !self.me.above.on;
            self.front.set.above = self.me.above.on;
            if let Err(e) = self.front.set.write() {
                println!("settings.txt could not be written: {e}");
            }
            if let (false, Some((sc, _))) = (self.me.above.on, &self.player) {
                let f = sc.world_facing();
                (self.me.yaw, self.me.pitch) = (f.cos().atan2(f.sin()), -0.14);
            }
            self.grab(!self.menu_open());
            self.toast(if self.me.above.on { "Seen from above" } else { "Over the shoulder" }, ui_kit::PLAYER_COLORS[0]);
        }
        fn grab(&mut self, on: bool) {
            if self.me.who > 0 {
                return; // (the mouse is the first player's)
            }
            // from above the pointer is free: it is what they aim and reach with
            let on = on && !self.from_above();
            if let Some(w) = &self.win {
                if on {
                    let _ = w.set_cursor_grab(CursorGrabMode::Confined).or_else(|_| w.set_cursor_grab(CursorGrabMode::Locked));
                } else {
                    let _ = w.set_cursor_grab(CursorGrabMode::None);
                }
                w.set_cursor_visible(!on);
                self.grabbed = on;
            }
        }
        fn now_s(&self) -> f32 {
            (Instant::now() - self.t0).as_secs_f32()
        }
        fn toast(&mut self, s: impl Into<String>, col: [f32; 4]) {
            let now = self.now_s();
            self.ui_state.toast_to(self.me.who, s, col, now);
        }
        fn refresh_trunks(&mut self, force: bool) {
            let (Some(r), Some((sc, _))) = (&mut self.r, &mut self.player) else { return };
            let me = &mut self.me;
            let wk = self.params.world_key();
            let changed = wk != me.world_key;
            let at = sc.place;
            if changed && !force {
                (me.trunks_asked, me.trunks_at, me.world_key) = (None, glam::Vec2::splat(1.0e9), wk);
                return;
            }
            // (they stand among the trees that the renderer has round their eye)
            let new = r.eye(me.who, |r| {
                if force || changed {
                    me.trunks_asked = None;
                    sc.stage.trunks = r.near_trunks(at, 26.0);
                    if let Some(pr) = &r.props {
                        let near = pr.near_solids(&r.gpu, at, 22.0);
                        sc.stage.found(near);
                    }
                } else if let Some((t, d)) = me.trunks_asked.take_if(|a| a.0.ready(&r.gpu) && a.1.as_ref().is_none_or(|d| d.ready(&r.gpu))) {
                    sc.stage.trunks = r.read_trunks(&t.take().unwrap_or_default(), at, 26.0);
                    if let (Some(pr), Some(d)) = (&r.props, d) {
                        let near = pr.read_solids(&d.take().unwrap_or_default());
                        sc.stage.found(near);
                    }
                } else {
                    // on the way: it is asked for in time, and there some frames later
                    if me.trunks_asked.is_none() && at.distance(me.trunks_at) > 3.2 {
                        me.trunks_asked = Some((r.ask_trunks(at, 26.0), r.props.as_ref().map(|p| p.ask_solids(&r.gpu, at, 22.0))));
                        me.trunks_at = at;
                    }
                    return false;
                }
                true
            });
            if !new {
                return;
            }
            sc.stage.trunks_dirty = true;
            self.npcs.sync_environment(sc);
            if me.trunks_asked.is_none() && (force || changed) {
                me.trunks_at = at;
            }
            me.world_key = wk;
        }
        fn shift(&self) -> bool {
            self.keys.contains(&KeyCode::ShiftLeft) || self.keys.contains(&KeyCode::ShiftRight)
        }
        // anything on the screen that takes the keys away from the person
        fn menu_open(&self) -> bool {
            self.pause.open && (self.pause_by == self.me.who || self.stands_still()) || self.me.who == 0 && self.ui_state.any_drawer_open() || self.measure.is_some()
        }
        // Two players stand still together: the menu alone does not stop the world, the other one has to agree
        fn stands_still(&self) -> bool {
            self.pause.open && (self.other.is_none() || self.agreed)
        }
        // the other one would like to stop
        fn asked(&self) -> bool {
            self.pause.open && self.other.is_some() && self.pause_by != self.me.who
        }
        fn set_pause(&mut self, open: bool) {
            if self.r.is_none() || self.asked() {
                return;
            }
            self.front_keys = Default::default();
            self.pause.turn(open);
            // (nobody can answer without a controller)
            (self.pause_by, self.agreed) = (self.me.who, self.me.who == 0 && !self.pads.pads[1].connected);
            if self.me.who == 0 {
                self.ui_state.players[0].drawer_open = false;
            }
            self.ui_state.players[self.me.who].bag.shut();
            self.grab(!open);
        }
        // the workshop: the sliders, the frame times, the crowd. From the pause menu it goes back there, with F1 back into the game
        fn set_debug(&mut self, open: bool) {
            if self.r.is_none() {
                return;
            }
            if open {
                self.workshop = self.pause.open && !self.asked();
                if !self.asked() {
                    self.pause.turn(false);
                }
                let p = &mut self.ui_state.players[0];
                p.bag.shut();
                p.drawer_open = true;
                self.grab(false);
            } else {
                let back = std::mem::take(&mut self.workshop);
                self.ui_state.players[0].drawer_open = false;
                self.set_pause(back);
            }
        }
        // out of the measuring, with the sliders as they were
        fn where_we_are(&self) -> String {
            let (at, size) = (world::to_abs(self.me.pos), self.r.as_ref().map_or([0; 4], |r| [r.w, r.h, r.rw, r.rh]));
            format!(
                "DELTAENGINE {}, {}\nworld {}, at {:.0} {:.0}, {:.1} m over the ground, looking {:.0} degrees {}; hour {:.1}; {} x {} drawn at {} x {}, rays {}",
                front::VERSION, self.gpu_name, self.front.world(), at.x, at.z, self.me.pos.y - ground(self.me.pos.x, self.me.pos.z), self.me.pitch.to_degrees().abs(), if self.me.pitch < 0.0 { "down" } else { "up" }, self.folk.hour(),
                size[0], size[1], size[2], size[3], if rays::ON.load(std::sync::atomic::Ordering::Relaxed) { "on" } else { "off" }
            )
        }
        fn end_measure(&mut self) -> Option<measure::Measure> {
            let m = self.measure.take()?;
            self.params = m.was();
            if let Some(r) = &self.r {
                r.how_ground.set(0.0);
            }
            Some(m)
        }
        fn toggle_bag(&mut self) {
            if self.r.is_none() || self.player.is_none() || !self.me.walking {
                return;
            }
            if !self.asked() {
                self.pause.turn(false);
            }
            let p = &mut self.ui_state.players[self.me.who];
            let open = !p.bag.open;
            p.bag.shut();
            p.bag.open = open;
            if self.me.who == 0 {
                p.drawer_open = false;
            }
            self.grab(!open);
        }
        fn toggle_atlas(&mut self) {
            let Some(sc) = self.screen.as_ref().filter(|_| self.r.is_some()) else { return };
            // (it has the whole window, whoever opens it)
            self.atlas.toggle(&self.gpu, sc.format());
            self.atlas_by = self.me.who;
            self.pause.hide();
            self.ui_state.players.iter_mut().for_each(|p| p.bag.shut());
            self.ui_state.players[0].drawer_open = false;
            let open = self.atlas.open;
            self.grab(!open);
        }
        fn bag_open(&self) -> bool {
            self.ui_state.players[self.me.who].bag.open
        }
        // what the inventory asks for; the hands do it when it is its turn
        fn order(&mut self, moves: Vec<(creator::act::Thing, hands::To)>) {
            for (t, to) in moves {
                let Some((sc, _)) = self.player.as_mut().filter(|p| !p.0.hunger.dead()) else { return };
                if let Err(why) = hands::order(sc, t, to) {
                    self.toast(why, ui_kit::rgba(190, 96, 78, 1.0));
                }
            }
        }
        // E, G and F mean the same in the inventory, for what the mouse points at
        fn bag_key(&mut self, k: char) {
            let Some((sc, _)) = &self.player else { return };
            let v = ui_bag::view(sc);
            let what = self.ui_state.players[self.me.who].bag.key(&v, k, &|t, to| hands::may(sc, t, to));
            self.order(what.into_iter().collect());
        }
        // Everything that is simulated counts from a place in the world near the player, and that place goes with them (world.rs). It moves
        // while nobody is busy, as everything stored has to move along; being far from it does no harm for a long while
        fn recentre(&mut self) {
            let far = |p: glam::Vec2| p.abs().max_element();
            let here = |s: &Seat| if s.walking { s.focus } else { s.pos };
            // (of two players it is in the middle)
            let mid = self.other.as_ref().map_or(here(&self.me), |o| (here(&self.me) + here(o)) * 0.5);
            let off = far(glam::Vec2::new(mid.x, mid.z));
            if off < 4000.0 {
                return;
            }
            let ready = |sc: &creator::Scene| sc.calm() || off > 7000.0 && sc.on_their_feet() && !sc.bags.moving();
            if self.me.walking && self.player.as_ref().is_some_and(|p| !ready(&p.0)) || self.npcs.guest.as_ref().is_some_and(|g| !ready(&g.scene)) {
                return;
            }
            let old = world::org();
            let new = world::org_near(world::to_abs2(glam::Vec2::new(mid.x, mid.z)));
            let by = (old - new).as_vec2();
            let by3 = Vec3::new(by.x, 0.0, by.y);
            if let Some((sc, _)) = &mut self.player {
                sc.recentre(by);
            }
            self.npcs.guest.iter_mut().for_each(|g| g.scene.recentre(by));
            world::set_org(new);
            for s in std::iter::once(&mut self.me).chain(self.other.as_deref_mut()) {
                s.pos += by3;
                s.focus += by3;
                s.ride.iter_mut().for_each(|r| r.at += by3);
                s.trunks_at += by;
                s.trample.shift(by);
            }
            if let Some((sc, _)) = &mut self.player {
                // from a flight far away they are put down afresh when the flight ends
                self.me.astray = !(self.me.walking || self.me.pos.distance(sc.world_hips()) < 400.0);
                if !self.me.astray {
                    sc.put_back();
                }
                self.npcs.guest.iter_mut().for_each(|g| g.scene.put_back());
                self.npcs.recentre(sc, by);
            }
            if let Some(r) = &self.r {
                if let Some(b) = r.birds.borrow_mut().as_mut() {
                    b.recentre(by3);
                }
            }
            self.sound.moved();
            if self.me.walking {
                self.refresh_trunks(true);
            }
            self.second(|a| a.refresh_trunks(true));
        }
        fn toggle_walk_fly(&mut self) {
            if self.player.is_none() {
                return;
            }
            self.me.walking = !self.me.walking;
            if self.bag_open() {
                self.ui_state.players[self.me.who].bag.shut();
            }
            // (the button for this is in a menu that stays open)
            self.grab(!self.menu_open());
            if self.me.walking {
                let cam_xz = glam::Vec2::new(self.me.pos.x, self.me.pos.z);
                let mut teleported = false;
                let mut refused = false;
                if let Some((sc, _)) = &mut self.player {
                    // they are put down under the camera, but not into the sea, nor on the bed of a lake or a river
                    let (bed, water) = world::land(cam_xz.x, cam_xz.y);
                    let far = cam_xz.distance(sc.place) > 25.0;
                    let footing = bed > 0.5 && water - bed < 1.0;
                    refused = far && !footing;
                    if far && footing {
                        let facing = self.me.yaw.cos().atan2(self.me.yaw.sin());
                        sc.place_world(cam_xz, facing);
                        teleported = true;
                    } else if self.me.astray {
                        let (at, yaw, high) = (sc.place, sc.world_facing(), sc.act.ground());
                        sc.place_world_high(at, yaw, high);
                        teleported = true;
                    }
                    self.me.astray = false;
                    self.me.focus = sc.world_hips() + Vec3::Y * 0.42;
                }
                if teleported {
                    self.sound.moved();
                    self.refresh_trunks(true);
                }
                self.me.pitch = self.me.pitch.clamp(-1.15, 0.85);
                self.toast(if refused { "Character mode: no footing down there, back where you were" } else { "Character mode" }, ui_kit::PLAYER_COLORS[0]);
            } else {
                self.toast("Free-fly mode", ui_kit::PLAYER_COLORS[1]);
            }
        }
        // to a place on the map, on foot: they are put down on a street of it
        fn visit(&mut self, at: (f32, f32), wide: f32) {
            let there = towns::arrive(glam::DVec2::new(at.0 as f64, at.1 as f64), wide);
            let (Some((to, facing)), Some((sc, _))) = (there, &mut self.player) else {
                self.toast("No way leads there", ui_kit::rgba(190, 96, 78, 1.0));
                return;
            };
            sc.place_world(world::to_local2(to), facing);
            self.me.focus = sc.world_hips() + Vec3::Y * 0.42;
            (self.me.walking, self.me.astray) = (true, false);
            self.sound.moved();
            self.me.yaw = facing.cos().atan2(facing.sin());
            self.me.pitch = 0.0;
            if self.me.who == 0 {
                self.recentre(); // (for the second it comes with the next picture)
            }
            if self.atlas.open {
                self.toggle_atlas();
            }
            // the trees and stones there are known when they have been drawn
            (self.me.arrived, self.me.fade) = (0, 1.0);
        }
        // the trees and stones there are known when they have been drawn
        fn arriving(&mut self) {
            if self.me.arrived < 40 {
                self.me.arrived += 1;
                if matches!(self.me.arrived, 3 | 12 | 40) {
                    self.refresh_trunks(true);
                }
            }
        }
        // Somebody asks for the second player, or for them to go. If two do not fit on this card with the full pictures on everything, it goes on
        // with those of half the width: they are loaded with a start, so the game is written down and comes back (TWO: and the second one with it)
        fn asks_for_two(&mut self, el: &ActiveEventLoop) {
            let tight = |r: &Renderer| {
                let d = &r.gpu.device;
                let used = d.generate_allocator_report().map_or(0, |l| l.total_reserved_bytes);
                view::room(d).is_some_and(|room| !view::fits(room, used, [r.w, r.h]))
            };
            let asked = self.other.is_none() && self.joining.is_none() && self.pads.pads.iter().any(|p| p.connected);
            if !asked || tex::half() || !self.r.as_deref().is_some_and(tight) {
                return self.second_player();
            }
            self.front.set.half = true;
            if let Err(e) = self.front.set.write() {
                eprintln!("settings.txt could not be written: {e}");
            }
            std::env::set_var("TWO", "1");
            self.wanted(el, pause::Do::Restart);
            std::env::remove_var("TWO");
        }
        // The second player comes, or goes if they are there. They have the second controller, or the only one there is
        fn second_player(&mut self) {
            if self.other.is_some() {
                return self.part();
            }
            let Some((sc, _)) = self.player.as_mut().filter(|_| self.joining.is_none()) else { return };
            let Some(k) = [1, 0].into_iter().find(|k| self.pads.pads[*k].connected) else {
                return self.toast("There is no controller for a second player", seat::RED);
            };
            if let Some(until) = self.theirs_too.locked() {
                return self.toast(format!("The second player is locked up until {until}"), seat::RED);
            }
            self.pads.join(k);
            let stock = sc.stock();
            // (whoever they are in the books looks like that, if nobody has seen them yet)
            let new = today::me(1).filter(|_| self.kept.is_none()).and_then(|who| family::looks(sc, who));
            let person = self.kept.as_ref().map(|k| k.person.clone()).filter(|p| !p.is_empty()).or(new).or_else(|| std::fs::read_to_string("characters/second.txt").ok());
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos());
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || tx.send(creator::Scene::second(&stock, seed, person.as_deref())));
            self.joining = Some(rx);
            self.toast("The second player is coming", ui_kit::PLAYER_COLORS[1]);
        }
        // they are ready: they stand where they were when they left, or beside the first one
        fn joined(&mut self) {
            let Some(rx) = &self.joining else { return };
            let s = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                s => s.ok(),
            };
            self.joining = None;
            let (Some(mut s), Some((first, st)), Some(r)) = (s, self.player.as_mut(), self.r.as_mut()) else {
                self.pads.part();
                return self.toast("The second player could not be made", seat::RED);
            };
            let cg = st.make_char_gpu(&s.d);
            s.seated(st, &cg);
            let mut seat = Seat::new(1, above::Above::new(self.front.set.above));
            match &self.kept {
                Some(k) => {
                    let (at, yaw) = (world::to_local2(glam::DVec2::new(k.at[0], k.at[1])), k.at[2] as f32);
                    match k.high {
                        Some(h) => s.place_world_high(at, yaw, h),
                        None => s.place_world(at, yaw),
                    }
                    k.far.iter().for_each(|f| seat.above.restore(*f));
                    (seat.yaw, seat.pitch, seat.orbit_dist) = (k.look[0], k.look[1].clamp(-1.15, 0.85), k.look[2].clamp(seat::ORBIT.0, seat::ORBIT.1));
                }
                None => {
                    let (at, yaw, high) = seat::beside(first);
                    s.place_world_high(at, yaw, high);
                    seat.yaw = yaw.cos().atan2(yaw.sin());
                }
            }
            seat.behind(&s);
            (seat.world_key, seat.fade) = (self.me.world_key, 1.0);
            self.npcs.join(first, s, cg);
            self.other = Some(Box::new(seat));
            r.split(if self.front.set.below { view::Way::Over } else { view::Way::Side });
            self.ui_state.split = if r.way() == view::Way::Over { ui_kit::SplitLayout::SplitH2 } else { ui_kit::SplitLayout::SplitV2 };
            let kept = self.kept.clone();
            today::joins();
            self.second(|a| {
                if let (Some(k), Some((sc, _))) = (kept, &mut a.player) {
                    k.belongings(sc);
                }
                a.me.arrived = 0;
                a.toast("You are the second player", ui_kit::PLAYER_COLORS[1]);
            });
        }
        // They leave. What they have with them goes along, and is there again when they come back
        fn part(&mut self) {
            self.second(|a| {
                if let Some(s) = a.theirs() {
                    a.kept = Some(s);
                }
                if let Some((sc, _)) = &mut a.player {
                    sc.stage.gone_with_them();
                }
                a.folk.sits_no_more(1);
            });
            if let Some((sc, _)) = &mut self.player {
                self.npcs.part(sc);
            }
            self.other = None;
            self.pads.part();
            self.ui_state.split = ui_kit::SplitLayout::Single;
            self.ui_state.players[1].bag.shut();
            if self.pause_by == 1 {
                self.pause.turn(false);
            }
            (self.pause_by, self.atlas_by, self.agreed) = (0, 0, false);
            self.toast("The second player has left", ui_kit::PLAYER_COLORS[1]);
        }
        fn reset_player(&mut self) {
            // over the shoulder they are turned to where the camera looks; from above that is always one way, so they stay as they face
            let over = self.from_above();
            if let Some((sc, _)) = &mut self.player {
                let at = sc.place;
                let facing = if over { sc.world_facing() } else { self.me.yaw.cos().atan2(self.me.yaw.sin()) };
                sc.place_world_high(at, facing, sc.act.ground());
                self.me.focus = sc.world_hips() + Vec3::Y * 0.42;
            }
            self.sound.moved();
            self.refresh_trunks(true);
            self.toast("Reset character on terrain", ui_kit::PLAYER_COLORS[0]);
        }
        // What the controller of whoever's turn it is asks for: the menus, what the buttons do, and how they want to go
        fn controls(&mut self, atlas_was: bool, dt: f32) -> seat::Wish {
            let pad = self.pads.pads[self.me.who];
            // Back is the map, from wherever one is; it has the whole screen and the whole controller for itself
            let was_open = self.menu_open() || atlas_was;
            if self.measure.is_some() {
                if pad.nav.cancel || pad.nav.menu {
                    self.end_measure();
                }
            } else if pad.just_pressed(BTN_BACK) && !atlas_was || pad.nav.menu && atlas_was {
                self.toggle_atlas();
            } else if pad.nav.menu && self.asked() {
                self.agreed = !self.agreed;
            } else if pad.nav.menu {
                if self.me.who == 0 {
                    self.workshop = false;
                }
                self.set_pause(!was_open);
            } else if self.me.who == 0 && self.ui_state.any_drawer_open() && pad.nav.cancel {
                self.set_debug(false);
            }
            let was_open = was_open || self.menu_open() || self.atlas.open;
            // the inventory: left on the cross. While it is open the cross and the buttons are its own, the sticks go on walking and looking
            let bag_was = self.bag_open();
            if pad.just_pressed(BTN_DPAD_LEFT) && !bag_was && !was_open {
                self.toggle_bag();
            }
            let bag_open = bag_was || self.bag_open();
            // (nor in the moment a menu closes: the button that closes it is not for the character)
            if pad.connected && !was_open {
                self.me.look(&pad, dt);
                if self.me.walking && !bag_open {
                    for (name, p) in self.me.buttons(&pad, dt) {
                        self.press(name, p);
                    }
                }
            }
            if was_open || bag_open || !pad.connected {
                self.me.x_held = 0.0;
            }
            self.me.rt_was = pad.rt;
            // a click on the stick is enough to run on
            self.me.runs = (self.me.runs || pad.just_pressed(BTN_L3)) && !was_open && pad.lx.hypot(pad.ly) > 0.3;
            seat::Wish { bag: self.bag_open(), ..self.me.wish(&pad, was_open) }
        }
        // the first player's keys and mouse on top of it
        fn keyed(&self, w: seat::Wish) -> seat::Wish {
            if w.menu {
                return w;
            }
            let k = |c: KeyCode| self.keys.contains(&c) as i32 as f32;
            let size = self.screen.as_ref().map_or((1, 1), |s| s.size());
            let vp = self.ui_state.split.part(0, size.0.max(1) as f32, size.1.max(1) as f32);
            seat::Wish {
                ahead: w.ahead + k(KeyCode::KeyW) - k(KeyCode::KeyS),
                side: w.side + k(KeyCode::KeyD) - k(KeyCode::KeyA),
                up: w.up + k(KeyCode::Space) - k(KeyCode::ControlLeft),
                wheel: w.wheel + k(KeyCode::KeyD) - k(KeyCode::KeyA),
                gas: w.gas + k(KeyCode::KeyW) - k(KeyCode::KeyS),
                hand: w.hand || k(KeyCode::Space) > 0.0,
                fast: w.fast || self.shift(),
                slowly: w.slowly && ![KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD].iter().any(|c| self.keys.contains(c)),
                pointer: (glam::Vec2::new((self.mouse.0 - vp.x) / vp.w, (self.mouse.1 - vp.y) / vp.h), vp.w / vp.h),
                ..w
            }
        }
        // What the renderer has to know of whoever's turn it is, before it draws what they see from there
        fn tell(&mut self, cam: &Cam, dt: f32) {
            let over = self.from_above();
            let hour = self.folk.hour();
            // grass and soft foliage bend round feet and bodies and stay down for a moment behind the player
            let mut touch = [[0.0f32; 4]; 8];
            if let Some((sc, _)) = &self.player {
                self.me.trample.step(dt, sc.place, sc.act.ground());
                let hips = sc.world_hips();
                let near = self.npcs.npcs.iter().filter(|n| n.hero_slot.is_some()).map(|n| (n, n.scene.world_hips().distance_squared(hips))).filter(|n| n.1 < 196.0);
                touch = self.me.trample.touch(sc.world_touch_spheres(), near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0.scene.world_touch_spheres()));
            }
            let fov = self.params.get("fov");
            let (Some(r), me, player) = (&mut self.r, &mut self.me, self.player.as_ref().map(|p| &p.0)) else { return };
            me.above.inside(player.and_then(|p| inside::at(p.place, p.act.ground())).map(|i| inside::opened(i.0, i.1)), dt);
            let npcs = &self.npcs;
            r.eye(me.who, |r| {
                r.touch.set(touch);
                r.fov.set(if over || me.ride.is_some() { me.fov(fov) } else { 0.0 });
                r.focus.set(player.map(|p| world::to_abs2(p.place)).filter(|p| towns::off(*p, glam::DVec2::new(cam.pos.x as f64, cam.pos.z as f64)).length() < 90.0));
                r.cut.set(match player {
                    Some(sc) if over => me.above.cut(sc.world_hips(), sc.act.ground(), cam.pos),
                    _ => Default::default(),
                });
                if let (Some(sc), Some(rooms)) = (player, &r.rooms) {
                    let mut o = rooms.others[me.who].borrow_mut();
                    o.clear();
                    sc.stage.models(cam.pos, 34.0, &mut o);
                }
                r.motes.tell(motes::Now::of(r, cam.pos, hour, player, npcs));
            });
        }
        fn does(&mut self, asked: ui_bag::Asked) {
            if asked.close && self.bag_open() {
                self.toggle_bag();
            }
            self.order(asked.moves);
        }
        // why something does not go, and what became of what they did
        fn says(&mut self) {
            let t = self.now_s();
            let Some((sc, _)) = &mut self.player else { return };
            let s = std::mem::take(&mut sc.act.said);
            // (why she gave something up)
            let why = sc.bags.said.take();
            // they have opened a cupboard or a chest: what is in it is seen in the inventory
            let looks = sc.act.hands.looks.take().is_some();
            if !s.is_empty() && (s != self.me.said.0 || t - self.me.said.1 > 2.0) {
                self.me.said = (s.clone(), t);
                self.toast(s, seat::RED);
            }
            if let Some(why) = why {
                self.toast(why, ui_kit::PLAYER_COLORS[self.me.who]);
            }
            if looks && !self.bag_open() && !self.atlas.open && !self.menu_open() {
                self.toggle_bag();
            }
        }
        // what the pause menu asks for
        fn wanted(&mut self, el: &ActiveEventLoop, wants: pause::Do) {
            match wants {
                pause::Do::Stay | pause::Do::Second | pause::Do::Debug => {}
                pause::Do::Resume => self.set_pause(false),
                pause::Do::Map => self.toggle_atlas(),
                pause::Do::Bag => self.toggle_bag(),
                pause::Do::Family => self.family.turn(self.folk.day(), self.pause_by),
                pause::Do::Wakes(clock) => self.wakes(clock),
                pause::Do::Next(n) => if self.goes_on(n) {
                    el.exit();
                },
                pause::Do::Save => self.save_game(true),
                pause::Do::Full(on) => self.full_screen(on),
                pause::Do::Quit => self.leave(el),
                pause::Do::Load => {
                    // (what was still on its way to the disk gets there first)
                    self.saved(true);
                    front::arrived();
                    match front::again(false, self.front.set.rays, true) {
                        Ok(_) => el.exit(),
                        Err(e) => self.toast(format!("No second start: {e}"), seat::RED),
                    }
                }
                pause::Do::Restart | pause::Do::Leave => {
                    // the game is written down first, the next start finds it in settings.txt
                    let on = wants == pause::Do::Restart;
                    if self.may_go(on) {
                        front::arrived();
                        match front::again(false, self.front.set.rays, on) {
                            Ok(_) => el.exit(),
                            Err(e) => self.toast(format!("No second start: {e}"), seat::RED),
                        }
                    }
                }
            }
        }
        fn save_params(&mut self) {
            let msg = match std::fs::write("params.txt", self.params.to_text()) {
                Ok(_) => "Saved params.txt".to_string(),
                Err(e) => format!("Save failed: {}", e),
            };
            self.toast(msg, ui_kit::PLAYER_COLORS[1]);
        }
        fn load_params(&mut self) {
            let msg = match std::fs::read_to_string("params.txt") {
                Ok(t) => {
                    self.params = Params::default();
                    self.params.apply_text(&t);
                    "Loaded params.txt".to_string()
                }
                Err(_) => "No params.txt yet (F5 saves)".to_string(),
            };
            self.toast(msg, ui_kit::PLAYER_COLORS[0]);
        }
    }
    impl ApplicationHandler for App {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            let own = self.init_w == 0;
            let (iw, ih) = if own { (1600, 900) } else { (self.init_w, self.init_h) };
            let attrs = Window::default_attributes().with_title("DELTAENGINE").with_inner_size(winit::dpi::PhysicalSize::new(iw, ih)).with_maximized(own);
            let win = Arc::new(el.create_window(attrs).unwrap());
            // Lightweight 4x4 dark placeholder texture so the GPU SDF loading screen opens in <150ms
            let placeholder = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("loading bg"),
                size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.gpu.queue.write_texture(
                placeholder.as_image_copy(),
                &[12u8, 14, 13, 255].repeat(16),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16), rows_per_image: Some(4) },
                wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 },
            );
            let sc = window::Screen::new(&self.gpu, win.clone(), &placeholder);
            let ug = ui_gpu::UiRenderer::new(&self.gpu, sc.format(), sc.image_view(), (iw, ih));
            self.screen = Some(sc);
            self.ui_gpu = Some(ug);
            self.win = Some(win);
            if self.front.set.full {
                self.full_screen(true);
            }
        }
        fn device_event(&mut self, _: &ActiveEventLoop, _: winit::event::DeviceId, ev: DeviceEvent) {
            if let DeviceEvent::MouseMotion { delta } = ev {
                if self.grabbed && self.r.is_some() && self.measure.is_none() {
                    self.me.yaw += delta.0 as f32 * 0.0022;
                    let (lo, hi) = if self.me.walking { (-1.15, 0.85) } else { (-1.55, 1.55) };
                    self.me.pitch = (self.me.pitch - delta.1 as f32 * 0.0022).clamp(lo, hi);
                }
            }
        }
        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
            match ev {
                WindowEvent::CloseRequested => self.leave(el),
                // keys let go over another window are never reported
                WindowEvent::Focused(false) => {
                    self.keys.clear();
                    (self.me.rmb_down, self.mouse_down) = (false, false);
                    // controllers are reported to every program: the game stops listening until it is in front again
                    self.pads.away = true;
                    self.both(|a| (a.me.x_held, a.me.runs) = (0.0, false));
                }
                WindowEvent::Focused(true) => self.pads.away = false,
                WindowEvent::CursorMoved { position, .. } => {
                    self.mouse = (position.x as f32, position.y as f32);
                    self.me.above.pad = false;
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let dy = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                    };
                    if self.r.is_none() {
                        // the start screen: a step for each event, however fine the wheel is
                        if dy != 0.0 {
                            self.front_keys.wheel -= dy.signum() as i32;
                        }
                        return;
                    }
                    if self.atlas.open || self.bag_open() || self.pause.open && !self.asked() || (self.ui_state.any_drawer_open() && !self.grabbed && self.ui_state.pointer_over_ui) {
                        self.wheel_y += dy;
                    } else if self.from_above() {
                        self.me.above.zoom(dy);
                    } else if self.me.walking {
                        self.me.orbit_dist = (self.me.orbit_dist * 0.90f32.powf(dy)).clamp(seat::ORBIT.0, seat::ORBIT.1);
                    }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if self.r.is_none() {
                        self.mouse_pressed |= state == ElementState::Pressed && button == MouseButton::Left;
                        return;
                    }
                    if state == ElementState::Pressed {
                        let open = self.menu_open() || self.bag_open() || self.atlas.open;
                        if button == MouseButton::Left {
                            if !open && self.me.talk.open() && self.from_above() {
                                self.mouse_pressed = true; // for the panel
                            } else if !open && (self.grabbed || self.from_above()) {
                                // while they talk a click shoves nobody, however the camera looks
                                if self.me.walking && !self.me.talk.open() {
                                    self.me.above.turn = 0.45;
                                    self.press("Left mouse", Press::Push);
                                }
                            } else if !open {
                                // Menu closed: clicking viewport grabs camera, never clicks UI
                                self.grab(true);
                            } else if !self.grabbed {
                                self.mouse_down = true;
                                self.mouse_pressed = true;
                            }
                        } else if button == MouseButton::Right {
                            if !self.grabbed && open {
                                self.right_pressed = true;
                            } else if !open {
                                self.me.rmb_down = true;
                            }
                        }
                    } else if button == MouseButton::Left {
                        self.mouse_down = false;
                        self.mouse_released = true;
                    } else if button == MouseButton::Right {
                        self.me.rmb_down = false;
                    }
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if let PhysicalKey::Code(k) = event.physical_key {
                        if event.state == ElementState::Pressed {
                            if self.r.is_none() {
                                if k == KeyCode::Escape && self.front.gone() {
                                    self.leave(el);
                                }
                                if k == KeyCode::F11 {
                                    if !event.repeat {
                                        self.toggle_full_screen();
                                    }
                                    return;
                                }
                                front_key(&mut self.front_keys, k, event.repeat);
                                return;
                            }
                            if self.atlas.open && k != KeyCode::F11 {
                                // (a key that is held down does not close it again)
                                if event.repeat && matches!(k, KeyCode::KeyM | KeyCode::Escape) && !self.atlas.typing() {
                                    return;
                                }
                                if self.atlas.key(k, event.text.as_deref()) {
                                    self.toggle_atlas();
                                } else {
                                    self.keys.insert(k);
                                }
                                return;
                            }
                            if self.measure.is_some() {
                                if k == KeyCode::Escape {
                                    self.end_measure();
                                }
                                return;
                            }
                            if self.pause.open && !self.asked() && !matches!(k, KeyCode::KeyM | KeyCode::Tab | KeyCode::F1 | KeyCode::F6 | KeyCode::F11) {
                                front_key(&mut self.front_keys, k, event.repeat);
                                return;
                            }
                            let plays = self.me.walking && !self.menu_open();
                            if plays && self.me.talk.open() && !self.bag_open() && self.me.talk.key(k, event.repeat) {
                                return;
                            }
                            match k {
                                KeyCode::F1 if !event.repeat => self.set_debug(!self.ui_state.any_drawer_open()),
                                KeyCode::KeyM if !event.repeat => self.toggle_atlas(),
                                KeyCode::Escape if !event.repeat => {
                                    // back out of what is open; with nothing open the game pauses (there is the way out of it)
                                    if self.asked() {
                                        self.agreed = !self.agreed;
                                    } else if self.bag_open() {
                                        self.toggle_bag();
                                    } else if self.ui_state.any_drawer_open() {
                                        self.set_debug(false);
                                    } else {
                                        self.set_pause(true);
                                    }
                                }
                                KeyCode::Tab if !event.repeat => self.toggle_bag(),
                                KeyCode::KeyI if !event.repeat => self.toggle_bag(),
                                KeyCode::KeyE if !event.repeat && plays => if self.bag_open() { self.bag_key('E') } else { self.press("E", Press::Use) },
                                KeyCode::KeyG if !event.repeat && plays => if self.bag_open() { self.bag_key('G') } else { self.press("G", Press::Down) },
                                KeyCode::KeyF if !event.repeat && plays => if self.bag_open() { self.bag_key('F') } else { self.press("F", Press::Swap) },
                                KeyCode::KeyV if !event.repeat && plays => if self.bag_open() { self.bag_key('V') } else { self.press("V", Press::Search) },
                                KeyCode::F2 if !event.repeat => {
                                    self.front.set.below = !self.front.set.below;
                                    let _ = self.front.set.write();
                                    let msg = if self.front.set.below { "Two players: one above the other" } else { "Two players: side by side" };
                                    // (the halves are made once)
                                    let later = self.r.as_ref().is_some_and(|r| r.halved());
                                    self.toast(format!("{msg}{}", if later { ", from the next start on" } else { "" }), ui_kit::PLAYER_COLORS[0]);
                                }
                                KeyCode::F4 if !event.repeat => self.toggle_walk_fly(),
                                KeyCode::F11 if !event.repeat => self.toggle_full_screen(),
                                // the same picture built the one way and the other, to compare
                                KeyCode::F10 if !event.repeat => {
                                    let f = self.r.as_ref().and_then(|r| r.taa.fsr.as_ref());
                                    f.iter().for_each(|f| f.switch());
                                    let msg = match f {
                                        Some(f) if f.on.get() => format!("{} on", fsr::name().unwrap_or("FSR")),
                                        Some(_) => "Built-in upscaling".to_string(),
                                        None => "FSR is not there: built-in upscaling".to_string(),
                                    };
                                    self.toast(msg, ui_kit::PLAYER_COLORS[0]);
                                }
                                KeyCode::F3 if !event.repeat => {
                                    let p = &mut self.ui_state.players[0];
                                    p.show_anim = !p.show_anim;
                                }
                                KeyCode::KeyX if !event.repeat && self.me.walking => self.press("X", Press::Pace),
                                KeyCode::KeyT if !event.repeat => self.press("T", Press::Ragdoll),
                                KeyCode::Space if !event.repeat && plays => self.press("Space", Press::Jump),
                                KeyCode::KeyH if !event.repeat && plays => self.press("H", Press::Hop),
                                KeyCode::KeyC if !event.repeat && plays => self.press("C", Press::Crouch),
                                KeyCode::KeyJ if !event.repeat && plays => self.press("J", Press::Emote),
                                KeyCode::KeyK if !event.repeat && plays => self.press("K", Press::Fall),
                                // Shift is for running, so the hard one has a key of its own
                                KeyCode::KeyN if !event.repeat && !self.menu_open() => self.press("N", Press::Shove(self.ui_state.players[0].shove_force)),
                                KeyCode::KeyU if !event.repeat && !self.menu_open() => self.press("U", Press::Shove(KNOCK)),
                                KeyCode::KeyP if !event.repeat && !self.menu_open() => self.spawn_npcs(if self.shift() { 10 } else { 1 }),
                                KeyCode::KeyO if !event.repeat && !self.menu_open() => self.clear_npcs(),
                                KeyCode::KeyL if !event.repeat && !self.menu_open() => self.spawn_flock(if self.shift() { 5000 } else { 0 }),
                                KeyCode::KeyB if !event.repeat && self.player.is_some() => {
                                    if let Some((sc, _)) = &mut self.player {
                                        sc.stage.doll = !sc.stage.doll;
                                    }
                                }
                                KeyCode::KeyR if !event.repeat && self.me.walking && !self.menu_open() => self.reset_player(),
                                KeyCode::F5 if !event.repeat => self.save_params(),
                                KeyCode::F6 if !event.repeat => self.save_game(true),
                                KeyCode::F9 if !event.repeat => self.load_params(),
                                KeyCode::F8 if !event.repeat => {
                                    self.params = Params::default();
                                    self.toast("Parameters reset to defaults", ui_kit::PLAYER_COLORS[0]);
                                }
                                _ => {}
                            }
                            self.keys.insert(k);
                        } else {
                            self.keys.remove(&k);
                        }
                    }
                }
                WindowEvent::RedrawRequested => {
                    if let Some(why) = CARD_LOST.get() {
                        self.card_lost(why);
                    }
                    // out of sight nothing holds the frames back, as no picture is put anywhere: the card would run flat out. The world goes on, slower
                    // (33 ms is within what a step may be, so its clock keeps time)
                    let unseen = self.win.as_ref().is_some_and(|w| w.is_minimized() == Some(true));
                    if unseen {
                        std::thread::sleep(std::time::Duration::from_millis(33));
                    }
                    let now = Instant::now();
                    let raw_dt = (now - self.last).as_secs_f32();
                    let dt = raw_dt.min(0.05);
                    self.last = now;
                    let t = (now - self.t0).as_secs_f32();
                    if self.r.is_some() {
                        // (that wait is no sign of a slow card: it must not cost the people their detail)
                        if !unseen {
                            self.npcs.feed_frame_dt(raw_dt);
                        }
                        // timing: the frame time is always kept; the GPU marks and the rest only while the Timing page or its overlay shows
                        let pl = &self.ui_state.players[0];
                        let want = pl.show_timing || (pl.drawer_open && pl.tab == 3) || self.measure.is_some();
                        self.ui_state.timing.push(raw_dt);
                        self.ui_state.timing.on = want;
                        if let Some(r) = &self.r {
                            r.prof.arm(&r.gpu, want, r.live.get(), raw_dt);
                        }
                    }

                    // Check if background world + character loader has finished
                    if self.r.is_none() {
                        if self.waiting.is_none() && self.begin.is_none() && !self.failed {
                            match self.rx.try_recv() {
                                Ok(l) => self.waiting = Some(l),
                                Err(mpsc::TryRecvError::Disconnected) => self.failed = true,
                                Err(mpsc::TryRecvError::Empty) => {}
                            }
                        }
                        if self.failed && self.front.gone() {
                            self.making = None;
                            self.front.fail();
                        }
                        // the story of the world is told to its end, but nobody waits long for it
                        let told = self.making.as_ref().is_none_or(|m| m.told()) || self.ready > 2.5;
                        if let Some(loaded) = if self.front.gone() && told { self.waiting.take() } else { None } {
                            self.making = None;
                            if let (Some(sc), Some(w)) = (self.screen.as_mut(), self.win.as_ref()) {
                                sc.set_image(&loaded.r.gpu, &loaded.r.resolve);
                                let sz = w.inner_size();
                                sc.fit(&loaded.r.gpu, sz.width, sz.height);
                                self.ui_gpu = Some(ui_gpu::UiRenderer::new(&loaded.r.gpu, sc.format(), sc.image_view(), (loaded.r.w, loaded.r.h)));
                            }
                            self.player = loaded.player;
                            self.who = loaded.who;
                            self.params = loaded.params;
                            self.me.world_key = self.params.world_key();
                            self.front.load = loaded.save;
                            self.anew = loaded.anew;
                            if let Some(s) = &self.front.load {
                                if let Some(far) = s.far {
                                    self.me.above.restore(far);
                                }
                                s.sky(&loaded.r, &mut self.wild);
                                if let Some(c) = s.clock {
                                    self.folk.clock = c;
                                }
                                self.folk.known = s.known.iter().copied().collect();
                                if let Some(b) = loaded.r.birds.borrow_mut().as_mut() {
                                    b.fauna.gone = s.gone.iter().copied().collect();
                                }
                                (self.game, self.played) = (s.id.clone(), s.played);
                                (self.me.yaw, self.me.pitch, self.me.orbit_dist) = (s.look[0], s.look[1].clamp(-1.15, 0.85), s.look[2].clamp(seat::ORBIT.0, seat::ORBIT.1));
                                self.kept = s.second.clone();
                            }
                            if let Some((sc, _)) = &self.player {
                                let f = sc.world_hips() + Vec3::Y * 0.42;
                                self.me.focus = f;
                                self.me.pos = f + Vec3::new(0.0, 0.85, -3.5);
                                self.me.walking = true;
                                self.me.trunks_at = loaded.spawn_xz;
                                let _ = loaded.spawn_yaw;
                            } else {
                                let p = Vec3::new(0.0, ground(0.0, 0.0).max(0.0) + 160.0, 0.0);
                                self.me.pos = p;
                                self.me.focus = p;
                                self.me.walking = false;
                            }
                            self.r = Some(loaded.r);
                            self.me.fade = 1.0;
                            self.ui_state.players[0].drawer_open = false;
                            if self.me.walking {
                                self.grab(true);
                            }
                        }
                    }

                    if self.r.is_none() {
                        self.show_front(el, dt, t);
                        return;
                    }
                    // a few seconds in the world: this start has gone well
                    if self.entered >= 0.0 {
                        self.entered += dt;
                        if self.entered > 1.0 && std::env::var_os("TWO").is_some() {
                            std::env::remove_var("TWO");
                            self.second_player();
                            self.toast("Textures are at half their width now: with the full ones two do not fit on this card", ui_kit::PLAYER_COLORS[1]);
                        }
                        if self.entered > 5.0 {
                            self.entered = -1.0;
                            front::arrived();
                        }
                    }

                    self.recentre();
                    // Poll XInput controllers (up to 2 players)
                    self.pads.poll(dt);
                    let events = std::mem::take(&mut self.pads.events);
                    for ev in events {
                        self.toast(ev, ui_kit::PLAYER_COLORS[1]);
                    }
                    self.joined();
                    let pad0 = self.pads.pads[0];
                    let atlas_was = self.atlas.open;
                    let pause_was = self.pause.open;
                    // Menu on a second controller, while there is only one player
                    if self.other.is_none() && self.pads.pads[1].nav.menu && !self.menu_open() && !atlas_was {
                        self.asks_for_two(el);
                    }
                    let wish = self.controls(atlas_was, dt);
                    let wish = [self.keyed(wish), self.second(|a| a.controls(atlas_was, dt)).unwrap_or_default()];
                    let drawer_open = wish[0].menu;

                    // in the pause the world stands still: no time for anybody, the picture alone goes on
                    let paused = self.stands_still();
                    let wdt = if paused { 0.0 } else { dt };
                    self.clock += if paused { 0.0 } else { raw_dt.min(0.25) };
                    if let (Some(m), Some(r)) = (&mut self.measure, &self.r) {
                        match m.step(&r.prof, raw_dt) {
                            Some((p, how)) => {
                                self.params = p;
                                r.how_ground.set(how);
                            }
                            None => {
                                let table = m.table("");
                                let head = self.where_we_are();
                                let done = std::fs::create_dir_all("out").and_then(|_| std::fs::write("out/ground_parts.txt", format!("{head}{table}")));
                                self.end_measure();
                                self.toast(done.map_or_else(|e| format!("out/ground_parts.txt could not be written: {e}"), |_| "Measured: out/ground_parts.txt".into()), ui_kit::PLAYER_COLORS[0]);
                            }
                        }
                    }

                    let k = |c: KeyCode| (!drawer_open && self.keys.contains(&c)) as i32 as f32;
                    let (de, da) = ((k(KeyCode::ArrowUp) - k(KeyCode::ArrowDown)) * 25.0 * dt, (k(KeyCode::ArrowRight) - k(KeyCode::ArrowLeft)) * 40.0 * dt);
                    if de != 0.0 || da != 0.0 {
                        let (e, a) = (self.params.get("sun_elev") + de, (self.params.get("sun_azim") + da).rem_euclid(360.0));
                        self.params.set("sun_elev", e);
                        self.params.set("sun_azim", a);
                    }
                    self.sun_t -= wdt;
                    if self.folk.sun && self.sun_t <= 0.0 {
                        self.sun_t = 0.5;
                        let (e, a) = folk::sun(self.folk.hour());
                        self.params.set("sun_elev", e);
                        self.params.set("sun_azim", a);
                    }
                    if let Some(r) = &self.r {
                        r.set_params(&self.params);
                        r.sun.set(self.params.sun_dir());
                        self.folk.rain = r.weather.get().rain;
                    }

                    let came = match self.table() {
                        Some(mut t) => t.step(wish, paused, dt),
                        None => {
                            self.me.fly(&wish[0], dt);
                            Default::default()
                        }
                    };
                    if came.hours > 0.0 {
                        self.wild.hours += came.hours;
                        self.sun_t = 0.0;
                    }
                    for (who, lo, hi, secs) in came.rumble {
                        self.pads.rumble(who, lo, hi, secs);
                    }
                    for (who, text) in came.says {
                        self.ui_state.toast_to(who, text, ui_kit::PLAYER_COLORS[who.min(1)], t);
                    }
                    for (who, name) in came.dead {
                        self.ui_state.toast_to(who, format!("{name} dead."), seat::RED, t);
                    }
                    if !came.ticked {
                        self.folk.pass(wdt);
                    }
                    if self.me.walking {
                        self.refresh_trunks(false);
                    }
                    let cam = self.me.see(self.player.as_ref().map(|p| &p.0), dt);
                    self.tell(&cam, wdt);
                    let cam2 = self.second(|a| {
                        a.refresh_trunks(false);
                        let cam = a.me.see(a.player.as_ref().map(|p| &p.0), dt);
                        a.tell(&cam, wdt);
                        cam
                    });

                    // what is heard: from where the player's head is, left and right as the picture has them
                    if let Some(r) = &self.r {
                        let hears = |s: &Seat, cam: &Cam| (if s.walking { s.focus } else { cam.pos }, Vec3::new(-cam.fwd.z, 0.0, cam.fwd.x).normalize_or(Vec3::X));
                        let (eye, right) = hears(&self.me, &cam);
                        let one = sound::Hears { eye, right, player: self.player.as_ref().map(|p| &p.0) };
                        let two = self.other.as_ref().zip(cam2.as_ref()).zip(self.npcs.guest.as_ref()).map(|((s, cam), g)| { let (eye, right) = hears(s, cam); sound::Hears { eye, right, player: Some(&g.scene) } });
                        self.sound.tick(sound::Now {
                            r,
                            who: [Some(one), two],
                            npcs: &self.npcs,
                            hour: self.folk.hour(),
                            loud: self.front.set.sound as f32 / 10.0,
                            still: paused,
                            dt: wdt,
                        });
                    }
                    let mut span = (now, now);
                    let s = {
                        let r = self.r.as_mut().unwrap();
                        if let Some((sc, _)) = &self.player {
                            *r.moved.borrow_mut() = (sc.stage.taken.clone(), sc.stage.grown_now());
                        }
                        let guest = self.npcs.guest.iter().map(|g| g.scene.world_hips());
                        let people: Vec<Vec3> = self.player.iter().map(|(sc, _)| sc.world_hips()).chain(guest).chain(self.npcs.npcs.iter().map(|n| n.scene.world_hips())).collect();
                        if !paused {
                            self.wild.step(r, cam.pos, cam.fwd, &people, dt);
                        }
                        r.motes.stir(self.sound.stirred.drain(..));
                        // (of two players both are always drawn: either may see the other)
                        let show_player = self.player.as_ref().filter(|(sc, _)| cam2.is_some() || cam.pos.distance_squared(sc.world_hips()) < 160.0 * 160.0);
                        lamps::set_hour(self.folk.hour());
                        doings::tick(self.folk.hour(), std::iter::once(&self.me).chain(self.other.as_deref()).map(|s| world::to_abs2(glam::Vec2::new(s.pos.x, s.pos.z))).collect());
                        lamps::tell(|| self.folk.homes_now());
                        span.0 = Instant::now();
                        let player = show_player.map(|(sc, st)| (sc, st));
                        let s = match &cam2 {
                            Some(two) => r.frame_two([&cam, two], self.clock, 1500000.0, false, player, Some(&mut self.npcs), wdt),
                            None => r.frame_with_npcs(&cam, self.clock, true, true, 1500000.0, false, player, Some(&mut self.npcs), wdt),
                        };
                        span.1 = Instant::now();
                        s
                    };
                    // an animal ran into the player
                    let hits = self.r.as_ref().and_then(|r| r.birds.borrow_mut().as_mut().map(|b| std::mem::take(&mut b.fauna.hits))).unwrap_or_default();
                    if let (Some((v, f)), Some((sc, _))) = (hits.first(), &mut self.player) {
                        sc.world_shove(1, *v * *f * 2.2, 0.25);
                        self.pads.rumble(0, 0.8, 0.9, 0.3);
                    }
                    if !self.debris_ready {
                        self.debris_ready = true;
                        self.refresh_trunks(true);
                        if std::mem::take(&mut self.anew) {
                            self.toast(saves::ANEW, ui_kit::rgba(190, 96, 78, 1.0));
                        }
                        // now it is known what lies around: the things they begin with get free places
                        if let Some((sc, _)) = &mut self.player {
                            sc.act.hands.mine = true;
                            match &self.front.load {
                                Some(s) => s.things(sc),
                                None => sc.stage.lay_out(sc.place, sc.world_facing()),
                            }
                        }
                    }
                    self.played += wdt as f64;
                    self.unsaved += wdt;
                    // (minimised, nobody can see to eat)
                    if !paused && !unseen {
                        self.both(|a| a.hunger(wdt));
                        if self.other.as_ref().is_some_and(|o| o.dead > 4.5) {
                            self.toast("The second player is dead", seat::RED);
                            self.part();
                            if today::played() {
                                self.kept = None; // (the next time they are somebody else)
                            }
                        } else if let Some(until) = self.other.as_ref().and_then(|_| self.theirs_too.locked()) {
                            self.toast(format!("The second player is locked up until {until}"), seat::RED);
                            self.part();
                        }
                    }
                    self.saved(false);
                    if !paused && self.unsaved > if self.game.is_empty() { 30.0 } else { 180.0 } && self.player.iter().map(|p| &p.0).chain(self.npcs.guest.iter().map(|g| &g.scene)).all(|sc| sc.on_their_feet() && !sc.bags.moving()) && self.player.is_some() {
                        self.save_game(false);
                    }
                    // Smooth fade-in from loading screen into live world
                    self.both(|a| a.me.fade = (a.me.fade - dt * 2.4).max(0.0));

                    // Build and render minimalist editorial GPU SDF UI directly onto swapchain
                    let mut proto_act = ui_proto::ProtoActions::default();
                    let mut asked = [ui_bag::Asked::default(), ui_bag::Asked::default()];
                    let mut asked_atlas = false;
                    let mut wants = pause::Do::Stay;
                    if let (Some(r), Some(sc), Some(ug), Some(w)) = (self.r.as_ref(), self.screen.as_mut(), self.ui_gpu.as_mut(), self.win.as_ref()) {
                        let sz = w.inner_size();
                        sc.fit(&r.gpu, sz.width, sz.height);
                        let (sw, sh) = sc.size();
                        let ui_in = ui_kit::UiInput {
                            mouse: self.mouse,
                            mouse_down: self.mouse_down,
                            mouse_pressed: self.mouse_pressed,
                            mouse_released: self.mouse_released,
                            right_pressed: self.right_pressed,
                            wheel_y: self.wheel_y,
                            dt,
                            now: t,
                            grabbed: self.grabbed,
                        };
                        let alt = (cam.pos.y - ground(cam.pos.x, cam.pos.z)).max(0.0);
                        let (rag_on, rag_st, doll, gy) = self.player.as_ref().map_or((false, "off", false, alt), |(p, _)| (p.stage.bodies, p.world_ragdoll_state(), p.stage.doll, p.act.ground()));
                        let ui_panel_on = !self.ui_state.players[self.me.who].bag.open && self.ui_state.players[0].drawer_anim > 0.01;
                        let (clip_name, mob_cov) = if ui_panel_on { self.player.as_ref().map_or((String::new(), (0, 304)), |(p, _)| p.world_clip_info()) } else { (String::new(), (0, 304)) };
                        let anim = if self.ui_state.players[0].show_anim { self.player.as_ref().and_then(|(p, _)| p.world_anim(self.me.yaw.cos().atan2(self.me.yaw.sin()))) } else { None };
                        let npc_summary = if ui_panel_on { self.npcs.status_summary() } else { String::new() };
                        let (flock_summary, flock_kind, flocks_wild) = match self.r.as_ref().filter(|_| ui_panel_on).and_then(|r| r.birds.borrow().as_ref().filter(|b| !b.kinds.is_empty()).map(|b| (b.flocks.many(), b.kinds[self.flock_kind % b.kinds.len()].name.replace('_', " "), b.flocks.wild))) {
                            Some((n, k, w)) => (format!("{} birds in {} flocks", n.1, n.0), k, w),
                            None => (String::new(), String::new(), true),
                        };
                        let (beast_summary, beasts_on) = self.r.as_ref().filter(|_| ui_panel_on).and_then(|r| r.birds.borrow().as_ref().map(|b| (format!("{} about", b.fauna.many()), b.fauna.on))).unwrap_or((String::new(), true));
                        let two = self.other.is_some();
                        let menu = self.pause.seen().then_some(self.pause_by);
                        let hud_info = ui_proto::HudInfo {
                            menu,
                            beast_summary: &beast_summary,
                            beast_kind: birds::fauna::Fauna::kinds().nth(self.beast_kind).unwrap_or(""),
                            beasts_on,
                            folk_on: self.folk.on,
                            sun_goes: self.folk.sun,
                            hour: self.folk.hour(),
                            above: self.me.above.on,
                            flock_summary: &flock_summary,
                            flock_kind: &flock_kind,
                            flocks_wild,
                            anim: anim.as_ref(),
                            last_key: self.me.last_key.as_ref().map(|(k, did, at)| (k.as_str(), did.as_str(), t - at)),
                            fps: self.fps,
                            walking: self.me.walking,
                            slow: self.me.slow,
                            strafe: self.me.strafe,
                            ragdoll_on: rag_on,
                            ragdoll_state: rag_st,
                            clip_name: &clip_name,
                            mob_cov,
                            doll,
                            alt,
                            visible_trees: &self.visible_str,
                            ground_y: gy,
                            sun_elev: self.params.get("sun_elev"),
                            active_keys: ui_proto::ActiveHints {
                                moving: wish[0].ahead.hypot(wish[0].side) > 0.05,
                                jump: !drawer_open && (self.keys.contains(&KeyCode::Space) || pad0.down(BTN_A)),
                                crouch: !drawer_open && (self.keys.contains(&KeyCode::KeyC) || pad0.down(BTN_B)),
                                sprint: wish[0].fast,
                                shove: !drawer_open && (self.keys.contains(&KeyCode::KeyN) || self.keys.contains(&KeyCode::KeyU) || pad0.down(BTN_RB)),
                            },
                            npc_count: self.npcs.npcs.len(),
                            npc_summary: &npc_summary,
                            npc_wander: self.npcs.wander,
                        };
                        if self.ui_state.timing.on {
                            let t = &mut self.ui_state.timing;
                            t.gpu(&r.prof);
                            t.stats();
                            t.drawn = (r.rw, r.rh);
                            t.window = (sz.width, sz.height);
                            t.upscaler = match r.taa.fsr.as_ref() {
                                Some(f) if f.on.get() => fsr::name().unwrap_or("FSR"),
                                _ => "built-in",
                            };
                            t.rt = rays::ON.load(std::sync::atomic::Ordering::Relaxed);
                            if t.trees != self.visible_str {
                                t.trees.clear();
                                t.trees.push_str(&self.visible_str);
                            }
                            t.people = self.npcs.npcs.len() + self.player.is_some() as usize + two as usize;
                            if t.card.is_empty() {
                                t.card.push_str(&self.gpu_name);
                            }
                        }
                        let ctx_split = self.ui_state.split;
                        let mut ctx = ui_kit::UiCtx::begin(&mut self.ui_state, ug, &self.pads, ui_in, sw as f32, sh as f32);
                        let mut shut_atlas = false;
                        if self.atlas.open || self.atlas.seen() {
                            let whose = self.npcs.guest.as_ref().filter(|_| self.atlas_by == 1).map(|g| &g.scene).or(self.player.as_ref().map(|p| &p.0));
                            let me = whose.map(|p| {
                                let at = world::to_abs2(p.place);
                                let f = p.world_facing();
                                ((at.x as f32, at.y as f32), f.cos().atan2(f.sin()))
                            });
                            // (the button that opens it is not for it)
                            let pad = if atlas_was { self.pads.pads[self.atlas_by] } else { gamepad::Pad::default() };
                            shut_atlas = self.atlas.draw(&mut ctx, &pad, &self.keys, me);
                        }
                        let plain = !self.atlas.open && !self.atlas.seen();
                        let part = |who: usize| ctx_split.part(who, sw as f32, sh as f32);
                        if self.pause.seen() && !self.atlas.open {
                            let mut k = std::mem::take(&mut self.front_keys);
                            if pause_was {
                                let n = &self.pads.pads[self.pause_by].nav;
                                (k.up, k.down, k.left, k.right) = (k.up | n.up, k.down | n.down, k.left | n.left, k.right | n.right);
                                (k.ok, k.back) = (k.ok | n.confirm, k.back | n.cancel);
                            }
                            let info = pause::Info { world: self.front.world().to_string(), day: r.year.get()[0], hour: self.folk.time(), played: self.played, unsaved: (!self.game.is_empty()).then_some(self.unsaved), failed: self.lost.0, walks: self.me.walking && self.player.is_some(), family: today::played(), two };
                            if self.family.open {
                                wants = self.family.draw(&mut ctx, part(self.pause_by), k);
                            } else {
                                wants = self.pause.draw(&mut ctx, part(self.pause_by), k, &mut self.front, &mut self.params, &info);
                            }
                        }
                        if let Some(m) = &self.measure {
                            let says = m.says();
                            let (tw, _) = ctx.measure(16.0, true, &says);
                            ctx.text_shadow((sw as f32 - tw) * 0.5, sh as f32 * 0.12, 16.0, true, &says, front::PAPER);
                        }
                        if plain && self.measure.is_none() && (two || !self.pause.open) {
                            proto_act = ui_proto::draw_prototype(&mut ctx, &mut self.params, &hud_info);
                        }
                        // each player's own part of the screen: what is in reach and in the hands, the talk, the inventory
                        if let (Some((p, _)), true) = (&mut self.player, plain) {
                            for (who, cam) in std::iter::once(&cam).chain(&cam2).enumerate() {
                                let turned = who == 1 && seat::turn(&mut self.me, &mut self.other, p, &mut self.npcs);
                                let busy = who == 0 && ctx.state.players[0].drawer_anim >= 0.5 || self.pause.open && (self.pause_by == who || !two || self.agreed);
                                if self.me.walking && !busy {
                                    let fov = self.me.fov(self.params.get("fov"));
                                    asked[who] = seat::part_of(&mut ctx, part(who), &mut self.me, p, &self.npcs, &self.folk, cam, fov);
                                }
                                if turned {
                                    seat::turn(&mut self.me, &mut self.other, p, &mut self.npcs);
                                }
                            }
                        }
                        if self.pause.open && two && plain {
                            // whoever did not open the menu is asked whether the world may stand still
                            let who = 1 - self.pause_by.min(1);
                            let key = if who == 0 && ctx.state.players[0].input_mode == ui_kit::InputMode::Kbm { "Esc" } else { "Menu" };
                            let says = if self.agreed { format!("Paused. {key}: go on") } else { format!("The other player would like to pause. {key}: yes") };
                            let vp = part(who);
                            let (tw, _) = ctx.measure(16.0, true, &says);
                            ctx.text_shadow(vp.x + (vp.w - tw) * 0.5, vp.y + vp.h * 0.12, 16.0, true, &says, front::PAPER);
                        }
                        for s in std::iter::once(&self.me).chain(self.other.as_deref()).filter(|s| s.fade > 0.005) {
                            ctx.rect(part(s.who), 0.0, ui_kit::rgba(11, 13, 12, s.fade * s.fade));
                        }
                        let (quads, need_blur) = ctx.finish();
                        sc.show_with_ui(&r.gpu, ug, &quads, need_blur, Some(&self.atlas));
                        asked_atlas = shut_atlas;
                        self.ui_state.recycle_quads(quads);
                        if self.ui_state.timing.on {
                            let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f32() * 1000.0;
                            let waited = r.prof.waited.get();
                            self.ui_state.timing.cpu_sample([ms(now, span.0), (ms(span.0, span.1) - waited).max(0.0), waited, ms(span.1, Instant::now())], raw_dt);
                        }
                    }
                    self.mouse_pressed = false;
                    self.mouse_released = false;
                    self.right_pressed = false;
                    self.wheel_y = 0.0;

                    match self.atlas.visit.take() {
                        Some((at, wide)) if self.atlas_by == 1 && self.other.is_some() => { self.second(|a| a.visit(at, wide)); }
                        Some((at, wide)) => self.visit(at, wide),
                        None => {}
                    }
                    self.both(|a| a.arriving());
                    if asked_atlas && self.atlas.open {
                        self.toggle_atlas();
                    }
                    let [mine, theirs] = asked;
                    self.does(mine);
                    self.second(|a| a.does(theirs));
                    self.both(|a| a.says());
                    match wants {
                        pause::Do::Second => {
                            self.pause.turn(false);
                            self.grab(!self.menu_open() && !self.bag_open());
                            self.asks_for_two(el);
                        }
                        pause::Do::Debug => self.set_debug(true),
                        w if self.pause_by == 1 => { self.second(|a| a.wanted(el, w)); }
                        w => self.wanted(el, w),
                    }
                    if proto_act.toggle_drawer {
                        self.set_debug(false);
                    }
                    if proto_act.write_timing {
                        let head = self.where_we_are();
                        let text = format!("{head}\n{}\n", self.ui_state.timing.text());
                        use std::io::Write;
                        let done = std::fs::create_dir_all("out").and_then(|_| std::fs::OpenOptions::new().create(true).append(true).open("out/timing.txt")).and_then(|mut f| f.write_all(text.as_bytes()));
                        self.toast(done.map_or_else(|e| format!("out/timing.txt could not be written: {e}"), |_| "Written down: out/timing.txt".into()), ui_kit::PLAYER_COLORS[0]);
                    }
                    if proto_act.measure {
                        self.workshop = false;
                        self.set_pause(false);
                        self.measure = Some(measure::Measure::new(&self.params));
                    }
                    // the picture stands: no need for hundreds of them
                    if paused {
                        std::thread::sleep(std::time::Duration::from_millis(6));
                    }
                    if proto_act.toggle_mode {
                        self.toggle_walk_fly();
                    }
                    for (on, p) in [(proto_act.toggle_ragdoll, Press::Ragdoll), (proto_act.toggle_walk, Press::Pace), (proto_act.trigger_hop, Press::Hop), (proto_act.trigger_emote, Press::Emote), (proto_act.trigger_death, Press::Fall)] {
                        if on {
                            self.press("Menu", p);
                        }
                    }
                    if proto_act.toggle_doll {
                        if let Some((sc, _)) = &mut self.player {
                            sc.stage.doll = !sc.stage.doll;
                        }
                    }
                    if proto_act.toggle_strafe {
                        self.me.strafe = !self.me.strafe;
                        self.toast(if self.me.strafe { "Strafe facing ON" } else { "Strafe facing OFF" }, ui_kit::PLAYER_COLORS[0]);
                    }
                    if proto_act.reset_player {
                        self.reset_player();
                    }
                    if let Some(f) = proto_act.shove_n {
                        self.press("Menu", Press::Shove(f));
                    }
                    if proto_act.spawn_npcs > 0 {
                        self.spawn_npcs(proto_act.spawn_npcs);
                    }
                    if let Some(n) = proto_act.spawn_flock {
                        self.spawn_flock(n);
                    }
                    if proto_act.next_flock_kind {
                        self.flock_kind += 1;
                    }
                    if proto_act.toggle_above {
                        self.toggle_above();
                        let on = self.me.above.on;
                        self.second(|a| if a.me.above.on != on { a.toggle_above() });
                    }
                    if proto_act.next_beast_kind != 0 {
                        self.beast_kind = (self.beast_kind as i32 + proto_act.next_beast_kind).rem_euclid(birds::fauna::Fauna::kinds().count() as i32) as usize;
                    }
                    if proto_act.spawn_beasts {
                        self.spawn_beasts();
                    }
                    if proto_act.clear_beasts || proto_act.toggle_beasts {
                        if let Some(b) = self.r.as_ref().unwrap().birds.borrow_mut().as_mut() {
                            if proto_act.clear_beasts {
                                b.fauna.clear();
                            } else {
                                b.fauna.on = !b.fauna.on;
                            }
                        }
                    }
                    if proto_act.clear_flocks || proto_act.toggle_flocks {
                        if let Some(b) = self.r.as_ref().unwrap().birds.borrow_mut().as_mut() {
                            if proto_act.clear_flocks {
                                b.flocks.clear();
                            } else {
                                b.flocks.wild = !b.flocks.wild;
                            }
                        }
                    }
                    if proto_act.clear_npcs {
                        self.clear_npcs();
                    }
                    if let Some(on) = proto_act.folk {
                        self.folk.on = on;
                    }
                    if let Some(on) = proto_act.sun_goes {
                        self.folk.sun = on;
                    }
                    if let Some(h) = proto_act.hour {
                        self.folk.clock = self.folk.day() as f64 * 24.0 + h as f64;
                        self.sun_t = 0.0;
                    }
                    if proto_act.toggle_npc_wander {
                        self.npcs.wander = !self.npcs.wander;
                        self.toast(if self.npcs.wander { "NPC wandering ON" } else { "NPC wandering OFF" }, ui_kit::rgba(128, 184, 143, 1.0));
                    }
                    if proto_act.save_params {
                        self.save_params();
                    }
                    if proto_act.load_params {
                        self.load_params();
                    }
                    if proto_act.reset_params {
                        self.params = Params::default();
                        self.toast("Parameters reset to defaults", ui_kit::PLAYER_COLORS[0]);
                    }
                    if let Some((slot, lo, hi, sec)) = proto_act.rumble_slot {
                        self.pads.rumble(slot, lo, hi, sec);
                    }

                    self.acc += dt;
                    self.frames += 1;
                    if self.acc > 0.4 {
                        self.fps = self.frames as f32 / self.acc;
                        self.visible_str = fmt_m(s.visible);
                        if let Some(w) = &self.win {
                            w.set_title(&format!("DELTAENGINE  ·  {:.0} fps", self.fps));
                        }
                        self.acc = 0.0;
                        self.frames = 0;
                    }
                    if let Some(w) = &self.win {
                        w.request_redraw();
                    }
                }
                _ => {}
            }
        }
    }
    let el = EventLoop::new().unwrap();
    el.set_control_flow(ControlFlow::Poll);
    let above = above::Above::new(settings.above);
    let mut app = App {
        gpu,
        gpu_name,
        init_w: w,
        init_h: h,
        progress,
        rx,
        begin: Some(begin),
        want: false,
        steady: (0.0, (0, 0)),
        waiting: None,
        failed: false,
        front: front::Front::new(settings),
        sound: sound::Sound::new(),
        front_keys: Default::default(),
        making: None,
        atlas: atlas::Atlas::new(),
        atlas_by: 0,
        pause: pause::Pause::new(),
        pause_by: 0,
        agreed: false,
        joining: None,
        kept: None,
        workshop: false,
        measure: None,
        clock: 0.0,
        ready: 0.0,
        game: String::new(),
        who: Default::default(),
        anew: false,
        family: family::Family::new(),
        theirs_too: Default::default(),
        played: 0.0,
        unsaved: 0.0,
        tell_saved: false,
        lost: (false, false),
        saver: None,
        entered: 0.0,
        r: None,
        win: None,
        screen: None,
        ui_gpu: None,
        ui_state: ui_kit::UiState::new(),
        pads: gamepad::Gamepads::new(),
        keys: Default::default(),
        params: start,
        last: Instant::now(),
        t0: Instant::now(),
        grabbed: false,
        acc: 0.0,
        frames: 0,
        fps: 60.0,
        visible_str: "1.2M".to_string(),
        mouse: (0.0, 0.0),
        mouse_down: false,
        mouse_pressed: false,
        folk: Default::default(),
        sun_t: 0.0,
        mouse_released: false,
        right_pressed: false,
        wheel_y: 0.0,
        me: Seat { world_key: start.world_key(), fade: 1.0, ..Seat::new(0, above) },
        other: None,
        player: None,
        npcs: npc::NpcManager::default(),
        flock_kind: 1, // barn swallow
        beast_kind: 0,
        wild: Default::default(),
        debris_ready: false,
    };
    el.run_app(&mut app).unwrap();
}

// Lightweight headless UI visual check: renders 3 PNGs (Loading screen, Editorial Menu drawer, 2P Splitscreen + Controllers)
// using only ~20 MB VRAM so we can verify every pixel of the minimalist UI & loading screen.
fn ui_preview(w: u32, h: u32) {
    let gpu = init_gpu();
    let d = &gpu.device;
    let q = &gpu.queue;
    let mut bg = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let (r, g, b) = if fy < 0.45 {
                let t = fy / 0.45;
                (92.0 + 88.0 * t, 128.0 + 68.0 * t, 174.0 + 38.0 * t)
            } else {
                let t = (fy - 0.45) / 0.55;
                let hill = ((fx * 9.0).sin() * 0.5 + 0.5) * 24.0;
                (48.0 + hill * 0.4 + 20.0 * t, 76.0 + hill + 28.0 * t, 42.0 + hill * 0.25 + 14.0 * t)
            };
            let i = ((y * w + x) * 4) as usize;
            bg[i] = r.clamp(0.0, 255.0) as u8;
            bg[i + 1] = g.clamp(0.0, 255.0) as u8;
            bg[i + 2] = b.clamp(0.0, 255.0) as u8;
            bg[i + 3] = 255;
        }
    }
    let world_tex = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui preview world"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    q.write_texture(world_tex.as_image_copy(), &bg, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
    let world_view = world_tex.create_view(&Default::default());

    let target = d.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui preview target"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&Default::default());
    let mut ug = ui_gpu::UiRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &world_view, (w, h));
    let mut params = Params::default();
    let mut pads = gamepad::Gamepads::new();
    pads.pads[0].connected = true;
    pads.pads[0].lx = 0.62;
    pads.pads[0].ly = 0.45;
    pads.pads[0].rx = -0.35;
    pads.pads[0].ry = 0.25;
    pads.pads[0].lt = 0.72;
    pads.pads[0].rt = 0.35;
    pads.pads[0].buttons = gamepad::BTN_A | gamepad::BTN_RB;
    pads.pads[1].connected = true;
    pads.pads[1].lx = -0.50;
    pads.pads[1].ly = 0.78;
    pads.pads[1].rt = 0.85;
    pads.pads[1].buttons = gamepad::BTN_Y;

    let bpr = (w * 4).next_multiple_of(256);
    let rb = d.create_buffer(&wgpu::BufferDescriptor { label: Some("ui rb"), size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let _ = std::fs::create_dir_all("out");

    // 1) Loading screen preview
    {
        let mut st = ui_kit::UiState::new();
        let ui_in = ui_kit::UiInput { dt: 1.0 / 60.0, now: 1.4, ..Default::default() };
        let mut ctx = ui_kit::UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
        ui_proto::draw_loading_screen(&mut ctx, 0.64, "Building lighting & forest debris...", "45 scanned rock, log & foliage meshes", &gpu.name, 1.4);
        let (quads, need_blur) = ctx.finish();
        q.write_texture(target.as_image_copy(), &bg, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let mut e = d.create_command_encoder(&Default::default());
        ug.render(&gpu, &mut e, &target_view, w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, need_blur);
        e.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        q.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&gpu);
        let mapped = rb.slice(..).get_mapped_range().unwrap();
        let px: Vec<u8> = (0..h as usize).flat_map(|y| mapped[y * bpr as usize..y * bpr as usize + w as usize * 4].to_vec()).collect();
        drop(mapped);
        rb.unmap();
        studio::write_png("out/ui_proto_loading.png", &px, w, h);
        println!("wrote out/ui_proto_loading.png ({}x{}, {} SDF quads)", w, h, quads.len());
    }

    // 2) Clean gameplay HUD, Editorial Character menu, and 2P Controllers menu
    for (name, split, drawer, tab, pad_mode) in [
        ("out/ui_proto_hud.png", ui_kit::SplitLayout::Single, false, 0usize, false),
        ("out/ui_proto_drawer.png", ui_kit::SplitLayout::Single, true, 1usize, false),
        ("out/ui_proto_split.png", ui_kit::SplitLayout::SplitV2, true, 2usize, true),
    ] {
        let mut st = ui_kit::UiState::new();
        st.split = split;
        st.players[0].drawer_open = drawer;
        st.players[0].drawer_anim = if drawer { 1.0 } else { 0.0 };
        st.players[0].tab = tab;
        st.players[0].tab_anim = tab as f32;
        if pad_mode {
            st.players[0].input_mode = ui_kit::InputMode::Gamepad;
            st.players[0].focus_vis = 1.0;
        }
        st.toast("Controller 1 connected", ui_kit::PLAYER_COLORS[1], 1.0);
        st.toast("Shove 480 N", ui_kit::PLAYER_COLORS[0], 1.05);

        st.players[0].show_anim = split == ui_kit::SplitLayout::Single;
        let anim = ui_proto::AnimInfo { doing: "jog", clip: "Jog_F_Loop".into(), sec: 1.1, of: 2.4, rate: 1.03, speed: 3.1, down: [true, false], facing: 0.5, off: 12.0, moving: Some(0.7), asked: Some(std::f32::consts::FRAC_PI_4), ahead: "0.31 m high, 1.4 m away: hop".into(), ..Default::default() };
        let info = ui_proto::HudInfo {
            menu: None,
            anim: Some(&anim),
            last_key: Some(("Space", "vault, 0.75 m", 1.2)),
            fps: 118.0,
            walking: true,
            slow: false,
            ragdoll_on: true,
            ragdoll_state: if tab == 1 { "balance" } else { "anim" },
            doll: false,
            alt: 149.8,
            visible_trees: "1.42M",
            ground_y: 149.8,
            sun_elev: 34.0,
            active_keys: ui_proto::ActiveHints { moving: true, jump: false, crouch: false, sprint: false, shove: tab == 1 },
            strafe: false,
            clip_name: "MOB1_Jog_F_Loop",
            mob_cov: (304, 304),
            npc_count: 2,
            npc_summary: "2 active  (1 walking · 1 stumbling)",
            npc_wander: true,
            flock_summary: "1240 birds in 6 flocks",
            flock_kind: "barn swallow",
            beast_summary: "64 about",
            beast_kind: "red deer",
            beasts_on: true,
            folk_on: true,
            sun_goes: true,
            hour: 8.0,
            above: true,
            flocks_wild: true,
        };
        let ui_in = ui_kit::UiInput { mouse: (200.0, 260.0), dt: 1.0 / 60.0, now: 1.35, ..Default::default() };
        for _ in 0..2 {
            let mut ctx = ui_kit::UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
            let _ = ui_proto::draw_prototype(&mut ctx, &mut params, &info);
            let _ = ctx.finish();
        }
        let mut ctx = ui_kit::UiCtx::begin(&mut st, &mut ug, &pads, ui_in, w as f32, h as f32);
        let _ = ui_proto::draw_prototype(&mut ctx, &mut params, &info);
        let (quads, need_blur) = ctx.finish();

        q.write_texture(target.as_image_copy(), &bg, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        let mut e = d.create_command_encoder(&Default::default());
        ug.render(&gpu, &mut e, &target_view, w, h, [1.0, 1.0, 1.0 / w as f32, 1.0 / h as f32], &quads, need_blur);
        e.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &rb, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        q.submit(Some(e.finish()));
        rb.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        wait(&gpu);
        let mapped = rb.slice(..).get_mapped_range().unwrap();
        let px: Vec<u8> = (0..h as usize).flat_map(|y| mapped[y * bpr as usize..y * bpr as usize + w as usize * 4].to_vec()).collect();
        drop(mapped);
        rb.unmap();
        studio::write_png(name, &px, w, h);
        println!("wrote {} ({}x{}, {} SDF quads)", name, w, h, quads.len());
    }
}

// The first panic of a run starts the file anew, later ones go below it: when a thread breaks, whoever waits for it panics as well, and
// that one says nothing about the cause
fn write_crash(file: &std::path::Path, msg: &str, again: &mut bool) {
    use std::io::Write;
    let later = std::mem::replace(again, true);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(later).truncate(!later).open(file) {
        let _ = writeln!(f, "{msg}");
    }
}
#[test]
fn crash_log_keeps_the_cause() {
    let file = std::env::temp_dir().join(format!("treeworld_crash_{}.log", std::process::id()));
    std::fs::write(&file, "of an earlier run").unwrap();
    let mut again = false;
    write_crash(&file, "the cause", &mut again);
    write_crash(&file, "what followed", &mut again);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "the cause\nwhat followed\n");
    std::fs::remove_file(file).unwrap();
}

fn main() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        let msg = format!("DELTAENGINE {}\nPANIC: {}\n\nBacktrace:\n{}\n", front::VERSION, info, bt);
        static CRASHED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
        write_crash(std::path::Path::new("crash.log"), &msg, &mut CRASHED.lock().unwrap_or_else(|e| e.into_inner()));
        eprintln!("{}", msg);
        default_hook(info);
        #[cfg(windows)]
        say_it_stopped(info.to_string());
    }));
    let a: Vec<String> = std::env::args().collect();
    // started by a double click there are no arguments: open the interactive window
    let mode = a.get(1).map(|s| s.as_str()).unwrap_or("fly");
    let settings = front::Settings::read();
    if mode == "fly" || mode == "speed" {
        let _ = SHARE.set(settings.share);
        tex::HALF.store(std::env::var("TEXTURES").map_or(settings.half, |v| v == "half"), std::sync::atomic::Ordering::Relaxed);
        if !settings.rays && std::env::var("RAYS").is_err() {
            std::env::set_var("RAYS", "0");
        }
        if !settings.fsr && std::env::var("FSR").is_err() {
            std::env::set_var("FSR", "0");
        }
    }
    let (dw, dh) = if mode == "fly" { front::SIZES[settings.size] } else if mode == "creator" || mode == "ui-preview" { (1600u32, 900u32) } else { (1920, 1080) };
    let (w, h) = (
        a.iter().position(|x| x == "--w").and_then(|i| a.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(dw),
        a.iter().position(|x| x == "--h").and_then(|i| a.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(dh),
    );
    // the assets are found relative to the project folder: if this is not it, walk up from the program's own folder to it
    if !std::path::Path::new("assets/mat").exists() {
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(|p| p.to_path_buf());
            while let Some(d) = dir {
                if d.join("assets/mat").exists() {
                    let _ = std::env::set_current_dir(&d);
                    break;
                }
                dir = d.parent().map(|p| p.to_path_buf());
            }
        }
    }
    // small fixed scenes drawn on the processor, without any asset file (look.rs)
    if mode == "look" {
        return look::run(&a[2..]);
    }
    // the character creator is a scene of its own: the world is not built for it
    if mode == "creator" {
        return creator::run(w, h, &a[2..]);
    }
    if mode == "ui-preview" {
        return ui_preview(w, h);
    }
    // parameters: defaults <- params.txt (if present) <- P="name=value,..."
    let mut start = Params::default();
    if let Ok(t) = std::fs::read_to_string("params.txt") {
        start.apply_text(&t);
    }
    if let (true, Some(fov)) = (mode == "fly", settings.fov) {
        start.set("fov", fov);
    }
    let p_env = std::env::var("P").unwrap_or_default();
    let p_set = start.apply_text(&p_env);
    if mode == "fly" {
        hide_console_if_owned();
        return fly_with_loading(w, h, start, settings);
    }
    if mode == "speed" && std::env::var("WORLD").is_err() {
        landmap::choose(front::world_dir(&front::last_world(&settings)));
    }
    if mode == "proftown" || mode == "speed" {
        fsr::WANT.store(std::env::var("FSR").map_or(true, |v| v != "0"), std::sync::atomic::Ordering::Relaxed);
    }
    if mode == "dayfilm" {
        today::begin(7.0, &[], &[]);
        today::starts(1);
    }
    let mut r = build(w, h, &trees_here(), start);
    match mode {
        "bench" => bench(&r),
        "video" => {
            let secs: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(40.0);
            std::fs::create_dir_all("out").unwrap();
            video(&r, secs, "out/treeworld.mp4");
        }
        "prof" => prof::run(&r),
        "proftown" => proftown::run(&r, start),
        "speed" => speed::run(&mut r, start),
        "townfilm" => speed::film(&mut r, start, a.get(2).map_or("out/town.txt", |s| s.as_str())),
        "dayfilm" => speed::day_film(&mut r, start, a.get(2).map_or("out/day.txt", |s| s.as_str()), a.get(3).map_or("out/day.mp4", |s| s.as_str())),
        "views" => views::run(&r, a.get(2).map(|s| s.as_str()).unwrap_or("now")),
        "clip" => views::clip(&r, a.get(2).and_then(|s| s.parse().ok()).unwrap_or(0), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(8.0), a.get(4).map(|s| s.as_str()).unwrap_or("out/clip.mp4")),
        "seam" => seam::run(&r),
        "water" => list_water(),
        "shots" => shots(&r, a.get(2).map(|s| s == "sheet").unwrap_or(false)),
        "tour" => tour(&r, a.get(2).map(|s| s == "sheet").unwrap_or(false)),
        "scan" => {
            let dir = Director::new(&r);
            r.force_shadow.set(std::env::var("SCAN_CACHED").is_err());
            for k in 0..26 {
                let t = k as f32 * 3.0;
                let (cam, sun_el, max_d) = dir.at(t);
                r.sun.set(sun_dir(sun_el));
                for _ in 0..3 {
                    r.frame(&cam, t, true, true, max_d, false);
                }
                let (mut ms, mut vis, mut sh) = (0.0, 0, 0.0);
                for _ in 0..8 {
                    let s = r.frame(&cam, t, true, true, max_d, false);
                    ms += s.cull_ms + s.shadow_ms + s.draw_ms;
                    sh += s.shadow_ms;
                    vis = s.visible;
                }
                println!("t={:>4.0}s alt {:>6.0} m  impostors {:>8}  {:>6.2} ms (shadow {:>5.2})", t, cam.pos.y - ground(cam.pos.x, cam.pos.z), vis, ms / 8.0, sh / 8.0);
            }
        }
        "still" => {
            let t: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(10.0);
            std::fs::create_dir_all("out").unwrap();
            let dir = Director::new(&r);
            let (mut cam, mut sun_el, mut max_d) = dir.at(t);
            // the story's sun unless the parameters name one
            if p_set.iter().any(|n| n == "sun_elev") {
                sun_el = start.get("sun_elev");
            }
            let sun_dir = |el: f32| {
                let mut q = start;
                q.set("sun_elev", el);
                q.sun_dir()
            };
            if let Ok(m) = std::env::var("MAXD") {
                max_d = m.parse().unwrap_or(max_d);
            }
            // CAM="x,y,z,fx,fy,fz" places the camera by hand
            if let Ok(s) = std::env::var("CAM") {
                let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if v.len() == 6 {
                    // CAM_AGL=1: the height given is above the ground (or the water), not above sea level
                    let y0 = if std::env::var("CAM_AGL").is_ok() { ground(v[0], v[2]).max(0.0) } else { 0.0 };
                    cam = Cam { pos: Vec3::new(v[0], v[1] + y0, v[2]), fwd: Vec3::new(v[3], v[4], v[5]).normalize() };
                }
            }
            // SPOT="lo,hi,nth": move the camera to the nth place (spiralling out from where it was) whose ground height is between lo and hi
            if let Ok(s) = std::env::var("SPOT") {
                let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                let (x0, z0, agl) = (cam.pos.x, cam.pos.z, cam.pos.y - ground(cam.pos.x, cam.pos.z));
                let mut left = v[2] as i32;
                for k in 1..200000 {
                    let (rad, an) = ((k as f32).sqrt() * 12.0, k as f32 * 2.3999632);
                    let (x, z) = (x0 + rad * an.cos(), z0 + rad * an.sin());
                    let h = terrain_h(x, z);
                    let sl = ((terrain_h(x + 3.0, z) - h).powi(2) + (terrain_h(x, z + 3.0) - h).powi(2)).sqrt() / 3.0;
                    // FLOWERS=1: only where wildflowers grow (sward_flowers), away from trees
                    let bloom = std::env::var("FLOWERS").is_err() || vnoise(x * 0.012 + 10.9, z * 0.012 + 0.9) > 0.74
                        && r.cpu_inst.iter().all(|i| f32::from_bits(i[1]) < -1.0e6 || (f32::from_bits(i[0]) - x).hypot(f32::from_bits(i[2]) - z) > 22.0);
                    if h > v[0] && h < v[1] && bloom && sl < v.get(3).copied().unwrap_or(9.0) {
                        left -= 1;
                        if left < 0 {
                            cam.pos = Vec3::new(x, h + agl, z);
                            println!("spot {:.0},{:.0} height {:.1}", x, z, h);
                            break;
                        }
                    }
                }
            }
            r.sun.set(sun_dir(sun_el));
            // STILL_WARM=n renders the n frames before t at 30 fps first, so the cascades are cached the way they are in the video
            let warm: usize = std::env::var("STILL_WARM").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
            // STILL_CACHED=1 keeps the shadow maps between frames, as the live window does (use it with STREAM)
            if warm == 0 && std::env::var("STILL_CACHED").is_err() {
                r.force_shadow.set(true);
            }
            for k in (1..=warm).rev() {
                let tt = t - k as f32 / 30.0;
                let (c2, se, md) = dir.at(tt);
                r.sun.set(sun_dir(se));
                r.frame(&c2, tt, true, true, md, false);
            }
            // STREAM="dx,dz,n": fly n frames ending at the camera, coming from (dx,dz) metres away, to exercise the window streaming
            if let Ok(sv) = std::env::var("STREAM") {
                let v: Vec<f32> = sv.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if v.len() >= 3 {
                    let n = v[2] as usize;
                    let turn = v.get(3).copied().unwrap_or(0.0).to_radians();   // and turning by this many degrees on the way
                    let mut worst = 0.0f32;
                    for k in 0..n {
                        let f = 1.0 - k as f32 / n as f32;
                        let (ts, tc) = (turn * f).sin_cos();
                        let c2 = Cam { pos: cam.pos - Vec3::new(v[0] * f, 0.0, v[1] * f), fwd: Vec3::new(cam.fwd.x * tc - cam.fwd.z * ts, cam.fwd.y, cam.fwd.x * ts + cam.fwd.z * tc) };
                        let t1 = Instant::now();
                        r.frame(&c2, t, true, true, max_d, false);
                        wait(&r.gpu);
                        worst = worst.max(t1.elapsed().as_secs_f32() * 1000.0);
                    }
                    println!("streamed {} frames, worst frame {:.1} ms", n, worst);
                }
            }
            r.sun.set(sun_dir(sun_el));
            // PLAYER=1 spawns the playable character in the forest clearing, optionally walks/shoves them, and frames a third-person still.
            let mut player = if std::env::var("PLAYER").is_ok() {
                creator::Scene::new_world(r.gpu.clone(), r.rw, r.rh, None).map(|(mut sc, st)| {
                    let (spawn_xz, spawn_yaw) = r.find_spawn();
                    // Warm 1 frame at spawn so GPU debris slots are placed around the character before gathering colliders
                    let h0 = terrain_h(spawn_xz.x, spawn_xz.y);
                    let warm_cam = Cam { pos: Vec3::new(spawn_xz.x, h0 + 2.0, spawn_xz.y - 3.0), fwd: Vec3::Z };
                    r.frame(&warm_cam, t, true, true, max_d, false);
                    sc.stage.trunks = r.near_trunks(spawn_xz, 22.0);
                    sc.stage.trunks_dirty = true;
                    if let Some(pr) = &r.props {
                        let near = pr.near_solids(&r.gpu, spawn_xz, 18.0);
                        sc.stage.found(near);
                    }
                    sc.place_world(spawn_xz, spawn_yaw);
                    sc.act.hands.mine = true;
                    sc.stage.lay_out(spawn_xz, spawn_yaw);
                    if std::env::var("DOLL").is_ok() {
                        sc.stage.doll = true;
                    }
                    let walk_s: f32 = std::env::var("WALK").ok().and_then(|s| s.parse().ok()).unwrap_or(0.8);
                    let poke_n: f32 = std::env::var("POKE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let steps = (walk_s * 60.0).round() as usize;
                    for i in 0..steps.max(15) {
                        let go = if walk_s > 0.0 && i < steps { glam::Vec2::new(0.0, 1.0) } else { glam::Vec2::ZERO };
                        if poke_n > 0.0 && i == steps / 2 {
                            sc.world_poke(poke_n);
                        }
                        sc.set_world_steer(go, None, 1, (sc.world_hips() + Vec3::new(0.0, 0.8, -3.2), Vec3::Z));
                        sc.step_world(1.0 / 60.0);
                    }
                    let mut touch = [[0.0f32; 4]; 8];
                    touch[..4].copy_from_slice(&sc.world_touch_spheres());
                    r.touch.set(touch);
                    let hips = sc.world_hips();
                    let gy = sc.act.ground();
                    let target = hips + Vec3::Y * 0.35;
                    let mut eye = target + Vec3::new(1.35, 0.55, 2.85);
                    eye.y = eye.y.max(ground(eye.x, eye.z).max(0.0) + 0.45);
                    cam = Cam { pos: eye, fwd: (target - eye).normalize() };
                    if let Ok(v) = std::env::var("FACE") {
                        let v: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                        let (a, d) = (v[0].to_radians(), v[1]);
                        let at = sc.world_head() + Vec3::Y * 0.075;
                        let eye = at + Vec3::new(a.sin() * d, 0.0, a.cos() * d);
                        cam = Cam { pos: eye, fwd: (at - eye).normalize() };
                    }
                    println!(
                        "player at ({:.1}, {:.2}, {:.1}) ground {:.2} (hips_above={:.2}m) ragdoll={} trunks={} debris={}",
                        hips.x, hips.y, hips.z, gy, hips.y - gy, sc.world_ragdoll_state(), sc.stage.trunks.len(), sc.stage.debris.len()
                    );
                    (sc, st)
                })
            } else {
                None
            };
            // CLOCK=1: what drawing the person costs (clock.rs)
            if let (Some((mut sc, st)), true) = (if std::env::var("CLOCK").is_ok() { player.take() } else { None }, true) {
                clock::run(&r, &mut sc, &st, t, max_d);
                return;
            }
            // SHOTS=...: several pictures of the player in one go (daylight.rs)
            let mut player = player;
            if let (Some((sc, st)), Ok(list)) = (&mut player, std::env::var("SHOTS")) {
                daylight::shots(&r, sc, st, &list, t, max_d);
                return;
            }
            // the picture is gathered over several frames (taa.rs): a still stands for what the window shows after a moment
            for _ in 0..24 {
                r.frame_with(&cam, t, true, true, max_d, false, player.as_ref().map(|(sc, st)| (sc, st)));
            }
            r.frame_with(&cam, t, true, true, max_d, true, player.as_ref().map(|(sc, st)| (sc, st)));
            let mut px = r.frame_pixels();
            if player.is_some() {
                studio::write_png("out/still.png", &px, w, h);
                println!("wrote out/still.png {}x{}", w, h);
            }
            drop(player);
            // PANEL=1 draws the parameter panel over the still (to check the panel without opening a window)
            if std::env::var("PANEL").is_ok() {
                let mut buf: Vec<u32> = px.chunks(4).map(|c| ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32).collect();
                let mut panel = ui::Panel::new();
                panel.mouse = (200.0, 300.0);
                panel.draw(&mut buf, w as usize, h as usize, &start, "60 fps   160 m up   1.20M trees", 0.0);
                for (i, v) in buf.iter().enumerate() {
                    px[i * 4] = (v >> 16) as u8;
                    px[i * 4 + 1] = (v >> 8) as u8;
                    px[i * 4 + 2] = *v as u8;
                }
            }
            std::fs::write("out/still.rgba", px).unwrap();
            println!("wrote out/still.rgba {}x{}", w, h);
        }
        "looks" => landfilm::looks(&r, &start, a.get(2).map_or("out/looks.txt", |s| s.as_str())),
        "grow" => landfilm::grow(&r, &start, a.get(2).map_or("out/grow.txt", |s| s.as_str()), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(20.0), a.get(4).and_then(|s| s.parse().ok()).unwrap_or(120.0)),
        "year" => landfilm::year(&r, &start, a.get(2).map_or("out/year.txt", |s| s.as_str()), a.get(3).and_then(|s| s.parse().ok()).unwrap_or(24.0)),
        "birdfilm" => landfilm::birds(&r, &start, a.get(2).map_or("golden_eagle", |s| s.as_str()), glam::Vec2::new(a.get(3).and_then(|s| s.parse().ok()).unwrap_or(0.0), a.get(4).and_then(|s| s.parse().ok()).unwrap_or(0.0))),
        "flight" => landfilm::fly(&r, &start, a.get(2).map_or("out/flight.txt", |s| s.as_str()), a.get(3).map_or("flight", |s| s.as_str())),
        "popscan" => {
            // pop detector: frame-to-frame change along the story, relative to its local median. A pop is a spike above smooth motion.
            let t0: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let t1: f32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(76.0);
            std::fs::create_dir_all("out/pops").unwrap();
            let dir = Director::new(&r);
            let n = ((t1 - t0) * 30.0) as usize;
            let mut prev: Vec<u8> = Vec::new();
            let mut diffs: Vec<f32> = Vec::new();
            let mut frames: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for f in 0..n {
                let t = t0 + f as f32 / 30.0;
                let (cam, sun_el, max_d) = dir.at(t);
                r.sun.set(sun_dir(sun_el));
                r.frame(&cam, t, true, true, max_d, true);
                let px = r.frame_pixels();
                if !prev.is_empty() {
                    let mut s = 0u64;
                    for i in (0..px.len()).step_by(16) {
                        s += (px[i] as i32 - prev[i] as i32).unsigned_abs() as u64 + (px[i + 1] as i32 - prev[i + 1] as i32).unsigned_abs() as u64 + (px[i + 2] as i32 - prev[i + 2] as i32).unsigned_abs() as u64;
                    }
                    diffs.push(s as f32 / (px.len() / 16) as f32);
                } else {
                    diffs.push(0.0);
                }
                if f % 30 == 0 {
                    println!("t={:.1}", t);
                }
                frames.push((Vec::new(), Vec::new()));
                // keep only the last two frames in memory; spikes are re-rendered afterwards
                frames.pop();
                prev = px;
            }
            // local-median ratio
            let mut spikes: Vec<(f32, usize, f32)> = Vec::new();
            for f in 3..n.saturating_sub(3) {
                let mut win: Vec<f32> = diffs[f.saturating_sub(10)..(f + 10).min(n)].to_vec();
                win.sort_by(|x, y| x.partial_cmp(y).unwrap());
                let med = win[win.len() / 2].max(0.05);
                spikes.push((diffs[f] / med, f, diffs[f]));
            }
            spikes.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
            let mut sel: Vec<(f32, usize, f32)> = Vec::new();
            for s in spikes {
                if sel.iter().all(|o| (o.1 as i32 - s.1 as i32).abs() > 15) {
                    sel.push(s);
                }
                if sel.len() >= 8 {
                    break;
                }
            }
            for (k, (ratio, f, d)) in sel.iter().enumerate() {
                let t = t0 + *f as f32 / 30.0;
                println!("spike {}: t={:.2}s ratio {:.2} diff {:.2}", k, t, ratio, d);
                for (j, tt) in [t - 1.0 / 30.0, t].iter().enumerate() {
                    let (cam, sun_el, max_d) = dir.at(*tt);
                    r.sun.set(sun_dir(sun_el));
                    r.frame(&cam, *tt, true, true, max_d, true);
                    std::fs::write(format!("out/pops/s{}_{}.rgba", k, j), r.frame_pixels()).unwrap();
                }
            }
        }
        "dolly" => {
            // LOD pop detector: fly straight at one tree in 0.1 m steps; the change between consecutive frames in the centre of the
            // picture is smooth for a seamless LOD chain and spikes at a hand-over distance if something pops
            let azi: f32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0);
            let dir = Director::new(&r);
            r.sun.set(sun_dir(40.0));
            let tc = dir.tree + Vec3::new(0.0, 7.0, 0.0);
            let dd = Vec3::new(azi.to_radians().cos(), 0.0, azi.to_radians().sin());
            let env_f = |k: &str, v: f32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(v);
            let mut d = env_f("DOLLY_D0", 90.0);
            let d_end = env_f("DOLLY_D1", 4.0);
            let d_step = env_f("DOLLY_STEP", 0.1);
            let mut prev: Vec<u8> = Vec::new();
            let mut rec: Vec<(f32, f32)> = Vec::new();
            while d > d_end {
                let pos = tc + (dd * 0.866 + Vec3::new(0.0, 0.5, 0.0)) * d;
                let cam = Cam { pos, fwd: (tc - pos).normalize() };
                r.frame(&cam, 5.0, true, true, 60000.0, true);
                let px = r.frame_pixels();
                if !prev.is_empty() {
                    let (mut s, mut n) = (0u64, 0u64);
                    for y in (240..840).step_by(2) {
                        for x in (660..1260).step_by(2) {
                            let i = (y * w as usize + x) * 4;
                            for c in 0..3 {
                                s += (px[i + c] as i32 - prev[i + c] as i32).unsigned_abs() as u64;
                            }
                            n += 3;
                        }
                    }
                    rec.push((d, s as f32 / n as f32));
                }
                prev = px;
                d -= d_step;
            }
            let mut out = String::new();
            for (d, v) in &rec {
                out += &format!("{:.1},{:.3}\n", d, v);
            }
            std::fs::write(format!("out/dolly_{}.csv", azi as i32), out).unwrap();
            let mut sp: Vec<(f32, f32, f32)> = Vec::new();
            for i in 8..rec.len().saturating_sub(8) {
                let mut win: Vec<f32> = rec[i - 8..i + 8].iter().map(|x| x.1).collect();
                win.sort_by(|x, y| x.partial_cmp(y).unwrap());
                let med = win[8].max(0.05);
                sp.push((rec[i].1 / med, rec[i].0, rec[i].1));
            }
            sp.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
            let mut sel: Vec<(f32, f32, f32)> = Vec::new();
            for s in sp {
                if sel.iter().all(|o| (o.1 - s.1).abs() > 1.0) {
                    sel.push(s);
                }
                if sel.len() >= 8 {
                    break;
                }
            }
            for s in sel {
                println!("azimuth {:>3}: distance {:>5.1} m   change x{:.2} of local median (abs {:.2})", azi, s.1, s.0, s.2);
            }
        }
        _ => println!("modes: bench | video [secs] | still [t] | popscan [t0] [t1] | dolly [azimuth]"),
    }
}

#[cfg(test)]
mod keys_test;
#[cfg(test)]
mod moving_test;
#[cfg(test)]
mod two_test;
#[cfg(test)]
mod shader_check;
#[cfg(test)]
mod dry_run;
#[cfg(test)]
mod world_interaction_tests {
    use super::*;

    #[test]
    fn shaders_compile_cleanly() {
        needs!(Card);
        let gpu = init_gpu();
        let _grass = shader(&gpu, "grass test", &format!("{}\n{}", GROUND, include_str!("grass.wgsl")));
        let _props = shader(&gpu, "props test", &format!("{}\n{}", include_str!("propscom.wgsl").replace("PROPS_N", "45").replace("PROPS_CAP", "256"), include_str!("props.wgsl")));
        let tnear_src = format!(
            "@group(0) @binding(0) var<uniform> q: vec4<f32>;\n\
             @group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;\n\
             @group(0) @binding(2) var<storage, read_write> out: array<vec4<u32>>;\n\
             @compute @workgroup_size(1) fn tnear() {{ out[0] = vec4<u32>(0u); }}\n"
        );
        let _tnear = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tnear test"),
            source: wgpu::ShaderSource::Wgsl(tnear_src.into()),
        });
        println!("WGSL validation passed: grass.wgsl, props.wgsl, tnear");
    }

    #[test]
    fn hillside_running_and_obstacles() {
        needs!(Assets, Card);
        set_world(&Params::default());
        // Locate a genuine hillside (slope 0.22..0.40) on dry land
        let mut hill_pt = glam::Vec2::ZERO;
        let mut hill_up = glam::Vec2::Y;
        let mut found_slope = 0.0f32;
        for k in 0..40000 {
            let (rad, an) = ((k as f32).sqrt() * 4.5, k as f32 * 2.3999632);
            let p = glam::Vec2::new(rad * an.cos(), rad * an.sin());
            let h = terrain_h(p.x, p.y);
            if h < 12.0 || h > 220.0 { continue; }
            let n = terrain_normal(p.x, p.y);
            let up = glam::Vec2::new(-n.x, -n.z);
            let sl = up.length() / n.y.max(0.1);
            if sl > 0.24 && sl < 0.38 {
                hill_pt = p;
                hill_up = up.normalize();
                found_slope = sl;
                break;
            }
        }
        assert!(found_slope > 0.20, "failed to find hillside test site");

        let gpu = init_gpu();
        let (mut sc, _st) = creator::Scene::new_world(gpu, 640, 360, None).expect("creator scene");
        // Place a solid boulder & tree trunk off to the side first so uphill/downhill test is clear, then place directly ahead
        sc.place_world(hill_pt, hill_up.x.atan2(hill_up.y));

        // 1) Run UPHILL for 1.5 s
        let mut min_hips_up = f32::MAX;
        let mut air_frames_up = 0u32;
        let y0 = terrain_h(hill_pt.x, hill_pt.y);
        for _ in 0..90 {
            sc.set_world_steer(hill_up, None, 1, (sc.world_hips() - Vec3::new(hill_up.x, -0.4, hill_up.y) * 3.0, Vec3::new(hill_up.x, 0.0, hill_up.y)));
            sc.step_world(1.0 / 60.0);
            let above = sc.world_hips().y - terrain_h(sc.place.x, sc.place.y);
            min_hips_up = min_hips_up.min(above);
            if sc.act.airborne() { air_frames_up += 1; }
        }
        let y_up = terrain_h(sc.place.x, sc.place.y);
        println!("UPHILL (slope {:.2}): climbed +{:.2} m, min_hips_above={:.2} m, air_frames={}, ragdoll={}", found_slope, y_up - y0, min_hips_up, air_frames_up, sc.world_ragdoll_state());
        assert!(y_up > y0 + 0.5, "should climb uphill cleanly");
        assert!(min_hips_up > 0.63, "should NOT squat while running uphill (min_hips_above={:.2})", min_hips_up);

        // 2) Turn around and run DOWNHILL for 2.5 s (includes 180-deg pivot from uphill run)
        let hill_dn = -hill_up;
        let mut min_hips_dn = f32::MAX;
        let mut min_hips_turn = f32::MAX; // turning round on a jog, the recorded person goes down to 0.57 m for a moment
        let mut max_hips_dn = 0.0f32;
        let mut air_frames_dn = 0u32;
        for step_i in 0..150 {
            sc.set_world_steer(hill_dn, None, 1, (sc.world_hips() - Vec3::new(hill_dn.x, -0.4, hill_dn.y) * 3.0, Vec3::new(hill_dn.x, 0.0, hill_dn.y)));
            sc.step_world(1.0 / 60.0);
            let above = sc.world_hips().y - terrain_h(sc.place.x, sc.place.y);
            if step_i < 90 {
                min_hips_turn = min_hips_turn.min(above);
            } else {
                min_hips_dn = min_hips_dn.min(above);
                max_hips_dn = max_hips_dn.max(above);
            }
            if sc.act.airborne() { air_frames_dn += 1; }
        }
        let y_dn = terrain_h(sc.place.x, sc.place.y);
        println!("DOWNHILL (slope {:.2}): descended {:.2} m, lowest in the turn {:.2}, steady hips_above=[{:.2}, {:.2}] m, air_frames={}, ragdoll={}", found_slope, y_dn - y_up, min_hips_turn, min_hips_dn, max_hips_dn, air_frames_dn, sc.world_ragdoll_state());
        assert!(y_dn < y_up - 0.5, "should descend downhill cleanly (got {:.2} m)", y_dn - y_up);
        assert_eq!(air_frames_dn, 0, "must NOT falsely enter air state running downhill");
        assert!(min_hips_turn > 0.48, "turning round she must not sink to the ground (got {:.2})", min_hips_turn);
        assert!(min_hips_dn > 0.63 && max_hips_dn < 1.12, "downhill hips height must stay grounded and upright (got [{:.2}, {:.2}])", min_hips_dn, max_hips_dn);

        // 3) Debris step-on (low rock, tilted fallen log, fallen branch) + tall boulder blocking + tree trunk sprint impact
        let p0 = sc.place;
        let g0 = terrain_h(p0.x, p0.y);
        let low_rock = props::Debris {
            pos: Vec3::new(p0.x, g0 + 0.14, p0.y),
            rot: glam::Quat::IDENTITY,
            half: Vec3::new(0.45, 0.16, 0.45),
            radius: 0.65,
            top: g0 + 0.30,
            kind: 6,
            ..Default::default()
        };
        // Tilted 3.2 m log (kind=2) whose rotated AABB top is inflated to +0.62 m, yet local mid-plane height at center is only +0.26 m
        let log_pt = p0 + glam::Vec2::new(-2.0, 0.0);
        let lg = terrain_h(log_pt.x, log_pt.y);
        let tilted_log = props::Debris {
            pos: Vec3::new(log_pt.x, lg + 0.08, log_pt.y),
            rot: glam::Quat::from_rotation_z(0.24),
            half: Vec3::new(1.60, 0.18, 0.24),
            radius: 1.65,
            top: lg + 0.64,
            kind: 2,
            ..Default::default()
        };
        // Fallen branch / wood (kind=1)
        let wood_pt = p0 + glam::Vec2::new(0.0, -2.0);
        let wg = terrain_h(wood_pt.x, wood_pt.y);
        let fallen_wood = props::Debris {
            pos: Vec3::new(wood_pt.x, wg + 0.10, wood_pt.y),
            rot: glam::Quat::from_rotation_y(0.4),
            half: Vec3::new(0.90, 0.12, 0.16),
            radius: 0.92,
            top: wg + 0.22,
            kind: 1,
            ..Default::default()
        };
        let boulder_at = p0 + glam::Vec2::new(0.0, 2.0);
        let bg = terrain_h(boulder_at.x, boulder_at.y);
        let tall_boulder = props::Debris {
            pos: Vec3::new(boulder_at.x, bg + 0.55, boulder_at.y),
            rot: glam::Quat::IDENTITY,
            half: Vec3::new(0.75, 0.65, 0.75),
            radius: 1.05,
            top: bg + 1.20,
            kind: 7,
            ..Default::default()
        };
        sc.stage.debris = vec![low_rock, tilted_log, fallen_wood, tall_boulder];
        sc.stage.debris_dirty = true;
        // Verify low rock raises walkable ground surface and does NOT horizontally block stepping onto it
        assert!(sc.stage.ground(p0, g0, 0.48) > g0 + 0.20, "low rock should be walkable");
        assert!(sc.stage.out(p0, g0, 0.26).length() < 0.01, "low rock must allow stepping on/over, not block horizontally");
        // Verify tilted log center is walkable (uses exact mid-plane projection, not inflated AABB top) and does not block stepping over
        let log_h = sc.stage.ground(log_pt, lg, 0.48);
        assert!(log_h > lg + 0.18 && log_h < lg + 0.42, "tilted log should have accurate local step-on height (got +{:.2} m)", log_h - lg);
        assert!(sc.stage.out(log_pt, lg, 0.26).length() < 0.01, "tilted log center should be step-overable");
        // Verify fallen wood/branch (kind=1) raises foot height cleanly
        assert!(sc.stage.ground(wood_pt, wg, 0.48) > wg + 0.14, "fallen wood should be walkable/collidable");
        // Verify tall boulder pushes player out horizontally
        let push_b = sc.stage.out(boulder_at + glam::Vec2::new(0.0, -0.60), bg, 0.26);
        assert!(push_b.length() > 0.15, "tall boulder must block player");

        // Sprint head-on into a tree trunk placed 2.6 m ahead
        let trunk_xz = p0 + glam::Vec2::new(2.6, 0.0);
        let tg = terrain_h(trunk_xz.x, trunk_xz.y);
        sc.stage.trunks = vec![(Vec3::new(trunk_xz.x, tg, trunk_xz.y), 0.38, 8.0)];
        sc.stage.trunks_dirty = true;
        sc.place_world(p0, std::f32::consts::FRAC_PI_2);
        let mut max_bump = 0.0f32;
        let mut min_dist_trunk = f32::MAX;
        for _ in 0..90 {
            sc.set_world_steer(glam::Vec2::X, None, 2, (sc.world_hips() - Vec3::X * 3.0, Vec3::X));
            sc.step_world(1.0 / 60.0);
            max_bump = max_bump.max(sc.stage.bump.length());
            min_dist_trunk = min_dist_trunk.min(sc.place.distance(trunk_xz));
        }
        println!("TRUNK SPRINT: min_dist={:.2} m (trunk r=0.38), max_bump={:.2} m/s, ragdoll={}", min_dist_trunk, max_bump, sc.world_ragdoll_state());
        assert!(min_dist_trunk >= 0.56, "character must not clip into trunk (min_dist={:.2})", min_dist_trunk);
        assert!(max_bump > 1.5, "sprinting into trunk should fire physical bump impulse (got {:.2})", max_bump);
    }

    #[test]
    fn ui_isolation_and_preview() {
        needs!(Card);
        // 1) Verify zero gameplay-to-UI input bleed when menu is closed, even with active gamepad sticks & buttons
        let gpu = init_gpu();
        let dummy = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui test tex"),
            size: wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = dummy.create_view(&Default::default());
        let mut ug = ui_gpu::UiRenderer::new(&gpu, wgpu::TextureFormat::Rgba8Unorm, &view, (16, 16));
        let mut st = ui_kit::UiState::new();
        assert!(!st.any_drawer_open(), "drawer must start closed");
        let mut params = Params::default();
        let mut pads = gamepad::Gamepads::new();
        pads.pads[0].connected = true;
        pads.pads[0].lx = 0.95;
        pads.pads[0].ly = -0.90;
        pads.pads[0].buttons = gamepad::BTN_A | gamepad::BTN_B | gamepad::BTN_LB | gamepad::BTN_RB | gamepad::BTN_DPAD_DOWN;
        pads.pads[0].prev_buttons = 0; // simulate fresh press on all buttons!
        let info = ui_proto::HudInfo {
            menu: None,
            anim: None,
            last_key: None,
            fps: 60.0,
            walking: true,
            slow: false,
            ragdoll_on: true,
            ragdoll_state: "anim",
            doll: false,
            alt: 149.8,
            visible_trees: "1.20M",
            ground_y: 149.8,
            sun_elev: 30.0,
            active_keys: ui_proto::ActiveHints::default(),
            strafe: false,
            clip_name: "MOB1_Stand_Relaxed_Idle",
            mob_cov: (304, 304),
            npc_count: 0,
            npc_summary: "None spawned",
            npc_wander: true,
            flock_summary: "1240 birds in 6 flocks",
            flock_kind: "barn swallow",
            beast_summary: "64 about",
            beast_kind: "red deer",
            beasts_on: true,
            folk_on: true,
            sun_goes: true,
            hour: 8.0,
            above: true,
            flocks_wild: true,
        };
        let ui_in = ui_kit::UiInput {
            dt: 1.0 / 60.0,
            now: 1.0,
            mouse: (800.0, 450.0),
            mouse_down: true,
            mouse_pressed: true,
            ..Default::default()
        };
        let mut ctx = ui_kit::UiCtx::begin(&mut st, &mut ug, &pads, ui_in, 1600.0, 900.0);
        let actions = ui_proto::draw_prototype(&mut ctx, &mut params, &info);
        let _ = ctx.finish();
        assert_eq!(actions, ui_proto::ProtoActions::default(), "moving / pressing gamepad buttons while menu is closed must trigger ZERO UI actions");
        assert!(!st.pointer_over_ui, "pointer must never be captured by UI when menu is closed");
        assert!(st.players[0].focused.is_none(), "focus must remain None while menu is closed");

        // 2) Render preview PNGs for visual inspection
        drop(ug);
        drop(view);
        drop(dummy);
        drop(gpu);
        ui_preview(1600, 900);
    }

    #[test]
    fn ragdoll_collider_refresh_never_panics() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let gpu = init_gpu();
        let (mut sc, _st) = creator::Scene::new_world(gpu, 640, 360, None).expect("creator scene");
        let p0 = glam::Vec2::new(12.0, 12.0);
        let g0 = terrain_h(p0.x, p0.y);
        sc.stage.debris = vec![
            props::Debris { pos: Vec3::new(p0.x + 0.6, g0 + 0.14, p0.y), rot: glam::Quat::from_rotation_z(0.2), half: Vec3::new(1.2, 0.16, 0.22), radius: 1.25, top: g0 + 0.45, kind: 2, ..Default::default() },
            props::Debris { pos: Vec3::new(p0.x - 0.5, g0 + 0.12, p0.y + 0.5), rot: glam::Quat::IDENTITY, half: Vec3::new(0.45, 0.16, 0.45), radius: 0.65, top: g0 + 0.28, kind: 6, ..Default::default() },
        ];
        sc.stage.trunks = vec![(Vec3::new(p0.x + 2.2, terrain_h(p0.x + 2.2, p0.y), p0.y), 0.35, 8.0)];
        sc.stage.debris_dirty = true;
        sc.stage.trunks_dirty = true;
        sc.place_world(p0, 0.0);
        for _ in 0..5 {
            sc.step_world(1.0 / 60.0);
        }

        // Hard knockdown shove -> falls onto terrain/debris, then refresh ALL static colliders while active contacts exist!
        sc.world_poke(1250.0);
        let mut saw_fall = false;
        let mut saw_down_or_rise = false;
        for step_i in 0..360 {
            if step_i % 15 == 10 {
                // Force terrain heightfield + trunks + debris collider swap mid-ragdoll (previously panicked on shapes[other]!)
                sc.stage.invalidate_terrain();
                sc.stage.trunks_dirty = true;
                sc.stage.debris_dirty = true;
            }
            sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            assert!(sc.world_hips().is_finite(), "ragdoll hips must remain finite at step {}", step_i);
            match sc.world_ragdoll_state() {
                "fall" => saw_fall = true,
                "down" | "rise" => saw_down_or_rise = true,
                _ => {}
            }
        }
        assert!(saw_fall, "hard shove should trigger ragdoll fall");
        assert!(saw_down_or_rise, "ragdoll should progress through fall -> down/rise cleanly");
        // Verify mid-ragdoll place_world reset cleans up cleanly and survives a second shove
        sc.place_world(p0, 0.0);
        sc.world_poke(1150.0);
        for _ in 0..60 {
            sc.step_world(1.0 / 60.0);
            assert!(sc.world_hips().is_finite());
        }
        println!("RAGDOLL STRESS PASSED: fall={}, down/rise={}, post-reset state={}", saw_fall, saw_down_or_rise, sc.world_ragdoll_state());
    }

    #[test]
    fn mobility_pro_full_304_coverage() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let gpu = init_gpu();
        let (mut sc, _st) = creator::Scene::new_world(gpu, 640, 360, None).expect("creator scene");
        let (name0, (used, total)) = sc.world_clip_info();
        println!("MOBILITY PRO COVERAGE: {}/{} (initial clip: {})", used, total, name0);
        assert_eq!(total, 304, "expected all 304 unique Mobility 27B Pro clips (286 MOTN + 18 Aim Offsets)");
        assert_eq!(used, 304, "100% of all 304 Mobility 27B Pro clips must be indexed and active");

        let p0 = glam::Vec2::new(0.0, 0.0);
        sc.place_world(p0, 0.0);
        let mut seen = std::collections::HashSet::<String>::new();
        let mut record = |sc: &creator::Scene| {
            assert!(sc.world_hips().is_finite(), "hips must stay finite");
            let (cn, _) = sc.world_clip_info();
            if !cn.is_empty() {
                seen.insert(cn.to_string());
            }
        };

        // 1) Idle + Emotes (Fidgets + Conversations) + Aim Offsets sweep
        for i in 0..8 {
            sc.world_emote(i);
            for k in 0..10 {
                let look = Vec3::new((k as f32 * 0.4).sin(), (k as f32 * 0.3).cos() * 0.4, 1.0).normalize();
                sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - look * 3.0, look));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }

        // 2) Turn in place (stand) via strafe facing sweep
        for step_i in 0..60 {
            let ang = if step_i < 25 { std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
            let f = glam::Vec2::new(ang.sin(), ang.cos());
            sc.set_world_steer(glam::Vec2::ZERO, Some(ang), 1, (sc.world_hips() - Vec3::new(f.x, 0.0, f.y) * 3.0, Vec3::new(f.x, 0.0, f.y)));
            sc.step_world(1.0 / 60.0);
            record(&sc);
        }

        // 3) Walk, Jog, Run: Starts, Cruise, Circular arcs, Sharp 180° Pivot, Stops
        for speed in [0usize, 1, 2] {
            for _ in 0..45 {
                sc.set_world_steer(glam::Vec2::Y, None, speed, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
            // Gentle curve (triggers CIR loop)
            for k in 0..30 {
                let a = (k as f32) * 0.045;
                let dir = glam::Vec2::new(a.sin(), a.cos());
                sc.set_world_steer(dir, None, speed, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
            // Sharp 180° pivot
            for _ in 0..30 {
                sc.set_world_steer(-glam::Vec2::Y, None, speed, (sc.world_hips() + Vec3::Z * 3.0, -Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
            // Foot-phase-matched Stop
            for _ in 0..25 {
                sc.set_world_steer(glam::Vec2::ZERO, None, speed, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }

        // 4) 8-way strafing & backpedal (Walk + Jog)
        let strafe_dirs = [
            glam::Vec2::X, -glam::Vec2::X, -glam::Vec2::Y,
            glam::Vec2::new(0.7, 0.7), glam::Vec2::new(-0.7, -0.7),
        ];
        for &d in &strafe_dirs {
            for _ in 0..18 {
                sc.set_world_steer(d, Some(0.0), 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }

        // 5) Crouch transition, Crouch 8-way walk, Crouch turns, Stand back up
        sc.world_crouch();
        for _ in 0..30 {
            sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            record(&sc);
        }
        for &d in &[glam::Vec2::Y, glam::Vec2::X, -glam::Vec2::Y] {
            for _ in 0..25 {
                sc.set_world_steer(d, Some(0.0), 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }
        sc.world_crouch();
        for _ in 0..30 {
            sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            record(&sc);
        }

        // 6) Stand Hop, Stand Jump, Moving Jog Jump, Moving Run Jump
        sc.world_hop();
        for _ in 0..55 {
            sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            record(&sc);
        }
        sc.world_jump();
        for _ in 0..60 {
            sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
            sc.step_world(1.0 / 60.0);
            record(&sc);
        }
        for speed in [1usize, 2] {
            for _ in 0..25 {
                sc.set_world_steer(glam::Vec2::Y, None, speed, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
            sc.world_jump();
            for _ in 0..65 {
                sc.set_world_steer(glam::Vec2::Y, None, speed, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }

        // 7) All 4 Directional Deaths + clean reset
        for dir in 0..4 {
            sc.world_death(dir);
            for _ in 0..18 {
                sc.set_world_steer(glam::Vec2::ZERO, None, 1, (sc.world_hips() - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(1.0 / 60.0);
                record(&sc);
            }
        }
        println!("MOBILITY PRO LIVE EXERCISE: {} distinct clips played cleanly with finite poses", seen.len());
        assert!(seen.len() >= 20, "expected rich variety of Mobility Pro clips played during exercise (got {})", seen.len());
    }

    #[test]
    fn npc_spawner_walk_and_euphoria_collisions() {
        needs!(Assets, Card);
        let params = Params::default();
        set_world(&params);
        let gpu = init_gpu();
        let (mut player, st) = creator::Scene::new_world(gpu, 128, 128, None).expect("body.bin present");

        // Find a flat dry clearing for deterministic walking & collision tests
        let mut spot = glam::Vec2::ZERO;
        let mut best = f32::MAX;
        for i in 0..4000 {
            let a = i as f32 * 2.39996;
            let r = 8.0 + (i as f32).sqrt() * 2.5;
            let p = glam::Vec2::new(a.cos() * r, a.sin() * r);
            let (h, w) = land(p.x, p.y);
            if h > w + 2.0 && h < 180.0 {
                let slope = 1.0 - terrain_normal(p.x, p.y).y;
                if slope < best {
                    best = slope;
                    spot = p;
                    if slope < 0.002 {
                        break;
                    }
                }
            }
        }
        player.place_world(spot, 0.0);

        let mut mgr = npc::NpcManager::default();
        // 1) Spawn 2 distinct randomized full NPCs (body + hair + pooled Hero GPU state)
        let msg1 = mgr.spawn(&mut player, &st, glam::Vec2::Y, 1.0).expect("spawn npc 1");
        let msg2 = mgr.spawn(&mut player, &st, glam::Vec2::X, 2.5).expect("spawn npc 2");
        println!("NPC SPAWN: {msg1} | {msg2}");
        assert_eq!(mgr.npcs.len(), 2);
        assert!(!mgr.npcs[0].scene.hairs.is_empty(), "NPC 1 should be promoted to Hero with strand hair/brows/lashes");
        assert_ne!(mgr.npcs[0].scene.c.base.m, mgr.npcs[1].scene.c.base.m, "two spawned NPCs should have different randomized bodies");

        // 2) Let NPCs autonomously walk around for 3.5 s and verify they move & play locomotion clips cleanly
        let start_p0 = mgr.npcs[0].scene.place;
        let start_p1 = mgr.npcs[1].scene.place;
        let mut npc_clips: std::collections::HashSet<String> = Default::default();
        for _ in 0..210 {
            let cam_p = player.world_hips() - Vec3::Z * 3.0;
            player.set_world_steer(glam::Vec2::ZERO, None, 0, (cam_p, Vec3::Z));
            let _ = mgr.step_all(&mut player, &st, cam_p, 1.0 / 60.0);
            for n in &mgr.npcs {
                assert!(n.scene.world_hips().is_finite(), "NPC hips must stay finite while wandering");
                npc_clips.insert(n.scene.world_clip_info().0);
            }
        }
        let moved0 = mgr.npcs[0].scene.place.distance(start_p0);
        let moved1 = mgr.npcs[1].scene.place.distance(start_p1);
        println!("NPC WANDER: npc0 moved {moved0:.2} m, npc1 moved {moved1:.2} m, clips={npc_clips:?}");
        assert!(moved0.max(moved1) > 1.2, "at least one NPC should walk meaningfully during autonomous wander");

        // 3) Verify GPU multi-character prep + batched world color + SSS + TAA trail executes with ZERO wgpu errors
        {
            let dv = &st.gpu.device;
            let depth = dv
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("test depth"),
                    size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 4,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let hdr = dv
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("test hdr"),
                    size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let trail_out = dv
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("test trail"),
                    size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let mut e = dv.create_command_encoder(&Default::default());
            let eye = player.world_hips() + Vec3::new(0.0, 1.5, -4.0);
            let fwd = (player.world_hips() - eye).normalize();
            let right = fwd.cross(Vec3::Y).normalize();
            let up = right.cross(fwd);
            let vp = Mat4::from_cols(
                Vec4::new(right.x, up.x, fwd.x, 0.0),
                Vec4::new(right.y, up.y, fwd.y, 0.0),
                Vec4::new(right.z, up.z, fwd.z, 0.0),
                Vec4::new(-right.dot(eye), -up.dot(eye), -fwd.dot(eye), 1.0),
            );
            let sun = Vec3::new(0.4, 0.7, 0.5).normalize();
            let p_prep = st.prep_world(&player, &mut e, vp, eye, fwd, right, up, 50f32.to_radians(), sun, 1.0, 1.0);
            let heroes = mgr.visible_heroes(eye);
            let n_preps: Vec<_> = heroes
                .iter()
                .map(|(sc, cg)| st.prep_extra(cg, sc, &mut e, vp, eye, fwd, right, up, 50f32.to_radians(), sun, 1.0, 1.0))
                .collect();
            let extras: Vec<_> = heroes.iter().zip(&n_preps).map(|((sc, cg), p)| (*sc, *cg, p)).collect();
            st.draw_world_color_all(&player, &p_prep, &extras, &mut e, &depth, &hdr, false);
            let look = trail::Look {
                draw: vp.to_cols_array_2d(),
                now: vp.to_cols_array_2d(),
                was: vp.to_cols_array_2d(),
                eye: eye.extend(0.0).into(),
                right: right.extend(0.46).into(),
                up: up.extend(0.46).into(),
                fwd: fwd.extend(0.0).into(),
            };
            st.trail_world_all(&player, &p_prep, &extras, &mut e, &look, &depth, &trail_out);
            st.gpu.queue.submit(Some(e.finish()));
            wait(&st.gpu);
        }

        // 4a) Slow walk directly into NPC 0 and verify solid physical collision (player does NOT clip through NPC!)
        mgr.wander = false;
        let walk_target = spot + glam::Vec2::new(0.0, 1.5);
        player.place_world(spot, 0.0);
        mgr.reposition(&mut player, 0, walk_target, std::f32::consts::PI);
        mgr.reposition(&mut player, 1, spot + glam::Vec2::new(10.0, 0.0), 0.0);
        for _ in 0..20 {
            let cam_p = player.world_hips() - Vec3::Z * 3.0;
            player.set_world_steer(glam::Vec2::ZERO, None, 0, (cam_p, Vec3::Z));
            let _ = mgr.step_all(&mut player, &st, cam_p, 1.0 / 60.0);
        }
        let mut min_walk_dist = f32::MAX;
        for _ in 0..90 {
            let cam_p = player.world_hips() - Vec3::Z * 3.0;
            let to_npc = mgr.npcs[0].scene.place - player.place;
            player.set_world_steer(to_npc.normalize_or(glam::Vec2::Y), None, 0, (cam_p, Vec3::Z));
            let _ = mgr.step_all(&mut player, &st, cam_p, 1.0 / 60.0);
            let p_h = player.world_hips();
            let n_h = mgr.npcs[0].scene.world_hips();
            let d = glam::Vec2::new(n_h.x - p_h.x, n_h.z - p_h.z).length();
            min_walk_dist = min_walk_dist.min(d);
        }
        println!("SLOW WALK SOLID COLLISION: min_hip_dist={min_walk_dist:.2} m, npc_state={}", mgr.npcs[0].scene.world_ragdoll_state());
        assert!(min_walk_dist > 0.36, "player must have solid collision and never clip through NPC (min_dist={min_walk_dist:.2})");

        // 4b) Sprint directly into NPC 0 and verify GTA-style Euphoria stumble -> fall -> recovery!
        let target_pos = spot + glam::Vec2::new(0.0, 4.5);
        player.place_world(spot, 0.0);
        mgr.reposition(&mut player, 0, target_pos, std::f32::consts::PI);
        for _ in 0..22 {
            let cam_p = player.world_hips() - Vec3::Z * 3.0;
            player.set_world_steer(glam::Vec2::ZERO, None, 0, (cam_p, Vec3::Z));
            let _ = mgr.step_all(&mut player, &st, cam_p, 1.0 / 60.0);
        }

        let mut saw_balance = false;
        let mut saw_fall = false;
        let mut saw_down_or_rise = false;
        let mut peak_hit = 0.0f32;
        for f in 0..420 {
            let cam_p = player.world_hips() - Vec3::Z * 3.0;
            let to_npc = mgr.npcs[0].scene.place - player.place;
            let go = if f < 130 && !saw_fall { to_npc.normalize_or(glam::Vec2::Y) } else { glam::Vec2::ZERO };
            let gait = if f < 130 && !saw_fall { 2 } else { 0 };
            player.set_world_steer(go, None, gait, (cam_p, Vec3::Z));
            let hit = mgr.step_all(&mut player, &st, cam_p, 1.0 / 60.0);
            peak_hit = peak_hit.max(hit);
            let st_now = mgr.npcs[0].scene.world_ragdoll_state();
            if st_now == "balance" {
                saw_balance = true;
            }
            if st_now == "fall" {
                saw_fall = true;
            }
            if st_now == "down" || st_now == "rise" {
                saw_down_or_rise = true;
            }
            assert!(player.world_hips().is_finite() && mgr.npcs[0].scene.world_hips().is_finite());
        }
        println!("GTA EUPHORIA COLLISION: peak_hit={peak_hit:.2} m/s, saw_balance={saw_balance}, saw_fall={saw_fall}, saw_down_or_rise={saw_down_or_rise}, final_state={}", mgr.npcs[0].scene.world_ragdoll_state());
        assert!(peak_hit > 2.2, "sprinting into NPC must register strong impact (got {peak_hit:.2})");
        assert!(saw_balance || saw_fall, "sprinting into NPC must trigger Euphoria balance stumble or fall");
        assert!(saw_fall, "full-speed sprint collision into NPC must knock them into State::Fall");

        // 5) Clean despawn
        let cleared = mgr.clear(&mut player, &st);
        assert_eq!(cleared, 2);
        assert!(mgr.npcs.is_empty());
    }

    // The fighting stance while strafing: the legs go on as they were, nothing jumps, and it comes and goes with the key
    #[test]
    fn guard_over_strafing() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let run = |guard: bool| {
            let (mut sc, _st) = creator::Scene::new_world(init_gpu(), 64, 64, None).expect("human assets must exist");
            sc.stage.bodies = false; // (the recordings alone: no muscles)
            sc.place_world(glam::Vec2::ZERO, 0.0);
            let dt = 1.0 / 60.0;
            (0..570).map(|f| {
                let t = f as f32 * dt;
                // stand, strafe left, back, to the right at a walk, stand
                let (go, gait) = match t { t if t < 1.0 => (glam::Vec2::ZERO, 1), t if t < 3.5 => (glam::Vec2::X, 1), t if t < 5.0 => (-glam::Vec2::Y, 1), t if t < 7.5 => (-glam::Vec2::X, 0), _ => (glam::Vec2::ZERO, 1) };
                // hands up at 0.5, down at 4; up again at 5.5 and let go at once, up at 6 until 8
                sc.world_guard(guard && ((0.5..4.0).contains(&t) || (5.5..5.7).contains(&t) || (6.0..8.0).contains(&t)));
                let hips = sc.world_hips();
                sc.set_world_steer(go, Some(0.0), gait, (hips - Vec3::Z * 3.0, Vec3::Z));
                sc.step_world(dt);
                (sc.pose.t.clone(), sc.world_guarding())
            }).collect::<Vec<_>>()
        };
        let (plain, boxed) = (run(false), run(true));
        let (sc, _st) = creator::Scene::new_world(init_gpu(), 64, 64, None).unwrap();
        let b = |n: &str| sc.d.bone(n);
        let (hands, feet, chest, head) = ([b("wrist.L"), b("wrist.R")], [b("foot.L"), b("foot.R"), b("lowerleg01.L"), b("lowerleg01.R"), b("root")], b("spine01"), b("head"));
        let off = boxed.iter().zip(&plain).flat_map(|(x, y)| feet.map(|j| x.0[j].distance(y.0[j]))).fold(0.0, f32::max);
        // how much the speed of a hand, against the hips, changes from one picture to the next
        let jerk = |r: &[(Vec<Vec3>, f32)]| (2..r.len()).map(|f| {
            let p = |f: usize, j: usize| r[f].0[j] - r[f].0[feet[4]];
            (hands.iter().chain([&head]).map(|j| ((p(f, *j) - p(f - 1, *j)) - (p(f - 1, *j) - p(f - 2, *j))).length() * 1000.0).fold(0.0, f32::max), f)
        }).fold((0.0, 0), |a: (f32, usize), x| if x.0 > a.0 { x } else { a });
        println!("GUARD legs differ by {:.1} mm from strafing without; worst jolt {:.1} mm at {:.2} s (without {:.1})", off * 1000.0, jerk(&boxed).0, jerk(&boxed).1 as f32 / 60.0, jerk(&plain).0);
        for t in [0.4f32, 0.6, 0.7, 0.8, 1.0, 1.3, 2.0, 3.0, 3.9, 4.2, 4.4, 4.7, 5.0, 5.4, 5.7, 5.9, 6.2, 6.5, 7.0, 7.9, 8.3, 8.6, 9.2] {
            let (j, w) = &boxed[(t * 60.0) as usize];
            let h = hands.map(|k| j[k] - j[chest]);
            println!("GUARD {t:.1} s: {:>3.0} % | left hand up {:+.2} ahead {:+.2} side {:+.2} | right up {:+.2} ahead {:+.2} side {:+.2} | head against hips {:+.2} {:+.2}", w * 100.0, h[0].y, h[0].z, h[0].x, h[1].y, h[1].z, h[1].x, (j[head] - j[feet[4]]).x, (j[head] - j[feet[4]]).z);
        }
        assert!(off < 0.02, "only the upper body may change");
        for t in [1.3f32, 2.0, 3.0, 3.9, 7.0, 7.9] {
            assert!(hands.iter().all(|k| { let j = &boxed[(t * 60.0) as usize].0; (j[*k] - j[chest]).y > -0.30 && (j[*k] - j[chest]).z > 0.10 }), "hands up at {t}");
        }
        assert!(boxed[(5.3 * 60.0) as usize].1 == 0.0 && boxed[(9.4 * 60.0) as usize].1 == 0.0, "it ends when let go");
    }

    // what each part of a crowd costs, and how far off the ground its feet are drawn
    #[test]
    fn npc_cost() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let (mut player, st) = creator::Scene::new_world(init_gpu(), 1280, 720, None).expect("human assets must exist");
        let mut spot = glam::Vec2::ZERO;
        let mut best = f32::MAX;
        for i in 0..800 {
            let p = glam::Vec2::new((i as f32 * 7.3).sin() * 140.0, (i as f32 * 11.7).cos() * 140.0);
            let (h, w) = land(p.x, p.y);
            let slope = 1.0 - terrain_normal(p.x, p.y).y;
            if h > w + 2.0 && h < 180.0 && slope < best {
                (best, spot) = (slope, p);
            }
        }
        player.place_world(spot, 0.0);
        let dv = st.gpu.device.clone();
        let tex = |w: u32, h: u32, n: u32, f: wgpu::TextureFormat| dv.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: n, dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
        let depth = tex(1280, 720, 4, wgpu::TextureFormat::Depth32Float);
        let hdr = tex(1280, 720, 1, wgpu::TextureFormat::Rgba16Float);
        for (people, real) in [(1usize, 0usize), (1, 1), (10, 0), (10, 2), (30, 2), (100, 0), (100, 2), (100, 4)] {
            let mut mgr = npc::NpcManager::default();
            mgr.hero_budget = real;
            let t0 = Instant::now();
            mgr.spawn_many(people, &mut player, &st, glam::Vec2::Y, 1.0).unwrap();
            println!("COST making one of {people}: {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0 / people as f64);
            let mut ms = [0.0f64; 6];
            let (mut n, mut baked) = (0, 0);
            for f in 0..70 {
                let eye = player.world_hips() + Vec3::new(0.0, 1.4, -4.0);
                let fwd = (player.world_hips() + Vec3::Y * 0.4 - eye).normalize();
                let right = fwd.cross(Vec3::Y).normalize();
                let up = right.cross(fwd);
                let vp = Mat4::from_cols_array_2d(&[[1.0; 4]; 4]) * 0.0 + Mat4::from_cols(Vec4::new(right.x, up.x, 0.0, fwd.x), Vec4::new(right.y, up.y, 0.0, fwd.y), Vec4::new(right.z, up.z, 0.0, fwd.z), Vec4::new(-right.dot(eye), -up.dot(eye), 0.1, -fwd.dot(eye)));
                let sun = Vec3::new(0.4, 0.7, 0.5).normalize();
                player.set_world_steer(glam::Vec2::ZERO, None, 0, (eye, fwd));
                let mut t = Instant::now();
                let mut lap = |i: usize| { if f >= 20 { ms[i] += t.elapsed().as_secs_f64() * 1000.0; } t = Instant::now(); };
                let _ = mgr.step_all(&mut player, &st, eye, 1.0 / 60.0);
                lap(0);
                let mut e = dv.create_command_encoder(&Default::default());
                let prep = st.prep_world(&player, &mut e, vp, eye, fwd, right, up, 55f32.to_radians(), sun, 1.0, f as f32 / 60.0);
                lap(1);
                mgr.prepare_impostor_frame(&st, &mut e, vp, eye, right, up, sun, [2.2, 2.0, 1.7], [0.45, 0.55, 0.72], [0.18, 0.20, 0.14], 0.0, false, 0.0, player.act.ground(), f as f32 / 60.0, 1.0 / 60.0, None);
                lap(2);
                if f >= 20 { baked += mgr.last_bakes; n += 1; }
                let heroes = mgr.visible_heroes(eye);
                let preps: Vec<_> = heroes.iter().map(|(sc, cg)| st.prep_extra(cg, sc, &mut e, vp, eye, fwd, right, up, 55f32.to_radians(), sun, 1.0, f as f32 / 60.0)).collect();
                let extras: Vec<_> = heroes.iter().zip(&preps).map(|((sc, cg), p)| (*sc, *cg, p)).collect();
                lap(3);
                st.draw_world_color_all(&player, &prep, &extras, &mut e, &depth, &hdr, false);
                st.gpu.queue.submit(Some(e.finish()));
                lap(4);
                wait(&st.gpu);
                lap(5);
            }
            let (h, near, i) = mgr.sizes();
            let m = ms.map(|x| x / n as f64);
            println!("COST {people:>3} people, {h:>2} full {near:>3} mesh {i:>3} far: step {:.2} | player {:.2} | impostors {:.2} ({:.1} baked a frame) | real ones ready {:.2} | drawing sent {:.2} | graphics card {:.2} | in all {:.1} ms", m[0], m[1], m[2], baked as f32 / n as f32, m[3], m[4], m[5], m.iter().sum::<f64>());
            mgr.clear(&mut player, &st);
        }
    }

    // the same person as a mesh and as a picture: outline, colour, feet and the place where the shadow begins
    #[test]
    fn npc_lod_same() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let (w, h) = (640u32, 640u32);
        let (mut player, st) = creator::Scene::new_world(init_gpu(), w, h, None).expect("human assets must exist");
        // one flat place and one on a hillside
        let mut spots = [(f32::MAX, glam::Vec2::ZERO); 2];
        for i in 0..3000 {
            let p = glam::Vec2::new((i as f32 * 7.3).sin() * 240.0, (i as f32 * 11.7).cos() * 240.0);
            let (g, w) = land(p.x, p.y);
            let deg = terrain_normal(p.x, p.y).y.acos().to_degrees();
            for (s, want) in spots.iter_mut().zip([0.0, 18.0]) {
                if g > w + 2.0 && g < 180.0 && (deg - want).abs() < s.0 {
                    *s = ((deg - want).abs(), p);
                }
            }
        }
        player.place_world(spots[0].1 + glam::Vec2::new(3.0, 90.0), 0.0);
        let dv = st.gpu.device.clone();
        let tex = |w: u32, h: u32, n: u32, f, more| dv.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: n, dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more, view_formats: &[] });
        let depth = tex(w, h, 4, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty()).create_view(&Default::default());
        let hdr = tex(w, h, 1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::COPY_SRC);
        let sun_map = tex(1024, 1024, 1, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::COPY_SRC);
        let (hdr_v, sun_v) = (hdr.create_view(&Default::default()), sun_map.create_view(&Default::default()));
        let get = |t: &wgpu::Texture, w: u32, h: u32, px: u32, aspect| -> Vec<u8> {
            let row = (w * px).next_multiple_of(256);
            let b = dv.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let mut e = dv.create_command_encoder(&Default::default());
            e.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: Default::default(), aspect }, wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            st.gpu.queue.submit(Some(e.finish()));
            b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            wait(&st.gpu);
            let d = b.slice(..).get_mapped_range().unwrap().to_vec();
            (0..h).flat_map(|y| d[(y * row) as usize..][..(w * px) as usize].to_vec()).collect()
        };
        let half = |b: &[u8]| { let x = u16::from_le_bytes([b[0], b[1]]); let (e, m) = ((x >> 10 & 31) as i32, (x & 1023) as f32); if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) } };
        let sun = Vec3::new(0.5, 0.6, 0.35).normalize();
        let mut mgr = npc::NpcManager::default();
        mgr.hero_budget = 0;
        mgr.wander = false;
        mgr.spawn_many(3, &mut player, &st, glam::Vec2::Y, 1.0).unwrap();
        println!("LOD triangles {:?}", st.impostors.borrow().as_ref().unwrap().lod.levels());
        for (place, name) in spots.iter().zip(["flat", "hill"]) {
            for who in 0..3 {
                for (i, n) in mgr.npcs.iter_mut().enumerate() {
                    n.scene.place_world_crowd(place.1 + if i == who { glam::Vec2::ZERO } else { glam::Vec2::new(300.0, 50.0 * i as f32) }, 0.7 * i as f32);
                }
                let (c, _) = mgr.npcs[who].scene.impostor_bounds();
                let (id, at, gy) = (mgr.npcs[who].id, mgr.npcs[who].scene.place, mgr.npcs[who].scene.floor);
                let _ = id;
                let g = |x: f32, z: f32| world::terrain_h(at.x + x, at.y + z);
                let slope = (glam::Vec2::new(g(0.25, 0.0) - g(-0.25, 0.0), g(0.0, 0.25) - g(0.0, -0.25)) / 0.5).clamp_length_max(0.8);
                let feet = npc_lod::feet(&mut mgr.npcs[who].scene, false, slope);
                let flat = npc_lod::feet(&mut mgr.npcs[who].scene, false, glam::Vec2::ZERO);
                println!("FEET {name} person {who}: above the ground {:+.1} and {:+.1} cm (without leaning to the slope {:+.1} and {:+.1})", feet[0].1 * 100.0, feet[1].1 * 100.0, flat[0].1 * 100.0, flat[1].1 * 100.0);
                for (view, lift, turn) in [("level", 1.0f32, 0.0f32), ("from above", 22.0, 0.0), ("6 degrees further on", 8.0, 6.0)] {
                    let mut shots: Vec<(Vec<bool>, Vec<[f32; 3]>)> = vec![];
                    let mut roots = vec![];
                    // (the picture of the turned view is the one taken before turning)
                    for (n, size) in [(0, 5.0f32), (1, 15.0), (2, 30.0), (3, 100.0)] {
                        // 0: a new picture, 1: the old one has faded out, 2: look
                        for pass in 0..3 {
                            let a = if pass == 2 { turn.to_radians() } else { 0.0 };
                            let eye = c + Vec3::new(a.sin() * 40.0, lift, a.cos() * 40.0);
                            let fwd = (c - eye).normalize();
                            let right = fwd.cross(Vec3::Y).normalize();
                            let up = right.cross(fwd);
                            let f = 36.0;
                            let vp = Mat4::from_cols(Vec4::new(right.x * f, up.x * f, 0.0, fwd.x), Vec4::new(right.y * f, up.y * f, 0.0, fwd.y), Vec4::new(right.z * f, up.z * f, 0.0, fwd.z), Vec4::new(-right.dot(eye) * f, -up.dot(eye) * f, 0.1, -fwd.dot(eye)));
                            mgr.as_if = Some(size);
                            let mut e = dv.create_command_encoder(&Default::default());
                            let prep = st.prep_world(&player, &mut e, vp, eye, fwd, right, up, 3f32.to_radians(), sun, 1.0, 1.0);
                            mgr.prepare_impostor_frame(&st, &mut e, vp, eye, right, up, sun, [2.2, 2.0, 1.7], [0.45, 0.55, 0.72], [0.18, 0.20, 0.14], 0.0, false, 0.0, gy, 1.0, [1.0, 0.31, 0.0][pass], None);
                            for (v, dep) in [(&hdr_v, false), (&depth, true)] {
                                e.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: None,
                                    color_attachments: if dep { &[] } else { std::slice::from_ref(Box::leak(Box::new(Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })))) },
                                    depth_stencil_attachment: dep.then_some(wgpu::RenderPassDepthStencilAttachment { view: v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                                    timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                                });
                            }
                            e.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &sun_v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                            st.draw_world_color_all(&player, &prep, &[], &mut e, &depth, &hdr_v, false);
                            let sr = sun.cross(Vec3::Y).normalize();
                            let su = sr.cross(-sun);
                            let k = 1.0 / 2.0;
                            let svp = Mat4::from_cols(Vec4::new(sr.x * k, su.x * k, -sun.x * 0.05, 0.0), Vec4::new(sr.y * k, su.y * k, -sun.y * 0.05, 0.0), Vec4::new(sr.z * k, su.z * k, -sun.z * 0.05, 0.0), Vec4::new(-sr.dot(c) * k, -su.dot(c) * k, sun.dot(c) * 0.05 + 0.5, 1.0));
                            st.cast_impostor_shadow(&mut e, &sun_v, 0, svp);
                            st.gpu.queue.submit(Some(e.finish()));
                            if pass < 2 { continue; }
                            let d = get(&hdr, w, h, 8, wgpu::TextureAspect::All);
                            let col: Vec<[f32; 3]> = d.chunks_exact(8).map(|b| [half(b), half(&b[2..]), half(&b[4..])]).collect();
                            shots.push((col.iter().map(|c| c.iter().sum::<f32>() > 1e-4).collect(), col));
                            // where on the ground does the shadow begin? (nearest to the feet, and how much of it)
                            let m = get(&sun_map, 1024, 1024, 4, wgpu::TextureAspect::DepthOnly);
                            let (mut near, mut area, mut far) = (f32::MAX, 0, 0f32);
                            let mid = (feet[0].0 + feet[1].0) * 0.5;
                            for (i, z) in m.chunks_exact(4).enumerate() {
                                if f32::from_le_bytes(z.try_into().unwrap()) < 1.0 {
                                    let (x, y) = (((i % 1024) as f32 + 0.5) / 512.0 - 1.0, 1.0 - ((i / 1024) as f32 + 0.5) / 512.0);
                                    let p = c + sr * (x / k) + su * (y / k);
                                    let q = p - sun * ((p.y - mid.y) / sun.y);
                                    near = near.min((feet[0].0 - q).length().min((feet[1].0 - q).length()));
                                    far = far.max((mid - q).length());
                                    area += 1;
                                }
                            }
                            roots.push((near, far, area));
                            let mesh_px = 40.0 * 2.0 / f / h as f32; // metres a pixel
                            let o = &shots[0].0;
                            let t = &shots.last().unwrap().0;
                            let (mut both, mut any) = (0, 0);
                            let mut dc = [0.0f32; 2];
                            for i in 0..o.len() {
                                both += (o[i] && t[i]) as usize;
                                any += (o[i] || t[i]) as usize;
                                if o[i] && t[i] {
                                    dc[0] += shots[0].1[i].iter().sum::<f32>();
                                    dc[1] += shots.last().unwrap().1[i].iter().sum::<f32>();
                                }
                            }
                            let low = |b: &[bool]| b.iter().rposition(|x| *x).map_or(0, |i| i as u32 / w) as f32;
                            let top = |b: &[bool]| b.iter().position(|x| *x).map_or(0, |i| i as u32 / w) as f32;
                            println!("SAME {name} person {who} {view}: {} outline {:.1} % the same, feet {:+.1} cm, head {:+.1} cm, brightness x{:.2} | shadow begins {:.0} cm from a foot, ends {:.2} m away, size {}", ["mesh 1", "mesh 2", "mesh 3", "PICTURE"][n], 100.0 * both as f32 / any.max(1) as f32, (low(o) - low(t)) * mesh_px * 100.0, (top(o) - top(t)) * mesh_px * 100.0, dc[1] / dc[0].max(1e-6), near * 100.0, far, area);
                        }
                    }
                }
            }
        }
    }

    // The hand-over between full detail and mesh (npc.rs): one person as far off as the usual view has them, drawn in full, half handed
    // over and as a mesh. Half handed over there is no hole where both cover. HAND_OUT=<folder> saves the three pictures
    #[test]
    fn npc_hand_over() {
        needs!(Assets, Card);
        set_world(&Params::default());
        let (w, h) = (256u32, 256u32);
        let (mut player, st) = creator::Scene::new_world(init_gpu(), w, h, None).expect("human assets must exist");
        let mut spot = glam::Vec2::ZERO;
        let mut best = f32::MAX;
        for i in 0..800 {
            let p = glam::Vec2::new((i as f32 * 7.3).sin() * 140.0, (i as f32 * 11.7).cos() * 140.0);
            let (g, wet) = land(p.x, p.y);
            let slope = 1.0 - terrain_normal(p.x, p.y).y;
            if g > wet + 2.0 && g < 180.0 && slope < best {
                (best, spot) = (slope, p);
            }
        }
        player.place_world(spot, 0.0);
        let mut mgr = npc::NpcManager::default();
        mgr.wander = false;
        mgr.spawn_many(1, &mut player, &st, glam::Vec2::Y, 1.0).unwrap();
        let dv = st.gpu.device.clone();
        let tex = |n: u32, f, more| dv.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: n, dimension: wgpu::TextureDimension::D2, format: f, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | more, view_formats: &[] });
        let depth = tex(4, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty()).create_view(&Default::default());
        let hdr = tex(1, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::COPY_SRC);
        let hdr_v = hdr.create_view(&Default::default());
        let half = |b: &[u8]| { let x = u16::from_le_bytes([b[0], b[1]]); let (e, m) = ((x >> 10 & 31) as i32, (x & 1023) as f32); if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) } };
        let sun = Vec3::new(0.3, 0.7, 0.6).normalize();
        let (sun_rad, sky, gnd) = ([2.2, 2.0, 1.7], [0.45, 0.55, 0.72], [0.18, 0.20, 0.14]);
        // where the usual view has them, through a window that has the pixels of a screen 1080 high and 60 degrees
        let f = 1.732 * 1080.0 / h as f32;
        let (c, _) = mgr.npcs[0].scene.impostor_bounds();
        let eye = c + Vec3::new(0.0, 4.0, 16.3);
        let fwd = (c - eye).normalize();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        let vp = Mat4::from_cols(Vec4::new(right.x * f, up.x * f, 0.0, fwd.x), Vec4::new(right.y * f, up.y * f, 0.0, fwd.y), Vec4::new(right.z * f, up.z * f, 0.0, fwd.z), Vec4::new(-right.dot(eye) * f, -up.dot(eye) * f, 0.1, -fwd.dot(eye)));
        let fov = 2.0 * (1.0 / f).atan();
        // they stand long enough for the skirt to hang still
        mgr.npcs[0].scene.set_world_steer(glam::Vec2::ZERO, None, 0, (eye, fwd));
        for _ in 0..150 {
            mgr.step_all(&mut player, &st, eye, 1.0 / 60.0);
        }
        assert!(mgr.npcs[0].is_hero(), "at 16.8 m after being near, they are drawn in full");
        // (dt: seconds since the last picture, for the far pictures)
        let draw = |mgr: &mut npc::NpcManager, player: &creator::Scene, full: f32, dt: f32| -> Vec<[f32; 3]> {
            if mgr.npcs[0].hero_slot.is_some() {
                mgr.npcs[0].full = full;
                mgr.npcs[0].scene.handed = 1.0 - full;
            }
            let mut e = dv.create_command_encoder(&Default::default());
            let mut prep = st.prep_world(player, &mut e, vp, eye, fwd, right, up, fov, sun, 1.0, 1.0);
            mgr.prepare_impostor_frame(&st, &mut e, vp, eye, right, up, sun, sun_rad, sky, gnd, 0.0, false, 0.0, mgr.npcs[0].scene.floor, 1.0, dt, None);
            let heroes = mgr.visible_heroes(eye);
            let preps: Vec<_> = heroes.iter().map(|(sc, cg)| st.prep_extra(cg, sc, &mut e, vp, eye, fwd, right, up, fov, sun, 1.0, 1.0)).collect();
            for (sc, cg) in &heroes {
                st.daylight_extra(cg, daylight::Day::new(sun_rad, sky, gnd, 0.0, eye, sc.act.ground(), 1.0, 0, false, 0.0), &st.blank_day().views());
            }
            let extras: Vec<_> = heroes.iter().zip(&preps).map(|((sc, cg), p)| (*sc, *cg, p)).collect();
            for (v, dep) in [(&hdr_v, false), (&depth, true)] {
                let col = [Some(wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.45, g: 0.5, b: 0.56, a: 1.0 }), store: wgpu::StoreOp::Store } })];
                e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: if dep { &[] } else { &col },
                    depth_stencil_attachment: dep.then_some(wgpu::RenderPassDepthStencilAttachment { view: v, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
                    timestamp_writes: None, occlusion_query_set: None, multiview_mask: None,
                });
            }
            st.draw_world_color_all(player, &prep, &extras, &mut e, &depth, &hdr_v, false);
            let row = (w * 8).next_multiple_of(256);
            let b = dv.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            e.copy_texture_to_buffer(wgpu::TexelCopyTextureInfo { texture: &hdr, mip_level: 0, origin: Default::default(), aspect: wgpu::TextureAspect::All }, wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
            st.gpu.queue.submit(Some(e.finish()));
            b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            wait(&st.gpu);
            let d = b.slice(..).get_mapped_range().unwrap().to_vec();
            (0..h).flat_map(|y| d[(y * row) as usize..][..(w * 8) as usize].chunks_exact(8).map(|p| [half(p), half(&p[2..]), half(&p[4..])]).collect::<Vec<_>>()).collect()
        };
        player.place_world(spot + glam::Vec2::new(0.0, 600.0), 0.0); // (behind the eye)
        let full = draw(&mut mgr, &player, 1.0, 0.0);
        let mid = draw(&mut mgr, &player, 0.5, 0.0);
        let mesh = draw(&mut mgr, &player, 0.0, 0.0);
        let lum = |p: &[f32; 3]| p.iter().sum::<f32>();
        let seen = |p: &[f32; 3]| (p[0] - 0.45).abs() + (p[2] - 0.56).abs() > 0.02; // (not the grey behind them)
        let close = |a: &[f32; 3], b: &[f32; 3]| (lum(a) - lum(b)).abs() <= 0.12 * lum(a).max(lum(b)) + 0.004;
        let (mut both, mut either, mut holes, mut only_full, mut only_mesh, mut l) = (0, 0, 0, 0, 0, [0.0f32; 3]);
        for i in 0..full.len() {
            either += (seen(&full[i]) || seen(&mesh[i])) as usize;
            if seen(&full[i]) && seen(&mesh[i]) {
                both += 1;
                l[0] += lum(&full[i]);
                l[1] += lum(&mesh[i]);
                l[2] += lum(&mid[i]);
                let (a, b) = (close(&mid[i], &full[i]), close(&mid[i], &mesh[i]));
                holes += !seen(&mid[i]) as usize;
                only_full += (a && !b) as usize;
                only_mesh += (b && !a) as usize;
            }
        }
        println!("HAND OVER: full {} px, mesh {} px, both {both} of {either}, brightness x{:.2}; half way x{:.2} of their mean, {holes} holes, {only_full} px only like full, {only_mesh} only like the mesh",
            full.iter().filter(|p| seen(p)).count(), mesh.iter().filter(|p| seen(p)).count(), l[1] / l[0].max(1e-6), 2.0 * l[2] / (l[0] + l[1]).max(1e-6));
        let save = |out: &str, name: &str, pic: &[[f32; 3]]| {
            let mut e = png::Encoder::new(std::fs::File::create(format!("{out}/{name}.png")).unwrap(), w, h);
            e.set_color(png::ColorType::Rgba);
            let data: Vec<u8> = pic.iter().flat_map(|p| {
                let c = p.map(|x| ((x / (1.0 + x)).powf(1.0 / 2.2) * 255.0) as u8);
                [c[0], c[1], c[2], 255]
            }).collect();
            e.write_header().unwrap().write_image_data(&data).unwrap();
        };
        if let Ok(out) = std::env::var("HAND_OUT") {
            for (name, pic) in [("full", &full), ("half", &mid), ("mesh", &mesh)] {
                save(&out, name, pic);
            }
        }
        // and far off, as a picture (the made-up person's legs do not swing, so two steps of a walk cannot be told apart here)
        let far_eye = c + Vec3::new(0.0, 8.0, 200.0);
        for _ in 0..60 {
            mgr.step_all(&mut player, &st, far_eye, 1.0 / 60.0);
        }
        assert!(mgr.npcs[0].hero_slot.is_none(), "handed over and let go");
        mgr.as_if = Some(100.0);
        mgr.reposition(&mut player, 0, spot, 0.5);
        mgr.step_all(&mut player, &st, far_eye, 1.0 / 60.0);
        draw(&mut mgr, &player, 0.0, 0.5);
        let picture = draw(&mut mgr, &player, 0.0, 0.5);
        let n = picture.iter().filter(|p| seen(p)).count();
        assert!(n > 600, "they are still there as a picture ({n})");
        if let Ok(out) = std::env::var("HAND_OUT") {
            save(&out, "picture", &picture);
        }
        assert!(both > 800, "the person is in the picture both ways ({both})");
        assert!(holes * 100 <= both, "half way, where both cover, one of the two draws ({holes} holes of {both})");
        assert!(only_full * 20 >= only_full + only_mesh && only_mesh * 20 >= only_full + only_mesh, "and both have their part");
    }

    #[test]
    fn npc_crowd_100_impostors_and_dynamic_lod() {
        needs!(Assets, Card);
        let params = Params::default();
        set_world(&params);
        let gpu = init_gpu();
        let (mut player, st) = creator::Scene::new_world(gpu, 128, 128, None).expect("human assets must exist");

        let mut spot = glam::Vec2::ZERO;
        let mut best = f32::MAX;
        for i in 0..800 {
            let p = glam::Vec2::new((i as f32 * 7.3).sin() * 140.0, (i as f32 * 11.7).cos() * 140.0);
            let (h, w) = land(p.x, p.y);
            if h > w + 2.0 && h < 180.0 {
                let slope = 1.0 - terrain_normal(p.x, p.y).y;
                if slope < best {
                    best = slope;
                    spot = p;
                    if slope < 0.004 {
                        break;
                    }
                }
            }
        }
        player.place_world(spot, 0.0);

        let mut mgr = npc::NpcManager::default();
        let t_spawn = Instant::now();
        let msg = mgr.spawn_many(100, &mut player, &st, glam::Vec2::Y, 1.0).expect("spawn 100 NPCs");
        let spawn_s = t_spawn.elapsed().as_secs_f32();
        let (heroes0, imps0) = mgr.counts();
        println!("CROWD 100 SPAWN in {spawn_s:.2} s: {msg} (pool={})", mgr.hero_pool_len());
        assert_eq!(mgr.npcs.len(), 100, "must support 100 simultaneous NPCs");
        assert!(mgr.hero_pool_len() <= npc::MAX_HERO_SLOTS, "Hero GPU pool must stay bounded <= {}", npc::MAX_HERO_SLOTS);
        assert!(heroes0 >= 1 && heroes0 <= mgr.hero_budget, "nearby NPCs should occupy pooled Hero slots");
        assert!(imps0 >= 90, "most of a crowd is not drawn in full (got {imps0})");

        // Allocate small headless 4x MSAA depth + HDR + shadow targets to exercise the full GPU bake + draw + shadow pipeline!
        let dv = &st.gpu.device;
        let depth = dv
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("crowd test depth"),
                size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 4,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let hdr = dv
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("crowd test hdr"),
                size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_d = dv
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("crowd test shadow"),
                size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());

        let starts: Vec<glam::Vec2> = mgr.npcs.iter().map(|n| n.scene.place).collect();
        let mut total_bakes = 0usize;
        let mut t_steady = Instant::now();
        const TOTAL_F: usize = 60;
        const WARMUP_F: usize = 12;
        for f in 0..TOTAL_F {
            if f == WARMUP_F {
                t_steady = Instant::now();
            }
            let eye = player.world_hips() + Vec3::new(0.0, 2.2, -5.0);
            let fwd = (player.world_hips() - eye).normalize();
            let right = fwd.cross(Vec3::Y).normalize();
            let up = right.cross(fwd);
            let vp = Mat4::from_cols(
                Vec4::new(right.x, up.x, 0.0, fwd.x),
                Vec4::new(right.y, up.y, 0.0, fwd.y),
                Vec4::new(right.z, up.z, 0.0, fwd.z),
                Vec4::new(-right.dot(eye), -up.dot(eye), 0.1, -fwd.dot(eye)),
            );
            let sun = Vec3::new(0.4, 0.7, 0.5).normalize();

            player.set_world_steer(glam::Vec2::ZERO, None, 0, (eye, fwd));
            let _ = mgr.step_all(&mut player, &st, eye, 1.0 / 60.0);

            let mut e = dv.create_command_encoder(&Default::default());
            let p_prep = st.prep_world(&player, &mut e, vp, eye, fwd, right, up, 55f32.to_radians(), sun, 1.0, f as f32 / 60.0);
            mgr.prepare_impostor_frame(
                &st,
                &mut e,
                vp,
                eye,
                right,
                up,
                sun,
                [2.2, 2.0, 1.7],
                [0.45, 0.55, 0.72],
                [0.18, 0.20, 0.14],
                0.0,
                false,
                0.0,
                player.act.ground(),
                f as f32 / 60.0,
                1.0 / 60.0,
                None,
            );
            total_bakes += mgr.last_bakes;
            let heroes = mgr.visible_heroes(eye);
            let n_preps: Vec<_> = heroes
                .iter()
                .map(|(sc, cg)| st.prep_extra(cg, sc, &mut e, vp, eye, fwd, right, up, 55f32.to_radians(), sun, 1.0, f as f32 / 60.0))
                .collect();
            let extras: Vec<_> = heroes.iter().zip(&n_preps).map(|((sc, cg), p)| (*sc, *cg, p)).collect();
            st.cast_impostor_shadow(&mut e, &shadow_d, 0, vp);
            st.draw_world_color_all(&player, &p_prep, &extras, &mut e, &depth, &hdr, false);
            st.gpu.queue.submit(Some(e.finish()));
            wait(&st.gpu);
        }
        let steady_ms = t_steady.elapsed().as_secs_f32() * 1000.0 / (TOTAL_F - WARMUP_F) as f32;
        let (heroes_steady, imps_steady) = mgr.counts();
        let (_, near, far) = mgr.sizes();
        let moving_count = mgr.npcs.iter().zip(&starts).filter(|(n, s)| n.scene.place.distance(**s) > 0.15).count();
        println!("CROWD 100 STEADY: {steady_ms:.2} ms/frame (after {WARMUP_F}-frame burst), full={heroes_steady}, mesh={near}, pictures={far}, total_bakes={total_bakes}, moving={moving_count}");
        assert_eq!(near + far, imps_steady);
        // as if they were all far away: everybody a picture, each with a valid one
        for (as_if, pictures) in [(200.0, true), (10.0, false), (29.9, false)] {
            mgr.reach = 0.65; // the slowest the game can be
            mgr.as_if = Some(as_if);
            for f in 0..14 {
                let eye = player.world_hips() + Vec3::new(0.0, 2.2, -5.0);
                let mut e = dv.create_command_encoder(&Default::default());
                let vp = Mat4::from_cols(Vec4::new(-1.0, 0.0, 0.0, 0.0), Vec4::new(0.0, 1.0, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(eye.x, -eye.y, 0.1, -eye.z));
                mgr.prepare_impostor_frame(&st, &mut e, vp, eye, Vec3::NEG_X, Vec3::Y, Vec3::new(0.4, 0.7, 0.5).normalize(), [2.2, 2.0, 1.7], [0.45, 0.55, 0.72], [0.18, 0.20, 0.14], 0.0, false, 0.0, player.act.ground(), f as f32 / 60.0, 1.0 / 60.0, None);
                st.gpu.queue.submit(Some(e.finish()));
                wait(&st.gpu);
            }
            let active = st.impostors.borrow().as_ref().map_or(0, |i| i.active_count()) as usize;
            let baked = mgr.npcs.iter().filter(|n| n.hero_slot.is_none() && n.has_impostor_bake()).count();
            println!("CROWD 100 as if {as_if} m away: {active} pictures drawn, {baked} taken, {:?}", mgr.sizes());
            assert_eq!(active, if pictures { imps_steady } else { 0 }, "pictures are for far away, and only for that");
        }
        mgr.as_if = None;
        mgr.reach = 1.0;
        assert!(moving_count > 30, "crowd NPCs should actively wander on terrain (moving={moving_count})");

        // Dynamic FPS Governor test: simulate frame-time dip (30 ms / 33 FPS) -> nearer distances, fewer people in full
        let eye = player.world_hips() + Vec3::new(0.0, 2.2, -5.0);
        let budget_before = mgr.hero_budget;
        let (heroes_before, _) = mgr.counts();
        for _ in 0..400 {
            mgr.feed_frame_dt(0.030);
        }
        mgr.update_lods(&mut player, &st, eye);
        assert!(mgr.reach < 0.71 && mgr.hero_budget >= 2, "slow frames bring the distances nearer, but the nearest stay in full");
        let budget_dipped = mgr.hero_budget;
        let (heroes_dipped, imps_dipped) = mgr.counts();
        println!("DYNAMIC FPS DIP: budget {budget_before} -> {budget_dipped}, heroes {heroes_before} -> {heroes_dipped}, imps={imps_dipped}, ema_ms={:.1}", mgr.ema_ms);
        assert!(budget_dipped < budget_before, "FPS dip must dynamically reduce hero_budget");
        assert!(heroes_dipped < heroes_before, "FPS dip must leave fewer people in full");

        // Simulate FPS recovery (10 ms / 100 FPS) -> hero_budget climbs back up!
        for _ in 0..1600 {
            mgr.feed_frame_dt(0.010);
        }
        mgr.update_lods(&mut player, &st, eye);
        let budget_recovered = mgr.hero_budget;
        let (heroes_recovered, _) = mgr.counts();
        println!("DYNAMIC FPS RECOVERY: budget {budget_dipped} -> {budget_recovered}, heroes {heroes_dipped} -> {heroes_recovered}, ema_ms={:.1}", mgr.ema_ms);
        assert!(budget_recovered > budget_dipped, "FPS recovery must step hero_budget back up");

        // Clean clear frees all 100 NPCs & resets impostor draw count to 0
        let cleared = mgr.clear(&mut player, &st);
        assert_eq!(cleared, 100);
        assert_eq!(st.impostors.borrow().as_ref().map_or(0, |i| i.active_count()), 0);
    }

    #[test]
    fn vulkan_rt_clouds_reflections_and_underwater() {
        needs!(Assets, Library, Card);
        let atlas = std::env::var("ATLAS_DIR").unwrap_or_else(|_| grove::here().dir.clone());
        if !std::path::Path::new(&format!("{}/meta.json", atlas)).exists() {
            println!("skipping RT visual test: {} missing", atlas);
            return;
        }
        let mut p = Params::default();
        p.set("cloud_cover", 0.55);
        p.set("cloud_vol", 1.25);
        p.set("cloud_shadow", 0.72);
        p.set("sun_elev", 28.0);
        p.set("sun_azim", 42.0);
        p.set("refl_scale", 4.0);
        p.set("underwater_rays", 1.4);
        p.set("water_clarity", 1.8);

        let gpu = init_gpu();
        let errs = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let errs_cb = errs.clone();
        gpu.device.on_uncaptured_error(std::sync::Arc::new(move |e| {
            eprintln!("WGPU UNCAPTURED ERROR: {:?}", e);
            errs_cb.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));

        let (w, h) = (960u32, 540u32);
        let r = build_with(gpu, None, w, h, &atlas, p, false, None);
        println!("GPU: {} | Vulkan RT active: {}", r.gpu.name, r.rays.on);
        assert!(r.rays.on, "expected Vulkan EXPERIMENTAL_RAY_QUERY active on RT-capable GPU");
        let _ = std::fs::create_dir_all("out");

        // Helper: warm up temporal RT GI & reflections, then read RGBA pixels
        let render_shot = |path: &str, cam: &Cam, time: f32, refl_scale: f32| -> Vec<u8> {
            r.params.borrow_mut().set("refl_scale", refl_scale);
            eprintln!("render_shot start: {path} refl={refl_scale}x");
            for i in 0..8 {
                let tf = Instant::now();
                r.frame(cam, time, true, true, 1500000.0, false);
                eprintln!("  warmup {i}/8 done in {:.2}ms", tf.elapsed().as_secs_f32() * 1000.0);
            }
            let st = r.frame(cam, time, true, true, 1500000.0, true);
            let px = r.frame_pixels();
            studio::write_png(path, &px, w, h);
            let mean_luma: f64 = px
                .chunks_exact(4)
                .map(|c| 0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64)
                .sum::<f64>()
                / (w as f64 * h as f64);
            println!("wrote {path} ({w}x{h}) refl={refl_scale}x mean_luma={mean_luma:.1} visible={} draw_ms={:.2}", st.visible, st.draw_ms);
            px
        };

        // 1) Sunlit forest + RT shadows + PHOTON WEAVE multi-bounce RT GI + 3D volumetric clouds & cloud shadows
        let g0 = ground(0.0, 0.0).max(0.0);
        let cam_forest = Cam {
            pos: Vec3::new(0.0, g0 + 24.0, 0.0),
            fwd: Vec3::new(0.75, 0.14, 0.65).normalize(),
        };
        let px_forest = render_shot("out/rt_forest_clouds.png", &cam_forest, 12.0, 1.0);
        assert!(px_forest.iter().any(|&v| v > 15), "forest shot should not be black");

        // Locate a clear ocean shoreline point with deep water right next to dry land
        let mut ocean_pt = Vec3::new(0.0, 0.0, 0.0);
        let mut to_shore = Vec3::X;
        let mut found_shore = false;
        'search: for ring in 1..120 {
            let rad = ring as f32 * 80.0;
            for s in 0..36 {
                let ang = s as f32 * std::f32::consts::TAU / 36.0;
                let x = ang.cos() * rad;
                let z = ang.sin() * rad;
                let (h_here, wl) = world::land(x, z);
                if wl < 1.0 && h_here < -3.5 && h_here > -18.0 {
                    for d_ang in 0..16 {
                        let da = d_ang as f32 * std::f32::consts::TAU / 16.0;
                        let dx = da.cos();
                        let dz = da.sin();
                        let (hl, _) = world::land(x + dx * 65.0, z + dz * 65.0);
                        if hl > 3.0 {
                            ocean_pt = Vec3::new(x, 0.0, z);
                            to_shore = Vec3::new(dx, 0.0, dz);
                            found_shore = true;
                            break 'search;
                        }
                    }
                }
            }
        }
        println!("found_shore={found_shore} at ({:.0}, {:.0}) facing ({:.2}, {:.2})", ocean_pt.x, ocean_pt.z, to_shore.x, to_shore.z);
        assert!(found_shore, "could not locate ocean shoreline near origin");

        // 2) Adaptive RT reflections: smoke-test 0.5x & 1x, save 4x Ultra screenshot
        let cam_refl = Cam {
            pos: Vec3::new(ocean_pt.x, 3.8, ocean_pt.z),
            fwd: (to_shore * 0.97 + Vec3::Y * 0.02).normalize(),
        };
        let _ = render_shot("out/rt_refl_05x.png", &cam_refl, 14.0, 0.5);
        let px_refl4 = render_shot("out/rt_refl_4x.png", &cam_refl, 14.0, 4.0);
        assert!(px_refl4.iter().any(|&v| v > 15), "4x RT reflection shot should not be black");

        // 3) Split half-above / half-below meniscus waterline camera straddling the wave surface looking out to shore & sky
        let cam_split = Cam {
            pos: Vec3::new(ocean_pt.x, 0.02, ocean_pt.z),
            fwd: (to_shore * 0.985 + Vec3::Y * 0.04).normalize(),
        };
        let px_split = render_shot("out/rt_waterline_split.png", &cam_split, 14.5, 4.0);
        let avg_rgb = |y0: u32, y1: u32| -> [f64; 3] {
            let mut s = [0.0f64; 3];
            let mut n = 0.0f64;
            for y in y0..y1 {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    s[0] += px_split[i] as f64;
                    s[1] += px_split[i + 1] as f64;
                    s[2] += px_split[i + 2] as f64;
                    n += 1.0;
                }
            }
            [s[0] / n, s[1] / n, s[2] / n]
        };
        let top = avg_rgb(0, h / 3);
        let bot = avg_rgb(h * 2 / 3, h);
        println!("split waterline top_rgb=({:.1},{:.1},{:.1}) bot_rgb=({:.1},{:.1},{:.1})", top[0], top[1], top[2], bot[0], bot[1], bot[2]);
        assert!(bot[2] > bot[0] * 1.15 || (top[0] - bot[0]).abs() > 12.0, "underwater lower half must show spectral absorption vs above-water top half");

        // 4) Full underwater shot in deeper open water looking slightly up toward Snell's Window + 3D clouds + god-rays
        let sun_d = p.sun_dir();
        let uw_pos = ocean_pt - to_shore * 35.0;
        let uw_fwd = (Vec3::new(sun_d.x, 0.0, sun_d.z).normalize() * 0.68 + Vec3::Y * 0.72).normalize();
        let cam_uw = Cam {
            pos: Vec3::new(uw_pos.x, -3.2, uw_pos.z),
            fwd: uw_fwd,
        };
        let px_uw = render_shot("out/rt_underwater.png", &cam_uw, 15.0, 1.0);
        assert!(px_uw.iter().any(|&v| v > 10), "underwater shot should not be black");

        assert_eq!(errs.load(std::sync::atomic::Ordering::SeqCst), 0, "expected ZERO wgpu validation errors");
    }
}


#[cfg(test)]
mod cloud_tests {
    use super::*;
    // moving a slider late in a game changes how fast the clouds go, not where they are
    #[test]
    fn clouds_do_not_jump_with_the_sliders() {
        let mut p = Params::default();
        let start = cloud_step((0.0, 0.0), 3600.0, &p);
        p.set("wind", 2.0);
        let next = cloud_step(start, 3600.5, &p);
        assert!((next.0 - start.0 - 1.0).abs() < 1e-3, "{}", next.0 - start.0);
    }
}
