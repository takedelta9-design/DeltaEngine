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
    return stuff(v, normalize(v.n));
}
fn stuff(v: HV, n0: vec3<f32>) -> Out {
    let to_eye = u.eye.xyz - v.p;
    let dist = length(to_eye);
    let w = to_eye / max(dist, 1.0e-6);
    var n = n0;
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

// ---------------------------------------------------------------- the clothes somebody designed (atelier/dress.rs): prints, threads and seams
struct CV {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) col: vec3<f32>,
    @location(3) @interpolate(flat) made: f32,
    @location(4) uv: vec2<f32>,
    @location(5) @interpolate(flat) print: vec2<f32>,  // size, turn
    @location(6) @interpolate(flat) second: vec4<f32>, // rgb, which print
    @location(7) how: vec3<f32>,                       // how far the seam is (1: 12 mm), how high up the piece, -
    @location(8) @interpolate(flat) weave: f32,
}
@vertex
fn vs_cloth(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) col: vec3<f32>, @location(3) made: f32, @location(4) uv: vec4<f32>, @location(5) second: vec4<f32>, @location(6) how: vec4<f32>) -> CV {
    return CV(u.vp * vec4<f32>(p, 1.0), p, n, col, made, uv.xy, uv.zw, vec4<f32>(pow(second.rgb, vec3<f32>(2.2)), round(second.a * 255.0)), how.yzw, round(how.x * 255.0));
}
// how much of the stretch round x, w wide, is on: x counts repeats, the first d of each is on. From far away: the mean
fn band(x: f32, w: f32, d: f32) -> f32 {
    let r = max(w, 1.0e-4);
    let a = x - r * 0.5;
    let b = x + r * 0.5;
    return clamp((floor(b) * d + min(fract(b), d) - floor(a) * d - min(fract(a), d)) / r, 0.0, 1.0);
}
fn chance(p: vec2<f32>) -> f32 {
    let q = vec2<u32>(vec2<i32>(floor(p)) + 32768);
    var h = q.x * 374761393u + q.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32((h ^ (h >> 16u)) & 0xffffu) / 65535.0;
}
fn cloudy(p: vec2<f32>) -> f32 {
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(chance(p), chance(p + vec2<f32>(1.0, 0.0)), s.x);
    let b = mix(chance(p + vec2<f32>(0.0, 1.0)), chance(p + vec2<f32>(1.0, 1.0)), s.x);
    return mix(a, b, s.y);
}
fn printed(v: CV) -> vec3<f32> {
    let which = u32(v.second.w);
    let c = cos(v.print.y);
    let s = sin(v.print.y);
    let q = vec2<f32>(v.uv.x * c + v.uv.y * s, v.uv.y * c - v.uv.x * s) / v.print.x;
    let w = fwidth(q);
    let wide = max(w.x, w.y);
    let a = vec2<f32>(q.x + q.y * 0.6, q.x - q.y * 0.6);
    let aw = fwidth(a);
    var k = 0.0;
    switch (which) {
        case 0u: { return v.col; }
        case 1u: { k = band(q.x, w.x, 0.5); }
        case 2u: { k = band(q.y, w.y, 0.5); }
        case 3u: { k = 0.5 * (band(q.x, w.x, 0.5) + band(q.y, w.y, 0.5)); }
        case 4u: {
            // broad bands with thin lines between, the same both ways
            let x = 0.55 * band(q.x, w.x, 0.42) + 0.45 * band(q.x + 0.31, w.x, 0.045);
            let y = 0.55 * band(q.y, w.y, 0.42) + 0.45 * band(q.y + 0.31, w.y, 0.045);
            let thin = max(band(q.x + 0.28, w.x, 0.02), band(q.y + 0.28, w.y, 0.02));
            return mix(mix(v.col, v.second.rgb, (x + y) * 0.62), vec3<f32>(0.62, 0.55, 0.36), thin * 0.75);
        }
        case 5u: {
            let row = floor(q.y);
            let f = vec2<f32>(fract(q.x + 0.5 * (row - 2.0 * floor(row * 0.5))), fract(q.y)) - 0.5;
            k = mix(1.0 - smoothstep(0.24 - wide, 0.24 + wide, length(f)), 0.18, smoothstep(0.35, 0.8, wide));
        }
        case 6u: {
            let x = band(a.x, aw.x, 0.5);
            let y = band(a.y, aw.y, 0.5);
            k = x + y - 2.0 * x * y;
            let line = max(band(a.x + 0.27, aw.x, 0.03), band(a.y + 0.27, aw.y, 0.03));
            return mix(mix(v.col, v.second.rgb, k), mix(v.col, v.second.rgb, 0.5) * 0.45, line);
        }
        case 7u: {
            let cell = floor(q);
            let r = vec2<f32>(chance(cell), chance(cell + 57.0));
            let f = fract(q) - 0.5 - (r - 0.5) * 0.36;
            let far = length(f);
            let a = atan2(f.y, f.x) + r.x * 6.28;
            let leaf = 0.17 + 0.09 * cos(a * 5.0);
            k = 1.0 - smoothstep(leaf - wide, leaf + wide, far);
            let heart = 1.0 - smoothstep(0.06 - wide, 0.06 + wide, far);
            let stem = (1.0 - smoothstep(0.02, 0.02 + wide * 2.0, abs(f.x - f.y * 0.4))) * smoothstep(0.0, 0.1, -f.y) * smoothstep(0.42, 0.34, -f.y);
            let away = smoothstep(0.4, 1.0, wide);
            let near = mix(mix(mix(v.col, vec3<f32>(0.05, 0.12, 0.04), stem * 0.8), v.second.rgb, k), vec3<f32>(0.62, 0.36, 0.05), heart);
            return mix(near, mix(v.col, v.second.rgb, 0.2), away);
        }
        case 8u: {
            let a = cloudy(q) * 0.65 + cloudy(q * 2.3 + 11.0) * 0.35;
            let b = cloudy(q * 1.1 + 37.0) * 0.65 + cloudy(q * 2.7 + 5.0) * 0.35;
            let e = wide * 0.8 + 0.01;
            var o = mix(v.col, v.second.rgb, smoothstep(0.52 - e, 0.52 + e, a));
            o = mix(o, v.col * 0.32, smoothstep(0.60 - e, 0.60 + e, b));
            return mix(o, mix(v.col, v.second.rgb, 0.45) * 0.55, smoothstep(0.64 - e, 0.64 + e, cloudy(q * 1.3 + 71.0) * 0.7 + cloudy(q * 3.1) * 0.3));
        }
        default: { k = smoothstep(0.0, 1.0, v.how.y); }
    }
    return mix(v.col, v.second.rgb, k);
}
// the threads, from close by: how high they are there (0..1; from further away the mean), and how much of it can be seen
fn threads(v: CV) -> vec2<f32> {
    var one = 0.0016;
    let m = u32(v.weave);
    if (m == 3u) { one = select(0.0022, 0.0060, v.made > 3.5); }
    if (m == 4u) { one = 0.0030; }
    if (m == 5u) { one = 0.0010; }
    let q = v.uv / one;
    let w = fwidth(q);
    let seen = 1.0 - smoothstep(0.10, 0.34, length(w));
    if (m == 0u) { return vec2<f32>(1.0, 0.0); }
    if (seen <= 0.0) { return vec2<f32>(0.5, 0.0); }
    var h = 1.0;
    switch (m) {
        case 1u: { h = 0.5 + 0.5 * sin(q.x * 6.2832) * sin(q.y * 6.2832); }
        case 2u: { h = 0.5 + 0.5 * sin((q.x + q.y) * 6.2832); }
        case 3u: {
            // rows of loops: each a V
            let f = fract(q.x) - 0.5;
            h = (0.5 + 0.5 * cos((q.y * 1.3 - abs(f) * 1.6) * 6.2832)) * (1.0 - smoothstep(0.30, 0.5, abs(f)) * 0.8);
        }
        case 4u: { h = smoothstep(0.15, 0.6, cloudy(q) * 0.6 + cloudy(q * 2.1 + 3.0) * 0.4); }
        default: { h = cloudy(q); }
    }
    return vec2<f32>(mix(0.5, h, seen), seen);
}
@fragment
fn fs_cloth(v: CV, @builtin(front_facing) front: bool) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    var col = printed(v);
    let t = threads(v);
    let seam = v.how.x * 0.012;
    let sunk = 1.0 - smoothstep(0.0003, 0.0018, seam);
    let big = v.weave == 3.0 && v.made > 3.5;
    // lower between the threads and into a seam: a bump from how the height changes over the picture (Mikkelsen 2010)
    let high = t.x * select(0.00016, 0.0011, big) + 0.0009 * smoothstep(0.0, 0.0045, seam);
    var n = normalize(v.n);
    let sx = dpdx(v.p);
    let sy = dpdy(v.p);
    let hx = dpdx(high);
    let hy = dpdy(high);
    let r1 = cross(sy, n);
    let r2 = cross(n, sx);
    let det = dot(sx, r1);
    if (abs(det) > 1.0e-14) {
        n = normalize(abs(det) * n - sign(det) * (hx * r1 + hy * r2) * 0.8);
    }
    col *= 1.0 - (1.0 - t.x) * select(0.28, 0.55, big);
    // (denim: the white weft shows between)
    if (v.made == 3.0) { col = mix(col, vec3<f32>(0.32, 0.34, 0.38), (1.0 - t.x) * 0.16); }
    col *= 1.0 - 0.6 * sunk;
    // (in a sharp fold it points past whoever looks: it is bent back to them, or it would turn over in the middle of a triangle)
    if (!front) { n = -n; }
    let w = normalize(u.eye.xyz - v.p);
    let d = dot(n, w);
    if (d < 0.12) { n = normalize(n + w * (0.12 - d)); }
    return stuff(HV(v.clip, v.p, v.n, col, v.made), n);
}
