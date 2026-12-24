// Buildings from outside (facades.rs). After city.wgsl. A building is a few boxes, some of them drawn together towards the top; what is on their walls is
// worked out here by the pixel: bays and storeys, windows that lie as deep as the wall is thick, a painted room behind each of them, and a light in it
// if somebody is at home. facades.rs has the same rules (`bays`, `opening`, `slot`): the rooms one walks into have their windows where these are.
struct House {
    at: vec4<f32>,           // its middle, on the ground; the way of its front
    half: vec4<f32>,         // half as long, half as deep, how high a storey is, how many there are
    win: vec4<f32>,          // how wide a bay is, how much of it is window, the sill and the head of a window over the floor
    more: vec4<f32>,         // wall beside the first bay, how deep a window lies, how many bays a room has, how far lit a shop is
    col: vec4<u32>,          // wall, trim, frames, roof: colour as a square root | what it is made of
    id: vec4<u32>,           // key; where its storeys begin; kinds (see below); how it is built, year
}
@group(0) @binding(340) var<storage, read> houses: array<House>;
@group(0) @binding(341) var<storage, read> floors: array<u32>;      // the first home or business of a storey << 8 | how many
@group(0) @binding(342) var<storage, read> lights: array<u32>;      // four to a word: how much of it is lit, 0 .. 127; + 128: a screen flickers
// id.z: 4 bits each: window, ground floor, surround, glass, balconies, wall pattern
const W_PUNCHED: u32 = 0u;
const W_RIBBON: u32 = 1u;
const W_CURTAIN: u32 = 2u;
const W_GRID: u32 = 3u;
const W_ARCHED: u32 = 4u;
const W_DECK: u32 = 5u;
const W_NONE: u32 = 6u;
const L_SAME: u32 = 0u;
const L_SHOPS: u32 = 1u;
const L_LOBBY: u32 = 2u;
const L_DOOR: u32 = 3u;
const L_GATES: u32 = 4u;
// what a piece is
const P_WALLS: u32 = 0u;
const P_PLAIN: u32 = 1u;
const P_ROOF: u32 = 2u;
const P_SIGN: u32 = 3u;
const P_RAIL: u32 = 4u;
const P_CLOTH: u32 = 5u;
const P_BAY: u32 = 6u;       // all of it window, with a frame: dormers, bay windows
const P_SAW: u32 = 7u;       // a roof with one steep side of glass
const P_CLOCK: u32 = 8u;
const P_PANE: u32 = 9u;       // a roof of glass

struct FIn { @location(0) lo: vec3<f32>, @location(1) tag: u32, @location(2) hi: vec3<f32>, @location(3) inset: vec4<f32>, @location(4) what: vec2<u32> }
struct FV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) q: vec4<f32>,                                    // in the building; w: sunlight past the hills
    @location(2) @interpolate(flat) n: vec3<f32>,
    @location(3) @interpolate(flat) tag: vec4<u32>,               // the piece, its face, what it is made of
    @location(4) @interpolate(flat) lo: vec3<f32>,
    @location(5) @interpolate(flat) hi: vec3<f32>,
}
// the four corners of each face, x | y << 1 | z << 2, to the left round
fn corner_of(f: u32, c: u32) -> vec3<f32> {
    var t = array<vec4<u32>, 6>(vec4<u32>(4u, 5u, 7u, 6u), vec4<u32>(1u, 0u, 2u, 3u), vec4<u32>(5u, 1u, 3u, 7u), vec4<u32>(0u, 4u, 6u, 2u), vec4<u32>(6u, 7u, 3u, 2u), vec4<u32>(0u, 1u, 5u, 4u));
    let k = t[f][c];
    return vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32((k >> 2u) & 1u));
}
fn piece_point(v: FIn, c: vec3<f32>) -> vec3<f32> {
    let size = v.hi - v.lo;
    var q = v.lo + size * c;
    if (c.y > 0.5) {
        q.x += select(v.inset.x, -v.inset.y, c.x > 0.5) * size.x;
        q.z += select(v.inset.z, -v.inset.w, c.z > 0.5) * size.z;
    }
    return q;
}
fn placed(h: House, q: vec3<f32>) -> vec3<f32> { return h.at.xyz + turned(q, vec2<f32>(cos(h.at.w), sin(h.at.w))); }
@vertex
fn vs_facade(v: FIn, @builtin(vertex_index) vi: u32) -> FV {
    let h = houses[v.tag & 0xfffffu];
    let f = vi / 4u;
    var o: FV;
    let q = piece_point(v, corner_of(f, vi % 4u));
    let a = piece_point(v, corner_of(f, 0u));
    let b = piece_point(v, corner_of(f, 1u));
    let c = piece_point(v, corner_of(f, 2u));
    let e = piece_point(v, corner_of(f, 3u));
    // (a face may have come down to a line at the top)
    o.n = normalize(cross(b - a, e - a) + cross(c - b, e - b) + vec3<f32>(0.0, 1.0e-9, 0.0));
    let p = placed(h, q);
    o.rel = town_rel(p);
    o.pos = to_clip(o.rel);
    o.q = vec4<f32>(q, hills_at(town_rel(placed(h, vec3<f32>(q.x, q.y, q.z) + o.n))));
    o.tag = vec4<u32>(v.tag, f, v.what);
    o.lo = v.lo;
    o.hi = v.hi;
    return o;
}
struct FS { @builtin(position) pos: vec4<f32>, @location(0) q: vec3<f32>, @location(1) @interpolate(flat) tag: vec2<u32> }
@vertex
fn vs_facade_casc(v: FIn, @builtin(vertex_index) vi: u32) -> FS {
    let q = piece_point(v, corner_of(vi / 4u, vi % 4u));
    return FS(g.sm[town_casc.x] * vec4<f32>(g.cam_pos.xyz + town_rel(placed(houses[v.tag & 0xfffffu], q)), 1.0), q, vec2<u32>(v.tag, vi / 4u));
}
@vertex
fn vs_facade_sun(v: FIn, @builtin(vertex_index) vi: u32) -> FS {
    let q = piece_point(v, corner_of(vi / 4u, vi % 4u));
    var c = town_sun * vec4<f32>(town_rel(placed(houses[v.tag & 0xfffffu], q)), 1.0);
    c.z = max(c.z, 0.0);
    return FS(c, q, vec2<u32>(v.tag, vi / 4u));
}

