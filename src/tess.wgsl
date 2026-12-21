// The ground's triangles (tess.rs), after ground.wgsl and what it reads.
//   tcull      : which patches are in view
//   vs_terrain : the mesh itself, drawn to depth only; terrain.wgsl shades what it leaves in the depth buffer
//   vs_nland   : the land as a thing that throws shadows, for the close range sun maps
// The mesh stands as high as the highest stone or root within one cell of each corner (the maps of highest points in the relief cache),
// so it wraps the surface closely and never cuts into it. What is finer than a triangle is found per pixel, by following the view ray
// from here down to the surface (relief_march in ground.wgsl): close by that is a matter of millimetres.
const TESS: f32 = 0.016;
const TESS_REACH: f32 = 152.0;
@group(0) @binding(170) var<storage, read> tp: array<vec4<i32>>;          // x, z in patches of its size, size
@group(0) @binding(171) var<storage, read> tvis: array<u32>;
@group(0) @binding(172) var<uniform> tu: vec4<f32>;                       // number of patches, metres to the nearest ground, smallest size used
@group(0) @binding(173) var<storage, read_write> tvis_w: array<u32>;
@group(0) @binding(174) var<storage, read_write> targs: array<atomic<u32>>;
var<workgroup> wg_idx: array<u32, 64>;
var<workgroup> wg_cnt: atomic<u32>;
var<workgroup> wg_base: u32;
// site_l-only surface height for patch culling: avoids site_b and sea_level() noise inside the cache
fn land_cull(p: vec2<f32>) -> vec2<f32> {
    let s = site_where(p);
    if (s.l < 0) {
        let h = terrain_h(p);
        let sea_cand = water_y < 0.01 && h <= 2.0;
        return vec2<f32>(max(h, water_y), select(0.0, 1.0, h <= water_y || sea_cand));
    }
    let sl = site_land(p, s.l);
    var h = sl.x;
    if (s.f > 0.0) {
        var h2 = 0.0;
        if (site_in(p, s.l + 1)) { h2 = site_land(p, s.l + 1).x; } else { h2 = terrain_g(p); }
        h = mix(sl.x, h2, s.f);
    }
    let sea_cand = sl.y < 0.01 && h <= 2.0;
    return vec2<f32>(max(h, sl.y), select(0.0, 1.0, h <= sl.y || sea_cand));
}
@compute @workgroup_size(64)
fn tcull(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x == 0u) { atomicStore(&wg_cnt, 0u); }
    workgroupBarrier();
    var keep = false;
    if (gid.x < u32(tu.x)) {
        let n = tp[gid.x];
        let s = TESS * f32(1u << u32(n.z));
        let size = 16.0 * s;
        let c0 = vec2<f32>(n.xy) * size;
        // most patches lie behind the camera, outside the window box, or beside the view
        let mid = c0 + 0.5 * size;
        let hw = f32(GRID) * CELL * 0.5 - 600.0;
        var ok = !(g.far.z > 0.5 && max(abs(mid.x - g.win.x), abs(mid.y - g.win.y)) - size * 0.5 > hw);
        if (ok) {
            let wave_pad = max(3.0, 4.0 * pv(P_WAVES) * (0.5 + 0.5 * pv(P_WIND)));
            let c_mid = land_cull(mid);
            let h0 = c_mid.x;
            let room_xz = size * 0.5 + max(4.0, wave_pad);
            let room = vec3<f32>(room_xz, size * 2.5 + max(28.0, wave_pad), room_xz);
            var all_in = true;
            for (var i = 0; i < 4; i++) {
                let pl = g.planes[i];
                let d_pl = dot(pl.xyz, vec3<f32>(mid.x, h0, mid.y)) + pl.w;
                let r_pl = dot(abs(pl.xyz), room);
                if (d_pl + r_pl < 0.0) { ok = false; break; }
                if (d_pl - r_pl < 0.0) { all_in = false; }
            }
            if (ok && all_in) {
                keep = true;
            } else if (ok) {
                var lo = h0;
                var hi = h0;
                var wet = c_mid.y > 0.5;
                let step_k = select(1, 2, size <= 4.5);
                let step = size * 0.25;
                for (var kz = 0; kz < 5; kz += step_k) {
                    let pz = c0.y + f32(kz) * step;
                    for (var kx = 0; kx < 5; kx += step_k) {
                        if (kx == 2 && kz == 2) { continue; }
                        let c_h = land_cull(vec2<f32>(c0.x + f32(kx) * step, pz));
                        lo = min(lo, c_h.x);
                        hi = max(hi, c_h.x);
                        if (!wet && c_h.y > 0.5) { wet = true; }
                    }
                }
                // between the 25 places the land may stand higher; stones/rocks rise over it, waves move it sideways too
                let more = max(0.7, SPOM_TOP * pv(P_TEX_SCALE) * 1.5 + 0.25 + ROCK_TOP) + (hi - lo) * 0.35 + size * 0.03 + select(0.0, wave_pad, wet);
                let a = vec3<f32>(c0.x, lo, c0.y) - more;
                let b = vec3<f32>(c0.x + size, hi, c0.y + size) + more;
                for (var i = 0; i < 4; i++) {
                    let pl = g.planes[i];
                    if (dot(pl.xyz, select(a, b, pl.xyz > vec3<f32>(0.0))) + pl.w < 0.0) { ok = false; break; }
                }
                keep = ok;
            }
        }
    }
    var slot = 0u;
    if (keep) {
        slot = atomicAdd(&wg_cnt, 1u);
        wg_idx[slot] = gid.x;
    }
    workgroupBarrier();
    let cnt = atomicLoad(&wg_cnt);
    if (lid.x == 0u && cnt > 0u) {
        wg_base = atomicAdd(&targs[1], cnt);
    }
    workgroupBarrier();
    if (lid.x < cnt) {
        tvis_w[wg_base + lid.x] = wg_idx[lid.x];
    }
}
// the highest point of the relief within `size` of a corner, over the smooth land. The finest square of the cache that holds the place
// answers; where none does, the most there can be. q counts from g.org
fn rel_top(q: vec2<f32>, size: f32) -> f32 {
    if (pv(P_TESSELLATION) > 0.5) {
        for (var l = 0; l < REL_N; l++) {
            let a = abs(q - rel[l].xy);
            if (max(a.x, a.y) + size * 2.0 >= rel[l].z) { continue; }
            let inv_w0 = 1.0 / rel[l].w;
            let m = clamp(i32(ceil(log2(size * inv_w0))), 0, 6);
            let mu = u32(m);
            let ts = rel[l].w * f32(1u << mu);
            let inv_ts = inv_w0 * (f32(1u << (6u - mu)) * (1.0 / 64.0));
            let ql = q + rel[4 + l].xy;
            let c = vec2<i32>(floor(ql * inv_ts + 0.5));
            let w = vec2<i32>((2048 >> mu) - 1);
            return max(max(textureLoad(rel_t, (c - 1) & w, l, m).g, textureLoad(rel_t, c & w, l, m).g),
                       max(textureLoad(rel_t, (c - vec2<i32>(1, 0)) & w, l, m).g, textureLoad(rel_t, (c - vec2<i32>(0, 1)) & w, l, m).g)) + 0.003 + 0.02 * ts;
        }
    }
    return SPOM_TOP * pv(P_TEX_SCALE) * 1.05 + 0.01;
}
// where a corner of the mesh stands. p: its place; p0, p1: the places in its own and in the next coarser net it slides between, t of the way
// All three, and what comes back, count from g.org
fn lid(pl: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, t: f32, s: f32) -> vec3<f32> {
    let p = pl + g.org.xy;
    land_px = max(length(pl - g.org.zw), tu.y) * 0.0011;
    let h = land_c(p);
    let up = above_w;
    var o = vec3<f32>(pl.x, h, pl.y);
    let dist = length(rel_l(o));
    // the sea: the mesh is the water's surface and moves with the waves (ocean.wgsl); they die away towards the shore
    if (water_y < 1.0 && h <= water_y) {
        let depth = water_y - last_bed_h;
        let amp = pv(P_WAVES) * smoothstep(0.05, 3.0, depth) * sea_gust(p);
        let hand = amp * sea_hand(p, depth);
        return o + sea_shift(pl, vec3<f32>(hand, hand, amp), max(s * (1.0 + t), dist * (1.0 / 220.0)));
    }
    let f = spom_fade(dist) * smoothstep(0.0, 0.5, up);
    if (f > 0.0) {
        var top: f32;
        if (t <= 0.0001) { top = rel_top(p0, s); }
        else if (t >= 0.9999) { top = rel_top(p1, 2.0 * s); }
        else { top = mix(rel_top(p0, s), rel_top(p1, 2.0 * s), t); }
        o.y += top * f;
    }
    if (dist < ROCK_FAR && up > 0.0) {
        let rf = rock_fade(dist);
        if (rf > 0.0) {
            let sa = last_site_at;
            var gx = 0.0;
            var gz = 0.0;
            var interior = false;
            if (sa.l >= 0) {
                let l = sa.l;
                interior = max(abs(p.x - site_lv[l].x), abs(p.y - site_lv[l].y)) + 0.8 < site_lv[l].z * 0.80;
                if (interior && l > 0) {
                    let k = l - 1;
                    interior = max(abs(p.x - site_lv[k].x), abs(p.y - site_lv[k].y)) - 0.8 >= site_lv[k].z;
                }
            }
            var rim_ok = false;
            if (!interior && sa.l >= 0 && sa.l + 1 < SITE_N) {
                let l = sa.l;
                rim_ok = max(abs(p.x - site_lv[l].x), abs(p.y - site_lv[l].y)) + 0.8 < site_lv[l].z
                      && max(abs(p.x - site_lv[l + 1].x), abs(p.y - site_lv[l + 1].y)) + 0.8 < site_lv[l + 1].z;
                if (rim_ok && l > 0) {
                    let k = l - 1;
                    rim_ok = max(abs(p.x - site_lv[k].x), abs(p.y - site_lv[k].y)) - 0.8 >= site_lv[k].z;
                }
            }
            if (interior) {
                let w = site_lv[sa.l].w * SITE_W;
                let inv_w = 1.0 / w;
                let uv0 = (p - floor(site_lv[sa.l].xy * inv_w) * w) * inv_w;
                let du = 0.8 * inv_w;
                gx = textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x - du, uv0.y), sa.l, 0.0).x - textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x + du, uv0.y), sa.l, 0.0).x;
                gz = textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x, uv0.y - du), sa.l, 0.0).x - textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x, uv0.y + du), sa.l, 0.0).x;
            } else if (rim_ok) {
                let l0 = sa.l;
                let l1 = l0 + 1;
                let w0 = site_lv[l0].w * SITE_W;
                let inv0 = 1.0 / w0;
                let uv0 = (p - floor(site_lv[l0].xy * inv0) * w0) * inv0;
                let du0 = 0.8 * inv0;
                let w1 = site_lv[l1].w * SITE_W;
                let inv1 = 1.0 / w1;
                let uv1 = (p - floor(site_lv[l1].xy * inv1) * w1) * inv1;
                let du1 = 0.8 * inv1;
                let inv_z = 1.0 / site_lv[l0].z;
                let c0 = site_lv[l0].xy;
                let fx0 = smoothstep(0.80, 1.0, max(abs(p.x - 0.8 - c0.x), abs(p.y - c0.y)) * inv_z);
                let fx1 = smoothstep(0.80, 1.0, max(abs(p.x + 0.8 - c0.x), abs(p.y - c0.y)) * inv_z);
                let fz0 = smoothstep(0.80, 1.0, max(abs(p.x - c0.x), abs(p.y - 0.8 - c0.y)) * inv_z);
                let fz1 = smoothstep(0.80, 1.0, max(abs(p.x - c0.x), abs(p.y + 0.8 - c0.y)) * inv_z);
                let hx0 = mix(textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x - du0, uv0.y), l0, 0.0).x, textureSampleLevel(site_l, site_s, vec2<f32>(uv1.x - du1, uv1.y), l1, 0.0).x, fx0);
                let hx1 = mix(textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x + du0, uv0.y), l0, 0.0).x, textureSampleLevel(site_l, site_s, vec2<f32>(uv1.x + du1, uv1.y), l1, 0.0).x, fx1);
                let hz0 = mix(textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x, uv0.y - du0), l0, 0.0).x, textureSampleLevel(site_l, site_s, vec2<f32>(uv1.x, uv1.y - du1), l1, 0.0).x, fz0);
                let hz1 = mix(textureSampleLevel(site_l, site_s, vec2<f32>(uv0.x, uv0.y + du0), l0, 0.0).x, textureSampleLevel(site_l, site_s, vec2<f32>(uv1.x, uv1.y + du1), l1, 0.0).x, fz1);
                gx = hx0 - hx1;
                gz = hz0 - hz1;
            } else {
                gx = th(p - vec2<f32>(0.8, 0.0)) - th(p + vec2<f32>(0.8, 0.0));
                gz = th(p - vec2<f32>(0.0, 0.8)) - th(p + vec2<f32>(0.0, 0.8));
            }
            let inv_nl = inverseSqrt(gx * gx + 2.56 + gz * gz);
            let ny = 1.6 * inv_nl;
            if (ny < 0.83) {
                let n = vec3<f32>(gx, 1.6, gz) * inv_nl;
                o += n * (ROCK_TOP * rf * smoothstep(0.17, 0.36, 1.0 - ny) * smoothstep(0.0, 0.5, up));
            }
        }
    }
    return o;
}
// the corner c of the net with meshes of s = TESS * 2^n metres, counted from g.org: 96000 meshes of the finest net are ORG_M
fn from_org(c: vec2<i32>, n: i32, s: f32) -> vec2<f32> {
    if (n <= 8) { return vec2<f32>(c - vec2<i32>(g.org.xy * (1.0 / ORG_M)) * (96000 >> u32(n))) * s; }
    return vec2<f32>(c) * s - g.org.xy;
}
// Corners sit on fixed places of the world: a mesh that slides along with the camera cuts every ridge into new triangles with each step,
// and the land seems to crawl. Towards the far side of its reach every second corner slides onto its neighbour, and the net is the next one's
@vertex
fn vs_terrain(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let n = tp[tvis[ii]];
    let s = TESS * f32(1u << u32(n.z));
    let vy = vi / 17u;
    let vx = vi - vy * 17u;
    let c = n.xy * 16 + vec2<i32>(i32(vx), i32(vy));
    let p0 = from_org(c, n.z, s);
    let p1 = from_org(c - (c & vec2<i32>(1)), n.z, s);
    let away = abs(p0 - g.org.zw);
    let t = smoothstep(0.78, 0.97, max(max(away.x, away.y), tu.y) * (1.0 / (s * TESS_REACH)));
    return to_clip(rel_l(lid(mix(p0, p1, t), p0, p1, t, s)));
}
// instances from 4096 on belong to the wide map
@vertex
fn vs_nland(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let k = ii >> 12u;
    let i = ii & 4095u;
    let side = select(16u, 24u, k == 1u);
    let s = TESS * select(16.0, 32.0, k == 1u);
    let iy = i / side;
    let ix = i - iy * side;
    let vy = vi / 17u;
    let vx = vi - vy * 17u;
    let c = (vec2<i32>(floor(nsm.c[k].xy * (1.0 / (16.0 * s)))) + vec2<i32>(i32(ix), i32(iy)) - i32(side >> 1u)) * 16 + vec2<i32>(i32(vx), i32(vy));
    let p = from_org(c, select(4, 5, k == 1u), s);
    return near_at(k, vec3<f32>(g.org.x, 0.0, g.org.y), vec3<f32>(p.x, th(p + g.org.xy), p.y));
}
