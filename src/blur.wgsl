// Bloom chain: halve the frame six times, then add each level back into the one above. Standalone module (no globals).
@group(0) @binding(0) var src_t: texture_2d<f32>;
@group(0) @binding(1) var src_s: sampler;

struct BV { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs_blur(@builtin(vertex_index) vi: u32) -> BV {
    var o: BV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
fn tap(uv: vec2<f32>) -> vec3<f32> {
    // sanitize NaN/negative/+Inf before clamping so a bad pixel or sun-glint cannot poison the bloom chain
    let raw = textureSampleLevel(src_t, src_s, uv, 0.0).rgb;
    let c = min(select(vec3<f32>(0.0), raw, raw > vec3<f32>(0.0)), vec3<f32>(65504.0));
    return c * min(1.0, 10.0 / max(max(c.r, c.g), max(c.b, 1.0e-4)));
}
@fragment
fn fs_down(in: BV) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src_t));
    let c = tap(in.uv + t * vec2<f32>(-1.0, -1.0)) + tap(in.uv + t * vec2<f32>(1.0, -1.0)) + tap(in.uv + t * vec2<f32>(-1.0, 1.0)) + tap(in.uv + t * vec2<f32>(1.0, 1.0));
    return vec4<f32>(c * 0.25, 1.0);
}
@fragment
fn fs_up(in: BV) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(src_t));
    let c = textureSampleLevel(src_t, src_s, in.uv + t * vec2<f32>(-0.5, -0.5), 0.0).rgb
          + textureSampleLevel(src_t, src_s, in.uv + t * vec2<f32>(0.5, -0.5), 0.0).rgb
          + textureSampleLevel(src_t, src_s, in.uv + t * vec2<f32>(-0.5, 0.5), 0.0).rgb
          + textureSampleLevel(src_t, src_s, in.uv + t * vec2<f32>(0.5, 0.5), 0.0).rgb;
    return vec4<f32>(c * 0.25, 1.0);
}
