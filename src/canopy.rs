// How high the trees reach around a place, for whoever flies there: 96 x 96 squares of 9 m, gathered from the trees on the graphics card
// about once a second and read back without waiting for it.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Bound, Own, Swap, Twin};
use std::sync::atomic::{AtomicU8, Ordering};

const N: i32 = 96;
const W: f32 = 9.0;
#[derive(Clone)]
pub struct Tops {
    at: [i32; 2], // the first square
    y: Vec<f32>,
}
impl Tops {
    pub fn none() -> Tops {
        Tops { at: [0, 0], y: vec![] }
    }
    // the highest crown over a square, or far below everything
    pub fn top(&self, x: f32, z: f32) -> f32 {
        let p = world::to_abs2(glam::Vec2::new(x, z)) / W as f64;
        let (i, j) = (p.x.floor() as i32 - self.at[0], p.y.floor() as i32 - self.at[1]);
        if self.y.is_empty() || i < 0 || j < 0 || i >= N || j >= N { -1.0e9 } else { self.y[(j * N + i) as usize] }
    }
}
#[derive(Clone)]
pub struct Canopy {
    pipe: wgpu::ComputePipeline,
    bg: Bound,
    q: wgpu::Buffer,
    kinds: [[f32; 4]; 16],
    out: wgpu::Buffer,
    rb: wgpu::Buffer,
    busy: std::sync::Arc<AtomicU8>, // 0 free, 1 under way, 2 there
    asked: std::cell::Cell<([i32; 2], f32)>,
    pub tops: std::cell::RefCell<Tops>,
}
impl Canopy {
    pub fn new(gpu: &Gpu, inst: &wgpu::Buffer, variants: &[[f32; 4]; 16]) -> Canopy {
        let d = &gpu.device;
        let src = format!(
            "struct Q {{ at: vec4<f32>, v: array<vec4<f32>, 16> }}
@group(0) @binding(0) var<uniform> q: Q;
@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read_write> top: array<atomic<i32>>;
@compute @workgroup_size(8, 8) fn tops(@builtin(global_invocation_id) id: vec3<u32>) {{
    // one tree slot per {CELL:.1} m: a tree raises every square its crown reaches
    let first = vec2<i32>(floor(q.at.xy / {CELL:.1}));
    let c = first + vec2<i32>(id.xy);
    let n = {GRID};
    let m = ((c % n) + n) % n;
    let t = inst[u32(m.y) * {GRID}u + u32(m.x)];
    let y = bitcast<f32>(t.y);
    if (y < -1.0e6) {{ return; }}
    let cen = q.v[t.w & 15u];
    let sc = 0.40 + f32((t.w >> 4u) & 127u) / 127.0 * 1.15;
    let p = vec2<f32>(bitcast<f32>(t.x), bitcast<f32>(t.z)) - q.at.xy;
    let r = cen.w * sc * 0.75;
    let h = i32((y + (cen.y + cen.w * 0.8) * sc) * 100.0);
    let lo = max(vec2<i32>(floor((p - r) / {W:.1})), vec2<i32>(0));
    let hi = min(vec2<i32>(floor((p + r) / {W:.1})), vec2<i32>({N} - 1));
    for (var j = lo.y; j <= hi.y; j++) {{ for (var i = lo.x; i <= hi.x; i++) {{ atomicMax(&top[j * {N} + i], h); }} }}
}}"
        );
        let m = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("treetops"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let pipe = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("treetops"), layout: None, module: &m, entry_point: Some("tops"), compilation_options: Default::default(), cache: None });
        let buf = |size: u64, usage| d.own_buffer(&wgpu::BufferDescriptor { label: Some("treetops"), size, usage, mapped_at_creation: false });
        let size = (N * N * 4) as u64;
        let q = buf(17 * 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let out = buf(size, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
        let rb = buf(size, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
        fn e(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
            wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }
        }
        let bg = Bound::new(d, &wgpu::BindGroupDescriptor { label: Some("treetops"), layout: &pipe.get_bind_group_layout(0), entries: &[e(0, &q), e(1, inst), e(2, &out)] });
        Canopy { pipe, bg, q, kinds: *variants, out, rb, busy: Default::default(), asked: Default::default(), tops: Tops::none().into() }
    }
    // every frame; `now` in seconds. Takes what has come back and asks again when the last answer is old
    pub fn update(&self, gpu: &Gpu, at: Vec3, now: f32) {
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        if self.busy.load(Ordering::Acquire) == 2 {
            let mapped = self.rb.slice(..).get_mapped_range().unwrap();
            let y = bytemuck::cast_slice::<u8, i32>(&mapped).iter().map(|v| *v as f32 * 0.01).collect();
            drop(mapped);
            self.rb.unmap();
            *self.tops.borrow_mut() = Tops { at: self.asked.get().0, y };
            self.busy.store(0, Ordering::Release);
        }
        if self.busy.load(Ordering::Acquire) != 0 || (now - self.asked.get().1).abs() < 1.0 && !self.tops.borrow().y.is_empty() {
            return;
        }
        let first = [(at.x / W).floor() as i32 - N / 2, (at.z / W).floor() as i32 - N / 2];
        self.asked.set((first, now));
        gpu.queue.write_buffer(&self.q, 0, bytemuck::cast_slice(&[first[0] as f32 * W, first[1] as f32 * W, 0.0, 0.0]));
        gpu.queue.write_buffer(&self.q, 16, bytemuck::cast_slice(&self.kinds));
        let mut e = gpu.device.create_command_encoder(&Default::default());
        gpu.queue.write_buffer(&self.out, 0, bytemuck::cast_slice(&vec![-100_000_000i32; (N * N) as usize]));
        {
            let mut p = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("treetops"), timestamp_writes: None });
            p.set_pipeline(&self.pipe);
            p.set_bind_group(0, &self.bg, &[]);
            let n = ((N as f32 * W / CELL).ceil() as u32 + 1).div_ceil(8);
            p.dispatch_workgroups(n, n, 1);
        }
        e.copy_buffer_to_buffer(&self.out, 0, &self.rb, 0, self.rb.size());
        gpu.queue.submit(Some(e.finish()));
        self.busy.store(1, Ordering::Release);
        let busy = self.busy.clone();
        self.rb.slice(..).map_async(wgpu::MapMode::Read, move |r| busy.store(if r.is_ok() { 2 } else { 0 }, Ordering::Release));
    }
}
impl Twin for Canopy {
    fn twin(&self, s: &Swap) -> Canopy {
        Canopy { q: self.q.twin(s), out: self.out.twin(s), rb: self.rb.twin(s), busy: Default::default(), asked: Default::default(), tops: Tops::none().into(), ..self.clone() }
    }
}
