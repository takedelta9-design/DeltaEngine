// The network of nedo.rs run on the graphics card (nedo_gpu.wgsl). It has a device of its own, so anything may call it from anywhere
// without being handed the drawing's device. A step: what every point sees goes up, twelve small passes, where to go comes back.
use crate::pipes::Keeps;
use super::Graph;

const W: u32 = 96;
const FIRST: u32 = 113_576; // where the first layer's rows of 12 start

pub struct Gpu {
    dv: wgpu::Device,
    q: wgpu::Queue,
    wts: wgpu::Buffer,
    dense: wgpu::ComputePipeline,
    norm: wgpu::ComputePipeline,
    mean: wgpu::ComputePipeline,
    pool: wgpu::ComputePipeline,
    spare: wgpu::Buffer,
}
// what one graph (one piece of cloth) keeps on the card
pub struct Bufs {
    n: u32,
    feat: wgpu::Buffer,
    back: wgpu::Buffer,
    dir: wgpu::Buffer,
    pooled: wgpu::Buffer,
    passes: Vec<(u8, wgpu::BindGroup, u32, u32)>, // which pipeline, its buffers, how many groups across and down
    wide: Vec<[f32; 12]>,
}

impl Gpu {
    pub fn new(weights: &[f32]) -> Option<Gpu> {
        if std::env::var("NEDO").map(|s| s == "cpu").unwrap_or(false) {
            return None;
        }
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = if std::env::var("NEDO").map(|s| s == "dx12").unwrap_or(false) { wgpu::Backends::DX12 } else { wgpu::Backends::VULKAN | wgpu::Backends::DX12 };
        let instance = wgpu::Instance::new(desc);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: None, force_fallback_adapter: false, ..Default::default() })).ok()?;
        let (dv, q) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("nedo"), required_features: wgpu::Features::empty(), required_limits: wgpu::Limits::default(), memory_hints: wgpu::MemoryHints::Performance, trace: wgpu::Trace::Off, experimental_features: wgpu::ExperimentalFeatures::disabled() })).ok()?;
        let m = dv.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("nedo"), source: wgpu::ShaderSource::Wgsl(include_str!("nedo_gpu.wgsl").into()) });
        let pipe = |f: &str| dv.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &m, entry_point: Some(f), compilation_options: Default::default(), cache: None });
        let (dense, norm, mean, pool) = (pipe("dense"), pipe("norm"), pipe("mean"), pipe("pool"));
        // the first layer reads 9 numbers to a point: its rows are written again at the end with 12, so that all layers read by fours
        let mut all = weights.to_vec();
        all.resize(FIRST as usize, 0.0);
        for row in weights[..864].chunks(9) {
            all.extend_from_slice(row);
            all.extend_from_slice(&[0.0; 3]);
        }
        let wts = dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo weights"), size: all.len() as u64 * 4, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        q.write_buffer(&wts, 0, bytemuck::cast_slice(&all));
        let spare = dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo spare"), size: 64, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false });
        Some(Gpu { dv, q, wts, dense, norm, mean, pool, spare })
    }

    fn bufs(&self, g: &Graph) -> Bufs {
        let n = g.start.len() as u32 - 1;
        let st = wgpu::BufferUsages::STORAGE;
        let buf = |per: u32, more: wgpu::BufferUsages| self.dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo"), size: (n as u64 * per as u64 * 4).max(16), usage: st | more, mapped_at_creation: false });
        let none = wgpu::BufferUsages::empty();
        let feat = buf(12, wgpu::BufferUsages::COPY_DST);
        let [a, h0, n1, m, r, n2, h, z, d1] = [(); 9].map(|_| buf(W, none));
        let big = buf(4 * W, none);
        let dir = buf(3, wgpu::BufferUsages::COPY_SRC);
        let pooled = self.dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo pooled"), size: W as u64 * 4, usage: st | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let list = |v: &[u32]| {
            let b = self.dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo graph"), size: (v.len() as u64 * 4).max(16), usage: st | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            self.q.write_buffer(&b, 0, bytemuck::cast_slice(v));
            b
        };
        let (first, near) = (list(&g.start), list(&g.near));
        let back = self.dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo back"), size: n as u64 * 12 + W as u64 * 4, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut passes = Vec::new();
        // kind: 0 a layer, 1 a norm, 2 the neighbours' mean, 3 the mean of all
        let mut pass = |kind: u8, n_in: u32, n_out: u32, w: u32, b: u32, act: u32, from: &wgpu::Buffer, to: &wgpu::Buffer, plus: Option<&wgpu::Buffer>| {
            let u = self.dv.create_buffer(&wgpu::BufferDescriptor { label: Some("nedo pass"), size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            self.q.write_buffer(&u, 0, bytemuck::cast_slice(&[n_in, n_out, w, b, act, n, plus.is_some() as u32, 0]));
            fn e(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
                wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() }
            }
            let (pipe, entries, x, y) = match kind {
                0 => (&self.dense, vec![e(0, &u), e(1, &self.wts), e(7, from), e(3, to), e(4, plus.unwrap_or(&self.spare)), e(8, &self.wts)], n_out.div_ceil(16), n.div_ceil(16)),
                1 => (&self.norm, vec![e(0, &u), e(1, &self.wts), e(2, from), e(3, to)], n.div_ceil(64), 1),
                2 => (&self.mean, vec![e(0, &u), e(2, from), e(3, to), e(5, &first), e(6, &near)], n_in.div_ceil(16), n.div_ceil(16)),
                _ => (&self.pool, vec![e(0, &u), e(2, from), e(3, to)], n_in.div_ceil(32), 1),
            };
            let bg = self.dv.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("nedo"), layout: &pipe.get_bind_group_layout(0), entries: &entries });
            passes.push((kind, bg, x, y));
        };
        // where each layer's numbers are in the file: tools/nedo_weights.py
        pass(0, 12, W, FIRST, 864, 1, &feat, &a, None);
        pass(0, W, W, 960, 10176, 0, &a, &h0, None);
        pass(1, W, W, 10272, 10368, 0, &h0, &n1, None);
        pass(2, W, W, 0, 0, 0, &n1, &m, None);
        pass(0, W, W, 10464, 19680, 0, &m, &r, Some(&h0));
        pass(1, W, W, 19776, 19872, 0, &r, &n2, None);
        pass(0, W, 4 * W, 19968, 56832, 2, &n2, &big, None);
        pass(0, 4 * W, W, 57216, 94080, 0, &big, &h, Some(&r));
        pass(1, W, W, 94176, 94272, 0, &h, &z, None);
        pass(0, W, W, 94368, 103584, 1, &z, &d1, None);
        pass(0, W, 3, 103680, 103968, 3, &d1, &dir, None);
        pass(3, W, W, 0, 0, 0, &z, &pooled, None);
        Bufs { n, feat, back, dir, pooled, passes, wide: Vec::with_capacity(n as usize) }
    }

    // what every point sees -> which way every point should go (each number within -1..1), and the mean of what the scale head reads
    pub fn run(&self, g: &Graph, feat: &[[f32; 9]], keep: &mut Option<Bufs>) -> (Vec<[f32; 3]>, [f32; 96]) {
        let n = feat.len() as u32;
        if keep.as_ref().map_or(true, |b| b.n != n) {
            *keep = Some(self.bufs(g));
        }
        let b = keep.as_mut().unwrap();
        b.wide.clear();
        b.wide.reserve(feat.len());
        for f in feat {
            b.wide.push([f[0], f[1], f[2], f[3], f[4], f[5], f[6], f[7], f[8], 0.0, 0.0, 0.0]);
        }
        self.q.write_buffer(&b.feat, 0, bytemuck::cast_slice(&b.wide));
        let mut e = self.dv.create_command_encoder(&Default::default());
        {
            let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("nedo"), timestamp_writes: None });
            for (kind, bg, x, y) in &b.passes {
                c.set_pipeline([&self.dense, &self.norm, &self.mean, &self.pool][*kind as usize]);
                c.set_bind_group(0, bg, &[]);
                c.dispatch_workgroups(*x, *y, 1);
            }
        }
        let nd = n as u64 * 12;
        e.copy_buffer_to_buffer(&b.dir, 0, &b.back, 0, nd);
        e.copy_buffer_to_buffer(&b.pooled, 0, &b.back, nd, W as u64 * 4);
        self.q.submit(Some(e.finish()));
        b.back.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.dv.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        let (dir, pooled) = {
            let m = b.back.slice(..).get_mapped_range().unwrap();
            let f: &[f32] = bytemuck::cast_slice(&m);
            let dir = f[..n as usize * 3].chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
            let mut pooled = [0.0f32; 96];
            pooled.copy_from_slice(&f[n as usize * 3..]);
            (dir, pooled)
        };
        b.back.unmap();
        (dir, pooled)
    }
}
