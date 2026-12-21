// Flocks (flock.rs): thousands of birds that follow the way of their leader. Where each one is follows from its number and the time alone,
// so nothing has to be kept from frame to frame. cs_flock places them all and sorts those in view by size on the screen: two meshes with
// ready-made poses for the near ones, pictures of the bird from all sides (baked when the game loads) for the rest. After common.wgsl.
const WAY_N: u32 = 32u;
const WAY_DT: f32 = 0.5;      // seconds from one point of the way to the next
const POSES: u32 = 16u;       // of one beat of the wings; behind them gliding
const SEEN_FROM: f32 = 8.0;   // pictures along a side of the sheet, see view_at
const PIC: f32 = 32.0;
const LAYERS: f32 = 8.0;      // pictures of a beat; behind them gliding
struct Flock {
    a: vec4<f32>,                       // birds, kind, where its kind begins in each list, how it flies
    b: vec4<f32>,                       // half its width, height and length (m), speed
    c: vec4<f32>,                       // seconds the newest point of the way lies ahead, its clock, share of gliding, seed
    d: vec4<f32>,                       // span (m), beats a second, least height over the ground, room for each bird
    way: array<vec4<f32>, 32>,          // from the camera, the newest first; w = the ground there, or the crowns
}
struct Seen {
    p: vec4<f32>,                       // from the camera, size
    x: vec4<f32>,                       // its left, where in the beat
    z: vec4<f32>,                       // its front, how much it glides
    go: vec4<f32>,                      // what it has moved since the last frame, height of the ground
}
@group(0) @binding(240) var<storage, read> flocks: array<Flock>;
@group(0) @binding(241) var<storage, read> jobs: array<vec4<u32>>;                  // flock, first bird, how many
@group(0) @binding(242) var<storage, read_write> fout: array<Seen>;                 // three lists: near, middle, pictures
@group(0) @binding(243) var<storage, read_write> fargs: array<atomic<u32>>;
@group(0) @binding(250) var<uniform> fall: vec4<f32>;                               // what they keep away from, from the camera; seconds since the last frame

