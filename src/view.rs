// A picture of the world, and what the eye that sees it has for itself. All the rest of the renderer (main.rs) belongs to the world: its trees,
// houses, people and textures, and everything that is made anew for every picture. The rule for what goes where: what one picture leaves
// behind for the next one of the same eye is here. View is what comes and goes with the size of the picture, Here what goes with the place.
// Not there yet, and in Renderer although they follow the one eye there is: the window of the forest, the far maps of the land, the map of what
// hides trees, the rays, the treetops, and which fields and yards are drawn. A second eye needs its own of each.
use super::*;
use std::cell::{Cell, RefCell};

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
    pub here: Here,
}
pub struct Here {
    // whose eye it is
    pub focus: Cell<Option<glam::DVec2>>, // where the player is, from the middle of the world: round them houses have rooms
    pub touch: Cell<[[f32; 4]; 8]>,       // counted from world::org
    pub cut: Cell<[[f32; 4]; 2]>,         // see above.rs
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
        &self.here
    }
}
