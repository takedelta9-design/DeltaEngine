@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> list: array<u32>;
@group(0) @binding(5) var ndm_t: texture_2d_array<f32>;
@group(0) @binding(10) var<uniform> cidx: vec4<u32>;

struct SV {
    @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) base_z: f32,
    @location(2) @interpolate(flat) cen_dz: vec4<f32>,     // centre.xyz, dz_dt
    @location(3) @interpolate(flat) cs_sc_r: vec4<f32>,    // cos(yaw), sin(yaw), sc, r
    @location(4) @interpolate(flat) rt_id: vec4<f32>,      // right.xyz, inv_denom
    @location(5) @interpolate(flat) up_var: vec4<f32>,     // up.xyz, bitcast<f32>(variant)
    @location(6) @interpolate(flat) fdir_fi: vec4<f32>,    // fdir.xyz, f32(fi)
    @location(7) @interpolate(flat) fj_ok: vec2<f32>,      // f32(fj), 1 if valid else 0
}

fn hemi_encode(d: vec3<f32>) -> vec2<f32> {
    let inv_l = 1.0 / max(abs(d.x) + abs(d.y) + abs(d.z), 1.0e-6);
    let dx = d.x * inv_l;
    let dz = d.z * inv_l;
    return vec2<f32>(dx + dz, dx - dz);
}
fn hemi_decode(e: vec2<f32>) -> vec3<f32> {
    let x = (e.x + e.y) * 0.5;
    let z = (e.x - e.y) * 0.5;
    let v = vec3<f32>(x, max(1.0 - abs(x) - abs(z), 0.0), z);
    return v * inverseSqrt(max(dot(v, v), 1.0e-12));
}

@vertex
fn vs_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> SV {
    let id = list[ii];
    let ins = inst[id];
    let p = vec3<f32>(bitcast<f32>(ins.x), bitcast<f32>(ins.y), bitcast<f32>(ins.z));
    let w = ins.w;
    let variant = i_var(w);
    let sc = i_scale(w);
    let yaw = f32((w >> 11u) & 4095u) * (6.2831853 / 4096.0);
    let vv = g.variants[variant];
    let r = vv.w;
    let s = sin(yaw);
    let c = cos(yaw);
    let cl = vv.xyz * sc;
    let centre = p + vec3<f32>(c * cl.x + s * cl.z, cl.y, -s * cl.x + c * cl.z);
    let sun = g.sun.xyz;
    let rr = cross(sun, vec3<f32>(0.0, 1.0, 0.0));
    let r2 = dot(rr, rr);
    let qrt = select(vec3<f32>(1.0, 0.0, 0.0), rr * inverseSqrt(max(r2, 1.0e-12)), r2 > 1.0e-6);
    let qup = cross(qrt, sun);
    let corner = vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * 2.0 - 1.0;

    let sl = vec3<f32>(c * sun.x - s * sun.z, sun.y, s * sun.x + c * sun.z);
    var sv = sl;
    sv.y = max(sv.y, 1.0e-3);
    sv = sv * inverseSqrt(max(dot(sv, sv), 1.0e-12));
    let k = f32(NG - 1u);
    let gq = (hemi_encode(sv) * 0.5 + 0.5) * k;
    let fi = u32(clamp(floor(gq.x + 0.5), 0.0, k));
    let fj = u32(clamp(floor(gq.y + 0.5), 0.0, k));
    let inv_k2 = 2.0 / k;
    let fdir = hemi_decode(vec2<f32>(f32(fi) * inv_k2 - 1.0, f32(fj) * inv_k2 - 1.0));
    var upref = vec3<f32>(0.0, 1.0, 0.0);
    if (abs(fdir.y) > 0.999) { upref = vec3<f32>(0.0, 0.0, -1.0); }
    let frr = cross(upref, fdir);
    let right = frr * inverseSqrt(max(dot(frr, frr), 1.0e-12));
    let up = cross(fdir, right);
    let denom = -dot(sl, fdir);
    let ok = abs(denom) >= 1.0e-3;
    let inv_denom = select(0.0, 1.0 / denom, ok);

    let sm = g.sm[cidx.x];
    let dz_dt = -sc * dot(vec3<f32>(sm[0].z, sm[1].z, sm[2].z), sun);
    var o: SV;
    o.wp = centre + (qrt * corner.x + qup * corner.y) * (r * sc * 1.04);
    let clip = sm * vec4<f32>(o.wp, 1.0);
    o.base_z = clip.z;
    o.pos = vec4<f32>(clip.xy, max(clip.z, 0.0), clip.w);
    o.cen_dz = vec4<f32>(centre, dz_dt);
    o.cs_sc_r = vec4<f32>(c, s, sc, r);
    o.rt_id = vec4<f32>(right, inv_denom);
    o.up_var = vec4<f32>(up, bitcast<f32>(variant));
    o.fdir_fi = vec4<f32>(fdir, f32(fi));
    o.fj_ok = vec2<f32>(f32(fj), select(0.0, 1.0, ok));
    return o;
}

