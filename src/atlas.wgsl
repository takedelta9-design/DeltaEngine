// The map of the people (atlas.rs): the land from above, and on it fields, rivers, paths, streets and houses, each there from its day until its day
const LONG: f32 = 262144.0; // metres from side to side, then it begins again
struct U {
    mid: vec2<f32>, // metres: the middle of what is shown
    mpp: f32,       // metres in a pixel
    day: f32,
    rect: vec4<f32>, // where the map is in the window, pixels
    win: vec2<f32>,
    time: f32,
    show: f32,
    tone: array<vec4<f32>, 6>, // paths, streets, homes, businesses, the rest, rivers: how it is coloured, how much of it shows
    flat_light: f32,
    grey: f32, // how much colour the land loses
    pad: vec2<f32>,
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var land: texture_2d<f32>;
@group(0) @binding(2) var light: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
@group(0) @binding(4) var high: texture_2d<u32>; // heights and lakes, one for every 64 m (landmap.rs)

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), w.x), mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
fn clip(px: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(px.x / u.win.x * 2.0 - 1.0, 1.0 - px.y / u.win.y * 2.0, 0.0, 1.0);
}
fn at(px: vec2<f32>) -> vec2<f32> {
    return u.mid + (px - u.rect.xy - u.rect.zw * 0.5) * u.mpp;
}
// a point of the land between its texels, round instead of in squares
fn smooth_land(p: vec2<f32>) -> vec3<f32> {
    let n = vec2<f32>(textureDimensions(land));
    let x = p / LONG * n - 0.5;
    let i = floor(x);
    let f = x - i;
    let w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
    let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let w3 = f * f * f / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let a = w0 + w1;
    let b = w2 + w3;
    let p0 = (i - 0.5 + w1 / a) / n;
    let p1 = (i + 1.5 + w3 / b) / n;
    return a.y * (a.x * textureSampleLevel(land, smp, p0, 0.0).rgb + b.x * textureSampleLevel(land, smp, vec2<f32>(p1.x, p0.y), 0.0).rgb)
        + b.y * (a.x * textureSampleLevel(land, smp, vec2<f32>(p0.x, p1.y), 0.0).rgb + b.x * textureSampleLevel(land, smp, p1, 0.0).rgb);
}
// how many metres above the water next to it, and which way it rises
fn shore(p: vec2<f32>) -> vec3<f32> {
    let x = p / 64.0 - 0.5;
    let i = floor(x);
    let f = x - i;
    let c = vec2<i32>(i);
    let a = f * (f * (1.0 - 0.5 * f) - 0.5);
    let b = 1.0 + f * f * (1.5 * f - 2.5);
    let d = f * (0.5 + f * (2.0 - 1.5 * f));
    let e = f * f * (0.5 * f - 0.5);
    let da = 2.0 * f - 1.5 * f * f - 0.5;
    let db = 4.5 * f * f - 5.0 * f;
    let dd = 0.5 + 4.0 * f - 4.5 * f * f;
    let de = 1.5 * f * f - f;
    var h = vec3<f32>(0.0);
    var lake = 0u;
    for (var j = 0; j < 4; j++) {
        let y = vec4<f32>(a.y, b.y, d.y, e.y)[j];
        let dy = vec4<f32>(da.y, db.y, dd.y, de.y)[j];
        for (var k = 0; k < 4; k++) {
            let t = textureLoad(high, (c + vec2<i32>(k - 1, j - 1)) & vec2<i32>(4095), 0).rg;
            let z = f32(t.r) * (6500.0 / 65535.0) - 1500.0;
            h += z * vec3<f32>(vec4<f32>(a.x, b.x, d.x, e.x)[k] * y, vec4<f32>(da.x, db.x, dd.x, de.x)[k] * y / 64.0, vec4<f32>(a.x, b.x, d.x, e.x)[k] * dy / 64.0);
            if ((j == 1 || j == 2) && (k == 1 || k == 2)) {
                lake = max(lake, t.g);
            }
        }
    }
    h.x -= select(0.0, f32(lake) * (6500.0 / 65535.0) - 1500.0, lake > 0u);
    return h;
}
// metres to the water's edge, and the way from it
fn edge(p: vec2<f32>) -> vec3<f32> {
    let s = shore(p);
    let g = max(length(s.yz), 1e-4);
    return vec3<f32>(s.x / g, s.yz / g);
}
fn quiet(c: vec3<f32>) -> vec3<f32> {
    return mix(c, vec3<f32>(dot(c, vec3<f32>(0.3, 0.55, 0.15))) * vec3<f32>(0.80, 0.82, 0.84), u.grey);
}

