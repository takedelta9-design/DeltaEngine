// Double-buffered, time-sliced, relit NPC crowd impostors (inspired by propsbake.wgsl + propsimp.wgsl + tree.wgsl).
// Supports 100+ animated NPCs in one instanced draw call: each NPC gets two 128x128 tiles in a 2048x2048 atlas (16x16 = 256 tiles = 128 NPCs)
// baked frame-by-frame at low Hz and temporally smoothed together in the fragment shader with view parallax, exact reverse-Z depth, and live daylight.

const ATLAS_GRID: f32 = 16.0;
const TILE_PX: f32 = 128.0;

fn oct_enc(n: vec3<f32>) -> vec2<f32> {
    let l = abs(n.x) + abs(n.y) + abs(n.z);
    let p = n.xy / max(l, 1e-5);
    if (n.z < 0.0) {
        return (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
    }
    return p;
}

fn oct_dec(e: vec2<f32>) -> vec3<f32> {
    var v = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    if (v.z < 0.0) {
        let x = (1.0 - abs(v.y)) * select(-1.0, 1.0, v.x >= 0.0);
        let y = (1.0 - abs(v.x)) * select(-1.0, 1.0, v.y >= 0.0);
        v.x = x;
        v.y = y;
    }
    return normalize(v);
}

// ================================================================ 1) TILE CLEAR & BAKER PASS
struct BakeU {
    center_r: vec4<f32>,    // xyz = world center, w = radius
    right_tone: vec4<f32>,  // xyz = ortho right, w = skin tone
    up_pad: vec4<f32>,      // xyz = ortho up, w = 0
    dir_pad: vec4<f32>,     // xyz = ortho dir (towards camera), w = 0
    hair_tint: vec4<f32>,   // rgb = scalp root tint
}
@group(0) @binding(0) var<uniform> bu: BakeU;
@group(0) @binding(1) var bake_smp: sampler;
@group(1) @binding(0) var skin_tex: texture_2d<f32>;

struct BakeOut {
    @location(0) a: vec4<f32>, // albedo rgb, coverage a
    @location(1) b: vec4<f32>, // oct normal rg, view depth b, material a (0 cloth, 0.5 hair, 1 skin)
}

@vertex
fn vs_bake_clear(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0))[i];
    return vec4<f32>(p, 1.0, 1.0);
}

@fragment
fn fs_bake_clear() -> BakeOut {
    return BakeOut(vec4<f32>(0.0, 0.0, 0.0, 0.0), vec4<f32>(0.5, 0.5, 0.0, 0.0));
}

// ================================================================ 2) RUNTIME INSTANCED IMPOSTOR DRAW (ALL 100+ NPCs IN ONE CALL!)
struct ImpG {
    vp: mat4x4<f32>,
    sun_vp: mat4x4<f32>,     // used in shadow-cast pass
    eye: vec4<f32>,          // xyz = camera pos, w = bounce
    cam_right: vec4<f32>,    // w = rt_gi gain
    cam_up: vec4<f32>,
    sun_dir: vec4<f32>,      // xyz = sun dir, w = time
    sun_rad: vec4<f32>,      // rgb = sun radiance (/ pi), w = gi_on
    amb_sky: vec4<f32>,      // rgb = sky ambient, w = floor_ref
    amb_gnd: vec4<f32>,      // rgb = ground ambient, w = rt_on
    org: vec4<f32>,          // xy = where the places of people count from (world.rs), in the world
}
struct ImpInst {
    center_r: vec4<f32>,     // xyz = live 60fps world center, w = radius
    dir0_tile: vec4<f32>,    // xyz = prev bake dir, w = f32(tile0)
    right0_w1: vec4<f32>,    // xyz = prev bake right, w = smooth blend weight for snap1 (0..1)
    up0_v0: vec4<f32>,       // xyz = prev bake up, w = 1.0 if prev valid else 0.0
    dir1_tile: vec4<f32>,    // xyz = curr bake dir, w = f32(tile1)
    right1_fade: vec4<f32>,  // xyz = curr bake right, w = 0: still a mesh .. 1: only this picture
    up1_gy: vec4<f32>,       // xyz = curr bake up, w = ground y under NPC
}

