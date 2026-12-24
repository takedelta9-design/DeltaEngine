// Garments cut from real patterns (cuts.rs). Comes after human.wgsl and cloth.wgsl in the same module: the same lamps, wet and mud.
struct Fabric { relief: u32, colour: u32, dye_r: f32, dye_g: f32, dye_b: f32, rough: f32, metal: f32, rx: f32, ry: f32, cx: f32, cy: f32, kind: f32 }
@group(3) @binding(2) var<storage, read> fabrics: array<Fabric>;
@group(3) @binding(3) var fabric_tiles: texture_2d_array<f32>;
@group(3) @binding(4) var fabric_s: sampler;
struct RV {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) b: vec3<f32>,   // the point on this person as they stand: wet and mud are fixed to that
    @location(3) uv: vec2<f32>,  // in the pattern, metres
    @location(4) deep: f32,      // how much light its folds and seams keep off
    @location(5) @interpolate(flat) fabric: u32,
}
@vertex
fn vs_ready(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) b: vec3<f32>, @location(3) t: vec4<f32>) -> RV {
    return RV(u.vp * vec4<f32>(p, 1.0), p, n, b, t.xy, t.z, u32(t.w + 0.5));
}
@vertex
fn vs_ready_sun(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.sun * vec4<f32>(p - n * 0.0015, 1.0);
}
// woven, jersey, denim, leather, satin, wool, rib, lace, silk, hosiery, brushed knit, washed twill: which of the cloths of cloth.wgsl it feels like
const FEELS: array<u32, 12> = array<u32, 12>(0u, 0u, 3u, 5u, 2u, 4u, 4u, 0u, 2u, 0u, 4u, 3u);
fn linear3(c: vec3<f32>) -> vec3<f32> { return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c < vec3<f32>(0.04045)); }
@fragment
fn fs_ready(v: RV, @builtin(front_facing) front: bool) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let f = fabrics[v.fabric];
    let px = dpdx(v.p); let py = dpdy(v.p);
    let ux = dpdx(v.uv); let uy = dpdy(v.uv);
    let foot = max(length(dpdx(v.b)), length(dpdy(v.b)));
    let to_eye = u.eye.xyz - v.p;
    let dist = length(to_eye);
    let w = to_eye / max(dist, 1.0e-6);
    var n = normalize(v.n);
    let inside = dot(n, w) < 0.0 && dot(cross(px, py), w) * dot(cross(px, py), n) < 0.0;
    if (inside) { n = -n; }
    var alb = vec3<f32>(f.dye_r, f.dye_g, f.dye_b);
    var nb = n;
    let rel = vec2<f32>(f.rx, f.ry);
    let col = vec2<f32>(f.cx, f.cy);
    let k = max(f.relief, 1u) - 1u;
    let kc = max(f.colour, 1u) - 1u;
    let weave_t = textureSampleGrad(fabric_tiles, fabric_s, v.uv * rel, k, ux * rel, uy * rel);
    let print_t = textureSampleGrad(fabric_tiles, fabric_s, v.uv * col, kc, ux * col, uy * col);
    if (f.relief > 0u) {
        alb *= linear3(weave_t.bbb);
        // which way the pattern runs on the cloth, out of how it lies in the picture
        let r1 = cross(py, n); let r2 = cross(n, px);
        let t = r1 * ux.x + r2 * uy.x;
        let b = r1 * ux.y + r2 * uy.y;
        let s = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1.0e-30));
        let m = weave_t.xy * 2.0 - 1.0;
        nb = normalize(n * sqrt(max(1.0 - dot(m, m), 0.04)) + (t * m.x + b * m.y) * s);
    }
    if (f.colour > 0u) { alb *= linear3(print_t.rgb); }
    let material = FEELS[min(u32(f.kind + 0.5), 11u)];
    let metal = f.metal;
    if (inside) { alb *= 0.45; }
    let sk = soaked(v.b, true);
    let drinks = CLOTH_DRINKS[material] * (1.0 - metal);
    let wet = sk.y * drinks;
    alb = mix(alb, alb * (0.20 + 0.36 * alb), smoothstep(0.0, 0.75, wet));
    let cake = caked(sk.z, v.b, foot) * (1.0 - 0.6 * metal);
    var earth = vec4<f32>(0.0);
    if (cake > 0.001) {
        earth = soil();
        alb = mix(alb, earth.rgb * (0.60 + 0.80 * n3(v.b * 61.0)) * mix(1.25, 0.60, earth.w), cake);
    }
    let l = lit(v.p, n, v.clip.xy);
    let nl = dot(nb, u.key.xyz);
    let key = key_c(v.p);
    let turn = CLOTH_TURN[material] * (1.0 - metal);
    let open = 1.0 - 0.76 * clamp(v.deep, 0.0, 1.0);
    let sky = soft(v.p, nb);
    let e = key * max(nl * (1.0 - turn) + turn, 0.0) * (l * (0.31830989 / (1.0 + turn)) * mix(1.0, open, 0.35)) + sky * open;
    let nv = max(dot(nb, w), 0.0);
    let x = max(1.0 - nv, 0.0);
    let x4 = x * x * x * x;
    let fuzz = x4 * CLOTH_FUZZ[material] * (1.0 - metal) * (1.0 - 0.85 * wet) * (1.0 - 0.7 * cake) * open;
    var sh = alb * fuzz * ((key * l * clamp(dot(n, u.key.xyz) * 0.5 + 0.5, 0.0, 1.0) + edge(v.p, n)) * 0.31830989 + sky);
    let f0 = mix(vec3<f32>(0.04), alb, metal);
    let a = max(f.rough * f.rough, 0.03);
    if (l > 0.001) { sh += ggx(nb, w, u.key.xyz, a, 0.04) * key * l * mix(vec3<f32>(CLOTH_SPEC[material]), alb * 25.0, metal); }
    let gleam = mix((1.0 - smoothstep(0.35, 0.75, f.rough)) * (1.0 - 0.7 * metal), 1.0, metal);
    if (gleam > 0.01) { sh += mirror(v.p, reflect(-w, nb), clamp(f.rough, 0.2, 0.9)) * (f0 + (1.0 - f0) * 0.7 * x4 * x) * gleam * open; }
    if (sk.y + cake > 0.003) {
        sh *= 1.0 - 0.7 * cake;
        let film = sk.y * (1.0 - cake) * mix(1.0, 0.55, drinks) + cake * earth.w * 0.4;
        let shine = ggx(nb, w, u.key.xyz, mix(0.16, 0.34, drinks), 0.022) * key * l * 0.8;
        sh += film * (shine + mirror(v.p, reflect(-w, nb), 0.40) * (0.020 + 0.60 * x4 * x) * 0.8 * open);
    }
    return Out(vec4<f32>(sh + e * alb * (1.0 - metal) + far_rim(v.p, nb, w), 1.0), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, dist));
}