// ---- the rules of a wall. facades.rs has the same
fn mix32(a: u32, b: u32) -> u32 { return hash_u(a ^ (b * 0x9e3779b9u)); }
fn share(h: u32) -> f32 { return f32(h >> 8u) * (1.0 / 16777216.0); }
fn kind_of(h: House, k: u32) -> u32 { return (h.id.z >> (4u * k)) & 15u; }
// which home or business of a storey is behind a place of the outer wall: half of them have the front, the others the back
fn slot_at(h: House, q: vec3<f32>, many: u32) -> u32 {
    let front = (many + 1u) / 2u;
    let t = clamp((q.x + h.half.x) / (2.0 * h.half.x), 0.0, 0.9999);
    if (many < 2u || q.z > 0.0) { return u32(t * f32(front)); }
    return front + u32(t * f32(many - front));
}
struct Hole { half: f32, lo: f32, hi: f32, kind: u32 }             // of a bay: half as wide, from, to, over the floor
const H_NONE: u32 = 0u;
const H_WINDOW: u32 = 1u;
const H_SHOP: u32 = 2u;
const H_DOOR: u32 = 3u;
const H_GATE: u32 = 4u;
const H_DECK: u32 = 5u;
const H_SMALL: u32 = 6u;
const H_BALCONY: u32 = 7u;
const H_LOBBY: u32 = 8u;
fn hole(h: House, face: u32, i: u32, n: u32, j: u32, wide: f32) -> Hole {
    let w = kind_of(h, 0u);
    let low = kind_of(h, 1u);
    let high = h.half.z;
    let key = h.id.x;
    if (j == 0u && low != L_SAME) {
        let door = face == 0u && i == n / 2u;
        if (low == L_SHOPS && face == 0u) {
            if (door) { return Hole(min(wide * 0.5 - 0.35, 0.75), 0.0, 2.35, H_DOOR); }
            return Hole(wide * 0.5 - 0.16, 0.38, high - 0.62, H_SHOP);
        }
        if (low == L_LOBBY && face == 0u) {
            if (door) { return Hole(wide * 0.5 - 0.05, 0.0, high - 0.5, H_LOBBY); }
            return Hole(wide * 0.5 - 0.05, 0.12, high - 0.5, H_LOBBY);
        }
        if (low == L_GATES && face == 0u) {
            if (door) { return Hole(0.55, 0.0, 2.15, H_DOOR); }
            return Hole(min(wide * 0.5 - 0.5, 2.1), 0.0, min(high - 0.8, 4.4), H_GATE);
        }
        if (door) { return Hole(min(wide * 0.5 - 0.2, 0.62), 0.0, 2.25, H_DOOR); }
        // (the ground floor of a shop has little to look in at from behind)
        if (low == L_SHOPS || low == L_GATES) { return Hole(0.45, 1.7, 2.35, select(H_NONE, H_SMALL, share(mix32(key, 77u + i + face * 31u)) < 0.4)); }
    }
    if (w == W_NONE) { return Hole(0.0, 0.0, 0.0, H_NONE); }
    if (w == W_DECK) { return Hole(wide * 0.5 - 0.14, 1.05, high - 0.36, H_DECK); }
    if (w == W_CURTAIN || w == W_RIBBON) { return Hole(wide * 0.5, h.win.z, h.win.w, H_WINDOW); }
    // a column of balconies: a door in the wall
    let bal = kind_of(h, 4u);
    if (bal != 0u && face < 2u && j > 0u && has_balcony(bal, i, n)) { return Hole(min(wide * 0.5 - 0.25, max(wide * h.win.y * 0.5, 0.95)), 0.06, h.win.w, H_BALCONY); }
    // baths and stairs have small windows, one above the other; not in front
    if (w == W_PUNCHED && face != 0u && h.win.z > 0.3 && share(mix32(key, 131u + i + face * 57u)) < 0.22) { return Hole(0.32, 1.35, h.win.w, H_SMALL); }
    return Hole(wide * h.win.y * 0.5, h.win.z, h.win.w, H_WINDOW);
}
fn has_balcony(kind: u32, i: u32, n: u32) -> bool {
    if (kind == 1u) { return i % 2u == 1u; }
    if (kind == 2u) { return i % 4u == 1u || i % 4u == 2u; }
    return kind == 3u;
}

fn tint(c: u32) -> vec3<f32> { let v = unpack4x8unorm(c).rgb; return v * v; }
fn made_of(c: u32) -> u32 { return c >> 24u; }
fn right_of(f: u32) -> vec3<f32> { return select(vec3<f32>(0.0, 0.0, select(1.0, -1.0, f == 2u)), vec3<f32>(select(-1.0, 1.0, f == 0u), 0.0, 0.0), f < 2u); }

