// The sun's rays for the ground, followed before it is shaded: two opposite ones across the sun's disc for every block of 2x2 pixels, another
// pixel of the block every frame. In here they stay together and cost a fraction of what they did inside the ground's own program, which
// had to keep all it knew about the ground in registers while it waited for them. Read by ground_sun in rays.wgsl.
@group(0) @binding(46) var pre_d: texture_depth_multisampled_2d;
@group(0) @binding(146) var sun_out: texture_storage_2d<rg32float, write>;

@compute @workgroup_size(8, 8)
fn rt_sun_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let dim = textureDimensions(sun_out);
    if (gid.x >= dim.x || gid.y >= dim.y) { return; }
    let size = vec2<i32>(textureDimensions(pre_d));
    let px = min(vec2<i32>(gid.xy) * 2 + gsun_off(), size - 1);
    let z = textureLoad(pre_d, px, 0);
    var s = 1.0;
    let sd = g.sun.xyz;
    if (z > 0.0 && sd.y > -0.01 && pv(P_SHADOW_STRENGTH) > 0.001) {
        let u = (vec2<f32>(px) + 0.5) * (2.0 / vec2<f32>(size)) - 1.0;
        let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((u.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((u.y + g.jit.y) * g.cam_up.w);
        let q = world_of(rel_at(ray, z)) + vec3<f32>(0.0, 0.08, 0.0);
        let w = ray_trust(q);
        if (w > 0.001) {
            let ll = land_light_near(q);
            let off_map = max(abs(q.x - g.cam_pos.x), abs(q.z - g.cam_pos.z)) > 250.0;
            if (off_map || ll.x * ll.y > 0.001) {
                let seed = ray_seed(vec2<f32>(px));
                let t1 = normalize(cross(sd, select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(sd.z) > 0.92)));
                let t2 = cross(sd, t1);
                let a = seed.x * 6.2831853;
                let off = (t1 * cos(a) + t2 * sin(a)) * (sqrt(seed.y) * 0.0054 * pv(P_SHADOW_SOFT));
                var v = 0.0;
                for (var i = 0; i < 2; i++) {
                    if (!tlas_any_hit(q, normalize(sd + off * (1.0 - 2.0 * f32(i))), 0.03, 480.0, 0xffu)) { v += 0.5; }
                }
                s = mix(1.0, v, w);
            }
        }
    }
    textureStore(sun_out, vec2<i32>(gid.xy), vec4<f32>(s, z, 0.0, 0.0));
}
