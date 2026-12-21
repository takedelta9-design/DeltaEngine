// Occlusion map for the tree cull: for every 8x8 block of pixels the farthest depth in it (all four samples), so anything behind that is
// hidden everywhere in the block. A second, 4 times coarser level serves trees that cover many blocks. Depth is reversed: farther = smaller.
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;
@group(0) @binding(50) var out_t: texture_storage_2d<r32float, write>;
@group(0) @binding(51) var fine_t: texture_2d<f32>;

var<workgroup> wg_z: array<f32, 64>;

// One 8x8 workgroup produces one output texel (each lane loads one pixel across all MSAA samples, then reduces in LDS).
@compute @workgroup_size(8, 8)
fn hiz_a(
    @builtin(global_invocation_id) id: vec3<u32>,
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_index) li: u32,
) {
    let size = vec2<i32>(textureDimensions(dep));
    let p = vec2<i32>(id.xy);
    var z = 1.0;
    if (p.x < size.x && p.y < size.y) {
        let ns = i32(textureNumSamples(dep));
        for (var s = 0; s < ns; s++) {
            z = min(z, textureLoad(dep, p, s));
            if (z <= 0.0) { break; }    // sky in the block: it hides nothing
        }
    }
    wg_z[li] = z;
    workgroupBarrier();
    if (li < 8u) {
        var m = wg_z[li];
        m = min(m, wg_z[li + 8u]);
        m = min(m, wg_z[li + 16u]);
        m = min(m, wg_z[li + 24u]);
        m = min(m, wg_z[li + 32u]);
        m = min(m, wg_z[li + 40u]);
        m = min(m, wg_z[li + 48u]);
        m = min(m, wg_z[li + 56u]);
        wg_z[li] = m;
    }
    workgroupBarrier();
    if (li == 0u) {
        let out_size = vec2<i32>(textureDimensions(out_t));
        let out_p = vec2<i32>(wid.xy);
        if (out_p.x < out_size.x && out_p.y < out_size.y) {
            let m0 = min(min(wg_z[0], wg_z[1]), min(wg_z[2], wg_z[3]));
            let m1 = min(min(wg_z[4], wg_z[5]), min(wg_z[6], wg_z[7]));
            textureStore(out_t, out_p, vec4<f32>(min(m0, m1), 0.0, 0.0, 0.0));
        }
    }
}

// One 8x8 workgroup reduces four disjoint 4x4 sub-quads of fine_t into a 2x2 block of out_t.
@compute @workgroup_size(8, 8)
fn hiz_b(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let size = vec2<i32>(textureDimensions(fine_t));
    let p = vec2<i32>(wid.xy) * 8 + vec2<i32>(lid.xy);
    var z = 1.0;
    if (p.x < size.x && p.y < size.y) {
        z = textureLoad(fine_t, p, 0).r;
    }
    let qx = lid.x >> 2u;
    let qy = lid.y >> 2u;
    let si = ((lid.y & 3u) << 2u) | (lid.x & 3u);
    let slot = (qy << 5u) | (qx << 4u) | si;
    wg_z[slot] = z;
    workgroupBarrier();
    if (si < 4u) {
        let m0 = min(wg_z[slot], wg_z[slot + 4u]);
        let m1 = min(wg_z[slot + 8u], wg_z[slot + 12u]);
        wg_z[slot] = min(m0, m1);
    }
    workgroupBarrier();
    if (si == 0u) {
        let out_size = vec2<i32>(textureDimensions(out_t));
        let out_p = vec2<i32>(wid.xy) * 2 + vec2<i32>(i32(qx), i32(qy));
        if (out_p.x < out_size.x && out_p.y < out_size.y) {
            let m0 = min(wg_z[slot], wg_z[slot + 1u]);
            let m1 = min(wg_z[slot + 2u], wg_z[slot + 3u]);
            textureStore(out_t, out_p, vec4<f32>(min(m0, m1), 0.0, 0.0, 0.0));
        }
    }
}
