// Pass 2 of the ambient occlusion: from half to full resolution, over 4x4 of its pixels, ignoring those at another depth.
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;
@group(0) @binding(41) var aot: texture_2d<f32>;
struct AV { @builtin(position) pos: vec4<f32> }
@vertex
fn vs_ao(@builtin(vertex_index) vi: u32) -> AV {
    var o: AV;
    o.pos = vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
@fragment
fn fs_blur(in: AV) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(dep));
    let px = vec2<i32>(in.pos.xy);
    let z0 = 0.1 / max(textureLoad(dep, px, 0), 1.0e-7);
    if (z0 > 900.0) { return vec4<f32>(1.0); }
    let half_ = vec2<i32>(textureDimensions(aot));
    let base = vec2<i32>(floor(in.pos.xy * 0.5 - 0.5));
    let s_max = size - 1;
    let h_max = half_ - 1;
    let inv_dz = 1.0 / (0.02 * z0 + 0.05);
    var s = 0.0;
    var w = 0.0;
    // (with rays on only the 2x2 round the pixel: a quarter of the reads, they hold one each of ssao.wgsl's four turns)
    let lo = select(-1, 0, RT_PIPELINE);
    let hi = select(3, 2, RT_PIPELINE);
    for (var y = lo; y < hi; y++) {
        let wy = select(1.0, 0.5, y == -1 || y == 2);
        for (var x = lo; x < hi; x++) {
            let wx = select(1.0, 0.5, x == -1 || x == 2);
            let q = clamp(base + vec2<i32>(x, y), vec2<i32>(0), h_max);
            let z = 0.1 / max(textureLoad(dep, min(q * 2 + 1, s_max), 0), 1.0e-7);
            let k = max(1.0 - abs(z - z0) * inv_dz, 1.0e-5) * (wx * wy);
            s += textureLoad(aot, q, 0).r * k;
            w += k;
        }
    }
    return vec4<f32>(s / max(w, 1.0e-6));
}
