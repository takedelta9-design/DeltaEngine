// Post-resolve 3D volumetric cloud pass: reads MSAA depth to skip all pixels fully occluded by geometry
// closer than the cloud slab (zero frag_depth write, full RDNA 3 occlusion skipping at default mountain heights)
// and computes exact per-sample MSAA coverage against the marched cloud distance c.t for crisp edges.
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;

struct CV {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_cloud(@builtin(vertex_index) vi: u32) -> CV {
    var o: CV;
    let p = vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    o.pos = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

@fragment
fn fs_cloud(in: CV) -> @location(0) vec4<f32> {
    if (pv(P_CLOUD_COVER) < 0.004 || pv(P_CLOUD_VOL) < 0.004) { discard; }
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((in.ndc.x - g.jit.x) * g.cam_right.w) + g.cam_up.xyz * ((in.ndc.y - g.jit.y) * g.cam_up.w);
    let ray_len = length(ray);
    let d = ray * (1.0 / ray_len);
    let o = g.cam_pos.xyz;
    let span = c_slab_hits(o, d);
    let t_base = span.x;
    if (min(span.y, 52000.0) <= t_base || t_base >= 51800.0) { discard; }

    // Reversed infinite Z (near = 0.1): dot(d, cam_fwd) = 1 / ray_len, so z_ndc(t) = (0.1 * ray_len) / t.
    // Any sample with ds < z_base (including sky ds == 0.0) is farther than the cloud slab entry.
    let z_base = select(1.0e9, (0.1 * ray_len) / t_base, t_base > 0.01);
    let px = vec2<i32>(in.pos.xy);
    let ns = clamp(i32(textureNumSamples(dep)), 1, 8);
    var cov = 1.0;
    if (ns == 4) {
        let d4 = vec4<f32>(textureLoad(dep, px, 0), textureLoad(dep, px, 1), textureLoad(dep, px, 2), textureLoad(dep, px, 3));
        let d_min = min(min(d4.x, d4.y), min(d4.z, d4.w));
        if (d_min >= z_base) { discard; }
        let c = cloud_layer(o, d, in.pos.xy);
        if (c.a <= 0.003) { discard; }
        let z_c = (0.1 * ray_len) / max(c.t, 0.1);
        let d_max = max(max(d4.x, d4.y), max(d4.z, d4.w));
        if (d_max >= z_c) {
            cov = dot(vec4<f32>(d4 < vec4<f32>(z_c)), vec4<f32>(0.25));
            if (cov <= 0.0) { discard; }
        }
        let a = air_scatter(max(o.y, 0.0), d, c.t, 3);
        return vec4<f32>(c.col * a.tr + a.ins, c.a * cov);
    }
    var d_samples: array<f32, 8>;
    var d_max = 0.0;
    var any_vis = false;
    for (var i = 0; i < ns; i++) {
        let ds = textureLoad(dep, px, i);
        d_samples[i] = ds;
        d_max = max(d_max, ds);
        if (ds < z_base) { any_vis = true; }
    }
    if (!any_vis) { discard; }

    let c = cloud_layer(o, d, in.pos.xy);
    if (c.a <= 0.003) { discard; }

    let z_c = (0.1 * ray_len) / max(c.t, 0.1);
    if (d_max >= z_c) {
        var vis = 0.0;
        for (var i = 0; i < ns; i++) {
            if (d_samples[i] < z_c) { vis += 1.0; }
        }
        cov = vis / f32(ns);
        if (cov <= 0.0) { discard; }
    }

    let a = air_scatter(max(o.y, 0.0), d, c.t, 3);
    return vec4<f32>(c.col * a.tr + a.ins, c.a * cov);
}
