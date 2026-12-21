@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> near_list: array<u32>;
@group(0) @binding(10) var<uniform> vsel: vec4<u32>;
@group(0) @binding(13) var bark_alb: texture_2d<f32>;
@group(0) @binding(14) var bark_nrm: texture_2d<f32>;
@group(0) @binding(15) var leaf_t: texture_2d<f32>;
@group(0) @binding(16) var msamp: sampler;
@group(0) @binding(18) var bare_t: texture_2d<f32>;    // the same sprays without their leaves
@group(0) @binding(17) var leaf_nt: texture_2d<f32>;   // xy normal, roughness

struct VIn {
    @location(0) pos: vec3<f32>,
    @location(1) nor: vec3<f32>,
    @location(2) tan: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) col: vec4<f32>,
}
struct MV {
    @invariant @builtin(position) pos: vec4<f32>,
    @location(0) wp: vec3<f32>,                       // from the camera
    @location(1) n: vec3<f32>,
    @location(2) t: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) col: vec4<f32>,
    @location(5) @interpolate(flat) cw: vec3<f32>,
    @location(6) @interpolate(flat) misc: vec4<f32>,  // fade out, hill shadow, tint, crown radius
    @location(8) @interpolate(flat) from_: f32,       // how far the light mesh has faded in
    @location(9) rest: vec3<f32>,                     // where the point is without wind, from the foot of the tree
    @location(7) @interpolate(flat) root: vec3<f32>,  // the foot of the tree; xz is also the key for its colour
}

@vertex
fn vs_mesh(v: VIn, @builtin(instance_index) ii: u32) -> MV {
    let variant = vsel.x & 15u;
    let level = vsel.x >> 4u;          // 0 full, 1 light, 2 thin
    let word = near_list[vsel.x * NEAR_CAP + ii];
    let ins = inst[word & 0xffffffu];
    let p = vec3<f32>(bitcast<f32>(ins.x), bitcast<f32>(ins.y), bitcast<f32>(ins.z));
    let w = ins.w;
    let sc = i_scale(w);
    let yaw = f32((w >> 11u) & 4095u) * (6.2831853 / 4096.0);
    let tint = f32((w >> 23u) & 511u) / 511.0;
    let s = sin(yaw);
    let c = cos(yaw);
    let rot = mat3x3<f32>(vec3<f32>(c, 0.0, -s), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(s, 0.0, c));
    var o: MV;
    let cen = g.variants[variant];
    let dc = length(g.cam_pos.xyz - (p + vec3<f32>(0.0, cen.y * sc, 0.0)));
    let leaf = v.col.a > 0.002;
    o.n = rot * v.nor;
    o.rest = rot * (v.pos * sc);
    let blow = tree_wind(o.rest, p.xz, o.n, v.uv.y, leaf, dc);
    o.wp = (p - g.cam_pos.xyz) + o.rest + blow;
    if (leaf) {
        let nr = o.n + blow * 1.2;
        o.n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
    }
    o.pos = to_clip(o.wp);
    o.t = rot * v.tan;
    o.uv = v.uv;
    o.col = v.col;
    o.cw = p + rot * (cen.xyz * sc);
    o.root = p;
    var come = 1.0;
    var go = fade_out(NEAR0, NEAR1, dc);
    if (level == 1u) { come = fade_in(NEAR0, NEAR1, dc); go = fade_out(THIN0, THIN1, dc); }
    if (level == 2u) { come = fade_in(THIN0, THIN1, dc); go = fade_out(MID0, MID1, dc); }
    o.from_ = come;
    o.misc = vec4<f32>(go, f32(word >> 24u) / 255.0, tint, cen.w * sc);
    return o;
}

// the stems as the sun sees them, for the close range maps. vsel: variant, map, trees per variant
@vertex
fn vs_ntree(v: VIn, @builtin(instance_index) ii: u32) -> @builtin(position) vec4<f32> {
    let ins = inst[near_list[vsel.x * vsel.z + ii]];
    let p = bitcast<vec3<f32>>(ins.xyz);
    let sc = i_scale(ins.w);
    let yaw = f32((ins.w >> 11u) & 4095u) * (6.2831853 / 4096.0);
    let s = sin(yaw);
    let c = cos(yaw);
    let q = vec3<f32>(c * v.pos.x + s * v.pos.z, v.pos.y, -s * v.pos.x + c * v.pos.z) * sc;
    var w = q;
    // the wide map is not redrawn every frame, so its trees stand still
    if (vsel.y == 0u) { w += tree_wind(q, p.xz, vec3<f32>(0.0), 0.0, false, length(g.cam_pos.xyz - (p + vec3<f32>(0.0, g.variants[vsel.x].y * sc, 0.0)))); }
    var o = near_at(vsel.y, p, w);
    o.z = max(o.z, 0.0);               // a branch above the map still shades what is in it
    return o;
}

