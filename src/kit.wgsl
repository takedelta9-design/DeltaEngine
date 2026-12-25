// What stands in a city by the hundred (kit.rs): lamps, lights, signs, trees, cars. After city.wgsl.
// what a surface is of: kit.rs has the same numbers
const K_PAINT: u32 = 0u;
const K_BODY: u32 = 1u;
const K_GLASS: u32 = 2u;
const K_STEEL: u32 = 3u;
const K_DULL: u32 = 4u;
const K_LAMP: u32 = 5u;
const K_TAIL: u32 = 6u;
const K_HEAD: u32 = 7u;
const K_LEAF: u32 = 8u;
const K_BARK: u32 = 9u;
const K_SIGNAL: u32 = 10u;
const K_TEXT: u32 = 11u;
const K_PANEL: u32 = 12u;
const K_STONE: u32 = 13u;
const K_WOOD: u32 = 14u;
struct Thing { at: vec3<f32>, turn: f32, size: f32, col: u32, own: u32, more: u32 }
@group(0) @binding(330) var<storage, read> things: array<Thing>;
struct KIn { @location(0) at: vec3<f32>, @location(1) n: vec4<f32>, @location(2) col: vec4<f32>, @location(3) uv: vec2<f32>, @location(4) which: u32 }
struct KV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) p: vec3<f32>,
    @location(2) n: vec4<f32>,
    @location(3) col: vec4<f32>,
    @location(4) uv: vec2<f32>,
    @location(5) own: vec3<f32>,
    @location(6) @interpolate(flat) which: vec2<u32>,
    @location(7) at: vec3<f32>,
}
struct Stood { p: vec3<f32>, n: vec3<f32> }
fn stood(v: KIn, t: Thing) -> Stood {
    let cs = vec2<f32>(cos(t.turn), sin(t.turn));
    var q = v.at * t.size;
    // leaves and twigs move in the wind, more the higher up
    if (u32(v.col.a * 255.0 + 0.5) == K_LEAF) {
        let tm = g.cam_pos.w;
        let a = vnoise(vec2<f32>(t.at.x + tm * 0.6, t.at.z)) - 0.5;
        q += vec3<f32>(a, 0.0, sin(tm * 1.7 + q.x * 3.0 + q.y * 2.0) * 0.12) * 0.035 * q.y * pv(P_WIND);
    }
    return Stood(t.at + turned(q, cs), turned(v.n.xyz, cs));
}
@vertex
fn vs_kit(v: KIn) -> KV {
    let t = things[v.which];
    let s = stood(v, t);
    var o: KV;
    o.p = s.p;
    o.rel = town_rel(s.p);
    o.pos = to_clip(o.rel);
    o.n = vec4<f32>(s.n, hills_at(o.rel));
    o.col = vec4<f32>(v.col.rgb * v.col.rgb, v.col.a * 255.0);
    if (u32(o.col.a + 0.5) == K_SIGNAL) { o.col.r = v.col.r * 255.0; }
    o.uv = v.uv;
    let own = unpack4x8unorm(t.col).rgb;
    o.own = own * own;
    o.which = vec2<u32>(t.own, t.more);
    o.at = v.at;
    return o;
}
struct KS { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) what: vec2<u32> }
@vertex
fn vs_kit_casc(v: KIn) -> KS {
    let t = things[v.which];
    let s = stood(v, t);
    return KS(g.sm[town_casc.x] * vec4<f32>(g.cam_pos.xyz + town_rel(s.p), 1.0), v.uv, vec2<u32>(u32(v.col.a * 255.0 + 0.5), t.own));
}
@vertex
fn vs_kit_sun(v: KIn) -> KS {
    let t = things[v.which];
    let s = stood(v, t);
    var c = town_sun * vec4<f32>(town_rel(s.p), 1.0);
    c.z = max(c.z, 0.0);
    return KS(c, v.uv, vec2<u32>(u32(v.col.a * 255.0 + 0.5), t.own));
}
// how much of a spray of leaves is there: x where, y how light, z which leaf. Whole leaves are missing towards its edge, so that its outline is one of leaves;
// so far away that there are none to be seen, clumps take their place
fn leafy(uv: vec2<f32>, own: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec3<f32> {
    let turn = f32(own & 255u) * 0.13;
    let k = 0.95;
    let a = textureSampleGrad(s_col, s_smp, uv * k + vec2<f32>(turn, turn * 3.7), i32(S_LEAVES), dx * k, dy * k);
    let far = smoothstep(0.012, 0.05, max(length(dx), length(dy)) * k);
    let out = length(uv - 0.5) * 2.0;
    let bunch = vnoise(uv * 3.4 + turn * 31.0) * 0.62 + vnoise(uv * 8.3 + turn * 17.0) * 0.30;
    let who = sqrt(clamp(a.b, 0.0, 1.0));
    let near = a.a - step(1.0 - 0.95 * smoothstep(0.30, 1.0, out), who + 0.02);
    return vec3<f32>(mix(near, bunch + 0.10 - 0.70 * smoothstep(0.30, 1.0, out), far) + 0.05, a.g / s_tab.m[S_LEAVES].g, mix(who, 0.5, far));
}
fn leaves_left(own: u32) -> f32 {
    let day = g.year.x + (f32((own >> 8u) & 255u) / 255.0 - 0.5) * 22.0;
    return smoothstep(92.0, 122.0, day) * (1.0 - smoothstep(296.0, 326.0, day));
}
@fragment
fn fs_kit_dark(in: KS) {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    if (in.what.x == K_LEAF && leafy(in.uv, in.what.y, dx, dy).x < 0.55 * (1.0 - leaves_left(in.what.y))) { discard; }
}
// the lights of a crossing go round, as streets.rs has it (`light`). which: 0 red, 1 amber, 2 green, 3 stop, 4 walk
fn signal_on(which: u32, own: u32) -> f32 {
    // (people walk while the other cars drive)
    let t = g.cam_pos.w + f32(own & 63u) + 30.0 * f32(((own >> 8u) & 1u) + select(0u, 1u, which >= 3u));
    let a = t - floor(t / 60.0) * 60.0;
    // the last seconds they are told to wait
    if (which == 4u) { return select(0.0, 1.0, a < 19.0); }
    if (which == 3u) { return select(1.0, 0.0, a < 19.0); }
    if (which == 2u) { return select(0.0, 1.0, a < 25.0); }
    if (which == 1u) { return select(0.0, 1.0, (a >= 25.0 && a < 28.0) || a > 58.0); }
    return select(0.0, 1.0, a >= 28.0);
}
@fragment
fn fs_kit(in: KV) -> @location(0) vec4<f32> {
    let kind = u32(in.col.a + 0.5);
    let dist = length(in.rel);
    let d = in.rel / max(dist, 1.0e-4);
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let n = normalize(in.n.xyz);
    var s = plain(in.col.rgb, n, 0.8);
    let night = lit_up();
    switch (kind) {
        case 1u: {
            // lacquer: a little metal in it, dust low down
            let dust = (1.0 - smoothstep(0.15, 0.75, in.at.y)) * 0.35 + 0.06;
            s = plain(mix(in.own, vec3<f32>(0.16, 0.145, 0.12), dust * (0.5 + 0.8 * vnoise(in.at.zy * 7.0))), n, mix(0.30, 0.7, dust));
            s.coat = 1.0 - dust;
        }
        case 2u: {
            s = plain(in.col.rgb, n, 0.05);
            s.coat = 1.0;
        }
        case 3u: { s = plain(in.col.rgb, n, 0.38); s.metal = 0.65; }
        case 4u: { s.rough = 0.72; }
        case 5u: {
            // (a flame is a weak light, and it is never still)
            let burns = flames();
            s = plain(mix(vec3<f32>(0.5), vec3<f32>(0.10, 0.105, 0.10), burns), n, mix(0.3, 0.08, burns));
            s.coat = burns;
            s.glow = in.own * (night * mix(9.0, 4.2 * (0.90 + 0.10 * vnoise(vec2<f32>(g.cam_pos.w * 5.0, f32(in.which.x) + in.p.x))), burns));
        }
        case 6u: { s = plain(in.col.rgb, n, 0.15); s.coat = 1.0; }
        case 7u: { s = plain(in.col.rgb * 0.8, n, 0.08); s.coat = 1.0; }
        case 8u: {
            let l = leafy(in.uv, in.which.x, dx, dy);
            let left = leaves_left(in.which.x);
            if (l.x < 0.55 * (1.0 - left) || left <= 0.0) { discard; }
            // an old leaf is yellow or brown
            let old = smoothstep(268.0, 300.0, g.year.x + f32((in.which.x >> 8u) & 255u) * 0.08);
            var c = in.col.rgb * (0.50 + 0.50 * l.y) * (0.78 + 0.44 * l.z);
            c = mix(c, vec3<f32>(0.30, 0.19, 0.035) * (0.6 + 0.5 * l.y), old * 0.85);
            c *= mix(vec3<f32>(0.90, 0.95, 0.9), vec3<f32>(1.12, 1.05, 1.0), in.own.r);
            // (under a lamp they stand edge on to its light)
            // every leaf hangs its own way, together they are one crown
            let hang = vec3<f32>(fract(l.z * 7.3), fract(l.z * 13.7), fract(l.z * 29.1)) - 0.5;
            s = plain(c * mix(1.0, 0.55, night), normalize(n + hang * 0.9), 0.55);
            // deep in the crown it is darker; sun shines through at the rim
            let sun = g.sun.xyz;
            let through = pow(max(dot(d, sun), 0.0), 3.0) * 0.5 + 0.22;
            s.ao = 0.55 + 0.45 * l.y;
            let back = max(-dot(n, sun), 0.0) * in.n.w * step(0.0, sun.y);
            var o = city_light(s, in.rel, in.p, n, in.n.w, in.pos.xy);
            o += fogged(c * vec3<f32>(1.25, 1.35, 0.5) * sun_col() * (back * through * shadow_k(sun_vis(world_of(in.rel) + sun * 0.5, in.pos.xy))), dist, d) - fogged(vec3<f32>(0.0), dist, d);
            return vec4<f32>(o, 1.0);
        }
        case 9u: {
            let r = vnoise(vec2<f32>(atan2(in.at.z, in.at.x) * 5.0, in.at.y * 2.2)) * 0.6 + vnoise(vec2<f32>(atan2(in.at.z, in.at.x) * 16.0, in.at.y * 5.0)) * 0.4;
            s = plain(in.col.rgb * (0.55 + 0.9 * r), n, 0.95);
        }
        case 10u: {
            let w = u32(in.col.r + 0.5);
            let on = signal_on(w, in.which.x);
            var c = vec3<f32>(1.0, 0.05, 0.02);
            if (w == 1u) { c = vec3<f32>(1.0, 0.42, 0.02); } else if (w == 2u || w == 4u) { c = vec3<f32>(0.03, 0.85, 0.30); }
            s = plain(c * 0.022 + 0.004, n, 0.5);
            s.glow = c * on * mix(5.0, 3.2, night);
        }
        case 11u: {
            let t = name_at(in.which.y, in.uv, dx, dy);
            s = plain(mix(in.col.rgb, vec3<f32>(0.68), t), n, 0.45);
        }
        case 12u: {
            s = plain(in.col.rgb, n, 0.2);
            s.coat = 0.6;
            if (in.col.b > 0.3) {
                // a poster behind glass: a ground, a large shape, a line of writing
                let own = in.which.x;
                let h = vec3<f32>(die_u(own, 3u), die_u(own, 7u), die_u(own, 11u));
                let q = vec2<f32>(in.at.z / 0.58, (in.at.y - 1.21) / 0.87) * vec2<f32>(sign(in.n.x + 1.0e-3), 1.0);
                let ground = mix(vec3<f32>(0.62, 0.60, 0.54), 0.10 + 0.5 * h, step(0.45, h.x));
                let shape = mix(vec3<f32>(0.05, 0.07, 0.10), 0.05 + 0.75 * h.zxy, step(0.4, h.y));
                let round_ = length((q - vec2<f32>(0.5 - h.z, 0.25)) * vec2<f32>(0.67, 1.0)) - 0.34 - 0.2 * h.x;
                let band = abs(q.y - 0.2 + (q.x * 0.6) * (h.z - 0.5)) - 0.38;
                let e = max(fwidth(q.y), 0.002);
                s.alb = mix(ground * (0.86 + 0.14 * q.y), shape, clamp(-select(round_, band, h.z > 0.6) / e, 0.0, 1.0));
                let at = vec2<f32>(q.x * 0.5 + 0.5, 0.5 - (q.y + 0.66) * 3.4);
                if (at.y > 0.0 && at.y < 1.0) { s.alb = mix(s.alb, select(vec3<f32>(0.03), vec3<f32>(0.75), dot(ground, vec3<f32>(0.33)) < 0.35), name_at(in.which.y, at, vec2<f32>(e * 0.5, 0.0), vec2<f32>(0.0, e * 3.4))); }
                s.alb = mix(vec3<f32>(0.6), s.alb, clamp((0.97 - max(abs(q.x), abs(q.y))) / e, 0.0, 1.0));
            }
            s.glow = s.alb * night * 1.1;
        }
        case 13u: {
            // rain has run down it
            let run = vnoise(vec2<f32>((in.at.x + in.at.z) * 5.0 + f32(in.which.x & 63u), in.at.y * 0.7)) * 0.6 + vnoise(in.at.xy * 2.3 + in.at.zz) * 0.4;
            s = plain(in.own * (0.72 + 0.5 * run), n, 0.75);
        }
        case 14u: {
            let r = vnoise(vec2<f32>((in.at.x + in.at.z) * 38.0, in.at.y * 5.0)) * 0.6 + vnoise(vec2<f32>((in.at.x - in.at.z) * 90.0, in.at.y * 11.0)) * 0.4;
            let own = 0.82 + 0.36 * hash2(vec2<i32>(i32(floor((in.at.x + in.at.z) * 9.0)), i32(in.which.x & 255u)));
            s = plain(in.col.rgb * (0.55 + 0.8 * r) * own, n, 0.82);
        }
        default: { s.rough = 0.55; }
    }
    return vec4<f32>(city_light(s, in.rel, in.p, n, in.n.w, in.pos.xy), 1.0);
}
