// The character studio: skin, eyes, hair, floor. Light that enters skin is kept apart from light that bounces off it: the first is
// spread out on the screen afterwards (scatter.wgsl), red farther than green and blue, which is what makes skin look like skin.
struct U {
    vp: mat4x4<f32>,
    sun: mat4x4<f32>,    // the key light's view
    eye: vec4<f32>,      // w: the share of the pixels left to the mesh while somebody hands over to it (npc.rs)
    right: vec4<f32>,    // w: tan of half the height of view
    up: vec4<f32>,       // w: aspect
    fwd: vec4<f32>,      // w: metres of skin a pull takes along
    key: vec4<f32>,      // direction to the key light, strength
    skin: vec4<f32>,     // tone, sex (1 man), seconds, age (0 young .. 1 old)
    hair: vec4<f32>,     // dark, red, grey, -
    pick: vec4<f32>,     // the point under the hand, strength
    dye: vec4<f32>,      // hair: hue, how strong, how much lighter the tips are
    spot: vec4<f32>,     // floor position, floor height, viewport height
    surface: vec4<f32>,     // pores, freckling, flush, sheen
    body_detail: vec4<f32>, // veins, sun, lines, down
    fiber: vec4<f32>,       // roots, gloss, flyaways, variation
    under: array<vec4<f32>, 2>, // the underwear, the briefs and the band: 1 cut small, 2 none; its colour
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var shadow: texture_depth_2d;
@group(0) @binding(2) var cmp: sampler_comparison;
@group(0) @binding(3) var smp: sampler;
@group(1) @binding(0) var<storage, read> pos: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read> nrm: array<vec4<f32>>;
@group(1) @binding(2) var<storage, read> base: array<vec4<f32>>;     // the same point on the body as it was modelled
@group(1) @binding(3) var<storage, read> corner: array<vec4<f32>>;   // point (bits), u, v
@group(1) @binding(4) var<storage, read> paint: array<vec4<f32>>;    // a colour over the skin; a: how much
@group(2) @binding(0) var tex: texture_2d<f32>;
@group(2) @binding(1) var slope_t: texture_2d<f32>;     // a base skin's slope: red across the picture, green down it. A single pixel: there is none

struct V {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) b: vec3<f32>,
    @location(4) @interpolate(flat) kind: u32,  // strands: 0 hair, 1 lashes, 2 brows
    @location(5) t: vec3<f32>,                  // the way a strand runs
    @location(6) over: vec4<f32>,
}
struct Out {
    @location(0) shine: vec4<f32>,   // light that leaves at once; a: how much of the pixel is covered (hair)
    @location(1) glow: vec4<f32>,    // light under the skin; a: how much it scatters
    @location(2) alb: vec4<f32>,     // a: distance
}

@vertex
fn vs_body(@builtin(vertex_index) i: u32) -> V {
    let c = corner[i];
    let k = bitcast<u32>(c.x);
    var o: V;
    o.n = nrm[k].xyz;
    o.b = base[k].xyz;
    o.p = pos[k].xyz;
    o.uv = c.yz;
    o.over = paint[k];
    o.clip = u.vp * vec4<f32>(o.p, 1.0);
    return o;
}
@vertex
fn vs_fit(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) t: vec3<f32>, @builtin(instance_index) kind: u32) -> V {
    var o: V;
    o.kind = kind;
    o.t = t;
    o.p = p;
    o.n = n;
    o.uv = uv;
    o.b = vec3<f32>(9.0);
    o.clip = u.vp * vec4<f32>(p, 1.0);
    return o;
}
@vertex
fn vs_body_sun(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let k = bitcast<u32>(corner[i].x);
    let c = u.sun * vec4<f32>(pos[k].xyz, 1.0);
    return c;
}
struct VS { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs_fit_sun(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> VS {
    return VS(u.sun * vec4<f32>(p, 1.0), uv);
}
@fragment
fn fs_fit_sun(v: VS) {
    if (textureSample(tex, smp, v.uv).a < 0.45) { discard; }
}

// ---------------------------------------------------------------- light
fn ign(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))); }
// the other side of the same pattern draws the mesh (npc_imp.wgsl, fs_body): every pixel is one or the other
fn handed_over(c: vec2<f32>) -> bool { return ign(floor(c)) < u.eye.w; }
// plain noise: a regular pattern here shows as a weave on the neck
fn toss(p: vec2<f32>) -> f32 { return h31(vec3<f32>(p * 0.731, 4.7 + tick())); }
const SPAN: f32 = 2.6;  // metres the shadow map covers
fn lit(p: vec3<f32>, n: vec3<f32>, px: vec2<f32>) -> f32 {
    let q = u.sun * vec4<f32>(p + n * 0.0022, 1.0);
    let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.03)) || any(uv > vec2<f32>(0.97)) || q.z > 0.97) { return 1.0; }
    let turn = toss(px) * 6.2832;
    let size = vec2<i32>(textureDimensions(shadow));
    let fsize = vec2<f32>(size);
    let p_max = size - 1;
    let inv_span = 1.0 / SPAN;
    let c0 = cos(turn);
    let s0 = sin(turn);
    let ga_c = -0.73736888; // cos(2.39996)
    let ga_s =  0.67549029; // sin(2.39996)
    // how far away is what stands in the light: the farther, the softer its edge
    var near = 0.0;
    var cnt = 0.0;
    var ca = c0;
    var sa = s0;
    for (var i = 0; i < 10; i++) {
        let r = sqrt((f32(i) + 0.5) * 0.1) * (0.055 * inv_span);
        let z = textureLoad(shadow, clamp(vec2<i32>((uv + vec2<f32>(ca, sa) * r) * fsize), vec2<i32>(0), p_max), 0);
        if (z < q.z - 0.0004) { near += z; cnt += 1.0; }
        let nc = ca * ga_c - sa * ga_s;
        let ns = sa * ga_c + ca * ga_s;
        ca = nc;
        sa = ns;
    }
    if (cnt < 0.5) { return 1.0; }
    let gap = (q.z - near / cnt) * 6.0;          // metres
    let r0 = clamp(gap * 0.28, 0.0022, 0.06) * inv_span;
    let bias = q.z - 0.0002 - r0 * 0.12;
    var s = 0.0;
    ca = c0;
    sa = s0;
    for (var i = 0; i < 36; i++) {
        let r = sqrt((f32(i) + 0.5) * (1.0 / 36.0)) * r0;
        s += textureSampleCompareLevel(shadow, cmp, uv + vec2<f32>(ca, sa) * r, bias);
        let nc = ca * ga_c - sa * ga_s;
        let ns = sa * ga_c + ca * ga_s;
        ca = nc;
        sa = ns;
    }
    return s * (1.0 / 36.0);
}
// metres of flesh the key light passes before it comes out here
fn depth_in(p: vec3<f32>, n: vec3<f32>) -> f32 {
    let q = u.sun * vec4<f32>(p - n * 0.002, 1.0);
    let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || q.z < 0.0 || q.z > 1.0) { return 1.0; }
    let size = vec2<i32>(textureDimensions(shadow));
    let z = textureLoad(shadow, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0);
    return max(q.z - z, 0.0) * 6.0;
}
//<lamps> the studio's. In the world daylight.wgsl takes the place of this block (daylight.rs)
const RIM_A: vec3<f32> = vec3<f32>(-0.83, 0.36, -0.42);
const RIM_B: vec3<f32> = vec3<f32>(0.80, 0.30, -0.52);
const FILL: vec3<f32> = vec3<f32>(-0.62, 0.20, 0.76);
const KEY_C: vec3<f32> = vec3<f32>(4.15, 3.76, 3.28);
const RIM_C: vec3<f32> = vec3<f32>(1.25, 1.5, 1.85);
const FILL_C: vec3<f32> = vec3<f32>(0.30, 0.33, 0.40);
fn air(n: vec3<f32>) -> vec3<f32> {
    return mix(vec3<f32>(0.095, 0.080, 0.072), vec3<f32>(0.205, 0.22, 0.25), n.y * 0.5 + 0.5);
}
// what the studio looks like in a mirror: dark walls, a ceiling, and the lamps as bright panels
fn studio(d: vec3<f32>, rough: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.10, 0.095, 0.09), vec3<f32>(0.30, 0.32, 0.36), smoothstep(-0.3 - rough, 0.5 + rough, d.y));
    let w = 0.02 + rough * rough * 0.9;
    let panel = array<vec4<f32>, 4>(vec4<f32>(u.key.xyz, 0.965), vec4<f32>(normalize(RIM_A), 0.94), vec4<f32>(normalize(RIM_B), 0.94), vec4<f32>(normalize(FILL), 0.90));
    let lc = array<vec3<f32>, 4>(KEY_C * 2.4, RIM_C * 1.6, RIM_C * 1.2, FILL_C * 1.6);
    for (var i = 0; i < 4; i++) {
        c += lc[i] * smoothstep(panel[i].w - w, panel[i].w + w * 0.15, dot(d, panel[i].xyz)) / (1.0 + w * 22.0);
    }
    return c;
}
const LAMPS: i32 = 4;
const FAR_SKIN: f32 = 0.0;      // how much skin too small for the spread on the screen is softened in its light instead
const SKY_HAIR: f32 = 0.11;
const BLOCKS_SEEN: bool = true;
const SCALP: f32 = 1.0;         // how much of the shine skin keeps under hair
const IRIS: f32 = 1.0;          // the iris against the light on it, and what the front of the eye mirrors
const EYE_SKY: f32 = 1.0;
fn tick() -> f32 { return 0.0; }
// wet skin, wet clothes, mud, wet hair at a point of the body (worn: of the clothes) as it was modelled: nobody is in the studio
fn soaked(b: vec3<f32>, worn: bool) -> vec4<f32> { return vec4<f32>(0.0); }
fn soaked_hair(f: f32) -> f32 { return 0.0; }
fn soil() -> vec4<f32> { return vec4<f32>(0.0); }
fn key_c(p: vec3<f32>) -> vec3<f32> { return KEY_C * u.key.w; }
fn air_at(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return air(n); }
// all light but the key's, as radiance per unit albedo
fn soft(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return (FILL_C * rim(n, FILL) + RIM_C * (rim(n, RIM_A) + rim(n, RIM_B))) * 0.3183099 + air(n); }
fn wet_soft(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return (FILL_C * rim(n, FILL)) * 0.3183099 + air(n) * 0.8; }
fn edge(p: vec3<f32>, n: vec3<f32>) -> vec3<f32> { return RIM_C * (rim(n, RIM_A) + rim(n, RIM_B)); }
fn far_rim(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0); }
fn behind(p: vec3<f32>, n: vec3<f32>, w: vec3<f32>, a: f32) -> vec3<f32> { return (ggx(n, w, normalize(RIM_A), a, 0.028) + ggx(n, w, normalize(RIM_B), a, 0.028)) * RIM_C; }
fn mirror(p: vec3<f32>, d: vec3<f32>, rough: f32) -> vec3<f32> { return studio(d, rough); }
fn mirror_dim(l: f32) -> f32 { return 0.35 + 0.65 * l; }
fn lamp_dir(i: i32) -> vec3<f32> { return array<vec3<f32>, 4>(u.key.xyz, normalize(RIM_A), normalize(RIM_B), normalize(FILL))[i]; }
fn lamp_col(i: i32, p: vec3<f32>) -> vec3<f32> { return array<vec3<f32>, 4>(KEY_C * u.key.w, RIM_C, RIM_C, FILL_C)[i]; }
fn stage_light(p: vec3<f32>, n: vec3<f32>, l: f32, open: f32) -> vec3<f32> {
    return KEY_C * u.key.w * max(dot(n, u.key.xyz), 0.0) * l * 0.30
        + (RIM_C * max(dot(n, normalize(RIM_A)), 0.0) + RIM_C * 0.8 * max(dot(n, normalize(RIM_B)), 0.0)) * 0.05
        + (air(n) * 0.5 + 0.22 * (0.6 + 0.4 * n.y)) * open;
}
//</lamps>
fn ggx(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, a: f32, f0: f32) -> f32 {
    let nl = max(dot(n, l), 0.0);
    if (nl <= 0.0) { return 0.0; }
    let hv = v + l;
    let hl2 = dot(hv, hv);
    if (hl2 <= 1.0e-6) { return 0.0; }
    let h = hv * inverseSqrt(hl2);
    let nh = max(dot(n, h), 0.0);
    let nv = max(dot(n, v), 0.02);
    let a2 = a * a;
    let denom = nh * nh * (a2 - 1.0) + 1.0;
    let d = a2 / (3.14159 * denom * denom);
    let g = 0.5 / mix(2.0 * nl * nv, nl + nv, a);
    let omh = max(1.0 - max(dot(h, v), 0.0), 0.0);
    let omh2 = omh * omh;
    let f = f0 + (1.0 - f0) * (omh2 * omh2 * omh);
    return d * g * f * nl;
}
fn rim(n: vec3<f32>, d: vec3<f32>) -> f32 { return max(dot(n, normalize(d)), 0.0); }