// Relief in the bark: the view ray is followed into the height map (alpha of the bark colour). The texture axes in space come from
// screen derivatives, so it needs nothing from the mesh but its uv. deep: metres from crest to fissure. The stem is taken for the round
// thing it is (radius rad, axis t): at its edge the ray comes out again on the far side, and where the bark has a gap there it meets
// nothing. xy = where the ray ends in the texture, z = how much of the pixel is bark, w = depth there, 0 to 1
fn bark_uv(uv: vec2<f32>, n: vec3<f32>, t: vec3<f32>, d: vec3<f32>, deep: f32, rad: f32, dist: f32, dux: vec2<f32>, duy: vec2<f32>, qx: vec3<f32>, qy: vec3<f32>, depth_only: bool) -> vec4<f32> {
    let det = dot(cross(qx, qy), n);
    let nd = dot(d, n);
    if (abs(det) < 1.0e-14 || nd > -0.01) { return vec4<f32>(uv, 1.0, 0.0); }
    let tn = cross(t, n);
    let tn2 = dot(tn, tn);
    let ct = select(0.0, dot(d, tn * inverseSqrt(max(tn2, 1.0e-12))), tn2 > 1.0e-10);
    let bend = ct * ct / (2.0 * max(rad, 0.01));
    // the ray goes down -nd * s - bend * s^2 under the crests: Citardauq root avoids cancellation for small bend
    let disc = nd * nd - 4.0 * bend * deep;
    // Depth pre-pass only uses alpha: whenever disc > 0, the ray hits the cylinder interior so alpha is always 1.0
    if (depth_only && disc > 0.0) { return vec4<f32>(uv, 1.0, 1.0); }
    let inv_det = 1.0 / det;
    let inv_deep = 1.0 / deep;
    let run = d - n * nd;                                            // sideways travel per metre of the ray
    let off = (dux * dot(cross(run, qy), n) + duy * dot(cross(qx, run), n)) * inv_det;
    var s1 = min(2.0 * deep / (-nd + sqrt(max(disc, 0.0))), deep / max(-nd, 0.02) * 2.0);
    s1 = min(s1, -nd / max(bend, 1.0e-6));
    let steps = select(select(16, 10, dist > 8.0), 6, dist > 24.0);
    let ds = s1 / f32(steps);
    let off_ds = off * ds;
    var sp = 0.0;
    var gp = 0.0;
    var near = 1.0e3;
    var uv_s = uv;
    for (var i = 1; i <= steps; i++) {
        let s = ds * f32(i);
        uv_s += off_ds;
        let z = -nd * s - bend * s * s;
        let gap = (1.0 - textureSampleGrad(bark_alb, msamp, uv_s, dux, duy).a) * deep - z;
        if (gap <= 0.0) {
            let q = mix(sp, s, gp / max(gp - gap, 1.0e-6));
            return vec4<f32>(uv + off * q, 1.0, clamp((-nd * q - bend * q * q) * inv_deep, 0.0, 1.0));
        }
        near = min(near, gap);
        sp = s;
        gp = gap;
    }
    if (disc > 0.0) { return vec4<f32>(uv + off * s1, 1.0, 1.0); }
    return vec4<f32>(uv + off * s1 * 0.5, 1.0 - clamp(near / (dist * 0.0012), 0.0, 1.0), 1.0);
}
struct FO { @location(0) color: vec4<f32> }

