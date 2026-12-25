// The relief cache: the height of the ground's surface around the camera, baked in tiles as the camera moves (relief.wgsl).
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

// ---------------------------------------------------------------- the relief cache (relief.wgsl)
pub const REL_TEXEL: [f32; 4] = [0.008, 0.032, 0.128, 0.512];
const REL_TEXEL_8: [f64; 4] = [0.008, 0.032, 0.128, 0.512];
pub const REL_TILES: i32 = 32; // per side, 64 texels each
pub const REL_BUDGET: usize = 128; // tiles filled per frame once the first fill is done
#[derive(Clone)]
pub struct Relief {
    pub view: wgpu::TextureView,
    pub ub: wgpu::Buffer,
    pub tiles: wgpu::Buffer,
    pub pipes: [wgpu::ComputePipeline; 3],
    pub bg: Vec<view::Bound>, // the fill, mips 1..2, then fused mips 3..6
    pub have: std::cell::RefCell<Vec<(i32, i32, f32)>>, // what each slot of the three toruses holds, and the state of the world it was made from
    pub started: std::cell::Cell<bool>,
    last_clean: std::cell::Cell<Option<([[i32; 2]; 4], f32, [f32; 4])>>,
    scratch_list: std::cell::RefCell<Vec<(f32, [i32; 4])>>,
    scratch_tiles: std::cell::RefCell<Vec<[i32; 4]>>,
}
impl Relief {
    #[allow(clippy::too_many_arguments)]
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer, inst: &wgpu::Buffer, alb: &wgpu::TextureView, nrm: &wgpu::TextureView, sur: &wgpu::TextureView, samp: &wgpu::Sampler, tab: &wgpu::Buffer) -> Relief {
        let d = &gpu.device;
        let tex = d.own_texture(Kind::Land, &wgpu::TextureDescriptor {
            label: Some("relief cache"),
            size: wgpu::Extent3d { width: 2048, height: 2048, depth_or_array_layers: 4 },
            mip_level_count: 7,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let arr = Some(wgpu::TextureViewDimension::D2Array);
        let view = tex.create_view(&wgpu::TextureViewDescriptor { dimension: arr, ..Default::default() });
        let mips: Vec<wgpu::TextureView> = (0..7).map(|m| tex.create_view(&wgpu::TextureViewDescriptor { dimension: arr, base_mip_level: m, mip_level_count: Some(1), ..Default::default() })).collect();
        let ub = d.own_buffer(&wgpu::BufferDescriptor { label: Some("relief levels"), size: 128, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let tiles = d.create_buffer(&wgpu::BufferDescriptor { label: Some("relief tiles"), size: (4 * REL_TILES * REL_TILES * 16) as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let m = shader(gpu, "relief cache", &format!("{}\n{}\n{}", far_ground(), include_str!("treesnear.wgsl"), include_str!("relief.wgsl")));
        let pipes = ["rbake", "rmip", "rmip_tail"].map(|f| d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some(f), layout: None, module: &m, entry_point: Some(f), compilation_options: Default::default(), cache: None }));
        let t = |binding: u32, v| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(v) };
        let mut bg = vec![landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("relief fill"),
            layout: &pipes[0].get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() },
                t(33, alb),
                t(34, nrm),
                t(39, sur),
                wgpu::BindGroupEntry { binding: 35, resource: wgpu::BindingResource::Sampler(samp) },
                wgpu::BindGroupEntry { binding: 47, resource: tab.as_entire_binding() },
                t(72, &mips[0]),
                wgpu::BindGroupEntry { binding: 73, resource: tiles.as_entire_binding() },
            ],
        })];
        for k in 1..3 {
            bg.push(landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("relief mip"), layout: &pipes[1].get_bind_group_layout(0), entries: &[t(72, &mips[k]), t(76, &mips[k - 1]), wgpu::BindGroupEntry { binding: 73, resource: tiles.as_entire_binding() }] }));
        }
        bg.push(landmap::bind(d, &wgpu::BindGroupDescriptor {
            label: Some("relief mip tail"),
            layout: &pipes[2].get_bind_group_layout(0),
            entries: &[
                t(76, &mips[2]),
                t(72, &mips[3]),
                t(77, &mips[4]),
                t(78, &mips[5]),
                t(79, &mips[6]),
                wgpu::BindGroupEntry { binding: 73, resource: tiles.as_entire_binding() },
            ],
        }));
        let cap = (4 * REL_TILES * REL_TILES) as usize;
        Relief {
            view,
            ub,
            tiles,
            pipes,
            bg,
            have: std::cell::RefCell::new(vec![(i32::MIN, 0, 0.0); cap]),
            started: std::cell::Cell::new(false),
            last_clean: std::cell::Cell::new(None),
            scratch_list: std::cell::RefCell::new(Vec::with_capacity(cap)),
            scratch_tiles: std::cell::RefCell::new(Vec::with_capacity(REL_BUDGET)),
        }
    }
    pub fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, org: glam::DVec2, above: f32, key: f32) {
        // per level: the middle from org, how far it is whole, the size of a texel; then the way from org to a corner of the torus near the camera
        let mut lv = [[0.0f32; 4]; 8];
        let mid = glam::DVec2::new(pos.x as f64, pos.z as f64) - org;
        for l in 0..4 {
            let span = REL_TEXEL_8[l] * 2048.0;
            let c = ((org + mid) / span).floor() * span;
            lv[4 + l] = [(org.x - c.x) as f32, (org.y - c.y) as f32, 0.0, 0.0];
        }
        let mid = mid.as_vec2();
        let mut list = self.scratch_list.borrow_mut();
        list.clear();
        let on = above < 260.0; // higher up no ground is near enough to show relief
        if on {
            let sizes = REL_TEXEL.map(|t| t * 64.0);
            let inv_sizes = sizes.map(|s| 1.0 / s);
            let centers: [[i32; 2]; 4] = std::array::from_fn(|l| {
                let inv_size = inv_sizes[l];
                [(pos.x * inv_size).round() as i32, (pos.z * inv_size).round() as i32]
            });
            if let Some((lc, lk, lhalf)) = self.last_clean.get() {
                if lc == centers && lk == key {
                    for l in 0..4 {
                        lv[l] = [mid.x, mid.y, lhalf[l] - 2.0 * REL_TEXEL[l], REL_TEXEL[l]];
                    }
                    q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&lv));
                    return;
                }
            }
            let mut have = self.have.borrow_mut();
            let n = REL_TILES;
            let mask = n - 1; // REL_TILES = 32
            for l in 0..4 {
                let size = sizes[l];
                let inv_size = inv_sizes[l];
                let c = centers[l];
                let l_base = l as i32 * n * n;
                let l_bias = (3 - l) as f32 * 8.0;
                for y in c[1] - n / 2..c[1] + n / 2 {
                    let y_row = l_base + (y & mask) * n;
                    let dy = (y as f32 * size - pos.z).max(pos.z - (y + 1) as f32 * size).max(0.0);
                    for x in c[0] - n / 2..c[0] + n / 2 {
                        let h = have[(y_row + (x & mask)) as usize];
                        let missing = (h.0, h.1) != (x, y);
                        if missing || h.2 != key {
                            let dx = (x as f32 * size - pos.x).max(pos.x - (x + 1) as f32 * size).max(0.0);
                            // wide squares first, then near before far; a tile that is only out of date can wait
                            let rank = dx.max(dy) * inv_size + if missing { 0.0 } else { 100.0 } + l_bias;
                            list.push((rank, [x, y, l as i32, 0]));
                        }
                    }
                }
            }
            let full_clean = list.is_empty();
            let cap = if self.started.replace(true) && list.len() < 1500 { REL_BUDGET } else { 1024 };
            if list.len() > cap {
                list.select_nth_unstable_by(cap - 1, |a, b| a.0.total_cmp(&b.0));
                list.truncate(cap);
            }
            for &(_, t) in list.iter() {
                have[(t[2] * n * n + (t[1] & mask) * n + (t[0] & mask)) as usize] = (t[0], t[1], key);
            }
            // how far out each level is whole
            let mut halves = [0.0f32; 4];
            for l in 0..4 {
                let size = sizes[l];
                let c = centers[l];
                let l_base = l as i32 * n * n;
                let mut half = (n / 2) as f32 * size - size;
                for y in c[1] - n / 2..c[1] + n / 2 {
                    let dy = (y as f32 * size - pos.z).max(pos.z - (y + 1) as f32 * size).max(0.0);
                    if dy >= half {
                        continue;
                    }
                    let y_row = l_base + (y & mask) * n;
                    for x in c[0] - n / 2..c[0] + n / 2 {
                        let h = have[(y_row + (x & mask)) as usize];
                        if (h.0, h.1) != (x, y) {
                            let dx = (x as f32 * size - pos.x).max(pos.x - (x + 1) as f32 * size).max(0.0);
                            half = half.min(dx.max(dy));
                        }
                    }
                }
                halves[l] = half;
                lv[l] = [mid.x, mid.y, half - 2.0 * REL_TEXEL[l], REL_TEXEL[l]];
            }
            if full_clean {
                self.last_clean.set(Some((centers, key, halves)));
            } else {
                self.last_clean.set(None);
            }
        }
        q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&lv));
        if list.is_empty() {
            return;
        }
        let mut t = self.scratch_tiles.borrow_mut();
        t.clear();
        t.extend(list.iter().map(|x| x.1));
        q.write_buffer(&self.tiles, 0, bytemuck::cast_slice(&t));
        let n_tiles = t.len() as u32;
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("relief cache"), timestamp_writes: None });
        c.set_pipeline(&self.pipes[0]);
        c.set_bind_group(0, &self.bg[0], &[]);
        c.dispatch_workgroups(8, 8, n_tiles);
        c.set_pipeline(&self.pipes[1]);
        for k in 1..3u32 {
            c.set_bind_group(0, &self.bg[k as usize], &[]);
            let side = (64 >> k) / 8;
            c.dispatch_workgroups(side, side, n_tiles);
        }
        c.set_pipeline(&self.pipes[2]);
        c.set_bind_group(0, &self.bg[3], &[]);
        c.dispatch_workgroups(1, 1, n_tiles);
    }
}
impl Twin for Relief {
    fn twin(&self, s: &Swap) -> Relief {
        let have = std::cell::RefCell::new(vec![(i32::MIN, 0, 0.0); self.have.borrow().len()]);
        Relief { view: self.view.twin(s), ub: self.ub.twin(s), have, started: Default::default(), last_clean: Default::default(), ..self.clone() }
    }
}