fn dice4(i: u32, s: u32) -> vec4<f32> {
    var v = vec4<u32>(i, s, i ^ 0x9e3779b9u, 77u) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v = v ^ (v >> vec4<u32>(16u));
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return vec4<f32>(v >> vec4<u32>(8u)) * (1.0 / 16777216.0);
}
// the way of the leader, so many seconds behind its newest point
fn way(f: u32, s: f32) -> vec4<f32> {
    let u = clamp(s / WAY_DT, 1.0, f32(WAY_N) - 3.001);
    let k = u32(u);
    let t = u - f32(k);
    let a = flocks[f].way[k - 1u];
    let b = flocks[f].way[k];
    let c = flocks[f].way[k + 1u];
    let d = flocks[f].way[k + 2u];
    return 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
}
// where bird i of flock f was `ago` seconds ago; w = the ground below it
fn place(f: u32, i: u32, h: vec4<f32>, k: vec4<f32>, ago: f32) -> vec4<f32> {
    let half = flocks[f].b.xyz;
    let speed = flocks[f].b.w;
    let seed = flocks[f].c.w;
    let t = flocks[f].c.y - ago;
    let room = flocks[f].d.w;
    let style = u32(flocks[f].a.w + 0.5);
    var off: vec3<f32>;         // to its left, up, forward: never in front of the leader
    if (style == 3u) {
        // round and round in rising air
        let r = half.x * mix(0.3, 1.0, sqrt(h.y));
        let turn = select(-1.0, 1.0, fract(seed * 0.37) < 0.5);
        let a = h.x * 6.2832 + turn * t * speed * (0.94 + 0.12 * k.x) / r;
        let w = way(f, flocks[f].c.x + ago);
        let up = (h.z - 0.5) * 2.0 * half.y + room * 0.4 * sin(t * (0.2 + 0.2 * k.y) + k.z * 6.2832);
        return vec4<f32>(w.xyz + vec3<f32>(cos(a) * r, up, sin(a) * r), w.w);
    }
    if (style == 1u) {
        // a wedge, or several: each flies beside and behind the one before
        let group = i / 41u;
        let j = i % 41u;
        let side = select(-1.0, 1.0, (j & 1u) == 1u);
        let rank = f32((j + 1u) / 2u);
        let g = dice4(group, u32(seed * 64.0) + 91u);
        let lean = 1.0 + 0.25 * side * (g.x - 0.5);
        off = vec3<f32>(side * rank * room * 0.62 * lean, 0.05 * room * rank, -rank * room * 0.75 / lean);
        if (group > 0u) { off += vec3<f32>((g.y * 2.0 - 1.0) * half.x, (g.z * 2.0 - 1.0) * half.y, -2.0 * half.z * g.w); }
        off += room * vec3<f32>(0.16, 0.10, 0.16) * sin(t * (0.25 + 0.35 * k.xyz) + 6.2832 * h.xyz);
    } else {
        let z = h.x * 2.0 - 1.0;
        let a = h.y * 6.2832;
        var q = vec3<f32>(sqrt(max(1.0 - z * z, 0.0)) * vec2<f32>(cos(a), sin(a)), z).xzy * pow(h.z, 0.36);
        if (style == 0u) {
            // a cloud that turns in itself, is drawn out and pressed together, with waves running through it
            let spin = 2.4 / max(half.x, 3.0);
            let c1 = cos(t * spin); let s1 = sin(t * spin);
            q = vec3<f32>(q.x * c1 - q.z * s1, q.y, q.x * s1 + q.z * c1);
            let tip = 0.7 * sin(t * 0.17 + seed);
            let c2 = cos(tip); let s2 = sin(tip);
            q = vec3<f32>(q.x * c2 - q.y * s2, q.x * s2 + q.y * c2, q.z);
            q += 0.17 * sin(vec3<f32>(3.1 * q.z + t * 0.9, 4.2 * q.x + t * 1.2 + seed, 3.4 * q.y + t * 0.8 + 2.0 * seed));
            q *= vec3<f32>(1.0 + 0.45 * sin(t * 0.23 + seed), 0.70 + 0.34 * sin(t * 0.31 + 2.0 * seed), 1.0 + 0.5 * sin(t * 0.19 + 1.7 * seed));
            off = q * half + room * 0.35 * sin(t * (0.7 + 0.7 * k.xyz) + 6.2832 * h.wxy);
        } else {
            off = q * half + room * vec3<f32>(0.9, 0.45, 0.9) * sin(t * (0.16 + 0.24 * k.xyz) + 6.2832 * h.wxy);
        }
        off.z -= half.z * 1.6;
    }
    let s = flocks[f].c.x + ago + max(-off.z, 0.0) / speed;
    let w = way(f, s);
    let go = way(f, s - 0.4).xz - way(f, s + 0.4).xz;
    let fwd = go / max(length(go), 1.0e-3);
    return vec4<f32>(w.xyz + vec3<f32>(fwd.y * off.x, off.y, -fwd.x * off.x), w.w);
}
@compute @workgroup_size(64)
fn cs_flock(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let job = jobs[wg.x];
    if (li >= job.z) { return; }
    let f = job.x;
    let i = job.y + li;
    let seed = u32(flocks[f].c.w * 64.0);
    let h = dice4(i, seed);
    let k = dice4(i, seed + 4099u);
    let span = flocks[f].d.x;
    let size = 0.92 + 0.16 * h.w;
    var p = place(f, i, h, k, 0.0);
    let reach = span * 0.75;
    // who keeps far off the picture needs no more than this
    let c0 = to_clip(p.xyz);
    let wide = reach * 2.5 + 12.0;
    if (c0.w < -wide || abs(c0.x) > c0.w + wide || abs(c0.y) > c0.w + wide * 1.5) { return; }
    let dist = max(length(p.xyz), 0.1);
    let px = span * size / dist * 0.5 * g.cam_fwd.w / g.cam_up.w;      // how many pixels it spans
    if (px < 0.5) { return; }
    let e = 0.12;
    let p1 = place(f, i, h, k, e);
    let p2 = place(f, i, h, k, 2.0 * e);
    let vel = (p.xyz - p1.xyz) / e;
    let acc = (p.xyz - 2.0 * p1.xyz + p2.xyz) / (e * e);
    // over the ground and the crowns, and out of the way of people
    p.y = max(p.y, p.w + flocks[f].d.z * (0.6 + 0.8 * k.w));
    let away = p.xyz - fall.xyz;
    let near = length(away);
    p = vec4<f32>(p.xyz + away / max(near, 0.1) * 7.0 * (1.0 - smoothstep(0.0, 14.0, near)), p.w);

    var z = vec3<f32>(vel.x, vel.y * 0.7, vel.z);
    z = z / max(length(z), 1.0e-3);
    var pull = acc - z * dot(acc, z);
    pull.y = 0.0;
    pull *= 9.0 / max(length(pull), 9.0);
    var x = cross(vec3<f32>(0.0, 9.81, 0.0) + pull, z);
    x = x / max(length(x), 1.0e-3);

    let t = flocks[f].c.y;
    let share = flocks[f].c.z;
    var glide = smoothstep(0.88 - share, 1.12 - share, 0.5 + 0.5 * sin(t * (0.35 + 0.3 * k.x) + 6.2832 * h.x));
    glide *= step(0.02, share) * (1.0 - smoothstep(0.6, 1.8, vel.y));
    let beat = fract(t * flocks[f].d.y * (0.92 + 0.16 * k.y) + k.z);

    let l = select(select(2u, 1u, px > 30.0), 0u, px > 130.0);
    let slot = u32(flocks[f].a.y + 0.5) * 3u + l;
    let n = atomicAdd(&fargs[slot * 8u + 1u], 1u);
    let at = l * (arrayLength(&fout) / 3u) + u32(flocks[f].a.z + 0.5) + n;
    fout[at] = Seen(vec4<f32>(p.xyz, size), vec4<f32>(x, beat), vec4<f32>(z, glide), vec4<f32>(vel * fall.w, p.w));
}

