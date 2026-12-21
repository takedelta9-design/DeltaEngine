// How much sky the things on the ground take from the ground around them. After propscom.wgsl.
// nhgt is seen from straight above and holds how far things rise over the ground. In ten directions the highest rise against the horizon is
// looked for; a horizon at angle a hides sin^2(a) of the sky light in that direction. The result stays put when the camera turns.
@group(0) @binding(92) var nhgt: texture_2d_array<f32>;
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;
@vertex
fn vs_nao(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_nao(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let l = i32(cidx.x);
    let n = i32(textureDimensions(nhgt).x);
    let px = vec2<i32>(pos.xy);
    let tx = nsm.c[l].z * 2.0 / f32(n);            // metres per texel
    let inv_tx = 1.0 / tx;
    let reach = select(1.1, 0.65, l == 0);
    let inv_reach = 1.0 / reach;
    let p_max = vec2<i32>(n - 1);
    let own = textureLoad(nhgt, px, l, 0).r;
    if (own >= 0.06) { return vec4<f32>(0.16); }
    var r_s: array<f32, 6>;
    var r2_s: array<f32, 6>;
    var att_s: array<f32, 6>;
    for (var s = 0; s < 6; s++) {
        let sf = f32(s + 1);
        let f = sf * (1.0 / 6.0);
        let r = max(reach * f * f, tx * sf);
        r_s[s] = r;
        r2_s[s] = r * r;
        att_s[s] = 1.0 - 0.7 * smoothstep(0.3, 1.0, r * inv_reach);
    }
    let turn = ign(pos.xy) * 0.6283185;
    var rdir = vec2<f32>(cos(turn), sin(turn)) * inv_tx;
    let c36 = 0.80901699;
    let s36 = 0.58778525;
    var occ = 0.0;
    for (var i = 0; i < 10; i++) {
        let dir = rdir;
        rdir = vec2<f32>(rdir.x * c36 - rdir.y * s36, rdir.x * s36 + rdir.y * c36);
        var hi = 0.0;
        for (var s = 0; s < 6; s++) {
            let q = clamp(px + vec2<i32>(round(dir * r_s[s])), vec2<i32>(0), p_max);
            let h = textureLoad(nhgt, q, l, 0).r;
            let h2 = h * h;
            hi = max(hi, h2 / (h2 + r2_s[s]) * att_s[s]);
        }
        occ += hi;
    }
    // right below something hardly any sky is left
    let base_o = select(0.0, 1.0 - exp2(log2(max(1.0 - min(occ * 0.1, 0.99), 1.0e-5)) * 2.2), occ > 0.0);
    let o = max(base_o, 0.80 * smoothstep(0.0, 0.06, own));
    return vec4<f32>(1.0 - min(o, 0.88));
}
