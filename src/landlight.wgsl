// Sunlight left by hills and clouds just above the ground, once per frame and square metre around the camera (read by land_light).
@group(0) @binding(95) var land_o: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(96) var land_prev: texture_2d<f32>;
@group(0) @binding(97) var<uniform> land_u: vec4<i32>; // xy = cam_i - old_cam_i, z = reuse mode (0 full, 1 reuse)
@group(0) @binding(98) var land_cs_w: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(99) var land_cs_r: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn land_cs(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x > 64u || gid.y > 64u || g.sun.y <= -0.01) { return; }
    let cxz = floor(g.cam_pos.xz) + vec2<f32>(f32(gid.x) * 8.0, f32(gid.y) * 8.0) + 0.5 - LAND_N * 0.5;
    var ch = hmap_h(cxz);
    if (ch < -9000.0) { ch = land_h(cxz); }
    let cs = cloud_shadow(vec3<f32>(cxz.x, max(ch, 0.0), cxz.y));
    textureStore(land_cs_w, gid.xy, vec4<f32>(cs, 0.0, 0.0, 1.0));
}
@compute @workgroup_size(8, 8)
fn land(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    if (g.sun.y <= -0.01) {
        textureStore(land_o, gid.xy, vec4<f32>(0.0, 0.0, 0.0, 1.0));
        return;
    }
    let c00 = textureLoad(land_cs_r, wid.xy, 0).r;
    let c10 = textureLoad(land_cs_r, wid.xy + vec2<u32>(1u, 0u), 0).r;
    let c01 = textureLoad(land_cs_r, wid.xy + vec2<u32>(0u, 1u), 0).r;
    let c11 = textureLoad(land_cs_r, wid.xy + vec2<u32>(1u, 1u), 0).r;
    let base = floor(g.cam_pos.xz) + vec2<f32>(wid.xy * 8u) + 0.5 - LAND_N * 0.5;
    let n = i32(LAND_N);
    let q = vec2<i32>(gid.xy) + land_u.xy;
    var hs = 0.0;
    if (land_u.z != 0 && q.x >= 0 && q.y >= 0 && q.x < n && q.y < n) {
        hs = textureLoad(land_prev, q, 0).r;
    } else {
        let xz = base + vec2<f32>(lid.xy);
        var h = hmap_h(xz);
        if (h < -9000.0) { h = land_h(xz); }
        let p = vec3<f32>(xz.x, max(h, 0.0), xz.y);
        hs = hill_shadow(p + vec3<f32>(0.0, 1.0, 0.0));
    }
    let u = f32(lid.x) * 0.125;
    let v = f32(lid.y) * 0.125;
    let cs = mix(mix(c00, c10, u), mix(c01, c11, u), v);
    textureStore(land_o, gid.xy, vec4<f32>(hs, cs, 0.0, 1.0));
}
