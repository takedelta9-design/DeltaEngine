// The things in the blank room (stage.rs): blocks, shelves, a door, what can be picked up, the floor between them, and the mannequin.
// Goes after human.wgsl. The shadow map only covers the person; what blocks throw on the floor is worked out from the blocks themselves.
struct ST { @builtin(position) clip: vec4<f32>, @location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32> }
@vertex
fn vs_stage(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) c: vec4<f32>) -> ST {
    return ST(u.vp * vec4<f32>(p, 1.0), p, n, c);
}
@vertex
fn vs_stage_sun(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> { return u.sun * vec4<f32>(p, 1.0); }

// x: light that gets past the blocks, y: how open it is around here
fn past_blocks(p: vec3<f32>, n: vec3<f32>, px: vec2<f32>) -> vec2<f32> {
    let turn = toss(px) * 6.2832;
    let o = p + n * 0.004;
    var s = 0.0;
    for (var i = 0; i < 6; i++) {
        let a = f32(i) * 2.39996 + turn;
        let r = sqrt((f32(i) + 0.5) * (1.0 / 6.0)) * 0.045;
        let d = normalize(u.key.xyz + vec3<f32>(cos(a), 0.0, sin(a)) * r);
        let ds = select(d, select(vec3<f32>(-1.0e-6), vec3<f32>(1.0e-6), d >= vec3<f32>(0.0)), abs(d) < vec3<f32>(1.0e-6));
        let m = 1.0 / ds;
        var hit = false;
        for (var k = 0u; k < BLOCKS_N; k++) {
            let x = (BLOCKS[k * 2u].xyz - o) * m;
            let y = (BLOCKS[k * 2u + 1u].xyz - o) * m;
            let lo = min(x, y);
            let hi = max(x, y);
            let t1 = min(min(hi.x, hi.y), hi.z);
            if (max(max(lo.x, lo.y), lo.z) < t1 && t1 > 0.004) { hit = true; break; }
        }
        s += select(1.0, 0.0, hit);
    }
    var open = 1.0;
    for (var k = 0u; k < BLOCKS_N; k++) {
        let q = clamp(o, BLOCKS[k * 2u].xyz, BLOCKS[k * 2u + 1u].xyz) - o;
        let l2 = dot(q, q);
        if (l2 > 0.000036) {
            let inv_l = inverseSqrt(l2);
            let l = l2 * inv_l;
            open *= 1.0 - 0.45 * exp2(-l * (5.0 * 1.44269504)) * clamp(dot(q * inv_l, n) + 0.35, 0.0, 1.0);
        }
    }
    return vec2<f32>(s * (1.0 / 6.0), open);
}
@fragment
fn fs_stage(v: ST) -> Out {
    let to_eye = u.eye.xyz - v.p;
    let d2_eye = dot(to_eye, to_eye);
    let inv_t = inverseSqrt(max(d2_eye, 1.0e-12));
    let w = to_eye * inv_t;
    var n = v.n * inverseSqrt(max(dot(v.n, v.n), 1.0e-12));
    let t = d2_eye * inv_t;
    var b = vec2<f32>(1.0);
    if (BLOCKS_SEEN) { b = past_blocks(v.p, n, v.clip.xy); }
    let l = min(lit(v.p, n, v.clip.xy), b.x);
    var col = v.c.rgb;
    let foot = t * u.right.w * 0.0025;
    if (v.c.a > 0.5 && v.c.a < 2.5) {
        // a line every metre (or half a metre on blocks), so that sizes can be read
        let step = select(0.5, 1.0, v.c.a > 1.5);
        let inv_step = select(2.0, 1.0, v.c.a > 1.5);
        let wide = foot / max(abs(dot(n, w)), 0.10);
        let q = v.p * inv_step;
        let g = abs(q - round(q)) * step;
        let a = clamp((0.005 + wide - g) / wide, vec3<f32>(0.0), vec3<f32>(1.0)) * min(0.010 / wide, 1.0) * (1.0 - smoothstep(vec3<f32>(0.3), vec3<f32>(0.7), abs(n)));
        col *= 1.0 + max(max(a.x, a.y), a.z) * 0.45;
    }
    let gloss = select(0.25, 1.0, v.c.a > 2.5);
    let e = stage_light(v.p, n, l, b.y);
    let hv = u.key.xyz + w;
    let h = hv * inverseSqrt(max(dot(hv, hv), 1.0e-12));
    let ndh = max(dot(n, h), 0.0);
    var s = vec3<f32>(0.0);
    if (ndh > 0.0 && l > 0.001) {
        s = key_c(v.p) * (l * pow(ndh, mix(20.0, 90.0, gloss)) * 0.035 * gloss);
    }
    var c = col * e + s;
    if (v.c.a > 1.5 && v.c.a < 2.5) {
        // the floor goes over into the dark of the room
        let rv = v.p.xz - u.spot.xy;
        let r2 = dot(rv, rv);
        let q = u.vp * vec4<f32>(v.p, 1.0);
        let inv_qw = 1.0 / max(abs(q.w), 1.0e-5);
        let glow = exp2((-2.2 * 1.44269504) * length(vec2<f32>(q.x * inv_qw * u.up.w * 0.8, q.y * inv_qw - 0.15)));
        c = mix(mix(vec3<f32>(0.040, 0.043, 0.050), vec3<f32>(0.15, 0.16, 0.18), glow), c, exp2(-r2 * (0.007 * 1.44269504)));
    }
    return Out(vec4<f32>(c, 1.0), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, t));
}
