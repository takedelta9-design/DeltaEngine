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
    if (in.c.x > 0.5) {
        // a river: the sky in it, a little uneven, dark where one looks down into it
        let p = loc_of(in.rel).xz;
        let far = 1.0 / (1.0 + dist * 0.03);
        let n = normalize(vec3<f32>((vnoise(p * 0.7) - 0.5) * 0.10 * far, 1.0, (vnoise(p * 0.7 + 9.0) - 0.5) * 0.10 * far));
        let r = reflect(d, n);
        let fr = 0.02 + 0.98 * pow(1.0 - max(-dot(d, n), 0.0), 5.0);
        return vec4<f32>(fogged(mix(vec3<f32>(0.020, 0.030, 0.026) * (sun_col() * max(g.sun.y, 0.0) + amb(n)), sky_air(normalize(vec3<f32>(r.x, max(r.y, 0.02), r.z)), 3), fr), dist, d), 1.0);
    }
    return vec4<f32>(fogged(shade_ground(loc_of(in.rel), d, dist, -1.0, 1.0), dist, d), 1.0);
}
// A pale edge where somebody turns away from the eye, so that they stand off the ground seen from above; strongest at night, when
// nothing else parts them from it. sky: the light from straight up; n: the surface; v: towards the eye; h: how high the sun stands
fn people_rim(sky: vec3<f32>, n: vec3<f32>, v: vec3<f32>, h: f32) -> vec3<f32> {
    let e = 1.0 - max(dot(n, v), 0.0);
    let grey = vec3<f32>(dot(sky, vec3<f32>(0.3, 0.6, 0.1)));
    return mix(sky, grey, 0.6) * (e * e * e * smoothstep(-0.4, 0.5, n.y + 0.25) * mix(1.4, 0.35, smoothstep(-0.05, 0.25, h)));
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
    return vec4<f32>(fogged(col + people_rim(amb(vec3<f32>(0.0, 1.0, 0.0)), n, -in.rel / dist, sun.y), dist, in.rel / dist), 1.0);
}
@group(0) @binding(197) var<uniform> look_casc: vec4<u32>;
@vertex
fn vs_figure_casc(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec3<f32>) -> @builtin(position) vec4<f32> {
    return g.sm[look_casc.x] * vec4<f32>(p, 1.0);
}
