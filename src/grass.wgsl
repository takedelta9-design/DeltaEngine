// The blades of the sward (sward.wgsl). Each listed cell grows four in the vertex shader. They stand inside the haze that holds the grass
// which is not drawn: seen through what of it lies before them, and lit by the same rule.
@group(0) @binding(36) var<storage, read> gcell: array<vec4<u32>>;
@group(0) @binding(38) var<storage, read> glist: array<u32>;         // slot, and in the top two bits how many points draw a blade
struct GV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                      // from the camera
    @location(1) col: vec3<f32>,
    @location(2) k: vec4<f32>,                       // x along the blade, y across it, z height in the sward 0..1, w shadow map
    @location(3) n: vec3<f32>,
    @location(5) @interpolate(flat) two: vec4<f32>,  // a second colour, and where it goes: w = 1 the seed head, 2 the eye of a flower
    @location(4) sw: vec4<f32>,                      // height of the sward, blade area, share of it in the haze, weight of the shadow map
}
const CORNER_TAB: array<u32, 6> = array<u32, 6>(0u, 1u, 2u, 1u, 3u, 2u);
const PETAL_DA: array<f32, 3> = array<f32, 3>(0.0, -0.31, 0.31);
const PETAL_AY: array<f32, 3> = array<f32, 3>(0.0, -1.0, 1.0);
const QUAD_AN: array<u32, 6> = array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u);
// 0: everything but the petals close by, 1: those alone, 2: all. Petals are cut out per pixel, and a shader that can do that keeps the
// graphics card from skipping hidden pixels: so they are drawn by themselves
var<private> part_: u32 = 0u;
@vertex
fn vs_petal(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GV {
    part_ = 1u;
    var o = grow(vi, ii, 0.0);
    if (o.pos.z != -1.0) {
        o.k.w = near_sward(o.wp);
        o.sw.w = near_e * 0.7;
    }
    return o;
}
@vertex
fn vs_grass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GV {
    var o = grow(vi, ii, 0.0);
    if (o.pos.z != -1.0) {
        o.k.w = near_sward(o.wp);
        o.sw.w = near_e * 0.7;
    }
    return o;
}
// the same blades as the sun sees them. Those narrower than a texel are fewer and wider
@vertex
fn vs_ngrass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    part_ = 2u;
    let o = grow(vi, ii, nsm.c[2].w / 2048.0 * 1.2);
    if (o.pos.z == -1.0) { return o.pos; }
    return near_at(2u, g.cam_pos.xyz, o.wp);
}
fn grow(vi: u32, ii: u32, wmin: f32) -> GV {
    var o: GV;
    o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);          // dropped unless a blade stands here
    let entry = glist[ii];
    let lod = select(entry >> 30u, 0u, part_ == 1u);
    let segs = select(select(1u, 2u, lod == 1u), 5u, lod == 0u);     // 5, 2 or 1 pieces: 27, 9 or 3 points
    let slot = entry & 0x3fffffffu;
    var blade = 0u;
    var v = vi;
    if (part_ == 1u) {
        blade = entry >> 30u;
    } else if (lod == 0u) {
        blade = vi / 27u;
        v = vi - blade * 27u;
    } else if (lod == 1u) {
        blade = vi / 9u;
        v = vi - blade * 9u;
    } else {
        blade = vi / 3u;
        v = vi - blade * 3u;
    }
    let cb = gcell[slot * 3u + 1u];
    let t8 = (cb.y >> (blade * 8u)) & 255u;
    if (t8 == 0u) { return o; }
    let cc = gcell[slot * 3u + 2u];
    let level = grass_level(slot);
    let csz = grass_size(level);
    let cell = grass_cell_at(slot, level, csz);
    let key = hash_u(cell_key(cell.x, cell.y) * 32u + level * 4u + blade);
    let key2 = hash_u(key + 77u);
    let key3 = hash_u(key + 177u);
    let inv1023 = 1.0 / 1023.0;
    let inv255 = 1.0 / 255.0;
    let r2 = f32((key >> 20u) & 1023u) * inv1023;
    let r3 = f32(key2 & 1023u) * inv1023;
    let r4 = f32((key2 >> 10u) & 1023u) * inv1023;
    let r5 = f32(key3 & 1023u) * inv1023;
    let r6 = f32((key3 >> 10u) & 1023u) * inv1023;
    let r7 = f32(key3 >> 20u) * (1.0 / 4095.0);
    if (r6 > pv(P_GRASS_DETAIL)) { return o; }
    let flowers = f32((cc.z >> 8u) & 255u) * inv255;
    var kind = 0;
    if (r7 > 0.86) { kind = 1; }
    if (r7 > 0.945) { kind = 2; }
    if (r7 < 0.045 * flowers) { kind = 3; }
    if (part_ == 1u && kind != 3) { return o; }
    if (kind == 3 && segs == 5u && part_ != 2u && (v < 24u) != (part_ == 1u)) { return o; }
    let in_cell = vec2<f32>(f32(key & 1023u), f32((key >> 10u) & 1023u)) * inv1023;
    let xz = (vec2<f32>(cell) + in_cell) * csz;
    let h0 = bitcast<f32>(gcell[slot * 3u][blade]) - 0.02;
    // its foot, from the camera: a blade is thinner than the steps of a world coordinate
    let fxz = (vec2<f32>(cell - vec2<i32>(g.org.xy / csz)) + in_cell) * csz - g.org.zw;
    let foot = vec3<f32>(fxz.x, h0 - g.cam_pos.y, fxz.y);
    let dist = length(foot);
    let left = blade_left(level, r5, dist);
    if (left <= 0.02) { return o; }
    let sward = bitcast<f32>(cc.x);
    let dry = f32(cc.z & 255u) * inv255;
    var tall = sward * (f32(t8) * inv255) * (1.7 / 1.35);
    tall *= 0.78 + 0.44 * f32((cb.w >> 8u) & 255u) * inv255;                 // whole clumps stand taller or shorter
    if (kind == 1) { tall *= 0.80; }
    if (kind >= 2) { tall = max(tall, sward * 0.62) * 1.22; }
    // the curve's points: pairs up the blade, then the tip. Stalks keep theirs for the head
    let v6 = v / 6u;
    let node = v6 * 2u + CORNER_TAB[v - v6 * 6u];
    let tip = node == segs * 2u;
    let stp = node / 2u;
    var t = f32(stp) / f32(segs);
    var sgn = select(-1.0, 1.0, (node & 1u) == 1u);
    var wn = 1.0 - t * t * 0.75;
    var area = select(select(1.39, 1.06, segs == 2u), 0.96, segs == 5u);     // fewer points cut corners off the blade; made up in width
    if (kind >= 2 && segs > 1u) {
        area = 1.0;
        if (stp > 0u && !tip) {
            let last = stp == segs - 1u;                                    // the widest part of the head
            t = select(0.70 * f32(stp) / f32(max(segs, 3u) - 2u), 0.84, last);
            wn = select(0.42, 1.15, last);
        } else { wn = 0.42; }
    }
    if (tip) { sgn = 0.0; }
    // half width: a millimetre or so either way, broad blades twice that; never less than about half a pixel on the screen
    var hw = SW_HALF * (0.65 + 0.70 * r3) * select(1.0, 1.9, kind == 1);
    if (wmin > 0.0) {
        if (f32(hash_u(key3) & 1023u) * inv1023 > hw / wmin) { return o; }
        hw = max(hw, wmin);
    } else { hw = max(hw * blade_wide(dist), blade_least(dist)); }
    let hw0 = hw * 0.5 * left;
    hw *= wn * area * left;
    // which way it leans: with its clump, its own way, and with the wind, a slow gust front plus a quick flutter
    let ca = f32(cb.w & 255u) * (6.2831853 / 256.0);
    let oa = (r4 + r2 * 3.0) * 6.2831853;
    let tm = g.cam_pos.w;
    let gust = gust_at(xz);
    let sway = (vec2<f32>(sin(tm * 2.1 + xz.x * 0.9 + r2 * 6.0), cos(tm * 1.7 + xz.y * 0.8 + r4 * 6.0)) * 0.06 + vec2<f32>(0.75, 0.3) * (gust - 0.35) * 0.45) * pv(P_WIND);
    // here and there rain and wind have pressed the meadow down (precomputed per cell in grassgen.wgsl)
    let laid = f32((cc.z >> 16u) & 255u) * inv255 * select(1.0, 0.4, kind >= 2);
    let oa_dir = vec2<f32>(cos(oa), sin(oa));
    var lean = vec2<f32>(cos(ca), sin(ca)) * (0.10 + 0.45 * f32((cb.w >> 16u) & 255u) * inv255) + oa_dir * (0.12 + 0.55 * r3 * r3);
    if (kind >= 2) { lean *= 0.45; }
    lean += sway + vec2<f32>(0.85, 0.45) * (laid * 0.9);
    // Interactive character collision & footstep trample: blades part outward around feet, calves, and ragdoll torso
    var push = vec2<f32>(0.0);
    var crush = 0.0;
    for (var ti = 0u; ti < 8u; ti++) {
        let sp = g.touch[ti];
        if (sp.w <= 0.01) { continue; }
        let dy = sp.y - h0;
        if (dy < -0.55 || dy > 1.35) { continue; }
        let d = xz - sp.xz;
        let dl2 = dot(d, d);
        let rad = sp.w + 0.24;
        if (dl2 < rad * rad) {
            let dl = sqrt(dl2);
            let vfade = 1.0 - smoothstep(0.35, 1.35, max(dy, 0.0));
            let w = (1.0 - smoothstep(0.0, rad, dl)) * vfade * select(1.0, 0.72, ti >= 4u);
            var out = oa_dir;
            if (dl > 0.005) { out = d * (1.0 / dl); }
            push += out * (w * 2.15);
            crush = max(crush, w);
        }
    }
    lean += push;
    let lean_l = length(lean);
    let dir = lean * (1.0 / max(lean_l, 1.0e-3));
    let side_r = vec2<f32>(-dir.y, dir.x) + vec2<f32>(cos(oa * 1.7), sin(oa * 1.7)) * 0.6;
    let side = side_r * inverseSqrt(max(dot(side_r, side_r), 1.0e-12));
    // an arc of the blade's own length, so a bent blade does not grow longer; pushed blades flatten further cleanly
    let max_bend = mix(1.35, 1.85, crush);
    let th = max(min(lean_l, max_bend) * 1.30, 0.02);
    let tall_over_th = tall / th;
    let tht = th * t;
    let s_tht = sin(tht);
    let c_tht = cos(tht);
    let along = tall_over_th * (1.0 - c_tht);
    let up = tall_over_th * s_tht * (1.0 - 0.32 * crush * t);
    let p = foot + vec3<f32>(side.x * hw * sgn + dir.x * along, up, side.y * hw * sgn + dir.y * along);
    o.wp = p;
    if (wmin > 0.0) {
        if (kind == 3) {
            let sp = vnoise(xz * 0.16 + vec2<f32>(7.0, 41.0)) + (r4 - 0.5) * 0.25;
            var rad = 0.011 + 0.004 * r3;
            if (sp > 0.64) { rad *= 1.15; } else if (sp > 0.46) { rad *= 1.35; }
            let omc_th = 1.0 - cos(th);
            let bend = vec3<f32>(dir.x * omc_th, sin(th), dir.y * omc_th) * tall_over_th;
            let top = foot + bend;
            let least = max(max(blade_least(dist) * 1.1, wmin), 1.0e-4);
            if (f32(hash_u(key3 + 31u) & 1023u) * inv1023 > (rad * rad) / (least * least)) { return o; }
            let heads = segs * 2u - select(2u, 1u, segs == 1u);
            if (v >= heads * 3u) {
                let c3 = v % 3u;
                let s3 = vec3<f32>(side.x, 0.0, side.y);
                o.wp = select(foot + s3 * (hw0 * (f32(c3) * 2.0 - 1.0)), top, c3 == 2u);
            } else {
                o.wp = top;
            }
        }
        o.pos.z = 0.0;
        return o;
    }
    let gust_k = 1.0 + (gust - 0.5) * 0.45 * min(pv(P_WIND), 1.5);
    o.k = vec4<f32>(t, sgn, clamp(up / max(sward, 0.05), 0.0, 1.0), 1.0);
    let tan = vec3<f32>(dir.x * s_tht, c_tht, dir.y * s_tht);
    let s3 = vec3<f32>(side.x, 0.0, side.y);
    o.n = cross(tan, s3) + s3 * (sgn * 0.55);       // folded along its middle
    o.sw = vec4<f32>(sward, bitcast<f32>(cc.y), sward_left(dist), 0.0);
    // neighbours differ in tone, clumps too, and some blades have dried
    var c = vec3<f32>(f32(cb.x & 2047u) * (1.0 / 2047.0), f32((cb.x >> 11u) & 2047u) * (1.0 / 2047.0), f32(cb.x >> 22u) * inv1023) * 0.5;
    let r8 = f32(hash_u(key3 + 9u) & 1023u) * inv1023;
    let straw = STRAW * (0.75 + 0.5 * r3);
    c *= 0.66 + 0.50 * r2 + 0.30 * f32(cb.w >> 24u) * inv255;
    if (kind == 1) { c *= vec3<f32>(0.80, 1.0, 0.85); }
    // some have dried through, more of them only at the tip
    let gone = sward_straw(dry);
    c = mix(c, straw, max(step(r8, gone) * (0.45 + 0.4 * r2), smoothstep(0.70, 1.0, t) * step(r8, gone * 5.0) * 0.5));
    // the head is coloured per pixel: between the few points of a far stalk its colour would run down to the ground
    if (kind == 2) { o.two = vec4<f32>(mix(straw, vec3<f32>(0.21, 0.13, 0.12), r4 * 0.6) * gust_k, 1.0); }
    if (kind == 3) {
        // a flower: one thin triangle of stem, all other points make its head. Which flower depends on the place, so each kind grows in drifts
        let sp = vnoise(xz * 0.16 + vec2<f32>(7.0, 41.0)) + (r4 - 0.5) * 0.25;
        var rad = 0.011 + 0.004 * r3;
        var petal = vec3<f32>(0.72, 0.52, 0.03);                    // buttercup
        var eye = vec3<f32>(0.50, 0.33, 0.02);
        if (sp > 0.46) { petal = vec3<f32>(0.72, 0.72, 0.68); eye = vec3<f32>(0.60, 0.40, 0.03); rad *= 1.35; }      // daisy
        if (sp > 0.64) { petal = vec3<f32>(0.27, 0.085, 0.36); eye = vec3<f32>(0.20, 0.07, 0.28); rad *= 1.15; }      // knapweed
        let omc_th = 1.0 - cos(th);
        let bend = vec3<f32>(dir.x * omc_th, sin(th), dir.y * omc_th) * tall_over_th;
        let top = foot + bend;
        // smaller than a pixel: fewer of them, as large as a pixel, the same colour in all
        let least = max(max(blade_least(dist) * 1.1, wmin), 1.0e-4);
        if (f32(hash_u(key3 + 31u) & 1023u) * inv1023 > (rad * rad) / (least * least)) { return o; }
        let rr = max(rad, least) * sqrt(left);
        let up3_r = vec3<f32>(dir.x * 0.5, 1.0, dir.y * 0.5) + g.sun.xyz * 0.5;
        let up3 = up3_r * inverseSqrt(max(dot(up3_r, up3_r), 1.0e-12));
        let ax_r = cross(up3, vec3<f32>(0.31, 0.2, 0.93));
        let ax = ax_r * inverseSqrt(max(dot(ax_r, ax_r), 1.0e-12));
        let ay = cross(up3, ax);
        let heads = segs * 2u - select(2u, 1u, segs == 1u);          // 8 petals, a square of 2, or 1 triangle and no stem
        var q = top;
        if (v >= heads * 3u) {
            let c3 = v % 3u;
            q = select(foot + s3 * (hw0 * (f32(c3) * 2.0 - 1.0)), top, c3 == 2u);
            o.k = vec4<f32>(select(0.0, 1.0, c3 == 2u), 0.3, select(0.0, 1.0, c3 == 2u) * clamp(bend.y / max(sward, 0.05), 0.0, 1.0), 1.0);
        } else {
            var an = 0.0;
            var ra = 0.0;
            let v3 = v / 3u;
            let vm = v - v3 * 3u;
            if (segs == 5u) {
                an = (f32(v3) + r2) * 0.7854 + PETAL_DA[vm];
                ra = select(1.12, 0.0, vm == 0u) * (0.88 + 0.26 * f32(hash_u(key3 + v3) & 255u) * inv255);      // no two petals are as long
            } else if (segs == 2u) {
                an = f32(QUAD_AN[v]) * 1.5708 + r2;
                ra = 1.12;
            } else {
                an = f32(v) * 2.0944 + r2;
                ra = 1.39;
            }
            q = top + (ax * cos(an) + ay * sin(an)) * (rr * ra) + up3 * (rr * 0.3 * ra);
            o.k = vec4<f32>(select(0.75, clamp(ra * (1.0 / 1.12), 0.0, 1.0), segs == 5u), select(0.3, PETAL_AY[vm], segs == 5u), clamp(bend.y / max(sward, 0.05), 0.0, 1.0), 1.0);
            c = petal * (0.85 + 0.3 * r2);
            o.two = vec4<f32>(eye, select(0.0, 2.0, segs == 5u));
            if (segs != 5u) { c = mix(c, eye, 0.14); }
            o.n = up3;
        }
        o.wp = q;
        o.col = c * gust_k;
        o.pos = to_clip(q);
        return o;
    }
    o.col = c * gust_k;
    o.pos = to_clip(p);
    return o;
}
@fragment
fn fs_petal(in: GV) -> @location(0) vec4<f32> {
    let t = clamp(in.k.x, 0.0, 1.0);
    let c = in.k.y / max(t, 0.05);
    if (t > 0.34 && (abs(c) > smoothstep(0.10, 0.75, t) * 0.75 + 0.30 || t > 1.0 - 0.32 * c * c)) { discard; }
    return blade_lit(in);
}
@fragment
fn fs_grass(in: GV) -> @location(0) vec4<f32> { return blade_lit(in); }
fn blade_lit(in: GV) -> vec4<f32> {
    // a blade thinner than a pixel is lit for a point beside it, where the values run on past their ends
    let t = clamp(in.k.x, 0.0, 1.0);
    let across = clamp(in.k.y, -1.0, 1.0);
    let u = clamp(in.k.z, 0.0, 1.0);
    var base = clamp(in.col, vec3<f32>(0.0), vec3<f32>(1.0));
    if (in.two.w == 1.0) { base = mix(base, in.two.rgb, smoothstep(0.55, 0.78, t) * 0.85); }
    if (in.two.w == 2.0) {
        // a petal: narrow where it starts, round at its tip, paler along the edge and creased down the middle
        let c = across / max(t, 0.05);
        base = mix(in.two.rgb, base * (0.62 + 0.45 * t) * (0.84 + 0.22 * abs(c)), smoothstep(0.28, 0.38, t));
    }
    var alb = base;
    let to = in.wp;
    let wp = world_of(in.wp);
    let d2 = dot(to, to);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let d = to * inv_d;
    let sun = g.sun.xyz;
    var vis = 0.0;
    if (sun.y > -0.01) {
        let land = land_light(wp);
        let ll = land.x * land.y;
        if (ll > 0.002) {
            var sv = 1.0;
            if (pv(P_SHADOW_STRENGTH) > 0.001) {
                let ns = near_sun1(in.wp);
                if (ns > 0.002) {
                    sv = shadow_k(min(sun_vis_cheap(wp + vec3<f32>(0.0, 0.1, 0.0)), ns));
                } else {
                    sv = shadow_k(0.0);
                }
            }
            vis = sv * ll;
        }
    }
    var n = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
    if (dot(n, d) > 0.0) { n = -n; }
    // close by each blade shows its own face to the sun; far off only the average of many is seen
    let close = 1.0 - smoothstep(8.0, 45.0, dist);
    let ndl = dot(n, sun);
    let sf = sward_faces(d);
    let face = mix(sf, vec2<f32>(max(ndl, 0.0), max(-ndl, 0.0)), close * 0.8);
    let fine = 1.0 - smoothstep(1.0, 5.0, dist);
    if (fine > 0.0 && in.two.w != 2.0) {
        // the midrib and the veins beside it
        let rib = 1.0 - smoothstep(0.0, 0.16, abs(across));
        alb *= 1.0 + fine * (0.22 * rib + 0.10 * sin(across * 22.0) * (1.0 - t * 0.6));
    }
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let gi = gi_at(wp, 0.4, up);
    let amb_up = amb_of(gi, up);
    let amb = mix(amb_up, amb_of(gi, n), 0.6 * close) * mix(near_sky(wp.xz), 1.0, u * 0.8);
    var col = sward_light(alb, u, in.sw.y, d, face, vis, vec2<f32>(clamp(in.k.w, 0.0, 1.0), in.sw.w), amb);
    let w = 1.0 - u;
    if (close > 0.0 && vis > 0.001) {
        let hv = sun - d;
        let hl2 = dot(hv, hv);
        if (hl2 > 1.0e-6) {
            let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
            if (ndh > 0.0) {
                let n2 = ndh * ndh;
                let n4 = n2 * n2;
                let n8 = n4 * n4;
                let n16 = n8 * n8;
                let deep = exp2(-in.sw.y * w * w * 1.44269504);
                col += sun_col() * ((n4 * n8 * n16) * 0.07 * close * vis * deep);
            }
        }
    }
    // the haze before it: the undrawn grass between this point and the eye, or the top of the sward
    if (in.sw.z > 0.001) {
        let mu = max(-d.y, 1.0e-3);
        let before = in.sw.y * in.sw.z * sward_g(mu) * min(w * w / mu, 2.0 * w * dist / max(in.sw.x, 0.05));
        let veil = 1.0 - exp2(-before * 1.44269504);
        if (veil > 0.004) {
            col = mix(col, sward_light(base, u + 0.45 * w, in.sw.y, d, sf, vis, vec2<f32>(0.0), amb_up), veil);
        }
    }
    return vec4<f32>(fogged(col, dist, d), 1.0);
}
