// ---- SHORE READ
// Reading the surf around the camera (shore.rs, shore.wgsl): a square of 128 m in which the water at the shore is worked out as water, with
// the beach and the stones on it as its bed. After searead.wgsl, whose waves go on outside the square.
@group(0) @binding(168) var shore_a: texture_2d<f32>;      // height of the surface, depth of the water, foam, wetness of the sand (over water 1 + the air beaten into it)
@group(0) @binding(169) var<uniform> shore_u: ShoreU;
@group(0) @binding(176) var shore_b: texture_2d<f32>;      // how fast it runs (x, z), how far the foam's pattern has been carried (x, z)
@group(0) @binding(177) var caust_t: texture_2d_array<f32>; // the light the waves gather on a flat bed, for four depths
@group(0) @binding(178) var under_c: texture_2d<f32>;      // the debris that stands in the sea, as if there were no water
@group(0) @binding(179) var under_d: texture_depth_2d;
struct ShoreU { c: vec4<f32>, prev: vec4<f32>, p: vec4<f32>, q: vec4<f32> }      // c: centre, half width, cell; p: time step, moment, 1 = running, 1 = debris is there; q: length of the frame, its number
struct Shore { k: f32, y: f32, h: f32, foam: f32, wet: f32, air: f32 }
// how much of a place the square answers for: 1 inside, 0 outside
fn shore_in(p: vec2<f32>) -> f32 {
    if (shore_u.p.z <= 0.0 || shore_u.c.z <= 0.0) { return 0.0; }
    let a = abs(p - shore_u.c.xy);
    return shore_u.p.z * (1.0 - smoothstep(0.76, 0.96, max(a.x, a.y) / shore_u.c.z));
}
fn shore_uv(p: vec2<f32>) -> vec2<f32> {
    let w = shore_u.c.w * 512.0;
    let inv_w = 1.0 / w;
    return (p - floor(shore_u.c.xy * inv_w) * w) * inv_w;
}
// through a smooth curve and not from point to point: the cells are 25 cm wide and would show in a mirror
var<private> shore_p: vec2<f32> = vec2<f32>(1.0e9);        // the place read last, and what was there
var<private> shore_s: vec4<f32>;
fn shore_smooth(p: vec2<f32>) -> vec4<f32> {
    if (all(p == shore_p)) { return shore_s; }
    shore_p = p;
    let q = shore_uv(p) * 512.0 - 0.5;
    let i = floor(q);
    let f = q - i;
    let omf = 1.0 - f;
    let g0 = omf * omf * omf * (1.0 / 6.0);
    let g1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) * (1.0 / 6.0);
    let g3 = f * f * f * (1.0 / 6.0);
    let g2 = 1.0 - g0 - g1 - g3;
    let a = (i - 0.5 + g1 / (g0 + g1)) * (1.0 / 512.0);
    let b = (i + 1.5 + g3 / (g2 + g3)) * (1.0 / 512.0);
    let w = g0 + g1;
    shore_s = (textureSampleLevel(shore_a, sea_smp, a, 0.0) * w.x + textureSampleLevel(shore_a, sea_smp, vec2<f32>(b.x, a.y), 0.0) * (1.0 - w.x)) * w.y
         + (textureSampleLevel(shore_a, sea_smp, vec2<f32>(a.x, b.y), 0.0) * w.x + textureSampleLevel(shore_a, sea_smp, b, 0.0) * (1.0 - w.x)) * (1.0 - w.y);
    return shore_s;
}
// the slope of that same curve
fn shore_grad(p: vec2<f32>) -> vec2<f32> {
    let q = shore_uv(p) * 512.0 - 0.5;
    let i = floor(q);
    let f = q - i;
    let omf = 1.0 - f;
    let g0 = omf * omf * omf * (1.0 / 6.0);
    let g1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) * (1.0 / 6.0);
    let g3 = f * f * f * (1.0 / 6.0);
    let w = g0 + g1;
    let a = (i - 0.5 + g1 / w) * (1.0 / 512.0);
    let b = (i + 1.5 + g3 / (1.0 - w)) * (1.0 / 512.0);
    let dw = 0.5 + f - f * f;                                   // the weights' own slope, in pairs again
    let da = (i - 0.5 + (2.0 * f - 1.5 * f * f) / dw) * (1.0 / 512.0);
    let db = (i + 1.5 + 0.5 * f * f / dw) * (1.0 / 512.0);
    let gx = (textureSampleLevel(shore_a, sea_smp, vec2<f32>(db.x, a.y), 0.0).x - textureSampleLevel(shore_a, sea_smp, vec2<f32>(da.x, a.y), 0.0).x) * w.y
           + (textureSampleLevel(shore_a, sea_smp, vec2<f32>(db.x, b.y), 0.0).x - textureSampleLevel(shore_a, sea_smp, vec2<f32>(da.x, b.y), 0.0).x) * (1.0 - w.y);
    let gy = (textureSampleLevel(shore_a, sea_smp, vec2<f32>(a.x, db.y), 0.0).x - textureSampleLevel(shore_a, sea_smp, vec2<f32>(a.x, da.y), 0.0).x) * w.x
           + (textureSampleLevel(shore_a, sea_smp, vec2<f32>(b.x, db.y), 0.0).x - textureSampleLevel(shore_a, sea_smp, vec2<f32>(b.x, da.y), 0.0).x) * (1.0 - w.x);
    return vec2<f32>(gx * dw.x, gy * dw.y) / shore_u.c.w;
}
fn shore_at(p: vec2<f32>) -> Shore {
    let k = shore_in(p);
    if (k <= 0.0) { return Shore(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); }
    let s = shore_smooth(p);
    return Shore(k, s.x, max(s.y, 0.0), clamp(s.z, 0.0, 1.0), clamp(s.w, 0.0, 1.0), clamp(s.w - 1.0, 0.0, 1.0));
}
// The long waves of the open sea are part of the surf's own water where the bed is near: how much of them is left for those who add them
// to it (the mesh, the slopes in ground.wgsl). sh_drive in shore.wgsl takes the rest
fn sea_hand(p: vec2<f32>, depth: f32) -> f32 {
    if (depth >= 3.2) { return 1.0; }
    return 1.0 - shore_in(p) * (1.0 - smoothstep(2.2, 3.2, depth));
}
// the height of the sea at a place, h: the height of its bed or of the sand
fn sea_level(p: vec2<f32>, h: f32) -> f32 {
    let k = shore_in(p);
    var y = 0.0;
    if (k < 1.0) { y = sea_rise(p, h); }
    if (k > 0.0) {
        let s = shore_smooth(p);
        // broken water stands in lumps
        y = mix(y, s.x + clamp(s.w - 1.0, 0.0, 1.0) * clamp(s.y, 0.0, 0.5) * 0.30 * (vnoise(p * 2.6 + vec2<f32>(g.cam_pos.w * 1.1, 4.0)) + 0.6 * vnoise(p * 6.1 - vec2<f32>(3.0, g.cam_pos.w * 1.7)) - 0.75), k);
    }
    return y;
}
fn shore_flow(p: vec2<f32>) -> vec4<f32> { return textureSampleLevel(shore_b, sea_smp, shore_uv(p), 0.0); }
// the net of light on the bed, 1 on average. Two readings, turned against each other, hide that the pattern repeats; red and blue are
// bent by a little more and less (4 fetches across the two bracketing depth slices)
fn caustic(q: vec2<f32>, depth: f32, fp: f32) -> vec3<f32> {
    let k = smoothstep(0.02, 0.30, depth) * (1.0 - smoothstep(5.0, 10.0, depth)) * (1.0 - smoothstep(0.05, 0.28, fp));
    if (k <= 0.0) { return vec3<f32>(1.0); }
    let a = q * (1.0 / SEA_L.z) + fract(g.org.xy * (1.0 / SEA_L.z));          // (q from g.org)
    let b = vec2<f32>(q.x * 0.788 + q.y * 0.616, -q.x * 0.616 + q.y * 0.788) * (1.0 / (SEA_L.z * 1.31)) + vec2<f32>(0.37, 0.11);
    let l = clamp(log2(max(depth, 0.1) * (1.0 / 0.35)), 0.0, 2.9);
    let z0 = i32(floor(l));
    let z1 = min(z0 + 1, 3);
    let fl = l - f32(z0);
    let u0 = textureSampleLevel(caust_t, sea_smp, a, z0, 0.0).r;
    let u1 = textureSampleLevel(caust_t, sea_smp, a, z1, 0.0).r;
    let v0 = textureSampleLevel(caust_t, sea_smp, b, z0, 0.0).r;
    let v1 = textureSampleLevel(caust_t, sea_smp, b, z1, 0.0).r;
    let wr = clamp(fl - 0.16, 0.0, 1.0);
    let wb = clamp(fl + 0.16, 0.0, 1.0);
    let c = vec3<f32>(
        sqrt(max(mix(u0, u1, wr) * mix(v0, v1, wr), 0.0)),
        sqrt(max(mix(u0, u1, fl) * mix(v0, v1, fl), 0.0)),
        sqrt(max(mix(u0, u1, wb) * mix(v0, v1, wb), 0.0)),
    ) * 1.12;
    return mix(vec3<f32>(1.0), c, k);
}
// what stands in the water in the direction of a pixel: colour, and how far it is from the eye (0: nothing)
fn shore_under(px: vec2<f32>) -> vec4<f32> {
    if (shore_u.p.w < 0.5) { return vec4<f32>(0.0); }
    let n = vec2<f32>(textureDimensions(under_d));
    let q = vec2<i32>(clamp(px, vec2<f32>(0.0), max(n - 1.0, vec2<f32>(0.0))));
    let z = textureLoad(under_d, q, 0);
    if (z <= 0.0) { return vec4<f32>(0.0); }
    return vec4<f32>(textureLoad(under_c, q, 0).rgb, z);
}
// the sun on the bed, past the stones and the stems close by. p: from the camera
fn shore_sun(p: vec3<f32>) -> f32 { return shadow_k(near_sun(p)); }
