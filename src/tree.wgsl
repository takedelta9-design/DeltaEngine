@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> visible: array<u32>;
@group(0) @binding(4) var albedo_t: texture_2d_array<f32>;
@group(0) @binding(5) var ndm_t: texture_2d_array<f32>;
@group(0) @binding(6) var samp: sampler;
@group(0) @binding(20) var<storage, read> hsv: array<f32>;
@group(0) @binding(17) var aux_t: texture_2d_array<f32>;   // baked horizon AO per view

struct TV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                          // from the camera
    @location(1) @interpolate(flat) p_sc: vec4<f32>,     // p.xyz, scale
    @location(2) @interpolate(flat) cs_t_dc: vec4<f32>,  // cos(yaw), sin(yaw), tint_r, dc
    @location(3) @interpolate(flat) pix_hs_r: vec4<f32>, // pix, hs (incl. cloud_shadow), local r, 0
    @location(4) @interpolate(flat) variant: u32,
}

@vertex
fn vs_tree(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> TV {
    let id = visible[ii];
    let ins = inst[id];
    let p = vec3<f32>(bitcast<f32>(ins.x), bitcast<f32>(ins.y), bitcast<f32>(ins.z));
    let w = ins.w;
    let sc = i_scale(w);
    let variant = i_var(w);
    let yaw = f32((w >> 11u) & 4095u) * (6.2831853 / 4096.0);
    let tint_r = f32((w >> 23u) & 511u) * (1.0 / 511.0);
    let v = g.variants[variant];
    let s = sin(yaw);
    let c = cos(yaw);
    let cl = v.xyz * sc;
    let cw = p + vec3<f32>(c * cl.x + s * cl.z, cl.y, -s * cl.x + c * cl.z);
    let r = v.w * sc;
    let to = cw - g.cam_pos.xyz;
    let d2 = dot(to, to);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    var o: TV;
    o.p_sc = vec4<f32>(p, sc);
    o.cs_t_dc = vec4<f32>(c, s, tint_r, length(g.cam_pos.xyz - (p + vec3<f32>(0.0, cl.y, 0.0))));
    o.pix_hs_r = vec4<f32>(0.0, 1.0, v.w, 0.0);
    o.variant = variant;
    if (dist < r * 1.3) {
        o.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        o.wp = to;
        return o;
    }
    let fwd = to * inv_d;
    let rr = cross(fwd, g.cam_up.xyz);
    let r2 = dot(rr, rr);
    let rt = select(g.cam_right.xyz, rr * inverseSqrt(max(r2, 1.0e-12)), r2 > 1.0e-6);
    let up = cross(rt, fwd);
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;
    let half_size = r * 1.03 * inverseSqrt(max(1.0 - (r * r) / max(d2, 1.0e-6), 0.1));
    o.wp = to + (rt * corner.x + up * corner.y) * half_size;
    o.pos = to_clip(o.wp);
    o.pix_hs_r.x = r * g.cam_fwd.w * (inv_d / g.cam_up.w);
    o.pix_hs_r.y = hsv[ii];
    return o;
}

fn oct_decode(e: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) {
        let x = (1.0 - abs(v.y)) * select(-1.0, 1.0, v.x >= 0.0);
        let y = (1.0 - abs(v.x)) * select(-1.0, 1.0, v.y >= 0.0);
        v.x = x;
        v.y = y;
    }
    return v * inverseSqrt(max(dot(v, v), 1.0e-12));
}
fn hemi_encode(d: vec3<f32>) -> vec2<f32> {
    let inv_l = 1.0 / max(abs(d.x) + abs(d.y) + abs(d.z), 1.0e-6);
    let px = d.x * inv_l;
    let pz = d.z * inv_l;
    return vec2<f32>(px + pz, px - pz);
}
fn hemi_decode(e: vec2<f32>) -> vec3<f32> {
    let x = (e.x + e.y) * 0.5;
    let z = (e.x - e.y) * 0.5;
    let v = vec3<f32>(x, max(1.0 - abs(x) - abs(z), 0.0), z);
    return v * inverseSqrt(max(dot(v, v), 1.0e-12));
}

struct Smp { col: vec3<f32>, a: f32, n: vec3<f32>, leaf: f32, t: f32, ao: f32, sp: vec3<f32>, ok: bool }

