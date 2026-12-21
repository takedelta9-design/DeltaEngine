// The houses, businesses and bridges of the people (towns.rs): boxes with a roof, made from nothing but their size. Doors, windows, planks and
// tiles are painted on by the pixel, and fade to their mean colour where they would be smaller than one. After common.wgsl.
@group(0) @binding(251) var<uniform> hsun: mat4x4<f32>;       // a map of the sun at close range, from places counted from the camera
@group(0) @binding(252) var<uniform> hcasc: vec4<u32>;        // which cascade
const OVER: f32 = 0.35;                                       // how far a roof stands out (towns.rs has the same)
struct HIn {
    @location(0) at: vec4<f32>,       // the foot of its middle; which way its long side runs
    @location(1) size: vec4<f32>,     // half as long, half as deep, height of the walls, height of the roof
    @location(2) paint: vec4<f32>,    // square root; a: how far the ground at the door lies under the floor / 8
    @location(3) cover: vec4<f32>,
    @location(4) more: vec4<f32>,     // height of the floor over the foot, rise of a bridge, height of a storey, what it is + a number of its own
}
struct HP { q: vec3<f32>, n: vec3<f32>, f: u32 }              // along, up, towards the back; which side
fn corner(i: u32) -> vec2<f32> {
    return vec2<f32>(select(0.0, 1.0, i == 1u || i == 2u || i == 4u), select(0.0, 1.0, i == 2u || i == 4u || i == 5u));
}
fn home_point(vi: u32, s: vec4<f32>, more: vec4<f32>) -> HP {
    var o = HP(vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0), 9u);
    let plain = more.w >= 9.0;
    if (vi < 24u) {
        let c = corner(vi % 6u);
        let f = vi / 6u;
        let u = c.x * 2.0 - 1.0;
        let y = c.y * s.z;
        o.f = f;
        if (f == 0u) { o.q = vec3<f32>(u * s.x, y, -s.y); o.n = vec3<f32>(0.0, 0.0, -1.0); }
        else if (f == 1u) { o.q = vec3<f32>(u * s.x, y, s.y); o.n = vec3<f32>(0.0, 0.0, 1.0); }
        else if (f == 2u) { o.q = vec3<f32>(s.x, y, u * s.y); o.n = vec3<f32>(1.0, 0.0, 0.0); }
        else { o.q = vec3<f32>(-s.x, y, u * s.y); o.n = vec3<f32>(-1.0, 0.0, 0.0); }
    } else if (vi < 30u) {
        let e = select(-1.0, 1.0, vi < 27u);
        let k = (vi - 24u) % 3u;
        o.q = vec3<f32>(e * s.x, s.z + select(0.0, s.w, k == 2u), select(select(-s.y, s.y, k == 1u), 0.0, k == 2u));
        o.n = vec3<f32>(e, 0.0, 0.0);
        o.f = select(3u, 2u, vi < 27u);
    } else if (vi < 42u) {
        let c = corner((vi - 30u) % 6u);
        let b = select(-1.0, 1.0, vi >= 36u);
        let over = select(OVER, 0.0, plain);
        let k = s.w / s.y;
        o.q = vec3<f32>((c.x * 2.0 - 1.0) * (s.x + over), mix(s.z - over * k, s.z + s.w, c.y) + select(0.03, 0.0, plain), mix(b * (s.y + over), 0.0, c.y));
        o.n = normalize(vec3<f32>(0.0, 1.0, b * k));
        o.f = 4u;
    } else if (plain) {
        if (vi < 48u) {                                        // a bridge is seen from below as well
            let c = corner(vi - 42u) * 2.0 - 1.0;
            o.q = vec3<f32>(c.x * s.x, 0.0, c.y * s.y);
            o.n = vec3<f32>(0.0, -1.0, 0.0);
            o.f = 5u;
        }
    } else if (s.w > 1.4) {                                    // the chimney
        let f = (vi - 42u) / 6u;
        let c = corner((vi - 42u) % 6u);
        let u = c.x * 2.0 - 1.0;
        let lo = s.z + s.w * 0.35;
        let hi = s.z + s.w + 0.7;
        var p = vec3<f32>(0.0);
        if (f == 4u) { p = vec3<f32>(u, hi, c.y * 2.0 - 1.0); }
        else if (f < 2u) { let b = select(-1.0, 1.0, f == 1u); p = vec3<f32>(u, mix(lo, hi, c.y), b); o.n = vec3<f32>(0.0, 0.0, b); }
        else { let b = select(-1.0, 1.0, f == 3u); p = vec3<f32>(b, mix(lo, hi, c.y), u); o.n = vec3<f32>(b, 0.0, 0.0); }
        let side = select(-1.0, 1.0, fract(more.w * 7.0) > 0.5);
        o.q = vec3<f32>(side * s.x * 0.55 + p.x * 0.36, p.y, s.y * 0.30 + p.z * 0.30);
        o.f = 6u;
    }
    o.q.y += more.y * 0.5 * o.q.x / s.x;
    return o;
}
// from the camera; the world closes on itself
fn home_rel(at: vec4<f32>, q: vec3<f32>) -> vec3<f32> {
    var d = at.xyz - g.cam_pos.xyz;
    d -= vec3<f32>(1.0, 0.0, 1.0) * round(d * (1.0 / 262144.0)) * 262144.0;
    let c = cos(at.w);
    let s = sin(at.w);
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
}
@group(0) @binding(250) var<storage, read> nears: array<u32>;  // for each of these: 0, or which of `houses` it is + 1
@vertex
fn vs_home(v: HIn, @builtin(vertex_index) vi: u32, @builtin(instance_index) k: u32) -> HV {
    let p = home_point(vi, v.size, v.more);
    var o: HV;
    o.wp = home_rel(v.at, p.q);
    // near by its walls are real ones (rooms.wgsl), and only the roof is left to this
    let near = nears[k];
    o.keep = 1.0;
    if (near > 0u) {
        let h = houses[near - 1u];
        o.wp = part_rel(h, p.q - vec3<f32>(0.0, v.more.x, 0.0));
        o.keep = select(1.0 - opened(h), 0.0, vi < 24u);
        if (o.keep <= 0.0) {
            o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
            return o;
        }
    }
    o.pos = to_clip(o.wp);
    let c = cos(v.at.w);
    let s = sin(v.at.w);
    var light = 0.0;
    if (g.sun.y > -0.01) { let l = land_light(v.at.xyz + vec3<f32>(0.0, v.size.z, 0.0)); light = l.x * l.y; }
    o.n = vec4<f32>(c * p.n.x - s * p.n.z, p.n.y, s * p.n.x + c * p.n.z, light);
    o.q = p.q;
    o.size = v.size;
    o.paint = vec4<f32>(v.paint.rgb * v.paint.rgb, v.paint.a * 8.0);
    o.cover = vec4<f32>(v.cover.rgb * v.cover.rgb, 1.0);
    o.more = v.more;
    o.f = p.f;
    return o;
}
@vertex
fn vs_home_casc(v: HIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return g.sm[hcasc.x] * vec4<f32>(g.cam_pos.xyz + home_rel(v.at, home_point(vi, v.size, v.more).q), 1.0);
}
@vertex
fn vs_home_near(v: HIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var o = hsun * vec4<f32>(home_rel(v.at, home_point(vi, v.size, v.more).q), 1.0);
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
// what is painted on a wall outside: boards, bricks or plaster, the stone foot, windows and the front door. q: along, over the floor, towards the back;
// size: half as long, half as deep, height of the walls over the floor, of a storey. real: near by, where windows and doors are none of paint (rooms.wgsl)
struct Paint { alb: vec3<f32>, lit: f32, glass: f32 }
// the same as `window` in houses.rs: whether there is one in the i-th field of a wall
fn window(key: u32, f: u32, i: u32, st: u32) -> bool {
    var h = key ^ ((f * 0x9e3779b1u) ^ (i * 0x85ebca77u) ^ (st * 0xc2b2ae3du));
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    h *= 0x297a2d39u;
    h ^= h >> 15u;
    return h % 100u < 84u;
}
fn wall_paint(f: u32, q: vec3<f32>, size: vec4<f32>, paint: vec4<f32>, own: f32, px: f32, dist: f32, real: bool) -> Paint {
    let what = floor(own);
    let seed = fract(own);
    let s = select(q.z, q.x, f < 2u);                          // along the wall
    let wide = select(size.y, size.x, f < 2u);
    var n1 = 0.5;
    if (dist < 400.0) { n1 = vnoise(vec2<f32>(s * 1.7 + seed * 90.0, q.y * 1.1 + f32(f) * 13.0)) * 0.6 + vnoise(vec2<f32>(s * 9.0, q.y * 7.0 + seed * 40.0)) * 0.4; }
    var alb = paint.rgb;
    var lit = 1.0;
    var glass = 0.0;
    let y = q.y;
    let high = size.w;
    let n_st = max(floor(size.z / high), 1.0);
    let tone = dot(alb, vec3<f32>(0.3, 0.6, 0.1));
    // boards on dark walls, plaster on light ones, bricks on red ones
    if (alb.r > alb.g * 2.0 && alb.g > 0.07) { lit = 1.0 - 0.35 * max(lines(y, 0.085, 0.012, px), lines(s + floor(y / 0.085) * 0.115, 0.23, 0.012, px)); }
    else if (tone < 0.27) { lit = 1.0 - 0.5 * lines(s, 0.19, 0.016, px); }
    alb *= 0.84 + 0.32 * n1;
    alb *= 1.0 - 0.35 * smoothstep(0.6, 0.0, y) * n1;          // splashed
    if (y < 0.0) {
        alb = vec3<f32>(0.20, 0.19, 0.17) * (0.65 + 0.7 * n1);
        lit = 1.0 - 0.45 * max(lines(y, 0.32, 0.03, px), lines(s + floor(y / 0.32) * 0.23, 0.55, 0.03, px));
    }
    let n_w = max(floor(wide * 2.0 / 2.7), 1.0);
    let w = wide * 2.0 / n_w;
    let i = clamp(floor((s + wide) / w), 0.0, n_w - 1.0);
    let x = s + wide - (i + 0.5) * w;
    let st = clamp(floor(y / high), 0.0, n_st - 1.0);
    let yy = y - st * high;
    let firm = what >= 1.0;
    if (f == 0u && st == 0.0 && i == floor(n_w * 0.5)) {
        let dw = select(0.50, 0.95, firm);
        let dh = select(2.05, min(high - 0.5, 2.5), firm);
        if (!real) {
            // steps from the ground to the floor
            let drop = paint.a;
            let stair = pane(vec2<f32>(x, y + drop * 0.5), vec2<f32>(dw + 0.25, drop * 0.5), px);
            alb = mix(alb, vec3<f32>(0.30, 0.285, 0.26) * (0.8 + 0.4 * n1), stair);
            lit = mix(lit, 1.0 - 0.6 * lines(y, 0.18, 0.03, px), stair);
        }
        let frame = pane(vec2<f32>(x, y - dh * 0.5 - 0.04), vec2<f32>(dw + 0.12, dh * 0.5 + 0.09), px);
        alb = mix(alb, vec3<f32>(0.55, 0.52, 0.46), frame);
        lit = mix(lit, 1.0, frame);
        if (!real) {
            let leaf = pane(vec2<f32>(x, y - dh * 0.5), vec2<f32>(dw, dh * 0.5), px);
            alb = mix(alb, door_tone(seed), leaf);
            lit = mix(lit, 1.0 - 0.5 * lines(x, dw * select(0.5, 1.0, firm), 0.02, px), max(frame, leaf));
        }
        // over the door of a business a board in the colour the map gives it
        if (firm) {
            let b = pane(vec2<f32>(x, y - dh - 0.45), vec2<f32>(min(w * 0.46, 1.6), 0.24), px);
            var c = vec3<f32>(0.22, 0.42, 0.10);
            if (what == 2.0) { c = vec3<f32>(0.75, 0.28, 0.05); } else if (what == 3.0) { c = vec3<f32>(0.10, 0.34, 0.62); } else if (what == 4.0) { c = vec3<f32>(0.52, 0.18, 0.48); }
            alb = mix(alb, c * 0.8, b);
            lit = mix(lit, 1.0, b);
        }
    } else if (y > 0.0 && y < n_st * high && w > 1.5 && window(bitcast<u32>(own), f, u32(i), u32(st))) {
        let half = vec2<f32>(0.48, high * 0.205);
        let p = vec2<f32>(x, yy - high * 0.56);
        let frame = pane(p, half + 0.08, px);
        alb = mix(alb, vec3<f32>(0.58, 0.56, 0.50), frame);
        lit = mix(lit, 1.0, frame);
        if (!real) {
            glass = pane(p, half, px) * (1.0 - max(lines(p.x + 0.48, 0.48, 0.045, px), lines(p.y, half.y, 0.045, px)));
            alb = mix(alb, vec3<f32>(0.018, 0.021, 0.024), glass);
        }
    }
    return Paint(alb, lit, glass);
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
    if (plain || in.f == 5u) {
        alb *= 0.75 + 0.5 * n1;
        let l = select(s, q.x, in.f >= 4u);
        lit = 1.0 - 0.6 * lines(l, 0.24, 0.02, px) * step(0.3, in.size.y);
    } else if (in.f == 4u) {
        // rows of tiles from the eaves to the ridge
        let up = (1.0 - abs(q.z) / (in.size.y + OVER)) * length(vec2<f32>(in.size.y, in.size.w));
        let row = floor(up / 0.28);
        alb = in.cover.rgb * (0.72 + 0.56 * mix(0.5, n1, 0.7));
        alb *= mix(1.0, 0.8 + 0.4 * fract(sin(row * 12.9 + floor(q.x / 0.31 + row * 0.5) * 78.2) * 437.5), fine);
        lit = (1.0 - 0.55 * lines(up, 0.28, 0.035, px)) * (1.0 - 0.3 * lines(q.x + row * 0.155, 0.31, 0.02, px));
        rough = 0.75;
    } else if (in.f == 6u) {
        alb = vec3<f32>(0.20, 0.10, 0.07) * (0.7 + 0.6 * n1);
        lit = 1.0 - 0.4 * lines(q.y, 0.09, 0.012, px);
    } else {
        let w = wall_paint(in.f, vec3<f32>(q.x, q.y - in.more.x, q.z), vec4<f32>(in.size.xy, in.size.z - in.more.x, in.more.z), in.paint, in.more.w, px, dist, false);
        alb = w.alb;
        lit = w.lit;
        glass = w.glass;
    }
    alb *= mix(1.0, 0.65, pv(P_WETNESS)) * mix(0.75, 1.0, lit);
    let sun = g.sun.xyz;
    let ndl = max(dot(n, sun), 0.0);
    var vis = 0.0;
    if (in.n.w > 0.002 && sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + n * 0.08, in.pos.xy)) * in.n.w; }
    let hy = max(q.y - in.more.x, 0.1);
    let gi = gi_at(wp, hy + 0.3, n);
    // the ground and the eaves take some of the sky
    var ao = mix(0.55, 1.0, smoothstep(-0.4, 1.4, q.y - in.more.x + in.paint.a));
    if (in.f < 4u && !plain) { ao *= mix(0.62, 1.0, smoothstep(0.0, 0.9, in.size.z - q.y + select(0.0, in.size.w, in.f >= 2u))); }
    if (n.y < -0.1) { ao *= 0.55; }
    if (plain) { ao = 0.9; }
    var col = alb * (sun_col() * (ndl * vis * lit) + amb_of(gi, n) * (ao * lit));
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
