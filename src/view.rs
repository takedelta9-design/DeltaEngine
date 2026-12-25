// A picture of the world, and what the eye that sees it has for itself. All the rest of the renderer (main.rs) belongs to the world: its trees,
// houses, people and textures, and everything that is made anew for every picture. The rule for what goes where: what one picture leaves
// behind for the next one of the same eye is here. View is what comes and goes with the size of the picture, Here what goes with the place.
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, Weak};

pub struct View {
    pub w: u32,
    pub h: u32,
    pub rw: u32, // size the scene is drawn at; the post pass rebuilds w x h from it
    pub rh: u32,
    pub msaa: wgpu::TextureView,
    pub hdr_view: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub pre_view: wgpu::TextureView,
    pub ao_views: [wgpu::TextureView; 2],
    pub mist_views: [wgpu::TextureView; 2],
    pub mist_zero: Cell<bool>,
    pub bloom_views: Vec<wgpu::TextureView>,
    pub under: [wgpu::TextureView; 2], // what lies in the water by the shore (shore.rs)
    pub underwater: underwater::Underwater,
    pub rt_refl: Option<rt_refl::RtRefl>,
    pub rt_sun: Option<rt_sun::RtSun>,
    pub resolve: wgpu::Texture,
    pub post_view: wgpu::TextureView,
    pub frame_rb: wgpu::Buffer,
    pub bpr: u32,
    // the picture before
    pub taa: taa::Taa,
    pub prev_cam: Cell<Option<([[f32; 4]; 4], Vec3)>>,
    pub here: Option<Box<Here>>, // always there while its picture is drawn; the first player's goes along between the whole picture and a half
}
pub struct Here {
    // whose eye it is
    pub focus: Cell<Option<glam::DVec2>>, // where the player is, from the middle of the world: round them houses have rooms
    pub touch: Cell<[[f32; 4]; 8]>,       // counted from world::org
    pub cut: Cell<[[f32; 4]; 2]>,         // see above.rs
    pub fov: Cell<f32>,                   // how wide it looks, in degrees; 0: as the parameters say
    pub lo: Cell<Vec3>,                   // see frame_with_npcs
    pub gorg: Cell<glam::DVec2>,          // where the shaders count fine things from (g.org)
    // the land round it
    pub relief: Relief,
    pub site: site::Site,
    pub shore: shore::Shore,
    pub tess: tess::Tess,
    pub props: Option<props::Props>,
    pub flora: Option<flora::Flora>,
    pub ggen_state: Cell<[Option<(glam::IVec2, f32)>; GRASS_L as usize]>, // each grid: its first cell, and the land it was made for
    pub lakes: RefCell<Option<((i32, i32, [f32; params::WORLD_KEY_LEN]), ([f32; 4], [[f32; 4]; 21]))>>,
    // the light round it
    pub casc: RefCell<[(Vec3, [[f32; 4]; 4], bool, Vec3, f32); 3]>,
    pub dirty: Cell<[bool; 3]>,
    pub shadow_all: wgpu::TextureView,
    pub shadow_views: Vec<wgpu::TextureView>,
    pub near: near::Near,
    pub gi: GiSystem,
    pub land: wgpu::TextureView,
    pub land_tex: wgpu::Texture,
    pub land_prev: wgpu::Texture,
    pub land_u: wgpu::Buffer,
    pub land_state: Cell<Option<([i32; 2], [f32; 3], f32)>>,
    pub land_night: Cell<bool>,
    pub around: rays::Around,
    pub canopy: canopy::Canopy,
    pub scrolls: Cell<u32>, // see Forest
}
// The trees round about and the maps of the land for kilometres, which follow the eye as it goes
#[derive(Clone)]
pub struct Forest {
    pub inst: wgpu::Buffer, // the trees, one slot to a cell
    pub inf_meta: wgpu::Buffer,
    pub win: Cell<[f32; 2]>,
    pub sown: Cell<u32>,   // which list of planted trees is in them
    pub made: Cell<bool>,
    pub inf_org: Cell<[f32; 14]>,
    pub scrolls: Cell<u32>, // counts how often other trees have come in
}
impl Forest {
    pub fn new(inst: wgpu::Buffer, inf_meta: wgpu::Buffer, scrolls: u32) -> Forest {
        Forest { inst, inf_meta, win: Default::default(), sown: Default::default(), made: Default::default(), inf_org: Cell::new([f32::NAN; 14]), scrolls: Cell::new(scrolls) }
    }
    // everything has to be made anew
    pub fn forget(&self) {
        self.made.set(false);
        self.inf_org.set([f32::NAN; 14]);
    }
}
// so self.depth is that of the picture being drawn, and self.near what is kept round its eye
impl std::ops::Deref for Renderer {
    type Target = View;
    fn deref(&self) -> &View {
        &self.view
    }
}
impl std::ops::Deref for View {
    type Target = Here;
    fn deref(&self) -> &Here {
        self.here.as_ref().expect("an eye that is somewhere")
    }
}
impl Here {
    // for a second eye somewhere else, which has seen nothing yet
    fn other(&self, s: &Swap) -> Here {
        Here {
            focus: Default::default(),
            touch: Default::default(),
            cut: Default::default(),
            fov: Default::default(),
            lo: Default::default(),
            gorg: self.gorg.clone(),
            relief: self.relief.twin(s),
            site: self.site.twin(s),
            shore: self.shore.twin(s),
            tess: self.tess.twin(s),
            props: self.props.twin(s),
            flora: self.flora.clone(),
            ggen_state: Default::default(),
            lakes: Default::default(),
            casc: RefCell::new([(Vec3::ZERO, [[0.0; 4]; 4], false, Vec3::Y, 1.0); 3]),
            dirty: Cell::new([true; 3]),
            shadow_all: self.shadow_all.twin(s),
            shadow_views: self.shadow_views.twin(s),
            near: self.near.twin(s),
            gi: self.gi.twin(s),
            land: self.land.twin(s),
            land_tex: self.land_tex.twin(s),
            land_prev: self.land_prev.twin(s),
            land_u: self.land_u.twin(s),
            land_state: Default::default(),
            land_night: Default::default(),
            around: self.around.twin(s),
            canopy: self.canopy.twin(s),
            scrolls: Default::default(),
        }
    }
}
impl View {
    // the same for a picture of another size, without a place
    fn half(&self, gpu: &Gpu, g_buf: &wgpu::Buffer, s: &Swap, size: Size) -> View {
        let (hdr_view, depth, underwater, mut taa) = (self.hdr_view.twin(s), self.depth.twin(s), self.underwater.twin(s), self.taa.twin(s));
        taa.fsr = self.taa.fsr.as_ref().and_then(|f| fsr::Fsr::new(gpu, g_buf, &hdr_view, &underwater.out_view, &depth, &taa.trail, Some(f.out.twin(s)), size.w, size.h));
        let ao_views = self.ao_views.twin(s);
        white(gpu, &ao_views);
        View {
            w: size.w,
            h: size.h,
            rw: size.rw,
            rh: size.rh,
            msaa: self.msaa.twin(s),
            hdr_view,
            depth,
            pre_view: self.pre_view.twin(s),
            ao_views,
            mist_views: self.mist_views.twin(s),
            mist_zero: Default::default(),
            bloom_views: self.bloom_views.twin(s),
            under: self.under.twin(s),
            underwater,
            rt_refl: self.rt_refl.twin(s),
            rt_sun: self.rt_sun.twin(s),
            resolve: self.resolve.twin(s),
            post_view: self.post_view.twin(s),
            frame_rb: self.frame_rb.clone(),
            bpr: self.bpr,
            taa,
            prev_cam: Default::default(),
            here: None,
        }
    }
}
// nothing is hidden from the sky until it has been looked at
pub fn white(gpu: &Gpu, views: &[wgpu::TextureView]) {
    let mut e = gpu.device.create_command_encoder(&Default::default());
    for view in views {
        let ops = wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store };
        let _ = e.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("ao white init"), color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops })], ..Default::default() });
    }
    gpu.queue.submit(Some(e.finish()));
}

