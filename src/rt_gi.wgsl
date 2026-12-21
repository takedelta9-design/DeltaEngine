// PHOTON WEAVE — Real-Time Hardware Vulkan Raytraced Multi-Bounce Global Illumination (rt_gi.rs).
// Maintains a toroidal world-space irradiance field (96x16x96) hugging the terrain.
// Uses 4-phase 3D time-slicing + temporal accumulation so every steady frame traces 1/4 of cells
// with VK_KHR_ray_query (4-6 rays/cell, ~147k-221k primary rays), converging smoothly to 32+ effective
// multi-bounce rays per cell against live trees, dynamic characters, terrain, and 3D cloud shadows.

struct RtGiVol {
    org: vec4<i32>, // xy = toroidal base column, z = frame tick, w = full reset flag
    old: vec4<i32>, // xy = previous base column, z = rays per cell, w = packed o_mod (x | y<<16)
}

@group(0) @binding(197) var<uniform> rvol: RtGiVol;
@group(0) @binding(198) var prev_up_t: texture_3d<f32>;
@group(0) @binding(199) var prev_dn_t: texture_3d<f32>;
@group(0) @binding(200) var raw_up_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(201) var raw_dn_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(202) var raw_up_t: texture_3d<f32>;
@group(0) @binding(203) var raw_dn_t: texture_3d<f32>;
@group(0) @binding(204) var out_up_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(205) var out_dn_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(206) var rtgi_smp: sampler;

fn col_world(s: vec2<i32>) -> vec2<i32> {
    let o_mod = vec2<i32>(rvol.old.w & 0xffff, (rvol.old.w >> 16u) & 0xffff);
    let d = s - o_mod;
    return rvol.org.xy + select(d, d + vec2<i32>(GI_N), d < vec2<i32>(0));
}

// Fast window heightfield lookup (avoids expensive analytic land_h inside RT GI inner loops)
fn gnd_y_fast(xz: vec2<f32>) -> f32 {
    let h = hmap_h(xz);
    return select(h, 0.0, h < -9000.0);
}

fn gnd_albedo_fast(xz: vec2<f32>, h: f32, slope: f32) -> vec3<f32> {
    if (h <= 0.1) { return vec3<f32>(0.025, 0.068, 0.082); }
    let patch_n = vnoise(xz * 0.015) * 0.6 + vnoise(xz * 0.06) * 0.4;
    let grass = mix(vec3<f32>(0.055, 0.105, 0.025), vec3<f32>(0.11, 0.14, 0.036), patch_n);
    let soil = vec3<f32>(0.14, 0.10, 0.062);
    let rock = vec3<f32>(0.20, 0.19, 0.18);
    let dry = clamp(pv(P_DRYNESS), 0.0, 1.0);
    var alb = mix(grass, vec3<f32>(0.28, 0.23, 0.095), dry * 0.8);
    alb = mix(alb, soil, smoothstep(0.25, 0.65, 1.0 - patch_n) * 0.45);
    alb = mix(alb, rock, smoothstep(0.28, 0.60, slope));
    let snow_l = lw_lines(xz).y;
    alb = mix(alb, vec3<f32>(0.78, 0.82, 0.88), smoothstep(-80.0, 80.0, h - snow_l) * (1.0 - smoothstep(0.32, 0.60, slope)));
    return alb;
}

// Fast previous-frame bounce radiance read (recursive multi-bounce!)
fn prev_radiance(wp: vec3<f32>, hy: f32, n: vec3<f32>) -> vec3<f32> {
    let inv_span = vec3<f32>(1.0 / (f32(GI_N) * GI_C), 1.0 / (f32(GI_H) * GI_V), 1.0 / (f32(GI_N) * GI_C));
    let a = vec3<f32>(wp.x, max(hy, 0.2), wp.z) * inv_span;
    let u = textureSampleLevel(prev_up_t, rtgi_smp, a, 0.0).rgb;
    let d = textureSampleLevel(prev_dn_t, rtgi_smp, a, 0.0).rgb;
    return mix(u, d, 0.5 + 0.5 * n.y);
}

