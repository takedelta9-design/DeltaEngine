// The light on a person in the forest. This takes the place of the lamps in human.wgsl (the block between the two marks) when people are
// drawn into the world: the same sun, sky and bounce light the ground, the trees and the stones around them get, and nothing else.
// Lit and shaded by daylight.rs; the functions below have the same names and meaning as the studio's.
struct Day {
    sun: vec4<f32>,      // sunlight as radiance per unit albedo (already / pi); w: height of the ground under the person
    sky: vec4<f32>,      // sky light on an upward face; w: seconds
    gnd: vec4<f32>,      // light off the ground where the volume ends; w: how strong bounce light is
    cam: vec4<f32>,      // the camera; w: 0 = the volume holds nothing yet, else 1 + a number that changes every frame
    reach: vec4<f32>,    // what water and soil have left (soak.rs): height of the soles, 1 / height; of the body, then of the clothes
    soil: vec4<f32>,     // colour, how wet it is
    band: array<vec4<f32>, 16>,  // from the soles to the crown: wet skin, wet clothes, mud, wet hair
    rt: vec4<f32>,               // x: 1 = RT GI active, y: P_RT_GI gain
}
@group(0) @binding(4) var<uniform> day: Day;
@group(0) @binding(5) var gi_up: texture_3d<f32>;       // light coming up from the ground (gi.wgsl)
@group(0) @binding(6) var gi_down: texture_3d<f32>;     // and down from the crowns and the open sky
@group(0) @binding(7) var gi_s: sampler;
@group(0) @binding(8) var land_t: texture_2d<f32>;      // sunlight hills (x) and clouds (y) leave (landlight.wgsl)

const LAMPS: i32 = 1;            // only the sun is a lamp
const FAR_SKIN: f32 = 1.0;
const SKY_HAIR: f32 = 0.34;
const SCALP: f32 = 0.22;
const IRIS: f32 = 0.58;
const EYE_SKY: f32 = 1.7;        // the sky an eye shows is its bright parts, not its mean
const BLOCKS_SEEN: bool = false; // the blocks of the creator's room are not here

