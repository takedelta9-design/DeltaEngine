// FSR 4 (AMD): builds the whole picture from one drawn smaller, with a trained network instead of the rules in taa.wgsl. AMD gives it out
// as two signed libraries only; they lie in `fsr/`. Without them, with `FSR=0` or on a card that cannot run them, taa.rs does the work.
// What AMD writes about it: gpuopen.com/manuals/fsr_sdk. The shapes of the structures here are those of SDK 2.4.0.
use super::*;
use crate::view::{Kind, Own};
use crate::pipes::Keeps;
use ash::vk::{self, Handle};
use std::cell::Cell;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;
use wgpu::hal::api::Vulkan;

pub static WANT: AtomicBool = AtomicBool::new(false); // the game says so before the card is opened; tools and tests do without
static NAME: OnceLock<String> = OnceLock::new();
const VERSION: u32 = (4 << 22) | (1 << 12) | 2; // of the SDK these structures come from

// which one is at work, once it is
pub fn name() -> Option<&'static str> {
    NAME.get().map(|s| s.as_str())
}

// to the console, and to a file: started by a double click there is no console
fn note(s: String) {
    use std::io::Write;
    println!("{s}");
    let _ = std::fs::create_dir_all("out");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(LOG) {
        let _ = writeln!(f, "{s}");
    }
}
const LOG: &str = "out/fsr.log";

// ---- AMD's structures
#[repr(C)]
struct Head {
    kind: u64,
    next: *mut Head,
}
#[repr(C)]
struct OnVulkan {
    head: Head,
    device: vk::Device,
    card: vk::PhysicalDevice,
    find: vk::PFN_vkGetDeviceProcAddr,
}
#[repr(C)]
struct MadeFor {
    head: Head,
    version: u32,
}
#[repr(C)]
struct Make {
    head: Head,
    flags: u32,
    drawn: [u32; 2],
    full: [u32; 2],
    say: Option<extern "C" fn(u32, *const u16)>,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Image {
    image: *mut c_void,
    kind: u32,
    format: u32,
    w: u32,
    h: u32,
    depth: u32,
    mips: u32,
    flags: u32,
    usage: u32,
    state: u32,
}
#[repr(C)]
struct Run {
    head: Head,
    list: vk::CommandBuffer,
    color: Image,
    depth: Image,
    motion: Image,
    exposure: Image,
    reactive: Image,
    blended: Image,
    out: Image,
    jitter: [f32; 2],
    motion_scale: [f32; 2],
    drawn: [u32; 2],
    full: [u32; 2],
    sharpen: bool,
    sharpness: f32,
    ms: f32,
    exposed: f32,
    reset: bool,
    near: f32,
    far: f32,
    fov: f32,
    metres: f32,
    flags: u32,
}
#[repr(C)]
struct Which {
    head: Head,
    id: u64,
    name: *const c_char,
}
const NONE: Image = Image { image: std::ptr::null_mut(), kind: 0, format: 0, w: 0, h: 0, depth: 0, mips: 0, flags: 0, usage: 0, state: READ };
const READ: u32 = 12; // for shaders to read: the layout wgpu calls RESOURCE
const WRITE: u32 = 2; // for shaders to write: the layout of STORAGE_READ_WRITE
const RGBA16F: u32 = 4;
const RG16F: u32 = 18;
const R32F: u32 = 28;

type Ctx = *mut c_void;
struct Lib {
    make: unsafe extern "C" fn(*mut Ctx, *mut Head, *const c_void) -> u32,
    drop: unsafe extern "C" fn(*mut Ctx, *const c_void) -> u32,
    ask: unsafe extern "C" fn(*mut Ctx, *mut Head) -> u32,
    run: unsafe extern "C" fn(*mut Ctx, *const Head) -> u32,
}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(lib: *mut c_void, name: *const u8) -> *mut c_void;
}
fn folder() -> std::path::PathBuf {
    std::env::current_dir().unwrap_or_default().join("fsr")
}
pub fn there() -> bool {
    ["amd_fidelityfx_loader_vk.dll", "amd_fidelityfx_upscaler_vk.dll"].iter().all(|f| folder().join(f).exists())
}
// AMD gives out Windows libraries only
#[cfg(not(windows))]
fn lib() -> Option<&'static Lib> {
    None
}
#[cfg(windows)]
fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Option<Lib>> = OnceLock::new();
    LIB.get_or_init(|| {
        use std::os::windows::ffi::OsStrExt;
        let path: Vec<u16> = folder().join("amd_fidelityfx_loader_vk.dll").as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            let l = LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), 8); // 8: what it needs is looked for beside it
            if l.is_null() {
                note(format!("FSR: the library could not be opened: {}", std::io::Error::last_os_error()));
                return None;
            }
            let get = |n: &CStr| Some(GetProcAddress(l, n.as_ptr().cast())).filter(|p| !p.is_null());
            Some(Lib {
                make: std::mem::transmute(get(c"ffxCreateContext")?),
                drop: std::mem::transmute(get(c"ffxDestroyContext")?),
                ask: std::mem::transmute(get(c"ffxQuery")?),
                run: std::mem::transmute(get(c"ffxDispatch")?),
            })
        }
    })
    .as_ref()
}
const MORE: &CStr = c"VK_AMD_memory_overallocation_behavior";
fn wanted() -> bool {
    WANT.load(Relaxed) && std::env::var("FSR").map_or(true, |s| s != "0") && std::env::var("TAA").map_or(true, |s| s != "0") && there()
}

