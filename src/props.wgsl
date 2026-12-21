// Draws what lies on the ground. After propscom.wgsl.
@group(0) @binding(80) var<storage, read> slots: array<vec4<u32>>;
@group(0) @binding(82) var<storage, read> pmesh: array<vec4<f32>>;
@group(0) @binding(83) var<storage, read> plist: array<u32>;
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;
@group(0) @binding(85) var palb: texture_2d_array<f32>;
@group(0) @binding(86) var pnrm: texture_2d_array<f32>;
@group(0) @binding(87) var psur: texture_2d_array<f32>;
@group(0) @binding(88) var psmp: sampler;
struct PIn { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) nor: vec4<f32>, @location(3) lay: vec4<u32> }
struct PV {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                            // from the camera
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) hy: f32,                                  // height above the ground it lies on
    @location(4) @interpolate(flat) lk: vec2<u32>,         // texture layer, kind
    @location(5) @interpolate(flat) env: vec4<f32>,        // moss, dry, snow, rnd
    @location(6) @interpolate(flat) misc: vec4<f32>,       // fade, forest, sunlight past hills and clouds, size
}
fn plant_sway(p: vec3<f32>, q: vec3<f32>, up: f32) -> vec3<f32> {
    if (up <= 0.0) { return vec3<f32>(0.0); }
    let k = pv(P_WIND) * gust_at(p.xz);
    let tm = g.cam_pos.w;
    let h = up;
    var disp = vec3<f32>(0.9, 0.0, 0.4) * (h * h * 0.35 * k) + vec3<f32>(sin(tm * 3.1 + p.x * 2.0 + q.x * 5.0), 0.4 * sin(tm * 4.3 + q.z * 7.0), cos(tm * 2.7 + p.z * 2.0 + q.z * 5.0)) * (h * 0.045 * (0.3 + k));
    let wp = p + q;
    for (var ti = 0u; ti < 4u; ti++) {
        let sp = g.touch[ti];
        if (sp.w <= 0.01) { continue; }
        let d3 = wp - sp.xyz;
        if (abs(d3.y) >= 1.1) { continue; }
        let dl2 = dot(d3.xz, d3.xz);
        let rad = sp.w + 0.32;
        if (dl2 < rad * rad) {
            let dl = sqrt(dl2);
            let w = (1.0 - smoothstep(0.0, rad, dl)) * (1.0 - smoothstep(0.3, 1.1, abs(d3.y))) * min(h * 1.8, 1.0);
            var out = vec2<f32>(1.0, 0.0);
            if (dl > 0.005) { out = d3.xz * inverseSqrt(max(dl2, 1.0e-12)); }
            disp += vec3<f32>(out.x * 0.42 * w, -0.22 * w * h, out.y * 0.42 * w);
        }
    }
    return disp;
}
@vertex
fn vs_prop(v: PIn, @builtin(instance_index) ii: u32) -> PV {
    let slot = plist[ii];
    let a = slots[slot * 2u];
    let b = slots[slot * 2u + 1u];
    let sc = bitcast<f32>(b.x);
    let B = prop_basis(a, b);
    let m = a.w & 255u;
    let kind = u32(pmesh[m].w);
    let p = bitcast<vec3<f32>>(a.xyz);
    var q = (B.x * v.pos.x + B.y * v.pos.y + B.z * v.pos.z) * sc;
    let r = pmesh[m].x * sc;
    let dist = length(p - g.cam_pos.xyz);
    if (is_plant(kind)) { q += plant_sway(p, q, v.pos.y * sc); }
    var o: PV;
    o.wp = (p - g.cam_pos.xyz) + q;
    o.pos = to_clip(o.wp);
    o.n = B.x * v.nor.x + B.y * v.nor.y + B.z * v.nor.z;
    o.uv = v.uv;
    let sunk = select(0.0, pmesh[m].y * 0.16 * sc, kind >= 5u && kind <= 7u);
    o.hy = dot(q, B.y) - sunk;
    o.lk = vec2<u32>(v.lay.x, kind);
    o.env = unpack4x8unorm(b.z);
    let l = prop_near(r);
    let full = ((ii / cidx.z) & 1u) == 0u;
    let reach = prop_reach(r, slot >= PN0 * PN0);
    var f = 1.0 - smoothstep(0.78 * reach, 0.98 * reach, dist);
    if (full) { f = min(f, fade_out(l, l * 1.35, dist)); } else { let pf = prop_flat(r); f = min(f, min(fade_in(l, l * 1.35, dist), fade_out(pf, pf * 1.25, dist))); }
    var ll = 0.0;
    if (g.sun.y > -0.01) { let land = land_light(p); ll = land.x * land.y; }
    o.misc = vec4<f32>(f, f32((a.w >> 20u) & 255u) * (1.0 / 255.0), ll, r);
    return o;
}
var<private> relief_sun: f32 = 1.0;          // what its own relief leaves of the sun
// the light on a piece of debris, mesh or impostor. misc: forest in y, sunlight past hills and clouds in z, size in w
fn prop_shade(rel: vec3<f32>, hy: f32, ng: vec3<f32>, n: vec3<f32>, tint: vec3<f32>, rough0: f32, ao0: f32, kind: u32, env: vec4<f32>, misc: vec4<f32>) -> vec3<f32> {
    let wp = world_of(rel);
    let plant = is_plant(kind);
    let dw = wp - g.cam_pos.xyz;
    let d2 = dot(dw, dw);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let dd = dw * inv_d;
    let need_pt = (env.z > 0.001) || (wp.y < 2.5 && shu[2].z > 0.5) || (!plant && (env.x > 0.001 || (hy < 0.25 && dist < 140.0)));
    var p1 = 0.5;
    var p2 = 0.5;
    var pt = 0.5;
    if (need_pt && (dist < 140.0 || env.x > 0.001 || env.z > 0.001 || wp.y < 2.5)) {
        p1 = vnoise(wp.xz * 5.0 + wp.y * 3.0);
        p2 = vnoise(wp.xz * 23.0 + vec2<f32>(wp.y * 19.0, 3.0));
        pt = p1 * 0.6 + p2 * 0.4;
    }
    var alb = tint * (0.82 + 0.36 * env.w);
    var rough = rough0;
    var ao = ao0;
    if (plant) {
        // the green of the herbs is the green of the meadow they stand in
        let gk = smoothstep(0.95, 1.2, alb.g / max(alb.r, 1.0e-3));
        alb = mix(alb, mix(alb, vec3<f32>(0.066, 0.104, 0.026) * (luma(alb) * (1.0 / 0.09)), 0.5), gk);
    } else {
        let soil = mix(mix(vec3<f32>(0.085, 0.066, 0.040), vec3<f32>(0.072, 0.048, 0.030), misc.y), vec3<f32>(0.26, 0.19, 0.115), env.y);
        // stone takes on the tone of the land: greyer in the wet and high up, warmer in the dry; moss on what faces the sky, thickest low down
        if (kind >= 5u) { alb = mix(mix(vec3<f32>(luma(alb)), alb, 0.55), alb * vec3<f32>(1.35, 1.12, 0.95), env.y); }
        if (env.x > 0.001) {
            let mo = env.x * smoothstep(0.42, 0.72, pt * 0.8 + 0.35 * n.y - 0.12 * smoothstep(0.2, 1.2, hy)) * 0.85;
            alb = mix(alb, mix(vec3<f32>(0.036, 0.056, 0.012), vec3<f32>(0.085, 0.115, 0.026), p2) * (0.65 + 0.7 * p1), mo);
            rough = mix(rough, 0.95, mo);
        }
        // splashed soil and litter along the foot, so nothing ends in a clean line
        let s = 1.0 - smoothstep(0.0, 0.05 + 0.10 * min(misc.w, 1.0), hy + (pt - 0.5) * 0.10);
        if (s > 0.001) { alb = mix(alb, soil * (0.65 + 0.8 * p2), s * 0.85); }
    }
    if (env.z > 0.001) {
        let sn = env.z * smoothstep(0.35, 0.65, n.y + (pt - 0.5) * 0.4);
        alb = mix(alb, vec3<f32>(0.80, 0.83, 0.88), sn);
    }
    var wet = pv(P_WETNESS);
    if (wp.y < 2.5 && shu[2].z > 0.5) {
        let o = abs(wp.xz - shu[0].xy);
        let box_edge = max(o.x, o.y);
        if (box_edge < shu[0].z * 0.94) {
            let fade_sh = 1.0 - smoothstep(shu[0].z * 0.82, shu[0].z * 0.94, box_edge);
            // what the waves reach is wet and dark; stones that stand in the sea carry a belt of weed
            let w = shu[0].w * 512.0;
            let inv_w = 1.0 / w;
            let s = textureSampleLevel(sh_a, sh_smp, (wp.xz - floor(shu[0].xy * inv_w) * w) * inv_w, 0.0);
            wet = max(wet, s.w * (1.0 - smoothstep(0.05, 0.40, wp.y - s.x + (pt - 0.5) * 0.35)) * fade_sh);
            if (kind >= 5u) { alb = mix(alb, vec3<f32>(0.050, 0.056, 0.026) * (0.5 + 1.1 * p2), 0.55 * fade_sh * (1.0 - smoothstep(-0.15, 0.22, wp.y + (pt - 0.5) * 0.5))); }
        }
    }
    alb *= mix(1.0, 0.6, wet);
    rough = mix(rough, 0.25, wet * 0.8);
    ao *= mix(0.40, 1.0, smoothstep(-0.02, 0.10 + 0.22 * min(misc.w, 1.2), hy + 0.10 * ng.y));
    // what faces the ground from close above sees the ground, not the sky, and that ground is in its shade
    ao *= 1.0 - select(0.80, 0.45, plant) * (0.5 - 0.5 * n.y) * exp2(-max(hy, 0.0) * (1.44269504 / (0.10 + 0.22 * min(misc.w, 1.2))));
    let sun = g.sun.xyz;
    let ndl = max(dot(n, sun), 0.0);
    var vis = 0.0;
    if (misc.z > 0.002 && relief_sun > 0.002 && sun.y > -0.01 && (plant || ndl > 0.0)) {
        var sv_rt = 1.0;
        if (pv(P_SHADOW_STRENGTH) > 0.001) {
            let ns_v = near_sun(rel + ng * select(0.02, 0.012, plant));
            var near_comb = 0.0;
            if (ns_v > 0.002) {
                near_comb = min(ns_v, near_grass(rel));
            }
            if (near_comb > 0.002) {
                sv_rt = sun_vis(wp + ng * 0.06, wp.xz * 19.3);
                if (misc.y > 0.002 && sv_rt < 0.99) {
                    let fq = wp.xz - sun.xz / max(sun.y, 0.2) * (9.0 + hy);
                    let fleck = smoothstep(0.50, 0.78, vnoise(fq * 1.1) * 0.55 + vnoise(fq * 2.9 + vec2<f32>(31.0, 7.0)) * 0.45) * smoothstep(0.35, 0.65, vnoise(fq * 0.23));
                    sv_rt = max(sv_rt, (0.07 + 0.55 * fleck) * misc.y);
                }
                sv_rt = min(sv_rt, near_comb);
            } else {
                sv_rt = 0.0;
            }
            sv_rt = shadow_k(sv_rt);
        }
        vis = sv_rt * misc.z * relief_sun;
    }
    let gi = gi_at(wp, max(hy, 0.1) + 0.3, n);
    var col: vec3<f32>;
    if (plant) {
        let sss = max(dot(dd, sun), 0.0);
        col = alb * (sun_col() * (leaf_sun(n, sun) + albedo_glow() * (sss * sss * sss * pv(P_LEAF_GLOW))) * vis + leaf_amb_of(gi, n) * ao);
    } else {
        col = alb * (sun_col() * ndl * vis + amb_of(gi, n) * ao);
    }
    if (ndl > 0.0 && vis > 0.001) {
        let hv = sun - dd;
        let hl2 = dot(hv, hv);
        if (hl2 > 1.0e-6) {
            let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
            let a2 = max(rough * rough, 0.05);
            let a4 = a2 * a2;
            let den = ndh * ndh * (a4 - 1.0) + 1.0;
            col += sun_col() * (min(a4 / (den * den) * 0.01, 1.0) * ndl * vis * ao);
        }
    }
    return fogged(col, dist, dd);
}
// Relief in stone and dead wood, the way the ground and the bark have it: the view ray is followed into the height map, and the place it
// meets is shaded, shadowed by what stands between it and the sun. Heights are 0.5 to 1 in alpha (a plant has its cut-out there) and
// span 24 of the 2048 texels, so their size in metres follows from how the texture lies on the mesh.
const PREL_UV: f32 = 24.0 / 2048.0 * 1.4;
fn prel_h(uv: vec2<f32>, lay: i32, lod: f32) -> f32 { return textureSampleLevel(palb, psmp, uv, lay, lod).a * 2.0 - 1.0; }
struct PRel { uv: vec2<f32>, sun: f32, pit: f32 }
fn prop_relief(uv: vec2<f32>, lay: i32, n: vec3<f32>, d: vec3<f32>, dist: f32, ux: vec2<f32>, uy: vec2<f32>, qx: vec3<f32>, qy: vec3<f32>, land_v: f32) -> PRel {
    var o = PRel(uv, 1.0, 0.0);
    if (pv(P_SPOM) < 0.5) { return o; }
    let c_q = cross(qx, qy);
    let det = dot(c_q, n);
    let c_q2 = dot(c_q, c_q);
    let nd = max(-dot(d, n), 0.25);                                      // never so slanted that the ray runs on into another part of the sheet
    if (abs(det) < 1.0e-14 || c_q2 < 1.0e-20) { return o; }
    let inv_det = 1.0 / det;
    let per_m = sqrt(abs(ux.x * uy.y - ux.y * uy.x) * inverseSqrt(c_q2));
    let full = PREL_UV / max(per_m, 1.0e-3);
    // gone where the deepest crack is smaller than a pixel
    let k = smoothstep(0.8, 2.5, full / max(dist * 2.0 * g.cam_up.w / g.cam_fwd.w, 1.0e-5));
    if (k <= 0.0) { return o; }
    let lod = max(0.5 * log2(max(max(dot(ux, ux), dot(uy, uy)) * (SHEET * SHEET), 1.0)), 0.0);
    let gp0 = 1.0 - prel_h(uv, lay, lod);
    if (gp0 <= 0.0) { return o; }
    let deep = min(full, 0.06) * k;
    let run = d - n * dot(d, n);
    let off = (ux * dot(cross(run, qy), n) + uy * dot(cross(qx, run), n)) * (inv_det * (deep / nd));
    let steps = select(select(14, 9, k < 0.7), 5, k < 0.35);
    let inv_steps = 1.0 / f32(steps);
    var tp = 0.0;
    var gp = gp0;
    var t = 0.0;
    let d_uv = off * inv_steps;
    var r_uv = uv;
    for (var i = 1; i <= steps; i++) {
        t = f32(i) * inv_steps;
        r_uv += d_uv;
        let gap = 1.0 - t - prel_h(r_uv, lay, lod);
        if (gap <= 0.0) { t = mix(tp, t, gp / max(gp - gap, 1.0e-5)); break; }
        tp = t;
        gp = gap;
    }
    o.uv = uv + off * t;
    o.pit = t * k;
    let sn = dot(g.sun.xyz, n);
    if (t > 0.005 && sn > 0.05 && g.sun.y > -0.01 && land_v > 0.002 && pv(P_SHADOW_STRENGTH) > 0.001) {
        let sr = g.sun.xyz - n * sn;
        let so = (ux * dot(cross(sr, qy), n) + uy * dot(cross(qx, sr), n)) * (inv_det * (deep / max(sn, 0.25)));
        var sh = 0.0;
        let t_step = t * (1.0 / 6.0);
        let s_uv_step = so * t_step;
        var s_uv = o.uv;
        for (var i = 1; i <= 6; i++) {
            let s = t_step * f32(i);
            s_uv += s_uv_step;
            sh = max(sh, (prel_h(s_uv, lay, lod) - (1.0 - t + s) - 0.02) / (0.06 + 0.35 * s));
            if (sh >= 1.0) { break; }
        }
        o.sun = 1.0 - clamp(sh, 0.0, 1.0) * k;
    }
    return o;
}
@fragment
fn fs_prop(in: PV) -> @location(0) vec4<f32> {
    return vec4<f32>(prop_look(in, false).rgb, 1.0);
}
// where nothing has drawn the depth before (the shore seen through water)
@fragment
fn fs_prop_one(in: PV) -> @location(0) vec4<f32> { return prop_look(in, true); }
// first pass: what of a pixel it covers; fs_prop then lights only what is left in front
@fragment
fn fs_prop_pre(in: PV) -> @location(0) vec4<f32> {
    let a = textureSample(palb, psmp, in.uv, i32(in.lk.x)).a;
    let c = fade_alpha(in.pos.xy, in.misc.x * cut_k(in.wp)) * select(1.0, smoothstep(0.30, 0.65, a), is_plant(in.lk.y));
    if (c <= 0.0) { discard; }
    return vec4<f32>(0.0, 0.0, 0.0, c);
}
fn prop_look(in: PV, cut: bool) -> vec4<f32> {
    let qx = dpdx(in.wp);
    let qy = dpdy(in.wp);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let fade = fade_alpha(in.pos.xy, in.misc.x);
    if (cut && fade <= 0.0) { discard; }
    let lay = i32(in.lk.x);
    let plant = is_plant(in.lk.y);
    let dw = in.wp;
    let d2 = dot(dw, dw);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let dd = dw * inv_d;
    var n = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
    var rl = PRel(in.uv, 1.0, 0.0);
    if (!plant) { rl = prop_relief(in.uv, lay, n, dd, dist, ux, uy, qx, qy, in.misc.z); }
    let t = textureSampleGrad(palb, psmp, rl.uv, lay, ux, uy);
    let cover = select(1.0, smoothstep(0.30, 0.65, t.a), plant);
    if (cut && cover <= 0.0) { discard; }
    let nm = textureSampleGrad(pnrm, psmp, rl.uv, lay, ux, uy).xy * 2.0 - 1.0;
    let su = textureSampleGrad(psur, psmp, rl.uv, lay, ux, uy).xy;
    relief_sun = rl.sun;
    if (plant && dot(n, dd) > 0.0) { n = -n; }
    let ng = n;
    // the frame of the normal map from how the texture lies on the screen (its green channel points up the picture)
    let tu = cross(qy, n) * ux.x + cross(n, qx) * uy.x;
    let tv = -(cross(qy, n) * ux.y + cross(n, qx) * uy.y);
    let tl = max(dot(tu, tu), dot(tv, tv));
    if (tl > 1.0e-20) {
        let s = select(-1.0, 1.0, dot(cross(qx, qy), n) >= 0.0) * select(1.0, select(-1.0, 1.0, dot(n, cross(tu, tv)) >= 0.0), plant);
        let nr = (tu * nm.x + tv * nm.y) * (s * inverseSqrt(tl)) + n * sqrt(max(1.0 - dot(nm, nm), 0.04));
        n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
    }
    return vec4<f32>(prop_shade(in.wp, in.hy, ng, n, t.rgb, su.x, su.y * (1.0 - 0.45 * rl.pit), in.lk.y, in.env, in.misc), cover * fade);
}
// the close range maps: cidx.x picks the map; seen from the sun (depth) and from straight above (height over the ground)
struct NV { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) hy: f32, @location(2) @interpolate(flat) lk: vec2<u32> }
fn near_v(v: PIn, ii: u32, top: bool) -> NV {
    let slot = plist[ii];
    let a = slots[slot * 2u];
    let b = slots[slot * 2u + 1u];
    let sc = bitcast<f32>(b.x);
    let B = prop_basis(a, b);
    let m = a.w & 255u;
    let kind = u32(pmesh[m].w);
    let p = bitcast<vec3<f32>>(a.xyz);
    var q = (B.x * v.pos.x + B.y * v.pos.y + B.z * v.pos.z) * sc;
    if (is_plant(kind)) { q += plant_sway(p, q, v.pos.y * sc); }
    var o: NV;
    o.uv = v.uv;
    o.lk = vec2<u32>(v.lay.x, u32(is_plant(kind)));
    o.hy = dot(q, B.y) - select(0.0, pmesh[m].y * 0.16 * sc, kind >= 5u && kind <= 7u);
    let c = nsm.c[cidx.x];
    let inv_c = 1.0 / c.z;
    if (top) { o.pos = vec4<f32>(((p.x - c.x) + q.x) * inv_c, -((p.z - c.y) + q.z) * inv_c, 0.5, 1.0); } else { o.pos = near_at(cidx.x, p, q); }
    return o;
}
@vertex
fn vs_nsun(v: PIn, @builtin(instance_index) ii: u32) -> NV { return near_v(v, ii, false); }
@vertex
fn vs_ntop(v: PIn, @builtin(instance_index) ii: u32) -> NV { return near_v(v, ii, true); }
@fragment
fn fs_nsun(in: NV) {
    if (in.lk.y == 1u) {
        if (textureSampleLevel(palb, psmp, in.uv, i32(in.lk.x), 0.0).a < 0.4) { discard; }
    }
}
@fragment
fn fs_ntop(in: NV) -> @location(0) vec4<f32> {
    if (in.lk.y == 1u) {
        if (textureSampleLevel(palb, psmp, in.uv, i32(in.lk.x), 0.0).a < 0.4) { discard; }
    }
    return vec4<f32>(max(in.hy, 0.0) * select(1.0, 0.5, in.lk.y == 1u));      // light passes between fronds
}
// the stones and stems on the shore from straight above: how high they stand, for the water that has to go round them
@group(0) @binding(169) var<uniform> shu: array<vec4<f32>, 3>;
@group(0) @binding(168) var sh_a: texture_2d<f32>;
@group(0) @binding(167) var sh_smp: sampler;
struct SHV { @builtin(position) pos: vec4<f32>, @location(0) y: f32 }
@vertex
fn vs_nshore(v: PIn, @builtin(instance_index) ii: u32) -> SHV {
    let slot = plist[ii];
    let a = slots[slot * 2u];
    let b = slots[slot * 2u + 1u];
    let B = prop_basis(a, b);
    let m = a.w & 255u;
    let sc = bitcast<f32>(b.x);
    let w = bitcast<vec3<f32>>(a.xyz) + (B.x * v.pos.x + B.y * v.pos.y + B.z * v.pos.z) * sc;
    var o: SHV;
    let inv_sz = 1.0 / shu[0].z;
    o.pos = vec4<f32>((w.x - shu[0].x) * inv_sz, -(w.z - shu[0].y) * inv_sz, 0.5, 1.0);
    o.y = w.y;
    // wood gives way to the water: bark and branches are no hindrance, a log is one where it lies in the shallows
    let kind = u32(pmesh[m].w);
    if (kind < 2u) { o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0); }
    if (kind == 2u) { o.y -= pmesh[m].y * sc * 0.55; }
    return o;
}
@fragment
fn fs_nshore(in: SHV) -> @location(0) vec4<f32> { return vec4<f32>(in.y); }
@vertex
fn vs_pshadow(v: PIn, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let slot = plist[ii];
    let a = slots[slot * 2u];
    let b = slots[slot * 2u + 1u];
    let B = prop_basis(a, b);
    let q = (B.x * v.pos.x + B.y * v.pos.y + B.z * v.pos.z) * bitcast<f32>(b.x);
    return g.sm[cidx.x] * vec4<f32>(bitcast<vec3<f32>>(a.xyz) + q, 1.0);
}
