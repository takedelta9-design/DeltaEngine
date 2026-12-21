// What FSR has to know of every drawn pixel (fsr.rs): how far what it shows has moved since the frame before, as a share of the picture
// and without the shift of a part of a pixel each frame is drawn with, and its depth (1 at the near plane, 0 for the sky). And the picture
// itself without what is no number: FSR builds on its own last answer, so one broken pixel would stay and grow.
@group(0) @binding(110) var t_cur: texture_2d<f32>;
@group(0) @binding(112) var t_dep: texture_depth_multisampled_2d;
@group(0) @binding(114) var t_trail: texture_2d<f32>;               // what people and birds moved by themselves and with the camera
struct Moved { @location(0) by: vec2<f32>, @location(1) z: f32, @location(2) col: vec4<f32> }
@vertex
fn vs_motion(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_motion(@builtin(position) p: vec4<f32>) -> Moved {
    var o: Moved;
    let k = vec2<i32>(p.xy);
    o.z = textureLoad(t_dep, k, 0);
    let c = textureLoad(t_cur, k, 0).rgb;
    o.col = vec4<f32>(min(select(vec3<f32>(0.0), c, c > vec3<f32>(0.0)), vec3<f32>(3.0e4)), 1.0);
    let went = textureLoad(t_trail, k, 0);
    if (went.a > 0.5) {
        o.by = went.xy;
        return o;
    }
    let at = p.xy / vec2<f32>(textureDimensions(t_dep));
    // without the shift
    let n = vec2<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0) - g.jit.xy;
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * (n.x * g.cam_right.w) + g.cam_up.xyz * (n.y * g.cam_up.w);
    var was: vec4<f32>;
    if (o.z > 0.0) { was = g.prev_rel * vec4<f32>(rel_at(ray, o.z), 1.0); } else { was = g.prev_rel * vec4<f32>(ray, 0.0); }
    if (was.w > 0.0) { o.by = (was.xy / was.w - n) * vec2<f32>(0.5, -0.5); }
    return o;
}