@group(0) @binding(0) var<uniform> ig: ImpG;
@group(0) @binding(1) var<storage, read> insts: array<ImpInst>;
@group(0) @binding(2) var atlas_a: texture_2d<f32>;
@group(0) @binding(3) var atlas_b: texture_2d<f32>;
@group(0) @binding(4) var imp_smp: sampler;
@group(0) @binding(5) var gi_up: texture_3d<f32>;
@group(0) @binding(6) var gi_down: texture_3d<f32>;
@group(0) @binding(7) var gi_s: sampler;
@group(0) @binding(8) var land_t: texture_2d<f32>;

struct ImpV {
    @builtin(position) clip: vec4<f32>,
    @location(0) q: vec3<f32>, // local point on billboard in radii
    @location(1) @interpolate(flat) ii: u32,
}

@vertex
fn vs_imp(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> ImpV {
    let ins = insts[ii];
    let c = ins.center_r.xyz;
    let r = ins.center_r.w;
    let to = ig.eye.xyz - c;
    let dist = max(length(to), 0.1);
    let fwd = to / dist;
    let rr = cross(vec3<f32>(0.0, 1.0, 0.0), fwd);
    let r2 = dot(rr, rr);
    let rt = select(ig.cam_right.xyz, rr * inverseSqrt(max(r2, 1.0e-12)), r2 > 1.0e-6);
    let up = cross(fwd, rt);
    let corner = vec2<f32>(
        select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u),
        select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u),
    );
    let q = (rt * corner.x + up * corner.y) * 1.04;
    let wp = c + q * r;
    var o: ImpV;
    o.clip = ig.vp * vec4<f32>(wp, 1.0);
    o.q = q;
    o.ii = ii;
    return o;
}

fn tile_uv(local_xy: vec2<f32>, tile: u32) -> vec2<f32> {
    let edge = 1.0 / TILE_PX;
    let u = clamp(local_xy.x * 0.5 + 0.5, edge, 1.0 - edge);
    let v = clamp(0.5 - local_xy.y * 0.5, edge, 1.0 - edge);
    let tx = f32(tile & 15u);
    let ty = f32(tile >> 4u);
    return (vec2<f32>(tx, ty) + vec2<f32>(u, v)) * (1.0 / ATLAS_GRID);
}

struct SnapSample {
    alb: vec3<f32>,
    cov: f32,
    nrm: vec3<f32>,
    z_along_v: f32,
    mat: f32,
}

// rd: from this point of the quad to the eye. The picture has depth: where the line of sight meets it is found in a few steps, so that feet stay
// where they stand whatever the angle
fn sample_snap(q: vec3<f32>, rd: vec3<f32>, fdir: vec3<f32>, frt: vec3<f32>, fup: vec3<f32>, tile: u32) -> SnapSample {
    let vf = max(dot(rd, fdir), 0.35);
    let par = vec2<f32>(dot(rd, frt), dot(rd, fup)) / vf;
    let base_xy = vec2<f32>(dot(q, frt), dot(q, fup)) - dot(q, fdir) * par;
    var xy = base_xy;
    var ta0 = vec4<f32>(0.0);
    var have_ta0 = false;
    var broke_at0 = false;
    for (var k = 0; k < 3; k++) {
        let uv = tile_uv(xy, tile);
        let ta_cur = textureSampleLevel(atlas_a, imp_smp, uv, 0.0);
        let on = ta_cur.a;
        if (k == 0) {
            ta0 = ta_cur;
            have_ta0 = true;
            if (on <= 0.01) {
                return SnapSample(vec3<f32>(0.0), 0.0, vec3<f32>(0.0, 1.0, 0.0), 0.0, 0.0);
            }
        }
        if (on <= 0.5) {
            xy = base_xy;
            broke_at0 = true;
            break;
        }
        let z = textureSampleLevel(atlas_b, imp_smp, uv, 0.0).b;
        let next_xy = base_xy + par * (z * 2.0 / on - 1.0);
        if (k > 0 && max(abs(next_xy.x - xy.x), abs(next_xy.y - xy.y)) < 0.002) {
            xy = next_xy;
            break;
        }
        xy = next_xy;
    }
    if (abs(xy.x) > 1.02 || abs(xy.y) > 1.02) {
        return SnapSample(vec3<f32>(0.0), 0.0, vec3<f32>(0.0, 1.0, 0.0), 0.0, 0.0);
    }
    let uv1 = tile_uv(xy, tile);
    var ta = ta0;
    if (!broke_at0 || !have_ta0) {
        ta = textureSampleLevel(atlas_a, imp_smp, uv1, 0.0);
    }
    if (ta.a <= 0.01) {
        return SnapSample(vec3<f32>(0.0), 0.0, vec3<f32>(0.0, 1.0, 0.0), 0.0, 0.0);
    }
    let tb = textureSampleLevel(atlas_b, imp_smp, uv1, 0.0);
    let full = 1.0 / max(ta.a, 0.25); // (at its edge the picture is mixed with nothing)
    let n = oct_dec(clamp((tb.xy * 2.0 - 1.0) * full, vec2<f32>(-1.0), vec2<f32>(1.0)));
    let z_along_v = (clamp(tb.b * full, 0.0, 1.0) * 2.0 - 1.0 - dot(q, fdir)) / vf;
    return SnapSample(ta.rgb * full, ta.a, n, z_along_v, tb.a * full);
}