// The caster is the tree's baked depth, ray-cast along the light. The quad faces the sun; each fragment is one light ray, marched
// through the height field of the baked view nearest the sun. The hit is the tree's real surface, so the shadow is the same whichever
// LOD the camera happens to be looking at (mesh or impostor), and the trunk's shadow starts at the trunk.
@fragment
fn fs_shadow(in: SV) -> @builtin(frag_depth) f32 {
    if (in.fj_ok.y < 0.5) { discard; }
    let c = in.cs_sc_r.x;
    let s = in.cs_sc_r.y;
    let sc = in.cs_sc_r.z;
    let r = in.cs_sc_r.w;
    let rel = in.wp - in.cen_dz.xyz;
    // tree-local: yaw and scale undone, origin at the crown centre
    let o = vec3<f32>(c * rel.x - s * rel.z, rel.y, s * rel.x + c * rel.z) * (1.0 / sc);
    let sun = g.sun.xyz;
    let sl = vec3<f32>(c * sun.x - s * sun.z, sun.y, s * sun.x + c * sun.z);
    let right = in.rt_id.xyz;
    let inv_denom = in.rt_id.w;
    let up = in.up_var.xyz;
    let variant = bitcast<u32>(in.up_var.w);
    let fdir = in.fdir_fi.xyz;
    let org = vec2<i32>(i32(in.fdir_fi.w * FPX), i32(in.fj_ok.x * FPX));
    let inv_r_half = 0.5 / r;
    let ofd = dot(o, fdir);
    let t_base = -ofd * inv_denom;
    let p_base = o - sl * t_base;
    let px_base = (dot(p_base, right) * inv_r_half + 0.5) * FPX - 0.5;
    let py_base = (0.5 - dot(p_base, up) * inv_r_half) * FPX - 0.5;
    let step_k = -inv_denom * inv_r_half * FPX;
    let dpx_dh = dot(sl, right) * step_k;
    let dpy_dh = -dot(sl, up) * step_k;
    let fpx_i = i32(FPX);
    // The frame looks almost along the light, so the baked depth under the ray is found by a short fixed-point walk:
    // read the depth where the ray crosses the current height, move to that height, read again. Three reads near the camera
    // (cascade 0, where a wrong depth shows as a shifted shadow), one in the far cascades.
    var h = 0.0;
    let n_it = select(1, 3, cidx.x == 0u);
    for (var i = 0; i < n_it; i++) {
        let xi = i32(floor(px_base + dpx_dh * h + 0.5));
        let yi = i32(floor(py_base + dpy_dh * h + 0.5));
        var a = 0.0;
        if (xi >= 0 && yi >= 0 && xi < fpx_i && yi < fpx_i) {
            a = textureLoad(ndm_t, org + vec2<i32>(xi, yi), variant, 0).a;
        }
        if (a <= 0.0) {
            if (i == 0) { discard; }
            break;
        }
        h = (a * 2.0 - 1.0) * r;
    }
    let t = (h - ofd) * inv_denom;
    let z = in.base_z + in.cen_dz.w * t;
    if (z > 1.0) { discard; }
    return max(z, 0.0);
}
