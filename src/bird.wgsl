// A bird (birds.rs): points hung on bones, feathers cut out of one sheet. After common.wgsl.
@group(0) @binding(230) var<storage, read> bbone: array<vec4<f32>>;      // per bone: turn, way
@group(0) @binding(231) var<storage, read> binst: array<vec4<f32>>;      // first bone, size, feathers raised, height of the ground; place of the body
@group(0) @binding(232) var balb: texture_2d<f32>;
@group(0) @binding(233) var bnrm: texture_2d<f32>;                       // normal, roughness, shimmer
@group(0) @binding(234) var bsmp: sampler;
@group(0) @binding(235) var<uniform> bown: array<vec4<f32>, 2>;          // the colour of the shimmer, seen straight and along
struct BIn {
    @location(0) pos: vec3<f32>,
    @location(1) nor: vec4<f32>,     // w: how much light passes through
    @location(2) tan: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tint: vec4<f32>,    // a: how far it rises with the feathers
    @location(5) b: vec4<u32>,
    @location(6) w: vec4<f32>,
}
struct BV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) t: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) @interpolate(flat) gy: f32,
}
// a bird on the sea goes up and down with it (tess.wgsl moves the water the same way)
fn afloat(b: vec4<f32>) -> vec3<f32> {
    if (b.w <= 0.0) { return vec3<f32>(0.0); }
    return sea_shift(b.xz - g.org.xy, vec3<f32>(b.w * pv(P_WAVES) * sea_gust(b.xz)), 0.35);
}
// a bird on a branch goes with it when the wind moves the tree
fn aloft(ii: u32) -> vec3<f32> {
    let a = binst[ii * 4u + 2u];           // the foot of the tree, how firmly it sits
    let b = binst[ii * 4u + 3u];           // from there to the branch, height of the middle of the crown
    if (a.w <= 0.0) { return vec3<f32>(0.0); }
    return tree_wind(b.xyz, a.xz, vec3<f32>(0.0), 0.0, false, length(g.cam_pos.xyz - (a.xyz + vec3<f32>(0.0, b.w, 0.0)))) * a.w;
}
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
@vertex
fn vs_bird(v: BIn, @builtin(instance_index) ii: u32) -> BV {
    let a = binst[ii * 4u];
    let first = u32(a.x + 0.5);
    let p = (v.pos + v.nor.xyz * (v.tint.a * 0.05 * a.z)) * a.y;
    var wp = vec3<f32>(0.0);
    var n = vec3<f32>(0.0);
    var t = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let s = v.w[k];
        if (s <= 0.0) { continue; }
        let i = (first + v.b[k]) * 2u;
        let q = bbone[i];
        wp += s * (turned(q, p) + bbone[i + 1u].xyz);
        n += s * turned(q, v.nor.xyz);
        t += s * turned(q, v.tan.xyz);
    }
    wp += afloat(binst[ii * 4u + 1u]) + aloft(ii);          // (the bones are placed from the camera)
    var o: BV;
    o.wp = wp;
    o.pos = to_clip(wp);
    o.n = n;
    o.t = vec4<f32>(t, v.tan.w);
    o.uv = v.uv;
    o.tint = vec4<f32>(v.tint.rgb * (255.0 / 128.0), v.nor.w);
    o.gy = a.w;
    return o;
}
// where each of its pixels was a frame ago (taa.wgsl): the bones of the frame before lie behind those of this one
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;
struct BT { @builtin(position) pos: vec4<f32>, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) uv: vec2<f32> }
@vertex
fn vs_trail(v: BIn, @builtin(instance_index) ii: u32) -> BT {
    let a = binst[ii * 4u];
    let first = u32(a.x + 0.5);
    let p = (v.pos + v.nor.xyz * (v.tint.a * 0.05 * a.z)) * a.y;
    var now = vec3<f32>(0.0);
    var was = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        let s = v.w[k];
        if (s <= 0.0) { continue; }
        let i = (first + v.b[k]) * 2u;
        let j = i + arrayLength(&bbone) / 2u;
        now += s * (turned(bbone[i], p) + bbone[i + 1u].xyz);
        was += s * (turned(bbone[j], p) + bbone[j + 1u].xyz);
    }
    let up = afloat(binst[ii * 4u + 1u]) + aloft(ii);
    now += up;
    was += up;
    var o: BT;
    o.pos = to_clip(now);
    o.a = (g.vpt_rel * vec4<f32>(now, 1.0)).xyw;
    o.b = (g.prev_rel * vec4<f32>(was, 1.0)).xyw;
    o.uv = v.uv;
    return o;
}
@fragment
fn fs_trail(v: BT) -> @location(0) vec4<f32> {
    let cut = textureSample(balb, bsmp, v.uv).a;
    var z = 1.0;
    for (var i = 0; i < 4; i++) { z = min(z, textureLoad(t_dep, vec2<i32>(v.pos.xy), i)); }
    if (cut < 0.35 || z > v.pos.z * 1.004 || v.a.z < 0.02 || v.b.z < 0.02) { discard; }
    return vec4<f32>((v.b.xy / v.b.z - v.a.xy / v.a.z) * vec2<f32>(0.5, -0.5), 0.0, 1.0);
}
struct BO { @location(0) color: vec4<f32> }
@fragment
fn fs_bird(in: BV) -> BO {
    let tx = textureSample(balb, bsmp, in.uv);
    let nm = textureSample(bnrm, bsmp, in.uv);
    let a = clamp((tx.a - 0.5) / max(fwidth(tx.a), 1.0e-4) + 0.5, 0.0, 1.0);
    if (a < 0.02) { discard; }
    let dw = in.wp;
    let wp = world_of(in.wp);
    let dist = length(dw);
    let d = dw / dist;
    let n0 = normalize(in.n);
    let t = normalize(in.t.xyz - n0 * dot(n0, in.t.xyz) + vec3<f32>(1.0e-6, 0.0, 0.0));
    let b = cross(n0, t) * sign(in.t.w);
    let m = nm.xy * 2.0 - 1.0;
    let n = normalize(t * m.x + b * m.y + n0 * sqrt(max(1.0 - dot(m, m), 0.05)));
    let rough = clamp(nm.z, 0.12, 1.0);
    let sun = g.sun.xyz;
    let to_eye = -d;
    let nv = max(dot(n, to_eye), 0.02);
    let alb = tx.rgb * in.tint.rgb;
    let sv = shadow_k(sun_vis(wp + n0 * 0.02 + sun * 0.03, in.pos.xy)) * cloud_shadow_far(wp);
    let gi = gi_at(wp, wp.y - in.gy, n);
    let nl = dot(n, sun);
    // feathers are soft: light creeps a little round them, and through the thin ones
    let front = max((nl + 0.18) / 1.18, 0.0);
    let back = max(-nl, 0.0) * in.tint.a;
    let h = normalize(sun + to_eye);
    let nh = max(dot(n, h), 0.0);
    let r2 = rough * rough * rough * rough;
    let dd = nh * nh * (r2 - 1.0) + 1.0;
    let spec = r2 / (3.1416 * dd * dd) * 0.25 / max(mix(nv, 1.0, rough) * mix(max(nl, 0.0), 1.0, rough), 0.08);
    let fr = 0.04 + 0.5 * pow(1.0 - nv, 5.0) * (1.0 - rough * 0.8);
    let shim = mix(bown[1].rgb, bown[0].rgb, nv) * nm.a;
    let amb = amb_of(gi, n);
    var col = alb * (sun_col() * ((front + back * 0.8) * sv) + amb * 1.08)
        + (sun_col() * (3.1416 * spec * max(nl, 0.0) * sv)) * (vec3<f32>(fr) + shim * 4.0)
        + mix(gi.up, gi.down, clamp(0.5 + 0.5 * reflect(d, n).y, 0.0, 1.0)) * (vec3<f32>(fr * 0.5) + shim * 1.3);
    col = fogged(col, dist, d);
    var o: BO;
    o.color = vec4<f32>(col, a);
    return o;
}