// Golden-angle Fibonacci sphere direction using pre-rotated (c_phi, s_phi)
const GA_COS: f32 = -0.73736888; // cos(2.39996323)
const GA_SIN: f32 =  0.67549029; // sin(2.39996323)
fn fib_dir_cs(i: i32, inv_n: f32, c_phi: f32, s_phi: f32, z_jit: f32) -> vec3<f32> {
    let y = clamp(((f32(i) + 0.5 + (z_jit - 0.5) * 0.5) * inv_n) * 2.0 - 1.0, -0.995, 0.995);
    let r = sqrt(max(1.0 - y * y, 0.0));
    return vec3<f32>(c_phi * r, y, s_phi * r);
}

// Fast heightfield hit along downward rays (6 progressive steps + 1 refine step)
fn trace_gnd(o: vec3<f32>, d: vec3<f32>, tmax: f32) -> vec2<f32> {
    if (d.y >= -0.02) { return vec2<f32>(tmax, 0.0); }
    var t = 0.8;
    var tp = 0.0;
    for (var i = 0; i < 6; i++) {
        if (t > tmax) { break; }
        let p = o + d * t;
        let hy_raw = gnd_y_fast(p.xz);
        let hy = max(hy_raw, 0.0);
        if (p.y <= hy) {
            let m = 0.5 * (tp + t);
            let q = o + d * m;
            let hqm_raw = gnd_y_fast(q.xz);
            let hqm = max(hqm_raw, 0.0);
            if (q.y <= hqm) { return vec2<f32>(m, hqm_raw); }
            return vec2<f32>(t, hy_raw);
        }
        tp = t;
        t = t * 2.0 + 1.0;
    }
    return vec2<f32>(tmax, 0.0);
}

// Sample precomputed hill shadow (x) and cloud shadow (y) from land_t using rtgi_smp (binding 206)
fn rt_gi_land(xz: vec2<f32>) -> vec2<f32> {
    let q = xz - floor(g.cam_pos.xz);
    if (max(abs(q.x), abs(q.y)) < LAND_N * 0.5 - 2.0) {
        return textureSampleLevel(land_t, rtgi_smp, q * (1.0 / LAND_N) + 0.5, 0.0).xy;
    }
    return vec2<f32>(1.0);
}

var<workgroup> sh_col: array<vec2<f32>, 16>;

