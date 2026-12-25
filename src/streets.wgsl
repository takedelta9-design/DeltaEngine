// The ground of a city (streets.rs): roadways, kerbs, pavements, yards, parks. After city.wgsl. The surface says where it is (metres from the middle of its
// street, metres along it), and everything painted or laid on it is worked out from that, line by line, with edges as sharp as the pixel.
const G_ROAD: u32 = 0u;
const G_CROSSING: u32 = 1u;
const G_KERB: u32 = 2u;
const G_PAVEMENT: u32 = 3u;
const G_PATH: u32 = 4u;
const G_YARD: u32 = 5u;
const G_AREA: u32 = 6u;
const G_BLOCK: u32 = 8u;
const G_BANK: u32 = 9u;
struct Told { a: vec4<f32>, b: vec4<f32>, c: vec4<u32>, d: vec4<f32> }
@group(0) @binding(320) var<storage, read> ways: array<Told>;      // the streets, then the yards, then the areas
@group(0) @binding(321) var<uniform> way_first: vec4<u32>;         // where the yards and the areas begin

struct GIn { @location(0) at: vec3<f32>, @location(1) n: vec4<f32>, @location(2) uv: vec2<f32>, @location(3) tag: u32 }
struct GV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) p: vec3<f32>,
    @location(2) n: vec4<f32>,                                 // w: sunlight past the hills
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) tag: u32,
}
@vertex
fn vs_ground(v: GIn) -> GV {
    var o: GV;
    o.rel = town_rel(v.at);
    o.pos = to_clip(o.rel);
    o.p = v.at;
    o.n = vec4<f32>(v.n.xyz, hills_at(o.rel));
    o.uv = v.uv;
    o.tag = v.tag;
    return o;
}

// how the place on the ground, and the place along the street, change from pixel to pixel
var<private> dxz: vec4<f32>;
var<private> duv: vec4<f32>;
fn by_place(m: u32, at: vec2<f32>) -> Stuff { return stuff(m, at, dxz.xy, dxz.zw); }
fn by_way(m: u32, at: vec2<f32>) -> Stuff { return stuff(m, at, duv.xy, duv.zw); }
fn by_way_turned(m: u32, at: vec2<f32>) -> Stuff { return stuff(m, at.yx, duv.yx, duv.wz); }
fn bell(x: f32) -> f32 { return exp(-x * x); }
struct Ground { alb: vec3<f32>, slope: vec2<f32>, rough: f32, ao: f32, coat: f32 }
fn laid(s: Stuff, c: vec3<f32>) -> Ground { return Ground(c * s.tone, s.slope, s.rough, s.ao, 0.0); }

