// What stands on the edges of fields (country.rs): stone walls, hedges, rail fences, gate posts and great old trees, made
// from nothing but their two ends. After common.wgsl.
@group(0) @binding(251) var<uniform> csun: mat4x4<f32>;       // a map of the sun at close range, from places counted from the camera
@group(0) @binding(252) var<uniform> ccasc: vec4<u32>;        // which cascade
struct CIn {
    @location(0) a: vec3<f32>,                                 // one end on the ground, from the middle of the world
    @location(1) kind: u32,                                    // wall, hedge, fence, bridge stone, post, ruin, chapel, great tree; a number * 8
    @location(2) b: vec3<f32>,                                 // the other end; of a tree how wide and how high
    @location(3) pad: u32,
}
struct CP {
    q: vec3<f32>,                                              // from `a`, on the world's axes
    n: vec3<f32>,
    mat: u32,                                                  // stone, leaf, wood, bark
    uv: vec3<f32>,                                             // along, up, across: what is painted by
    leaf: vec3<f32>,                                           // on a sprig: the place in its square, a number of its own
}
// the kinds of piece: country.rs and landmarks.rs have the same numbers
const K_WALL: u32 = 0u;
const K_HEDGE: u32 = 1u;
const K_FENCE: u32 = 2u;
const K_SPAN: u32 = 3u;
const K_POST: u32 = 4u;
const K_RUIN: u32 = 5u;
const K_CHAPEL: u32 = 6u;
const K_GREAT: u32 = 7u;
const C_STONE: u32 = 0u;
const C_LEAF: u32 = 1u;
const C_WOOD: u32 = 2u;
const C_BARK: u32 = 3u;
const C_CORE: u32 = 5u;                                        // the dark inside of a bush
const C_SLATE: u32 = 6u;
const C_DOOR: u32 = 7u;
const C_DRESSED: u32 = 8u;                                     // pale dressed stone: a chapel's
fn crnd(k: u32, i: u32) -> f32 { return f32(hash_u(k * 31u + i) & 0xffffu) / 65535.0; }
// corner `vi` of a box: faces of two triangles, out of six. lo, hi: in (along, up, across)
fn box_corner(vi: u32, lo: vec3<f32>, hi: vec3<f32>, n: ptr<function, vec3<f32>>) -> vec3<f32> {
    var ax = array<u32, 6>(2u, 2u, 0u, 0u, 1u, 1u);
    var uv = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let f = (vi / 6u) % 6u;
    let c = uv[vi % 6u];
    let a = ax[f];
    let side = f32(f & 1u);
    var t = vec3<f32>(c.x, c.y, side);
    if (a == 0u) { t = vec3<f32>(side, c.x, c.y); }
    if (a == 1u) { t = vec3<f32>(c.x, side, c.y); }
    var m = vec3<f32>(0.0);
    m[a] = side * 2.0 - 1.0;
    *n = m;
    return mix(lo, hi, t);
}
// corner `vi` of a lumpy ball of `ring` by `seg` quads around 0, radius 1
fn ball(vi: u32, ring: u32, seg: u32, k: u32, lumps: f32) -> vec3<f32> {
    var cx = array<u32, 6>(0u, 1u, 1u, 0u, 1u, 0u);
    var cy = array<u32, 6>(0u, 0u, 1u, 0u, 1u, 1u);
    let quad = vi / 6u;
    let i = quad % seg + cx[vi % 6u];
    let j = quad / seg + cy[vi % 6u];
    let u = f32(i % seg) / f32(seg) * 6.28318530718;
    let v = f32(j) / f32(ring) * 3.14159265;
    var swell = 1.0 + (crnd(k, (i % seg) * 17u + j) - 0.5) * lumps;
    if (j == 0u || j == ring) { swell = 1.0; }
    return vec3<f32>(cos(u) * sin(v), -cos(v), sin(u) * sin(v)) * swell;
}
// a sprig of leaves: one of many small squares through a crown or a hedge, cut to the shape of leaves by the pixel. rad: the
// half axes of what they fill; size: half a side
fn sprig(vi: u32, k: u32, rad: vec3<f32>, size: f32, n: ptr<function, vec3<f32>>, uv: ptr<function, vec3<f32>>) -> vec3<f32> {
    let card = vi / 6u;
    var cx = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
    let c = cx[vi % 6u];
    let s = k * 131u + card;
    // spread evenly over the ball, then each a little in or out
    let y = 1.0 - 2.0 * fract(f32(card) * 0.754878 + 0.05 * crnd(s, 1u)); // (not the golden number: the angle has that)
    let a = f32(card) * 2.39996 + crnd(s, 2u) * 1.4;
    let r = sqrt(max(1.0 - y * y, 0.0));
    let out = vec3<f32>(cos(a) * r, y, sin(a) * r);
    // most near the rim, some down to the heart, so that the crown is one and nothing is seen through its middle
    let deep = 0.25 + 0.85 * sqrt(crnd(s, 3u));
    let p = out * rad * deep;
    let face = normalize(out + (vec3<f32>(crnd(s, 4u), crnd(s, 5u), crnd(s, 6u)) - 0.5) * 1.3);
    let t = normalize(cross(face, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(face.y) > 0.9)));
    let b = cross(face, t);
    *n = normalize(out / rad) * clamp(0.35 + 0.65 * deep, 0.0, 1.0); // (its length: how much light gets there)
    *uv = vec3<f32>(c, crnd(s, 7u));
    return p + (t * c.x + b * c.y) * size;
}
// a trunk of eight sides, `low` thick at the foot and `top` at the height `high`
fn bole(vi: u32, low: f32, top: f32, high: f32, n: ptr<function, vec3<f32>>) -> vec3<f32> {
    var cx = array<u32, 6>(0u, 1u, 1u, 0u, 1u, 0u);
    var cy = array<u32, 6>(0u, 0u, 1u, 0u, 1u, 1u);
    let a = f32(vi / 6u + cx[vi % 6u]) * 0.7853981634;
    let up = f32(cy[vi % 6u]);
    let r = mix(low, top, up);
    *n = vec3<f32>(cos(a), 0.0, sin(a));
    return vec3<f32>(cos(a) * r, mix(-0.25, high, up), sin(a) * r);
}
fn piece(vi: u32, m: CIn) -> CP {
    var o: CP;
    let kind = m.kind & 7u;
    let k = m.kind >> 3u;
    var d = m.b - m.a;
    if (kind == K_GREAT) { d = vec3<f32>(1.0, 0.0, 0.0); }
    if (kind == K_CHAPEL) { d = m.b; }                                // which way its long side runs
    let long = max(length(d.xz), 1.0e-3);
    var x = vec2<f32>(d.x, d.z) / long;
    if (kind == K_POST || kind == K_GREAT) {
        let a = crnd(k, 1u) * 6.283;
        x = vec2<f32>(cos(a), sin(a));
    }
    // t: along, up, across; u: how far from one end to the other
    var t = vec3<f32>(0.0);
    var n = vec3<f32>(0.0, 1.0, 0.0);
    var mat = C_STONE;
    if (kind == K_WALL) {
        // a wall of laid stones, a little unlike itself from piece to piece, and a row of capstones
        let h = 0.86 + 0.16 * crnd(k, 2u);
        if (vi < 36u) {
            t = box_corner(vi, vec3<f32>(-0.02, -0.25, -0.27), vec3<f32>(long + 0.02, h, 0.27), &n);
            if (t.y > 0.0) { t.z *= 0.74; }
        } else {
            t = box_corner(vi, vec3<f32>(0.03, h, -0.25), vec3<f32>(long - 0.06, h + 0.13 + 0.07 * crnd(k, 3u), 0.25), &n);
            // the capstones lie as they were put: one end higher than the other
            if (t.y > h) { t.y += 0.11 * (crnd(k, 4u + u32(t.x > long * 0.5)) - 0.5); }
        }
    } else if (kind == K_HEDGE) {
        // a hedge: two dark rounded hearts a piece, and sprigs of leaves all over them
        mat = C_CORE;
        let b = vi / 144u;
        if (b < 2u) {
            // far off one heart fills the piece, and is all there is of it
            let far = m.pad > 0u;
            let at = select((f32(b) + 0.5) * long * 0.5, long * 0.5, far);
            var rad = vec3<f32>(long * 0.34 + 0.15 * crnd(k, 4u + b), 0.62 + 0.3 * crnd(k, 6u + b), 0.42 + 0.15 * crnd(k, 8u + b));
            if (far) { rad = vec3<f32>(long * 0.62, rad.y * 1.25, rad.z * 1.3); }
            let s = ball(vi % 144u, 4u, 6u, k + b, 0.5);
            t = vec3<f32>(at, rad.y * 0.75, 0.0) + s * rad;
            n = normalize(s / rad);
        } else {
            let v = vi - 288u;
            let half = v / 180u;
            mat = C_LEAF;
            var sn: vec3<f32>;
            var su: vec3<f32>;
            let rad = vec3<f32>(long * 0.34, 0.66 + 0.28 * crnd(k, 6u + half), 0.55 + 0.15 * crnd(k, 8u + half));
            let p = sprig(v % 180u, k + half * 977u, rad, 0.24, &sn, &su);
            t = vec3<f32>((f32(half) + 0.5) * long * 0.5, rad.y * 0.9, 0.0) + p;
            t.y = max(t.y, 0.05);
            n = sn;
            o.leaf = su;
        }
    } else if (kind == K_FENCE) {
        // two posts and two rails
        mat = C_WOOD;
        let part = vi / 36u;
        if (part < 2u) {
            let at = f32(part) * long * 0.5 + 0.02;
            t = box_corner(vi, vec3<f32>(at - 0.06, -0.2, -0.06), vec3<f32>(at + 0.06, 1.06 + 0.08 * crnd(k, part), 0.06), &n);
        } else {
            let h = select(0.46, 0.84, part == 3u) + (crnd(k, part) - 0.5) * 0.08;
            t = box_corner(vi, vec3<f32>(0.0, h, -0.03), vec3<f32>(long, h + 0.1, 0.03), &n);
        }
    } else if (kind == K_SPAN) {
        // stone of a bridge: a block b.y thick to either side, as high as bits 20 on say, and a dressed stone on top
        let high = f32(m.kind >> 20u) * 0.1;
        let th = m.b.y;
        if (vi < 36u) {
            t = box_corner(vi, vec3<f32>(0.0, 0.0, -th), vec3<f32>(long, high, th), &n);
        } else {
            mat = C_DRESSED;
            t = box_corner(vi - 36u, vec3<f32>(-0.06, high, -th - 0.06), vec3<f32>(long + 0.06, high + 0.14, th + 0.06), &n);
        }
    } else if (kind == K_RUIN) {
        // a broken wall: as high as is left of it (bits 20 on), its top uneven, fallen stone at its foot
        let high = f32(m.kind >> 20u) * 0.1;
        t = box_corner(vi, vec3<f32>(-0.03, -0.3, -0.24), vec3<f32>(long + 0.03, high, 0.24), &n);
        if (t.y > 0.0) { t.y += (crnd(k, 2u + u32(t.x > long * 0.5)) - 0.5) * 0.3; }
        if (t.y < 0.0) { t.z *= 2.2; }
    } else if (kind == K_CHAPEL) {
        // a chapel: the nave, its roof, the tower at one end with its spire, the door
        let part = vi / 36u;
        let v = vi % 36u;
        mat = C_DRESSED;
        if (part == 0u) {
            t = box_corner(v, vec3<f32>(-6.3, -1.5, -2.7), vec3<f32>(2.0, 3.6, 2.7), &n);
        } else if (part == 1u) {
            mat = C_SLATE;
            t = box_corner(v, vec3<f32>(-6.6, 3.55, -3.0), vec3<f32>(2.0, 6.2, 3.0), &n);
            if (t.y > 4.0) { t.z *= 0.02; }
            if (abs(n.z) > 0.5) { n = normalize(vec3<f32>(0.0, 3.0, 2.65 * n.z)); }
        } else if (part == 2u) {
            t = box_corner(v, vec3<f32>(1.6, -1.5, -1.7), vec3<f32>(4.6, 8.4, 1.7), &n);
        } else if (part == 3u) {
            mat = C_SLATE;
            t = box_corner(v, vec3<f32>(1.4, 8.4, -1.9), vec3<f32>(4.8, 14.0, 1.9), &n);
            if (t.y > 9.0) { t = vec3<f32>(3.1 + (t.x - 3.1) * 0.03, t.y, t.z * 0.03); }
            if (abs(n.y) < 0.5) { n = normalize(n + vec3<f32>(0.0, 0.3, 0.0)); }
        } else {
            mat = C_DOOR;
            t = box_corner(v, vec3<f32>(4.55, 0.0, -0.65), vec3<f32>(4.66, 2.3, 0.65), &n);
        }
    } else if (kind == K_GREAT) {
        // a great old tree standing alone
        let wide = m.b.x;
        let high = m.b.y;
        let mid = vec3<f32>(0.0, high - wide * 0.7, 0.0);
        let rad = vec3<f32>(wide, wide * 0.72, wide);
        if (vi < 48u) {
            mat = C_BARK;
            t = bole(vi, 0.55, 0.28, mid.y, &n);
        } else {
            mat = C_LEAF;
            var sn: vec3<f32>;
            var su: vec3<f32>;
            t = mid + sprig(vi - 48u, k, rad * 0.9, select(0.75, 1.4, m.pad > 0u), &sn, &su);
            n = sn;
            o.leaf = su;
        }
    } else {
        // the post of a gate
        mat = C_WOOD;
        t = box_corner(vi, vec3<f32>(-0.11, -0.2, -0.11), vec3<f32>(0.11, 1.35, 0.11), &n);
    }
    let u = clamp(t.x / long, 0.0, 1.0);
    var lift = 0.0;
    if (kind < K_SPAN || kind == K_RUIN) { lift = (m.b.y - m.a.y) * u; }
    o.q = vec3<f32>(x.x * t.x - x.y * t.z, t.y + lift, x.y * t.x + x.x * t.z);
    o.n = vec3<f32>(x.x * n.x - x.y * n.z, n.y, x.y * n.x + x.x * n.z); // (not made 1 long: see sprig)
    o.mat = mat;
    o.uv = vec3<f32>(t.x + f32(k & 255u) * 3.1, t.y, t.z);
    return o;
}
// from the camera; the world closes on itself
fn crel(a: vec3<f32>, q: vec3<f32>) -> vec3<f32> {
    var d = a - g.cam_pos.xyz;
    d -= vec3<f32>(1.0, 0.0, 1.0) * round(d * (1.0 / 262144.0)) * 262144.0;
    return d + q;
}
struct CV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                                // from the camera
    @location(1) n: vec3<f32>,
    @location(2) uv: vec3<f32>,
    @location(3) @interpolate(flat) mat: u32,
    @location(4) @interpolate(flat) own: vec2<f32>,            // a number of its own, sunlight past the hills
    @location(5) leaf: vec3<f32>,
}
@vertex
fn vs_country(m: CIn, @builtin(vertex_index) vi: u32) -> CV {
    var v = m;
    v.pad = select(0u, 1u, length(crel(m.a, vec3<f32>(0.0))) > 70.0);
    let p = piece(vi, v);
    var o: CV;
    o.wp = crel(m.a, p.q);
    o.pos = to_clip(o.wp);
    o.n = p.n;
    o.uv = p.uv;
    o.mat = p.mat;
    o.leaf = p.leaf;
    var light = 0.0;
    if (g.sun.y > -0.01) { let l = land_light(m.a + vec3<f32>(0.0, 1.0, 0.0)); light = l.x * l.y; }
    o.own = vec2<f32>(crnd(m.kind >> 3u, 13u), light);
    return o;
}
// (in the shadow maps a sprig is its whole square: the crowns are full enough for that)
@vertex
fn vs_country_casc(m: CIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return g.sm[ccasc.x] * vec4<f32>(g.cam_pos.xyz + crel(m.a, piece(vi, m).q), 1.0);
}
@vertex
fn vs_country_near(m: CIn, @builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var o = csun * vec4<f32>(crel(m.a, piece(vi, m).q), 1.0);
    o.z = max(o.z, 0.0);
    return o;
}
@fragment
fn fs_country(in: CV) -> @location(0) vec4<f32> {
    let dist = length(in.wp);
    let d = in.wp / max(dist, 1.0e-4);
    // seen from above, what stands before the player or hangs over them is opened, as trees and houses are
    let keep = cut_k(in.wp);
    if (keep < 0.999 && ign(in.pos.xy) >= keep) { discard; }
    let wp = world_of(in.wp);
    let px = max(length(vec2<f32>(length(dpdx(in.wp)), length(dpdy(in.wp)))) * 0.7, 1.0e-4);
    var n = normalize(in.n);
    var reach = 1.0;                                           // the light that gets into a crown
    // a sprig is lit as the bush it sits on, from whichever side it is seen
    if (in.mat != C_LEAF && dot(n, d) > 0.0) { n = -n; }
    let fine = 1.0 - smoothstep(0.02, 0.09, px);
    let coarse = 1.0 - smoothstep(0.08, 0.4, px);
    var alb: vec3<f32>;
    var lit = 1.0;
    var through = 0.0;                                         // leaves let light through
    let up = in.uv.y;
    if (in.mat == C_STONE || in.mat == C_DRESSED) {
        // stones: courses of uneven height, each stone a tone of its own, dark joints, moss on some
        var p = vec2<f32>(in.uv.x + in.uv.z, up);
        if (abs(in.n.y) > 0.7) { p = vec2<f32>(in.uv.x, in.uv.z); } // the tops of the capstones
        // laid without courses to speak of: stones of many sizes, each the nearest of scattered middles
        let s = p * vec2<f32>(3.3, 5.6) + vec2<f32>(vnoise(p * 3.0), vnoise(p * 3.0 + 4.0)) * 0.5;
        let c = floor(s);
        var best = vec2<f32>(9.0);
        var tone = 0.5;
        for (var i = 0; i < 9; i++) {
            let at = c + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
            let h = vec2<f32>(vnoise(at * 7.31 + in.own.x * 50.0), vnoise(at * 3.17 + 19.0));
            let dd = distance(s, at + 0.15 + h * 0.7);
            if (dd < best.x) { best = vec2<f32>(dd, best.x); tone = vnoise(at * 5.7 + 3.0); }
            else if (dd < best.y) { best.y = dd; }
        }
        alb = mix(vec3<f32>(0.17, 0.155, 0.13), mix(vec3<f32>(0.07, 0.068, 0.062), vec3<f32>(0.34, 0.30, 0.23), tone), coarse);
        alb *= mix(1.0, mix(0.35, 1.0, smoothstep(0.03, 0.22, best.y - best.x)), fine);
        n = normalize(n + (vec3<f32>(vnoise(s * 1.3), vnoise(s * 1.3 + 5.0), vnoise(s * 1.3 + 11.0)) - 0.5) * 0.9 * fine);
        alb *= 0.8 + 0.4 * vnoise(p * 11.0);
        alb = mix(alb, vec3<f32>(0.055, 0.085, 0.025), smoothstep(0.55, 0.8, vnoise(p * 2.1 + 9.0)) * smoothstep(0.1, 0.9, n.y + 0.35));
    } else if (in.mat == C_LEAF) {
        // leaves on a sprig: many small pointed ovals scattered in a round, the rest cut away
        let p = in.leaf.xy;
        let s = p * 2.7 + in.leaf.z * 17.0;
        let cell = floor(s);
        var best = 9.0;
        var which = 0.0;
        for (var i = 0; i < 9; i++) {
            let c = cell + vec2<f32>(f32(i % 3 - 1), f32(i / 3 - 1));
            let h = hash_u(cell_key(i32(c.x), i32(c.y)) + 5081u);
            let q = s - c - 0.2 - 0.6 * vec2<f32>(f32(h & 255u), f32((h >> 8u) & 255u)) / 255.0;
            let a = f32((h >> 16u) & 255u) * (6.283 / 255.0);
            let e = length(vec2<f32>(dot(q, vec2<f32>(cos(a), sin(a))) / 0.66, dot(q, vec2<f32>(-sin(a), cos(a))) / 0.38));
            if (e < best) { best = e; which = f32(h >> 24u) / 255.0; }
        }
        // far off the square is kept whole but for its corners, so that the bush does not thin out
        if (length(p) > 1.15 || best > 1.0 + (1.0 - coarse) * 1.6) { discard; }
        let green = vec3<f32>(0.04, 0.08, 0.02);
        alb = green * (0.6 + 0.9 * which) * (0.8 + 0.4 * in.own.x);
        through = 0.35;
        reach = smoothstep(0.45, 1.0, length(in.n)) * 0.6 + 0.4;
    } else if (in.mat == C_CORE) {
        // (the heart is leaves as well, seen deeper in: mottled, and ragged at its rim)
        let w = vec2<f32>(wp.x + wp.z * 0.6, wp.y * 1.3 + wp.z * 0.8 - wp.x * 0.3); // (no streaks down its sides)
        let leaf = vnoise(w * 17.0) * 0.6 + vnoise(w * 37.0 + 7.0) * 0.4;
        if (leaf < (1.0 - abs(dot(n, d)) - 0.3) * 1.2 * coarse) { discard; }
        alb = vec3<f32>(0.030, 0.060, 0.017) * mix(1.0, 0.25 + 1.5 * leaf, coarse);
    } else if (in.mat == C_WOOD) {
        let grain = vnoise(vec2<f32>(in.uv.x * 3.0 + in.uv.z * 30.0, up * 40.0));
        alb = vec3<f32>(0.16, 0.12, 0.08) * (0.75 + 0.5 * in.own.x) * mix(1.0, 0.7 + 0.6 * grain, fine);
    } else if (in.mat == C_SLATE) {
        let row = floor(up / 0.3);
        let tile = vnoise(vec2<f32>(floor((in.uv.x + in.uv.z) / 0.35 + row * 0.5) * 7.7, row * 3.3));
        alb = vec3<f32>(0.075, 0.08, 0.095) * mix(1.0, 0.6 + 0.8 * tile, coarse) * mix(1.0, mix(0.6, 1.0, smoothstep(0.0, 0.06, fract(up / 0.3))), fine);
    } else if (in.mat == C_DOOR) {
        alb = vec3<f32>(0.09, 0.055, 0.035) * mix(1.0, 0.7 + 0.6 * step(0.12, fract(in.uv.z / 0.22)), fine);
    } else {
        alb = vec3<f32>(0.075, 0.055, 0.04) * (0.7 + 0.6 * vnoise(vec2<f32>(in.uv.z * 40.0, up * 6.0)));
    }
    // tall narrow windows along a chapel's sides (the walls of nothing else are that high)
    if (in.mat == C_DRESSED && up > 1.1 && up < 2.8 && abs(in.uv.z) > 2.6 && abs(fract(in.uv.x / 2.2) - 0.5) < 0.14) { alb = vec3<f32>(0.012, 0.016, 0.022); }
    // (dressed stone is paler and more even than what is laid up from the fields, and no moss hides it)
    if (in.mat == C_DRESSED && !(up > 1.1 && up < 2.8 && abs(in.uv.z) > 2.6 && abs(fract(in.uv.x / 2.2) - 0.5) < 0.14)) { alb = mix(vec3<f32>(0.46, 0.42, 0.34), alb * 1.9, 0.45); }
    alb *= mix(1.0, 0.65, pv(P_WETNESS)) * lit;
    let sun = g.sun.xyz;
    let ndl = max((dot(n, sun) + through) / (1.0 + through), 0.0);
    var vis = 0.0;
    if (in.own.y > 0.002 && sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + n * 0.12, in.pos.xy)) * in.own.y; }
    let hy = max(up, 0.1);
    let gi = gi_at(wp, hy + 0.3, n);
    // the foot of everything gets little of the sky
    var ao = mix(0.45, 1.0, smoothstep(-0.05, 0.7, up));
    if (in.mat == C_CORE) { ao *= 0.85; }
    let col = alb * (sun_col() * (ndl * vis * reach) + amb_of(gi, n) * (ao * reach));
    return vec4<f32>(fogged(col, dist, d), 1.0);
}