// Opens the card as wgpu does, and with what FSR's programs use on top (wgpu has no way to ask for most of it). None: the usual way
pub fn open(adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor) -> Option<(wgpu::Device, wgpu::Queue)> {
    #[cfg(test)]
    if crate::dry_run::ON.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let _ = std::fs::remove_file(LOG);
    if !wanted() || lib().is_none() {
        return None;
    }
    unsafe {
        let hal = adapter.as_hal::<Vulkan>()?;
        let inst = hal.shared_instance().raw_instance();
        let card = hal.raw_physical_device();
        let has = inst.enumerate_device_extension_properties(card).ok()?;
        let has = |n: &CStr| has.iter().any(|e| e.extension_name_as_c_str() == Ok(n));
        let mut names = hal.required_device_extensions(desc.required_features);
        // those that are part of Vulkan by now are named too: some functions are only found under their old names then
        for n in [
            c"VK_KHR_compute_shader_derivatives",
            c"VK_KHR_cooperative_matrix",
            c"VK_KHR_shader_integer_dot_product",
            c"VK_KHR_shader_float16_int8",
            c"VK_KHR_storage_buffer_storage_class",
            c"VK_KHR_8bit_storage",
            c"VK_KHR_16bit_storage",
            c"VK_KHR_shader_subgroup_extended_types",
            c"VK_EXT_subgroup_size_control",
            c"VK_EXT_scalar_block_layout",
            c"VK_KHR_get_memory_requirements2",
            c"VK_KHR_maintenance4",
            c"VK_KHR_dedicated_allocation",
            c"VK_EXT_descriptor_indexing",
            // it looks at what the card offers, not at what was switched on, and then uses these
            c"VK_KHR_synchronization2",
            c"VK_AMD_device_coherent_memory",
            c"VK_AMD_buffer_marker",
            // not FSR's: with other programs on the card it may well be full. Then the driver makes room, instead of the game ending there
            MORE,
        ] {
            if has(n) && !names.contains(&n) {
                names.push(n);
            }
        }
        // what the card can do of what is wanted
        let mut b8 = vk::PhysicalDevice8BitStorageFeatures::default();
        let mut b16 = vk::PhysicalDevice16BitStorageFeatures::default();
        let mut small = vk::PhysicalDeviceShaderFloat16Int8Features::default();
        let mut scalar = vk::PhysicalDeviceScalarBlockLayoutFeatures::default();
        let mut groups = vk::PhysicalDeviceShaderSubgroupExtendedTypesFeatures::default();
        let mut wave = vk::PhysicalDeviceSubgroupSizeControlFeatures::default();
        let mut dot = vk::PhysicalDeviceShaderIntegerDotProductFeatures::default();
        let mut memory = vk::PhysicalDeviceVulkanMemoryModelFeatures::default();
        let mut slopes = vk::PhysicalDeviceComputeShaderDerivativesFeaturesNV::default();
        let mut matrix = vk::PhysicalDeviceCooperativeMatrixFeaturesKHR::default();
        let mut four = vk::PhysicalDeviceMaintenance4Features::default();
        let mut sync = vk::PhysicalDeviceSynchronization2Features::default();
        let mut coherent = vk::PhysicalDeviceCoherentMemoryFeaturesAMD::default();
        let mut index = vk::PhysicalDeviceDescriptorIndexingFeatures::default();
        let mut all = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut b8)
            .push_next(&mut b16)
            .push_next(&mut small)
            .push_next(&mut scalar)
            .push_next(&mut groups)
            .push_next(&mut wave)
            .push_next(&mut dot)
            .push_next(&mut memory)
            .push_next(&mut slopes)
            .push_next(&mut matrix)
            .push_next(&mut four)
            .push_next(&mut sync)
            .push_next(&mut coherent)
            .push_next(&mut index);
        inst.get_physical_device_features2(card, &mut all);
        let can = all.features;
        let mut index = vk::PhysicalDeviceDescriptorIndexingFeatures::default()
            .descriptor_binding_partially_bound(index.descriptor_binding_partially_bound != 0)
            .runtime_descriptor_array(index.runtime_descriptor_array != 0);
        // every one of them is a head of 16 bytes and then switches of 4 bytes; this many
        type Any = *mut vk::BaseOutStructure<'static>;
        let mut mine: Vec<(Any, usize)> = vec![
            ((&raw mut b8).cast(), 3),
            ((&raw mut b16).cast(), 4),
            ((&raw mut small).cast(), 2),
            ((&raw mut scalar).cast(), 1),
            ((&raw mut groups).cast(), 1),
            ((&raw mut wave).cast(), 2),
            ((&raw mut dot).cast(), 1),
            ((&raw mut memory).cast(), 3),
            ((&raw mut slopes).cast(), 2),
            ((&raw mut matrix).cast(), 2),
            ((&raw mut four).cast(), 1),
            ((&raw mut sync).cast(), 1),
            ((&raw mut coherent).cast(), 1),
            ((&raw mut index).cast(), 20),
        ];
        let mut more = vk::DeviceMemoryOverallocationCreateInfoAMD::default().overallocation_behavior(vk::MemoryOverallocationBehaviorAMD::ALLOWED);
        if names.contains(&MORE) {
            mine.push(((&raw mut more).cast(), 1));
        }
        let switch = |p: Any, i: usize| p.cast::<u32>().add(4 + i);
        mine.iter().for_each(|m| (*m.0).p_next = std::ptr::null_mut());
        mine.retain(|m| (0..m.1).any(|i| *switch(m.0, i) != 0));
        let mut feats = hal.physical_device_features(&names, desc.required_features);
        let mut info = feats.add_to_device_create(vk::DeviceCreateInfo::default());
        let mut core = *info.p_enabled_features;
        for (a, b) in [
            (&mut core.shader_int16, can.shader_int16),
            (&mut core.shader_int64, can.shader_int64),
            (&mut core.shader_image_gather_extended, can.shader_image_gather_extended),
            (&mut core.shader_storage_image_extended_formats, can.shader_storage_image_extended_formats),
            (&mut core.shader_storage_image_read_without_format, can.shader_storage_image_read_without_format),
            (&mut core.shader_storage_image_write_without_format, can.shader_storage_image_write_without_format),
        ] {
            *a |= b;
        }
        info.p_enabled_features = &core;
        // wgpu's own list may hold the same kinds already, and none may stand there twice: those get the switches, the rest goes behind
        let mut last: Any = std::ptr::null_mut();
        let mut at = info.p_next as Any;
        while !at.is_null() {
            if let Some(k) = mine.iter().position(|m| (*m.0).s_type == (*at).s_type) {
                let (m, n) = mine.swap_remove(k);
                (0..n).for_each(|i| *switch(at, i) |= *switch(m, i));
            }
            last = at;
            at = (*at).p_next;
        }
        for (m, _) in &mine {
            if last.is_null() {
                info.p_next = (*m).cast();
            } else {
                (*last).p_next = *m;
            }
            last = *m;
        }
        let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&[1.0])];
        let name_ptrs: Vec<_> = names.iter().map(|n| n.as_ptr()).collect();
        let info = info.queue_create_infos(&queues).enabled_extension_names(&name_ptrs);
        let raw = match inst.create_device(card, &info, None) {
            Ok(d) => d,
            Err(e) => {
                note(format!("FSR: the card does not open with what it needs ({e}), going on without"));
                return None;
            }
        };
        let opened = hal.device_from_raw(raw, None, &names, desc.required_features, &desc.required_limits, &desc.memory_hints, 0, 0);
        let opened = opened.map_err(|e| note(format!("FSR: {e}"))).ok()?;
        note(format!("the card is open for FSR: {names:?}"));
        adapter.create_device_from_hal::<Vulkan>(opened, desc).map_err(|e| note(format!("FSR: {e}"))).ok()
    }
}