fn sample_frame(variant: u32, cen: vec3<f32>, r: f32, fi: u32, fj: u32, o: vec3<f32>, d: vec3<f32>, march: bool, lod: f32, use_it: bool, need_ao: bool) -> Smp {
    var out: Smp;
    out.ok = false;
    if (!use_it) { return out; }
    let inv_k2 = 2.0 / f32(NG - 1u);
    let fdir = hemi_decode(vec2<f32>(f32(fi) * inv_k2 - 1.0, f32(fj) * inv_k2 - 1.0));
    var upref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(fdir.y) > 0.999) { upref = vec3<f32>(0.0, 0.0, -1.0); }
    let rr = cross(upref, fdir);
    let right = rr * inverseSqrt(max(dot(rr, rr), 1.0e-12));
    let up = cross(fdir, right);
    let denom = dot(d, fdir);
    if (abs(denom) < 1.0e-4) { return out; }
    let inv_r = 1.0 / r;
    let inv_denom = 1.0 / denom;
    let oc = o - cen;
    let cen_o_dot = -dot(oc, fdir);
    let p_scale = 0.5 * FPX * inv_r;
    let p_bias = 0.5 * FPX - 0.5;
    // px(h), py(h) are strictly linear in plane height h: hoist base + slope out of march & bisection loops
    let t_base = cen_o_dot * inv_denom;
    let rel_base = oc + d * t_base;
    let px_base = dot(rel_base, right) * p_scale + p_bias;
    let py_base = p_bias - dot(rel_base, up) * p_scale;
    let d_scale = inv_denom * p_scale;
    let dpx_dh = dot(d, right) * d_scale;
    let dpy_dh = -dot(d, up) * d_scale;
    let fpx_i = i32(FPX);
    let org = vec2<f32>(f32(fi), f32(fj)) * FPX;
    let org_i = vec2<i32>(i32(org.x), i32(org.y));

    var hh = 0.0;
    if (march) {
        let h_step = 2.0 * r * (1.0 / 28.0);
        let px_step = -dpx_dh * h_step;
        let py_step = -dpy_dh * h_step;
        var h = r;
        var px_m = px_base + dpx_dh * r;
        var py_m = py_base + dpy_dh * r;
        var prev_h = r;
        var lo = 0.0;
        var hi = 0.0;
        var found = false;
        var last_xy = vec2<i32>(-1, -1);
        var last_a = 0.0;
        var last_h_surf = -1.0e9;
        // Skip rays whose entire segment from h=+r to h=-r misses the [0, FPX) tile
        let px_end = px_m + px_step * 28.0;
        let py_end = py_m + py_step * 28.0;
        if (max(px_m, px_end) < -0.5 || min(px_m, px_end) > FPX - 0.5 || max(py_m, py_end) < -0.5 || min(py_m, py_end) > FPX - 0.5) {
            return out;
        }
        for (var s = 1; s <= 28; s++) {
            h -= h_step;
            px_m += px_step;
            py_m += py_step;
            let xi = i32(floor(px_m + 0.5));
            let yi = i32(floor(py_m + 0.5));
            if (xi >= 0 && yi >= 0 && xi < fpx_i && yi < fpx_i) {
                if (xi != last_xy.x || yi != last_xy.y) {
                    last_xy = vec2<i32>(xi, yi);
                    last_a = textureLoad(ndm_t, org_i + last_xy, variant, 0).a;
                    last_h_surf = (last_a * 2.0 - 1.0) * r;
                }
                if (last_a > 0.0 && h <= last_h_surf) {
                    found = true;
                    lo = h;
                    hi = prev_h;
                    break;
                }
            }
            prev_h = h;
        }
        if (!found) { return out; }
        for (var s = 0; s < 6; s++) {
            let mid = 0.5 * (lo + hi);
            let xi = i32(floor(px_base + dpx_dh * mid + 0.5));
            let yi = i32(floor(py_base + dpy_dh * mid + 0.5));
            var inside = false;
            if (xi >= 0 && yi >= 0 && xi < fpx_i && yi < fpx_i) {
                if (xi != last_xy.x || yi != last_xy.y) {
                    last_xy = vec2<i32>(xi, yi);
                    last_a = textureLoad(ndm_t, org_i + last_xy, variant, 0).a;
                    last_h_surf = (last_a * 2.0 - 1.0) * r;
                }
                inside = last_a > 0.0 && mid <= last_h_surf;
            }
            if (inside) { lo = mid; } else { hi = mid; }
        }
        hh = lo;
    } else if (lod < 1.2) {
        // mid-distance trees (> ~60 px): one parallax step through the (mip-filtered) baked depth, so both paths agree on where the surface is
        if (px_base >= 0.0 && py_base >= 0.0 && px_base <= FPX - 1.0 && py_base <= FPX - 1.0) {
            let rim0 = min(0.5 * exp2(lod), 0.5 * FPX - 0.5);
            let nd0 = textureSampleLevel(ndm_t, samp, (org + clamp(vec2<f32>(px_base, py_base) + 0.5, vec2<f32>(rim0), vec2<f32>(FPX - rim0))) * (1.0 / ATLAS), variant, lod);
            if (nd0.a > 0.0) { hh = (nd0.a * 2.0 - 1.0) * r; }
        }
    }
    let t = t_base + hh * inv_denom;
    let px = px_base + dpx_dh * hh;
    let py = py_base + dpy_dh * hh;
    if (px < -0.5 || py < -0.5 || px > FPX - 0.5 || py > FPX - 0.5) { return out; }
    // the filter must not reach into the neighbouring view on the sheet
    let rim = min(0.5 * exp2(lod), 0.5 * FPX - 0.5);
    let uv = (org + clamp(vec2<f32>(px, py) + 0.5, vec2<f32>(rim), vec2<f32>(FPX - rim))) * (1.0 / ATLAS);
    let al = textureSampleLevel(albedo_t, samp, uv, variant, lod);
    if (al.a <= 0.0) { return out; }
    let nd = textureSampleLevel(ndm_t, samp, uv, variant, lod);
    out.col = al.rgb;
    out.a = al.a;
    out.n = oct_decode(nd.rg * 2.0 - 1.0);
    out.leaf = nd.b;
    out.ao = 1.0;
    if (need_ao) { out.ao = textureSampleLevel(aux_t, samp, uv, variant, lod).r; }
    out.t = t;
    out.sp = o + d * t;
    out.ok = true;
    return out;
}

