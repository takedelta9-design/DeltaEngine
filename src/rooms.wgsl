// The houses near by, built out of their parts (houses.rs, rooms.rs), and what stands and lies in them. After common.wgsl and homes.wgsl, whose
// paint the walls outside have, so that nobody sees when a painted house becomes a real one.
// Seen from above, the house the player is in is opened: the roof and the storeys over them go, and every wall they stand behind sinks to the
// height of a table (cut2: the ground under their feet, the number of the house, the storey, how far it is open).
struct House {
    at: vec4<f32>,       // the middle of its floor, from cam_pos; which way its front runs
    size: vec4<f32>,     // half as long, half as deep, height of the walls over the floor, height of a storey
    paint: vec4<f32>,    // a: how far the ground at the door lies under the floor
    cover: vec4<f32>,    // a: its foot under the floor
    more: vec4<f32>,     // its number + 1, storeys, what it is + a number of its own (as in homes.wgsl), -
    open: vec4<u32>,     // its openings (build.wgsl): where they begin, how many on each wall; w: in the city the colour of the front door + 1 | the storey it begins on << 8
}
@group(0) @binding(249) var<storage, read> houses: array<House>;
struct PIn {
    @location(0) lo: vec3<f32>,
    @location(1) tag: u32,                       // what it is made of, storey << 8, which room << 16
    @location(2) hi: vec3<f32>,
    @location(3) house: u32,
    @location(4) turn: vec4<f32>,                // a door: where its hinge is, cosine and sine of how far it is open
}
struct PV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                  // from the camera
    @location(1) q: vec3<f32>,                   // in the house
    @location(2) @interpolate(flat) n: vec4<f32>,    // in the world; w: how much of it is left
    @location(3) @interpolate(flat) nq: vec4<f32>,   // in the house; w: sunlight past the hills
    @location(4) @interpolate(flat) tag: vec2<u32>,
    @location(5) p: vec3<f32>,                   // on the part itself, from its lower corner
}
// the house the player is in, and how far it is open
fn opened(h: House) -> f32 {
    return select(0.0, g.cut2.w, g.cut.w > 0.0 && abs(g.cut2.y - h.more.x) < 0.25);
}
// a place in the house, from the camera; and the other way round
fn part_rel(h: House, q: vec3<f32>) -> vec3<f32> {
    let c = cos(h.at.w);
    let s = sin(h.at.w);
    return h.at.xyz + vec3<f32>(c * q.x - s * q.z, q.y, s * q.x + c * q.z);
}
fn to_house(h: House, rel: vec3<f32>) -> vec3<f32> {
    let d = rel - h.at.xyz;
    let c = cos(h.at.w);
    let s = sin(h.at.w);
    return vec3<f32>(c * d.x + s * d.z, d.y, -s * d.x + c * d.z);
}
fn cube(vi: u32) -> array<vec3<f32>, 2> {
    let f = vi / 6u;
    let c = corner(vi % 6u);
    let a = f / 2u;
    let s = f32(f % 2u);
    var p = vec3<f32>(0.0);
    var n = vec3<f32>(0.0);
    if (a == 0u) { p = vec3<f32>(s, c.x, c.y); n = vec3<f32>(s * 2.0 - 1.0, 0.0, 0.0); }
    else if (a == 1u) { p = vec3<f32>(c.x, s, c.y); n = vec3<f32>(0.0, s * 2.0 - 1.0, 0.0); }
    else { p = vec3<f32>(c.x, c.y, s); n = vec3<f32>(0.0, 0.0, s * 2.0 - 1.0); }
    return array<vec3<f32>, 2>(p, n);
}
@vertex
fn vs_part(v: PIn, @builtin(vertex_index) vi: u32) -> PV {
    let h = houses[v.house];
    let stuff = v.tag & 255u;
    let storey = f32(v.tag >> 8u & 255u);
    let c = cube(vi);
    var o: PV;
    var hi = v.hi;
    var keep = 1.0;
    let k = opened(h);
    if (k > 0.0) {
        let at_ = storey + f32(h.open.w >> 8u);
        if (at_ > g.cut2.z + 0.5) {
            keep = 1.0 - k;
        } else if (at_ > g.cut2.z - 0.5 && (stuff < 2u || stuff == 4u || stuff > 5u)) {
            // a wall sinks when the player stands behind it, seen from the camera
            let me = to_house(h, g.cut.xyz);
            let eye = to_house(h, vec3<f32>(0.0)) - me;
            let e = normalize(eye.xz);
            let mid = (v.lo + v.hi) * 0.5;
            let along_x = v.turn.z * (v.hi.x - v.lo.x) > v.turn.z * (v.hi.z - v.lo.z);
            var side = select(vec2<f32>(sign(e.x), 0.0), vec2<f32>(0.0, sign(e.y)), along_x);
            var at = mid.xz;
            if (abs(v.turn.w) + abs(v.turn.x) + abs(v.turn.y) > 0.0) { at = v.turn.xy; side = e; }
            let before = dot(at - me.xz, side);
            let faces = smoothstep(0.10, 0.25, abs(dot(side, e)));
            let low = k * smoothstep(-0.25, 0.10, before) * faces;
            let cut = mix(h.size.z + 1.0, storey * h.size.w + 0.92, low);
            // (all at once it would jump: it comes down from its own top)
            let top = min(v.hi.y, mix(storey * h.size.w + h.size.w + 0.16, storey * h.size.w + 0.92, low));
            hi.y = select(v.hi.y, top, cut < h.size.z + 0.9);
            if (v.lo.y >= hi.y - 0.004) { keep = 0.0; }
        }
    }
    if (keep <= 0.0) {
        o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    var p = mix(v.lo, hi, c[0]);
    if (stuff == 10u) {
        // a rail beside stairs: it climbs from one end of its box to the other
        let up = select(c[0].z, 1.0 - c[0].z, (v.tag >> 24u) == 1u);
        p.y = v.lo.y + up * (v.hi.y - v.lo.y - 0.05) + c[0].y * 0.05;
    }
    let t = v.turn;
    let r = vec3<f32>(t.x + t.z * p.x - t.w * p.z, p.y, t.y + t.w * p.x + t.z * p.z);
    let nq = vec3<f32>(t.z * c[1].x - t.w * c[1].z, c[1].y, t.w * c[1].x + t.z * c[1].z);
    o.q = r;
    o.p = p - v.lo;
    o.wp = part_rel(h, r);
    o.pos = to_clip(o.wp);
    let cw = cos(h.at.w);
    let sw = sin(h.at.w);
    var light = 0.0;
    if (g.sun.y > -0.01) { let l = land_light(world_of(h.at.xyz) + vec3<f32>(0.0, h.size.z, 0.0)); light = l.x * l.y; }
    o.n = vec4<f32>(cw * nq.x - sw * nq.z, nq.y, sw * nq.x + cw * nq.z, keep);
    o.nq = vec4<f32>(nq, light);
    o.tag = vec2<u32>(v.tag, v.house);
    return o;
}
// Per house near by (rooms.rs): for each, where its rooms begin and how many; then three of these for each room (its floor plan; storey, how
// brightly its lamp burns, its furniture; where the lamp stands), then two for each piece of furniture (its floor plan; its floor, its height)
@group(0) @binding(241) var<storage, read> insides: array<vec4<f32>>;
// The light inside. By day it comes in at the windows of the room: brighter beside them, with the sun on the floor when it stands before one.
// Corners and what is under furniture are darker. After dark the lamp of the room. q: the place in the house; n: the way it looks, in the world
fn indoors(alb: vec3<f32>, n: vec3<f32>, q: vec3<f32>, h: House, slot: u32, shade: f32) -> vec3<f32> {
    let sky = g.amb_sky.rgb * 0.40 + sun_col() * (max(g.sun.y, 0.0) * 0.050 + 0.004) + g.amb_gnd.rgb * 0.15;
    let c = cos(h.at.w);
    let s = sin(h.at.w);
    let nh = vec3<f32>(c * n.x + s * n.z, n.y, -s * n.x + c * n.z);
    let sun = vec3<f32>(c * g.sun.x + s * g.sun.z, g.sun.y, -s * g.sun.x + c * g.sun.z);
    let storey = clamp(floor((q.y + 0.12) / h.size.w), 0.0, h.more.y - 1.0);
    // which room: the one a little way out from the surface
    let probe = q.xz + nh.xz * 0.2;
    let head = insides[slot];
    var rect = vec4<f32>(-h.size.xy, h.size.xy);
    var lamp = 0.0;
    var lamp_at = vec3<f32>(0.0);
    var first = 0u;
    var count = 0u;
    var found = false;
    for (var i = 0u; i < u32(head.y); i++) {
        let at = u32(head.x) + i * 3u;
        let r = insides[at];
        let info = insides[at + 1u];
        if (abs(info.x - storey) < 0.5 && all(probe >= r.xy - 0.08) && all(probe <= r.zw + 0.08)) {
            rect = r;
            lamp = info.y;
            first = u32(info.z);
            count = u32(info.w);
            lamp_at = insides[at + 2u].xyz;
            found = true;
            break;
        }
    }
    // ---- the windows of this room
    var pane_light = 0.0;
    var sun_in = 0.0;
    var sun_room = 0.0;     // what the sun throws in at all, and the room passes on
    var k = h.open.x;
    for (var f = 0u; f < 4u; f++) {
        let many = (h.open.y >> (8u * f)) & 255u;
        var out = vec3<f32>(0.0, 0.0, -1.0);
        if (f == 1u) { out = vec3<f32>(0.0, 0.0, 1.0); } else if (f == 2u) { out = vec3<f32>(1.0, 0.0, 0.0); } else if (f == 3u) { out = vec3<f32>(-1.0, 0.0, 0.0); }
        let wall = select(h.size.y, h.size.x, f > 1u);
        // does the room reach this wall
        let edge = select(select(-rect.y, rect.w, f == 1u), select(rect.z, -rect.x, f == 3u), f > 1u);
        for (var j = 0u; j < many; j++) {
            let o = openings[k + j];
            if (edge < wall - 0.45 || (o.tag & 3u) != 0u || abs(f32((o.tag >> 2u) & 63u) - storey) > 0.5) { continue; }
            let along = select(o.at, clamp(o.at, rect.y, rect.w), f > 1u);
            if (abs(o.at - select(clamp(o.at, rect.x, rect.z), along, f > 1u)) > 0.3) { continue; }
            let half = vec2<f32>(f32(o.tag >> 16u) * 0.001, o.high);
            var mid = out * wall;
            if (f < 2u) { mid.x = o.at; } else { mid.z = o.at; }
            mid.y = o.y;
            let v = mid - q;
            let d2 = dot(v, v);
            let l = v / sqrt(max(d2, 1.0e-4));
            let through = max(dot(l, out), 0.0);
            pane_light += 4.0 * half.x * half.y * (0.25 + 0.75 * through) * clamp(dot(nh, l) * 0.6 + 0.4, 0.0, 1.0) / (d2 + 0.55);
            // the sun, when this window is between it and here
            let towards = dot(sun, out);
            if (sun.y > 0.02) { sun_room += 4.0 * half.x * half.y * max(towards, 0.0); }
            if (towards > 0.03 && sun.y > 0.02) {
                let t = (wall - dot(q, out)) / towards;
                let hit = q + sun * t;
                let p = vec2<f32>(select(hit.z, hit.x, f < 2u) - o.at, hit.y - o.y);
                let soft = 0.015 + 0.01 * t;
                let glass = clamp(min(half.x - abs(p.x), half.y - abs(p.y)) / soft + 0.5, 0.0, 1.0);
                let bars = clamp((min(abs(p.x), abs(p.y)) - 0.022) / soft + 0.5, 0.0, 1.0);
                sun_in = max(sun_in, glass * bars * max(dot(nh, sun), 0.0) * step(0.0, t));
            }
        }
        k += many;
    }
    // ---- corners, and what stands on the floor
    var ao = 1.0;
    var under = 1.0;
    if (found) {
        let gap = min(q.xz - rect.xy, rect.zw - q.xz);
        if (abs(nh.x) < 0.7) { ao *= mix(0.45, 1.0, smoothstep(0.0, 1.1, gap.x)); }
        if (abs(nh.z) < 0.7) { ao *= mix(0.45, 1.0, smoothstep(0.0, 1.1, gap.y)); }
        for (var i = 0u; i < count; i++) {
            let box_ = insides[first + i * 2u];
            let up = insides[first + i * 2u + 1u];
            let over = q.y - up.x;
            if (over < -0.05 || over > up.y + 0.3) { continue; }
            let e = abs(q.xz - box_.xy) - box_.zw;
            let sd = length(max(e, vec2<f32>(0.0))) + min(max(e.x, e.y), 0.0);
            let big = clamp(up.y / 0.8, 0.35, 1.0);
            // the floor under it and round it, and the wall behind it
            if (nh.y > 0.5 && over < 0.04) { under = min(under, 1.0 - 0.68 * big * (1.0 - smoothstep(-0.12, 0.28, sd))); }
            else if (abs(nh.y) < 0.5 && sd > 0.0) { under = min(under, 1.0 - 0.35 * big * (1.0 - smoothstep(0.0, 0.25, sd))); }
        }
    }
    let y = fract(max(q.y, 0.0) / h.size.w) * h.size.w;
    let up = 0.86 + 0.20 * n.y;
    let side = 1.0 + 0.08 * dot(n, vec3<f32>(0.52, 0.0, 0.33));
    let foot = mix(0.78, 1.0, smoothstep(0.0, 0.3, y + max(n.y, 0.0)));
    // a room without a window of its own gets a little from next door
    // the light of a low sun is warm and fills a room it shines into; at noon what comes in is the sky, cool and from above
    let low = 1.0 - smoothstep(0.45, 0.75, g.sun.y);
    let day = smoothstep(0.0, 0.12, g.sun.y);
    let tone = mix(vec3<f32>(1.0), mix(vec3<f32>(1.18, 1.26, 1.40), vec3<f32>(1.22, 0.98, 0.72), low), day);
    var light = (sky * (select(0.9, 0.55, found) + 3.6 * pane_light) * tone + sun_col() * (min(sun_room, 1.5) * 0.085 * (0.4 + low))) * ao * under
        + sun_col() * (sun_in * 2.2);
    if (lamp > 0.0) {
        let v = lamp_at - q;
        let d2 = dot(v, v);
        let l = v / sqrt(max(d2, 1.0e-4));
        let ndl = 0.25 + 0.75 * max(dot(nh, l), 0.0);
        let flame = vec3<f32>(1.0, 0.56, 0.22) / g.amb_sky.a;
        light += flame * (lamp * (2.2 * ndl / (0.6 + d2) + 0.07) * mix(1.0, ao, 0.7) * mix(1.0, under, 0.8));
    }
    return alb * light * (up * side * foot * shade);
}
fn outdoors(alb: vec3<f32>, n: vec3<f32>, wp: vec3<f32>, px: vec2<f32>, hy: f32, past: f32, shade: f32) -> vec3<f32> {
    let ndl = max(dot(n, g.sun.xyz), 0.0);
    var vis = 0.0;
    if (past > 0.002 && g.sun.y > -0.01 && ndl > 0.0) { vis = shadow_k(sun_vis(wp + n * 0.08, px)) * past; }
    let gi = gi_at(wp, hy, n);
    return alb * (sun_col() * (ndl * vis * shade) + amb_of(gi, n) * shade);
}
fn inside_of(h: House, q: vec3<f32>) -> bool {
    return abs(q.x) < h.size.x - 0.05 && abs(q.z) < h.size.y - 0.05 && q.y > -0.2 && q.y < h.size.z;
}
fn toss_of(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.547); }
// (the front doors of a house of the city: door_tone in facade.wgsl)
fn city_door(k: u32) -> vec3<f32> {
    var t = array<vec3<f32>, 7>(vec3<f32>(0.115, 0.030, 0.024), vec3<f32>(0.026, 0.050, 0.036), vec3<f32>(0.036, 0.048, 0.072), vec3<f32>(0.026, 0.026, 0.027), vec3<f32>(0.15, 0.085, 0.045), vec3<f32>(0.42, 0.41, 0.38), vec3<f32>(0.10, 0.12, 0.13));
    return t[k];
}
@fragment
fn fs_part(in: PV) -> @location(0) vec4<f32> {
    let h = houses[in.tag.y];
    var keep = in.n.w;
    if (g.cut.w > 0.0 && opened(h) <= 0.0) { keep = min(keep, cut_house(in.wp)); }
    if (keep < 0.999 && ign(in.pos.xy) >= keep) { discard; }
    let stuff = in.tag.x & 255u;
    let room = in.tag.x >> 16u & 255u;
    let dist = length(in.wp);
    let d = in.wp / max(dist, 1.0e-4);
    let wp = world_of(in.wp);
    let px = max(length(vec2<f32>(length(dpdx(in.wp)), length(dpdy(in.wp)))) * 0.7, 1.0e-4);
    let q = in.q;
    age_of(bitcast<u32>(h.more.w), in.n.z);
    q_dx = dpdx(in.q);
    q_dy = dpdy(in.q);
    var n = in.n.xyz;
    let nq = in.nq.xyz;
    let key = bitcast<u32>(h.more.z);
    let grain = vnoise(vec2<f32>(q.x * 5.0 + q.y * 3.1, q.z * 5.0 + q.y * 4.3)) * 0.6 + vnoise(vec2<f32>(q.x * 23.0 - q.y * 17.0, q.z * 23.0 + q.y * 19.0)) * 0.4;
    var alb = vec3<f32>(0.4);
    var shade = 1.0;
    // the outer face of an outer wall has the paint of the far house
    var f = 9u;
    if (stuff == 0u) {
        if (nq.z < -0.5 && q.z < -h.size.y + 0.02) { f = 0u; } else if (nq.z > 0.5 && q.z > h.size.y - 0.02) { f = 1u; }
        else if (nq.x > 0.5 && q.x > h.size.x - 0.02) { f = 2u; } else if (nq.x < -0.5 && q.x < -h.size.x + 0.02) { f = 3u; }
    }
    let st = f32(in.tag.x >> 8u & 255u);
    let y = q.y - st * h.size.w;
    if (f < 4u) {
        let w = wall_paint(f, q, h.size, h.paint, h.more.z, h.open.xy, px, dist, true, joinery_tone(h.more.z, bitcast<u32>(h.more.w)));
        alb = w.alb;
        shade = w.lit;
        if (h.open.z == 1u) { alb = sooted(alb, q.y, h.size.z, vec2<f32>(q.x + q.z, q.y)); }
        n = bumped(n, w.slope);
    } else if (stuff < 2u) {
        if (nq.y > 0.5) {
            // where it is cut open
            alb = vec3<f32>(0.085, 0.078, 0.070);
        } else {
            let along = select(q.x, q.z, abs(nq.x) > 0.5);
            let w = wall_finish(finish_of(bitcast<u32>(h.more.w), key), along, y, px, grain);
            alb = w.rgb;
            shade *= w.a;
            if (y < 0.11 && y > 0.0) { alb = vec3<f32>(0.42, 0.38, 0.32); shade *= 1.0 - 0.4 * smoothstep(0.10, 0.11, y); }
            if (abs(q.x) > h.size.x - 0.2 || abs(q.z) > h.size.y - 0.2) { alb = select(alb, vec3<f32>(0.58, 0.56, 0.50), abs(nq.y) > 0.5); }
        }
    } else if (stuff == 2u) {
        if (nq.y < -0.5) {
            alb = vec3<f32>(0.60, 0.58, 0.54) * (0.92 + 0.12 * grain);
        } else if (room == 1u || room == 3u || room == 10u || room == 6u && (key & 64u) == 0u) {
            // tiles: a kitchen, a bath, a passage, a shop
            let t = select(0.33, 0.20, room == 3u);
            let c = floor(q.xz / t);
            let odd = abs(c.x + c.y) % 2.0;
            let two = select(mix(vec3<f32>(0.52, 0.50, 0.46), vec3<f32>(0.20, 0.19, 0.18), odd), mix(vec3<f32>(0.46, 0.30, 0.21), vec3<f32>(0.40, 0.25, 0.17), odd), (key & 32u) == 0u);
            let fine = clamp(1.4 - px * 2.5 / t, 0.0, 1.0);
            alb = mix(vec3<f32>(0.37, 0.31, 0.26), two * (0.86 + 0.28 * toss_of(c)), fine) * (0.90 + 0.2 * grain);
            shade *= 1.0 - 0.45 * max(lines(q.x, t, 0.008, px), lines(q.z, t, 0.008, px));
        } else if (room == 11u || room == 12u) {
            // stone: workshops and barns
            let c = floor(q.xz / 1.1);
            alb = vec3<f32>(0.27, 0.255, 0.23) * (0.72 + 0.35 * grain + 0.2 * toss_of(c));
            shade *= 1.0 - 0.45 * max(lines(q.x, 1.1, 0.02, px), lines(q.z, 1.1, 0.02, px));
        } else {
            // boards along the house, one never quite like the next
            let r = floor(q.z / 0.165);
            let c = floor((q.x + toss_of(vec2<f32>(r, 3.0)) * 2.4) / 2.4);
            let fine = clamp(1.4 - px * 12.0, 0.0, 1.0);
            let wood = select(select(vec3<f32>(0.33, 0.20, 0.115), vec3<f32>(0.22, 0.125, 0.07), (key & 16u) == 0u), vec3<f32>(0.42, 0.29, 0.18), (key & 48u) == 48u);
            let vein = vnoise(vec2<f32>(q.x * 2.3 + r * 7.0, q.z * 60.0)) * fine + 0.5 * (1.0 - fine);
            alb = wood * mix(1.0, 0.74 + 0.52 * toss_of(vec2<f32>(r, c)), fine) * (0.80 + 0.36 * vein);
            shade *= 1.0 - 0.55 * lines(q.z, 0.165, 0.007, px) * fine;
        }
        if (abs(nq.y) < 0.5) { alb = vec3<f32>(0.26, 0.18, 0.11); }
    } else if (stuff == 3u) {
        alb = vec3<f32>(0.30, 0.185, 0.105) * (0.75 + 0.5 * vnoise(vec2<f32>(q.x * 3.0 + q.z * 40.0, q.y * 9.0 + q.z * 3.0)));
        if (nq.y < 0.5) { alb *= 0.72; }
    } else if (stuff == 4u || stuff == 10u) {
        // (tone 1: the bars of a window, painted as its frame outside; in a house of the city as the doors inside)
        var c = vec3<f32>(0.56, 0.53, 0.47);
        if ((in.tag.x >> 24u) == 1u && h.open.w == 0u) { c = joinery_tone(h.more.z, bitcast<u32>(h.more.w)); }
        alb = c * (0.92 + 0.14 * grain);
    } else if (stuff == 5u) {
        alb = vec3<f32>(0.30, 0.285, 0.26) * (0.72 + 0.5 * grain);
        shade *= 1.0 - 0.35 * lines(q.x, 0.6, 0.02, px);
    } else if (stuff == 6u) {
        // a door, made and painted outside as the far house has it
        let outer = ((in.tag.x >> 24u) & 1u) == 1u;
        var c = door_tone(fract(h.more.z));
        if (h.open.w > 0u) { c = city_door((h.open.w & 255u) - 1u); }
        if (!outer) { c = select(vec3<f32>(0.30, 0.185, 0.105), vec3<f32>(0.54, 0.52, 0.47), (key & 4u) == 0u); }
        alb = c * (0.88 + 0.2 * grain);
        let make = door_make(in.tag.x >> 25u, vec2<f32>(in.p.x - 0.44, in.p.y), vec2<f32>(0.44, 1.03), 0.012);
        shade *= 1.0 - 0.55 * make.x;
        alb = mix(alb, vec3<f32>(0.07, 0.09, 0.11), make.y);
    } else if (stuff == 9u) {
        alb = cloth_tone(in.tag.x >> 24u, q, nq) * (0.85 + 0.3 * grain);
    } else if (stuff == 8u) {
        alb = vec3<f32>(0.34, 0.31, 0.24);                     // a handle
    } else {
        alb = vec3<f32>(0.24, 0.155, 0.09) * (0.7 + 0.5 * vnoise(vec2<f32>(q.x * 30.0 + q.z * 30.0, q.y * 2.0)));
    }
    var col: vec3<f32>;
    let lean = q + nq * 0.10;
    if (f > 3u && inside_of(h, lean)) {
        col = indoors(alb, n, q, h, in.tag.y, shade);
    } else {
        if (stuff != 0u) { alb *= mix(1.0, 0.65, pv(P_WETNESS)); }
        let under = mix(0.55, 1.0, smoothstep(-0.4, 1.4, q.y + h.paint.a)) * mix(0.62, 1.0, smoothstep(0.0, 0.9, h.size.z - q.y));
        col = outdoors(alb, n, wp, in.pos.xy, max(q.y, 0.1) + 0.3, in.nq.w, shade * under);
    }
    return vec4<f32>(fogged(col, dist, d), 1.0);
}

