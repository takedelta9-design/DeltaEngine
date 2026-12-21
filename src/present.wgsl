// The finished frame onto the window, filling it at any size without stretching, with the parameter panel over it.
@group(0) @binding(0) var img: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var panel: texture_2d<f32>;    // colour already multiplied by its alpha, window pixels, top left corner
@group(0) @binding(3) var<uniform> crop: vec4<f32>;  // share of the picture that fits the window's shape
@vertex
fn vs_show(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_show(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = (pos.xy * crop.zw - 0.5) * crop.xy + 0.5;
    let c = textureSampleLevel(img, smp, uv, 0.0).rgb;
    var o = select(1.055 * pow(max(c, vec3<f32>(0.0031308)), vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
    let dith = (fract(52.9829189 * fract(dot(pos.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5) * (1.0 / 255.0);
    o = clamp(o + dith, vec3<f32>(0.0), vec3<f32>(1.0));
    let p = vec2<i32>(pos.xy);
    if (all(p < vec2<i32>(textureDimensions(panel)))) {
        let q = textureLoad(panel, p, 0);
        o = o * (1.0 - q.a) + q.rgb;
    }
    return vec4<f32>(o, 1.0);
}
