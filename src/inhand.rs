//! What somebody holds in their right hand, for those drawn in full: where it is this picture (`Held`), and how it gets to the screen
//! (`Draw`, inhand.wgsl). The thing itself is made in held.rs; npc_lod.rs draws it for the crowd.
use super::Scene;
use crate::pipes::Keeps;
use glam::Vec3;

// place, way out, colour, what it shines like
pub type Vertex = [f32; 10];
const BYTES: u64 = std::mem::size_of::<Vertex>() as u64;

pub fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const A: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32];
    wgpu::VertexBufferLayout { array_stride: BYTES, step_mode: wgpu::VertexStepMode::Vertex, attributes: &A }
}

#[derive(Default)]
pub struct Held {
    pub item: Option<crate::held::Item>,
    now: Vec<Vertex>,
    changed: u32, // counts what was taken up: what is drawn has no place before that
}

impl Held {
    pub fn take(&mut self, item: Option<crate::held::Item>) {
        if self.item != item {
            static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
            self.item = item;
            self.now.clear();
            self.changed = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

// goes where the right wrist goes
pub fn step(s: &mut Scene) {
    s.held.now.clear();
    let Some(item) = s.held.item else { return };
    let b = s.d.bone("wrist.R");
    let (Some(at), Some(turn)) = (s.pose.t.get(b), s.pose.r.get(b)) else { return };
    let made = crate::held::mesh(item).cloth as f32;
    s.held.now.extend(crate::held::on_wrist(&s.d, &s.rest, item).map(|(local, n, c)| {
        let (p, n): (Vec3, Vec3) = (*at + *turn * local, *turn * n);
        [p.x, p.y, p.z, n.x, n.y, n.z, c[0], c[1], c[2], made]
    }));
}

pub struct Draw {
    pipe: wgpu::RenderPipeline,
    sun: wgpu::RenderPipeline,
    vb: std::cell::RefCell<Option<(wgpu::Buffer, wgpu::Buffer, u64, u64)>>,
    paint: std::cell::RefCell<Option<wgpu::Buffer>>, // of cloth: what does not change of its points
    n: std::cell::Cell<u32>,
    seen: std::cell::Cell<u32>,
    pub wear: Option<Box<Draw>>, // and what the same person wears (atelier): it is drawn wherever this is
    old: std::cell::RefCell<(Vec<[f32; 3]>, Option<wgpu::Buffer>)>, // where the points were the last time, and the same on the GPU (trail.rs)
}
impl Draw {
    pub fn new(dv: &wgpu::Device, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool) -> Draw {
        Draw::made(dv, g0, hdr, reverse_z, false)
    }
    fn made(dv: &wgpu::Device, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool, cloth: bool) -> Draw {
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("in hand"), source: wgpu::ShaderSource::Wgsl(format!("{}\n{}", crate::daylight::human(reverse_z), include_str!("inhand.wgsl")).into()) });
        let pl = dv.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("in hand"), bind_group_layouts: &[Some(g0)], immediate_size: 0 });
        let vb = [Some(vertex_layout()), Some(crate::atelier::dress::paint_layout())];
        let pipe = |vs: &str, fs: Option<&str>, shadow: bool| {
            let t = Some(wgpu::ColorTargetState { format: hdr, blend: None, write_mask: wgpu::ColorWrites::ALL });
            let targets = [t.clone(), t.clone(), t];
            let cmp = if reverse_z && !shadow { wgpu::CompareFunction::GreaterEqual } else { wgpu::CompareFunction::LessEqual };
            dv.render_pipe(&wgpu::RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &m, entry_point: Some(vs), compilation_options: Default::default(), buffers: if cloth && !shadow { &vb } else { &vb[..1] } },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(cmp), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if shadow { 1 } else { 4 }, ..Default::default() },
                fragment: fs.map(|f| wgpu::FragmentState { module: &m, entry_point: Some(f), compilation_options: Default::default(), targets: if shadow { &[] } else { &targets } }),
                multiview_mask: None,
                cache: None,
            })
        };
        let (vs, fs, sun) = if cloth { ("vs_cloth", "fs_cloth", "vs_cloth_sun") } else { ("vs_held", "fs_held", "vs_held_sun") };
        Draw { wear: None, pipe: pipe(vs, Some(fs), false), sun: pipe(sun, None, true), paint: Default::default(), vb: Default::default(), n: Default::default(), seen: std::cell::Cell::new(u32::MAX), old: Default::default() }
    }
    // the same for cloth (atelier/dress.rs): it has prints and threads, and its shadow is thrown differently
    pub fn cloth(dv: &wgpu::Device, g0: &wgpu::BindGroupLayout, hdr: wgpu::TextureFormat, reverse_z: bool) -> Draw {
        Draw::made(dv, g0, hdr, reverse_z, true)
    }
    pub fn clone_shared(&self) -> Draw {
        Draw { pipe: self.pipe.clone(), sun: self.sun.clone(), wear: self.wear.as_ref().map(|w| Box::new(w.clone_shared())), paint: Default::default(), vb: Default::default(), n: Default::default(), seen: std::cell::Cell::new(u32::MAX), old: Default::default() }
    }
    // the thing as it is now, onto the GPU
    pub fn ready(&self, dv: &wgpu::Device, q: &wgpu::Queue, h: &Held) {
        let Some(item) = h.item.filter(|_| !h.now.is_empty()) else { return self.n.set(0) };
        self.mesh(dv, q, &h.now, crate::held::mesh(item).idx.as_slice(), h.changed);
    }
    // any mesh of such points; changed: another number when the triangles are others
    pub fn mesh(&self, dv: &wgpu::Device, q: &wgpu::Queue, v: &[Vertex], ix: &[u32], changed: u32) {
        self.n.set(ix.len() as u32);
        if ix.is_empty() {
            return;
        }
        let mut b = self.vb.borrow_mut();
        let (vs, is) = (v.len() as u64 * BYTES, ix.len() as u64 * 4);
        if b.as_ref().is_none_or(|b| b.2 < vs || b.3 < is) {
            let buf = |size: u64, u: wgpu::BufferUsages| dv.create_buffer(&wgpu::BufferDescriptor { label: Some("in hand"), size, usage: u | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            *b = Some((buf(vs * 2, wgpu::BufferUsages::VERTEX), buf(is * 2, wgpu::BufferUsages::INDEX), vs * 2, is * 2));
            self.seen.set(u32::MAX);
        }
        let b = b.as_ref().unwrap();
        q.write_buffer(&b.0, 0, bytemuck::cast_slice(v));
        // taken up afresh or put somewhere else: no place before this one
        let now: Vec<[f32; 3]> = v.iter().map(|p| [p[0], p[1], p[2]]).collect();
        let mut old = self.old.borrow_mut();
        let new = self.seen.replace(changed) != changed;
        let same = !new && old.0.len() == now.len() && Vec3::from(old.0[0]).distance_squared(now[0].into()) < 2.25;
        let size = now.len() as u64 * 12;
        if old.1.as_ref().is_none_or(|b| b.size() < size) {
            old.1 = Some(dv.create_buffer(&wgpu::BufferDescriptor { label: Some("in hand before"), size: size * 2, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }));
        }
        q.write_buffer(old.1.as_ref().unwrap(), 0, bytemuck::cast_slice(if same { &old.0 } else { &now }));
        old.0 = now;
        if new {
            q.write_buffer(&b.1, 0, bytemuck::cast_slice(ix));
        }
    }
    // points and triangles that are on the card already (the cloth of atelier)
    pub fn adopt(&self, what: Option<(&wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, &wgpu::Buffer, u32)>) {
        let Some((v, ix, old, paint, n)) = what else { return self.n.set(0) };
        *self.vb.borrow_mut() = Some((v.clone(), ix.clone(), 0, 0));
        self.old.borrow_mut().1 = Some(old.clone());
        *self.paint.borrow_mut() = Some(paint.clone());
        self.n.set(n);
    }
    pub fn show_trail(&self, p: &mut wgpu::RenderPass) {
        if let Some(w) = &self.wear {
            w.show_trail(p);
        }
        let (b, old) = (self.vb.borrow(), self.old.borrow());
        let (Some(b), Some(o), n @ 1..) = (b.as_ref(), old.1.as_ref(), self.n.get()) else { return };
        p.set_vertex_buffer(0, b.0.slice(..));
        p.set_vertex_buffer(1, o.slice(..));
        p.set_index_buffer(b.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
    pub fn show(&self, p: &mut wgpu::RenderPass, shadow: bool) {
        if let Some(w) = &self.wear {
            w.show(p, shadow);
        }
        let b = self.vb.borrow();
        let (Some(b), n @ 1..) = (b.as_ref(), self.n.get()) else { return };
        p.set_pipeline(if shadow { &self.sun } else { &self.pipe });
        p.set_vertex_buffer(0, b.0.slice(..));
        if let Some(c) = self.paint.borrow().as_ref().filter(|_| !shadow) {
            p.set_vertex_buffer(1, c.slice(..));
        }
        p.set_index_buffer(b.1.slice(..), wgpu::IndexFormat::Uint32);
        p.draw_indexed(0..n, 0, 0..1);
    }
}

#[cfg(test)]
mod tests {
    // Somebody drawn in full (inhand.wgsl) and as a mesh or picture (npc_imp.wgsl) holds the same thing: what each stuff does to
    // light has to be written the same in both
    #[test]
    fn things_are_lit_the_same_near_and_far() {
        let (full, far) = (include_str!("inhand.wgsl"), include_str!("npc_imp.wgsl"));
        let line = |s: &str, name: &str| s.lines().find(|l| l.starts_with(&format!("const {name}:"))).map(str::trim_end).unwrap().to_string();
        for name in ["CLOTH_TURN", "CLOTH_FUZZ", "CLOTH_ROUGH", "CLOTH_SPEC"] {
            assert_eq!(line(full, name), line(far, name));
        }
    }
}