// A pale edge where somebody turns away from the eye, so that they stand off the ground seen from above; strongest at night, when
// nothing else parts them from it. sky: the light from straight up; n: the surface; v: towards the eye; h: how high the sun stands
fn people_rim(sky: vec3<f32>, n: vec3<f32>, v: vec3<f32>, h: f32) -> vec3<f32> {
    let e = 1.0 - max(dot(n, v), 0.0);
    let grey = vec3<f32>(dot(sky, vec3<f32>(0.3, 0.6, 0.1)));
    return mix(sky, grey, 0.6) * (e * e * e * smoothstep(-0.4, 0.5, n.y + 0.25) * mix(1.4, 0.35, smoothstep(-0.05, 0.25, h)));
}
// the shadows of trees, stones and people close by: near.rs, near_sun in common.wgsl. far: metres towards the sun before the first thing counts
struct NearSun {
    m: array<mat4x4<f32>, 3>,
    c: array<vec4<f32>, 3>,
    k: vec4<f32>,
}
@group(0) @binding(9) var<uniform> ns: NearSun;
@group(0) @binding(10) var ns_t: texture_depth_2d_array;
@group(0) @binding(11) var ns_s: sampler_comparison;
fn shade_at(wp: vec3<f32>, far: f32) -> f32 {
    if (ns.k.x < 0.5) { return 1.0; }
    for (var c = 0u; c < 3u; c++) {
        let q = wp + ig.sun_dir.xyz * (far + 0.06 * f32(c));
        let mid = ns.c[c].xy - ig.org.xy;               // the maps take places from their own middle (near.rs)
        let l = ns.m[c] * vec4<f32>(q.x - mid.x, q.y, q.z - mid.y, 1.0);
        let uv = vec2<f32>(l.x * 0.5 + 0.5, 0.5 - l.y * 0.5);
        let e = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        if (e <= 0.01 || l.z <= 0.0 || l.z >= 1.0) { continue; }
        var s = 0.0;
        for (var i = 0; i < 4; i++) {
            let o = vec2<f32>(f32(i & 1) - 0.5, f32(i >> 1) - 0.5) * (1.6 / 2048.0);
            s += textureSampleCompareLevel(ns_t, ns_s, uv + o, c, l.z);
        }
        return s * 0.25;
    }
    return 1.0;
}
// what each cloth does to light, as cloth.wgsl has it for people drawn in full (a test compares the two): cotton, linen, silk, denim,
// wool, leather
const CLOTH_TURN: array<f32, 6> = array<f32, 6>(0.15, 0.12, 0.05, 0.08, 0.32, 0.0);
const CLOTH_FUZZ: array<f32, 6> = array<f32, 6>(0.26, 0.20, 0.44, 0.14, 0.64, 0.035);
const CLOTH_ROUGH: array<f32, 6> = array<f32, 6>(0.56, 0.62, 0.25, 0.51, 0.71, 0.29);
const CLOTH_SPEC: array<f32, 6> = array<f32, 6>(0.42, 0.35, 1.0, 0.52, 0.26, 1.14);
// which of them a `mat` below 0.25 means (made_of packs it)
fn cloth_of(mat: f32) -> u32 { return min(u32(max(mat, 0.0) * 25.0 + 0.5), 5u); }
// the shine of a dull surface (ggx in human.wgsl)
fn dull_shine(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, a: f32) -> f32 {
    let nl = max(dot(n, l), 0.0);
    let hv = v + l;
    let hl2 = dot(hv, hv);
    if (nl <= 0.0 || hl2 <= 1.0e-6) { return 0.0; }
    let h = hv * inverseSqrt(hl2);
    let nh = max(dot(n, h), 0.0);
    let nv = max(dot(n, v), 0.02);
    let a2 = a * a;
    let denom = nh * nh * (a2 - 1.0) + 1.0;
    let omh = max(1.0 - max(dot(h, v), 0.0), 0.0);
    let omh2 = omh * omh;
    return a2 / (3.14159 * denom * denom) * 0.5 / mix(2.0 * nl * nv, nl + nv, a) * (0.04 + 0.96 * omh2 * omh2 * omh) * nl;
}
// the same light on a picture and on a mesh. mat: below 0.25 a cloth, 0.5 hair, 1 skin; gy: the ground they stand on
fn lit(wp: vec3<f32>, n: vec3<f32>, v: vec3<f32>, alb: vec3<f32>, mat: f32, gy: f32, far: f32) -> vec3<f32> {
    // Match daylight.wgsl world lighting (sun + land hill/cloud shadows + 3D GI volume + grounded foot AO)
    let sun = ig.sun_dir.xyz;
    var sun_vis = 0.0;
    if (sun.y > -0.01) {
        let q_land = wp.xz - floor(ig.eye.xz);
        var ll_p = 1.0;
        if (max(abs(q_land.x), abs(q_land.y)) < 254.0) {
            let ll = textureSampleLevel(land_t, gi_s, q_land * (1.0 / 512.0) + 0.5, 0.0).xy;
            ll_p = ll.x * ll.y;
        }
        if (ll_p > 0.002) { sun_vis = ll_p * shade_at(wp, far); }
    }

    var amb_up = ig.amb_gnd.rgb;
    var amb_dn = ig.amb_sky.rgb;
    if (ig.sun_rad.w > 0.5) {
        let q_gi = abs(wp.xz - ig.eye.xz);
        let hy = max(wp.y - gy, 0.1) + 0.3;
        let gw = (1.0 - smoothstep(105.0, 165.0, max(q_gi.x, q_gi.y))) * (1.0 - smoothstep(34.0, 39.0, hy));
        if (gw > 0.0) {
            let a3 = vec3<f32>(wp.x + n.x * 2.0, hy + n.y * 1.5, wp.z + n.z * 2.0) * vec3<f32>(1.0 / 384.0, 1.0 / 40.0, 1.0 / 384.0);
            let gu = textureSampleLevel(gi_up, gi_s, a3, 0.0).rgb;
            let gd = textureSampleLevel(gi_down, gi_s, a3, 0.0);
            let rt_on = ig.amb_gnd.w > 0.5;
            let gain = select(ig.eye.w, ig.eye.w * ig.cam_right.w, rt_on);
            let da = clamp(gd.a, 0.0, 1.0);
            var down: vec3<f32>;
            if (rt_on) {
                let rt_sky = gd.rgb * mix(0.65, 1.0, clamp(ig.cam_right.w, 0.0, 1.5));
                var da_p = 0.0;
                if (da > 1.0e-5) { da_p = pow(da, 0.72); }
                down = max(rt_sky, ig.amb_sky.rgb * (da_p * 0.25));
            } else {
                var da_p = 0.0;
                if (da > 1.0e-5) { da_p = pow(da, 0.65); }
                down = ig.amb_sky.rgb * da_p + gd.rgb * ig.eye.w;
            }
            amb_up = mix(ig.amb_gnd.rgb, gu * gain, gw);
            amb_dn = mix(ig.amb_sky.rgb, down, gw);
        }
    }
    var amb = mix(amb_up, amb_dn, 0.5 + 0.5 * n.y);
    let hy_foot = max(wp.y - gy, 0.0);
    let near_ao = 1.0 - (0.55 * (0.5 - 0.5 * n.y) + 0.18) * exp2(-hy_foot * (1.44269504 / 0.22));
    amb *= near_ao;
    let rim = people_rim(amb_dn, n, v, sun.y);

    let d_ns = dot(n, sun);
    let ndl = max(d_ns, 0.0);
    if (mat > 0.75) {
        // Skin: warm soft wrap lighting mimicking SSS + gentle specular
        let wrap = clamp((d_ns + 0.32) * (1.0 / 1.32), 0.0, 1.0);
        let sss_tint = mix(vec3<f32>(1.10, 0.88, 0.80), vec3<f32>(1.0), ndl);
        var spec = 0.0;
        if (sun_vis > 0.001 && ndl > 0.0) {
            let hv = sun + v;
            let hl2 = dot(hv, hv);
            if (hl2 > 1.0e-6) {
                let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
                if (ndh > 0.0) {
                    let n2 = ndh * ndh;
                    let n4 = n2 * n2;
                    let n8 = n4 * n4;
                    spec = (n8 * n8 * n8 * n4) * 0.08 * ndl;
                }
            }
        }
        return alb * (ig.sun_rad.rgb * wrap * sss_tint * sun_vis + amb) + ig.sun_rad.rgb * (spec * sun_vis) + rim;
    }
    if (mat > 0.25) {
        // Hair: soft diffuse + subtle sun sheen
        var sheen = 0.0;
        if (sun_vis > 0.001) {
            let hv = sun + v;
            let hl2 = dot(hv, hv);
            if (hl2 > 1.0e-6) {
                let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
                if (ndh > 0.0) {
                    let n2 = ndh * ndh;
                    let n4 = n2 * n2;
                    let n8 = n4 * n4;
                    sheen = (n8 * n8 * n2) * 0.16 * (0.35 + 0.65 * ndl);
                }
            }
        }
        return alb * (ig.sun_rad.rgb * (0.15 + 0.85 * ndl) * sun_vis + amb * 0.85) + ig.sun_rad.rgb * (sheen * sun_vis) + rim;
    }
    // Cloth, as fs_cloth lights it: soft where it turns from the sun, a pale edge where the fibres stand against the light, a dull shine
    let m = cloth_of(mat);
    let turn = CLOTH_TURN[m];
    let key = ig.sun_rad.rgb * sun_vis;
    let omv = max(1.0 - max(dot(n, v), 0.0), 0.0);
    let omv2 = omv * omv;
    var sh = alb * (omv2 * omv2 * CLOTH_FUZZ[m]) * (key * clamp(d_ns * 0.5 + 0.5, 0.0, 1.0) + amb);
    if (sun_vis > 0.001) {
        sh += key * (dull_shine(n, v, sun, CLOTH_ROUGH[m]) * CLOTH_SPEC[m] * 3.14159265);
    }
    return alb * (key * (max(d_ns * (1.0 - turn) + turn, 0.0) / (1.0 + turn)) + amb) + sh + rim;
}
// mesh and picture share the pixels where one turns into the other
fn grain(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(floor(p), vec2<f32>(0.06711056, 0.00583715)))); }

