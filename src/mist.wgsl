// Mist near the ground and the shafts of sun in it. Each view ray is followed through the sun's shadow maps at half resolution: rgb is the
// light the mist sends to the eye, alpha what it lets through of the scene behind. mistblur.wgsl brings it to full size, post.wgsl lays it
// over the frame. By day only the shafts under the trees show (out to MIST_FAR); with a low sun the mist also fills the valleys beyond.
@group(0) @binding(40) var dep: texture_depth_multisampled_2d;
struct AV { @builtin(position) pos: vec4<f32> }
@vertex
fn vs_ao(@builtin(vertex_index) vi: u32) -> AV {
    var o: AV;
    o.pos = vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
    return o;
}
const MIST_FAR: f32 = 230.0;     // the light map of land_light reaches this far
const STEPS: i32 = 16;
// extinction per metre: thickest at the ground, in drifting banks, more of it on low land
fn mist_at(p: vec3<f32>, low_sun: f32, scale: f32, dt: f32) -> f32 {
    let h = max(hmap_h(p.xz), 0.0);
    let a = max(p.y - h, 0.0);
    let vprof = 0.0016 * (exp2(-a * (0.0625 * 1.44269504)) * (0.35 + 0.65 * exp2(-h * (1.44269504 / 90.0))) + 0.35 * exp2(-a * (1.44269504 / 45.0))) * scale;
    let upper = vprof * 1.6;
    if (upper < 1.0e-6 || upper * dt < 1.0e-5) { return 0.0; }
    let drift = g.cam_pos.w * vec2<f32>(0.5, 0.2);
    let bank = vnoise((p.xz + drift) * 0.021 + vec2<f32>(p.y * 0.05, 0.0)) * 0.6 + vnoise((p.xz - drift) * 0.0047) * 0.4;
    let thick = mix(0.6, smoothstep(0.25, 0.75, bank) * 1.6, 0.4 + 0.5 * low_sun);
    return vprof * thick;
}
@fragment
fn fs_mist(in: AV) -> @location(0) vec4<f32> {
    let k = pv(P_MIST);
    if (k <= 0.0) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let size = vec2<i32>(textureDimensions(dep));
    let px = min(vec2<i32>(in.pos.xy) * 2 + 1, size - 1);
    let z = 0.1 / max(textureLoad(dep, px, 0), 1.0e-7);
    let q = (vec2<f32>(px) + 0.5) / vec2<f32>(size) * 2.0 - 1.0;
    let ray = g.cam_fwd.xyz + g.cam_right.xyz * ((q.x - g.jit.x) * g.cam_right.w) - g.cam_up.xyz * ((q.y + g.jit.y) * g.cam_up.w);
    let len = length(ray);
    let d = ray * (1.0 / len);
    let dist = z * len;
    let o = g.cam_pos.xyz;
    let sun = g.sun.xyz;
    let low_sun = 1.0 - smoothstep(0.12, 0.42, sun.y);
    // droplets throw most light forward; a share of it goes everywhere
    let cs = dot(d, sun);
    let hd = max(1.49 - 1.4 * cs, 1.0e-5);
    let hg = 0.51 / (hd * sqrt(hd)) * 0.25;        // times pi: sun_rad is light over pi
    let direct = g.sun_rad.rgb * (0.65 * hg + 0.35 * 0.25);
    let direct_max = max(direct.r, max(direct.g, direct.b));
    let around = g.amb_sky.rgb * 0.30;
    let amount = k * (1.2 + 2.5 * low_sun);
    let day_on = sun.y > -0.01;
    var tr = 1.0;
    var ins = vec3<f32>(0.0);
    // sixteen offsets, each once in every 4x4 block: the 4x4 blur that follows averages them to nothing
    let b = vec2<u32>(in.pos.xy) & vec2<u32>(3u);
    let x = b.x ^ b.y;
    let j = (f32(((x & 1u) << 3u) | ((b.y & 1u) << 2u) | (x & 2u) | (b.y >> 1u)) + 0.5) * 0.0625;
    let reach = min(dist, MIST_FAR);
    let inv_steps = 1.0 / f32(STEPS);
    let inv_mist_far = 1.0 / MIST_FAR;
    var t0 = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let f1 = f32(i + 1) * inv_steps;
        let t1 = reach * f1 * sqrt(f1);
        let p = o + d * mix(t0, t1, j);
        let dt = t1 - t0;
        t0 = t1;
        // by day it thins out before the end of the march, so there is no edge
        let scale = amount * mix(1.0 - smoothstep(0.45, 1.0, t1 * inv_mist_far), 1.0, low_sun);
        let dens = mist_at(p, low_sun, scale, dt);
        if (dens < 1.0e-6 || dens * dt < 1.0e-5) { continue; }
        let e = exp2(-dens * dt * 1.44269504);
        let w_step = tr * (1.0 - e);
        var vis = 0.0;
        if (day_on && w_step * direct_max > 8.0e-4) {
            let l = land_light(p);
            let ll = l.x * l.y;
            if (ll > 0.002) { vis = sun_vis_mist(p) * ll; }
        }
        ins += (direct * vis + around) * w_step;
        tr *= e;
        if (tr < 0.01) { break; }
    }
    if (low_sun > 0.0 && dist > MIST_FAR && tr >= 0.01) {
        let end = min(dist, 5000.0);
        t0 = MIST_FAR;
        for (var i = 0; i < 12; i++) {
            let f1 = f32(i + 1) * (1.0 / 12.0);
            let t1 = MIST_FAR + (end - MIST_FAR) * f1 * f1;
            let dt = t1 - t0;
            let p = o + d * mix(t0, t1, j);
            t0 = t1;
            let dens = mist_at(p, low_sun, amount * low_sun, dt);
            if (dens < 1.0e-6 || dens * dt < 1.0e-5) { continue; }
            let e = exp2(-dens * dt * 1.44269504);
            var ds_col = around;
            if (day_on) { ds_col += direct * (0.8 * cloud_shadow_far(p)); }
            ins += ds_col * (tr * (1.0 - e));
            tr *= e;
            if (tr < 0.01) { break; }
        }
    }
    return vec4<f32>(ins, tr);
}