// asphalt that has been driven on for years. p: a place of the city, q: the same along the street
fn asphalt(p: vec2<f32>, q: vec2<f32>, key: f32, px: f32) -> Ground {
    let s = by_place(S_ASPHALT, p);
    let wide = vnoise(p * 0.21 + key) * 0.6 + vnoise(p * 0.83 + 7.0) * 0.4;
    // (the same picture turned and larger over it: from a roof no tile shows)
    let far = textureSampleGrad(s_col, s_smp, vec2<f32>(p.x * 0.6 - p.y * 0.8, p.x * 0.8 + p.y * 0.6) * 0.057, i32(S_ASPHALT), dxz.xy * 0.057, dxz.zw * 0.057).g / s_tab.m[S_ASPHALT].g;
    var o = laid(s, vec3<f32>(0.082, 0.082, 0.084) * (0.80 + 0.34 * wide) * (0.85 + 0.15 * far));
    // where it has been opened and closed again: darker, with a seam of tar
    for (var k = 0u; k < 2u; k++) {
        let size = select(vec2<f32>(2.9, 9.0), vec2<f32>(4.1, 23.0), k == 1u);
        let c = floor(q / size + f32(k) * 0.37);
        let h = hash2(vec2<i32>(c) + vec2<i32>(i32(key * 97.0), i32(k) * 31));
        if (h < 0.20) {
            let half = size * vec2<f32>(0.24 + 0.2 * fract(h * 41.0), 0.14 + 0.3 * fract(h * 97.0));
            let e = q - (c + 0.5 - f32(k) * 0.37) * size;
            let on = boxed(e, half, px);
            let seam = on - boxed(e, half - 0.035, px);
            o.alb = mix(o.alb, o.alb * select(0.66, 1.22, fract(h * 211.0) > 0.7), on);
            o.alb = mix(o.alb, vec3<f32>(0.018), seam * 0.8);
        }
    }
    // cracks, some of them poured with tar
    if (px < 0.12) {
        let w = vnoise(p * 0.33 + 31.0) + 0.35 * vnoise(p * 1.7) + 0.12 * vnoise(p * 6.1);
        let l = abs(w - 0.72);
        let where_ = smoothstep(0.50, 0.70, vnoise(p * 0.09 + key * 3.0));
        let g_ = 0.36 * 1.4;
        o.alb = mix(o.alb, vec3<f32>(0.022), clamp((0.010 - l / g_) / (px * 0.7) + 0.5, 0.0, 1.0) * where_ * 0.85);
    }
    return o;
}
// ---- before asphalt. How much of an old street there is: horses, their straw and what they leave behind
fn horses() -> f32 { return 1.0 - smoothstep(1904.0, 1932.0, town.now.y); }
// single stalks, each where it fell. far off they are no more than a tint
fn straws(p: vec2<f32>, k: i32, much: f32, px: f32) -> f32 {
    let q = (p + f32(k) * vec2<f32>(0.037, 0.053)) / 0.105;
    let h = hash2(vec2<i32>(floor(q)) + vec2<i32>(k * 131, 57));
    let a = fract(h * 23.0) * 6.283;
    let e = (fract(q) - 0.5 - 0.2 * vec2<f32>(fract(h * 41.0) - 0.5, fract(h * 71.0) - 0.5)) * 0.105;
    let w = vec2<f32>(cos(a), sin(a));
    let l = dot(e, w);
    let d = length(e - w * clamp(l, -0.036, 0.036));
    return clamp((0.0022 - d) / px + 0.5, 0.0, 1.0) * min(1.0, 0.0044 / px) * step(h, 0.75 * much);
}
fn littered(o: Ground, p: vec2<f32>, px: f32) -> Ground {
    var r = o;
    let old = horses();
    if (old <= 0.0) { return r; }
    // dung trodden flat and crumbled, and straw where something was unloaded
    let c = floor(p / 1.3);
    let h = hash2(vec2<i32>(c) + vec2<i32>(17, 5));
    let e = (fract(p / 1.3) - 0.25 - 0.5 * vec2<f32>(fract(h * 13.0), fract(h * 57.0))) * 1.3;
    let crumb = 0.6 * vnoise(p * 11.0) + 0.4 * vnoise(p * 37.0);
    let on = smoothstep(0.0, 0.05 + px, 0.05 + 0.09 * fract(h * 91.0) - length(e) * (0.45 + 1.1 * crumb)) * step(h, 0.22 * old);
    r.alb = mix(r.alb, vec3<f32>(0.085, 0.066, 0.036) * (0.7 + 0.6 * crumb), on * 0.7);
    let heap = smoothstep(0.62, 0.86, vnoise(p * 0.31 + 90.0) + 0.12 * (crumb - 0.5)) * old;
    if (heap > 0.0) {
        var all = 0.0;
        for (var k = 0; k < 3; k++) { all = max(all, straws(p, k, heap, px)); }
        r.alb = mix(r.alb, vec3<f32>(0.30, 0.235, 0.115), max(all * 0.85, heap * 0.12));
    }
    return r;
}
// earth that carts have gone over since anybody can remember. u: from the middle, half: to its edge
fn earth(p: vec2<f32>, u: f32, v: f32, half: f32, px: f32) -> Ground {
    let s = by_place(S_EARTH, p);
    let wide = vnoise(p * 0.19 + 3.0) * 0.6 + vnoise(p * 0.9) * 0.4;
    var o = laid(s, mix(vec3<f32>(0.125, 0.095, 0.064), vec3<f32>(0.20, 0.160, 0.112), wide));
    // two ruts for each direction, a metre and a half apart; between them the horse went
    let wander = 0.35 * (vnoise(vec2<f32>(v * 0.13, 5.0)) - 0.5);
    let l = abs(abs(u + wander) - half * select(0.42, 0.0, half < 3.0));
    let rut = bell((l - 0.72) / 0.13);
    let lip = bell((abs(l - 0.72) - 0.24) / 0.09);
    o.alb *= 1.0 - 0.42 * rut + 0.14 * lip;
    // water stands in them for days
    let hollow = rut * 0.7 + (vnoise(p * vec2<f32>(0.55, 0.7) + 11.0) - 0.42) * 1.1;
    let pool = smoothstep(0.47, 0.58, hollow);
    let damp = smoothstep(0.25, 0.50, hollow);
    o.alb *= 1.0 - 0.38 * damp;
    o.alb = mix(o.alb, vec3<f32>(0.058, 0.047, 0.034), pool);
    o.slope *= 1.0 - pool;
    o.rough = mix(o.rough, 0.08, pool);
    o.coat = pool;
    // weeds along the edges, where nobody drives
    let green = smoothstep(0.9, 0.2, half - abs(u) + 1.1 * (vnoise(p * 1.7) - 0.4)) * smoothstep(0.35, 0.6, vnoise(p * 0.45 + 21.0));
    let g_ = lawn(p, 0.9);
    o.alb = mix(o.alb, g_.alb, green * 0.9);
    o.slope = mix(o.slope, g_.slope, green * 0.6);
    return littered(o, p, px);
}
// round stones out of the river, rammed into sand
fn cobbled(p: vec2<f32>, px: f32) -> Ground {
    let s = by_place(S_COBBLES, p);
    let wide = vnoise(p * 0.23 + 8.0) * 0.6 + vnoise(p * 1.1) * 0.4;
    var o = laid(s, mix(vec3<f32>(0.125, 0.115, 0.100), vec3<f32>(0.195, 0.182, 0.160), wide));
    // where it has sunk, mud lies over them
    let mud = smoothstep(0.60, 0.78, vnoise(p * 0.37 + 50.0)) * 0.7;
    o.alb = mix(o.alb, vec3<f32>(0.105, 0.082, 0.056), mud * (1.0 - 0.6 * s.h));
    return littered(o, p, px);
}
fn setts(p: vec2<f32>, uv: vec2<f32>, px: f32) -> Ground { return hewn(by_way(S_SETTS, uv), p, uv, px); }
// (where there is no way to go along)
fn setts_here(p: vec2<f32>, px: f32) -> Ground { return hewn(by_place(S_SETTS, p), p, p, px); }
fn hewn(s: Stuff, p: vec2<f32>, uv: vec2<f32>, px: f32) -> Ground {
    let wide = vnoise(p * 0.21 + 2.0) * 0.6 + vnoise(p * 0.9) * 0.4;
    var o = laid(s, vec3<f32>(0.158, 0.152, 0.146) * (0.78 + 0.42 * wide));
    // here and there taken up and laid again with other stones
    let c = floor(uv / vec2<f32>(2.6, 7.0));
    let h = hash2(vec2<i32>(c) + vec2<i32>(3, 71));
    o.alb *= select(1.0, 0.78 + 0.5 * fract(h * 31.0), h < 0.16);
    o.rough = mix(o.rough, 0.45, smoothstep(0.4, 0.8, s.h) * 0.6);
    return littered(o, p, px);
}
// road paint: new it is white, the wheels take it off
fn painted(o: Ground, on: f32, p: vec2<f32>, tone: vec3<f32>, age: f32) -> Ground {
    var r = o;
    let grit = vnoise(p * 9.0) * 0.5 + vnoise(p * 31.0) * 0.5;
    let left = on * mix(1.0, smoothstep(0.18, 0.42, grit + 0.25 * vnoise(p * 0.6)), age);
    r.alb = mix(o.alb, tone * (0.86 + 0.2 * grit), left * 0.93);
    r.rough = mix(o.rough, 0.6, left);
    return r;
}
const WHITE_PAINT: vec3<f32> = vec3<f32>(0.60, 0.60, 0.58);
// the iron lid of a manhole: ring, and a pattern to keep feet from slipping. x: how much of it is there, y: how dark
fn lid(e: vec2<f32>, r: f32, px: f32) -> vec2<f32> {
    let l = length(e);
    let on = clamp((r - l) / px + 0.5, 0.0, 1.0);
    let rim = inside_of(l, r - 0.05, r - 0.035, px);
    let bars = max(dashes(e.x, 0.075, 0.03, px), dashes(e.y, 0.075, 0.03, px)) * step(l, r - 0.07);
    return vec2<f32>(on, max(rim, bars * 0.55) * on);
}
fn road(p: vec2<f32>, uv: vec2<f32>, t: Told, px: vec2<f32>) -> Ground {
    let u = uv.x;
    let v = uv.y;
    let key = f32(t.c.w & 1023u) * (1.0 / 1023.0);
    let half = t.a.x;
    let e = max(px.x, px.y);
    let lane = t.b.x;
    let part = t.b.y;
    let lanes = vec2<f32>(f32(t.c.y & 255u), f32((t.c.y >> 8u) & 255u));
    let parks = (t.c.z & 1u) != 0u;
    let cls = t.c.x;
    let left = part - lanes.y * lane;
    let edge = half - abs(u);
    let paved = (t.c.z >> 3u) & 3u;                           // as `Paving` has it: earth, cobbles, setts, asphalt
    let year = town.now.y;
    var o: Ground;
    switch (paved) {
        case 0u: { o = earth(p, u, v, half, e); }
        case 1u: { o = cobbled(p, e); }
        case 2u: { o = setts(p, uv, e); }
        default: { o = asphalt(p, uv, key, e); }
    }
    if (paved == 1u && cls == 3u) {
        // an old lane drains in its middle
        let mid = abs(u + 0.2 * (vnoise(vec2<f32>(v * 0.4, 2.0)) - 0.5));
        let wet_ = 1.0 - smoothstep(0.10, 0.34, mid);
        o.alb *= 1.0 - 0.45 * wet_;
        o.rough = mix(o.rough, 0.3, wet_ * 0.7);
    }
    let in_lanes = u > left && u < left + (lanes.x + lanes.y) * lane;
    // wheels polish two tracks in every lane, oil drips between them
    if (in_lanes && cls != 3u && paved == 2u) {
        // iron tyres have worn two tracks smooth
        let l = (fract((u - left) / lane) - 0.5) * lane;
        let track = bell((abs(l) - 0.72) / 0.20);
        o.alb *= 1.0 + 0.16 * track;
        o.rough -= 0.14 * track;
    }
    if (in_lanes && cls != 3u && paved == 3u) {
        let l = (fract((u - left) / lane) - 0.5) * lane;
        let wheel = (abs(l) - 0.78) / 0.30;
        let track = exp(-wheel * wheel);
        let near = max(1.0 - smoothstep(2.0, 26.0, abs(v - t.d.x)), 1.0 - smoothstep(2.0, 26.0, abs(v - t.d.y)));
        let drip = exp(-l * l / 0.1156) * (0.10 + 0.24 * near) * smoothstep(1908.0, 1945.0, year) * (0.6 + 0.8 * vnoise(vec2<f32>(u * 2.0, v * 0.45)));
        o.alb *= 1.0 + 0.10 * track - drip;
        o.rough -= 0.07 * track;
        // where lanes were laid side by side
        let joint = fract((u - left) / lane + 0.5) - 0.5;
        o.alb *= 1.0 - 0.35 * clamp((0.012 - abs(joint * lane + 0.03 * (vnoise(vec2<f32>(v * 0.7, 3.0)) - 0.5))) / e + 0.5, 0.0, 1.0) * min(0.024 / e, 1.0);
    }
    // what collects along the kerb: dust, leaves, damp
    let dirt = (1.0 - smoothstep(0.05, 0.55, edge + 0.25 * vnoise(vec2<f32>(v * 0.8, u)))) * (0.5 + 0.5 * vnoise(vec2<f32>(v * 2.3, 9.0)));
    o.alb = mix(o.alb, vec3<f32>(0.055, 0.048, 0.038), dirt * 0.6);
    if (cls != 3u && cls != 0u && paved > 0u) {
        // a channel of setts, and a drain in it every so often
        let s = by_way(S_SETTS, uv);
        let row = inside_of(edge, 0.0, 0.21, e);
        o.alb = mix(o.alb, vec3<f32>(0.19, 0.185, 0.175) * s.tone * (1.0 - 0.45 * dirt), row);
        o.slope = mix(o.slope, s.slope, row);
        let dv = (fract(v / 23.0 + key) - 0.5) * 23.0;
        let drain = boxed(vec2<f32>(edge - 0.23, dv), vec2<f32>(0.19, 0.24), e);
        o.alb = mix(o.alb, vec3<f32>(0.06, 0.056, 0.05) * (1.0 - 0.85 * dashes(dv, 0.06, 0.032, e) * inside_of(edge, 0.08, 0.38, e)), drain * step(1845.0, year));
    }
    if (cls == 4u) { return o; }
    // ---- paint: since there are enough cars to be told their side
    var m = 0.0;
    var line = 0.12;
    let approach = max(v - (t.d.y - 16.0), (t.d.x + 16.0) - v);  // more than 0: near where one waits
    let between = step(t.d.x, v) * step(v, t.d.y);
    if (cls == 0u) {
        m = max(m, max(inside_of(abs(u - left - 0.4), -0.08, 0.08, px.x), inside_of(abs(left + (lanes.x + lanes.y) * lane - 0.4 - u), -0.08, 0.08, px.x)));
    }
    if (cls != 3u && paved == 3u && year >= 1926.0) {
        if (lanes.x > 0.0 && lanes.y > 0.0) {
            if (cls == 2u) {
                // one broken line; whole where one waits
                m = max(m, inside_of(u - part, -0.06, 0.06, px.x) * select(dashes(v, 6.0, 3.0, px.y), 1.0, approach > 0.0) * between);
            } else {
                m = max(m, inside_of(abs(u - part), 0.08, 0.20, px.x) * between);
            }
        }
        if (lanes.x + lanes.y > 2.0) {
            let k = round((u - left) / lane);
            if (k > 0.5 && k < lanes.x + lanes.y - 0.5 && abs(k - lanes.y) > 0.5) {
                m = max(m, inside_of(u - left - k * lane, -0.06, 0.06, px.x) * select(dashes(v, 9.0, 3.0, px.y), 1.0, approach > 0.0) * between);
            }
        }
        if (parks && year >= 1958.0) {
            // a line beside the cars that stand there, and a mark between each two
            let to = half - 2.15;
            let mid = step(t.d.z - 0.05, v) * step(v, t.d.w + 0.05);
            m = max(m, inside_of(abs(u), to - 0.05, to + 0.05, px.x) * mid * 0.85);
            m = max(m, inside_of(abs(u), to, to + 0.75, px.x) * dashes(v - t.a.z, 5.9, 0.10, px.y) * mid * 0.85);
        }
        // the line where one waits, and arrows before it
        for (var k = 0u; k < 2u; k++) {
            let on = select(t.b.w, t.b.z, k == 0u) > 0.0 || ((t.c.z >> (1u + k)) & 1u) != 0u;
            if (!on) { continue; }
            let stop = select(t.d.y, t.d.x, k == 0u);
            let mine = select(u > part + 0.1, u < part - 0.1, k == 0u);
            if (mine && in_lanes) {
                m = max(m, inside_of(v - stop, -0.2, 0.2, px.y));
                let n = select(lanes.x, lanes.y, k == 0u);
                let l = (fract((u - left) / lane) - 0.5) * lane * select(1.0, -1.0, k == 0u);
                let back = select(stop - v, v - stop, k == 0u) - 5.0;
                if (n > 1.0 && year >= 1955.0 && back > -0.2 && back < 4.4) {
                    // straight on, or to the side in the lane at the edge
                    let first = select(u > part + (lanes.x - 1.0) * lane, u < part - (lanes.y - 1.0) * lane, k == 0u);
                    var a = inside_of(l, -0.08, 0.08, px.x) * inside_of(back, 1.3, 4.2, px.y);
                    a = max(a, clamp((0.42 * back / 1.3 - abs(l)) / e + 0.5, 0.0, 1.0) * inside_of(back, 0.0, 1.3, px.y) * min(0.4 / e, 1.0));
                    if (first) {
                        a = max(a, inside_of(back + l * 0.4, 2.7, 2.95, px.y) * inside_of(l, 0.0, 0.55, px.x));
                        a = max(a, clamp((0.36 - 0.8 * (l - 0.45) - abs(back - 2.62)) / e + 0.5, 0.0, 1.0) * inside_of(l, 0.45, 0.90, px.x) * min(0.4 / e, 1.0));
                    }
                    m = max(m, a);
                }
            }
        }
        // where people cross: broad stripes along the way of the cars
        for (var k = 0u; k < 2u; k++) {
            let w = select(t.b.w, t.b.z, k == 0u);
            if (w <= 0.0) { continue; }
            let from_ = select(v - t.a.z, t.a.w - v, k == 1u) - 0.7;
            m = max(m, inside_of(from_, 0.0, w, px.y) * dashes(u, 1.0, 0.5, px.x) * step(abs(floor(u) + 0.5), half - 0.6));
        }
    }
    o = painted(o, m, p, WHITE_PAINT, 0.55 + 0.4 * fract(key * 7.0));
    // lids of the pipes under it, some way from one another, never in one line
    if (cls != 0u && paved > 1u && year >= 1862.0) {
        let c = floor(v / 34.0);
        let h = hash2(vec2<i32>(i32(c), i32(t.c.w & 0xffffu)));
        let e2 = vec2<f32>(u - part - lane * (0.5 + 0.3 * (fract(h * 17.0) - 0.5)) * select(1.0, -1.0, h < 0.5), v - (c + 0.2 + 0.6 * fract(h * 71.0)) * 34.0);
        if (max(abs(e2.x), abs(e2.y)) < 0.7) {
            let ring = boxed(e2, vec2<f32>(0.55, 0.55), e);
            o.alb = mix(o.alb, o.alb * 0.72, ring);
            let i = lid(e2, 0.36, e);
            o.alb = mix(o.alb, vec3<f32>(0.070, 0.062, 0.055) * (1.0 - 0.75 * i.y), i.x);
            o.rough = mix(o.rough, 0.5, i.x);
        }
    }
    return o;
}
// ---- pavements: flags, in some streets small stones along the kerb, worn, mended and trodden on
fn pavement(p: vec2<f32>, uv: vec2<f32>, t: Told, px: f32) -> Ground {
    let key = t.c.w;
    let out = abs(uv.x) - t.a.x;                              // from the kerb
    let sort = (key >> 10u) & 7u;
    var o: Ground;
    let paved = (t.c.z >> 3u) & 3u;
    let year = town.now.y;
    if (paved == 0u) {
        // nothing but trodden earth, with a few planks and stones to step on
        o = earth(p, 9.0, uv.y, 99.0, px);
        return o;
    }
    if (paved == 1u) {
        o = cobbled(p * 1.35, px);
        // a row of flags for those who have shoes to keep clean
        let l = abs(out - t.a.y * 0.52);
        let s = by_way_turned(S_SLABS, uv);
        let on = inside_of(l, -1.0, 0.44, px) * step(1.6, t.a.y);
        let own = hash2(vec2<i32>(i32(floor(uv.y / 0.6)), 77));
        o.alb = mix(o.alb, vec3<f32>(0.27, 0.255, 0.225) * s.tone * (0.75 + 0.4 * own) * (1.0 - 0.6 * dashes(uv.y, 0.6, 0.02, px)), on);
        o.slope = mix(o.slope, s.slope, on);
        return o;
    }
    let s = by_way_turned(S_SLABS, uv);
    var tint = vec3<f32>(0.33, 0.325, 0.31);
    if (sort < 2u) { tint = vec3<f32>(0.37, 0.345, 0.31); } else if (sort == 2u) { tint = vec3<f32>(0.27, 0.275, 0.28); }
    o = laid(s, tint);
    // no two flags of one age: some were laid again
    let row = floor(uv.x / 0.4);
    let flag = vec2<f32>(floor(uv.y / 0.6 + 0.5 * (row - 2.0 * floor(row * 0.5))), row);
    let own = hash2(vec2<i32>(flag));
    o.alb *= 0.90 + 0.18 * own;
    if (own > 0.985) { o.alb *= 0.72; }
    if (out < 0.62 && sort != 4u) {
        // a band of setts behind the kerb
        let b = by_way(S_SETTS, uv);
        let on = inside_of(out, 0.0, 0.55, px);
        o.alb = mix(o.alb, vec3<f32>(0.21, 0.205, 0.20) * b.tone, on);
        o.slope = mix(o.slope, b.slope, on);
    }
    // plates with knobs where people cross, for those who cannot see
    for (var k = 0u; k < 2u; k++) {
        let w = select(t.b.w, t.b.z, k == 0u);
        let from_ = select(uv.y - t.a.z, t.a.w - uv.y, k == 1u) - 0.7;
        if (w > 0.0 && year >= 1988.0 && from_ > -0.1 && from_ < w + 0.1 && out < 0.85) {
            let on = inside_of(from_, 0.1, w - 0.1, px) * inside_of(out, 0.15, 0.75, px);
            let c = (fract(uv / 0.0667) - 0.5) * 0.0667;
            let knob = clamp((0.013 - length(c)) / max(px, 0.002) + 0.5, 0.0, 1.0) * clamp(1.5 - px * 40.0, 0.0, 1.0);
            let joint = max(dashes(uv.x, 0.4, 0.008, px), dashes(uv.y, 0.4, 0.008, px));
            o.alb = mix(o.alb, vec3<f32>(0.46, 0.43, 0.36) * (0.86 + 0.3 * knob) * (1.0 - 0.5 * joint), on);
            o.slope *= 1.0 - on;
        }
    }
    // trodden dirt, spots of old gum, damp near the houses
    let n = vnoise(p * 0.7) * 0.55 + vnoise(p * 2.9 + 40.0) * 0.45;
    o.alb *= 0.82 + 0.30 * n;
    if (px < 0.03 && year >= 1950.0) {
        let c = floor(p / 0.42);
        let h = hash2(vec2<i32>(c));
        let q = (fract(p / 0.42) - 0.2 - 0.6 * vec2<f32>(fract(h * 31.0), fract(h * 83.0))) * 0.42;
        o.alb *= 1.0 - 0.42 * clamp((0.008 + 0.016 * fract(h * 7.0) - length(q * vec2<f32>(1.0, 1.2))) / px + 0.5, 0.0, 1.0) * step(h, 0.30);
    }
    let wall = t.a.y - out;
    o.alb *= 1.0 - 0.24 * (1.0 - smoothstep(0.0, 0.45, wall + 0.2 * n));
    // a lid now and then
    let c = floor(uv.y / 17.0);
    let h = hash2(vec2<i32>(i32(c), i32(key >> 5u) + select(0, 7, uv.x > 0.0)));
    if (h < 0.55 && year >= 1885.0) {
        let q = vec2<f32>(out - t.a.y * (0.45 + 0.25 * fract(h * 29.0)), uv.y - (c + 0.5) * 17.0);
        let half = select(vec2<f32>(0.30, 0.30), vec2<f32>(0.22, 0.42), fract(h * 13.0) > 0.5);
        let on = boxed(q, half, px);
        let rim = on - boxed(q, half - 0.02, px);
        o.alb = mix(o.alb, vec3<f32>(0.085, 0.078, 0.07) * (1.0 - 0.4 * dashes(q.x + q.y, 0.05, 0.02, px)), on);
        o.alb = mix(o.alb, vec3<f32>(0.03), rim);
    }
    return o;
}
fn kerb(p: vec2<f32>, uv: vec2<f32>, px: f32) -> Ground {
    let s = by_way(S_CONCRETE, uv);
    var o = laid(s, vec3<f32>(0.30, 0.295, 0.285));
    let own = hash2(vec2<i32>(i32(floor(uv.y)), 5));
    o.alb *= (0.84 + 0.26 * own) * (0.80 + 0.35 * vnoise(p * 1.9));
    o.alb *= 1.0 - 0.6 * dashes(uv.y - 0.5, 1.0, 0.014, px);
    return o;
}
// ---- the ground of a building
fn yard(p: vec2<f32>, q: vec2<f32>, t: Told, px: f32) -> Ground {
    let key = f32(t.c.y & 1023u) * (1.0 / 1023.0);
    let build = t.a.zw;                                       // half of the house on it
    let front = q.y - build.y;                                // more than 0: between the house and the street
    let cover = t.c.x;
    if (cover == 2u) {
        var o = asphalt(p, q, key, px);
        o.alb *= 1.15;
        // places for cars wherever there is room
        let room = t.a.y - build.y;
        if (room > 5.5 && front > 0.0) { o = painted(o, dashes(q.x, 2.6, 0.10, px) * inside_of(front, room - 5.2, room - 0.3, px) * step(abs(q.x), (floor((t.a.x - 1.4) / 2.6) + 0.5) * 2.6 + 0.06), p, WHITE_PAINT, 0.8); }
        return o;
    }
    if (cover == 0u || cover == 4u) {
        var o = lawn(p, 0.35);
        // a path to the door, a drive beside the house, a strip along its foot
        let slabs = by_way_turned(S_SLABS, q);
        var way = inside_of(q.x - (key - 0.5) * 0.6, -0.75, 0.75, px) * step(0.0, front);
        if (cover == 4u) { way = max(way, inside_of(abs(q.x), build.x + 0.4, build.x + 3.4, px) * step(0.0, q.x * select(1.0, -1.0, key > 0.5)) * step(-build.y, q.y)); }
        let foot = max(abs(q.x) - build.x, abs(q.y) - build.y);
        way = max(way, inside_of(foot, -1.0, 0.45, px));
        o.alb = mix(o.alb, vec3<f32>(0.29, 0.28, 0.26) * slabs.tone, way);
        o.slope = mix(o.slope, slabs.slope, way);
        o.rough = mix(o.rough, slabs.rough, way);
        return o;
    }
    if (cover == 1u) {
        // large pale flags with darker bands between
        let s = by_way(S_TERRAZZO, q * 0.75);
        var o = laid(s, vec3<f32>(0.36, 0.35, 0.335));
        let band = max(dashes(q.x, 4.8, 0.4, px), dashes(q.y, 4.8, 0.4, px));
        let own = hash2(vec2<i32>(floor(q / 0.8)));
        o.alb *= (0.90 + 0.15 * own) * mix(1.0, 0.62, band) * (0.86 + 0.24 * vnoise(p * 0.8));
        o.rough = 0.75;
        return o;
    }
    if (cover == 5u) {
        // paved in front and along its foot; all over only where carts are loaded and people come and go
        let works = (0x7f380u >> t.c.z & 1u) != 0u;           // (Market, Mall, Hotel, and from Civic on)
        let foot = max(abs(q.x) - build.x, abs(q.y) - build.y);
        if (works || front > 0.0 || foot < 1.3 + 0.4 * vnoise(p * 0.7)) { return setts(p, q, px); }
        return behind(p, 0.28, 9.0, px);
    }
    if (cover == 6u) { return earth(p, 0.5, q.y, 1.6 + 2.0 * vnoise(p * 0.4), px); }
    var o = laid(by_way(S_CONCRETE, q), vec3<f32>(0.24, 0.235, 0.225));
    o.alb *= (0.78 + 0.4 * vnoise(p * 0.6)) * (1.0 - 0.5 * max(dashes(q.x, 3.0, 0.02, px), dashes(q.y, 3.0, 0.02, px)));
    return o;
}
// inside a block: beds of cabbage and trodden earth as long as people live from them, later grass, and courts for cars
// (built: how much of the block has houses on it; off: how far it is to the pavement)
fn behind(p: vec2<f32>, built: f32, off: f32, px: f32) -> Ground {
    let year = town.now.y;
    // before houses that stand close to the street the pavement goes on to their walls
    if (built > 0.15 && off < 2.6 && year >= 1840.0) {
        if (year < 1915.0) { return setts_here(p, px); }
        var f = laid(by_place(S_SLABS, p), vec3<f32>(0.27, 0.26, 0.245));
        f.alb *= 0.80 + 0.3 * vnoise(p * 0.6);
        return f;
    }
    // the closer the houses stand, the more feet and the less grass
    let close = smoothstep(0.18, 0.32, built);
    let cell = floor(p / 13.0);
    let h = hash2(vec2<i32>(cell) + vec2<i32>(91, 7));
    let tidy = smoothstep(1945.0, 1975.0, year);
    var o = earth(p, 9.0, 0.0, 99.0, px);
    let l = lawn(p, 1.0);
    let green = mix(smoothstep(0.44, 0.60, vnoise(p * 0.27 + 5.0) * 0.7 + vnoise(p * 1.3) * 0.3 - 0.07 * close), 1.0, tidy);
    o = Ground(mix(o.alb, l.alb, green), mix(o.slope, l.slope, green), mix(o.rough, l.rough, green), mix(o.ao, l.ao, green), o.coat * (1.0 - green));
    let q = (fract(p / 13.0) - 0.5) * 13.0;
    if (h < 0.42 * (1.0 - tidy)) {
        // a bed: rows of what grows there, earth between
        let half = vec2<f32>(3.0 + 2.6 * fract(h * 37.0), 2.4 + 2.4 * fract(h * 71.0));
        let on = boxed(q, half, max(px, 0.12));
        let u = select(q.x, q.y, fract(h * 113.0) > 0.5);
        let v = select(q.y, q.x, fract(h * 113.0) > 0.5);
        let row = 0.5 + 0.5 * cos(u * (6.2832 / 0.62));
        let leaf = smoothstep(0.42, 0.75, row * (0.55 + 0.9 * vnoise(vec2<f32>(u * 3.0, v * 3.4) + h * 90.0))) * clamp(1.5 - px * 2.5, 0.35, 1.0);
        let soil = by_place(S_EARTH, p * 1.7);
        let bed = mix(vec3<f32>(0.066, 0.046, 0.030) * soil.tone, mix(vec3<f32>(0.060, 0.105, 0.028), vec3<f32>(0.085, 0.125, 0.060), fract(h * 53.0)) * (0.7 + 0.6 * vnoise(p * 7.0)), leaf);
        o.alb = mix(o.alb, bed, on);
        o.slope = mix(o.slope, soil.slope * (1.0 - leaf), on);
        o.coat *= 1.0 - on;
    } else if (tidy > 0.0 && h > mix(0.72, 0.50, close)) {
        // a court with cars and bins
        let a = asphalt(p, p, h, px);
        let on = boxed(q, vec2<f32>(6.6, 6.6), px) * tidy;
        o = Ground(mix(o.alb, a.alb * 1.1, on), mix(o.slope, a.slope, on), mix(o.rough, a.rough, on), 1.0, o.coat * (1.0 - on));
    }
    return o;
}
fn lawn(p: vec2<f32>, wild: f32) -> Ground {
    let s = by_place(S_LAWN, p);
    let n = vnoise(p * 0.13) * 0.6 + vnoise(p * 0.9 + 5.0) * 0.4;
    var o = laid(s, mix(vec3<f32>(0.055, 0.095, 0.022), vec3<f32>(0.105, 0.115, 0.040), n * wild * 1.6));
    // (its own colours are in the picture of it: blades green, dry ones pale)
    o.alb *= 0.75 + 0.5 * n;
    o.slope *= 1.4;
    return o;
}
// ---- parks, squares, water, rails, pitches
fn area(p: vec2<f32>, t: Told, px: f32) -> Ground {
    let d = p - t.a.xy;
    let q = vec2<f32>(dot(d, t.b.xy), dot(d, vec2<f32>(-t.b.y, t.b.x)));
    let half = t.a.zw;
    let key = f32(t.c.y & 1023u) * (1.0 / 1023.0);
    switch (t.c.x) {
        case 0u: {
            var o = lawn(p, 0.6);
            // a walk round inside the edge, two across it, a round place where they meet
            let r = min(half.x, half.y) * 0.45;
            let b = abs(q) - (half - 5.0 - r);
            let loop_ = abs(length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - r);
            let bend = q + vec2<f32>(sin(q.y * 0.09 + key * 6.0), sin(q.x * 0.08 + key * 9.0)) * 1.6;
            var way = min(loop_ - 1.4, min(abs(bend.x * half.y - bend.y * half.x), abs(bend.x * half.y + bend.y * half.x)) / length(half) - 1.2);
            way = min(way, length(q) - 6.0);
            let ragged = way + 0.10 * (vnoise(p * 3.0) - 0.5);
            let on = clamp(-ragged / px + 0.5, 0.0, 1.0);
            let s = by_place(S_GRAVEL, p * 1.6);
            let g_ = vec3<f32>(0.30, 0.265, 0.205) * s.tone * (0.82 + 0.3 * vnoise(p * 0.7));
            o.alb = mix(o.alb * (1.0 - 0.35 * (1.0 - smoothstep(0.0, 0.5, abs(ragged)))), g_, on);
            o.slope = mix(o.slope, s.slope * 0.5, on);
            return o;
        }
        case 1u: {
            // setts, with bands of pale stone in a net and rings about the middle
            if (town.now.y < 1862.0) { return cobbled(p, px); }
            let s = by_place(S_SETTS, q);
            var o = laid(s, vec3<f32>(0.20, 0.19, 0.175));
            let l = length(q);
            var band = max(dashes(q.x + 3.5, 7.0, 0.5, px), dashes(q.y + 3.5, 7.0, 0.5, px)) * step(9.5, l);
            band = max(band, max(inside_of(l, 9.0, 9.5, px), inside_of(l, 5.0, 5.4, px)));
            let b = by_place(S_CONCRETE, q);
            o.alb = mix(o.alb, vec3<f32>(0.42, 0.40, 0.36) * b.tone, band) * (0.80 + 0.34 * vnoise(p * 0.5));
            o.slope = mix(o.slope, b.slope, band);
            return o;
        }
        case 2u: {
            let tm = g.cam_pos.w;
            let w = vec2<f32>(vnoise(p * 0.9 + tm * 0.5) - 0.5, vnoise(p * 0.8 - tm * 0.4 + 30.0) - 0.5) * 0.10 + vec2<f32>(vnoise(p * 3.1 + tm) - 0.5, vnoise(p * 2.7 - tm + 11.0) - 0.5) * 0.05;
            return Ground(vec3<f32>(0.012, 0.020, 0.018), w * clamp(1.0 - px * 1.5, 0.0, 1.0), 0.10, 1.0, 1.0);
        }
        case 3u: {
            // stones, sleepers and rails, a pair of them every five metres
            var o = laid(by_place(S_GRAVEL, p), vec3<f32>(0.17, 0.155, 0.14));
            let y = (fract(q.y / 5.0) - 0.5) * 5.0;
            let tie = dashes(q.x, 0.65, 0.25, px) * inside_of(y, -1.3, 1.3, px);
            o.alb = mix(o.alb, vec3<f32>(0.20, 0.195, 0.185), tie * 0.9);
            let rail = inside_of(abs(y), 0.70, 0.775, px);
            o.alb = mix(o.alb, vec3<f32>(0.22, 0.17, 0.14), rail);
            o.coat = rail * 0.4;
            return o;
        }
        case 4u: {
            // a pitch with its lines, a running track round it if there is room
            var o = lawn(p, 0.25);
            let f = min(half * 0.72, vec2<f32>(52.0, 34.0));
            o.alb *= 1.0 + 0.10 * step(0.5, fract(q.x / 10.4));
            var m = max(boxed(q, f, px) - boxed(q, f - 0.12, px), inside_of(q.x, -0.06, 0.06, px) * step(abs(q.y), f.y));
            m = max(m, inside_of(length(q), 9.09, 9.21, px));
            let b = vec2<f32>(f.x - abs(q.x), abs(q.y));
            m = max(m, max(inside_of(b.x, 16.4, 16.52, px) * step(b.y, 20.1), inside_of(b.y, 20.04, 20.16, px) * step(b.x, 16.5) * step(0.0, b.x)));
            o.alb = mix(o.alb, vec3<f32>(0.6), m * 0.9);
            let r = length(max(abs(q) - f + 6.0, vec2<f32>(0.0))) - 8.5;
            let track = inside_of(r, 0.0, 6.2, px);
            o.alb = mix(o.alb, vec3<f32>(0.21, 0.065, 0.040) * (0.85 + 0.3 * vnoise(p * 1.3)), track);
            o.alb = mix(o.alb, vec3<f32>(0.6), dashes(r, 1.22, 0.05, px) * track);
            return o;
        }
        default: {
            var o = laid(by_place(S_GRAVEL, p * 0.8), vec3<f32>(0.17, 0.135, 0.095));
            let grown = smoothstep(0.42, 0.62, vnoise(p * 0.22) * 0.7 + vnoise(p * 1.4) * 0.3);
            let l = lawn(p, 1.0);
            o.alb = mix(o.alb, l.alb, grown);
            o.slope = mix(o.slope, l.slope, grown);
            return o;
        }
    }
}
@fragment
fn fs_ground(in: GV) -> @location(0) vec4<f32> {
    let kind = in.tag & 255u;
    let id = in.tag >> 8u;
    let xz = in.p.xz;
    dxz = vec4<f32>(dpdx(xz), dpdy(xz));
    duv = vec4<f32>(dpdx(in.uv), dpdy(in.uv));
    let e = max(length(vec4<f32>(dxz)) * 0.7, 1.0e-4);
    let along = max(vec2<f32>(length(duv.xz), length(duv.yw)), vec2<f32>(1.0e-4));
    var o: Ground;
    let n = normalize(in.n.xyz);
    if (kind == G_ROAD) {
        o = road(xz, in.uv, ways[id], along);
    } else if (kind == G_CROSSING) {
        switch ((ways[id].c.z >> 3u) & 3u) {
            case 0u: { o = earth(xz, 9.0, 0.0, 99.0, e); }
            case 1u: { o = cobbled(xz, e); }
            case 2u: { o = setts_here(xz, e); }
            default: { o = asphalt(xz, xz, 0.37, e); }
        }
        if (town.now.y >= 1862.0) {
            let l = lid(xz - floor(xz / 41.0) * 41.0 - 17.0, 0.36, e);
            o.alb = mix(o.alb, vec3<f32>(0.07, 0.062, 0.055) * (1.0 - 0.75 * l.y), l.x);
        }
    } else if (kind == G_KERB) {
        o = kerb(xz, in.uv, along.y);
        o.slope = vec2<f32>(0.0);
    } else if (kind == G_PAVEMENT || kind == G_PATH) {
        o = pavement(xz, in.uv, ways[id], max(along.x, along.y));
    } else if (kind == G_YARD) {
        o = yard(xz, in.uv, ways[way_first.x + id], max(along.x, along.y));
    } else if (kind == G_AREA) {
        o = area(xz, ways[way_first.y + id], e);
    } else if (kind == G_BLOCK) {
        o = behind(xz, in.uv.x, in.uv.y, e);
    } else if (kind == G_BANK && in.uv.x > 0.0) {
        o = behind(xz, in.uv.x, in.uv.y, e);
    } else if (kind == G_BANK) {
        // rough grass, and bare earth where it is steep
        o = lawn(xz, 1.0);
        let bare = smoothstep(0.35, 0.75, vnoise(xz * 0.55) * 0.7 + vnoise(xz * 2.3 + 9.0) * 0.4 + (0.9 - n.y) * 0.8);
        o.alb = mix(o.alb, vec3<f32>(0.115, 0.088, 0.060) * (0.7 + 0.6 * vnoise(xz * 3.1)), bare * 0.7);
    } else {
        // the side of the city towards lower land; of a bridge with its arches
        let at = vec2<f32>(xz.x + xz.y, in.p.y);
        dxz = vec4<f32>(dpdx(at), dpdy(at));
        if (in.uv.x > 0.5) {
            o = laid(by_place(S_ASHLAR, at), vec3<f32>(0.25, 0.235, 0.205));
            let q = vec2<f32>(xz.x * n.z - xz.y * n.x, in.uv.y + 1.75);
            let x = q.x - 7.0 * round(q.x / 7.0);
            let arch = clamp((1.0 - length(vec2<f32>(x / 2.75, max(q.y, 0.0) / 1.35))) * 1.3 / max(along.y, 0.005) + 0.5, 0.0, 1.0);
            o.alb *= 1.0 - 0.94 * arch;
            o.rough = mix(o.rough, 1.0, arch);
        } else {
            o = laid(by_place(S_CONCRETE, at), vec3<f32>(0.22, 0.21, 0.20));
        }
    }
    // (stones and joints stand out the same whichever way the street runs: seen from above their relief is all the eye gets)
    let nn = select(sloped(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, -1.0), n, o.slope), n, n.y < 0.5);
    let s = Skin(o.alb, nn, o.rough, o.ao, o.coat, 0.0, vec3<f32>(0.0));
    return vec4<f32>(city_light(s, in.rel, in.p, n, in.n.w, in.pos.xy), 1.0);
}