// how much light there is in a home or business, and whether a screen flickers in it
fn lit(h: House, j: u32, q: vec3<f32>) -> vec3<f32> {
    let f = floors[h.id.y + min(j, u32(h.half.w) - 1u)];
    let k = (f >> 8u) + slot_at(h, q, f & 255u);
    let v = (lights[k / 4u] >> (8u * (k % 4u))) & 255u;
    return vec3<f32>(f32(v & 127u) * (1.0 / 127.0), f32(v >> 7u), f32(k));
}
// ---- a room as it is seen through a window: walls, floor, ceiling, some furniture, all of it made up from the number of the room
// at: from the left wall of the room and its floor; r: the way of the look, z into the room; size: how wide, high and deep. x: what light there is
fn room(h: House, id: u32, at: vec2<f32>, r: vec3<f32>, size: vec3<f32>, kind: u32, light: f32, tv: f32, px: f32) -> vec3<f32> {
    let day = g.amb_sky.rgb * 0.9 + sun_col() * (max(g.sun.y, 0.0) * 0.25);
    let a = vec3<f32>(share(mix32(id, 1u)), share(mix32(id, 2u)), share(mix32(id, 3u)));
    let shop = kind == H_SHOP;
    let deck = kind == H_DECK;
    let t3 = vec3<f32>((select(0.0, size.x, r.x > 0.0) - at.x) / (r.x + select(-1.0e-4, 1.0e-4, r.x > 0.0)), (select(0.0, size.y, r.y > 0.0) - at.y) / (r.y + select(-1.0e-4, 1.0e-4, r.y > 0.0)), size.z / max(r.z, 1.0e-3));
    let t = min(t3.x, min(t3.y, t3.z));
    var p = vec3<f32>(at, 0.0) + r * t;
    // colours: walls pale, sometimes a strong one; floors of wood or carpet
    var wall = mix(vec3<f32>(0.55, 0.52, 0.46), vec3<f32>(0.50 + 0.2 * a.x, 0.46 + 0.16 * a.y, 0.36 + 0.24 * a.z), 0.6);
    if (a.z > 0.86) { wall = vec3<f32>(0.12 + 0.3 * a.x, 0.14 + 0.2 * a.y, 0.24); }
    var floor_ = mix(vec3<f32>(0.24, 0.14, 0.075), vec3<f32>(0.30, 0.28, 0.25), step(0.55, a.y));
    if (shop) { wall = mix(wall, vec3<f32>(0.62, 0.61, 0.58), 0.5); floor_ = vec3<f32>(0.42, 0.40, 0.37); }
    if (deck) { wall = vec3<f32>(0.26, 0.255, 0.245); floor_ = vec3<f32>(0.17, 0.168, 0.165); }
    var c = wall;
    var up = 0.0;
    if (t == t3.y) {
        c = select(floor_, vec3<f32>(0.66, 0.65, 0.62), r.y > 0.0);
        if (deck && r.y > 0.0) { c = wall * 0.9; }
        up = select(1.0, -1.0, r.y > 0.0);
    } else if (t == t3.z) {
        // the wall at the back: a door, a picture, shelves
        let x = p.x - size.x * (0.2 + 0.6 * a.x);
        if (shop) {
            // goods in rows
            let row = floor(p.y / 0.42);
            let cell = floor(p.x / 0.16 + row * 7.3);
            let one = dice(vec2<f32>(cell, row + f32(id & 255u)));
            let good = vec3<f32>(one, fract(one * 7.0), fract(one * 31.0)) * 0.55 + 0.08;
            let on = step(p.y, 2.2) * step(fract(p.y / 0.42), 0.45 + 0.4 * fract(one * 13.0));
            c = mix(wall * 0.45, good, on * clamp(1.6 - px * 6.0, 0.35, 1.0));
        } else if (!deck) {
            if (abs(x) < 0.43 && p.y < 2.05) { c = mix(vec3<f32>(0.50, 0.48, 0.44), vec3<f32>(0.22, 0.12, 0.06), step(0.6, a.z)); }
            let y = p.x - size.x * fract(a.x * 5.0 + 0.45);
            if (abs(y) < 0.35 + 0.3 * a.y && abs(p.y - 1.55) < 0.32) { c = vec3<f32>(a.y, a.z, a.x) * 0.5 + 0.05; }
        }
    } else if (!deck && !shop && fract(a.x * 9.0) > 0.6 && p.y < 2.1 && p.z > 0.8 && p.z < 2.6) {
        // a cupboard against the side
        c = vec3<f32>(0.26, 0.17, 0.10) * (0.7 + 0.5 * a.y);
    }
    var z = p.z;
    // what stands in it, as if cut out of card, in two rows
    for (var k = 0u; k < 2u; k++) {
        let far = size.z * select(0.62, 0.26, k == 1u);
        let s = far / max(r.z, 1.0e-3);
        if (s > t) { continue; }
        let q = at + r.xy * s;
        let e = vec3<f32>(share(mix32(id, 11u + k)), share(mix32(id, 21u + k)), share(mix32(id, 31u + k)));
        var high = 0.0;
        var tone = vec3<f32>(0.10 + 0.4 * e.x, 0.10 + 0.32 * e.y, 0.10 + 0.3 * e.z);
        if (deck) {
            // the cars nearest to the wall
            let lane = q.x - 2.6 * round(q.x / 2.6);
            let car = dice(vec2<f32>(round(q.x / 2.6), f32(id & 1023u) + f32(k)));
            high = select(0.0, 1.05 + 0.42 * smoothstep(0.86, 0.62, abs(lane)), abs(lane) < 0.88 && car < 0.75);
            tone = vec3<f32>(0.04 + 0.5 * fract(car * 17.0)) * mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.3, 0.25), step(0.7, fract(car * 5.0)));
        } else if (shop) {
            // stands with goods on them; in the first row what is shown in the window
            let w = select(1.9, 1.3, k == 1u);
            let x = q.x - w * (floor(q.x / w) + 0.5);
            let one = dice(vec2<f32>(floor(q.x / w), f32(id & 511u) + f32(k) * 7.0));
            high = select(0.0, 0.55 + 0.75 * one + 0.18 * step(0.5, fract(q.x * 3.1 + one)), abs(x) < w * 0.36);
            tone = vec3<f32>(0.15 + 0.6 * one, 0.15 + 0.5 * fract(one * 9.0), 0.15 + 0.5 * fract(one * 23.0));
        } else {
            let mid = size.x * (0.2 + 0.6 * e.x);
            let w = 0.5 + 0.6 * e.y;
            high = select(0.0, 0.62 + 0.25 * step(0.35, abs(q.x - mid) / w), abs(q.x - mid) < w);
            // a lamp on a stand, or a plant
            let x = q.x - size.x * fract(e.x * 3.7 + 0.31);
            if (abs(x) < 0.03 || (abs(x) < 0.17 && q.y > 1.25)) { high = max(high, 1.62); if (q.y > 1.25) { tone = select(vec3<f32>(0.06, 0.11, 0.035), vec3<f32>(0.75, 0.62, 0.42), e.z > 0.5); } }
        }
        if (q.y < high && q.y > 0.0) { c = tone; z = far; p = vec3<f32>(q, far); up = 0.0; }
    }
    // daylight comes in at the window and fades towards the back; at night there is a lamp under the ceiling or beside the sofa
    let from_window = 0.34 * exp(-z * 0.42) + 0.022 + 0.10 * max(up, 0.0) * exp(-z * 0.6);
    var o = c * day * from_window;
    if (light > 0.0) {
        let warm = mix(vec3<f32>(1.0, 0.62, 0.30), vec3<f32>(1.0, 0.86, 0.68), select(a.y, 1.0, shop || deck || h.id.w >> 16u < 2u));
        let lamp = vec3<f32>(size.x * (0.3 + 0.4 * a.z), size.y - 0.35, size.z * 0.5);
        let d2 = dot(p - lamp, p - lamp);
        o += c * warm * (light * (0.40 + 1.7 / (1.0 + d2 * 0.55)) / g.amb_sky.w);
    }
    if (tv > 0.0) {
        let tm = g.cam_pos.w;
        o += c * vec3<f32>(0.35, 0.55, 1.0) * (0.55 * (0.6 + 0.4 * vnoise(vec2<f32>(tm * 2.3, f32(id & 255u)))) / g.amb_sky.w);
    }
    return o;
}
// ---- glass, and what one sees in it and through it. g2: the place on the pane, from the middle of the bay and the floor
struct Look { p: vec3<f32>, n: vec3<f32>, d: vec3<f32>, r: vec3<f32>, px: f32, sun: f32 }     // place, out of the wall, the way of the look: in the world and in the wall; how much sun
fn pane(h: House, l: Look, g2: vec2<f32>, face: u32, i: u32, n: u32, j: u32, wide: f32, o: Hole, q: vec3<f32>) -> vec3<f32> {
    let key = h.id.x;
    let night = lit_up();
    let s = lit(h, j, q);
    let one = mix32(key ^ (j * 0x1f123bb5u), i + face * 64u);
    // several bays may share one room
    let many = u32(clamp(h.more.z, 1.0, 8.0));
    let first = (i / many) * many;
    let bays = min(first + many, n) - first;
    let id = mix32(key ^ (j * 0x2545f491u), first + face * 64u);
    let size = vec3<f32>(f32(bays) * wide, h.half.z - 0.32, select(3.2 + 2.2 * share(mix32(id, 5u)), select(7.0, 15.0, o.kind == H_DECK), o.kind == H_SHOP || o.kind == H_LOBBY || o.kind == H_DECK));
    let at = vec2<f32>((f32(i - first) + 0.5) * wide + g2.x, clamp(g2.y, 0.01, size.y - 0.01));
    var share_ = s.x;
    let is_home = o.kind == H_WINDOW || o.kind == H_BALCONY || o.kind == H_SMALL;
    var light = 0.0;
    if (is_home) { light = step(share(mix32(id, 9u)), share_) * (0.5 + 0.6 * share(mix32(id, 8u))); } else { light = max(share_, 0.10) * h.more.w; }
    if (o.kind == H_DECK) { light = 0.35 * night; }
    light *= max(night, select(0.0, 0.30, !is_home));
    let tv = s.y * step(0.6, share(mix32(id, 10u))) * night * select(0.0, 1.0, is_home);
    let near = clamp(1.7 - l.px * 5.0, 0.0, 1.0);                    // farther off the furniture would only flicker
    let day = g.amb_sky.rgb * 0.9 + sun_col() * (max(g.sun.y, 0.0) * 0.25);
    let warm = mix(vec3<f32>(1.0, 0.68, 0.36), vec3<f32>(1.0, 0.84, 0.64), share(mix32(id, 2u)));
    var inside_ = vec3<f32>(0.42, 0.38, 0.32) * day * 0.07 + vec3<f32>(0.42, 0.38, 0.32) * warm * (light * 1.05 / g.amb_sky.w) + vec3<f32>(0.10, 0.16, 0.30) * (tv * 0.5 / g.amb_sky.w);
    if (near > 0.0) { inside_ = mix(inside_, room(h, id, at, l.r, size, o.kind, light, tv, l.px), near); }
    // curtains and blinds hang behind the pane
    if (is_home && kind_of(h, 0u) != W_DECK) {
        let c = vec3<f32>(share(mix32(one, 41u)), share(mix32(one, 42u)), share(mix32(id, 43u)));
        let home = h.id.w >> 16u >= 2u;
        var cloth = 0.0;
        var tone = mix(vec3<f32>(0.62, 0.60, 0.55), vec3<f32>(0.55, 0.40 + 0.2 * c.z, 0.28 + 0.3 * c.x), step(0.55, c.z));
        if (o.kind == H_SMALL) {
            // frosted
            cloth = 0.85;
            tone = vec3<f32>(0.55, 0.58, 0.58);
        } else if (home) {
            let open_ = select(0.72 + 0.28 * c.x, 0.05 + 0.6 * c.x, c.y < 0.16 + 0.34 * night);
            let edge = o.half * open_;
            cloth = clamp((abs(g2.x) - edge) / max(l.px, 0.01) + 0.5, 0.0, 1.0) * step(0.2, c.x + 0.4 * c.y);
            tone *= 0.72 + 0.28 * sin(g2.x * 46.0 + c.x * 9.0) * clamp(1.4 - l.px * 30.0, 0.0, 1.0);
        } else {
            let down = (o.hi - o.lo) * select(0.0, 0.15 + 0.8 * c.x, c.y < 0.35);
            cloth = clamp((g2.y - (o.hi - down)) / max(l.px, 0.01) + 0.5, 0.0, 1.0);
            tone = vec3<f32>(0.55, 0.55, 0.53) * (1.0 - 0.35 * dashes(g2.y, 0.06, 0.02, l.px));
        }
        let through = tone * (day * 0.16 + sun_col() * (l.sun * 0.12) + warm * (light * 0.75 / g.amb_sky.w));
        inside_ = mix(inside_, through, cloth);
    }
    // each pane hangs a little otherwise: that is what tells real glass from a mirror
    let lean = (vec2<f32>(share(mix32(one, 51u)), share(mix32(one, 52u))) - 0.5) * select(0.012, 0.030, kind_of(h, 0u) == W_PUNCHED);
    let side = vec3<f32>(-l.n.z, 0.0, l.n.x);
    let nn = normalize(l.n + side * lean.x + vec3<f32>(0.0, lean.y, 0.0));
    let c = max(-dot(nn, l.d), 0.02);
    let coat = kind_of(h, 3u);
    var f0 = vec3<f32>(0.08);
    var clear = vec3<f32>(0.86);
    if (coat == 1u) { f0 = vec3<f32>(0.17, 0.21, 0.25); clear = vec3<f32>(0.42, 0.50, 0.54); }
    if (coat == 2u) { f0 = vec3<f32>(0.16, 0.22, 0.19); clear = vec3<f32>(0.40, 0.52, 0.46); }
    if (coat == 3u) { f0 = vec3<f32>(0.26, 0.20, 0.13); clear = vec3<f32>(0.42, 0.34, 0.24); }
    if (coat == 4u) { f0 = vec3<f32>(0.24, 0.25, 0.26); clear = vec3<f32>(0.34, 0.35, 0.36); }
    let fr = f0 + (1.0 - f0) * pow(1.0 - c, 5.0);
    let open_ = open_sky(l.p + l.n * 1.5).x;
    let r = reflect(l.d, nn);
    var col = inside_ * clear * (1.0 - fr) + mirrored(l.p, r, open_) * fr;
    // the sun itself, dazzling
    col += sun_col() * fr * (l.sun * 60.0 * pow(max(dot(r, g.sun.xyz), 0.0), 900.0));
    return col;
}