// ---------------------------------------------------------------- two eyes
// Everything is made for one eye that has the whole picture. For two that have a half each, what an eye has for itself is made again: every such
// thing says so when it is made (Own), with whose it is and how large. The rest is shared: the pictures are drawn one after the other, each
// handed to the card before the next is begun, so whatever is written anew for every picture serves both.
pub const EYES: usize = 4; // the whole picture, the first half, the second half, and the second half so far away that it needs a forest of its own
pub const APART: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub w: u32,
    pub h: u32,
    pub rw: u32, // as in View
    pub rh: u32,
}
type Of = fn(Size) -> [u32; 2]; // how large it is in a picture of that size
#[derive(Clone, Copy)]
pub enum Kind {
    World,     // the same whoever looks
    Land,      // kept for the place: the first half goes on with that of the whole picture
    Drawn(Of), // drawn anew for every picture: the halves share one
    Past(Of),  // holds the picture before
}
pub const DISPLAY: Of = |s| [s.w, s.h];
pub const SCENE: Of = |s| [s.rw, s.rh];
pub const HALF: Of = |s| [s.rw.div_ceil(2), s.rh.div_ceil(2)];

struct Thing {
    kind: Kind,
    name: String,
    tex: wgpu::Texture,
    halves: [Option<wgpu::Texture>; EYES],
}
// what stands for what in a half
#[derive(Clone, Default)]
pub struct Swap {
    bufs: HashMap<wgpu::Buffer, wgpu::Buffer>,
    texs: HashMap<wgpu::Texture, wgpu::Texture>,
    views: HashMap<wgpu::TextureView, wgpu::TextureView>,
    rays: HashMap<wgpu::Tlas, wgpu::Tlas>,
}
#[derive(Default)]
struct List {
    texs: Vec<Thing>,
    views: Vec<(wgpu::TextureView, usize, wgpu::TextureViewDescriptor<'static>)>, // of which of the texs
    bufs: Vec<(wgpu::Buffer, bool, String)>, // always kept for the place; whether only for one far apart; its name
    rays: Vec<(wgpu::Tlas, u32, wgpu::AccelerationStructureFlags)>, // how many fit into it
    groups: Vec<Weak<Group>>,
    each: Vec<Weak<dyn Fill>>,
    half: Option<Size>, // from the first time there were two on
    apart: bool,        // from the first time they were far apart on
    swaps: [Swap; EYES],
}
#[derive(Default)]
pub struct Set {
    now: AtomicUsize, // whose picture is being drawn
    list: Mutex<List>,
}
// one for every renderer, found by its card
static SETS: Mutex<Vec<(wgpu::Device, Arc<Set>)>> = Mutex::new(vec![]);
pub struct Eyes(pub Arc<Set>);
impl Eyes {
    pub fn open(d: &wgpu::Device) -> Eyes {
        let s = Arc::new(Set::default());
        SETS.lock().unwrap().push((d.clone(), s.clone()));
        Eyes(s)
    }
}
impl Drop for Eyes {
    fn drop(&mut self) {
        if let Ok(mut l) = SETS.lock() {
            l.retain(|s| !Arc::ptr_eq(&s.1, &self.0));
        }
    }
}
fn set_of(d: &wgpu::Device) -> Option<Arc<Set>> {
    SETS.lock().unwrap().iter().find(|s| s.0 == *d).map(|s| s.1.clone())
}
impl Set {
    pub fn now(&self) -> usize {
        self.now.load(Relaxed)
    }
    pub fn turn(&self, to: usize) {
        self.now.store(to, Relaxed);
    }
    // the halves get what is theirs, of that size each. The first time only: they keep it when the picture is whole again
    pub fn split(&self, gpu: &Gpu, half: Size) {
        let d = &gpu.device;
        let l = &mut *self.list.lock().unwrap();
        if l.half.replace(half).is_some() {
            return;
        }
        for i in 0..l.texs.len() {
            l.again(d, i);
        }
        for i in 0..l.views.len() {
            l.look(i);
        }
        for (b, wide, name) in &l.bufs {
            if !wide {
                l.swaps[2].bufs.insert(b.clone(), twin_buffer(d, b, name));
            }
        }
        for (t, most, how) in &l.rays {
            l.swaps[2].rays.insert(t.clone(), rays_for(d, *most, *how));
        }
        // (one that nothing has been put into yet must be made all the same before a ray may look)
        let mut e = d.create_command_encoder(&Default::default());
        l.swaps[2].rays.values().for_each(|t| e.build_acceleration_structures(std::iter::empty(), [t]));
        gpu.queue.submit(Some(e.finish()));
        l.groups.retain(|g| g.strong_count() > 0);
        l.each.retain(|g| g.strong_count() > 0);
        for k in 1..APART {
            l.groups.iter().filter_map(|g| g.upgrade()).for_each(|g| g.fill(d, k, &l.swaps[k]));
            l.each.iter().filter_map(|g| g.upgrade()).for_each(|g| g.fill(k, &l.swaps[k]));
        }
    }
    // The second half gets the forest and the maps of the land once more as well: the first time the two are too far apart for one
    // (true then)
    pub fn part(&self, d: &wgpu::Device) -> bool {
        let l = &mut *self.list.lock().unwrap();
        if std::mem::replace(&mut l.apart, true) {
            return false;
        }
        l.swaps[APART] = l.swaps[2].clone();
        for (b, _, name) in l.bufs.iter().filter(|b| b.1) {
            l.swaps[APART].bufs.insert(b.clone(), twin_buffer(d, b, name));
        }
        l.groups.iter().filter_map(|g| g.upgrade()).for_each(|g| g.fill(d, APART, &l.swaps[APART]));
        true
    }
    fn with<T>(&self, k: usize, f: impl FnOnce(&Swap) -> T) -> T {
        let s = self.list.lock().unwrap().swaps[k].clone(); // (what f makes may ask for the list itself)
        f(&s)
    }
}
fn twin_buffer(d: &wgpu::Device, b: &wgpu::Buffer, name: &str) -> wgpu::Buffer {
    d.create_buffer(&wgpu::BufferDescriptor { label: Some(name), size: b.size(), usage: b.usage(), mapped_at_creation: false })
}
fn rays_for(d: &wgpu::Device, max_instances: u32, flags: wgpu::AccelerationStructureFlags) -> wgpu::Tlas {
    d.create_tlas(&wgpu::CreateTlasDescriptor { label: Some("what rays can hit"), max_instances, flags, update_mode: wgpu::AccelerationStructureUpdateMode::Build })
}
impl List {
    // What it stands for, if it is the thing of a half
    fn back(&self, k: usize, w: &With) -> With {
        let s = &self.swaps[k];
        match w {
            With::Buffer(b, o, n) => With::Buffer(s.bufs.iter().find(|x| x.1 == b).map_or(b, |x| x.0).clone(), *o, *n),
            With::View(v) => With::View(s.views.iter().find(|x| x.1 == v).map_or(v, |x| x.0).clone()),
            With::Rays(t) => With::Rays(s.rays.iter().find(|x| x.1 == t).map_or(t, |x| x.0).clone()),
            w => w.clone(),
        }
    }
    // the texture once more for the halves, once there are any
    fn again(&mut self, d: &wgpu::Device, i: usize) {
        let Some(half) = self.half else { return };
        let t = &mut self.texs[i];
        let make = |of: Option<Of>| {
            let [width, height] = of.map_or([t.tex.width(), t.tex.height()], |f| f(half));
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: t.tex.depth_or_array_layers() };
            let most = 32 - width.max(height).leading_zeros();
            d.create_texture(&wgpu::TextureDescriptor { label: Some(&t.name), size, mip_level_count: t.tex.mip_level_count().min(most), sample_count: t.tex.sample_count(), dimension: t.tex.dimension(), format: t.tex.format(), usage: t.tex.usage(), view_formats: &[] })
        };
        t.halves = match t.kind {
            Kind::World => return,
            Kind::Land => [None, None, Some(make(None)), None],
            Kind::Drawn(of) => { let n = make(Some(of)); [None, Some(n.clone()), Some(n), None] }
            Kind::Past(of) => [None, Some(make(Some(of))), Some(make(Some(of))), None],
        };
        t.halves[APART] = t.halves[2].clone();
        for k in 1..EYES {
            if let Some(n) = &t.halves[k] {
                self.swaps[k].texs.insert(t.tex.clone(), n.clone());
            }
        }
    }
    fn look(&mut self, i: usize) {
        let (v, t, desc) = &self.views[i];
        for k in 1..EYES {
            if let Some(n) = &self.texs[*t].halves[k] {
                let n = if k == APART { v.twin(&self.swaps[2]) } else { n.create_view(desc) };
                self.swaps[k].views.insert(v.clone(), n);
            }
        }
    }
}
// as create_texture and create_buffer, for what an eye has for itself
pub trait Own {
    fn own_texture(&self, kind: Kind, desc: &wgpu::TextureDescriptor) -> Owned;
    fn own_buffer(&self, desc: &wgpu::BufferDescriptor) -> wgpu::Buffer;
    // what two eyes share as long as they are not too far apart: the forest and the maps of the land for kilometres round
    fn wide_buffer(&self, desc: &wgpu::BufferDescriptor) -> wgpu::Buffer;
    fn own_rays(&self, most: u32, how: wgpu::AccelerationStructureFlags) -> wgpu::Tlas;
}
pub struct Owned {
    pub tex: wgpu::Texture,
    set: Option<(Arc<Set>, usize)>,
}
impl Own for wgpu::Device {
    fn own_texture(&self, kind: Kind, desc: &wgpu::TextureDescriptor) -> Owned {
        let tex = self.create_texture(desc);
        let set = set_of(self).map(|s| {
            let mut l = s.list.lock().unwrap();
            let i = l.texs.len();
            l.texs.push(Thing { kind, name: desc.label.unwrap_or_default().into(), tex: tex.clone(), halves: Default::default() });
            l.again(self, i);
            drop(l);
            (s, i)
        });
        Owned { tex, set }
    }
    fn own_buffer(&self, desc: &wgpu::BufferDescriptor) -> wgpu::Buffer {
        let b = self.create_buffer(desc);
        if let Some(s) = set_of(self) {
            let mut l = s.list.lock().unwrap();
            if l.half.is_some() {
                let n = twin_buffer(self, &b, desc.label.unwrap_or_default());
                [2, APART].iter().for_each(|k| drop(l.swaps[*k].bufs.insert(b.clone(), n.clone())));
            }
            l.bufs.push((b.clone(), false, desc.label.unwrap_or_default().into()));
        }
        b
    }
    fn wide_buffer(&self, desc: &wgpu::BufferDescriptor) -> wgpu::Buffer {
        let b = self.create_buffer(desc);
        if let Some(s) = set_of(self) {
            s.list.lock().unwrap().bufs.push((b.clone(), true, desc.label.unwrap_or_default().into()));
        }
        b
    }
    fn own_rays(&self, most: u32, how: wgpu::AccelerationStructureFlags) -> wgpu::Tlas {
        let t = rays_for(self, most, how);
        if let Some(s) = set_of(self) {
            s.list.lock().unwrap().rays.push((t.clone(), most, how));
        }
        t
    }
}
impl Owned {
    pub fn create_view(&self, desc: &wgpu::TextureViewDescriptor<'static>) -> wgpu::TextureView {
        let v = self.tex.create_view(desc);
        if let Some((s, t)) = &self.set {
            let mut l = s.list.lock().unwrap();
            let i = l.views.len();
            l.views.push((v.clone(), *t, desc.clone()));
            l.look(i);
        }
        v
    }
}

