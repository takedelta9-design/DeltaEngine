// The surf. Water no deeper than its waves are long moves as a sheet: depth and flow per cell of 25 cm, 120 times a second (the shallow
// water equations; finite volumes after Audusse et al. 2004, which keep still water still over any bed and never make a depth
// negative, with the HLL flux and linear reconstruction). That is what makes a swell grow steep as the bed rises, break into a front
// of foam, run up the sand, part around a stone, and drain back. After ground.wgsl and what it reads.
// Those equations alone know no water that moves up and down: in them every swell is a step of foam as soon as it comes in. So each
// cell also has a vertical speed and the pressure that goes with it (Serre, Green and Naghdi, made quick by letting the water be squeezed
// a little: Favrie and Gavrilyuk 2017, Escalante et al. 2019). With it the crest stays round, grows as the bed rises and stands up. Where
// the surface rises faster than the wave can carry it, the wave breaks: there the pressure is let go, and the front runs on as a step.
//   sbed   : the bed: the beach, and on it the stones and stems (top), and which way the shore lies
//   sstep  : one step of time
//   spub   : what the renderer reads (shoreread.wgsl)
//   cclear, csplat, cresolve : the net of light under the ripples
const SN: i32 = 512;
const SG: f32 = 9.81;
const DRY: f32 = 0.003;
const S_DEEP: f32 = 2.6;           // deeper than this the bed is taken as flat: there the waves come in as searead.wgsl gives them
@group(0) @binding(180) var sh_s: texture_2d<f32>;                                 // depth, flow x, flow z (depth times speed), bed it was worked out for
@group(0) @binding(181) var sh_t: texture_2d<f32>;                                 // foam, wetness (over water 1 + how much air is beaten into it), pattern carried x, z
@group(0) @binding(182) var sh_bed: texture_2d<f32>;                               // sand, top of what lies on it, towards the land x, z
@group(0) @binding(183) var sh_sw: texture_storage_2d<rgba32float, write>;
@group(0) @binding(184) var sh_tw: texture_storage_2d<rgba32float, write>;
@group(0) @binding(185) var sh_top: texture_2d<f32>;
@group(0) @binding(186) var sh_aw: texture_storage_2d<rgba16float, write>;
@group(0) @binding(187) var sh_bw: texture_storage_2d<rgba16float, write>;
@group(0) @binding(188) var<storage, read_write> cbuf: array<atomic<u32>>;
@group(0) @binding(189) var caust_w: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(237) var sh_p: texture_2d<f32>;                                 // vertical speed, the pressure with it, 1 = breaking right now
@group(0) @binding(238) var sh_pw: texture_storage_2d<rgba32float, write>;
@group(0) @binding(239) var<uniform> wade: array<vec4<f32>, 16>;                   // feet and hips of people: place, radius (0: nobody); then how they move
const SQ: f32 = 256.0;             // how stiff the water is against being squeezed, (m/s)^2: well over the speed of any wave here
fn sh_base(c: vec4<f32>) -> vec2<i32> { return vec2<i32>(floor(c.xy / c.w + 0.5)) - SN / 2; }
fn sh_cell(gid: vec2<u32>) -> vec2<i32> {
    let b = sh_base(shore_u.c);
    return b + ((vec2<i32>(gid) - b) & vec2<i32>(SN - 1));
}
fn sh_xz(c: vec2<i32>) -> vec2<f32> { return (vec2<f32>(c) + 0.5) * shore_u.c.w; }
@compute @workgroup_size(8, 8)
fn sbed(@builtin(global_invocation_id) gid: vec3<u32>) {
    let c = sh_cell(gid.xy);
    let p = sh_xz(c);
    let b = th(p);
    let top = textureLoad(sh_top, c - sh_base(shore_u.c), 0).r;
    let e = 7.0;
    var up = vec2<f32>(th(p + vec2<f32>(e, 0.0)) - th(p - vec2<f32>(e, 0.0)), th(p + vec2<f32>(0.0, e)) - th(p - vec2<f32>(0.0, e)));
    up *= inverseSqrt(max(dot(up, up), 0.003136));
    // the swell does not come in square to the beach everywhere
    let a = (vnoise(p * 0.013 + vec2<f32>(60.0, 2.0)) - 0.5) * 1.3;
    let ca = cos(a);
    let sa = sin(a);
    textureStore(sh_sw, vec2<i32>(gid.xy), vec4<f32>(b, max(b, top), up.x * ca - up.y * sa, up.x * sa + up.y * ca));
}
struct Q { h: f32, e: f32, u: f32, v: f32, b: f32 }
// what the waves outside say about a cell: height, and the flow that goes with a wave running at the land
fn sh_drive(p: vec2<f32>, bed: vec4<f32>) -> vec3<f32> {
    let md = -bed.x;
    let d = min(max(md, 0.0), S_DEEP);
    var y = surf_h(p, md).x * min(pv(P_WAVES), 1.5) + sea_swash(p);
    // the waves of the open sea run on into the shallows (sea_hand: there the mesh leaves them to this water)
    let on = 1.0 - smoothstep(2.2, 3.2, md);
    if (on > 0.0 && md > 0.05) {
        let amp = pv(P_WAVES) * smoothstep(0.05, 3.0, md) * sea_gust(p) * on;
        y += sea_shift(p - g.org.xy, vec3<f32>(amp, amp, 0.0), 0.25).y;
    }
    return vec3<f32>(y, bed.zw * (y * sqrt(SG * (1.0 / max(d, 0.5)))));
}
var<private> sh_up: vec4<f32>;       // of the cell loaded last: vertical speed, pressure, 0 = breaking, 0 = a stone
fn sh_load(c0: vec2<i32>) -> Q {
    let base = sh_base(shore_u.c);
    let c = clamp(c0, base, base + SN - 1);
    let t = c & vec2<i32>(SN - 1);
    let bed = textureLoad(sh_bed, t, 0);
    let b = max(bed.y, -S_DEEP);
    let o = c - sh_base(shore_u.prev);
    var q: Q;
    q.b = b;
    sh_up = vec4<f32>(0.0, 0.0, 1.0, f32(b - max(bed.x, -S_DEEP) <= 0.02));
    if (shore_u.prev.z <= 0.0 || any(o < vec2<i32>(0)) || any(o >= vec2<i32>(SN))) {
        // the square has just moved over this cell
        let w = sh_drive(sh_xz(c), bed) * smoothstep(-0.2, 0.6, -bed.x);
        q.h = max(w.x - b, 0.0);
        q.u = w.y;
        q.v = w.z;
    } else {
        let s = textureLoad(sh_s, t, 0);
        q.h = s.x;
        // something was washed away from here, or has come to lie here: the surface stays where it was
        if (abs(b - s.w) > 0.004) { q.h = select(0.0, max(s.x + s.w - b, 0.0), s.x > DRY); }
        let k = 2.0 * q.h / (q.h * q.h + max(q.h * q.h, 0.0004));
        q.u = s.y * k;
        q.v = s.z * k;
        let l = textureLoad(sh_p, t, 0);
        sh_up = vec4<f32>(l.xy, 1.0 - smoothstep(0.10, 0.45, l.z), sh_up.w);
    }
    q.e = q.b + q.h;
    return q;
}
fn mm(a: f32, b: f32, c: f32) -> f32 {
    let l = (b - a) * 1.3;
    let r = (c - b) * 1.3;
    if (l * r <= 0.0) { return 0.0; }
    return sign(l) * min(min(abs(l), abs(r)), abs(c - a) * 0.5);
}
// half the change over a cell of surface, depth and speed
fn sh_slope(a: Q, b: Q, c: Q) -> Q {
    if (min(a.h, min(b.h, c.h)) < 0.02) { return Q(0.0, 0.0, 0.0, 0.0, 0.0); }
    return Q(0.5 * mm(a.h, b.h, c.h), 0.5 * mm(a.e, b.e, c.e), 0.5 * mm(a.u, b.u, c.u), 0.5 * mm(a.v, b.v, c.v), 0.0);
}
fn sh_edge(q: Q, s: Q, k: f32) -> Q {
    let h = max(q.h + k * s.h, 0.0);
    let e = q.e + k * s.e;
    return Q(h, e, q.u + k * s.u, q.v + k * s.v, e - h);
}
// what flows through a face, from l to r, along the first of the two speeds: water, its momentum along and across
fn sh_flux(l: Q, r: Q) -> vec3<f32> {
    let bs = max(l.b, r.b);
    let hl = max(l.e - bs, 0.0);
    let hr = max(r.e - bs, 0.0);
    if (hl <= 1.0e-5 && hr <= 1.0e-5) { return vec3<f32>(0.0); }
    let cl = sqrt(SG * hl);
    let cr = sqrt(SG * hr);
    var sl = min(l.u - cl, r.u - cr);
    var sr = max(l.u + cl, r.u + cr);
    if (hl <= 1.0e-5) { sl = r.u - 2.0 * cr; }
    if (hr <= 1.0e-5) { sr = l.u + 2.0 * cl; }
    let fl = vec3<f32>(hl * l.u, hl * l.u * l.u + 0.5 * SG * hl * hl, hl * l.u * l.v);
    let fr = vec3<f32>(hr * r.u, hr * r.u * r.u + 0.5 * SG * hr * hr, hr * r.u * r.v);
    if (sl >= 0.0) { return fl; }
    if (sr <= 0.0) { return fr; }
    return (sr * fl - sl * fr + sl * sr * (vec3<f32>(hr, hr * r.u, hr * r.v) - vec3<f32>(hl, hl * l.u, hl * l.v))) / (sr - sl);
}
// the push of a bed that is not level, at the face l | r on the side of q
fn sh_push(q: Q, l: Q, r: Q) -> f32 {
    let h = max(q.e - max(l.b, r.b), 0.0);
    return 0.5 * SG * (q.h * q.h - h * h);
}
fn turn(q: Q) -> Q { return Q(q.h, q.e, q.v, q.u, q.b); }
fn sh_tl(c0: vec2<i32>) -> vec4<f32> {
    let base = sh_base(shore_u.c);
    let c = clamp(c0, base, base + SN - 1);
    let o = c - sh_base(shore_u.prev);
    if (shore_u.prev.z <= 0.0 || any(o < vec2<i32>(0)) || any(o >= vec2<i32>(SN))) { return vec4<f32>(0.0); }
    return textureLoad(sh_t, c & vec2<i32>(SN - 1), 0);
}
var<workgroup> sh_q: array<Q, 144>;
var<workgroup> sh_n: array<vec4<f32>, 144>;
// the pressure of water that is being lifted or dropped, at one of the cells loaded, worked out from its four neighbours alone, so that
// every cell finds the same for it. Returns pressure, how far it counts, the vertical speed the flow asks for
fn sh_press(k: i32) -> vec3<f32> {
    let q = sh_q[k];
    let a = sh_q[k - 1];
    let b = sh_q[k + 1];
    let c = sh_q[k - 12];
    let d = sh_q[k + 12];
    let hm = min(q.h, min(min(a.h, b.h), min(c.h, d.h)));
    let open = min(sh_n[k].w, min(min(sh_n[k - 1].w, sh_n[k + 1].w), min(sh_n[k - 12].w, sh_n[k + 12].w)));
    if (hm <= 0.12 || open <= 0.0) { return vec3<f32>(0.0); }
    let dt = shore_u.p.x;
    let i2 = 0.5 / shore_u.c.w;
    let div = (b.u - a.u + d.v - c.v) * i2;
    let rise = -(b.h * b.u - a.h * a.u + d.h * d.v - c.h * c.v) * i2 / sqrt(SG * q.h);
    let on = smoothstep(0.12, 0.35, hm) * (1.0 - smoothstep(0.28, 0.50, rise)) * sh_n[k].z;
    let run = (q.u * (b.b - a.b) + q.v * (d.b - c.b)) * i2;        // along a bed that climbs the water climbs too
    let ih = 1.0 / q.h;
    let p = (sh_n[k].y - dt * SQ * (div + 2.0 * (sh_n[k].x - run) * ih)) / (1.0 + 3.0 * dt * dt * SQ * ih * ih);
    return vec3<f32>(clamp(p, -2.9 * q.h, 2.9 * q.h) * on, on, run - 0.5 * q.h * div);
}
@compute @workgroup_size(8, 8)
fn sstep(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let wg_c0 = sh_cell(wid.xy * 8u) - vec2<i32>(2, 2);
    let tid = lid.y * 8u + lid.x;
    for (var idx = tid; idx < 144u; idx += 64u) {
        let ly = i32(idx / 12u);
        let lx = i32(idx - u32(ly) * 12u);
        sh_q[idx] = sh_load(wg_c0 + vec2<i32>(lx, ly));
        sh_n[idx] = sh_up;
    }
    workgroupBarrier();
    let c = sh_cell(gid.xy);
    let p = sh_xz(c);
    let t = vec2<i32>(gid.xy);
    let dt = shore_u.p.x;
    let k = dt / shore_u.c.w;
    let bed = textureLoad(sh_bed, t, 0);
    let i = vec2<i32>(1, 0);
    let j = vec2<i32>(0, 1);
    let tx = i32(lid.x) + 2;
    let ty = i32(lid.y) + 2;
    let row = ty * 12;
    let q = sh_q[row + tx];
    let xa = sh_q[row + tx - 1];
    let xb = sh_q[row + tx + 1];
    let za = turn(sh_q[row - 12 + tx]);
    let zb = turn(sh_q[row + 12 + tx]);
    var h = 0.0;
    var u = vec2<f32>(0.0);
    var u_len = 0.0;
    let deep = smoothstep(1.5, 2.5, -bed.x);
    let i2 = 0.5 / shore_u.c.w;
    // how fast the surface rises here, measured by the speed of a wave: over a third of it the crest falls over
    let rise = -(xb.h * xb.u - xa.h * xa.u + zb.h * zb.u - za.h * za.u) * i2 / sqrt(SG * max(q.h, 0.05));
    let breaks = smoothstep(0.30, 0.55, rise) * smoothstep(0.03, 0.12, q.h) * (1.0 - deep);
    var lift = vec3<f32>(0.0, 0.0, 0.0);      // vertical speed, pressure, breaking
    var stir = 0.0;                           // somebody wades here
    if (max(q.h, max(max(xa.h, xb.h), max(za.h, zb.h))) > 1.0e-5 || bed.x < 0.0) {
        let xs = sh_slope(xa, q, xb);
        let zq = turn(q);
        let zs = sh_slope(za, zq, zb);
        // the four faces: what each side of them says
        let x1 = sh_edge(q, xs, -1.0);
        let x2 = sh_edge(q, xs, 1.0);
        let x0 = sh_edge(xa, sh_slope(sh_q[row + tx - 2], xa, q), 1.0);
        let x3 = sh_edge(xb, sh_slope(q, xb, sh_q[row + tx + 2]), -1.0);
        let z1 = sh_edge(zq, zs, -1.0);
        let z2 = sh_edge(zq, zs, 1.0);
        let z0 = sh_edge(za, sh_slope(turn(sh_q[row - 24 + tx]), za, zq), 1.0);
        let z3 = sh_edge(zb, sh_slope(zq, zb, turn(sh_q[row + 24 + tx])), -1.0);
        let fa = sh_flux(x0, x1);
        let fb = sh_flux(x2, x3);
        let ga = sh_flux(z0, z1);
        let gb = sh_flux(z2, z3);
        h = q.h - k * (fb.x - fa.x + gb.x - ga.x);
        var m = vec2<f32>(q.u, q.v) * q.h;
        m.x -= k * (fb.y + sh_push(x2, x2, x3) - fa.y - sh_push(x1, x0, x1) - 0.5 * SG * (x1.h + x2.h) * (x1.b - x2.b) + gb.z - ga.z);
        m.y -= k * (gb.y + sh_push(z2, z2, z3) - ga.y - sh_push(z1, z0, z1) - 0.5 * SG * (z1.h + z2.h) * (z1.b - z2.b) + fb.z - fa.z);
        h = max(h, 0.0);
        if (q.h > 0.12 && bed.x > -3.4) {
            let at = row + tx;
            let pc = sh_press(at);
            let pa = sh_press(at - 1).x;
            let pb = sh_press(at + 1).x;
            let pe = sh_press(at - 12).x;
            let pf = sh_press(at + 12).x;
            m.x -= dt * ((xb.h * pb - xa.h * pa) * i2 + 1.5 * pc.x * (xb.b - xa.b) * i2);
            m.y -= dt * ((zb.h * pf - za.h * pe) * i2 + 1.5 * pc.x * (zb.b - za.b) * i2);
            // the vertical speed goes with the water that flows in and out
            let w0 = sh_n[at].x;
            let flow = fb.x * select(sh_n[at + 1].x, w0, fb.x > 0.0) - fa.x * select(w0, sh_n[at - 1].x, fa.x > 0.0)
                     + gb.x * select(sh_n[at + 12].x, w0, gb.x > 0.0) - ga.x * select(w0, sh_n[at - 12].x, ga.x > 0.0);
            let w1 = (w0 * q.h - k * flow) / max(h, 0.05) + dt * 1.5 * pc.x / q.h;
            lift = vec3<f32>(clamp(mix(pc.z, w1, pc.y), -2.0, 2.0), pc.x, 0.0);
        }
        u = m * (2.0 * h / (h * h + max(h * h, 0.0004)));
        // the sand holds back a thin sheet far more than deep water
        let u0_len = length(u);
        let drag = 1.0 / (1.0 + dt * mix(0.030, 0.004, smoothstep(0.03, 0.4, h)) * u0_len / max(h, 0.015));
        u *= drag;
        u_len = u0_len * drag;
        if (u_len > 6.0) { u *= 6.0 / u_len; u_len = 6.0; }
        // legs push the water along and out of their way, and it heaps up before them
        if (h > 0.02) {
            for (var n = 0u; n < 8u; n++) {
                let who = wade[n];
                if (who.w <= 0.0) { continue; }
                let o = p - who.xz;
                let d2 = dot(o, o);
                if (d2 > 0.2025) { continue; }
                let way = wade[n + 8u].xyz;
                let d = sqrt(d2);
                let near = (1.0 - smoothstep(0.15, 0.45, d)) * smoothstep(0.0, 0.12, q.b + h - who.y + who.w);
                let to = way.xz + o * (clamp(-way.y, -0.3, 2.0) * 0.7 / max(d, 0.1));
                u = mix(u, to, near * (1.0 - exp2(-dt * 26.0)));
                stir = max(stir, near * smoothstep(0.6, 2.6, length(way)));
            }
            u_len = length(u);
        }
        // and drinks it
        if (bed.x > -0.15 && h < 0.08) { h = max(h - dt * 0.005, 0.0); }
        // further out the swell comes in, and what runs back out is let go
        let a = abs(p - shore_u.c.xy) / shore_u.c.z;
        let rim = smoothstep(0.90, 1.0, max(a.x, a.y)) * smoothstep(0.0, 0.5, -bed.x);
        if (deep > 0.0 || rim > 0.0) {
            let r = min((1.0 - exp2(-dt * (9.0 * 1.44269504) * deep)) + rim * 0.05, 1.0);
            if (r > 0.0) {
                let w = sh_drive(p, bed);
                h = mix(h, max(w.x - q.b, 0.0), r);
                u = mix(u, w.yz, r);
                u_len = length(u);
                lift *= 1.0 - r;
            }
        }
        if (h < 1.0e-4) { u = vec2<f32>(0.0); u_len = 0.0; }
    }
    textureStore(sh_sw, t, vec4<f32>(h, u * h, q.b));
    // a wave that breaks goes on breaking until its front has grown tame
    let broke = max(textureLoad(sh_p, t, 0).z * f32(shore_u.prev.z > 0.0) * exp2(-dt * 5.8), breaks);
    textureStore(sh_pw, t, vec4<f32>(lift.xy, broke, 0.0));
    // ---- foam, carried along: made where the water runs into itself (the front of a broken wave, the lee and the brow of a stone)
    var s: vec4<f32>;
    if (h <= DRY) {
        s = sh_tl(c);
    } else {
        let f = (vec2<f32>(c) - u * k);
        let fi = floor(f);
        let ff = f - fi;
        let ci = vec2<i32>(fi);
        s = mix(mix(sh_tl(ci), sh_tl(ci + i), ff.x), mix(sh_tl(ci + j), sh_tl(ci + i + j), ff.x), ff.y);
    }
    // Two kinds of white: air beaten into the water where it breaks, thick and gone in a second or two, and what it leaves on the surface,
    // a skin of bubbles that lives long, is drawn together where the water runs together and torn open where it spreads
    var air = 0.0;
    var foam = s.x;
    if (h > DRY) {
        air = max(s.y - 1.0, 0.0);
        var made = 0.0;
        let div = (xb.u - xa.u + zb.u - za.u) * i2;
        if (h > 0.004 && deep < 1.0) {
            // where it goes over or round a stone, where two thin sheets meet, and along the lip of a sheet that climbs the sand
            let stone = smoothstep(0.05, 0.15, max(bed.y - bed.x, max(max(xa.b, xb.b), max(za.b, zb.b)) - q.b)) * smoothstep(0.35, 1.4, u_len);
            let meet = smoothstep(0.9, 2.8, -div) * (1.0 - smoothstep(0.25, 0.60, h));
            let lip = f32(min(min(xa.h, xb.h), min(za.h, zb.h)) <= DRY) * smoothstep(0.25, 1.0, u_len);
            let some = smoothstep(0.004, 0.05, h) * (1.0 - deep);
            air += dt * (14.0 * breaks * smoothstep(0.03, 0.25, h) + 1.5 * stone + 5.0 * stir) * some * (1.0 - air);
            made = (3.0 * smoothstep(0.10, 0.60, air) + 2.5 * meet + 1.3 * stone + 2.0 * lip + 4.0 * stir) * some;
        }
        air = min(air, 1.0) * exp2(-dt * 1.3);
        foam += dt * made * max(0.92 - foam, 0.0);
        foam = min(foam * (1.0 - 0.5 * dt * clamp(div, -1.5, 1.5)), 1.0);
    }
    foam *= exp2(-dt * (select(select(0.26, 0.18, h > 0.25), 0.42, h <= DRY) * 1.44269504));
    let wet = select(min(s.y, 1.0) * exp2(-dt * (1.44269504 / 16.0)), 1.0 + air, h > DRY);
    textureStore(sh_tw, t, vec4<f32>(foam, wet, (s.zw + u * dt) * exp2(-dt * (0.10 * 1.44269504))));
}
const SPUB_NEIGH: array<vec2<i32>, 8> = array<vec2<i32>, 8>(
    vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(-1, 0), vec2<i32>(0, -1),
    vec2<i32>(2, 2), vec2<i32>(-2, 2), vec2<i32>(2, -2), vec2<i32>(-2, -2),
);
const SPUB_W: array<f32, 6> = array<f32, 6>(0.666667, 0.200000, 0.068966, 0.030303, 0.009174, 0.003891);
const SPUB_OFF: array<vec2<i32>, 48> = array<vec2<i32>, 48>(
    vec2<i32>(1, 0), vec2<i32>(1, 1), vec2<i32>(0, 1), vec2<i32>(-1, 1), vec2<i32>(-1, 0), vec2<i32>(-1, -1), vec2<i32>(0, -1), vec2<i32>(1, -1),
    vec2<i32>(2, 1), vec2<i32>(1, 2), vec2<i32>(-1, 2), vec2<i32>(-2, 1), vec2<i32>(-2, -1), vec2<i32>(-1, -2), vec2<i32>(1, -2), vec2<i32>(2, -1),
    vec2<i32>(3, 0), vec2<i32>(2, 2), vec2<i32>(0, 3), vec2<i32>(-2, 2), vec2<i32>(-3, 0), vec2<i32>(-2, -2), vec2<i32>(0, -3), vec2<i32>(2, -2),
    vec2<i32>(4, 2), vec2<i32>(2, 4), vec2<i32>(-2, 4), vec2<i32>(-4, 2), vec2<i32>(-4, -2), vec2<i32>(-2, -4), vec2<i32>(2, -4), vec2<i32>(4, -2),
    vec2<i32>(6, 0), vec2<i32>(4, 4), vec2<i32>(0, 6), vec2<i32>(-4, 4), vec2<i32>(-6, 0), vec2<i32>(-4, -4), vec2<i32>(0, -6), vec2<i32>(4, -4),
    vec2<i32>(7, 3), vec2<i32>(3, 7), vec2<i32>(-3, 7), vec2<i32>(-7, 3), vec2<i32>(-7, -3), vec2<i32>(-3, -7), vec2<i32>(3, -7), vec2<i32>(7, -3),
);
@compute @workgroup_size(8, 8)
fn spub(@builtin(global_invocation_id) gid: vec3<u32>) {
    let c = sh_cell(gid.xy);
    let t = vec2<i32>(gid.xy);
    let base = sh_base(shore_u.c);
    let s = textureLoad(sh_s, t, 0);
    let a = textureLoad(sh_t, t, 0);
    let bed = textureLoad(sh_bed, t, 0);
    var y = s.w + s.x;
    var foam = a.x;
    var wet = min(a.y, 1.0);
    var air = max(a.y - 1.0, 0.0);
    var h = s.x;
    let k = 2.0 * s.x / (s.x * s.x + max(s.x * s.x, 0.0004));
    var run = vec4<f32>(s.yz * k, a.zw);
    let rock = smoothstep(0.02, 0.10, bed.y - bed.x);
    var by = rock;                 // beside a stone the water stands a step higher or lower within one cell: that is drawn out
    if (by < 0.85) {
        let bmax = base + SN - 1;
        for (var i = 0; i < 8; i++) {
            let vb = textureLoad(sh_bed, clamp(c + SPUB_NEIGH[i], base, bmax) & vec2<i32>(SN - 1), 0);
            by = max(by, smoothstep(0.02, 0.10, vb.y - vb.x) * select(0.6, 0.85, i < 4));
            if (by >= 0.85) { break; }
        }
    }
    if (s.x <= DRY || by > 0.0) {
        // dry sand, or a stone: the water around it goes on over it or under it, level. So the land or the stone itself draws the line
        // between them, and a stone the sea has just covered does not show as a dent in the surface
        let bmax = base + SN - 1;
        let max_rings = select(2, 6, by > 0.0);
        if (rock > 0.0) {
            var sum = vec4<f32>(0.0);
            var r4 = vec4<f32>(0.0);
            var wt = wet;
            var sa = 0.0;
            for (var ring = 0; ring < max_rings; ring++) {
                let inv_w_d = SPUB_W[ring];
                let r_off = ring * 8;
                for (var j = 0; j < 8; j++) {
                    let q = clamp(c + SPUB_OFF[r_off + j], base, bmax) & vec2<i32>(SN - 1);
                    let v = textureLoad(sh_s, q, 0);
                    let tt = textureLoad(sh_t, q, 0);
                    let vb = textureLoad(sh_bed, q, 0);
                    wt = max(wt, min(tt.y, 1.0));
                    if (v.x > DRY && vb.y - vb.x < 0.02) {
                        sum += vec4<f32>(v.x + v.w, tt.x, v.x, 1.0) * inv_w_d;
                        r4 += vec4<f32>(v.yz * (1.0 / max(v.x, 0.03)), tt.zw) * inv_w_d;
                        sa += max(tt.y - 1.0, 0.0) * inv_w_d;
                    }
                }
            }
            if (s.x <= DRY) { y = bed.x - 0.04; }
            if (sum.w > 0.0) {
                let inv_sw = 1.0 / sum.w;
                sum *= inv_sw;
                r4 *= inv_sw;
                y = mix(y, sum.x, select(1.0, rock * 0.9, s.x > DRY));
                foam = mix(foam, sum.y, rock);
                air = mix(air, sa * inv_sw, rock);
                h = mix(h, sum.z, rock);
                run = mix(run, r4, rock);
            }
            wet = mix(wet, wt, rock);
        } else {
            // non-rock texel: skip sh_t loads, foam, velocity & wetness accumulators (all weighted by rock == 0)
            var sum_y = 0.0;
            var sum_w = 0.0;
            for (var ring = 0; ring < max_rings; ring++) {
                let inv_w_d = SPUB_W[ring];
                let r_off = ring * 8;
                for (var j = 0; j < 8; j++) {
                    let q = clamp(c + SPUB_OFF[r_off + j], base, bmax) & vec2<i32>(SN - 1);
                    let v = textureLoad(sh_s, q, 0);
                    if (v.x > DRY) {
                        let vb = textureLoad(sh_bed, q, 0);
                        if (vb.y - vb.x < 0.02) {
                            sum_y += (v.x + v.w) * inv_w_d;
                            sum_w += inv_w_d;
                        }
                    }
                }
            }
            if (s.x <= DRY) { y = bed.x - 0.04; }
            if (sum_w > 0.0) {
                let avg_y = sum_y / sum_w;
                if (s.x > DRY) { y = mix(y, avg_y, by * 0.9); }
                else { y = min(avg_y, bed.x - 0.012); }
            }
        }
    }
    textureStore(sh_aw, t, vec4<f32>(y, h, foam, wet + select(0.0, air, wet >= 1.0)));
    textureStore(sh_bw, t, run);
}
// ---- the net of light: rays through a patch of ripples, bent by their slope, and counted where they land
const CN: u32 = 512u;
@compute @workgroup_size(256)
fn cclear(@builtin(global_invocation_id) gid: vec3<u32>) { atomicStore(&cbuf[gid.x + gid.y * 65536u], 0u); }
@compute @workgroup_size(8, 8)
fn csplat(@builtin(global_invocation_id) gid: vec3<u32>) {
    let uv = (vec2<f32>(gid.xy) + 0.5) * (1.0 / f32(CN));
    let s = textureSampleLevel(sea_der, sea_smp, uv, 2, 0.0).xy;
    let w_cl = min(pv(P_WAVES), 1.5);
    var fl = 0.42 * w_cl;
    let cn_mask = vec2<i32>(i32(CN) - 1);
    for (var l = 0u; l < 4u; l++) {
        // a ray is turned by a quarter of the slope; in the shallows the finer ripples that are left out here do most of the work
        let p = (uv - s * (fl * (1.0 / SEA_L.z))) * f32(CN) - 0.5;
        let i = floor(p);
        let w = p - i;
        let base_l = l * CN;
        for (var k = 0u; k < 4u; k++) {
            let o = vec2<f32>(f32(k & 1u), f32(k >> 1u));
            let ww = mix(1.0 - w, w, o);
            let wu = u32(ww.x * ww.y * 256.0 + 0.5);
            if (wu == 0u) { continue; }
            let q = vec2<u32>(vec2<i32>(i + o) & cn_mask);
            atomicAdd(&cbuf[(base_l + q.y) * CN + q.x], wu);
        }
        fl *= 1.75;
    }
}
@compute @workgroup_size(8, 8)
fn cresolve(@builtin(global_invocation_id) gid: vec3<u32>) {
    var v = 0.0;
    let base_l = gid.z * CN;
    for (var oy = -1; oy <= 1; oy++) {
        let qy = u32((i32(gid.y) + oy) & i32(CN - 1u));
        let wy = f32(2 - abs(oy));
        for (var ox = -1; ox <= 1; ox++) {
            let qx = u32((i32(gid.x) + ox) & i32(CN - 1u));
            v += f32(atomicLoad(&cbuf[(base_l + qy) * CN + qx])) * (f32(2 - abs(ox)) * wy);
        }
    }
    textureStore(caust_w, vec2<i32>(gid.xy), i32(gid.z), vec4<f32>(min(v * (1.0 / (16.0 * 256.0)), 12.0)));
}
// ---- spray (spray.wgsl)
struct Drop { p: vec4<f32>, v: vec4<f32> }
@group(0) @binding(190) var<storage, read_write> drops: array<Drop>;
fn k_rnd(a: u32) -> f32 { return f32(hash_u(a) & 0xffffffu) * (1.0 / 16777216.0); }
@compute @workgroup_size(256)
fn kmove(@builtin(global_invocation_id) gid: vec3<u32>) {
    var s = drops[gid.x];
    let dt = shore_u.q.x;
    if (s.p.w > 0.0) {
        let mist = s.v.w < 0.0;
        // mist is held by the air and goes with the wind, drops fall
        let wind = vec3<f32>(0.8, 0.0, 0.55) * (1.4 * pv(P_WIND));
        let v = mix(s.v.xyz, wind, 1.0 - exp2(-dt * select(0.5 * 1.44269504, 2.6 * 1.44269504, mist))) - vec3<f32>(0.0, select(9.8, 1.6, mist) * dt, 0.0);
        let p = s.p.xyz + v * dt;
        var left = s.p.w - dt;
        if (shore_in(p.xz) > 0.5 && p.y < textureSampleLevel(shore_a, sea_smp, shore_uv(p.xz), 0.0).x - 0.03) { left = 0.0; }
        drops[gid.x] = Drop(vec4<f32>(p, left), vec4<f32>(v, s.v.w + select(0.0, -dt * 0.22, mist)));
        return;
    }
    // each drop that is not in the air looks at one place of the surf a frame: is it thrown up there?
    let k = hash_u(gid.x * 2654435761u + u32(shore_u.q.y));
    let r = 45.0 * sqrt(k_rnd(k + 1u));
    let a = 6.2831853 * k_rnd(k + 2u);
    var at = g.cam_pos.xz + r * vec2<f32>(cos(a), sin(a));
    // some of them wait at the feet of whoever wades
    var kick = 0.0;
    let n = hash_u(k + 9u) & 7u;
    let who = wade[n];
    let way = wade[n + 8u].xyz;
    if ((gid.x & 7u) == 0u && who.w > 0.0) {
        kick = smoothstep(0.8, 3.5, length(way)) * 0.06;
        at = who.xz + (0.30 * (1.0 / 45.0)) * r * vec2<f32>(cos(a), sin(a));
    }
    if (shore_in(at) < 0.5) { return; }
    let e = shore_u.c.w;
    let uv = shore_uv(at);
    let t = 1.0 / 512.0;
    let w = textureSampleLevel(shore_a, sea_smp, uv, 0.0);
    if (w.y < 0.03) { return; }
    let f = shore_flow(at).xy;
    let fx = textureSampleLevel(shore_b, sea_smp, uv + vec2<f32>(t, 0.0), 0.0).x - textureSampleLevel(shore_b, sea_smp, uv - vec2<f32>(t, 0.0), 0.0).x;
    let fz = textureSampleLevel(shore_b, sea_smp, uv + vec2<f32>(0.0, t), 0.0).y - textureSampleLevel(shore_b, sea_smp, uv - vec2<f32>(0.0, t), 0.0).y;
    let hit = max(-(fx + fz) * (0.5 / e), 0.0);               // how hard the water runs into itself here
    let f_len = length(f);
    let c = vec2<i32>(floor(at / e + f * (1.0 / max(f_len, 0.1))));           // a stone just ahead?
    let bd = textureLoad(sh_bed, c & vec2<i32>(SN - 1), 0);
    let rock = smoothstep(0.10, 0.40, bd.y - max(bd.x, w.x - 0.25)) * smoothstep(0.7, 2.0, f_len);
    // (a front that has not broken runs into itself too, and throws nothing)
    var force = smoothstep(0.8, 2.8, hit) * smoothstep(0.05, 0.30, w.y) * smoothstep(0.15, 0.55, w.w - 1.0) + rock * 1.4;
    if (kick > 0.0) { force = kick * f32(abs(w.x - who.y) < who.w + 0.08); }
    if (k_rnd(k + 3u) > force) { return; }
    let mist = k_rnd(k + 4u) < select(0.16, 0.03, kick > 0.0);
    let u1 = k_rnd(k + 5u);
    let b = 6.2831853 * k_rnd(k + 6u);
    var up = (0.7 + 2.2 * u1 * u1) * (0.7 + min(force, 2.0) * 0.7);
    var go = f * 1.1;
    if (kick > 0.0) {
        up = (0.5 + 1.6 * u1 * u1) * (0.5 + 0.35 * length(way));
        go = f * 0.5 + way.xz * 0.5;
    }
    let v = vec3<f32>(go.x, up, go.y) + vec3<f32>(cos(b), 0.0, sin(b)) * (0.2 + 0.7 * k_rnd(k + 7u));
    let kr8 = k_rnd(k + 8u);
    let size = select(mix(0.0025, 0.011, kr8 * kr8 * kr8), -mix(0.05, 0.14, kr8), mist);
    drops[gid.x] = Drop(vec4<f32>(at.x, w.x + 0.02, at.y, select(1.6, 1.1, mist) * (0.6 + 0.4 * u1)), vec4<f32>(v * select(1.0, 0.75, mist), size));
}
