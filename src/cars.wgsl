// Vehicles (cardraw.rs): shapes of carform.rs, moved part by part, with their paint, glass, lamps, dirt and dents. After city.wgsl.
// what a surface is of: carmesh.rs has the same numbers
const C_PAINT: u32 = 0u;
const C_BODY: u32 = 1u;
const C_SECOND: u32 = 2u;
const C_CHROME: u32 = 3u;
const C_STEEL: u32 = 4u;
const C_RUBBER: u32 = 5u;
const C_PLASTIC: u32 = 6u;
const C_HIDE: u32 = 7u;
const C_WOOD: u32 = 8u;
const C_CANVAS: u32 = 9u;
const C_DARK: u32 = 10u;
const C_HEAD: u32 = 11u;
const C_TAIL: u32 = 12u;
const C_TURN: u32 = 13u;
const C_BACK: u32 = 14u;
const C_PLATE: u32 = 15u;
const C_MESH: u32 = 16u;
const C_GLASS: u32 = 17u;
const C_LENS: u32 = 18u;
const C_BLUE: u32 = 19u;
const C_SIGN: u32 = 20u;
const C_BRASS: u32 = 21u;
const C_IRON: u32 = 22u;
const C_DIAL: u32 = 23u;
// the lamps that are lit (cars.rs)
const L_HEAD: u32 = 1u;
const L_BRAKE: u32 = 2u;
const L_LEFT: u32 = 4u;
const L_RIGHT: u32 = 8u;
const L_BACK: u32 = 16u;
const L_BLUE: u32 = 32u;
struct One { at: vec3<f32>, what: u32, turn: vec4<f32>, was: vec3<f32>, steer: f32, was_turn: vec4<f32>, roll: vec2<f32>, worn: f32, id: u32, sunk: u32, doors: u32, hurt: u32, more: u32 }
// helm.w and look.w: where the horses stand (carform.rs, Horses); size.w: how far they turn when it steers, 0 without horses
struct Make { wheels: array<vec4<f32>, 4>, doors: array<vec4<f32>, 4>, helm: vec4<f32>, look: vec4<f32>, size: vec4<f32> }
@group(0) @binding(340) var<storage, read> cars_all: array<One>;
@group(0) @binding(341) var<storage, read> makes: array<Make>;
@group(0) @binding(342) var<uniform> paints: array<vec4<f32>, 256>;
@group(0) @binding(343) var letters_t: texture_2d<f32>;
@group(0) @binding(344) var letters_s: sampler;

