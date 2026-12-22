// Final pass: the HDR frame -> the display. Bloom, exposure, white balance, AgX tone curve, contrast / saturation, vignette, dither.
@group(0) @binding(30) var hdr_t: texture_2d<f32>;
@group(0) @binding(31) var post_s: sampler;
@group(0) @binding(32) var bloom_t: texture_2d<f32>;
@group(0) @binding(38) var bloom_wide: texture_2d<f32>;

@group(0) @binding(41) var ao_t: texture_2d<f32>;
@group(0) @binding(96) var mist_t: texture_2d<f32>;
struct PV { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs_post(@builtin(vertex_index) vi: u32) -> PV {
    var o: PV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn agx(c: vec3<f32>) -> vec3<f32> {
    let m = mat3x3<f32>(vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051), vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336), vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104));
    let mi = mat3x3<f32>(vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438), vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241), vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116));
    let lo = -12.47393;
    let hi = 4.026069;
    var v = m * max(c, vec3<f32>(0.0));
    v = (clamp(log2(max(v, vec3<f32>(1e-10))), vec3<f32>(lo), vec3<f32>(hi)) - lo) * (1.0 / (hi - lo));
    let v2 = v * v;
    let v4 = v2 * v2;
    v = 15.5 * v4 * v2 - 40.14 * v4 * v + 31.96 * v4 - 6.868 * v2 * v + 0.4298 * v2 + 0.1191 * v - 0.00232;
    // look: a little more contrast and colour than the flat base curve
    v = pow(max(v, vec3<f32>(0.0)), vec3<f32>(1.12 * pv(P_CONTRAST)));
    let l2 = dot(v, vec3<f32>(0.2126, 0.7152, 0.0722));
    v = vec3<f32>(l2) + (v - vec3<f32>(l2)) * (1.14 * pv(P_SATURATION));
    v = mi * v;
    return pow(clamp(v, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}
// Morning, noon, evening and night in colours of their own, read off where the sun stands: its height, and east (+x) or west of the
// street. Shade and light are tinted apart, so this is a grade and not a filter over everything; black stays black.
fn hour_grade(c: vec3<f32>) -> vec3<f32> {
    let k = pv(P_HOUR_COLOUR);
    if (k <= 0.0) { return c; }
    let h = g.sun.y;
    let night = 1.0 - smoothstep(-0.08, 0.04, h);
    let morning = smoothstep(0.1, 0.6, g.sun.x) * (1.0 - smoothstep(0.45, 0.75, h)) * (1.0 - night);
    let evening = smoothstep(0.1, 0.6, -g.sun.x) * (1.0 - smoothstep(0.30, 0.70, h)) * (1.0 - night);
    let noon = smoothstep(0.45, 0.75, h);
    let l = luma(c);
    let lit = smoothstep(0.015, 0.30, l);      // shade .. light
    var tint = vec3<f32>(1.0);
    var sat = 1.0;
    var con = 1.0;
    // morning: clear rose-gold light on long low shadows that stay blue-green and fresh
    tint *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.68, 1.02, 1.42), vec3<f32>(1.24, 0.95, 0.88), lit), morning);
    sat *= 1.0 + 0.02 * morning;
    // evening: amber light and violet shade, the strongest colours of the day
    tint *= mix(vec3<f32>(1.0), mix(vec3<f32>(1.04, 0.86, 1.24), vec3<f32>(1.30, 0.96, 0.64), lit), evening);
    sat *= 1.0 + 0.02 * evening;
    con *= 1.0 + 0.04 * evening;
    con *= 1.0 + 0.07 * morning;
    // noon: clear and white, the shade a shade blue under it
    tint *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.94, 0.99, 1.10), vec3<f32>(1.03, 1.01, 0.97), lit), noon);
    sat *= 1.0 + 0.06 * noon;
    con *= 1.0 + 0.08 * noon;
    var o = c * (tint / luma(tint));
    // contrast round middle grey
    o = 0.18 * pow(max(o, vec3<f32>(0.0)) / 0.18, vec3<f32>(con));
    let ol = luma(o);
    o = max(vec3<f32>(ol) + (o - vec3<f32>(ol)) * sat, vec3<f32>(0.0));
    // night: by moonlight the eye loses colour and sees blue. What is bright, or warm as moonlight never is, is lamp light and keeps its colour
    var moon = night * (1.0 - smoothstep(0.04, 0.20, l));
    // (the faintest warm things are red roofs and sand under the moon, not lamp light)
    moon *= 1.0 - smoothstep(0.25, 0.60, (o.r - o.b) / max(o.r, 1.0e-4)) * smoothstep(0.018, 0.060, l);
    // what is pale by day, a road above all, does not shine by night: it would read as water or snow
    let dim = luma(o);
    o *= mix(1.0, 1.25 / (1.0 + 30.0 * dim), moon);
    let ml = luma(o);
    o = mix(o, ml * vec3<f32>(0.62, 0.92, 1.80), 0.82 * moon);
    o += vec3<f32>(0.0012, 0.0020, 0.0040) * night; // the sky's own light: black is never quite black
    return max(mix(c, o, k), vec3<f32>(0.0));
}
// The scene is drawn at a fraction of the display size (--scale) and rebuilt here with a Catmull-Rom filter in nine bilinear taps. It is
// held between the four nearest pixels so edges get no halo, and weighted by brightness so the sun's glitter does not spread.
fn safe_hdr(c: vec3<f32>) -> vec3<f32> { return min(select(vec3<f32>(0.0), c, c > vec3<f32>(0.0)), vec3<f32>(65504.0)); }
fn scene(uv: vec2<f32>) -> vec3<f32> {
    let dim = textureDimensions(hdr_t);
    let size = vec2<f32>(dim);
    // rebuilt over time already, at the size of the display (taa.wgsl)
    if (g.jit.z > 0.5) {
        // gathering softens a little: the pixel is pushed away from its four neighbours, and held between them
        let px = vec2<i32>(uv * size);
        let m = vec2<i32>(dim) - 1;
        let c = safe_hdr(textureLoad(hdr_t, px, 0).rgb);
        let ct = c * (1.0 / (1.0 + max(c.r, max(c.g, c.b))));
        var lo = ct;
        var hi = ct;
        var sum = vec3<f32>(0.0);
        for (var i = 0; i < 4; i++) {
            let o = vec2<i32>(select(0, 2 * i - 1, i < 2), select(2 * i - 5, 0, i < 2));
            let s = safe_hdr(textureLoad(hdr_t, clamp(px + o, vec2<i32>(0), m), 0).rgb);
            let t = s * (1.0 / (1.0 + max(s.r, max(s.g, s.b))));
            sum += t;
            lo = min(lo, t);
            hi = max(hi, t);
        }
        // ... only where the neighbours are alike: beside a glint of the sun it would dig a dark rim round the light
        let span = hi - lo;
        // FSR (g.jit.z = 2) hardly softens
        let k = select(0.22, 0.07, g.jit.z > 1.5) * (1.0 - smoothstep(0.06, 0.30, max(span.x, max(span.y, span.z))));
        let sh = clamp(ct * (1.0 + 4.0 * k) - sum * k, lo, hi);
        return sh * (1.0 / max(1.0 - max(sh.r, max(sh.g, sh.b)), 1.0e-4));
    }
    let inv_size = 1.0 / size;
    let p = uv * size;
    let c = floor(p - 0.5) + 0.5;
    let f = p - c;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    var at = array<vec2<f32>, 3>((c - 1.0) * inv_size, (c + w2 / w12) * inv_size, (c + 2.0) * inv_size);
    var wt = array<vec2<f32>, 3>(w0, w12, w3);
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let s = safe_hdr(textureSampleLevel(hdr_t, post_s, vec2<f32>(at[x].x, at[y].y), 0.0).rgb);
            sum += s * (1.0 / (1.0 + max(s.r, max(s.g, s.b)))) * (wt[x].x * wt[y].y);
        }
    }
    var lo = vec3<f32>(1.0e9);
    var hi = vec3<f32>(0.0);
    let m = vec2<i32>(dim) - 1;
    for (var i = 0; i < 4; i++) {
        let s = safe_hdr(textureLoad(hdr_t, clamp(vec2<i32>(c) + vec2<i32>(i & 1, i >> 1u), vec2<i32>(0), m), 0).rgb);
        let t = s * (1.0 / (1.0 + max(s.r, max(s.g, s.b))));
        lo = min(lo, t);
        hi = max(hi, t);
    }
    sum = clamp(sum, lo, hi);
    return sum * (1.0 / max(1.0 - max(sum.r, max(sum.g, sum.b)), 1.0e-4));
}
@fragment
fn fs_post(in: PV) -> @location(0) vec4<f32> {
    var col = scene(in.uv);
    let uv_j = in.uv + vec2<f32>(g.jit.x, -g.jit.y) * 0.5;
    // Legacy SSAO runs only when hardware RT GI is unavailable; PHOTON WEAVE RT GI handles true occlusion
    if (!RT_PIPELINE) {
        let ao0 = textureSampleLevel(ao_t, post_s, uv_j, 0.0).r;
        let lit = clamp(luma(col) / max(luma(g.sun_rad.rgb) * 0.16, 1.0e-5), 0.0, 1.0);
        col *= mix(1.0, ao0, clamp(pv(P_CONTACT_AO) * mix(1.0, 0.55, lit), 0.0, 1.0));
    }
    if (pv(P_MIST) > 0.0) {
        let mist = textureSampleLevel(mist_t, post_s, uv_j, 0.0);
        col = col * mist.a + mist.rgb;
    }
    let p_bloom = pv(P_BLOOM);
    // (at night nothing opens up the shade: the dark is meant to be dark, and a lamp to stand out of it)
    let p_loc = pv(P_LOCAL_EXPOSURE) * (1.0 - (1.0 - smoothstep(-0.08, 0.04, g.sun.y)) * min(pv(P_HOUR_COLOUR), 1.0));
    if (p_bloom > 0.001 || p_loc > 0.001) {
        let bl = textureSampleLevel(bloom_t, post_s, in.uv, 0.0).rgb * (1.0 / 6.0);
        if (p_bloom > 0.001) {
            col = mix(col, bl, clamp(0.11 * p_bloom, 0.0, 0.9));
        }
        col *= g.amb_sky.w;
        // local exposure: shade is opened up and glare held back by the brightness of the wide surroundings, as the eye adapts to a forest
        // floor next to a sunlit clearing. The surroundings come from the bloom blur, so there are no halos at edges
        if (p_loc > 0.001) {
            let bl_w = textureSampleLevel(bloom_wide, post_s, in.uv, 0.0).rgb * (1.0 / 3.0);
            let around = luma(bl_w) * g.amb_sky.w;
            col *= clamp(pow(0.16 / max(around, 1.0e-3), p_loc), 0.6, 3.5);
        }
    } else {
        col *= g.amb_sky.w;
    }
    let wb = pv(P_WARMTH);
    col *= vec3<f32>(1.0 + 0.14 * wb, 1.0, 1.0 - 0.14 * wb);
    let q = in.uv * 2.0 - 1.0;
    col *= 1.0 - pv(P_VIGNETTE) * 0.55 * smoothstep(0.35, 1.5, dot(q, q));
    col = agx(hour_grade(col));
    col += (ign(in.pos.xy) - 0.5) * (0.5 / 255.0) * (0.08 + col);
    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
