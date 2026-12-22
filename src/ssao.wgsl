// Contact shadows of the sky light: how much of the surroundings of a pixel is blocked by nearby geometry, from the depth buffer alone.
// Pass 1 finds it with three rings of taps (cracks, twigs and blades; roots, stones and trunk feet; crowns, banks and forest edges),
// pass 2 (ssaoblur.wgsl) blurs it over 4x4 pixels without crossing depth edges. post.wgsl multiplies the frame by the result.
// With rays on, the rays find what the trees, houses and banks hide; what they do not know (furniture, eaves, frames, fences, most people) is
// left to the two narrow rings here, with four taps each (and ssaoblur.wgsl gathers 2x2 then): about a third of the reads of the full pass.
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;
struct AV { @builtin(position) pos: vec4<f32> }
@vertex
fn vs_ao(@builtin(vertex_index) vi: u32) -> AV {
    var o: AV;
    o.pos = vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
// view-space position (x right, y up, z forward) of a pixel; the depth is reversed and infinite, with the near plane at 0.1 m
fn view_p(p0: vec2<i32>, p_max: vec2<i32>, cam_scale: vec2<f32>, cam_bias: vec2<f32>) -> vec3<f32> {
    let p = clamp(p0, vec2<i32>(0), p_max);
    let z = 0.1 / max(textureLoad(dep, p, 0), 1.0e-7);
    return vec3<f32>(vec2<f32>(p) * cam_scale + cam_bias, 1.0) * z;
}
@fragment
fn fs_ao(in: AV) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(dep));
    let p_max = size - 1;
    let inv_size = 1.0 / vec2<f32>(size);
    let cam_scale = vec2<f32>(g.cam_right.w * 2.0, -g.cam_up.w * 2.0) * inv_size;
    let cam_bias = vec2<f32>(g.cam_right.w, -g.cam_up.w) * (inv_size - 1.0);
    let px = min(vec2<i32>(in.pos.xy * 2.0), p_max);          // half resolution
    let c = view_p(px, p_max, cam_scale, cam_bias);
    if (c.z > 900.0) { return vec4<f32>(1.0, 60000.0, 0.0, 1.0); }
    // the normal from the neighbours on the nearer side, picking in-bounds side at borders
    let l = view_p(px - vec2<i32>(1, 0), p_max, cam_scale, cam_bias);
    let r = view_p(px + vec2<i32>(1, 0), p_max, cam_scale, cam_bias);
    let u = view_p(px - vec2<i32>(0, 1), p_max, cam_scale, cam_bias);
    let b = view_p(px + vec2<i32>(0, 1), p_max, cam_scale, cam_bias);
    let dx = select(r - c, c - l, px.x > 0 && (px.x >= p_max.x || abs(l.z - c.z) < abs(r.z - c.z)));
    let dy = select(b - c, c - u, px.y > 0 && (px.y >= p_max.y || abs(u.z - c.z) < abs(b.z - c.z)));
    var n = cross(dx, dy);
    n = n * inverseSqrt(max(dot(n, n), 1.0e-24));
    if (dot(n, c) > 0.0) { n = -n; }
    let ppm = f32(size.y) * 0.5 / (g.cam_up.w * c.z);      // pixels per metre at this depth
    let max_rad = 0.32 * g.cam_up.w * c.z;
    // (with rays on: four turns in a 2x2 pattern, which the 2x2 of pass 2 averages out whole, instead of grain)
    let cell = (i32(in.pos.x) & 1) * 2 + (i32(in.pos.y) & 1);
    let rot = select(ign(in.pos.xy), f32(cell) * 0.25 + 0.07, RT_PIPELINE) * 6.2831853;
    var base_dir = vec2<f32>(cos(rot), sin(rot));
    let jit = select(ign(in.pos.yx + vec2<f32>(17.0, 41.0)), (f32((cell * 3 + 1) & 3) + 0.5) * 0.25, RT_PIPELINE);
    let GA_C = -0.73736886;
    let GA_S = 0.67549032;
    let R11_C = 0.45359612;
    let R11_S = 0.89120736;
    let taps = select(9, 4, RT_PIPELINE);
    let each = 1.0 / f32(taps);
    var occ = 0.0;
    for (var ring = 0; ring < 3; ring++) {
        // world radius of the ring, kept between a few pixels and a fraction of the screen
        var rad = select(0.30 + c.z * 0.012, 1.6 + c.z * 0.035, ring == 1);
        if (ring == 2) { rad = 0.09 + c.z * 0.004; }
        rad = min(rad, max_rad);
        let rad_px = rad * ppm;
        var dir = base_dir;
        base_dir = vec2<f32>(base_dir.x * R11_C - base_dir.y * R11_S, base_dir.x * R11_S + base_dir.y * R11_C);
        let ring_w = smoothstep(2.5, 4.5, rad_px);
        if (ring_w <= 0.0 || (RT_PIPELINE && ring == 1)) { continue; }
        let inv_rad2 = 1.0 / (rad * rad);
        var s = 0.0;
        var f = jit * each;
        for (var i = 0; i < taps; i++) {
            let q = px + vec2<i32>(floor(dir * max(sqrt(f) * rad_px, 1.0) + 0.5));
            dir = vec2<f32>(dir.x * GA_C - dir.y * GA_S, dir.x * GA_S + dir.y * GA_C);
            f += each;
            if (any(q < vec2<i32>(0)) || any(q > p_max)) { continue; }
            let v = view_p(q, p_max, cam_scale, cam_bias) - c;
            let vv = dot(v, v);
            let k = max(1.0 - vv * inv_rad2, 0.0);
            s += k * max(dot(v, n) * inverseSqrt(vv + 1.0e-6) - 0.12, 0.0);
        }
        occ += s * each * ring_w * select(select(4.5, 2.4, ring == 1), 2.2, ring == 2);
    }
    let fade = 1.0 - smoothstep(500.0, 900.0, c.z);
    // (the depth goes with it: pass 2 then gathers both with rays on, instead of reading the depth buffer for every pixel of them)
    return vec4<f32>(clamp(1.0 - occ * fade, 0.0, 1.0), c.z, 0.0, 1.0);
}
