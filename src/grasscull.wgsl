// Picks the grass cells worth drawing this frame: grass on them, in range, inside the view, not behind what the last frame showed. Three
// lists, which differ only in how many points draw a blade's curve. After sward.wgsl and occl.wgsl.
@group(0) @binding(36) var<storage, read> gcell: array<vec4<u32>>;
@group(0) @binding(42) var<storage, read_write> l0: array<u32>;
@group(0) @binding(43) var<storage, read_write> l1: array<u32>;
@group(0) @binding(44) var<storage, read_write> l2: array<u32>;
@group(0) @binding(45) var<storage, read_write> gargs: array<atomic<u32>, 16>;
@group(0) @binding(46) var<storage, read_write> lp: array<u32>;
var<workgroup> wg_cnt: array<atomic<u32>, 4>;
var<workgroup> wg_base: array<u32, 4>;

@compute @workgroup_size(256)
fn gcull(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
    if (lid.x < 4u) { atomicStore(&wg_cnt[lid.x], 0u); }
    workgroupBarrier();
    let slot = patch_slot(gid.x);
    var bucket = 3u;
    var slot_off = 0u;
    var fmask = 0u;
    var p_off = 0u;
    if (slot < GL * GN * GN) {
        let level = grass_level(slot);
        let csz = grass_size(level);
        let xz = (vec2<f32>(grass_cell_at(slot, level, csz)) + 0.5) * csz;
        let dxz = xz - g.cam_pos.xz;
        let r_xz = grass_range(level) * 0.95 + csz * 1.2 + 4.0;
        if (dot(dxz, dxz) <= r_xz * r_xz && gcell[slot * 3u + 1u].y != 0u) {
            let tall = bitcast<f32>(gcell[slot * 3u + 2u].x);
            let h4 = bitcast<vec4<f32>>(gcell[slot * 3u]);
            let hmin = min(min(h4.x, h4.y), min(h4.z, h4.w));
            let hmax = max(max(h4.x, h4.y), max(h4.z, h4.w));
            let h_top = hmax + tall * 1.85;
            let p = vec3<f32>(xz.x, (hmin + h_top) * 0.5, xz.y);
            let rad = csz * 0.75 + (h_top - hmin) * 0.5 + 0.1;
            let rel = p - g.cam_pos.xyz;
            let d2 = dot(rel, rel);
            let rmax = grass_range(level) * 0.95 + rad;
            if (d2 <= rmax * rmax && dot(rel, g.cam_fwd.xyz) >= -rad) {
                var inside = true;
                for (var k = 0u; k < 4u; k++) {
                    if (dot(g.planes[k].xyz, p) + g.planes[k].w < -rad) { inside = false; break; }
                }
                if (inside) {
                    let dist = sqrt(d2);
                    if (!occluded(p, rad, dist)) {
                        let r = 0.85 + 0.3 * f32(hash_u(slot) & 255u) * (1.0 / 255.0);
                        let near = max(dist - rad, 0.0) * r;
                        bucket = select(select(2u, 1u, near < 26.0), 0u, near < 7.0);
                        slot_off = atomicAdd(&wg_cnt[bucket], 1u);
                        if (bucket == 0u) {
                            fmask = gcell[slot * 3u + 2u].w & 15u;
                            let nfl = countOneBits(fmask);
                            if (nfl > 0u) { p_off = atomicAdd(&wg_cnt[3u], nfl); }
                        }
                    }
                }
            }
        }
    }
    workgroupBarrier();
    if (lid.x < 4u) {
        let c = atomicLoad(&wg_cnt[lid.x]);
        if (c > 0u) { wg_base[lid.x] = atomicAdd(&gargs[lid.x * 4u + 1u], c); }
    }
    workgroupBarrier();
    if (bucket == 0u) {
        l0[wg_base[0u] + slot_off] = slot;
        if (fmask != 0u) {
            var dst = wg_base[3u] + p_off;
            for (var b = 0u; b < 4u; b++) {
                if (((fmask >> b) & 1u) != 0u) {
                    lp[dst] = slot | (b << 30u);
                    dst += 1u;
                }
            }
        }
    } else if (bucket == 1u) {
        l1[wg_base[1u] + slot_off] = slot | 0x40000000u;
    } else if (bucket == 2u) {
        l2[wg_base[2u] + slot_off] = slot | 0x80000000u;
    }
}
