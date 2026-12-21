// The shadow of a bird in a near map of the sun
@group(0) @binding(230) var<storage, read> bbone: array<vec4<f32>>;
@group(0) @binding(231) var<storage, read> binst: array<vec4<f32>>;
@group(0) @binding(232) var balb: texture_2d<f32>;
@group(0) @binding(234) var bsmp: sampler;
@group(0) @binding(236) var<uniform> sun: mat4x4<f32>;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
@vertex
fn vs(@location(0) pos: vec3<f32>, @location(3) uv: vec2<f32>, @location(5) b: vec4<u32>, @location(6) w: vec4<f32>, @builtin(instance_index) ii: u32) -> V {
    let a = binst[ii * 4u];
    let first = u32(a.x + 0.5);
    var wp = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k++) {
        if (w[k] <= 0.0) { continue; }
        let i = (first + b[k]) * 2u;
        wp += w[k] * (turned(bbone[i], pos * a.y) + bbone[i + 1u].xyz);
    }
    var o: V;
    o.pos = sun * vec4<f32>(wp, 1.0);
    o.pos.z = max(o.pos.z, 0.0);
    o.uv = uv;
    return o;
}
@fragment
fn fs(in: V) {
    let a = textureSample(balb, bsmp, in.uv).a;
    if (a < 0.5) { discard; }
}