// ---------------------------------------------------------------- fine noise on the body as modelled, so it stretches with the skin
fn h31(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn n3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(h31(i), h31(i + vec3<f32>(1.0, 0.0, 0.0)), w.x), mix(h31(i + vec3<f32>(0.0, 1.0, 0.0)), h31(i + vec3<f32>(1.0, 1.0, 0.0)), w.x), w.y);
    let b = mix(mix(h31(i + vec3<f32>(0.0, 0.0, 1.0)), h31(i + vec3<f32>(1.0, 0.0, 1.0)), w.x), mix(h31(i + vec3<f32>(0.0, 1.0, 1.0)), h31(i + vec3<f32>(1.0)), w.x), w.y);
    return mix(a, b, w.z);
}
// ---- the skin itself. The photograph has one point for every half millimetre of face; everything finer is grown here, in metres on the
// body as it was modelled, so it has no resolution. A detail that is smaller than a pixel fades out and makes the shine broader instead.
fn h33(p: vec3<f32>) -> vec3<f32> {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yxx) * q.zyx);
}
// the two nearest of points strewn one per cell: distances, and a number for the nearest
fn cells(p: vec3<f32>) -> vec3<f32> {
    let i = floor(p - 0.5);
    var a = 9.0;
    var b = 9.0;
    var id = 0.0;
    for (var k = 0; k < 8; k++) {
        let c = i + vec3<f32>(f32(k & 1), f32((k >> 1) & 1), f32(k >> 2));
        let r = h33(c);
        let d = c + 0.2 + 0.6 * r - p;
        let l = dot(d, d);
        if (l < a) { b = a; a = l; id = r.x; } else if (l < b) { b = l; }
    }
    return vec3<f32>(sqrt(a), sqrt(b), id);
}
// nearest cell only, squared distance and cell id
fn cells1_sq(p: vec3<f32>) -> vec2<f32> {
    let i = floor(p - 0.5);
    var a = 9.0;
    var id = 0.0;
    for (var k = 0; k < 8; k++) {
        let c = i + vec3<f32>(f32(k & 1), f32((k >> 1) & 1), f32(k >> 2));
        let r = h33(c);
        let d = c + 0.2 + 0.6 * r - p;
        let l = dot(d, d);
        if (l < a) { a = l; id = r.x; }
    }
    return vec2<f32>(a, id);
}
// where on the head: nose and forehead, cheeks, lips, beard (0..1 each)
struct Where { oily: f32, cheek: f32, lips: f32, beard: f32, head: f32, under: f32 }
fn blob(b: vec3<f32>, c: vec3<f32>, r: vec3<f32>) -> f32 {
    let d = (vec3<f32>(abs(b.x), b.yz) - c) / r;
    return exp2(-dot(d, d) * 1.44269504);
}
fn place(b: vec3<f32>) -> Where {
    if (b.y <= 0.57) { return Where(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); }
    var w = Where(0.0, 0.0, 0.0, 0.0, smoothstep(0.57, 0.61, b.y), 0.0);
    let front = smoothstep(0.045, 0.09, b.z) * w.head;
    if (front > 0.0) {
        let q = vec2<f32>(b.x / 0.0265, (b.y - 0.6635) / select(0.0088, 0.0145, b.y < 0.6635));
        let qx2 = q.x * q.x;
        w.lips = (1.0 - smoothstep(0.80, 1.06, length(q) + 0.14 * qx2 * qx2)) * smoothstep(0.130, 0.138, b.z) * front;
        w.oily = max(blob(b, vec3<f32>(0.0, 0.705, 0.160), vec3<f32>(0.022, 0.026, 0.035)), blob(b, vec3<f32>(0.0, 0.785, 0.130), vec3<f32>(0.045, 0.026, 0.05))) * front;
        w.cheek = blob(b, vec3<f32>(0.046, 0.690, 0.118), vec3<f32>(0.022, 0.020, 0.035)) * front;
        w.under = blob(b, vec3<f32>(0.031, 0.713, 0.130), vec3<f32>(0.014, 0.007, 0.03)) * front;
    }
    // from the ears down along the jaw, over the chin and the upper lip
    let y_adj = b.y - 0.30 * max(abs(b.x) - 0.045, 0.0);
    if (b.z > 0.005 && b.y > 0.575 && y_adj < 0.685) {
        let low = (1.0 - smoothstep(0.660, 0.685, y_adj)) * smoothstep(0.575, 0.605, b.y) * smoothstep(0.005, 0.035, b.z);
        w.beard = low * (1.0 - w.lips) * (1.0 - 0.75 * w.cheek);
    }
    return w;
}
fn seen(size: f32, foot: f32) -> f32 { return smoothstep(0.35, 1.1, size / max(foot * 2.0, 1e-7)); }  // can a thing this wide be drawn?
// height in metres (x), and how deep inside a pore (y)
fn relief(b: vec3<f32>, w: Where, foot: f32) -> vec2<f32> {
    var h = 0.0;
    var pit = 0.0;
    let dry = 1.0 - w.lips;
    // pores: one every 1.2 mm, wide on nose and cheeks, hardly there elsewhere
    let sp = seen(0.00045, foot);
    if (sp * dry > 0.0) {
        let c = cells1_sq(b * 820.0 + 0.35 * n3(b * 500.0));
        let wide = mix(0.16, 0.30, clamp(w.oily + 0.7 * w.cheek, 0.0, 1.0)) * (0.6 + 0.8 * c.y);
        pit = (1.0 - smoothstep(wide * 0.25, wide, sqrt(c.x))) * dry * sp;
        h -= pit * mix(0.000022, 0.000060, clamp(w.oily + 0.8 * w.cheek + 0.2 * u.skin.w, 0.0, 1.0));
    }
    // the net of fine lines between them, at two sizes
    let s1 = seen(0.00030, foot);
    if (s1 * dry > 0.0) {
        let c = cells(b * 1500.0 + 3.0);
        h -= (1.0 - smoothstep(0.0, 0.22, c.y - c.x)) * 0.000014 * s1 * dry;
    }
    let s2 = seen(0.0007, foot);
    if (s2 * dry > 0.0) {
        let c = cells(b * vec3<f32>(620.0, 560.0, 620.0) + 0.5 * n3(b * 260.0) + 11.0);
        h -= (1.0 - smoothstep(0.0, 0.25, c.y - c.x)) * (0.000016 + 0.000018 * u.skin.w) * s2 * dry;
    }
    // soft unevenness of the flesh under it
    let s_uneven = seen(0.002, foot);
    if (s_uneven > 0.0) {
        h += (n3(b * 330.0) - 0.5) * 0.00005 * s_uneven;
    }
    h += (n3(b * 120.0 + 5.0) - 0.5) * 0.00009;
    // lips: creases that run up and down and fan out to the corners
    let s_lip = seen(0.0006, foot);
    if (w.lips > 0.0 && s_lip > 0.0) {
        let x = b.x * (1.0 + abs(b.y - 0.6635) * 9.0);
        let k = n3(vec3<f32>(x * 900.0, b.y * 75.0, 2.0)) * 0.65 + n3(vec3<f32>(x * 1900.0, b.y * 130.0, 9.0)) * 0.35;
        h -= (1.0 - smoothstep(0.20, 0.50, k)) * 0.00011 * w.lips * s_lip;
    }
    // age: lines across the forehead, and rays beside the eyes
    let lines = clamp(u.skin.w*0.85 + u.body_detail.z*0.70,0.0,1.35);
    if (lines > 0.02 && w.head > 0.0) {
        let fore = blob(b, vec3<f32>(0.0, 0.788, 0.128), vec3<f32>(0.050, 0.020, 0.05));
        if (fore > 0.001) {
            let y = b.y + 0.0016 * (n3(b * 55.0) - 0.5) * 2.0 + b.x * b.x * 0.9;
            let cf = 0.5 + 0.5 * cos(y * (6.2832 / 0.0085));
            let cf2 = cf * cf;
            let cf4 = cf2 * cf2;
            h -= (cf4 * cf4) * 0.00032 * fore * lines * smoothstep(0.25, 0.6, n3(vec3<f32>(b.x * 45.0, y * 118.0, 3.0)));
        }
        let d = vec2<f32>(abs(b.x) - 0.046, b.y - 0.7285);
        if (d.x > 0.004 && d.x < 0.026) {
            let ray = atan2(d.y, d.x) + 0.25 * (n3(b * 160.0) - 0.5);
            let cr = 0.5 + 0.5 * cos(ray * 11.0);
            let cr2 = cr * cr;
            h -= (cr2 * cr2 * cr2) * 0.00026 * lines * smoothstep(0.004, 0.009, d.x) * (1.0 - smoothstep(0.012, 0.026, d.x)) * (1.0 - smoothstep(0.7, 1.1, abs(ray)));
        }
    }
    return vec2<f32>(h * 2.3, pit);
}
// what lies in the skin: blood, pigment, stubble. The photograph is even like make-up; this is the unevenness of a bare face
fn colour(c: vec3<f32>, b: vec3<f32>, w: Where, pit: f32, foot: f32) -> vec3<f32> {
    var o = c;
    var od = vec3<f32>(0.0);
    // The same coordinates used by the cage, independent of pose and height.
    let hands = smoothstep(0.386, 0.44, abs(b.x));
    let seen_fr = seen(0.0018, foot);
    let need_fr = seen_fr > 0.001 && u.surface.y > 0.001;
    var exposed = 0.0;
    if (u.body_detail.y > 0.0 || need_fr) {
        let shoulder = blob(b, vec3<f32>(0.16, 0.531, 0.02), vec3<f32>(0.103, 0.065, 0.14));
        exposed = clamp(0.22 + 0.45 * w.head + 0.55 * shoulder + 0.36 * hands + 0.46 * w.cheek, 0.0, 1.0);
        if (u.body_detail.y > 0.0) {
            let pigment = (0.48 + n3(b * 27.0) * 0.52) * exposed * u.body_detail.y;
            od += pigment * vec3<f32>(0.302966, 0.562651, 0.807909);
        }
    }
    // blood shows red: cheeks, nose, ears, and in patches everywhere. Much pigment hides it
    if (u.surface.z > 0.0) {
        let pale = smoothstep(0.04, 0.35, lum(c));
        let patches = n3(b * 95.0) * 0.5 + n3(b * 240.0 + 3.0) * 0.3 + n3(b * 620.0) * 0.2 - 0.5;
        let nose = blob(b, vec3<f32>(0.0, 0.698, 0.162), vec3<f32>(0.020, 0.012, 0.02)) * w.head;
        let ear = smoothstep(0.072, 0.082, abs(b.x)) * w.head;
        let elbow = blob(b, vec3<f32>(0.313, 0.35, 0.01), vec3<f32>(0.05, 0.04, 0.07));
        let knee = blob(b, vec3<f32>(0.158, -0.369, 0.084), vec3<f32>(0.057, 0.055, 0.064));
        let joint = knee + elbow + hands * 0.52;
        // (the picture has its own flush: this is only what makes each a little different)
        let blood = joint * 0.38 + 0.20 * w.cheek + 0.18 * nose + 0.22 * ear + patches * 0.40 + 0.03;
        od += blood * (2.8132553 * u.surface.z) * mix(0.35, 1.0, pale) * vec3<f32>(0.03, 0.34, 0.30);
    }
    // pigment: broad and fine mottling, some freckles and a few moles
    let sf = seen(0.0012, foot);
    var fine_s = 0.25;
    if (sf > 0.001) { fine_s = n3(b * 800.0 + 2.0) * 0.5 * sf + 0.25 * (1.0 - sf); }
    let spots = n3(b * 170.0 + 21.0) * 0.5 + fine_s - 0.5;
    od += spots * vec3<f32>(0.144270, 0.245258, 0.346247);
    if (need_fr) {
        let f = cells1_sq(b * 210.0);
        if (f.x < 0.0484 && f.y >= 1.0 - 0.54 * u.surface.y) {
            od += (1.0 - smoothstep(0.065, 0.22, sqrt(f.x))) * (0.62 + u.skin.w) * (0.4 + exposed) * seen_fr * vec3<f32>(0.201977, 0.432809, 0.605932);
        }
    }
    let m = cells1_sq(b * 24.0 + 5.0);
    if (m.x < 0.001156 && m.y >= 0.86) {
        od += (1.0 - smoothstep(0.018, 0.034, sqrt(m.x))) * vec3<f32>(0.793482, 1.370560, 1.803369);
    }
    let arm = smoothstep(0.245, 0.39, abs(b.x));
    let limb = max(arm, 1.0 - smoothstep(-0.26, -0.10, b.y));
    // Narrow, branching ridges in warped 3D noise underneath the skin.
    let vessel_k = limb * u.body_detail.x * seen(0.003, foot);
    if (vessel_k > 0.001) {
        let vein = abs(n3(b * vec3<f32>(39.0, 9.0, 32.0) + n3(b * 47.0) * 0.54) - 0.5);
        let vessel = (1.0 - smoothstep(0.004, 0.057, vein)) * smoothstep(0.43, 0.78, n3(b * 16.0));
        od += vec3<f32>(0.375101, 0.137056, 0.086562) * vessel * vessel_k;
    }
    // thin skin under the eyes: darker and bluer
    od += w.under * (0.03 + 0.07 * u.skin.w) * vec3<f32>(1.442695, 1.514830, 1.082021);
    o *= exp2(-od);
    let limb_fol = limb * u.body_detail.w;
    var fuzz_mul = 1.0;
    if (limb_fol > 0.001) {
        var fuzz_k = 0.05;
        if (sf > 0.001) {
            let follicles = cells1_sq(b * vec3<f32>(520.0, 153.0, 520.0) + 3.0);
            if (follicles.x < 0.0256 && follicles.y >= 0.48) {
                let fuzz = 1.0 - smoothstep(0.035, 0.16, sqrt(follicles.x));
                fuzz_k += 0.52 * fuzz * sf;
            }
        }
        fuzz_mul = 1.0 - limb_fol * fuzz_k;
    }
    o *= fuzz_mul * (1.0 - 0.30 * pit);
    // a man's lips are nearer to his skin
    o = mix(o, vec3<f32>(lum(o)) * vec3<f32>(1.36, 0.90, 0.74), w.lips * u.skin.y * 0.55) * (1.0 - 0.10 * w.lips * u.skin.y);
    // a shaved beard: the hair under the skin as a cool shade, the tips as dots
    if (w.beard > 0.0 && u.skin.y > 0.55) {
        let beard = w.beard * smoothstep(0.55, 1.0, u.skin.y) * (0.45 + 0.55 * smoothstep(0.25, 0.65, n3(b * 60.0 + 9.0)));
        if (beard > 0.0) {
            let see = seen(0.0004, foot);
            var tip_d = 0.0;
            if (see > 0.0) {
                let t = cells1_sq(b * vec3<f32>(1150.0, 900.0, 1150.0) + 17.0);
                if (t.x < 0.0576) {
                    tip_d = (1.0 - smoothstep(0.12, 0.24, sqrt(t.x))) * see;
                }
            }
            o *= exp2(-beard * (0.16 + 0.75 * tip_d + 0.06 * (1.0 - see)) * vec3<f32>(1.659099, 1.442695, 1.226291));
        }
    }
    return o;
}
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.3, 0.6, 0.1)); }
// bends a normal by a height (metres) given here and one pixel to the right and down
fn bump(n: vec3<f32>, px: vec3<f32>, py: vec3<f32>, dh: vec2<f32>) -> vec3<f32> {
    let r1 = cross(py, n);
    let r2 = cross(n, px);
    let det = dot(px, r1);
    let g = sign(det) * (dh.x * r1 + dh.y * r2);
    let bv = abs(det) * n - g;
    // close up a pixel is a millionth of a square metre and less: the floor has to lie far below that, or the light goes out the nearer one comes
    return bv * inverseSqrt(max(dot(bv, bv), 1.0e-30));
}