// A bind group that is the right one for whoever's picture is drawn (landmap::bind makes them all). Used where wgpu wants a bind group
#[derive(Clone)]
pub struct Bound(Arc<Group>);
struct Group {
    set: Option<Arc<Set>>,
    of: [OnceLock<wgpu::BindGroup>; EYES], // empty where nothing in it belongs to an eye
    layout: wgpu::BindGroupLayout,
    with: Vec<(u32, With)>,
}
#[derive(Clone)]
enum With {
    Buffer(wgpu::Buffer, u64, Option<std::num::NonZeroU64>),
    View(wgpu::TextureView),
    Sampler(wgpu::Sampler),
    Rays(wgpu::Tlas),
}
impl Bound {
    pub fn new(d: &wgpu::Device, desc: &wgpu::BindGroupDescriptor) -> Bound {
        Bound::from(d, desc, d.create_bind_group(desc))
    }
    pub fn from(d: &wgpu::Device, desc: &wgpu::BindGroupDescriptor, first: wgpu::BindGroup) -> Bound {
        let set = set_of(d);
        let with = if set.is_none() { vec![] } else {
            desc.entries.iter().map(|e| (e.binding, match &e.resource {
                wgpu::BindingResource::Buffer(b) => With::Buffer(b.buffer.clone(), b.offset, b.size),
                wgpu::BindingResource::TextureView(v) => With::View((*v).clone()),
                wgpu::BindingResource::Sampler(s) => With::Sampler((*s).clone()),
                wgpu::BindingResource::AccelerationStructure(t) => With::Rays((*t).clone()),
                _ => panic!("nothing like it is bound anywhere yet"),
            })).collect()
        };
        let mut g = Group { set, of: Default::default(), layout: desc.layout.clone(), with };
        // made while the picture of a half was drawn, and so with what that one has
        if let Some((s, k)) = g.set.clone().map(|s| (s.clone(), s.now())).filter(|s| s.1 > 0) {
            let l = s.list.lock().unwrap();
            g.with = g.with.iter().map(|w| (w.0, l.back(k, &w.1))).collect();
            let _ = g.of[0].set(g.made(d, &Swap::default()));
        } else {
            let _ = g.of[0].set(first);
        }
        let g = Arc::new(g);
        if let Some(s) = &g.set {
            let mut l = s.list.lock().unwrap();
            let n = if l.apart { EYES } else if l.half.is_some() { APART } else { 0 };
            (1..n).for_each(|k| g.fill(d, k, &l.swaps[k]));
            if l.groups.len() == l.groups.capacity() {
                l.groups.retain(|g| g.strong_count() > 0); // (those made for one frame)
            }
            l.groups.push(Arc::downgrade(&g));
        }
        Bound(g)
    }
}
impl Group {
    fn fill(&self, d: &wgpu::Device, k: usize, s: &Swap) {
        let own = |w: &With| match w { With::Buffer(b, ..) => s.bufs.contains_key(b), With::View(v) => s.views.contains_key(v), With::Rays(t) => s.rays.contains_key(t), _ => false };
        if self.with.iter().any(|w| own(&w.1)) {
            let _ = self.of[k].set(self.made(d, s));
        }
    }
    fn made(&self, d: &wgpu::Device, s: &Swap) -> wgpu::BindGroup {
        let with: Vec<(u32, With)> = self.with.iter().map(|(b, w)| (*b, match w {
            With::Buffer(x, o, n) => With::Buffer(x.twin(s), *o, *n),
            With::View(v) => With::View(v.twin(s)),
            With::Rays(t) => With::Rays(t.twin(s)),
            w => w.clone(),
        })).collect();
        let entries: Vec<wgpu::BindGroupEntry> = with.iter().map(|(binding, w)| wgpu::BindGroupEntry { binding: *binding, resource: match w {
            With::Buffer(buffer, offset, size) => wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer, offset: *offset, size: *size }),
            With::View(v) => wgpu::BindingResource::TextureView(v),
            With::Sampler(x) => wgpu::BindingResource::Sampler(x),
            With::Rays(t) => t.as_binding(),
        } }).collect();
        d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("of a half"), layout: &self.layout, entries: &entries })
    }
}
impl std::ops::Deref for Bound {
    type Target = wgpu::BindGroup;
    fn deref(&self) -> &wgpu::BindGroup {
        mine(&self.0.set, &self.0.of)
    }
}
impl<'a> From<&'a Bound> for Option<&'a wgpu::BindGroup> {
    fn from(b: &'a Bound) -> Self {
        Some(b)
    }
}

