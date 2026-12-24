// What somebody holds in their hand (inhand.rs). Comes after human.wgsl in the same module, so it has the studio's lamps and shadow.
struct HV {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) @interpolate(flat) made: f32,
}
@vertex
fn vs_held(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) col: vec3<f32>, @location(3) made: f32) -> HV {
    return HV(u.vp * vec4<f32>(p, 1.0), p, n, col, made);
}
@vertex
fn vs_held_sun(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.sun * vec4<f32>(p - n * 0.0015, 1.0);
}
// Cloth is as thin one way round as the other, so it is moved away from the lamp, not along its normal: it would shade itself in blotches
@vertex
fn vs_cloth_sun(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.sun * vec4<f32>(p - u.key.xyz * 0.007, 1.0);
}
// what a thing shines like: cotton, linen, silk, denim, wool, leather (npc_imp.wgsl has the same numbers for people seen from far)
const CLOTH_TURN: array<f32, 6> = array<f32, 6>(0.15, 0.12, 0.05, 0.08, 0.32, 0.0);
const CLOTH_FUZZ: array<f32, 6> = array<f32, 6>(0.26, 0.20, 0.44, 0.14, 0.64, 0.035);
const CLOTH_ROUGH: array<f32, 6> = array<f32, 6>(0.56, 0.62, 0.25, 0.51, 0.71, 0.29);
const CLOTH_SPEC: array<f32, 6> = array<f32, 6>(0.42, 0.35, 1.0, 0.52, 0.26, 1.14);
@fragment
fn fs_held(v: HV) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let to_eye = u.eye.xyz - v.p;
    let dist = length(to_eye);
    let w = to_eye / max(dist, 1.0e-6);
    var n = normalize(v.n);
    if (dot(n, w) < 0.0) { n = -n; }
    let m = min(u32(max(v.made, 0.0)), 5u);
    let l = lit(v.p, n, v.clip.xy);
    let key = key_c(v.p);
    let turn = CLOTH_TURN[m];
    var e = key * max(dot(n, u.key.xyz) * (1.0 - turn) + turn, 0.0) * (l * (0.31830989 / (1.0 + turn)));
    let soft_val = soft(v.p, n);
    e += soft_val;
    let omnv = max(1.0 - max(dot(n, w), 0.0), 0.0);
    var sh = v.col * (omnv * omnv * omnv * omnv) * CLOTH_FUZZ[m] * ((key * l * clamp(dot(n, u.key.xyz) * 0.5 + 0.5, 0.0, 1.0) + edge(v.p, n)) * 0.31830989 + soft_val);
    if (l > 0.001) {
        sh += ggx(n, w, u.key.xyz, CLOTH_ROUGH[m], 0.04) * key * l * CLOTH_SPEC[m];
    }
    var o: Out;
    o.shine = vec4<f32>(sh + e * v.col + far_rim(v.p, n, w), 1.0);
    o.glow = vec4<f32>(0.0);
    o.alb = vec4<f32>(0.0, 0.0, 0.0, dist);
    return o;
}