// ---------------------------------------------------------------- furniture and things
@group(0) @binding(244) var t_alb: texture_2d_array<f32>;
@group(0) @binding(245) var t_nrm: texture_2d_array<f32>;
@group(0) @binding(246) var t_sur: texture_2d_array<f32>;
@group(0) @binding(247) var t_s: sampler;
struct TIn {
    @location(0) p: vec3<f32>,
    @location(1) n: vec4<f32>,
    @location(2) t: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) at: vec4<f32>,                  // its foot, from cam_pos (in a house: as the house counts); how high over the ground
    @location(5) rot: vec4<f32>,
    @location(6) tag: vec4<u32>,                 // which texture, which house (65535: none), storey, 1: counted from the camera though it is in a house
}
struct TV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) t: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) tag: vec4<u32>,
    @location(5) @interpolate(flat) k: vec4<f32>,    // how much is left, over the ground, sunlight past the hills
}
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
@vertex
fn vs_thing(v: TIn) -> TV {
    var o: TV;
    var keep = 1.0;
    if (v.tag.y < 65535u) {
        let k = opened(houses[v.tag.y]);
        if (k > 0.0 && f32(v.tag.z + (houses[v.tag.y].open.w >> 8u)) > g.cut2.z + 0.5) { keep = 1.0 - k; }
    }
    if (keep <= 0.0) {
        o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
        return o;
    }
    o.wp = v.at.xyz + turned(v.rot, v.p);
    o.n = turned(v.rot, v.n.xyz);
    o.t = vec4<f32>(turned(v.rot, v.t.xyz), v.t.w);
    if (v.tag.y < 65535u && v.tag.w == 0u) {
        let h = houses[v.tag.y];
        o.wp = part_rel(h, o.wp);
        o.n = part_rel(h, o.n) - h.at.xyz;
        o.t = vec4<f32>(part_rel(h, o.t.xyz) - h.at.xyz, v.t.w);
    }
    o.pos = to_clip(o.wp);
    o.uv = v.uv;
    o.tag = v.tag;
    var light = 0.0;
    if (g.sun.y > -0.01 && v.tag.y > 65534u) { let l = land_light(world_of(v.at.xyz) + vec3<f32>(0.0, 0.5, 0.0)); light = l.x * l.y; }
    o.k = vec4<f32>(keep, v.at.w, light, 0.0);
    return o;
}
@vertex
fn vs_thing_near(v: TIn) -> @builtin(position) vec4<f32> {
    var o = hsun * vec4<f32>(v.at.xyz + turned(v.rot, v.p), 1.0);
    o.z = max(o.z, 0.0);
    return o;
}
@fragment
fn fs_thing(in: TV) -> @location(0) vec4<f32> {
    let k = i32(in.tag.x);
    let alb = textureSample(t_alb, t_s, in.uv, k).rgb;
    let nm = textureSample(t_nrm, t_s, in.uv, k).rg * 2.0 - 1.0;
    let sur = textureSample(t_sur, t_s, in.uv, k).rg;
    if (in.k.x < 0.999 && ign(in.pos.xy) >= in.k.x) { discard; }
    let dist = length(in.wp);
    let d = in.wp / max(dist, 1.0e-4);
    let nn = normalize(in.n);
    let t = normalize(in.t.xyz - nn * dot(nn, in.t.xyz));
    let b = cross(nn, t) * in.t.w;
    let n = normalize(t * nm.x + b * nm.y + nn * sqrt(max(1.0 - dot(nm, nm), 0.05)));
    let rough = clamp(sur.x, 0.08, 1.0);
    let metal = sur.y;
    let wp = world_of(in.wp);
    let base = alb * (1.0 - metal * 0.75);
    let f0 = mix(vec3<f32>(0.04), alb, metal);
    let nv = max(-dot(n, d), 0.03);
    let fr = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0);
    let gloss = (1.0 - rough) * (1.0 - rough);
    var col: vec3<f32>;
    if (in.tag.y < 65535u) {
        let h = houses[in.tag.y];
        let q = to_house(h, in.wp);
        col = indoors(base, n, q, h, in.tag.y, 1.0) + indoors(fr, n, q, h, in.tag.y, 1.0) * (0.25 + gloss);
        // a window somewhere mirrors in what is polished
        let r = reflect(d, n);
        col += g.amb_sky.rgb * fr * (gloss * 0.9 * smoothstep(0.55, 0.95, abs(r.x * 0.8 + r.z * 0.6)));
    } else {
        col = outdoors(base, n, wp, in.pos.xy, in.k.y + 0.3, in.k.z, 1.0);
        let gi = gi_at(wp, in.k.y + 0.3, n);
        let r = reflect(d, n);
        col += mix(gi.up, gi.down, smoothstep(-0.3, 0.3, r.y)) * fr * (0.3 + 0.7 * gloss);
        let ndl = max(dot(n, g.sun.xyz), 0.0);
        if (ndl > 0.0 && in.k.z > 0.0) {
            let nh = max(dot(n, normalize(g.sun.xyz - d)), 0.0);
            let e = 2.0 / (rough * rough * rough * rough + 1.0e-3) + 1.0;
            col += sun_col() * fr * (min(pow(nh, min(e, 900.0)) * (min(e, 900.0) + 2.0) * 0.125, 8.0) * ndl * shadow_k(sun_vis(wp + n * 0.05, in.pos.xy)) * in.k.z);
        }
    }
    return vec4<f32>(fogged(col, dist, d), 1.0);
}