fn mine<'a, T>(set: &Option<Arc<Set>>, of: &'a [OnceLock<T>; EYES]) -> &'a T {
    let now = set.as_ref().map_or(0, |s| s.now());
    of[now].get().or_else(|| of[if now == APART { 2 } else { 0 }].get()).or_else(|| of[0].get()).unwrap()
}

// The same for what is no bind group: a thing with its textures and buffers for a half, remembering nothing
pub trait Twin {
    fn twin(&self, s: &Swap) -> Self;
}
impl Twin for wgpu::Texture {
    fn twin(&self, s: &Swap) -> Self {
        s.texs.get(self).unwrap_or(self).clone()
    }
}
impl Twin for wgpu::TextureView {
    fn twin(&self, s: &Swap) -> Self {
        s.views.get(self).unwrap_or(self).clone()
    }
}
impl Twin for wgpu::Buffer {
    fn twin(&self, s: &Swap) -> Self {
        s.bufs.get(self).unwrap_or(self).clone()
    }
}
impl Twin for wgpu::Tlas {
    fn twin(&self, s: &Swap) -> Self {
        s.rays.get(self).unwrap_or(self).clone()
    }
}
impl<T: Twin, const N: usize> Twin for [T; N] {
    fn twin(&self, s: &Swap) -> Self {
        std::array::from_fn(|i| self[i].twin(s))
    }
}
impl<T: Twin> Twin for Vec<T> {
    fn twin(&self, s: &Swap) -> Self {
        self.iter().map(|x| x.twin(s)).collect()
    }
}
impl<T: Twin> Twin for Option<T> {
    fn twin(&self, s: &Swap) -> Self {
        self.as_ref().map(|x| x.twin(s))
    }
}
// something in the hands of others than the renderer, one for each eye: read as if it were the one of whoever's picture is drawn
pub struct Each<T>(Arc<EachOf<T>>);
struct EachOf<T> {
    set: Option<Arc<Set>>,
    of: [OnceLock<T>; EYES],
}
trait Fill: Send + Sync {
    fn fill(&self, k: usize, s: &Swap);
}
impl<T: Twin + Send + Sync> Fill for EachOf<T> {
    fn fill(&self, k: usize, s: &Swap) {
        let _ = self.of[k].set(self.of[0].get().unwrap().twin(s));
    }
}
impl<T: Twin + Send + Sync + 'static> Each<T> {
    pub fn new(d: &wgpu::Device, x: T) -> Each<T> {
        let e = Arc::new(EachOf { set: set_of(d), of: Default::default() });
        let _ = e.of[0].set(x);
        if let Some(s) = &e.set {
            let mut l = s.list.lock().unwrap();
            if l.half.is_some() {
                (1..APART).for_each(|k| e.fill(k, &l.swaps[k]));
            }
            let w: Weak<dyn Fill> = Arc::downgrade(&(e.clone() as Arc<dyn Fill>));
            l.each.push(w);
        }
        Each(e)
    }
}
impl<T> std::ops::Deref for Each<T> {
    type Target = T;
    fn deref(&self) -> &T {
        mine(&self.0.set, &self.0.of)
    }
}