struct ImpOut {
    @location(0) shine: vec4<f32>,
    @location(1) glow: vec4<f32>,
    @location(2) alb: vec4<f32>,
    @builtin(frag_depth) depth: f32,
    @builtin(sample_mask) mask: u32,
}

@fragment
fn fs_imp(in: ImpV) -> ImpOut {
    let ins = insts[in.ii];
    let c = ins.center_r.xyz;
    let r = ins.center_r.w;
    if (grain(in.clip.xy) >= ins.right1_fade.w) {
        discard;
    }
    let to_q = ig.eye.xyz - (c + in.q * r);
    let v = to_q * inverseSqrt(max(dot(to_q, to_q), 1.0e-12));

    let w1 = clamp(ins.right0_w1.w, 0.0, 1.0);
    let v0_ok = ins.up0_v0.w > 0.5;
    let w0 = select(0.0, 1.0 - w1, v0_ok);
    let w1_eff = select(1.0, w1, v0_ok);

    var s0 = SnapSample(vec3<f32>(0.0), 0.0, vec3<f32>(0.0, 1.0, 0.0), 0.0, 0.0);
    var s1 = SnapSample(vec3<f32>(0.0), 0.0, vec3<f32>(0.0, 1.0, 0.0), 0.0, 0.0);
    if (w0 > 0.01) {
        s0 = sample_snap(in.q, v, ins.dir0_tile.xyz, ins.right0_w1.xyz, ins.up0_v0.xyz, u32(ins.dir0_tile.w));
    }
    if (w1_eff > 0.01) {
        s1 = sample_snap(in.q, v, ins.dir1_tile.xyz, ins.right1_fade.xyz, ins.up1_gy.xyz, u32(ins.dir1_tile.w));
    }

    // Smooth temporal blend between previous and current captured low-Hz frames
    var cov = s0.cov * w0 + s1.cov * w1_eff;
    // Between two steps of a walk a leg is in one picture and not in the other. Mixed, it showed in both places at once, so there only the
    // picture that has the greater say is asked
    if (w0 > 0.01 && w1_eff > 0.01 && min(s0.cov, s1.cov) < 0.05) {
        cov = select(s0.cov, s1.cov, w1_eff >= w0);
    }
    // the edge covers as much of its pixel as the picture says (four samples), not all of it or nothing
    let part = clamp((cov - 0.34) / max(fwidth(cov), 1.0e-3) + 0.5, 0.0, 1.0);
    let samples = u32(part * 4.0 + 0.5);
    if (samples == 0u) {
        discard;
    }
    let a0 = s0.cov * w0;
    let a1 = s1.cov * w1_eff;
    let inv_den = 1.0 / max(a0 + a1, 1e-4);
    let alb = (s0.alb * a0 + s1.alb * a1) * inv_den;
    let nr = s0.nrm * a0 + s1.nrm * a1;
    let n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
    let z_off = clamp((s0.z_along_v * a0 + s1.z_along_v * a1) * inv_den, -0.95, 0.95);
    let mat = (s0.mat * a0 + s1.mat * a1) * inv_den;

    let wp = c + (in.q + v * z_off) * r;
    let clip = ig.vp * vec4<f32>(wp, 1.0);
    let pix_dist = length(ig.eye.xyz - wp);

    // (its own shadow is cast by a flat card through its middle)
    let lit_col = lit(wp, n, v, alb, mat, ins.up1_gy.w, 0.75);

    return ImpOut(
        vec4<f32>(lit_col, 1.0),
        vec4<f32>(0.0, 0.0, 0.0, 0.0),
        vec4<f32>(alb, pix_dist),
        clamp(clip.z / max(clip.w, 1.0e-5), 0.0, 1.0),
        (1u << samples) - 1u,
    );
}