@vertex
fn vs_land(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return clip(u.rect.xy + u.rect.zw * vec2<f32>(f32(i & 1u), f32(i >> 1u)));
}
@fragment
fn fs_land(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = at(pos.xy);
    let far = textureSample(land, smp, p / LONG).rgb;
    var c = far;
    var rough = 0.30;
    if (u.mpp < 64.0) {
        // the colours come from a point well on its own side of the water's edge
        let e = edge(p);
        let dry = smooth_land(p + e.yz * clamp(76.0 - e.x, 0.0, 120.0));
        let wet = smooth_land(p - e.yz * clamp(76.0 + e.x, 0.0, 120.0));
        c = mix(wet, dry, clamp(e.x / u.mpp + 0.5, 0.0, 1.0));
        rough = select(0.10, 0.30, e.x > 0.0);
        c = mix(c, far, smoothstep(34.0, 64.0, u.mpp));
    }
    // close by there is more to a meadow than one colour
    let near = 1.0 - smoothstep(3.0, 14.0, u.mpp);
    if (near > 0.0) {
        let q = p - floor(p / 8192.0) * 8192.0;
        let g = (noise(q / 37.0) - 0.5) * 0.5 + (noise(q / 11.0) - 0.5) * 0.3 + (noise(q / 3.1) - 0.5) * 0.25 * (1.0 - smoothstep(0.8, 2.5, u.mpp));
        c *= 1.0 + g * rough * near;
    }
    return vec4<f32>(quiet(c), u.show);
}

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,                         // pixels from its middle, along and across
    @location(1) @interpolate(flat) half: vec2<f32>,    // pixels: half as long, half as wide
    @location(2) @interpolate(flat) col: vec4<f32>,
    @location(3) @interpolate(flat) form: u32,
    @location(4) @interpolate(flat) seed: vec2<f32>,
}
@vertex
fn vs_shape(@builtin(vertex_index) i: u32, @location(0) a: vec2<f32>, @location(1) b: vec2<f32>, @location(2) size: vec2<f32>, @location(3) days: vec2<f32>, @location(4) col: vec4<f32>, @location(5) kind: u32) -> V {
    var o: V;
    let tone = u.tone[min(kind >> 8u, 5u)];
    let form = kind & 255u;
    let off = a - u.mid;
    let p = (off - LONG * round(off / LONG)) / u.mpp;
    let way = b - a;
    let along = (way - LONG * round(way / LONG)) / u.mpp;
    let long = length(along);
    let dir = select(vec2<f32>(1.0, 0.0), along / max(long, 1e-6), long > 1e-6);
    let wide = max(size.x / u.mpp, size.y);
    var half = vec2<f32>(long * 0.5, wide);
    if (form == 1u || form == 5u) {
        half.x = max(half.x, size.y);
    }
    let room = half + vec2<f32>(select(wide, 0.0, form == 1u || form == 5u), 0.0) + 1.5;
    let mid = p + along * 0.5;
    o.pos = vec4<f32>(2.0, 2.0, 0.0, 1.0);
    if (u.day < days.x || u.day >= days.y || tone.a <= 0.0 || any(abs(mid) > u.rect.zw * 0.5 + room.x + room.y)) {
        return o;
    }
    let c = (vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0) * room;
    o.pos = clip(u.rect.xy + u.rect.zw * 0.5 + mid + dir * c.x + vec2<f32>(-dir.y, dir.x) * c.y);
    o.at = c;
    o.half = half;
    o.form = form;
    o.seed = a;
    // what was just built is brighter for a while
    let fresh = select(0.0, 1.0 - smoothstep(0.0, 500.0, u.day - days.x), form == 1u && u.day < 109000.0);
    o.col = vec4<f32>(mix(col.rgb * tone.rgb, vec3<f32>(1.0, 0.95, 0.8), fresh * 0.6), col.a * tone.a);
    return o;
}
// cleared land around a place, in pieces of their own colours
fn fields(v: V) -> vec4<f32> {
    let m = v.at * u.mpp;
    let r = v.half.y * u.mpp;
    let here = v.seed + m - floor((v.seed + m) / LONG) * LONG;
    let d = length(m) + r * 0.5 * (noise(here / 620.0) - 0.5);
    var a = 1.0 - smoothstep(r * 0.58, r * 0.74, d);
    if (a <= 0.003) {
        return vec4<f32>(0.0);
    }
    if (u.mpp < 64.0) {
        a *= smoothstep(12.0, 40.0 + u.mpp, edge(here).x);
    } else {
        let under = textureSampleLevel(land, smp, here / LONG, 0.0).rgb;
        a *= 1.0 - smoothstep(1.02, 1.25, under.b / max(under.r, 0.01));
    }
    // (the same pieces for every place: where the land of two meets it is one)
    var q = here + (vec2<f32>(noise(here / 1700.0), noise(here / 1700.0 + 37.0)) - 0.5) * 900.0;
    q.x += floor(q.y / 120.0) * 67.0;
    let cell = floor(q / vec2<f32>(190.0, 120.0));
    let h = hash(cell);
    var c = vec3<f32>(0.74, 0.65, 0.39);
    c = select(c, vec3<f32>(0.50, 0.56, 0.29), h > 0.30);
    c = select(c, vec3<f32>(0.63, 0.63, 0.35), h > 0.55);
    c = select(c, vec3<f32>(0.53, 0.43, 0.30), h > 0.78);
    let e = min(fract(q / vec2<f32>(190.0, 120.0)), 1.0 - fract(q / vec2<f32>(190.0, 120.0))) * vec2<f32>(190.0, 120.0);
    let rows = 1.0 + 0.06 * sin(q.y * 1.05 + h * 6.0) * (1.0 - smoothstep(0.8, 2.0, u.mpp));
    c *= rows * mix(1.0, 0.72, (1.0 - smoothstep(2.0, 6.0, min(e.x, e.y))) * (1.0 - smoothstep(3.0, 10.0, u.mpp)));
    c = mix(c, vec3<f32>(0.59, 0.57, 0.35), smoothstep(9.0, 30.0, u.mpp));
    let l = textureSampleLevel(light, smp, here / LONG, 0.0).g / u.flat_light;
    return vec4<f32>(quiet(c * 0.94 * clamp(l, 0.3, 1.35)), a * mix(0.92, 0.66, smoothstep(9.0, 50.0, u.mpp)) * v.col.a);
}
@fragment
fn fs_shape(v: V) -> @location(0) vec4<f32> {
    var c = v.col;
    let wide = v.half.y;
    if (v.form == 4u) {
        c = fields(v);
    } else if (v.form == 1u) {
        // a roof: its two sides in different light, its edge darker
        let d = max(abs(v.at.x) - v.half.x, abs(v.at.y) - wide);
        let close = smoothstep(2.0, 5.0, wide);
        c = vec4<f32>(c.rgb * (1.0 - close * (0.22 * step(0.0, v.at.y) + 0.35 * smoothstep(-1.6, -0.4, d))), c.a * clamp(0.5 - d, 0.0, 1.0));
    } else if (v.form == 5u) {
        // the tip of an arrow
        let t = clamp((v.at.x + v.half.x) / (2.0 * v.half.x), 0.0, 1.0);
        c.a *= clamp(0.5 + wide * (1.0 - t) - abs(v.at.y), 0.0, 1.0) * clamp(0.5 + v.half.x - abs(v.at.x), 0.0, 1.0);
    } else {
        let l = length(vec2<f32>(max(abs(v.at.x) - v.half.x, 0.0), v.at.y));
        if (v.form == 2u) {
            c.a *= clamp(1.6 - abs(l - wide + 1.0), 0.0, 1.0);
        } else if (v.form == 3u) {
            let k = clamp(1.0 - l / wide, 0.0, 1.0);
            c.a *= k * k;
        } else {
            c.a *= clamp(0.5 + wide - l, 0.0, 1.0);
        }
    }
    return vec4<f32>(c.rgb, c.a * u.show);
}