// ---- walls
struct Wall { alb: vec3<f32>, slope: vec2<f32>, rough: f32, ao: f32 }
fn masonry(c: u32, at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, key: u32) -> Wall {
    let m = made_of(c);
    let s = stuff(m, at + vec2<f32>(share(mix32(key, 61u)), share(mix32(key, 62u))) * 7.0, dx, dy);
    let wide = vnoise(at * vec2<f32>(0.23, 0.16) + share(mix32(key, 63u)) * 50.0) * 0.6 + vnoise(at * vec2<f32>(0.9, 0.5) + 9.0) * 0.4;
    return Wall(tint(c) * s.tone * (0.84 + 0.30 * wide), s.slope, s.rough, s.ao);
}
fn walls(in: FV, h: House, face: u32, d: vec3<f32>, dist: f32) -> vec3<f32> {
    let key = h.id.x;
    let q = in.q.xyz;
    let right = right_of(face);
    let cs = vec2<f32>(cos(h.at.w), sin(h.at.w));
    let wide = select(in.hi.z - in.lo.z, in.hi.x - in.lo.x, face < 2u);
    var u = q.x - in.lo.x;
    if (face == 1u) { u = in.hi.x - q.x; } else if (face == 2u) { u = in.hi.z - q.z; } else if (face == 3u) { u = q.z - in.lo.z; }
    let y = q.y;
    let at = vec2<f32>(u, y);
    let dx = vec2<f32>(dot(dpdx(q), right), dpdx(y));
    let dy = vec2<f32>(dot(dpdy(q), right), dpdy(y));
    let px = max(vec2<f32>(length(vec2<f32>(dx.x, dy.x)), length(vec2<f32>(dx.y, dy.y))), vec2<f32>(1.0e-4));
    let high = h.half.z;
    let p = placed(h, q);
    let nw = turned(in.n, cs);
    let rw = turned(right, cs);
    let look = vec3<f32>(dot(d, rw), d.y, max(-dot(d, nw), 0.02));
    let blind = ((in.tag.x >> 28u) >> face & 1u) != 0u;
    let w = kind_of(h, 0u);
    let pattern = kind_of(h, 5u);
    var wall_c = select(h.col.x, in.tag.z, in.tag.z != 0u);
    // which bay, which storey
    let m = h.more.x;
    let n = max(floor((wide - 2.0 * m) / h.win.x + 0.5), 1.0);
    let bay = (wide - 2.0 * m) / n;
    let t = (u - m) / bay;
    let fi = clamp(floor(t), 0.0, n - 1.0);
    let lx = (t - fi - 0.5) * bay;
    let fj = floor(y / high);
    let ly = y - fj * high;
    let none = blind || y < 0.0 || fj >= h.half.w || t < 0.0 || t > n || (in.tag.w & 1u) != 0u;
    var o = Hole(0.0, 0.0, 0.0, H_NONE);
    let i = u32(fi);
    let j = u32(max(fj, 0.0));
    if (!none) { o = hole(h, face, i, u32(n), j, bay); }

    // ---- the wall itself
    if (j == 0u && kind_of(h, 1u) == L_SHOPS && face == 0u && !blind) { wall_c = h.col.y; }
    let ms = masonry(wall_c, at, dx, dy, key);
    var alb = ms.alb;
    var slope = ms.slope;
    var ao = ms.ao;
    let trim = tint(h.col.y);
    if (pattern == 1u) {
        // panels as high as a storey and as wide as a bay, with a joint round each
        let joint = max(dashes(t - 0.5, 1.0, 0.022 / bay, px.x / bay), dashes(y / high - 0.5, 1.0, 0.022 / high, px.y / high));
        let one = share(mix32(key ^ u32(fj + 9.0) * 977u, i + face * 64u));
        alb *= (0.93 + 0.14 * one) * (1.0 - 0.55 * joint);
    } else if (pattern == 2u) {
        // sheets of metal or stone, half as high
        let joint = max(dashes(u, 1.25, 0.014, px.x), dashes(y, high * 0.5, 0.014, px.y));
        alb *= (0.94 + 0.10 * dice(vec2<f32>(u / 1.25, y / (high * 0.5)))) * (1.0 - 0.6 * joint);
    } else if (pattern == 3u) {
        // a band of pale stone at every floor, stones at the corners
        let band = inside_of(ly, -0.01, 0.24, px.y) * step(0.5, fj);
        let quoin = step(min(u, wide - u), select(0.32, 0.5, fract(y / 0.6) < 0.5)) * clamp(1.5 - px.x * 4.0, 0.0, 1.0);
        alb = mix(alb, trim * (0.88 + 0.2 * vnoise(at * 1.7)), max(band, quoin));
        ao *= 1.0 - 0.45 * inside_of(ly, high - 0.10, high, px.y) * step(fj, h.half.w - 1.5);
    } else if (pattern == 4u && o.kind != H_NONE) {
        // coloured panels between the windows of a row
        let row = inside_of(ly, h.win.z, h.win.w, px.y) * (1.0 - inside_of(abs(t - round(t)) * bay, 0.0, 0.12, px.x));
        alb = mix(alb, trim, row * step(0.5, fj + f32(kind_of(h, 1u) == L_SAME)));
    }
    // the foot of a wall: a plinth, splashed
    if (made_of(h.col.x) != 7u) {
        let plinth = inside_of(y, -5.0, 0.42, px.y) * f32(pattern == 3u || pattern == 0u) * f32(in.lo.y < 1.0 && o.kind != H_SHOP);
        alb = mix(alb, trim * 0.62, plinth * 0.8);
        alb *= 1.0 - 0.30 * (1.0 - smoothstep(0.0, 1.1, y + 0.5 * vnoise(vec2<f32>(u * 1.3, 3.0)))) * step(in.lo.y, 1.0);
    }
    // rain runs down from sills and from the edge of the roof
    let run = vnoise(vec2<f32>(u * 2.6, y * 0.22 + share(key) * 40.0));
    let sills = select(0.0, smoothstep(o.lo, o.lo - 1.5, ly) * step(ly, o.lo) * smoothstep(o.half + 0.18, o.half - 0.05, abs(lx)), o.kind == H_WINDOW && o.half < bay * 0.45);
    alb *= 1.0 - 0.22 * smoothstep(0.42, 0.75, run) * (0.35 + 0.65 * smoothstep(6.0, 0.0, in.hi.y - y)) - 0.12 * sills * run;
    ao *= 1.0 - 0.35 * inside_of(in.hi.y - y, 0.0, 0.30, max(px.y, 0.2)) * f32(pattern == 3u);

    // ---- what is round a window
    let round_ = kind_of(h, 2u);
    let framed = o.kind == H_WINDOW || o.kind == H_BALCONY || o.kind == H_SMALL || (o.kind == H_DOOR && kind_of(h, 1u) != L_SHOPS);
    var rough = ms.rough;
    if (framed && round_ != 0u && w != W_CURTAIN && w != W_RIBBON) {
        let e = select(0.15, 0.10, round_ == 2u);
        let ox = abs(lx) - o.half;
        let head = inside_of(ly, o.hi, o.hi + select(0.22, 0.26, round_ == 2u), px.y) * inside_of(ox, -9.0, select(e, 0.12, round_ == 2u), px.x);
        let sill = inside_of(ly, o.lo - 0.11, o.lo, px.y) * inside_of(ox, -9.0, 0.10, px.x);
        let jamb = inside_of(ox, 0.0, e, px.x) * inside_of(ly, o.lo, o.hi, px.y) * f32(round_ == 1u);
        var stone = max(max(head, jamb), sill);
        if (o.kind == H_DOOR) { stone = max(head, inside_of(ox, 0.0, e, px.x) * inside_of(ly, 0.0, o.hi, px.y)); }
        alb = mix(alb, trim * (0.86 + 0.24 * vnoise(at * 2.1)), stone);
        slope *= 1.0 - stone;
        // the shadow the sill throws
        ao *= 1.0 - 0.5 * inside_of(ly, o.lo - 0.22, o.lo - 0.11, max(px.y, 0.03)) * inside_of(ox, -9.0, 0.10, px.x) * step(0.3, o.lo);
    }
    // a balcony farther off than the pieces of it are drawn
    let far = smoothstep(300.0, 360.0, dist);
    if (o.kind == H_BALCONY && far > 0.0) {
        let rail = inside_of(ly, 0.0, 1.05, px.y) * inside_of(abs(lx), -9.0, bay * 0.5 - 0.1, px.x);
        alb = mix(alb, trim * 0.9, rail * far);
        o.lo = mix(o.lo, 1.05, far);
    }
    let nn = normalize(turned(right * slope.x, cs) + vec3<f32>(0.0, slope.y, 0.0) + nw * sqrt(max(1.0 - dot(slope, slope), 0.1)));
    var skin = plain(alb, nn, rough);
    skin.ao = ao;
    skin.coat = select(0.0, 0.35, made_of(wall_c) == 7u);

    // ---- the opening
    var on = inside_of(lx, -o.half, o.half, px.x) * inside_of(ly, o.lo, o.hi, px.y);
    if (o.kind == H_NONE) { on = 0.0; }
    if (w == W_ARCHED && o.kind == H_WINDOW && ly > o.hi - o.half) { on *= clamp((o.half - length(vec2<f32>(lx, ly - o.hi + o.half))) / max(px.x, px.y) + 0.5, 0.0, 1.0); }
    if (on <= 0.004) { return city_light(skin, in.rel, p, nw, in.q.w, in.pos.xy); }
    let deep = select(h.more.y, select(0.05, 0.45, o.kind == H_LOBBY || o.kind == H_SHOP || o.kind == H_DOOR), w == W_CURTAIN || j == 0u && kind_of(h, 1u) != L_SAME && o.kind != H_WINDOW);
    let s = deep / look.z;
    let g2 = vec2<f32>(lx, ly) + look.xy * s;
    var hole_col = vec3<f32>(0.0);
    let bar = max(px.x, px.y);
    let flat_ = clamp((bar - 0.12) / 0.2, 0.0, 1.0);                  // so far away that the depth of the wall is less than a pixel
    // (the ribbon runs on from bay to bay: only its ends have cheeks)
    let ends = select(o.half, o.half + 9.0, w == W_RIBBON || w == W_CURTAIN && o.kind == H_WINDOW);
    if (flat_ < 1.0 && (abs(g2.x) > ends || g2.y < o.lo || g2.y > o.hi)) {
        // the cheek of the wall
        let sx = select(1.0e6, (sign(look.x) * ends - lx) / look.x, abs(look.x) > 1.0e-4);
        let sy = select(1.0e6, (select(o.lo, o.hi, look.y > 0.0) - ly) / look.y, abs(look.y) > 1.0e-4);
        var c = plain(mix(tint(wall_c), trim, f32(round_ == 1u)) * 0.95, nw, 0.9);
        let into = clamp(min(sx, sy) * look.z / max(deep, 0.01), 0.0, 1.0);
        c.n = select(vec3<f32>(0.0, -sign(look.y), 0.0), rw * -sign(look.x), sx < sy);
        c.ao = mix(0.85, 0.5, into);
        // (the shadow maps are too coarse for it: whether the sun gets in there follows from its way)
        hole_col = city_light(c, in.rel, p, nw, in.q.w * 0.5, in.pos.xy);
    } else {
        // frames in front of the glass
        let gx = select(g2.x, lx, flat_ >= 1.0);
        let gy = select(g2.y, ly, flat_ >= 1.0);
        let tall = o.hi - o.lo;
        var f = 0.0;
        var thick = 0.055;
        if (w == W_CURTAIN && o.kind == H_WINDOW) {
            f = max(1.0 - inside_of(abs(gx), -9.0, bay * 0.5 - 0.03, px.x), max(inside_of(gy, o.lo, o.lo + 0.06, px.y), inside_of(gy, o.hi - 0.06, o.hi, px.y)));
        } else if (w == W_RIBBON && o.kind == H_WINDOW) {
            f = max(1.0 - inside_of(abs(gx), -9.0, bay * 0.5 - 0.035, px.x), max(inside_of(gy, o.lo, o.lo + 0.07, px.y), inside_of(gy, o.hi - 0.07, o.hi, px.y)));
        } else if (o.kind == H_GATE || o.kind == H_DECK) {
            f = 0.0;
        } else {
            thick = select(0.06, 0.085, o.kind == H_SHOP || o.kind == H_LOBBY);
            f = 1.0 - inside_of(gx, -o.half + thick, o.half - thick, px.x) * inside_of(gy, o.lo + thick, o.hi - thick, px.y);
            if (w == W_GRID) {
                f = max(f, max(dashes(gx, 0.52, 0.035, px.x), dashes(gy - o.lo, 0.62, 0.035, px.y)));
            } else if (o.kind != H_SMALL) {
                // two casements, and in old houses a bar across
                if (o.half > 0.42 && o.kind != H_SHOP && o.kind != H_LOBBY) { f = max(f, inside_of(gx, -0.045, 0.045, px.x)); }
                if (o.half > 1.3) { f = max(f, inside_of(abs(gx) - o.half * 0.5, -0.04, 0.04, px.x)); }
                if (h.id.w >> 16u >= 2u && (h.id.w & 0xffffu) < 1946u && o.kind == H_WINDOW) { f = max(f, inside_of(gy - o.lo - tall * 0.66, -0.035, 0.035, px.y)); }
                if (o.kind == H_SHOP || o.kind == H_LOBBY) { f = max(f, inside_of(gy, o.hi - 0.62, o.hi - 0.56, px.y)); }
            }
        }
        let sun_in = max(dot(nw, g.sun.xyz), 0.0) * in.q.w;
        var shade = 0.0;
        if (sun_in > 0.0) { shade = sun_in * shadow_k(sun_vis(world_of(in.rel) + nw * (0.05 + dist * 0.0006), in.pos.xy)); }
        var c = plain(tint(h.col.z), nw, 0.45);
        c.ao = 0.75;
        var solid = f;
        if (o.kind == H_GATE) {
            solid = 1.0;
            c = plain(tint(h.col.z) * (0.78 + 0.22 * sin(gy * 62.0) * clamp(1.5 - px.y * 25.0, 0.0, 1.0)) * (0.9 + 0.2 * share(mix32(key, i))), nw, 0.45);
            c.ao = 0.7;
        } else if (o.kind == H_DOOR && kind_of(h, 1u) != L_SHOPS) {
            // a door with two panels and a pane over it
            let panel = boxed(vec2<f32>(gx, gy - 0.62), vec2<f32>(o.half - 0.2, 0.42), bar) + boxed(vec2<f32>(gx, gy - 1.52), vec2<f32>(o.half - 0.2, 0.36), bar);
            let rim = panel - boxed(vec2<f32>(gx, gy - 0.62), vec2<f32>(o.half - 0.23, 0.39), bar) - boxed(vec2<f32>(gx, gy - 1.52), vec2<f32>(o.half - 0.23, 0.33), bar);
            c = plain(door_tone(key) * (1.0 - 0.45 * rim), nw, 0.35);
            c.coat = 0.5;
            let knob = clamp((0.035 - length(vec2<f32>(gx - o.half + 0.16, gy - 1.02))) / bar + 0.5, 0.0, 1.0);
            c.alb = mix(c.alb, vec3<f32>(0.5, 0.42, 0.25), knob);
            solid = select(1.0, f, gy > 2.02);
        } else if (w == W_CURTAIN && o.kind == H_WINDOW && kind_of(h, 5u) != 5u) {
            // the floor behind the glass has a panel before it
            let sp = max(inside_of(gy, -0.1, 0.62, px.y), inside_of(gy, high - 0.28, high + 0.1, px.y)) * (1.0 - f);
            if (sp > 0.02) {
                var dark = tint(h.col.x) * 0.5;
                c = plain(mix(dark, tint(h.col.z), f), nw, 0.1);
                c.coat = 1.0;
                solid = max(solid, sp);
            }
        }
        if (o.kind == H_DECK) {
            // rails, and the columns at every bay
            solid = 0.0;
        }
        var glass_c = vec3<f32>(0.0);
        if (solid < 0.996) {
            let l = Look(p, nw, d, look, bar, shade);
            glass_c = pane(h, l, vec2<f32>(gx, gy), face, i, u32(n), j, bay, o, q);
            if (o.kind == H_DECK) {
                let size = vec3<f32>(f32(u32(n)) * bay, high - 0.36, 15.0);
                glass_c = room(h, mix32(key ^ (j * 977u), face), vec2<f32>((fi + 0.5) * bay + gx, gy), look, size, H_DECK, 0.42 * lit_up(), 0.0, bar);
            }
            glass_c = fogged(glass_c, dist, d);
        }
        if (solid > 0.004) { hole_col = mix(glass_c, city_light(c, in.rel, p, nw, in.q.w * 0.9, in.pos.xy), solid); } else { hole_col = glass_c; }
    }
    if (on >= 0.996) { return hole_col; }
    return mix(city_light(skin, in.rel, p, nw, in.q.w, in.pos.xy), hole_col, on);
}
fn door_tone(key: u32) -> vec3<f32> {
    let k = mix32(key, 91u) % 7u;
    var t = array<vec3<f32>, 7>(vec3<f32>(0.14, 0.02, 0.018), vec3<f32>(0.015, 0.045, 0.030), vec3<f32>(0.018, 0.030, 0.085), vec3<f32>(0.02, 0.02, 0.022), vec3<f32>(0.17, 0.085, 0.035), vec3<f32>(0.42, 0.41, 0.38), vec3<f32>(0.10, 0.12, 0.13));
    return t[k];
}

