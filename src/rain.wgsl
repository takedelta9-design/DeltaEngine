// Falling rain (weather.rs): streaks in a box that goes with the camera, and where the drops hit: small rings on water and wet ground, and
// the crown that jumps up. No buffers: every drop is worked out from its number. After common.wgsl. g.wx: x rain 0..1
fn rh(n: u32) -> vec3<f32> {
    let a = hash_u(n);
    let b = hash_u(a + 17u);
    return vec3<f32>(f32(a & 65535u), f32(a >> 16u), f32(b & 65535u)) / 65535.0;
}
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;   // what stands in front
// the houses around (weather.rs): n.x of them, two rows each
struct Roofs { n: vec4<f32>, at: array<vec4<f32>, 64> }
@group(0) @binding(113) var<uniform> roofs: Roofs;
// is the place dw from the camera under the roof of a house?
fn housed(dw: vec3<f32>) -> bool {
    let y = g.cam_pos.y + dw.y;
    for (var i = 0u; i < u32(roofs.n.x); i++) {
        let a = roofs.at[2u * i];            // the camera as the house counts places, the way of its long side
        let b = roofs.at[2u * i + 1u];       // half size, eave, ridge
        let q = a.xy + vec2<f32>(dot(dw.xz, a.zw), dot(dw.xz, vec2<f32>(-a.w, a.z)));
        // a quarter of a metre over the roof: a streak is that long on each side of its middle
        if (all(abs(q) < b.xy) && y < b.w - (b.w - b.z) * abs(q.y) / b.y + 0.25) { return true; }
    }
    return false;
}
struct RV {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) c: vec4<f32>,       // light, how much of it
    @location(2) @interpolate(flat) kind: u32,
}
const NEAR_N: u32 = 7000u;
const FAR_N: u32 = 9000u;
fn rain_light(d: vec3<f32>) -> vec3<f32> {
    // a drop shows the sky upside down, and the sun through it when one looks towards it
    let s = pow(max(dot(d, g.sun.xyz), 0.0), 12.0);
    return (g.amb_sky.rgb * 0.75 + g.amb_gnd.rgb * 0.25) * 0.62 + g.sun_rad.rgb * 0.03 * s;
}
@vertex
fn vs_rain(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> RV {
    var o: RV;
    o.kind = 0u;
    o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    let far = ii >= NEAR_N;
    let many = f32(select(ii, ii - NEAR_N, far)) / f32(select(NEAR_N, FAR_N, far));
    if (many > g.wx.x) { return o; }
    let box = select(vec3<f32>(11.0, 9.0, 11.0), vec3<f32>(46.0, 30.0, 46.0), far);
    let r = rh(ii * 7u + 3u);
    let t = g.cam_pos.w;
    let gust = 0.7 + 0.6 * gust_at(g.cam_pos.xz);
    let v = vec3<f32>(1.5 * gust, -(7.0 + 2.2 * r.x), 1.0 * gust) * 1.0;
    // the fall of the whole rain is the same everywhere, so nothing jumps when the gust changes
    let way = vec3<f32>(1.4 * t, -(7.0 + 2.2 * r.x) * t, 0.95 * t);
    let dw = (fract((r.yzx * box + way - vec3<f32>(g.org.z, g.cam_pos.y, g.org.w)) / box) - 0.5) * box;      // from the camera
    if (housed(dw)) { return o; }
    let p = world_of(dw);
    // under a crown only every fourth drop comes through, dripping from leaf to leaf
    if (fract(r.z * 37.0) < 0.75 * roof(p, -normalize(v))) { return o; }
    let dist = length(dw);
    let along = v / length(v) * select(0.26, 0.42, far) * (0.7 + 0.6 * r.y);
    let side = normalize(cross(dw, along) + vec3<f32>(1.0e-5, 0.0, 0.0));
    // never thinner than a pixel: what it would lose in width it loses in strength
    let px = dist * g.cam_up.w * 2.0 / g.wx.w;
    let w = 0.0016 * (0.7 + 0.6 * r.z);
    let wide = max(w, px * 1.15);
    let q = vec2<f32>(f32((vi + 1u) / 3u & 1u), f32((0x32u >> vi) & 1u));      // two triangles: 0..1 across and along
    o.pos = g.vpt_rel * vec4<f32>(dw + along * (q.y - 0.5) + side * (wide * (q.x - 0.5)), 1.0);
    o.uv = q;
    let edge = smoothstep(0.5, 0.40, max(abs(dw.x), abs(dw.z)) / box.x) * smoothstep(0.5, 1.2, dist) * select(1.0, smoothstep(4.0, 7.0, dist), far);
    o.c = vec4<f32>(rain_light(dw / dist), edge * clamp(w / wide, 0.0, 1.0) * select(0.8, 1.0, far));
    return o;
}
// where they hit
@vertex
fn vs_splash(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> RV {
    var o: RV;
    o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    let t = g.cam_pos.w;
    let n = 60;
    let cell = vec2<i32>(floor(g.cam_pos.xz / 0.45)) + vec2<i32>(i32(ii) % n - n / 2, i32(ii) / n - n / 2);
    let k = hash_u(cell_key(cell.x, cell.y) + 41u);
    let life = 0.34;
    let ph = t / life + f32(k & 1023u) / 1023.0;
    let r = rh(k + u32(floor(ph)) * 977u);
    if (r.z > g.wx.x * 0.75) { return o; }
    let a = fract(ph);
    let xz = (vec2<f32>(cell) + r.xy) * 0.45;
    let h = terrain_h(xz);
    let on_water = above_w < 0.0;
    let y = h - min(above_w, 0.0);
    let at = vec3<f32>(xz.x, y + 0.004, xz.y);
    let dw = at - g.cam_pos.xyz;
    let dist = length(dw);
    let fade = 1.0 - smoothstep(9.0, 13.0, dist);
    if (fade <= 0.0 || g.cam_pos.y - at.y > 9.0 || housed(dw)) { return o; }
    if (fract(r.z * 53.0) < 0.75 * roof(at, normalize(vec3<f32>(-0.15, 1.0, -0.1)))) { return o; }
    let q = vec2<f32>(f32((vi % 6u + 1u) / 3u & 1u), f32((0x32u >> (vi % 6u)) & 1u));
    var wp: vec3<f32>;                   // from the camera
    if (vi < 6u) {
        // the ring, flat on the ground
        o.kind = 1u;
        let rad = select(0.035, 0.11, on_water) * (0.25 + a);
        wp = dw + vec3<f32>(q.x - 0.5, 0.0, q.y - 0.5) * 2.0 * rad;
        o.c = vec4<f32>(rain_light(dw / dist), fade * (1.0 - a) * select(0.35, 0.55, on_water));
    } else {
        // the crown: drops thrown up that fall back
        o.kind = 2u;
        let side = normalize(vec3<f32>(dw.z, 0.0, -dw.x));
        wp = dw + side * (q.x - 0.5) * 0.07 + vec3<f32>(0.0, q.y * 0.055, 0.0);
        o.c = vec4<f32>(rain_light(dw / dist) * 1.2, fade * 0.8);
        o.uv = vec2<f32>(q.x * 2.0 - 1.0, q.y);
        o.pos = g.vpt_rel * vec4<f32>(wp, 1.0);
        // the moment goes along in the light's last place: the shape needs it
        o.c.a = fade * 0.8 * (1.0 - a);
        o.uv.y = q.y + floor(a * 64.0) * 4.0;
        return o;
    }
    o.uv = q * 2.0 - 1.0;
    o.pos = g.vpt_rel * vec4<f32>(wp, 1.0);
    return o;
}
@fragment
fn fs_rain(v: RV) -> @location(0) vec4<f32> {
    var a = v.c.a;
    let sz = vec2<f32>(textureDimensions(t_dep));
    // the picture may be larger than what was drawn: w of wx is how much
    let zq = clamp(vec2<i32>(v.pos.xy * sz.y / g.wx.w), vec2<i32>(0), vec2<i32>(sz) - 1);
    if (textureLoad(t_dep, zq, 0) > v.pos.z * select(1.0, 1.002, v.kind > 0u)) { discard; }
    if (v.kind == 0u) {
        a *= smoothstep(0.0, 0.25, v.uv.y) * smoothstep(1.0, 0.55, v.uv.y) * (1.0 - abs(v.uv.x * 2.0 - 1.0) * 0.6);
    } else if (v.kind == 1u) {
        let r = length(v.uv);
        a *= smoothstep(0.62, 0.80, r) * smoothstep(1.0, 0.88, r);
    } else {
        let f = floor(v.uv.y / 4.0);
        let t = f / 64.0;
        let p = vec2<f32>(v.uv.x, v.uv.y - f * 4.0);
        var on = 0.0;
        for (var i = 0; i < 5; i++) {
            let s = f32(i) - 2.0;
            let q = vec2<f32>(s * 0.42 * t, 2.6 * t * (1.0 - t) * (1.0 - 0.13 * s * s) * 1.1);
            on = max(on, smoothstep(0.10, 0.05, length((p - q) * vec2<f32>(0.64, 1.0))));
        }
        a *= on;
    }
    if (a < 0.004) { discard; }
    return vec4<f32>(v.c.rgb, min(a, 0.9));
}
