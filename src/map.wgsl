// The world from above on the screen (making.rs): one picture turning into the next
struct M {
    rect: vec4<f32>, // left, top, right, bottom in clip space
    k: vec4<f32>,    // x how far it has turned, y how much of it shows
}
@group(0) @binding(0) var<uniform> m: M;
@group(0) @binding(1) var was: texture_2d<f32>;
@group(0) @binding(2) var now: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex
fn vs_map(@builtin(vertex_index) i: u32) -> V {
    let q = vec2<f32>(f32(i & 1u), f32(i >> 1u));
    var o: V;
    o.pos = vec4<f32>(mix(m.rect.xy, m.rect.zw, q), 0.0, 1.0);
    o.uv = q;
    return o;
}
@fragment
fn fs_map(v: V) -> @location(0) vec4<f32> {
    let c = mix(textureSample(was, smp, v.uv).rgb, textureSample(now, smp, v.uv).rgb, m.k.x);
    return vec4<f32>(c * m.k.y, 1.0);
}
