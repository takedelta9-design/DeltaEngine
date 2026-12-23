// What lies between the houses (yards.rs says where): every thing is one of a few simple shapes, made here from the number of the corner. What its
// surface is (boards, stone, leaves ...) is drawn by the pixel and fades to its mean colour where it would be smaller than one. After
// common.wgsl, build.wgsl and homes.wgsl, whose ways to a box, to the camera and to open a house that hides the player it uses.
const Y_BOX: u32 = 0u;
const Y_GABLE: u32 = 1u;
const Y_ROUND: u32 = 2u;
const Y_BLOB: u32 = 3u;
const Y_CONE: u32 = 4u;
const Y_WHEEL: u32 = 5u;
const Y_LEAN: u32 = 6u;
const Y_PLAIN: u32 = 0u;
const Y_BOARDS: u32 = 1u;
const Y_STONE: u32 = 2u;
const Y_LEAVES: u32 = 3u;
const Y_SOIL: u32 = 4u;
const Y_CLOTH: u32 = 5u;
const Y_STRAW: u32 = 6u;
const Y_LOGS: u32 = 7u;
const Y_DARK: u32 = 8u;
const Y_GLASS: u32 = 9u;
const Y_PAVE: u32 = 10u;
struct YIn {
    @location(0) at: vec3<f32>,      // the middle of its underside, from the middle of the world
    @location(1) way: f32,           // which way its x runs
    @location(2) half: vec3<f32>,    // half as long, how high, half as wide
    @location(3) shape: u32,
    @location(4) colour: vec4<f32>,  // square roots; a: what its surface is / 255
    @location(5) seed: u32,
}
struct YP { q: vec3<f32>, n: vec3<f32> }
fn y_around(i: u32) -> vec2<f32> {
    let a = f32(i) * 0.7853982;
    return vec2<f32>(cos(a), sin(a));
}
fn y_hash(k: u32) -> f32 {
    var h = k * 0x9e3779b1u;
    h ^= h >> 15u;
    h *= 0x2c1b3c6du;
    h ^= h >> 12u;
    return f32(h >> 8u) / 16777216.0;
}
// a corner of the twenty-sided ball
fn y_ico(i: u32) -> vec3<f32> {
    const T = 1.618034;
    var p = array<vec3<f32>, 12>(vec3<f32>(-1.0, T, 0.0), vec3<f32>(1.0, T, 0.0), vec3<f32>(-1.0, -T, 0.0), vec3<f32>(1.0, -T, 0.0), vec3<f32>(0.0, -1.0, T), vec3<f32>(0.0, 1.0, T),
        vec3<f32>(0.0, -1.0, -T), vec3<f32>(0.0, 1.0, -T), vec3<f32>(T, 0.0, -1.0), vec3<f32>(T, 0.0, 1.0), vec3<f32>(-T, 0.0, -1.0), vec3<f32>(-T, 0.0, 1.0));
    return p[i] * 0.525731;
}
fn y_point(vi: u32, v: YIn) -> YP {
    let h = v.half;
    var o = YP(vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0));
    let c = corner(vi % 6u);
    if (v.shape == Y_BOX) {
        let lo = vec3<f32>(-h.x, 0.0, -h.z);
        let hi = h;
        if (vi < 24u) { let p = box_side(vi / 6u, c, lo, hi); o = YP(p.q, p.n); }
        else if (vi < 30u) { o.q = vec3<f32>(mix(lo.x, hi.x, c.x), hi.y, mix(lo.z, hi.z, c.y)); }
        else { o.q = vec3<f32>(mix(lo.x, hi.x, c.x), 0.0, mix(lo.z, hi.z, c.y)); o.n = vec3<f32>(0.0, -1.0, 0.0); }
    } else if (v.shape == Y_GABLE) {
        if (vi < 12u) {
            let s = select(-1.0, 1.0, vi >= 6u);
            o.q = vec3<f32>((c.x * 2.0 - 1.0) * h.x, mix(0.0, h.y, c.y), mix(s * h.z, 0.0, c.y));
            o.n = normalize(vec3<f32>(0.0, h.z, s * h.y));
        } else {
            let e = select(-1.0, 1.0, vi < 15u);
            let k = vi % 3u;
            o.q = vec3<f32>(e * h.x * 0.93, select(0.0, h.y, k == 2u), select(select(-h.z, h.z, k == 1u), 0.0, k == 2u));
            o.n = vec3<f32>(e, 0.0, 0.0);
        }
    } else if (v.shape == Y_ROUND) {
        if (vi < 48u) {
            let a = y_around(vi / 6u + u32(c.x));
            o.q = vec3<f32>(a.x * h.x, c.y * h.y, a.y * h.z);
            o.n = vec3<f32>(a.x, 0.0, a.y);
        } else {
            let k = (vi - 48u) % 3u;
            let a = y_around((vi - 48u) / 3u + select(0u, 1u, k == 2u));
            o.q = select(vec3<f32>(a.x * h.x, h.y, a.y * h.z), vec3<f32>(0.0, h.y, 0.0), k == 0u);
        }
    } else if (v.shape == Y_BLOB) {
        var f = array<u32, 60>(0u, 11u, 5u, 0u, 5u, 1u, 0u, 1u, 7u, 0u, 7u, 10u, 0u, 10u, 11u, 1u, 5u, 9u, 5u, 11u, 4u, 11u, 10u, 2u, 10u, 7u, 6u, 7u, 1u, 8u,
            3u, 9u, 4u, 3u, 4u, 2u, 3u, 2u, 6u, 3u, 6u, 8u, 3u, 8u, 9u, 4u, 9u, 5u, 2u, 4u, 11u, 6u, 2u, 10u, 8u, 6u, 7u, 9u, 8u, 1u);
        let k = f[vi % 60u];
        let d = y_ico(k);
        let r = 0.72 + 0.56 * y_hash(v.seed + k * 7u);
        o.q = vec3<f32>(d.x * h.x * r, h.y * 0.5 * (1.0 + d.y * r), d.z * h.z * r);
        o.n = d;
    } else if (v.shape == Y_CONE) {
        let k = vi % 3u;
        let a = y_around(vi / 3u + select(0u, 1u, k == 2u));
        let mid = y_around(vi / 3u) + y_around(vi / 3u + 1u);
        o.q = select(vec3<f32>(a.x * h.x, 0.0, a.y * h.z), vec3<f32>(0.0, h.y, 0.0), k == 1u);
        let m = normalize(mid);
        o.n = normalize(vec3<f32>(m.x * h.y, h.x, m.y * h.y));
    } else if (v.shape == Y_LEAN) {
        // a hand thick; its underside rises from the front (-z) to the back
        const T = 0.09;
        let up = normalize(vec3<f32>(0.0, 2.0 * h.z, -h.y));
        if (vi < 12u) {
            let top = vi < 6u;
            o.q = vec3<f32>((c.x * 2.0 - 1.0) * h.x, h.y * c.y + select(0.0, T, top), (c.y * 2.0 - 1.0) * h.z);
            o.n = select(-up, up, top);
        } else if (vi < 24u) {
            let s = select(-1.0, 1.0, vi >= 18u);
            o.q = vec3<f32>(s * h.x, h.y * c.x + T * c.y, (c.x * 2.0 - 1.0) * h.z);
            o.n = vec3<f32>(s, 0.0, 0.0);
        } else {
            let e = select(-1.0, 1.0, vi >= 30u);
            o.q = vec3<f32>((c.x * 2.0 - 1.0) * h.x, select(0.0, h.y, e > 0.0) + T * c.y, e * h.z);
            o.n = vec3<f32>(0.0, 0.0, e);
        }
    } else {
        let r = vec2<f32>(h.x, h.y * 0.5);
        if (vi < 48u) {
            let a = y_around(vi / 6u + u32(c.x));
            o.q = vec3<f32>(a.x * r.x, r.y + a.y * r.y, (c.y * 2.0 - 1.0) * h.z);
            o.n = vec3<f32>(a.x, a.y, 0.0);
        } else {
            let s = select(-1.0, 1.0, vi >= 72u);
            let i = (vi - 48u) % 24u;
            let k = i % 3u;
            let a = y_around(i / 3u + select(0u, 1u, k == 2u));
            o.q = select(vec3<f32>(a.x * r.x, r.y + a.y * r.y, s * h.z), vec3<f32>(0.0, r.y, s * h.z), k == 0u);
            o.n = vec3<f32>(0.0, 0.0, s);
        }
    }
    return o;
}
// a square's paving lies on the ground: its number holds how high each corner is, in centimetres, a signed byte each
fn y_lie(v: YIn, q: vec3<f32>) -> vec3<f32> {
    if (u32(v.colour.a * 255.0 + 0.5) != Y_PAVE) { return q; }
    let k = select(0u, 8u, q.x > 0.0) + select(0u, 16u, q.z > 0.0);
    return q + vec3<f32>(0.0, f32(extractBits(bitcast<i32>(v.seed), k, 8u)) * 0.01, 0.0);
}
// from the camera; the world closes on itself
fn y_rel(v: YIn, q: vec3<f32>) -> vec3<f32> {
    var d = v.at - g.cam_pos.xyz;
    d -= vec3<f32>(1.0, 0.0, 1.0) * round(d * (1.0 / 262144.0)) * 262144.0;
    let c = cos(v.way);
    let s = sin(v.way);
    return d + vec3<f32>(c * q.x - s * q.z, q.y, s * q.x + c * q.z);
}
struct YV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) q: vec3<f32>,
    @location(2) n: vec3<f32>,                              // in the world
    @location(3) @interpolate(flat) colour: vec3<f32>,
    @location(4) @interpolate(flat) half: vec3<f32>,
    @location(5) @interpolate(flat) what: vec3<u32>,        // its surface, its shape, its number
    @location(6) @interpolate(flat) light: f32,             // sunlight past the hills
}
@vertex
fn vs_yard(v: YIn, @builtin(vertex_index) vi: u32) -> YV {
    let p = y_point(vi, v);
    var o: YV;
    o.wp = y_rel(v, y_lie(v, p.q));
    o.pos = to_clip(o.wp);
    let c = cos(v.way);
    let s = sin(v.way);
    o.n = vec3<f32>(c * p.n.x - s * p.n.z, p.n.y, s * p.n.x + c * p.n.z);
    o.q = p.q;
    o.colour = v.colour.rgb * v.colour.rgb;
    o.half = v.half;
    o.what = vec3<u32>(u32(v.colour.a * 255.0 + 0.5), v.shape, v.seed);
    var light = 0.0;
    if (g.sun.y > -0.01) { let l = land_light(v.at + vec3<f32>(0.0, v.half.y, 0.0)); light = l.x * l.y; }
    o.light = light;
    return o;
}
@vertex
fn vs_yard_casc(v: YIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return g.sm[hcasc.x] * vec4<f32>(g.cam_pos.xyz + y_rel(v, y_lie(v, y_point(vi, v).q)), 1.0);
}
@vertex
fn vs_yard_near(v: YIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var o = hsun * vec4<f32>(y_rel(v, y_lie(v, y_point(vi, v).q)), 1.0);
    o.z = max(o.z, 0.0);
    return o;
}
@fragment
fn fs_yard(in: YV) -> @location(0) vec4<f32> {
    let dist = length(in.wp);
    let d = in.wp / max(dist, 1.0e-4);
    let wp = world_of(in.wp);
    let px = max(length(vec2<f32>(length(dpdx(in.wp)), length(dpdy(in.wp)))) * 0.7, 1.0e-4);
    let keep = cut_house(in.wp);
    if (keep < 0.999 && ign(in.pos.xy) >= keep) { discard; }
    var n = normalize(in.n);
    let sort = in.what.x;
    let shape = in.what.y;
    let q = in.q;
    let own = f32(in.what.z & 1023u);
    let fine = 1.0 - smoothstep(0.015, 0.07, px);
    // a wheel has spokes: between the hub and the rim one looks through it
    if (shape == Y_WHEEL && in.half.x > 0.3) {
        let r = vec2<f32>(q.x, q.y - in.half.y * 0.5);
        let l = length(r) / in.half.x;
        if (l > 0.18 && l < 0.74 && abs(fract(atan2(r.y, r.x) / 0.7853982 + 0.5) - 0.5) * 0.7853982 * length(r) > 0.035) { discard; }
    }
    let along = select(q.x, q.z, abs(q.z) < in.half.z - 0.004);       // along whichever face this is
    var n1 = 0.5;
    if (dist < 200.0) { n1 = vnoise(vec2<f32>(along * 3.1 + q.y * 0.7 + own, q.y * 2.7 + q.z * 1.9)); }
    var alb = in.colour * (0.86 + 0.28 * n1);
    var lit = 1.0;
    if (sort == Y_BOARDS) {
        if (shape == Y_GABLE) { lit = 1.0 - 0.45 * lines(q.y, 0.16, 0.025, px); }
        else { lit = 1.0 - 0.45 * max(lines(along + own, 0.17, 0.014, px), 0.0); }
        alb *= mix(1.0, 0.8 + 0.4 * y_hash(u32(floor((along + own) / 0.17 + 40.0)) + in.what.z), fine);
    } else if (sort == Y_STONE) {
        let row = floor(q.y / 0.14);
        lit = 1.0 - 0.4 * max(lines(q.y, 0.14, 0.018, px), lines(along + row * 0.11, 0.23, 0.018, px));
        alb *= mix(1.0, 0.75 + 0.5 * y_hash(u32(row + 40.0) * 57u + u32(floor((along + row * 0.11) / 0.23 + 40.0)) + in.what.z), fine);
    } else if (sort == Y_LEAVES) {
        let k = vnoise(vec2<f32>(q.x * 11.0 + q.z * 8.0 + own, q.y * 11.0 - q.z * 5.0));
        let big = vnoise(vec2<f32>(q.x * 3.5 - q.z * 2.5 + own, q.y * 3.5 + q.x));
        alb = in.colour * mix(1.0, 0.45 + 1.3 * k * (0.5 + big), fine * 0.8 + 0.2);
        // (ragged at its outline)
        if (shape == Y_BLOB && (k < 0.27 || abs(dot(n, d)) < 0.65 && k < 0.55)) { discard; }
    } else if (sort == Y_SOIL) {
        alb = in.colour * (0.6 + 0.8 * vnoise(vec2<f32>(q.x * 14.0, q.z * 14.0 + q.y * 9.0 + own)));
    } else if (sort == Y_CLOTH) {
        lit = 1.0 - 0.18 * (0.5 + 0.5 * sin(along * 17.0 + own + sin(q.y * 4.0))) * fine;
    } else if (sort == Y_STRAW) {
        alb = in.colour * (0.65 + 0.7 * mix(0.5, vnoise(vec2<f32>((q.x + q.z) * 34.0 + own, q.y * 7.0)), fine));
    } else if (sort == Y_LOGS) {
        // the sawn ends of the wood at front and back
        let cell = vec2<f32>(q.x + floor(q.y / 0.15) * 0.07 + own, q.y) / 0.15;
        let r = length(fract(cell) - 0.5);
        let one = y_hash(u32(floor(cell.x) + 4000.0) * 31u + u32(floor(cell.y) + 50.0));
        alb = in.colour * mix(1.0, (0.55 + 0.9 * one) * (1.0 - 0.75 * smoothstep(0.40, 0.52, r)), fine);
    } else if (sort == Y_PAVE) {
        // cobbles in rows, each of its own tone, fitting a whole number to a slab so that no seam shows between two; where one can no
        // longer tell them apart, worn patches are left
        let v = (q.z + 0.8) / 0.2667;
        let row = floor(v);
        let u = (q.x + 0.8) / 0.2667 + 0.5 * (row - 2.0 * floor(row * 0.5));
        let one = vec2<f32>(fract(u), fract(v)) - 0.5;
        let gap = smoothstep(0.34, 0.50, length(one * one * one) / length(one * one) + 0.04);
        let near = 1.0 - smoothstep(0.05, 0.16, px);
        lit = 1.0 - 0.5 * gap * near;
        let stone = y_hash(u32(row) * 131u + u32(floor(u)) * 17u + in.what.z);
        let worn = vnoise(in.wp.xz * 0.9 + g.cam_pos.xz * 0.9);
        alb = in.colour * (0.75 + 0.5 * worn) * mix(1.0, 0.6 + 0.8 * stone, near);
    } else if (sort == Y_DARK) {
        alb = in.colour * (0.6 + 0.8 * vnoise(vec2<f32>(along * 16.0 + own, (q.y + q.z) * 16.0)));
    }
    if (dot(n, d) > 0.0 && sort != Y_LEAVES) { n = -n; }        // a roof or a gable from the other side
    alb *= mix(1.0, 0.65, pv(P_WETNESS)) * mix(0.75, 1.0, lit);
    let sun = g.sun.xyz;
    var ndl = max(dot(n, sun), 0.0);
    // light comes through leaves
    if (sort == Y_LEAVES) { ndl = mix(ndl, 0.45 + 0.55 * dot(n, sun), 0.6); ndl = max(ndl, 0.0); }
    var vis = 0.0;
    if (in.light > 0.002 && sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + n * 0.08 + sun * select(0.0, 0.5, sort == Y_LEAVES), in.pos.xy)) * in.light; }
    let gi = gi_at(wp, q.y + 0.3, n);
    // darker towards the ground it stands on
    var ao = 0.55 + 0.45 * smoothstep(-0.1, 0.55, q.y);
    if (sort != Y_PAVE && (in.what.z & 0x80000000u) != 0u) { ao = 1.0; }        // it hangs, or stands on something
    if (sort == Y_LEAVES) { ao *= 0.7 + 0.3 * smoothstep(0.0, 1.0, q.y / max(in.half.y, 0.01)); }
    if (n.y < -0.1) { ao *= 0.6; }
    if (sort == Y_PAVE) { ao = 1.0; }                           // it is the ground
    var col = alb * (sun_col() * (ndl * vis * lit) + amb_of(gi, n) * (ao * lit));
    // a lantern is lit once the sun is down
    if (sort == Y_GLASS) { col += vec3<f32>(1.0, 0.60, 0.26) * (3.0 * (1.0 - smoothstep(-0.02, 0.08, sun.y)) / g.amb_sky.a); }
    return vec4<f32>(fogged(col, dist, d), 1.0);
}
