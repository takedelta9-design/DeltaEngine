// The houses, businesses and bridges of the people (towns.rs): boxes with a roof, made from nothing but their size. Walls and roofs are of the
// materials of walls.rs, read with their relief; doors and windows are painted on by the pixel, and fade to their mean colour where they would be
// smaller than one. After common.wgsl and build.wgsl.
@group(0) @binding(251) var<uniform> hsun: mat4x4<f32>;       // a map of the sun at close range, from places counted from the camera
@group(0) @binding(252) var<uniform> hcasc: vec4<u32>;        // which cascade
// a building as it is drawn (towns.rs: Inst)
struct Building {
    at: vec3<f32>,       // the foot of its middle
    way: f32,            // which way its long side runs
    size: vec4<f32>,     // half as long, half as deep, height of the walls, height of the roof
    paint: u32,          // square root; a: how far the ground at the door lies under the floor / 8
    cover: u32,
    open: u32,           // where its openings begin, and how many are on each of its four walls (a byte each)
    faces: u32,
    more: vec4<f32>,     // height of the floor over the foot, rise of a bridge, height of a storey, what it is + a number of its own
    facts: u32,          // who lives there, since when, in what land (build.wgsl: wealth_of and so on); 0 for a bridge
    soot: u32,           // 1: a smithy or works
}
@group(0) @binding(253) var<storage, read> buildings: array<Building>;
// where a corner of one of its pieces is, and the way it looks. A bridge climbs
fn home_point(vi: u32, m: MIn, b: Building) -> HP {
    var o = mass_point(vi, m);
    o.q.y += b.more.y * 0.5 * o.q.x / b.size.x;
    return o;
}
// from the camera; the world closes on itself
fn home_rel(b: Building, q: vec3<f32>) -> vec3<f32> {
    var d = b.at - g.cam_pos.xyz;
    d -= vec3<f32>(1.0, 0.0, 1.0) * round(d * (1.0 / 262144.0)) * 262144.0;
    let c = cos(b.way);
    let s = sin(b.way);
    return d + vec3<f32>(c * q.x - s * q.z, q.y, s * q.x + c * q.z);
}
struct HV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                                // from the camera
    @location(1) q: vec3<f32>,
    @location(2) @interpolate(flat) n: vec4<f32>,              // w: sunlight past the hills
    @location(3) @interpolate(flat) size: vec4<f32>,
    @location(4) @interpolate(flat) paint: vec4<f32>,
    @location(5) @interpolate(flat) cover: vec4<f32>,
    @location(6) @interpolate(flat) more: vec4<f32>,
    @location(7) @interpolate(flat) f: u32,
    @location(8) @interpolate(flat) keep: f32,                 // how much of it is left: the roof over the player goes
    @location(9) @interpolate(flat) open: vec2<u32>,           // its openings
    @location(10) @interpolate(flat) facts: u32,
    @location(11) @interpolate(flat) soot: u32,
}
@group(0) @binding(250) var<storage, read> nears: array<u32>;  // for each of these: 0, or which of `houses` it is + 1
@vertex
fn vs_home(v: MIn, @builtin(vertex_index) vi: u32) -> HV {
    let b = buildings[v.owner];
    let p = home_point(vi, v, b);
    var o: HV;
    o.wp = home_rel(b, p.q);
    // near by its walls are real ones (rooms.wgsl), and only the roof and what stands on it is left to this
    let near = nears[v.owner];
    o.keep = 1.0;
    if (near > 0u) {
        let h = houses[near - 1u];
        o.wp = part_rel(h, p.q - vec3<f32>(0.0, b.more.x, 0.0));
        o.keep = select(1.0 - opened(h), 0.0, (v.shape & 255u) == WALLS);
        if (o.keep <= 0.0) {
            o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
            return o;
        }
    }
    o.pos = to_clip(o.wp);
    let c = cos(b.way);
    let s = sin(b.way);
    var light = 0.0;
    if (g.sun.y > -0.01) { let l = land_light(b.at + vec3<f32>(0.0, b.size.z, 0.0)); light = l.x * l.y; }
    o.n = vec4<f32>(c * p.n.x - s * p.n.z, p.n.y, s * p.n.x + c * p.n.z, light);
    o.q = p.q;
    o.size = b.size;
    let paint = unpack4x8unorm(b.paint);
    let cover = unpack4x8unorm(b.cover).rgb;
    o.paint = vec4<f32>(paint.rgb * paint.rgb, paint.a * 8.0);
    o.cover = vec4<f32>(cover * cover, 1.0);
    o.more = b.more;
    o.f = p.f;
    o.open = vec2<u32>(b.open, b.faces);
    o.facts = b.facts;
    o.soot = b.soot;
    return o;
}
@vertex
fn vs_home_casc(v: MIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let b = buildings[v.owner];
    return g.sm[hcasc.x] * vec4<f32>(g.cam_pos.xyz + home_rel(b, home_point(vi, v, b).q), 1.0);
}
@vertex
fn vs_home_near(v: MIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let b = buildings[v.owner];
    var o = hsun * vec4<f32>(home_rel(b, home_point(vi, v, b).q), 1.0);
    o.z = max(o.z, 0.0);
    return o;
}
// 1 inside a rectangle around 0, soft over a pixel
fn pane(p: vec2<f32>, half: vec2<f32>, px: f32) -> f32 {
    let d = half - abs(p);
    return clamp(min(d.x, d.y) / px + 0.5, 0.0, 1.0);
}
// dark lines `step_` apart, `wide` wide; gone where they are finer than a pixel
fn lines(x: f32, step_: f32, wide: f32, px: f32) -> f32 {
    let d = abs(fract(x / step_ + 0.5) - 0.5) * step_;
    let l = clamp((wide * 0.5 - d) / px + 0.5, 0.0, 1.0);
    return mix(wide / step_, l, clamp(1.5 - px * 3.0 / step_, 0.0, 1.0));
}
// ---- the materials (walls.rs)
@group(0) @binding(220) var w_alb: texture_2d_array<f32>;      // colour, height
@group(0) @binding(221) var w_nrm: texture_2d_array<f32>;      // the slope of it: to the right, up
@group(0) @binding(222) var w_sur: texture_2d_array<f32>;      // roughness, how much of the sky a hollow keeps
@group(0) @binding(223) var w_s: sampler;
struct Stuff { mean: array<vec4<f32>, 8>, relief: array<vec4<f32>, 8> }  // mean colour, metres across
@group(0) @binding(224) var<uniform> stuff_tab: Stuff;
const M_BRICK: u32 = 0u;
const M_PLASTER: u32 = 1u;
const M_BOARDS: u32 = 2u;
const M_STONE: u32 = 3u;
const M_SLATE: u32 = 4u;
const M_TILE: u32 = 5u;
const M_THATCH: u32 = 6u;
const M_TIN: u32 = 7u;
var<private> q_dx: vec3<f32>;                                   // how the place on the building changes from pixel to pixel, set by the fragment shader
var<private> q_dy: vec3<f32>;
// to the right and upwards along a face that looks n, seen from outside. The same in the building and in the world, which only turns about the y axis
fn face_frame(n: vec3<f32>) -> mat2x3<f32> {
    let t = cross(vec3<f32>(0.0, 1.0, 0.0), n);
    let right = select(vec3<f32>(1.0, 0.0, 0.0), normalize(t), dot(t, t) > 1.0e-6);
    return mat2x3<f32>(right, cross(n, right));
}
// material m at place q of a face that looks nl, in the colour `tint`
struct Tex { alb: vec3<f32>, slope: vec2<f32>, rough: f32, ao: f32 }
fn stuff_at(m: u32, q: vec3<f32>, nl: vec3<f32>, tint: vec3<f32>) -> Tex {
    let fr = face_frame(nl);
    let k = 1.0 / stuff_tab.mean[m].w;
    let flip = vec2<f32>(k, -k);
    let uv = vec2<f32>(dot(q, fr[0]), dot(q, fr[1])) * flip;
    let dx = vec2<f32>(dot(q_dx, fr[0]), dot(q_dx, fr[1])) * flip;
    let dy = vec2<f32>(dot(q_dy, fr[0]), dot(q_dy, fr[1])) * flip;
    let a = textureSampleGrad(w_alb, w_s, uv, i32(m), dx, dy).rgb;
    let n = textureSampleGrad(w_nrm, w_s, uv, i32(m), dx, dy).rg * 2.0 - 1.0;
    let s = textureSampleGrad(w_sur, w_s, uv, i32(m), dx, dy).rg;
    // the grain and the joints of the material, around the building's own colour
    let rel = min(a / max(stuff_tab.mean[m].rgb, vec3<f32>(0.01)), vec3<f32>(3.5));
    return Tex(tint * rel, n, s.x, s.y);
}
// the way the surface looks with that slope on it. n: of the flat face
fn bumped(n: vec3<f32>, slope: vec2<f32>) -> vec3<f32> {
    let fr = face_frame(n);
    return normalize(fr[0] * slope.x + fr[1] * slope.y + n * sqrt(max(1.0 - dot(slope, slope), 0.1)));
}
// which material goes with the colour a building was given
fn wall_stuff(c: vec3<f32>) -> u32 {
    let tone = dot(c, vec3<f32>(0.3, 0.6, 0.1));
    if (c.r > c.g * 2.0) { return select(M_BOARDS, M_BRICK, c.g > 0.07); }
    if (tone < 0.20) { return M_BOARDS; }
    if (tone < 0.34 && c.r < c.b * 1.35) { return M_STONE; }
    return M_PLASTER;
}
fn roof_stuff(c: vec3<f32>) -> u32 {
    if (c.b > c.r) { return M_SLATE; }
    if (c.r > c.g * 2.0) { return M_TILE; }
    if (c.r < c.b * 1.3) { return M_TIN; }
    return M_THATCH;
}
// the flat face f of the walls in the building: 0 the front, 1 the back, 2 the end at +x, 3 at -x
fn face_way(f: u32) -> vec3<f32> {
    var l = array<vec3<f32>, 4>(vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0));
    return l[f];
}
// ---- age. It follows from the year and the money of those who live there (build.rs: Facts): an old house of poor people shows it
var<private> worn: f32;                                         // 0 as new .. 1 long neglected
var<private> wet: f32;                                          // how rainy the land is, 0 .. 1
var<private> south: f32;                                        // how much the face looks to the noon sun (+z), -1 .. 1
// faces: the z of the way it looks in the world
fn age_of(facts: u32, faces: f32) {
    let years = clamp((300.0 - f32(year_of(facts))) / 140.0, 0.0, 1.0);
    let poor = 1.0 - wealth_of(facts);
    worn = select(clamp(years * (0.35 + 0.75 * poor) + 0.2 * poor, 0.0, 1.0), 0.3, facts == 0u);
    wet = clamp(rain_of(facts) / 1400.0, 0.0, 1.0);
    south = faces;
}
// blotches of about `size` metres, 0 .. 1
fn blotch(p: vec2<f32>, size: f32) -> f32 {
    return vnoise(p / size) * 0.7 + vnoise(p * (3.7 / size) + 17.0) * 0.3;
}
// a wall of material m that has stood a while: plaster gone to the brick under it, paint gone from boards, patches, damp at the foot.
// s: along the wall, y: over the floor, seed: of the house
fn worn_wall(t: Tex, m: u32, q: vec3<f32>, s: f32, y: f32, way: vec3<f32>, seed: f32) -> Tex {
    var o = t;
    let at = vec2<f32>(s + seed * 61.0, y + seed * 23.0);
    let low = 1.0 - smoothstep(0.2, 1.1, y);
    if (m == M_PLASTER) {
        // in a few large pieces, from the foot of the wall upwards
        let b = vnoise(at / 1.3) * 0.82 + vnoise(at * 5.0 + 17.0) * 0.18 + 0.22 * low;
        let edge = 1.08 - 0.3 * worn;
        let gone = smoothstep(edge, edge + 0.015, b);
        let brick = stuff_at(M_BRICK, q, way, vec3<f32>(0.25, 0.11, 0.075));
        o.alb = mix(o.alb * (1.0 - 0.3 * smoothstep(edge - 0.035, edge, b)), brick.alb, gone);
        o.slope = mix(o.slope, brick.slope, gone);
        o.ao = mix(o.ao, brick.ao, gone);
    } else if (m == M_BOARDS) {
        // paint flakes along the grain, most where the sun falls
        let b = blotch(at * vec2<f32>(5.0, 1.0), 0.8);
        let edge = 1.0 - worn * (0.34 + 0.28 * max(south, 0.0));
        let bare = smoothstep(edge, edge + 0.05, b);
        let grey = vec3<f32>(0.17, 0.15, 0.125) * (o.alb / max(dot(o.alb, vec3<f32>(0.3, 0.6, 0.1)), 0.01)) * 0.25 + vec3<f32>(0.13, 0.115, 0.095);
        o.alb = mix(o.alb * (1.0 + 0.25 * worn * max(south, 0.0)), grey * (0.6 + 0.8 * b), bare);
    }
    // here and there made good with what was to hand
    let cell = floor(at / vec2<f32>(1.3, 0.85));
    let die = toss2(cell);
    if (die < 0.09 * worn) { o.alb *= select(0.72, 1.3, fract(die * 91.0) > 0.5); }
    // the damp climbs from the ground, green where it rains
    let damp = worn * (1.0 - smoothstep(0.1, 0.35 + 0.8 * wet, y + 0.3 * blotch(at, 0.3)));
    o.alb = mix(o.alb, o.alb * vec3<f32>(0.45, 0.52, 0.36), damp);
    return o;
}
// where a forge or a furnace has stood for years: black, more the higher up, in drifts
fn sooted(alb: vec3<f32>, up: f32, high: f32, p: vec2<f32>) -> vec3<f32> {
    let k = mix(0.1, 0.55, smoothstep(0.6, max(high, 0.7), up)) * (0.45 + 1.1 * blotch(p, 0.9));
    return mix(alb, vec3<f32>(0.018, 0.015, 0.013), clamp(k, 0.0, 0.68));
}
fn toss2(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.547); }
// what is painted on a wall outside: boards, bricks or plaster, the stone foot, windows and the front door. q: along, over the floor, towards the back;
// size: half as long, half as deep, height of the walls over the floor, of a storey. real: near by, where windows and doors are none of paint (rooms.wgsl)
struct Paint { alb: vec3<f32>, lit: f32, glass: f32, slope: vec2<f32>, rough: f32 }
fn wall_paint(f: u32, q: vec3<f32>, size: vec4<f32>, paint: vec4<f32>, own: f32, open: vec2<u32>, px: f32, dist: f32, real: bool, wood_paint: vec3<f32>) -> Paint {
    let what = floor(own);
    let seed = fract(own);
    let s = select(q.z, q.x, f < 2u);                          // along the wall
    let wide = select(size.y, size.x, f < 2u);
    var n1 = 0.5;
    if (dist < 400.0) { n1 = vnoise(vec2<f32>(s * 1.7 + seed * 90.0, q.y * 1.1 + f32(f) * 13.0)) * 0.6 + vnoise(vec2<f32>(s * 9.0, q.y * 7.0 + seed * 40.0)) * 0.4; }
    var glass = 0.0;
    let y = q.y;
    let high = size.w;
    let n_st = max(floor(size.z / high), 1.0);
    // the stone foot under the floor, the wall's own material over it
    let foot = y < 0.0;
    var m = wall_stuff(paint.rgb);
    var tint = paint.rgb;
    if (foot) { m = M_STONE; tint = vec3<f32>(0.20, 0.19, 0.17); }
    var t = stuff_at(m, q, face_way(f), tint);
    if (!foot) { t = worn_wall(t, m, q, s, y, face_way(f), seed); }
    var alb = t.alb * (0.90 + 0.20 * n1);
    var lit = t.ao;
    var slope = t.slope;
    var rough = t.rough;
    alb *= 1.0 - 0.35 * smoothstep(0.6, 0.0, y) * n1;          // splashed
    let st = clamp(floor(y / high), 0.0, n_st - 1.0);
    let firm = what >= 1.0;
    var first = open.x;
    for (var k = 0u; k < f; k++) { first += (open.y >> (8u * k)) & 255u; }
    let last = first + ((open.y >> (8u * f)) & 255u);
    for (var j = first; j < last; j++) {
        let o = openings[j];
        if (f32((o.tag >> 2u) & 63u) != st) { continue; }
        let kind = o.tag & 3u;
        let half = vec2<f32>(f32(o.tag >> 16u) * 0.001, o.high);
        let p = vec2<f32>(s - o.at, y - o.y);
        if (kind == DOOR || kind == DOUBLE) {
            let dw = half.x;
            let dh = half.y * 2.0;
            if (!real) {
                // steps from the ground to the floor
                let drop = paint.a;
                let stair = pane(vec2<f32>(p.x, y + drop * 0.5), vec2<f32>(dw + 0.25, drop * 0.5), px);
                alb = mix(alb, vec3<f32>(0.30, 0.285, 0.26) * (0.8 + 0.4 * n1), stair);
                lit = mix(lit, 1.0 - 0.6 * lines(y, 0.18, 0.03, px), stair);
            }
            let frame = pane(vec2<f32>(p.x, p.y - 0.04), vec2<f32>(dw + 0.12, half.y + 0.09), px);
            alb = mix(alb, vec3<f32>(0.55, 0.52, 0.46), frame);
            lit = mix(lit, 1.0, frame);
            slope *= 1.0 - frame;
            if (!real) {
                let leaf = pane(vec2<f32>(p.x, y - dh * 0.5), half, px);
                // (a door is boards too)
                let wood = stuff_at(M_BOARDS, q, face_way(f), door_tone(seed));
                alb = mix(alb, wood.alb, leaf);
                slope = mix(slope, wood.slope, leaf);
                // each of two leaves is made as a door of its own
                let two = kind == DOUBLE;
                let hw = select(dw, dw * 0.5, two);
                let make = door_make((o.tag >> 8u) & 255u, vec2<f32>(select(p.x, abs(p.x) - hw, two), y), vec2<f32>(hw, dh), px);
                lit = mix(lit, wood.ao * (1.0 - 0.55 * make.x) * (1.0 - 0.5 * lines(p.x, dw, 0.02, px) * f32(two)), leaf);
                alb = mix(alb, vec3<f32>(0.018, 0.021, 0.024), leaf * make.y);
                glass = max(glass, leaf * make.y);
            }
        } else if (kind == SIGN) {
            // over the door of a business a board in the colour the map gives it
            let b = pane(p, half, px);
            var c = vec3<f32>(0.22, 0.42, 0.10);
            if (what == 2.0) { c = vec3<f32>(0.75, 0.28, 0.05); } else if (what == 3.0) { c = vec3<f32>(0.10, 0.34, 0.62); } else if (what == 4.0) { c = vec3<f32>(0.52, 0.18, 0.48); }
            alb = mix(alb, c * 0.8, b);
            lit = mix(lit, 1.0, b);
            slope *= 1.0 - b;
        } else if (y > 0.0 && y < n_st * high) {
            let under = -p.y - half.y - 0.08;
            if (under > 0.0 && under < 1.1 && abs(p.x) < half.x + 0.12) {
                let run = vnoise(vec2<f32>(p.x * 22.0 + seed * 40.0, under * 2.0)) * (1.0 - under / 1.1);
                alb *= 1.0 - 0.75 * worn * smoothstep(0.15, 0.75, run);
            }
            let frame = pane(p, half + 0.08, px);
            alb = mix(alb, wood_paint, frame);
            lit = mix(lit, 1.0, frame);
            slope *= 1.0 - frame;
            if (!real) {
                let style = (o.tag >> 8u) & 255u;
                let cols = f32(style & 7u);
                let rows = f32((style >> 3u) & 7u);
                var upright = lines(p.x + half.x, 2.0 * half.x / cols, 0.045, px);
                var level = lines(p.y + half.y, 2.0 * half.y / rows, 0.045, px);
                if ((style & 64u) != 0u) {                     // a light at the top, over the casements
                    let bar = p.y - 0.4 * half.y;
                    upright *= clamp(0.5 - bar / px, 0.0, 1.0);
                    level = clamp((0.0225 - abs(bar)) / px + 0.5, 0.0, 1.0);
                }
                let in_it = pane(p, half, px) * (1.0 - max(upright, level));
                alb = mix(alb, vec3<f32>(0.018, 0.021, 0.024), in_it);
                glass = max(glass, in_it);
            }
        }
    }
    return Paint(alb, lit, glass, slope, rough);
}
// what a door leaf of this make (build.rs: door_style) shows. u: from the middle of the leaf, over its foot; half: half as wide, as high.
// x: joints and mouldings (darker), y: glass
fn door_make(style: u32, u: vec2<f32>, half: vec2<f32>, px: f32) -> vec2<f32> {
    let w = half.x;
    let h = half.y;
    var dark = 0.0;
    var glass = 0.0;
    if (style == 1u || style == 4u) {                          // planks
        dark = lines(u.x + w, w * 0.4, 0.015, px);
        if (style == 4u) {                                     // two ledges and a brace across them
            let lo = h * 0.14;
            let hi = h * 0.84;
            let ledge = max(pane(u - vec2<f32>(0.0, lo), vec2<f32>(w * 0.9, 0.07), px), pane(u - vec2<f32>(0.0, hi), vec2<f32>(w * 0.9, 0.07), px));
            let slant = mix(lo, hi, clamp(u.x / (1.8 * w) + 0.5, 0.0, 1.0));
            let brace = clamp((0.075 - abs(u.y - slant)) / px + 0.5, 0.0, 1.0) * pane(u - vec2<f32>(0.0, h * 0.5), vec2<f32>(w * 0.9, h * 0.34), px);
            dark = max(dark, max(ledge, brace) * 0.75);
        }
    } else {
        // panels: a moulding round each
        let cols = select(1.0, 2.0, style == 2u);
        let pw = (w * 0.66) / cols;
        let x = select(u.x, abs(u.x) - w * 0.38, style == 2u);
        for (var k = 0; k < 2; k++) {
            let mid = h * select(0.28, 0.74, k == 1);
            let ph = h * select(0.19, 0.18, k == 1);
            let q = vec2<f32>(x, u.y - mid);
            if (style == 3u && k == 1) {                       // a window where the upper one would be
                glass = pane(q, vec2<f32>(pw, ph), px) * (1.0 - lines(x + pw, pw, 0.03, px));
            } else {
                dark = max(dark, pane(q, vec2<f32>(pw, ph), px) - pane(q, vec2<f32>(pw - 0.025, ph - 0.025), px));
            }
        }
    }
    return vec2<f32>(dark, glass);
}
// the paint on the woodwork of windows, to be told across a street: by the year and the money of a home, by what a business is (as its sign)
fn joinery_tone(own: f32, facts: u32) -> vec3<f32> {
    let what = floor(own);
    if (what >= 1.0 && what < 9.0) {
        var c = vec3<f32>(0.05, 0.14, 0.04);
        if (what == 2.0) { c = vec3<f32>(0.30, 0.085, 0.015); } else if (what == 3.0) { c = vec3<f32>(0.03, 0.10, 0.24); } else if (what == 4.0) { c = vec3<f32>(0.17, 0.04, 0.15); }
        return c;
    }
    const WHITE = vec3<f32>(0.68, 0.68, 0.64);
    const CREAM = vec3<f32>(0.62, 0.52, 0.30);
    const OCHRE = vec3<f32>(0.42, 0.23, 0.035);
    const OXBLOOD = vec3<f32>(0.23, 0.028, 0.02);
    const GREEN = vec3<f32>(0.028, 0.13, 0.065);
    const BLUE = vec3<f32>(0.045, 0.13, 0.30);
    const TAR = vec3<f32>(0.055, 0.033, 0.02);
    const BARE = vec3<f32>(0.21, 0.18, 0.14);
    let k = u32(fract(fract(own) * 29.0) * 3.0);
    let year = year_of(facts);
    let rich = wealth_of(facts) > 0.62;
    var l = array<vec3<f32>, 3>(OCHRE, BLUE, GREEN);
    if (year < 110u) {
        l = array<vec3<f32>, 3>(TAR, BARE, OXBLOOD);
        if (rich) { l = array<vec3<f32>, 3>(OXBLOOD, GREEN, TAR); }
    } else if (year > 215u) {
        l = array<vec3<f32>, 3>(WHITE, BLUE, OCHRE);
        if (rich) { l = array<vec3<f32>, 3>(WHITE, CREAM, BLUE); }
    } else if (rich) {
        l = array<vec3<f32>, 3>(CREAM, GREEN, WHITE);
    } else if (wealth_of(facts) < 0.3) {
        l = array<vec3<f32>, 3>(BARE, OCHRE, OXBLOOD);
    }
    return l[min(k, 2u)];
}
fn door_tone(seed: f32) -> vec3<f32> {
    let h = fract(seed * 13.0);
    return mix(mix(vec3<f32>(0.16, 0.085, 0.04), vec3<f32>(0.05, 0.12, 0.09), step(0.45, h)), vec3<f32>(0.20, 0.03, 0.025), step(0.78, h));
}
// a house between the camera and the player is opened in a narrow circle, when seen from above
fn cut_house(rel: vec3<f32>) -> f32 {
    if (g.cut.w <= 0.0) { return 1.0; }
    let l = length(g.cut.xyz);
    let d = g.cut.xyz / l;
    let along = dot(rel, d);
    let off = length(rel - d * along) * l / max(along, 0.1);
    return 1.0 - 0.94 * (1.0 - smoothstep(l - 1.2, l - 0.5, along)) * (1.0 - smoothstep(1.7, 3.1, off)) * smoothstep(0.2, 0.6, rel.y - g.cut2.x);
}
@fragment
fn fs_home(in: HV) -> @location(0) vec4<f32> {
    let dist = length(in.wp);
    let d = in.wp / max(dist, 1.0e-4);
    let wp = world_of(in.wp);
    let px = max(length(vec2<f32>(length(dpdx(in.wp)), length(dpdy(in.wp)))) * 0.7, 1.0e-4);
    age_of(in.facts, in.n.z);
    q_dx = dpdx(in.q);
    q_dy = dpdy(in.q);
    // the way the face looks in the building, towards the eye: from how the place on it runs across the screen
    let flat_way = cross(q_dy, q_dx);
    let nl = select(vec3<f32>(0.0, 1.0, 0.0), normalize(flat_way), dot(flat_way, flat_way) > 1.0e-20);
    let keep = min(in.keep, cut_house(in.wp));
    if (keep < 0.999 && ign(in.pos.xy) >= keep) { discard; }
    var n = in.n.xyz;
    if (dot(n, d) > 0.0) { n = -n; }                           // a roof from below
    let what = floor(in.more.w);
    let seed = fract(in.more.w);
    let plain = what >= 9.0;
    let q = in.q;
    let s = select(q.z, q.x, in.f < 2u);                       // along the wall
    let wide = select(in.size.y, in.size.x, in.f < 2u);
    let fine = 1.0 - smoothstep(0.02, 0.10, px);
    var n1 = 0.5;
    if (dist < 400.0) { n1 = vnoise(vec2<f32>(s * 1.7 + seed * 90.0, q.y * 1.1 + f32(in.f) * 13.0)) * 0.6 + vnoise(vec2<f32>(s * 9.0, q.y * 7.0 + seed * 40.0)) * 0.4; }
    var alb = in.paint.rgb;
    var rough = 0.9;
    var glass = 0.0;
    var lit = 1.0;                                             // what a corner or a line keeps of the sky
    var slope = vec2<f32>(0.0);                                // of the material on the face
    if (plain) {
        // planks of a bridge and what is under them: boards, their grain along the longer way
        q_dx = q_dx.zyx;
        q_dy = q_dy.zyx;
        let t = stuff_at(M_BOARDS, q.zyx, vec3<f32>(0.0, 1.0, 0.0), in.paint.rgb);
        alb = t.alb * (0.85 + 0.3 * n1);
        lit = t.ao * (1.0 - 0.5 * lines(q.x, 0.24, 0.02, px) * step(0.3, in.size.y));
    } else if (in.f == 5u) {
        // gables, dormers and false fronts: of what the walls are
        let t = stuff_at(wall_stuff(in.paint.rgb), q, nl, in.paint.rgb);
        alb = t.alb * (0.90 + 0.20 * n1);
        lit = t.ao;
        slope = t.slope;
        rough = t.rough;
    } else if (in.f >= 10u) {
        // trim, dark timber and iron, dressed stone (build.wgsl: face_of)
        var c = vec3<f32>(0.52, 0.49, 0.42);
        if (in.f == 13u) { c = joinery_tone(in.more.w, in.facts); }
        else if (in.f == 11u) { c = vec3<f32>(0.045, 0.058, 0.055); } else if (in.f == 12u) { c = vec3<f32>(0.27, 0.255, 0.22); }
        // dressed stone has its grain and joints; the rest is wood, painted (trim, frames) or tarred (timber)
        let stone = in.f == 12u;
        let timber = in.f == 11u;
        let t = stuff_at(select(M_BOARDS, M_STONE, stone), q, nl, c);
        let much = select(select(0.55, 0.85, timber), 0.9, stone);
        alb = mix(c, t.alb, much) * (0.85 + 0.3 * n1);
        lit = mix(1.0, t.ao, much);
        slope = t.slope * much;
        rough = select(select(0.55, 0.7, timber), 0.85, stone);
        // old paint flakes to the wood
        if (!stone && !timber) {
            let edge = 1.05 - 0.3 * worn;
            let bare = smoothstep(edge, edge + 0.05, blotch(vec2<f32>((q.x + q.z) * 6.0, q.y * 1.5) + seed * 13.0, 0.7));
            alb = mix(alb, vec3<f32>(0.14, 0.12, 0.095) * (0.6 + 0.8 * n1), bare);
            rough = mix(rough, 0.9, bare);
        }
    } else if (in.f == 4u) {
        let m = roof_stuff(in.cover.rgb);
        // an old roof sags between its ends, and its rows with it
        let along = clamp(q.x / in.size.x, -1.0, 1.0);
        let bow = 1.0 - along * along;
        let t = stuff_at(m, q + vec3<f32>(0.0, 0.2 * worn * bow, 0.0), nl, in.cover.rgb);
        alb = t.alb * (0.86 + 0.28 * n1) * (1.0 - 0.22 * worn * bow * smoothstep(0.0, 1.0, blotch(q.xy, 1.6)));
        lit = t.ao;
        slope = t.slope;
        rough = t.rough;
        // mended in places
        let row = q.y / 0.75;
        let cell = vec2<f32>(floor(q.x / 1.9 + floor(row) * 0.37 + seed * 7.0), floor(row));
        let die = toss2(cell);
        if (die < 0.11 * worn) { alb *= select(0.62, 1.45, fract(die * 137.0) > 0.45); }
        if (m == M_TIN) {
            let rust = smoothstep(0.92 - 0.5 * worn, 1.0, blotch(vec2<f32>(q.x, q.y * 0.35) + seed * 31.0, 0.6));
            alb = mix(alb, vec3<f32>(0.20, 0.075, 0.03) * (0.7 + 0.6 * n1), rust);
            rough = mix(rough, 0.9, rust);
        } else {
            // moss keeps to the side the sun misses, and to the eaves where the water stays
            let eaves = 1.0 - smoothstep(0.0, max(in.size.w, 0.5), q.y - in.size.z);
            let grows = worn * (0.35 + 0.65 * wet) * (0.3 + 0.7 * max(-south, 0.0)) + 0.18 * worn * eaves;
            let tuft = vnoise(vec2<f32>(q.x, q.y * 1.6) * 11.0);
            let moss = smoothstep(0.96 - 0.48 * grows, 1.12 - 0.48 * grows, blotch(q.xy + seed * 47.0, 0.8) + 0.12 * eaves + 0.22 * (tuft - 0.5)) * (0.45 + 0.4 * tuft);
            alb = mix(alb, vec3<f32>(0.055, 0.066, 0.022) * (0.5 + tuft), moss);
            rough = mix(rough, 0.95, moss);
        }
    } else if (in.f == 6u) {
        let t = stuff_at(M_BRICK, q, nl, vec3<f32>(0.22, 0.095, 0.065));      // chimneys are of brick
        // and black where the smoke has passed
        alb = t.alb * (0.8 + 0.4 * n1) * (1.0 - 0.6 * (0.3 + 0.7 * worn) * smoothstep(in.size.z + in.size.w, in.size.z + in.size.w + 0.6, q.y));
        lit = t.ao;
        slope = t.slope;
    } else {
        let w = wall_paint(in.f, vec3<f32>(q.x, q.y - in.more.x, q.z), vec4<f32>(in.size.xy, in.size.z - in.more.x, in.more.z), in.paint, in.more.w, in.open, px, dist, false, joinery_tone(in.more.w, in.facts));
        alb = w.alb;
        lit = w.lit;
        glass = w.glass;
        slope = w.slope;
        rough = w.rough;
    }
    if (in.soot == 1u && !plain) { alb = sooted(alb, q.y, in.size.z, vec2<f32>(q.x + q.z, q.y)); }
    let face = n;
    n = bumped(face, slope);
    alb *= mix(1.0, 0.65, pv(P_WETNESS)) * mix(0.75, 1.0, lit);
    let sun = g.sun.xyz;
    let ndl = max(dot(n, sun), 0.0);
    var vis = 0.0;
    if (in.n.w > 0.002 && sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + face * 0.08, in.pos.xy)) * in.n.w; }
    let hy = max(q.y - in.more.x, 0.1);
    let gi = gi_at(wp, hy + 0.3, n);
    // the ground and the eaves take some of the sky
    var ao = mix(0.55, 1.0, smoothstep(-0.4, 1.4, q.y - in.more.x + in.paint.a));
    if (in.f < 4u && !plain) { ao *= mix(0.62, 1.0, smoothstep(0.0, 0.9, in.size.z - q.y + select(0.0, in.size.w, in.f >= 2u))); }
    if (face.y < -0.1) { ao *= 0.55; }
    if (plain) { ao = 0.9; }
    var col = alb * (sun_col() * (ndl * vis * lit) + amb_of(gi, n) * (ao * lit));
    let smooth_ = 1.0 - rough;
    let tight = 2.0 + 60.0 * smooth_ * smooth_;
    col += sun_col() * (0.04 * (tight + 2.0) * 0.125 * pow(max(dot(n, normalize(sun - d)), 0.0), tight) * smooth_ * ndl * vis * lit);
    // the sky, and the sun, in the windows; a little on wet tiles
    let nv = max(-dot(n, d), 0.02);
    let fr = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
    let r = reflect(d, n);
    let shine = max(glass, pv(P_WETNESS) * 0.25 * (1.0 - rough * 0.5));
    if (shine > 0.001) {
        col += mix(gi.up, gi.down, smoothstep(-0.25, 0.25, r.y)) * (fr * shine * ao);
        let nh = max(dot(n, normalize(sun - d)), 0.0);
        col += sun_col() * (pow(nh, 220.0) * 6.0 * fr * ndl * vis * glass);
    }
    return vec4<f32>(fogged(col, dist, d), 1.0);
}
