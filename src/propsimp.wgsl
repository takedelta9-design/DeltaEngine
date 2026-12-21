// Debris beyond its meshes: one quad each, showing a blend of the three baked views around the direction it is seen from, each shifted by its
// own baked depth so they agree. Lit by prop_shade like the mesh, at the place the depth gives. After props.wgsl.
@group(0) @binding(95) var<storage, read> pbound: array<vec4<f32>>;
@group(0) @binding(97) var imp_a: texture_2d_array<f32>;                   // colour, coverage
@group(0) @binding(98) var imp_b: texture_2d_array<f32>;                   // normal, depth, occlusion
@group(0) @binding(99) var imp_s: sampler;
struct IV {
    @builtin(position) pos: vec4<f32>,
    @location(0) q: vec3<f32>,                              // on the quad, from the centre, in radii, in the frame of the mesh
    @location(1) uv01: vec4<f32>,
    @location(2) uv2: vec2<f32>,
    @location(3) @interpolate(flat) par01: vec4<f32>,       // how far a view shifts per unit of depth
    @location(4) @interpolate(flat) par2: vec2<f32>,
    @location(5) @interpolate(flat) w: vec3<f32>,
    @location(6) @interpolate(flat) cells: vec3<u32>,
    @location(7) @interpolate(flat) v: vec3<f32>,           // towards the camera, in the frame of the mesh
    @location(8) @interpolate(flat) slot: u32,
    @location(9) @interpolate(flat) misc: vec4<f32>,
    @location(10) @interpolate(flat) lod: f32,
}
@vertex
fn vs_pimp(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> IV {
    let slot = plist[ii];
    let a = slots[slot * 2u];
    let b = slots[slot * 2u + 1u];
    let sc = bitcast<f32>(b.x);
    let B = prop_basis(a, b);
    let m = a.w & 255u;
    let bd = pbound[m];
    let p = bitcast<vec3<f32>>(a.xyz);
    let centre = p + (B.x * bd.x + B.y * bd.y + B.z * bd.z) * sc;
    let rad = bd.w * sc;
    let tc = g.cam_pos.xyz - centre;
    let d2 = dot(tc, tc);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let vw = tc * inv_d;
    let v = vec3<f32>(dot(vw, B.x), dot(vw, B.y), dot(vw, B.z));
    let Q = pview_frame(v);
    let corner = vec2<f32>(select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u), select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u));
    let q = Q.x * corner.x + Q.y * corner.y;
    var o: IV;
    // the cell of the view grid the direction falls in, and its nearer triangle
    let gp = pview_grid(v);
    let c0 = min(floor(gp), vec2<f32>(f32(PV_N) - 2.0));
    let f = gp - c0;
    let side = select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), f.x >= f.y);
    o.w = vec3<f32>(1.0 - max(f.x, f.y), abs(f.x - f.y), min(f.x, f.y));
    let cs = array<vec2<f32>, 3>(c0, c0 + side, c0 + 1.0);
    var uv = array<vec2<f32>, 3>();
    var pr = array<vec2<f32>, 3>();
    for (var k = 0; k < 3; k++) {
        let F = pview_frame(pview_dir(cs[k]));
        let vf = max(dot(v, F.z), 0.3);
        pr[k] = vec2<f32>(dot(v, F.x), dot(v, F.y)) * (1.0 / vf);
        uv[k] = vec2<f32>(dot(q, F.x), dot(q, F.y)) - dot(q, F.z) * pr[k];
    }
    o.uv01 = vec4<f32>(uv[0], uv[1]);
    o.uv2 = uv[2];
    o.par01 = vec4<f32>(pr[0], pr[1]);
    o.par2 = pr[2];
    o.cells = vec3<u32>(u32(cs[0].x + cs[0].y * f32(PV_N)), u32(cs[1].x + cs[1].y * f32(PV_N)), u32(cs[2].x + cs[2].y * f32(PV_N)));
    o.q = q;
    o.v = v;
    o.slot = slot;
    var wq = (B.x * (bd.x * sc + q.x * rad) + B.y * (bd.y * sc + q.y * rad) + B.z * (bd.z * sc + q.z * rad));       // from its place
    if (is_plant(u32(pmesh[m].w))) { wq += plant_sway(p, wq, dot(wq, B.y)); }
    o.pos = to_clip((p - g.cam_pos.xyz) + wq);
    let r = pmesh[m].x * sc;
    let l = prop_flat(r);
    let reach = prop_reach(r, slot >= PN0 * PN0);
    var land_v = 0.0;
    if (g.sun.y > -0.01) {
        let q = p.xz - floor(g.cam_pos.xz);
        if (max(abs(q.x), abs(q.y)) < LAND_N * 0.5 - 2.0) {
            let land = textureSampleLevel(land_t, gi_s, q * (1.0 / LAND_N) + 0.5, 0.0).xy;
            land_v = land.x * land.y;
        } else {
            let hs = hill_shadow(p + vec3<f32>(0.0, 1.0, 0.0));
            if (hs > 0.002) { land_v = hs * cloud_shadow_far(p); }
        }
    }
    o.misc = vec4<f32>(min(1.0 - smoothstep(0.78 * reach, 0.98 * reach, dist), fade_in(l, l * 1.25, dist)), f32((a.w >> 20u) & 255u) * (1.0 / 255.0), land_v, r);
    // texels of a tile per pixel of the screen (FOV & resolution aware)
    let px_rad = dist * 2.0 * g.cam_up.w / max(g.cam_fwd.w, 1.0);
    o.lod = clamp(log2(PV_T * px_rad / max(2.0 * rad * PV_PAD, 1.0e-4)) - 0.35, 0.0, 4.0);
    return o;
}
fn pimp_at(c: vec2<f32>, cell: u32, edge: f32) -> vec2<f32> {
    return (vec2<f32>(f32(cell & 7u), f32(cell >> 3u)) + clamp(pview_uv(c), vec2<f32>(edge), vec2<f32>(1.0 - edge))) * 0.125;
}
struct IO { @location(0) col: vec4<f32>, @builtin(frag_depth) z: f32 }
@fragment
fn fs_pimp(in: IV) -> IO {
    let fade = fade_alpha(in.pos.xy, in.misc.x);
    if (fade <= 0.0) { discard; }
    let a = slots[in.slot * 2u];
    let b = slots[in.slot * 2u + 1u];
    let m = a.w & 255u;
    var base = array<vec2<f32>, 3>(in.uv01.xy, in.uv01.zw, in.uv2);
    var par = array<vec2<f32>, 3>(in.par01.xy, in.par01.zw, in.par2);
    var wk = in.w;
    var cl = in.cells;
    let edge = min(0.5 * exp2(ceil(in.lod)) * (1.0 / PV_T), 0.45);
    let do_par = in.lod <= 1.5;
    var alb = vec3<f32>(0.0);
    var n = vec3<f32>(0.0);
    var cov = 0.0;
    var ao = 0.0;
    var up = 0.0;            // how far the surface stands out of the quad, towards the camera
    for (var k = 0; k < 3; k++) {
        if (wk[k] < 0.02) { continue; }
        var uv_k = base[k];
        if (do_par && dot(par[k], par[k]) >= 1.0e-4) {
            let z0 = textureSampleLevel(imp_b, imp_s, pimp_at(uv_k, cl[k], edge), m, in.lod).z * 2.0 - 1.0;
            uv_k += par[k] * z0;
        }
        let at = pimp_at(uv_k, cl[k], edge);
        let ta = textureSampleLevel(imp_a, imp_s, at, m, in.lod);
        if (ta.a <= 0.001) { continue; }
        let tb = textureSampleLevel(imp_b, imp_s, at, m, in.lod);
        let w = wk[k] * ta.a;
        let fz = pview_dir(vec2<f32>(f32(cl[k] & 7u), f32(cl[k] >> 3u)));
        alb += ta.rgb * w;
        n += poct_dec(tb.xy * 2.0 - 1.0) * w;
        ao += tb.w * w;
        up += (tb.z * 2.0 - 1.0 - dot(in.q, fz)) / max(dot(in.v, fz), 0.3) * w;
        cov += w;
    }
    let cover = smoothstep(0.20, 0.60, cov);
    if (cover <= 0.0) { discard; }
    let inv_cov = 1.0 / cov;
    let sc = bitcast<f32>(b.x);
    let B = prop_basis(a, b);
    let bd = pbound[m];
    let ql = (bd.xyz + (in.q + in.v * clamp(up * inv_cov, -1.0, 1.0)) * bd.w) * sc;
    let q = B.x * ql.x + B.y * ql.y + B.z * ql.z;
    let rel = (bitcast<vec3<f32>>(a.xyz) - g.cam_pos.xyz) + q;
    let nl = n * inverseSqrt(max(dot(n, n), 1.0e-12));
    let nwr = B.x * nl.x + B.y * nl.y + B.z * nl.z;
    let nw = nwr * inverseSqrt(max(dot(nwr, nwr), 1.0e-12));
    let kind = u32(pmesh[m].w);
    let sunk = select(0.0, pmesh[m].y * 0.16 * sc, kind >= 5u && kind <= 7u);
    let c = prop_shade(rel, ql.y - sunk, nw, nw, alb * inv_cov, 0.85, ao * inv_cov, kind, unpack4x8unorm(b.z), in.misc);
    let h = to_clip(rel);
    return IO(vec4<f32>(c, cover * fade), clamp(h.z / max(h.w, 1.0e-5), 0.0, 1.0));
}
