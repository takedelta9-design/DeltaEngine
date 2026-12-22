// Near terrain mesh (inside the generated window), the sky and the cloud layer. Beyond the window the far march (finf.wgsl) draws the land.
// ---- The mesh (tess.wgsl) is drawn to depth only (`pre`), then every visible ground pixel is shaded exactly once. The mesh has a million
// triangles, most of them smaller than a pixel: shading them as they are drawn ran this expensive shader several times per pixel, and
// also under every tree. Now it runs after the trees and the grass, over 8x8 pixel tiles that sit at the nearest ground depth inside
// them, so the depth test throws hidden ground away before any shading.
// Two programs share the tiles (tilemax.wgsl sorts them): one that can draw everything, and one for plain ground close by, without the
// lines between `//<all` and `//>` and with those behind `//+` (plain_text in main.rs). Both give the same colour for plain ground.
@group(0) @binding(46) var pre: texture_depth_multisampled_2d;
@group(0) @binding(199) var<storage, read> tile_z: array<vec4<f32>>;      // see tilemax.wgsl
const TILE: i32 = 8;
struct TV { @builtin(position) pos: vec4<f32> }
@vertex
fn vs_tiles(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> TV {
    var o: TV;
    o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    let z = tile_z[ii];
    if (z.x <= 0.0) { return o; }         // only sky in this tile
//<all
    if (z.w > 0.5) { return o; }          // the other program's
//>
//+    if (z.w < 0.5) { return o; }
    let size = vec2<i32>(textureDimensions(pre));
    let nx = (size.x + TILE - 1) / TILE;
    let ii_i = i32(ii);
    let ty = ii_i / nx;
    let tx = ii_i - ty * nx;
    let t = vec2<i32>(tx, ty) * TILE;
    let corner = vec2<i32>(i32(vi & 1u), i32((vi >> 1u) & 1u));
    let px = vec2<f32>(t + corner * TILE) * (1.0 / vec2<f32>(size));
    let lid = z.x + dot(z.yz, vec2<f32>(corner * TILE));
    o.pos = vec4<f32>(px.x * 2.0 - 1.0, 1.0 - px.y * 2.0, min(lid * 1.0002, 1.0), 1.0);
    return o;
}
struct TO { @location(0) col: vec4<f32>, @builtin(frag_depth) depth: f32 }
@fragment
@early_depth_test(less_equal)
fn fs_terrain(in: TV) -> TO {
    let size = vec2<f32>(textureDimensions(pre));
    let px = vec2<i32>(in.pos.xy);
    var z = 0.0;
    var cover = 0.0;                                  // smooth ridge lines: goes out as alpha, turned into sample coverage (a sample
                                                      // mask next to a depth output crashes AMD's Vulkan compiler)
    let ns = i32(textureNumSamples(pre));
    let inv_ns = 1.0 / f32(ns);
    for (var s = 0; s < ns; s++) {
        let zs = textureLoad(pre, px, s);
        if (zs > 0.0) { cover += inv_ns; }
        z = max(z, zs);
    }
    let q = in.pos.xy * (2.0 / size) - 1.0;
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((q.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((q.y + g.jit.y) * g.cam_up.w);
    let d = normalize(ray);
    let rel = rel_at(ray, max(z, 1.0e-6));
    var lp = loc_of(rel);                             // counted from g.org; reversed infinite depth, near plane 0.1 m
    let rel_len = length(rel);
    frag_z = z;
//<all
    // Compute derivatives BEFORE discard so geo_n stays well-defined at hill and cliff silhouettes
    let gx = dpdx(rel);
    let gy = dpdy(rel);
    if (cover == 0.0) { discard; }
    let gn = cross(gy, gx);
    // not where the two pixels belong to different hills; orient vertical cliff faces toward the camera
    if (dot(gn, gn) > 1.0e-16 && length(gx) + length(gy) < 0.08 * rel_len) {
        let flip = select(sign(gn.y), select(-1.0, 1.0, dot(gn, -d) >= 0.0), abs(gn.y) < 0.02);
        geo_n = normalize(gn) * flip;
    }
//>
    // the mesh owns the window box; the march takes over outside it (they overlap by the difference between the two boxes)
    let hw = f32(GRID) * CELL * 0.5 - 640.0;
    var o: TO;
    o.depth = z;
    frag_px = in.pos.xy;
//+    {
//+        let pass_i = 0;
//<all
    for (var pass_i = 0; pass_i < 2; pass_i++) {
//>
        let wp = abs_l(lp);
//<all
        if (g.far.z > 0.5 && max(abs(wp.x - g.win.x), abs(wp.z - g.win.y)) > hw) { discard; }
        let dist = select(length(rel_l(lp)), rel_len, pass_i == 0);
        let ll = land_light(wp);
//>
//+        let dist = rel_len;
//+        let ll = land_light_near(wp);
        let hs = ll.x;
        cached_cl = ll.y;
        // Defer HW RT sun-disc shadow rays into shade_ground so water pixels skip them entirely
        let sv = -1.0;
//+        trees_near(wp.xz);
//+        tree_litter *= 1.0 - smoothstep(90.0, 160.0, dist);
//<all
        var need_trees = dist < 160.0;
        if (need_trees && pass_i == 0) {
            let sa = site_where(wp.xz);
            if (sa.l >= 0) {
                let sl = site_land(wp.xz, sa.l);
                if (sl.x < sl.y - 0.5) { need_trees = false; }
            }
        }
        if (need_trees) {
            trees_near(wp.xz);
            tree_litter *= 1.0 - smoothstep(90.0, 160.0, dist);
        } else { tree_litter = 0.0; tree_needles = 0.0; tree_foot = vec3<f32>(1.0e9, 1.0e9, 0.0); }
//>
        spom_miss = false;
        spom_over = 0.0;
        spom_amp = select(0.0, spom_fade(dist) * smoothstep(0.0, 0.5, wp.y), pass_i == 0);
        // another pattern every frame where the picture is gathered over time: fewer samples then do, as their noise averages out
        spom_seed = fract(ign(in.pos.xy) + g.jit.z * dot(g.jit.xy, vec2<f32>(3.7, 1.9)) * g.cam_fwd.w);
        let col = shade_ground(lp, d, dist, sv, hs);
//<all
        // a bare lid: if following it down does not lead to the land, the ray passes over a rim here as well
        if (pass_i == 0 && spom_over > 0.04 + 0.0005 * dist && !spom_miss) {
            spom_miss = spom_hit.y - th_l(spom_hit.xz) > 0.04 + 0.0005 * dist;
        }
//>
        if (!spom_miss) {
            if (pass_i == 0 && dist < max(ROCK_FAR, SPOM_FAR)) {
                o.depth = min(0.1 / max(dot(rel_l(spom_hit) - g.cam_lo.xyz, g.cam_fwd.xyz), 0.1), z);
            } else if (pass_i == 1) {
                o.depth = min(0.1 / max(dot(rel_l(lp) - g.cam_lo.xyz, g.cam_fwd.xyz), 0.1), z);
            }
            o.col = vec4<f32>(fogged(col, dist, d), cover);
            return o;
        }
//<all
        // the ray passed over the crest of the relief: what is behind it is farther land, found on the analytic terrain, or the sky
        var tp = max(dist, length(rel_l(spom_hit)) - 0.5);
        var t = tp + 1.0;
        var st = 1.0;
        var found = false;
        let ymax = g.sun_rad.w;
        for (var i = 0; i < 34; i++) {
            let w = g.cam_pos.xyz + d * t;
            if ((d.y >= 0.0 && w.y > ymax) || (g.far.z > 0.5 && max(abs(w.x - g.win.x), abs(w.z - g.win.y)) > hw)) { break; }
            var hy = 0.0;
            if (w.y > 2.0) {
                let sw = site_where(w.xz);
                if (sw.l >= 0) {
                    let sl = site_land(w.xz, sw.l);
                    var sh = sl.x;
                    if (sw.f > 0.0) {
                        var sh2 = 0.0;
                        if (site_in(w.xz, sw.l + 1)) { sh2 = site_land(w.xz, sw.l + 1).x; } else { sh2 = th_out(w.xz); }
                        sh = mix(sh, sh2, sw.f);
                    }
                    hy = max(sh, sl.y);
                } else { hy = max(land_out(w.xz), water_y); }
            } else {
                hy = land_c(w.xz);
            }
            if (w.y < hy) { found = true; break; }
            tp = t;
            st *= 1.25;
            t += st;
        }
        if (!found) { discard; }
        for (var i = 0; i < 8; i++) {
            let tm = 0.5 * (tp + t);
            let w = g.cam_pos.xyz + d * tm;
            var hy = 0.0;
            if (w.y > 2.0) {
                let sw = site_where(w.xz);
                if (sw.l >= 0) {
                    let sl = site_land(w.xz, sw.l);
                    var sh = sl.x;
                    if (sw.f > 0.0) {
                        var sh2 = 0.0;
                        if (site_in(w.xz, sw.l + 1)) { sh2 = site_land(w.xz, sw.l + 1).x; } else { sh2 = th_out(w.xz); }
                        sh = mix(sh, sh2, sw.f);
                    }
                    hy = max(sh, sl.y);
                } else { hy = max(land_out(w.xz), water_y); }
            } else {
                hy = land_c(w.xz);
            }
            if (w.y < hy) { t = tm; } else { tp = tm; }
        }
        lp = loc_of(d * t);
//>
    }
    discard;
}

struct SV { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> }
@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> SV {
    var o: SV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}
@fragment
fn fs_sky(in: SV) -> @location(0) vec4<f32> {
    let d = normalize(g.cam_fwd.xyz + g.cam_right.xyz * ((in.ndc.x - g.jit.x) * g.cam_right.w) + g.cam_up.xyz * ((in.ndc.y - g.jit.y) * g.cam_up.w));
    var col = sky_air(d, 12);
    // the sun's disc, dimmed and reddened by the air it shines through
    let cs = dot(d, g.sun.xyz);
    let disc = smoothstep(0.99994, 0.99997, cs);
    if (disc > 0.0 && d.y > -0.01) {
        let y0 = max(g.cam_pos.y, 0.0);
        let dd = normalize(vec3<f32>(d.x, max(d.y, 0.0), d.z));
        let tr = air_scatter(y0, dd, min((60000.0 - min(y0, 59000.0)) / max(dd.y, 1e-5), 4.0e6), 6).tr;
        col += tr * (SUN_E * pv(P_SUN_POWER) * 55.0 * disc);
    }
    // once the sun is under, the sky goes down with the land: deep blue, the glow at the horizon nearly gone
    col *= mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.42, 0.66), (1.0 - smoothstep(-0.08, 0.04, g.sun.y)) * min(pv(P_HOUR_COLOUR), 1.0));
    return vec4<f32>(col, 1.0);
}
