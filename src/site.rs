// The land cache: the height of the terrain and what each place is (climate, wood, grass, the three ground materials and their shares),
// baked in tiles around the camera as it moves (site.wgsl) and read by the ground and the terrain mesh (siteread.wgsl). Working these
// out per pixel was more than a third of the ground's cost; they change slowly from place to place, so a texel of 13 cm is enough close
// by. Later this is also where a changed world is written: a dug hole or a cleared patch is a tile baked again.
use crate::pipes::Keeps;
use super::*;
use crate::view::{Kind, Own, Swap, Twin};

pub const SITE_LEVELS: usize = 4;
pub const SITE_TEXEL: [f32; SITE_LEVELS] = [0.128, 0.512, 2.048, 8.192]; // squares of 262 m, 1 km, 4.2 km and 16.8 km: the last one holds the whole generated window
const TILES: i32 = 32; // per side, 64 texels each
const BUDGET: usize = 128; // tiles filled per frame once the first fill is done
#[derive(Clone)]
pub struct Site {
    pub views: [wgpu::TextureView; 6], // the last one: the height alone
    pub ub: wgpu::Buffer,
    pub samp: wgpu::Sampler,
    tiles: wgpu::Buffer,
    pipe: wgpu::ComputePipeline,
    bg: view::Bound,
    have: std::cell::RefCell<Vec<(i32, i32, f32)>>, // what each slot of the toruses holds, and the state of the world it was made from
    scratch_rank: std::cell::RefCell<Vec<(f32, [i32; 4])>>,
    scratch_tiles: std::cell::RefCell<Vec<[i32; 4]>>,
    started: std::cell::Cell<bool>,
    last_clean: std::cell::Cell<Option<([[i32; 2]; SITE_LEVELS], f32)>>,
}
impl Site {
    pub fn new(gpu: &Gpu, g_buf: &wgpu::Buffer, inst: &wgpu::Buffer) -> Site {
        let d = &gpu.device;
        let arr = Some(wgpu::TextureViewDimension::D2Array);
        let views = [wgpu::TextureFormat::Rgba32Float, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::R32Uint, wgpu::TextureFormat::R32Float].map(|format| {
            d.own_texture(Kind::Land, &wgpu::TextureDescriptor {
                label: Some("land cache"),
                size: wgpu::Extent3d { width: 2048, height: 2048, depth_or_array_layers: SITE_LEVELS as u32 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor { dimension: arr, ..Default::default() })
        });
        let samp = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("land cache"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let ub = d.own_buffer(&wgpu::BufferDescriptor { label: Some("land cache levels"), size: (SITE_LEVELS * 16) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let tiles = d.create_buffer(&wgpu::BufferDescriptor { label: Some("land cache tiles"), size: (SITE_LEVELS as i32 * TILES * TILES * 16) as u64, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let m = shader(gpu, "land cache", &format!("{}\n{}\n{}", far_ground(), include_str!("treesnear.wgsl"), include_str!("site.wgsl")));
        let pipe = d.compute_pipe(&wgpu::ComputePipelineDescriptor { label: Some("sbake"), layout: None, module: &m, entry_point: Some("sbake"), compilation_options: Default::default(), cache: None });
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: g_buf.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: inst.as_entire_binding() }, wgpu::BindGroupEntry { binding: 145, resource: tiles.as_entire_binding() }];
        for (k, v) in views.iter().enumerate() {
            entries.push(wgpu::BindGroupEntry { binding: [140, 141, 142, 143, 144, 146][k], resource: wgpu::BindingResource::TextureView(v) });
        }
        let bg = landmap::bind(d, &wgpu::BindGroupDescriptor { label: Some("land cache fill"), layout: &pipe.get_bind_group_layout(0), entries: &entries });
        Site {
            views,
            ub,
            samp,
            tiles,
            pipe,
            bg,
            have: std::cell::RefCell::new(vec![(i32::MIN, 0, 0.0); (SITE_LEVELS as i32 * TILES * TILES) as usize]),
            scratch_rank: std::cell::RefCell::new(Vec::with_capacity(SITE_LEVELS * (TILES * TILES) as usize)),
            scratch_tiles: std::cell::RefCell::new(Vec::with_capacity(1024)),
            started: std::cell::Cell::new(false),
            last_clean: std::cell::Cell::new(None),
        }
    }
    // the bindings of siteread.wgsl, for a bind group of a shader that reads the cache; `which` picks them by number (130..=137)
    pub fn entries(&self, which: &[u32]) -> Vec<wgpu::BindGroupEntry<'_>> {
        which
            .iter()
            .map(|&b| wgpu::BindGroupEntry {
                binding: b,
                resource: match b {
                    130..=134 => wgpu::BindingResource::TextureView(&self.views[(b - 130) as usize]),
                    135 => self.ub.as_entire_binding(),
                    137 => wgpu::BindingResource::TextureView(&self.views[5]),
                    _ => wgpu::BindingResource::Sampler(&self.samp),
                },
            })
            .collect()
    }
    pub fn update(&self, q: &wgpu::Queue, e: &mut wgpu::CommandEncoder, pos: Vec3, key: f32) {
        let mut lv = [[0.0f32; 4]; SITE_LEVELS];
        let n = TILES;
        let half_n = n >> 1;
        let mut centers = [[0i32; 2]; SITE_LEVELS];
        let mut sizes = [0.0f32; SITE_LEVELS];
        for l in 0..SITE_LEVELS {
            let size = SITE_TEXEL[l] * 64.0;
            let inv_size = 1.0 / size;
            centers[l] = [(pos.x * inv_size).round() as i32, (pos.z * inv_size).round() as i32];
            sizes[l] = size;
        }
        if let Some((lc, lk)) = self.last_clean.get() {
            if lc == centers && lk == key {
                for l in 0..SITE_LEVELS {
                    lv[l] = [pos.x, pos.z, half_n as f32 * sizes[l] - sizes[l] - 2.0 * SITE_TEXEL[l], SITE_TEXEL[l]];
                }
                q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&lv));
                return;
            }
        }
        let mut list = self.scratch_rank.borrow_mut();
        list.clear();
        let mut have = self.have.borrow_mut();
        let mask = n - 1;
        let slot = |l: usize, x: i32, y: i32| (l << 10) | (((y & mask) << 5) as usize) | ((x & mask) as usize);
        let away = |p: f32, t: i32, size: f32| (t as f32 * size - p).max(p - (t + 1) as f32 * size).max(0.0);
        for l in 0..SITE_LEVELS {
            let size = sizes[l];
            let inv_size = 1.0 / size;
            let c = centers[l];
            let l_bias = (SITE_LEVELS - 1 - l) as f32 * 4.0;
            for y in c[1] - half_n..c[1] + half_n {
                let ay = away(pos.z, y, size);
                for x in c[0] - half_n..c[0] + half_n {
                    let h = have[slot(l, x, y)];
                    let missing = (h.0, h.1) != (x, y);
                    if missing || h.2 != key {
                        // wide squares first, then near before far; a tile that is only out of date can wait
                        let rank = away(pos.x, x, size).max(ay) * inv_size + if missing { 0.0 } else { 100.0 } + l_bias;
                        list.push((rank, [x, y, l as i32, 0]));
                    }
                }
            }
        }
        let cap = if self.started.replace(true) && list.len() < 1500 { BUDGET } else { 1024 };
        if list.len() > cap {
            list.select_nth_unstable_by(cap - 1, |a, b| a.0.total_cmp(&b.0));
            list.truncate(cap);
        }
        for (_, t) in list.iter() {
            have[slot(t[2] as usize, t[0], t[1])] = (t[0], t[1], key);
        }
        // how far out each level is whole
        for l in 0..SITE_LEVELS {
            let size = sizes[l];
            let c = centers[l];
            let mut half = half_n as f32 * size - size;
            for y in c[1] - half_n..c[1] + half_n {
                let ay = away(pos.z, y, size);
                if ay >= half {
                    continue;
                }
                for x in c[0] - half_n..c[0] + half_n {
                    let h = have[slot(l, x, y)];
                    if (h.0, h.1) != (x, y) {
                        half = half.min(away(pos.x, x, size).max(ay));
                    }
                }
            }
            lv[l] = [pos.x, pos.z, half - 2.0 * SITE_TEXEL[l], SITE_TEXEL[l]];
        }
        q.write_buffer(&self.ub, 0, bytemuck::cast_slice(&lv));
        if list.is_empty() {
            self.last_clean.set(Some((centers, key)));
            return;
        }
        self.last_clean.set(None);
        let mut t = self.scratch_tiles.borrow_mut();
        t.clear();
        t.extend(list.iter().map(|x| x.1));
        q.write_buffer(&self.tiles, 0, bytemuck::cast_slice(&t));
        let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("land cache"), timestamp_writes: None });
        c.set_pipeline(&self.pipe);
        c.set_bind_group(0, &self.bg, &[]);
        c.dispatch_workgroups(8, 8, t.len() as u32);
    }
}
impl Twin for Site {
    fn twin(&self, s: &Swap) -> Site {
        let have = std::cell::RefCell::new(vec![(i32::MIN, 0, 0.0); self.have.borrow().len()]);
        Site { views: self.views.twin(s), ub: self.ub.twin(s), have, started: Default::default(), last_clean: Default::default(), ..self.clone() }
    }
}