@compute @workgroup_size(4, 4, 4)
fn rt_gi_trace(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    // Bijection over 96x16x96 (GI_N divisible by 8) grouping identical (x&1, z&1) phase parity per workgroup:
    // 75% of workgroups uniformly retire on phase skip; 25% trace at 100% Wave32 SIMD occupancy (vs 25%).
    let s = vec3<i32>(
        i32(((wid.x >> 1u) << 3u) | (lid.x << 1u) | (wid.x & 1u)),
        i32((wid.y << 2u) | lid.y),
        i32(((wid.z >> 1u) << 3u) | (lid.z << 1u) | (wid.z & 1u)),
    );
    let in_bounds = s.x < GI_N && s.y < GI_H && s.z < GI_N;
    let full = rvol.org.w != 0;
    let c = col_world(s.xz);
    let entered = full || !(all(c >= rvol.old.xy) && all(c < rvol.old.xy + vec2<i32>(GI_N)));
    // 4-phase XZ time-slicing: traces 1/4 of cells per frame with crisp convergence (~1.0 ms on RX 7700S!)
    let phase = (c.x & 1) | ((c.y & 1) << 1);
    let active_phase = rvol.org.z & 3;
    let sx_min = i32(((wid.x >> 1u) << 3u) | (wid.x & 1u));
    let sz_min = i32(((wid.z >> 1u) << 3u) | (wid.z & 1u));
    let o_mod = vec2<i32>(rvol.old.w & 0xffff, (rvol.old.w >> 16u) & 0xffff);
    let no_wrap = (sx_min >= o_mod.x || sx_min + 6 < o_mod.x) && (sz_min >= o_mod.y || sz_min + 6 < o_mod.y);
    let c_wg_lo = col_world(vec2<i32>(sx_min, sz_min));
    let c_wg_hi = col_world(vec2<i32>(sx_min + 6, sz_min + 6));
    let wg_phase = (c_wg_lo.x & 1) | ((c_wg_lo.y & 1) << 1);
    let wg_all_old = !full && no_wrap && all(c_wg_lo >= rvol.old.xy) && all(c_wg_hi < rvol.old.xy + vec2<i32>(GI_N));
    if (wg_all_old && wg_phase != active_phase) {
        if (in_bounds) {
            textureStore(raw_up_w, s, textureLoad(prev_up_t, s, 0));
            textureStore(raw_dn_w, s, textureLoad(prev_dn_t, s, 0));
        }
        return;
    }

    let xz = (vec2<f32>(c) + 0.5) * GI_C;
    let sun = g.sun.xyz;
    let col_idx = lid.x | (lid.z << 2u);
    let li = lid.x | (lid.y << 2u) | (lid.z << 4u);
    if (li < 16u) {
        let lx = li & 3u;
        let lz = li >> 2u;
        let sx = i32(((wid.x >> 1u) << 3u) | (lx << 1u) | (wid.x & 1u));
        let sz = i32(((wid.z >> 1u) << 3u) | (lz << 1u) | (wid.z & 1u));
        let cc = col_world(vec2<i32>(sx, sz));
        let in_b = sx < GI_N && sz < GI_N;
        let ent = full || !(all(cc >= rvol.old.xy) && all(cc < rvol.old.xy + vec2<i32>(GI_N)));
        let ph = (cc.x & 1) | ((cc.y & 1) << 1);
        if (in_b && (ent || ph == active_phase)) {
            let xzc = (vec2<f32>(cc) + 0.5) * GI_C;
            let gy = max(gnd_y_fast(xzc), 0.0);
            var cl = 1.0 - 0.35 * pv(P_CLOUD_COVER);
            if (sun.y > -0.01) {
                cl = rt_gi_land(xzc).y;
            }
            sh_col[li] = vec2<f32>(gy, cl);
        }
    }
    workgroupBarrier();
    if (!in_bounds) { return; }

    var prev_u = vec4<f32>(0.0);
    var prev_d = vec4<f32>(0.0);
    if (!entered) {
        prev_u = textureLoad(prev_up_t, s, 0);
        prev_d = textureLoad(prev_dn_t, s, 0);
        if (phase != active_phase) {
            textureStore(raw_up_w, s, prev_u);
            textureStore(raw_dn_w, s, prev_d);
            return;
        }
    }

    let col_data = sh_col[col_idx];
    let gnd_y = col_data.x;
    let cell_cl = col_data.y;
    let cell_h = (f32(s.y) + 0.5) * GI_V;
    let origin = vec3<f32>(xz.x, gnd_y + cell_h, xz.y);
    let sun_e = sun_col();

    let hseed = hash_u(bitcast<u32>(c.x) * 73856093u ^ bitcast<u32>(c.y) * 19349663u ^ u32(s.y) * 83492791u ^ bitcast<u32>(rvol.org.z) * 2654435761u);
    let rot_a = f32(hseed & 4095u) * (6.2831853 / 4096.0);
    var c_phi = cos(rot_a);
    var s_phi = sin(rot_a);
    let z_jit = f32((hseed >> 12u) & 1023u) * (1.0 / 1024.0);
    let n_rays = select(max(rvol.old.z, 4), 4, full);
    let inv_n = 1.0 / f32(n_rays);

    let sun_lit = sun_e * cell_cl;
    // Modulate ambient sky bounce directly from 3D volumetric cloud shadow & sun warmth (g.amb_sky already includes P_SKY_POWER)
    let cloud_sky_tint = mix(g.amb_sky.rgb * 0.62, g.amb_sky.rgb * 1.12 + sun_e * 0.03, cell_cl);

    var sum_up = vec3<f32>(0.0);
    var w_up = 0.0;
    var sum_dn = vec3<f32>(0.0);
    var open_dn = 0.0;
    var w_dn = 0.0;

    // Bounds-check recursive bounces against the previous volume window so newly entered border columns don't read stale wrapped texels
    let old_c = (vec2<f32>(rvol.old.xy) + f32(GI_N) * 0.5) * GI_C;
    let vol_lim = vec2<f32>(f32(GI_N) * GI_C * 0.5 - 4.0);

    for (var i = 0; i < n_rays; i++) {
        let dir = fib_dir_cs(i, inv_n, c_phi, s_phi, z_jit);
        let nc = c_phi * GA_COS - s_phi * GA_SIN;
        let ns = s_phi * GA_COS + c_phi * GA_SIN;
        c_phi = nc;
        s_phi = ns;
        let tmax = 58.0;
        var t_gnd = tmax;
        var hy_pre = 0.0;
        if (dir.y < -0.02) {
            let g_hit = trace_gnd(origin, dir, tmax);
            t_gnd = g_hit.x;
            hy_pre = g_hit.y;
        }
        let t_lim = min(tmax, t_gnd);
        let thit = trace_tlas_ray(origin, dir, 0.25, t_lim, 0xffu);
        let hit_gnd = !thit.hit && t_gnd < tmax - 0.1;

        var rad = vec3<f32>(0.0);
        var escaped = false;

        if (thit.hit) {
            // Tree crown (kind==1), trunk (kind==3), or dynamic Player/Hero NPC (kind==2) hit
            let hit_gy = gnd_y_fast(thit.pos.xz);
            let ndl = max(dot(thit.nrm, sun), 0.0);
            let thru = select(0.0, 0.55 * max(dot(-dir, sun), 0.0), thit.kind == 1u);
            let direct_w = ndl + thru;
            var sv = 0.0;
            if (sun.y > -0.01 && direct_w > 0.002) {
                let h_ll = rt_gi_land(thit.pos.xz);
                let hs = max(h_ll.x, smoothstep(10.0, 28.0, thit.pos.y - hit_gy));
                if (h_ll.y > 0.01 && hs > 0.002) {
                    let bias = select(select(thit.nrm * 0.14, sun * 0.20, ndl <= 0.0 && thit.kind == 1u), -dir * 0.10 + sun * 0.04, thit.kind == 2u);
                    sv = sun_vis_cheap(thit.pos + bias) * hs * h_ll.y;
                }
            }
            let direct = sun_e * (direct_w * sv);
            var bounce = g.amb_sky.rgb * 0.45;
            if (!full && all(abs(thit.pos.xz - old_c) < vol_lim)) {
                bounce = prev_radiance(thit.pos, thit.pos.y - hit_gy, thit.nrm) * 0.62;
            }
            rad = thit.alb * (direct + bounce);
        } else if (hit_gnd) {
            // Terrain hit (fast biome albedo)
            let hp = origin + dir * t_gnd;
            let e = 2.5;
            let hy0 = hy_pre;
            let gn = normalize(vec3<f32>(hy0 - gnd_y_fast(hp.xz + vec2<f32>(e, 0.0)), e, hy0 - gnd_y_fast(hp.xz + vec2<f32>(0.0, e))));
            let alb = gnd_albedo_fast(hp.xz, hy0, 1.0 - gn.y);
            let ndl = max(dot(gn, sun), 0.0);
            var sv = 0.0;
            if (sun.y > -0.01 && ndl > 0.002) {
                let h_ll = rt_gi_land(hp.xz);
                if (h_ll.y > 0.01 && h_ll.x > 0.002) {
                    sv = sun_vis_cheap(hp + gn * 0.20) * h_ll.x * h_ll.y;
                }
            }
            let direct = sun_e * (ndl * sv);
            var bounce = g.amb_sky.rgb * 0.55;
            if (!full && all(abs(hp.xz - old_c) < vol_lim)) {
                bounce = prev_radiance(hp, 0.5, gn) * 0.60;
            }
            rad = alb * (direct + bounce);
        } else {
            // Escaped to open sky — cloud-modulated ambient skylight (warm sunlit cumulus vs cool storm deck)
            escaped = true;
            if (dir.y > -0.05) {
                let h_mix = clamp(dir.y * 1.4, 0.0, 1.0);
                let horizon = mix(cloud_sky_tint, g.amb_gnd.rgb * 2.0 + cloud_sky_tint * 0.8, 0.45);
                let sg = max(dot(dir, sun), 0.0);
                let sg2 = sg * sg;
                let sun_glow = sun_lit * (0.14 * (sg2 * sg2 * sg2));
                rad = mix(horizon, cloud_sky_tint * 1.15, h_mix) + sun_glow;
            } else {
                rad = g.amb_gnd.rgb;
            }
        }

        rad = min(select(vec3<f32>(0.0), rad, rad > vec3<f32>(0.0)), vec3<f32>(6.0));
        if (dir.y >= 0.0) {
            let wt = max(dir.y, 0.08);
            sum_dn += rad * wt;
            open_dn += select(0.0, wt, escaped);
            w_dn += wt;
        } else {
            let wt = max(-dir.y, 0.08);
            sum_up += rad * wt;
            w_up += wt;
        }
    }

    let inv_wd = 1.0 / max(w_dn, 1e-4);
    let new_u = select(g.amb_gnd.rgb, sum_up * (1.0 / max(w_up, 1e-4)), w_up > 0.0);
    let new_d = select(cloud_sky_tint * 0.82, sum_dn * inv_wd, w_dn > 0.0);
    let new_open = select(0.5, open_dn * inv_wd, w_dn > 0.0);

    let alpha = select(0.28, 1.0, entered);
    let out_u = mix(prev_u.rgb, new_u, alpha);
    let out_d = mix(prev_d, vec4<f32>(new_d, new_open), alpha);

    textureStore(raw_up_w, s, vec4<f32>(out_u, 1.0));
    textureStore(raw_dn_w, s, out_d);
}

