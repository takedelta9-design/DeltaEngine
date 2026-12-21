// Underwater world shading & half-above / half-below optical meniscus waterline shader (underwater.rs).
// Runs in linear HDR right after characters & mist and right before bloom/TAA/post so submerged terrain,
// rocks, debris, Player & Hero NPCs all receive real Beer-Lambert absorption, animated caustics,
// volumetric underwater god-rays, Snell's Window (refracting live 3D clouds!), and a curved 3D meniscus.

@group(0) @binding(40) var uw_dep: texture_depth_multisampled_2d;
@group(0) @binding(197) var uw_hdr: texture_2d<f32>;
@group(0) @binding(198) var uw_smp: sampler;
@group(0) @binding(199) var<uniform> uw_cam: vec4<f32>; // x = bed, y = wl, z = is_sea

struct UwV { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex
fn vs_uw(@builtin(vertex_index) vi: u32) -> UwV {
    var o: UwV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}

fn wave_y_with_bed(xz: vec2<f32>, bed: f32, wl: f32) -> vec2<f32> {
    if (bed >= wl + 0.05) {
        return vec2<f32>(-1.0e5, 0.0); // dry land
    }
    let sea = abs(wl) < 0.001;
    let depth = max(wl - bed, 0.0);
    let wh = pv(P_WAVES);
    var disp_y = 0.0;
    if (sea) {
        if (wh > 0.001 && depth > 0.05) {
            let calm = smoothstep(0.05, 3.0, depth);
            let amp = wh * calm * sea_gust(xz);
            // Sum coarse + mid + fine FFT wave displacement patches
            disp_y += textureSampleLevel(sea_disp, sea_smp, xz * (1.0 / SEA_L.x), 0, 0.0).y * amp;
            disp_y += textureSampleLevel(sea_disp, sea_smp, xz * (1.0 / SEA_L.y), 1, 0.0).y * amp;
            disp_y += textureSampleLevel(sea_disp, sea_smp, xz * (1.0 / SEA_L.z), 2, 0.0).y * amp * 0.65;
        }
        if (depth < 6.0) {
            disp_y += sea_swash(xz) * (1.0 - smoothstep(1.5, 6.0, depth));
        }
    } else if (wh > 0.001) {
        let tm = g.cam_pos.w;
        disp_y = (sin(xz.x * 1.1 + tm * 1.8) * 0.03 + sin(xz.y * 1.7 - tm * 1.3 + xz.x * 0.5) * 0.025) * wh * 0.7;
    }
    return vec2<f32>(wl + disp_y, select(0.0, 1.0, sea));
}

// Live wave elevation at world XZ (combines ocean FFT displacement + lake/river water_y)
fn live_wave_y(xz: vec2<f32>, sea_bed_out: ptr<function, f32>) -> vec2<f32> {
    let bed = terrain_h(xz);
    *sea_bed_out = bed;
    flood();
    return wave_y_with_bed(xz, bed, water_y);
}

// Sharp animated dual-layer sunlight caustics net
fn uw_caustic(xz: vec2<f32>, t: f32) -> f32 {
    let a = xz * 0.62 + vec2<f32>(t * 0.31, -t * 0.24);
    let b = vec2<f32>(xz.x * 0.44 - xz.y * 0.48, xz.x * 0.48 + xz.y * 0.44) + vec2<f32>(-t * 0.27, t * 0.21);
    let w1 = vnoise(a) * 1.3;
    let w2 = vnoise(b + vec2<f32>(w1, -w1) * 0.65);
    let c1 = 1.0 - abs(vnoise(a * 2.15 + w2 * 0.9) * 2.0 - 1.0);
    let c2 = 1.0 - abs(vnoise(b * 2.45 - w1 * 0.8) * 2.0 - 1.0);
    let p1 = max(c1 * c2, 0.0);
    let p2 = max(min(c1, c2), 0.0);
    return clamp(p1 * p1 * 3.8 + p2 * p2 * p2 * 2.5, 0.0, 2.6);
}

// Live wave slope for Snell's Window refraction when looking up from underwater
fn uw_wave_nrm(xz: vec2<f32>, is_sea: bool) -> vec3<f32> {
    let wh = pv(P_WAVES);
    if (wh <= 0.001) { return vec3<f32>(0.0, 1.0, 0.0); }
    if (is_sea) {
        let g0 = vec2<f32>(0.05, 0.0);
        let g1 = vec2<f32>(0.0, 0.05);
        let amp = vec3<f32>(wh * 0.85);
        let sf = sea_surf(xz - g.org.xy, g0, g1, amp);
        return normalize(vec3<f32>(-sf.x, 1.0, -sf.y));
    }
    let tm = g.cam_pos.w;
    let c2 = cos(xz.y * 1.7 - tm * 1.3 + xz.x * 0.5);
    let scale = wh * 0.7;
    let sx = (cos(xz.x * 1.1 + tm * 1.8) * 0.033 + c2 * 0.0125) * scale;
    let sz = (c2 * 0.0425) * scale;
    return normalize(vec3<f32>(-sx, 1.0, -sz));
}

// Volumetric underwater god-rays marching along the view ray through rippled sunlight & live 3D cloud shadows
fn uw_godrays(o: vec3<f32>, d: vec3<f32>, dist: f32, wl: f32, seed: f32, beta: vec3<f32>, cl_cam: f32) -> vec3<f32> {
    let k_rays = pv(P_UNDERWATER_RAYS);
    if (k_rays <= 0.005 || g.sun.y <= 0.01 || cl_cam <= 0.002) { return vec3<f32>(0.0); }
    var reach = min(dist, 36.0);
    if (d.y > 0.01) { reach = min(reach, max((wl - o.y) / d.y, 0.0)); }
    if (reach <= 0.05) { return vec3<f32>(0.0); }
    let steps = 20;
    let inv_steps = 1.0 / f32(steps);
    let dt = reach * inv_steps;
    let sun = g.sun.xyz;
    let inv_sy = 1.0 / max(sun.y, 0.22);
    let cs = dot(d, sun);
    let hd = max(1.0 + 0.36 - 1.2 * cs, 0.08);
    let hg = 0.30 + 0.70 * 0.64 / (hd * sqrt(hd)) * 0.24;
    let tm = g.cam_pos.w * 0.65;
    let ray_sun = clamp(sun_col() * 0.085, vec3<f32>(0.0), vec3<f32>(1.4));
    let beta_l2 = beta * 1.44269504;
    let slope_k = 0.55 - d.y * inv_sy;
    let base_dist = max(wl - o.y, 0.0) * inv_sy;
    var acc = vec3<f32>(0.0);
    if (slope_k >= 0.0) {
        var sun_tr = exp2(-beta_l2 * (base_dist + seed * dt * slope_k));
        let step_tr = exp2(-beta_l2 * (dt * slope_k));
        for (var i = 0; i < steps; i++) {
            if (max(sun_tr.r, max(sun_tr.g, sun_tr.b)) < 0.005) { break; }
            let t = (f32(i) + seed) * dt;
            let p = o + d * t;
            let sub_d = max(wl - p.y, 0.0);
            let surf_p = p.xz + sun.xz * (sub_d * inv_sy);
            let shaft = uw_caustic(surf_p * 0.34, tm);
            let fade = 1.0 - f32(i) * inv_steps;
            acc += sun_tr * (0.10 + 0.55 * smoothstep(0.35, 2.2, shaft)) * fade;
            sun_tr *= step_tr;
        }
    } else {
        // Ray climbs toward the sunlit surface: walk backwards from shallowest sample so sun_tr only decays (no fp32 underflow to 0)
        let last_f = f32(steps - 1) + seed;
        var sun_tr = exp2(-beta_l2 * max(base_dist + last_f * dt * slope_k, 0.0));
        let step_tr = exp2(beta_l2 * (dt * slope_k));
        for (var i = steps - 1; i >= 0; i--) {
            if (max(sun_tr.r, max(sun_tr.g, sun_tr.b)) < 0.005) { break; }
            let t = (f32(i) + seed) * dt;
            let p = o + d * t;
            let sub_d = max(wl - p.y, 0.0);
            let surf_p = p.xz + sun.xz * (sub_d * inv_sy);
            let shaft = uw_caustic(surf_p * 0.34, tm);
            let fade = 1.0 - f32(i) * inv_steps;
            acc += sun_tr * (0.10 + 0.55 * smoothstep(0.35, 2.2, shaft)) * fade;
            sun_tr *= step_tr;
        }
    }
    return ray_sun * acc * (cl_cam * dt * hg * 0.095 * k_rays);
}

@fragment
fn fs_uw(in: UwV) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(uw_hdr));
    let px = clamp(vec2<i32>(in.uv * size), vec2<i32>(0), vec2<i32>(size) - 1);

    // Evaluate water surface right at the camera's near optical glass plane (0.20 m ahead)
    let ndc = in.uv * 2.0 - 1.0;
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((ndc.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((ndc.y + g.jit.y) * g.cam_up.w);
    let ray_len = length(ray);
    let d = ray * (1.0 / ray_len);
    let o = g.cam_pos.xyz;

    // Fast skip when well above any water surface (cam bed & water level come from CPU uniform)
    let cam_w = wave_y_with_bed(o.xz, uw_cam.x, uw_cam.y);
    if (cam_w.x < -1.0e4 || o.y > cam_w.x + 0.8) {
        return vec4<f32>(textureLoad(uw_hdr, px, 0).rgb, 1.0);
    }

    let p_near = o + d * 0.20;
    var near_w = wave_y_with_bed(p_near.xz, uw_cam.x, uw_cam.y);
    if (abs(uw_cam.x - uw_cam.y) < 1.5) {
        var near_bed = 0.0;
        near_w = live_wave_y(p_near.xz, &near_bed);
    }
    let wl = select(cam_w.x, near_w.x, near_w.x > -1.0e4);
    let is_sea = select(cam_w.y > 0.5, near_w.y > 0.5, near_w.x > -1.0e4);
    let dh = p_near.y - wl;

    // Curved meniscus optical ribbon half-width (~2.6 cm on lens plane)
    let band = 0.026;
    let clarity = max(pv(P_WATER_CLARITY), 0.15);
    let inv_clarity = 1.0 / clarity;
    let beta = select(vec3<f32>(0.36, 0.24, 0.28), vec3<f32>(0.34, 0.095, 0.048), is_sea) * inv_clarity;
    let depth_cam = max(wl - o.y, 0.0);
    let deep_col = mix(
        select(vec3<f32>(0.014, 0.042, 0.036), vec3<f32>(0.008, 0.062, 0.105), is_sea),
        select(vec3<f32>(0.006, 0.018, 0.016), vec3<f32>(0.003, 0.020, 0.046), is_sea),
        smoothstep(1.0, 22.0, depth_cam),
    );
    let tm = g.cam_pos.w;

    // Fully above the wave crest at this pixel: preserve crisp sky/shore/trees + subtle surfacing droplets
    if (dh > band) {
        var top_c = textureLoad(uw_hdr, px, 0).rgb;
        let wet_cam = (1.0 - smoothstep(0.05, 0.55, o.y - wl)) * smoothstep(-0.1, 0.15, o.y - wl);
        if (wet_cam > 0.01) {
            let dp = vec2<f32>(in.uv.x * 26.0, in.uv.y * 15.0 - tm * 0.25);
            let cell = floor(dp);
            let f = fract(dp) - 0.5;
            let f_d = f * vec2<f32>(1.0, 0.72);
            let fd2 = dot(f_d, f_d);
            if (fd2 < 0.0576) {
                let h = vnoise(cell * 1.73 + vec2<f32>(7.1, 3.7));
                let drop = smoothstep(0.84, 0.96, h) * (1.0 - smoothstep(0.08, 0.24, sqrt(fd2)));
                if (drop > 0.01) {
                    let refr_uv = clamp(in.uv - f * (drop * 0.018 * wet_cam), vec2<f32>(0.001), vec2<f32>(0.999));
                    let refr_c = textureSampleLevel(uw_hdr, uw_smp, refr_uv, 0.0).rgb;
                    top_c = mix(top_c, refr_c * 1.12 + vec3<f32>(0.08, 0.14, 0.16) * drop, drop * wet_cam * 0.65);
                }
            }
        }
        return vec4<f32>(top_c, 1.0);
    }

    let z_raw = textureLoad(uw_dep, px, 0);
    let is_sky = z_raw <= 1.0e-6;
    let geom_dist = select(0.1 / max(z_raw, 1.0e-6) * ray_len, 800.0, is_sky);
    let hit_wp = o + d * geom_dist;

    // Physically calibrated deep water scattering (sun_col is raw HDR ~10-30, so normalize carefully!)
    let cl_cam = land_light(o).y;
    let sun_above = max(g.sun.y, 0.0);
    let depth_dim = exp2(-depth_cam * (0.032 * 1.44269504 * inv_clarity));
    let amb_w = clamp(g.amb_sky.rgb * 0.95 + sun_col() * (sun_above * 0.075 * cl_cam), vec3<f32>(0.04), vec3<f32>(1.35)) * depth_dim;
    let in_scatter_lit = deep_col * amb_w * 2.1;

    var uw_col = vec3<f32>(0.0);
    var did_snell = false;
    // 3) Snell's Window looking up through the water surface from underneath (evaluated before scene_uw/Beer-Lambert/caustics so hits skip them!)
    if (d.y > 0.008 && dh < band) {
        let t_surf = max((wl - o.y) / max(d.y, 0.008), 0.08);
        // Treat wave underside hits near wl as transparent surface so Snell's Window & TIR always render cleanly
        let surface_open = is_sky || hit_wp.y >= wl - 1.2 || t_surf < geom_dist;
        if (surface_open && t_surf < 180.0) {
            let sp = o + d * t_surf;
            let wn = uw_wave_nrm(sp.xz, is_sea);
            let refr = refract(d, -wn, 1.3333); // water -> air IOR ratio (48.6 deg critical cone!)
            let surf_tr = exp2(-beta * (min(t_surf, 80.0) * (0.55 * 1.44269504)));
            let ripple = uw_caustic(sp.xz * 0.55, tm * 0.85);
            let dark_tir = in_scatter_lit * (0.95 + 0.35 * smoothstep(0.4, 2.2, ripple))
                + vec3<f32>(0.015, 0.085, 0.13) * (0.28 + 0.45 * smoothstep(0.7, 2.3, ripple)) * clamp(sun_above * 2.0, 0.25, 1.0) * cl_cam;
            if (dot(refr, refr) > 0.001) {
                // Inside Snell's Window: vivid refracted sapphire sky + live 3D volumetric clouds + golden sun disc
                let refr_n = normalize(refr);
                let sky_d = normalize(vec3<f32>(refr_n.x, max(refr_n.y, 0.025), refr_n.z));
                var above = sky_air(sky_d, 4);
                let cl = cloud_layer_fast(sp, sky_d);
                if (cl.a > 0.01) {
                    let ca = air_scatter(max(sp.y, 0.0), sky_d, cl.t, 2);
                    above = mix(above, cl.col * ca.tr + ca.ins, cl.a * 0.90);
                }
                let sun_d = smoothstep(0.996, 0.9994, dot(sky_d, g.sun.xyz));
                above += clamp(sun_col(), vec3<f32>(0.0), vec3<f32>(16.0)) * (sun_d * 0.95);
                let cos_t = max(dot(refr_n, wn), 0.0);
                let omt = 1.0 - cos_t;
                let omt2 = omt * omt;
                let fres_tir = 0.02 + 0.98 * (omt2 * omt2 * omt);
                let cos_i = max(dot(-d, -wn), 0.0);
                let sd_rim = (cos_i - 0.66) * 14.0;
                let disp = vec3<f32>(sd_rim - 0.42, sd_rim, sd_rim + 0.42);
                let snell_rim = exp2(-disp * disp * 1.44269504) * vec3<f32>(0.24, 0.42, 0.56) * clamp(sun_above * 2.2, 0.2, 1.0) * cl_cam;
                let surf_col = mix(above * 1.05, dark_tir, fres_tir) + snell_rim;
                uw_col = surf_col * surf_tr + in_scatter_lit * (vec3<f32>(1.0) - surf_tr);
            } else {
                // Outside critical cone: dark reflective emerald-teal Total Internal Reflection + subtle cyan wave glints
                uw_col = dark_tir * surf_tr + in_scatter_lit * (vec3<f32>(1.0) - surf_tr);
            }
            did_snell = true;
        }
    }

    if (!did_snell) {
        // Subtle animated underwater lens distortion when submerged
        let warp = vec2<f32>(
            sin(in.uv.y * 17.0 + tm * 1.9) + sin(in.uv.x * 11.0 - tm * 1.3),
            cos(in.uv.x * 15.0 + tm * 1.7) + sin(in.uv.y * 13.0 + tm * 1.5),
        ) * (0.0018 * smoothstep(band, -band * 2.0, dh));
        let w_uv = clamp(in.uv + warp, vec2<f32>(0.001), vec2<f32>(0.999));
        let scene_uw = textureSampleLevel(uw_hdr, uw_smp, w_uv, 0.0).rgb;

        // 1) Beer-Lambert spectral absorption + subtle sun-cone backscatter
        let tr = exp2(-beta * (min(geom_dist, 120.0) * 1.44269504));
        let sc_d = max(dot(d, g.sun.xyz), 0.0);
        let sc2 = sc_d * sc_d;
        let sun_cone = (sc2 * sc2) * 0.16 * cl_cam * depth_dim;
        uw_col = scene_uw * tr + (in_scatter_lit + vec3<f32>(0.05, 0.16, 0.22) * sun_cone) * (vec3<f32>(1.0) - tr);

        // 2) Animated sunlight caustics projected onto submerged terrain, rocks & characters (never on flat open ocean backface)
        if (!is_sky && sun_above > 0.02 && geom_dist < 42.0 && hit_wp.y < wl - 0.75) {
            var bed_c = hmap_h(hit_wp.xz);
            if (bed_c < -9000.0) { bed_c = terrain_h(hit_wp.xz); }
            if (bed_c < wl - 0.15) {
                let sub_depth = wl - hit_wp.y;
                let sun = g.sun.xyz;
                let cq = hit_wp.xz + sun.xz * (sub_depth / max(sun.y, 0.25));
                let c_net = uw_caustic(cq, tm);
                let cl_wp = land_light(hit_wp).y;
                let c_fade = exp2(-sub_depth * (0.12 * 1.44269504 * inv_clarity)) * (1.0 - smoothstep(18.0, 42.0, geom_dist));
                let c_tint = vec3<f32>(0.78, 0.95, 1.0);
                uw_col += scene_uw * clamp(sun_col() * 0.08, vec3<f32>(0.0), vec3<f32>(1.2)) * (c_net * cl_wp * c_fade * 0.85) * c_tint;
            }
        }
    }

    // 4) Smooth volumetric underwater god-rays (IGN dither avoids static diagonal crosshatch)
    let seed = fract(ign(in.pos.xy) + fract(tm * 0.37));
    uw_col += uw_godrays(o, d, min(geom_dist, 36.0), wl, seed, beta, cl_cam);

    // 5) Drifting plankton / marine snow motes & rising micro-bubbles catching sunlight
    let m_hash = vnoise(in.uv * 44.0 + vec2<f32>(tm * 0.18, -tm * 0.12));
    var m_dot = 0.0;
    if (m_hash > 0.968) {
        m_dot = smoothstep(0.968, 0.996, m_hash) * smoothstep(0.958, 0.992, vnoise(in.uv * 92.0 - vec2<f32>(tm * 0.22, tm * 0.09)));
    }
    var b_ring = 0.0;
    if (depth_cam > 0.35) {
        let b_grid = vec2<f32>(in.uv.x * 36.0 + sin(in.uv.y * 12.0 + tm * 2.0) * 0.25, in.uv.y * 22.0 + tm * 0.9);
        let b_cell = floor(b_grid);
        let b_f = fract(b_grid) - 0.5;
        let b_on = smoothstep(0.90, 0.98, vnoise(b_cell * 2.13 + vec2<f32>(11.0, 5.0)));
        if (b_on > 0.001) {
            b_ring = b_on * smoothstep(0.22, 0.12, abs(length(b_f) - 0.10)) * smoothstep(0.35, 1.2, depth_cam);
        }
    }
    uw_col += amb_w * (m_dot * 0.144 * cl_cam + vec3<f32>(0.55, 0.95, 1.05) * (b_ring * 0.45 * cl_cam));

    // 6) Curved 3D optical meniscus waterline band when camera straddles any wave!
    if (dh >= -band && dh <= band) {
        let base_hdr = textureLoad(uw_hdr, px, 0).rgb;
        let u_band = dh * (1.0 / band); // -1 = underwater edge, 0 = wave glass centre, +1 = above-water crest edge
        let meniscus_dark = exp2(-u_band * u_band * (6.0 * 1.44269504));
        let crest_glint = exp2(-(u_band - 0.30) * (u_band - 0.30) * (20.0 * 1.44269504));
        let edge_r = textureSampleLevel(uw_hdr, uw_smp, clamp(in.uv + vec2<f32>(0.0, 0.007), vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).r;
        let edge_b = textureSampleLevel(uw_hdr, uw_smp, clamp(in.uv - vec2<f32>(0.0, 0.007), vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).b;
        let chrom = vec3<f32>(edge_r, uw_col.g * 0.7 + base_hdr.g * 0.3, edge_b);
        let rim_spec = (amb_w * 1.15 + vec3<f32>(0.32, 0.72, 0.82)) * crest_glint * 0.85;
        let blend_above = smoothstep(-0.18, 0.92, u_band);
        var band_col = mix(uw_col, base_hdr, blend_above);
        // Dark refracted meniscus glass lip + chromatic split + glistening crest highlight + micro-bubbles
        let bubbles = smoothstep(0.70, 0.93, vnoise(vec2<f32>(in.uv.x * 88.0 + tm * 1.2, u_band * 3.5)));
        band_col = mix(band_col, chrom * vec3<f32>(0.10, 0.24, 0.30), meniscus_dark * 0.82);
        band_col += rim_spec + vec3<f32>(0.65, 0.88, 0.95) * (bubbles * meniscus_dark * 0.28);
        return vec4<f32>(band_col, 1.0);
    }

    return vec4<f32>(uw_col, 1.0);
}