pub struct Fsr {
    gpu: Gpu,
    ctx: Cell<Ctx>,
    pub on: Cell<bool>,
    reset: Cell<bool>,
    pipe: wgpu::RenderPipeline,
    bg: [view::Bound; 2],     // for the drawn picture, and for the one seen from under water
    made: [wgpu::TextureView; 3], // motion, depth and the clean picture
    pub out: wgpu::TextureView,
    images: [Image; 4],           // those, and out
    drawn: [u32; 2],
    full: [u32; 2],
    last: Cell<std::time::Instant>,
}
unsafe impl Send for Fsr {} // the context is used by one thread at a time
extern "C" fn say(kind: u32, text: *const u16) {
    let t: Vec<u16> = unsafe { (0..2000).map(|i| *text.add(i)).take_while(|c| *c != 0).collect() };
    note(format!("FSR {}: {}", if kind == 0 { "error" } else { "warning" }, String::from_utf16_lossy(&t)));
}
fn image(t: &wgpu::Texture, format: u32, usage: u32, state: u32) -> Option<Image> {
    let h = unsafe { t.as_hal::<Vulkan>()?.raw_handle() };
    Some(Image { image: h.as_raw() as *mut c_void, kind: 2, format, w: t.width(), h: t.height(), depth: 1, mips: 1, flags: 0, usage, state })
}
impl Fsr {
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer, hdr: &wgpu::TextureView, uw: &wgpu::TextureView, depth: &wgpu::TextureView, trail: &wgpu::TextureView, out: Option<wgpu::TextureView>, w: u32, h: u32) -> Option<Fsr> {
        if !wanted() {
            return None;
        }
        let lib = lib()?;
        let d = &gpu.device;
        let (dw, dh) = (hdr.texture().width(), hdr.texture().height());
        let mut ctx: Ctx = std::ptr::null_mut();
        unsafe {
            let dev = d.as_hal::<Vulkan>()?;
            let find = dev.shared_instance().raw_instance().fp_v1_0().get_device_proc_addr;
            let mut made_for = MadeFor { head: Head { kind: 0x0001_000b, next: std::ptr::null_mut() }, version: VERSION };
            let mut on = OnVulkan { head: Head { kind: 0x0100_0003, next: &mut made_for.head }, device: dev.raw_device().handle(), card: dev.raw_physical_device(), find };
            let check = std::env::var("FSR_CHECK").is_ok();
            // bright light beyond 1, depth from 1 to 0 without an end, exposure found by itself
            let flags = 1 | 1 << 3 | 1 << 4 | 1 << 5 | if check { 1 << 7 } else { 0 };
            let mut make = Make { head: Head { kind: 0x0001_0000, next: &mut on.head }, flags, drawn: [dw, dh], full: [w, h], say: check.then_some(say) };
            let r = (lib.make)(&mut ctx, &mut make.head, std::ptr::null());
            if r != 0 || ctx.is_null() {
                note(format!("FSR does not start (code {r}): the built-in way goes on"));
                return None;
            }
            let mut which = Which { head: Head { kind: 6, next: std::ptr::null_mut() }, id: 0, name: std::ptr::null() };
            let named = (lib.ask)(&mut ctx, &mut which.head) == 0 && !which.name.is_null();
            let n = if named { CStr::from_ptr(which.name).to_string_lossy().trim_end_matches([' ', '*']).to_string() } else { "FSR".into() };
            let n = if n.starts_with("FSR") { n } else { format!("FSR {n}") };
            note(format!("{n}: {dw} x {dh} -> {w} x {h}"));
            let _ = NAME.set(n);
        }
        let desc = |label, w, h, format, more| {
            wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | more, view_formats: &[] }
        };
        let tex = |label, w, h, format, more| d.create_texture(&desc(label, w, h, format, more));
        let none = wgpu::TextureUsages::empty();
        let motion = tex("fsr motion", dw, dh, wgpu::TextureFormat::Rg16Float, none);
        let z = tex("fsr depth", dw, dh, wgpu::TextureFormat::R32Float, none);
        let col = tex("fsr picture", dw, dh, wgpu::TextureFormat::Rgba16Float, none);
        let made_here = || d.own_texture(Kind::Drawn(view::DISPLAY), &desc("fsr out", w, h, wgpu::TextureFormat::Rgba16Float, wgpu::TextureUsages::STORAGE_BINDING)).create_view(&Default::default());
        let out = out.unwrap_or_else(made_here); // a half of the picture brings its own
        let module = shader(gpu, "motion", include_str!("motion.wgsl"));
        let pipe = d.render_pipe(&wgpu::RenderPipelineDescriptor {
            label: Some("motion"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_motion"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_motion"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::Rg16Float.into()), Some(wgpu::TextureFormat::R32Float.into()), Some(wgpu::TextureFormat::Rgba16Float.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let bg = [hdr, uw].map(|from| landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("motion"),
            layout: &pipe.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 112, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 114, resource: wgpu::BindingResource::TextureView(trail) },
                wgpu::BindGroupEntry { binding: 110, resource: wgpu::BindingResource::TextureView(from) },
            ],
        }));
        let images = [image(&motion, RG16F, 0, READ)?, image(&z, R32F, 0, READ)?, image(&col, RGBA16F, 0, READ)?, image(out.texture(), RGBA16F, 2, WRITE)?];
        let made = [motion, z, col].map(|t| t.create_view(&Default::default()));
        // filled once by wgpu itself: otherwise it would wipe what FSR wrote before the first look at it
        let mut e = d.create_command_encoder(&Default::default());
        e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("fsr begin"), color_attachments: &[Some(clear(&out))], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
        gpu.queue.submit(Some(e.finish()));
        Some(Fsr { gpu: gpu.clone(), ctx: Cell::new(ctx), on: Cell::new(true), reset: Cell::new(true), pipe, bg, made, out, images, drawn: [dw, dh], full: [w, h], last: Cell::new(std::time::Instant::now()) })
    }
    pub fn switch(&self) {
        self.on.set(!self.on.get());
        self.reset.set(true);
    }
    // Everything recorded so far goes to the card with FSR behind it (its commands may not stand among wgpu's); what follows goes into the
    // recorder that comes back. jit: g.jit, the shift of the frame in clip space and whether there is nothing to build on
    pub fn draw(&self, mut e: wgpu::CommandEncoder, under_water: bool, jit: [f32; 4], fov: f32) -> wgpu::CommandEncoder {
        let d = &self.gpu.device;
        {
            let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("motion"), color_attachments: &self.made.each_ref().map(|v| Some(clear(v))), depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
            p.set_pipeline(&self.pipe);
            p.set_bind_group(0, &self.bg[under_water as usize], &[]);
            p.draw(0..3, 0..1);
        }
        let to = |texture, state| wgpu::wgt::TextureTransition { texture, selector: None, state };
        use wgpu::wgt::TextureUses as U;
        e.transition_resources(std::iter::empty(), self.made.iter().map(|v| to(v.texture(), U::RESOURCE)).chain([to(self.out.texture(), U::STORAGE_READ_WRITE)]));
        let now = std::time::Instant::now();
        let ms = (now - self.last.replace(now)).as_secs_f32() * 1000.0;
        let [dw, dh] = self.drawn.map(|v| v as f32);
        let mut own = d.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fsr") });
        let code = unsafe {
            own.as_hal_mut::<Vulkan, _, _>(|c| {
                let run = Run {
                    head: Head { kind: 0x0001_0001, next: std::ptr::null_mut() },
                    list: c?.raw_handle(),
                    color: self.images[2],
                    depth: self.images[1],
                    motion: self.images[0],
                    exposure: NONE,
                    reactive: NONE,
                    blended: NONE,
                    out: self.images[3],
                    // in drawn pixels, to the right and down
                    jitter: [jit[0] * dw * 0.5, jit[1] * dh * -0.5],
                    motion_scale: [dw, dh],
                    drawn: self.drawn,
                    full: self.full,
                    sharpen: false, // post.wgsl does a little
                    sharpness: 0.0,
                    ms: ms.clamp(1.0, 200.0),
                    exposed: 1.0,
                    reset: self.reset.replace(false) || jit[3] > 0.5,
                    near: f32::MAX, // the depth runs the other way round
                    far: 0.1,
                    fov,
                    metres: 1.0,
                    flags: 0,
                };
                let mut ctx = self.ctx.get();
                let r = (lib()?.run)(&mut ctx, &run.head);
                self.ctx.set(ctx);
                Some(r)
            })
        };
        self.gpu.queue.submit([e.finish(), own.finish()]);
        if code != Some(0) {
            note(format!("FSR stopped (code {code:?}): the built-in way goes on"));
            self.on.set(false);
        }
        d.create_command_encoder(&Default::default())
    }
}
fn clear(view: &wgpu::TextureView) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } }
}
impl Drop for Fsr {
    fn drop(&mut self) {
        wait(&self.gpu);
        if let Some(l) = lib() {
            unsafe { (l.drop)(self.ctx.as_ptr(), std::ptr::null()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};
    // as the C compiler lays them out
    #[test]
    fn fsr_shapes() {
        assert_eq!((size_of::<Head>(), size_of::<Image>(), size_of::<OnVulkan>(), size_of::<Make>(), size_of::<Which>()), (16, 48, 40, 48, 32));
        assert_eq!((offset_of!(Run, color), offset_of!(Run, jitter), offset_of!(Run, sharpen), offset_of!(Run, reset), offset_of!(Run, flags), size_of::<Run>()), (24, 360, 392, 408, 428, 432));
        assert_eq!(VERSION, 16781314);
    }
}