// What of a pixel a triangle of a tree covers. The depth pass (fs_mesh_depth) draws every tree with this alone, turned into sample
// coverage; fs_mesh then lights only what is left in front, where the depth is its own. So each pixel of a crown is lit once, however
// many leaves lie behind one another. buv, pit: where the view ray ends in the bark and how deep.
struct Cover { alpha: f32, buv: vec2<f32>, pit: f32 }
fn mesh_cover(in: MV, leaf_a: f32, is_leaf: bool, dist: f32, dd: vec3<f32>, dux: vec2<f32>, duy: vec2<f32>, qx: vec3<f32>, qy: vec3<f32>, depth_only: bool) -> Cover {
    var c: Cover;
    c.alpha = 1.0;
    c.buv = in.uv;
    c.pit = 0.0;
    if (is_leaf) {
        // small leaves average away in the distance: the cut-off follows
        let k = smoothstep(15.0, 70.0, dist);
        c.alpha = smoothstep(mix(0.30, 0.16, k), mix(0.65, 0.42, k), leaf_a);
    } else {
        // deep fissures on thick stems close by; col.r is the radius of the stem
        let deep = min(in.col.r * 0.16, 0.050) * (1.0 - smoothstep(20.0, 48.0, dist));
        if (deep > 0.002) {
            let n_u = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
            let t_u = in.t * inverseSqrt(max(dot(in.t, in.t), 1.0e-12));
            let m = bark_uv(in.uv, n_u, t_u, dd, deep, in.col.r, dist, dux, duy, qx, qy, depth_only);
            c.buv = m.xy;
            c.alpha = m.z;
            c.pit = m.w;
        }
    }
    return c;
}

@fragment
fn fs_mesh_depth(in: MV) -> FO {
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let qx = dpdx(in.wp);
    let qy = dpdy(in.wp);
    let fade = fade_alpha(in.pos.xy, min(in.from_, in.misc.x) * cut_k(in.wp));
    if (fade <= 0.0) { discard; }
    let is_leaf = in.col.a > 0.002;
    var leaf_a = 1.0;
    if (is_leaf) {
        let luv = vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y);
        if (leaf_gone(in.rest, leaf_year(vsel.x & 15u, in.misc.z, in.root.y).y)) {
            leaf_a = textureSampleGrad(bare_t, msamp, luv, dux * vec2<f32>(0.5, -1.0), duy * vec2<f32>(0.5, -1.0)).a;
        } else {
            leaf_a = textureSampleGrad(leaf_t, msamp, luv, dux * vec2<f32>(0.5, -0.5), duy * vec2<f32>(0.5, -0.5)).a;
        }
    }
    let dw = in.wp;
    let d2 = dot(dw, dw);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let c = mesh_cover(in, leaf_a, is_leaf, d2 * inv_d, dw * inv_d, dux, duy, qx, qy, true);
    var o: FO;
    o.color = vec4<f32>(0.0, 0.0, 0.0, c.alpha * fade);
    return o;
}

