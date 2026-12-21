// PHOTON WEAVE — Adaptive Half-to-4x Resolution Hardware Vulkan RT Reflections (rt_refl.rs).
// P_REFL_SCALE selects live ray density:
//   0.5x Half  : 1 ray per 2x2 pixel block, bilateral temporal resolve
//   1.0x Native: 1 hardware RT reflection ray per water/wet pixel
//   2.0x Super : 2 stratified jittered GGX RT rays per pixel
//   4.0x Ultra : 4 stratified 2x2 sub-pixel jittered GGX RT rays per pixel
// Reflects real trees, dynamic characters/Hero NPCs, terrain cliffs/beaches, and live 3D volumetric clouds.

@group(0) @binding(46) var pre_d: texture_depth_multisampled_2d;
@group(0) @binding(197) var refl_prev: texture_2d<f32>;
@group(0) @binding(198) var refl_out: texture_storage_2d<rgba16float, write>;
@group(0) @binding(199) var refl_smp: sampler;

fn refl_gnd(xz: vec2<f32>) -> f32 {
    let h = hmap_h(xz);
    return select(h, 0.0, h < -9000.0);
}

fn refl_sun_ll(p: vec3<f32>) -> f32 {
    let q = p.xz - floor(g.cam_pos.xz);
    if (max(abs(q.x), abs(q.y)) < LAND_N * 0.5 - 2.0) {
        let ll = textureSampleLevel(land_t, gi_s, q * (1.0 / LAND_N) + 0.5, 0.0).xy;
        return ll.x * ll.y;
    }
    return cloud_shadow_far(p);
}

// Fast heightfield raymarch for distant mountain, cliff & shoreline reflections
fn trace_refl_terrain(o: vec3<f32>, d: vec3<f32>, tmax: f32, ymax: f32, h_start: f32) -> f32 {
    var t = 1.5;
    var tp = 0.0;
    var gp = max(o.y - max(h_start, 0.0), 0.0);
    for (var i = 0; i < 18; i++) {
        if (t > tmax) { break; }
        let p = o + d * t;
        if (p.y > ymax && d.y >= 0.0) { break; }
        let hy = max(refl_gnd(p.xz), 0.0);
        let g = p.y - hy;
        if (g < 0.0) {
            var lo = tp;
            var hi = t;
            var g_lo = gp;
            var g_hi = g;
            for (var j = 0; j < 3; j++) {
                let m = 0.5 * (lo + hi);
                let q = o + d * m;
                let gm = q.y - max(refl_gnd(q.xz), 0.0);
                if (gm < 0.0) { hi = m; g_hi = gm; } else { lo = m; g_lo = gm; }
            }
            return mix(lo, hi, clamp(g_lo / max(g_lo - g_hi, 1.0e-5), 0.0, 1.0));
        }
        tp = t;
        gp = g;
        t = t * 1.38 + 3.0;
    }
    return tmax;
}

fn refl_sample_wave_n(wp: vec3<f32>, dist: f32, wl: f32, depth: f32) -> vec3<f32> {
    let sea = abs(wl) < 0.001;
    let wh = pv(P_WAVES);
    let calm = smoothstep(0.05, 3.0, depth);
    var bands = vec3<f32>(wh * calm) * sea_gust(wp.xz);
    if (!sea) { bands *= vec3<f32>(0.0, 0.25, 0.48); }
    let fp = max(dist * 0.0025, 0.08);
    let gx = vec2<f32>(fp, 0.0);
    let gy = vec2<f32>(0.0, fp);
    let sf = sea_surf(wp.xz - g.org.xy, gx, gy, bands);
    // Slightly soften micro-ripples so reflected trees, characters & clouds stay readable
    let s = sf.xy * 0.75;
    return normalize(vec3<f32>(-s.x, 1.0, -s.y));
}

fn fogged_from(col: vec3<f32>, y_start: f32, dist: f32, d: vec3<f32>) -> vec3<f32> {
    if (dist < 20.0) { return col; }
    let y0 = max(y_start, 0.0);
    var l = dist;
    if (d.y < -1e-5) { l = min(l, y0 / -d.y); }
    if (l <= 0.001) { return col; }
    let a = air_scatter(y0, d, l, 2);
    return col * a.tr + a.ins;
}

