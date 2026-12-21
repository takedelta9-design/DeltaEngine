// Bounce light: a volume of light cells around the camera that hugs the ground (96 x 96 columns of 4 m, 16 levels of 2.5 m; a torus in
// x and z, so cells keep their light while the camera moves). Two streams run through it, each as a cone of five rays per cell:
//   up   : light leaving the ground and the leaves below. Over a meadow it is green, over litter brown, over sand bright and warm
//   down : light coming off and through the leaves above; its alpha is how much of the sky is still open
// Ground and leaves are lit by the sun (shadow maps), by the sky that gets through and by both streams, so light bounces as often as it
// likes: a few steps are taken every frame and the cells remember the rest.
//   gden  : fills the columns that entered the volume: leaf density and colour from the real trees, ground colour and height
//   gsun  : how much sun reaches each cell (a quarter of the columns per frame)
//   gstep : one step of the light
struct Vol { org: vec4<i32>, old: vec4<i32> }       // xy = first column of the window; org.z = frame, old.z = 1 refills everything
@group(0) @binding(69) var<uniform> vol: Vol;
@group(0) @binding(1) var<storage, read> inst: array<vec4<u32>>;
@group(0) @binding(60) var den_w: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(61) var gnd_w: texture_storage_2d<rgba16float, write>;
@group(0) @binding(62) var up_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(63) var down_w: texture_storage_3d<rgba16float, write>;
@group(0) @binding(64) var sun_w: texture_storage_3d<r32float, write>;
@group(0) @binding(65) var gnd_t: texture_2d<f32>;
@group(0) @binding(66) var den_t: texture_3d<f32>;
@group(0) @binding(67) var sun_t: texture_3d<f32>;
@group(0) @binding(70) var up_t: texture_3d<f32>;
@group(0) @binding(71) var down_t: texture_3d<f32>;
const DEN_MAX: f32 = 0.8;
const LEAF_K: f32 = 0.09;         // how much a metre of crown holds back
const LEVEL: f32 = 0.35;          // share of the light that runs level
const SCATTER: f32 = 0.95;        // share of the sun on its leaves that a cell passes on

fn wrap(a: i32) -> i32 { return ((a % GI_N) + GI_N) % GI_N; }
fn wrap1(a: i32) -> i32 { return select(select(a, 0, a >= GI_N), GI_N - 1, a < 0); }
fn column(s: vec2<i32>) -> vec2<i32> { return vol.org.xy + vec2<i32>(wrap(s.x - vol.org.x), wrap(s.y - vol.org.y)); }