@fragment
fn fs_mesh(in: MV) -> FO {
    let dux = dpdx(in.uv);
    let duy = dpdy(in.uv);
    let qx = dpdx(in.wp);
    let qy = dpdy(in.wp);
    var leaf = textureSample(leaf_t, msamp, vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y));
    let is_leaf = in.col.a > 0.002;   // material id is stored in alpha: bark 0, leaf 1/255
    let gone = is_leaf && leaf_gone(in.rest, leaf_year(vsel.x & 15u, in.misc.z, in.root.y).y);
    if (gone) { leaf = textureSampleGrad(bare_t, msamp, vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y), dux * vec2<f32>(0.5, -1.0), duy * vec2<f32>(0.5, -1.0)); }
    let dw = in.wp;
    let d2 = dot(dw, dw);
    let inv_d = inverseSqrt(max(d2, 1.0e-12));
    let dist = d2 * inv_d;
    let dd = dw * inv_d;
    let wp = world_of(in.wp);
    var n = in.n * inverseSqrt(max(dot(in.n, in.n), 1.0e-12));
    var albedo: vec3<f32>;
    var cavity = 1.0;
    var leaf_var = vec3<f32>(1.0);
    var gloss = 1.0;
    if (is_leaf) {
        let luv = vec2<f32>((in.uv.x + 1.0) * 0.5, 1.0 - in.uv.y);
        let lux = dux * vec2<f32>(0.5, -0.5);
        let luy = duy * vec2<f32>(0.5, -0.5);
        let leaf = textureSampleGrad(leaf_t, msamp, luv, lux, luy);
        albedo = in.col.rgb * leaf.rgb * 1.5;
        if (dot(n, -dd) < 0.0) { n = -n; }
        // a card is a spray of scanned leaves, each turned its own way: their normals, in the frame the texture has on the card. The map
        // was made looking at the front; from behind the same leaves lean the other way
        let near = 1.0 - smoothstep(35.0, 100.0, dist);
        if (near > 0.0) {
            let leaf_m = textureSampleGrad(leaf_nt, msamp, luv, lux, luy).xyz;
            let tu = cross(qy, n) * dux.x + cross(n, qx) * duy.x;
            let tv = cross(qy, n) * dux.y + cross(n, qx) * duy.y;
            let tu_l2 = dot(tu, tu);
            let tv_l2 = dot(tv, tv);
            if (tu_l2 > 1.0e-20 && tv_l2 > 1.0e-20) {
                let m = (leaf_m.xy * 2.0 - 1.0) * near;
                let det = select(-1.0, 1.0, dot(cross(qx, qy), n) >= 0.0);
                let front = select(-1.0, 1.0, dot(n, cross(tu, tv)) >= 0.0);
                let nr = (tu * (m.x * inverseSqrt(tu_l2)) + tv * (m.y * inverseSqrt(tv_l2))) * (det * front) + n * sqrt(max(1.0 - dot(m, m), 0.04));
                n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
            }
            gloss = mix(1.0, clamp(1.7 - 1.5 * leaf_m.z, 0.3, 1.5), near);
        }
        // no two sprays are the same green: age, light and health differ along a branch
        let lv_k = 1.0 - smoothstep(30.0, 110.0, dist);
        if (lv_k > 0.001) {
            let v1 = vnoise(in.rest.xz * 2.3 + vec2<f32>(in.rest.y * 1.9, in.root.x)) - 0.5;
            let v2 = vnoise(in.rest.zx * 0.9 + vec2<f32>(in.root.z, in.rest.y * 0.8)) - 0.5;
            leaf_var = vec3<f32>(1.0) + (vec3<f32>(0.55, 0.40, 0.30) * v1 + vec3<f32>(0.40, 0.05, -0.25) * v2) * lv_k;
        }
    } else {
        var buv = in.uv;
        var pit = 0.0;
        let deep = min(in.col.r * 0.16, 0.050) * (1.0 - smoothstep(20.0, 48.0, dist));
        if (deep > 0.002) {
            let t_u = in.t * inverseSqrt(max(dot(in.t, in.t), 1.0e-12));
            let bm = bark_uv(in.uv, n, t_u, dd, deep, in.col.r, dist, dux, duy, qx, qy, false);
            buv = bm.xy;
            pit = bm.w;
        }
        let bark = textureSampleGrad(bark_alb, msamp, buv, dux, duy);
        let bn = textureSampleGrad(bark_nrm, msamp, buv, dux, duy);
        cavity = mix(1.0, 0.45 + 0.55 * bark.a, 0.8) * (1.0 - 0.35 * pit);
        albedo = bark.rgb * mix(vec3<f32>(1.0), vec3<f32>(bitcast<f32>(vsel.y), bitcast<f32>(vsel.z), bitcast<f32>(vsel.w)), clamp(in.col.g, 0.0, 1.0));
        let tr = in.t - n * dot(in.t, n);
        let t = tr * inverseSqrt(max(dot(tr, tr), 1.0e-12));
        let b = cross(t, n);         // around the stem, the way u runs; t runs up it
        let m = bn.xyz * 2.0 - 1.0;
        let nr = b * m.x - t * m.y + n * m.z;
        n = nr * inverseSqrt(max(dot(nr, nr), 1.0e-12));
        if (dot(n, -dd) < -0.2) { n = -n; }
        // the foot of a trunk: splashed soil, then moss and algae creeping up out of it, thinning out above knee height
        let up = wp.y - in.root.y;
        if (up < 2.2 && dist < 90.0) {
            let patchy = vnoise(vec2<f32>(in.rest.x + in.rest.z, up * 0.6) * 7.0 + in.root.xz) * 0.6 + vnoise(vec2<f32>(in.rest.x - in.rest.z, up) * 23.0 + in.root.zx) * 0.4;
            let soil = 1.0 - smoothstep(0.02, 0.34, up + (patchy - 0.5) * 0.30);
            let moss = (1.0 - smoothstep(0.15, 1.5, up + (patchy - 0.5) * 1.3)) * smoothstep(0.35, 0.7, patchy + 0.25 * n.y) * 0.75;
            albedo = mix(albedo, vec3<f32>(0.050, 0.066, 0.018) * (0.6 + 0.9 * patchy), moss * step(0.06, in.col.r));
            albedo = mix(albedo, vec3<f32>(0.095, 0.070, 0.047) * (0.6 + 0.8 * patchy), soil * 0.85);
            cavity *= mix(1.0, 0.55, 1.0 - smoothstep(0.0, 0.5, up));          // the sky is half hidden down there
        }
    }
    lg_v = vsel.x & 15u;
    lg_y = in.root.y;
    if (gone) { albedo *= 1.0; } else if (is_leaf) { albedo = leaf_grade(albedo, in.misc.z, in.root.xz) * leaf_var; } else { albedo *= mix(vec3<f32>(0.90, 0.90, 0.86), vec3<f32>(1.08, 1.03, 0.94), in.misc.z * in.misc.z); }
    let sun = g.sun.xyz;
    let ndl = max(dot(n, sun), 0.0);
    let rt_t = ray_trust(wp);
    // the ray starts where the point is without wind: the trees rays see stand still
    var vis = 0.0;
    if (in.misc.y > 0.002 && sun.y > -0.01 && (is_leaf || ndl > 0.0)) {
        var sv = 1.0;
        if (pv(P_SHADOW_STRENGTH) > 0.001) {
            sv = shadow_k(sun_vis(mix(wp + n * 0.05, in.root + in.rest + sun * 0.07, rt_t), in.pos.xy));
        }
        vis = mix(canopy_lit(sv, dist), sv, rt_t) * in.misc.y;
    }
    let to_eye = -dd;
    let gi = gi_at(wp, wp.y - in.root.y, n);
    let ambl = amb_of(gi, n);
    let rad = length(wp - in.cw) / in.misc.w;
    let ao = mix(1.0, (0.45 + 0.55 * smoothstep(0.15, 1.0, rad)) * (0.6 + 0.4 * smoothstep(0.0, 6.0, wp.y - (in.cw.y - in.misc.w))), pv(P_TREE_AO));
    let far_k = smoothstep(28.0, MID0, dist);
    var lit: vec3<f32>;
    var ndh4 = 0.0;
    var ndh32 = 0.0;
    if (is_leaf) {
        let direct = leaf_sun(n, sun);
        let sss = max(-dot(to_eye, sun), 0.0);
        var spec = 0.0;
        if (vis > 0.001) {
            let hv = sun + to_eye;
            let hl2 = dot(hv, hv);
            if (hl2 > 1.0e-6) {
                let ndh = max(dot(n, hv * inverseSqrt(hl2)), 0.0);
                let n2 = ndh * ndh;
                ndh4 = n2 * n2;
                let n8 = ndh4 * ndh4;
                let n16 = n8 * n8;
                ndh32 = n16 * n16;
                spec = ndh4 * n8 * n16 * ndh32 * 0.35;
            }
        }
        lit = sun_col() * (direct + albedo_glow() * (sss * sss * sss * pv(P_LEAF_GLOW)) + spec * 0.5) * vis * mix(1.0, 0.55 + 0.45 * ao, far_k) + leaf_amb_of(gi, n) * ao;
    } else {
        lit = (sun_col() * ndl * vis + (ambl * 1.1 + leaf_amb_of(gi, n) * 0.4) * ao * cavity) * 1.30;
    }
    // towards the hand-over the crown takes on the impostor's shading: darker low down and deep inside, for sunlight as well
    let deep_k = mix(1.0, 0.45 + 0.55 * smoothstep(0.0, 1.7 * in.misc.w, wp.y - (in.cw.y - in.misc.w)), pv(P_TREE_AO));
    var col = albedo * lit * mix(vec3<f32>(1.0), vec3<f32>(0.85, 0.78, 0.78) * deep_k, far_k);   // the tint is measured: tools/dev/cal.sh
    if (is_leaf && far_k < 0.999) {
        // the waxy skin mirrors sky and sun without taking on the green: this is what keeps real foliage from looking painted
        let nv = max(dot(n, to_eye), 0.0);
        let omnv = max(1.0 - nv, 0.0);
        let omnv2 = omnv * omnv;
        let fr = 0.016 + 0.13 * (omnv2 * omnv2 * omnv);
        let up = clamp(0.5 + 0.5 * reflect(dd, n).y, 0.0, 1.0);
        let hl = ndh4 * ndh32;
        let mirror = mix(gi.up, gi.down, up);
        col += (mix(vec3<f32>(luma(mirror)), mirror, 0.6) * (fr * ao) + sun_col() * (hl * 0.045 * vis)) * (gloss * (1.0 - far_k));
    }
    col = fogged(col, dist, dd);
    var o: FO;
    o.color = vec4<f32>(col, 1.0);
    return o;
}
