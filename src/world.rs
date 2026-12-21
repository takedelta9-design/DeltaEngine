// The land on the CPU: the same heights, rivers and lakes the shaders compute (common.wgsl). `terrain_h` here and there must stay
// identical, to about 2 cm: the camera, the tour and the checks stand on this one.
use super::*;

// ---------------------------------------------------------------- where the simulation counts from
// A 32 bit number holds a place 100 km from the middle of the world only to 8 mm: limbs, straps, cloth and hair tear at that. So everything
// the processor simulates (the player, people, items, bags, birds, the camera) counts from ORG, a place near the player, in whole metres and
// a multiple of ORG_M (as in common.wgsl). The functions of the land below take such places; those that end in _abs take places counted from
// the middle of the world, as the renderer uses them. The renderer turns the one into the other where it is given something.
pub const ORG_M: f64 = 1536.0;
static ORG: [std::sync::atomic::AtomicI32; 2] = [const { std::sync::atomic::AtomicI32::new(0) }; 2];
pub fn org() -> glam::DVec2 {
    let k = |i: usize| ORG[i].load(std::sync::atomic::Ordering::Relaxed) as f64;
    glam::DVec2::new(k(0), k(1))
}
// the origin to use for something that happens around a place (from the middle of the world)
pub fn org_near(p: glam::DVec2) -> glam::DVec2 {
    (p / ORG_M).round() * ORG_M
}
pub fn set_org(o: glam::DVec2) {
    for (a, v) in ORG.iter().zip([o.x, o.y]) {
        a.store(v as i32, std::sync::atomic::Ordering::Relaxed);
    }
}
// a simulated place as a place in the world, and back
pub fn to_abs(p: Vec3) -> glam::DVec3 {
    let o = org();
    glam::DVec3::new(p.x as f64 + o.x, p.y as f64, p.z as f64 + o.y)
}
pub fn to_abs2(p: glam::Vec2) -> glam::DVec2 {
    p.as_dvec2() + org()
}
pub fn to_local(p: glam::DVec3) -> Vec3 {
    let o = org();
    Vec3::new((p.x - o.x) as f32, p.y as f32, (p.z - o.y) as f32)
}
pub fn to_local2(p: glam::DVec2) -> glam::Vec2 {
    (p - org()).as_vec2()
}

// ---------------------------------------------------------------- the shape of the land itself: worldsim/src/ground.rs, where those who build
// towns and roads look as well
pub use worldsim::ground::{vnoise, River, LAKE_C, LW_LOW, LW_STEP, NO_LAKE};
pub fn shape() -> worldsim::ground::Shape<'static> {
    let m = landmap::maps();
    worldsim::ground::Shape { h: &m.h, r: &m.r, k: std::array::from_fn(world), rise: rise() }
}
// the world-shape parameters the CPU copy of the terrain needs, in the order of set_world (f32 bits)
pub static WORLD: [std::sync::atomic::AtomicU32; 7] = [const { std::sync::atomic::AtomicU32::new(0) }; 7];
pub fn world(i: usize) -> f32 {
    f32::from_bits(WORLD[i].load(std::sync::atomic::Ordering::Relaxed))
}
// how much higher than usual rivers and lakes stand after rain, metres (weather.rs; `flood` in common.wgsl)
static RISE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
pub fn rise() -> f32 {
    f32::from_bits(RISE.load(std::sync::atomic::Ordering::Relaxed))
}
pub fn set_rise(k: f32) {
    RISE.store((k.clamp(0.0, 1.0) * 0.42).to_bits(), std::sync::atomic::Ordering::Relaxed);
}
pub fn set_world(p: &Params) {
    for (i, n) in ["sea_level", "mountains", "hills", "rivers", "lakes", "cliffs", "bumps"].iter().enumerate() {
        WORLD[i].store(p.get(n).to_bits(), std::sync::atomic::Ordering::Relaxed);
    }
}
pub const LW_D: f32 = 64.0;
pub fn river_at(x: f32, z: f32) -> Option<River> {
    let p = to_abs2(glam::Vec2::new(x, z));
    let mut r = river_at_abs(p.x, p.y)?;
    r.mid = [x + r.mid[0], z + r.mid[1]];
    Some(r)
}
// (`mid` comes back as the way from the place asked for)
pub fn river_at_abs(x: f64, z: f64) -> Option<River> {
    shape().river(x, z)
}
// the shaders of the old land asked for this table; the lakes lie in the map now
pub fn lake_table(_: f32, _: f32) -> ([f32; 4], [[f32; 4]; 21]) {
    ([0.0; 4], [[NO_LAKE; 4]; 21])
}
// ground, and the height of the water there (0 is the sea)
pub fn land(x: f32, z: f32) -> (f32, f32) {
    let p = to_abs2(glam::Vec2::new(x, z));
    land_abs(p.x, p.y)
}
pub fn land_abs(x: f64, z: f64) -> (f32, f32) {
    shape().land(x, z)
}
pub fn terrain_h(x: f32, z: f32) -> f32 {
    land(x, z).0
}
pub fn terrain_normal(x: f32, z: f32) -> Vec3 {
    let e = 0.25;
    let hx = terrain_h(x + e, z) - terrain_h(x - e, z);
    let hz = terrain_h(x, z + e) - terrain_h(x, z - e);
    Vec3::new(-hx, 2.0 * e, -hz).normalize_or(Vec3::Y)
}
// `water`: where lakes and rivers are near the start, to point a camera at
pub fn list_water() {
    let w = landmap::maps();
    println!("highest {:.0} m; rivers within 6 km, every 8th cell (x, z, level, width, fall per km)", w.top);
    for cz in (-96..96).step_by(8) {
        for cx in (-96..96).step_by(8) {
            let best = (0..64).map(|k| (cx + k % 8, cz + k / 8)).filter(|c| shape().lw_node(c.0, c.1) >> 12 & 15 != 0).max_by_key(|c| shape().lw_node(c.0, c.1) >> 16 & 255);
            if let Some(c) = best {
                let n = shape().lw_spot(c.0, c.1, shape().lw_node(c.0, c.1), c);
                if n[3] > 3.0 {
                    let (x, z) = (c.0 as f32 * LW_D + n[0], c.1 as f32 * LW_D + n[1]);
                    println!("river {x:7.0} {z:7.0} {:6.1} {:5.1} {:5.1}", n[2], n[3] * 2.0, river_at_abs(x as f64, z as f64).map_or(0.0, |r| r.fall * 1000.0));
                }
            }
        }
    }
    for cz in (-400..400).step_by(16) {
        for cx in (-400..400).step_by(16) {
            let l = shape().lw_lake(cx, cz);
            if l > 0.0 && shape().lw_cell(cx, cz) < l - 2.0 {
                println!("lake  {:7.0} {:7.0} {l:6.1}, {:.0} m deep", cx as f32 * LW_D, cz as f32 * LW_D, l - shape().lw_cell(cx, cz));
            }
        }
    }
}