@fragment
fn fs_facade(in: FV) -> @location(0) vec4<f32> { return vec4<f32>(piece(in), 1.0); }
// the same for pieces one can see through
@fragment
fn fs_facade_holes(in: FV) -> @location(0) vec4<f32> {
    if (rail_gap(in.q.xyz, in.tag.y, in.lo, in.hi, max(length(dpdx(in.q.xyz)), length(dpdy(in.q.xyz))))) { discard; }
    return vec4<f32>(piece(in), 1.0);
}
// bars a hand apart, a rail above and below
fn rail_gap(q: vec3<f32>, face: u32, lo: vec3<f32>, hi: vec3<f32>, px: f32) -> bool {
    if (face > 3u || face == 1u) { return true; }
    let u = select(q.z, q.x, face < 2u);
    let wide = 0.022 + px * 0.6;
    if (q.y > hi.y - 0.05 || q.y < lo.y + 0.12 && q.y > lo.y + 0.07) { return false; }
    let post = min(min(q.x - lo.x, hi.x - q.x), 99.0);
    if (face < 2u && post < 0.04) { return false; }
    return abs(fract(u / 0.115) - 0.5) * 0.115 > wide * 0.5;
}
fn piece(in: FV) -> vec3<f32> {
    let h = houses[in.tag.x & 0xfffffu];
    let kind = (in.tag.x >> 20u) & 255u;
    let face = in.tag.y;
    let q = in.q.xyz;
    let dist = max(length(in.rel), 1.0e-3);
    let d = in.rel / dist;
    let cs = vec2<f32>(cos(h.at.w), sin(h.at.w));
    let nw = normalize(turned(in.n, cs));
    let p = placed(h, q);
    if (kind == P_WALLS && face < 4u) { return walls(in, h, face, d, dist); }
    // a place on the face: to the right and up
    var right = vec3<f32>(1.0, 0.0, 0.0);
    if (face < 4u) { right = right_of(face); }
    let up = normalize(cross(in.n, right));
    let at = vec2<f32>(dot(q, right), dot(q, up));
    let dx = vec2<f32>(dot(dpdx(q), right), dot(dpdx(q), up));
    let dy = vec2<f32>(dot(dpdy(q), right), dot(dpdy(q), up));
    let px = max(max(length(dx), length(dy)), 1.0e-4);
    var c = select(in.tag.z, h.col.w, kind == P_WALLS);
    if (kind == P_ROOF && face < 4u && in.n.y < 0.05 && in.tag.w == 0u) { c = h.col.x; }     // the wall under two slopes
    if (kind == P_CLOCK) {
        // a dial: it shows the hour of the day
        let mid = (in.lo + in.hi) * 0.5;
        let e = vec2<f32>(dot(q - mid, right), q.y - mid.y) / (0.5 * (in.hi.y - in.lo.y));
        let r = length(e);
        var s = plain(vec3<f32>(0.62, 0.60, 0.54), nw, 0.4);
        let hour = town_hour();
        let a = atan2(e.x, e.y);
        let ink = max(inside_of(r, 0.78, 0.92, px) * dashes(a, 0.5235988, 0.07, px), max(hand(e, hour * 0.5235988, 0.52, 0.055), hand(e, hour * 6.2831853, 0.78, 0.035)));
        s.alb = mix(s.alb, vec3<f32>(0.02), ink);
        s.alb = mix(s.alb, tint(h.col.y) * 0.7, inside_of(r, 0.96, 9.0, px));
        s.glow = vec3<f32>(0.9, 0.78, 0.5) * (lit_up() * 0.9 * (1.0 - ink) * step(r, 0.96));
        return city_light(s, in.rel, p, nw, in.q.w, in.pos.xy);
    }
    let m = masonry(c, select(at, at.yx, (in.tag.w & 1u) != 0u && kind == P_PLAIN), dx, dy, h.id.x);
    var s = plain(m.alb, nw, m.rough);
    s.ao = m.ao;
    if (abs(m.slope.x) + abs(m.slope.y) > 0.0) { s.n = normalize(turned(right, cs) * m.slope.x + turned(up, cs) * m.slope.y + nw * sqrt(max(1.0 - dot(m.slope, m.slope), 0.1))); }
    s.coat = select(0.0, 0.4, made_of(c) == 7u);
    if (kind == P_PANE && face != 5u || kind == P_SAW && face < 2u && abs(in.n.z) > 0.9) {
        // glass between bars: the steep side of a shed roof, the roof of a hall
        let f = max(dashes(at.x, 0.8, 0.05, px), dashes(at.y, 1.1, 0.05, px));
        let fr = 0.08 + 0.9 * pow(1.0 - max(-dot(d, nw), 0.02), 5.0);
        let glass = mirrored(p, reflect(d, nw), 0.9) * fr + vec3<f32>(0.10, 0.11, 0.11) * (g.amb_sky.rgb + sun_col() * (max(g.sun.y, 0.0) * 0.3)) + vec3<f32>(1.0, 0.85, 0.6) * (lit_up() * 0.40 * lit(h, 0u, q).x / g.amb_sky.w);
        return mix(fogged(glass, dist, d), city_light(plain(vec3<f32>(0.12), nw, 0.6), in.rel, p, nw, in.q.w, in.pos.xy), f);
    }
    if (kind == P_ROOF || kind == P_SAW || kind == P_WALLS) {
        // moss, dust and what the rain leaves
        let n = vnoise(at * 0.35 + share(h.id.x) * 30.0) * 0.6 + vnoise(at * 1.9) * 0.4;
        s.alb *= 0.72 + 0.5 * n;
        if (kind == P_WALLS) {
            let pool = smoothstep(0.62, 0.72, vnoise(at * 0.16 + 5.0 + share(h.id.x) * 9.0));
            s.alb *= 1.0 - 0.35 * pool;
            s.rough = mix(s.rough, 0.35, pool * 0.5);
        }
    }
    if (kind == P_CLOTH) {
        // striped, and the light comes through
        let stripe = step(0.5, fract(at.x / 0.5));
        s.alb = mix(tint(in.tag.z), vec3<f32>(0.58, 0.56, 0.50), stripe * f32((in.tag.w >> 1u) & 1u));
        s.ao = 0.9;
        if (in.n.y < 0.0) { s.alb *= 0.6; s.glow = s.alb * (0.5 * lit_up()); }
    }
    if (kind == P_BAY && face < 4u) {
        // every storey of it one wide window
        let high = select(h.half.z, in.hi.y - in.lo.y, (in.tag.w & 1u) != 0u);
        let base = select(0.0, in.lo.y, (in.tag.w & 1u) != 0u);
        let wide = select(in.hi.z - in.lo.z, in.hi.x - in.lo.x, face < 2u);
        let mid = select((in.lo.z + in.hi.z) * 0.5, (in.lo.x + in.hi.x) * 0.5, face < 2u);
        let x = (select(q.z, q.x, face < 2u) - mid) * (right.x + right.z);
        let j = floor((q.y - base) / high);
        let y = q.y - base - j * high;
        let lo = select(0.75, 0.22, (in.tag.w & 1u) != 0u);
        let hi = high - 0.28;
        let e = wide * 0.5 - 0.11;
        let on = inside_of(x, -e, e, px) * inside_of(y, lo, hi, px);
        let bars = max(inside_of(x, -0.03, 0.03, px) * step(0.5, e), inside_of(abs(x) - e * 0.5, -0.03, 0.03, px) * step(1.0, e));
        let frame = 1.0 - inside_of(x, -e + 0.05, e - 0.05, px) * inside_of(y, lo + 0.05, hi - 0.05, px);
        s.alb = mix(s.alb, tint(h.col.z), on * max(bars, frame));
        let clear = on * (1.0 - max(bars, frame));
        if (clear > 0.01) {
            let look = vec3<f32>(dot(d, turned(right, cs)), d.y, max(-dot(d, nw), 0.02));
            let l = Look(p, nw, d, look, px, max(dot(nw, g.sun.xyz), 0.0) * in.q.w * 0.6);
            let up_ = u32(max((q.y) / h.half.z, 0.0));
            let gl = pane(h, l, vec2<f32>(x, y), 0u, 40u + u32(q.x + 30.0) / 4u, 64u, up_, max(wide, 2.4), Hole(e, lo, hi, H_WINDOW), q);
            return mix(city_light(s, in.rel, p, nw, in.q.w, in.pos.xy), fogged(gl, dist, d), clear);
        }
    }
    if (kind == P_SIGN) {
        let own = in.tag.w;
        let size = in.hi - in.lo;
        let across = select(size.z, size.x, face < 2u);
        let upright = size.y > across * 1.5;
        var e = vec2<f32>(dot(q - (in.lo + in.hi) * 0.5, right) / max(across, 0.01) + 0.5, 0.5 - (q.y - (in.lo.y + in.hi.y) * 0.5) / size.y);
        s = plain(tint(in.tag.z), nw, 0.4);
        s.coat = 0.3;
        let night = lit_up();
        if (face < 4u && across > 0.35) {
            // as large as the plate allows, with its shape kept
            let fit = 256.0 / 56.0;
            var a = e - 0.5;
            var full = vec2<f32>(across, size.y);
            if (upright) { a = vec2<f32>(-a.y, a.x) * vec2<f32>(-1.0, -1.0); full = full.yx; }
            let k = min(full.x / fit, full.y) * 0.92;
            let w = a * full / vec2<f32>(k * fit, k) + 0.5;
            var ink = 0.0;
            if (all(w > vec2<f32>(0.0)) && all(w < vec2<f32>(1.0))) {
                let sx = px / (k * fit);
                ink = name_at(own & 0xffffu, w, vec2<f32>(sx, 0.0), vec2<f32>(0.0, px / k));
            }
            let light = tint((own >> 16u) * 0x010101u);
            let dark = dot(tint(in.tag.z), vec3<f32>(0.3333)) < 0.2;
            let writing = select(vec3<f32>(0.02), vec3<f32>(0.78, 0.76, 0.70), dark);
            s.alb = mix(s.alb, writing, ink);
            s.glow = mix(tint(in.tag.z) * 0.55, writing * 1.7, ink) * night;
        }
        return city_light(s, in.rel, p, nw, in.q.w, in.pos.xy);
    }
    if (kind == P_RAIL) { s.rough = 0.4; }
    return city_light(s, in.rel, p, nw, in.q.w, in.pos.xy);
}
fn hand(e: vec2<f32>, a: f32, long: f32, wide: f32) -> f32 {
    let w = vec2<f32>(sin(a), cos(a));
    let t = dot(e, w);
    return step(-0.1, t) * step(t, long) * step(abs(e.x * w.y - e.y * w.x), wide);
}
fn town_hour() -> f32 { return town.now.x; }