struct ReflHit { col: vec3<f32>, is_sky: bool }

fn trace_one_refl(
    wp: vec3<f32>, rdir: vec3<f32>, n_base: vec3<f32>, is_water: bool,
    sky_o: vec3<f32>, h_start: f32, ymax: f32,
    to_tlas: vec2<f32>, to_tlas2: f32, r2: f32, max_reach2: f32,
    has_sky: bool, sky_cache: vec3<f32>,
) -> ReflHit {
    var d = rdir;
    if (is_water && d.y < 0.012) {
        d = normalize(vec3<f32>(d.x, 0.012, d.z));
    }
    let tmax_t = 420.0;
    let tmax_g = 2600.0;
    // Exact circumscribed-disc + max-reach test: skip TLAS rays missing the disc or beyond tmax_t
    let proj = dot(to_tlas, d.xz);
    let perp = to_tlas.x * d.z - to_tlas.y * d.x;
    var thit = RtTlasHit(false, tmax_t, 0u, wp + d * tmax_t, vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0));
    if (to_tlas2 <= r2 || (to_tlas2 <= max_reach2 && proj > 0.0 && perp * perp <= r2 * dot(d.xz, d.xz))) {
        thit = trace_tlas_ray(wp + n_base * 0.12, d, 0.16, tmax_t, 0xffu);
    }
    let t_org = wp + n_base * 0.15;
    let gnd_max = select(tmax_g, thit.t, thit.hit);
    var t_gnd = tmax_g;
    if (t_org.y <= ymax || d.y < 0.0) {
        let g_reach = select(gnd_max, min(gnd_max, (ymax - t_org.y) * (1.0 / d.y)), d.y > 0.001 && t_org.y < ymax);
        if (g_reach > 1.5) {
            let t_try = trace_refl_terrain(t_org, d, g_reach, ymax, h_start);
            if (t_try < g_reach) { t_gnd = t_try; }
        }
    }

    if (t_gnd < thit.t && t_gnd < tmax_g - 1.0) {
        let hp = t_org + d * t_gnd;
        let e = max(t_gnd * 0.005, 0.75);
        let h0 = refl_gnd(hp.xz);
        let n = normalize(vec3<f32>(h0 - refl_gnd(hp.xz + vec2<f32>(e, 0.0)), e, h0 - refl_gnd(hp.xz + vec2<f32>(0.0, e))));
        let slope = 1.0 - n.y;
        let shore = 1.0 - smoothstep(0.0, 4.0, h0);
        let rock = smoothstep(0.18, 0.42, slope);
        let ln = lw_lines(hp.xz);
        let forest_w = smoothstep(4.0, 18.0, h0) * (1.0 - smoothstep(ln.x - 80.0, ln.x + 20.0, h0)) * (1.0 - smoothstep(0.24, 0.44, slope));
        var alb = mix(vec3<f32>(0.06, 0.10, 0.03), vec3<f32>(0.36, 0.31, 0.22), shore);
        alb = mix(alb, vec3<f32>(0.042, 0.075, 0.024) * (0.8 + 0.4 * vnoise(hp.xz * 0.02)), forest_w * 0.72);
        alb = mix(alb, vec3<f32>(0.20, 0.19, 0.18), rock);
        let snow_w = smoothstep(-60.0, 80.0, h0 - ln.y) * (1.0 - smoothstep(0.32, 0.58, slope));
        alb = mix(alb, vec3<f32>(0.78, 0.82, 0.88), snow_w);
        let ndl = max(dot(n, g.sun.xyz), 0.0);
        var direct_ll = 0.0;
        var sv = 1.0;
        if (ndl > 0.0 && g.sun.y > -0.01) {
            direct_ll = refl_sun_ll(hp);
            if (t_gnd < 240.0 && direct_ll > 0.002) {
                sv = sun_vis_cheap(hp + n * 0.2);
            }
        }
        let gi = gi_at(hp, 1.0, n);
        let lit = alb * (sun_col() * (ndl * sv * direct_ll) + amb_of(gi, n));
        return ReflHit(fogged_from(lit, t_org.y, t_gnd, d), false);
    }

    if (thit.hit) {
        let ndl = max(dot(thit.nrm, g.sun.xyz), 0.0);
        let sss = select(0.0, 0.35 * max(dot(-d, g.sun.xyz), 0.0), thit.kind == 1u);
        let direct_w = ndl + sss;
        var cl = 0.0;
        var sv = 0.0;
        if (direct_w > 0.002 && g.sun.y > -0.01) {
            cl = refl_sun_ll(thit.pos);
            if (cl > 0.002) {
                let bias = select(select(thit.nrm * 0.14, g.sun.xyz * 0.20, ndl <= 0.0 && thit.kind == 1u), -d * 0.10 + g.sun.xyz * 0.04, thit.kind == 2u);
                sv = sun_vis_cheap(thit.pos + bias);
            }
        }
        var hy = 1.0;
        if (max(abs(thit.pos.x - g.cam_pos.x), abs(thit.pos.z - g.cam_pos.z)) < 165.0) {
            hy = max(thit.pos.y - refl_gnd(thit.pos.xz), 0.2);
        }
        let gi = gi_at(thit.pos, hy, thit.nrm);
        let a_c = select(amb_of(gi, thit.nrm), leaf_amb_of(gi, thit.nrm), thit.kind == 1u);
        let lit = thit.alb * (sun_col() * (direct_w * sv * cl) + a_c);
        return ReflHit(fogged_from(lit, wp.y + n_base.y * 0.12, thit.t, d), false);
    }

    // Sky miss -> physical atmosphere + LIVE 3D volumetric clouds (cached across spp sub-rays)
    if (has_sky) { return ReflHit(sky_cache, true); }
    var sky = sky_air(d, 3);
    let cl = cloud_layer_fast(sky_o, d);
    if (cl.a > 0.005) {
        let f = exp2(-cl.t * ((BETA_R.g * pv(P_AIR) + BETA_M * pv(P_HAZE)) * (0.30 * 1.44269504)));
        sky = mix(sky, cl.col, cl.a * f);
    }
    return ReflHit(sky, true);
}

