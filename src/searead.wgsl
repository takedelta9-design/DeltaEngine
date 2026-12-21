// ---- SEA READ
// Reading the simulated sea (ocean.rs, ocean.wgsl): four patches of waves that repeat over the water, each with its own range of lengths.
@group(0) @binding(165) var sea_disp: texture_2d_array<f32>;      // how far the surface is moved (x, up, z)
@group(0) @binding(166) var sea_der: texture_2d_array<f32>;       // slope x, slope z, foam, slope squared
@group(0) @binding(167) var sea_smp: sampler;
const SEA_L: vec4<f32> = vec4<f32>(251.0, 47.0, 9.3, 1.9);      // the last holds ripples of 2 to 30 cm: slopes only, the mesh cannot show them
// the wind does not blow evenly: the sea is higher in some places than in others, which also hides that the patches repeat
fn sea_gust(xz: vec2<f32>) -> f32 {
    let tm = g.cam_pos.w;
    return 0.62 + 0.76 * (vnoise(xz * 0.0019 + vec2<f32>(tm * 0.004, 3.0)) * 0.6 + vnoise(xz * 0.0083 + vec2<f32>(11.0, tm * 0.007)) * 0.4);
}
// where a point of still water has been moved to. amp: per patch, how much of its waves there is; step: metres between the points that
// are moved (the mesh), so that nothing finer than the mesh is asked for
// (xz counts from g.org here and in sea_surf: a ripple of 2 cm is finer than a world coordinate far out)
fn sea_shift(xz: vec2<f32>, amp: vec3<f32>, step: f32) -> vec3<f32> {
    var o = vec3<f32>(0.0);
    let inv_l = vec3<f32>(1.0 / SEA_L.x, 1.0 / SEA_L.y, 1.0 / SEA_L.z);
    for (var c = 0; c < 3; c++) {
        if (amp[c] <= 0.0) { continue; }
        let il = inv_l[c];
        let lod = log2(max(step * (256.0 * il), 1.0));
        if (lod > 6.0) { continue; }
        o += textureSampleLevel(sea_disp, sea_smp, xz * il + fract(g.org.xy * il), c, lod).xyz * (amp[c] * (1.0 - smoothstep(4.0, 6.0, lod)));
    }
    return o;
}
// the surface at a point of still water: xy = slope, z = foam, w = spread of the slopes inside the pixel (gx, gy: what the pixel covers)
fn sea_surf(xz: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, amp: vec3<f32>) -> vec4<f32> {
    var s = vec2<f32>(0.0);
    var foam = 0.0;
    var sq = 0.0;
    let am = vec4<f32>(amp, amp.z);
    let inv_l = 1.0 / SEA_L;
    let far0 = smoothstep(0.25, 1.2, sqrt(max(dot(gx, gx), dot(gy, gy))));
    for (var c = 0; c < 4; c++) {
        if (am[c] <= 0.0) { continue; }
        let il = inv_l[c];
        var t = textureSampleGrad(sea_der, sea_smp, xz * il + fract(g.org.xy * il), c, gx * il, gy * il);
        // from far off the largest patch shows as rows of the same waves: there a second reading of it, turned and stretched, is laid
        // over the first, and the two never repeat together
        if (c == 0 && far0 > 0.0) {
            let ilf = 1.0 / (SEA_L[0] * 1.37);
            let w = xz + g.org.xy;
            let q = vec2<f32>(w.x * 0.829 + w.y * 0.559, -w.x * 0.559 + w.y * 0.829) * ilf + vec2<f32>(0.31, 0.73);
            let gx2 = vec2<f32>(gx.x * 0.829 + gx.y * 0.559, -gx.x * 0.559 + gx.y * 0.829) * ilf;
            let gy2 = vec2<f32>(gy.x * 0.829 + gy.y * 0.559, -gy.x * 0.559 + gy.y * 0.829) * ilf;
            let t2 = textureSampleGrad(sea_der, sea_smp, q, 0, gx2, gy2);
            let s2 = vec2<f32>(t2.x * 0.829 - t2.y * 0.559, t2.x * 0.559 + t2.y * 0.829);
            t = mix(t, vec4<f32>((t.xy + s2) * 0.707, max(t.z, t2.z), 0.5 * (t.w + t2.w)), far0);
        }
        s += t.xy * am[c];
        sq += (t.w - dot(t.xy, t.xy)) * am[c] * am[c];
        if (c < 3) { foam = max(foam, t.z * min(am[c], 1.0)); }
    }
    return vec4<f32>(s, foam, max(sq, 0.0));
}
// the simulation of the surf (shore.wgsl) asks for other moments than now
var<private> surf_dt: f32 = 0.0;
// the sea breathes on the beach: its level at the shore rises and falls as the swell arrives in sets
fn sea_swash(xz: vec2<f32>) -> f32 {
    let tm = g.cam_pos.w + surf_dt;
    let ph = vnoise(xz * 0.021) * 6.2831853 + (xz.x * 0.8 + xz.y * 0.55) * 0.035;
    return (sin(tm * 0.78 + ph) * 0.085 + sin(tm * 0.29 + ph * 0.37) * 0.045) * min(pv(P_WAVES), 2.0);
}
// Surf. Over a shelving bed a wave slows with the root of the depth, so the crests close up and swing round to face the beach whatever
// way they came. Every wave is its own: higher here, lower there along its crest, some hardly there at all, none of them in a straight
// line. depth: of still water here. Returns the height of the wave and its foam.
fn surf_h(xz: vec2<f32>, depth: f32) -> vec2<f32> {
    if (depth <= -0.45 || depth > 10.0) { return vec2<f32>(0.0); }      // (above the still waterline too: the wave runs up the sand)
    let tm = g.cam_pos.w + surf_dt;
    let trav = depth * inverseSqrt(abs(depth) + 0.12) * 8.5;                                   // seconds a crest still needs from here to the waterline
    let v = (tm + trav) * (1.0 / 7.5) + vnoise(xz * 0.011) * 1.6 + vnoise(xz * 0.034 + vec2<f32>(7.0, 1.0)) * 0.45;
    let i = floor(v + 0.5);
    let x = v - i;                                                                      // share of the time between two crests: before one < 0 < after it
    let big = (0.40 + 0.60 * (f32(hash_u(u32(i32(i) + 32768)) & 1023u) * (1.0 / 1023.0))) * (0.30 + 1.15 * vnoise(xz * 0.027 + vec2<f32>(i * 13.7, i * 5.1)));
    let steep = 1.0 - smoothstep(0.8, 3.0, depth);
    let w = select(mix(0.14, 0.20, steep), mix(0.11, 0.05, steep), x < 0.0);
    let amp = 0.78 * big * (1.0 - smoothstep(2.4, 10.0, depth)) * smoothstep(-0.4, 0.6, depth);
    let foam = (exp2(-max(x, 0.0) * (8.0 * 1.44269504)) * step(0.0, x) + exp2(-x * x * (900.0 * 1.44269504))) * (1.0 - smoothstep(0.8, 1.7, depth)) * smoothstep(0.15, 0.6, big);
    let trough = 0.12 * smoothstep(-0.45, 0.2, depth);
    return vec2<f32>(amp * (exp2(-x * x * (1.44269504 / (w * w))) - trough), foam);
}
// how far the sea stands over its still level at the shore (h: the height of the bed)
// From far off (land_px) it only counts where it moves the waterline
fn sea_rise(xz: vec2<f32>, h: f32) -> f32 {
    let k = mix(1.0, smoothstep(-3.0, -2.0, h), smoothstep(0.35, 0.7, land_px));
    let w = pv(P_WAVES);
    if (k <= 0.0 || w <= 0.0) { return 0.0; }
    return (sea_swash(xz) + surf_h(xz, -h).x * min(w, 1.5)) * k;
}
fn sea_surf_break(xz: vec2<f32>, depth: f32) -> vec3<f32> {
    if (depth <= -0.50 || depth > 10.0) { return vec3<f32>(0.0); }
    let ph_xz = vnoise(xz * 0.011) * 1.6 + vnoise(xz * 0.034 + vec2<f32>(7.0, 1.0)) * 0.45;
    let tm = g.cam_pos.w + surf_dt;
    var i0 = -1.0e9;
    var big0 = 0.0;
    var a = vec2<f32>(0.0);
    if (depth > -0.45 && depth <= 10.0) {
        let trav = depth * inverseSqrt(abs(depth) + 0.12) * 8.5;
        let v = (tm + trav) * (1.0 / 7.5) + ph_xz;
        let i = floor(v + 0.5);
        i0 = i;
        let x = v - i;
        let big = (0.40 + 0.60 * (f32(hash_u(u32(i32(i) + 32768)) & 1023u) * (1.0 / 1023.0))) * (0.30 + 1.15 * vnoise(xz * 0.027 + vec2<f32>(i * 13.7, i * 5.1)));
        big0 = big;
        let steep = 1.0 - smoothstep(0.8, 3.0, depth);
        let w = select(mix(0.14, 0.20, steep), mix(0.11, 0.05, steep), x < 0.0);
        let amp = 0.78 * big * (1.0 - smoothstep(2.4, 10.0, depth)) * smoothstep(-0.4, 0.6, depth);
        let foam = (exp2(-max(x, 0.0) * (8.0 * 1.44269504)) * step(0.0, x) + exp2(-x * x * (900.0 * 1.44269504))) * (1.0 - smoothstep(0.8, 1.7, depth)) * smoothstep(0.15, 0.6, big);
        let trough = 0.12 * smoothstep(-0.45, 0.2, depth);
        a = vec2<f32>(amp * (exp2(-x * x * (1.44269504 / (w * w))) - trough), foam);
    }
    let d2 = depth + 0.05;
    var b_x = 0.0;
    if (d2 > -0.45 && d2 <= 10.0) {
        let trav2 = d2 * inverseSqrt(abs(d2) + 0.12) * 8.5;
        let v2 = (tm + trav2) * (1.0 / 7.5) + ph_xz;
        let i2 = floor(v2 + 0.5);
        let x2 = v2 - i2;
        var big2 = big0;
        if (i2 != i0) {
            big2 = (0.40 + 0.60 * (f32(hash_u(u32(i32(i2) + 32768)) & 1023u) * (1.0 / 1023.0))) * (0.30 + 1.15 * vnoise(xz * 0.027 + vec2<f32>(i2 * 13.7, i2 * 5.1)));
        }
        let steep2 = 1.0 - smoothstep(0.8, 3.0, d2);
        let w2 = select(mix(0.14, 0.20, steep2), mix(0.11, 0.05, steep2), x2 < 0.0);
        let amp2 = 0.78 * big2 * (1.0 - smoothstep(2.4, 10.0, d2)) * smoothstep(-0.4, 0.6, d2);
        let trough2 = 0.12 * smoothstep(-0.45, 0.2, d2);
        b_x = amp2 * (exp2(-x2 * x2 * (1.44269504 / (w2 * w2))) - trough2);
    }
    return vec3<f32>(a, (b_x - a.x) * 20.0);
}
