// ---- SITE READ
// Reading the land cache (site.rs, site.wgsl): four squares around the camera, each four times as wide as the one inside it, that hold
// the height of the terrain and what a place is (see Site in ground.wgsl). A pixel or a vertex reads there what the land has in a
// handful of texture reads instead of working the noise out again.
@group(0) @binding(130) var site_l: texture_2d_array<f32>;      // height, water level, drift of tone, height of the sward
@group(0) @binding(131) var site_a: texture_2d_array<f32>;      // temperature, moisture, 320 m drifts, patches
@group(0) @binding(132) var site_b: texture_2d_array<f32>;      // wood, region, mottling, height above water / 8
@group(0) @binding(133) var site_c: texture_2d_array<f32>;      // colour of the sward (square root), how much of the ground it covers
@group(0) @binding(134) var site_m: texture_2d_array<u32>;      // three materials (6 bits each) and the shares of the first two (7 bits each)
@group(0) @binding(135) var<uniform> site_lv: array<vec4<f32>, 4>;     // per square: xy = centre, z = half the width that is filled, w = texel
@group(0) @binding(136) var site_s: sampler;
@group(0) @binding(137) var site_h: texture_2d_array<f32>;      // the height alone: slopes ask for it half a dozen times a pixel
const SITE_N: i32 = 4;
const SITE_W: f32 = 2048.0;
// the finest square that holds a place (-1: none), and how far the place is into the rim of it (0 inside, 1 at the edge)
struct SiteAt { l: i32, f: f32 }
fn site_where(xz: vec2<f32>) -> SiteAt {
//+    return SiteAt(0, 0.0);
//<all
    for (var i = 0; i < SITE_N; i++) {
        let a = abs(xz - site_lv[i].xy);
        let m = max(a.x, a.y);
        if (m < site_lv[i].z) { return SiteAt(i, smoothstep(0.80, 1.0, m / site_lv[i].z)); }
    }
    return SiteAt(-1, 0.0);
//>
}
fn site_in(xz: vec2<f32>, l: i32) -> bool {
    if (l >= SITE_N) { return false; }
    let a = abs(xz - site_lv[l].xy);
    return max(a.x, a.y) < site_lv[l].z;
}
fn site_uv(xz: vec2<f32>, l: i32) -> vec2<f32> {
    let w = site_lv[l].w * SITE_W;
    let inv_w = 1.0 / w;
    return (xz - floor(site_lv[l].xy * inv_w) * w) * inv_w;       // from a corner near the camera: world coordinates are too coarse far from the origin
}
fn site_land(xz: vec2<f32>, l: i32) -> vec4<f32> { return textureSampleLevel(site_l, site_s, site_uv(xz, l), l, 0.0); }
fn site_high(xz: vec2<f32>, l: i32) -> f32 { return textureSampleLevel(site_h, site_s, site_uv(xz, l), l, 0.0).r; }
// Where the cache ends. The card's compiler puts a function in at every place it is called from, and the land worked out from scratch is
// large: forty copies of it made the ground take minutes to compile. So it stands here once for each use, and the ground itself has
// another version (GROUND_OUT in main.rs)
fn th_out(p: vec2<f32>) -> f32 { return terrain_g(p); }
fn land_out(p: vec2<f32>) -> f32 { return terrain_h(p); }
// the height of the terrain, for slopes. Towards the rim of a square it goes over to the next one, so the land does not step as the
// camera moves
fn th_at(p: vec2<f32>, s: SiteAt) -> f32 {
    let h = site_high(p, s.l);
//+    return h;
//<all
    if (s.f <= 0.0) { return h; }
    var h2 = 0.0;
    if (site_in(p, s.l + 1)) { h2 = site_high(p, s.l + 1); } else { h2 = th_out(p); }
    return mix(h, h2, s.f);
//>
}
fn th(p: vec2<f32>) -> f32 {
    let s = site_where(p);
//<all
    if (s.l < 0) { return th_out(p); }
//>
    return th_at(p, s);
}
var<private> last_bed_h: f32 = 0.0;
var<private> last_site_at: SiteAt = SiteAt(-1, 0.0);
// the surface one can stand or float on; sets water_y and above_w as land_h does
fn land_c(p: vec2<f32>) -> f32 {
    let s = site_where(p);
    last_site_at = s;
    var h = 0.0;
    if (s.l < 0) { h = land_out(p); } else {
        let uv = site_uv(p, s.l);
        let sl = textureSampleLevel(site_l, site_s, uv, s.l, 0.0);
        if (s.f <= 0.0) { h = sl.x; }
        else {
            var h2 = 0.0;
            if (site_in(p, s.l + 1)) { h2 = site_land(p, s.l + 1).x; } else { h2 = th_out(p); }
            h = mix(sl.x, h2, s.f);
        }
        water_y = sl.y;
        if (land_px < 0.30) { above_w = textureSampleLevel(site_b, site_s, uv, s.l, 0.0).a * 8.0; } else { above_w = 1.0e4; }
    }
    flood();
    last_bed_h = h;
    if (water_y < 0.01 && h < 2.0) { water_y += sea_level(p, h); }      // the sea's level at the shore moves
    return max(h, water_y);
}
fn site_at(xz: vec2<f32>, seed: f32) -> Site {
    var st: Site;
    st.ok = false;
    st.mixed = false;
    let s = site_where(xz);
    var l = s.l;
//<all
    if (s.l < 0) { return st; }
    // in the rim a pixel takes the next square by chance, more often the farther out: gathered over time that is a blend
    if (s.f > seed) {
        if (!site_in(xz, l + 1)) { return st; }
        l += 1;
    }
//>
    let w = site_lv[l].w * SITE_W;
    let inv_w = 1.0 / w;
    let xzl = xz - floor(site_lv[l].xy * inv_w) * w;
    let uv = xzl * inv_w;
    let ll = textureSampleLevel(site_l, site_s, uv, l, 0.0);
    st.h = ll.x;
    water_y = ll.y;
//<all
    if (s.f > 0.0) {
        if (l == s.l) {
            var h2 = 0.0;
            if (site_in(xz, s.l + 1)) { h2 = site_high(xz, s.l + 1); } else { h2 = th_out(xz); }
            st.h = mix(ll.x, h2, s.f);
        } else {
            st.h = mix(site_high(xz, s.l), ll.x, s.f);
        }
    }
    if (st.h < ll.y - 1.5) {
        st.ok = true;
        return st;
    }
//>
    let a = textureSampleLevel(site_a, site_s, uv, l, 0.0);
    let b = textureSampleLevel(site_b, site_s, uv, l, 0.0);
    let c = textureSampleLevel(site_c, site_s, uv, l, 0.0);
    above_w = b.a * 8.0;
    fresh = select(0.0, 1.0, ll.y > 0.01);
    riv_q = vec4<f32>(0.0);
    st.drift = ll.z;
    st.tall = ll.w;
    st.cmx = a.x;
    st.cmy = a.y;
    st.big = a.z;
    st.ptch = a.w;
    st.dens0 = b.x;
    st.reg = b.y;
    st.pat2 = b.z;
    st.sward = c.rgb * c.rgb;
    st.cover = c.a;
    // the materials cannot be blended between texels (they are numbers of scans): each pixel reads one texel, a little to one side or
    // the other, and another one every frame
    var j = vec2<f32>(0.0);
    if (g.jit.z > 0.5) { j = vec2<f32>(fract(seed * 7.31 + 0.13), fract(seed * 13.77 + 0.61)) - 0.5; }
    let t = vec2<i32>(floor(xzl * (SITE_W * inv_w) + j)) & vec2<i32>(2047);
    let m = textureLoad(site_m, t, l, 0).r;
    st.id = vec3<i32>(i32(m & 63u), i32((m >> 6u) & 63u), i32((m >> 12u) & 63u));
    let w01 = vec2<f32>(f32((m >> 18u) & 127u), f32((m >> 25u) & 127u)) * (1.0 / 127.0);
    st.w = vec3<f32>(w01, max(1.0 - w01.x - w01.y, 0.0));
    st.ok = true;
    st.mixed = true;
    return st;
}