// ================================================================ 3) INSTANCED IMPOSTOR SHADOW CAST INTO near.sun
struct SunV {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_imp_sun(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> SunV {
    let ins = insts[ii];
    let c = ins.center_r.xyz;
    let r = ins.center_r.w;
    let sdir = ig.sun_dir.xyz;
    // an upright card: it begins at the feet. (Tilted towards the sun its shadow began half a metre away from them, and they seemed to float)
    let rr = cross(vec3<f32>(0.0, 1.0, 0.0), sdir);
    let r2 = dot(rr, rr);
    let rt = select(vec3<f32>(1.0, 0.0, 0.0), rr * inverseSqrt(max(r2, 1.0e-12)), r2 > 1.0e-6);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let corner = vec2<f32>(
        select(-1.0, 1.0, vi == 1u || vi == 2u || vi == 4u),
        select(-1.0, 1.0, vi == 2u || vi == 4u || vi == 5u),
    );
    let wp = c + (rt * corner.x + up * corner.y) * (r * select(0.0, 1.0, ins.right1_fade.w >= 0.5)); // (else the mesh casts it)
    var o: SunV;
    o.clip = ig.sun_vp * vec4<f32>(wp, 1.0);
    o.uv = tile_uv(corner, u32(ins.dir1_tile.w));
    return o;
}

@fragment
fn fs_imp_sun(v: SunV) {
    let a = textureSampleLevel(atlas_a, imp_smp, v.uv, 0.0).a;
    if (a < 0.42) {
        discard;
    }
}

// ================================================================ 4) MESHES (npc_lod.rs): the bones bend the body here
struct Who {
    place: vec4<f32>, // where they stand; w: their first bone
    slope: vec4<f32>, // how the ground rises to x and z; z: 0 mesh .. 1 picture; w: tone of the skin
    hair: vec4<f32>, // w: the share of the pixels that full detail has (npc.rs), 0 for anybody else
}
@group(2) @binding(0) var<storage, read> bones: array<vec4<f32>>;
@group(2) @binding(1) var<storage, read> whos: array<Who>;
struct BodyIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec4<f32>,  // w: how much the roots of the hair hide the skin
    @location(2) uv: vec2<f32>,
    @location(3) col: vec4<f32>,  // cloth or hair times 1 - w; w: 1 skin
    @location(4) bi: vec4<u32>,   // the fourth 255: hair
    @location(5) bw: vec4<f32>,
    @location(6) side: f32,
}
struct BodyV {
    @builtin(position) clip: vec4<f32>,
    @location(0) wp: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) col: vec4<f32>,
    @location(4) scalp: f32,
    @location(5) @interpolate(flat) who: u32,
    @location(6) @interpolate(flat) hair: u32,
}
// look: where it is seen from, a point (w 1) or a direction (w 0): locks of hair turn their flat side there
fn bend(v: BodyIn, k: u32, look: vec4<f32>) -> BodyV {
    let w = whos[k];
    let first = u32(w.place.w);
    let hair = v.bi.w == 255u;
    let vp = vec4<f32>(v.pos, 1.0);
    var p = vec3<f32>(0.0);
    var n = vec3<f32>(0.0);
    var all = 0.0;
    for (var i = 0; i < 4; i++) {
        let a = v.bw[i];
        if (a <= 0.0 || (hair && i == 3)) { continue; }
        let b = first + v.bi[i] * 3u;
        let x = bones[b];
        let y = bones[b + 1u];
        let z = bones[b + 2u];
        p += a * vec3<f32>(dot(x, vp), dot(y, vp), dot(z, vp));
        n += a * vec3<f32>(dot(x.xyz, v.nrm.xyz), dot(y.xyz, v.nrm.xyz), dot(z.xyz, v.nrm.xyz));
        all += a;
    }
    p /= max(all, 1e-3);
    n = n * inverseSqrt(max(dot(n, n), 1.0e-12));
    // both feet on the slope they stand on, the body above upright
    p.y += dot(w.slope.xy, p.xz) * (1.0 - smoothstep(0.15, 0.95, p.y));
    p += w.place.xyz;
    if (hair) {
        let dv = look.xyz - p * look.w;
        let d = dv * inverseSqrt(max(dot(dv, dv), 1.0e-12));
        let s = cross(n, d);
        let side = s * inverseSqrt(max(dot(s, s), 1.0e-12));
        p += side * v.side;
        let nr = d * 0.72 + side * (0.69 * sign(v.side));
        n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
    }
    var o: BodyV;
    o.wp = p;
    o.nrm = n;
    o.uv = v.uv;
    o.col = v.col;
    o.scalp = v.nrm.w;
    o.who = k;
    o.hair = u32(hair);
    return o;
}
@vertex
fn vs_body(v: BodyIn, @builtin(instance_index) k: u32) -> BodyV {
    var o = bend(v, k, vec4<f32>(ig.eye.xyz, 1.0));
    o.clip = ig.vp * vec4<f32>(o.wp, 1.0);
    return o;
}
@vertex
fn vs_body_sun(v: BodyIn, @builtin(instance_index) k: u32) -> @builtin(position) vec4<f32> {
    return ig.sun_vp * vec4<f32>(bend(v, k, vec4<f32>(ig.sun_dir.xyz, 0.0)).wp, 1.0);
}
@vertex
fn vs_body_bake(v: BodyIn, @builtin(instance_index) k: u32) -> BodyV {
    var o = bend(v, k, vec4<f32>(bu.dir_pad.xyz, 0.0));
    let rel = (o.wp - bu.center_r.xyz) / bu.center_r.w;
    let z = dot(rel, bu.dir_pad.xyz); // +1 towards camera, -1 away
    o.clip = vec4<f32>(dot(rel, bu.right_tone.xyz), dot(rel, bu.up_pad.xyz), clamp(0.5 - 0.48 * z, 0.001, 0.999), 1.0);
    o.col = v.col;
    o.wp.x = clamp(z * 0.5 + 0.5, 0.0, 1.0); // (the depth in the picture)
    return o;
}
// colour, and what it is made of (as `lit` wants it)
fn made_of(v: BodyV, skin: vec3<f32>) -> vec4<f32> {
    if (v.hair == 1u) { return vec4<f32>(v.col.rgb, 0.5); }
    if (v.col.w < 0.5) {
        // cloth: which one stands below zero where skin has the hair over its roots
        let cloth = u32(clamp(-v.scalp * 8.0 - 0.5, 0.0, 5.0));
        var alb = v.col.rgb / max(1.0 - v.col.w, 1.0e-4);
        if (cloth == 3u) {
            // denim is paler where it is rubbed (cloth.wgsl), here by the mean of it
            alb = mix(alb, mix(vec3<f32>(dot(alb, vec3<f32>(0.3, 0.6, 0.1))), vec3<f32>(0.50, 0.53, 0.57), 0.35) + alb * 0.5, 0.14);
        }
        return vec4<f32>(alb, f32(cloth) * 0.04);
    }
    // Match human.wgsl skin tone shift & scalp darkening
    let w = whos[v.who];
    var alb = skin;
    if (w.slope.w > 0.0) {
        alb = pow(max(alb, vec3<f32>(1.0e-5)), vec3<f32>(1.0) + w.slope.w * vec3<f32>(0.75, 1.0, 1.15));
    } else if (w.slope.w < 0.0) {
        alb = mix(alb, sqrt(max(alb, vec3<f32>(0.0))) * vec3<f32>(0.98, 0.93, 0.90), -w.slope.w * 0.55);
    }
    alb *= 0.92;
    return vec4<f32>(mix(alb, w.hair.rgb, clamp(v.scalp, 0.0, 0.85)), 1.0);
}
@fragment
fn fs_body_bake(v: BodyV) -> BakeOut {
    let dux = dpdx(v.uv);
    let duy = dpdy(v.uv);
    var skin = vec3<f32>(0.0);
    if (v.hair != 1u && v.col.w >= 0.5) {
        skin = textureSampleGrad(skin_tex, bake_smp, v.uv, dux, duy).rgb;
    }
    let m = made_of(v, skin);
    var n = v.nrm * inverseSqrt(max(dot(v.nrm, v.nrm), 1.0e-12));
    if (dot(n, bu.dir_pad.xyz) < 0.0) {
        n = -n;
    }
    return BakeOut(vec4<f32>(m.rgb, 1.0), vec4<f32>(oct_enc(n) * 0.5 + 0.5, v.wp.x, m.w));
}
struct BodyOut {
    @location(0) shine: vec4<f32>,
    @location(1) glow: vec4<f32>,
    @location(2) alb: vec4<f32>,
}
@fragment
fn fs_body(v: BodyV) -> BodyOut {
    let dux = dpdx(v.uv);
    let duy = dpdy(v.uv);
    let w = whos[v.who];
    let g = grain(v.clip.xy);
    if (g < w.slope.z || g >= 1.0 - w.hair.w) {
        discard;
    }
    var skin = vec3<f32>(0.0);
    if (v.hair != 1u && v.col.w >= 0.5) {
        skin = textureSampleGrad(skin_tex, imp_smp, v.uv, dux, duy).rgb;
    }
    let m = made_of(v, skin);
    let to = ig.eye.xyz - v.wp;
    let d2 = dot(to, to);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let d = to * inv_d;
    var n = v.nrm * inverseSqrt(max(dot(v.nrm, v.nrm), 1.0e-12));
    if (dot(n, d) < 0.0) {
        n = -n;
    }
    return BodyOut(vec4<f32>(lit(v.wp, n, d, m.rgb, m.w, w.place.y, 0.05), 1.0), vec4<f32>(0.0), vec4<f32>(m.rgb, dist));
}