// how much of the surface mud hides: it sticks in patches and spatters
fn caked(much: f32, b: vec3<f32>, foot: f32) -> f32 {
    if (much < 0.004) { return 0.0; }
    let t = n3(b * 34.0) * 0.50 + n3(b * 97.0) * 0.30 + n3(b * 290.0) * 0.20;
    let w = 0.05 + 0.12 * (1.0 - seen(0.004, foot));
    let x = 1.0 - 1.10 * much;
    return smoothstep(x - w, x + w, t + 0.06) * min(much * 12.0, 1.0);
}
// beads of water on what does not soak it up: their slope here, as metres of height
fn beads(b: vec3<f32>) -> f32 {
    let c = cells1_sq(b * 260.0);
    let size = 0.16 + 0.26 * c.y;
    return 0.0011 * sqrt(max(size * size - c.x, 0.0)) * step(0.45, fract(c.y * 7.13));
}

// the plain layer everybody has on: the numbers are those of human.rs BASE_LAYER, on the body as it was modelled
const BASE_LAYER: array<f32, 7> = array<f32, 7>(-0.07, 0.12, 0.23, 0.6, 0.29, 0.43, 0.165);
const BASE_COLOUR: vec3<f32> = vec3<f32>(0.10, 0.10, 0.11);
// Cut small it is what is left under clothes that leave more of the skin free: high at the legs, low at the waist, only in front on the chest.
// 0: skin, 1: the briefs, 2: the band
fn base_layer(b: vec3<f32>, woman: bool) -> u32 {
    if (u.under[0].x > 1.5) { return 0u; }
    let x = abs(b.x);
    let briefs = b.y >= BASE_LAYER[0] + BASE_LAYER[3] * max(x - 0.02, 0.0) && b.y <= BASE_LAYER[1] && x < BASE_LAYER[2];
    let band = woman && b.y >= BASE_LAYER[4] && b.y <= BASE_LAYER[5] && x < BASE_LAYER[6];
    let low = b.y >= BASE_LAYER[0] + 2.2 * max(x - 0.03, 0.0) && b.y <= 0.055 && x < BASE_LAYER[2];
    let front = woman && b.y >= 0.31 && b.y <= 0.415 && x < 0.145 && b.z > 0.0;
    if (select(briefs, low, u.under[0].x > 0.5)) { return 1u; }
    if (select(band, front, u.under[1].x > 0.5)) { return 2u; }
    return 0u;
}
// Without any the body is as plain there as a mannequin's: how much (0..1) of the skin's own picture and relief is left out
fn plain(b: vec3<f32>) -> f32 {
    if (u.under[0].x < 1.5) { return 0.0; }
    let x = abs(b.x);
    let low = (1.0 - smoothstep(0.02, 0.07, b.y)) * (1.0 - smoothstep(0.0, 0.03, x - 0.045 - max(b.y + 0.05, 0.0) * 0.5)) * smoothstep(-0.16, -0.12, b.y);
    let high = smoothstep(0.28, 0.31, b.y) * (1.0 - smoothstep(0.40, 0.44, b.y)) * (1.0 - smoothstep(0.13, 0.16, x)) * step(0.0, b.z);
    return max(low, high);
}
@fragment
fn fs_body(v: V) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let px = dpdx(v.p);
    let py = dpdy(v.p);
    let ux = dpdx(v.uv);
    let uy = dpdy(v.uv);
    let bx = dpdx(v.b);
    let by = dpdy(v.b);
    let n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    let nf = length(fwidth(n));
    let to_eye = u.eye.xyz - v.p;
    let d2 = dot(to_eye, to_eye);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let w = to_eye * inv_d;
    var alb = textureSampleGrad(tex, smp, v.uv, ux, uy).rgb;
    let lpx = length(px);
    let lpy = length(py);
    let foot = max(lpx, lpy);                    // metres per pixel
    var o: Out;
    let cover = base_layer(v.b, u.skin.y < 0.5);
    if (cover > 0u) {
        let l = lit(v.p, n, v.clip.xy);
        let e = key_c(v.p) * max(dot(n, u.key.xyz), 0.0) * (l * 0.3183099) + soft(v.p, n);
        o.shine = vec4<f32>(e * u.under[cover - 1u].yzw, 1.0);
        o.glow = vec4<f32>(0.0);
        o.alb = vec4<f32>(0.0, 0.0, 0.0, dist);
        return o;
    }
    let bare = plain(v.b);
    if (bare > 0.0) {
        // (the skin round about, evened out)
        alb = mix(alb, textureSampleLevel(tex, smp, v.uv, 8.0).rgb, bare);
    }
    // relief: creases and veins from the photograph, pores from noise
    let h0 = lum(alb);
    let hx = lum(textureSampleGrad(tex, smp, v.uv + ux, ux, uy).rgb);
    let hy = lum(textureSampleGrad(tex, smp, v.uv + uy, ux, uy).rgb);
    let mapped = textureDimensions(slope_t).x > 1u;
    var dh = vec2<f32>(hx - h0, hy - h0) * select(0.0032, 0.0008, mapped);
    if (mapped) {
        // the measured surface. Metres across and down the picture come from how it lies on the screen
        let t = textureSampleGrad(slope_t, smp, v.uv, ux, uy).rg * 2.0 - 1.0;
        let sl = -t * inverseSqrt(max(1.0 - dot(t, t), 0.05));
        let ud = ux.x * uy.y - ux.y * uy.x;
        if (abs(ud) > 1.0e-14) {
            let m = vec2<f32>(length(px * uy.y - py * ux.y), length(py * ux.x - px * uy.x)) / abs(ud);
            dh += vec2<f32>(dot(sl * m, ux), dot(sl * m, uy));
        }
    }
    let at = place(v.b);
    let r0 = relief(v.b, at, foot);
    if (u.surface.x > 0.0) {
        dh += (1.9 * u.surface.x) * vec2<f32>(relief(v.b + bx, at, foot).x - r0.x, relief(v.b + by, at, foot).x - r0.x);
    }
    dh *= 1.0 - bare;
    alb = colour(alb, v.b, at, r0.y * (1.8 * u.surface.x), foot);
    let lpxy = vec2<f32>(lpx, lpy);
    let lim = 0.55 * lpxy;
    let nb = bump(n, px, py, clamp(dh, -lim, lim));
    // skin tone: darker and lighter along the line real skin follows (more or less melanin)
    if (u.skin.x > 0.0) {
        alb = pow(max(alb, vec3<f32>(1.0e-5)), vec3<f32>(1.0) + u.skin.x * vec3<f32>(0.75, 1.0, 1.15));
    } else if (u.skin.x < 0.0) {
        alb = mix(alb, sqrt(max(alb, vec3<f32>(0.0))) * vec3<f32>(0.98, 0.93, 0.90), -u.skin.x * 0.55);
    }
    alb = mix(alb * 0.92, v.over.rgb, max(v.over.a, 0.0));
    // water makes skin a little darker and redder, mud hides it
    let sk = soaked(v.b, false);
    let cake = caked(sk.z, v.b, foot);
    let film = sk.x * (1.0 - 0.8 * cake);
    if (sk.x > 0.001) {
        alb = mix(alb, alb * (0.55 + 0.45 * alb) * vec3<f32>(1.12, 1.0, 0.97), 0.55 * sk.x);
    }
    var earth = vec4<f32>(0.0);
    if (cake > 0.001) {
        earth = soil();
        alb = mix(alb, earth.rgb * (0.60 + 0.80 * n3(v.b * 61.0)) * mix(1.25, 0.60, earth.w), cake);
    }
    let key = key_c(v.p);
    // From afar the spread of light under the skin is smaller than a pixel and cannot be done on the screen any more (scatter.wgsl). What is
    // left of it there is its effect on shapes: where skin curves tightly the light reaches round, red farthest. So it goes over into that
    let far = FAR_SKIN * smoothstep(0.0012, 0.0045, foot);
    let l = lit(v.p + (n * 0.004 + u.key.xyz * 0.006) * far, n, v.clip.xy);
    var round = vec3<f32>(0.0);
    var wrap = vec3<f32>(dot(nb, u.key.xyz));
    var lc = vec3<f32>(l);
    if (far > 0.0) {
        let curl = clamp(nf / max(lpx + lpy, 1.0e-6), 0.0, 110.0);       // 1 / radius, per metre
        round = clamp(curl * vec3<f32>(0.0078, 0.0030, 0.0016), vec3<f32>(0.0), vec3<f32>(0.50, 0.26, 0.15)) * far;
        let nb1 = mix(nb, n, 0.75 * far);
        let nb2 = mix(nb, n, 0.40 * far);
        let nls = vec3<f32>(
            dot(nb1 * inverseSqrt(max(dot(nb1, nb1), 1.0e-12)), u.key.xyz),
            dot(nb2 * inverseSqrt(max(dot(nb2, nb2), 1.0e-12)), u.key.xyz),
            wrap.z
        );
        wrap = (nls + round) / (1.0 + round);
        if (l > 1.0e-5) { lc = mix(lc, exp2(log2(l) * vec3<f32>(0.62, 0.95, 1.10)), far); }
    }
    // diffuse light, with a little of what comes through thin places: ears, nostrils, fingers
    var e = key * max(wrap, vec3<f32>(0.0)) / (1.0 + 0.5 * round) * lc * 0.3183099;
    let back_sss = smoothstep(0.05, 0.60, -dot(n, u.key.xyz));
    if (back_sss > 0.0) {
        let thick = depth_in(v.p, n);
        e += key * exp2(-thick * (vec3<f32>(120.0, 420.0, 800.0) * 1.44269504)) * vec3<f32>(1.0, 0.34, 0.17) * (back_sss * 0.22 * (1.0 - cake));
    }
    e += soft(v.p, nb);
    // two layers of shine: a broad one and the oily film over it. Rougher where there are pores
    let oil = (0.25 + 1.65*u.surface.w) * mix(0.45, 1.0, clamp(0.35 * at.head + at.oily + at.lips, 0.0, 1.0));
    // relief too small for this pixel, and normals that differ between neighbours, both make the shine broader: no sparkling
    let dnx = dpdx(nb);
    let dny = dpdy(nb);
    let dn2 = 0.5 * (dot(dnx, dnx) + dot(dny, dny));
    let lost = min(dn2, 0.10) + 0.020 * (1.0 - seen(0.0007, foot)) * (1.0 - at.lips);
    let m1 = mix(0.30, 0.22, at.lips);
    let m2 = mix(0.15, 0.10, at.lips);
    let a1 = sqrt(m1 * m1 + lost);
    let a2 = sqrt(m2 * m2 + lost);
    var s = vec3<f32>(0.0);
    if (l > 0.001) {
        s = (ggx(nb, w, u.key.xyz, a1, 0.028) * 0.65 + ggx(nb, w, u.key.xyz, a2, 0.028) * 0.35 * oil) * key * l;
    }
    // the lamps behind cast no shadow of their own: keep them out of the mouth
    s += behind(v.p, nb, w, a1) * (1.0 - 0.9 * at.lips) * 0.45;
    let nv = max(dot(nb, w), 0.0);
    let omnv = max(1.0 - nv, 0.0);
    let omnv2 = omnv * omnv;
    let fr = 0.028 + 0.60 * (omnv2 * omnv2 * omnv);
    s += mirror(v.p, reflect(-w, nb), mix(0.55, 0.30, at.lips)) * fr * 0.55;
    // nothing shines out of a pore
    s *= (1.0 - 0.65 * r0.y) * (0.54 + 1.03*u.surface.w);
    // between the roots of the hair there is no oily film open to the sun
    let scalp = mix(1.0, SCALP, u.dye.w * smoothstep(0.808, 0.832, v.b.y));
    s *= scalp;
    if (sk.x + cake > 0.003) {
        s *= 1.0 - 0.75 * cake;
        let glaze = (film + cake * earth.w * 0.45) * scalp;
        if (glaze > 0.002) {
            // a film of water: it fills the pores and lies smooth, with beads standing on it
            let nm = mix(nb, n, 0.55);
            var nw = nm * inverseSqrt(max(dot(nm, nm), 1.0e-12));
            let near = seen(0.0016, foot) * film;
            if (near > 0.01) {
                let h = beads(v.b);
                let slope = 0.9 * lpxy;
                nw = bump(nw, px, py, clamp(vec2<f32>(beads(v.b + bx) - h, beads(v.b + by) - h) * near, -slope, slope));
            }
            let gone = min(dn2, 0.12) + 0.012 * (1.0 - seen(0.0016, foot));
            let omnw = max(1.0 - max(dot(nw, w), 0.0), 0.0);
            let omnw2 = omnw * omnw;
            let fw = 0.020 + 0.55 * (omnw2 * omnw2 * omnw);
            s += glaze * (ggx(nw, w, u.key.xyz, sqrt(0.0110 + gone), 0.022) * key * l * 0.9 + mirror(v.p, reflect(-w, nw), 0.16) * fw * 0.85);
        }
    }
    // the down on a face: a soft light along its edge
    let omn = max(1.0 - max(dot(n, w), 0.0), 0.0);
    let down = (omn * omn * omn) * mix(0.45 * u.body_detail.w, 1.0, at.head) * (1.0 - at.lips) * scalp * (1.0 - 0.75 * cake);
    s += down * 0.035 * (key * l * clamp(dot(n, u.key.xyz) * 0.6 + 0.4, 0.0, 1.0) + edge(v.p, n));
    o.shine = vec4<f32>(s, 1.0);
    o.glow = vec4<f32>(e, 1.0);
    o.alb = vec4<f32>(alb, dist);
    if (u.pick.w > 0.0) {
        // a thin ring round the hand, and a faint light inside it
        let pd = length(v.p - u.pick.xyz);
        let r = pd * (inv_d * (1.0 / 0.011));
        let er = (r - 1.0) * 9.0;
        o.shine += vec4<f32>(vec3<f32>(1.0, 0.62, 0.30) * u.pick.w * (0.9 * exp2(-er * er * 1.44269504) + 0.10 * (1.0 - smoothstep(0.0, 1.0, r))), 0.0);
        // and the skin that will come along
        if (u.fwd.w > 0.0) {
            let k = pd / u.fwd.w;
            let soft = max(1.0 - k * k, 0.0);
            let ek = (k - 1.0) * u.fwd.w * (inv_d * (1.0 / 0.0016));
            o.shine += vec4<f32>(vec3<f32>(1.0, 0.62, 0.30) * u.pick.w * (0.07 * soft * soft + 0.30 * exp2(-ek * ek * 1.44269504)), 0.0);
        }
    }
    return o;
}

