// Lamps after dark: who has a light burning, and the light that falls out of their windows and doors.
//   - `lit` and `rooms` say which house and which of its rooms has a lamp at this hour. rooms.rs hands that to rooms.wgsl, which lights the inside
//   - `Lamps` draws over the finished scene (lamps.wgsl): the warm patches before windows and open doors, and the glow in the panes of
//     houses that are seen from outside. It reads only the depth, so nothing that draws the ground or the walls has to know about it
use super::*;
use crate::build;
use crate::houses::{Use, HOME};
use crate::towns::{self, Solid};
use glam::{DVec2, Vec2};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;
use worldsim::people::trades;

static HOUR: AtomicU32 = AtomicU32::new(0x4150_0000); // 13.0

// the hour of the day, told once a picture before anything asks
pub fn set_hour(h: f32) {
    HOUR.store(h.rem_euclid(24.0).to_bits(), Relaxed);
}
pub fn hour() -> f32 {
    f32::from_bits(HOUR.load(Relaxed))
}
// the seconds the lights of the crossings go by, in their round of a minute: those who drive wait for what is seen (roads.rs)
static ROUND: AtomicU32 = AtomicU32::new(0);
pub fn set_round(s: f64) {
    ROUND.store((s.rem_euclid(60.0) as f32).to_bits(), Relaxed);
}
pub fn round() -> f32 {
    f32::from_bits(ROUND.load(Relaxed))
}
fn dice(seed: u32, n: u32) -> f32 {
    (worldsim::grid::hash(seed ^ n.wrapping_mul(0x9e37_79b9) ^ 0x1a3b) >> 8) as f32 / 16_777_216.0
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
// how much a lamp is wanted: none at noon, all after dark. `sun` is the height of the sun as folk::sun gives it, in degrees
fn wanted(sun: f32, from: f32) -> f32 {
    1.0 - smooth(0.0, from, sun)
}
// who is at home and up by the plan of the day (folk.rs: homes_now), by the place of the home in Towns::solids; and when that was last asked
static TOLD: Mutex<Option<(Instant, HashMap<u32, bool>)>> = Mutex::new(None);
// asks twice a second at most: it looks through everybody
pub fn tell(ask: impl FnOnce() -> Vec<(u32, bool)>) {
    let mut told = TOLD.lock().unwrap();
    if told.as_ref().is_none_or(|t| t.0.elapsed().as_secs_f32() >= 0.5) {
        *told = Some((Instant::now(), ask().into_iter().collect()));
    }
}
// whether somebody in building `k` is up: by what its people do today, where they are followed, and else by the habits of the house
pub fn up(k: u32, seed: u32, trade: u8, h: f32) -> bool {
    let told = if trade == HOME { TOLD.lock().unwrap().as_ref().and_then(|t| t.1.get(&k).copied()) } else { None };
    told.unwrap_or_else(|| awake(seed, trade, h))
}
// a household that sits up late tonight, whatever the dice say (look.rs: so that its room can be seen by lamplight)
static SITS_UP: AtomicU32 = AtomicU32::new(u32::MAX);
pub fn sits_up(seed: u32) {
    SITS_UP.store(seed, Relaxed);
}
// when the household gets up and goes to bed: every house its own, so that a town goes dark house by house
fn day_of(seed: u32) -> (f32, f32) {
    let late = if seed == SITS_UP.load(Relaxed) { 3.0 } else if dice(seed, 3) < 0.08 { 2.0 } else { 0.0 };
    (5.0 + 2.3 * dice(seed, 1), 22.0 + 2.0 * dice(seed, 2) + late)
}
// the hour the household gets up
pub fn rises(seed: u32) -> f32 {
    day_of(seed).0
}
// whether somebody there is up
pub fn awake(seed: u32, trade: u8, h: f32) -> bool {
    match trade as usize {
        _ if trade == HOME => {
            let (up, bed) = day_of(seed);
            (h >= up && h < bed) || h + 24.0 < bed
        }
        trades::INN => h >= 7.0 && h < 23.6,
        trades::HOSPITAL => true,
        trades::BAKER => h >= 4.3 && h < 14.0,
        _ => h >= 7.0 && h < 17.5,
    }
}
// for the smoke from the chimney: somebody is there in building `k` (by the plan of the day where it is followed) and it is time to cook
pub fn cooking(k: u32, seed: u32, trade: u8, h: f32) -> bool {
    let meal = (6.0..8.2).contains(&h) || (11.2..13.0).contains(&h) || (17.0..19.2).contains(&h);
    up(k, seed, trade, h) && (trade as usize == trades::BAKER || trade as usize == trades::INN || (trade == HOME && meal))
}
// how brightly the lamp of a room burns, 0 to 1. sun: its height in degrees
pub fn room(k: u32, seed: u32, trade: u8, what: Use, h: f32, sun: f32) -> f32 {
    let dim = wanted(sun, 22.0);
    if dim <= 0.0 || !up(k, seed, trade, h) {
        return 0.0;
    }
    let (rise, bed) = day_of(seed);
    let abed = trade == HOME && (h < rise + 0.8 || h > bed - 0.8 || h + 24.0 < bed);
    dim * match what {
        Use::Living | Use::Kitchen => 1.0,
        Use::Bar | Use::Shop | Use::Office | Use::Study | Use::Work | Use::School | Use::Ward => 1.0,
        Use::Bed => if abed || trade as usize == trades::HOSPITAL { 0.7 } else { 0.0 },
        Use::Passage | Use::Landing => 0.3,
        Use::Bath | Use::Store | Use::Barn => 0.0,
    }
}

// ---------------------------------------------------------------- outside
const SPILLS: usize = 256; // patches of light on the ground and walls
const PANES: usize = 1536; // glowing windows
const SPILL_FAR: f32 = 70.0;
const PANE_FAR: f32 = 320.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Light {
    at: [f32; 4],   // from the camera; how far it reaches
    out: [f32; 4],  // the way out of the wall; how strong
    wide: [f32; 4], // along the wall; half as wide
    high: [f32; 4], // half as high, the number of the house + 1, two numbers of its own from 0 to 1
}
pub struct Lamps {
    spill: wgpu::RenderPipeline,
    pane: wgpu::RenderPipeline,
    g: wgpu::Buffer,
    lights: wgpu::Buffer,
    n: Cell<(u32, u32)>, // patches, panes
}
// what a house shows to the street at this hour: its windows with light behind them, and where that light falls
fn of(s: &Solid, eye: glam::Vec3, h: f32, sun: f32, panes: &mut Vec<Light>, spills: &mut Vec<(f32, Light)>) {
    let Some(i) = s.inner else { return };
    let dim = wanted(sun, 16.0);
    if dim <= 0.0 || !up(s.k, i.seed, i.trade, h) {
        return;
    }
    let at = DVec2::new(eye.x as f64, eye.z as f64);
    let far = towns::off(at, s.at).length();
    let (up, bed) = day_of(i.seed);
    let abed = h < up + 0.8 || h > bed - 0.8 || h + 24.0 < bed;
    let place = |q: Vec2, y: f32| {
        let o = towns::off(at, s.at + s.turn(q).as_dvec2());
        Vec3::new(o.x, y - eye.y, o.y)
    };
    let way = |q: Vec2| { let d = s.turn(q); Vec3::new(d.x, 0.0, d.y) };
    let wall = |face: u8, a: f32| match face {
        0 => (Vec2::new(a, -i.half.y), -Vec2::Y, Vec2::X),
        1 => (Vec2::new(a, i.half.y), Vec2::Y, Vec2::X),
        2 => (Vec2::new(i.half.x, a), Vec2::X, Vec2::Y),
        _ => (Vec2::new(-i.half.x, a), -Vec2::X, Vec2::Y),
    };
    for (n, o) in build::openings(&i).iter().filter(|o| o.kind == build::WINDOW).enumerate() {
        let n = n as u32;
        // upstairs is dark until bed time; downstairs not every window is of a lit room
        let lit = if o.storey > 0 { abed || dice(i.seed, 40 + n) < 0.15 } else { dice(i.seed, 40 + n) < 0.8 };
        if !lit {
            continue;
        }
        let (q, out, along) = wall(o.face, o.at);
        let p = place(q, s.floor() + o.y);
        // one house burns a bright lamp, the next a candle; a room behind has less of it
        let power = dim * (0.55 + 0.75 * dice(i.seed, 7)) * (0.7 + 0.5 * dice(i.seed, 80 + n));
        let own = [dice(i.seed, 9) * 0.7 + 0.3 * dice(i.seed, 120 + n), dice(i.seed, 160 + n)];
        if far < PANE_FAR {
            panes.push(Light { at: p.extend(0.0).into(), out: way(out).extend(power).into(), wide: way(along).extend(o.half.x).into(), high: [o.half.y, s.k as f32 + 1.0, own[0], own[1]] });
        }
        if far < SPILL_FAR && o.storey == 0 {
            let from = p + way(out) * 0.06;
            spills.push((from.length(), Light { at: from.extend(6.5).into(), out: way(out).extend(power * 0.8).into(), wide: way(along).extend(o.half.x).into(), high: [o.half.y, 0.0, own[0], own[1]] }));
        }
    }
    if far > SPILL_FAR {
        return;
    }
    // an open door lets out much more
    let Some(m) = crate::inside::plan_of(s.k) else { return };
    for (g, d) in m.plan.gates.iter().enumerate().filter(|(_, d)| d.outer && d.storey == 0) {
        let open = (crate::inside::leaf((s.k, g as u16)).angle.abs() / 1.2).min(1.0);
        if open < 0.05 {
            continue;
        }
        let mid = d.hinge + d.along * 0.5;
        let p = place(mid, s.floor() + 1.5) + way(-d.away) * 0.1;
        spills.push((p.length(), Light { at: p.extend(7.5).into(), out: way(-d.away).extend(dim * open * 1.6).into(), wide: way(d.along).extend(0.5).into(), high: [1.05, 0.0, 0.3, 0.0] }));
    }
}
impl Lamps {
    // fmt: of the scene it is drawn over; samples: of the depth it reads; g: the Globals
    pub fn new(gpu: &Gpu, g: &wgpu::Buffer, fmt: wgpu::TextureFormat, samples: u32) -> Lamps {
        let d = &gpu.device;
        let mut src = include_str!("lamps.wgsl").to_string();
        if samples == 1 {
            src = src.replace("texture_depth_multisampled_2d", "texture_depth_2d");
        }
        let m = shader(gpu, "lamps", &src);
        let attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let pipe = |vs: &str, fs: &str, src_factor| {
            let add = wgpu::BlendComponent { src_factor, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
            d.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: None,
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Light>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &attrs })] },
                // the far sides of the box round a light: seen from inside it as well, and once only
                primitive: wgpu::PrimitiveState { cull_mode: (vs == "vs_spill").then_some(wgpu::Face::Front), ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState { color: add, alpha: add }), write_mask: wgpu::ColorWrites::COLOR })] }),
                multiview_mask: None,
                cache: None,
            })
        };
        Lamps {
            // what is there, made brighter by as much as the lamp outshines the night: so it keeps its colour
            spill: pipe("vs_spill", "fs_spill", wgpu::BlendFactor::Dst),
            pane: pipe("vs_pane", "fs_pane", wgpu::BlendFactor::One),
            g: g.clone(),
            lights: d.create_buffer(&wgpu::BufferDescriptor { label: Some("lamps"), size: ((SPILLS + PANES) * std::mem::size_of::<Light>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            n: Default::default(),
        }
    }
    // before every picture; eye: cam_pos of it
    pub fn prepare(&self, q: &wgpu::Queue, eye: Vec3) {
        let h = hour();
        let sun = crate::folk::sun(h).0;
        let (mut panes, mut spills) = (vec![], vec![]);
        if wanted(sun, 16.0) > 0.0 && towns::get().is_some() {
            for s in towns::near(DVec2::new(eye.x as f64, eye.z as f64), PANE_FAR) {
                of(&s, eye, h, sun, &mut panes, &mut spills);
            }
        }
        // the lanterns of the squares and before the larger buildings (yards.rs): they light all round, all night
        let lit = wanted(sun, 16.0);
        if lit > 0.0 && towns::get().is_some() {
            let at = DVec2::new(eye.x as f64, eye.z as f64);
            for l in crate::yards::lamp_posts(at, SPILL_FAR) {
                let o = towns::off(at, DVec2::new(l.x as f64, l.z as f64));
                let p = Vec3::new(o.x, l.y - eye.y, o.y);
                spills.push((p.length(), Light { at: p.extend(8.0).into(), out: [0.0, 0.0, 0.0, lit * 1.2], wide: [0.0, 0.0, 0.0, -1.0], high: [0.0, 0.0, 0.6, 0.0] }));
            }
        }
        // the nearest of each
        spills.sort_by(|a, b| a.0.total_cmp(&b.0));
        spills.truncate(SPILLS);
        panes.sort_by(|a: &Light, b: &Light| Vec3::from_slice(&a.at).length_squared().total_cmp(&Vec3::from_slice(&b.at).length_squared()));
        panes.truncate(PANES);
        self.n.set((spills.len() as u32, panes.len() as u32));
        let all: Vec<Light> = spills.into_iter().map(|s| s.1).chain(panes).collect();
        q.write_buffer(&self.lights, 0, bytemuck::cast_slice(&all));
    }
    // over the whole scene, before bloom and the tone curve
    pub fn draw(&self, d: &wgpu::Device, e: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, scene: &wgpu::TextureView) {
        let n = self.n.get();
        if n == (0, 0) {
            return;
        }
        let group = |p: &wgpu::RenderPipeline| d.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lamps"), layout: &p.get_bind_group_layout(0), entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.g.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) }] });
        let (a, b) = (group(&self.spill), group(&self.pane));
        let mut p = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lamps"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: scene, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_vertex_buffer(0, self.lights.slice(..));
        if n.0 > 0 {
            p.set_pipeline(&self.spill);
            p.set_bind_group(0, &a, &[]);
            p.draw(0..36, 0..n.0);
        }
        if n.1 > 0 {
            p.set_pipeline(&self.pane);
            p.set_bind_group(0, &b, &[]);
            p.draw(0..6, n.0..n.0 + n.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_town_goes_dark_house_by_house() {
        let lit = |h| (0..400u32).filter(|s| awake(*s, HOME, h)).count();
        let (nine, eleven, one, four) = (lit(21.0), lit(23.0), lit(1.0), lit(4.0));
        assert!(nine == 400 && eleven > 100 && eleven < 300 && one > 0 && one < 40 && four == 0, "{nine} {eleven} {one} {four}");
    }
    #[test]
    fn the_plan_of_the_day_wins_over_habit() {
        tell(|| vec![(7, false), (8, true)]);
        assert!(!up(7, 1, HOME, 20.0) && up(8, 1, HOME, 4.0));
        assert!(up(9, 1, HOME, 20.0) && !up(9, 1, HOME, 4.0));
        // an empty house does not smoke at dinner time, one with somebody in it does
        assert!(!cooking(7, 1, HOME, 12.0) && cooking(8, 1, HOME, 12.0));
    }
    #[test]
    fn no_lamp_burns_at_noon() {
        let noon = crate::folk::sun(13.0).0;
        let night = crate::folk::sun(21.0).0;
        assert_eq!(room(0, 1, HOME, Use::Kitchen, 13.0, noon), 0.0);
        assert_eq!(room(0, 1, HOME, Use::Kitchen, 21.0, night), 1.0);
    }
}
