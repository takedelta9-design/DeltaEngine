// Where every pixel of a person was a frame ago, for the rebuild over time (taa.wgsl). Without it the picture is gathered as if people
// stood still, and whoever runs is softened. Skin and clothes know both places of each of their points; hair, eyes and lashes are taken
// to turn with the head.
struct T {
    draw: mat4x4<f32>,   // as the picture is drawn, with its shift of a part of a pixel
    now: mat4x4<f32>,    // without it
    was: mat4x4<f32>,    // the frame before
    turn: mat4x4<f32>,   // from where a point of the head is to where it was
    eye: vec4<f32>,      // w: 1 = what is no mesh turns with the head, 0 = leave it out
    right: vec4<f32>,    // w: tan of half the width of view
    up: vec4<f32>,       // w: the same for the height
    fwd: vec4<f32>,
}
@group(0) @binding(0) var<uniform> t: T;
struct TV { @builtin(position) clip: vec4<f32>, @location(0) a: vec3<f32>, @location(1) b: vec3<f32> }
fn moved(p: vec3<f32>, q: vec3<f32>) -> TV {
    var o: TV;
    o.clip = t.draw * vec4<f32>(p, 1.0);
    o.clip.z *= 1.0008;          // the same surface again: a hair nearer, so it passes its own depth (reversed: nearer is larger)
    o.a = (t.now * vec4<f32>(p, 1.0)).xyw;
    o.b = (t.was * vec4<f32>(q, 1.0)).xyw;
    return o;
}
@group(1) @binding(0) var<storage, read> pos: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read> old: array<vec4<f32>>;
@group(1) @binding(2) var<storage, read> corner: array<vec4<f32>>;
@vertex
fn vs_body(@builtin(vertex_index) i: u32) -> TV {
    let k = bitcast<u32>(corner[i].x);
    return moved(pos[k].xyz, old[k].xyz);
}
@vertex
fn vs_cloth(@location(0) p: vec3<f32>, @location(1) q: vec3<f32>) -> TV { return moved(p, q); }
fn step_of(a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    if (a.z < 0.02 || b.z < 0.02) { return vec2<f32>(0.0); }
    return (b.xy / b.z - a.xy / a.z) * vec2<f32>(0.5, -0.5);
}
@fragment
fn fs_move(v: TV) -> @location(0) vec4<f32> { return vec4<f32>(step_of(v.a, v.b), 0.0, 1.0); }

// all of it together: what the meshes said, and the head for the rest
@group(1) @binding(3) var mesh_t: texture_2d<f32>;
@group(1) @binding(4) var alb_t: texture_2d<f32>;      // a: distance, 0 where nobody is
@vertex
fn vs_fill(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_fill(@builtin(position) c: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(c.xy);
    let m = textureLoad(mesh_t, q, 0);
    if (m.a > 0.4) { return vec4<f32>(m.xy / m.a, 0.0, 1.0); }
    let a0 = textureLoad(alb_t, q, 0).a;
    if (t.eye.w < 0.5 || a0 <= 0.001) { return vec4<f32>(0.0); }
    // at an edge the distance is mixed with nothing: the farthest of the pixels around is a whole one
    let dim = textureDimensions(alb_t);
    let last = vec2<i32>(dim) - 1;
    var d = a0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            if (x == 0 && y == 0) { continue; }
            d = max(d, textureLoad(alb_t, clamp(q + vec2<i32>(x, y), vec2<i32>(0), last), 0).a);
        }
    }
    let n = c.xy * (2.0 / vec2<f32>(dim)) - 1.0;
    let p = t.eye.xyz + normalize(t.fwd.xyz + t.right.xyz * (n.x * t.right.w) - t.up.xyz * (n.y * t.up.w)) * d;
    let o = t.turn * vec4<f32>(p, 1.0);
    return vec4<f32>(step_of((t.now * vec4<f32>(p, 1.0)).xyw, (t.was * vec4<f32>(o.xyz, 1.0)).xyw), 0.0, 1.0);
}
