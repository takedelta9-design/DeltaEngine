// The mist (mist.wgsl) from half to full resolution, over 4x4 of its pixels, ignoring those at another depth.
// An 8x8 full-res output workgroup reads an exact 8x8 half-res tile into LDS (16x fewer depth/mist fetches).
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;
@group(0) @binding(41) var mist_h: texture_2d<f32>;
@group(0) @binding(42) var mist_out: texture_storage_2d<rgba16float, write>;
var<workgroup> sh_m: array<vec4<f32>, 64>;
var<workgroup> sh_z: array<f32, 64>;
@compute @workgroup_size(8, 8)
fn cs_blur(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>, @builtin(workgroup_id) wid: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(dep));
    let half_ = vec2<i32>(textureDimensions(mist_h));
    let h_max = half_ - 1;
    let s_max = size - 1;
    let tile0 = vec2<i32>(wid.xy) * 4 - 2;
    let q = clamp(tile0 + vec2<i32>(lid.xy), vec2<i32>(0), h_max);
    let li = lid.y * 8u + lid.x;
    sh_m[li] = textureLoad(mist_h, q, 0);
    sh_z[li] = 0.1 / max(textureLoad(dep, min(q * 2 + 1, s_max), 0), 1.0e-7);
    workgroupBarrier();
    let px = vec2<i32>(gid.xy);
    if (px.x >= size.x || px.y >= size.y) { return; }
    let lb = (lid.xy + 1u) >> vec2<u32>(1u);
    let ns = clamp(i32(textureNumSamples(dep)), 1, 8);
    let inv_ns = 1.0 / f32(ns);
    var d_min = 1.0e9;
    var d_max = 0.0;
    var d4 = vec4<f32>(0.0);
    if (ns == 4) {
        d4 = max(vec4<f32>(textureLoad(dep, px, 0), textureLoad(dep, px, 1), textureLoad(dep, px, 2), textureLoad(dep, px, 3)), vec4<f32>(1.0e-7));
        d_min = min(min(d4.x, d4.y), min(d4.z, d4.w));
        d_max = max(max(d4.x, d4.y), max(d4.z, d4.w));
    } else {
        for (var i = 0; i < ns; i++) {
            let di = max(textureLoad(dep, px, i), 1.0e-7);
            d_min = min(d_min, di);
            d_max = max(d_max, di);
        }
    }
    var out_c = vec4<f32>(0.0);
    if (d_max < d_min * 1.15) {
        let z0 = 0.1 / d_max;
        let inv_dz = 1.0 / (mix(0.04, 0.4, smoothstep(50.0, 600.0, z0)) * z0 + 0.05);
        var s = vec4<f32>(0.0);
        var w = 0.0;
        for (var y = 0u; y < 4u; y++) {
            let row = (lb.y + y) * 8u + lb.x;
            for (var x = 0u; x < 4u; x++) {
                let idx = row + x;
                let k = max(1.0 - abs(sh_z[idx] - z0) * inv_dz, 1.0e-4);
                s += sh_m[idx] * k;
                w += k;
            }
        }
        out_c = s / w;
    } else {
        // an edge runs through this pixel: accumulate near and far weights in one 4x4 pass
        let lo = 0.1 / d_max;
        let hi = 0.1 / d_min;
        let d_thresh = sqrt(d_min * d_max);
        var near = 0.0;
        if (ns == 4) {
            near = dot(vec4<f32>(d4 > vec4<f32>(d_thresh)), vec4<f32>(0.25));
        } else {
            for (var i = 0; i < ns; i++) {
                near += select(0.0, inv_ns, max(textureLoad(dep, px, i), 1.0e-7) > d_thresh);
            }
        }
        let inv_dz_hi = 1.0 / (mix(0.04, 0.4, smoothstep(50.0, 600.0, hi)) * hi + 0.05);
        let inv_dz_lo = 1.0 / (mix(0.04, 0.4, smoothstep(50.0, 600.0, lo)) * lo + 0.05);
        var s_hi = vec4<f32>(0.0);
        var w_hi = 0.0;
        var s_lo = vec4<f32>(0.0);
        var w_lo = 0.0;
        for (var y = 0u; y < 4u; y++) {
            let row = (lb.y + y) * 8u + lb.x;
            for (var x = 0u; x < 4u; x++) {
                let idx = row + x;
                let zq = sh_z[idx];
                let m = sh_m[idx];
                let kh = max(1.0 - abs(zq - hi) * inv_dz_hi, 1.0e-4);
                let kl = max(1.0 - abs(zq - lo) * inv_dz_lo, 1.0e-4);
                s_hi += m * kh;
                w_hi += kh;
                s_lo += m * kl;
                w_lo += kl;
            }
        }
        out_c = mix(s_hi / w_hi, s_lo / w_lo, near);
    }
    textureStore(mist_out, px, out_c);
}
