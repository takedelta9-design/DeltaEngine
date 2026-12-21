// Spray: what the surf throws into the air where it breaks and where it meets a stone. Drops, and a finer mist that hangs on a little
// longer. Moved by kmove in shore.wgsl, drawn here as one quad each.
struct Drop { p: vec4<f32>, v: vec4<f32> }                  // p: place, seconds left; v: speed, size (below zero: mist)
@group(0) @binding(191) var<storage, read> drops: array<Drop>;
struct KV { @builtin(position) pos: vec4<f32>, @location(0) q: vec2<f32>, @location(1) @interpolate(flat) c: vec4<f32>, @location(2) @interpolate(flat) mist: f32 }
@vertex
fn vs_spray(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> KV {
    var o: KV;
    let s = drops[ii];
    o.pos = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    if (s.p.w <= 0.0) { return o; }
    let to = s.p.xyz - g.cam_pos.xyz;
    let d2 = dot(to, to);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let d = to * inv_d;
    if (dist < 0.4 || dot(d, g.cam_fwd.xyz) < 0.1) { return o; }
    let q = vec2<f32>(select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u), select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u));
    let mist = s.v.w < 0.0;
    // a drop draws a short streak while the picture is taken; it is never thinner than a pixel, only fainter
    let px = dist * (2.0 * g.cam_up.w / g.cam_fwd.w);
    let size = abs(s.v.w);
    let across = max(size, px * 0.7);
    var v = s.v.xyz - d * dot(s.v.xyz, d);
    let sp2 = dot(v, v);
    let sp = sqrt(sp2);
    v = select(g.cam_up.xyz, v * inverseSqrt(max(sp2, 1.0e-8)), sp > 0.05);
    let cr = cross(d, v);
    let side = cr * inverseSqrt(max(dot(cr, cr), 1.0e-12));
    var long = across + sp * 0.010;
    var a = (size * size) / (across * long) * 0.85;
    if (mist) { long = across; a = 0.10 * smoothstep(0.0, 0.5, s.p.w) * smoothstep(0.4, 2.0, dist); }
    o.pos = to_clip(to + side * (q.x * across) + v * (q.y * long));
    o.q = q;
    o.mist = f32(mist);
    // light goes through it: brightest looking at the sun
    let sd = max(dot(d, g.sun.xyz), 0.0);
    let sd2 = sd * sd;
    let thru = sd2 * sd2 * sd2;
    let sun_k = mix(0.25, 1.0, smoothstep(0.125, 0.5, g.sun.y));
    let col = sun_col() * (0.30 + 1.1 * thru) * sun_k + g.amb_sky.rgb * 0.85;
    o.c = vec4<f32>(fogged(col * 0.85, dist, d), min(a, 1.0) * (1.0 - smoothstep(40.0, 60.0, dist)));
    return o;
}
@fragment
fn fs_spray(in: KV) -> @location(0) vec4<f32> {
    let r = dot(in.q, in.q);
    if (r >= 1.0) { discard; }
    let omr = 1.0 - r;
    return vec4<f32>(in.c.rgb, in.c.a * mix(1.0 - r * r, omr * omr, in.mist));
}
