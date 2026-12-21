// What the ground pass knows about every tile of 8x8 pixels before it shades any of them. From the depth of the land alone (`pre`):
//   a lid over the tile: a plane that lies nowhere behind the ground in it. In clip space flat ground is a plane, so seen from low down the
//     lid follows it, and the depth test throws away what grass and stones hide. (One depth for a whole tile is that of its nearest edge:
//     at a glance along the ground that is metres in front of its far edge, and all that stood between was shaded for nothing.)
//   plain ground or not: no water, cliff, snow, desert, shore or skyline in any of its pixels, and close enough for the finest square of
//     the land cache. Four fifths of what a walker sees is; it has a program of its own without all of that (ground_text in main.rs).
// After the reading of the land cache (far_ground_with).
@group(0) @binding(46) var pre: texture_depth_multisampled_2d;
@group(0) @binding(199) var<storage, read_write> tile_z: array<vec4<f32>>;      // depth at the tile's first corner, its slope along x and y (a pixel), 1 = plain

var<workgroup> tz: array<f32, 64>;         // nearest ground in each pixel, 0 = a gap
var<workgroup> tr: array<vec2<f32>, 64>;   // farthest above and below the plane
var<workgroup> tp: array<u32, 64>;
var<workgroup> tsum: array<vec4<f32>, 8>;  // a row: left half, right half, all of it, ground in every pixel
var<workgroup> tilt: vec2<f32>;

// every bound is the one from which shade_ground leaves the thing out altogether, so both programs give the same colour
fn plain_at(p: vec3<f32>) -> bool {
    let a = abs(p.xz - site_lv[0].xy);
    if (max(a.x, a.y) > site_lv[0].z * 0.6) { return false; }
    let uv = site_uv(p.xz, 0);
    let l = textureSampleLevel(site_l, site_s, uv, 0, 0.0);
    above_w = textureSampleLevel(site_b, site_s, uv, 0, 0.0).a * 8.0;
    water_y = l.y;
    flood();
    if (above_w < 2.7 || l.x < 3.0 || l.x < water_y + 0.5) { return false; }
    let ca = textureSampleLevel(site_a, site_s, uv, 0, 0.0);
    if (ca.y < 0.365) { return false; }
    let ln = lw_lines(p.xz);
    if (l.x > ln.x - 140.0 || l.x > ln.y - 255.0) { return false; }
    // as steep as it gets over 3 m, over 80 cm and over what the ground shader takes for hummocks
    let dist = length(p - g.cam_pos.xyz);
    let e = vec3<f32>(3.0, 0.8, clamp(dist * 0.012, 0.35, 3.0));
    var s = 0.0;
    for (var i = 0; i < 3; i++) {
        let q = (vec2<f32>(site_high(p.xz + vec2<f32>(e[i], 0.0), 0), site_high(p.xz + vec2<f32>(0.0, e[i]), 0)) - l.x) / e[i];
        s = max(s, dot(q, q));
    }
    return s < 0.27;         // 1 - cos of the slope under 0.113; stone begins to show at 0.14
}

@compute @workgroup_size(8, 8)
fn tile_max(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
    @builtin(local_invocation_index) li: u32,
    @builtin(workgroup_id) wid: vec3<u32>,
) {
    let size = vec2<i32>(textureDimensions(pre));
    let q = vec2<i32>(gid.xy);
    let inside = q.x < size.x && q.y < size.y;
    var z = 0.0;
    var whole = true;
    if (inside) {
        let ns = i32(textureNumSamples(pre));
        for (var s = 0; s < ns; s++) {
            let zs = textureLoad(pre, q, s);
            z = max(z, zs);
            if (zs <= 0.0) { whole = false; }
        }
    }
    var plain = !inside;
    if (inside && whole && g.cloud_st.w < 0.5) {
        let u = (vec2<f32>(q) + 0.5) * (2.0 / vec2<f32>(size)) - 1.0;
        let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((u.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((u.y + g.jit.y) * g.cam_up.w);
        plain = plain_at(world_of(rel_at(ray, z)));
    }
    tz[li] = z;
    tp[li] = select(0u, 1u, plain);
    workgroupBarrier();
    if (li < 8u) {
        let r = li * 8u;
        let a = tz[r] + tz[r + 1u] + tz[r + 2u] + tz[r + 3u];
        let b = tz[r + 4u] + tz[r + 5u] + tz[r + 6u] + tz[r + 7u];
        let least = min(min(min(tz[r], tz[r + 1u]), min(tz[r + 2u], tz[r + 3u])), min(min(tz[r + 4u], tz[r + 5u]), min(tz[r + 6u], tz[r + 7u])));
        tsum[li] = vec4<f32>(a, b, a + b, select(0.0, 1.0, least > 0.0));
    }
    workgroupBarrier();
    if (li == 0u) {
        var t = tsum[0] + tsum[1] + tsum[2] + tsum[3];
        let u = tsum[4] + tsum[5] + tsum[6] + tsum[7];
        // half a tile apart: 32 pixels each, 4 pixels from middle to middle
        let d = vec2<f32>(t.y + u.y - t.x - u.x, u.z - t.z) * (1.0 / 128.0);
        tilt = select(vec2<f32>(0.0), d, t.w + u.w > 7.5 && g.cloud_st.w < 1.5);
    }
    workgroupBarrier();
    let up = tz[li] - dot(tilt, vec2<f32>(lid.xy) + 0.5);
    tr[li] = select(vec2<f32>(-1.0e9, 1.0e9), vec2<f32>(up), tz[li] > 0.0);
    workgroupBarrier();
    if (li < 8u) {
        var m = tr[li];
        var p = tp[li];
        for (var k = 1u; k < 8u; k++) {
            let o = tr[li + 8u * k];
            m = vec2<f32>(max(m.x, o.x), min(m.y, o.y));
            p &= tp[li + 8u * k];
        }
        tr[li] = m;
        tp[li] = p;
    }
    workgroupBarrier();
    if (li == 0u) {
        var m = tr[0];
        var p = tp[0];
        for (var k = 1u; k < 8u; k++) {
            m = vec2<f32>(max(m.x, tr[k].x), min(m.y, tr[k].y));
            p &= tp[k];
        }
        var o = vec4<f32>(0.0);
        if (m.x > -1.0e8) {
            // the samples of a pixel lie up to half a pixel from its middle
            let a = m.x + 0.5 * (abs(tilt.x) + abs(tilt.y));
            let far = a + min(tilt.x, 0.0) * 8.0 + min(tilt.y, 0.0) * 8.0;
            let near = a + max(tilt.x, 0.0) * 8.0 + max(tilt.y, 0.0) * 8.0;
            if (far > 0.0 && near < 0.9) {
                o = vec4<f32>(a, tilt, 0.0);
                // two hills in one tile: the rays that pass over the nearer one need the other program
                if (p == 1u && m.x - m.y < 0.2 * (a + 4.0 * (tilt.x + tilt.y))) { o.w = 1.0; }
            } else {
                // too steep to the eye for a plane: the nearest depth for all of it
                o = vec4<f32>(min(near, 1.0), 0.0, 0.0, 0.0);
            }
        }
        tile_z[wid.y * ((u32(size.x) + 7u) >> 3u) + wid.x] = o;
    }
}