struct Contrib { pa: vec3<f32>, den: f32, nn: vec3<f32>, lf: f32, ao: f32, sp: vec3<f32> }
fn contrib(sm: Smp, wt: f32, tmin: f32, sigma: f32, march: bool) -> Contrib {
    var c: Contrib;
    if (!sm.ok) { return c; }
    var dw = 1.0;
    if (march) {
        let x = (sm.t - tmin) / sigma;
        dw = exp2(-x * x * 1.44269504);
    }
    let ww = wt * dw * sm.a;
    c.pa = sm.col * ww;
    c.den = ww;
    c.nn = sm.n * ww;
    c.lf = sm.leaf * ww;
    c.ao = sm.ao * ww;
    c.sp = sm.sp * ww;
    return c;
}

struct FO {
    @location(0) color: vec4<f32>,
}

@fragment
fn fs_tree(in: TV) -> FO {
    let dc = in.cs_t_dc.w;
    // mesh <-> impostor hand-over & far dither: discard before expensive impostor depth raymarching!
    let fade = fade_alpha(in.pos.xy, fade_in(MID0, MID1, dc));
    if (fade <= 0.0) { discard; }
    if (g.far.z > 0.5 && ign(in.pos.xy + vec2<f32>(37.0, 91.0)) < smoothstep(g.far.x, g.far.y, dc)) { discard; }

    let p = in.p_sc.xyz;
    let sc = in.p_sc.w;
    let c = in.cs_t_dc.x;
    let s = in.cs_t_dc.y;
    let tint_r = in.cs_t_dc.z;
    let pix = in.pix_hs_r.x;
    let hs = in.pix_hs_r.y;
    let r = in.pix_hs_r.z;
    let variant = in.variant;
    let cen = g.variants[variant].xyz;
    let tree_ao_k = pv(P_TREE_AO);
    let need_ao = tree_ao_k > 0.001;

    // world -> tree-local (yaw undone, scale undone)
    let ew = g.cam_pos.xyz - p;
    let o = vec3<f32>(c * ew.x - s * ew.z, ew.y, s * ew.x + c * ew.z) / sc;
    let dwr = in.wp;
    let dw = dwr * inverseSqrt(max(dot(dwr, dwr), 1.0e-12));
    let d = vec3<f32>(c * dw.x - s * dw.z, dw.y, s * dw.x + c * dw.z);
    let sun = vec3<f32>(c * g.sun.x - s * g.sun.z, g.sun.y, s * g.sun.x + c * g.sun.z);

    let ocr = o - cen;
    var tc = ocr * inverseSqrt(max(dot(ocr, ocr), 1.0e-12));
    tc.y = max(tc.y, 1.0e-3);
    tc = tc * inverseSqrt(max(dot(tc, tc), 1.0e-12));
    let e = hemi_encode(tc);
    let kmax = f32(NG - 1u);
    let gq = clamp((e * 0.5 + 0.5) * kmax, vec2<f32>(0.0), vec2<f32>(kmax - 1.0e-4));
    let i0 = min(u32(gq.x), NG - 2u);
    let j0 = min(u32(gq.y), NG - 2u);
    let fx = smoothstep(0.0, 1.0, gq.x - f32(i0));
    let fy = smoothstep(0.0, 1.0, gq.y - f32(j0));
    var wv = vec4<f32>((1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy);

    let march = pix > f32(g.info.z);
    if (!march && g.info.w == 1u) {
        if (wv.x >= max(wv.y, max(wv.z, wv.w))) {
            wv = vec4<f32>(1.0, 0.0, 0.0, 0.0);
        } else if (wv.y >= max(wv.z, wv.w)) {
            wv = vec4<f32>(0.0, 1.0, 0.0, 0.0);
        } else if (wv.z >= wv.w) {
            wv = vec4<f32>(0.0, 0.0, 1.0, 0.0);
        } else {
            wv = vec4<f32>(0.0, 0.0, 0.0, 1.0);
        }
    } else {
        // views that contribute almost nothing are skipped (saves most of the taps)
        wv = select(vec4<f32>(0.0), wv, wv > vec4<f32>(0.03));
        wv *= 1.0 / max(wv.x + wv.y + wv.z + wv.w, 1.0e-6);
    }
    let lod = max(log2(FPX / max(pix, 1.0)) - 0.4, 0.0);

    var pa = vec3<f32>(0.0);
    var den = 0.0;
    var nn = vec3<f32>(0.0);
    var lf = 0.0;
    var ao_s = 0.0;
    var sp_s = vec3<f32>(0.0);
    var alpha = 0.0;
    var tmin = 1.0e30;
    if (march) {
        var ord = array<u32, 4>(0u, 1u, 2u, 3u);
        if (wv[ord[0]] < wv[ord[1]]) { let tmp = ord[0]; ord[0] = ord[1]; ord[1] = tmp; }
        if (wv[ord[2]] < wv[ord[3]]) { let tmp = ord[2]; ord[2] = ord[3]; ord[3] = tmp; }
        if (wv[ord[0]] < wv[ord[2]]) { let tmp = ord[0]; ord[0] = ord[2]; ord[2] = tmp; }
        if (wv[ord[1]] < wv[ord[3]]) { let tmp = ord[1]; ord[1] = ord[3]; ord[3] = tmp; }
        if (wv[ord[1]] < wv[ord[2]]) { let tmp = ord[1]; ord[1] = ord[2]; ord[2] = tmp; }
        var sm_arr: array<Smp, 4>;
        var w_arr = vec4<f32>(0.0);
        var rem_w = wv.x + wv.y + wv.z + wv.w;
        var t_any = 1.0e30;
        for (var q = 0u; q < 4u; q++) {
            let k = ord[q];
            let wt = wv[k];
            if (wt <= 0.0) { break; }
            w_arr[q] = wt;
            let sm = sample_frame(variant, cen, r, i0 + (k & 1u), j0 + (k >> 1u), o, d, true, lod, true, need_ao);
            sm_arr[q] = sm;
            alpha += sm.a * wt;
            rem_w -= wt;
            if (alpha + rem_w < 0.3799) { discard; }
            if (sm.a > 0.5) { tmin = min(tmin, sm.t); } else if (sm.ok) { t_any = min(t_any, sm.t); }
        }
        if (alpha < 0.3799) { discard; }
        if (tmin > 1.0e29) { tmin = select(dot(cen - o, d), t_any, t_any < 1.0e29); }
        let sigma = r * 0.05;
        for (var q = 0u; q < 4u; q++) {
            let wt = w_arr[q];
            if (wt <= 0.0) { break; }
            let c = contrib(sm_arr[q], wt, tmin, sigma, true);
            pa += c.pa;
            den += c.den;
            nn += c.nn;
            lf += c.lf;
            ao_s += c.ao;
            sp_s += c.sp;
        }
    } else {
        // Accumulate immediately so only one Smp is live at a time (lower VGPR pressure for forest pixels).
        var t_any = 1.0e30;
        var rem_w = 1.0;
        for (var k = 0u; k < 4u; k++) {
            let wt = wv[k];
            if (wt <= 0.0) { continue; }
            rem_w -= wt;
            let sm = sample_frame(variant, cen, r, i0 + (k & 1u), j0 + (k >> 1u), o, d, false, lod, true, need_ao);
            if (!sm.ok) {
                if (alpha + rem_w < 0.3799) { discard; }
                continue;
            }
            alpha += sm.a * wt;
            if (alpha + rem_w < 0.3799) { discard; }
            if (sm.a > 0.5) { tmin = min(tmin, sm.t); } else { t_any = min(t_any, sm.t); }
            let ww = wt * sm.a;
            pa += sm.col * ww;
            den += ww;
            nn += sm.n * ww;
            lf += sm.leaf * ww;
            ao_s += sm.ao * ww;
            sp_s += sm.sp * ww;
        }
        if (alpha < 0.3799) { discard; }
        if (tmin > 1.0e29) { tmin = select(dot(cen - o, d), t_any, t_any < 1.0e29); }
    }
    let inv_den = 1.0 / max(den, 1.0e-6);
    let bao0 = ao_s * inv_den;
    let spl = sp_s * inv_den;   // blended surface point, tree-local
    var albedo = pa * inv_den;
    let leaf = lf * inv_den > 0.5;
    let n0 = nn * inverseSqrt(max(dot(nn, nn), 1.0e-12));
    let to_eye = tc;
    // per-tree colour variation and the live leaf controls (bark matches mesh.wgsl tint)
    lg_v = variant;
    lg_y = p.y;
    var thin = 1.0;
    if (leaf && leaf_gone(spl * sc, leaf_year(variant, tint_r, p.y).y)) {
        let off = smoothstep(50.0, 300.0, length(p - g.cam_pos.xyz));
        albedo = mix(vec3<f32>(0.100, 0.082, 0.068), vec3<f32>(0.074, 0.060, 0.050), off);
        thin = mix(0.50, 0.88, off);                                        // twigs only: most of the sky shows between them
    } else if (leaf) { albedo = leaf_grade(albedo, tint_r, p.xz); } else { albedo *= mix(vec3<f32>(0.90, 0.90, 0.86), vec3<f32>(1.08, 1.03, 0.94), tint_r * tint_r); }

    let tw = tmin * sc;
    let far_off = 0.5 * r * sc * smoothstep(0.9, 1.5, lod);
    let surf_w = p + vec3<f32>(c * spl.x + s * spl.z, spl.y, -s * spl.x + c * spl.z) * sc + g.sun.xyz * far_off;
    var vis = 0.0;
    if (hs > 0.002 && g.sun.y > -0.01) {
        var sv = 1.0;
        if (pv(P_SHADOW_STRENGTH) > 0.001) { sv = shadow_k(sun_vis_cheap(surf_w)); }
        vis = canopy_lit(sv, length(surf_w - g.cam_pos.xyz)) * hs;
    }
    var n = n0;
    if (dot(n0, to_eye) < 0.0) { n = -n0; }
    let ndl = max(dot(n, sun), 0.0);
    let gi = gi_at(surf_w, surf_w.y - p.y, n);
    let ambl = amb_of(gi, n);
    let bao = mix(1.0, bao0, tree_ao_k);
    var lit: vec3<f32>;
    if (leaf) {
        let direct = leaf_sun(n, sun);
        let sss = max(-dot(to_eye, sun), 0.0);
        var spec = 0.0;
        if (vis > 0.001) {
            let hv = sun + to_eye;
            let hl2 = dot(hv, hv);
            if (hl2 > 1.0e-6) {
                let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
                let n2 = ndh * ndh;
                let n4 = n2 * n2;
                let n8 = n4 * n4;
                let n16 = n8 * n8;
                let n32 = n16 * n16;
                spec = n4 * n8 * n16 * n32 * 0.35;
            }
        }
        lit = sun_col() * (direct + albedo_glow() * (sss * sss * sss * pv(P_LEAF_GLOW)) + spec * 0.5) * vis * (0.55 + 0.45 * bao) + leaf_amb_of(gi, n) * bao;
    } else {
        lit = (sun_col() * ndl * vis + (ambl * 1.1 + leaf_amb_of(gi, n) * 0.4) * bao) * 2.0;      // the atlas stores half the albedo
    }
    // crowns are darker low down and deeper inside the stand
    let hit_y = o.y + d.y * tmin - (cen.y - r);
    let ao = mix(1.0, 0.45 + 0.55 * smoothstep(0.0, 1.7 * r, hit_y), tree_ao_k);
    var col = albedo * lit * ao;

    col = fogged(col, tw, dw);
    var out: FO;
    out.color = vec4<f32>(col, smoothstep(0.38, 0.62, alpha) * fade * thin);
    return out;
}
