// The relief cache. The finished surface of the ground (every material mixed as shade_ground mixes them, hex tiling, soil and roots at the
// trunks) is worked out once per place and kept as a height map in four squares around the camera: 16, 65, 262 and 1049 m wide, 2048 texels
// each, every one a torus of 32 x 32 tiles that is filled as the camera moves. Mips hold the mean and the highest point, so a ray can
// jump over everything lower than itself (relief_march in ground.wgsl).
//   rbake : fills the tiles on the list;  rmip : their mips, one level at a time
// r = mean height above the smooth terrain (m), g = highest, b = how much of it is root
@group(0) @binding(72) var rel_w: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(73) var<storage, read> tiles: array<vec4<i32>>;      // xy = tile, z = level
@group(0) @binding(76) var rel_src: texture_2d_array<f32>;
var<workgroup> tn_pos: array<vec4<f32>, 16>;
var<workgroup> tn_flg: array<u32, 16>;
@compute @workgroup_size(8, 8)
fn rbake(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let tl = tiles[wid.z];
    let tx = 0.008 * f32(1 << u32(2 * tl.z));
    let gt0 = tl.xy * 64 + vec2<i32>(wid.xy * 8u);
    let gt = gt0 + vec2<i32>(lid.xy);
    // a texel of 8 mm is as fine as a world coordinate far out: its place is counted from g.org (192000 texels of 8 mm are ORG_M)
    let lxz = (vec2<f32>(gt - vec2<i32>(g.org.xy * (1.0 / ORG_M)) * (192000 >> u32(2 * tl.z))) + 0.5) * tx;
    let xz = lxz + g.org.xy;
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
    let h0 = terrain_h(xz);
    var o = vec4<f32>(0.0);
    if (h0 > water_y) {
        tree_litter = 0.0;
        tree_needles = 0.0;
        tree_foot = vec3<f32>(1.0e9, 1.0e9, 0.0);
        if (tl.z < 2) {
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
        baking = true;
        bake_h0 = h0;
        shade_ground(vec3<f32>(lxz.x, h0, lxz.y), vec3<f32>(0.0, -1.0, 0.0), tx * g.cam_fwd.w * (0.5 / g.cam_up.w), 1.0, 0.0);
        var h = 0.0;
        var rk = 0.0;
        if (baked_rock < 1.0) {
            h = relief_at(baked_mix, lxz, tx) * (1.0 - baked_rock);
            rk = root_k;
        }
        // under a house the ground is trodden flat: no stone and no root stands up through its floor
        let inside = 1.0 - smoothstep(0.02, 0.30, built(xz).y);
        h = mix(h, min(h, 0.0) - 0.03, inside);
        o = vec4<f32>(h, h, rk * (1.0 - inside), 0.0);
    }
    textureStore(rel_w, gt & vec2<i32>(2047), tl.z, o);
}
@compute @workgroup_size(8, 8)
fn rmip(@builtin(global_invocation_id) gid: vec3<u32>) {
    let n = i32(textureDimensions(rel_w).x);       // 2048 >> mip
    let side = n >> 5u;
    if (i32(gid.x) >= side || i32(gid.y) >= side) { return; }
    let tl = tiles[gid.z];
    let p = (tl.xy * side + vec2<i32>(gid.xy)) & vec2<i32>(n - 1);
    let p2 = p * 2;
    let a = textureLoad(rel_src, p2, tl.z, 0);
    let b = textureLoad(rel_src, p2 + vec2<i32>(1, 0), tl.z, 0);
    let c = textureLoad(rel_src, p2 + vec2<i32>(0, 1), tl.z, 0);
    let d = textureLoad(rel_src, p2 + vec2<i32>(1, 1), tl.z, 0);
    let m = (a + b + c + d) * 0.25;
    textureStore(rel_w, p, tl.z, vec4<f32>(m.r, max(max(a.g, b.g), max(c.g, d.g)), m.b, 0.0));
}
@group(0) @binding(77) var rel_w4: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(78) var rel_w5: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(79) var rel_w6: texture_storage_2d_array<rgba16float, write>;
var<workgroup> rm8: array<vec4<f32>, 64>;
var<workgroup> rm4: array<vec4<f32>, 16>;
var<workgroup> rm2: array<vec4<f32>, 4>;
@compute @workgroup_size(8, 8)
fn rmip_tail(@builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let tl = tiles[wid.z];
    let p3 = (tl.xy * 8 + vec2<i32>(lid.xy)) & vec2<i32>(255);
    let p2 = p3 * 2;
    let a = textureLoad(rel_src, p2, tl.z, 0);
    let b = textureLoad(rel_src, p2 + vec2<i32>(1, 0), tl.z, 0);
    let c = textureLoad(rel_src, p2 + vec2<i32>(0, 1), tl.z, 0);
    let d = textureLoad(rel_src, p2 + vec2<i32>(1, 1), tl.z, 0);
    let m3 = (a + b + c + d) * 0.25;
    let v3 = vec4<f32>(m3.r, max(max(a.g, b.g), max(c.g, d.g)), m3.b, 0.0);
    textureStore(rel_w, p3, tl.z, v3);
    rm8[lid.y * 8u + lid.x] = v3;
    workgroupBarrier();
    if (lid.x < 4u && lid.y < 4u) {
        let bx = lid.x * 2u;
        let by = lid.y * 2u;
        let r0 = by * 8u + bx;
        let e = rm8[r0];
        let f = rm8[r0 + 1u];
        let g0 = rm8[r0 + 8u];
        let h = rm8[r0 + 9u];
        let m4 = (e + f + g0 + h) * 0.25;
        let v4 = vec4<f32>(m4.r, max(max(e.g, f.g), max(g0.g, h.g)), m4.b, 0.0);
        textureStore(rel_w4, (tl.xy * 4 + vec2<i32>(lid.xy)) & vec2<i32>(127), tl.z, v4);
        rm4[lid.y * 4u + lid.x] = v4;
    }
    workgroupBarrier();
    if (lid.x < 2u && lid.y < 2u) {
        let bx = lid.x * 2u;
        let by = lid.y * 2u;
        let r0 = by * 4u + bx;
        let e = rm4[r0];
        let f = rm4[r0 + 1u];
        let g0 = rm4[r0 + 4u];
        let h = rm4[r0 + 5u];
        let m5 = (e + f + g0 + h) * 0.25;
        let v5 = vec4<f32>(m5.r, max(max(e.g, f.g), max(g0.g, h.g)), m5.b, 0.0);
        textureStore(rel_w5, (tl.xy * 2 + vec2<i32>(lid.xy)) & vec2<i32>(63), tl.z, v5);
        rm2[lid.y * 2u + lid.x] = v5;
    }
    workgroupBarrier();
    if (lid.x == 0u && lid.y == 0u) {
        let e = rm2[0];
        let f = rm2[1];
        let g0 = rm2[2];
        let h = rm2[3];
        let m6 = (e + f + g0 + h) * 0.25;
        let v6 = vec4<f32>(m6.r, max(max(e.g, f.g), max(g0.g, h.g)), m6.b, 0.0);
        textureStore(rel_w6, tl.xy & vec2<i32>(31), tl.z, v6);
    }
}
