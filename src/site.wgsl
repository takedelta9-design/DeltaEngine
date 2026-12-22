// The land cache: what the land is at a place, worked out once and kept in four squares around the camera (262 m to 16.8 km wide, 2048
// texels each, every one a torus of 32 x 32 tiles filled as the camera moves). Read by siteread.wgsl.
//   sbake : fills the tiles on the list
@group(0) @binding(140) var out_l: texture_storage_2d_array<rgba32float, write>;
@group(0) @binding(141) var out_a: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(142) var out_b: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(143) var out_c: texture_storage_2d_array<rgba8unorm, write>;
@group(0) @binding(144) var out_m: texture_storage_2d_array<r32uint, write>;
@group(0) @binding(146) var out_h: texture_storage_2d_array<r32float, write>;
@group(0) @binding(145) var<storage, read> tiles: array<vec4<i32>>;      // xy = tile, z = level
var<workgroup> tn_pos: array<vec4<f32>, 16>;
var<workgroup> tn_flg: array<u32, 16>;
@compute @workgroup_size(8, 8)
fn sbake(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let tl = tiles[wid.z];
    let tx = 0.128 * f32(1 << u32(2 * tl.z));
    let gt0 = tl.xy * 64 + vec2<i32>(wid.xy * 8u);
    let gt = gt0 + vec2<i32>(lid.xy);
    let xz = (vec2<f32>(gt) + 0.5) * tx;
    let inv_cell = 1.0 / CELL;
    let c0 = vec2<i32>(floor((vec2<f32>(gt0) + 0.5) * tx * inv_cell));
    if (tl.z < 2) {
        let li = lid.y * 8u + lid.x;
        if (li < 16u) {
            let cc = c0 + vec2<i32>(i32(li & 3u) - 1, i32(li >> 2u) - 1);
            let n = i32(GRID);
            let qx = u32(((cc.x % n) + n) % n);
            let qy = u32(((cc.y % n) + n) % n);
            let t = inst[qy * GRID + qx];
            var p = vec4<f32>(0.0, 0.0, -1.0, 0.0);
            var flg = 0u;
            if (bitcast<f32>(t.y) >= -1.0e6) {
                let v = i_var(t.w);
                let kind = g.vcol[v].w;
                if (!(kind > 5.5 && kind < 6.5)) {
                    let at = vec2<f32>(bitcast<f32>(t.x), bitcast<f32>(t.z));
                    let sc = i_scale(t.w);
                    let r = g.variants[v].w * sc;
                    let rad = select(0.34, 0.10, kind > 6.5 || (kind > 1.5 && kind < 2.5)) * sc;
                    p = vec4<f32>(at, r, rad);
                    flg = select(0u, 1u, kind > 2.5 && kind < 4.5) | select(0u, 2u, kind < 6.5);
                }
            }
            tn_pos[li] = p;
            tn_flg[li] = flg;
        }
        workgroupBarrier();
    }
    land_px = tx;
    let h0 = terrain_h(xz);
    let wy = water_y;
    let aw = above_w;
    let e = max(3.0, 2.0 * tx);
    let grad = vec2<f32>(terrain_g(xz + vec2<f32>(e, 0.0)) - h0, terrain_g(xz + vec2<f32>(0.0, e)) - h0) * (1.0 / e);
    let st2 = dot(grad, grad);
    let slope_t = sqrt(st2);
    let slope = 1.0 - inverseSqrt(1.0 + st2);
    // what the trees drop is known only where single trees count
    tree_litter = 0.0;
    tree_needles = 0.0;
    tree_foot = vec3<f32>(1.0e9, 1.0e9, 0.0);
    if (tl.z < 2 && h0 > wy) {
        let dxy = clamp(vec2<i32>(floor(xz * inv_cell)) - c0, vec2<i32>(0), vec2<i32>(1));
        var best = 1.0e9;
        var needles = 0.0;
        for (var oy = 0; oy < 3; oy++) {
            let row = (dxy.y + oy) * 4 + dxy.x;
            for (var ox = 0; ox < 3; ox++) {
                let idx = u32(row + ox);
                let p = tn_pos[idx];
                if (p.z < 0.0) { continue; }
                let dv = xz - p.xy;
                let d2 = dot(dv, dv);
                if (d2 > 144.0) { continue; }
                let dxz = sqrt(d2);
                let l = 1.0 - smoothstep(0.35, 0.95, dxz / p.z);
                tree_litter = max(tree_litter, l);
                let flg = tn_flg[idx];
                if ((flg & 1u) != 0u) { needles = max(needles, l); }
                if ((flg & 2u) != 0u && dxz - p.w < best) { best = dxz - p.w; tree_foot = vec3<f32>(p.xy, p.w); }
            }
        }
        if (tree_litter > 0.0) { tree_needles = needles / max(tree_litter, 1.0e-3); }
    }
    var st = site_fields(xz, h0, tx);
    // as far away as this square is looked at from
    var mq = site_mix(st, xz, h0, slope, slope_t, tx, tx * 500.0);
    // fields (country.rs): bare soil between what is sown, stubble and straw under the wheat, a trodden strip under walls and fences
    let fd = field_at(xz);
    // the rough verge left along the outside of a field's edge, where no plough or beast comes
    if (fd.x > 0.2 && fd.x < 2.6 && (u32(fd.y) & 7u) != CROP_GLADE) { st.tall *= 1.0 + 0.7 * smoothstep(0.2, 0.7, fd.x) * (1.0 - smoothstep(1.6, 2.6, fd.x)); }
    if (fd.x < 1.5 && aw > 0.25 && (u32(fd.y) & 7u) != CROP_GLADE) {
        let crop = u32(fd.y) & 7u;
        let inside = clamp(0.5 - fd.x / max(tx, 0.7), 0.0, 1.0);
        var soil = 0.0;
        var id = M_TRAIL;
        var bare = 0.0;                                        // how much of the grass is gone
        var tall = 1.0;
        if (crop == CROP_WHEAT) { id = 22; soil = 0.92; bare = 0.95; }
        if (crop == CROP_PLOUGHED) { id = 0; soil = 0.95; bare = 1.0; }
        if (crop == CROP_GREENS) { id = 0; soil = 0.8; bare = 0.6; }
        // hay lies mown in swathes
        if (crop == CROP_HAY) { tall = 0.75; id = 22; soil = 0.75 * smoothstep(0.35, 0.65, 0.5 + 0.5 * sin(fd.w * 6.2831853 / 3.4)); }
        if (crop == CROP_PASTURE || crop == CROP_ORCHARD) { tall = 0.4; }
        // furrows and rows run along the field; finer than a few texels they are their mean
        if (crop == CROP_PLOUGHED || crop == CROP_GREENS) {
            let ridge = 0.5 + 0.5 * sin(fd.w * 6.2831853 / 1.3);
            soil *= mix(0.8, 0.45 + 0.55 * ridge, 1.0 - smoothstep(0.2, 0.5, tx));
        }
        // the drill's rows in the corn
        if (crop == CROP_WHEAT) { soil *= mix(0.92, 0.7 + 0.3 * sin(fd.w * 6.2831853 / 0.9), 1.0 - smoothstep(0.12, 0.35, tx)); }
        let k = soil * inside;
        if (k > 0.02) {
            let two = mq.w.xy * ((1.0 - k) / max(mq.w.x + mq.w.y, 1.0e-3));
            mq.id = vec3<i32>(id, mq.id.x, mq.id.y);
            mq.w = vec3<f32>(k, two.x, two.y);
        }
        st.cover *= 1.0 - bare * inside;
        st.tall *= mix(1.0, tall, inside);
    }
    // streets and paths, and what is trodden around a house
    let bu = built(xz);
    if (min(bu.x, bu.y) < 4.0 && aw > 0.25) {
        let on = clamp(0.5 - bu.x / max(tx, 0.7), 0.0, 1.0) * select(0.88, 1.0, bu.z > 0.5);
        let yard = 0.75 * (1.0 - smoothstep(0.1, 1.7, bu.y + 0.9 * (vnoise(xz * 0.9) - 0.5)));
        let k = max(on, yard);
        if (k > 0.02) {
            let two = mq.w.xy * ((1.0 - k) / max(mq.w.x + mq.w.y, 1.0e-3));
            mq.id = vec3<i32>(select(M_TRAIL, M_HARD, bu.z > 0.5 || yard > on), mq.id.x, mq.id.y);
            mq.w = vec3<f32>(k, two.x, two.y);
            st.cover *= 1.0 - k;
            st.tall *= 1.0 - k;
        }
    }
    // yards and verges among houses, worn by use; where a texel is wider than the patches, their mean is left
    if (aw > 0.25) {
        let yg = yard_ground(xz);
        let wide = smoothstep(0.5, 2.0, tx);
        let k = 0.8 * mix(yg.x, yg.x * 0.6, wide) * (1.0 - clamp(0.5 - bu.x / max(tx, 0.7), 0.0, 1.0));
        if (k > 0.02) {
            let two = mq.w.xy * ((1.0 - k) / max(mq.w.x + mq.w.y, 1.0e-3));
            mq.id = vec3<i32>(0, mq.id.x, mq.id.y);
            mq.w = vec3<f32>(k, two.x, two.y);
            st.cover *= 1.0 - k;
        }
        st.tall *= yg.y * (1.0 - k);
        st.cmy = clamp(st.cmy - 0.45 * yg.z, 0.0, 1.0);
        st.sward = mix(st.sward, st.sward * select(vec3<f32>(0.75, 0.95, 0.8), vec3<f32>(1.7, 1.25, 0.55), yg.z > 0.0), min(abs(yg.z), 1.0));
    }
    let p = gt & vec2<i32>(2047);
    textureStore(out_l, p, tl.z, vec4<f32>(h0, wy, st.drift, st.tall));
    textureStore(out_h, p, tl.z, vec4<f32>(h0, 0.0, 0.0, 0.0));
    textureStore(out_a, p, tl.z, vec4<f32>(st.cmx, st.cmy, st.big, st.ptch));
    textureStore(out_b, p, tl.z, vec4<f32>(st.dens0, st.reg, st.pat2, clamp(aw * 0.125, 0.0, 1.0)));
    textureStore(out_c, p, tl.z, vec4<f32>(sqrt(clamp(st.sward, vec3<f32>(0.0), vec3<f32>(1.0))), st.cover));
    let w = vec2<u32>(clamp(mq.w.xy, vec2<f32>(0.0), vec2<f32>(1.0)) * 127.0 + 0.5);
    textureStore(out_m, p, tl.z, vec4<u32>(u32(mq.id.x) | (u32(mq.id.y) << 6u) | (u32(mq.id.z) << 12u) | (w.x << 18u) | (w.y << 25u), 0u, 0u, 0u));
}
