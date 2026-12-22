// What look.rs adds to the game's shaders: the ground drawn by `shade_ground` itself, without the caches the game fills first, and the figures
// that stand for people. After common.wgsl, the ground (ground_reading in main.rs) and the sky of terrain.wgsl.
struct LV { @builtin(position) pos: vec4<f32>, @location(0) rel: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32> }
@vertex
fn vs_look(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>) -> LV {
    let rel = p - g.cam_pos.xyz;
    return LV(to_clip(rel), rel, n, c);
}
@fragment
fn fs_look(in: LV) -> @location(0) vec4<f32> {
    let dist = max(length(in.rel), 1.0e-4);
    let d = in.rel / dist;
    frag_px = in.pos.xy;
    frag_z = in.pos.z;
    geo_n = normalize(in.n);
    cached_cl = 1.0;
    spom_amp = 0.0;
    return vec4<f32>(fogged(shade_ground(loc_of(in.rel), d, dist, -1.0, 1.0), dist, d), 1.0);
}
@fragment
fn fs_figure(in: LV) -> @location(0) vec4<f32> {
    let dist = max(length(in.rel), 1.0e-4);
    let n = normalize(in.n);
    let wp = world_of(in.rel);
    let sun = g.sun.xyz;
    let ndl = max(dot(n, sun), 0.0);
    var vis = 0.0;
    if (sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + n * 0.08, in.pos.xy)); }
    let col = in.c * (sun_col() * (ndl * vis) + amb(n));
    return vec4<f32>(fogged(col, dist, in.rel / dist), 1.0);
}
@group(0) @binding(197) var<uniform> look_casc: vec4<u32>;
@vertex
fn vs_figure_casc(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>) -> @builtin(position) vec4<f32> {
    return g.sm[look_casc.x] * vec4<f32>(p, 1.0);
}