// ---------------------------------------------------------------- eyes, teeth, tongue
@fragment
fn fs_wet(v: V, @builtin(front_facing) front: bool) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let ux = dpdx(v.uv);
    let uy = dpdy(v.uv);
    let px = dpdx(v.p);
    let py = dpdy(v.p);
    let to_eye = u.eye.xyz - v.p;
    let d2 = dot(to_eye, to_eye);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let w = to_eye * inv_d;
    let n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    // the lids shade the top of the eye and its corners, the lips shade the teeth: without it both seem to glow
    var alb = textureSample(tex, smp, v.uv).rgb;
    if (v.kind == 3u) {
        alb *= mix(0.42, 1.0, 1.0 - smoothstep(0.08, 0.55, n.y)) * mix(0.80, 1.0, smoothstep(-0.65, -0.2, n.y)) * vec3<f32>(0.90, 0.87, 0.86);
        // the iris: 32 to 114 points round its middle in the picture
        let c = select(vec2<f32>(0.7064, 0.2984), vec2<f32>(0.2936, 0.7016), v.uv.x < 0.5);
        let d = (v.uv - c) * 1024.0;
        let r = length(d);
        let a = d / max(r, 1.0e-3);
        let iris = 1.0 - smoothstep(109.0, 117.0, r);
        let ring = smoothstep(30.0, 36.0, r) * iris;
        if (ring > 0.001) {
            alb *= mix(1.0, 1.15, ring);
            // fibres run from the pupil outwards, thicker and paler near it
            let fib = n3(vec3<f32>(a * 26.0, r * 0.030)) * 0.6 + n3(vec3<f32>(a * 62.0, r * 0.05 + 4.0)) * 0.4;
            alb *= mix(1.0, 0.80 + 0.42 * fib, ring); // most of them are in the picture
            let er = (r - 50.0) * (1.0 / 13.0);
            alb *= mix(vec3<f32>(1.0), vec3<f32>(1.22, 1.12, 0.98), ring * exp2(-er * er * 1.44269504));
            // the clear front gathers the light on the far side of the iris
            let gv = ux * dot(px, u.key.xyz) + uy * dot(py, u.key.xyz);
            let gl2 = dot(gv, gv);
            let ldir_2d = select(vec2<f32>(0.0), gv * inverseSqrt(max(gl2, 1.0e-30)), gl2 > 1.0e-30);
            alb *= 1.0 + 0.55 * ring * smoothstep(35.0, 100.0, r) * clamp(0.5 - 0.5 * dot(ldir_2d, a), 0.0, 1.0);
        }
        alb *= mix(1.0, IRIS, iris);
        // the white is not white: faint threads of blood, more towards the corners
        let white = smoothstep(110.0, 122.0, r);
        if (white > 0.001) {
            let vein = abs(n3(vec3<f32>(v.uv * 38.0, 1.0)) + 0.5 * n3(vec3<f32>(v.uv * 90.0, 3.0)) - 0.75);
            alb *= exp2(-white * ((1.0 - smoothstep(0.0, 0.045, vein)) * 0.40 + 0.06) * smoothstep(115.0, 330.0, r) * vec3<f32>(0.173123, 1.370560, 1.226291));
        }
    } else {
        alb *= 0.55;
    }
    let l = lit(v.p, n, v.clip.xy);
    let e = key_c(v.p) * (max(dot(n, u.key.xyz), 0.0) * 0.8 + 0.12) * l * 0.3183099 + wet_soft(v.p, n);
    var o: Out;
    let omn = max(1.0 - max(dot(n, w), 0.0), 0.0);
    let omn2 = omn * omn;
    let fr = 0.03 + 0.5 * (omn2 * omn2 * omn);
    o.shine = vec4<f32>(mirror(v.p, reflect(-w, n), 0.18) * fr * 0.8, 1.0);
    o.glow = vec4<f32>(e, 1.0);
    o.alb = vec4<f32>(alb, dist);
    return o;
}
// the clear front of the eye: only its reflection, added on top
@fragment
fn fs_cornea(v: V) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let to_eye = u.eye.xyz - v.p;
    let d2 = dot(to_eye, to_eye);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let w = to_eye * inv_d;
    let n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    var l = 0.0;
    if (BLOCKS_SEEN || dot(n, u.key.xyz) > 0.0) {
        l = lit(v.p, n, v.clip.xy);
    }
    let omn = max(1.0 - max(dot(n, w), 0.0), 0.0);
    let omn2 = omn * omn;
    let fr = 0.035 + 0.75 * (omn2 * omn2 * omn);
    let r = reflect(-w, n);
    var spec = vec3<f32>(0.0);
    if (l > 0.001) {
        spec = ggx(n, w, u.key.xyz, 0.035, 0.035) * key_c(v.p) * l * 0.25;
    }
    var o: Out;
    o.shine = vec4<f32>(mirror(v.p, r, 0.03) * fr * mirror_dim(l) * EYE_SKY + spec, 0.0);
    o.glow = vec4<f32>(0.0);
    o.alb = vec4<f32>(0.0);
    return o;
}