fn tick() -> f32 { return max(day.cam.w - 1.0, 0.0) * 1.37; }
fn soaked(b: vec3<f32>, worn: bool) -> vec4<f32> {
    let r = select(day.reach.xy, day.reach.zw, worn);
    // no line of water is straight: cloth draws it up, drops run down
    let h = (b.y - r.x) * r.y + (n3(b * 8.0) - 0.5) * 0.045 + (n3(b * vec3<f32>(46.0, 13.0, 46.0)) - 0.5) * 0.030;
    let x = clamp(h * 16.0 - 0.5, 0.0, 14.999);
    let i = u32(x);
    return mix(day.band[i], day.band[i + 1u], fract(x));
}
// f: 0 at the roots, 1 at the tips
fn soaked_hair(f: f32) -> f32 { return mix(day.band[15].w, day.band[11].w, f * f); }
fn soil() -> vec4<f32> { return day.soil; }
fn light_of(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
struct Around { up: vec3<f32>, down: vec3<f32> }
// as gi_at in common.wgsl: the lookup leans out along the normal, so a surface sees the light in front of it
fn around(p: vec3<f32>, n: vec3<f32>) -> Around {
    if (day.cam.w < 0.5) { return Around(day.gnd.rgb, day.sky.rgb); }
    let q = abs(p.xz - day.cam.xz);
    let hy = max(p.y - day.sun.w, 0.1) + 0.3;
    let w = (1.0 - smoothstep(105.0, 165.0, max(q.x, q.y))) * (1.0 - smoothstep(34.0, 39.0, hy));
    let rt_on = day.rt.x > 0.5;
    let rt_p = clamp(day.rt.y, 0.0, 1.5);
    let w_use = select(w, w * min(rt_p, 1.0), rt_on);
    if (w_use <= 0.0) { return Around(day.gnd.rgb, day.sky.rgb); }
    let a = vec3<f32>(p.x + n.x * 2.0, hy + n.y * 1.5, p.z + n.z * 2.0) * vec3<f32>(1.0 / 384.0, 1.0 / 40.0, 1.0 / 384.0);
    let u = textureSampleLevel(gi_up, gi_s, a, 0.0).rgb;
    let d = textureSampleLevel(gi_down, gi_s, a, 0.0);
    let gain = select(day.gnd.w, day.gnd.w * max(rt_p, 1.0), rt_on);
    let da = clamp(d.a, 0.0, 1.0);
    var down: vec3<f32>;
    if (rt_on) {
        let rt_sky = d.rgb * max(rt_p, 1.0);
        let floor_max = day.sky.rgb * 0.25;
        down = rt_sky;
        if (da > 1e-5 && any(rt_sky < floor_max)) {
            down = max(rt_sky, floor_max * pow(da, 0.72));
        }
    } else {
        var da_p = 0.0;
        if (da > 1e-5) { da_p = pow(da, 0.65); }
        down = day.sky.rgb * da_p + d.rgb * day.gnd.w;
    }
    return Around(mix(day.gnd.rgb, u * gain, w_use), mix(day.sky.rgb, down, w_use));
}
fn key_vis(p: vec3<f32>) -> f32 {
    let q = p.xz - floor(day.cam.xz);
    if (max(abs(q.x), abs(q.y)) >= 254.0) { return 1.0; }
    let l = textureSampleLevel(land_t, gi_s, q * (1.0 / 512.0) + 0.5, 0.0).xy;
    return l.x * l.y;
}
// sunlight before anything close by is in its way, as irradiance
fn key_c(p: vec3<f32>) -> vec3<f32> {
    return day.sun.rgb * (3.14159265 * key_vis(p));
}
// everything that is not the sun, as radiance per unit albedo
fn air_at(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let a = around(p, n);
    let hy = max(p.y - day.sun.w, 0.0);
    // close to the ground, what faces down sees ground in its own shade, and grass stands around the ankles
    let near = 1.0 - (0.55 * (0.5 - 0.5 * n.y) + 0.18) * exp2(-hy * (1.44269504 / 0.22));
    return mix(a.up, a.down, 0.5 + 0.5 * n.y) * near;
}
fn soft(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return air_at(p, n); }
fn wet_soft(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return air_at(p, n) * 0.9; }
fn edge(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
// A pale edge where somebody turns away from the eye, so that they stand off the ground seen from above; strongest at night, when
// nothing else parts them from it. sky: the light from straight up; n: the surface; v: towards the eye; h: how high the sun stands
fn people_rim(sky: vec3<f32>, n: vec3<f32>, v: vec3<f32>, h: f32) -> vec3<f32> {
    let e = 1.0 - max(dot(n, v), 0.0);
    let grey = vec3<f32>(dot(sky, vec3<f32>(0.3, 0.6, 0.1)));
    return mix(sky, grey, 0.6) * (e * e * e * smoothstep(-0.4, 0.5, n.y + 0.25) * mix(1.4, 0.35, smoothstep(-0.05, 0.25, h)));
}
fn far_rim(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> { return people_rim(around(p, vec3<f32>(0.0, 1.0, 0.0)).down, n, v, u.key.y); }
fn behind(p: vec3<f32>, n: vec3<f32>, w: vec3<f32>, a: f32) -> vec3<f32> { return vec3<f32>(0.0); }
fn mirror_dim(l: f32) -> f32 { return 1.0; }
// What a shiny thing sees: ground below, then the line of the trees, then sky. How high the trees stand comes from the light volume: under
// dense crowns an eye mirrors leaves with gaps between them, in a clearing the open sky over a far edge of forest. rough: 0 a mirror, 1
// hardly any shape left
fn mirror(p: vec3<f32>, d: vec3<f32>, rough: f32) -> vec3<f32> {
    let a = around(p, d);
    // the ground darkens towards the feet: there it is her own shade
    let below = a.up * mix(1.0, 0.45, 1.0 - smoothstep(-0.95, -0.35, d.y));
    if (d.y < -0.21 - 0.6 * rough) { return below; }
    let sky_l = light_of(day.sky.rgb);
    let open = clamp(light_of(a.down) / max(sky_l, 1e-5), 0.0, 1.0);
    // the same light as day.sky when all of it is added up: dimmer and bluer overhead, bright and pale near the horizon and round the sun
    var sun_lobe = vec3<f32>(0.0);
    if (u.key.y > -0.01) {
        let s = max(dot(d, u.key.xyz), 0.0);
        let s2 = s * s;
        let s4 = s2 * s2;
        let s8 = s4 * s4;
        if (s8 > 1.0e-4) {
            let s16 = s8 * s8;
            let s32 = s16 * s16;
            let s64 = s32 * s32;
            let s90 = s64 * s16 * s8 * s2;
            sun_lobe = day.sun.rgb * ((0.16 * s8 + 0.45 * s90 * (1.0 - rough)) * key_vis(p));
        }
    }
    let up = clamp(d.y, 0.0, 1.0);
    let pale = mix(day.sky.rgb, vec3<f32>(sky_l) * vec3<f32>(1.04, 1.0, 0.94), 0.55 * (1.0 - up) * (1.0 - up));
    let sky = pale * mix(2.1, 0.72, sqrt(up)) + sun_lobe;
    let leaf = a.down * vec3<f32>(0.34, 0.40, 0.22) + a.up * vec3<f32>(0.10, 0.12, 0.06);
    let t = n3(d * 7.0 + 3.0) * 0.5 + n3(d * 19.0 + 11.0) * 0.3 + n3(d * 47.0) * 0.2;
    let top = mix(1.05, 0.10, sqrt(open)) + (t - 0.5) * 0.34;                  // how high the trees reach this way
    let soft_by = 0.035 + 0.55 * rough;
    let gaps = smoothstep(0.60, 0.74, t + 0.30 * open) * (0.25 + 0.6 * open);  // sky between the leaves
    let seen_sky = max(smoothstep(top - soft_by, top + soft_by, d.y), mix(gaps, 0.5 * open, smoothstep(0.15, 0.6, rough)) * smoothstep(0.0, 0.25, d.y));
    // trunks: dark strokes that stand on the horizon
    var trunk = 0.0;
    if (open < 1.0 && rough < 0.4 && d.y < 0.5 && d.y > -0.1) {
        let an = atan2(d.z, d.x);
        trunk = smoothstep(0.60, 0.72, n3(vec3<f32>(an * 9.0, 1.5, 4.0))) * (1.0 - smoothstep(0.15, 0.5, d.y)) * (1.0 - open) * (1.0 - smoothstep(0.05, 0.4, rough));
    }
    let above = mix(leaf * (1.0 - 0.7 * trunk), sky, seen_sky);
    return mix(below, above, smoothstep(-0.16 - 0.6 * rough, 0.10 + 0.6 * rough, d.y + (t - 0.5) * 0.10));
}
fn lamp_dir(i: i32) -> vec3<f32> { return u.key.xyz; }
fn lamp_col(i: i32, p: vec3<f32>) -> vec3<f32> { return key_c(p); }
// things that are carried, and the mannequin
fn stage_light(p: vec3<f32>, n: vec3<f32>, l: f32, open: f32) -> vec3<f32> {
    return key_c(p) * (max(dot(n, u.key.xyz), 0.0) * l * 0.31830989) + air_at(p, n) * open;
}
