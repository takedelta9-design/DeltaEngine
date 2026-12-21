// Bakes the debris impostors, once at start-up: every mesh from PV_N x PV_N directions over the upper half of the sphere, drawn large and then
// brought down to every mip level of a small tile. After propscom.wgsl; propsimp.wgsl reads the result.
@group(0) @binding(82) var<storage, read> pbound: array<vec4<f32>>;      // centre and radius of each mesh
@group(0) @binding(85) var palb: texture_2d_array<f32>;
@group(0) @binding(86) var pnrm: texture_2d_array<f32>;
@group(0) @binding(87) var psur: texture_2d_array<f32>;
@group(0) @binding(88) var psmp: sampler;
struct PIn { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) nor: vec4<f32>, @location(3) lay: vec4<u32> }
struct BV {
    @builtin(position) pos: vec4<f32>,
    @location(0) p: vec3<f32>,
    @location(1) n: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) lay: u32,
    @location(4) @interpolate(flat) f: vec3<f32>,
}
struct Two { @location(0) a: vec4<f32>, @location(1) b: vec4<f32> }
@vertex
fn vs_pbake(v: PIn, @builtin(instance_index) ii: u32) -> BV {
    let bd = pbound[ii >> 6u];
    let view = ii & 63u;
    let cell = vec2<f32>(f32(view & 7u), f32(view >> 3u));
    let F = pview_frame(pview_dir(cell));
    let q = (v.pos - bd.xyz) * (1.0 / bd.w);
    let uv = (cell + pview_uv(vec2<f32>(dot(q, F.x), dot(q, F.y)))) * 0.125;
    var o: BV;
    o.pos = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.5 - 0.5 * dot(q, F.z), 1.0);
    o.p = q;
    o.n = v.nor.xyz;
    o.uv = v.uv;
    o.lay = v.lay.x;
    o.f = F.z;
    return o;
}
// the same cut-out and the same bumps as fs_prop
@fragment
fn fs_pbake(in: BV) -> Two {
    let t = textureSample(palb, psmp, in.uv, in.lay);
    let nm = textureSample(pnrm, psmp, in.uv, in.lay).xy * 2.0 - 1.0;
    let su = textureSample(psur, psmp, in.uv, in.lay).xy;
    let qx = dpdx(in.p);
    let qy = dpdy(in.p);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    if (t.a < 0.45) { discard; }
    var n = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
    if (dot(n, in.f) < 0.0) { n = -n; }
    let tu = cross(qy, n) * ux.x + cross(n, qx) * uy.x;
    let tv = -(cross(qy, n) * ux.y + cross(n, qx) * uy.y);
    let tl = max(dot(tu, tu), dot(tv, tv));
    if (tl > 1.0e-20) {
        let s = select(-1.0, 1.0, dot(cross(qx, qy), n) >= 0.0) * select(-1.0, 1.0, dot(n, cross(tu, tv)) >= 0.0);
        let nr = (tu * nm.x + tv * nm.y) * (s * inverseSqrt(tl)) + n * sqrt(max(1.0 - dot(nm, nm), 0.04));
        n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
    }
    return Two(vec4<f32>(t.rgb, 1.0), vec4<f32>(poct_enc(n) * 0.5 + 0.5, dot(in.p, in.f) * 0.5 + 0.5, su.y));
}
// one mip level from the large picture: only what is covered counts, and an empty texel takes after its neighbours
@group(0) @binding(10) var<uniform> box: vec4<u32>;                        // x: texels of the large picture per texel of this level
@group(0) @binding(97) var big_a: texture_2d<f32>;
@group(0) @binding(98) var big_b: texture_2d<f32>;
@vertex
fn vs_pdown(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_pdown(@builtin(position) pos: vec4<f32>) -> Two {
    let k = i32(box.x);
    let tile_s = i32(box.y);
    let inv_k2 = 1.0 / f32(k * k);
    let o = vec2<i32>(pos.xy) * k;
    let tile = (o / tile_s) * tile_s;                                      // never across into the next view
    let i0 = max(o, tile);
    let i1 = min(o + vec2<i32>(k), tile + vec2<i32>(tile_s));
    var cov = 0.0;
    for (var ring = 0; ring < 2; ring++) {
        let g0 = max(o - vec2<i32>(k * ring), tile);
        let g1 = min(o + vec2<i32>(k + k * ring), tile + vec2<i32>(tile_s));
        var a = vec4<f32>(0.0);
        var n = vec3<f32>(0.0);
        var b = vec2<f32>(0.0);
        for (var y = g0.y; y < g1.y; y++) {
            for (var x = g0.x; x < g1.x; x++) {
                if (ring == 1 && x >= i0.x && x < i1.x && y >= i0.y && y < i1.y) { continue; }
                let s = textureLoad(big_a, vec2<i32>(x, y), 0);
                if (s.a <= 0.0005) { continue; }
                let t = textureLoad(big_b, vec2<i32>(x, y), 0);
                let w = s.a;
                a += vec4<f32>(s.rgb * w, w);
                n += poct_dec(t.xy * 2.0 - 1.0) * w;
                b += t.zw * w;
            }
        }
        if (ring == 0) { cov = a.w * inv_k2; }
        if (a.w > 0.0) {
            let inv_aw = 1.0 / a.w;
            let nn = n * inverseSqrt(max(dot(n, n), 1.0e-12));
            return Two(vec4<f32>(a.rgb * inv_aw, cov), vec4<f32>(poct_enc(nn) * 0.5 + 0.5, b * inv_aw));
        }
    }
    return Two(vec4<f32>(0.1, 0.1, 0.06, 0.0), vec4<f32>(0.5, 0.5, 0.5, 1.0));
}