// ---------------------------------------------------------------- hair: each strand is a thin cylinder, it shines across its length
@fragment
fn fs_hair(v: V, @builtin(front_facing) front: bool) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    let t = textureSample(tex, smp, v.uv);
    var a = smoothstep(0.55, 0.80, t.a);
    if (v.kind == 2u) { a = smoothstep(0.05, 0.95, t.a) * 0.9; }      // brows are soft: the skin shows between the hairs
    if (a < 0.02) { discard; }
    let kind = min(v.kind, 2u);
    let to_eye = u.eye.xyz - v.p;
    let d2 = dot(to_eye, to_eye);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let w = to_eye * inv_d;
    var n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    var along = v.t - n * dot(v.t, n);
    along = along * inverseSqrt(max(dot(along, along), 1.0e-12));
    if (dot(n, w) < 0.0) { n = -n; }
    let g = lum(t.rgb);
    // melanin: the same two pigments that colour real hair
    let dark = array<f32, 3>(u.hair.x, 1.0, min(u.hair.x * 0.8 + 0.25, 1.0))[kind];
    let mel = (dark * 4.4 + 0.12) * vec3<f32>(0.44, 0.67, 1.08) + u.hair.y * 2.2 * vec3<f32>(0.10, 0.55, 1.15);
    // grey comes strand by strand
    var grey = 0.0;
    if (kind != 1u && u.hair.z > 0.0) {
        let lone = 0.5 * n3(vec3<f32>(v.uv.x * 420.0, v.uv.y * 9.0, 1.0)) + 0.5 * n3(vec3<f32>(v.uv.x * 90.0, v.uv.y * 4.0, 7.0));
        grey = smoothstep(lone - 0.25, lone + 0.25, u.hair.z * 1.5 - 0.25);
    }
    let pig = exp2(-mel * (1.15 * 1.44269504));
    let col = mix(mix(pig, vec3<f32>(lum(pig) * 0.75), 0.75 * smoothstep(0.55, 1.0, dark)), vec3<f32>(0.66, 0.67, 0.69), grey) * clamp(0.25 + g * 2.6, 0.0, 1.6) * 0.62;
    let l = lit(v.p, n, v.clip.xy);
    // every lock leans its own way, breaking up the tone between strands
    let lock = n3(vec3<f32>(v.uv.x * 260.0, v.uv.y * 5.0, 3.0)) * 0.6 + n3(vec3<f32>(v.uv.x * 900.0, v.uv.y * 7.0, 5.0)) * 0.4 - 0.5;
    var e = vec3<f32>(0.0);
    for (var i = 0; i < LAMPS; i++) {
        let ldir = lamp_dir(i);
        let lcol = lamp_col(i, v.p) * array<f32, 4>(l, 1.0, 0.8, 1.0)[i];
        let wrap = clamp(dot(n, ldir) * 0.75 + 0.25, 0.0, 1.0);
        let dl = dot(along, ldir);
        let sn = sqrt(max(1.0 - dl * dl, 0.0));
        e += lcol * wrap * sn * 0.3183099;
    }
    var o: Out;
    o.shine = vec4<f32>((col * (e + air_at(v.p, n) * mix(0.50, 0.90, n.y * 0.5 + 0.5))) * (1.0 + 0.5 * lock) * 0.22, a);  // only the shade between the strands
    o.glow = vec4<f32>(0.0);
    o.alb = vec4<f32>(0.0, 0.0, 0.0, dist);
    return o;
}