fn by_quat(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    let t = 2.0 * cross(q.xyz, v);
    return v + q.w * t + cross(q.xyz, t);
}
fn about_x(p: vec3<f32>, cs: vec2<f32>) -> vec3<f32> { return vec3<f32>(p.x, p.y * cs.x - p.z * cs.y, p.y * cs.y + p.z * cs.x); }
fn about_y(p: vec3<f32>, cs: vec2<f32>) -> vec3<f32> { return vec3<f32>(p.x * cs.x + p.z * cs.y, p.y, p.z * cs.x - p.x * cs.y); }
fn circle(a: f32) -> vec2<f32> { return vec2<f32>(cos(a), sin(a)); }
struct CIn { @location(0) at: vec3<f32>, @location(1) n: vec4<f32>, @location(2) col: vec4<f32>, @location(3) uv: vec2<f32>, @location(4) more: vec4<f32>, @location(5) which: u32 }
struct Stands { p: vec3<f32>, n: vec3<f32> }
// how far a place of the body is pressed in: x to z where to, w how crumpled it is there
fn pressed(p: vec3<f32>, m: Make, hurt: vec4<f32>, id: u32) -> vec4<f32> {
    if (all(hurt == vec4<f32>(0.0))) { return vec4<f32>(0.0); }
    let own = f32(id & 1023u) * 0.37;
    let a = vnoise(p.xy * 2.3 + own) * 0.6 + vnoise(p.xy * 6.1 + own) * 0.4;
    let b = vnoise(p.zy * 2.1 + own) * 0.6 + vnoise(p.zy * 5.3 + own) * 0.4;
    let l = m.size.z;
    let front = hurt.x * smoothstep(l * (1.0 - 0.55 * hurt.x) - 0.25, l, p.z);
    let back = hurt.y * smoothstep(l * (1.0 - 0.50 * hurt.y) - 0.25, l, -p.z);
    let right = hurt.z * smoothstep(m.size.x * 0.35, m.size.x, -p.x) * (1.0 - smoothstep(0.35, 0.95, abs(p.z) / l));
    let left = hurt.w * smoothstep(m.size.x * 0.35, m.size.x, p.x) * (1.0 - smoothstep(0.35, 0.95, abs(p.z) / l));
    let d = vec3<f32>((right - left) * (0.10 + 0.32 * b), (front + back) * (a - 0.35) * 0.16 * smoothstep(0.3, 0.9, p.y), (back - front) * (0.16 + 0.55 * a));
    return vec4<f32>(d, max(max(front, back), max(right, left)));
}
// a leg of a horse: it swings from the shoulder and bends as it comes forward. which: fore right, fore left, hind right, hind left; upper and lower half
fn leg(at: vec3<f32>, n0: vec3<f32>, which: u32, m: Make, more: u32) -> Stands {
    let k = which / 2u;
    let hind = k >= 2u;
    let left = (k & 1u) == 1u;
    let second = m.helm.w > 0.0 && at.x > 0.0;
    let horse = vec3<f32>(select(-m.helm.w, m.helm.w, second), 0.0, m.look.w);
    let x = select(-1.0, 1.0, left);
    // (carold.rs, LEGS)
    let hip = horse + select(vec3<f32>(x * 0.155, 1.02, 0.50), vec3<f32>(x * 0.155, 1.10, -0.52), hind);
    let knee = horse + select(vec3<f32>(x * 0.150, 0.55, 0.52), vec3<f32>(x * 0.145, 0.60, -0.70), hind);
    let speed = f32((more >> 16u) & 255u) / 25.0;
    let trot = smoothstep(2.0, 2.9, speed);
    let run = smoothstep(4.6, 5.8, speed);
    let walk4 = vec4<f32>(0.25, 0.75, 0.0, 0.5);
    let trot4 = vec4<f32>(0.5, 1.0, 0.0, 0.5);
    let run4 = vec4<f32>(0.35, 0.60, 0.0, 0.18);
    let ph = fract(f32((more >> 8u) & 255u) / 256.0 + mix(mix(walk4, trot4, trot), run4, run)[k] + select(0.0, 0.42, second));
    let go = smoothstep(0.0, 0.7, speed);
    // on the ground it goes back evenly, then comes forward fast
    let duty = mix(0.60, 0.42, trot);
    let back = ph / duty;
    let fore = (ph - duty) / (1.0 - duty);
    let reach = mix(0.36, 0.50, trot) * go;
    let swing = select(mix(1.0, -1.0, smoothstep(0.0, 1.0, fore)), mix(-1.0, 1.0, back), ph < duty) * reach;
    let bend = select(sin(fore * 3.14159), 0.0, ph < duty) * go * mix(0.75, 1.25, trot) * select(1.0, 0.75, hind);
    var p = at;
    var n = n0;
    if ((which & 1u) == 1u) {
        let c = circle(bend);
        p = about_x(p - knee, c) + knee;
        n = about_x(n, c);
    }
    let c = circle(swing);
    return Stands(about_x(p - hip, c) + hip, about_x(n, c));
}
fn stood(v: CIn, o: One) -> Stands {
    let m = makes[o.what & 255u];
    let part = u32(v.n.w * 32767.0 + 0.5);
    var p = v.at;
    var n = v.n.xyz;
    if (part >= 1u && part <= 4u) {
        let w = m.wheels[part - 1u];
        p -= w.xyz;
        let roll = circle(select(o.roll.y, o.roll.x, part <= 2u));
        p = about_x(p, roll);
        n = about_x(n, roll);
        var mid = w.xyz;
        if (part <= 2u) {
            // (under a carriage the whole axle turns)
            if (m.size.w > 0.0) { p.x += w.x; mid.x = 0.0; }
            let s = circle(-o.steer);
            p = about_y(p, s);
            n = about_y(n, s);
        }
        p += mid + vec3<f32>(0.0, unpack4x8snorm(o.sunk)[part - 1u] * (127.0 / 500.0), 0.0);
    } else {
        if (part >= 5u && part <= 8u) {
            let h = m.doors[part - 5u];
            let t = unpack4x8unorm(o.doors)[part - 5u] * h.w * select(-1.0, 1.0, (part & 1u) == 1u);
            p -= h.xyz;
            p = about_y(p, circle(t)) + h.xyz;
            n = about_y(n, circle(t));
        } else if (part == 9u) {
            let z = m.look.xyz;
            let x = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), z));
            let y = cross(z, x);
            let s = circle(o.steer * 9.0);
            p = vec3<f32>(p.x * s.x - p.y * s.y, p.x * s.y + p.y * s.x, p.z);
            n = vec3<f32>(n.x * s.x - n.y * s.y, n.x * s.y + n.y * s.x, n.z);
            p = m.helm.xyz + x * p.x + y * p.y + z * p.z;
            n = x * n.x + y * n.y + z * n.z;
        } else if (part == 10u) {
            let w = (m.wheels[0].xyz + m.wheels[1].xyz) * 0.5;
            let s = circle(-o.steer);
            p = about_y(p - w, s) + w;
            n = about_y(n, s);
        } else if (part >= 11u) {
            if (part >= 12u) {
                let l = leg(p, n, part - 12u, m, o.more);
                p = l.p;
                n = l.n;
            }
            let w = (m.wheels[0].xyz + m.wheels[1].xyz) * 0.5;
            let s = circle(-o.steer * m.size.w);
            p = about_y(p - w, s) + w;
            n = about_y(n, s);
            return Stands(p, n);
        }
        p += pressed(p, m, unpack4x8unorm(o.hurt), o.id).xyz;
    }
    return Stands(p, n);
}
struct CV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) p: vec3<f32>,
    @location(2) n: vec4<f32>,
    @location(3) col: vec4<f32>,
    @location(4) uv: vec3<f32>,
    @location(5) at: vec3<f32>,
    @location(6) @interpolate(flat) which: vec2<u32>,
}
@vertex
fn vs_car(v: CIn) -> CV {
    let c = cars_all[v.which];
    let s = stood(v, c);
    var o: CV;
    o.p = c.at + by_quat(c.turn, s.p);
    o.rel = town_rel(o.p);
    o.pos = to_clip(o.rel);
    o.n = vec4<f32>(by_quat(c.turn, s.n), hills_at(o.rel));
    o.col = vec4<f32>(v.col.rgb * v.col.rgb, v.col.a * 255.0);
    o.uv = vec3<f32>(v.uv, v.more.x);
    o.at = v.at;
    o.which = vec2<u32>(v.which, u32(v.n.w * 32767.0 + 0.5));
    return o;
}
@vertex
fn vs_car_casc(v: CIn) -> @builtin(position) vec4<f32> {
    let c = cars_all[v.which];
    return g.sm[town_casc.x] * vec4<f32>(g.cam_pos.xyz + town_rel(c.at + by_quat(c.turn, stood(v, c).p)), 1.0);
}
@vertex
fn vs_car_sun(v: CIn) -> @builtin(position) vec4<f32> {
    let c = cars_all[v.which];
    var o = town_sun * vec4<f32>(town_rel(c.at + by_quat(c.turn, stood(v, c).p)), 1.0);
    o.z = max(o.z, 0.0);
    return o;
}
// ---- number plates: made up, as many as there are vehicles
fn letter(k: u32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    if (any(at < vec2<f32>(0.0)) || any(at > vec2<f32>(1.0))) { return 0.0; }
    let s = vec2<f32>(1.0 / 34.0, 1.0);
    return textureSampleGrad(letters_t, letters_s, vec2<f32>((f32(k) + clamp(at.x, 0.02, 0.98)) / 34.0, at.y), dx * s, dy * s).r;
}
fn plate(id: u32, uv: vec2<f32>) -> f32 {
    let q = vec2<f32>(uv.x * 7.6 - 0.3, (uv.y - 0.14) / 0.72);
    let dx = dpdx(q);
    let dy = dpdy(q);
    let k = floor(q.x);
    if (k < 0.0 || k > 6.0) { return 0.0; }
    let h = hash_u(id * 7919u + 13u);
    let i = u32(k);
    var c = 33u;
    if (i < 2u) { c = (h >> (i * 5u)) % 23u; }
    if (i > 2u) { c = 23u + (h / array<u32, 4>(3u, 37u, 411u, 5003u)[i - 3u]) % 10u; }
    return letter(c, vec2<f32>((fract(q.x) - 0.08) / 0.84, q.y), dx / vec2<f32>(0.84, 1.0), dy / vec2<f32>(0.84, 1.0));
}
fn blinks() -> f32 { return step(fract(g.cam_pos.w * 1.45), 0.52); }
struct Shine { col: vec3<f32>, fr: f32 }
// what clear lacquer, glass and chrome show of the world, and how strongly
fn shine(p: vec3<f32>, rel: vec3<f32>, n: vec3<f32>, f0: f32, px: vec2<f32>, hills: f32) -> Shine {
    let d = normalize(rel);
    let nv = max(-dot(n, d), 0.0);
    let fr = f0 + (1.0 - f0) * pow(1.0 - nv, 5.0);
    let r = reflect(d, n);
    let open = open_sky(p + vec3<f32>(0.0, 1.0, 0.0)).x;
    var c = mirrored(p, r, open);
    // the sun, small and very bright
    if (g.sun.y > -0.01 && hills > 0.002) {
        let s = max(dot(r, g.sun.xyz), 0.0);
        let vis = shadow_k(sun_vis(world_of(rel) + n * 0.05, px)) * hills;
        c += sun_col() * vis * (smoothstep(0.9990, 0.99985, s) * 60.0 + pow(s, 260.0) * 2.0);
    }
    if (g.sun.y < 0.09) { c += lamp_light(p + r * 2.0, normalize(r + n)) * 0.6; }
    return Shine(c, fr);
}
@fragment
fn fs_car(in: CV, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let c = cars_all[in.which.x];
    let m = makes[c.what & 255u];
    let part = in.which.y;
    let kind = u32(in.col.a + 0.5);
    let dist = max(length(in.rel), 1.0e-4);
    let d = in.rel / dist;
    let near = 1.0 - smoothstep(25.0, 60.0, dist);
    var n = normalize(in.n.xyz);
    // (dents bend the light long before they change the outline)
    let hurt = unpack4x8unorm(c.hurt);
    let bent = pressed(in.at, m, hurt, c.id).w * select(1.0, 0.0, part >= 1u && part <= 4u);
    if (bent > 0.0) {
        let q = in.at * 7.0 + f32(c.id & 255u);
        n = normalize(n + (vec3<f32>(vnoise(q.yz), vnoise(q.zx + 17.0), vnoise(q.xy + 31.0)) - 0.5) * bent * 1.3);
    }
    let lamps = (c.what >> 16u) & 255u;
    let broken = c.what >> 24u;
    let corner = select(4u, 1u, in.at.z > 0.0) << select(1u, 0u, in.at.x < 0.0);
    let whole = select(1.0, 0.0, (broken & corner) != 0u);
    let night = lit_up();
    // ---- dirt: thrown up behind the wheels, dust on what looks up, rust where stones hit
    let fine = vnoise(in.at.zy * 9.0 + f32(c.id & 63u)) * 0.6 + vnoise(in.at.zx * 23.0) * 0.4;
    let low = 1.0 - smoothstep(0.12, 0.35 + 0.65 * c.worn, in.at.y);
    let dirt = clamp((low * (0.25 + 0.75 * c.worn) + 0.10 * c.worn) * (0.45 + 1.1 * fine), 0.0, 0.92);
    let mud = vec3<f32>(0.135, 0.115, 0.090);
    var s = plain(in.col.rgb, n, 0.6);
    s.ao = in.uv.z;
    var coat = 0.0;          // how much of a mirror lies over it
    var f0 = 0.04;
    switch (kind) {
        case 1u, 2u: {
            var col = paints[(c.what >> 8u) & 255u].rgb;
            if (kind == 2u) { col = min(col * 0.25, vec3<f32>(0.03)); }
            // a little metal in the paint: brighter where one looks straight at it
            let nv = max(-dot(n, d), 0.0);
            col *= 0.86 + 0.24 * nv;
            let rust = smoothstep(0.62, 0.80, c.worn * 0.75 + fine * 0.35 - 0.35 * smoothstep(0.2, 0.7, in.at.y)) * step(0.35, c.worn);
            col = mix(col, vec3<f32>(0.11, 0.045, 0.018) * (0.6 + 0.8 * fine), rust);
            let scratched = bent * smoothstep(0.55, 0.75, vnoise(in.at.zy * vec2<f32>(4.0, 40.0) + in.at.x * 9.0));
            col = mix(col, vec3<f32>(0.20, 0.20, 0.21), scratched * 0.7);
            s = plain(mix(col, mud, dirt), n, mix(0.42, 0.85, max(dirt, rust)));
            s.ao = in.uv.z;
            coat = (1.0 - dirt) * (1.0 - rust) * (1.0 - 0.45 * c.worn) * (1.0 - 0.6 * scratched);
        }
        case 3u: { s = plain(in.col.rgb * 0.06, n, 0.3); s.ao = in.uv.z; coat = 1.0 - dirt * 0.7; f0 = 0.62; }
        case 21u: { s = plain(in.col.rgb * 0.25, n, 0.35); s.ao = in.uv.z; coat = 0.8; f0 = 0.5; }
        case 4u: { s = plain(mix(in.col.rgb, mud * 0.6, dirt * 0.8), n, 0.42); s.metal = 0.55 * (1.0 - dirt); s.ao = in.uv.z; }
        case 5u: {
            // the sides of a tyre are grey with dust, the tread is worn smooth
            let dust = 0.25 + 0.5 * fine;
            s = plain(mix(in.col.rgb, mud * 0.55, dust * (0.35 + 0.5 * c.worn)), n, 0.88);
            s.ao = in.uv.z;
        }
        case 6u: { s = plain(mix(in.col.rgb, mud, dirt * 0.8), n, 0.62); s.ao = in.uv.z; }
        case 7u: {
            // (stitched in stripes, a little lighter where one sits)
            s = plain(in.col.rgb * (0.85 + 0.3 * fine), n, 0.80); s.ao = in.uv.z * 0.75;
        }
        case 8u: {
            let grain = vnoise(vec2<f32>(in.at.z * 3.0, (in.at.y + in.at.x) * 60.0)) * 0.55 + vnoise(vec2<f32>(in.at.z * 9.0, (in.at.y + in.at.x) * 23.0)) * 0.45;
            s = plain(mix(in.col.rgb * (0.62 + 0.75 * grain), mud, dirt * 0.8), n, 0.85); s.ao = in.uv.z;
        }
        case 9u: {
            s = plain(in.col.rgb * (0.80 + 0.35 * vnoise(in.at.zy * 5.0 + in.at.x * 3.0)), n, 0.92); s.ao = in.uv.z;
        }
        case 10u: { s = plain(in.col.rgb, n, 0.95); s.ao = in.uv.z * 0.6; }
        case 11u: {
            let on = f32(lamps & L_HEAD) * whole;
            s = plain(in.col.rgb * mix(0.35, 0.8, whole), n, 0.12); s.ao = in.uv.z;
            coat = 1.0; f0 = 0.10;
            s.glow = vec3<f32>(1.0, 0.93, 0.80) * on * mix(2.2, 9.0, night);
        }
        case 12u: {
            // little prisms in rows behind red glass
            let e = in.at * 90.0;
            let rows = mix(1.0, 0.62 + 0.55 * abs(sin(e.x) * sin(e.y)), near);
            let brake = f32((lamps & L_BRAKE) >> 1u);
            let on = f32(lamps & L_HEAD) * 0.30;
            s = plain(in.col.rgb * rows * mix(0.45, 1.0, whole), n, 0.15); s.ao = in.uv.z;
            coat = 1.0;
            s.glow = vec3<f32>(1.0, 0.035, 0.018) * rows * whole * (on * mix(1.0, 2.2, night) + brake * mix(3.2, 6.0, night));
        }
        case 13u: {
            let side = select(L_LEFT, L_RIGHT, in.at.x < 0.0);
            let on = select(0.0, 1.0, (lamps & side) != 0u) * blinks() * whole;
            s = plain(in.col.rgb * 0.7, n, 0.15); s.ao = in.uv.z;
            coat = 1.0;
            s.glow = vec3<f32>(1.0, 0.36, 0.02) * on * mix(3.5, 5.0, night);
        }
        case 14u: {
            let on = select(0.0, 1.0, (lamps & L_BACK) != 0u) * whole;
            s = plain(in.col.rgb * 0.8, n, 0.12); s.ao = in.uv.z;
            coat = 1.0;
            s.glow = vec3<f32>(0.95, 0.97, 1.0) * on * 4.0;
        }
        case 15u: {
            let t = plate(c.id, in.uv.xy);
            let e = min(min(in.uv.x, 1.0 - in.uv.x) * 4.7, min(in.uv.y, 1.0 - in.uv.y));
            let edge = 1.0 - smoothstep(0.035, 0.05, e);
            s = plain(mix(mix(in.col.rgb, vec3<f32>(0.02), max(t, edge * 0.85)), mud, dirt * 0.6), n, 0.45); s.ao = in.uv.z;
            // lit from above when the lamps are on, behind only
            s.glow = s.alb * f32(lamps & L_HEAD) * select(0.0, 0.5, in.at.z < 0.0) * night;
        }
        case 16u: {
            // a net of bars, dark behind
            let e = vec2<f32>(in.at.x, in.at.y) / vec2<f32>(0.040, 0.026);
            let w = max(fwidth(e.y), fwidth(e.x));
            let a = abs(fract(e.y) - 0.5) * 2.0;
            let b = abs(fract(e.x + 0.5 * floor(e.y)) - 0.5) * 2.0;
            let bars = clamp((max(a, b * 0.98) - 0.62) / max(w * 2.0, 0.05), 0.0, 1.0);
            s = plain(in.col.rgb * mix(0.25, 3.0, mix(0.35, bars, near)), n, 0.5); s.ao = in.uv.z;
            coat = 0.25 * bars * near;
        }
        case 17u, 18u: {
            // seen from afar glass is dark, and shows the sky
            s = plain(in.col.rgb, n, 0.1);
            coat = 1.0; f0 = 0.07;
        }
        case 19u: {
            let on = select(0.0, 1.0, (lamps & L_BLUE) != 0u);
            let t = fract(g.cam_pos.w * 2.2 + select(0.0, 0.5, in.at.x > 0.0));
            s = plain(in.col.rgb, n, 0.1); coat = 1.0;
            s.glow = vec3<f32>(0.03, 0.16, 1.0) * on * 9.0 * (step(t, 0.10) + step(abs(t - 0.22), 0.05));
        }
        case 20u: {
            s = plain(in.col.rgb, n, 0.3); coat = 0.6;
            s.glow = in.col.rgb * night * 1.2 * f32(lamps & L_HEAD);
        }
        case 22u: { s = plain(mix(in.col.rgb * (0.7 + 0.6 * fine), mud, dirt * 0.7), n, 0.62); s.metal = 0.25; s.ao = in.uv.z; }
        case 23u: {
            s = plain(in.col.rgb, n, 0.3); coat = 0.7;
            s.glow = in.col.rgb * 3.0 * f32(lamps & L_HEAD) * (0.3 + 0.7 * step(0.55, vnoise(in.uv.xy * 14.0)));
        }
        case 24u: {
            // short hair: it lies along the body, lighter at the flanks and the belly, worn dull where the harness rubs; no two are alike
            let which = hash_u(c.id * 31u + select(0u, 7u, in.at.x > 0.2 && m.helm.w > 0.0));
            let q = in.at + f32(which & 255u);
            let spots = vnoise(vec2<f32>(q.z * 15.0, q.y * 15.0 + in.at.x * 9.0));
            let wide = vnoise(vec2<f32>(q.z * 2.3 + in.at.x * 2.0, q.y * 2.9));
            let hair = vnoise(vec2<f32>(q.z * 38.0 + q.y * 12.0, q.y * 330.0 + q.x * 210.0)) * 0.6 + vnoise(vec2<f32>(q.z * 90.0, q.y * 700.0 + q.x * 500.0)) * 0.4;
            let fine_near = 1.0 - smoothstep(4.0, 14.0, dist);
            let under = smoothstep(1.16, 0.84, in.at.y) * smoothstep(0.78, 0.90, in.at.y);
            var col = in.col.rgb * mix(0.72, 1.28, f32((which >> 8u) & 255u) / 255.0) * (0.74 + 0.40 * wide + 0.16 * spots + 0.45 * under);
            col *= 1.0 + (hair - 0.5) * 0.75 * fine_near;
            // light catches the tips where one looks along them
            col *= 1.0 + 0.9 * pow(1.0 - max(-dot(n, d), 0.0), 3.0);
            s = plain(mix(col, mud, dirt * 0.6), normalize(n + (vec3<f32>(hair, spots, wide) - 0.5) * vec3<f32>(0.22, 0.16, 0.12)), 0.74);
            s.ao = in.uv.z;
        }
        default: { s.rough = 0.55; }
    }
    if (!front && kind != 17u) { s.n = -n; n = -n; s.ao *= 0.6; }
    var o = city_light(s, in.rel, in.p, n, in.n.w, in.pos.xy);
    if (coat > 0.01) {
        let r = shine(in.p, in.rel, n, f0, in.pos.xy, in.n.w);
        let tint = select(vec3<f32>(1.0), in.col.rgb / max(max(in.col.r, in.col.g), 0.05), kind == 21u);
        let k = r.fr * coat * mix(0.35, 1.0, s.ao);
        // (the air between here and there has been counted already)
        o = o * (1.0 - k) + fogged(r.col * tint, dist, d) * k;
    }
    return vec4<f32>(o, 1.0);
}
// windows and the covers of lamps: what they show of the world, and a little of their own dust, over what lies behind them
@fragment
fn fs_glass(in: CV, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let c = cars_all[in.which.x];
    let kind = u32(in.col.a + 0.5);
    let dist = max(length(in.rel), 1.0e-4);
    let d = in.rel / dist;
    var n = normalize(in.n.xyz);
    if (dot(n, d) > 0.0) { n = -n; }
    let hurt = unpack4x8unorm(c.hurt);
    let bent = pressed(in.at, makes[c.what & 255u], hurt, c.id).w;
    if (kind == C_LENS && bent > 0.25) { discard; }
    let r = shine(in.p, in.rel, n, 0.075, in.pos.xy, in.n.w);
    var over = select(0.34, 0.04, kind == C_LENS);        // how much light it keeps
    let dust = (0.03 + 0.12 * c.worn) * vnoise(in.at.zy * 11.0) * (1.0 - smoothstep(0.9, 1.5, in.at.y) * 0.5);
    var own = in.col.rgb * 0.3;
    // cracks run out from where it was hit
    if (bent > 0.2 && kind == C_GLASS) {
        let q = in.at.zy * 5.0;
        let e = min(abs(vnoise(q * 1.7) - 0.5), abs(vnoise(q * 3.1 + 7.0) - 0.5));
        let crack = (1.0 - smoothstep(0.0, 0.03, e)) * smoothstep(0.2, 0.5, bent);
        over = mix(over, 0.85, crack);
        own = mix(own, vec3<f32>(0.5), crack);
    }
    let lit = own + vec3<f32>(0.16, 0.145, 0.12) * dust;
    let light = lit * (amb(n) * 0.8 + sun_col() * max(dot(n, g.sun.xyz), 0.0) * 0.4);
    let a = clamp(mix(over + dust, 1.0, r.fr), 0.0, 1.0);
    let col = fogged(light * (1.0 - r.fr) + r.col * r.fr, dist, d) - fogged(vec3<f32>(0.0), dist, d) * (1.0 - a);
    return vec4<f32>(col, a);
}