var<workgroup> sh_u: array<vec2<u32>, 216>;
var<workgroup> sh_d: array<vec2<u32>, 216>;

fn pack4(v: vec4<f32>) -> vec2<u32> { return vec2<u32>(pack2x16float(v.xy), pack2x16float(v.zw)); }
fn unpack4(p: vec2<u32>) -> vec4<f32> { return vec4<f32>(unpack2x16float(p.x), unpack2x16float(p.y)); }
fn sh_i(x: u32, y: u32, z: u32) -> u32 { return (z * 6u + y) * 6u + x; }
fn gi_bilat_w(lum0: f32, inv_lum0: f32, lum1: f32, base_k: f32) -> f32 {
    let inv_min = max(inv_lum0, 1.0 / (max(lum1, 0.0) + 0.15));
    return exp2(base_k - abs(lum1 - lum0) * (0.65 * 1.44269504) * inv_min);
}

// Bilateral 3D spatial filter across toroidal neighbors: suppresses MC noise while preserving crisp canopy/clearing contrast
@compute @workgroup_size(4, 4, 4)
fn rt_gi_relax(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    let p = vec3<i32>(gid);
    let in_bounds = p.x < GI_N && p.y < GI_H && p.z < GI_N;
    let lx1 = lid.x + 1u;
    let ly1 = lid.y + 1u;
    let lz1 = lid.z + 1u;
    var cu0 = vec4<f32>(0.0);
    var cd0 = vec4<f32>(0.0);
    if (in_bounds) {
        cu0 = textureLoad(raw_up_t, p, 0);
        cd0 = textureLoad(raw_dn_t, p, 0);
        let c_idx = sh_i(lx1, ly1, lz1);
        sh_u[c_idx] = pack4(cu0);
        sh_d[c_idx] = pack4(cd0);
    }
    // 64 interior + 96 face halo loads flattened: 1 xz-face load per thread + 1 y-face load on threads 0..31 (zero corner stalls)
    let base = vec3<i32>(wid) * 4;
    let li = lid.x | (lid.y << 2u) | (lid.z << 4u);
    let f = li >> 4u;
    let u = i32(li & 3u);
    let v = i32((li >> 2u) & 3u);
    let u1 = u32(u + 1);
    let v1 = u32(v + 1);
    if (base.x < GI_N && base.y < GI_H && base.z < GI_N) {
        var q: vec3<i32>;
        var h_idx: u32;
        if (f == 0u) {
            q = vec3<i32>(select(base.x - 1, GI_N - 1, base.x == 0), base.y + u, base.z + v);
            h_idx = sh_i(0u, u1, v1);
        } else if (f == 1u) {
            q = vec3<i32>(select(base.x + 4, 0, base.x + 4 >= GI_N), base.y + u, base.z + v);
            h_idx = sh_i(5u, u1, v1);
        } else if (f == 2u) {
            q = vec3<i32>(base.x + u, base.y + v, select(base.z - 1, GI_N - 1, base.z == 0));
            h_idx = sh_i(u1, v1, 0u);
        } else {
            q = vec3<i32>(base.x + u, base.y + v, select(base.z + 4, 0, base.z + 4 >= GI_N));
            h_idx = sh_i(u1, v1, 5u);
        }
        sh_u[h_idx] = pack4(textureLoad(raw_up_t, q, 0));
        sh_d[h_idx] = pack4(textureLoad(raw_dn_t, q, 0));
        if (li < 32u) {
            if (f == 0u) {
                q = vec3<i32>(base.x + u, max(base.y - 1, 0), base.z + v);
                h_idx = sh_i(u1, 0u, v1);
            } else {
                q = vec3<i32>(base.x + u, min(base.y + 4, GI_H - 1), base.z + v);
                h_idx = sh_i(u1, 5u, v1);
            }
            sh_u[h_idx] = pack4(textureLoad(raw_up_t, q, 0));
            sh_d[h_idx] = pack4(textureLoad(raw_dn_t, q, 0));
        }
    }
    workgroupBarrier();
    if (!in_bounds) { return; }

    let lum_d0 = luma(cd0.rgb);
    let lum_u0 = luma(cu0.rgb);
    let inv_lum_d = 1.0 / max(lum_d0 + 0.15, 0.15);
    let inv_lum_u = 1.0 / max(lum_u0 + 0.15, 0.15);
    let open0 = cd0.a;

    var cu = cu0 * 4.0;
    var cd = cd0 * 4.0;
    var wu = 4.0;
    var wd = 4.0;

    // Unrolled 6-neighbor bilateral taps (stronger horizontal edge preservation prevents clearing light leaking into shade)
    let kh = 3.2 * 1.44269504;
    let kv = 2.0 * 1.44269504;
    var ni = sh_i(lx1 + 1u, ly1, lz1);
    var nu = unpack4(sh_u[ni]);
    var nd = unpack4(sh_d[ni]);
    var base_k = -abs(nd.a - open0) * kh;
    var w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    var w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    ni = sh_i(lx1 - 1u, ly1, lz1);
    nu = unpack4(sh_u[ni]); nd = unpack4(sh_d[ni]);
    base_k = -abs(nd.a - open0) * kh;
    w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    ni = sh_i(lx1, ly1, lz1 + 1u);
    nu = unpack4(sh_u[ni]); nd = unpack4(sh_d[ni]);
    base_k = -abs(nd.a - open0) * kh;
    w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    ni = sh_i(lx1, ly1, lz1 - 1u);
    nu = unpack4(sh_u[ni]); nd = unpack4(sh_d[ni]);
    base_k = -abs(nd.a - open0) * kh;
    w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    ni = sh_i(lx1, ly1 + 1u, lz1);
    nu = unpack4(sh_u[ni]); nd = unpack4(sh_d[ni]);
    base_k = -abs(nd.a - open0) * kv;
    w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    ni = sh_i(lx1, ly1 - 1u, lz1);
    nu = unpack4(sh_u[ni]); nd = unpack4(sh_d[ni]);
    base_k = -abs(nd.a - open0) * kv;
    w_d = gi_bilat_w(lum_d0, inv_lum_d, luma(nd.rgb), base_k);
    w_u = gi_bilat_w(lum_u0, inv_lum_u, luma(nu.rgb), base_k);
    cu += nu * w_u; cd += nd * w_d; wu += w_u; wd += w_d;

    textureStore(out_up_w, p, cu * (1.0 / wu));
    textureStore(out_dn_w, p, cd * (1.0 / wd));
}