@compute @workgroup_size(8, 8)
fn gden(@builtin(global_invocation_id) gid: vec3<u32>) {
    let s = vec2<i32>(gid.xy);
    let c = column(s);
    if (vol.old.z == 0) {
        let o = vol.old.xy;
        if (all(c >= o) && all(c < o + vec2<i32>(GI_N))) { return; }
    }
    let xz = (vec2<f32>(c) + 0.5) * GI_C;
    let h = terrain_h(xz);
    let base_y = max(h, water_y);
    // leaves
    var k: array<f32, 16>;
    var col = vec3<f32>(0.0);
    var kw = 0.0;
    let tc = vec2<i32>(floor(xz / CELL));
    let n = i32(GRID);
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let q = (((tc + vec2<i32>(x, y)) % n) + n) % n;
            let t = inst[u32(q.y) * GRID + u32(q.x)];
            let py = bitcast<f32>(t.y);
            if (py < -1.0e6) { continue; }
            let v = i_var(t.w);
            if (v_is(v, VF_DEAD)) { continue; }        // a dead tree has no leaves
            let sc = i_scale(t.w);
            let r = g.variants[v].w * sc;
            let rh = r * select(0.80, 0.45, v_is(v, VF_NEEDLES));
            let dv = xz - vec2<f32>(bitcast<f32>(t.x), bitcast<f32>(t.z));
            let dh2 = dot(dv, dv) / (rh * rh);
            if (dh2 >= 1.3225) { continue; }
            let cy = py + g.variants[v].y * sc - base_y;
            lg_v = v;
            lg_y = py;
            let lc = leaf_grade(g.vcol[v].rgb * 0.75, f32((t.w >> 23u) & 511u) * (1.0 / 511.0), vec2<f32>(bitcast<f32>(t.x), bitcast<f32>(t.z)));
            let inv_r8 = 1.0 / (r * 0.80);
            for (var l = 0; l < GI_H; l++) {
                let dy = ((f32(l) + 0.5) * GI_V - cy) * inv_r8;
                let q2 = dh2 + dy * dy;
                if (q2 >= 1.3225) { continue; }
                let a = LEAF_K * (1.0 - smoothstep(0.55, 1.15, sqrt(q2)));
                k[l] += a;
                col += lc * a;
                kw += a;
            }
        }
    }
    col = sqrt(col / max(kw, 1.0e-4));
    for (var l = 0; l < GI_H; l++) {
        let p = vec3<i32>(s.x, l, s.y);
        textureStore(den_w, p, vec4<f32>(col, min(k[l] * (1.0 / DEN_MAX), 1.0)));
        textureStore(up_w, p, vec4<f32>(g.amb_gnd.rgb, 0.0));
        textureStore(down_w, p, vec4<f32>(0.0, 0.0, 0.0, 1.0));
    }
    // the ground: the same rules as shade_ground in short
    let sl = length(vec2<f32>(terrain_g(xz + vec2<f32>(3.0, 0.0)) - h, terrain_g(xz + vec2<f32>(0.0, 3.0)) - h)) * (1.0 / 3.0);
    var alb = vec3<f32>(0.03, 0.07, 0.08);
    if (h > water_y) {
        let cm = climate(xz, h);
        let gc = grass_cover(xz, h, sl, cm);
        let forest = smoothstep(0.28, 0.72, tree_dens_c(xz, h, 0.0, cm));
        let arid = 1.0 - smoothstep(0.19, 0.33, cm.y);
        let soil = mix(mix(vec3<f32>(0.19, 0.145, 0.095), vec3<f32>(0.115, 0.078, 0.047), forest), vec3<f32>(0.42, 0.32, 0.20), arid);
        alb = mix(soil, grass_colour(xz, cm, gc.y, 4.0), gc.x);
        alb = mix(alb, vec3<f32>(0.40, 0.34, 0.24), shore_w(above_w, 0.5));
        alb = mix(alb, vec3<f32>(0.80), smoothstep(-90.0, 90.0, h - lw_lines(xz).y));
    }
    textureStore(gnd_w, s, vec4<f32>(alb, base_y));
}

@compute @workgroup_size(8, 1, 8)
fn gsun(@builtin(global_invocation_id) gid: vec3<u32>) {
    let s = select(
        vec2<i32>(gid.xz) * 2 + vec2<i32>(vol.org.z & 1, (vol.org.z >> 1u) & 1),
        vec2<i32>(gid.xz),
        vol.old.z != 0
    );
    let l = i32(gid.y);
    let p = vec3<i32>(s.x, l, s.y);
    if (g.sun.y <= -0.01) { textureStore(sun_w, p, vec4<f32>(0.0)); return; }
    let ground = l == GI_H;                                  // the level past the top holds the sun on the ground itself
    let k = textureLoad(den_t, vec3<i32>(s.x, min(l, GI_H - 1), s.y), 0).a;
    if (!ground && k <= 0.0) { textureStore(sun_w, p, vec4<f32>(1.0)); return; }
    let xz = (vec2<f32>(column(s)) + 0.5) * GI_C;
    let h = textureLoad(gnd_t, s, 0).a;
    let c = vec3<f32>(xz.x, max(h, 0.0) + select((f32(l) + 0.5) * GI_V, 0.3, ground), xz.y);
    var v = 0.0;
    let GA_C = -0.73736670;
    let GA_S = 0.67549268;
    var dir = vec2<f32>(0.36237640, 0.93203184); // cos/sin(0.5 * 2.39996)
    for (var i = 0; i < 8; i++) {
        let r = sqrt((f32(i) + 0.5) * 0.125) * (GI_C * 0.62);
        let dy = select((f32((i * 5) & 7) * (1.0 / 7.0) - 0.5) * GI_V, 0.0, ground);
        v += shadow_vis_cheap(c + vec3<f32>(dir.x * r, dy, dir.y * r), 1.0);
        dir = vec2<f32>(dir.x * GA_C - dir.y * GA_S, dir.x * GA_S + dir.y * GA_C);
    }
    v *= 0.125;
    if (v > 0.002) {
        let hs = hill_shadow(c + vec3<f32>(0.0, 1.0, 0.0));
        v *= hs;
        if (hs > 0.002) { v *= cloud_shadow(c); }
    }
    textureStore(sun_w, p, vec4<f32>(v));
}