// ---- the light its lamps throw on the street before it: a sheet that lies on the ground, added to what is there
struct Beam { @builtin(position) pos: vec4<f32>, @location(0) at: vec2<f32>, @location(1) rel: vec3<f32>, @location(2) @interpolate(flat) which: u32 }
@vertex
fn vs_beam(v: CIn) -> Beam {
    let c = cars_all[v.which];
    let m = makes[c.what & 255u];
    var o: Beam;
    // (at.x: -1 .. 1 across, at.z: 0 .. 1 away from the lamps)
    let away = 0.3 + v.at.z * v.at.z * 30.0;
    o.at = vec2<f32>(v.at.x * (1.6 + away * 0.42), away);
    let p = vec3<f32>(o.at.x, 0.03 + away * 0.0035, m.size.z + away);
    o.rel = town_rel(c.at + by_quat(c.turn, p));
    o.pos = to_clip(o.rel);
    o.which = v.which;
    return o;
}
@fragment
fn fs_beam(in: Beam) -> @location(0) vec4<f32> {
    let c = cars_all[in.which];
    let broken = c.what >> 24u;
    var i = 0.0;
    for (var k = 0u; k < 2u; k++) {
        if ((broken & (1u << k)) != 0u) { continue; }
        let q = vec2<f32>(in.at.x - select(0.6, -0.6, k == 0u), in.at.y + 0.6);
        let side = q.x / q.y;
        // sharp above, wide below, a little stronger in the middle; the ground is hit at a flat angle
        i += exp(-side * side * 9.0) * (0.35 + 0.65 * exp(-side * side * 60.0)) * smoothstep(0.6, 4.5, q.y) * 26.0 / (q.y * q.y + 26.0);
    }
    let fade = (1.0 - smoothstep(18.0, 29.0, in.at.y));
    // (cars.rs, Make: up to the bicycle lamps of oil, then of gas, then the first electric ones)
    let make = c.what & 255u;
    let old = select(select(select(1.0, 0.55, make < 11u), 0.25, make < 8u), 0.05, make < 6u);
    let l = vec3<f32>(1.0, 0.92, 0.78) * (i * fade * old * lit_up() * 0.36 * (0.75 + 0.5 * vnoise(in.at * 3.1)));
    let dist = length(in.rel);
    return vec4<f32>(fogged(l, dist, in.rel / dist) - fogged(vec3<f32>(0.0), dist, in.rel / dist), 0.0);
}
// ---- where each of its pixels was a picture ago (taa.wgsl)
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;
struct Went { @builtin(position) pos: vec4<f32>, @location(0) a: vec3<f32>, @location(1) b: vec3<f32> }
@vertex
fn vs_car_trail(v: CIn) -> Went {
    let c = cars_all[v.which];
    let p = stood(v, c).p;
    let now = town_rel(c.at + by_quat(c.turn, p));
    let was = town_rel(c.was + by_quat(c.was_turn, p));
    var o: Went;
    o.pos = to_clip(now);
    o.a = (g.vpt_rel * vec4<f32>(now, 1.0)).xyw;
    o.b = (g.prev_rel * vec4<f32>(was, 1.0)).xyw;
    return o;
}
@fragment
fn fs_car_trail(v: Went) -> @location(0) vec4<f32> {
    var z = 1.0;
    for (var i = 0; i < 4; i++) { z = min(z, textureLoad(t_dep, vec2<i32>(v.pos.xy), i)); }
    if (z > v.pos.z * 1.004 || v.a.z < 0.02 || v.b.z < 0.02) { discard; }
    return vec4<f32>((v.b.xy / v.b.z - v.a.xy / v.a.z) * vec2<f32>(0.5, -0.5), 0.0, 1.0);
}