// ---------------------------------------------------------------- single strands (strands.wgsl has put them in place)
struct Info { per: u32, kind: u32, width: f32, v0: u32, count: u32, a: u32, b: u32, guides: u32 }     // the rest of it is for comb.wgsl
@group(3) @binding(0) var<storage, read> strand: array<vec4<f32>>;
@group(3) @binding(1) var<uniform> info: Info;
struct H {
    @builtin(position) clip: vec4<f32>,
    @location(0) c: vec4<f32>,                      // its light, done once per point of the strand; distance
    @location(1) f: vec2<f32>,                      // how much of a pixel it covers, across (-1..1)
    @location(2) @interpolate(flat) id: f32,
}
fn run(k: u32) -> vec3<f32> {
    let s = k % info.per;
    let a = strand[(k - select(1u, 0u, s == 0u)) * 2u].xyz;
    let b = strand[(k + select(1u, 0u, s + 1u == info.per)) * 2u].xyz;
    let d = b - a;
    return d * inverseSqrt(max(dot(d, d), 1.0e-14));
}
fn thin(f: f32) -> f32 { return select(1.0 - 0.45 * f * f * f, 1.0 - 0.85 * f, info.kind > 0u); }
// seen from afar fewer strands are drawn, each as much wider as there are fewer (u.hair.w: the share that is drawn). The last of them
// grow in from nothing, so none of them pops up
fn share(k: u32) -> f32 {
    if (info.kind > 0u || u.hair.w >= 0.999) { return 1.0; }
    if (u.hair.w <= 0.001) { return 0.0; }
    let rank = f32(k / info.per) * f32(info.per) / f32(info.count);
    return clamp((u.hair.w - rank) / (0.15 * u.hair.w), 0.0, 1.0) / (u.hair.w * 0.925);
}
// light that gets through the strands in front: returns (direct transmittance, effective density in m)
fn through(p: vec3<f32>, turn: f32) -> vec2<f32> {
    let q = u.sun * vec4<f32>(p, 1.0);
    let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || q.z < 0.0 || q.z > 1.0) { return vec2<f32>(1.0, 0.0); }
    let size = vec2<i32>(textureDimensions(shadow));
    let fsize = vec2<f32>(size);
    let p_max = size - 1;
    let inv_span = 1.0 / SPAN;
    let ga_c = -0.73736888; // cos(2.39996)
    let ga_s =  0.67549029; // sin(2.39996)
    // the farther away what stands in the light, the softer its edge: the head throws a shadow on hair that streams behind it
    var gap = 0.0;
    var cnt = 0.0;
    var any_occ = false;
    let a0 = -turn * 1.7;
    var ca = cos(a0);
    var sa = sin(a0);
    for (var i = 0; i < 6; i++) {
        let o = vec2<f32>(ca, sa) * (sqrt((f32(i) + 0.5) * (1.0 / 6.0)) * (0.038 * inv_span));
        let z = textureLoad(shadow, clamp(vec2<i32>((uv + o) * fsize), vec2<i32>(0), p_max), 0);
        let raw_far = q.z - z;
        if (raw_far > 0.00012) {
            any_occ = true;
            let far = raw_far * 6.0;
            if (far > 0.025) { gap += far; cnt += 1.0; }
        }
        let nc = ca * ga_c - sa * ga_s;
        let ns = sa * ga_c + ca * ga_s;
        ca = nc;
        sa = ns;
    }
    if (!any_occ) { return vec2<f32>(1.0, 0.0); }
    let wide = clamp(gap / max(cnt, 1.0) * 0.30, 0.0045, 0.055) * inv_span;
    var dir = 0.0;
    var dens = 0.0;
    ca = cos(turn);
    sa = sin(turn);
    for (var i = 0; i < 7; i++) {
        let o = vec2<f32>(ca, sa) * (sqrt((f32(i) + 0.5) * (1.0 / 7.0)) * wide);
        let z = textureLoad(shadow, clamp(vec2<i32>((uv + o) * fsize), vec2<i32>(0), p_max), 0);
        let deep = max(q.z - z - 0.00012, 0.0) * 6.0;
        dir += exp2(-deep * (780.0 * 1.44269504));
        dens += deep;
        let nc = ca * ga_c - sa * ga_s;
        let ns = sa * ga_c + ca * ga_s;
        ca = nc;
        sa = ns;
    }
    return vec2<f32>(dir * (1.0 / 7.0), dens * (1.0 / 7.0));
}
fn strand_light(p: vec3<f32>, n0: vec3<f32>, t: vec3<f32>, w: vec3<f32>, f: f32, name: f32) -> vec3<f32> {
    let kind = min(info.kind, 2u);
    let id = fract(name);
    let fine = floor(name) * (1.0 / 3.0);           // at the hairline light reaches the roots
    var n = n0 * inverseSqrt(max(dot(n0, n0), 1.0e-12));
    if (dot(n, w) < -0.2) { n = -n; }
    let r1 = fract(id * 57.31);
    let r2 = fract(id * 311.7);
    let r3 = fract(id * 129.13);
    // subtle natural root-to-tip sun lightening plus any explicit dye tip gradient
    let sun_tip = select(0.0, 0.055 * smoothstep(0.55, 1.0, f), kind == 0u);
    let tip = u.dye.z * smoothstep(0.25, 0.95, f) + sun_tip;
    // slightly darker right at the scalp root for natural depth and grounded hairlines
    let root_mel = select(0.0, 0.23 * u.fiber.x * (1.0 - smoothstep(0.0, 0.28, f)) * (1.0 - 0.5 * fine), kind == 0u);
    let dark = array<f32, 3>(clamp(u.hair.x - tip + root_mel, 0.0, 1.0), 0.97, min(u.hair.x * 0.75 + 0.22, 1.0))[kind] * (1.0 + (r1-0.5)*0.31*u.fiber.w);
    let pheo_jit = 0.78 + 0.60 * r2 + 0.22 * (r3 - 0.5);
    let mel = (dark * dark * 13.0 + dark * 2.55 + 0.20) * vec3<f32>(0.44, 0.67, 1.08) + u.hair.y * pheo_jit * 0.42 * vec3<f32>(0.10, 0.55, 1.15);
    let grey = select(smoothstep(r2 - 0.12, r2 + 0.12, u.hair.z * 1.2 - 0.1), 0.0, kind == 1u);
    var col = mix(exp2(-mel * (0.92 * 1.44269504)), vec3<f32>(0.64, 0.65, 0.67), grey);
    // wet hair is darker and deeper in colour, and shines in long streaks
    let wet = select(soaked_hair(0.0), soaked_hair(f), kind == 0u);
    // warm saturated transmission tint so dark/red/blonde hair glows richly when backlit or self-shadowed
    let trans_col = mix(exp2(-mel * (0.48 * 1.44269504)), vec3<f32>(0.78, 0.78, 0.80), grey) * (1.0 - 0.45 * wet);
    if (kind == 0u && u.dye.y > 0.0) {
        let hue = clamp(abs(fract(u.dye.x + vec3<f32>(0.0, 0.6667, 0.3333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
        col = mix(col, (hue * hue * 0.62 + 0.03) * (0.35 + 0.65 * sqrt(max(col.g, 0.0))), u.dye.y);
    }
    col *= 1.0 + (r2-0.5)*0.21*u.fiber.w;
    col *= mix(vec3<f32>(1.0), vec3<f32>(0.46, 0.42, 0.40), wet);
    let sh = through(p + n * 0.001, id * 400.0 + f * 37.0);
    // colored multi-scattering shadow (Chiang-inspired): rich saturated warmth inside folds instead of flat grey
    var key_vis = vec3<f32>(1.0);
    if (sh.x < 0.999) {
        let ms_tint = pow(max(col, vec3<f32>(0.008)), vec3<f32>(0.62)) * 0.42 * exp2(-sh.y * (105.0 * 1.44269504));
        key_vis = mix(ms_tint, vec3<f32>(1.0), sh.x);
    }
    // cuticle-tilted tangents: R (colorless, tip-shifted), TRT (colored halo + glint, root-shifted)
    let tilt = (r1 - 0.5) * 0.075 + (r3 - 0.5) * 0.03;
    let gloss = select(0.46, u.fiber.y, kind == 0u) + 0.45 * wet;
    let t1_r = t - n * (0.075 + tilt);
    let t1 = t1_r * inverseSqrt(max(dot(t1_r, t1_r), 1.0e-12));
    let t2_r = t + n * (0.145 + tilt);
    let t2 = t2_r * inverseSqrt(max(dot(t2_r, t2_r), 1.0e-12));
    let np_r = n - t * dot(n, t);
    let n_perp = np_r * inverseSqrt(max(dot(np_r, np_r), 1.0e-12));
    let wp_r = w - t * dot(w, t);
    let w_perp = wp_r * inverseSqrt(max(dot(wp_r, wp_r), 1.0e-12));
    let nv = max(dot(n_perp, w_perp), 0.0);
    // dielectric hair Fresnel (IOR ~1.55 -> F0 ~0.046) keeps grazing silk bright without plastic front glare
    let omnv = max(1.0 - nv, 0.0);
    let omnv2 = omnv * omnv;
    let fr = 0.046 + 0.62 * (omnv2 * omnv2);
    var s = vec3<f32>(0.0);
    var e = vec3<f32>(0.0);
    let trt_col = pow(max(col, vec3<f32>(0.005)), vec3<f32>(1.18));
    let r_exp = 41.0 + 102.5 * gloss;
    let trt_exp = 13.0 + 14.0 * gloss;
    for (var i = 0; i < LAMPS; i++) {
        let ldir = lamp_dir(i);
        let lcol = lamp_col(i, p) * array<vec3<f32>, 4>(key_vis, vec3<f32>(1.15), vec3<f32>(0.90), vec3<f32>(1.0))[i];
        let hv = ldir + w;
        let hl2 = dot(hv, hv);
        let h = select(n, hv * inverseSqrt(max(hl2, 1.0e-12)), hl2 > 1.0e-6);
        let a = dot(t1, h);
        let b = dot(t2, h);
        let hp_r = h - t * dot(h, t);
        let hp2 = dot(hp_r, hp_r);
        let h_perp = select(n_perp, hp_r * inverseSqrt(max(hp2, 1.0e-12)), hp2 > 1.0e-12);
        let nhp = max(dot(n_perp, h_perp), 0.0);
        let glint = 0.60 + 0.85 * (nhp * nhp * nhp) * (0.45 + 0.90 * r3);
        let wrap = select(clamp(dot(n, ldir) * 0.68 + 0.32, 0.0, 1.0), clamp(dot(n, ldir) * 0.48 + 0.56, 0.25, 1.0), i == 0 && kind == 0u);
        // R: crisp colorless cuticle gleam modulated by Fresnel & per-strand breakup (restrained so dark/black hair stays silky, not metallic)
        let r_lobe = pow(max(1.0 - a * a, 1.0e-6), r_exp) * (0.016 + 0.21 * fr) * (0.28+1.75*gloss) * (0.55 + 0.90 * r1) * (1.0 + 0.9 * wet);
        // TRT: warm colored silky halo band with subtle caustic glint breakup
        let trt_lobe = pow(max(1.0 - b * b, 1.0e-6), trt_exp) * (0.06+0.27*gloss) * trt_col * glint;
        s += lcol * wrap * (r_lobe + trt_lobe);
        // TT: glowing backlit fiber transmission concentrated along opposite light direction
        let tt_cos = max(dot(-w, ldir), 0.0);
        if (tt_cos > 1.0e-4) {
            let tt_dir = pow(tt_cos, 5.5);
            let tv = ldir - w * 0.15;
            let td = dot(t, tv * inverseSqrt(max(dot(tv, tv), 1.0e-12)));
            let s2 = max(1.0 - td * td, 0.0);
            let tt_long = s2 * s2;
            s += lcol * trans_col * (tt_dir * tt_long * 0.38 * (0.5 + 0.8 * r2));
        }
        let tl = dot(t, ldir);
        e += lcol * wrap * sqrt(max(1.0 - tl * tl, 0.0)) * 0.3183099;
    }
    // subtle sky/room sheen along silhouette grazing strands
    let sky_rim = mirror(p, reflect(-w, n_perp), 0.40) * fr * SKY_HAIR * select(0.5, 1.0, kind == 0u) * (1.0 + 2.0 * wet);
    let deep = select(1.0, mix(0.52 + 0.36 * fine, 1.0, smoothstep(0.0, 0.14, f)), kind == 0u);
    let nw_r = n + w * 0.85;
    let nw = nw_r * inverseSqrt(max(dot(nw_r, nw_r), 1.0e-12));
    return (col * (e * 0.80 + air_at(p, nw) * 0.72) + s + sky_rim * col) * deep;
}
@vertex
fn vs_strand(@builtin(vertex_index) i: u32) -> H {
    let k = i >> 1u;
    let a = strand[k * 2u];
    let b = strand[k * 2u + 1u];
    var o: H;
    let tip_taper = select(1.0 - 0.70 * smoothstep(0.45, 1.0, a.w), 1.0 - 0.85 * a.w, info.kind > 0u);
    let wide = info.width * tip_taper * (0.68 + 0.64 * fract(b.w * 13.7)) * share(k) * (1.0 - 0.18 * floor(b.w));
    if (wide <= 0.0) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        o.c = vec4<f32>(0.0);
        o.f = vec2<f32>(0.0);
        o.id = 0.0;
        return o;
    }
    let t = run(k);
    let w = u.eye.xyz - a.xyz;
    let d2 = dot(w, w);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let wd = w * inv_d;
    let sr = cross(t, wd);
    let side = sr * inverseSqrt(max(dot(sr, sr), 1.0e-12));
    let px = 2.0 * dist * u.right.w / u.spot.w;      // metres per pixel
    let drawn = max(wide, px * select(0.88, 1.0, info.kind == 1u));
    let s = f32(i & 1u) * 2.0 - 1.0;
    o.c = vec4<f32>(strand_light(a.xyz, b.xyz, t, wd, a.w, b.w), dist);
    o.f = vec2<f32>(wide / drawn * select(1.0, 1.6, info.kind == 1u), s);
    o.id = b.w;
    o.clip = u.vp * vec4<f32>(a.xyz + side * s * drawn * 0.5, 1.0);
    return o;
}
@vertex
fn vs_strand_sun(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let k = i / 2u;
    let sr = cross(run(k), u.key.xyz);
    let side = sr * inverseSqrt(max(dot(sr, sr), 1.0e-12));
    return u.sun * vec4<f32>(strand[k * 2u].xyz + side * (f32(i & 1u) - 0.5) * 0.0013 * (1.0 - 0.29 * floor(strand[k * 2u + 1u].w)), 1.0);
}
// a strand thinner than a pixel takes its share of the pixel's four samples, other ones for every strand: many together are solid. Asked
// sample by sample, as a computed sample mask crashes the AMD driver; so nothing else may happen here
@fragment
fn fs_strand(v: H, @builtin(sample_index) sample: u32) -> Out {
    if (handed_over(v.clip.xy)) { discard; }
    // Stratify MSAA coverage. Adjacent pixels share the same seed along a
    // fiber so a slow camera pan doesn't turn every strand into glitter.
    let threshold = fract((f32(sample) + 0.5) * 0.25 + v.id * 53.73 + 0.095 * ign(floor(v.clip.xy)));
    if (v.f.x < 0.999 && threshold >= v.f.x) { discard; }
    return Out(vec4<f32>(v.c.rgb * (1.0 - 0.18 * v.f.y * v.f.y), 0.0), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, v.c.a));
}

// ---------------------------------------------------------------- the room
struct R { @builtin(position) clip: vec4<f32>, @location(0) q: vec2<f32> }
@vertex
fn vs_room(@builtin(vertex_index) i: u32) -> R {
    let q = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    return R(vec4<f32>(q, 0.9999999, 1.0), q);
}
@fragment
fn fs_room(v: R) -> Out {
    let d = normalize(u.fwd.xyz + u.right.xyz * v.q.x * u.right.w * u.up.w + u.up.xyz * v.q.y * u.right.w);
    let glow = exp2((-2.2 * 1.44269504) * length(vec2<f32>(v.q.x * u.up.w * 0.8, v.q.y - 0.15)));
    var c = mix(vec3<f32>(0.040, 0.043, 0.050), vec3<f32>(0.15, 0.16, 0.18), glow);
    var dist = 60.0;
    if (d.y < -0.0005) {
        let t = u.eye.y / -d.y;
        let p = u.eye.xyz + d * t;
        let dp = p.xz - u.spot.xy;
        let r2 = dot(dp, dp);
        let near = exp2(-r2 * (mix(0.16, 0.012, u.spot.z) * 1.44269504));
        if (near > 0.002) {
            let l = lit(p, vec3<f32>(0.0, 1.0, 0.0), v.clip.xy);
            var f = vec3<f32>(0.125, 0.122, 0.12) * (key_c(p) * max(u.key.y, 0.0) * l * 0.30 + vec3<f32>(0.30));
            if (u.spot.z > 0.0) {
                // a line every metre, a stronger one every five; as wide as a pixel sees them
                let w = max(t * u.right.w * 0.0025 / max(-d.y, 0.08), 1.0e-6);
                let inv_w = 1.0 / w;
                let one = abs(p.xz - round(p.xz));
                let five = abs(p.xz * 0.2 - round(p.xz * 0.2)) * 5.0;
                let a = clamp((0.006 + w - one) * inv_w, vec2<f32>(0.0), vec2<f32>(1.0)) * min(0.012 * inv_w, 1.0);
                let b = clamp((0.014 + w - five) * inv_w, vec2<f32>(0.0), vec2<f32>(1.0)) * min(0.028 * inv_w, 1.0);
                f *= 1.0 + (max(a.x, a.y) * 0.35 + max(b.x, b.y) * 0.65) * u.spot.z;
            }
            c = mix(c, f, near);
            let rm = mix(2.5, 14.0, u.spot.z);
            dist = mix(60.0, t, step(r2, rm * rm));
        }
    }
    return Out(vec4<f32>(c, 1.0), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, dist));
}
