// The maps of the simulated world (made by worldsim/, kept in assets/world): read once, then held for the processor's side of the land
// (world.rs) and for every shader that works out the land (common.wgsl, bindings 210 to 212).
use super::*;

pub const N: i32 = 4096; // cells of 64 m
pub const M: i32 = 512; // cells of 512 m
pub struct Maps {
    pub h: Vec<[u16; 2]>, // height, level of the lake
    pub r: Vec<u32>,      // nodes of rivers
    pub m: Vec<[u32; 4]>, // three layers: trees, small plants, climate and rock
    pub top: f32,         // nothing stands higher
    pub trees: Vec<String>,
    pub plants: Vec<String>,
    pub north: f32, // where the top of the map lies, 0..1, seen from the start
}
static MAPS: std::sync::OnceLock<Maps> = std::sync::OnceLock::new();
static VIEWS: std::sync::OnceLock<[wgpu::TextureView; 3]> = std::sync::OnceLock::new();

static DIR: std::sync::OnceLock<String> = std::sync::OnceLock::new();
// before anything asks for the maps: they are read once
pub fn choose(dir: String) {
    let _ = DIR.set(dir);
}
// the folder of the world that is played
pub fn dir() -> String {
    std::env::var("WORLD").ok().or_else(|| DIR.get().cloned()).unwrap_or_else(|| "assets/world/42".into())
}
// maps made by hand instead of those of a world (look.rs). Before anything asks for them
pub fn made(m: Maps) {
    let _ = MAPS.set(m);
}
// on the card, once the world is loaded: heights, and the levels of the lakes
pub fn heights() -> Option<&'static wgpu::TextureView> {
    VIEWS.get().map(|v| &v[0])
}
pub fn maps() -> &'static Maps {
    MAPS.get_or_init(|| {
        let dir = dir();
        let get = |f: &str| std::fs::read(format!("{dir}/{f}")).unwrap_or_else(|e| panic!("{dir}/{f}: {e}"));
        let words = |b: &[u8]| -> Vec<u32> { b.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect() };
        let h: Vec<[u16; 2]> = get("height.bin").chunks_exact(4).map(|c| [u16::from_le_bytes([c[0], c[1]]), u16::from_le_bytes([c[2], c[3]])]).collect();
        let mut m: Vec<[u32; 4]> = Vec::with_capacity((M * M * 3) as usize);
        for f in ["trees.bin", "plants.bin"] {
            m.extend(words(&get(f)).chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]));
        }
        m.extend(words(&get("climate.bin")).iter().zip(words(&get("rock.bin"))).map(|(a, b)| [*a, b, 0, 0]));
        let top = h.iter().map(|h| h[0]).max().unwrap() as f32 * world::LW_STEP + world::LW_LOW + 130.0;
        let j = String::from_utf8(get("world.json")).expect("world.json");
        let after = |k: &str| j.split_once(&format!("\"{k}\":")).map_or("", |x| x.1);
        let names = |k: &str| after(k).split(']').next().unwrap_or("").split('"').skip(1).step_by(2).map(String::from).collect();
        Maps { h, r: words(&get("river.bin")), m, top, trees: names("trees"), plants: names("plants"), north: after("north").split([',', '}']).next().and_then(|x| x.trim().parse().ok()).unwrap_or(0.0) }
    })
}
// onto the graphics card; before any shader that knows the land gets its bind group
pub fn load(gpu: &Gpu) {
    VIEWS.get_or_init(|| {
        let w = maps();
        // what grows, and behind it what is built
        let life = {
            let mut m = if std::env::var("ATLAS_DIR").is_ok() || w.trees.is_empty() { w.m.clone() } else { grove::stand_ins(&w.m) };
            let built = towns::pack(&mut m[(2 * M * M) as usize..]);
            m.extend(built);
            m.resize(m.len().next_multiple_of((M * M) as usize), [0; 4]);
            m
        };
        let make = |label: &str, n: i32, layers: u32, format: wgpu::TextureFormat, data: &[u8]| {
            let size = wgpu::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: layers };
            let t = gpu.device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
            let row = format.block_copy_size(None).unwrap() * n as u32;
            gpu.queue.write_texture(t.as_image_copy(), data, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(n as u32) }, size);
            t.create_view(&wgpu::TextureViewDescriptor { dimension: Some(if layers > 1 { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 }), ..Default::default() })
        };
        [
            make("world heights", N, 1, wgpu::TextureFormat::Rg16Uint, bytemuck::cast_slice(&w.h)),
            make("world rivers", N, 1, wgpu::TextureFormat::R32Uint, bytemuck::cast_slice(&w.r)),
            make("world life", M, life.len() as u32 / (M * M) as u32, wgpu::TextureFormat::Rgba32Uint, bytemuck::cast_slice(&life)),
        ]
    });
}
// for the bind group of a shader that works out the land; `which` picks them by number (210..=212)
pub fn entries(which: &[u32]) -> Vec<wgpu::BindGroupEntry<'static>> {
    let Some(v) = VIEWS.get() else { return vec![] }; // the character creator has no world
    which.iter().map(|&b| wgpu::BindGroupEntry { binding: b, resource: wgpu::BindingResource::TextureView(&v[(b - 210) as usize]) }).collect()
}
// for a layout that is written out by hand
pub fn layout(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: if binding == 212 { wgpu::TextureViewDimension::D2Array } else { wgpu::TextureViewDimension::D2 }, multisampled: false },
        count: None,
    }
}
// a bind group for a program that may work out the land: adds those of the maps its layout asks for. What the rays can hit comes as two lists
// (120 the trees, 121 the people), and not every program asks for both: what it does not ask for is left out
pub fn bind(d: &wgpu::Device, b: &wgpu::BindGroupDescriptor) -> crate::view::Bound {
    for out in [&[][..], &[121], &[120], &[120, 121]] {
        if !out.iter().all(|o| b.entries.iter().any(|e| e.binding == *o)) {
            continue;
        }
        let some: Vec<wgpu::BindGroupEntry> = b.entries.iter().filter(|e| !out.contains(&e.binding)).cloned().collect();
        for which in [&[][..], &[210, 211, 212], &[212], &[210, 211], &[210], &[211], &[210, 212], &[211, 212]] {
            let all = [&some[..], &entries(which)[..]].concat();
            let scope = d.push_error_scope(wgpu::ErrorFilter::Validation);
            let desc = wgpu::BindGroupDescriptor { label: b.label, layout: b.layout, entries: &all };
            let g = d.create_bind_group(&desc);
            if pollster::block_on(scope.pop()).is_none() {
                return crate::view::Bound::from(d, &desc, g);
            }
        }
    }
    crate::view::Bound::new(d, b) // says what is wrong
}
