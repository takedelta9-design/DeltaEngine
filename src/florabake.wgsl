// Bakes the impostors of the small plants, once at start-up: every kind from PV_N x PV_N directions over the upper half of the sphere. After
// propscom.wgsl (the directions), floracom.wgsl and flora.wgsl (whose fl_leaf says what a leaf looks like). The plant is stretched until it fills
// a ball: a flat heath and a tall reed both use the whole of their tile. fs_fdown brings the large picture down to the size of the tiles, propsbake.wgsl
// makes the levels below.
struct FB {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec3<f32>,                              // in the ball
    @location(1) p: vec3<f32>,                              // in metres
    @location(2) n: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) col: vec3<f32>,
    @location(5) @interpolate(flat) f: vec3<f32>,           // towards the viewer, in the ball
    @location(6) @interpolate(flat) job: vec2<u32>,         // species; 0 in leaf and blossom, 1 without blossom, 2 bare
}
struct FTwo { @location(0) a: vec4<f32>, @location(1) b: vec4<f32> }
@vertex
fn vs_fbake(v: FIn, @builtin(instance_index) ii: u32) -> FB {
    let view = ii & 63u;
    let sp = (ii >> 6u) & 63u;
    let f = finfo[sp];
    let cell = vec2<f32>(f32(view & 7u), f32(view >> 3u));
    let F = pview_frame(pview_dir(cell));
    let q = (v.pos - f.mid.xyz) / f.half.xyz;
    let uv = (cell + pview_uv(vec2<f32>(dot(q, F.x), dot(q, F.y)))) * 0.125;
    var o: FB;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5 - 0.5 * dot(q, F.z), 1.0);
    o.q = q;
    o.p = v.pos;
    o.n = v.nor;
    o.uv = fl_uv(v);
    o.col = v.col.rgb;
    o.f = F.z;
    o.job = vec2<u32>(sp, ii >> 12u);
    return o;
}
// the same cut-out and the same bumps as fs_flora. b: normal, depth, how much of it is petal
@fragment
fn fs_fbake(in: FB) -> FTwo {
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let qx = dpdx(in.p);
    let qy = dpdy(in.p);
    let s = vec2<f32>(0.5, -1.0);
    let year = vec4<f32>(1.0, 0.0, select(1.0, 0.0, in.job.y == 1u), select(1.0, 0.0, in.job.y == 2u));
    let lf = fl_leaf(in.uv, in.job.x, year, 0.5, dux * s, duy * s);
    let nm = textureSampleGrad(fnrm, fsmp, vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y), i32(in.job.x), dux * s, duy * s).xy * 2.0 - 1.0;
    if (lf.c.a < 0.42) { discard; }
    var n = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
    if (dot(n, in.f * finfo[in.job.x].half.xyz) < 0.0) { n = -n; }
    let tu = cross(qy, n) * dux.x + cross(n, qx) * duy.x;
    let tv = cross(qy, n) * dux.y + cross(n, qx) * duy.y;
    let tl = max(dot(tu, tu), dot(tv, tv));
    if (tl > 1.0e-20) {
        let det = select(-1.0, 1.0, dot(cross(qx, qy), n) >= 0.0);
        let front = select(-1.0, 1.0, dot(n, cross(tu, tv)) >= 0.0);
        n = normalize((tu * nm.x + tv * nm.y) * (det * front * inverseSqrt(tl)) + n * sqrt(max(1.0 - dot(nm, nm), 0.04)));
    }
    return FTwo(vec4<f32>(in.col * lf.c.rgb, 1.0), vec4<f32>(poct_enc(n) * 0.5 + 0.5, dot(in.q, in.f) * 0.5 + 0.5, lf.petal));
}

// The large picture brought down to the tiles, like fs_pdown, and with the shade a plant has within itself: what lies behind its neighbours gets
// less light. Without it a cushion of a hundred flowers is one smooth ball
@group(0) @binding(10) var<uniform> box: vec4<u32>;                        // x: texels of the large picture per texel of the tiles, y: side of a tile in it
@group(0) @binding(97) var big_a: texture_2d<f32>;
@group(0) @binding(98) var big_b: texture_2d<f32>;
@vertex
fn vs_fdown(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_fdown(@builtin(position) pos: vec4<f32>) -> FTwo {
    let k = i32(box.x);
    let side = i32(box.y);
    let at = vec2<i32>(pos.xy) * k;
    let tile = (at / side) * side;
    var cov = 0.0;
    for (var ring = 0; ring < 2; ring++) {
        let g0 = max(at - vec2<i32>(k * ring), tile);
        let g1 = min(at + vec2<i32>(k + k * ring), tile + vec2<i32>(side));
        var a = vec4<f32>(0.0);
        var n = vec3<f32>(0.0);
        var b = vec2<f32>(0.0);
        for (var y = g0.y; y < g1.y; y++) {
            for (var x = g0.x; x < g1.x; x++) {
                let s = textureLoad(big_a, vec2<i32>(x, y), 0);
                if (s.a < 0.5) { continue; }
                let t = textureLoad(big_b, vec2<i32>(x, y), 0);
                a += vec4<f32>(s.rgb, 1.0);
                n += poct_dec(t.xy * 2.0 - 1.0);
                b += t.zw;
            }
        }
        if (ring == 0) { cov = a.w / f32(k * k); }
        if (a.w > 0.0) {
            let z = b.x / a.w;
            var shut = 0.0;
            for (var i = 0; i < 32; i++) {
                let r = sqrt((f32(i) + 0.5) / 32.0) * 0.13 * f32(side);
                let q = at + vec2<i32>(k / 2) + vec2<i32>(round(vec2<f32>(cos(f32(i) * 2.39996), sin(f32(i) * 2.39996)) * r));
                if (any(q < tile) || any(q >= tile + vec2<i32>(side))) { continue; }
                if (textureLoad(big_a, q, 0).a < 0.5) { continue; }
                shut += smoothstep(0.02, 0.20, textureLoad(big_b, q, 0).z - z);
            }
            let open = 1.14 * (1.0 - 0.80 * smoothstep(0.0, 0.75, shut / 32.0));
            return FTwo(vec4<f32>(min(a.rgb / a.w * open, vec3<f32>(1.0)), cov), vec4<f32>(poct_enc(normalize(n + vec3<f32>(0.0, 1.0e-4, 0.0))) * 0.5 + 0.5, b / a.w));
        }
    }
    return FTwo(vec4<f32>(0.1, 0.1, 0.06, 0.0), vec4<f32>(0.5, 0.5, 0.5, 0.0));
}