// light leaving a cell full of leaves: what they bounce back and what shines through them (reusing already-loaded up/down)
fn leaf_out(p: vec3<i32>, alb: vec3<f32>, through: vec3<f32>, u_c: vec3<f32>, d_c: vec4<f32>) -> vec3<f32> {
    let sky = d_c.rgb + g.amb_sky.rgb * d_c.a;
    return alb * (sun_col() * (SCATTER * textureLoad(sun_t, p, 0).r) * through + (sky + u_c) * 0.8);
}
@compute @workgroup_size(8, 4, 8)
fn gstep(@builtin(global_invocation_id) gid: vec3<u32>) {
    let p = vec3<i32>(gid);
    var up = vec3<f32>(0.0);
    var dn = vec4<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        var w = 0.40;
        var o = vec2<i32>(0);
        if (i > 0) { w = 0.15; o = vec2<i32>(select(0, 3 - 2 * i, i < 3), select(0, 7 - 2 * i, i > 2)); }
        let len = select(4.71699, GI_V, i == 0);
        let q = vec2<i32>(wrap1(p.x + o.x), wrap1(p.z + o.y));
        if (p.y == 0) {
            let c = vec3<i32>(q.x, 0, q.y);
            let d = textureLoad(down_t, c, 0);
            let sv = textureLoad(sun_t, vec3<i32>(q.x, GI_H, q.y), 0).r;
            up += w * textureLoad(gnd_t, q, 0).rgb * (sun_col() * (max(g.sun.y, 0.0) * sv) + d.rgb + g.amb_sky.rgb * d.a);
        } else {
            let c = vec3<i32>(q.x, p.y - 1, q.y);
            let m = textureLoad(den_t, c, 0);
            let u_c = textureLoad(up_t, c, 0).rgb;
            if (m.a > 0.0) {
                let d_c = textureLoad(down_t, c, 0);
                let t = exp2(-m.a * (DEN_MAX * 1.44269504 * len));
                up += w * (u_c * t + (1.0 - t) * leaf_out(c, m.rgb * m.rgb, vec3<f32>(1.0), u_c, d_c));
            } else {
                up += w * u_c;
            }
        }
        if (p.y == GI_H - 1) { dn.a += w; }
        else {
            let c = vec3<i32>(q.x, p.y + 1, q.y);
            let m = textureLoad(den_t, c, 0);
            let d_c = textureLoad(down_t, c, 0);
            if (m.a > 0.0) {
                let u_c = textureLoad(up_t, c, 0).rgb;
                let t = exp2(-m.a * (DEN_MAX * 1.44269504 * len));
                dn += w * (d_c * t + vec4<f32>((1.0 - t) * leaf_out(c, m.rgb * m.rgb, vec3<f32>(1.05, 0.95, 0.50), u_c, d_c), 0.0));
            } else {
                dn += w * d_c;
            }
        }
    }
    // and part of both streams runs level, so light comes into a wood from its edges and clearings
    var su = vec3<f32>(0.0);
    var sd = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(select(0, 1 - 2 * i, i < 2), select(0, 5 - 2 * i, i > 1));
        let c = vec3<i32>(wrap1(p.x + o.x), p.y, wrap1(p.z + o.y));
        let m = textureLoad(den_t, c, 0);
        let u_c = textureLoad(up_t, c, 0).rgb;
        let d_c = textureLoad(down_t, c, 0);
        if (m.a > 0.0) {
            let t = exp2(-m.a * (DEN_MAX * 1.44269504 * GI_C));
            let leaf = (1.0 - t) * leaf_out(c, m.rgb * m.rgb, vec3<f32>(1.02, 0.98, 0.70), u_c, d_c);
            su += 0.25 * (u_c * t + leaf);
            sd += 0.25 * (d_c * t + vec4<f32>(leaf, 0.0));
        } else {
            su += 0.25 * u_c;
            sd += 0.25 * d_c;
        }
    }
    textureStore(up_w, p, vec4<f32>(mix(up, su, LEVEL), 0.0));
    textureStore(down_w, p, mix(dn, sd, LEVEL));
}