// ---------------------------------------------------------------- whether two fit
// How much the card holds, if somebody says so
pub fn room(d: &wgpu::Device) -> Option<u64> {
    let m = unsafe {
        let v = d.as_hal::<wgpu::hal::api::Vulkan>()?;
        v.shared_instance().raw_instance().get_physical_device_memory_properties(v.raw_physical_device())
    };
    m.memory_heaps_as_slice().iter().filter(|h| h.flags.contains(ash::vk::MemoryHeapFlags::DEVICE_LOCAL)).map(|h| h.size).max()
}
// Whether a second player has room there beside what is in use already: their caches and shadows, their part of the targets, a forest of their own
// far away from the first (what_a_second_eye_takes says how much each is), and what nobody here can count: FSR for both, Windows, other programs
pub fn fits(room: u64, used: u64, [w, h]: [u32; 2]) -> bool {
    const MB: u64 = 1_000_000;
    let (caches, targets, forest, rest) = (955 * MB, 205 * MB * (w as u64 * h as u64) / (2560 * 1440), 559 * MB, 1200 * MB);
    used + caches + targets + forest + rest <= room
}

// ---------------------------------------------------------------- two pictures in one
// Things that are kept from picture to picture outside of the renderer ask here whose picture is drawn. The one of the first eye comes first,
// then that of the second, which shows the same moment
thread_local! {
    static PLACE: Cell<usize> = const { Cell::new(0) };
    static EYES_AT: Cell<Option<[glam::DVec2; 2]>> = const { Cell::new(None) };
    static MOMENT: Cell<u32> = const { Cell::new(0) };
}
// 0 while the only or the first eye's picture is drawn, 1 for the second eye's
pub fn place() -> usize {
    PLACE.get()
}
// is this the last picture of this moment?
pub fn last() -> bool {
    EYES_AT.get().is_none() || place() == 1
}
// Which moment is drawn: what does not depend on the eye is worked out once for each
pub fn moment() -> u32 {
    MOMENT.get()
}
pub fn next_moment() {
    if place() == 0 {
        MOMENT.set(MOMENT.get().wrapping_add(1));
    }
}
// where the eyes are, from the middle of the world, in the same order for both; `only`: when there is one
pub fn eyes(only: glam::DVec2) -> impl Iterator<Item = glam::DVec2> + Clone {
    let l = EYES_AT.get();
    l.into_iter().flatten().chain(l.is_none().then_some(only))
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Way {
    #[default]
    Side, // the first left, the second right
    Over, // the first above, the second below
}
impl Way {
    // how large a half is, and where the second one begins
    pub fn half(self, w: u32, h: u32) -> ([u32; 2], [u32; 2]) {
        match self {
            Way::Side => ([w / 2, h], [w - w / 2, 0]),
            Way::Over => ([w, h / 2], [0, h - h / 2]),
        }
    }
}
const FAR_APART: [f32; 2] = [6500.0, 7100.0]; // metres: beyond the second the forest of one is not enough for both, below the first it is again
pub struct Halves {
    eyes: Eyes,
    way: Way,
    views: Option<Box<[View; 2]>>, // made when a second eye opens for the first time
    far: Cell<bool>, // the two are too far apart for one forest
    pub still: Cell<bool>, // the picture is looked at by itself, and waits for what usually comes a picture or two later
}
impl Halves {
    pub fn new(d: &wgpu::Device) -> Halves {
        Halves { eyes: Eyes::open(d), way: Way::Side, views: None, far: Default::default(), still: Default::default() }
    }
    // the middle of what the forest has to serve
    pub fn middle(&self, eye: Vec3) -> Vec3 {
        match EYES_AT.get() {
            Some([a, b]) if !self.far.get() => {
                let m = a.as_vec2() + towns::off(a, b) * 0.5;
                Vec3::new(m.x, eye.y, m.y)
            }
            _ => eye,
        }
    }
}
impl Renderer {
    // that of the picture being drawn
    pub fn forest(&self) -> &Forest {
        &self.forests[(self.halves.eyes.0.now() == APART) as usize]
    }
    // Who the renderer draws for from now on: 0 the whole picture, 1 the first half, 2 the second. Whatever is asked of it is then theirs
    fn turn(&mut self, to: usize) {
        let now = self.halves.eyes.0.now().min(2);
        let Some(v) = self.halves.views.as_mut().filter(|_| now != to) else { return };
        if now > 0 {
            std::mem::swap(&mut self.view, &mut v[now - 1]);
        }
        if now == 1 {
            self.view.here = v[0].here.take();
        }
        if to == 1 {
            v[0].here = self.view.here.take();
        }
        if to > 0 {
            std::mem::swap(&mut self.view, &mut v[to - 1]);
        }
        self.halves.eyes.0.turn(if to == 2 && self.halves.far.get() { APART } else { to });
        PLACE.set((to == 2) as usize);
    }
    // something done for one of the two eyes: 0 the first or only one, 1 the second
    pub fn eye<T>(&mut self, who: usize, f: impl FnOnce(&Renderer) -> T) -> T {
        self.turn(who * 2);
        let r = f(self);
        self.turn(0);
        r
    }
    pub fn way(&self) -> Way {
        self.halves.way
    }
    pub fn halved(&self) -> bool {
        self.halves.views.is_some()
    }
    pub fn fov(&self) -> f32 {
        match self.fov.get() {
            0.0 => self.params.borrow().get("fov"),
            f => f,
        }
    }
    // Makes what two halves need, the first time; from then on `way` stays as it is
    pub fn split(&mut self, way: Way) {
        if self.halves.views.is_some() {
            return;
        }
        let t0 = Instant::now();
        let [w, h] = way.half(self.w, self.h).0;
        // (from the share itself, as build_with does it: from the rounded size of the whole picture a half came out one pixel wider)
        let drawn = |v: u32| (v as f32 * drawn_share()).round() as u32;
        let size = Size { w, h, rw: drawn(w), rh: drawn(h) };
        let set = self.halves.eyes.0.clone();
        set.split(&self.gpu, size);
        let mut v = [1, 2].map(|k| set.with(k, |s| self.view.half(&self.gpu, &self.g_buf, s, size)));
        v[1].here = Some(Box::new(set.with(2, |s| self.view.other(s))));
        (self.halves.views, self.halves.way) = (Some(Box::new(v)), way);
        println!("two pictures of {} x {} each, made ready in {:.1} s", size.w, size.h, t0.elapsed().as_secs_f32());
    }
    // One picture for two eyes, a half each. For the rest as frame_with_npcs
    #[allow(clippy::too_many_arguments)]
    pub fn frame_two(&mut self, cams: [&Cam; 2], time: f32, max_dist: f32, readback: bool, player: Option<(&creator::Scene, &studio::Studio)>, mut crowd: Option<&mut npc::NpcManager>, dt: f32) -> Stats {
        self.split(self.halves.way);
        let here = |k: usize| if k == 0 { &self.view.here } else { &self.halves.views.as_ref().unwrap()[1].here };
        let at = [0, 1].map(|k| here(k).as_ref().and_then(|h| h.focus.get()).unwrap_or(world::to_abs2(glam::Vec2::new(cams[k].pos.x, cams[k].pos.z))));
        let far = towns::off(at[0], at[1]).length() > FAR_APART[!self.halves.far.get() as usize];
        if far && self.halves.eyes.0.part(&self.gpu.device) {
            let f = &self.forests[0];
            self.forests[1] = self.halves.eyes.0.with(APART, |s| Forest::new(f.inst.twin(s), f.inf_meta.twin(s), 1 << 30));
        }
        self.halves.far.set(far);
        self.halves.still.set(readback);
        EYES_AT.set(Some(at));
        let mut all = Stats::default();
        // what is switched on and off while playing is switched for all
        let (on, still, fsr) = (self.taa.on, self.taa.no_move.get(), self.taa.fsr.as_ref().is_some_and(|f| f.on.get()));
        for k in 0..2 {
            self.turn(k + 1);
            self.view.taa.on = on;
            self.taa.no_move.set(still);
            self.taa.fsr.as_ref().filter(|f| f.on.get() != fsr).inspect(|f| f.switch());
            let s = self.frame_with_npcs(cams[k], time, true, true, max_dist, false, player, crowd.as_deref_mut(), if k == 0 { dt } else { 0.0 });
            let half = self.resolve.clone();
            self.turn(0);
            all = Stats { shadow_ms: all.shadow_ms + s.shadow_ms, cull_ms: all.cull_ms + s.cull_ms, draw_ms: all.draw_ms + s.draw_ms, visible: all.visible + s.visible };
            let ([width, height], [x, y]) = self.halves.way.half(self.w, self.h);
            let mut to = self.resolve.as_image_copy();
            to.origin = if k == 1 { wgpu::Origin3d { x, y, z: 0 } } else { wgpu::Origin3d::ZERO };
            let mut e = self.gpu.device.create_command_encoder(&Default::default());
            e.copy_texture_to_texture(half.as_image_copy(), to, wgpu::Extent3d { width, height, depth_or_array_layers: 1 });
            self.gpu.queue.submit(Some(e.finish()));
        }
        EYES_AT.set(None);
        self.halves.still.set(false);
        if readback {
            self.read_back();
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // the share of the pixels that differ at all, that differ by more than eight steps of 255, and the largest difference
    fn apart(a: &[u8], b: &[u8]) -> (f32, f32, u8) {
        assert_eq!(a.len(), b.len());
        let l: Vec<u8> = a.chunks(4).zip(b.chunks(4)).map(|(a, b)| (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap()).collect();
        let share = |over: u8| l.iter().filter(|d| **d > over).count() as f32 / l.len() as f32;
        (share(0), share(8), l.iter().copied().max().unwrap_or(0))
    }
    fn cut(px: &[u8], w: u32, h: u32, way: Way, k: usize) -> Vec<u8> {
        let ([tw, th], [x, y]) = way.half(w, h);
        let (x, y) = if k == 1 { (x, y) } else { (0, 0) };
        (y..y + th).flat_map(|j| { let i = ((j * w + x) * 4) as usize; px[i..i + tw as usize * 4].to_vec() }).collect()
    }
    // Two eyes that walk on, each against the picture one eye alone would get there. EYES="x up z yaw pitch;x up z yaw pitch" and SUN: other places
    // One player as seen on a card of 8 GB (ENGINE.md), and the city: with the full pictures on everything two are too many for it, with those of
    // half the width they are not; on 12 GB there is room for either
    #[test]
    fn two_fit_or_not() {
        const MB: u64 = 1_000_000;
        let (full, half, city) = (6280 * MB, 4430 * MB, 159 * MB);
        let fit = |gib: u64, used: u64| fits(gib << 30, used + city, [2560, 1440]);
        assert_eq!([fit(8, full), fit(8, half), fit(12, full), fit(6, half)], [false, true, true, false]);
    }
    // (pictures at half their width, as the setting makes them: a third less memory, and the test asks nothing of them)
    fn light() {
        tex::HALF.store(std::env::var("TEXTURES").map_or(true, |t| t == "half"), Relaxed);
    }
    // What a second player takes of the card's memory, as the card's own list has it: nothing is drawn, everything only made. SIZE=2560x1440
    // It cannot say what the whole game takes, for here there are stand-ins for the pictures of the trees and the ground
    #[test]
    fn what_a_second_eye_takes() {
        needs!(Assets, Library, Card);
        if !crate::keys_test::alone("view::tests::what_a_second_eye_takes") {
            return;
        }
        light();
        let size = std::env::var("SIZE").unwrap_or("2560x1440".into());
        let [w, h] = [0, 1].map(|k| size.split('x').nth(k).unwrap().parse::<u32>().unwrap());
        let gpu = init_gpu();
        let mut r = build_with(gpu.clone(), None, w, h, &trees_here(), Params::default(), false, None);
        let list = || {
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            let mut l = std::collections::BTreeMap::<String, f64>::new();
            for a in gpu.device.generate_allocator_report().map_or(vec![], |r| r.allocations) {
                *l.entry(a.name).or_default() += a.size as f64 / 1e6;
            }
            l
        };
        let say = |what: &str, was: &std::collections::BTreeMap<String, f64>, now: &std::collections::BTreeMap<String, f64>| -> f64 {
            let mut more: Vec<(f64, &String)> = now.iter().map(|(n, mb)| (mb - was.get(n).unwrap_or(&0.0), n)).filter(|m| m.0 > 0.05).collect();
            more.sort_by(|a, b| b.0.total_cmp(&a.0));
            let all = more.iter().map(|m| m.0).sum();
            println!("RESULT {what}: {all:.0} MB: {}", more.iter().take(40).map(|m| format!("{} {:.1}", m.1, m.0)).collect::<Vec<_>>().join(", "));
            all
        };
        let one = list();
        let whole = say(&format!("one player at {w} x {h}"), &Default::default(), &one);
        r.split(Way::Side);
        let two = list();
        let more = say("... a second one", &one, &two);
        r.halves.eyes.0.part(&gpu.device);
        let apart = say("... far away", &two, &list());
        println!("RESULT {whole:.0} MB, with two {:.0}, far apart {:.0}", whole + more, whole + more + apart);
        if whole == 0.0 {
            return println!("SKIPPED: this card keeps no list");
        }
        assert!(more < MOST, "a second player takes {more:.0} MB");
    }
    const MOST: f64 = 1300.0; // MB. Whoever gives an eye something more of its own sees here what it comes to
    #[test]
    fn two_halves_are_two_pictures() {
        needs!(Assets, Library, Card);
        if !crate::keys_test::alone("view::tests::two_halves_are_two_pictures") {
            return;
        }
        light();
        let asked = std::env::var("EYES").unwrap_or("300 1.7 -900 40 -4;2100 1.7 1500 200 -6".into());
        let eyes: Vec<Vec<f32>> = asked.split(';').map(|e| e.split_whitespace().map(|v| v.parse().unwrap()).collect()).collect();
        let sun: f32 = std::env::var("SUN").ok().and_then(|s| s.parse().ok()).unwrap_or(38.0);
        let n: usize = std::env::var("FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(14);
        let way = if std::env::var("OVER").is_ok() { Way::Over } else { Way::Side };
        let (w, h) = (320u32, 180u32);
        let cam = |k: usize, i: usize| {
            let (e, i) = (&eyes[k], i as f32);
            let (yaw, pitch) = ((e[3] + 0.4 * i).to_radians(), e[4].to_radians());
            let fwd = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
            let (x, z) = (e[0] + fwd.x * 0.05 * i, e[2] + fwd.z * 0.05 * i);
            Cam { pos: Vec3::new(x, world::land(x, z).0.max(world::land(x, z).1).max(0.0) + e[1], z), fwd }
        };
        let gpu = init_gpu(); // (one card for all of them: landmap.rs keeps the world's maps for the whole program)
        let made = |w: u32, h: u32| {
            let mut p = Params::default();
            p.set("sun_elev", sun);
            let r = build_with(gpu.clone(), None, w, h, &trees_here(), p, false, None);
            r.sun.set(p.sun_dir());
            r
        };
        let time = |i: usize| 10.0 + i as f32 / 60.0;
        let far = 1500000.0;
        // (its memory is only given back once the card is asked: two of them at a time are more than many a card has)
        let gone = |r: Renderer| {
            drop(r);
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        };
        let one = |k: usize| {
            let r = made(way.half(w, h).0[0], way.half(w, h).0[1]);
            (0..n).for_each(|i| { r.frame(&cam(k, i), time(i), true, true, far, i + 1 == n); });
            let px = r.frame_pixels();
            gone(r);
            px
        };
        let both = |a: usize, b: usize| {
            let mut r = made(w, h);
            r.split(way);
            (0..n).for_each(|i| { r.frame_two([&cam(a, i), &cam(b, i)], time(i), far, i + 1 == n, None, None, 0.0); });
            let px = r.frame_pixels();
            gone(r);
            px
        };
        let _ = std::fs::create_dir_all("out");
        let keep = |name: &str, px: &[u8], w: u32, h: u32| studio::write_png(&format!("out/halves_{name}.png"), px, w, h);
        let [hw, hh] = way.half(w, h).0;
        let same = both(0, 0);
        keep("same", &same, w, h);
        let (l, r) = (cut(&same, w, h, way, 0), cut(&same, w, h, way, 1));
        println!("RESULT one camera twice, the halves: {:?}", apart(&l, &r));
        let alone = [0, 1].map(one);
        println!("RESULT ... and one picture of that size: {:?}", apart(&l, &alone[0]));
        println!("RESULT one picture of that size and once more the same: {:?}", apart(&alone[0], &one(0)));
        let two = both(0, 1);
        keep("two", &two, w, h);
        for k in 0..2 {
            keep(["first", "second"][k], &alone[k], hw, hh);
            println!("RESULT two cameras, the {} against one alone there: {:?}", ["first", "second"][k], apart(&cut(&two, w, h, way, k), &alone[k]));
        }
        // (yards and the like come a few with each call, so the second half is a step ahead of the first until all is there: with houses about
        // it takes FRAMES=40)
        // (not to the byte: in which order the card notes what is to be drawn differs from run to run, of one picture alone as well)
        assert!(apart(&l, &r).1 < 0.002, "the same camera twice");
        assert!(apart(&l, &alone[0]).1 < 0.002, "the same as a picture of its own");
        for k in 0..2 {
            assert!(apart(&cut(&two, w, h, way, k), &alone[k]).1 < 0.01, "the other eye shows");
        }
    }
}