fn refl_store_val(px: vec2<i32>, dim: vec2<i32>, half_res: bool, v: vec4<f32>) {
    textureStore(refl_out, px, v);
    if (half_res) {
        let rx = px.x + 1 < dim.x;
        let ry = px.y + 1 < dim.y;
        if (rx) { textureStore(refl_out, vec2<i32>(px.x + 1, px.y), v); }
        if (ry) { textureStore(refl_out, vec2<i32>(px.x, px.y + 1), v); }
        if (rx && ry) { textureStore(refl_out, px + vec2<i32>(1, 1), v); }
    }
}

@compute @workgroup_size(8, 8)
fn rt_refl_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dim_u = textureDimensions(refl_out);
    let dim = vec2<i32>(dim_u);
    let scale = pv(P_REFL_SCALE);
    let half_res = scale <= 0.75;
    if (half_res) {
        // Pack active 0.5x rays into contiguous lower workgroups so Wave32/64 runs at full SIMD occupancy
        let half_dim = (dim_u + vec2<u32>(1u)) >> vec2<u32>(1u);
        if (gid.x >= half_dim.x || gid.y >= half_dim.y) { return; }
    } else if (gid.x >= dim_u.x || gid.y >= dim_u.y) {
        return;
    }

    let px = select(vec2<i32>(gid.xy), vec2<i32>(gid.xy << vec2<u32>(1u)), half_res);
    let z = textureLoad(pre_d, px, 0);
    if (z <= 0.0) {
        refl_store_val(px, dim, half_res, vec4<f32>(0.0));
        return;
    }

    let size = vec2<f32>(dim_u);
    let inv_size = 1.0 / size;
    let uv = (vec2<f32>(px) + 0.5) * inv_size;
    let ndc = uv * 2.0 - 1.0;
    let rx_s = 2.0 * g.cam_right.w * inv_size.x;
    let ry_s = -2.0 * g.cam_up.w * inv_size.y;
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((ndc.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((ndc.y + g.jit.y) * g.cam_up.w);
    let dist_z = 0.1 / max(z, 1e-7);
    let rel = rel_at(ray, max(z, 1e-7));
    let wp = world_of(rel);
    let rl2 = dot(ray, ray);
    let inv_rl = inverseSqrt(rl2);
    let dist = rl2 * inv_rl * dist_z;

    let wet_p = pv(P_WETNESS);
    let sea_ceil = max(1.2, 0.8 + pv(P_WAVES) * 1.1);
    let is_wet = wet_p > 0.03 && dist < 260.0 && wp.y > 0.0;
    if (!is_wet && wp.y > sea_ceil && dist >= 1800.0) {
        refl_store_val(px, dim, half_res, vec4<f32>(0.0));
        return;
    }

    let d = ray * inv_rl;
    // Check neighbor depth flatness BEFORE refl_gnd() so dry sloped terrain skips 4 hmap loads
    var is_flat_water = false;
    if (wp.y > sea_ceil && dist < 1800.0) {
        let max_px = dim - 1;
        let sx_off = select(1, -1, px.x >= max_px.x);
        let sy_off = select(1, -1, px.y >= max_px.y);
        let zx = textureLoad(pre_d, vec2<i32>(max(px.x + sx_off, 0), px.y), 0);
        let zy = textureLoad(pre_d, vec2<i32>(px.x, max(px.y + sy_off, 0)), 0);
        if (zx > 0.0 && zy > 0.0) {
            let wx_y = g.cam_pos.y + (ray.y + g.cam_right.y * rx_s * f32(sx_off)) * (0.1 / max(zx, 1e-7));
            let wy_y = g.cam_pos.y + (ray.y + g.cam_up.y * ry_s * f32(sy_off)) * (0.1 / max(zy, 1e-7));
            let flat_tol = 0.02 + dist * 0.0005;
            is_flat_water = abs(wx_y - wp.y) < flat_tol && abs(wy_y - wp.y) < flat_tol;
        }
    }
    if (!is_wet && wp.y > sea_ceil && !is_flat_water) {
        refl_store_val(px, dim, half_res, vec4<f32>(0.0));
        return;
    }
    let h_at_wp = refl_gnd(wp.xz);
    // Ocean sits near y = 0 with FFT-displaced crests in pre_d up to sea_ceil; lakes/rivers sit on a flat plane above the terrain bed
    let is_sea = wp.y <= sea_ceil && h_at_wp < 0.35 && wp.y > h_at_wp + 0.02 && g.cam_pos.y > wp.y && dist < 4500.0;
    var is_inland_water = false;
    if (!is_sea && is_flat_water && wp.y > h_at_wp + 0.14) {
        let th_wp = terrain_h(wp.xz);   // (the maps of the made world know every river and lake)
        is_inland_water = th_wp < water_y && wp.y > th_wp + 0.02;
    }
    let is_water = is_sea || is_inland_water;
    if (!is_water && !is_wet) {
        refl_store_val(px, dim, half_res, vec4<f32>(0.0));
        return;
    }

    let wl = select(wp.y, 0.0, is_sea);
    let surf_wp = wp;
    let surf_dist = dist;
    var n_base: vec3<f32>;
    if (is_water) {
        n_base = refl_sample_wave_n(surf_wp, surf_dist, wl, max(max(wp.y, wl) - h_at_wp, 0.05));
    } else {
        let ew = 0.75;
        n_base = normalize(vec3<f32>(h_at_wp - refl_gnd(surf_wp.xz + vec2<f32>(ew, 0.0)), ew, h_at_wp - refl_gnd(surf_wp.xz + vec2<f32>(0.0, ew))));
        // Fresnel early-out matching ground.wgsl wetk cutoff (skip rays discarded on near-vertical views)
        let omdv = 1.0 - max(dot(n_base, -d), 0.0);
        let omdv2 = omdv * omdv;
        if (wet_p * (1.0 - 0.187 * wet_p) * (omdv2 * omdv2) <= 0.002) {
            refl_store_val(px, dim, half_res, vec4<f32>(0.0));
            return;
        }
    }

    // Determine ray count for 0.5x / 1x / 2x / 4x supersampled RT reflections
    var spp = 1;
    var inv_spp = 1.0;
    if (scale > 3.0) { spp = 4; inv_spp = 0.25; }
    else if (scale > 1.5) { spp = 2; inv_spp = 0.5; }

    let sky_o = vec3<f32>(g.cam_pos.x, min(g.cam_pos.y, 260.0), g.cam_pos.z);
    let seed = ray_seed(vec2<f32>(px));
    let spread = select(0.012, 0.0045, is_water);

    let ymax = g.sun_rad.w + 2.0;
    let to_tlas = g.rt.xy - surf_wp.xz;
    let to_tlas2 = dot(to_tlas, to_tlas);
    let tlas_r = g.rt.z + 24.0;
    let r2 = 2.0 * tlas_r * tlas_r;
    let max_reach = 420.0 + 1.4142136 * tlas_r;
    let max_reach2 = max_reach * max_reach;
    let h_start = h_at_wp;

    // Defer rdx/rdy vec3 construction until after early-outs to lower VGPR live ranges
    let rdx = g.cam_right.xyz * (rx_s * 0.5);
    let rdy = g.cam_up.xyz * (ry_s * 0.5);
    var acc = vec3<f32>(0.0);
    var has_sky = false;
    var sky_cache = vec3<f32>(0.0);
    for (var s = 0; s < spp; s++) {
        // Stratified 2x2 sub-pixel / lobe jitter (diagonal 2-sample pattern for spp == 2)
        let sx = f32(s & 1) * 0.5;
        let sy = select(f32(s >> 1u) * 0.5, f32(s & 1) * 0.5, spp == 2);
        let j = vec2<f32>(fract(seed.x + sx) - 0.5, fract(seed.y + sy) - 0.5);
        let j_ray = normalize(ray + rdx * j.x + rdy * j.y);
        let jn = normalize(n_base + vec3<f32>(j.x, 0.0, j.y) * spread);
        let rdir = reflect(j_ray, jn);
        let rh = trace_one_refl(surf_wp, rdir, n_base, is_water, sky_o, h_start, ymax, to_tlas, to_tlas2, r2, max_reach2, has_sky, sky_cache);
        if (rh.is_sky && !has_sky) { has_sky = true; sky_cache = rh.col; }
        acc += min(select(vec3<f32>(0.0), rh.col, rh.col > vec3<f32>(0.0)), vec3<f32>(16.0));
    }
    let cur = acc * inv_spp;

    // Temporal reprojection resolve for rock-solid flicker-free reflections at 0.5x..4x
    var final_c = cur;
    if (g.jit.w < 0.5) {
        let pclip = g.prev_rel * vec4<f32>(rel, 1.0);
        if (pclip.w > 0.0) {
            let inv_w = 1.0 / pclip.w;
            let puv = vec2<f32>(pclip.x * inv_w * 0.5 + 0.5, 0.5 - pclip.y * inv_w * 0.5);
            if (all(puv > vec2<f32>(0.002)) && all(puv < vec2<f32>(0.998))) {
                let hist = textureSampleLevel(refl_prev, refl_smp, puv, 0.0);
                if (hist.a > 0.1) {
                    // Un-premultiply linear-filtered edge history against zero non-reflective neighbors
                    let hist_rgb = hist.rgb * (1.0 / hist.a);
                    // Symmetric variance clamp prevents ghosting trails when waves or characters move rapidly
                    let tol = cur * 0.45 + vec3<f32>(0.08);
                    let clamped = clamp(hist_rgb, max(cur - tol, vec3<f32>(0.0)), cur + tol);
                    let alpha = select(0.22, 0.18, spp >= 4);
                    final_c = mix(clamped, cur, alpha);
                }
            }
        }
    }

    refl_store_val(px, dim, half_res, vec4<f32>(final_c, 1.0));
}