// ---------------------------------------------------------------- drawn
@group(0) @binding(244) var<uniform> fown: array<vec4<f32>, 3>;                      // first in the list, points of the mesh, half the width of a picture (m); shimmer seen straight, along
@group(0) @binding(245) var<storage, read> poses: array<vec4<u32>>;
@group(0) @binding(246) var<storage, read> seen: array<Seen>;
@group(0) @binding(247) var fpic: texture_2d_array<f32>;                             // colour times cover, cover
@group(0) @binding(248) var fnor: texture_2d_array<f32>;                             // normal times cover, light through it times cover
@group(0) @binding(249) var fsmp: sampler;
@group(0) @binding(232) var balb: texture_2d<f32>;
@group(0) @binding(233) var bnrm: texture_2d<f32>;
@group(0) @binding(234) var bsmp: sampler;
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;

// feathers in the light. n: normal, thin: how much light passes through, shim: their shimmer
fn feathers(rel: vec3<f32>, n: vec3<f32>, alb: vec3<f32>, rough: f32, thin: f32, shim: vec3<f32>, gy: f32) -> vec3<f32> {
    let wp = world_of(rel);
    let dist = length(rel);
    let d = rel / dist;
    let sun = g.sun.xyz;
    let nv = max(dot(n, -d), 0.02);
    let nl = dot(n, sun);
    let sv = cloud_shadow_far(wp);
    let gi = gi_at(wp, wp.y - gy, n);
    let front = max((nl + 0.18) / 1.18, 0.0);
    let back = max(-nl, 0.0) * thin;
    let h = normalize(sun - d);
    let nh = max(dot(n, h), 0.0);
    let r2 = rough * rough * rough * rough;
    let dd = nh * nh * (r2 - 1.0) + 1.0;
    let spec = r2 / (3.1416 * dd * dd) * 0.25 / max(mix(nv, 1.0, rough) * mix(max(nl, 0.0), 1.0, rough), 0.08);
    let fr = 0.04 + 0.5 * pow(1.0 - nv, 5.0) * (1.0 - rough * 0.8);
    let amb = amb_of(gi, n);
    let col = alb * (sun_col() * ((front + back * 0.8) * sv) + amb * 1.08)
        + (sun_col() * (3.1416 * spec * max(nl, 0.0) * sv)) * (vec3<f32>(fr) + shim * 4.0)
        + mix(gi.up, gi.down, clamp(0.5 + 0.5 * reflect(d, n).y, 0.0, 1.0)) * (vec3<f32>(fr * 0.5) + shim * 1.3);
    return fogged(col, dist, d);
}
struct FIn { @location(3) uv: vec2<f32>, @location(4) tint: vec4<f32>, @location(1) nor: vec4<f32>, @location(2) tan: vec4<f32> }
struct FV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) t: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) tint: vec4<f32>,
    @location(5) @interpolate(flat) gy: f32,
}
struct Posed { p: vec3<f32>, n: vec3<f32>, t: vec3<f32> }
fn pose_one(k: u32, vi: u32, share: f32, o: Posed) -> Posed {
    let v = poses[k * u32(fown[0].y + 0.5) + vi];
    return Posed(
        o.p + share * vec3<f32>(unpack2x16snorm(v.x), unpack2x16snorm(v.y).x) * fown[0].z,
        o.n + share * unpack4x8snorm(v.z).xyz,
        o.t + share * unpack4x8snorm(v.w).xyz);
}
fn posed(s: Seen, vi: u32) -> Posed {
    let u = s.x.w * f32(POSES);
    let k = min(u32(u), POSES - 1u);
    let t = u - f32(k);
    let z = s.z.w;
    var o = Posed(vec3<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0));
    if (z < 0.999) {
        o = pose_one(k, vi, (1.0 - t) * (1.0 - z), o);
        o = pose_one((k + 1u) % POSES, vi, t * (1.0 - z), o);
    }
    if (z > 0.001) { o = pose_one(POSES, vi, z, o); }
    let m = mat3x3<f32>(s.x.xyz, cross(s.z.xyz, s.x.xyz), s.z.xyz);
    return Posed(s.p.xyz + m * o.p * s.p.w, m * o.n, m * o.t);
}
@vertex
fn vs_flock(v: FIn, @builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> FV {
    let s = seen[u32(fown[0].x + 0.5) + ii];
    let q = posed(s, vi);
    return FV(to_clip(q.p), q.p, q.n, vec4<f32>(q.t, v.tan.w), v.uv, vec4<f32>(v.tint.rgb * (255.0 / 128.0), v.nor.w), s.go.w);
}
struct FO { @location(0) color: vec4<f32> }
@fragment
fn fs_flock(in: FV) -> FO {
    let tx = textureSample(balb, bsmp, in.uv);
    let nm = textureSample(bnrm, bsmp, in.uv);
    let a = clamp((tx.a - 0.5) / max(fwidth(tx.a), 1.0e-4) + 0.5, 0.0, 1.0);
    if (a < 0.02) { discard; }
    let n0 = normalize(in.n);
    let t = normalize(in.t.xyz - n0 * dot(n0, in.t.xyz) + vec3<f32>(1.0e-6, 0.0, 0.0));
    let b = cross(n0, t) * sign(in.t.w);
    let m = nm.xy * 2.0 - 1.0;
    let n = normalize(t * m.x + b * m.y + n0 * sqrt(max(1.0 - dot(m, m), 0.05)));
    let nv = max(dot(n, -normalize(in.rel)), 0.02);
    let shim = mix(fown[2].rgb, fown[1].rgb, nv) * nm.a;
    return FO(vec4<f32>(feathers(in.rel, n, tx.rgb * in.tint.rgb, clamp(nm.z, 0.12, 1.0), in.tint.a, shim, in.gy), a));
}

// ---------------------------------------------------------------- pictures
// From which side a picture shows the bird: half of all directions (its left; the other half is the mirror image) laid out as a square
fn view_dir(c: vec2<f32>) -> vec3<f32> {
    let e = c / (SEEN_FROM - 1.0) * 2.0 - 1.0;
    let y = 0.5 * (e.x + e.y);
    let z = 0.5 * (e.x - e.y);
    return normalize(vec3<f32>(max(1.0 - abs(y) - abs(z), 0.0), y, z));
}
fn view_at(d: vec3<f32>) -> vec2<f32> {
    let p = d.yz / (abs(d.x) + abs(d.y) + abs(d.z));
    return (vec2<f32>(p.x + p.y, p.x - p.y) * 0.5 + 0.5) * (SEEN_FROM - 1.0);
}
fn side_of(d: vec3<f32>) -> vec3<f32> {
    return normalize(cross(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), abs(d.y) < 0.95), d));
}
struct PV {
    @builtin(position) pos: vec4<f32>,
    @location(0) rel: vec3<f32>,
    @location(1) ab: vec4<f32>,                              // the place on each of the four nearest pictures, -1..1
    @location(2) cd: vec4<f32>,
    @location(3) @interpolate(flat) cell: vec4<f32>,         // the first of them, how far on to the next ones
    @location(4) @interpolate(flat) x: vec4<f32>,            // left of the bird (turned over for a mirror image), picture of the beat
    @location(5) @interpolate(flat) z: vec4<f32>,            // its front, how much of a pixel it covers
    @location(6) @interpolate(flat) y: vec4<f32>,            // its up, height of the ground
    @location(7) a: vec3<f32>,                               // on the screen now and a frame ago
    @location(8) b: vec3<f32>,
}
@vertex
fn vs_far(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PV {
    let s = seen[u32(fown[0].x + 0.5) + ii];
    let c = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let dist = length(s.p.xyz);
    let to_eye = -s.p.xyz / max(dist, 0.01);
    let x0 = s.x.xyz;
    let z0 = s.z.xyz;
    let y0 = cross(z0, x0);
    var d = vec3<f32>(dot(to_eye, x0), dot(to_eye, y0), dot(to_eye, z0));
    let flip = select(1.0, -1.0, d.x < 0.0);
    d.x = abs(d.x);
    // the sheet it is drawn on stands across the view
    let side = side_of(to_eye);
    let up = cross(to_eye, side);
    let half = fown[0].z * s.p.w;
    let px = half / dist * 0.5 * g.cam_fwd.w / g.cam_up.w;
    let grown = max(1.0, 1.0 / px);                          // never smaller than two pixels: it gets paler instead
    let on = side * c.x + up * c.y;
    let l = vec3<f32>(dot(on, x0) * flip, dot(on, y0), dot(on, z0));
    let at = clamp(view_at(d), vec2<f32>(0.0), vec2<f32>(SEEN_FROM - 1.001));
    let first = floor(at);
    var uv: array<vec2<f32>, 4>;
    for (var k = 0u; k < 4u; k++) {
        let v = view_dir(first + vec2<f32>(f32(k & 1u), f32(k >> 1u)));
        let r = side_of(v);
        uv[k] = vec2<f32>(dot(l, r), dot(l, cross(v, r)));
    }
    let rel = s.p.xyz + on * half * grown;
    let layer = select(floor(fract(s.x.w + 0.5 / LAYERS) * LAYERS), LAYERS, s.z.w > 0.5);
    var o: PV;
    o.pos = to_clip(rel);
    o.rel = rel;
    o.ab = vec4<f32>(uv[0], uv[1]);
    o.cd = vec4<f32>(uv[2], uv[3]);
    o.cell = vec4<f32>(first, at - first);
    o.x = vec4<f32>(x0 * flip, layer);
    o.z = vec4<f32>(z0, 1.0 / (grown * grown));
    o.y = vec4<f32>(y0, s.go.w);
    o.a = (g.vpt_rel * vec4<f32>(rel, 1.0)).xyw;
    o.b = (g.prev_rel * vec4<f32>(rel - s.go.xyz, 1.0)).xyw;
    return o;
}
struct Four { c: vec4<f32>, n: vec4<f32> }
fn pictures(in: PV, deep: bool) -> Four {
    let size = max(length(dpdx(in.ab.xy)), length(dpdy(in.ab.xy))) * 0.5 * PIC;      // of a pixel, in texels
    let lod = clamp(log2(max(size, 1.0e-3)), 0.0, 3.0);
    let rim = 0.5 * exp2(ceil(lod)) / PIC;
    let f = in.cell.zw;
    let share = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    var at = array<vec2<f32>, 4>(in.ab.xy, in.ab.zw, in.cd.xy, in.cd.zw);
    var o = Four(vec4<f32>(0.0), vec4<f32>(0.0));
    for (var k = 0u; k < 4u; k++) {
        let q = at[k] * vec2<f32>(0.5, -0.5) + 0.5;
        if (share[k] < 0.004 || any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) { continue; }
        let uv = (in.cell.xy + vec2<f32>(f32(k & 1u), f32(k >> 1u)) + clamp(q, vec2<f32>(rim), vec2<f32>(1.0 - rim))) / SEEN_FROM;
        o.c += share[k] * textureSampleLevel(fpic, fsmp, uv, i32(in.x.w + 0.5), lod);
        if (deep) { o.n += share[k] * (textureSampleLevel(fnor, fsmp, uv, i32(in.x.w + 0.5), lod) - vec4<f32>(0.5, 0.5, 0.5, 0.0)); }
    }
    return o;
}
@fragment
fn fs_far(in: PV) -> FO {
    let s = pictures(in, true);
    let a = s.c.a * in.z.w;
    if (a < 0.03) { discard; }
    let l = s.n.xyz;
    var n = in.x.xyz * l.x + in.y.xyz * l.y + in.z.xyz * l.z;
    n = n / max(length(n), 1.0e-4);
    return FO(vec4<f32>(feathers(in.rel, n, s.c.rgb / s.c.a, 0.7, clamp(s.n.w / s.c.a, 0.0, 1.0), vec3<f32>(0.0), in.y.w), a));
}

// ---------------------------------------------------------------- how far each pixel has moved since the last frame (taa.wgsl)
fn hidden(pos: vec4<f32>) -> bool {
    var z = 1.0;
    for (var i = 0; i < 4; i++) { z = min(z, textureLoad(t_dep, vec2<i32>(pos.xy), i)); }
    return z > pos.z * 1.004;
}
fn moved(a: vec3<f32>, b: vec3<f32>) -> vec4<f32> { return vec4<f32>((b.xy / b.z - a.xy / a.z) * vec2<f32>(0.5, -0.5), 0.0, 1.0); }
struct FT { @builtin(position) pos: vec4<f32>, @location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) uv: vec2<f32> }
@vertex
fn vs_flock_trail(v: FIn, @builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> FT {
    let s = seen[u32(fown[0].x + 0.5) + ii];
    let p = posed(s, vi).p;
    return FT(to_clip(p), (g.vpt_rel * vec4<f32>(p, 1.0)).xyw, (g.prev_rel * vec4<f32>(p - s.go.xyz, 1.0)).xyw, v.uv);
}
@fragment
fn fs_flock_trail(v: FT) -> @location(0) vec4<f32> {
    if (textureSample(balb, bsmp, v.uv).a < 0.35 || hidden(v.pos) || v.a.z < 0.02 || v.b.z < 0.02) { discard; }
    return moved(v.a, v.b);
}
@fragment
fn fs_far_trail(in: PV) -> @location(0) vec4<f32> {
    let a = pictures(in, false).c.a * in.z.w;
    if (a < 0.3 || hidden(in.pos) || in.a.z < 0.02 || in.b.z < 0.02) { discard; }
    return moved(in.a, in.b);
}
